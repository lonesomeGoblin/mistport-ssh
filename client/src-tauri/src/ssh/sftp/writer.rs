//! Mutations over the caller's dedicated SFTP channel.
use super::{
    Fault,
    reader::{self, Page, browse, fault, inspect, unchanged, validate_name, validate_path},
};
use russh_sftp::{
    client::{RawSftpSession, error::Error},
    protocol::{FileAttributes, OpenFlags, SftpHandle},
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Change {
    Save {
        path: String,
        revision: String,
        text: String,
    },
    Create {
        path: String,
    },
    Mkdir {
        path: String,
    },
    Rename {
        path: String,
        revision: String,
        name: String,
    },
    Remove {
        path: String,
        revision: String,
    },
}

impl Change {
    fn path(&self) -> &str {
        match self {
            Self::Save { path, .. }
            | Self::Create { path }
            | Self::Mkdir { path }
            | Self::Rename { path, .. }
            | Self::Remove { path, .. } => path,
        }
    }
}

fn parent(path: &str) -> Result<&str, Fault> {
    match path.rsplit_once('/') {
        None | Some((_, "")) => Err(Fault::Invalid),
        Some(("", _)) => Ok("/"),
        Some((dir, _)) => Ok(dir),
    }
}

fn sibling(path: &str, name: &str) -> Result<String, Fault> {
    validate_name(name)?;
    let target = format!("{}/{}", parent(path)?.trim_end_matches('/'), name);
    validate_path(&target)?;
    if target == path {
        return Err(Fault::Invalid);
    }
    Ok(target)
}

pub(super) fn validate(change: &Change) -> Result<(), Fault> {
    validate_path(change.path())?;
    parent(change.path())?;
    let version = match change {
        Change::Create { .. } | Change::Mkdir { .. } => return Ok(()),
        Change::Rename {
            path,
            revision,
            name,
        } => {
            sibling(path, name)?;
            revision
        }
        Change::Remove { revision, .. } => revision,
        Change::Save { revision, text, .. } => {
            reader::validate_text(text)?;
            revision
        }
    };
    if version.len() != 64
        || !version
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(Fault::Invalid);
    }
    Ok(())
}

// A missing response to a mutating request is not evidence it failed.
// Callers must refresh before retrying, keeping any draft intact.
fn mutation_error(err: Error) -> Fault {
    match err {
        Error::Status(_) => fault(err),
        _ => Fault::Unconfirmed,
    }
}

async fn absent(session: &RawSftpSession, path: &str) -> Result<(), Fault> {
    if !inspect(session, parent(path)?).await?.is_dir() {
        return Err(Fault::Unsupported);
    }
    match session.lstat(path).await.map_err(fault) {
        Err(Fault::Missing) => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(Fault::Changed),
    }
}

fn mode(permissions: u32) -> FileAttributes {
    FileAttributes {
        permissions: Some(permissions),
        ..FileAttributes::empty()
    }
}

async fn create(session: &RawSftpSession, path: &str) -> Result<SftpHandle, Fault> {
    let flags = OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE;
    let opened = session
        .open(path, flags, mode(0o600))
        .await
        .map_err(mutation_error)?;
    Ok(opened.handle)
}

async fn read_back(session: &RawSftpSession, path: &str, expected: &str) -> Result<Page, Fault> {
    match browse(session, Some(path)).await {
        Ok(page) if matches!(&page, Page::Text { text, .. } if text == expected) => Ok(page),
        _ => Err(Fault::Unconfirmed),
    }
}

async fn check_text(session: &RawSftpSession, path: &str, expected: &str) -> Result<(), Fault> {
    match browse(session, Some(path)).await? {
        Page::Text { revision, .. } if revision == expected => Ok(()),
        _ => Err(Fault::Changed),
    }
}

