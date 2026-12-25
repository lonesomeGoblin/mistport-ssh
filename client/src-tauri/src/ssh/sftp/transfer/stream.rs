//! Resume only a byte-for-byte verified prefix. SFTP v3 timestamps alone
//! cannot detect same-size changes within a second.
use super::{Direction, Problem, Progress, Selection, Stage, Status, local, reader};
use russh_sftp::{
    client::{RawSftpSession as Sftp, error::Error},
    protocol::{FileAttributes as Attrs, OpenFlags, SftpHandle, StatusCode},
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
};
use tokio::sync::watch;

const CHUNK: u64 = 32 * 1024;
const MAX_BYTES: u64 = (1 << 53) - 1;

pub(super) struct Stream {
    local: Selection,
    direction: Direction,
    source: Option<Attrs>,
    partial: Option<Partial>,
    creating: bool,
}

struct Partial {
    path: String,
    // A lost WRITE acknowledgment may leave up to one extra remote block.
    attempted: u64,
    version: Option<Attrs>,
    removing: bool,
}

fn active(stage: &watch::Sender<Stage>) -> Result<(), Problem> {
    if matches!(*stage.borrow(), Stage::Run(_)) {
        Ok(())
    } else {
        Err(Problem::Interrupted)
    }
}

fn publishing(stage: &watch::Sender<Stage>) -> Result<(), Problem> {
    if stage.send_if_modified(|s| {
        if matches!(s, Stage::Run(_)) {
            *s = Stage::Publishing;
            true
        } else {
            false
        }
    }) {
        Ok(())
    } else {
        Err(Problem::Interrupted)
    }
}

fn remote(e: Error) -> Problem {
    match e {
        Error::IO(_) | Error::Timeout | Error::UnexpectedBehavior(_) => Problem::Disconnected,
        _ => reader::fault(e).into(),
    }
}

async fn vacant(session: &Sftp, path: &str) -> Result<(), Problem> {
    let (dir, _) = path.rsplit_once('/').ok_or(Problem::Invalid)?;
    if !reader::inspect(session, if dir.is_empty() { "/" } else { dir })
        .await?
        .is_dir()
    {
        return Err(Problem::Invalid);
    }
    match session.lstat(path).await {
        Err(Error::Status(s)) if s.status_code == StatusCode::NoSuchFile => Ok(()),
        Err(e) => Err(remote(e)),
        Ok(_) => Err(Problem::Exists),
    }
}

async fn attributes(session: &Sftp, path: &str, handle: &SftpHandle) -> Result<Attrs, Problem> {
    let attrs = reader::inspect(session, path).await?;
    if !attrs.is_regular() || attrs.mtime.is_none() || attrs.size.is_none_or(|s| s > MAX_BYTES) {
        return Err(Problem::Invalid);
    }
    reader::unchanged(&attrs, &session.fstat(handle).await.map_err(remote)?.attrs)?;
    Ok(attrs)
}

async fn read(
    session: &Sftp,
    handle: &SftpHandle,
    offset: u64,
    remaining: u64,
) -> Result<Vec<u8>, Problem> {
    let count = remaining.min(CHUNK) as u32;
    let bytes = session
        .read(handle, offset, count)
        .await
        .map_err(remote)?
        .data;
    if bytes.is_empty() || bytes.len() > count as usize {
        return Err(Problem::Changed);
    }
    Ok(bytes)
}

// Run file access outside the async worker budget. Do not detach a write on
// disconnect: the local offset must be committed with its progress counter.
fn local_read(mut file: &File, offset: u64, count: usize) -> Result<Vec<u8>, Problem> {
    tokio::task::block_in_place(|| {
        let mut buf = vec![0; count];
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut buf)?;
        Ok(buf)
    })
}

fn local_write(mut file: &File, offset: u64, bytes: &[u8]) -> Result<(), Problem> {
    tokio::task::block_in_place(|| {
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(bytes)?;
        Ok(())
    })
}

async fn compare(
    session: &Sftp,
    handle: &SftpHandle,
    file: &File,
    length: u64,
    stage: Option<&watch::Sender<Stage>>,
) -> Result<(), Problem> {
    let mut offset = 0;
    while offset < length {
        if let Some(stage) = stage {
            active(stage)?
        }
        let bytes = read(session, handle, offset, length - offset).await?;
        if local_read(file, offset, bytes.len())? != bytes {
            return Err(Problem::Changed);
        }
        offset += bytes.len() as u64;
    }
    Ok(())
}

