pub mod error;
pub mod models;

use crate::error::AppResult;
use crate::models::HealthStatus;

#[tauri::command]
fn get_health() -> AppResult<HealthStatus> {
    Ok(HealthStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        portable_data_dir: "./data".to_string(),
        game_running: false,
        active_profile_id: None,
        active_profile_name: None,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![get_health])
        .run(tauri::generate_context!())
        .expect("error while running SDV Mod Manager");
}
