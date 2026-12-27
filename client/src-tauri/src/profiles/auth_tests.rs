use super::{
    trust_tests::{key, legacy},
    *,
};

// Insert the destination first and bind it to a later gateway so a row-wise
// import with immediate foreign keys would fail. Keep the original rowids sparse.
fn legacy_route(path: &TestDb, auth: &str) -> ProfileStore {
    let mut store = legacy(path);
    let mut leaf = draft("leaf");
    leaf.auth = auth.into();
    let mut leaf = store.save(leaf).unwrap();
    let mut gate = draft("gateway");
    gate.auth = "password".into();
    gate.host = "jump.invalid".into();
    gate.favorite = true;
    let gate = store.save(gate).unwrap();
    store.db.execute_batch(trust::CREATE_HOST_KEYS).unwrap();
    store.db.execute_batch(history::CREATE_LOGINS).unwrap();
    store.db.pragma_update(None, "user_version", 3).unwrap();
    store
        .db
        .execute("UPDATE profiles SET rowid=99 WHERE id=?1", [&gate.id])
        .unwrap();
    leaf.jump = gate.id.clone();
    let leaf = store.save(leaf).unwrap();
    store.remember(&gate, &key("B")).unwrap();
    store
        .remember_via(&leaf, &gate, &key("B"), &key("A"))
        .unwrap();
    store.record_login(&leaf, Some(&gate)).unwrap();
    store.record_login(&gate, None).unwrap();
    store
}

fn v3(path: &TestDb) -> Vec<Profile> {
    legacy_route(path, "agent").list().unwrap()
}

