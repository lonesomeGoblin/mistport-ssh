use std::net::IpAddr;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use super::{CONFLICT, Profile, ProfileStore, read_profiles, unavailable};

pub(super) const CREATE_HOST_KEYS: &str = "
    CREATE TABLE host_keys (
        host TEXT NOT NULL CHECK (host=lower(host) AND length(host) BETWEEN 1 AND 254),
        port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
        algorithm TEXT NOT NULL CHECK (algorithm='ssh-ed25519'),
        fingerprint TEXT NOT NULL CHECK (length(fingerprint)=50),
        PRIMARY KEY(host, port)
    ) STRICT;";

const INVALID: &str = "主机信任记录无效";
const CHANGED: &str = "主机指纹已变更，连接已阻止";

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize)]
pub(crate) struct HostKey {
    pub algorithm: String,
    pub fingerprint: String,
}

impl HostKey {
    pub(crate) fn check(&self) -> Result<(), String> {
        let value = self.fingerprint.strip_prefix("SHA256:").ok_or(INVALID)?;
        // OpenSSH renders a SHA-256 fingerprint as unpadded Base64. Only
        // four bits of the final character carry data.
        if self.algorithm != "ssh-ed25519"
            || value.len() != 43
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
            || !b"AEIMQUYcgkosw048".contains(&value.as_bytes()[42])
        {
            return Err(INVALID.into());
        }
        Ok(())
    }
}

pub(crate) fn canonical_host(host: &str) -> String {
    // A trailing root dot disables DNS search suffixes and must survive.
    match host.parse::<IpAddr>() {
        Ok(ip) => ip.to_string(),
        Err(_) => host.to_ascii_lowercase(),
    }
}

// Reject noncanonical records on open rather than treating them as a first visit.
pub(super) fn check_table(db: &Connection) -> Result<(), String> {
    let mut stmt = db
        .prepare("SELECT host, port, algorithm, fingerprint FROM host_keys")
        .map_err(unavailable)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u16>(1)?,
                HostKey {
                    algorithm: row.get(2)?,
                    fingerprint: row.get(3)?,
                },
            ))
        })
        .map_err(unavailable)?;
    for row in rows {
        let (host, port, key) = row.map_err(unavailable)?;
        if port == 0 || !super::input::valid_address(&host) || canonical_host(&host) != host {
            return Err(INVALID.into());
        }
        key.check()?;
    }
    Ok(())
}

struct Endpoint {
    host: String,
    port: u16,
}

impl Endpoint {
    fn verified(db: &Connection, profile: &Profile) -> Result<Self, String> {
        let saved = read_profiles(db, Some(&profile.id))?
            .pop()
            .ok_or(CONFLICT)?;
        if saved != *profile {
            return Err(CONFLICT.into());
        }
        Ok(Self {
            host: canonical_host(&saved.host),
            port: saved.port.parse().map_err(|_| INVALID)?,
        })
    }

    fn lookup(&self, db: &Connection) -> Result<Option<HostKey>, String> {
        let key = db
            .query_row(
                "SELECT algorithm, fingerprint FROM host_keys WHERE host=?1 AND port=?2",
                params![self.host, self.port],
                |row| {
                    Ok(HostKey {
                        algorithm: row.get(0)?,
                        fingerprint: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(unavailable)?;
        if let Some(key) = &key {
            key.check()?;
        }
        Ok(key)
    }
}

impl ProfileStore {
    pub(crate) fn trusted(&self, profile: &Profile) -> Result<Option<HostKey>, String> {
        let tx = self.db.unchecked_transaction().map_err(unavailable)?;
        let endpoint = Endpoint::verified(&tx, profile)?;
        let key = endpoint.lookup(&tx)?;
        tx.commit().map_err(unavailable)?;
        Ok(key)
    }

    pub(crate) fn remember(&mut self, profile: &Profile, key: &HostKey) -> Result<(), String> {
        key.check()?;
        // Another window may have trusted this endpoint during confirmation.
        // Serialize the recheck and insert, and never replace an existing key.
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let endpoint = Endpoint::verified(&tx, profile)?;
        match endpoint.lookup(&tx)? {
            Some(old) if old != *key => return Err(CHANGED.into()),
            Some(_) => (),
            None => {
                tx.execute(
                    "INSERT INTO host_keys(host,port,algorithm,fingerprint) VALUES(?1,?2,?3,?4)",
                    params![endpoint.host, endpoint.port, key.algorithm, key.fingerprint],
                )
                .map_err(unavailable)?;
            }
        }
        tx.commit().map_err(unavailable)
    }
}
