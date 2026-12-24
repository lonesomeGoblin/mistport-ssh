#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inventory;
mod profiles;
mod ssh;
use tauri::{Manager, webview::PageLoadEvent};

fn main() {
    tauri::Builder::default()
        .manage(inventory::Inventory::default())
        .manage(ssh::Checks::default())
        .on_page_load(|view, payload| {
            if view.label() == "main" && matches!(payload.event(), PageLoadEvent::Started) {
                view.state::<ssh::Checks>().cancel(None);
            }
        })
        .invoke_handler(tauri::generate_handler![
            inventory::profiles_list,
            inventory::profiles_save,
            ssh::ssh_verify,
            ssh::ssh_accept,
            ssh::ssh_cancel
        ])
        .run(tauri::generate_context!())
        .expect("无法启动雾港 SSH");
}
