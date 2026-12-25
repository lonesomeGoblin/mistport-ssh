//! A real SFTP v3 packet exchange over Tokio duplex with an isolated POSIX tree.
use russh_sftp::{
    client::RawSftpSession,
    extensions::{POSIX_RENAME, PosixRenameExtension},
    protocol::*,
    server::{self, Handler},
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

type Reply<T> = Result<T, StatusCode>;

pub(in crate::ssh::sftp) enum Behavior {
    Normal,
    EditWhileWriting,
    DenyWrite,
    DenyCommit,
    SwapTemp,
    StaleDirectory,
    DiskFull,
    LostReadBack,
    InvalidName,
    Truncated,
    RefuseMode,
}

struct Node {
    mode: u32,
    contents: Vec<u8>,
}

impl Node {
    fn attrs(&self) -> FileAttributes {
        FileAttributes {
            permissions: Some(self.mode),
            size: Some(self.contents.len() as u64),
            uid: Some(1000),
            gid: Some(1000),
            mtime: Some(9000),
            atime: Some(10000),
            ..FileAttributes::empty()
        }
    }
}

struct Service {
    nodes: BTreeMap<String, Node>,
    listed: bool,
    open: Arc<AtomicUsize>,
    behavior: Behavior,
    committed: bool,
}

pub(in crate::ssh::sftp) async fn session(
    behavior: Behavior,
) -> (RawSftpSession, Arc<AtomicUsize>) {
    let nodes = [
        ("/", 0o040755, vec![]),
        ("/note", 0o100640, b"old".to_vec()),
        ("/folder", 0o040755, vec![]),
        ("/folder/x", 0o100600, vec![]),
        ("/locked", 0o100444, b"old".to_vec()),
        ("/link", 0o120777, vec![]),
        ("/binary", 0o100644, vec![0xff]),
        ("/huge", 0o100644, vec![b'a'; super::super::MAX_TEXT + 1]),
    ]
    .into_iter()
    .map(|(path, mode, contents)| (path.to_owned(), Node { mode, contents }))
    .collect();
    let open = Arc::new(AtomicUsize::new(0));
    let (client, server_stream) = tokio::io::duplex(65536);
    server::run(
        server_stream,
        Service {
            nodes,
            open: open.clone(),
            listed: false,
            behavior,
            committed: false,
        },
    )
    .await;
    let s = RawSftpSession::new(client);
    s.init().await.unwrap();
    (s, open)
}

fn path(name: SftpString) -> String {
    name.into_string().unwrap()
}
fn key(handle: SftpHandle) -> String {
    String::from_utf8(handle.into_bytes()).unwrap()
}
fn ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: String::new(),
        language_tag: String::new(),
    }
}

impl Service {
    fn attrs(&self, id: u32, path: String) -> Reply<Attrs> {
        if self.committed && matches!(self.behavior, Behavior::LostReadBack) {
            return Err(StatusCode::Failure);
        }
        let node = self.nodes.get(&path).ok_or(StatusCode::NoSuchFile)?;
        Ok(Attrs {
            id,
            attrs: node.attrs(),
        })
    }

    fn handle(&self, id: u32, name: String) -> Reply<Handle> {
        self.attrs(id, name.clone())?;
        self.open.fetch_add(1, Ordering::SeqCst);
        Ok(Handle {
            id,
            handle: name.into(),
        })
    }
}

impl Handler for Service {
    type Error = StatusCode;
    fn unimplemented(&self) -> StatusCode {
        StatusCode::OpUnsupported
    }

    async fn realpath(&mut self, id: u32, name: SftpString) -> Reply<Name> {
        let mut s = path(name);
        if s == "." {
            s = "/".into();
        }
        Ok(Name {
            id,
            files: vec![File::dummy(s)],
        })
    }

    async fn lstat(&mut self, id: u32, name: SftpString) -> Reply<Attrs> {
        self.attrs(id, path(name))
    }
    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Reply<Attrs> {
        self.attrs(id, key(handle))
    }

    async fn fsetstat(
        &mut self,
        id: u32,
        handle: SftpHandle,
        attrs: FileAttributes,
    ) -> Reply<Status> {
        if matches!(self.behavior, Behavior::RefuseMode) {
            return Err(StatusCode::OpUnsupported);
        }
        self.nodes.get_mut(&key(handle)).unwrap().mode = 0o100000 | attrs.permissions.unwrap();
        Ok(ok(id))
    }

