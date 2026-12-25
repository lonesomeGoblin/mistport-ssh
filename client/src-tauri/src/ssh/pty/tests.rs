use super::*;
use crate::{credentials::Secret, profiles::HostKey};
use russh::{
    ChannelId, ChannelMsg,
    keys::{Algorithm, HashAlg, PrivateKey},
    server,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::net::TcpListener;

struct Echo {
    password: String,
    attempts: Arc<AtomicUsize>,
    shell: bool,
}
impl server::Handler for Echo {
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
    async fn channel_open_session(
        &mut self,
        _: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }
    async fn pty_request(
        &mut self,
        id: ChannelId,
        term: &str,
        cols: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &[(russh::Pty, u32)],
        s: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if term == "xterm-256color" && cols > 0 && rows > 0 {
            s.channel_success(id)
        } else {
            s.channel_failure(id)
        }
    }
    async fn shell_request(
        &mut self,
        id: ChannelId,
        s: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if self.shell {
            s.channel_success(id)
        } else {
            s.channel_failure(id)
        }
    }
    async fn window_change_request(
        &mut self,
        id: ChannelId,
        cols: u32,
        rows: u32,
        _: u32,
        _: u32,
        s: &mut server::Session,
    ) -> Result<(), Self::Error> {
        s.data(id, format!("{cols}x{rows}"))
    }
    async fn data(
        &mut self,
        id: ChannelId,
        data: &[u8],
        s: &mut server::Session,
    ) -> Result<(), Self::Error> {
        s.data(id, data.to_vec())
    }
}

struct Lab {
    port: u16,
    key: HostKey,
    password: Secret,
    attempts: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}
async fn lab(shell: bool) -> Lab {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let private = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
    let key = HostKey {
        algorithm: "ssh-ed25519".into(),
        fingerprint: private
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string(),
    };
    let attempts = Arc::new(AtomicUsize::new(0));
    let secret = Secret::synthetic(&Uuid::new_v4().to_string());
    let echo = Echo {
        password: secret.expose().to_owned(),
        attempts: attempts.clone(),
        shell,
    };
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut config = server::Config::default();
        config.auth_rejection_time = Duration::from_millis(2);
        config.keys.push(private);
        let (_handle, session) = server::start_stream(Arc::new(config), socket, echo)
            .await
            .unwrap();
        let _ = session.await;
    });
    Lab {
        port,
        key,
        password: secret,
        attempts,
        task,
    }
}
async fn dial(lab: &Lab) -> Link {
    timeout(
        Duration::from_secs(4),
        Link::pinned("127.0.0.1", lab.port, lab.key.clone()),
    )
    .await
    .unwrap()
    .unwrap()
}
async fn receive(output: &mut ChannelReadHalf) -> Vec<u8> {
    timeout(Duration::from_secs(3), async {
        loop {
            match output.wait().await {
                Some(ChannelMsg::Data { data }) => return data.to_vec(),
                Some(ChannelMsg::WindowAdjusted { .. }) => continue,
                _ => panic!("unexpected terminal response"),
            }
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn login_rechecks_identity_and_refuses_bad_credentials() {
    let mut changed = lab(true).await;
    changed.key.fingerprint = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519)
        .unwrap()
        .public_key()
        .fingerprint(HashAlg::Sha256)
        .to_string();
    assert!(matches!(
        Link::pinned("127.0.0.1", changed.port, changed.key).await,
        Err(super::super::transport::Failure::Changed)
    ));
    assert_eq!(changed.attempts.load(Ordering::SeqCst), 0);
    timeout(Duration::from_secs(3), changed.task)
        .await
        .unwrap()
        .unwrap();
    let server = lab(true).await;
    let mut link = dial(&server).await;
    assert!(!link.password("tester", &Uuid::new_v4().to_string()).await);
    assert_eq!(server.attempts.load(Ordering::SeqCst), 1);
    drop(link);
    timeout(Duration::from_secs(3), server.task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn refuses_a_channel_without_shell_confirmation() {
    let server = lab(false).await;
    let mut link = dial(&server).await;
    assert!(link.password("tester", server.password.expose()).await);
    let sessions = Sessions::default();
    assert!(sessions.start("lab".into(), link).await.is_err());
    assert!(sessions.available("lab"));
    timeout(Duration::from_secs(3), server.task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn real_channels_preserve_utf8_window_size_and_ownership() {
    let server = lab(true).await;
    let mut link = dial(&server).await;
    assert!(link.password("tester", server.password.expose()).await);
    let sessions = Sessions::default();
    let a = sessions.start("lab".into(), link).await.unwrap();
    assert!(!sessions.available("lab"));
    let b = sessions.add(a.session_id.clone()).await.unwrap();
    assert_ne!(a.terminal_id, b.terminal_id);
    let wrong = Address {
        terminal_id: a.terminal_id.clone(),
        session_id: Uuid::new_v4().to_string(),
    };
    assert!(sessions.with(&wrong, |_| Some(())).is_err());
    let (wa, mut ra) = sessions
        .with(&a, |t| Some((t.input.clone(), t.output.take()?)))
        .unwrap();
    let (wb, mut rb) = sessions
        .with(&b, |t| Some((t.input.clone(), t.output.take()?)))
        .unwrap();
    let unused = sessions.add(a.session_id.clone()).await.unwrap();
    assert!(sessions.take(&a, true).is_none());
    sessions.take(&unused, true).unwrap().close().await.unwrap();
    assert!(sessions.with(&unused, |_| Some(())).is_err());
    wa.data_bytes("雾港").await.unwrap();
    wb.window_change(91, 34, 0, 0).await.unwrap();
    assert_eq!(receive(&mut rb).await, b"91x34");
    assert_eq!(receive(&mut ra).await, "雾港".as_bytes());
    sessions.remove(&a).unwrap().close().await.unwrap();
    assert!(sessions.with(&a, |_| Some(())).is_err());
    wb.data_bytes("第二个标签").await.unwrap();
    assert_eq!(receive(&mut rb).await, "第二个标签".as_bytes());
    sessions.clear();
    assert!(sessions.available("lab"));
    timeout(Duration::from_secs(3), server.task)
        .await
        .unwrap()
        .unwrap();
}

#[test]
fn transfer_identity_ignores_display_edits_but_tracks_credentials_and_destinations() {
    let mut profile = crate::profiles::Profile {
        id: Uuid::new_v4().to_string(),
        version: 1,
        name: "lab".into(),
        group: String::new(),
        host: "127.0.0.1".into(),
        port: "22".into(),
        user: "tester".into(),
        auth: "key".into(),
        key: "ref-a".into(),
        jump: String::new(),
        tags: String::new(),
        cert: String::new(),
        favorite: false,
        used: String::new(),
        order: 1,
    };
    let initial = Endpoint::from(&profile);
    profile.version += 1;
    profile.favorite = true;
    profile.name = "edited".into();
    assert!(initial == Endpoint::from(&profile));
    for change in ["user", "host", "port", "key", "cert", "auth"] {
        let mut other = profile.clone();
        match change {
            "user" => other.user.push('x'),
            "host" => other.host.push('x'),
            "port" => other.port.push('2'),
            "key" => other.key.push('x'),
            "cert" => other.cert.push('x'),
            _ => other.auth = "agent".into(),
        }
        assert!(initial != Endpoint::from(&other));
    }
}

#[tokio::test]
async fn dedicated_channels_require_a_claimed_session_and_cancel_waiters() {
    let server = lab(true).await;
    let mut link = dial(&server).await;
    assert!(link.password("tester", server.password.expose()).await);
    let sessions = Sessions::default();
    let address = sessions.start("lab".into(), link).await.unwrap();
    let id = &address.session_id;
    assert!(sessions.reserve(id, Purpose::Browse).await.is_err());
    {
        let mut pool = sessions.0.lock().unwrap();
        let session = pool.get_mut(id).unwrap();
        session.identity = Some(SessionIdentity {
            endpoints: vec![],
            keys: session.link.pinned_keys.clone(),
        });
    }
    assert!(sessions.identity(id).is_none());
    assert!(sessions.reserve(id, Purpose::Transfer).await.is_err());
    let _output = sessions.with(&address, |t| t.output.take()).unwrap();
    assert!(sessions.identity(id).is_some());
    let a = sessions.reserve(id, Purpose::Transfer).await.unwrap();
    let b = sessions.reserve(id, Purpose::Transfer).await.unwrap();
    let mut file = sessions.reserve(id, Purpose::Browse).await.unwrap();
    assert!(sessions.reserve(id, Purpose::Browse).await.is_err());
    let monitor = sessions.reserve(id, Purpose::Monitor).await.unwrap();
    let next = sessions.reserve(id, Purpose::Transfer);
    tokio::pin!(next);
    assert!(timeout(Duration::from_millis(30), &mut next).await.is_err());
    sessions.clear();
    assert!(
        timeout(Duration::from_secs(1), &mut next)
            .await
            .unwrap()
            .is_err()
    );
    assert!(file.stop.changed().await.is_err());
    assert!(sessions.identity(id).is_none());
    drop((a, b, file, monitor));
    timeout(Duration::from_secs(3), server.task)
        .await
        .unwrap()
        .unwrap();
}
