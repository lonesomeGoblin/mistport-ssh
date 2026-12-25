//! Only the fixed test name can reach the ephemeral target listener.
//! Both SSH servers use independent, runtime-generated keys and credentials.
use super::*;
use russh::{Channel, ChannelOpenFailure, server};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use tokio::{
    io::{self, AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};
use uuid::Uuid;

const LOCAL: &str = "127.0.0.1";
const TARGET: &str = "target.example.invalid";
const LIMIT: Duration = Duration::from_secs(5);

fn key() -> PrivateKey {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap()
}

fn pin(host: &PrivateKey) -> HostKey {
    HostKey {
        algorithm: "ssh-ed25519".into(),
        fingerprint: host.public_key().fingerprint(HashAlg::Sha256).to_string(),
    }
}

struct Route {
    port: u16,
    requests: mpsc::Sender<(String, u32)>,
    relays: mpsc::Sender<JoinHandle<()>>,
}

struct Service {
    password: String,
    route: Option<Route>,
    attempts: Arc<AtomicUsize>,
}

impl server::Handler for Service {
    type Error = russh::Error;

    async fn auth_password(
        &mut self,
        user: &str,
        password: &str,
    ) -> Result<server::Auth, Self::Error> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        if user == "tester" && password == self.password {
            Ok(server::Auth::Accept)
        } else {
            Ok(server::Auth::reject())
        }
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<server::Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        let Some(route) = &self.route else {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        };
        route.requests.send((host.to_owned(), port)).unwrap();
        if host != TARGET || port != u32::from(route.port) {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        }
        let mut target = TcpStream::connect((LOCAL, route.port)).await.unwrap();
        reply.accept().await;
        route
            .relays
            .send(tokio::spawn(async move {
                let _ = io::copy_bidirectional(&mut channel.into_stream(), &mut target).await;
            }))
            .unwrap();
        Ok(())
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if self.route.is_none() {
            reply.accept().await;
        } else {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
        }
        Ok(())
    }
}

async fn serve(listener: Arc<TcpListener>, host: PrivateKey, service: Service) {
    let (stream, _) = listener.accept().await.unwrap();
    let mut config = server::Config::default();
    config.keys.push(host);
    let (_handle, session) = server::start_stream(Arc::new(config), stream, service)
        .await
        .unwrap();
    let _ = session.await;
}

struct Lab {
    target: Arc<TcpListener>,
    port: u16,
    password: String,
    attempts: Arc<AtomicUsize>,
    gateway: JoinHandle<()>,
    requests: mpsc::Receiver<(String, u32)>,
    relays: mpsc::Receiver<JoinHandle<()>>,
}

async fn lab() -> (Lab, Link) {
    let target = Arc::new(TcpListener::bind((LOCAL, 0)).await.unwrap());
    let port = target.local_addr().unwrap().port();
    let listener = Arc::new(TcpListener::bind((LOCAL, 0)).await.unwrap());
    let address = listener.local_addr().unwrap();
    let host = key();
    let gateway_pin = pin(&host);
    let password = Uuid::new_v4().to_string();
    let (requests, observed) = mpsc::channel();
    let (relays, tasks) = mpsc::channel();
    let service = Service {
        password: password.clone(),
        route: Some(Route {
            port,
            requests,
            relays,
        }),
        attempts: Arc::default(),
    };
    let gateway = tokio::spawn(serve(listener, host, service));
    let mut link = Link::pinned(LOCAL, address.port(), gateway_pin)
        .await
        .unwrap();
    assert_eq!(
        link.probe_via(TARGET, port, LIMIT).await,
        Err(Failure::Handshake)
    );
    assert!(link.password("tester", &password).await);
    (
        Lab {
            target,
            port,
            password: Uuid::new_v4().to_string(),
            attempts: Arc::default(),
            gateway,
            requests: observed,
            relays: tasks,
        },
        link,
    )
}

impl Lab {
    fn serve_target(&self, host: PrivateKey) -> JoinHandle<()> {
        let service = Service {
            password: self.password.clone(),
            route: None,
            attempts: self.attempts.clone(),
        };
        tokio::spawn(serve(self.target.clone(), host, service))
    }

