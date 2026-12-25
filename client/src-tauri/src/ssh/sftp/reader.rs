//! Read-only SFTP v3 browsing. Remote POSIX paths never become local OS paths.
use super::Fault;
use russh_sftp::{
    client::{RawSftpSession, error::Error},
    protocol::{FileAttributes, OpenFlags, SftpHandle, StatusCode},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fmt::Write};

#[cfg(test)]
pub(in crate::ssh::sftp) mod tests;

const MAX_PATH: usize = 4096;
const MAX_DEPTH: usize = 64;
const MAX_ENTRIES: usize = 4096;
const MAX_NAME_BYTES: usize = 512 * 1024;
const MAX_TEXT: usize = 512 * 1024;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Page {
    Directory {
        path: String,
        entries: Vec<Entry>,
    },
    Text {
        path: String,
        text: String,
        revision: String,
    },
}

#[derive(Serialize)]
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) kind: Kind,
    size: Option<u64>,
    modified: Option<u32>,
    permissions: String,
    pub(super) revision: Option<String>,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Directory,
    File,
    Other,
}

pub(super) fn fault(error: Error) -> Fault {
    match error {
        Error::Status(status) => match status.status_code {
            StatusCode::PermissionDenied => Fault::Denied,
            StatusCode::NoSuchFile => Fault::Missing,
            StatusCode::OpUnsupported => Fault::Unsupported,
            _ => Fault::Protocol,
        },
        Error::IO(_) => Fault::Unavailable,
        Error::Timeout => Fault::Timeout,
        Error::Limited(_) => Fault::Limit,
        _ => Fault::Protocol,
    }
}

pub(super) fn validate_name(name: &str) -> Result<(), Fault> {
    if name.len() > 255 {
        return Err(Fault::Limit);
    }
    if matches!(name, "" | "." | "..")
        || name.chars().any(|ch| {
            ch.is_control()
                || matches!(ch,
                      '/' | '\\'
                    | '\u{061c}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{2028}'..='\u{202e}'
                    | '\u{2060}'..='\u{206f}'
                    | '\u{feff}'
                )
        })
    {
        return Err(Fault::Invalid);
    }
    Ok(())
}

pub(super) fn validate_path(path: &str) -> Result<(), Fault> {
    if path.len() > MAX_PATH {
        return Err(Fault::Limit);
    }
    let tail = path.strip_prefix('/').ok_or(Fault::Invalid)?;
    if !tail.is_empty() {
        for (depth, name) in tail.split('/').enumerate() {
            if depth >= MAX_DEPTH {
                return Err(Fault::Limit);
            }
            validate_name(name)?;
        }
    }
    Ok(())
}

async fn real_path(session: &RawSftpSession, path: &str) -> Result<String, Fault> {
    let mut names = session.realpath(path).await.map_err(fault)?.files;
    if names.len() != 1 {
        return Err(Fault::Protocol);
    }
    let name = names.pop().ok_or(Fault::Protocol)?;
    name.filename.into_string().map_err(|_| Fault::Invalid)
}

pub(super) async fn inspect(session: &RawSftpSession, path: &str) -> Result<FileAttributes, Fault> {
    validate_path(path)?;
    for (end, _) in path.match_indices('/').skip(1) {
        let parent = session.lstat(&path[..end]).await.map_err(fault)?;
        if !parent.attrs.is_dir() {
            return Err(Fault::Unsupported);
        }
    }
    let attrs = session.lstat(path).await.map_err(fault)?.attrs;
    if !attrs.is_regular() && !attrs.is_dir() {
        return Err(Fault::Unsupported);
    }
    if real_path(session, path).await? != path {
        return Err(Fault::Changed);
    }
    Ok(attrs)
}

fn permissions(attrs: &FileAttributes) -> String {
    let Some(mode) = attrs.permissions else {
        return "—".to_owned();
    };
    let kind = match mode & 0o170000 {
        0o040000 => 'd',
        0o100000 => '-',
        0o120000 => 'l',
        0o010000 => 'p',
        0o020000 => 'c',
        0o060000 => 'b',
        0o140000 => 's',
        _ => return "—".to_owned(),
    };
    let mut text = format!("{kind}{}", attrs.permissions());
    for (offset, bit, exec) in [(3, 0o4000, 0o100), (6, 0o2000, 0o010), (9, 0o1000, 0o001)] {
        if mode & bit != 0 {
            let symbol = match (bit == 0o1000, mode & exec != 0) {
                (true, true) => "t",
                (true, false) => "T",
                (false, true) => "s",
                (false, false) => "S",
            };
            text.replace_range(offset..=offset, symbol);
        }
    }
    text
}

// Metadata versions protect directory operations. Text versions additionally
// cover the exact bytes, including line endings. Ignore access time: reads change it.
pub(super) fn revision(path: &str, attrs: &FileAttributes, contents: Option<&str>) -> String {
    let mut hash = Sha256::new();
    hash.update(path.as_bytes());
    hash.update([0]);
    for value in [
        attrs.size,
        attrs.uid.map(u64::from),
        attrs.gid.map(u64::from),
        attrs.permissions.map(u64::from),
        attrs.mtime.map(u64::from),
    ] {
        hash.update([u8::from(value.is_some())]);
        hash.update(value.unwrap_or_default().to_be_bytes());
    }
    if let Some(text) = contents {
        hash.update([1]);
        hash.update(text.as_bytes());
    }
    let mut output = String::with_capacity(64);
    for byte in hash.finalize() {
        write!(output, "{byte:02x}").expect("writing to a String is infallible");
    }
    output
}

