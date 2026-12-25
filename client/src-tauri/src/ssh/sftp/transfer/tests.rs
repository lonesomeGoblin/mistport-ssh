use super::*;
use crate::credentials::files::windows::picker_test_dir;
use crate::ssh::sftp::reader::tests::service::{Behavior, session};
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

pub(super) fn fixture(
    direction: Direction,
    path: &Path,
    remote: &str,
    pause_after: usize,
) -> (stream::Stream, Progress, watch::Sender<Stage>) {
    let selection = local::open(path.to_str().unwrap(), direction).unwrap();
    let (stage, _) = watch::channel(Stage::Run("test".into()));
    let control = stage.clone();
    let count = AtomicUsize::new(0);
    let events = Channel::new(move |_| {
        if count.fetch_add(1, Ordering::SeqCst) + 1 == pause_after {
            control.send_replace(Stage::Pausing);
        }
        Ok(())
    });
    let p = Progress {
        events,
        id: uuid::Uuid::new_v4().to_string(),
        path: remote.to_owned(),
        bytes: 0,
        total: None,
        last: Instant::now(),
    };
    (stream::Stream::new(direction, selection), p, stage)
}

pub(super) fn fresh() -> PathBuf {
    picker_test_dir().join(format!("mistport-{}.bin", uuid::Uuid::new_v4()))
}

#[test]
fn abandon_only_releases_a_paused_upload_via_its_initial_session() {
    let dest = Path::new("destination");
    assert!(Action::Abandon.local_only("first", "first", None));
    assert!(!Action::Abandon.local_only("first", "other", None));
    assert!(!Action::Abandon.local_only("first", "first", Some(dest)));
    assert!(Action::Cancel.local_only("first", "first", Some(dest)));
    assert!(!Action::Cancel.local_only("first", "first", None));
    assert!(!Action::Resume.local_only("first", "first", None));
    for mut paused in [Stage::Paused, Stage::CleanupPending] {
        assert!(paused.command(Action::Abandon, "first".into()));
        assert!(matches!(paused, Stage::Abandoned));
        assert!(!paused.command(Action::Cancel, "first".into()));
        assert!(!paused.command(Action::Resume, "first".into()));
    }
    for mut stage in [
        Stage::Run("first".into()),
        Stage::Pausing,
        Stage::Cancel("first".into()),
        Stage::Publishing,
        Stage::Shutdown,
    ] {
        assert!(!stage.command(Action::Abandon, "first".into()));
    }
}

#[test]
fn pending_includes_the_native_picker_until_selection_finishes() {
    let queue = Transfers::default();
    assert!(!queue.pending());
    queue.0.lock().unwrap().choosing = true;
    assert!(queue.pending());
    queue.0.lock().unwrap().choosing = false;
    assert!(!queue.pending());
}

#[test]
fn terminal_and_cancelled_jobs_cannot_restart_a_transfer() {
    let mut stage = Stage::Run("first".into());
    assert!(stage.command(Action::Pause, "first".into()));
    assert!(!stage.command(Action::Resume, "first".into()));
    assert!(stage.command(Action::Cancel, "first".into()));
    assert!(!stage.command(Action::Resume, "second".into()));
    let mut pending = Stage::CleanupPending;
    assert!(pending.command(Action::Resume, "second".into()));
    assert!(matches!(pending,Stage::Cancel(id) if id=="second"));
    for mut stage in [Stage::Publishing, Stage::Shutdown] {
        assert!(!stage.command(Action::Cancel, "second".into()));
        assert!(!stage.command(Action::Resume, "second".into()));
    }
}

