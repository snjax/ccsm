use std::path::{Path, PathBuf};
use std::process::Command;

/// Ordered list of basenames for fallback PATH probing (kept for systems
/// without gsettings or $TERMINAL).
const FALLBACK_ORDER: &[&str] = &[
    "x-terminal-emulator",
    "ghostty",
    "gnome-terminal",
    "konsole",
    "xfce4-terminal",
    "alacritty",
    "kitty",
    "foot",
    "wezterm",
    "xterm",
];

pub struct TerminalSpawn {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminalTemplate {
    pub program: String,
    /// Args, with `{cwd}`, `{cmd}`, `{cwd_shell}` placeholders.
    pub args: Vec<String>,
}

#[derive(Debug)]
pub enum SpawnError {
    #[allow(dead_code)]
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

/// Argv templates indexed by terminal binary basename.
/// Each template uses `{cwd}`, `{cmd}`, or `{cwd_shell}` placeholders.
fn known_terminal(basename: &str) -> Option<&'static [&'static str]> {
    match basename {
        "gnome-terminal" => Some(&["--working-directory", "{cwd}", "--", "bash", "-c", "{cmd}"]),
        "konsole" => Some(&["--workdir", "{cwd}", "-e", "bash", "-c", "{cmd}"]),
        "xfce4-terminal" => Some(&["--working-directory={cwd}", "-x", "bash", "-c", "{cmd}"]),
        "alacritty" => Some(&["--working-directory", "{cwd}", "-e", "bash", "-c", "{cmd}"]),
        "kitty" => Some(&["--directory", "{cwd}", "bash", "-c", "{cmd}"]),
        "foot" => Some(&["--working-directory={cwd}", "bash", "-c", "{cmd}"]),
        "wezterm" => Some(&["start", "--cwd", "{cwd}", "--", "bash", "-c", "{cmd}"]),
        "ghostty" => Some(&["--working-directory={cwd}", "-e", "bash", "-c", "{cmd}"]),
        "xterm" => Some(&["-e", "bash", "-c", "cd {cwd_shell} && {cmd}"]),
        _ => None,
    }
}

pub(crate) struct Detection<'a> {
    pub which_check: &'a dyn Fn(&str) -> bool,
    pub gsettings: &'a dyn Fn() -> Option<String>,
    pub env_lookup: &'a dyn Fn(&str) -> Option<String>,
}

#[allow(dead_code)]
pub fn detect_default_terminal_basename(which_check: &impl Fn(&str) -> bool) -> Option<String> {
    let env_lookup = |name: &str| std::env::var(name).ok();
    let detection = Detection {
        which_check,
        gsettings: &query_gsettings,
        env_lookup: &env_lookup,
    };
    detect_default_terminal_basename_with(&detection)
}

fn detect_default_terminal_basename_with(detection: &Detection<'_>) -> Option<String> {
    if let Some(tname) = (detection.env_lookup)("TERMINAL") {
        let basename = terminal_basename(&tname);
        if !basename.is_empty() && (detection.which_check)(&basename) {
            return Some(basename);
        }
    }

    if let Some(tname) = (detection.gsettings)() {
        let basename = terminal_basename(&tname);
        if !basename.is_empty() && (detection.which_check)(&basename) {
            return Some(basename);
        }
    }

    if (detection.which_check)("xdg-terminal-exec") {
        return Some("xdg-terminal-exec".to_string());
    }

    FALLBACK_ORDER
        .iter()
        .copied()
        .find(|basename| (detection.which_check)(basename))
        .map(str::to_string)
}

pub fn detect_template() -> Option<TerminalTemplate> {
    let env_lookup = |name: &str| std::env::var(name).ok();
    let detection = Detection {
        which_check: &which_on_path,
        gsettings: &query_gsettings,
        env_lookup: &env_lookup,
    };
    detect_template_with(&detection)
}

fn detect_template_with(detection: &Detection<'_>) -> Option<TerminalTemplate> {
    detect_default_terminal_basename_with(detection).map(template_for_basename)
}

#[allow(dead_code)]
pub fn build_command(
    session_id: &str,
    cwd: &Path,
    which_check: impl Fn(&str) -> bool,
) -> Result<TerminalSpawn, SpawnError> {
    let env_lookup = |name: &str| std::env::var(name).ok();
    let detection = Detection {
        which_check: &which_check,
        gsettings: &query_gsettings,
        env_lookup: &env_lookup,
    };
    let template = detect_template_with(&detection).ok_or(SpawnError::NoTerminalFound)?;
    materialize(&template, session_id, cwd)
}

#[cfg(test)]
pub(crate) fn build_command_with(
    session_id: &str,
    cwd: &Path,
    detection: Detection<'_>,
) -> Result<TerminalSpawn, SpawnError> {
    let template = detect_template_with(&detection).ok_or(SpawnError::NoTerminalFound)?;
    materialize(&template, session_id, cwd)
}

