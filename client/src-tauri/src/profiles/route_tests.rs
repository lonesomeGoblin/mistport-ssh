use super::{trust_tests::key, *};
use std::sync::Barrier;

fn route(db: &mut ProfileStore) -> (Profile, Profile) {
    let mut jump = draft("gateway");
    jump.host = "gateway.invalid".into();
    let jump = db.save(jump).unwrap();
    let mut target = draft("target");
    target.jump = jump.id.clone();
    (db.save(target).unwrap(), jump)
}

fn assert_rejected(db: &mut ProfileStore, target: &Profile, jump: &Profile) {
    assert!(db.route_keys(target, jump).is_err());
    assert!(db.remember_via(target, jump, &key("G"), &key("T")).is_err());
    assert!(db.record_login(target, Some(jump)).is_err());
}

#[test]
fn target_trust_requires_the_verified_gateway_and_cannot_be_replaced() {
    let path = TestDb::new();
    let mut db = path.open();
    let (target, jump) = route(&mut db);
    assert_eq!(db.route_keys(&target, &jump).unwrap(), (None, None));
    assert!(db.trusted(&target).is_err());
    assert!(db.remember(&target, &key("T")).is_err());
    assert!(
        db.remember_via(&target, &jump, &key("G"), &key("T"))
            .is_err()
    );
    db.remember(&jump, &key("G")).unwrap();
    for (gateway, destination) in [("X", "T"), ("!", "T"), ("G", "!")] {
        assert!(
            db.remember_via(&target, &jump, &key(gateway), &key(destination))
                .is_err()
        );
    }
    assert_eq!(
        db.route_keys(&target, &jump).unwrap(),
        (None, Some(key("G")))
    );
    db.remember_via(&target, &jump, &key("G"), &key("T"))
        .unwrap();
    db.remember_via(&target, &jump, &key("G"), &key("T"))
        .unwrap();
    assert!(
        db.remember_via(&target, &jump, &key("G"), &key("X"))
            .is_err()
    );
    assert!(
        db.remember_via(&target, &jump, &key("X"), &key("T"))
            .is_err()
    );
    assert_eq!(
        path.open().route_keys(&target, &jump).unwrap(),
        (Some(key("T")), Some(key("G")))
    );
}

#[test]
fn require_the_exact_single_hop_even_when_a_second_profile_shares_its_key() {
    let path = TestDb::new();
    let mut db = path.open();
    let (target, mut jump) = route(&mut db);
    db.remember(&jump, &key("G")).unwrap();
    let mut other = draft("other gateway");
    other.host = jump.host.clone();
    let other = db.save(other).unwrap();
    assert_eq!(db.trusted(&other).unwrap(), Some(key("G")));
    assert_rejected(&mut db, &target, &other);
    assert_rejected(&mut db, &jump, &target);
    assert!(db.record_login(&target, None).is_err());
    assert!(db.record_login(&jump, Some(&other)).is_err());
    let mut forged = target.clone();
    forged.user = "other".into();
    assert_rejected(&mut db, &forged, &jump);
    let mut forged = jump.clone();
    forged.favorite = !forged.favorite;
    assert_rejected(&mut db, &target, &forged);
    assert!(db.list().unwrap().iter().all(|row| row.order == 0));
    assert_eq!(db.route_keys(&target, &jump).unwrap().0, None);

    // Simulate a nested reference inserted after the database was opened.
    db.db
        .execute(
            "UPDATE profiles SET jump_id=?1 WHERE id=?2",
            params![other.id, jump.id],
        )
        .unwrap();
    jump.jump = other.id;
    assert_rejected(&mut db, &target, &jump);
}

#[test]
fn self_hop_is_decided_by_canonical_host_and_port_not_profile_id() {
    for (a, b) in [
        ("TEST.invalid", "test.invalid"),
        ("2001:0DB8:0:0::1", "2001:db8::1"),
    ] {
        let path = TestDb::new();
        let mut db = path.open();
        let mut jump = draft("jump");
        jump.host = a.into();
        let jump = db.save(jump).unwrap();
        db.remember(&jump, &key("G")).unwrap();
        let mut target = draft("target");
        target.host = b.into();
        target.jump = jump.id.clone();
        target.user = "another-user".into();
        let mut target = db.save(target).unwrap();
        assert_rejected(&mut db, &target, &jump);
        target.port = "2222".into();
        let target = db.save(target).unwrap();
        assert_eq!(
            db.route_keys(&target, &jump).unwrap(),
            (None, Some(key("G")))
        );
    }
}