fn check_offset(part: &Partial, attrs: &Attrs, bytes: u64) -> Result<u64, Problem> {
    let len = attrs.size.ok_or(Problem::Changed)?;
    if !(bytes..=part.attempted).contains(&len)
        || attrs.permissions.is_none_or(|mode| mode & 0o7777 != 0o600)
    {
        return Err(Problem::Changed);
    }
    if let Some(version) = &part.version {
        // Writes change size and mtime but never the owner or permissions.
        if version.size == attrs.size {
            reader::unchanged(version, attrs)?;
        } else if version.uid != attrs.uid
            || version.gid != attrs.gid
            || version.permissions != attrs.permissions
        {
            return Err(Problem::Changed);
        }
    }
    Ok(len)
}

impl Stream {
    pub(super) fn new(direction: Direction, local: Selection) -> Self {
        Self {
            direction,
            local,
            source: None,
            partial: None,
            creating: false,
        }
    }

    pub(super) fn creating(&self) -> bool {
        self.creating
    }
    pub(super) fn has_partial(&self) -> bool {
        self.partial.is_some()
    }

    pub(super) fn partial_name(&self) -> Option<&str> {
        self.partial.as_ref()?.path.rsplit('/').next()
    }

    async fn download(
        &mut self,
        session: &Sftp,
        p: &mut Progress,
        stage: &watch::Sender<Stage>,
    ) -> Result<(), Problem> {
        let before = reader::inspect(session, &p.path).await?;
        if !before.is_regular() {
            return Err(Problem::Invalid);
        }
        let handle = session
            .open(p.path.as_str(), OpenFlags::READ, Attrs::empty())
            .await
            .map_err(remote)?
            .handle;
        let attrs = attributes(session, &p.path, &handle).await?;
        reader::unchanged(&before, &attrs)?;
        if let Some(version) = &self.source {
            reader::unchanged(version, &attrs)?
        }
        let size = attrs.size.ok_or(Problem::Changed)?;
        self.source = Some(attrs.clone());
        p.total = Some(size);
        let file = &self.local.file;
        if file.metadata()?.len() != p.bytes || p.bytes > size {
            return Err(Problem::Changed);
        }
        local::capacity(&self.local.path, size - p.bytes)?;
        p.send(Status::Running, "核对下载进度")?;
        compare(session, &handle, file, p.bytes, Some(stage)).await?;
        while p.bytes < size {
            active(stage)?;
            let bytes = read(session, &handle, p.bytes, size - p.bytes).await?;
            local_write(file, p.bytes, &bytes)?;
            p.bytes += bytes.len() as u64;
            p.tick()?;
        }
        p.send(Status::Running, "校验下载内容")?;
        compare(session, &handle, file, size, Some(stage)).await?;
        reader::unchanged(&attrs, &attributes(session, &p.path, &handle).await?)?;
        session.close(handle).await.map_err(remote)?;
        if file.metadata()?.len() != size {
            return Err(Problem::Changed);
        }
        publishing(stage)?;
        tokio::task::block_in_place(|| local::publish(file, &self.local.path))
    }

    async fn create_partial(&mut self, session: &Sftp, path: &str) -> Result<SftpHandle, Problem> {
        let (dir, _) = path.rsplit_once('/').ok_or(Problem::Invalid)?;
        let name = format!("{dir}/.mistport-{}.part", uuid::Uuid::new_v4());
        reader::validate_path(&name)?;
        // An interrupted EXCL open has no proof of ownership. Never retry it
        // under another name or remove a file without a confirmed handle.
        self.creating = true;
        let handle = session
            .open(
                name.as_str(),
                OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::READ | OpenFlags::WRITE,
                Attrs {
                    permissions: Some(0o600),
                    ..Attrs::empty()
                },
            )
            .await
            .map_err(|e| match remote(e) {
                Problem::Disconnected => Problem::Unconfirmed,
                other => other,
            })?
            .handle;
        self.creating = false;
        self.partial = Some(Partial {
            path: name,
            attempted: 0,
            version: None,
            removing: false,
        });
        Ok(handle)
    }

