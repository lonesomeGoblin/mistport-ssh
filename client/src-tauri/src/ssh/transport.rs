//! Identity probes close before authentication. A login uses a fresh
//! exchange pinned to the same trusted identity, including on reconnect.
use crate::profiles::HostKey;
#[cfg(any(windows, test))]
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::{
    client,
    keys::{
        Algorithm, Certificate, HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKeyOrCertificate,
    },
};
use std::{
    borrow::Cow,
    net::Shutdown,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpStream, sync::oneshot, time::timeout};

#[derive(Debug, PartialEq)]
pub(super) enum Failure {
    Network,
    Timeout,
    Handshake,
    Changed,
}

enum Verifier {
    Observe(Option<oneshot::Sender<HostKey>>),
    Pinned(HostKey),
}
impl client::Handler for Verifier {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        presented: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = presented else {
            return Ok(false);
        };
        if key.algorithm() != Algorithm::Ed25519 {
            return Ok(false);
        }
        let identity = HostKey {
            algorithm: key.algorithm().to_string(),
            fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        };
        match self {
            Self::Pinned(expected) => Ok(*expected == identity),
            Self::Observe(sender) => {
                if let Some(sender) = sender.take() {
                    let _ = sender.send(identity);
                }
                Ok(false)
            }
        }
    }
}

struct SocketGuard(std::net::TcpStream);
impl Drop for SocketGuard {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

async fn socket(host: &str, port: u16) -> Result<(TcpStream, SocketGuard), Failure> {
    let stream = TcpStream::connect((host, port))
        .await
        .map_err(|_| Failure::Network)?
        .into_std()
        .map_err(|_| Failure::Network)?;
    // A russh session runs in a separate task, so close even on cancellation.
    let guard = SocketGuard(stream.try_clone().map_err(|_| Failure::Network)?);
    Ok((
        TcpStream::from_std(stream).map_err(|_| Failure::Network)?,
        guard,
    ))
}

fn config() -> Arc<client::Config> {
    let mut config = client::Config::default();
    config.preferred.key = Cow::Borrowed(&[Algorithm::Ed25519]);
    config.preferred.host_key_certificates = Cow::Borrowed(&[]);
    config.keepalive_interval = Some(Duration::from_secs(25));
    config.keepalive_max = 3;
    config.channel_buffer_size = 32;
    Arc::new(config)
}

pub(super) async fn probe(host: &str, port: u16, limit: Duration) -> Result<HostKey, Failure> {
    timeout(limit, async {
        let (socket, _guard) = socket(host, port).await?;
        let (tx, mut rx) = oneshot::channel();
        match client::connect_stream(config(), socket, Verifier::Observe(Some(tx))).await {
            Err(russh::Error::UnknownKey) => rx.try_recv().map_err(|_| Failure::Handshake),
            _ => Err(Failure::Handshake),
        }
    })
    .await
    .map_err(|_| Failure::Timeout)?
}

pub(super) struct Link {
    handle: client::Handle<Verifier>,
    _guard: SocketGuard,
}

impl Link {
    pub(super) async fn pinned(host: &str, port: u16, key: HostKey) -> Result<Self, Failure> {
        let (stream, guard) = socket(host, port).await?;
        let handle = client::connect_stream(config(), stream, Verifier::Pinned(key))
            .await
            .map_err(|error| match error {
                russh::Error::UnknownKey => Failure::Changed,
                _ => Failure::Handshake,
            })?;
        Ok(Self {
            handle,
            _guard: guard,
        })
    }

    pub(super) async fn password(&mut self, user: &str, value: &str) -> bool {
        self.handle
            .authenticate_password(user, value)
            .await
            .is_ok_and(|result| result.success())
    }

    pub(super) async fn identity(
        &mut self,
        user: &str,
        key: PrivateKey,
        cert: Option<Certificate>,
    ) -> Result<bool, ()> {
        if key.is_encrypted() || !key.key_data().is_ed25519() {
            return Err(());
        }
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), None);
        let result = match cert {
            Some(cert) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|_| ())?
                    .as_secs();
                // Check the certificate's integrity and matching public key locally.
                // The server authorizes the issuer, principals and critical options.
                if !cert.cert_type().is_user()
                    || cert.algorithm() != Algorithm::Ed25519
                    || cert.public_key() != key.public_key().key_data()
                    || cert.signature_key().algorithm() != Algorithm::Ed25519
                    || cert.signature().algorithm() != Algorithm::Ed25519
                    || !(cert.valid_after()..cert.valid_before()).contains(&now)
                    || cert.verify_signature().is_err()
                {
                    return Err(());
                }
                self.handle.authenticate_openssh_cert(user, key, cert).await
            }
            None => self.handle.authenticate_publickey(user, key).await,
        };
        result.map(|auth| auth.success()).map_err(|_| ())
    }

    #[cfg(windows)]
    pub(super) async fn agent(&mut self, user: &str) -> Result<bool, ()> {
        let agent = AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent")
            .await
            .map_err(|_| ())?;
        self.authenticate_agent(user, agent).await
    }

    #[cfg(any(windows, test))]
    async fn authenticate_agent(
        &mut self,
        user: &str,
        mut agent: AgentClient<impl AgentStream + Unpin + Send>,
    ) -> Result<bool, ()> {
        use russh::keys::agent::AgentIdentity;
        let binding = self.handle.agent_session_binding().ok_or(())?;
        agent.bind_session(binding, false).await.map_err(|_| ())?;
        let keys = agent.request_identities().await.map_err(|_| ())?;
        // Never cycle through personal identities. An ambiguous choice requires
        // an explicit key picker before it can be supported.
        let [AgentIdentity::PublicKey { key, .. }] = keys.as_slice() else {
            return Err(());
        };
        if key.algorithm() != Algorithm::Ed25519 {
            return Err(());
        }
        let result = self
            .handle
            .authenticate_publickey_with(user, key.clone(), None, &mut agent)
            .await
            .map_err(|_| ())?;
        Ok(result.success())
    }

    pub(super) async fn session(&self) -> Result<russh::Channel<client::Msg>, russh::Error> {
        self.handle.channel_open_session().await
    }
}

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use russh::server;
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
