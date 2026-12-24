//! Local connection metadata only. Credentials and host trust have separate lifecycles.

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

mod history;
mod input;
mod trust;
pub(crate) use trust::{HostKey, canonical_host};
#[cfg(test)]
mod tests;

const APPLICATION_ID: i32 = 0x4d50_5353;
const SCHEMA_VERSION: i32 = 4;
const UNAVAILABLE: &str = "本机主机库不可用";
const INCOMPATIBLE: &str = "无法识别主机库或版本不兼容";
const CONFLICT: &str = "配置已变更，请重新加载后再试";
const INVALID_JUMP: &str = "请选择有效的单跳主机";
const DUPLICATE: &str = "已存在同名连接";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub group: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub auth: String,
    pub key: String,
    pub jump: String,
    pub tags: String,
    pub cert: String,
    pub favorite: bool,
    pub used: String,
    pub order: i64,
}

pub struct ProfileStore {
    db: Connection,
}

// Versions 1–3 share this exact table definition. Keep it frozen for migration.
const CREATE_PROFILES: &str = "
    CREATE TABLE profiles (
        id TEXT PRIMARY KEY,
        version INTEGER NOT NULL CHECK (version > 0),
        name TEXT NOT NULL,
        name_key TEXT NOT NULL UNIQUE,
        group_name TEXT NOT NULL,
        host TEXT NOT NULL,
        port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
        username TEXT NOT NULL,
        auth TEXT NOT NULL CHECK (auth IN ('password', 'agent')),
        jump_id TEXT REFERENCES profiles(id) CHECK (jump_id <> id),
        tags TEXT NOT NULL,
        favorite INTEGER NOT NULL CHECK (favorite IN (0, 1))
    ) STRICT;";

const CREATE_PROFILES_V4: &str = "
    CREATE TABLE profiles (
        id TEXT PRIMARY KEY,
        version INTEGER NOT NULL CHECK (version > 0),
        name TEXT NOT NULL,
        name_key TEXT NOT NULL UNIQUE,
        group_name TEXT NOT NULL,
        host TEXT NOT NULL,
        port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
        username TEXT NOT NULL,
        auth TEXT NOT NULL CHECK (auth IN ('password', 'agent', 'key', 'cert')),
        jump_id TEXT REFERENCES profiles(id) CHECK (jump_id <> id),
        tags TEXT NOT NULL,
        favorite INTEGER NOT NULL CHECK (favorite IN (0, 1))
    ) STRICT;";

const SELECT_PROFILES: &str = "
    SELECT id, version, name, group_name, host, port, username, auth, jump_id, tags, favorite, name_key,
           jump_id IS NULL OR EXISTS (
               SELECT 1 FROM profiles AS gate WHERE gate.id=profiles.jump_id AND gate.jump_id IS NULL
           ),
           (SELECT login_ms FROM profile_logins WHERE profile_id=profiles.id)
    FROM profiles";

fn unavailable(_: rusqlite::Error) -> String {
    UNAVAILABLE.into()
}

// Walk from the filesystem root before creating any missing app directories.
// The caller derives this absolute path from the application identifier, never IPC data.
fn prepare_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || path.file_name().is_none()
        || path
            .components()
            .any(|part| part == std::path::Component::ParentDir)
    {
        return Err(UNAVAILABLE.into());
    }
    let parts: Vec<_> = path.ancestors().collect();
    for part in parts.into_iter().rev() {
        let metadata = match fs::symlink_metadata(part) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if part == path {
                    return Ok(());
                }
                match fs::create_dir(part) {
                    Ok(()) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                    Err(_) => return Err(UNAVAILABLE.into()),
                }
                fs::symlink_metadata(part).map_err(|_| UNAVAILABLE)?
            }
            Err(_) => return Err(UNAVAILABLE.into()),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(UNAVAILABLE.into());
            }
        }
        if metadata.is_symlink()
            || (part == path && !metadata.is_file())
            || (part != path && !metadata.is_dir())
        {
            return Err(UNAVAILABLE.into());
        }
    }
    Ok(())
}