    async fn upload(
        &mut self,
        session: &Sftp,
        p: &mut Progress,
        stage: &watch::Sender<Stage>,
    ) -> Result<(), Problem> {
        let size = self.local.file.metadata()?.len();
        if size > MAX_BYTES || p.total.is_some_and(|total| total != size) {
            return Err(Problem::Changed);
        }
        p.total = Some(size);
        vacant(session, &p.path).await?;
        active(stage)?;
        let handle = if let Some(part) = &self.partial {
            let before = reader::inspect(session, &part.path).await?;
            check_offset(part, &before, p.bytes)?;
            session
                .open(
                    part.path.as_str(),
                    OpenFlags::READ | OpenFlags::WRITE,
                    Attrs::empty(),
                )
                .await
                .map_err(remote)?
                .handle
        } else {
            self.create_partial(session, &p.path).await?
        };
        let file = &self.local.file;
        let part = self.partial.as_mut().ok_or(Problem::Changed)?;
        let attrs = attributes(session, &part.path, &handle).await?;
        let offset = check_offset(part, &attrs, p.bytes)?;
        p.send(Status::Running, "核对上传进度")?;
        compare(session, &handle, file, offset, Some(stage)).await?;
        p.bytes = offset;
        part.version = Some(attrs);
        while p.bytes < size {
            if active(stage).is_err() {
                let snapshot = attributes(session, &part.path, &handle).await?;
                check_offset(part, &snapshot, p.bytes)?;
                part.version = Some(snapshot);
                return Err(Problem::Interrupted);
            }
            let count = CHUNK.min(size - p.bytes);
            let bytes = local_read(file, p.bytes, count as usize)?;
            part.attempted = p.bytes + count;
            session
                .write(&handle, p.bytes, bytes)
                .await
                .map_err(remote)?;
            p.bytes = part.attempted;
            p.tick()?;
        }
        p.send(Status::Running, "校验上传内容")?;
        let version = attributes(session, &part.path, &handle).await?;
        check_offset(part, &version, p.bytes)?;
        part.version = Some(version.clone());
        compare(session, &handle, file, size, Some(stage)).await?;
        reader::unchanged(&version, &attributes(session, &part.path, &handle).await?)?;
        session.close(handle).await.map_err(remote)?;
        vacant(session, &p.path).await?;
        reader::unchanged(&version, &reader::inspect(session, &part.path).await?)?;
        // SFTP v3 RENAME fails for an existing destination. Never use the
        // OpenSSH POSIX rename extension, which permits overwriting.
        publishing(stage)?;
        session
            .rename(part.path.as_str(), p.path.as_str())
            .await
            .map_err(|e| match e {
                Error::Status(_) => remote(e),
                _ => Problem::Unconfirmed,
            })?;
        self.partial = None;
        reader::unchanged(
            &version,
            &reader::inspect(session, &p.path)
                .await
                .map_err(|_| Problem::Unconfirmed)?,
        )
        .map_err(|_| Problem::Unconfirmed)
    }

    pub(super) async fn copy(
        &mut self,
        session: &Sftp,
        p: &mut Progress,
        stage: &watch::Sender<Stage>,
    ) -> Result<(), Problem> {
        active(stage)?;
        match self.direction {
            Direction::Upload => self.upload(session, p, stage).await,
            Direction::Download => self.download(session, p, stage).await,
        }
    }

