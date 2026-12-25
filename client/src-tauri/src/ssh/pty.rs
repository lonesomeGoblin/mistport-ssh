//! One SSH transport per session and a distinct channel for each terminal.
//! Output is acknowledged after rendering, so a hidden or slow webview
//! cannot accumulate an unbounded queue of terminal data.
use super::Route;
use super::{AppError, failure, transport::Link, verified_app};
use crate::inventory::access;
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf, client};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{Manager, WebviewWindow, ipc::Channel};
use tokio::{
    sync::{mpsc, watch},
    time::timeout,
};
use uuid::Uuid;

#[cfg(test)]
mod tests;

const LIMIT: usize = 16;
const CHUNK: usize = 16 * 1024;
const REQUEST: Duration = Duration::from_secs(12);

type Write = ChannelWriteHalf<client::Msg>;

struct Terminal {
    pending_login: Option<Route>,
    input: Arc<Write>,
    output: Option<ChannelReadHalf>,
    ack: mpsc::Sender<u64>,
    receipts: Option<mpsc::Receiver<u64>>,
    stop: watch::Sender<()>,
}

#[derive(Clone, PartialEq, Eq)]
struct Endpoint {
    id: String,
    user: String,
    host: String,
    port: String,
    auth: String,
    key: String,
    cert: String,
}
impl From<&crate::profiles::Profile> for Endpoint {
    fn from(p: &crate::profiles::Profile) -> Self {
        Self {
            id: p.id.clone(),
            user: p.user.clone(),
            host: p.host.clone(),
            port: p.port.clone(),
            auth: p.auth.clone(),
            key: p.key.clone(),
            cert: p.cert.clone(),
        }
    }
}
// Display edits and the optimistic database version must not orphan a job.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SessionIdentity {
    endpoints: Vec<Endpoint>,
    keys: Vec<crate::profiles::HostKey>,
}
struct Session {
    identity: Option<SessionIdentity>,
    transfers: Arc<tokio::sync::Semaphore>,
    sampling: Arc<tokio::sync::Semaphore>,
    host_id: String,
    link: Arc<Link>,
    terminals: HashMap<String, Terminal>,
    opening: Arc<tokio::sync::Semaphore>,
    browsing: Arc<tokio::sync::Semaphore>,
    stop: watch::Sender<()>,
}

pub(super) enum Purpose {
    Terminal,
    Browse,
    Transfer,
    Monitor,
}

pub(super) struct Reservation {
    link: Arc<Link>,
    stop: watch::Receiver<()>,
    permit: tokio::sync::OwnedSemaphorePermit,
}

pub(super) struct SessionChannel {
    pub(super) channel: russh::Channel<client::Msg>,
    pub(super) stop: watch::Receiver<()>,
    pub(super) permit: tokio::sync::OwnedSemaphorePermit,
}

#[derive(Default, Clone)]
pub(crate) struct Sessions(Arc<Mutex<HashMap<String, Session>>>);

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Address {
    session_id: String,
    terminal_id: String,
}

impl Address {
    fn error(&self) -> AppError {
        failure(&self.terminal_id, "terminal")
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum Data {
    Login {
        #[serde(rename = "loginMs")]
        login_ms: Option<i64>,
    },
    Output {
        seq: u64,
        bytes: Vec<u8>,
    },
}

pub(super) async fn success(channel: &mut russh::Channel<client::Msg>) -> Result<(), ()> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::WindowAdjusted { .. }) => continue,
            _ => return Err(()),
        }
    }
}

async fn open(link: &Link) -> Result<Terminal, ()> {
    let channel = link.session().await.map_err(|_| ())?;
    initialize(channel).await
}

async fn initialize(mut channel: russh::Channel<client::Msg>) -> Result<Terminal, ()> {
    let begin = async {
        channel
            .request_pty(true, "xterm-256color", 100, 28, 0, 0, &[])
            .await
            .map_err(|_| ())?;
        success(&mut channel).await?;
        channel.request_shell(true).await.map_err(|_| ())?;
        success(&mut channel).await
    };
    if !matches!(timeout(REQUEST, begin).await, Ok(Ok(()))) {
        let _ = timeout(Duration::from_secs(1), channel.close()).await;
        return Err(());
    }
    let (read, write) = channel.split();
    let (ack, receipts) = mpsc::channel(1);
    Ok(Terminal {
        pending_login: None,
        input: Arc::new(write),
        output: Some(read),
        ack,
        receipts: Some(receipts),
        stop: watch::channel(()).0,
    })
}

