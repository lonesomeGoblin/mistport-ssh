use super::{
    trust_tests::{key, legacy},
    *,
};
use std::time::{SystemTime, UNIX_EPOCH};

fn v2(path: &TestDb) -> Profile {
    let mut store = legacy(path);
    let profile = store.save(draft("legacy")).unwrap();
    store.db.execute_batch(trust::CREATE_HOST_KEYS).unwrap();
    store
        .db
        .execute(
            "INSERT INTO host_keys(host,port,algorithm,fingerprint) VALUES(?1,22,'ssh-ed25519',?2)",
            params![profile.host, key("A").fingerprint],
        )
        .unwrap();
    store.db.pragma_update(None, "user_version", 2).unwrap();
    profile
}

#[test]
fn migrate_v2_preserves_profile_and_fingerprint_without_inventing_login() {
    let path = TestDb::new();
    let profile = v2(&path);
    let mut db = path.open();
    assert_eq!(
        db.db
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        4
    );
    assert!(db.list().unwrap() == [profile.clone()]);
    assert_eq!(db.trusted(&profile).unwrap(), Some(key("A")));
    let ms = db.record_login(&profile, None).unwrap();
    drop(db);
    let db = path.open();
    let saved = db.list().unwrap().pop().unwrap();
    assert_eq!(saved.order, ms);
    assert_eq!(saved.version, profile.version);
    assert!(saved.used.is_empty());
    assert_eq!(db.trusted(&profile).unwrap(), Some(key("A")));
}

#[test]
fn malformed_v2_rolls_back_history_and_does_not_modify_prior_records() {
    for damage in [
        "UPDATE profiles SET name_key='wrong'",
        "UPDATE host_keys SET fingerprint=replace(fingerprint,'A','!')",
        "ALTER TABLE host_keys ADD COLUMN extra TEXT",
        "ALTER TABLE profiles ADD COLUMN extra TEXT",
    ] {
        let path = TestDb::new();
        v2(&path);
        let db = Connection::open(&path.0).unwrap();
        db.execute_batch(damage).unwrap();
        drop(db);
        let before = fs::read(&path.0).unwrap();
        assert!(ProfileStore::open(&path.0).is_err());
        assert_eq!(fs::read(&path.0).unwrap(), before);
        let db = Connection::open(&path.0).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            2
        );
        assert!(!db.table_exists(None, "profile_logins").unwrap());
    }
}

#[test]
fn reject_altered_or_damaged_history_before_serving_profiles() {
    for damage in [
        "ALTER TABLE profile_logins ADD COLUMN extra TEXT",
        "PRAGMA foreign_keys=OFF; UPDATE profile_logins SET profile_id='missing'",
        "PRAGMA ignore_check_constraints=ON; UPDATE profile_logins SET login_ms=-1",
        "PRAGMA ignore_check_constraints=ON; UPDATE profile_logins SET login_ms=8640000000000001",
        "PRAGMA user_version=5",
    ] {
        let path = TestDb::new();
        let mut db = path.open();
        let p = db.save(draft("test")).unwrap();
        db.record_login(&p, None).unwrap();
        db.db.execute_batch(damage).unwrap();
        drop(db);
        assert_eq!(
            ProfileStore::open(&path.0).err().as_deref(),
            Some(INCOMPATIBLE)
        );
    }
}

#[test]
fn concurrent_login_does_not_invalidate_trust_or_let_an_edit_forge_history() {
    let path = TestDb::new();
    let mut db = path.open();
    let mut second = path.open();
    let first = db.save(draft("test")).unwrap();
    let now = || {
        i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap()
    };
    let start = now();
    let ms = second.record_login(&first, None).unwrap();
    assert!((start..=now()).contains(&ms));
    db.remember(&first, &key("A")).unwrap();
    let again = db.record_login(&first, None).unwrap();
    assert_eq!(second.trusted(&first).unwrap(), Some(key("A")));

    let mut edit = first.clone();
    edit.name = "renamed".into();
    edit.group = "个人项目".into();
    edit.tags = "source".into();
    edit.favorite = true;
    edit.order = i64::MAX;
    edit.used = "伪造".into();
    let saved = second.save(edit).unwrap();
    assert_eq!(saved.order, again);
    assert_eq!(saved.version, first.version + 1);
    assert!(saved.used.is_empty());
    assert_eq!(
        db.record_login(&first, None).err().as_deref(),
        Some(CONFLICT)
    );
    assert_eq!(db.trusted(&first).err().as_deref(), Some(CONFLICT));
    assert!(path.open().list().unwrap() == [saved]);
}

