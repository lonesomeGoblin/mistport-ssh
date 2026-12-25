//! Bounded, per-login transfers. IPC never accepts or returns a local path.
#[cfg(windows)]
mod directory;
#[cfg(windows)]
mod folder_dialog;
#[cfg(windows)]
mod local;
#[cfg(windows)]
use directory::Directory;
#[cfg(not(windows))]
use local::Directory;
mod stream;
#[cfg(all(test, windows))]
mod tests;

use super::{AppError, Fault, Purpose, Sessions, connect, reader, valid_id, verified_app};
use crate::ssh::pty::SessionIdentity;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow, ipc::Channel};
use tokio::sync::watch;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Upload,
    Download,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Start {
    request_id: String,
    session_id: String,
    direction: Direction,
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Pause,
    Resume,
    Cancel,
    Abandon,
}

impl Action {
    // These controls only release local resources. All actions which may
    // issue SFTP commands must instead prove a live matching login.
    fn local_only(&self, initial: &str, requested: &str, destination: Option<&Path>) -> bool {
        initial == requested
            && matches!(
                (self, destination),
                (Action::Abandon, None) | (Action::Cancel, Some(_))
            )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Control {
    request_id: String,
    session_id: String,
    job_id: String,
    action: Action,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Status {
    Queued,
    Running,
    Paused,
    Cancelled,
    Failed,
    Completed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Event {
    job_id: String,
    status: Status,
    path: String,
    bytes: u64,
    total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    partial_name: Option<String>,
    message: &'static str,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Problem {
    Invalid,
    Busy,
    Duplicate,
    Directory,
    Local,
    Space,
    Exists,
    Changed,
    Disconnected,
    Denied,
    Remote,
    Cancelled,
    Interrupted,
    Unconfirmed,
    Cleanup,
}

impl Problem {
    fn message(self) -> &'static str {
        match self {
            Self::Invalid => "请选择本机普通文件或有效的远端路径",
            Self::Busy => "任务正在处理，请稍后重试",
            Self::Duplicate => "该文件已在传输队列中",
            Self::Directory => "请重新选择有效的下载目录",
            Self::Local => "本机文件不可用，请检查文件权限",
            Self::Space => "本机磁盘空间不足",
            Self::Exists => "目标文件已存在，为避免覆盖已停止传输",
            Self::Changed => "文件版本、偏移或内容已变更，已停止传输",
            Self::Disconnected => "连接中断，请重新连接原主机后继续",
            Self::Denied => "没有访问远端文件的权限",
            Self::Remote => "远端读写失败，请检查权限和可用空间",
            Self::Cancelled => "已取消",
            Self::Interrupted => "已暂停",
            Self::Unconfirmed => "无法确认上传结果，请核对远端文件和临时文件",
            Self::Cleanup => "无法安全清理远端临时文件，请核对远端目录",
        }
    }

    fn report(self, id: &str) -> AppError {
        let code = match self {
            Self::Invalid => "invalid",
            Self::Busy => "busy",
            Self::Duplicate => "duplicate",
            Self::Directory => "directory",
            Self::Changed => "changed",
            Self::Disconnected => "unavailable",
            Self::Cancelled => "cancelled",
            _ => "local",
        };
        AppError {
            code,
            retryable: !matches!(self, Self::Invalid | Self::Changed | Self::Cancelled),
            request_id: if valid_id(id) {
                id.to_owned()
            } else {
                String::new()
            },
            safe_message: self.message(),
        }
    }
}
impl From<Fault> for Problem {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Timeout | Fault::Unavailable => Self::Disconnected,
            Fault::Denied => Self::Denied,
            Fault::Changed | Fault::Missing => Self::Changed,
            Fault::Invalid | Fault::Unsupported | Fault::Limit => Self::Invalid,
            _ => Self::Remote,
        }
    }
}

impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Space,
            ErrorKind::AlreadyExists => Self::Exists,
            _ => Self::Local,
        }
    }
}

