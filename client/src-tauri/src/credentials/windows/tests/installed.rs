//! Real installed WebView, Windows vault and loopback SSH. Nothing in this
//! fixture interprets terminal data or starts an operating-system shell.
use super::{Cleanup, Secret, Target, require_disposable_runner};
use crate::profiles::{HostKey, Profile, ProfileStore};
use russh::{
    ChannelId,
    keys::{Algorithm, HashAlg, PrivateKey},
    server,
};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::{net::TcpListener, time::timeout};

#[derive(Default)]
struct Events {
    attempts: AtomicUsize,
    verified: AtomicUsize,
    shells: AtomicUsize,
    clipboard: std::sync::Mutex<Clipboard>,
}

const DIALOGUE: [(&str, &str); 3] = [
    ("雾港", "\x1b[?2004h剪贴板验证"),
    ("\x1b[200~剪贴板验证\x1b[201~", "\r\n第二行"),
    ("z", "\r\n验证完成"),
];

// SSH can split UTF-8 and paste delimiters anywhere. Never log or echo
// received bytes. Only the fixed replies below can reach the WebView.
#[derive(Default)]
struct Clipboard {
    step: usize,
    offset: usize,
}

impl Clipboard {
    fn receive(&mut self, bytes: &[u8]) -> Result<Option<&'static str>, ()> {
        let &(expected, reply) = DIALOGUE.get(self.step).ok_or(())?;
        if !expected.as_bytes()[self.offset..].starts_with(bytes) {
            return Err(());
        }
        self.offset += bytes.len();
        if self.offset < expected.len() {
            return Ok(None);
        }
        self.step += 1;
        self.offset = 0;
        Ok(Some(reply))
    }
}

#[test]
fn clipboard_protocol_checks_boundaries_and_rejects_extra_input() {
    let mut clipboard = Clipboard::default();
    assert!(clipboard.receive(b"z").is_err());
    for (input, reply) in DIALOGUE {
        for (index, byte) in input.bytes().enumerate() {
            let received = clipboard.receive(&[byte]).unwrap();
            assert_eq!(received, (index + 1 == input.len()).then_some(reply));
        }
    }
    assert!(clipboard.receive(b"z").is_err());
    let mut clipboard = Clipboard::default();
    assert!(clipboard.receive("雾港\r".as_bytes()).is_err());
    assert!(clipboard.receive("雾港".as_bytes()).unwrap().is_some());
    assert!(clipboard.receive("剪贴板验证".as_bytes()).is_err());
    assert!(
        clipboard
            .receive(DIALOGUE[1].0.as_bytes())
            .unwrap()
            .is_some()
    );
    assert!(clipboard.receive(b"\x1b[200~").is_err());
}

enum Reply {
    Accept,
    Reject,
    Late,
}

struct Peer {
    events: Arc<Events>,
    login: Option<(Arc<Secret>, Reply)>,
    pty: Option<ChannelId>,
    clipboard_channel: Option<ChannelId>,
}

impl server::Handler for Peer {
    type Error = russh::Error;

    async fn auth_password(
        &mut self,
        user: &str,
        password: &str,
    ) -> Result<server::Auth, Self::Error> {
        self.events.attempts.fetch_add(1, SeqCst);
        let Some((expected, reply)) = self.login.take() else {
            return Ok(server::Auth::reject());
        };
        if user != "tester" || expected.expose() != password {
            return Ok(server::Auth::reject());
        }
        self.events.verified.fetch_add(1, SeqCst);
        match reply {
            Reply::Accept => Ok(server::Auth::Accept),
            Reply::Reject => Ok(server::Auth::reject()),
            Reply::Late => {
                // The installed client's authentication deadline is 20 seconds.
                tokio::time::sleep(Duration::from_secs(25)).await;
                Ok(server::Auth::Accept)
            }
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
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if term != "xterm-256color" || cols == 0 || rows == 0 || self.pty.is_some() {
            return session.channel_failure(id);
        }
        self.pty = Some(id);
        session.channel_success(id)
    }

    async fn shell_request(
        &mut self,
        id: ChannelId,
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if self.pty.take() != Some(id) {
            return session.channel_failure(id);
        }
        if self.events.shells.fetch_add(1, SeqCst) == 0 {
            self.clipboard_channel = Some(id);
        }
        session.channel_success(id)
    }

    async fn data(
        &mut self,
        id: ChannelId,
        bytes: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        let mut clipboard = self.events.clipboard.lock().unwrap();
        assert!(self.clipboard_channel == Some(id));
        if let Some(reply) = clipboard.receive(bytes).expect("unexpected terminal input") {
            session.data(id, reply)?;
        }
        Ok(())
    }
}

fn identity() -> (Arc<server::Config>, HostKey) {
    let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
    let fingerprint = key.public_key().fingerprint(HashAlg::Sha256).to_string();
    let mut config = server::Config::default();
    config.keys.push(key);
    (
        Arc::new(config),
        HostKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint,
        },
    )
}

fn change_installation(action: &str) {
    let result = Command::new("pwsh.exe")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-File",
            "../tests/installed-package.ps1",
            "-Action",
            action,
        ])
        .status()
        .unwrap();
    assert!(result.success(), "package transition failed: {action}");
}

fn exercise(stage: &str, port: u16, key: &HostKey, previous: Option<&HostKey>, after: i64) {
    let mut ui = Command::new("pwsh.exe");
    ui.current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-File",
            "../tests/installed-startup.ps1",
            "-Stage",
            stage,
        ])
        .arg("-Port")
        .arg(port.to_string())
        .arg("-Fingerprint")
        .arg(&key.fingerprint)
        .arg("-After")
        .arg(after.to_string());
    if let Some(previous) = previous {
        ui.arg("-Previous").arg(&previous.fingerprint);
    }
    assert!(
        ui.status().unwrap().success(),
        "installed UI failed during {stage}"
    );
}