#[test]
fn stale_missing_or_forged_bindings_cannot_record_login() {
    let path = TestDb::new();
    let mut db = path.open();
    let profile = db.save(draft("host")).unwrap();
    for field in ["id", "version", "user", "host", "port", "auth", "jump"] {
        let mut other = profile.clone();
        match field {
            "id" => other.id = "0".repeat(32),
            "version" => other.version += 1,
            "user" => other.user = "other".into(),
            "host" => other.host = "elsewhere.invalid".into(),
            "port" => other.port = "2222".into(),
            "auth" => other.auth = "password".into(),
            _ => other.jump = "1".repeat(32),
        }
        assert_eq!(
            db.record_login(&other, None).err().as_deref(),
            Some(CONFLICT)
        );
    }
    assert!(db.list().unwrap() == [profile]);
}

#[test]
fn rebinding_clears_only_the_affected_route() {
    let path = TestDb::new();
    let mut db = path.open();
    let mut gate = db.save(draft("gate")).unwrap();
    let mut target = db.save(draft("target")).unwrap();
    let other = db.save(draft("unrelated")).unwrap();
    let other_time = db.record_login(&other, None).unwrap();
    for field in ["host", "port", "user", "auth", "jump"] {
        db.record_login(&target, None).unwrap();
        match field {
            "host" => target.host = "other.invalid".into(),
            "port" => target.port = "2022".into(),
            "user" => target.user = "other".into(),
            "auth" => target.auth = "password".into(),
            _ => target.jump = gate.id.clone(),
        }
        target = db.save(target).unwrap();
        assert_eq!(target.order, 0);
        assert_eq!(path.open().list().unwrap()[1].order, 0);
    }
    let target_time = db.record_login(&target, Some(&gate)).unwrap();
    db.record_login(&gate, None).unwrap();
    gate.favorite = true;
    gate = db.save(gate).unwrap();
    assert_eq!(db.list().unwrap()[1].order, target_time);
    gate.host = "gateway.invalid".into();
    db.save(gate).unwrap();
    let rows = path.open().list().unwrap();
    assert_eq!(
        rows.iter().map(|p| p.order).collect::<Vec<_>>(),
        [0, 0, other_time]
    );
    assert_eq!(rows[1].version, target.version);
}

#[test]
fn failed_rebind_rolls_back_the_history_deletion() {
    let path = TestDb::new();
    let mut db = path.open();
    let mut p = db.save(draft("host")).unwrap();
    let recorded = db.record_login(&p, None).unwrap();
    db.db.execute_batch("CREATE TEMP TRIGGER abort_edit BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    p.user = "different".into();
    assert!(db.save(p).is_err());
    let row = path.open().list().unwrap().pop().unwrap();
    assert_eq!(row.order, recorded);
    assert_eq!(row.version, 1);
}

#[test]
fn racing_metadata_edit_and_login_commit_in_one_order_only() {
    let path = TestDb::new();
    let mut editor = path.open();
    let mut recorder = path.open();
    let snapshot = editor.save(draft("race")).unwrap();
    let mut edit = snapshot.clone();
    edit.favorite = true;
    let barrier = std::sync::Barrier::new(2);
    let (login, saved) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            barrier.wait();
            recorder.record_login(&snapshot, None)
        });
        barrier.wait();
        let saved = editor.save(edit).unwrap();
        (worker.join().unwrap(), saved)
    });
    match login {
        Ok(ms) => assert_eq!(saved.order, ms),
        Err(error) => {
            assert_eq!(error, CONFLICT);
            assert_eq!(saved.order, 0);
        }
    }
    assert_eq!(saved.version, snapshot.version + 1);
    assert!(saved.favorite);
    assert!(path.open().list().unwrap() == [saved]);
}

#[test]
fn concurrent_successes_and_trust_recheck_share_a_configuration_version() {
    let path = TestDb::new();
    let mut first = path.open();
    let mut second = path.open();
    let profile = first.save(draft("parallel")).unwrap();
    first.remember(&profile, &key("A")).unwrap();
    let barrier = std::sync::Barrier::new(2);
    let (one, two) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            barrier.wait();
            first.record_login(&profile, None).unwrap()
        });
        barrier.wait();
        let other = second.record_login(&profile, None).unwrap();
        (worker.join().unwrap(), other)
    });
    let saved = path.open().list().unwrap().pop().unwrap();
    assert!([one, two].contains(&saved.order));
    assert_eq!(saved.version, profile.version);
    assert_eq!(second.trusted(&profile).unwrap(), Some(key("A")));
}
