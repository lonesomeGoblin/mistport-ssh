#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inventory;
mod profiles;

fn main() {
    tauri::Builder::default()
        .manage(inventory::Inventory::default())
        .invoke_handler(tauri::generate_handler![
            inventory::profiles_list,
            inventory::profiles_save
        ])
        .run(tauri::generate_context!())
        .expect("无法启动雾港 SSH");
}