#[test]
fn history_is_not_a_version_change_but_a_gateway_edit_invalidates_the_old_route() {
    let path = TestDb::new();
    let mut db = path.open();
    let mut editor = path.open();
    let (target, jump) = route(&mut db);
    db.remember(&jump, &key("G")).unwrap();
    let ms = editor.record_login(&target, Some(&jump)).unwrap();
    editor.record_login(&jump, None).unwrap();
    assert_eq!(
        db.route_keys(&target, &jump).unwrap(),
        (None, Some(key("G")))
    );
    let mut updated = jump.clone();
    updated.favorite = true;
    let updated = editor.save(updated).unwrap();
    assert_rejected(&mut db, &target, &jump);
    assert_eq!(db.list().unwrap()[1].order, ms);
    assert_eq!(db.route_keys(&target, &updated).unwrap().0, None);
    let mut changed = target.clone();
    changed.tags = "new".into();
    let changed = editor.save(changed).unwrap();
    assert_rejected(&mut db, &target, &updated);
    db.remember_via(&changed, &updated, &key("G"), &key("T"))
        .unwrap();
    db.record_login(&changed, Some(&updated)).unwrap();
}

#[test]
fn racing_gateway_rebind_cannot_leave_a_login_for_the_previous_route() {
    let path = TestDb::new();
    let mut editor = path.open();
    let mut recorder = path.open();
    let (target, jump) = route(&mut editor);
    editor.remember(&jump, &key("G")).unwrap();
    let mut edit = jump.clone();
    edit.user = "another-user".into();
    let barrier = Barrier::new(2);
    let (result, updated) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            barrier.wait();
            recorder.record_login(&target, Some(&jump))
        });
        barrier.wait();
        let saved = editor.save(edit).unwrap();
        (worker.join().unwrap(), saved)
    });
    if let Err(error) = result {
        assert_eq!(error, CONFLICT);
    }
    // If login won the lock, the subsequent rebind must have removed it.
    assert_rejected(&mut recorder, &target, &jump);
    assert_eq!(
        recorder.route_keys(&target, &updated).unwrap(),
        (None, Some(key("G")))
    );
    assert!(path.open().list().unwrap() == [updated, target]);
}

#[test]
fn racing_first_confirmations_only_allow_one_target_key() {
    let path = TestDb::new();
    let mut first = path.open();
    let mut second = path.open();
    let (target, jump) = route(&mut first);
    first.remember(&jump, &key("G")).unwrap();
    let barrier = Barrier::new(2);
    let (a, b) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            barrier.wait();
            first.remember_via(&target, &jump, &key("G"), &key("A"))
        });
        barrier.wait();
        let other = second.remember_via(&target, &jump, &key("G"), &key("B"));
        (worker.join().unwrap(), other)
    });
    assert_ne!(a.is_ok(), b.is_ok());
    let winner = if a.is_ok() { key("A") } else { key("B") };
    assert_eq!(
        path.open().route_keys(&target, &jump).unwrap(),
        (Some(winner), Some(key("G")))
    );
}

#[test]
fn malformed_stored_key_on_either_endpoint_fails_closed() {
    let path = TestDb::new();
    let mut db = path.open();
    let (target, jump) = route(&mut db);
    db.remember(&jump, &key("G")).unwrap();
    db.remember_via(&target, &jump, &key("G"), &key("T"))
        .unwrap();
    for (profile, original) in [(&jump, key("G")), (&target, key("T"))] {
        let update = "UPDATE host_keys SET fingerprint=?1 WHERE host=?2";
        db.db
            .execute(update, params![key("!").fingerprint, profile.host])
            .unwrap();
        assert!(db.route_keys(&target, &jump).is_err());
        assert!(
            db.remember_via(&target, &jump, &key("G"), &key("T"))
                .is_err()
        );
        db.db
            .execute(update, params![original.fingerprint, profile.host])
            .unwrap();
    }
}
