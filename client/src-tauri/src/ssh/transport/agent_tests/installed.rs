//! Real installed WebView and a single, temporary identity in the hosted Agent.
use super::*;
use crate::profiles::{Profile, ProfileStore};
use std::{env, path::PathBuf, process::Command};

fn inventory() -> Vec<(Profile, Option<HostKey>)> {
    let path = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap())
        .join("io.github.lonesomegoblin.mistport-ssh/profiles.sqlite3");
    assert!(path.is_file() && !path.is_symlink());
    let db = ProfileStore::open(&path).unwrap();
    db.list()
        .unwrap()
        .into_iter()
        .map(|host| {
            let trust = db.trusted(&host).unwrap();
            (host, trust)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hosted_agent_desktop() {
    for name in ["MISTPORT_PACKAGE_RUNNER", "MISTPORT_VAULT_RUNNER"] {
        assert!(env::var(name).as_deref() == Ok("github-hosted"));
    }
    with_hosted_identity(exercise).await;
}

async fn exercise(expected: PublicKey) {
    let before = inventory();
    let [(offline, None), (password, Some(_))] = before.as_slice() else {
        panic!("expected offline and password profiles");
    };
    assert!(offline.order == 0 && password.auth == "password" && password.order > 0);
    let mut listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    if listener.local_addr().unwrap().port().to_string() == password.port {
        listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    }
    let port = listener.local_addr().unwrap().port();
    let (pin, server) = desktop_peer(listener, expected);
    let mut ui = Command::new("pwsh.exe");
    ui.current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-File",
            "../tests/installed-startup.ps1",
            "-Stage",
            "Agent",
            "-Port",
        ])
        .arg(port.to_string())
        .arg("-Fingerprint")
        .arg(&pin.fingerprint);
    // Keep both runtime workers available to run the peer during UI waits.
    let status = tokio::task::spawn_blocking(move || ui.status())
        .await
        .unwrap()
        .unwrap();
    assert!(status.success(), "installed Agent UI failed");
    timeout(Duration::from_secs(10), server)
        .await
        .unwrap()
        .unwrap();
    let mut after = inventory();
    let (added, trust) = after.pop().unwrap();
    assert!(after == before);
    assert!(
        added.name == "Mistport Agent"
            && added.host == "127.0.0.1"
            && added.port == port.to_string()
            && added.user == "tester"
            && added.auth == "agent"
            && added.jump.is_empty()
            && added.order > 0
            && trust == Some(pin)
    );
}
