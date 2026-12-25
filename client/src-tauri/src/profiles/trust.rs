use std::net::IpAddr;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use super::{INVALID_JUMP, Profile, ProfileStore, unavailable, verified_profile};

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

#[derive(PartialEq, Eq)]
struct Endpoint {
    host: String,
    port: u16,
}

impl Endpoint {
    fn verified(
        tx: &Transaction<'_>,
        profile: &Profile,
        expected_jump: &str,
    ) -> Result<Self, String> {
        let saved = verified_profile(tx, profile)?;
        if saved.jump != expected_jump {
            return Err(INVALID_JUMP.into());
        }
        Ok(Self {
            host: canonical_host(&saved.host),
            port: saved.port.parse().map_err(|_| INVALID)?,
        })
    }

    fn via(tx: &Transaction<'_>, target: &Profile, jump: &Profile) -> Result<(Self, Self), String> {
        // Both snapshots must match the same database state. A saved gateway
        // always has a nonempty id and must itself be a direct connection.
        let gateway = Self::verified(tx, jump, "")?;
        let destination = Self::verified(tx, target, &jump.id)?;
        if destination == gateway {
            return Err(INVALID_JUMP.into());
        }
        Ok((destination, gateway))
    }

    fn lookup(&self, db: &Transaction<'_>) -> Result<Option<HostKey>, String> {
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

    // Another window may have trusted this endpoint during confirmation.
    // Serialize the recheck and insert, and never replace an existing key.
    fn remember(&self, tx: &Transaction<'_>, key: &HostKey) -> Result<(), String> {
        match self.lookup(tx)? {
            Some(old) if old != *key => return Err(CHANGED.into()),
            Some(_) => (),
            None => {
                tx.execute(
                    "INSERT INTO host_keys(host,port,algorithm,fingerprint) VALUES(?1,?2,?3,?4)",
                    params![self.host, self.port, key.algorithm, key.fingerprint],
                )
                .map_err(unavailable)?;
            }
        }
        Ok(())
    }
}

pub(super) fn verify_login_route(
    tx: &Transaction<'_>,
    profile: &Profile,
    jump: Option<&Profile>,
) -> Result<(), String> {
    if let Some(jump) = jump {
        Endpoint::via(tx, profile, jump)?;
    } else {
        Endpoint::verified(tx, profile, "")?;
    }
    Ok(())
}

impl ProfileStore {
    pub(crate) fn trusted(&self, profile: &Profile) -> Result<Option<HostKey>, String> {
        let tx = self.db.unchecked_transaction().map_err(unavailable)?;
        let endpoint = Endpoint::verified(&tx, profile, "")?;
        let key = endpoint.lookup(&tx)?;
        tx.commit().map_err(unavailable)?;
        Ok(key)
    }

    pub(crate) fn remember(&mut self, profile: &Profile, key: &HostKey) -> Result<(), String> {
        key.check()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let endpoint = Endpoint::verified(&tx, profile, "")?;
        endpoint.remember(&tx, key)?;
        tx.commit().map_err(unavailable)
    }

    pub(crate) fn route_keys(
        &self,
        target: &Profile,
        jump: &Profile,
    ) -> Result<(Option<HostKey>, Option<HostKey>), String> {
        let tx = self.db.unchecked_transaction().map_err(unavailable)?;
        let (destination, gateway) = Endpoint::via(&tx, target, jump)?;
        let keys = (destination.lookup(&tx)?, gateway.lookup(&tx)?);
        tx.commit().map_err(unavailable)?;
        Ok(keys)
    }

    pub(crate) fn remember_via(
        &mut self,
        target: &Profile,
        jump: &Profile,
        jump_key: &HostKey,
        key: &HostKey,
    ) -> Result<(), String> {
        jump_key.check()?;
        key.check()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let (destination, gateway) = Endpoint::via(&tx, target, jump)?;
        match gateway.lookup(&tx)? {
            None => return Err("请先核验跳板主机指纹".into()),
            Some(saved) if saved != *jump_key => return Err(CHANGED.into()),
            Some(_) => (),
        }
        destination.remember(&tx, key)?;
        tx.commit().map_err(unavailable)
    }
}