async fn list(
    session: &RawSftpSession,
    handle: &SftpHandle,
    path: &str,
) -> Result<Vec<Entry>, Fault> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut bytes = 0;
    let parent_len = path.trim_end_matches('/').len();
    let depth = if path == "/" {
        0
    } else {
        path.matches('/').count()
    };
    loop {
        let names = match session.readdir(handle).await {
            Ok(names) if names.files.is_empty() => return Err(Fault::Protocol),
            Ok(names) => names.files,
            Err(Error::Status(s)) if s.status_code == StatusCode::Eof => break,
            Err(error) => return Err(fault(error)),
        };
        for item in names {
            let name = item.filename.into_string().map_err(|_| Fault::Invalid)?;
            if !seen.insert(name.clone()) {
                return Err(Fault::Protocol);
            }
            if name == "." || name == ".." {
                continue;
            }
            validate_name(&name)?;
            bytes += name.len();
            if bytes > MAX_NAME_BYTES
                || entries.len() >= MAX_ENTRIES
                || depth == MAX_DEPTH
                || parent_len + 1 + name.len() > MAX_PATH
            {
                return Err(Fault::Limit);
            }
            let attrs = item.attrs;
            let kind = if attrs.is_dir() {
                Kind::Directory
            } else if attrs.is_regular() {
                Kind::File
            } else {
                Kind::Other
            };
            let revision = if kind == Kind::Other {
                None
            } else {
                Some(revision(
                    &format!("{}/{}", path.trim_end_matches('/'), name),
                    &attrs,
                    None,
                ))
            };
            entries.push(Entry {
                revision,
                name,
                kind,
                modified: attrs.mtime,
                size: attrs.size.filter(|&v| v <= MAX_SAFE_INTEGER),
                permissions: permissions(&attrs),
            });
        }
    }
    entries.sort_unstable_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

// Access time may change as a consequence of this read. SFTP v3 has no
// inode identity or atomic no-follow open, so compare observable metadata
// before and after the operation and never present a detected stale read.
pub(super) fn unchanged(before: &FileAttributes, after: &FileAttributes) -> Result<(), Fault> {
    if before.permissions != after.permissions
        || before.size != after.size
        || before.mtime != after.mtime
        || before.uid != after.uid
        || before.gid != after.gid
    {
        return Err(Fault::Changed);
    }
    Ok(())
}

pub(super) async fn read_bytes(
    session: &RawSftpSession,
    handle: &SftpHandle,
    initial: &FileAttributes,
) -> Result<Vec<u8>, Fault> {
    let opened = session.fstat(handle).await.map_err(fault)?;
    unchanged(initial, &opened.attrs)?;
    let mut data = Vec::new();
    loop {
        // Also probe the byte immediately after the limit. A server can
        // omit a size, underreport it, or return short non-final packets.
        let len = (MAX_TEXT + 1 - data.len()).min(32 * 1024) as u32;
        match session.read(handle, data.len() as u64, len).await {
            Ok(chunk) if chunk.data.is_empty() || chunk.data.len() > len as usize => {
                return Err(Fault::Protocol);
            }
            Ok(chunk) => data.extend_from_slice(&chunk.data),
            Err(Error::Status(s)) if s.status_code == StatusCode::Eof => break,
            Err(error) => return Err(fault(error)),
        }
        if data.len() > MAX_TEXT {
            return Err(Fault::Limit);
        }
    }
    if initial.size.is_some_and(|size| size != data.len() as u64) {
        return Err(Fault::Changed);
    }
    let end = session.fstat(handle).await.map_err(fault)?;
    unchanged(initial, &end.attrs)?;
    Ok(data)
}

fn decode_text(data: Vec<u8>) -> Result<String, Fault> {
    let text = String::from_utf8(data).map_err(|_| Fault::Binary)?;
    validate_text(&text)?;
    Ok(text)
}

pub(super) fn validate_text(text: &str) -> Result<(), Fault> {
    if text.len() > MAX_TEXT {
        return Err(Fault::Limit);
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
    {
        return Err(Fault::Binary);
    }
    Ok(())
}

pub(super) async fn browse(session: &RawSftpSession, path: Option<&str>) -> Result<Page, Fault> {
    let home = path.is_none();
    let path = match path {
        Some(value) => {
            validate_path(value)?;
            value.to_owned()
        }
        None => {
            let value = real_path(session, ".").await?;
            validate_path(&value)?;
            value
        }
    };
    let initial = inspect(session, &path).await?;
    let (handle, result) = if initial.is_dir() {
        let handle = session.opendir(&path).await.map_err(fault)?.handle;
        let entries = list(session, &handle, &path).await;
        (
            handle,
            entries.map(|entries| Page::Directory {
                path: path.clone(),
                entries,
            }),
        )
    } else {
        if home {
            return Err(Fault::Protocol);
        }
        if initial.size.is_some_and(|n| n > MAX_TEXT as u64) {
            return Err(Fault::Limit);
        }
        let handle = session
            .open(&path, OpenFlags::READ, FileAttributes::empty())
            .await
            .map_err(fault)?
            .handle;
        let text = read_bytes(session, &handle, &initial)
            .await
            .and_then(decode_text);
        (
            handle,
            text.map(|text| Page::Text {
                revision: revision(&path, &initial, Some(&text)),
                path: path.clone(),
                text,
            }),
        )
    };
    // Resolve CLOSE even if decoding or reading failed. Cancellation drops
    // this command's dedicated SFTP channel, releasing server-side handles.
    let close = session.close(handle).await.map_err(fault);
    let page = result?;
    close?;
    unchanged(&initial, &inspect(session, &path).await?)?;
    Ok(page)
}
