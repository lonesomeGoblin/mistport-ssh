//! Rebuild both credential targets from the stored route on each open.
use super::{Target, packed_input};
use crate::profiles::{HostKey, Profile, ProfileStore};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

fn version(path: &Path) -> i32 {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

struct Route {
    leaf: Profile,
    gate: Profile,
    leaf_key: HostKey,
    gate_key: HostKey,
}

impl Route {
    fn load(store: &ProfileStore) -> Self {
        let rows = store.list().unwrap();
        let [leaf, gate] = rows.as_slice() else {
            panic!("expected a single-hop route")
        };
        let (leaf_key, gate_key) = store.route_keys(leaf, gate).unwrap();
        assert!(leaf.order > 0 && gate.order > 0);
        assert_eq!(gate_key, store.trusted(gate).unwrap());
        Self {
            leaf: leaf.clone(),
            gate: gate.clone(),
            leaf_key: leaf_key.unwrap(),
            gate_key: gate_key.unwrap(),
        }
    }

    fn targets(&self, namespace: &str) -> [Target; 2] {
        let direct = Target::new(&self.gate, &self.gate_key, None, false).unwrap();
        let hop = (&self.gate, &self.gate_key);
        let through = Target::new(&self.leaf, &self.leaf_key, Some(hop), false).unwrap();
        assert_ne!(direct.name, through.name);
        [direct, through].map(|mut target| {
            target.name = format!("{namespace}:{}", target.name);
            target
        })
    }

    fn changed_targets(mut self, namespace: &str) -> [Target; 3] {
        let user = self.leaf.user.clone();
        self.leaf.user.push('2');
        let [_, other_leaf] = self.targets(namespace);
        self.leaf.user = user;
        self.gate_key.fingerprint.replace_range(7..8, "C");
        let [other_gate, via_other] = self.targets(namespace);
        [other_leaf, other_gate, via_other]
    }
}

#[test]
fn v3_password_bindings_survive_migration() {
    let (path, legacy) = ProfileStore::v3_password_route();
    let namespace = "synthetic";
    let [direct, through] = Route::load(&legacy).targets(namespace);
    drop(legacy);
    assert_eq!(version(path.as_ref()), 3);
    // Exercise the Windows packing and authorization path without any vault I/O.
    let input = |t: &Target| t.unpack(&packed_input(&t.user, "雾港"), true).unwrap();
    let first = input(&direct);
    let second = input(&through);
    let route = Route::load(&ProfileStore::open(path.as_ref()).unwrap());
    assert_eq!(version(path.as_ref()), 4);
    let [gate, leaf] = route.targets(namespace);
    assert_eq!(gate.authorize_save(&first), Ok(true));
    assert_eq!(leaf.authorize_save(&second), Ok(true));
    assert!(leaf.authorize_save(&first).is_err());
    assert!(gate.authorize_save(&second).is_err());

    let [other_leaf, other_gate, via_other] = route.changed_targets(namespace);
    assert!(other_leaf.authorize_save(&second).is_err());
    assert!(other_gate.authorize_save(&first).is_err());
    assert!(via_other.authorize_save(&second).is_err());
}

#[cfg(feature = "hosted-vault-test")]
#[test]
fn hosted_vault_migration() {
    use super::{Cleanup, Zeroizing, require_disposable_runner};

    require_disposable_runner();
    let namespace = format!("MistportSSH:test:{}", uuid::Uuid::new_v4());
    let (path, legacy) = ProfileStore::v3_password_route();
    let original = Route::load(&legacy).targets(&namespace);
    let records = original.each_ref().map(|target| {
        let mut cleanup = Cleanup::for_empty(target);
        let value = Zeroizing::new(uuid::Uuid::new_v4().to_string());
        let secret = target
            .unpack(&packed_input(&target.user, &value), true)
            .unwrap();
        target.persist(&secret).unwrap();
        cleanup.must_exist = true;
        (cleanup, value)
    });
    drop(legacy);
    assert_eq!(version(path.as_ref()), 3);

    // The first open migrates v3 to v4. Reopen after a metadata-only edit.
    let mut current = ProfileStore::open(path.as_ref()).unwrap();
    let mut route = Route::load(&current);
    let check = |route: &Route| {
        for (target, (_, expected)) in route.targets(&namespace).iter().zip(&records) {
            let saved = target.read().unwrap().unwrap();
            assert!(!saved.should_save() && saved.expose() == expected.as_str());
        }
    };
    check(&route);
    let favorite = !route.gate.favorite;
    route.gate.favorite = favorite;
    current.save(route.gate).unwrap();
    drop(current);

    let route = Route::load(&ProfileStore::open(path.as_ref()).unwrap());
    assert_eq!(version(path.as_ref()), 4);
    assert_eq!(route.gate.favorite, favorite);
    check(&route);
    for target in route.changed_targets(&namespace) {
        assert!(target.read().unwrap().is_none());
    }
    let database = std::fs::read(path.as_ref()).unwrap();
    for (_, value) in &records {
        assert!(!database.windows(value.len()).any(|w| w == value.as_bytes()));
    }
    drop(records);
    for target in original {
        assert!(target.read().unwrap().is_none());
    }
}