struct Selection {
    file: File,
    path: PathBuf,
    #[cfg(windows)]
    directory: Option<Directory>,
}

#[cfg(not(windows))]
mod local {
    use super::*;
    #[derive(Clone)]
    pub(super) struct Directory;
    impl Directory {
        pub(super) fn choose(_: isize) -> Result<Self, Problem> {
            Err(Problem::Directory)
        }
        pub(super) fn label(&self) -> Result<&str, Problem> {
            Err(Problem::Directory)
        }
        pub(super) fn save(&self, _: isize) -> Result<Selection, Problem> {
            Err(Problem::Directory)
        }
    }
    pub(super) fn select(_: isize, _: Direction) -> Result<Selection, Problem> {
        Err(Problem::Local)
    }
    pub(super) fn capacity(_: &Selection, _: u64) -> Result<(), Problem> {
        Err(Problem::Local)
    }
    pub(super) fn publish(_: &Selection) -> Result<(), Problem> {
        Err(Problem::Local)
    }
}

#[derive(Clone)]
enum Stage {
    Run(String),
    Pausing,
    Paused,
    CleanupPending,
    Abandoned,
    Cancel(String),
    Publishing,
    Shutdown,
}

impl Stage {
    fn command(&mut self, action: Action, session_id: String) -> bool {
        *self = match (&self, action) {
            (Stage::Run(_), Action::Pause) => Stage::Pausing,
            (Stage::Paused, Action::Resume) => Stage::Run(session_id),
            (Stage::Paused | Stage::CleanupPending, Action::Abandon) => Stage::Abandoned,
            // A cancellation must never start sending data again, even if
            // the connection was lost while cleaning up a partial file.
            (Stage::CleanupPending, Action::Resume | Action::Cancel)
            | (Stage::Run(_) | Stage::Paused | Stage::Pausing, Action::Cancel) => {
                Stage::Cancel(session_id)
            }
            _ => return false,
        };
        true
    }
}

struct Entry {
    session_id: String,
    identity: SessionIdentity,
    remote: String,
    destination: Option<PathBuf>,
    stage: watch::Sender<Stage>,
}

#[derive(Default)]
struct Queue {
    epoch: u64,
    choosing: bool,
    directory: Option<Directory>,
    jobs: HashMap<String, Entry>,
}

#[derive(Default, Clone)]
pub(crate) struct Transfers(Arc<Mutex<Queue>>);

impl Transfers {
    pub(crate) fn pending(&self) -> bool {
        self.0
            .lock()
            .map_or(true, |queue| queue.choosing || !queue.jobs.is_empty())
    }

    pub(crate) fn clear(&self) {
        if let Ok(mut queue) = self.0.lock() {
            queue.epoch = queue.epoch.wrapping_add(1);
            queue.directory = None;
            for (_, entry) in queue.jobs.drain() {
                entry.stage.send_if_modified(|stage| {
                    // Navigation must never convert an explicit local-only
                    // abandonment into a remote cleanup operation.
                    if matches!(stage, Stage::Abandoned) {
                        return false;
                    }
                    *stage = Stage::Shutdown;
                    true
                });
            }
        }
    }
}

struct Progress {
    id: String,
    path: String,
    events: Channel<Event>,
    bytes: u64,
    total: Option<u64>,
    last: Instant,
}

impl Progress {
    fn send(&mut self, status: Status, message: &'static str) -> Result<(), Problem> {
        self.emit(status, message, None)
    }

    fn emit(
        &mut self,
        status: Status,
        message: &'static str,
        partial_name: Option<String>,
    ) -> Result<(), Problem> {
        self.last = Instant::now();
        self.events
            .send(Event {
                job_id: self.id.clone(),
                status,
                path: self.path.clone(),
                bytes: self.bytes,
                total: self.total,
                partial_name,
                message,
            })
            .map_err(|_| Problem::Cancelled)
    }

