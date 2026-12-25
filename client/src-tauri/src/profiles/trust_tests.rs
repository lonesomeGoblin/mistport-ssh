use super::*;

pub(super) fn key(value: &str) -> HostKey {
    HostKey {
        algorithm: "ssh-ed25519".into(),
        fingerprint: format!("SHA256:{}A", value.repeat(42)),
    }
}

pub(super) fn legacy(path: &TestDb) -> ProfileStore {
    let db = Connection::open(&path.0).unwrap();
    db.execute_batch(CREATE_PROFILES).unwrap();
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    ProfileStore { db }
}

#[test]
fn migrate_v1_preserves_profiles_without_trusting_hosts() {
    let path = TestDb::new();
    let mut db = legacy(&path);
    let gate = db.save(draft("gate")).unwrap();
    let mut leaf = draft("leaf");
    leaf.host = "leaf.invalid".into();
    leaf.jump = gate.id.clone();
    let leaf = db.save(leaf).unwrap();
    drop(db);
    let db = path.open();
    assert_eq!(db.route_keys(&leaf, &gate).unwrap(), (None, None));
    assert!(db.list().unwrap() == [gate, leaf]);
    assert_eq!(
        db.db
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        4
    );
}

#[test]
fn invalid_legacy_data_rolls_back_table_and_version() {
    let path = TestDb::new();
    let mut db = legacy(&path);
    db.save(draft("one")).unwrap();
    db.db
        .execute("UPDATE profiles SET name_key='broken'", [])
        .unwrap();
    drop(db);
    assert_eq!(
        ProfileStore::open(&path.0).err().as_deref(),
        Some(INCOMPATIBLE)
    );
    let db = Connection::open(&path.0).unwrap();
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT name FROM profiles", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "one"
    );
    let missing: bool = db
        .query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM sqlite_schema WHERE name IN ('host_keys','profile_logins'))",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(missing);
}

#[test]
fn trust_survives_restart_for_same_endpoint_only() {
    let path = TestDb::new();
    let mut db = path.open();
    let first = db.save(draft("first")).unwrap();
    let trusted = key("+");
    assert_eq!(db.trusted(&first).unwrap(), None);
    db.remember(&first, &trusted).unwrap();
    drop(db);
    let mut db = path.open();
    let mut second = draft("alt");
    second.user = "other".into();
    second.host = "TEST.EXAMPLE.INVALID".into();
    let mut other = db.save(second).unwrap();
    assert_eq!(db.trusted(&other).unwrap(), Some(trusted.clone()));
    other.port = "2222".into();
    let mut other = db.save(other).unwrap();
    assert_eq!(db.trusted(&other).unwrap(), None);
    db.remember(&other, &key("B")).unwrap();
    other.port = "22".into();
    other.host.push('.');
    let absolute = db.save(other).unwrap();
    assert_eq!(db.trusted(&absolute).unwrap(), None);
    assert_eq!(db.trusted(&first).unwrap(), Some(trusted));
}

#[test]
fn equivalent_ipv6_addresses_use_the_same_trust_record() {
    let path = TestDb::new();
    let mut db = path.open();
    let mut a = draft("a");
    a.host = "2001:0DB8:0:0:0:0:0:1".into();
    let a = db.save(a).unwrap();
    db.remember(&a, &key("/")).unwrap();
    let mut b = draft("b");
    b.host = "2001:db8::1".into();
    let b = db.save(b).unwrap();
    assert_eq!(db.trusted(&b).unwrap(), Some(key("/")));
    assert!(db.remember(&b, &key("A")).is_err());
}

#[test]
fn stale_or_forged_answers_never_mark_an_endpoint_trusted() {
    let path = TestDb::new();
    let mut db = path.open();
    let original = db.save(draft("original")).unwrap();
    let mut changed = original.clone();
    changed.host = "other.example.invalid".into();
    assert!(db.trusted(&changed).is_err());
    assert!(db.remember(&changed, &key("A")).is_err());
    let newer = db.save(original.clone()).unwrap();
    assert!(db.trusted(&original).is_err());
    assert!(db.remember(&original, &key("A")).is_err());
    assert_eq!(db.trusted(&newer).unwrap(), None);
}

#[test]
fn conflicting_first_trust_decisions_cannot_overwrite_each_other() {
    let path = TestDb::new();
    let mut a = path.open();
    let mut b = path.open();
    let profile = a.save(draft("concurrent")).unwrap();
    assert_eq!(a.trusted(&profile).unwrap(), None);
    assert_eq!(b.trusted(&profile).unwrap(), None);
    let barrier = std::sync::Barrier::new(2);
    let (left, right) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            barrier.wait();
            a.remember(&profile, &key("L"))
        });
        barrier.wait();
        let other = b.remember(&profile, &key("R"));
        (worker.join().unwrap(), other)
    });
    assert_ne!(left.is_ok(), right.is_ok());
    let saved = if left.is_ok() { key("L") } else { key("R") };
    let loser = if left.is_ok() { key("R") } else { key("L") };
    a.remember(&profile, &saved).unwrap();
    assert!(b.remember(&profile, &loser).is_err());
    assert_eq!(path.open().trusted(&profile).unwrap(), Some(saved));
}

#[test]
fn reject_malformed_trust_input_and_damaged_records() {
    let path = TestDb::new();
    let mut db = path.open();
    let profile = db.save(draft("bad")).unwrap();
    let mut bad_algorithm = key("A");
    bad_algorithm.algorithm = "ssh-rsa".into();
    let mut bad_bits = key("A");
    bad_bits.fingerprint.pop();
    bad_bits.fingerprint.push('B');
    for invalid in [bad_algorithm, bad_bits, key("!"), key("")] {
        assert!(db.remember(&profile, &invalid).is_err());
    }
    assert_eq!(db.trusted(&profile).unwrap(), None);
    db.remember(&profile, &key("A")).unwrap();
    db.db
        .execute(
            "UPDATE host_keys SET fingerprint=?1",
            [key("!").fingerprint],
        )
        .unwrap();
    assert!(db.trusted(&profile).is_err());
    assert!(db.remember(&profile, &key("A")).is_err());
    assert!(ProfileStore::open(&path.0).is_err());
}