async fn writable(session: &RawSftpSession, path: &str) -> Result<FileAttributes, Fault> {
    let attrs = inspect(session, path).await?;
    let bits = attrs.permissions.ok_or(Fault::Unsupported)?;
    if !attrs.is_regular() || bits & 0o7000 != 0 || attrs.uid.is_none() || attrs.gid.is_none() {
        return Err(Fault::Unsupported);
    }
    if bits & 0o222 == 0 {
        return Err(Fault::Denied);
    }
    // A directory may be writable even when the file is not. Check access
    // without truncating, creating, or writing any byte of the original.
    let handle = session
        .open(path, OpenFlags::WRITE, FileAttributes::empty())
        .await
        .map_err(fault)?
        .handle;
    let current = session.fstat(&handle).await.map_err(fault);
    let closed = session.close(handle).await.map_err(fault);
    unchanged(&attrs, &current?.attrs)?;
    closed?;
    Ok(attrs)
}

async fn fill(
    session: &RawSftpSession,
    handle: &SftpHandle,
    text: &str,
    original: &FileAttributes,
) -> Result<(), Fault> {
    let opened = session.fstat(handle).await.map_err(fault)?.attrs;
    if !opened.is_regular()
        || opened.size != Some(0)
        || opened.uid != original.uid
        || opened.gid != original.gid
        || opened.permissions != Some(0o100600)
    {
        return Err(Fault::Unsupported);
    }
    let mut offset = 0;
    for chunk in text.as_bytes().chunks(32 * 1024) {
        session
            .write(handle, offset, chunk.to_vec())
            .await
            .map_err(fault)?;
        offset += chunk.len() as u64;
    }
    let permissions = original.permissions.ok_or(Fault::Unsupported)? & 0o777;
    if permissions != 0o600 {
        session
            .fsetstat(handle, mode(permissions))
            .await
            .map_err(fault)?;
    }
    Ok(())
}

// Compare the handle's last snapshot with both the path and the bytes.
// Interrupted writes may end mid-codepoint, so compare raw bytes here.
async fn verify_staging(
    session: &RawSftpSession,
    tmp: &str,
    snapshot: &FileAttributes,
    bytes: &[u8],
) -> Result<(), Fault> {
    if !snapshot.is_regular() || snapshot.size != Some(bytes.len() as u64) {
        return Err(Fault::Changed);
    }
    unchanged(snapshot, &inspect(session, tmp).await?)?;
    let handle = session
        .open(tmp, OpenFlags::READ, FileAttributes::empty())
        .await
        .map_err(fault)?
        .handle;
    let data = reader::read_bytes(session, &handle, snapshot).await;
    let closed = session.close(handle).await.map_err(fault);
    if data? != bytes {
        return Err(Fault::Changed);
    }
    closed?;
    unchanged(snapshot, &inspect(session, tmp).await?)
}

async fn cleanup(
    session: &RawSftpSession,
    tmp: &str,
    snapshot: &FileAttributes,
    text: &str,
) -> Result<(), Fault> {
    let size = snapshot
        .size
        .and_then(|n| usize::try_from(n).ok())
        .ok_or(Fault::Changed)?;
    let prefix = text.as_bytes().get(..size).ok_or(Fault::Changed)?;
    verify_staging(session, tmp, snapshot, prefix).await?;
    session.remove(tmp).await.map_err(fault)?;
    Ok(())
}

