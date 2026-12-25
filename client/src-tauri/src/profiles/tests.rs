use super::*;
use std::path::PathBuf;

#[path = "auth_tests.rs"]
mod auth_tests;
#[path = "history_tests.rs"]
mod history_tests;
#[path = "route_tests.rs"]
mod route_tests;
#[path = "trust_tests.rs"]
mod trust_tests;

struct TestDb(PathBuf);

impl TestDb {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let file = std::env::temp_dir().join(format!(
            "mistport-profiles-{}-{}-{}.sqlite",
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::File::create_new(&file).unwrap();
        Self(file)
    }

    fn open(&self) -> ProfileStore {
        ProfileStore::open(&self.0).unwrap()
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        fs::remove_file(&self.0).unwrap();
    }
}

fn draft(name: &str) -> Profile {
    Profile {
        id: String::new(),
        version: 0,
        name: name.into(),
        group: "测试环境".into(),
        host: "Test.Example.invalid".into(),
        port: String::new(),
        user: "工程师".into(),
        auth: "agent".into(),
        jump: String::new(),
        key: String::new(),
        cert: String::new(),
        tags: " 测试 ".into(),
        favorite: false,
        used: "伪造的历史".into(),
        order: 999,
    }
}

#[test]
fn create_edit_and_reopen_preserve_identity_but_never_claim_success() {
    let path = TestDb::new();
    let mut store = path.open();
    assert!(store.list().unwrap().is_empty());
    let mut a = store.save(draft("  本机  ")).unwrap();
    assert_eq!(a.id.len(), 32);
    assert_eq!(a.version, 1);
    assert_eq!(a.name, "本机");
    assert_eq!(a.host, "test.example.invalid");
    assert_eq!(a.tags, "测试");
    assert_eq!(a.port, "22");
    assert!(a.used.is_empty() && a.order == 0);
    let id = a.id.clone();
    a.name = "已编辑".into();
    a.host = "::1".into();
    a.favorite = true;
    a.port = "65535".into();
    a.auth = "password".into();
    store.save(a).unwrap();
    drop(store);
    let rows = path.open().list().unwrap();
    assert_eq!(rows.len(), 1);
    let saved = &rows[0];
    assert_eq!(saved.id, id);
    assert_eq!(saved.version, 2);
    assert_eq!(saved.name, "已编辑");
    assert_eq!(saved.user, "工程师");
    assert_eq!(saved.auth, "password");
    assert_eq!(saved.host, "::1");
    assert_eq!(saved.port, "65535");
    assert!(saved.favorite && saved.used.is_empty() && saved.order == 0);
}

#[test]
fn reject_stale_writes_and_duplicate_names_across_connections() {
    let path = TestDb::new();
    let mut first = path.open();
    let mut second = path.open();
    let old = first.save(draft("ÄBC")).unwrap();
    assert_eq!(
        second.save(draft(" äbc ")).err().as_deref(),
        Some(DUPLICATE)
    );
    let mut edit = old.clone();
    edit.favorite = true;
    second.save(edit).unwrap();
    assert_eq!(first.save(old).err().as_deref(), Some(CONFLICT));
    let mut unknown = draft("unknown");
    unknown.version = 1;
    unknown.id = "0".repeat(32);
    assert_eq!(first.save(unknown).err().as_deref(), Some(CONFLICT));
    let rows = first.list().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].favorite);
}

#[test]
fn reject_cycles_and_second_hops_from_either_direction() {
    let path = TestDb::new();
    let mut store = path.open();
    let mut gate = store.save(draft("gate")).unwrap();
    let mut leaf = draft("leaf");
    leaf.jump = gate.id.clone();
    let leaf = store.save(leaf).unwrap();
    let mut other = store.save(draft("other")).unwrap();
    other.jump = leaf.id.clone();
    assert_eq!(
        store.save(other.clone()).err().as_deref(),
        Some(INVALID_JUMP)
    );
    for id in [gate.id.clone(), leaf.id.clone(), other.id, "0".repeat(32)] {
        gate.jump = id;
        assert_eq!(
            store.save(gate.clone()).err().as_deref(),
            Some(INVALID_JUMP)
        );
    }
    let rows = path.open().list().unwrap();
    assert!(rows[0].jump.is_empty());
    assert_eq!(rows[1].jump, rows[0].id);
}

