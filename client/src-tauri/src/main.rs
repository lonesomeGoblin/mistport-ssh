#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod credentials;
mod inventory;
mod profiles;
mod ssh;
use tauri::{Manager, webview::PageLoadEvent};

fn main() {
    tauri::Builder::default()
        .manage(inventory::Inventory::default())
        .manage(ssh::Checks::default())
        .manage(ssh::pty::Sessions::default())
        .on_page_load(|view, payload| {
            if view.label() == "main" && matches!(payload.event(), PageLoadEvent::Started) {
                view.state::<ssh::Checks>().cancel(None);
                view.state::<ssh::pty::Sessions>().clear();
            }
        })
        .invoke_handler(tauri::generate_handler![
            inventory::profiles_list,
            inventory::profiles_save,
            ssh::ssh_verify,
            ssh::ssh_accept,
            ssh::ssh_cancel,
            ssh::login::ssh_login,
            ssh::pty::pty_open,
            ssh::pty::pty_stream,
            ssh::pty::pty_write,
            ssh::pty::pty_resize,
            ssh::pty::pty_ack,
            ssh::pty::pty_close
        ])
        .run(tauri::generate_context!())
        .expect("无法启动雾港 SSH");
}
