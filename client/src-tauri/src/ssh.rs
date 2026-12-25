//! The main window owns at most one live host identity check. Only the
//! backend supplies endpoints, fingerprints and one-use challenge IDs.
pub(crate) mod login;
pub(crate) mod monitor;
pub(crate) mod pty;
pub(crate) mod sftp;
mod transport;

use crate::{
    inventory::{access, verified_app},
    profiles::{HostKey, Profile},
};
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, time::Duration};
use tauri::{Manager, WebviewWindow, ipc::Channel};
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    request_id: String,
    host_id: String,
    profile_version: i64,
    jump: Option<JumpRef>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JumpRef {
    host_id: String,
    profile_version: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppError {
    code: &'static str,
    request_id: String,
    retryable: bool,
    safe_message: &'static str,
}

fn failure(id: &str, code: &'static str) -> AppError {
    let (retryable, safe_message) = match code {
        "changed" => (false, "登录前主机指纹已变更，已阻止认证，请重新核验"),
        "identity" => (true, "无法使用指定的本机私钥或用户证书"),
        "credential" => (true, "系统凭据不可用，请核对用户名或重新输入"),
        "partial_save" => (false, "跳板机密码已保存，目标主机密码保存失败，终端已关闭"),
        "save" => (true, "凭据未能保存，终端已关闭"),
        "agent" => (true, "请检查系统 SSH Agent，并仅加载一个 Ed25519 身份"),
        "auth" => (true, "认证未通过，请核对用户名和登录方式"),
        "terminal" => (true, "终端通道不可用"),
        "timeout" => (true, "主机核验超时，请重试"),
        "network" => (true, "无法连接，请检查地址、端口和网络"),
        "handshake" => (true, "SSH 握手失败，请检查服务和主机密钥类型"),
        "profile" => (false, "配置不可用或已变更，请重新加载主机库"),
        "cancelled" => (false, "已取消主机核验"),
        "busy" => (true, "请先完成当前主机核验"),
        "trust" => (false, "无法确认主机身份，信任记录未更新"),
        _ => (false, "主机核验请求无效或已过期"),
    };
    AppError {
        code,
        request_id: if valid_id(id) {
            id.to_owned()
        } else {
            String::new()
        },
        retryable,
        safe_message,
    }
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 36
        && Uuid::try_parse(id)
            .is_ok_and(|value| value.get_version_num() == 4 && value.to_string() == id)
}

struct Decision {
    finalizes: bool,
    id: String,
    accept: oneshot::Sender<()>,
}

struct Pending {
    id: String,
    cancel: Option<oneshot::Sender<()>>,
    decision: Option<Decision>,
    accepted: bool,
}

#[derive(Default)]
pub(crate) struct Checks(Mutex<Option<Pending>>);

struct Check<'a> {
    owner: &'a Checks,
    id: &'a str,
}

impl Checks {
    fn start<'a>(&'a self, id: &'a str) -> Result<(Check<'a>, oneshot::Receiver<()>), AppError> {
        let mut slot = self.0.lock().map_err(|_| failure(id, "invalid"))?;
        if slot.is_some() {
            return Err(failure(id, "busy"));
        }
        let (cancel, rx) = oneshot::channel();
        *slot = Some(Pending {
            id: id.to_owned(),
            cancel: Some(cancel),
            decision: None,
            accepted: false,
        });
        Ok((Check { owner: self, id }, rx))
    }

    pub(crate) fn cancel(&self, id: Option<&str>) {
        if let Ok(mut slot) = self.0.lock()
            && slot
                .as_ref()
                .is_some_and(|p| id.is_none_or(|value| value == p.id))
            && let Some(pending) = slot.as_mut()
            && !pending.accepted
            && let Some(cancel) = pending.cancel.take()
        {
            pending.decision = None;
            let _ = cancel.send(());
        }
    }

    fn accept(&self, id: &str, challenge: &str) -> Result<(), AppError> {
        let invalid = || failure(id, "invalid");
        let mut slot = self.0.lock().map_err(|_| invalid())?;
        let pending = slot.as_mut().filter(|p| p.id == id).ok_or_else(invalid)?;
        if !pending.decision.as_ref().is_some_and(|d| d.id == challenge) {
            return Err(invalid());
        }
        let decision = pending.decision.take().ok_or_else(invalid)?;
        decision.accept.send(()).map_err(|_| invalid())?;
        pending.accepted = decision.finalizes;
        Ok(())
    }
}

impl Check<'_> {
    fn commit_login(&self) -> Result<(), AppError> {
        let cancelled = || failure(self.id, "cancelled");
        let mut slot = self.owner.0.lock().map_err(|_| cancelled())?;
        let pending = slot
            .as_mut()
            .filter(|p| p.id == self.id && p.cancel.is_some())
            .ok_or_else(cancelled)?;
        pending.accepted = true;
        Ok(())
    }

    fn challenge(&self, step: Step) -> Result<(String, oneshot::Receiver<()>), AppError> {
        let invalid = || failure(self.id, "invalid");
        let mut slot = self.owner.0.lock().map_err(|_| invalid())?;
        let pending = slot
            .as_mut()
            .filter(|p| {
                p.id == self.id && p.cancel.is_some() && !p.accepted && p.decision.is_none()
            })
            .ok_or_else(invalid)?;
        let (accept, rx) = oneshot::channel();
        let id = Uuid::new_v4().to_string();
        pending.decision = Some(Decision {
            finalizes: step != Step::Via,
            id: id.clone(),
            accept,
        });
        Ok((id, rx))
    }
}