fn verify_table(tx: &Transaction<'_>, table: &str, expected: &str) -> Result<(), String> {
    let schema: String = tx
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )
        .map_err(|_| INCOMPATIBLE)?;
    if schema != expected.trim().trim_end_matches(';') {
        return Err(INCOMPATIBLE.into());
    }
    Ok(())
}

fn migrate(tx: &Transaction<'_>) -> Result<(), String> {
    let app: i32 = tx
        .query_row("PRAGMA application_id", [], |row| row.get(0))
        .map_err(unavailable)?;
    let version: i32 = tx
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(unavailable)?;
    let objects: i64 = tx
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*'",
            [],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    match (app, version, objects) {
        (0, 0, 0) => {
            tx.execute_batch(CREATE_PROFILES_V4).map_err(unavailable)?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)
                .map_err(unavailable)?;
        }
        (APPLICATION_ID, 1, 1) | (APPLICATION_ID, 2, 2) | (APPLICATION_ID, 3, 3) => {
            verify_table(tx, "profiles", CREATE_PROFILES)?;
        }
        (APPLICATION_ID, SCHEMA_VERSION, 3) => verify_table(tx, "profiles", CREATE_PROFILES_V4)?,
        _ => return Err(INCOMPATIBLE.into()),
    }
    if version < 2 {
        tx.execute_batch(trust::CREATE_HOST_KEYS)
            .map_err(unavailable)?;
    } else {
        verify_table(tx, "host_keys", trust::CREATE_HOST_KEYS)?;
        trust::check_table(tx)?;
    }
    if version < 3 {
        tx.execute_batch(history::CREATE_LOGINS)
            .map_err(unavailable)?;
    } else {
        verify_table(tx, "profile_logins", history::CREATE_LOGINS)?;
        history::check_table(tx)?;
    }
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    if version != 0 {
        upgrade_auth(tx)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(unavailable)?;
    Ok(())
}

fn upgrade_auth(tx: &Transaction<'_>) -> Result<(), String> {
    // The v4 validator also accepts key and cert. Neither value was legal in a
    // legacy database, even if its CHECK constraints had been bypassed.
    if read_profiles(tx, None)?
        .iter()
        .any(|p| !matches!(p.auth.as_str(), "password" | "agent"))
    {
        return Err(INCOMPATIBLE.into());
    }
    // SQLite rewrites self-references and the login table's cascading FK on
    // rename. Rebuild both together, keeping FK enforcement enabled throughout.
    tx.execute_batch(
        "ALTER TABLE profiles RENAME TO legacy_profiles;
         ALTER TABLE profile_logins RENAME TO legacy_logins;",
    )
    .map_err(unavailable)?;
    tx.execute_batch(CREATE_PROFILES_V4).map_err(unavailable)?;
    tx.execute_batch(history::CREATE_LOGINS)
        .map_err(unavailable)?;
    // Copy in one statement so a referenced gateway can follow its child.
    tx.execute_batch(
        "INSERT INTO profiles(rowid,id,version,name,name_key,group_name,host,port,username,auth,jump_id,tags,favorite)
            SELECT rowid,* FROM legacy_profiles;
         INSERT INTO profile_logins(profile_id,login_ms)
            SELECT profile_id,login_ms FROM legacy_logins;
         DROP TABLE legacy_logins;
         DROP TABLE legacy_profiles;",
    ).map_err(unavailable)
}