impl Sessions {
    pub(crate) fn clear(&self) {
        if let Ok(mut pool) = self.0.lock() {
            pool.clear()
        }
    }

    pub(super) fn available(&self, host: &str) -> bool {
        self.0
            .lock()
            .is_ok_and(|p| p.len() < LIMIT && !p.values().any(|s| s.host_id == host))
    }

    pub(super) async fn start(&self, host_id: String, link: Link) -> Result<Address, ()> {
        let term = timeout(REQUEST, open(&link)).await.map_err(|_| ())??;
        let session_id = Uuid::new_v4().to_string();
        let terminal_id = Uuid::new_v4().to_string();
        let mut pool = self.0.lock().map_err(|_| ())?;
        if pool.len() >= LIMIT || pool.values().any(|s| s.host_id == host_id) {
            return Err(());
        }
        let terminals = HashMap::from([(terminal_id.clone(), term)]);
        pool.insert(
            session_id.clone(),
            Session {
                identity: None,
                transfers: Arc::new(tokio::sync::Semaphore::new(2)),
                sampling: Arc::new(tokio::sync::Semaphore::new(1)),
                host_id,
                link: Arc::new(link),
                terminals,
                opening: Arc::new(tokio::sync::Semaphore::new(1)),
                browsing: Arc::new(tokio::sync::Semaphore::new(1)),
                stop: watch::channel(()).0,
            },
        );
        Ok(Address {
            session_id,
            terminal_id,
        })
    }

    fn with<T>(
        &self,
        address: &Address,
        f: impl FnOnce(&mut Terminal) -> Option<T>,
    ) -> Result<T, AppError> {
        self.0
            .lock()
            .ok()
            .and_then(|mut pool| {
                pool.get_mut(&address.session_id)
                    .and_then(|s| s.terminals.get_mut(&address.terminal_id))
                    .and_then(f)
            })
            .ok_or_else(|| address.error())
    }

    // Only the initial PTY carries the validated login snapshot. A cancelled
    // or unclaimed address must not update the recent-connections list.
    pub(super) fn pending_login(&self, address: &Address, profile: Route) -> Result<(), AppError> {
        let mut pool = self.0.lock().map_err(|_| address.error())?;
        let session = pool
            .get_mut(&address.session_id)
            .ok_or_else(|| address.error())?;
        let term = session
            .terminals
            .get_mut(&address.terminal_id)
            .ok_or_else(|| address.error())?;
        let endpoints = std::iter::once(&profile.target)
            .chain(profile.jump.iter())
            .map(Endpoint::from)
            .collect();
        session.identity = Some(SessionIdentity {
            endpoints,
            keys: session.link.pinned_keys.clone(),
        });
        term.pending_login = Some(profile);
        Ok(())
    }

    pub(super) fn remove(&self, address: &Address) -> Option<Arc<Write>> {
        self.take(address, false)
    }

    fn take(&self, address: &Address, unclaimed_only: bool) -> Option<Arc<Write>> {
        let mut pool = self.0.lock().ok()?;
        let session = pool.get_mut(&address.session_id)?;
        if unclaimed_only
            && session
                .terminals
                .get(&address.terminal_id)?
                .output
                .is_none()
        {
            return None;
        }
        let terminal = session.terminals.remove(&address.terminal_id)?;
        if session.terminals.is_empty() {
            pool.remove(&address.session_id);
        }
        Some(terminal.input)
    }

