use crate::commands::sessions::AppState;
use crate::terminal;
use std::path::PathBuf;
use tauri::State;

/// Spawns a terminal running `claude --resume` for the given session and cwd.
#[tauri::command]
pub fn spawn_resume(
    session_id: String,
    cwd: String,
    state: State<'_, AppState>,
) -> Result<u32, String> {
    let cwd_path = PathBuf::from(&cwd);
    let template = state
        .terminal_template
        .as_ref()
        .ok_or_else(|| "no terminal found on this system".to_string())?;
    let cfg =
        terminal::materialize(template, &session_id, &cwd_path).map_err(|e| format!("{e}"))?;
    terminal::spawn(&cfg).map_err(|e| format!("{e}"))
}
