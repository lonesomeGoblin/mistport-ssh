//! A native close request is the only way to arm the exit decision.
use crate::{inventory::verified_app, ssh::sftp::transfer::Transfers};
use std::sync::Mutex;
use tauri::{Manager, WebviewWindow, WindowEvent, ipc::Channel};

#[derive(Default)]
struct State {
    events: Option<Channel<bool>>,
    requested: bool,
}
#[derive(Default)]
pub(crate) struct Guard(Mutex<State>);

impl Guard {
    pub(crate) fn clear(&self) {
        if let Ok(mut state) = self.0.lock() {
            *state = State::default()
        }
    }
}

#[tauri::command]
pub(crate) fn watch_exit(window: WebviewWindow, events: Channel<bool>) -> Result<(), String> {
    let app = verified_app(&window)?;
    let guard = app.state::<Guard>();
    let mut state = guard.0.lock().map_err(|_| "无法注册退出确认")?;
    state.events = Some(events);
    Ok(())
}

pub(crate) fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let guard = window.state::<Guard>();
    let pending = window.state::<Transfers>().pending();
    let Ok(mut state) = guard.0.lock() else {
        api.prevent_close();
        return;
    };
    if let Some(events) = &state.events {
        api.prevent_close();
        state.requested = events.send(pending).is_ok();
    } else if pending {
        api.prevent_close();
    }
}

#[tauri::command]
pub(crate) fn answer_exit(window: WebviewWindow, close: bool, discard: bool) -> Result<(), String> {
    let app = verified_app(&window)?;
    let guard = app.state::<Guard>();
    let pending = app.state::<Transfers>().pending();
    {
        let mut state = guard.0.lock().map_err(|_| "退出确认不可用")?;
        if !std::mem::take(&mut state.requested) {
            return Err("没有等待确认的退出请求".into());
        }
    }
    if close {
        if pending && !discard {
            return Err("仍有文件传输，请检查队列后再退出".into());
        }
        window.destroy().map_err(|_| "关闭窗口失败")?;
    }
    Ok(())
}