    fn tick(&mut self) -> Result<(), Problem> {
        if self.last.elapsed() >= Duration::from_millis(100) {
            self.send(Status::Running, "传输中")?;
        }
        Ok(())
    }
}

struct Job {
    sessions: Sessions,
    identity: SessionIdentity,
    stage: watch::Sender<Stage>,
    changes: watch::Receiver<Stage>,
    progress: Progress,
    stream: stream::Stream,
}

fn remote_path(direction: Direction, dir: &str, local: &Path) -> Result<String, Problem> {
    reader::validate_path(dir)?;
    if direction == Direction::Download {
        if dir == "/" {
            return Err(Problem::Invalid);
        }
        return Ok(dir.to_owned());
    }
    let name = local
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Problem::Invalid)?;
    reader::validate_name(name)?;
    let path = format!("{}/{name}", dir.trim_end_matches('/'));
    reader::validate_path(&path)?;
    Ok(path)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DirectoryAction {
    Choose,
    Reset,
}

#[tauri::command]
pub(crate) async fn download_directory(
    window: WebviewWindow,
    action: DirectoryAction,
) -> Result<Option<String>, &'static str> {
    let app = verified_app(&window).map_err(|_| "unavailable")?;
    let queue = app.state::<Transfers>().inner().clone();
    #[cfg(windows)]
    let hwnd = window.hwnd().map_err(|_| "unavailable")?.0 as isize;
    #[cfg(not(windows))]
    let hwnd = 0;
    let epoch = {
        let mut state = queue.0.lock().map_err(|_| "busy")?;
        if state.choosing {
            return Err("busy");
        }
        if matches!(action, DirectoryAction::Reset) {
            state.directory = None;
            return Ok(None);
        }
        state.choosing = true;
        state.epoch
    };
    let result = tauri::async_runtime::spawn_blocking(move || Directory::choose(hwnd)).await;
    let mut state = queue.0.lock().map_err(|_| "busy")?;
    state.choosing = false;
    if state.epoch != epoch {
        return Err("unavailable");
    }
    let directory = result
        .map_err(|_| "unavailable")?
        .map_err(|error| match error {
            Problem::Cancelled => "cancelled",
            _ => "unavailable",
        })?;
    let label = directory.label().map_err(|_| "unavailable")?.to_owned();
    state.directory = Some(directory);
    Ok(Some(label))
}

