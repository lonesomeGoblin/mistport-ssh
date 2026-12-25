pub(in crate::ssh::sftp) mod service;

use super::{
    super::writer::{Change, apply, validate},
    *,
};
use service::{Behavior, session};
use std::sync::atomic::Ordering;

async fn entries(s: &RawSftpSession) -> Vec<Entry> {
    let Page::Directory { path, entries } = browse(s, None).await.unwrap() else {
        panic!("home must be a directory")
    };
    assert_eq!(path, "/");
    entries
}

fn version(entries: &[Entry], name: &str) -> String {
    entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap()
        .revision
        .clone()
        .unwrap()
}

async fn note(s: &RawSftpSession, expected: &str) -> String {
    let Page::Text { revision, text, .. } = browse(s, Some("/note")).await.unwrap() else {
        panic!("missing note")
    };
    assert_eq!(text, expected);
    revision
}

fn save(revision: String, text: &str) -> Change {
    Change::Save {
        path: "/note".into(),
        revision,
        text: text.into(),
    }
}

#[test]
fn strict_inputs_before_io() {
    for path in [
        "",
        "rel",
        "/a/",
        "//",
        "/./b",
        "/../foo",
        "/a\\b",
        "/x\u{202e}bad",
        "/\0",
        "/a\nb",
    ] {
        assert_eq!(validate_path(path), Err(Fault::Invalid));
    }
    assert_eq!(
        validate_path(&"/a".repeat(MAX_DEPTH + 1)),
        Err(Fault::Limit)
    );
    assert_eq!(validate_name(&"文".repeat(86)), Err(Fault::Limit));
    assert_eq!(validate_text(&"a".repeat(MAX_TEXT + 1)), Err(Fault::Limit));
    assert_eq!(validate_text("a\0b"), Err(Fault::Binary));
    validate_text("汉字\r\n\t").unwrap();
    validate_path("/dir/文件 1.txt").unwrap();
    let rev = "a".repeat(64);
    for change in [
        Change::Mkdir { path: "/".into() },
        Change::Rename {
            path: "/a".into(),
            revision: rev.clone(),
            name: "../oops".into(),
        },
        Change::Rename {
            path: "/a".into(),
            revision: rev,
            name: "a".into(),
        },
        save("invalid".into(), "text"),
    ] {
        assert_eq!(validate(&change), Err(Fault::Invalid));
    }
    let fields = [("kind", "create"), ("path", "/a"), ("overwrite", "true")];
    let input =
        serde::de::value::MapDeserializer::<_, serde::de::value::Error>::new(fields.into_iter());
    assert!(<Change as serde::Deserialize>::deserialize(input).is_err());
}

#[test]
fn revision_ignores_atime_but_covers_path_metadata_and_content() {
    let mut attrs = FileAttributes {
        permissions: Some(0o104755),
        ..FileAttributes::empty()
    };
    assert_eq!(permissions(&attrs), "-rwsr-xr-x");
    let old = revision("/a", &attrs, Some("old"));
    attrs.atime = Some(999);
    assert_eq!(old, revision("/a", &attrs, Some("old")));
    assert_ne!(old, revision("/a", &attrs, None));
    assert_ne!(old, revision("/b", &attrs, Some("old")));
    assert_ne!(old, revision("/a", &attrs, Some("new")));
    attrs.mtime = Some(999);
    assert_ne!(old, revision("/a", &attrs, Some("old")));
}

#[tokio::test]
async fn browse_list_short_reads_and_unsafe_entries() {
    let (s, open) = session(Behavior::Normal).await;
    let list = entries(&s).await;
    assert_eq!(list.first().unwrap().name, "folder");
    let link = list.iter().find(|e| e.name == "link").unwrap();
    assert!(link.kind == Kind::Other && link.revision.is_none());
    assert_eq!(link.permissions, "lrwxrwxrwx");
    note(&s, "old").await;
    for (name, err) in [
        ("/link", Fault::Unsupported),
        ("/link/x", Fault::Unsupported),
        ("/missing", Fault::Missing),
        ("/binary", Fault::Binary),
        ("/huge", Fault::Limit),
    ] {
        assert_eq!(browse(&s, Some(name)).await.err(), Some(err));
    }
    assert_eq!(open.load(Ordering::SeqCst), 0);
    for (behavior, path, err) in [
        (Behavior::InvalidName, "/", Fault::Invalid),
        (Behavior::Truncated, "/note", Fault::Changed),
    ] {
        let (s, open) = session(behavior).await;
        assert_eq!(browse(&s, Some(path)).await.err(), Some(err));
        assert_eq!(open.load(Ordering::SeqCst), 0);
    }
}

