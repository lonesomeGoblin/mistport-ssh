//! Authentication is a second explicit action. No IPC command accepts a
//! password, private key, host address or credential-store target.
use super::{
    AppError, Checks, Event, Request, failure,
    pty::{Address, Sessions},
    select_profile,
    transport::Link,
    valid_id, verified_app,
};
use crate::{
    credentials::{Error, Secret, Target, files},
    inventory::access,
    profiles::{HostKey, Profile},
};
use std::time::Duration;
use tauri::{Manager, WebviewWindow, ipc::Channel};
use tokio::time::timeout;

#[cfg(windows)]
fn parent(window: &WebviewWindow) -> Result<isize, ()> {
    window
        .hwnd()
        .map(|parent| parent.0 as isize)
        .map_err(|_| ())
}
#[cfg(not(windows))]
fn parent(_: &WebviewWindow) -> Result<isize, ()> {
    Err(())
}

async fn password(
    window: &WebviewWindow,
    profile: &Profile,
    key: &HostKey,
    manual: bool,
    id: &str,
) -> Result<(Target, Secret), AppError> {
    let bad = || failure(id, "credential");
    let target = Target::new(profile, key, None, tauri::is_dev()).map_err(|_| bad())?;
    let hwnd = parent(window).map_err(|_| bad())?;
    tauri::async_runtime::spawn_blocking(move || {
        let saved = if manual { None } else { target.read()? };
        let value = match saved {
            Some(secret) => secret,
            None => target.prompt(hwnd)?,
        };
        Ok((target, value))
    })
    .await
    .map_err(|_| bad())?
    .map_err(|error: Error| {
        if error == Error::Cancelled {
            failure(id, "cancelled")
        } else {
            bad()
        }
    })
}

async fn pinned_profile(
    window: &WebviewWindow,
    request: Request,
) -> Result<(Profile, HostKey), AppError> {
    let id = request.request_id.clone();
    let profiles = access(window.clone(), |store| store.list())
        .await
        .map_err(|_| failure(&id, "profile"))?;
    let profile = select_profile(profiles, &request)?;
    let copy = profile.clone();
    let key = access(window.clone(), move |store| store.trusted(&copy))
        .await
        .map_err(|_| failure(&id, "profile"))?
        .ok_or_else(|| failure(&id, "trust"))?;
    Ok((profile, key))
}

enum Method {
    Password(Target, Secret),
    Agent,
    Identity(Box<files::Identity>),
}

async fn login(
    window: &WebviewWindow,
    request: Request,
    manual: bool,
    cancel: &mut tokio::sync::oneshot::Receiver<()>,
) -> Result<(Link, Profile, Option<(Target, Secret)>), AppError> {
    let id = request.request_id.clone();
    let (profile, key) = pinned_profile(window, request).await?;
    if !window.state::<Sessions>().available(&profile.id) {
        return Err(failure(&id, "busy"));
    }
    let port = profile.port.parse().map_err(|_| failure(&id, "profile"))?;
    let dial = timeout(
        Duration::from_secs(12),
        Link::pinned(&profile.host, port, key.clone()),
    );
    let mut link = tokio::select! {
        biased;
        _ = &mut *cancel => return Err(failure(&id,"cancelled")),
        result=dial=>result.map_err(|_| failure(&id, "timeout"))?
            .map_err(|error|failure(&id,if error==super::transport::Failure::Changed{"changed"}else{"handshake"}))?,
    };
    // Wait for the native prompt itself to return even after cancellation.
    // A second login must never overlap the live system dialog.
    let credential = match profile.auth.as_str() {
        "password" => {
            let (target, secret) = password(window, &profile, &key, manual, &id).await?;
            Method::Password(target, secret)
        }
        "agent" => Method::Agent,
        "key" | "cert" => {
            let hwnd = parent(window).map_err(|_| failure(&id, "identity"))?;
            let identity = files::select(hwnd, &profile, cancel)
                .await
                .map_err(|error| {
                    failure(
                        &id,
                        if error == Error::Cancelled {
                            "cancelled"
                        } else {
                            "identity"
                        },
                    )
                })?;
            Method::Identity(Box::new(identity))
        }
        _ => return Err(failure(&id, "credential")),
    };
    // The native credential dialog can remain open while another instance
    // edits the profile. Revalidate the entire snapshot before authentication.
    let copy = profile.clone();
    let now = access(window.clone(), move |store| store.trusted(&copy))
        .await
        .map_err(|_| failure(&id, "profile"))?;
    if now.as_ref() != Some(&key) {
        return Err(failure(&id, "trust"));
    }
    let auth = timeout(Duration::from_secs(20), async {
        match credential {
            Method::Password(target, secret) => {
                let ok = link.password(&profile.user, secret.expose()).await;
                Ok((ok, Some((target, secret))))
            }
            Method::Identity(identity) => {
                let ok = link
                    .identity(&profile.user, identity.key, identity.certificate)
                    .await
                    .map_err(|_| failure(&id, "identity"))?;
                Ok((ok, None))
            }
            Method::Agent => {
                #[cfg(windows)]
                {
                    link.agent(&profile.user)
                        .await
                        .map(|ok| (ok, None))
                        .map_err(|_| failure(&id, "agent"))
                }
                #[cfg(not(windows))]
                {
                    Err(failure(&id, "agent"))
                }
            }
        }
    });
    let (accepted, credential) = tokio::select! {
        biased;
        _ = cancel => return Err(failure(&id,"cancelled")),
        result=auth => result.map_err(|_|failure(&id,"timeout"))??,
    };
    if !accepted {
        return Err(failure(&id, "auth"));
    }
    Ok((link, profile, credential))
}

#[tauri::command]
pub(crate) async fn ssh_login(
    window: WebviewWindow,
    request: Request,
    manual: bool,
    events: Channel<Event>,
) -> Result<Address, AppError> {
    let id = request.request_id.clone();
    let app = verified_app(&window).map_err(|_| failure(&id, "invalid"))?;
    if !valid_id(&id) {
        return Err(failure(&id, "invalid"));
    }
    let checks = app.state::<Checks>();
    let (check, mut cancel) = checks.start(&id)?;
    events
        .send(Event::Ready)
        .map_err(|_| failure(&id, "invalid"))?;
    let (link, profile, credential) = login(&window, request, manual, &mut cancel).await?;
    let sessions = app.state::<Sessions>();
    let address = tokio::select! {
        biased;
        _ = &mut cancel => return Err(failure(&id,"cancelled")),
        result = sessions.start(profile.id.clone(),link) => result.map_err(|_|failure(&id,"terminal"))?,
    };
    if let Err(error) = check.commit_login() {
        sessions.remove(&address);
        return Err(error);
    }
    sessions.expire_unclaimed(&address);
    if let Some((target, secret)) = credential
        && secret.should_save()
    {
        let saved = tauri::async_runtime::spawn_blocking(move || target.persist(&secret)).await;
        if !matches!(saved, Ok(Ok(()))) {
            sessions.remove(&address);
            return Err(failure(&id, "save"));
        }
    }
    sessions.pending_login(&address, profile)?;
    Ok(address)
}