#[tauri::command]
pub(crate) async fn transfer_start(
    window: WebviewWindow,
    request: Start,
    events: Channel<Event>,
) -> Result<String, AppError> {
    let id = &request.request_id;
    let invalid = || Problem::Invalid.report(id);
    let busy = || Problem::Busy.report(id);
    let app = verified_app(&window).map_err(|_| invalid())?;
    if !valid_id(id)
        || !valid_id(&request.session_id)
        || reader::validate_path(&request.path).is_err()
    {
        return Err(invalid());
    }
    let sessions = app.state::<Sessions>().inner().clone();
    let identity = sessions
        .identity(&request.session_id)
        .ok_or_else(|| Problem::Disconnected.report(id))?;
    let queue = app.state::<Transfers>().inner().clone();
    #[cfg(windows)]
    let hwnd = window.hwnd().map_err(|_| invalid())?.0 as isize;
    #[cfg(not(windows))]
    let hwnd = 0;
    let (epoch, directory) = {
        let mut state = queue.0.lock().map_err(|_| busy())?;
        if state.choosing || state.jobs.len() >= 32 {
            return Err(busy());
        }
        if state.jobs.contains_key(id) {
            return Err(Problem::Duplicate.report(id));
        }
        state.choosing = true;
        (state.epoch, state.directory.clone())
    };
    let direction = request.direction;
    let selected = tauri::async_runtime::spawn_blocking(move || match (direction, directory) {
        (Direction::Download, Some(folder)) => folder.save(hwnd),
        _ => local::select(hwnd, direction),
    })
    .await;
    let confirmed = sessions.identity(&request.session_id);
    let mut state = queue.0.lock().map_err(|_| busy())?;
    state.choosing = false;
    if state.epoch != epoch || confirmed.as_ref() != Some(&identity) {
        return Err(Problem::Disconnected.report(id));
    }
    let selected = selected
        .map_err(|_| Problem::Local.report(id))?
        .map_err(|e| e.report(id))?;
    let path = remote_path(direction, &request.path, &selected.path).map_err(|e| e.report(id))?;
    let destination = (direction == Direction::Download).then(|| selected.path.clone());
    if state.jobs.values().any(|job| {
        (job.identity == identity && job.remote == path)
            || job
                .destination
                .as_ref()
                .zip(destination.as_ref())
                .is_some_and(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
    }) {
        return Err(Problem::Duplicate.report(id));
    }
    let (stage, changes) = watch::channel(Stage::Run(request.session_id.clone()));
    state.jobs.insert(
        id.clone(),
        Entry {
            session_id: request.session_id,
            identity: identity.clone(),
            remote: path.clone(),
            destination,
            stage: stage.clone(),
        },
    );
    drop(state);
    let mut job = Job {
        sessions,
        identity,
        stage,
        changes,
        progress: Progress {
            id: id.clone(),
            path,
            events,
            bytes: 0,
            total: None,
            last: Instant::now(),
        },
        stream: stream::Stream::new(direction, selected),
    };
    tauri::async_runtime::spawn(async move {
        let (status, message) = job.run().await;
        let partial_name = job.stream.partial_name().map(str::to_owned);
        // Release all local handles before consumers see the terminal event.
        drop(job.stream);
        if let Ok(mut state) = queue.0.lock()
            && state.epoch == epoch
        {
            state.jobs.remove(&job.progress.id);
            drop(state);
            let _ = job.progress.emit(status, message, partial_name);
        }
    });
    Ok(request.request_id)
}

#[tauri::command]
pub(crate) fn transfer_control(window: WebviewWindow, request: Control) -> Result<(), AppError> {
    let id = &request.request_id;
    let invalid = || Problem::Invalid.report(id);
    let app = verified_app(&window).map_err(|_| invalid())?;
    if !valid_id(id) || !valid_id(&request.job_id) || !valid_id(&request.session_id) {
        return Err(invalid());
    }
    let identity = app.state::<Sessions>().identity(&request.session_id);
    let queue = app.state::<Transfers>();
    let state = queue.0.lock().map_err(|_| invalid())?;
    let job = state.jobs.get(&request.job_id).ok_or_else(invalid)?;
    if identity.as_ref().is_some_and(|key| *key != job.identity) {
        return Err(Problem::Changed.report(id));
    }
    if !request.action.local_only(
        &job.session_id,
        &request.session_id,
        job.destination.as_deref(),
    ) {
        if matches!(request.action, Action::Abandon) {
            return Err(invalid());
        }
        if identity.is_none() {
            return Err(Problem::Disconnected.report(id));
        }
    }
    let changed = job
        .stage
        .send_if_modified(|stage| stage.command(request.action, request.session_id));
    if !changed {
        return Err(Problem::Busy.report(id));
    }
    Ok(())
}

impl Job {
    async fn attempt(&mut self, id: &str) -> Result<(), Problem> {
        if self.sessions.identity(id).as_ref() != Some(&self.identity) {
            return Err(Problem::Disconnected);
        }
        self.progress.send(Status::Queued, "等待传输")?;
        let ticket = tokio::select! {
            biased;
            _ = self.changes.changed() => return Err(Problem::Interrupted),
            result = self.sessions.reserve(id,Purpose::Transfer) => result.map_err(|_|Problem::Disconnected)?,
        };
        let mut link = super::initialize(ticket).await?;
        if self.sessions.identity(id).as_ref() != Some(&self.identity) {
            return Err(Problem::Disconnected);
        }
        let result = tokio::select! {
            biased;
            _=link.stop.changed()=>Err(Problem::Disconnected),
            result=self.stream.copy(&link.session,&mut self.progress,&self.stage)=>result,
        };
        // The transport may report IO failure just before the PTY's
        // disconnect notification becomes visible to select!.
        let lost = result == Err(Problem::Disconnected)
            || (result == Err(Problem::Remote)
                && self.sessions.identity(id).as_ref() != Some(&self.identity));
        if lost {
            return Err(
                if matches!(*self.stage.borrow(), Stage::Publishing) || self.stream.creating() {
                    Problem::Unconfirmed
                } else {
                    Problem::Disconnected
                },
            );
        }
        result
    }

    async fn clean(&mut self, id: &str) -> Result<(), Problem> {
        if !self.stream.has_partial() {
            return Ok(());
        }
        if self.sessions.identity(id).as_ref() != Some(&self.identity) {
            return Err(Problem::Disconnected);
        }
        let mut link = connect(&self.sessions, id, Purpose::Transfer).await?;
        if self.sessions.identity(id).as_ref() != Some(&self.identity) {
            return Err(Problem::Disconnected);
        }
        let result = tokio::select! {
            biased;
            _=link.stop.changed()=>Err(Problem::Disconnected),
            result=self.stream.cleanup(&link.session,&self.progress)=>result,
        };
        if result == Err(Problem::Remote)
            && self.sessions.identity(id).as_ref() != Some(&self.identity)
        {
            return Err(Problem::Disconnected);
        }
        result
    }

    async fn run(&mut self) -> (Status, &'static str) {
        let mut current = String::new();
        loop {
            let stage = self.changes.borrow_and_update().clone();
            let result = match stage {
                Stage::Run(id) => {
                    current = id;
                    self.attempt(&current).await
                }
                Stage::Pausing => Err(Problem::Interrupted),
                Stage::Paused | Stage::CleanupPending => {
                    if self.changes.changed().await.is_err() {
                        break;
                    }
                    continue;
                }
                Stage::Abandoned => {
                    return (
                        Status::Cancelled,
                        if self.stream.has_partial() {
                            "已放弃上传，未清理远端临时文件"
                        } else {
                            "已放弃上传"
                        },
                    );
                }
                Stage::Cancel(id) => {
                    current = id;
                    Err(Problem::Cancelled)
                }
                Stage::Shutdown | Stage::Publishing => break,
            };
            let Err(mut error) = result else {
                return (Status::Completed, "传输完成");
            };
            if matches!(error, Problem::Interrupted | Problem::Disconnected) {
                let paused = self.stage.send_if_modified(|stage| {
                    if !matches!(stage, Stage::Run(_) | Stage::Pausing) {
                        return false;
                    }
                    *stage = Stage::Paused;
                    true
                });
                if !paused || self.progress.send(Status::Paused, error.message()).is_ok() {
                    continue;
                }
                // If the UI went away, give a concurrently accepted command
                // priority over cleanup initiated by channel failure.
                if !self.stage.send_if_modified(|stage| {
                    if !matches!(stage, Stage::Paused) {
                        return false;
                    }
                    *stage = Stage::Cancel(current.clone());
                    true
                }) {
                    continue;
                }
                error = Problem::Cancelled;
            }
            if error != Problem::Unconfirmed
                && let Err(reason) = self.clean(&current).await
            {
                if reason == Problem::Disconnected && error == Problem::Cancelled {
                    if !self.stage.send_if_modified(|stage| {
                        if matches!(stage, Stage::Shutdown) {
                            return false;
                        }
                        *stage = Stage::CleanupPending;
                        true
                    }) {
                        break;
                    }
                    if self
                        .progress
                        .send(Status::Paused, "请重连原主机后继续清理临时文件")
                        .is_ok()
                    {
                        continue;
                    }
                }
                error = Problem::Cleanup
            }
            let status = if error == Problem::Cancelled {
                Status::Cancelled
            } else {
                Status::Failed
            };
            return (status, error.message());
        }
        let _ = self.clean(&current).await;
        (Status::Cancelled, Problem::Cancelled.message())
    }
}