    pub(super) fn expire_unclaimed(&self, address: &Address) {
        let pool = Arc::downgrade(&self.0);
        let address = address.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            if let Some(inner) = pool.upgrade() {
                let sessions = Sessions(inner);
                if let Some(write) = sessions.take(&address, true) {
                    let _ = timeout(Duration::from_secs(1), write.close()).await;
                }
            }
        });
    }

    pub(crate) fn identity(&self, id: &str) -> Option<SessionIdentity> {
        let pool = self.0.lock().ok()?;
        let session = pool.get(id)?;
        if !session.terminals.values().any(|t| t.output.is_none()) {
            return None;
        }
        session.identity.clone()
    }

    pub(super) async fn open_channel(
        &self,
        session_id: &str,
        purpose: Purpose,
    ) -> Result<SessionChannel, ()> {
        self.reserve(session_id, purpose).await?.open().await
    }

    pub(super) async fn reserve(
        &self,
        session_id: &str,
        purpose: Purpose,
    ) -> Result<Reservation, ()> {
        let (link, slots, mut stop) = {
            let pool = self.0.lock().map_err(|_| ())?;
            let session = pool.get(session_id).ok_or(())?;
            let claimed = session.identity.is_some()
                && session.terminals.values().any(|t| t.output.is_none());
            let slots = match purpose {
                Purpose::Terminal if session.terminals.len() < LIMIT => &session.opening,
                // No file operations on an unclaimed or already disconnected login.
                Purpose::Browse if claimed => &session.browsing,
                Purpose::Transfer if claimed => &session.transfers,
                Purpose::Monitor if claimed => &session.sampling,
                _ => return Err(()),
            };
            (
                session.link.clone(),
                slots.clone(),
                session.stop.subscribe(),
            )
        };
        let permit = match purpose {
            Purpose::Transfer => tokio::select! {
                biased;
                _=stop.changed()=>return Err(()),
                permit=slots.acquire_owned()=>permit.map_err(|_|())?,
            },
            _ => slots.try_acquire_owned().map_err(|_| ())?,
        };
        Ok(Reservation { link, stop, permit })
    }
}

impl Reservation {
    pub(super) async fn open(self) -> Result<SessionChannel, ()> {
        let Self {
            link,
            mut stop,
            permit,
        } = self;
        // SSH channel-open has no cancellation packet. If the user-facing
        // deadline passes, drain and close a late response instead of losing
        // its ID. Each purpose holds a separate permit until cleanup.
        let mut pending = Box::pin(async move { link.session().await });
        let channel = tokio::select! {
            _=stop.changed()=>return Err(()),
            result=timeout(REQUEST,&mut pending)=>match result{
                Ok(response)=>response.map_err(|_|())?,
                Err(_)=>{
                    tauri::async_runtime::spawn(async move {
                        let _permit=permit;
                        tokio::select!{
                            _=stop.changed()=>{},
                            response=pending=>if let Ok(channel)=response{
                                let _=timeout(Duration::from_secs(1),channel.close()).await;
                            }
                        }
                    });
                    return Err(())
                }
            }
        };
        Ok(SessionChannel {
            channel,
            stop,
            permit,
        })
    }
}

impl Sessions {
    async fn add(&self, session_id: String) -> Result<Address, ()> {
        let SessionChannel {
            channel,
            mut stop,
            permit: _permit,
        } = self.open_channel(&session_id, Purpose::Terminal).await?;
        let term = tokio::select! {
            biased;
            _=stop.changed()=>return Err(()),
            result=initialize(channel)=>result?,
        };
        let terminal_id = Uuid::new_v4().to_string();
        let mut pool = self.0.lock().map_err(|_| ())?;
        let session = pool.get_mut(&session_id).ok_or(())?;
        session.terminals.insert(terminal_id.clone(), term);
        Ok(Address {
            session_id,
            terminal_id,
        })
    }
}

fn authorize(window: &WebviewWindow) -> Result<tauri::AppHandle, AppError> {
    verified_app(window).map_err(|_| failure("", "invalid"))
}

#[tauri::command]
pub(crate) async fn pty_open(
    window: WebviewWindow,
    session_id: String,
) -> Result<Address, AppError> {
    let app = authorize(&window)?;
    let sessions = app.state::<Sessions>();
    let address = sessions
        .add(session_id.clone())
        .await
        .map_err(|_| failure(&session_id, "terminal"))?;
    sessions.expire_unclaimed(&address);
    Ok(address)
}

