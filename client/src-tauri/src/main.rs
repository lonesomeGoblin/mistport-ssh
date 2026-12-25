#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chat;
mod credentials;
mod exit;
mod inventory;
mod profiles;
mod ssh;
use tauri::{Manager, webview::PageLoadEvent};

fn main() {
    tauri::Builder::default()
        .manage(inventory::Inventory::default())
        .manage(ssh::Checks::default())
        .manage(ssh::pty::Sessions::default())
        .manage(ssh::sftp::transfer::Transfers::default())
        .manage(chat::Chats::default())
        .manage(exit::Guard::default())
        .on_window_event(exit::on_window_event)
        .on_page_load(|view, payload| {
            if view.label() == "main" && matches!(payload.event(), PageLoadEvent::Started) {
                view.state::<chat::Chats>().clear();
                view.state::<exit::Guard>().clear();
                view.state::<ssh::Checks>().cancel(None);
                view.state::<ssh::sftp::transfer::Transfers>().clear();
                view.state::<ssh::pty::Sessions>().clear();
            }
        })
        .invoke_handler(tauri::generate_handler![
            chat::chat_prepare,
            chat::chat_send,
            chat::chat_cancel,
            exit::watch_exit,
            exit::answer_exit,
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
            ssh::monitor::monitor_read,
            ssh::sftp::sftp_browse,
            ssh::sftp::sftp_mutate,
            ssh::sftp::transfer::download_directory,
            ssh::sftp::transfer::transfer_start,
            ssh::sftp::transfer::transfer_control,
            ssh::pty::pty_close
        ])
        .build(tauri::generate_context!())
        .expect("无法启动雾港 SSH")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<chat::Chats>().clear();
                app.state::<ssh::sftp::transfer::Transfers>().clear();
                app.state::<ssh::pty::Sessions>().clear();
            }
        });
}