#[test]
fn validate_input_before_writes_and_omit_private_values_from_errors() {
    let path = TestDb::new();
    let mut store = path.open();
    for bad in [
        "",
        "-x",
        "user@host",
        "host:22",
        "a..b",
        "999.1.2.3",
        "a\nb",
        "a/b",
    ] {
        let mut p = draft("test");
        p.host = bad.into();
        assert!(store.save(p).is_err());
    }
    for bad in ["0", "-1", "+1", "65536", "1.0", "2e1", "\n"] {
        let mut p = draft("test");
        p.port = bad.into();
        assert!(store.save(p).is_err());
    }
    for p in [draft(" "), draft(&"字".repeat(129)), draft("x\u{202e}y")] {
        assert!(store.save(p).is_err());
    }
    for field in ["user", "group", "auth", "key", "cert", "tags", "id"] {
        let mut p = draft("test");
        match field {
            "user" => p.user = "u@demo".into(),
            "group" => p.group = "unknown".into(),
            "auth" => p.auth = "unknown".into(),
            "key" => p.key = "private-value".into(),
            "cert" => p.cert = "private-value".into(),
            "tags" => p.tags = "a".repeat(513),
            _ => p.id = "bad".into(),
        }
        let error = store.save(p).err().unwrap();
        assert!(!error.contains("private-value"));
    }
    assert!(store.list().unwrap().is_empty());
    let mut p = draft("ok");
    p.host = "127.0.0.1".into();
    p.port = "1".into();
    store.save(p).unwrap();
}

#[test]
fn schema_and_version_rollback_together() {
    let path = TestDb::new();
    let mut db = Connection::open(&path.0).unwrap();
    let tx = db.transaction().unwrap();
    migrate(&tx).unwrap();
    assert!(tx.execute_batch("CREATE TABLE profiles(x)").is_err());
    tx.rollback().unwrap();
    for pragma in ["PRAGMA application_id", "PRAGMA user_version"] {
        assert_eq!(db.query_row(pragma, [], |r| r.get::<_, i32>(0)).unwrap(), 0);
    }
    drop(db);
    assert!(path.open().list().unwrap().is_empty());
}

#[test]
fn leave_foreign_and_newer_databases_intact() {
    for setup in [
        "CREATE TABLE unrelated(v)",
        "PRAGMA user_version=2",
        "PRAGMA user_version=3",
        "PRAGMA user_version=4",
        "PRAGMA user_version=5",
        "PRAGMA application_id=42",
    ] {
        let path = TestDb::new();
        let db = Connection::open(&path.0).unwrap();
        db.execute_batch(setup).unwrap();
        drop(db);
        let before = fs::read(&path.0).unwrap();
        assert_eq!(
            ProfileStore::open(&path.0).err().as_deref(),
            Some(INCOMPATIBLE)
        );
        assert_eq!(fs::read(&path.0).unwrap(), before);
    }
    assert!(ProfileStore::open(Path::new("relative.db")).is_err());
}

#[test]
fn version_ceiling_remains_readable_without_overflow() {
    let path = TestDb::new();
    let mut store = path.open();
    store.save(draft("ceiling")).unwrap();
    store
        .db
        .execute(
            "UPDATE profiles SET version=?1",
            [input::MAX_SAFE_INTEGER - 1],
        )
        .unwrap();
    let previous = store.list().unwrap().pop().unwrap();
    let latest = store.save(previous).unwrap();
    assert_eq!(latest.version, input::MAX_SAFE_INTEGER);
    assert_eq!(store.save(latest).err().as_deref(), Some(CONFLICT));
    assert_eq!(
        path.open().list().unwrap()[0].version,
        input::MAX_SAFE_INTEGER
    );
}

#[test]
fn a_matching_version_cannot_disguise_a_different_schema() {
    let path = TestDb::new();
    let db = Connection::open(&path.0).unwrap();
    db.execute_batch(&CREATE_PROFILES.replace("NOT NULL UNIQUE", "NOT NULL"))
        .unwrap();
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    drop(db);
    assert_eq!(
        ProfileStore::open(&path.0).err().as_deref(),
        Some(INCOMPATIBLE)
    );
}

#[test]
fn refuse_inconsistent_jump_relationships_on_read() {
    let path = TestDb::new();
    let mut store = path.open();
    let gate = store.save(draft("gate")).unwrap();
    let mut leaf = draft("leaf");
    leaf.jump = gate.id.clone();
    let leaf = store.save(leaf).unwrap();
    store
        .db
        .execute(
            "UPDATE profiles SET jump_id=?1 WHERE id=?2",
            params![leaf.id, gate.id],
        )
        .unwrap();
    assert_eq!(store.list().err().as_deref(), Some(INVALID_JUMP));
    store
        .db
        .execute_batch("PRAGMA foreign_keys=OFF; DELETE FROM profiles WHERE name='gate';")
        .unwrap();
    assert_eq!(path.open().list().err().as_deref(), Some(INVALID_JUMP));
}

#[test]
fn create_only_valid_app_directories() {
    let path = TestDb::new();
    let root = path.0.with_extension("app");
    let child = root.join("development");
    let db = child.join("profiles.sqlite3");
    assert!(ProfileStore::open(&root.join("..").join("invalid.sqlite")).is_err());
    assert!(!root.exists());
    assert!(ProfileStore::open(&path.0.join("child.sqlite")).is_err());
    assert!(ProfileStore::open(&db).unwrap().list().unwrap().is_empty());
    fs::remove_file(db).unwrap();
    fs::remove_dir(child).unwrap();
    fs::remove_dir(root).unwrap();
}