fn template_for_basename(basename: String) -> TerminalTemplate {
    if basename == "xdg-terminal-exec" {
        return TerminalTemplate {
            program: basename,
            args: vec![
                "--".into(),
                "bash".into(),
                "-c".into(),
                "cd {cwd_shell} && {cmd}".into(),
            ],
        };
    }

    let args = known_terminal(&basename)
        .unwrap_or(&["-e", "bash", "-c", "cd {cwd_shell} && {cmd}"])
        .iter()
        .map(|arg| (*arg).to_string())
        .collect();

    TerminalTemplate {
        program: basename,
        args,
    }
}

pub fn materialize(
    template: &TerminalTemplate,
    session_id: &str,
    cwd: &Path,
) -> Result<TerminalSpawn, SpawnError> {
    validate_session_id(session_id)?;
    validate_cwd(cwd)?;

    let cwd_str = cwd.to_string_lossy().to_string();
    let cwd_shell = shell_quote(&cwd_str);
    let cmd = format!("claude --resume {}", shell_quote(session_id));
    let args = apply_template(&template.args, &cwd_str, &cwd_shell, &cmd);

    Ok(TerminalSpawn {
        program: template.program.clone(),
        args,
    })
}

fn apply_template(template: &[String], cwd: &str, cwd_shell: &str, cmd: &str) -> Vec<String> {
    template
        .iter()
        .map(|t| {
            t.replace("{cwd}", cwd)
                .replace("{cmd}", cmd)
                .replace("{cwd_shell}", cwd_shell)
        })
        .collect()
}

fn which_on_path(bin: &str) -> bool {
    if let Ok(path) = std::env::var("PATH") {
        return path.split(':').any(|dir| {
            let candidate = std::path::Path::new(dir).join(bin);
            candidate.is_file()
        });
    }
    false
}

