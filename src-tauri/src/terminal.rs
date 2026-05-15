use std::path::{Path, PathBuf};
use std::process::Command;

/// Linux terminal probes in priority order. Each tuple is (binary, args to run a shell command).
/// The shell command will be appended as a single argv element to be quoted appropriately.
const LINUX_PROBES: &[(&str, &[&str])] = &[
    // $TERMINAL is consulted first programmatically; this list is fallbacks.
    (
        "gnome-terminal",
        &["--working-directory", "{cwd}", "--", "bash", "-c", "{cmd}"],
    ),
    (
        "konsole",
        &["--workdir", "{cwd}", "-e", "bash", "-c", "{cmd}"],
    ),
    (
        "xfce4-terminal",
        &["--working-directory={cwd}", "-x", "bash", "-c", "{cmd}"],
    ),
    (
        "alacritty",
        &["--working-directory", "{cwd}", "-e", "bash", "-c", "{cmd}"],
    ),
    ("kitty", &["--directory", "{cwd}", "bash", "-c", "{cmd}"]),
    (
        "foot",
        &["--working-directory={cwd}", "bash", "-c", "{cmd}"],
    ),
    (
        "wezterm",
        &["start", "--cwd", "{cwd}", "--", "bash", "-c", "{cmd}"],
    ),
    ("xterm", &["-e", "bash", "-c", "cd {cwd_shell} && {cmd}"]),
];

pub struct TerminalSpawn {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug)]
pub enum SpawnError {
    NoTerminalFound,
    CwdMissing(PathBuf),
    InvalidSessionId,
    Io(std::io::Error),
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTerminalFound => write!(f, "no terminal found"),
            Self::CwdMissing(path) => write!(f, "cwd does not exist: {}", path.display()),
            Self::InvalidSessionId => write!(f, "invalid session id"),
            Self::Io(err) => write!(f, "failed to spawn terminal: {err}"),
        }
    }
}

impl std::error::Error for SpawnError {}

pub fn validate_session_id(id: &str) -> Result<(), SpawnError> {
    if uuid::Uuid::parse_str(id).is_ok() {
        Ok(())
    } else {
        Err(SpawnError::InvalidSessionId)
    }
}

pub fn validate_cwd(cwd: &Path) -> Result<(), SpawnError> {
    if cwd.is_dir() {
        Ok(())
    } else {
        Err(SpawnError::CwdMissing(cwd.to_path_buf()))
    }
}

/// Detects which terminal to use.
pub fn detect_terminal(
    which_check: impl Fn(&str) -> bool,
) -> Option<&'static (&'static str, &'static [&'static str])> {
    LINUX_PROBES.iter().find(|probe| which_check(probe.0))
}

pub fn build_command(
    session_id: &str,
    cwd: &Path,
    which_check: impl Fn(&str) -> bool,
) -> Result<TerminalSpawn, SpawnError> {
    validate_session_id(session_id)?;
    validate_cwd(cwd)?;
    let cwd_str = cwd.to_string_lossy().to_string();
    let cwd_shell = shell_quote(&cwd_str);
    let cmd = format!("claude --resume {}", shell_quote(session_id));

    // Honor $TERMINAL if set and on PATH.
    if let Ok(tname) = std::env::var("TERMINAL") {
        let trimmed = tname.trim();
        if !trimmed.is_empty() && which_check(trimmed) {
            let inner = format!("cd {cwd_shell} && {cmd}");
            return Ok(TerminalSpawn {
                program: trimmed.to_string(),
                args: vec!["-e".into(), "bash".into(), "-c".into(), inner],
            });
        }
    }

    let probe = detect_terminal(&which_check).ok_or(SpawnError::NoTerminalFound)?;
    let args = probe
        .1
        .iter()
        .map(|t| {
            t.replace("{cwd}", &cwd_str)
                .replace("{cmd}", &cmd)
                .replace("{cwd_shell}", &cwd_shell)
        })
        .collect();
    Ok(TerminalSpawn {
        program: probe.0.into(),
        args,
    })
}

fn shell_quote(s: &str) -> String {
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

/// Spawn detached (we do NOT wait - terminal runs independently).
pub fn spawn(spawn_cfg: &TerminalSpawn) -> Result<u32, SpawnError> {
    let child = Command::new(&spawn_cfg.program)
        .args(&spawn_cfg.args)
        .spawn()
        .map_err(SpawnError::Io)?;
    Ok(child.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn never(_: &str) -> bool {
        false
    }

    fn only(name: &'static str) -> impl Fn(&str) -> bool {
        move |s| s == name
    }

    #[test]
    fn rejects_bad_session_id() {
        assert!(validate_session_id("not-a-uuid").is_err());
        assert!(validate_session_id("80064ca2-7797-4e9a-9996-4ed313f23ba9").is_ok());
    }

    #[test]
    fn rejects_missing_cwd() {
        assert!(validate_cwd(&PathBuf::from("/no/such/dir/ever/exists")).is_err());
    }

    #[test]
    fn builds_gnome_terminal_command() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("TERMINAL");
        let tmp = tempfile::tempdir().unwrap();
        let r = build_command(
            "80064ca2-7797-4e9a-9996-4ed313f23ba9",
            tmp.path(),
            only("gnome-terminal"),
        )
        .unwrap();
        assert_eq!(r.program, "gnome-terminal");
        assert!(r.args.iter().any(|a| a.contains("claude --resume")));
        assert!(r
            .args
            .iter()
            .any(|a| a == &tmp.path().to_string_lossy().to_string()));
    }

    #[test]
    fn builds_xterm_fallback_when_only_xterm_present() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("TERMINAL");
        let tmp = tempfile::tempdir().unwrap();
        let r = build_command(
            "80064ca2-7797-4e9a-9996-4ed313f23ba9",
            tmp.path(),
            only("xterm"),
        )
        .unwrap();
        assert_eq!(r.program, "xterm");
        assert!(r.args.iter().any(|a| a.contains("cd '")));
    }

    #[test]
    fn errors_when_no_terminal_found() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("TERMINAL");
        let tmp = tempfile::tempdir().unwrap();
        let r = build_command("80064ca2-7797-4e9a-9996-4ed313f23ba9", tmp.path(), never);
        assert!(matches!(r, Err(SpawnError::NoTerminalFound)));
    }

    #[test]
    fn honors_terminal_env_var() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("TERMINAL", "alacritty");
        let tmp = tempfile::tempdir().unwrap();
        let r = build_command(
            "80064ca2-7797-4e9a-9996-4ed313f23ba9",
            tmp.path(),
            only("alacritty"),
        )
        .unwrap();
        std::env::remove_var("TERMINAL");
        assert_eq!(r.program, "alacritty");
        assert!(r.args.iter().any(|a| a.contains("claude --resume")));
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
}
