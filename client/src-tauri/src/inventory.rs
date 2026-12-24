use std::sync::Mutex;

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::profiles::{Profile, ProfileStore};

const APP_ID: &str = "io.github.lonesomegoblin.mistport-ssh";
const UNAVAILABLE: &str = "主机库不可用";

#[derive(Default)]
pub(crate) struct Inventory(Mutex<Option<ProfileStore>>);

fn authorized(app: &str, label: &str, webview: &str, page: &str, dev: bool) -> bool {
    if app != APP_ID || label != "main" || webview != "main" {
        return false;
    }
    if dev {
        page == "http://127.0.0.1:1420/"
    } else {
        matches!(page, "http://tauri.localhost/" | "tauri://localhost/")
    }
}

// Resolve the path only after checking the caller. Fixture launches must never
// open an inventory, even when the webview calls a command directly.
pub(crate) fn verified_app(window: &WebviewWindow) -> Result<AppHandle, String> {
    let app = window.app_handle();
    let url = window.url().map_err(|_| UNAVAILABLE)?;
    if !authorized(
        &app.config().identifier,
        window.as_ref().window().label(),
        window.as_ref().label(),
        url.as_str(),
        tauri::is_dev(),
    ) {
        return Err(UNAVAILABLE.into());
    }
    Ok(app.clone())
}

pub(crate) async fn access<T: Send + 'static>(
    window: WebviewWindow,
    action: impl FnOnce(&mut ProfileStore) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let app = verified_app(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Inventory>();
        let mut inventory = state.0.lock().map_err(|_| UNAVAILABLE)?;
        if inventory.is_none() {
            let mut root = app.path().app_local_data_dir().map_err(|_| UNAVAILABLE)?;
            // The development server must never read the packaged client's database.
            if tauri::is_dev() {
                root.push("development");
            }
            *inventory = Some(ProfileStore::open(&root.join("profiles.sqlite3"))?);
        }
        action(inventory.as_mut().ok_or(UNAVAILABLE)?)
    })
    .await
    .map_err(|_| UNAVAILABLE)?
}

#[tauri::command]
pub(crate) async fn profiles_list(window: WebviewWindow) -> Result<Vec<Profile>, String> {
    access(window, |store| store.list()).await
}

#[tauri::command]
pub(crate) async fn profiles_save(
    window: WebviewWindow,
    input: Profile,
) -> Result<Profile, String> {
    access(window, move |store| store.save(input)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_embedded_app_development_server_and_fixture() {
        let page = "http://tauri.localhost/";
        let dev = "http://127.0.0.1:1420/";
        assert!(authorized(APP_ID, "main", "main", page, false));
        assert!(authorized(APP_ID, "main", "main", dev, true));
        assert!(!authorized(APP_ID, "main", "main", dev, false));
        assert!(!authorized(APP_ID, "main", "main", page, true));
        assert!(!authorized(
            &format!("{APP_ID}.fixture"),
            "main",
            "main",
            page,
            false
        ));
        assert!(!authorized(APP_ID, "aux", "main", page, false));
        assert!(!authorized(APP_ID, "main", "aux", page, false));
        for target in [
            "http://127.0.0.1:1421/",
            "http://tauri.localhost.invalid/",
            "http://tauri.localhost:1420/",
            "http://tauri.localhost/file",
            "http://tauri.localhost/?redirect=1",
            "https://example.invalid/",
        ] {
            for mode in [false, true] {
                assert!(!authorized(APP_ID, "main", "main", target, mode));
            }
        }
    }
}