fn query_gsettings() -> Option<String> {
    let output = Command::new("gsettings")
        .args([
            "get",
            "org.gnome.desktop.default-applications.terminal",
            "exec",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let unquoted = raw.trim_matches('\'').trim_matches('"').trim();
    if unquoted.is_empty() {
        return None;
    }
    Some(terminal_basename(unquoted))
}

fn terminal_basename(value: &str) -> String {
    let trimmed = value.trim();
    Path::new(trimmed)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| trimmed.to_string())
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
    use std::cell::Cell;
    use std::path::PathBuf;
    use std::sync::Mutex;

    const SESSION_ID: &str = "80064ca2-7797-4e9a-9996-4ed313f23ba9";
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn never(_: &str) -> bool {
        false
    }

    fn only(name: &'static str) -> impl Fn(&str) -> bool {
        move |s| s == name
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn build_with(
        available: &[&str],
        terminal_env: Option<&str>,
        gsettings_value: Option<&str>,
        cwd: &Path,
    ) -> Result<TerminalSpawn, SpawnError> {
        let which = |name: &str| available.contains(&name);
        let env = |name: &str| {
            if name == "TERMINAL" {
                terminal_env.map(str::to_string)
            } else {
                None
            }
        };
        let gsettings = || gsettings_value.map(str::to_string);
        build_command_with(
            SESSION_ID,
            cwd,
            Detection {
                which_check: &which,
                gsettings: &gsettings,
                env_lookup: &env,
            },
        )
    }

    #[test]
    fn rejects_bad_session_id() {
        assert!(validate_session_id("not-a-uuid").is_err());
        assert!(validate_session_id(SESSION_ID).is_ok());
    }

    #[test]
    fn rejects_missing_cwd() {
        assert!(validate_cwd(&PathBuf::from("/no/such/dir/ever/exists")).is_err());
    }

    #[test]
    fn builds_gnome_terminal_command() {
        let tmp = tempfile::tempdir().unwrap();
        let r = build_with(&["gnome-terminal"], None, None, tmp.path()).unwrap();
        assert_eq!(r.program, "gnome-terminal");
        assert!(r.args.iter().any(|a| a.contains("claude --resume")));
        assert!(r
            .args
            .iter()
            .any(|a| a == &tmp.path().to_string_lossy().to_string()));
    }

    #[test]
    fn builds_xterm_fallback_when_only_xterm_present() {
        let tmp = tempfile::tempdir().unwrap();
        let r = build_with(&["xterm"], None, None, tmp.path()).unwrap();
        assert_eq!(r.program, "xterm");
        assert!(r.args.iter().any(|a| a.contains("cd '")));
    }

    #[test]
    fn errors_when_no_terminal_found() {
        let tmp = tempfile::tempdir().unwrap();
        let r = build_command_with(
            SESSION_ID,
            tmp.path(),
            Detection {
                which_check: &never,
                gsettings: &|| None,
                env_lookup: &|_| None,
            },
        );
        assert!(matches!(r, Err(SpawnError::NoTerminalFound)));
    }

    #[test]
    fn honors_terminal_env_var() {
        let tmp = tempfile::tempdir().unwrap();
        let r = build_with(&["alacritty"], Some("alacritty"), None, tmp.path()).unwrap();
        assert_eq!(r.program, "alacritty");
        assert!(r.args.iter().any(|a| a.contains("claude --resume")));
    }

    #[test]
    fn detects_terminals_in_requested_order() {
        struct Case<'a> {
            name: &'a str,
            available: &'a [&'a str],
            terminal_env: Option<&'a str>,
            gsettings_value: Option<&'a str>,
            program: &'a str,
            arg_checks: &'a [&'a str],
        }

        let cases = [
            Case {
                name: "terminal env is honored",
                available: &["alacritty", "ghostty"],
                terminal_env: Some("alacritty"),
                gsettings_value: Some("ghostty"),
                program: "alacritty",
                arg_checks: &["--working-directory"],
            },
            Case {
                name: "gsettings ghostty basename is honored",
                available: &["ghostty", "gnome-terminal"],
                terminal_env: None,
                gsettings_value: Some("ghostty"),
                program: "ghostty",
                arg_checks: &["--working-directory=", "-e"],
            },
            Case {
                name: "gsettings full path is reduced to basename",
                available: &["ghostty"],
                terminal_env: None,
                gsettings_value: Some("/usr/bin/ghostty"),
                program: "ghostty",
                arg_checks: &["--working-directory=", "-e"],
            },
            Case {
                name: "unknown gsettings binary uses xterm style",
                available: &["foobar", "xdg-terminal-exec"],
                terminal_env: None,
                gsettings_value: Some("foobar"),
                program: "foobar",
                arg_checks: &["-e", "cd '"],
            },
            Case {
                name: "xdg-terminal-exec is used before hardcoded fallback",
                available: &["xdg-terminal-exec", "ghostty"],
                terminal_env: None,
                gsettings_value: None,
                program: "xdg-terminal-exec",
                arg_checks: &["--", "cd '"],
            },
            Case {
                name: "fallback order probes first available terminal",
                available: &["kitty", "gnome-terminal"],
                terminal_env: None,
                gsettings_value: None,
                program: "gnome-terminal",
                arg_checks: &["--working-directory"],
            },
        ];

        for case in cases {
            let tmp = tempfile::tempdir().unwrap();
            let spawn = build_with(
                case.available,
                case.terminal_env,
                case.gsettings_value,
                tmp.path(),
            )
            .unwrap_or_else(|err| panic!("{} failed: {err:?}", case.name));
            assert_eq!(spawn.program, case.program, "{}", case.name);
            for expected in case.arg_checks {
                assert!(
                    spawn.args.iter().any(|arg| arg.contains(expected)),
                    "{} did not contain {expected:?} in {:?}",
                    case.name,
                    spawn.args
                );
            }
        }
    }

    #[test]
    fn public_build_command_still_uses_terminal_env_var() {
        let _guard = ENV_LOCK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("TERMINAL", "alacritty");
        let r = build_command(SESSION_ID, tmp.path(), only("alacritty")).unwrap();
        std::env::remove_var("TERMINAL");
        assert_eq!(r.program, "alacritty");
        assert!(r.args.iter().any(|a| a.contains("claude --resume")));
    }

    #[test]
    fn cached_template_avoids_redetect() {
        let tmp = tempfile::tempdir().unwrap();
        let which_calls = Cell::new(0);
        let gsettings_calls = Cell::new(0);
        let which = |name: &str| {
            which_calls.set(which_calls.get() + 1);
            name == "alacritty"
        };
        let gsettings = || {
            gsettings_calls.set(gsettings_calls.get() + 1);
            Some("alacritty".to_string())
        };
        let template = detect_template_with(&Detection {
            which_check: &which,
            gsettings: &gsettings,
            env_lookup: &no_env,
        })
        .unwrap();
        assert_eq!(template.program, "alacritty");
        let which_count_after_detect = which_calls.get();
        let gsettings_count_after_detect = gsettings_calls.get();

        let first = materialize(&template, SESSION_ID, tmp.path()).unwrap();
        let second = materialize(&template, SESSION_ID, tmp.path()).unwrap();

        assert_eq!(first.program, second.program);
        assert_eq!(first.args, second.args);
        assert_eq!(which_calls.get(), which_count_after_detect);
        assert_eq!(gsettings_calls.get(), gsettings_count_after_detect);
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
}
