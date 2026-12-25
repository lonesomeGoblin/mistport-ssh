use super::*;

pub(super) fn profile() -> Profile {
    Profile {
        id: "1".repeat(32),
        version: 1,
        name: "示例".into(),
        group: "测试环境".into(),
        host: "box.example".into(),
        port: "22".into(),
        user: "demo".into(),
        auth: "password".into(),
        key: String::new(),
        jump: String::new(),
        tags: String::new(),
        cert: String::new(),
        favorite: false,
        used: String::new(),
        order: 1,
    }
}

pub(super) fn key() -> HostKey {
    HostKey {
        algorithm: "ssh-ed25519".into(),
        fingerprint: format!("SHA256:{}", "A".repeat(43)),
    }
}

fn direct(p: &Profile) -> String {
    Target::new(p, &key(), None, false).unwrap().name
}

#[test]
fn stable_across_metadata_and_equivalent_address_spellings() {
    let mut p = profile();
    let first = direct(&p);
    // A change to this independent v1 vector would strand existing vault entries.
    assert_eq!(
        first,
        "MistportSSH:password:v1:release:0305f3f2f77f8c12bde219e1842eb8306c2f5554fc4775fab5bf88158f3dc376"
    );
    p.version += 1;
    p.name = "新名称".into();
    p.favorite = true;
    p.host.make_ascii_uppercase();
    assert_eq!(direct(&p), first);
    p.host.push('.');
    assert_ne!(direct(&p), first);
    p.host = "2001:0db8::0001".into();
    let ip = direct(&p);
    p.host = "2001:db8::1".into();
    assert_eq!(direct(&p), ip);
}

#[test]
fn isolates_every_identity_field_and_rejects_unverified_input() {
    let p = profile();
    let name = direct(&p);
    assert!(!name.contains(&p.host) && !name.contains(&p.user));
    assert_ne!(Target::new(&p, &key(), None, true).unwrap().name, name);
    for changed in [
        Profile {
            id: "a".repeat(32),
            ..p.clone()
        },
        Profile {
            host: "other.example".into(),
            ..p.clone()
        },
        Profile {
            port: "2222".into(),
            ..p.clone()
        },
        Profile {
            user: "Demo".into(),
            ..p.clone()
        },
    ] {
        assert_ne!(direct(&changed), name);
    }
    let mut changed = key();
    changed.fingerprint.replace_range(7..8, "B");
    assert_ne!(Target::new(&p, &changed, None, false).unwrap().name, name);
    changed.algorithm.clear();
    assert!(Target::new(&p, &changed, None, false).is_err());
    for invalid in [
        Profile {
            id: String::new(),
            version: 0,
            ..p.clone()
        },
        Profile {
            user: "demo\0extra".into(),
            ..p.clone()
        },
        Profile {
            auth: "agent".into(),
            ..p.clone()
        },
    ] {
        assert!(Target::new(&invalid, &key(), None, false).is_err());
    }
}

#[test]
fn binds_jump_identity_and_rejects_mismatched_paths() {
    let mut p = profile();
    let mut gate = Profile {
        id: "2".repeat(32),
        host: "hop.example".into(),
        ..profile()
    };
    let direct = direct(&p);
    let through = |p: &Profile, gate: &Profile, gate_key: &HostKey| {
        Target::new(p, &key(), Some((gate, gate_key)), false).map(|t| t.name)
    };
    assert!(through(&p, &gate, &key()).is_err());
    p.jump.clone_from(&gate.id);
    assert!(Target::new(&p, &key(), None, false).is_err());
    let first = through(&p, &gate, &key()).unwrap();
    assert_ne!(first, direct);
    let mut changed = key();
    changed.fingerprint.replace_range(7..8, "B");
    assert_ne!(through(&p, &gate, &changed).unwrap(), first);
    gate.user.push('2');
    assert_ne!(through(&p, &gate, &key()).unwrap(), first);
    gate.jump = "3".repeat(32);
    assert!(through(&p, &gate, &key()).is_err());
}

#[test]
fn api_credentials_bind_provider_path_model_and_build() {
    let url = "https://api.example.com/v1/chat/completions";
    let name = |url, model, dev| Target::api(url, model, dev).unwrap().name;
    let id = name(url, "model-a", false);
    assert!(id.starts_with("MistportSSH:api:v1:release:"));
    assert!(!id.contains("model-a") && !id.contains("example"));
    assert_ne!(id, direct(&profile()));
    assert_ne!(id, name(url, "model-b", false));
    assert_ne!(id, name(url, "model-a", true));
    assert_ne!(
        id,
        name(
            "https://api.example.com/v2/chat/completions",
            "model-a",
            false
        )
    );
    assert_ne!(
        id,
        name(
            "https://other.example.com/v1/chat/completions",
            "model-a",
            false
        )
    );
}

#[test]
fn synthetic_inputs_never_authorize_storage() {
    let secret = Secret::synthetic(&"x".repeat(5));
    assert!(!secret.should_save());
    assert_eq!(secret.expose().len(), 5);
    let target = Target::new(&profile(), &key(), None, false).unwrap();
    assert_eq!(target.authorize_save(&secret), Ok(false));
}
