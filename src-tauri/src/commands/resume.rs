use crate::terminal;
use std::path::PathBuf;

/// Spawns a terminal running `claude --resume` for the given session and cwd.
#[tauri::command]
pub fn spawn_resume(session_id: String, cwd: String) -> Result<u32, String> {
    let cwd_path = PathBuf::from(&cwd);
    let which = |bin: &str| which_on_path(bin);
    let cfg =
        terminal::build_command(&session_id, &cwd_path, which).map_err(|e| format!("{e:?}"))?;
    terminal::spawn(&cfg).map_err(|e| format!("{e:?}"))
}

fn which_on_path(bin: &str) -> bool {
    if let Ok(path) = std::env::var("PATH") {
        return path.split(':').any(|dir| {
            let candidate = std::path::Path::new(dir).join(bin);
            // Not strictly checking +x; on Linux PATH binaries are typically executable.
            candidate.is_file()
        });
    }
    false
}