    fn stall(&self) -> JoinHandle<()> {
        let listener = self.target.clone();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            stream.write_all(b"SSH-2.0-Test\r\n").await.unwrap();
            let mut request = Vec::new();
            let _ = stream.read_to_end(&mut request).await;
            assert!(request.starts_with(b"SSH-2.0-"));
        })
    }

    async fn closed(self, host: &str, channels: usize) {
        self.gateway.await.unwrap();
        let requests = self.requests.try_iter().collect::<Vec<_>>();
        assert_eq!(
            requests,
            vec![(host.to_owned(), self.port.into()); channels]
        );
        let relays = self.relays.try_iter().collect::<Vec<_>>();
        assert_eq!(relays.len(), if host == TARGET { channels } else { 0 });
        for task in relays {
            task.await.unwrap();
        }
    }
}

#[tokio::test]
async fn verified_single_hop_supports_sessions_and_rejects_nesting() {
    timeout(LIMIT, async {
        let (lab, gateway) = lab().await;
        let host = key();
        let probe = lab.serve_target(host.clone());
        let observed = gateway.probe_via(TARGET, lab.port, LIMIT).await.unwrap();
        assert_eq!(observed, pin(&host));
        probe.await.unwrap();
        assert_eq!(lab.attempts.load(Ordering::SeqCst), 0);

        let target = lab.serve_target(host);
        let mut link = gateway
            .pinned_via(TARGET, lab.port, observed)
            .await
            .unwrap();
        assert!(link.password("tester", &lab.password).await);
        assert_eq!(lab.attempts.load(Ordering::SeqCst), 1);
        assert_eq!(
            link.probe_via(TARGET, lab.port, LIMIT).await,
            Err(Failure::Handshake)
        );
        let channel = link.session().await.unwrap();
        channel.close().await.unwrap();
        drop(channel);
        drop(link);
        target.await.unwrap();
        lab.closed(TARGET, 2).await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn rotated_target_key_blocks_login_and_closes_the_gateway() {
    timeout(LIMIT, async {
        let (lab, gateway) = lab().await;
        let probe = lab.serve_target(key());
        let observed = gateway.probe_via(TARGET, lab.port, LIMIT).await.unwrap();
        probe.await.unwrap();
        let replacement = lab.serve_target(key());
        assert!(matches!(
            gateway.pinned_via(TARGET, lab.port, observed).await,
            Err(Failure::Changed)
        ));
        replacement.await.unwrap();
        assert_eq!(lab.attempts.load(Ordering::SeqCst), 0);
        lab.closed(TARGET, 2).await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn refused_forward_never_contacts_a_reachable_target_directly() {
    timeout(LIMIT, async {
        let (lab, gateway) = lab().await;
        // The gateway rejects literal IPs even though the local socket is listening.
        assert_eq!(
            gateway.probe_via(LOCAL, lab.port, LIMIT).await,
            Err(Failure::Network)
        );
        assert!(matches!(
            gateway.pinned_via(LOCAL, lab.port, pin(&key())).await,
            Err(Failure::Network)
        ));
        assert!(
            timeout(Duration::from_millis(100), lab.target.accept())
                .await
                .is_err()
        );
        lab.closed(LOCAL, 2).await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn stalled_probe_closes_even_while_the_borrowed_gateway_is_held() {
    timeout(LIMIT, async {
        let (lab, gateway) = lab().await;
        let target = lab.stall();
        assert_eq!(
            gateway
                .probe_via(TARGET, lab.port, Duration::from_millis(500))
                .await,
            Err(Failure::Timeout)
        );
        target.await.unwrap();
        lab.closed(TARGET, 1).await;
        drop(gateway);
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn dropping_pinned_handshake_closes_both_connections() {
    timeout(LIMIT, async {
        let (lab, gateway) = lab().await;
        let target = lab.stall();
        assert!(
            timeout(
                Duration::from_millis(500),
                gateway.pinned_via(TARGET, lab.port, pin(&key()))
            )
            .await
            .is_err()
        );
        target.await.unwrap();
        lab.closed(TARGET, 1).await;
    })
    .await
    .unwrap();
}
