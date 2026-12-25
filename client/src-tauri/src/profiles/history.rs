//! Last successful shell login per profile. This is deliberately outside profile versions.
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use super::{
    CONFLICT, INCOMPATIBLE, Profile, ProfileStore, UNAVAILABLE, canonical_host, read_profiles,
    trust::verify_login_route, unavailable,
};

// Use the positive range of ECMAScript Date. A missing row denotes "never".
pub(super) const CREATE_LOGINS: &str = "
    CREATE TABLE profile_logins (
        profile_id TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
        login_ms INTEGER NOT NULL CHECK (login_ms BETWEEN 1 AND 8640000000000000)
    ) STRICT;";

pub(super) fn check_table(db: &Connection) -> Result<(), String> {
    let invalid: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM profile_logins
            WHERE login_ms NOT BETWEEN 1 AND 8640000000000000
               OR NOT EXISTS(SELECT 1 FROM profiles WHERE id=profile_id))",
            [],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    if invalid {
        return Err(INCOMPATIBLE.into());
    }
    Ok(())
}

pub(super) fn prepare_edit(tx: &Transaction<'_>, profile: &mut Profile) -> Result<(), String> {
    let saved = read_profiles(tx, Some(&profile.id))?
        .pop()
        .ok_or(CONFLICT)?;
    if saved.version != profile.version {
        return Err(CONFLICT.into());
    }
    if canonical_host(&saved.host) == canonical_host(&profile.host)
        && saved.port == profile.port
        && saved.user == profile.user
        && saved.auth == profile.auth
        && saved.jump == profile.jump
    {
        profile.order = saved.order;
    } else {
        // Rebinding a gateway also changes the route of every single-hop dependent.
        tx.execute(
            "DELETE FROM profile_logins
             WHERE profile_id=?1 OR profile_id IN (SELECT id FROM profiles WHERE jump_id=?1)",
            [&profile.id],
        )
        .map_err(unavailable)?;
    }
    Ok(())
}

impl ProfileStore {
    pub(crate) fn record_login(
        &mut self,
        profile: &Profile,
        jump: Option<&Profile>,
    ) -> Result<i64, String> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        verify_login_route(&tx, profile, jump)?;
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| UNAVAILABLE)?;
        let ms = i64::try_from(elapsed.as_millis()).map_err(|_| UNAVAILABLE)?;
        tx.execute(
            "INSERT INTO profile_logins(profile_id,login_ms) VALUES(?1,?2)
             ON CONFLICT(profile_id) DO UPDATE SET login_ms=excluded.login_ms",
            params![profile.id, ms],
        )
        .map_err(unavailable)?;
        tx.commit().map_err(unavailable)?;
        Ok(ms)
    }
}