async fn forward(
    mut read: ChannelReadHalf,
    mut receipts: mpsc::Receiver<u64>,
    events: Channel<Data>,
) -> Result<Option<u32>, ()> {
    let mut seq = 0;
    let mut code = None;
    while let Some(msg) = read.wait().await {
        match msg {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                // Keep serialized byte arrays within Tauri's direct channel size.
                for bytes in data.chunks(1900) {
                    seq += 1;
                    events
                        .send(Data::Output {
                            seq,
                            bytes: bytes.to_vec(),
                        })
                        .map_err(|_| ())?;
                    if timeout(Duration::from_secs(30), receipts.recv())
                        .await
                        .map_err(|_| ())?
                        != Some(seq)
                    {
                        return Err(());
                    }
                }
            }
            ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
            ChannelMsg::Close | ChannelMsg::ExitSignal { .. } => break,
            _ => {}
        }
    }
    Ok(code)
}

#[tauri::command]
pub(crate) async fn pty_stream(
    window: WebviewWindow,
    address: Address,
    events: Channel<Data>,
) -> Result<Option<u32>, AppError> {
    let app = authorize(&window)?;
    let pool = app.state::<Sessions>();
    let (read, receipts, mut stop, login) = pool.with(&address, |t| {
        Some((
            t.output.take()?,
            t.receipts.take()?,
            t.stop.subscribe(),
            t.pending_login.take(),
        ))
    })?;
    // A blocking SQLite transaction can commit even if the terminal closes
    // while it waits for a lock. Always deliver its outcome to the directory.
    let stream = async move {
        if let Some(profile) = login {
            // Losing the history write must not tear down an authenticated
            // terminal. A null timestamp explicitly tells the UI to warn.
            let login_ms = access(window, move |store| {
                store.record_login(&profile.target, profile.jump.as_ref())
            })
            .await
            .ok();
            events.send(Data::Login { login_ms }).map_err(|_| ())?;
        }
        tokio::select! {
            biased;
            _ = stop.changed() => Ok(None),
            result = forward(read, receipts, events) => result,
        }
    };
    let result = stream.await;
    if let Some(write) = pool.remove(&address) {
        let _ = timeout(Duration::from_secs(1), write.close()).await;
    }
    result.map_err(|_| address.error())
}

#[tauri::command]
pub(crate) fn pty_ack(window: WebviewWindow, address: Address, seq: u64) -> Result<(), AppError> {
    let app = authorize(&window)?;
    app.state::<Sessions>()
        .with(&address, |t| t.ack.try_send(seq).ok())
}

#[tauri::command]
pub(crate) async fn pty_write(
    window: WebviewWindow,
    address: Address,
    bytes: Vec<u8>,
) -> Result<(), AppError> {
    if bytes.is_empty() || bytes.len() > CHUNK {
        return Err(address.error());
    }
    let app = authorize(&window)?;
    let input = app
        .state::<Sessions>()
        .with(&address, |t| Some(t.input.clone()))?;
    timeout(REQUEST, input.data_bytes(bytes))
        .await
        .map_err(|_| address.error())?
        .map_err(|_| address.error())
}

#[tauri::command]
pub(crate) async fn pty_resize(
    window: WebviewWindow,
    address: Address,
    cols: u32,
    rows: u32,
) -> Result<(), AppError> {
    if !(2..=512).contains(&cols) || !(1..=256).contains(&rows) {
        return Err(address.error());
    }
    let app = authorize(&window)?;
    let input = app
        .state::<Sessions>()
        .with(&address, |t| Some(t.input.clone()))?;
    timeout(REQUEST, input.window_change(cols, rows, 0, 0))
        .await
        .map_err(|_| address.error())?
        .map_err(|_| address.error())
}

#[tauri::command]
pub(crate) async fn pty_close(window: WebviewWindow, address: Address) -> Result<(), AppError> {
    let app = authorize(&window)?;
    let Some(write) = app.state::<Sessions>().remove(&address) else {
        return Ok(());
    };
    let _ = timeout(Duration::from_secs(1), write.close()).await;
    Ok(())
}