    async fn opendir(&mut self, id: u32, name: SftpString) -> Reply<Handle> {
        self.listed = false;
        self.handle(id, path(name))
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Reply<Name> {
        if self.listed {
            return Err(StatusCode::Eof);
        }
        self.listed = true;
        let dir = key(handle);
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        let mut files = vec![File::dummy("."), File::dummy("..")];
        for (k, node) in &self.nodes {
            if let Some(name) = k
                .strip_prefix(&prefix)
                .filter(|s| !s.is_empty() && !s.contains('/'))
            {
                files.push(File::new(name, node.attrs()));
            }
        }
        if matches!(self.behavior, Behavior::InvalidName) {
            files.push(File::dummy(vec![0xff]));
        }
        Ok(Name { id, files })
    }

    async fn open(
        &mut self,
        id: u32,
        name: SftpString,
        flags: OpenFlags,
        attrs: FileAttributes,
    ) -> Reply<Handle> {
        let k = path(name);
        assert!(!flags.intersects(OpenFlags::TRUNCATE | OpenFlags::APPEND));
        if flags.contains(OpenFlags::CREATE) {
            assert!(flags.contains(OpenFlags::WRITE | OpenFlags::EXCLUDE));
            assert_eq!(attrs.permissions, Some(0o600));
            if self.nodes.contains_key(&k) {
                return Err(StatusCode::Failure);
            }
            self.nodes.insert(
                k.clone(),
                Node {
                    mode: 0o100600,
                    contents: vec![],
                },
            );
        }
        self.handle(id, k)
    }

    async fn close(&mut self, id: u32, _: SftpHandle) -> Reply<Status> {
        self.open.fetch_sub(1, Ordering::SeqCst);
        Ok(ok(id))
    }

    async fn read(&mut self, id: u32, handle: SftpHandle, offset: u64, len: u32) -> Reply<Data> {
        let data = &self.nodes[&key(handle)].contents;
        let start = offset as usize;
        if start >= data.len() || (start > 0 && matches!(self.behavior, Behavior::Truncated)) {
            return Err(StatusCode::Eof);
        }
        let limit = if data.len() < 100 { 2 } else { 8192 };
        let end = (start + len.min(limit) as usize).min(data.len());
        Ok(Data {
            id,
            data: data[start..end].to_vec(),
        })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        data: Vec<u8>,
    ) -> Reply<Status> {
        match self.behavior {
            Behavior::DenyWrite => return Err(StatusCode::PermissionDenied),
            Behavior::EditWhileWriting => {
                self.nodes.get_mut("/note").unwrap().contents = b"new".to_vec()
            }
            _ => {}
        }
        let name = key(handle);
        assert!(name.starts_with("/.mistport-"));
        let node = self.nodes.get_mut(&name).unwrap();
        assert_eq!(node.contents.len() as u64, offset);
        if matches!(self.behavior, Behavior::DiskFull) {
            node.contents.push(data[0]);
            return Err(StatusCode::Failure);
        }
        node.contents.extend(data);
        Ok(ok(id))
    }

    async fn mkdir(&mut self, id: u32, name: SftpString, attrs: FileAttributes) -> Reply<Status> {
        if matches!(self.behavior, Behavior::StaleDirectory) {
            return Ok(ok(id));
        }
        assert_eq!(attrs.permissions, Some(0o700));
        assert!(
            self.nodes
                .insert(
                    path(name),
                    Node {
                        mode: 0o040700,
                        contents: vec![]
                    }
                )
                .is_none()
        );
        Ok(ok(id))
    }

    async fn rmdir(&mut self, id: u32, name: SftpString) -> Reply<Status> {
        let k = path(name);
        assert!(!self.nodes.keys().any(|p| p.starts_with(&format!("{k}/"))));
        assert!(self.nodes.remove(&k).unwrap().attrs().is_dir());
        Ok(ok(id))
    }

    async fn remove(&mut self, id: u32, name: SftpString) -> Reply<Status> {
        if matches!(self.behavior, Behavior::StaleDirectory) {
            return Ok(ok(id));
        }
        assert!(self.nodes.remove(&path(name)).unwrap().attrs().is_regular());
        Ok(ok(id))
    }

    async fn rename(&mut self, id: u32, old: SftpString, new: SftpString) -> Reply<Status> {
        if matches!(self.behavior, Behavior::StaleDirectory) {
            return Ok(ok(id));
        }
        let node = self.nodes.remove(&path(old)).unwrap();
        assert!(self.nodes.insert(path(new), node).is_none());
        Ok(ok(id))
    }

    async fn extended(&mut self, id: u32, request: String, data: Vec<u8>) -> Reply<Packet> {
        assert_eq!(request, POSIX_RENAME);
        if matches!(self.behavior, Behavior::SwapTemp) {
            let change: PosixRenameExtension =
                russh_sftp::de::from_bytes(&mut data.into()).unwrap();
            let file = self.nodes.get_mut(&path(change.oldpath)).unwrap();
            file.contents = b"other".to_vec();
            return Err(StatusCode::PermissionDenied);
        }
        if matches!(self.behavior, Behavior::DenyCommit) {
            return Err(StatusCode::PermissionDenied);
        }
        let change: PosixRenameExtension = russh_sftp::de::from_bytes(&mut data.into()).unwrap();
        let old = path(change.oldpath);
        assert!(old.starts_with("/.mistport-"));
        let node = self.nodes.remove(&old).unwrap();
        let original = self.nodes.insert(path(change.newpath), node).unwrap();
        assert_eq!(original.contents, b"old");
        self.committed = true;
        Ok(Packet::Status(ok(id)))
    }
}