#[cfg(windows)]
impl AsRef<Path> for TestDb {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

#[cfg(windows)]
impl ProfileStore {
    // Give the vault tests a legacy connection without opening it through the
    // current constructor, which would migrate the database before seeding.
    pub(crate) fn v3_password_route() -> (impl AsRef<Path>, Self) {
        let path = TestDb::new();
        let store = legacy_route(&path, "password");
        (path, store)
    }
}

#[test]
fn upgrade_preserves_order_jumps_trust_history_and_cascades() {
    let path = TestDb::new();
    let expected = v3(&path);
    let store = path.open();
    assert_eq!(
        store
            .db
            .query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
            .unwrap(),
        4
    );
    assert_eq!(
        store
            .db
            .query_row(
                "SELECT rowid FROM profiles WHERE name='gateway'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        99
    );
    assert!(store.list().unwrap() == expected);
    assert_eq!(
        store.route_keys(&expected[0], &expected[1]).unwrap(),
        (Some(key("A")), Some(key("B")))
    );
    drop(store);
    let mut store = path.open();
    assert!(store.list().unwrap() == expected);
    let mut leaf = expected[0].clone();
    leaf.auth = "cert".into();
    let leaf = store.save(leaf).unwrap();
    assert_eq!(leaf.order, 0);
    assert_eq!(leaf.jump, expected[1].id);
    assert_eq!(store.list().unwrap()[1].order, expected[1].order);
    store.record_login(&leaf, Some(&expected[1])).unwrap();
    assert!(
        store
            .db
            .execute("DELETE FROM profiles WHERE id=?1", [&leaf.jump])
            .is_err()
    );
    store
        .db
        .execute("DELETE FROM profiles WHERE id=?1", [&leaf.id])
        .unwrap();
    drop(store);
    assert!(path.open().list().unwrap() == expected[1..]);
}

#[test]
fn new_auth_kinds_must_not_sanitize_invalid_legacy_rows() {
    for version in 1..=3 {
        for auth in ["key", "cert"] {
            let path = TestDb::new();
            let mut old = legacy(&path);
            old.save(draft("legacy")).unwrap();
            if version >= 2 {
                old.db.execute_batch(trust::CREATE_HOST_KEYS).unwrap();
            }
            if version >= 3 {
                old.db.execute_batch(history::CREATE_LOGINS).unwrap();
            }
            old.db.pragma_update(None, "user_version", version).unwrap();
            old.db
                .execute_batch("PRAGMA ignore_check_constraints=ON")
                .unwrap();
            old.db
                .execute("UPDATE profiles SET auth=?1", [auth])
                .unwrap();
            drop(old);
            let original = fs::read(&path.0).unwrap();
            assert_eq!(
                ProfileStore::open(&path.0).err().as_deref(),
                Some(INCOMPATIBLE)
            );
            assert_eq!(fs::read(&path.0).unwrap(), original);
        }
    }
}

#[test]
fn malformed_v3_schema_or_data_cannot_upgrade() {
    for damage in [
        "ALTER TABLE profiles ADD COLUMN extra TEXT",
        "ALTER TABLE profile_logins ADD COLUMN extra TEXT",
        "ALTER TABLE host_keys ADD COLUMN extra TEXT",
        "UPDATE profiles SET name_key='wrong' WHERE name='leaf'",
        "UPDATE host_keys SET fingerprint=replace(fingerprint,'A','!')",
        "PRAGMA ignore_check_constraints=ON; UPDATE profile_logins SET login_ms=0",
        // SQLite converts nonzero INTEGER to true on read. The raw v4 table copy
        // must still fail and roll back both renames for this invalid v3 row.
        "PRAGMA ignore_check_constraints=ON; UPDATE profiles SET favorite=2",
        "PRAGMA foreign_keys=OFF; UPDATE profiles SET jump_id='missing' WHERE name='leaf'",
        "PRAGMA user_version=4",
    ] {
        let path = TestDb::new();
        v3(&path);
        let db = Connection::open(&path.0).unwrap();
        db.execute_batch(damage).unwrap();
        drop(db);
        let original = fs::read(&path.0).unwrap();
        assert!(ProfileStore::open(&path.0).is_err());
        assert_eq!(fs::read(&path.0).unwrap(), original);
    }
}

#[test]
fn changing_auth_invalidates_login_and_never_persists_file_references() {
    let path = TestDb::new();
    let mut store = path.open();
    let mut saved = store.save(draft("host")).unwrap();
    for auth in ["key", "cert", "password", "agent"] {
        store.record_login(&saved, None).unwrap();
        let mut edit = saved.clone();
        edit.auth = auth.into();
        for private_key in [true, false] {
            let mut invalid = edit.clone();
            if private_key {
                invalid.key = "private-path".into()
            } else {
                invalid.cert = "private-path".into()
            }
            let error = store.save(invalid).err().unwrap();
            assert!(!error.contains("private-path"));
        }
        assert!(store.list().unwrap()[0].order > 0);
        saved = store.save(edit).unwrap();
        assert_eq!(saved.auth, auth);
        assert_eq!(saved.order, 0);
        assert!(saved.key.is_empty() && saved.cert.is_empty());
        assert!(path.open().list().unwrap().first() == Some(&saved));
    }
    assert!(
        store
            .db
            .execute("UPDATE profiles SET auth='unknown'", [])
            .is_err()
    );
    let columns: i64 = store
        .db
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('profiles') WHERE name IN ('key','cert')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(columns, 0);
}

#[test]
fn rollback_after_rebuild_restores_the_complete_v3_database() {
    let path = TestDb::new();
    let expected = v3(&path);
    let original = fs::read(&path.0).unwrap();
    let mut db = Connection::open(&path.0).unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON;PRAGMA trusted_schema=OFF;")
        .unwrap();
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    migrate(&tx).unwrap();
    assert_eq!(
        tx.query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
            .unwrap(),
        4
    );
    assert!(tx.execute_batch("CREATE TABLE profiles(x)").is_err());
    tx.rollback().unwrap();
    drop(db);
    assert_eq!(fs::read(&path.0).unwrap(), original);
    assert!(path.open().list().unwrap() == expected);
}
