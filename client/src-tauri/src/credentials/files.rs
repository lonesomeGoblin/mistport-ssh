//! User-selected identity material never crosses IPC. OpenSSH parsing,
//! decryption and key operations are delegated to the locked SSH library.
use super::Error;
#[cfg(windows)]
use super::Target;
use crate::profiles::Profile;
use ssh_key::{Certificate, PrivateKey};
use tokio::sync::oneshot;

#[cfg(windows)]
pub(crate) mod windows;

pub(crate) struct Identity {
    pub(crate) key: PrivateKey,
    pub(crate) certificate: Option<Certificate>,
}

#[cfg(any(windows, test))]
fn parse_key(bytes: &[u8]) -> Result<PrivateKey, Error> {
    let key = PrivateKey::from_openssh(bytes).map_err(|_| Error::Invalid)?;
    if key.public_key().algorithm() != ssh_key::Algorithm::Ed25519 {
        return Err(Error::Invalid);
    }
    // Bound the cost of a hostile file before requesting a passphrase.
    // Never substitute a smaller work factor for the encoded value.
    if key.is_encrypted()
        && !matches!(key.kdf(),
        ssh_key::Kdf::Bcrypt { rounds: 1..=256, salt } if salt.len() <= 64)
    {
        return Err(Error::Invalid);
    }
    Ok(key)
}

#[cfg(any(windows, test))]
fn certificate(bytes: &[u8], key: &ssh_key::PublicKey) -> Result<Certificate, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Invalid)?
        .trim();
    if text.lines().count() != 1 {
        return Err(Error::Invalid);
    }
    let cert = Certificate::from_openssh(text).map_err(|_| Error::Invalid)?;
    if !cert.cert_type().is_user() || cert.public_key() != key.key_data() {
        return Err(Error::Invalid);
    }
    Ok(cert)
}

#[cfg(windows)]
async fn prompt<T: Send + 'static>(
    cancel: &mut oneshot::Receiver<()>,
    action: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let active = |cancel: &mut oneshot::Receiver<()>| {
        if matches!(cancel.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
            Ok(())
        } else {
            Err(Error::Cancelled)
        }
    };
    active(cancel)?;
    // Wait for the current modal to close so no second dialog can overlap it.
    let result = tauri::async_runtime::spawn_blocking(action)
        .await
        .map_err(|_| Error::Unavailable)?;
    active(cancel)?;
    result
}

#[cfg(windows)]
pub(crate) async fn select(
    hwnd: isize,
    profile: &Profile,
    role: &'static str,
    cancel: &mut oneshot::Receiver<()>,
) -> Result<Identity, Error> {
    let mut key = prompt(cancel, move || {
        let bytes = windows::choose(
            hwnd,
            &format!("雾港 SSH · {role} · 选择本机 OpenSSH Ed25519 私钥"),
        )?;
        parse_key(&bytes)
    })
    .await?;
    let cert = match profile.auth.as_str() {
        "cert" => Some(
            prompt(cancel, {
                let public = key.public_key().clone();
                move || {
                    let bytes = windows::choose(
                        hwnd,
                        &format!("雾港 SSH · {role} · 选择匹配的 OpenSSH 用户证书"),
                    )?;
                    certificate(&bytes, &public)
                }
            })
            .await?,
        ),
        "key" => None,
        _ => return Err(Error::Invalid),
    };
    if key.is_encrypted() {
        let message = format!(
            "请输入私钥口令（仅本次）\n{role}  {}@{}:{}\n公钥  {}",
            profile.user,
            profile.host,
            profile.port,
            key.public_key().fingerprint(ssh_key::HashAlg::Sha256)
        );
        let target = Target {
            name: String::new(),
            user: profile.user.clone(),
            message,
        };
        key = prompt(cancel, move || {
            let secret = target.ask(hwnd, false)?;
            key.decrypt(secret.expose()).map_err(|_| Error::Invalid)
        })
        .await?;
    }
    Ok(Identity {
        key,
        certificate: cert,
    })
}

#[cfg(not(windows))]
pub(crate) async fn select(
    _: isize,
    _: &Profile,
    _: &str,
    _: &mut oneshot::Receiver<()>,
) -> Result<Identity, Error> {
    Err(Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ssh_key::{Algorithm, LineEnding};

    #[test]
    fn only_openssh_documents_are_parsed() {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let text = key.to_openssh(LineEnding::CRLF).unwrap();
        let parsed = parse_key(text.as_bytes()).unwrap();
        assert!(!parsed.is_encrypted());
        assert_eq!(parsed.public_key(), key.public_key());
        let public = key.public_key().to_openssh().unwrap();
        assert!(parse_key(public.as_bytes()).is_err());
        assert!(certificate(public.as_bytes(), key.public_key()).is_err());
        assert!(certificate(&[255], key.public_key()).is_err());
        assert!(certificate(b"a\nb", key.public_key()).is_err());
        assert!(parse_key(&[]).is_err());
    }

    #[test]
    fn protected_identity_requires_the_correct_one_time_secret() {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let pass = zeroize::Zeroizing::new(uuid::Uuid::new_v4().to_string());
        let encoded = key
            .encrypt(&mut rand::rng(), pass.as_bytes())
            .unwrap()
            .to_openssh(LineEnding::LF)
            .unwrap();
        let parsed = parse_key(encoded.as_bytes()).unwrap();
        assert!(parsed.is_encrypted());
        assert!(parsed.decrypt(uuid::Uuid::new_v4().as_bytes()).is_err());
        assert_eq!(
            parsed.decrypt(pass.as_bytes()).unwrap().public_key(),
            key.public_key()
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn cancellation_never_opens_the_next_dialog() {
        let (sender, mut cancel) = oneshot::channel();
        sender.send(()).unwrap();
        let value: Result<(), Error> = prompt(&mut cancel, || panic!("unexpected prompt")).await;
        assert_eq!(value, Err(Error::Cancelled));
    }
}
