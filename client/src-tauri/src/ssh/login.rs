//! Authentication is a second explicit action. No IPC command accepts a
//! password, private key, host address or credential-store target.
use super::{
    AppError, Check, Checks, Event, Request, Route, Step, confirm_key, connection_error, failure,
    pty::{Address, Sessions},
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
    via: Option<(&Profile, &HostKey)>,
    id: &str,
) -> Result<(Target, Secret), AppError> {
    let bad = || failure(id, "credential");
    let target = Target::new(profile, key, via, tauri::is_dev()).map_err(|_| bad())?;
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

enum Method {
    Password(Target, Secret),
    Agent,
    Identity(Box<files::Identity>),
}

type Saved = (Target, Secret);

struct Login<'a> {
    window: &'a WebviewWindow,
    route: &'a Route,
    check: &'a Check<'a>,
    manual: bool,
}

const DIAL: Duration = Duration::from_secs(12);
type Cancel = tokio::sync::oneshot::Receiver<()>;

impl Login<'_> {
    async fn wait<T>(
        &self,
        cancel: &mut Cancel,
        limit: Duration,
        operation: impl Future<Output = Result<T, AppError>>,
    ) -> Result<T, AppError> {
        let id = self.check.id;
        tokio::select! {
            biased;
            _=cancel=>Err(failure(id,"cancelled")),
            result=timeout(limit,operation)=>result.map_err(|_|failure(id,"timeout"))?,
        }
    }

    async fn connect(
        &self,
        events: &Channel<Event>,
        cancel: &mut Cancel,
    ) -> Result<(Link, Vec<Saved>), AppError> {
        let id = self.check.id;
        let mut saves = Vec::new();
        let pins = self.route.keys(self.window, id).await?;
        let target = &self.route.target;
        let (first, key) = match &self.route.jump {
            Some(gate) => (gate, pins.jump),
            None => (target, pins.target),
        };
        let key = key.ok_or_else(|| failure(id, "trust"))?;
        let port = first.port.parse().map_err(|_| failure(id, "profile"))?;
        let mut link = self
            .wait(cancel, DIAL, async {
                Link::pinned(&first.host, port, key.clone())
                    .await
                    .map_err(|e| connection_error(id, e))
            })
            .await?;
        saves.extend(
            self.authenticate(&mut link, first, &key, None, cancel)
                .await?,
        );

        if let Some(gate) = &self.route.jump {
            let port = target.port.parse().map_err(|_| failure(id, "profile"))?;
            let presented = self
                .wait(cancel, DIAL, async {
                    link.probe_via(&target.host, port, DIAL)
                        .await
                        .map_err(|e| connection_error(id, e))
                })
                .await?;
            let pins = self.route.keys(self.window, id).await?;
            if pins.jump.as_ref() != Some(&key) {
                return Err(failure(id, "trust"));
            }
            let approved = self
                .wait(
                    cancel,
                    Duration::from_secs(120),
                    confirm_key(
                        self.check,
                        target,
                        &presented,
                        pins.target,
                        Step::Via,
                        events,
                    ),
                )
                .await?;
            if approved {
                // Allow cancellation of login while completing the authorized trust write.
                let snapshot = (target.clone(), gate.clone(), key.clone(), presented.clone());
                access(self.window.clone(), move |store| {
                    let (target, gate, key, presented) = snapshot;
                    store.remember_via(&target, &gate, &key, &presented)
                })
                .await
                .map_err(|_| failure(id, "trust"))?;
            }
            link = self
                .wait(cancel, DIAL, async {
                    link.pinned_via(&target.host, port, presented.clone())
                        .await
                        .map_err(|e| connection_error(id, e))
                })
                .await?;
            saves.extend(
                self.authenticate(&mut link, target, &presented, Some((gate, &key)), cancel)
                    .await?,
            );
        }
        Ok((link, saves))
    }

    async fn authenticate(
        &self,
        link: &mut Link,
        profile: &Profile,
        key: &HostKey,
        via: Option<(&Profile, &HostKey)>,
        cancel: &mut Cancel,
    ) -> Result<Option<Saved>, AppError> {
        let id = self.check.id;
        let window = self.window;
        let manual = self.manual;
        // Wait for the native prompt itself to return even after cancellation.
        // A second login must never overlap the live system dialog.
        let credential = match profile.auth.as_str() {
            "password" => {
                let (target, secret) = password(window, profile, key, manual, via, id).await?;
                Method::Password(target, secret)
            }
            "agent" => Method::Agent,
            "key" | "cert" => {
                let hwnd = parent(window).map_err(|_| failure(id, "identity"))?;
                let role = if self.route.target.id == profile.id {
                    "目标主机"
                } else {
                    "跳板机"
                };
                let identity =
                    files::select(hwnd, profile, role, cancel)
                        .await
                        .map_err(|error| {
                            failure(
                                id,
                                if error == Error::Cancelled {
                                    "cancelled"
                                } else {
                                    "identity"
                                },
                            )
                        })?;
                Method::Identity(Box::new(identity))
            }
            _ => return Err(failure(id, "credential")),
        };
        // The native credential dialog can remain open while another instance
        // edits the profile. Revalidate the entire snapshot before authentication.
        let pins = self.route.keys(window, id).await?;
        let trusted = match via {
            Some((_, jump_key)) => {
                pins.target.as_ref() == Some(key) && pins.jump.as_ref() == Some(jump_key)
            }
            None if self.route.jump.is_some() => pins.jump.as_ref() == Some(key),
            None => pins.target.as_ref() == Some(key),
        };
        if !trusted {
            return Err(failure(id, "trust"));
        }
        let (accepted, credential) = self
            .wait(cancel, Duration::from_secs(20), async {
                match credential {
                    Method::Password(target, secret) => {
                        let ok = link.password(&profile.user, secret.expose()).await;
                        Ok((ok, Some((target, secret))))
                    }
                    Method::Identity(identity) => {
                        let ok = link
                            .identity(&profile.user, identity.key, identity.certificate)
                            .await
                            .map_err(|_| failure(id, "identity"))?;
                        Ok((ok, None))
                    }
                    Method::Agent => {
                        #[cfg(windows)]
                        {
                            link.agent(&profile.user)
                                .await
                                .map(|ok| (ok, None))
                                .map_err(|_| failure(id, "agent"))
                        }
                        #[cfg(not(windows))]
                        {
                            Err(failure(id, "agent"))
                        }
                    }
                }
            })
            .await?;
        if !accepted {
            return Err(failure(id, "auth"));
        }
        Ok(credential.filter(|(_, secret)| secret.should_save()))
    }
}

