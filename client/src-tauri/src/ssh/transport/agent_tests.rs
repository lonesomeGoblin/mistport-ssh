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
    let response = if case == Case::RejectBinding {
        FAILURE
    } else {
        SUCCESS
    };
    exchange(&mut pipe, &bind, &[response]).await;

    let public = identity.public_key().to_bytes().unwrap();
    if case != Case::RejectBinding {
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

    if matches!(case, Case::Single | Case::RejectSigning) {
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
        let response = if case == Case::Single {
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

async fn attempt(case: Case) -> Result<bool, ()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = key();
    let host_key = host.public_key().clone();
    let identity = key();
    let offered = Arc::new(AtomicBool::new(false));
    let login = Login {
        expected: identity.public_key().clone(),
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
        let mut link = Link::pinned("127.0.0.1", port, pin).await.unwrap();
        let binding = link.handle.agent_session_binding().unwrap().clone();
        assert!(binding.host_key() == host_key.to_bytes().unwrap());
        let signature = Signature::try_from(binding.signature()).unwrap();
        signature::Verifier::verify(&host_key, binding.session_id(), &signature).unwrap();
        let (stream, pipe) = io::duplex(1024);
        let (result, ()) = tokio::join!(
            link.authenticate_agent("tester", AgentClient::connect(stream)),
            agent(pipe, &binding, &identity, case),
        );
        result
    };
    let ((), result) = timeout(Duration::from_secs(5), async {
        tokio::join!(server, client)
    })
    .await
    .expect("agent login did not finish");
    assert_eq!(
        offered.load(Ordering::SeqCst),
        matches!(case, Case::Single | Case::RejectSigning)
    );
    result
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