fn inventory(path: &Path, port: u16, key: &HostKey) -> Profile {
    assert!(path.is_file() && !path.is_symlink());
    let db = ProfileStore::open(path).unwrap();
    let rows = db.list().unwrap();
    let [offline, host] = rows.as_slice() else {
        panic!("unexpected inventory")
    };
    assert!(
        offline.name == "Mistport restart"
            && offline.host == "restart.example.invalid"
            && offline.user == "fixture"
            && offline.port == "22"
            && offline.order == 0
    );
    assert!(
        host.name == "Mistport loopback"
            && host.host == "127.0.0.1"
            && host.user == "tester"
            && host.port == port.to_string()
            && host.auth == "password"
            && host.jump.is_empty()
    );
    assert!(db.trusted(host).unwrap().as_ref() == Some(key));
    host.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hosted_installed_login() {
    require_disposable_runner();
    assert!(env::var("MISTPORT_PACKAGE_RUNNER").as_deref() == Ok("github-hosted"));
    let path = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap())
        .join("io.github.lonesomegoblin.mistport-ssh/profiles.sqlite3");
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (original, key) = identity();
    let (changed, rotated) = identity();
    let events = Arc::new(Events::default());
    let password = Arc::new(Secret::synthetic(&uuid::Uuid::new_v4().to_string()));
    let service = tokio::spawn({
        let events = events.clone();
        let password = password.clone();
        async move {
            // No probe, including the final rotation, can authenticate.
            let exchanges = [
                (&original, None), // first trust
                (&original, None),
                (&original, Some(Reply::Accept)), // baseline
                (&original, None),
                (&original, Some(Reply::Reject)), // upgrade
                (&original, None),
                (&original, Some(Reply::Late)),
                (&original, None),
                (&original, Some(Reply::Accept)), // retry
                (&original, None),
                (&original, Some(Reply::Accept)), // rollback
                (&changed, None),
            ];
            for (config, login) in exchanges {
                let (socket, _) = listener.accept().await.unwrap();
                let peer = Peer {
                    events: events.clone(),
                    login: login.map(|reply| (password.clone(), reply)),
                    pty: None,
                    clipboard_channel: None,
                };
                let (_handle, session) = server::start_stream(config.clone(), socket, peer)
                    .await
                    .unwrap();
                // Probes reject key exchange by design, and exit can close TCP abruptly.
                let _ = timeout(Duration::from_secs(60), session).await.unwrap();
            }
        }
    });

    exercise("Trust", port, &key, None, 0);
    assert_eq!(events.attempts.load(SeqCst), 0);
    let host = inventory(&path, port, &key);
    assert_eq!(host.order, 0);

    // Seed only the newly created release binding. Even a broken binding
    // builder must distinguish the random profile ID and the ephemeral key.
    let target = Target::new(&host, &key, None, false).unwrap();
    let mut other = host.clone();
    other.id = uuid::Uuid::new_v4().simple().to_string();
    assert!(target.name != Target::new(&other, &key, None, false).unwrap().name);
    assert!(target.name != Target::new(&host, &rotated, None, false).unwrap().name);
    let mut cleanup = Cleanup::for_empty(&target);
    target.write(&password).unwrap();
    cleanup.must_exist = true;
    assert!(target.read().unwrap().unwrap().expose() == password.expose());

    let mut connected = host;
    let mut attempts = 0;
    for (index, action) in [None, Some("Upgrade"), Some("Rollback")]
        .into_iter()
        .enumerate()
    {
        if let Some(action) = action {
            change_installation(action);
            assert!(inventory(&path, port, &key) == connected);
            assert!(target.read().unwrap().unwrap().expose() == password.expose());
        }
        if action == Some("Upgrade") {
            // The right password must reach the pinned peer. A missing vault entry
            // or an unrelated network failure cannot stand in for server refusal.
            let before = std::fs::read(&path).unwrap();
            for stage in ["Rejected", "TimedOut"] {
                exercise(stage, port, &key, None, connected.order);
                attempts += 1;
                assert_eq!(events.attempts.load(SeqCst), attempts);
                assert_eq!(events.verified.load(SeqCst), attempts);
                assert_eq!(events.shells.load(SeqCst), index);
                assert!(std::fs::read(&path).unwrap() == before);
                assert!(inventory(&path, port, &key) == connected);
                assert!(target.read().unwrap().unwrap().expose() == password.expose());
            }
        }
        exercise("Login", port, &key, None, connected.order);
        attempts += 1;
        assert_eq!(events.attempts.load(SeqCst), attempts);
        assert_eq!(events.shells.load(SeqCst), index + 1);
        let updated = inventory(&path, port, &key);
        assert!(updated.order > connected.order);
        connected.order = updated.order;
        assert!(updated == connected);
    }

    exercise("Changed", port, &rotated, Some(&key), 0);
    timeout(Duration::from_secs(10), service)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(events.attempts.load(SeqCst), 5);
    assert_eq!(events.verified.load(SeqCst), 5);
    assert_eq!(events.shells.load(SeqCst), 3);
    assert_eq!(events.clipboard.lock().unwrap().step, DIALOGUE.len());
    assert!(inventory(&path, port, &key) == connected);
    let bytes = std::fs::read(path).unwrap();
    assert!(
        !bytes
            .windows(password.expose().len())
            .any(|chunk| chunk == password.expose().as_bytes())
    );
    assert!(target.read().unwrap().unwrap().expose() == password.expose());
    drop(cleanup);
    assert!(target.read().unwrap().is_none());
}