#[tokio::test]
async fn create_rename_remove_and_protect_existing_entries() {
    let (s, open) = session(Behavior::Normal).await;
    let create = Change::Create {
        path: "/新".into()
    };
    assert!(
        matches!(apply(&s,&create,false).await.unwrap(),Page::Text{text,..} if text.is_empty())
    );
    assert_eq!(apply(&s, &create, false).await.err(), Some(Fault::Changed));
    let mkdir = Change::Mkdir {
        path: "/empty".into(),
    };
    let Page::Directory { entries: list, .. } = apply(&s, &mkdir, false).await.unwrap() else {
        panic!()
    };
    for (name, expected) in [("note", Some(Fault::Changed)), ("moved", None)] {
        let change = Change::Rename {
            path: "/新".into(),
            revision: version(&list, "新"),
            name: name.into(),
        };
        assert_eq!(apply(&s, &change, false).await.err(), expected);
    }
    let list = entries(&s).await;
    assert!(!list.iter().any(|e| e.name == "新"));
    for (name, expected) in [
        ("folder", Some(Fault::Denied)),
        ("empty", None),
        ("moved", None),
    ] {
        let change = Change::Remove {
            path: format!("/{name}"),
            revision: version(&list, name),
        };
        assert_eq!(apply(&s, &change, false).await.err(), expected);
    }
    let wrong_version = Change::Remove {
        path: "/note".into(),
        revision: version(&list, "moved"),
    };
    assert_eq!(
        apply(&s, &wrong_version, false).await.err(),
        Some(Fault::Changed)
    );
    let list = entries(&s).await;
    assert!(
        !list
            .iter()
            .any(|e| matches!(e.name.as_str(), "empty" | "moved"))
    );
    note(&s, "old").await;
    assert_eq!(open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn atomic_save_preserves_mode_and_blocks_stale_and_read_only_edits() {
    let (s, open) = session(Behavior::Normal).await;
    let old = note(&s, "old").await;
    let change = save(old.clone(), "new");
    assert_eq!(
        apply(&s, &change, false).await.err(),
        Some(Fault::Unsupported)
    );
    let Page::Text { revision, text, .. } = apply(&s, &change, true).await.unwrap() else {
        panic!()
    };
    assert_ne!(old, revision);
    assert_eq!(text, "new");
    assert_eq!(apply(&s, &change, true).await.err(), Some(Fault::Changed));
    let list = entries(&s).await;
    assert_eq!(
        list.iter().find(|e| e.name == "note").unwrap().permissions,
        "-rw-r-----"
    );
    let locked = Change::Save {
        path: "/locked".into(),
        text: "bad".into(),
        revision: old,
    };
    assert_eq!(apply(&s, &locked, true).await.err(), Some(Fault::Denied));
    assert_eq!(open.load(Ordering::SeqCst), 0);
    let (s, open) = session(Behavior::Normal).await;
    let large = "文件\r\n".repeat(MAX_TEXT / 8);
    let change = save(note(&s, "old").await, &large);
    apply(&s, &change, true).await.unwrap();
    note(&s, &large).await;
    assert_eq!(open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn directory_success_requires_observable_change() {
    let (s, open) = session(Behavior::StaleDirectory).await;
    let revision = version(&entries(&s).await, "note");
    for change in [
        Change::Mkdir {
            path: "/new".into(),
        },
        Change::Rename {
            path: "/note".into(),
            revision: revision.clone(),
            name: "new".into(),
        },
        Change::Remove {
            path: "/note".into(),
            revision,
        },
    ] {
        assert_eq!(
            apply(&s, &change, true).await.err(),
            Some(Fault::Unconfirmed)
        );
    }
    assert_eq!(open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn cleanup_does_not_remove_replaced_staging_file() {
    let (s, open) = session(Behavior::SwapTemp).await;
    let change = save(note(&s, "old").await, "draft");
    assert_eq!(
        apply(&s, &change, true).await.err(),
        Some(Fault::Unconfirmed)
    );
    let swapped = entries(&s)
        .await
        .into_iter()
        .find(|e| e.name.starts_with(".mistport-"))
        .unwrap();
    let path = format!("/{}", swapped.name);
    assert!(
        matches!(browse(&s, Some(&path)).await.unwrap(), Page::Text { text, .. } if text == "other")
    );
    note(&s, "old").await;
    assert_eq!(open.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn failed_staging_closes_and_cleans_without_overwriting_concurrent_edits() {
    for (behavior, failure, retained) in [
        (Behavior::EditWhileWriting, Fault::Changed, "new"),
        (Behavior::DenyWrite, Fault::Denied, "old"),
        (Behavior::DenyCommit, Fault::Denied, "old"),
        (Behavior::RefuseMode, Fault::Unsupported, "old"),
        (Behavior::DiskFull, Fault::Protocol, "old"),
    ] {
        let (s, open) = session(behavior).await;
        let change = save(note(&s, "old").await, "草稿");
        assert_eq!(apply(&s, &change, true).await.err(), Some(failure));
        note(&s, retained).await;
        assert!(
            !entries(&s)
                .await
                .iter()
                .any(|e| e.name.starts_with(".mistport-"))
        );
        assert_eq!(open.load(Ordering::SeqCst), 0);
    }
    let (s, open) = session(Behavior::LostReadBack).await;
    let change = save(note(&s, "old").await, "draft");
    assert_eq!(
        apply(&s, &change, true).await.err(),
        Some(Fault::Unconfirmed)
    );
    assert_eq!(open.load(Ordering::SeqCst), 0);
}
