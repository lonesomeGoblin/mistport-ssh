//! SFTP over a dedicated channel on an already claimed SSH login.
mod reader;
pub(crate) mod transfer;
mod writer;

use super::{
    AppError,
    pty::{Purpose, Reservation, SessionChannel, Sessions, success},
    valid_id, verified_app,
};
use russh_sftp::client::RawSftpSession;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{Manager, WebviewWindow};
use tokio::time::timeout;

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Invalid,
    Denied,
    Missing,
    Unsupported,
    Limit,
    Binary,
    Changed,
    Unconfirmed,
    Timeout,
    Protocol,
    Unavailable,
}

impl Fault {
    fn report(self, id: &str) -> AppError {
        let (code, retryable, safe_message) = match self {
            Self::Invalid => ("invalid", false, "远端路径或请求无效"),
            Self::Denied => ("denied", false, "无权访问远端路径"),
            Self::Missing => ("missing", true, "远端路径不存在"),
            Self::Unsupported => ("unsupported", false, "不支持该文件类型或 SFTP 服务"),
            Self::Limit => ("limit", false, "目录或文件超过预览限制"),
            Self::Binary => ("binary", false, "仅支持预览 UTF-8 文本"),
            Self::Changed => ("changed", false, "远端内容已变更"),
            Self::Unconfirmed => ("unconfirmed", false, "操作结果未确认，请先检查远端"),
            Self::Timeout => ("timeout", true, "读取超时"),
            Self::Protocol => ("protocol", true, "SFTP 响应异常"),
            Self::Unavailable => ("unavailable", true, "连接已关闭或文件通道正忙"),
        };
        AppError {
            code,
            retryable,
            safe_message,
            request_id: if valid_id(id) {
                id.to_owned()
            } else {
                String::new()
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    request_id: String,
    session_id: String,
    path: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Response {
    request_id: String,
    session_id: String,
    page: reader::Page,
}

struct Connection {
    session: RawSftpSession,
    stop: tokio::sync::watch::Receiver<()>,
    posix_rename: bool,
    _permit: tokio::sync::OwnedSemaphorePermit,
}

async fn connect(pool: &Sessions, session_id: &str, purpose: Purpose) -> Result<Connection, Fault> {
    let reservation = pool
        .reserve(session_id, purpose)
        .await
        .map_err(|_| Fault::Unavailable)?;
    initialize(reservation).await
}

async fn initialize(reservation: Reservation) -> Result<Connection, Fault> {
    let SessionChannel {
        mut channel,
        mut stop,
        permit: _permit,
    } = reservation.open().await.map_err(|_| Fault::Unavailable)?;
    let operation = async {
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|_| Fault::Unavailable)?;
        success(&mut channel)
            .await
            .map_err(|_| Fault::Unsupported)?;
        let session = RawSftpSession::new(channel.into_stream());
        let version = session.init().await.map_err(|_| Fault::Protocol)?;
        if version.version != 3 {
            return Err(Fault::Unsupported);
        }
        let supported = version
            .extensions
            .get("posix-rename@openssh.com")
            .is_some_and(|v| v == "1");
        Ok((session, supported))
    };
    let (session, posix_rename) = tokio::select! {
        biased;
        _=stop.changed()=>return Err(Fault::Unavailable),
        result=timeout(Duration::from_secs(12),operation)=>result.map_err(|_|Fault::Timeout)??,
    };
    Ok(Connection {
        session,
        stop,
        posix_rename,
        _permit,
    })
}

async fn browse(pool: &Sessions, request: &Request) -> Result<reader::Page, Fault> {
    let path = request.path.as_deref();
    if let Some(path) = path {
        reader::validate_path(path)?;
    }
    let mut connection = connect(pool, &request.session_id, Purpose::Browse).await?;
    tokio::select! {
        biased;
        _=connection.stop.changed()=>Err(Fault::Unavailable),
        result=timeout(Duration::from_secs(20),reader::browse(&connection.session,path))=>result.map_err(|_|Fault::Timeout)?,
    }
}

#[tauri::command]
pub(crate) async fn sftp_browse(
    window: WebviewWindow,
    request: Request,
) -> Result<Response, AppError> {
    let id = &request.request_id;
    let app = verified_app(&window).map_err(|_| Fault::Invalid.report(id))?;
    if !valid_id(id) || !valid_id(&request.session_id) {
        return Err(Fault::Invalid.report(id));
    }
    let page = browse(&app.state::<Sessions>(), &request)
        .await
        .map_err(|error| error.report(id))?;
    Ok(Response {
        request_id: request.request_id,
        session_id: request.session_id,
        page,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Mutation {
    request_id: String,
    session_id: String,
    change: writer::Change,
}

#[tauri::command]
pub(crate) async fn sftp_mutate(
    window: WebviewWindow,
    request: Mutation,
) -> Result<Response, AppError> {
    let id = &request.request_id;
    let app = verified_app(&window).map_err(|_| Fault::Invalid.report(id))?;
    if !valid_id(id) || !valid_id(&request.session_id) {
        return Err(Fault::Invalid.report(id));
    }
    writer::validate(&request.change).map_err(|e| e.report(id))?;
    let mut connection = connect(
        &app.state::<Sessions>(),
        &request.session_id,
        Purpose::Browse,
    )
    .await
    .map_err(|e| e.report(id))?;
    // Keep the channel alive through read-back and cleanup. Individual SFTP
    // requests have their own deadlines. Never replay a lost acknowledgement.
    let page = tokio::select! {
        biased;
        _=connection.stop.changed()=>Err(Fault::Unconfirmed),
        result=writer::apply(&connection.session, &request.change, connection.posix_rename)=>result,
    }
    .map_err(|e| e.report(id))?;
    Ok(Response {
        request_id: request.request_id,
        session_id: request.session_id,
        page,
    })
}
