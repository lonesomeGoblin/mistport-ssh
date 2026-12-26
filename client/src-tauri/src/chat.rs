//! Preview and delivery are separate. A one-use ticket selects a frozen,
//! short-lived payload. Neither the API key nor an endpoint can be supplied
//! to the delivery command by a renderer.
#[cfg(test)]
mod tests;
mod transport;
mod validation;

use crate::{
    credentials::{Secret, Target},
    inventory::verified_app,
    ssh::valid_id,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow};
use tokio::{sync::oneshot, time::timeout};
use uuid::Uuid;
use zeroize::Zeroizing;

const EXPIRY: Duration = Duration::from_secs(120);
const DEADLINE: Duration = Duration::from_secs(90);
const LIMIT: usize = 4;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Provider {
    Local,
    Api,
}

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Invalid,
    Unavailable,
    Timeout,
    Rejected,
    Protocol,
    Limit,
    Cancelled,
    Sensitive,
    Credential,
    Busy,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Error {
    request_id: String,
    code: &'static str,
    retryable: bool,
    safe_message: &'static str,
}
impl Fault {
    fn report(self, id: &str) -> Error {
        let (code, safe_message) = match self {
            Self::Invalid => ("invalid", "无效的模型请求"),
            Self::Unavailable => ("unavailable", "模型服务不可用"),
            Self::Timeout => ("timeout", "模型请求超时"),
            Self::Rejected => ("rejected", "模型服务拒绝请求"),
            Self::Protocol => ("protocol", "模型回复无效"),
            Self::Limit => ("limit", "内容超限"),
            Self::Cancelled => ("cancelled", "已取消或授权过期"),
            Self::Sensitive => ("sensitive", "请移除敏感内容"),
            Self::Credential => ("credential", "凭据不可用"),
            Self::Busy => ("busy", "请求数量已达上限"),
        };
        Error {
            request_id: if valid_id(id) {
                id.into()
            } else {
                String::new()
            },
            code,
            retryable: matches!(self, Self::Unavailable | Self::Busy | Self::Timeout),
            safe_message,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Prepare {
    request_id: String,
    provider: Provider,
    model: String,
    endpoint: String,
    prompt: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    request_id: String,
    ticket: String,
    destination: String,
    model: String,
    prompt: String,
    redacted: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Approval {
    request_id: String,
    ticket: String,
    manual: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Cancel {
    request_id: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Response {
    request_id: String,
    reply: String,
    credential_save_failed: bool,
}

struct Payload {
    provider: Provider,
    destination: String,
    model: String,
    prompt: Zeroizing<String>,
}
enum Stage {
    Ready { payload: Payload, expires: Instant },
    Running { _cancel: oneshot::Sender<()> },
}
struct Entry {
    ticket: String,
    stage: Stage,
}
#[derive(Default)]
pub(crate) struct Chats(Mutex<HashMap<String, Entry>>);
impl Chats {
    pub(crate) fn clear(&self) {
        if let Ok(mut entries) = self.0.lock() {
            entries.clear()
        }
    }
    fn prepare(&self, request: Prepare, now: Instant) -> Result<Preview, Fault> {
        let Prepare {
            request_id,
            provider,
            model,
            endpoint,
            prompt,
        } = request;
        let raw = Zeroizing::new(prompt);
        if !valid_id(&request_id) {
            return Err(Fault::Invalid);
        }
        validation::model(&model)?;
        let destination = validation::destination(provider, &endpoint)?;
        let prompt = validation::redact(&raw)?;
        let redacted = prompt != *raw;
        let mut entries = self.0.lock().map_err(|_| Fault::Unavailable)?;
        entries.retain(|_, e| !matches!(e.stage,Stage::Ready{expires,..} if expires<=now));
        if entries.len() >= LIMIT || entries.contains_key(&request_id) {
            return Err(Fault::Busy);
        }
        let ticket = Uuid::new_v4().to_string();
        let payload = Payload {
            provider,
            destination: destination.clone(),
            model: model.clone(),
            prompt: Zeroizing::new(prompt.clone()),
        };
        entries.insert(
            request_id.clone(),
            Entry {
                ticket: ticket.clone(),
                stage: Stage::Ready {
                    payload,
                    expires: now + EXPIRY,
                },
            },
        );
        Ok(Preview {
            request_id,
            ticket,
            destination,
            model,
            prompt,
            redacted,
        })
    }
    fn begin(
        &self,
        approval: &Approval,
        now: Instant,
    ) -> Result<(Payload, oneshot::Receiver<()>), Fault> {
        let mut entries = self.0.lock().map_err(|_| Fault::Unavailable)?;
        let entry = entries
            .get_mut(&approval.request_id)
            .ok_or(Fault::Cancelled)?;
        if entry.ticket != approval.ticket || !matches!(entry.stage, Stage::Ready { .. }) {
            return Err(Fault::Cancelled);
        }
        let (tx, rx) = oneshot::channel();
        let Stage::Ready { payload, expires } =
            std::mem::replace(&mut entry.stage, Stage::Running { _cancel: tx })
        else {
            return Err(Fault::Cancelled);
        };
        if now >= expires {
            entries.remove(&approval.request_id);
            return Err(Fault::Cancelled);
        }
        Ok((payload, rx))
    }
    async fn run<T>(
        &self,
        approval: &Approval,
        deliver: impl AsyncFnOnce(&Payload) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let (payload, cancel) = self.begin(approval, Instant::now())?;
        let result = tokio::select! {
            biased;
            _ = cancel => Err(Fault::Cancelled),
            reply = timeout(DEADLINE, deliver(&payload)) => reply.unwrap_or(Err(Fault::Timeout)),
        };
        // A revoked or replaced ticket must also discard a late successful reply.
        self.finish(approval)?;
        result
    }
    fn finish(&self, approval: &Approval) -> Result<(), Fault> {
        let mut entries = self.0.lock().map_err(|_| Fault::Unavailable)?;
        if !entries.get(&approval.request_id).is_some_and(|e| {
            e.ticket == approval.ticket && matches!(e.stage, Stage::Running { .. })
        }) {
            return Err(Fault::Cancelled);
        }
        entries.remove(&approval.request_id);
        Ok(())
    }
    fn cancel(&self, id: &str) -> Result<(), Fault> {
        if !valid_id(id) {
            return Err(Fault::Invalid);
        }
        self.0.lock().map_err(|_| Fault::Unavailable)?.remove(id);
        Ok(())
    }
}

#[tauri::command]
pub(crate) fn chat_prepare(window: WebviewWindow, request: Prepare) -> Result<Preview, Error> {
    let id = request.request_id.clone();
    let app = verified_app(&window).map_err(|_| Fault::Invalid.report(&id))?;
    app.state::<Chats>()
        .prepare(request, Instant::now())
        .map_err(|e| e.report(&id))
}
#[tauri::command]
pub(crate) fn chat_cancel(window: WebviewWindow, request: Cancel) -> Result<(), Error> {
    let id = &request.request_id;
    let app = verified_app(&window).map_err(|_| Fault::Invalid.report(id))?;
    app.state::<Chats>().cancel(id).map_err(|e| e.report(id))
}

async fn credentials(
    hwnd: isize,
    payload: &Payload,
    manual: bool,
) -> Result<Option<(Target, Secret)>, Fault> {
    if payload.provider == Provider::Local {
        return Ok(None);
    }
    let target = Target::api(&payload.destination, &payload.model, tauri::is_dev())
        .map_err(|_| Fault::Credential)?;
    tauri::async_runtime::spawn_blocking(move || {
        let saved = if manual { Ok(None) } else { target.read() };
        let secret = match saved {
            Ok(Some(secret)) => secret,
            Ok(None) => target.prompt(hwnd).map_err(|e| match e {
                crate::credentials::Error::Cancelled => Fault::Cancelled,
                _ => Fault::Credential,
            })?,
            Err(_) => return Err(Fault::Credential),
        };
        if secret.expose().is_empty()
            || secret.expose().len() > 2048
            || !secret.expose().bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Fault::Credential);
        }
        Ok(Some((target, secret)))
    })
    .await
    .map_err(|_| Fault::Credential)?
}

async fn deliver(
    hwnd: isize,
    payload: &Payload,
    manual: bool,
) -> Result<(String, Option<(Target, Secret)>), Fault> {
    let key = credentials(hwnd, payload, manual).await?;
    let reply = transport::send(
        &payload.destination,
        &payload.model,
        &payload.prompt,
        key.as_ref().map(|(_, s)| s.expose()),
    )
    .await?;
    Ok((reply, key))
}

#[tauri::command]
pub(crate) async fn chat_send(window: WebviewWindow, request: Approval) -> Result<Response, Error> {
    let id = &request.request_id;
    let app = verified_app(&window).map_err(|_| Fault::Invalid.report(id))?;
    #[cfg(windows)]
    let hwnd = window.hwnd().map_err(|_| Fault::Invalid.report(id))?.0 as isize;
    #[cfg(not(windows))]
    let hwnd = 0;
    let chats = app.state::<Chats>();
    let (reply, key) = chats
        .run(&request, async |payload| {
            deliver(hwnd, payload, request.manual).await
        })
        .await
        .map_err(|e| e.report(id))?;
    // A completed model call must never appear retryable because saving
    // its key failed. Return the answer with an independent storage warning.
    let credential_save_failed = if let Some((target, secret)) = key
        && secret.should_save()
    {
        !matches!(
            tauri::async_runtime::spawn_blocking(move || target.persist(&secret)).await,
            Ok(Ok(_))
        )
    } else {
        false
    };
    Ok(Response {
        request_id: request.request_id,
        reply,
        credential_save_failed,
    })
}