impl Drop for Check<'_> {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.owner.0.lock() {
            *slot = None
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[serde(tag = "type")]
pub(crate) enum Event {
    Ready,
    Challenge {
        #[serde(rename = "challengeId")]
        challenge_id: Option<String>,
        prompt: Box<Prompt>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Prompt {
    host: String,
    port: u16,
    role: &'static str,
    via_jump: bool,
    #[serde(flatten)]
    presented: HostKey,
    previous: Option<HostKey>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Direct,
    Jump,
    Via,
}

#[derive(Clone)]
struct Route {
    target: Profile,
    jump: Option<Profile>,
}

struct Pins {
    target: Option<HostKey>,
    jump: Option<HostKey>,
}

impl Route {
    fn select(profiles: &[Profile], request: &Request) -> Result<Self, AppError> {
        let invalid = || failure(&request.request_id, "profile");
        let lookup = |id: &str, version| {
            profiles
                .iter()
                .find(|p| p.id == id && p.version == version)
                .cloned()
                .ok_or_else(invalid)
        };
        let target = lookup(&request.host_id, request.profile_version)?;
        let jump = match &request.jump {
            None if target.jump.is_empty() => None,
            Some(reference) if !target.jump.is_empty() && target.jump == reference.host_id => {
                let gate = lookup(&reference.host_id, reference.profile_version)?;
                if !gate.jump.is_empty() {
                    return Err(invalid());
                }
                Some(gate)
            }
            _ => return Err(invalid()),
        };
        Ok(Self { target, jump })
    }

    async fn load(window: &WebviewWindow, request: &Request) -> Result<Self, AppError> {
        let rows = access(window.clone(), |store| store.list())
            .await
            .map_err(|_| failure(&request.request_id, "profile"))?;
        Self::select(&rows, request)
    }

    async fn keys(&self, window: &WebviewWindow, id: &str) -> Result<Pins, AppError> {
        let route = self.clone();
        access(window.clone(), move |store| {
            let (target, jump) = match route.jump {
                Some(gate) => store.route_keys(&route.target, &gate)?,
                None => (store.trusted(&route.target)?, None),
            };
            Ok(Pins { target, jump })
        })
        .await
        .map_err(|_| failure(id, "profile"))
    }
}

fn connection_error(id: &str, err: transport::Failure) -> AppError {
    failure(
        id,
        match err {
            transport::Failure::Timeout => "timeout",
            transport::Failure::Network => "network",
            transport::Failure::Handshake => "handshake",
            transport::Failure::Changed => "changed",
        },
    )
}

async fn verify(
    window: WebviewWindow,
    check: &Check<'_>,
    request: Request,
    events: Channel<Event>,
) -> Result<Option<(Profile, HostKey)>, AppError> {
    let id = check.id;
    let route = Route::load(&window, &request).await?;
    let pins = route.keys(&window, id).await?;
    let (profile, previous, step) = match route.jump {
        Some(gate) => (gate, pins.jump, Step::Jump),
        None => (route.target, pins.target, Step::Direct),
    };
    let port = profile.port.parse().map_err(|_| failure(id, "profile"))?;
    let key = transport::probe(&profile.host, port, Duration::from_secs(12))
        .await
        .map_err(|err| connection_error(id, err))?;
    let accepted = confirm_key(check, &profile, &key, previous, step, &events).await?;
    Ok(accepted.then_some((profile, key)))
}

async fn confirm_key(
    check: &Check<'_>,
    profile: &Profile,
    key: &HostKey,
    previous: Option<HostKey>,
    step: Step,
    events: &Channel<Event>,
) -> Result<bool, AppError> {
    let id = check.id;
    if previous.as_ref() == Some(key) {
        return Ok(false);
    }
    let port = profile.port.parse().map_err(|_| failure(id, "profile"))?;
    let prompt = Prompt {
        host: profile.host.clone(),
        port,
        role: if step == Step::Jump { "jump" } else { "target" },
        via_jump: step == Step::Via,
        presented: key.clone(),
        previous,
    };
    // A mismatched key never receives a decision sender, even if a webview
    // attempts to bypass the disabled controls.
    if prompt.previous.is_some() {
        events
            .send(Event::Challenge {
                challenge_id: None,
                prompt: Box::new(prompt),
            })
            .map_err(|_| failure(id, "invalid"))?;
        return std::future::pending().await;
    }
    let (challenge_id, answer) = check.challenge(step)?;
    events
        .send(Event::Challenge {
            challenge_id: Some(challenge_id),
            prompt: Box::new(prompt),
        })
        .map_err(|_| failure(id, "invalid"))?;
    answer.await.map_err(|_| failure(id, "cancelled"))?;
    Ok(true)
}

#[tauri::command]
pub(crate) async fn ssh_verify(
    window: WebviewWindow,
    request: Request,
    events: Channel<Event>,
) -> Result<(), AppError> {
    let id = request.request_id.clone();
    let app = verified_app(&window).map_err(|_| failure(&id, "invalid"))?;
    if !valid_id(&id) {
        return Err(failure(&id, "invalid"));
    }
    let checks = app.state::<Checks>();
    let (check, cancelled) = checks.start(&id)?;
    events
        .send(Event::Ready)
        .map_err(|_| failure(&id, "invalid"))?;
    let waiting = verify(window.clone(), &check, request, events);
    let approved = tokio::select! {
        biased;
        _ = cancelled => return Err(failure(&id, "cancelled")),
        result = waiting => result?,
        _ = tokio::time::sleep(Duration::from_secs(132)) => return Err(failure(&id, "timeout")),
    };
    // spawn_blocking cannot be cancelled once running. An accepted decision
    // owns the slot until the transaction has either committed or rolled back.
    if let Some((profile, key)) = approved {
        access(window, move |store| store.remember(&profile, &key))
            .await
            .map_err(|_| failure(&id, "trust"))?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn ssh_accept(
    window: WebviewWindow,
    request_id: String,
    challenge_id: String,
) -> Result<(), AppError> {
    let app = verified_app(&window).map_err(|_| failure(&request_id, "invalid"))?;
    app.state::<Checks>().accept(&request_id, &challenge_id)
}

#[tauri::command]
pub(crate) fn ssh_cancel(window: WebviewWindow, request_id: String) -> Result<(), AppError> {
    let app = verified_app(&window).map_err(|_| failure(&request_id, "invalid"))?;
    app.state::<Checks>().cancel(Some(&request_id));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn challenges_are_single_use_and_bound_to_the_live_request() {
        let checks = Checks::default();
        let (first, _cancel) = checks.start("a").unwrap();
        assert!(checks.start("b").is_err());
        assert!(checks.accept("a", "fake").is_err());
        let (challenge, mut decision) = first.challenge(Step::Direct).unwrap();
        assert!(checks.accept("b", &challenge).is_err());
        assert!(checks.accept("a", "fake").is_err());
        assert!(decision.try_recv().is_err());
        checks.cancel(Some("b"));
        checks.accept("a", &challenge).unwrap();
        decision.try_recv().unwrap();
        assert!(checks.accept("a", &challenge).is_err());
        drop(first);
        let (second, mut cancelled) = checks.start("b").unwrap();
        let (next, mut decision) = second.challenge(Step::Direct).unwrap();
        assert_ne!(next, challenge);
        assert!(checks.accept("b", &challenge).is_err());
        checks.cancel(None);
        cancelled.try_recv().unwrap();
        assert!(checks.accept("b", &next).is_err());
        assert!(decision.try_recv().is_err());
    }
    #[test]
    fn accepted_decision_owns_slot_until_storage_finishes() {
        let checks = Checks::default();
        let (check, mut cancel) = checks.start("a").unwrap();
        let (token, mut decision) = check.challenge(Step::Direct).unwrap();
        checks.accept("a", &token).unwrap();
        checks.cancel(None);
        assert!(matches!(
            cancel.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        decision.try_recv().unwrap();
        assert!(checks.start("b").is_err());
        assert!(check.challenge(Step::Direct).is_err());
        drop(check);
        assert!(checks.start("b").is_ok());
    }
    #[test]
    fn accepting_target_through_jump_does_not_commit_login() {
        let checks = Checks::default();
        let (check, mut cancel) = checks.start("a").unwrap();
        let (token, mut decision) = check.challenge(Step::Via).unwrap();
        assert!(checks.accept("b", &token).is_err());
        checks.accept("a", &token).unwrap();
        decision.try_recv().unwrap();
        assert!(checks.accept("a", &token).is_err());
        checks.cancel(None);
        cancel.try_recv().unwrap();
        assert!(check.commit_login().is_err());
    }
    #[test]
    fn login_cancellation_and_commit_are_mutually_exclusive() {
        let checks = Checks::default();
        let (first, mut cancelled) = checks.start("a").unwrap();
        checks.cancel(Some("a"));
        cancelled.try_recv().unwrap();
        assert!(first.commit_login().is_err());
        drop(first);
        let (second, mut late) = checks.start("b").unwrap();
        second.commit_login().unwrap();
        checks.cancel(Some("b"));
        assert!(matches!(
            late.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        assert!(checks.start("c").is_err());
    }
    #[test]
    fn invalid_identifiers_never_appear_in_errors() {
        assert_eq!(failure("private-value", "invalid").request_id, "");
        assert!(valid_id(&Uuid::new_v4().to_string()));
    }
}
