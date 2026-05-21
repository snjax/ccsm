use crate::commands::sessions::AppState;
use crate::terminal;
use std::path::PathBuf;
use tauri::State;

/// Spawns a terminal running `claude --resume` for the given session and cwd.
#[tauri::command]
pub fn spawn_resume(
    session_id: String,
    cwd: String,
    skip_permissions: Option<bool>,
    state: State<'_, AppState>,
) -> Result<u32, String> {
    let cwd_path = PathBuf::from(&cwd);
    terminal::validate_session_id(&session_id).map_err(|e| format!("{e}"))?;
    terminal::validate_cwd(&cwd_path).map_err(|e| format!("{e}"))?;

    let template = state
        .terminal_template
        .as_ref()
        .ok_or_else(|| "no terminal found on this system".to_string())?;
    let cmd = build_resume_command(
        &state.claude_bin,
        &session_id,
        skip_permissions.unwrap_or(false),
    );
    let cfg = terminal::materialize(template, &cmd, &cwd_path).map_err(|e| format!("{e}"))?;
    terminal::spawn(&cfg).map_err(|e| format!("{e}"))
}

pub(crate) fn build_resume_command(
    claude_bin: &str,
    session_id: &str,
    skip_permissions: bool,
) -> String {
    let mut cmd = format!(
        "{} --resume {}",
        terminal::shell_quote(claude_bin),
        terminal::shell_quote(session_id)
    );
    if skip_permissions {
        cmd.push_str(" --dangerously-skip-permissions");
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION_ID: &str = "80064ca2-7797-4e9a-9996-4ed313f23ba9";

    #[test]
    fn resume_command_includes_skip_permissions_when_requested() {
        let cmd = build_resume_command("/home/me/bin/claude", SESSION_ID, true);

        assert_eq!(
            cmd,
            "'/home/me/bin/claude' --resume '80064ca2-7797-4e9a-9996-4ed313f23ba9' --dangerously-skip-permissions"
        );
    }

    #[test]
    fn resume_command_omits_skip_permissions_by_default() {
        let cmd = build_resume_command("/home/me/bin/claude", SESSION_ID, false);

        assert_eq!(
            cmd,
            "'/home/me/bin/claude' --resume '80064ca2-7797-4e9a-9996-4ed313f23ba9'"
        );
    }

    #[test]
    fn resume_command_shell_quotes_inputs() {
        let cmd = build_resume_command("/home/me/claude's bin/claude", "id'with quote", false);

        assert_eq!(
            cmd,
            "'/home/me/claude'\\''s bin/claude' --resume 'id'\\''with quote'"
        );
    }
}
