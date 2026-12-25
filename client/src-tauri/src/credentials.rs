//! Passwords stay in the native backend. A target is derived only from the
//! saved profile and host keys already verified by the SSH handshake.
use crate::profiles::{HostKey, Profile, canonical_host};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use zeroize::Zeroizing;

pub(crate) mod files;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Cancelled,
    Invalid,
    Unavailable,
}

pub(crate) struct Target {
    name: String,
    user: String,
    message: String,
}

// Neither Debug nor Serialize. Only a checked prompt can authorize a write,
// and that authorization is bound to the original destination.
pub(crate) struct Secret {
    value: Zeroizing<String>,
    save_to: Option<String>,
}

impl Secret {
    pub(crate) fn expose(&self) -> &str {
        &self.value
    }

    pub(crate) fn should_save(&self) -> bool {
        self.save_to.is_some()
    }

    #[cfg(test)]
    pub(crate) fn synthetic(value: &str) -> Self {
        Self {
            value: Zeroizing::new(value.to_owned()),
            save_to: None,
        }
    }
}

fn bind(hash: &mut Sha256, profile: &Profile, key: &HostKey) -> Result<String, Error> {
    let mut parsed = profile.clone();
    parsed.validate().map_err(|_| Error::Invalid)?;
    key.check().map_err(|_| Error::Invalid)?;
    if profile.id.is_empty()
        || parsed.user != profile.user
        || parsed.port != profile.port
        || profile.host.trim() != profile.host
    {
        return Err(Error::Invalid);
    }

    let host = canonical_host(&profile.host);
    // Length-prefix UTF-8 fields. Display metadata and the optimistic-lock
    // version can change without changing an SSH identity.
    for field in [
        &profile.id,
        &host,
        &profile.port,
        &profile.user,
        &profile.auth,
        &key.algorithm,
        &key.fingerprint,
    ] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field.as_bytes());
    }
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    Ok(format!("{}@{}:{}", profile.user, host, profile.port))
}

fn credential_name(kind: &str, hash: Sha256, dev: bool) -> Result<String, Error> {
    let scope = if dev { "dev" } else { "release" };
    let mut name = format!("MistportSSH:{kind}:v1:{scope}:");
    for byte in hash.finalize() {
        write!(name, "{byte:02x}").map_err(|_| Error::Invalid)?;
    }
    Ok(name)
}

impl Target {
    // Separate namespace per verified HTTPS destination and model. The system
    // prompt shows the exact scope before the user opts into persistence.
    pub(crate) fn api(destination: &str, model: &str, dev: bool) -> Result<Self, Error> {
        let mut hash = Sha256::new();
        hash.update(destination.as_bytes());
        hash.update([0]);
        hash.update(model.as_bytes());
        Ok(Self {
            name: credential_name("api", hash, dev)?,
            user: "API-Key".into(),
            message: format!(
                "请输入模型 API 密钥，用户名保留 API-Key\n地址  {destination}\n模型  {model}"
            ),
        })
    }

    pub(crate) fn new(
        profile: &Profile,
        key: &HostKey,
        via: Option<(&Profile, &HostKey)>,
        dev: bool,
    ) -> Result<Self, Error> {
        if profile.auth != "password" {
            return Err(Error::Invalid);
        }

        let mut hash = Sha256::new();
        let endpoint = bind(&mut hash, profile, key)?;
        hash.update([u8::from(via.is_some())]);
        let mut message = format!("请输入 SSH 密码\n目标  {endpoint}");
        match via {
            Some((gate, gate_key)) if gate.id == profile.jump && gate.jump.is_empty() => {
                let hop = bind(&mut hash, gate, gate_key)?;
                message.push_str("\n跳板  ");
                message.push_str(&hop);
            }
            None if profile.jump.is_empty() => {}
            _ => return Err(Error::Invalid),
        }

        Ok(Self {
            name: credential_name("password", hash, dev)?,
            user: profile.user.clone(),
            message,
        })
    }

    fn authorize_save(&self, secret: &Secret) -> Result<bool, Error> {
        match &secret.save_to {
            None => Ok(false),
            Some(name) if *name == self.name => Ok(true),
            Some(_) => Err(Error::Invalid),
        }
    }

    /// The caller must first authenticate this exact connection successfully.
    pub(crate) fn persist(&self, secret: &Secret) -> Result<(), Error> {
        if !self.authorize_save(secret)? {
            return Ok(());
        }
        #[cfg(windows)]
        return self.write(secret);
        #[cfg(not(windows))]
        Err(Error::Unavailable)
    }
}

#[cfg(not(windows))]
impl Target {
    pub(crate) fn read(&self) -> Result<Option<Secret>, Error> {
        Err(Error::Unavailable)
    }

    pub(crate) fn prompt(&self, _hwnd: isize) -> Result<Secret, Error> {
        Err(Error::Unavailable)
    }
}
