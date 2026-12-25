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
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    sync::oneshot,
    time::timeout,
};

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
impl SocketGuard {
    fn close(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

impl Drop for SocketGuard {
    fn drop(&mut self) {
        self.close();
    }
}

// A borrowed probe can be cancelled after russh spawns a key-exchange task.
// Wake that task even if the caller still holds the gateway while unwinding.
struct PendingProbe<'a>(Option<&'a SocketGuard>);
impl Drop for PendingProbe<'_> {
    fn drop(&mut self) {
        if let Some(guard) = self.0 {
            guard.close();
        }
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

async fn observe(
    stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
) -> Result<HostKey, Failure> {
    let (tx, mut rx) = oneshot::channel();
    match client::connect_stream(config(), stream, Verifier::Observe(Some(tx))).await {
        Err(russh::Error::UnknownKey) => rx.try_recv().map_err(|_| Failure::Handshake),
        _ => Err(Failure::Handshake),
    }
}

pub(super) async fn probe(host: &str, port: u16, limit: Duration) -> Result<HostKey, Failure> {
    timeout(limit, async {
        let (stream, _guard) = socket(host, port).await?;
        observe(stream).await
    })
    .await
    .map_err(|_| Failure::Timeout)?
}

pub(super) struct Link {
    handle: client::Handle<Verifier>,
    guard: SocketGuard,
    // Keep the authenticated outer session alive for the lifetime of the inner one.
    gateway: Option<Box<client::Handle<Verifier>>>,
    authenticated: bool,
    pub(super) pinned_keys: Vec<HostKey>,
}

impl Link {
    async fn open(
        stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
        key: HostKey,
        guard: SocketGuard,
        gateway: Option<Box<client::Handle<Verifier>>>,
    ) -> Result<Self, Failure> {
        let handle = client::connect_stream(config(), stream, Verifier::Pinned(key.clone()))
            .await
            .map_err(|error| match error {
                russh::Error::UnknownKey => Failure::Changed,
                _ => Failure::Handshake,
            })?;
        Ok(Self {
            handle,
            guard,
            gateway,
            authenticated: false,
            pinned_keys: vec![key],
        })
    }

    pub(super) async fn pinned(host: &str, port: u16, key: HostKey) -> Result<Self, Failure> {
        let (stream, guard) = socket(host, port).await?;
        Self::open(stream, key, guard, None).await
    }

    async fn tunnel(
        &self,
        host: &str,
        port: u16,
    ) -> Result<russh::ChannelStream<client::Msg>, Failure> {
        if !self.authenticated || self.gateway.is_some() {
            return Err(Failure::Handshake);
        }
        // Only the gateway resolves the target. No local fallback or agent forwarding.
        self.handle
            .channel_open_direct_tcpip(host, port.into(), "127.0.0.1", 0)
            .await
            .map(russh::Channel::into_stream)
            .map_err(|_| Failure::Network)
    }

    pub(super) async fn probe_via(
        &self,
        host: &str,
        port: u16,
        limit: Duration,
    ) -> Result<HostKey, Failure> {
        let mut pending = PendingProbe(Some(&self.guard));
        let result = timeout(limit, async {
            let stream = self.tunnel(host, port).await?;
            observe(stream).await
        })
        .await
        .map_err(|_| Failure::Timeout)?;
        pending.0 = None;
        result
    }

    pub(super) async fn pinned_via(
        self,
        host: &str,
        port: u16,
        key: HostKey,
    ) -> Result<Self, Failure> {
        let stream = self.tunnel(host, port).await?;
        let mut target = Self::open(stream, key, self.guard, Some(Box::new(self.handle))).await?;
        target.pinned_keys.extend(self.pinned_keys);
        Ok(target)
    }

    fn finish_auth(&mut self, result: client::AuthResult) -> bool {
        self.authenticated = result.success();
        self.authenticated
    }

    pub(super) async fn password(&mut self, user: &str, value: &str) -> bool {
        self.handle
            .authenticate_password(user, value)
            .await
            .is_ok_and(|result| self.finish_auth(result))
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
        result.map(|auth| self.finish_auth(auth)).map_err(|_| ())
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
        agent: AgentClient<impl AgentStream + Unpin + Send>,
    ) -> Result<bool, ()> {
        use russh::keys::agent::AgentIdentity;
        let binding = self.handle.agent_session_binding().ok_or(())?;
        let mut agent = bind_agent(agent.into_inner(), binding).await?;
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
        Ok(self.finish_auth(result))
    }

    pub(super) async fn session(&self) -> Result<russh::Channel<client::Msg>, russh::Error> {
        self.handle.channel_open_session().await
    }
}

#[cfg(any(windows, test))]
async fn bind_agent<S: AgentStream + Unpin>(
    mut pipe: S,
    binding: &russh::keys::agent::AgentSessionBinding,
) -> Result<AgentClient<S>, ()> {
    use russh::keys::ssh_encoding::Encode;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const EXTENSION: u8 = 27;
    const SUCCESS: u8 = 6;
    let mut request = vec![0, 0, 0, 0, EXTENSION];
    "session-bind@openssh.com"
        .encode(&mut request)
        .map_err(|_| ())?;
    binding.host_key().encode(&mut request).map_err(|_| ())?;
    binding.session_id()[..]
        .encode(&mut request)
        .map_err(|_| ())?;
    binding.signature().encode(&mut request).map_err(|_| ())?;
    request.push(0); // Direct authentication only.
    let size = u32::try_from(request.len() - 4).map_err(|_| ())?;
    request[..4].copy_from_slice(&size.to_be_bytes());
    pipe.write_all(&request).await.map_err(|_| ())?;
    pipe.flush().await.map_err(|_| ())?;

    // Win32-OpenSSH process_extension can wrap the status in a second
    // length prefix. Require an exact success frame before reusing this pipe.
    match pipe.read_u32().await.map_err(|_| ())? {
        1 => {}
        5 if pipe.read_u32().await.map_err(|_| ())? == 1 => {}
        _ => return Err(()),
    }
    if pipe.read_u8().await.map_err(|_| ())? != SUCCESS {
        return Err(());
    }
    Ok(AgentClient::connect(pipe))
}

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod jump_tests;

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
