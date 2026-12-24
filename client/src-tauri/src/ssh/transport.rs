//! Host identity probes never request a login or open a channel.
use std::{borrow::Cow, net::Shutdown, sync::Arc, time::Duration};

use russh::{
    client,
    keys::{Algorithm, HashAlg, PublicKeyOrCertificate},
};
use tokio::{net::TcpStream, sync::oneshot, time::timeout};

use crate::profiles::HostKey;

#[derive(Debug, PartialEq)]
pub(super) enum Failure {
    Network,
    Timeout,
    Handshake,
}

struct Observer(Option<oneshot::Sender<HostKey>>);

impl client::Handler for Observer {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        presented: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // russh has verified the exchange signature. Merely observing a key
        // does not authorize this transport, including on first use.
        if let PublicKeyOrCertificate::PublicKey { key, .. } = presented
            && key.algorithm() == Algorithm::Ed25519
            && let Some(sender) = self.0.take()
        {
            let _ = sender.send(HostKey {
                algorithm: key.algorithm().to_string(),
                fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
            });
        }
        Ok(false)
    }
}

// russh moves the stream to its session task. Dropping the caller future
// alone would leave a stalled peer connected after timeout or cancellation.
struct SocketGuard(std::net::TcpStream);

impl Drop for SocketGuard {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

async fn observe(host: &str, port: u16) -> Result<HostKey, Failure> {
    let socket = TcpStream::connect((host, port))
        .await
        .map_err(|_| Failure::Network)?
        .into_std()
        .map_err(|_| Failure::Network)?;
    let _guard = SocketGuard(socket.try_clone().map_err(|_| Failure::Network)?);
    let socket = TcpStream::from_std(socket).map_err(|_| Failure::Network)?;
    let mut config = client::Config::default();
    config.preferred.key = Cow::Borrowed(&[Algorithm::Ed25519]);
    config.preferred.host_key_certificates = Cow::Borrowed(&[]);
    let (tx, mut rx) = oneshot::channel();
    match client::connect_stream(Arc::new(config), socket, Observer(Some(tx))).await {
        Err(russh::Error::UnknownKey) => rx.try_recv().map_err(|_| Failure::Handshake),
        _ => Err(Failure::Handshake),
    }
}

pub(super) async fn probe(host: &str, port: u16, limit: Duration) -> Result<HostKey, Failure> {
    timeout(limit, observe(host, port))
        .await
        .map_err(|_| Failure::Timeout)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::{keys::PrivateKey, server};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    struct NoLogin;
    impl server::Handler for NoLogin {
        type Error = russh::Error;
        async fn auth_none(&mut self, _: &str) -> Result<server::Auth, Self::Error> {
            panic!("probe requested authentication")
        }
    }

    #[tokio::test]
    async fn signed_loopback_handshake_reports_real_host_fingerprint_without_login() {
        let server = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = server.local_addr().unwrap().port();
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let expected = key.public_key().fingerprint(HashAlg::Sha256).to_string();
        let task = tokio::spawn(async move {
            let (socket, _) = server.accept().await.unwrap();
            let mut config = server::Config::default();
            config.keys.push(key);
            let (_handle, session) = server::start_stream(Arc::new(config), socket, NoLogin)
                .await
                .unwrap();
            let _ = session.await;
        });
        let seen = probe("127.0.0.1", port, Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(seen.algorithm, "ssh-ed25519");
        assert_eq!(seen.fingerprint, expected);
        timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn timeout_closes_even_a_stalled_exchange() {
        let server = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = server.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (mut socket, _) = server.accept().await.unwrap();
            socket.write_all(b"SSH-2.0-Test\r\n").await.unwrap();
            let mut received = Vec::new();
            let _ = socket.read_to_end(&mut received).await;
            assert!(received.starts_with(b"SSH-2.0-"));
        });
        assert_eq!(
            probe("127.0.0.1", port, Duration::from_millis(500)).await,
            Err(Failure::Timeout)
        );
        timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
    }
}
