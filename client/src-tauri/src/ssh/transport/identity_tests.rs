use super::*;
use russh::{
    keys::{
        PublicKey,
        ssh_key::certificate::{Builder, CertType},
    },
    server,
};
use std::{ops::Range, sync::mpsc};
use tokio::net::TcpListener;

fn key() -> PrivateKey {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap()
}

#[derive(Debug, PartialEq)]
enum Attempt {
    Offer,
    PublicKey,
    Certificate,
}

struct Login {
    allowed_key: PublicKey,
    trusted_ca: PublicKey,
    attempts: mpsc::Sender<Attempt>,
}

impl server::Handler for Login {
    type Error = russh::Error;

    async fn auth_publickey_offered(
        &mut self,
        _: &str,
        _: server::PublicKeyOffer<'_>,
    ) -> Result<server::Auth, Self::Error> {
        self.attempts.send(Attempt::Offer).unwrap();
        Ok(server::Auth::Accept)
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        verified: server::VerifiedPublicKey<'_>,
    ) -> Result<server::Auth, Self::Error> {
        self.attempts.send(Attempt::PublicKey).unwrap();
        if user == "tester" && verified.public_key == &self.allowed_key {
            Ok(server::Auth::Accept)
        } else {
            Ok(server::Auth::reject())
        }
    }

    async fn auth_openssh_certificate(
        &mut self,
        user: &str,
        cert: &Certificate,
    ) -> Result<server::Auth, Self::Error> {
        self.attempts.send(Attempt::Certificate).unwrap();
        let trusted = self.trusted_ca.fingerprint(HashAlg::Sha256);
        if user == "tester"
            && cert.validate([&trusted]).is_ok()
            && cert.valid_principals().iter().any(|p| p == user)
            && cert.critical_options().is_empty()
        {
            Ok(server::Auth::Accept)
        } else {
            Ok(server::Auth::reject())
        }
    }
}

struct Lab {
    identity: PrivateKey,
    ca: PrivateKey,
}

impl Lab {
    fn new() -> Self {
        Self {
            identity: key(),
            ca: key(),
        }
    }

    fn issue(&self, kind: CertType, validity: Range<u64>, principal: &str) -> Certificate {
        let mut builder = Builder::new_with_random_nonce(
            &mut rand::rng(),
            self.identity.public_key().key_data().clone(),
            validity.start,
            validity.end,
        )
        .unwrap();
        builder.cert_type(kind).unwrap();
        builder.valid_principal(principal).unwrap();
        builder.sign(&self.ca).unwrap()
    }

    async fn login(
        &self,
        identity: PrivateKey,
        cert: Option<Certificate>,
    ) -> (Result<bool, ()>, Vec<Attempt>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let host = key();
        let pin = HostKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: host.public_key().fingerprint(HashAlg::Sha256).to_string(),
        };
        let (attempts, observed) = mpsc::channel();
        let login = Login {
            allowed_key: self.identity.public_key().clone(),
            trusted_ca: self.ca.public_key().clone(),
            attempts,
        };
        let server = async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut config = server::Config::default();
            config.auth_rejection_time = Duration::from_millis(2);
            config.keys.push(host);
            let (_handle, session) = server::start_stream(Arc::new(config), socket, login)
                .await
                .unwrap();
            let _ = session.await;
        };
        let client = async move {
            let mut link = Link::pinned("127.0.0.1", port, pin).await.unwrap();
            link.identity("tester", identity, cert).await
        };
        let ((), result) = timeout(Duration::from_secs(5), async {
            tokio::join!(server, client)
        })
        .await
        .expect("identity login timed out");
        (result, observed.try_iter().collect())
    }
}

#[tokio::test]
async fn public_key_requires_a_verified_signature_and_server_authorization() {
    let lab = Lab::new();
    for (identity, accepted) in [(lab.identity.clone(), true), (key(), false)] {
        assert_eq!(
            lab.login(identity, None).await,
            (Ok(accepted), vec![Attempt::Offer, Attempt::PublicKey]),
        );
    }
}

#[tokio::test]
async fn unsupported_key_type_is_not_offered() {
    use russh::keys::ssh_key::{
        private::{KeypairData, OpaqueKeypair},
        public::OpaquePublicKey,
    };

    let random_bytes = || uuid::Uuid::new_v4().as_bytes().to_vec();
    let public = OpaquePublicKey::new(
        random_bytes(),
        Algorithm::new("test@example.invalid").unwrap(),
    );
    let pair = OpaqueKeypair::new(random_bytes(), public);
    let unsupported = PrivateKey::new(KeypairData::Other(pair), "").unwrap();
    assert_eq!(Lab::new().login(unsupported, None).await, (Err(()), vec![]));
}

#[tokio::test]
async fn encrypted_key_is_not_offered() {
    let lab = Lab::new();
    let secret = uuid::Uuid::new_v4();
    let encrypted = lab
        .identity
        .encrypt(&mut rand::rng(), secret.as_bytes())
        .unwrap();
    assert_eq!(lab.login(encrypted, None).await, (Err(()), vec![]));
}

#[tokio::test]
async fn trusted_user_certificate_authenticates_with_the_certified_key() {
    let lab = Lab::new();
    let cert = lab.issue(CertType::User, 0..u64::MAX, "tester");
    assert_eq!(
        lab.login(lab.identity.clone(), Some(cert)).await,
        (Ok(true), vec![Attempt::Offer, Attempt::Certificate]),
    );
}

#[tokio::test]
async fn issuer_and_principal_are_authorized_by_the_server_without_fallback() {
    let lab = Lab::new();
    let other = Lab {
        identity: lab.identity.clone(),
        ca: key(),
    };
    // The same plain key is authorized. Retrying it would turn a denial into a login.
    for cert in [
        other.issue(CertType::User, 0..u64::MAX, "tester"),
        lab.issue(CertType::User, 0..u64::MAX, "other"),
    ] {
        assert_eq!(
            lab.login(lab.identity.clone(), Some(cert)).await,
            (Ok(false), vec![Attempt::Offer, Attempt::Certificate]),
        );
    }
}

#[tokio::test]
async fn invalid_certificates_are_rejected_before_an_offer() {
    let lab = Lab::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut corrupted = lab
        .issue(CertType::User, 0..u64::MAX, "tester")
        .to_bytes()
        .unwrap();
    *corrupted.last_mut().unwrap() ^= 1;
    for cert in [
        Certificate::from_bytes(&corrupted).unwrap(),
        Lab::new().issue(CertType::User, 0..u64::MAX, "tester"),
        lab.issue(CertType::Host, 0..u64::MAX, "tester"),
        lab.issue(CertType::User, 0..now, "tester"),
        lab.issue(CertType::User, now + 600..u64::MAX, "tester"),
    ] {
        assert_eq!(
            lab.login(lab.identity.clone(), Some(cert)).await,
            (Err(()), vec![]),
        );
    }
}
