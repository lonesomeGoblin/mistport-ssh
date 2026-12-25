//! The agent end of the duplex stream sees only runtime-generated test keys.
//! It can sign only the exact login request for this loopback exchange.
use super::*;
use russh::{
    keys::{
        PrivateKey, PublicKey,
        agent::AgentSessionBinding,
        signature::{self, Signer},
        ssh_encoding::Encode,
        ssh_key::Signature,
    },
    server,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::{
    io::{self, AsyncReadExt, AsyncWriteExt, DuplexStream},
    net::TcpListener,
};

fn key() -> PrivateKey {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap()
}

struct Login {
    expected: PublicKey,
    offered: Arc<AtomicBool>,
}

impl server::Handler for Login {
    type Error = russh::Error;

    async fn auth_publickey_offered(
        &mut self,
        _: &str,
        _: server::PublicKeyOffer<'_>,
    ) -> Result<server::Auth, Self::Error> {
        self.offered.store(true, Ordering::SeqCst);
        Ok(server::Auth::Accept)
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        verified: server::VerifiedPublicKey<'_>,
    ) -> Result<server::Auth, Self::Error> {
        if user == "tester" && verified.public_key == &self.expected {
            Ok(server::Auth::Accept)
        } else {
            Ok(server::Auth::reject())
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    RejectBinding,
    BadBinding(&'static [u8]),
    WindowsSingle,
    Empty,
    Multiple,
    RejectSigning,
    Single,
}

const FAILURE: u8 = 5;
const SUCCESS: u8 = 6;
const REQUEST_IDENTITIES: u8 = 11;
const IDENTITIES_ANSWER: u8 = 12;
const SIGN_REQUEST: u8 = 13;
const SIGN_RESPONSE: u8 = 14;
const EXTENSION: u8 = 27;

async fn exchange(pipe: &mut DuplexStream, expected: &[u8], reply: &[u8]) {
    assert_eq!(pipe.read_u32().await.unwrap() as usize, expected.len());
    let mut request = vec![0; expected.len()];
    pipe.read_exact(&mut request).await.unwrap();
    assert!(request == expected, "unexpected agent request");
    pipe.write_u32(reply.len().try_into().unwrap())
        .await
        .unwrap();
    pipe.write_all(reply).await.unwrap();
}

async fn agent(
    mut pipe: DuplexStream,
    binding: &AgentSessionBinding,
    identity: &PrivateKey,
    case: Case,
) {
    let mut bind = vec![EXTENSION];
    "session-bind@openssh.com".encode(&mut bind).unwrap();
    binding.host_key().encode(&mut bind).unwrap();
    binding.session_id()[..].encode(&mut bind).unwrap();
    binding.signature().encode(&mut bind).unwrap();
    bind.push(0); // Direct authentication, never forwarding.
    let response: &[u8] = match case {
        Case::RejectBinding => &[FAILURE],
        Case::BadBinding(bytes) => bytes,
        Case::WindowsSingle => &[0, 0, 0, 1, SUCCESS],
        _ => &[SUCCESS],
    };
    exchange(&mut pipe, &bind, response).await;

    let public = identity.public_key().to_bytes().unwrap();
    if !matches!(case, Case::RejectBinding | Case::BadBinding(_)) {
        let mut answer = vec![IDENTITIES_ANSWER];
        let identities = match case {
            Case::Empty => vec![],
            Case::Multiple => vec![public.clone(), key().public_key().to_bytes().unwrap()],
            _ => vec![public.clone()],
        };
        identities.len().encode(&mut answer).unwrap();
        for blob in identities {
            blob.encode(&mut answer).unwrap();
            "".encode(&mut answer).unwrap();
        }
        exchange(&mut pipe, &[REQUEST_IDENTITIES], &answer).await;
    }

    if matches!(
        case,
        Case::Single | Case::WindowsSingle | Case::RejectSigning
    ) {
        let mut payload = Vec::new();
        binding.session_id()[..].encode(&mut payload).unwrap();
        payload.push(50); // SSH_MSG_USERAUTH_REQUEST
        for field in ["tester", "ssh-connection", "publickey"] {
            field.encode(&mut payload).unwrap();
        }
        payload.push(1);
        "ssh-ed25519".encode(&mut payload).unwrap();
        public.encode(&mut payload).unwrap();

        let mut request = vec![SIGN_REQUEST];
        public.encode(&mut request).unwrap();
        payload.encode(&mut request).unwrap();
        0u32.encode(&mut request).unwrap();
        let response = if matches!(case, Case::Single | Case::WindowsSingle) {
            let signature: Signature = identity.try_sign(&payload).unwrap();
            let mut answer = vec![SIGN_RESPONSE];
            signature.encode_prefixed(&mut answer).unwrap();
            answer
        } else {
            vec![FAILURE]
        };
        exchange(&mut pipe, &request, &response).await;
    }

    // EOF proves no further enumeration or signing followed a rejection.
    assert_eq!(pipe.read(&mut [0]).await.unwrap(), 0);
}

async fn loopback(
    expected: PublicKey,
    authenticate: impl AsyncFnOnce(Link, AgentSessionBinding) -> Result<bool, ()>,
) -> (Result<bool, ()>, bool) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = key();
    let host_key = host.public_key().clone();
    let offered = Arc::new(AtomicBool::new(false));
    let login = Login {
        expected,
        offered: offered.clone(),
    };
    let server = async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut config = server::Config::default();
        config.keys.push(host);
        let (_handle, session) = server::start_stream(Arc::new(config), socket, login)
            .await
            .unwrap();
        let _ = session.await;
    };
    let client = async move {
        let pin = HostKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: host_key.fingerprint(HashAlg::Sha256).to_string(),
        };
        let link = Link::pinned("127.0.0.1", port, pin).await.unwrap();
        let binding = link.handle.agent_session_binding().unwrap().clone();
        assert!(binding.host_key() == host_key.to_bytes().unwrap());
        let signature = Signature::try_from(binding.signature()).unwrap();
        signature::Verifier::verify(&host_key, binding.session_id(), &signature).unwrap();
        authenticate(link, binding).await
    };
    let ((), result) = timeout(Duration::from_secs(5), async {
        tokio::join!(server, client)
    })
    .await
    .expect("agent login did not finish");
    (result, offered.load(Ordering::SeqCst))
}

async fn attempt(case: Case) -> Result<bool, ()> {
    let identity = key();
    let (result, offered) = loopback(
        identity.public_key().clone(),
        async move |mut link, binding| {
            let (stream, pipe) = io::duplex(1024);
            let (result, ()) = tokio::join!(
                link.authenticate_agent("tester", AgentClient::connect(stream)),
                agent(pipe, &binding, &identity, case),
            );
            result
        },
    )
    .await;
    assert_eq!(
        offered,
        matches!(
            case,
            Case::Single | Case::WindowsSingle | Case::RejectSigning
        )
    );
    result
}

#[tokio::test]
async fn windows_framed_success_signs_the_bound_loopback_login() {
    assert_eq!(attempt(Case::WindowsSingle).await, Ok(true));
}

#[tokio::test]
async fn malformed_or_denied_windows_binding_never_requests_identities() {
    for payload in [
        &[0, 0, 0, 1, FAILURE][..],
        &[0, 0, 0, 2, SUCCESS],
        &[0, 0, 0, 0, SUCCESS],
        &[SUCCESS, 0],
        &[SUCCESS, 0, 0, 0, FAILURE],
        &[0, 0, 0, 1],
        &[],
    ] {
        assert_eq!(attempt(Case::BadBinding(payload)).await, Err(()));
    }
}

#[tokio::test]
async fn rejected_binding_stops_before_identity_requests() {
    assert_eq!(attempt(Case::RejectBinding).await, Err(()));
}

#[tokio::test]
async fn empty_identity_list_stops_before_authentication() {
    assert_eq!(attempt(Case::Empty).await, Err(()));
}

#[tokio::test]
async fn multiple_identities_are_never_offered_or_signed() {
    assert_eq!(attempt(Case::Multiple).await, Err(()));
}

#[tokio::test]
async fn denied_signature_stops_without_retry() {
    assert_eq!(attempt(Case::RejectSigning).await, Err(()));
}

#[tokio::test]
async fn single_identity_signs_the_bound_loopback_login() {
    assert_eq!(attempt(Case::Single).await, Ok(true));
}

// The high-level client also returns an empty Vec for a failure packet.
// Require the exact identities-answer frame with an explicit zero count.
async fn confirms_empty(mut stream: impl AgentStream + Unpin + Send) -> bool {
    if stream
        .write_all(&[0, 0, 0, 1, REQUEST_IDENTITIES])
        .await
        .is_err()
        || !matches!(stream.read_u32().await, Ok(5))
    {
        return false;
    }
    let mut answer = [0; 5];
    stream.read_exact(&mut answer).await.is_ok() && answer == [IDENTITIES_ANSWER, 0, 0, 0, 0]
}

#[tokio::test]
async fn only_an_explicit_empty_agent_reply_counts_as_empty() {
    for (response, expected) in [
        (&[IDENTITIES_ANSWER, 0, 0, 0, 0][..], true),
        (&[FAILURE], false),
        (&[SUCCESS], false),
        (&[IDENTITIES_ANSWER, 0, 0, 0, 0, 0], false),
        (&[IDENTITIES_ANSWER, 0, 0, 0, 1], false),
        (&[IDENTITIES_ANSWER, 0], false),
    ] {
        let (stream, mut pipe) = io::duplex(64);
        let (empty, ()) = tokio::join!(
            confirms_empty(stream),
            exchange(&mut pipe, &[REQUEST_IDENTITIES], response),
        );
        assert_eq!(empty, expected);
    }
}

// Only an owner push on an ephemeral Windows runner may touch its empty
// OpenSSH service. No key file, user profile, CLI key listing or forwarding.
#[cfg(all(windows, feature = "hosted-agent-test"))]
#[tokio::test]
async fn hosted_agent_loopback() {
    use russh::keys::agent::AgentIdentity;
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "lonesomeGoblin/mistport-ssh"),
        ("GITHUB_EVENT_NAME", "push"),
        ("GITHUB_REF", "refs/heads/develop"),
        ("GITHUB_ACTOR", "lonesomeGoblin"),
        ("GITHUB_TRIGGERING_ACTOR", "lonesomeGoblin"),
        ("RUNNER_OS", "Windows"),
        ("MISTPORT_AGENT_RUNNER", "github-hosted"),
    ] {
        assert!(
            std::env::var(name).as_deref() == Ok(value),
            "refusing Agent access"
        );
    }
    const PIPE: &str = r"\\.\pipe\openssh-ssh-agent";
    let limit = Duration::from_secs(5);
    let empty = async || match AgentClient::connect_named_pipe(PIPE).await {
        Ok(client) => confirms_empty(client.into_inner()).await,
        Err(_) => false,
    };
    assert!(
        matches!(timeout(limit, empty()).await, Ok(true)),
        "expected a fresh Agent"
    );

    // Check the required extension before adding an identity. No fallback to
    // unbound authentication when an older service rejects this request.
    let probe = loopback(key().public_key().clone(), async |_link, binding| {
        let client = AgentClient::connect_named_pipe(PIPE)
            .await
            .map_err(|_| ())?;
        bind_agent(client.into_inner(), &binding).await?;
        Ok(true)
    })
    .await;
    assert!(
        matches!(probe, (Ok(true), false)),
        "Agent binding probe failed"
    );

    let identity = key();
    let public = identity.public_key().clone();
    let install = async {
        let mut service = AgentClient::connect_named_pipe(PIPE).await?;
        service.add_identity(&identity, &[]).await?;
        service.request_identities().await
    };
    let matches_key = matches!(timeout(limit, install).await, Ok(Ok(keys))
        if matches!(keys.as_slice(), [AgentIdentity::PublicKey { key, .. }] if key == &public));
    drop(identity);

    // Join before asserting, including on panic or a stalled loopback. Remove
    // only this synthetic key, even if the add acknowledgement was lost.
    let result = if matches_key {
        Some(
            tokio::spawn(loopback(public.clone(), async |mut link, _| {
                link.agent("tester").await
            }))
            .await,
        )
    } else {
        None
    };
    // A timed-out operation can leave a partial frame or a late reply.
    // Use separate new pipes for removal and the final empty-list check.
    let removed = timeout(limit, async {
        let mut service = AgentClient::connect_named_pipe(PIPE).await?;
        service.remove_identity(&public).await
    })
    .await;
    assert!(
        matches!(timeout(limit, empty()).await, Ok(true)),
        "Agent cleanup failed"
    );
    assert!(matches_key, "test identity was not confirmed");
    assert!(
        matches!(removed, Ok(Ok(()))),
        "Agent removal was not confirmed"
    );
    assert!(
        matches!(result, Some(Ok((Ok(true), true)))),
        "bound Agent login failed"
    );
}