async fn save(
    session: &RawSftpSession,
    path: &str,
    revision: &str,
    text: &str,
) -> Result<Page, Fault> {
    let tmp = sibling(path, &format!(".mistport-{}.tmp", Uuid::new_v4()))?;
    let original = writable(session, path).await?;
    check_text(session, path, revision).await?;
    let handle = create(session, &tmp).await?;
    let staged = fill(session, &handle, text, &original).await;
    let snapshot = session.fstat(&handle).await;
    let closed = session.close(handle).await.map_err(fault);
    let attrs = snapshot.map_err(|_| Fault::Unconfirmed)?.attrs;
    let commit = async {
        staged?;
        closed?;
        if attrs.permissions != original.permissions
            || attrs.uid != original.uid
            || attrs.gid != original.gid
        {
            return Err(Fault::Changed);
        }
        verify_staging(session, &tmp, &attrs, text.as_bytes()).await?;
        // v3 lacks compare-and-swap. Repeat the content check immediately
        // before replacement to detect edits during staging.
        check_text(session, path, revision).await?;
        unchanged(&attrs, &inspect(session, &tmp).await?)?;
        session
            .posix_rename(&tmp, path)
            .await
            .map_err(mutation_error)?;
        Ok(())
    }
    .await;
    if let Err(err) = commit {
        // Only the private, exclusively created sibling may be removed.
        cleanup(session, &tmp, &attrs, text)
            .await
            .map_err(|_| Fault::Unconfirmed)?;
        return Err(err);
    }
    read_back(session, path, text).await
}

async fn checked_entry(
    session: &RawSftpSession,
    path: &str,
    version: &str,
) -> Result<FileAttributes, Fault> {
    let attrs = inspect(session, path).await?;
    if reader::revision(path, &attrs, None) != version {
        return Err(Fault::Changed);
    }
    Ok(attrs)
}

enum DirectoryUpdate<'a> {
    CreatedDirectory,
    Renamed { name: &'a str, revision: String },
    Removed,
}

impl DirectoryUpdate<'_> {
    fn confirmed(&self, path: &str, entries: &[reader::Entry]) -> bool {
        let Some((_, name)) = path.rsplit_once('/') else {
            return false;
        };
        let original = entries.iter().find(|e| e.name == name);
        match self {
            Self::CreatedDirectory => original.is_some_and(|e| e.kind == reader::Kind::Directory),
            Self::Renamed { name, revision } => {
                original.is_none()
                    && entries
                        .iter()
                        .any(|e| e.name == *name && e.revision.as_ref() == Some(revision))
            }
            Self::Removed => original.is_none(),
        }
    }
}

pub(super) async fn apply(
    session: &RawSftpSession,
    change: &Change,
    posix_rename: bool,
) -> Result<Page, Fault> {
    validate(change)?;
    let path = change.path();
    let update = match change {
        Change::Save { revision, text, .. } => {
            if !posix_rename {
                return Err(Fault::Unsupported);
            }
            return save(session, path, revision, text).await;
        }
        Change::Create { .. } => {
            absent(session, path).await?;
            let handle = create(session, path).await?;
            session
                .close(handle)
                .await
                .map_err(|_| Fault::Unconfirmed)?;
            return read_back(session, path, "").await;
        }
        Change::Mkdir { .. } => {
            absent(session, path).await?;
            session
                .mkdir(path, mode(0o700))
                .await
                .map_err(mutation_error)?;
            DirectoryUpdate::CreatedDirectory
        }
        Change::Rename { revision, name, .. } => {
            let target = sibling(path, name)?;
            absent(session, &target).await?;
            let attrs = checked_entry(session, path, revision).await?;
            // Standard v3 rename forbids replacing a pre-existing target.
            session
                .rename(path, &target)
                .await
                .map_err(mutation_error)?;
            DirectoryUpdate::Renamed {
                name,
                revision: reader::revision(&target, &attrs, None),
            }
        }
        Change::Remove { revision, .. } => {
            let attrs = checked_entry(session, path, revision).await?;
            if attrs.is_regular() {
                session.remove(path).await.map_err(mutation_error)?;
            } else {
                if !matches!(browse(session, Some(path)).await?, Page::Directory { entries, .. } if entries.is_empty())
                {
                    return Err(Fault::Denied);
                }
                checked_entry(session, path, revision).await?;
                session.rmdir(path).await.map_err(mutation_error)?;
            }
            DirectoryUpdate::Removed
        }
    };
    match browse(session, Some(parent(path)?)).await {
        Ok(Page::Directory { path: dir, entries }) if update.confirmed(path, &entries) => {
            Ok(Page::Directory { path: dir, entries })
        }
        _ => Err(Fault::Unconfirmed),
    }
}