#[tauri::command]
pub(crate) async fn ssh_login(
    window: WebviewWindow,
    request: Request,
    manual: bool,
    events: Channel<Event>,
) -> Result<Address, AppError> {
    let id = request.request_id.as_str();
    let app = verified_app(&window).map_err(|_| failure(id, "invalid"))?;
    if !valid_id(id) {
        return Err(failure(id, "invalid"));
    }
    let checks = app.state::<Checks>();
    let (check, mut cancel) = checks.start(id)?;
    events
        .send(Event::Ready)
        .map_err(|_| failure(id, "invalid"))?;
    let sessions = app.state::<Sessions>();
    let route = Route::load(&window, &request).await?;
    if !sessions.available(&route.target.id) {
        return Err(failure(id, "busy"));
    }
    let login = Login {
        window: &window,
        route: &route,
        check: &check,
        manual,
    };
    let (link, saves) = login.connect(&events, &mut cancel).await?;
    let address = tokio::select! {
        biased;
        _ = &mut cancel => return Err(failure(id,"cancelled")),
        result = sessions.start(route.target.id.clone(),link) => result.map_err(|_|failure(id,"terminal"))?,
    };
    if let Err(error) = check.commit_login() {
        sessions.remove(&address);
        return Err(error);
    }
    sessions.expire_unclaimed(&address);
    for (index, (target, secret)) in saves.into_iter().enumerate() {
        let saved = tauri::async_runtime::spawn_blocking(move || target.persist(&secret)).await;
        if !matches!(saved, Ok(Ok(()))) {
            sessions.remove(&address);
            // Only an explicitly authorized gateway write can precede the target.
            return Err(failure(
                id,
                if index == 0 { "save" } else { "partial_save" },
            ));
        }
    }
    sessions.pending_login(&address, route)?;
    Ok(address)
}