    pub(super) async fn cleanup(&mut self, session: &Sftp, p: &Progress) -> Result<(), Problem> {
        let Some(part) = &mut self.partial else {
            return Ok(());
        };
        if part.removing {
            // We lost the REMOVE reply. If the name is still present it
            // could now identify a different file. Never replay the delete.
            vacant(session, &part.path).await?;
            self.partial = None;
            return Ok(());
        }
        let attrs = reader::inspect(session, &part.path).await?;
        let size = check_offset(part, &attrs, p.bytes)?;
        let handle = session
            .open(part.path.as_str(), OpenFlags::READ, Attrs::empty())
            .await
            .map_err(remote)?
            .handle;
        reader::unchanged(&attrs, &attributes(session, &part.path, &handle).await?)?;
        compare(session, &handle, &self.local.file, size, None).await?;
        session.close(handle).await.map_err(remote)?;
        reader::unchanged(&attrs, &reader::inspect(session, &part.path).await?)?;
        part.removing = true;
        session.remove(part.path.as_str()).await.map_err(remote)?;
        vacant(session, &part.path).await?;
        self.partial = None;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod lost_reply {
    use super::super::tests::{fixture, fresh};
    use super::*;
    use crate::ssh::sftp::reader::tests::service::{Behavior, session};
    use std::fs;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn resume_only_the_confirmed_or_just_written_prefix() {
        let src = fresh();
        fs::write(&src, b"abcdefgh").unwrap();
        for (received, expected) in [
            ("ab", Err(Problem::Changed)), // shorter than the last ACK
            ("abc", Ok(())),
            ("abcd", Ok(())),
            ("abXX", Err(Problem::Changed)), // same offset, changed bytes
            ("abcdefg", Err(Problem::Changed)), // beyond the in-flight block
        ] {
            let (s, _) = session(Behavior::Normal).await;
            let (mut upload, mut p, stage) = fixture(Direction::Upload, &src, "/new", 0);
            let handle = upload.create_partial(&s, &p.path).await.unwrap();
            let part = upload.partial.as_mut().unwrap();
            part.version = Some(attributes(&s, &part.path, &handle).await.unwrap());
            s.write(&handle, 0, received.as_bytes().to_vec())
                .await
                .unwrap();
            s.close(handle).await.unwrap();
            p.bytes = 3;
            part.attempted = 6;
            assert_eq!(upload.copy(&s, &mut p, &stage).await, expected);
            assert_eq!(s.lstat("/new").await.is_ok(), expected.is_ok());
            if expected.is_ok() {
                assert_eq!(p.bytes, 8)
            }
        }
        fs::remove_file(src).unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn lost_remove_reply_never_deletes_a_same_name_replacement() {
        let src = fresh();
        fs::write(&src, b"").unwrap();
        for replaced in [false, true] {
            let (s, _) = session(Behavior::Normal).await;
            let (mut upload, p, _) = fixture(Direction::Upload, &src, "/new", 0);
            let handle = upload.create_partial(&s, &p.path).await.unwrap();
            s.close(handle).await.unwrap();
            let partial = upload.partial_name().unwrap();
            assert!(partial.starts_with(".mistport-") && partial.ends_with(".part"));
            assert!(!partial.contains('/'));
            let path = format!("/{partial}");
            upload.partial.as_mut().unwrap().removing = true;
            s.remove(path.as_str()).await.unwrap();
            if replaced {
                let new = s
                    .open(
                        path.as_str(),
                        OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE,
                        Attrs {
                            permissions: Some(0o600),
                            ..Attrs::empty()
                        },
                    )
                    .await
                    .unwrap();
                s.close(new.handle).await.unwrap();
                assert_eq!(upload.cleanup(&s, &p).await, Err(Problem::Exists));
                assert!(s.lstat(path.as_str()).await.is_ok());
            } else {
                upload.cleanup(&s, &p).await.unwrap();
                assert!(!upload.has_partial());
            }
        }
        fs::remove_file(src).unwrap();
    }

    #[test]
    fn validates_owner_even_when_the_unacknowledged_write_changed_size() {
        let initial = Attrs {
            uid: Some(7),
            gid: Some(8),
            size: Some(0),
            permissions: Some(0o100600),
            mtime: Some(10),
            ..Attrs::empty()
        };
        let part = Partial {
            path: "test".into(),
            attempted: 8,
            version: Some(initial.clone()),
            removing: false,
        };
        let mut after = initial;
        after.mtime = Some(11);
        assert_eq!(check_offset(&part, &after, 0), Err(Problem::Changed));
        after.size = Some(4);
        assert_eq!(check_offset(&part, &after, 0), Ok(4));
        after.uid = Some(9);
        assert_eq!(check_offset(&part, &after, 0), Err(Problem::Changed));
        after.uid = Some(7);
        after.permissions = Some(0o100644);
        assert_eq!(check_offset(&part, &after, 0), Err(Problem::Changed));
    }
}