fn read_profiles(db: &Connection, id: Option<&str>) -> Result<Vec<Profile>, String> {
    let predicate = if id.is_some() {
        "WHERE id=?1"
    } else {
        "ORDER BY rowid"
    };
    let mut stmt = db
        .prepare(&format!("{SELECT_PROFILES} {predicate}"))
        .map_err(unavailable)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(id), |row| {
            Ok((
                Profile {
                    id: row.get(0)?,
                    version: row.get(1)?,
                    name: row.get(2)?,
                    group: row.get(3)?,
                    host: row.get(4)?,
                    port: row.get::<_, u16>(5)?.to_string(),
                    user: row.get(6)?,
                    auth: row.get(7)?,
                    jump: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
                    tags: row.get(9)?,
                    favorite: row.get(10)?,
                    key: String::new(),
                    cert: String::new(),
                    used: String::new(),
                    order: 0,
                },
                row.get::<_, String>(11)?,
                row.get::<_, bool>(12)?,
                row.get::<_, Option<i64>>(13)?,
            ))
        })
        .map_err(unavailable)?;
    rows.map(|row| {
        let (mut p, name_key, valid_jump, login_ms) = row.map_err(unavailable)?;
        p.validate()?;
        // Validation discards client-supplied history. Only storage may restore it.
        p.order = login_ms.unwrap_or_default();
        if p.name.to_lowercase() != name_key {
            return Err(INCOMPATIBLE.into());
        }
        if !valid_jump {
            return Err(INVALID_JUMP.into());
        }
        Ok(p)
    })
    .collect()
}

// A concurrent login changes history, never the configuration being verified.
fn verified_profile(db: &Connection, profile: &Profile) -> Result<Profile, String> {
    let saved = read_profiles(db, Some(&profile.id))?
        .pop()
        .ok_or(CONFLICT)?;
    let mut snapshot = profile.clone();
    snapshot.order = saved.order;
    snapshot.used.clear();
    if saved != snapshot {
        return Err(CONFLICT.into());
    }
    Ok(saved)
}

impl ProfileStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        prepare_path(path)?;
        let mut db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(unavailable)?;
        db.busy_timeout(Duration::from_secs(2))
            .map_err(unavailable)?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")
            .map_err(unavailable)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        migrate(&tx)?;
        tx.commit().map_err(unavailable)?;
        Ok(Self { db })
    }

    pub fn list(&self) -> Result<Vec<Profile>, String> {
        read_profiles(&self.db, None)
    }

    pub fn save(&mut self, mut p: Profile) -> Result<Profile, String> {
        let port = p.validate()?;
        if p.version == input::MAX_SAFE_INTEGER {
            return Err(CONFLICT.into());
        }
        // Reserve the write lock before checking either end of the jump relation.
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let creating = p.id.is_empty();
        if creating {
            p.id = tx
                .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
                .map_err(unavailable)?;
        }
        if !p.jump.is_empty() {
            let allowed: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM profiles WHERE id=?1 AND jump_id IS NULL)
                    AND NOT EXISTS(SELECT 1 FROM profiles WHERE jump_id=?2)",
                    params![p.jump, p.id],
                    |row| row.get(0),
                )
                .map_err(unavailable)?;
            if !allowed {
                return Err(INVALID_JUMP.into());
            }
        }
        // SQLite NOCASE only folds ASCII. Match the directory's Unicode lowercase comparison.
        let name_key = p.name.to_lowercase();
        let duplicate: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM profiles WHERE name_key=?1 AND id<>?2)",
                params![name_key, p.id],
                |row| row.get(0),
            )
            .map_err(unavailable)?;
        if duplicate {
            return Err(DUPLICATE.into());
        }
        let sql = if creating {
            "INSERT INTO profiles
                (id, version, name, name_key, group_name, host, port, username, auth, jump_id, tags, favorite)
             VALUES (?1, ?12+1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULLIF(?9,''), ?10, ?11)"
        } else {
            history::prepare_edit(&tx, &mut p)?;
            "UPDATE profiles SET version=version+1, name=?2, name_key=?3, group_name=?4,
                host=?5, port=?6, username=?7, auth=?8, jump_id=NULLIF(?9,''), tags=?10, favorite=?11
             WHERE id=?1 AND version=?12"
        };
        let changed = tx
            .execute(
                sql,
                params![
                    p.id, p.name, name_key, p.group, p.host, port, p.user, p.auth, p.jump, p.tags,
                    p.favorite, p.version
                ],
            )
            .map_err(unavailable)?;
        if changed != 1 {
            return Err(CONFLICT.into());
        }
        tx.commit().map_err(unavailable)?;
        p.version += 1;
        Ok(p)
    }
}
