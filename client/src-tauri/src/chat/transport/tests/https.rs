//! A real TLS peer on loopback. Only the test client trusts its ephemeral
//! certificate. Production URL validation, DNS policy and trust are unchanged.
use super::*;
use crate::chat::{Approval, Chats, Prepare};
use crate::credentials::Secret;
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    time::Instant,
};
use tokio::sync::mpsc;
use uuid::Uuid;

const HOST: &str = "api.example.com";

#[derive(Deserialize)]
struct Ready {
    port: u16,
    cert: String,
}

struct Peer {
    child: Child,
    events: mpsc::Receiver<String>,
}

impl Drop for Peer {
    fn drop(&mut self) {
        // Also reap the fixture if an assertion failed with a request in flight.
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            if let Err(error) = self.child.kill() {
                eprintln!("HTTPS fixture shutdown failed: {error}");
            }
            if let Err(error) = self.child.wait() {
                eprintln!("HTTPS fixture wait failed: {error}");
            }
        }
    }
}

impl Peer {
    fn start() -> Self {
        let mut child = Command::new("node.exe")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../tests/https-model.mjs"
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Node.js is required for the local HTTPS test");
        let output = BufReader::new(child.stdout.take().unwrap());
        let (tx, events) = mpsc::channel(8);
        std::thread::spawn(move || {
            for line in output.lines() {
                if tx.blocking_send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        Self { child, events }
    }

    async fn next(&mut self) -> String {
        timeout(Duration::from_secs(20), self.events.recv())
            .await
            .expect("HTTPS fixture timed out")
            .expect("HTTPS fixture stopped")
    }

    async fn finish(mut self) {
        drop(self.child.stdin.take());
        assert!(
            timeout(Duration::from_secs(5), self.events.recv())
                .await
                .unwrap()
                .is_none()
        );
        assert!(self.child.wait().unwrap().success());
    }
}

impl Ready {
    async fn deliver(
        &self,
        chats: &Chats,
        approval: &Approval,
        trust: bool,
    ) -> Result<String, Fault> {
        self.deliver_with_key(chats, approval, trust, |_, _| {
            Some(Secret::synthetic(SYNTHETIC))
        })
        .await
    }

    async fn deliver_with_key(
        &self,
        chats: &Chats,
        approval: &Approval,
        trust: bool,
        read: impl FnOnce(&str, &str) -> Option<Secret>,
    ) -> Result<String, Fault> {
        chats
            .run(approval, async |payload| {
                // Resolve only the exact approved authority, even if URL preparation regresses.
                let url = Url::parse(&payload.destination).unwrap();
                let host = url.domain().unwrap().to_owned();
                assert!(matches!(host.as_str(), HOST | "other.example.com"));
                assert_eq!(url.port(), Some(self.port));
                let address = SocketAddr::from(([127, 0, 0, 1], self.port));
                let mut builder = client_builder().https_only(true).resolve(&host, address);
                if trust {
                    let cert = reqwest::Certificate::from_pem(self.cert.as_bytes()).unwrap();
                    builder = builder.tls_certs_only([cert]);
                }
                // Bound the test without changing the production 90-second deadline.
                let client = builder.timeout(Duration::from_secs(5)).build().unwrap();
                // A missing fixture key must never open a native prompt.
                let secret = read(&payload.destination, &payload.model).ok_or(Fault::Credential)?;
                assert!(!secret.should_save());
                let key = Some(secret.expose());
                let post = request(&client, url, &payload.model, &payload.prompt, key);
                exchange(post, key).await
            })
            .await
    }

    fn preview(&self, chats: &Chats, host: &str, model: &str) -> Approval {
        let preview = chats
            .prepare(
                Prepare {
                    request_id: Uuid::new_v4().to_string(),
                    provider: Provider::Api,
                    endpoint: format!("https://{host}:{}/v1", self.port),
                    model: model.into(),
                    prompt: "测试 synthetic@example.com".into(),
                },
                Instant::now(),
            )
            .unwrap();
        assert_eq!(
            preview.destination,
            format!("https://{host}:{}/v1/chat/completions", self.port)
        );
        assert_eq!(preview.model, model);
        assert!(preview.redacted);
        assert_eq!(preview.prompt, "测试 [已脱敏]");
        Approval {
            request_id: preview.request_id,
            ticket: preview.ticket,
            manual: false,
        }
    }
}

async fn verify_scoped_delivery(
    peer: &mut Peer,
    ready: &Ready,
    read: impl Fn(&str, &str) -> Option<Secret>,
) {
    let chats = Chats::default();
    let denied = ready.preview(&chats, HOST, "success");
    chats.cancel(&denied.request_id).unwrap();
    let unexpected = |_: &str, _: &str| -> Option<Secret> { panic!("unexpected credential read") };
    assert_eq!(
        ready
            .deliver_with_key(&chats, &denied, true, unexpected)
            .await,
        Err(Fault::Cancelled)
    );
    for (host, model) in [(HOST, "echo"), ("other.example.com", "success")] {
        let changed = ready.preview(&chats, host, model);
        assert_eq!(
            ready.deliver_with_key(&chats, &changed, true, &read).await,
            Err(Fault::Credential)
        );
    }
    let approved = ready.preview(&chats, HOST, "success");
    assert_eq!(
        ready.deliver_with_key(&chats, &approved, true, read).await,
        Ok("已收到".to_owned())
    );
    assert_eq!(peer.next().await, "success");
    assert_eq!(
        ready
            .deliver_with_key(&chats, &approved, true, unexpected)
            .await,
        Err(Fault::Cancelled)
    );
}

#[tokio::test]
async fn approved_delivery_reads_only_the_matching_key() {
    let mut peer = Peer::start();
    let ready: Ready = serde_json::from_str(&peer.next().await).unwrap();
    let url = format!("https://{HOST}:{}/v1/chat/completions", ready.port);
    verify_scoped_delivery(&mut peer, &ready, |destination, model| {
        (destination == url && model == "success").then(|| Secret::synthetic(SYNTHETIC))
    })
    .await;
    peer.finish().await;
}

#[cfg(feature = "hosted-vault-test")]
#[tokio::test]
async fn hosted_vault_approved_delivery() {
    use crate::credentials::Target;

    let mut peer = Peer::start();
    let ready: Ready = serde_json::from_str(&peer.next().await).unwrap();
    let url = format!("https://{HOST}:{}/v1/chat/completions", ready.port);
    let (target, cleanup) = Target::hosted_api_fixture(&url, "success", SYNTHETIC);
    verify_scoped_delivery(&mut peer, &ready, |destination, model| {
        target(destination, model).read().unwrap()
    })
    .await;
    peer.finish().await;
    drop(cleanup);
    assert!(target(&url, "success").read().unwrap().is_none());
}

#[tokio::test]
async fn approved_https_messages_reach_only_the_trusted_peer_once() {
    let mut peer = Peer::start();
    let ready: Ready = serde_json::from_str(&peer.next().await).unwrap();
    let chats = Chats::default();
    let denied = ready.preview(&chats, HOST, "success");
    chats.cancel(&denied.request_id).unwrap();
    assert_eq!(
        ready.deliver(&chats, &denied, true).await,
        Err(Fault::Cancelled)
    );

    for (host, trust) in [(HOST, false), ("other.example.com", true)] {
        let approval = ready.preview(&chats, host, "success");
        let result = ready.deliver(&chats, &approval, trust).await;
        assert_eq!(result, Err(Fault::Unavailable));
    }
    for (model, expected) in [
        ("success", Ok("已收到".to_owned())),
        ("echo", Err(Fault::Protocol)),
        ("redirect", Err(Fault::Rejected)),
    ] {
        let approval = ready.preview(&chats, HOST, model);
        assert_eq!(ready.deliver(&chats, &approval, true).await, expected);
        assert_eq!(peer.next().await, model);
        assert_eq!(
            ready.deliver(&chats, &approval, true).await,
            Err(Fault::Cancelled)
        );
    }

    let approval = ready.preview(&chats, HOST, "cancel");
    let cancel_after_receipt = async {
        assert_eq!(peer.next().await, "cancel");
        chats.cancel(&approval.request_id).unwrap();
    };
    let (result, ()) = tokio::join!(ready.deliver(&chats, &approval, true), cancel_after_receipt);
    assert_eq!(result, Err(Fault::Cancelled));
    assert_eq!(peer.next().await, "cancel-closed");

    let approval = ready.preview(&chats, HOST, "timeout");
    assert_eq!(
        ready.deliver(&chats, &approval, true).await,
        Err(Fault::Timeout)
    );
    assert_eq!(peer.next().await, "timeout");
    assert_eq!(peer.next().await, "timeout-closed");
    peer.finish().await;
}
