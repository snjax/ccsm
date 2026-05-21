mod commands;
mod terminal;
mod watcher;

use commands::sessions::AppState;
use std::path::PathBuf;

#[tauri::command]
fn parser_version() -> String {
    ccsm_parser::version().to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let root = ccsm_parser::default_root().unwrap_or_else(|| PathBuf::from(".claude/projects"));
    let state = AppState::new(root);

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(state)
        .setup(|app| {
            watcher::spawn(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            parser_version,
            commands::resume::spawn_resume,
            commands::sessions::list_projects,
            commands::sessions::get_session,
            commands::sessions::get_session_meta,
            commands::sessions::get_session_html,
            commands::sessions::get_session_render,
            commands::sessions::get_session_render_tail,
            commands::sessions::get_session_markdown,
            commands::sessions::search,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
