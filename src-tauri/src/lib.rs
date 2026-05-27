pub mod commands;
pub mod converter;
pub mod db;
pub mod file_handler;
pub mod presidio_client;
pub mod result_capture;
pub mod sanitizer;
pub mod session;

use std::sync::Arc;

use db::Database;
use db::SqliteDatabase;
use file_handler::FileHandler;
use session::SessionManager;
use tauri::Manager;

pub struct AppState {
    pub session_manager: SessionManager,
    pub model_dir: std::path::PathBuf,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            std::fs::create_dir_all(&app_data_dir)?;

            let db_path = app_data_dir.join("cloudsafe.db");
            let workspace_root = app_data_dir.join("workspaces");
            std::fs::create_dir_all(&workspace_root)?;

            let db = SqliteDatabase::new(&db_path)?;
            db.init()?;
            let db = Arc::new(db);

            let file_handler = FileHandler::new(workspace_root);
            let session_manager = SessionManager::new(db, file_handler);

            // Default ML model directory
            let model_dir = app_data_dir.join("models").join("bert-ner");
            std::fs::create_dir_all(&model_dir).ok();

            app.manage(AppState {
                session_manager,
                model_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::create_session,
            commands::delete_session,
            commands::list_sessions,
            commands::get_session,
            commands::add_file_to_session,
            commands::remove_file,
            commands::get_session_files,
            commands::convert_session_files,
            commands::scan_sensitive_info,
            commands::validate_mapping,
            commands::apply_masking,
            commands::save_capture_results,
            commands::get_capture_results,
            commands::update_turn_selection,
            commands::generate_final_output,
            commands::reverse_masking,
            commands::download_model,
            commands::get_model_status,
            commands::get_masked_files,
            commands::read_masked_file,
            commands::add_sensitive_word,
            commands::remove_placeholder,
            commands::restore_report,
            commands::save_restored,
            commands::open_file,
            commands::reset_environment,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