#[test]
fn path_does_not_expose_local_parent_or_accept_extra_ipc_fields() {
    let local = Path::new(r"C:\private\文件.bin");
    assert_eq!(
        remote_path(Direction::Upload, "/", local).unwrap(),
        "/文件.bin"
    );
    assert_eq!(remote_path(Direction::Download, "/a", local).unwrap(), "/a");
    assert_eq!(
        remote_path(Direction::Download, "/", local),
        Err(Problem::Invalid)
    );
    assert_eq!(
        remote_path(Direction::Upload, "/../b", local),
        Err(Problem::Invalid)
    );
    let input = serde::de::value::MapDeserializer::<_, serde::de::value::Error>::new(
        [
            ("requestId", "id"),
            ("sessionId", "test"),
            ("path", "/"),
            ("direction", "upload"),
            ("localPath", "secret"),
        ]
        .into_iter(),
    );
    assert!(Start::deserialize(input).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn binary_round_trip_resumes_by_verified_prefix_and_rejects_existing_target() {
    let (s, _) = session(Behavior::Normal).await;
    let src = fresh();
    let dst = fresh();
    let data: Vec<u8> = (0..=255).cycle().take(1024 * 1024 + 13).collect();
    fs::write(&src, &data).unwrap();
    let (mut upload, mut p, stage) = fixture(Direction::Upload, &src, "/新.bin", 2);
    assert_eq!(
        upload.copy(&s, &mut p, &stage).await,
        Err(Problem::Interrupted)
    );
    assert!(upload.has_partial());
    assert!(p.bytes > 0);
    assert!(s.lstat("/新.bin").await.is_err());
    stage.send_replace(Stage::Run("new".into()));
    upload.copy(&s, &mut p, &stage).await.unwrap();
    assert_eq!(p.bytes, data.len() as u64);
    assert!(!upload.has_partial());
    drop(upload);
    let (mut second, mut p, stage) = fixture(Direction::Upload, &src, "/新.bin", 0);
    assert_eq!(second.copy(&s, &mut p, &stage).await, Err(Problem::Exists));
    assert!(!second.has_partial());
    drop(second);
    fs::remove_file(&src).unwrap();
    let (mut download, mut p, stage) = fixture(Direction::Download, &dst, "/新.bin", 2);
    assert_eq!(
        download.copy(&s, &mut p, &stage).await,
        Err(Problem::Interrupted)
    );
    assert!(p.bytes > 0);
    assert!(!dst.exists());
    stage.send_replace(Stage::Run("new".into()));
    download.copy(&s, &mut p, &stage).await.unwrap();
    drop(download);
    assert_eq!(fs::read(&dst).unwrap(), data);
    fs::remove_file(dst).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancel_or_write_denial_removes_only_the_confirmed_partial() {
    let src = fresh();
    fs::write(&src, b"content").unwrap();
    for (behavior, pause_after, error) in [
        (Behavior::Normal, 2, Problem::Interrupted),
        (Behavior::DenyWrite, 0, Problem::Denied),
    ] {
        let (s, _) = session(behavior).await;
        let (mut upload, mut p, stage) = fixture(Direction::Upload, &src, "/new", pause_after);
        assert_eq!(upload.copy(&s, &mut p, &stage).await, Err(error));
        assert!(upload.has_partial());
        upload.cleanup(&s, &p).await.unwrap();
        let directory = s.opendir("/").await.unwrap();
        let files = s.readdir(&directory.handle).await.unwrap().files;
        s.close(directory.handle).await.unwrap();
        assert!(
            files
                .into_iter()
                .all(|f| !f.filename.into_string().unwrap().starts_with(".mistport-"))
        );
        assert!(s.lstat("/new").await.is_err());
    }
    fs::remove_file(src).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refuses_tampered_partial_on_resume_and_cleanup() {
    let (s, _) = session(Behavior::Normal).await;
    let src = fresh();
    fs::write(&src, b"expected").unwrap();
    let (mut upload, mut p, stage) = fixture(Direction::Upload, &src, "/new", 2);
    assert_eq!(
        upload.copy(&s, &mut p, &stage).await,
        Err(Problem::Interrupted)
    );
    let dir = s.opendir("/").await.unwrap();
    let temp = s
        .readdir(&dir.handle)
        .await
        .unwrap()
        .files
        .into_iter()
        .map(|f| f.filename.into_string().unwrap())
        .find(|name| name.starts_with(".mistport-"))
        .unwrap();
    s.close(dir.handle).await.unwrap();
    let path = format!("/{temp}");
    s.remove(path.as_str()).await.unwrap();
    let handle = s
        .open(
            path.as_str(),
            OpenFlags::CREATE | OpenFlags::WRITE | OpenFlags::EXCLUDE,
            FileAttributes {
                permissions: Some(0o600),
                ..FileAttributes::empty()
            },
        )
        .await
        .unwrap();
    s.write(&handle.handle, 0, b"replaced".to_vec())
        .await
        .unwrap();
    s.close(handle.handle).await.unwrap();
    stage.send_replace(Stage::Run("new".into()));
    assert_eq!(upload.copy(&s, &mut p, &stage).await, Err(Problem::Changed));
    assert_eq!(upload.cleanup(&s, &p).await, Err(Problem::Changed));
    assert!(s.lstat(path.as_str()).await.is_ok());
    assert!(s.lstat("/new").await.is_err());
    drop(upload);
    fs::remove_file(src).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn handles_empty_files_and_refuses_remote_symlinks() {
    let (s, _) = session(Behavior::Normal).await;
    let dst = fresh();
    let (mut download, mut p, stage) = fixture(Direction::Download, &dst, "/link", 0);
    assert_eq!(
        download.copy(&s, &mut p, &stage).await,
        Err(Problem::Invalid)
    );
    drop(download);
    assert!(!dst.exists());
    let (mut download, mut p, stage) = fixture(Direction::Download, &dst, "/folder/x", 0);
    download.copy(&s, &mut p, &stage).await.unwrap();
    drop(download);
    assert_eq!(fs::metadata(&dst).unwrap().len(), 0);
    fs::remove_file(dst).unwrap();
}
