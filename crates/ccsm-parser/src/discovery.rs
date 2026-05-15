//! Project discovery: scan ~/.claude/projects/ for sessions.

use std::{
    cmp::Ordering,
    fs, io,
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use tracing::warn;

use crate::{
    error::{ParseError, Result},
    session::{parse_session_meta, SessionMeta},
};

/// A project as discovered on disk.
#[derive(Debug, Clone)]
pub struct Project {
    /// Absolute path of the project directory.
    pub path: PathBuf,
    /// Display name (folder basename, encoded form).
    pub encoded_name: String,
    /// Inferred cwd from the first session's cwd, if any.
    pub cwd: Option<PathBuf>,
    /// All sessions in the project, in descending updated_at order.
    pub sessions: Vec<SessionMeta>,
}

/// Default Claude Code projects root (`~/.claude/projects/`).
///
/// Returns `None` if `HOME` is unset.
pub fn default_root() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".claude").join("projects"))
}

/// Scans the given root directory for projects and their sessions.
///
/// Files in the root are ignored. Each direct child directory is treated as a
/// project directory, and only direct `.jsonl` children inside those project
/// directories are parsed as sessions.
pub fn discover_projects(root: &Path) -> Result<Vec<Project>> {
    if !root.exists() {
        return Ok(Vec::new());
    }

    if !root.is_dir() {
        return Err(ParseError::Io {
            path: root.to_path_buf(),
            source: io::Error::new(io::ErrorKind::NotFound, "projects root is not a directory"),
        });
    }

    let entries = fs::read_dir(root).map_err(|source| ParseError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let mut projects = Vec::new();

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warn!(path = %root.display(), %error, "skipping unreadable projects root entry");
                continue;
            }
        };
        let path = entry.path();

        if !path.is_dir() {
            continue;
        }

        let project_entries = match fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error) => {
                warn!(
                    path = %path.display(),
                    %error,
                    "skipping unreadable Claude Code project directory"
                );
                continue;
            }
        };
        let mut sessions = Vec::new();

        for project_entry in project_entries {
            let project_entry = match project_entry {
                Ok(entry) => entry,
                Err(error) => {
                    warn!(
                        path = %path.display(),
                        %error,
                        "skipping unreadable Claude Code project entry"
                    );
                    continue;
                }
            };
            let session_path = project_entry.path();

            if !session_path.is_file()
                || session_path.extension().and_then(|ext| ext.to_str()) != Some("jsonl")
            {
                continue;
            }

            match parse_session_meta(&session_path) {
                Ok(meta) => sessions.push(meta),
                Err(error) => warn!(
                    path = %session_path.display(),
                    %error,
                    "skipping Claude Code session with unreadable metadata"
                ),
            }
        }

        if sessions.is_empty() {
            continue;
        }

        sessions.sort_by(compare_sessions);
        let cwd = sessions.first().and_then(|session| session.cwd.clone());
        let encoded_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        let project_path = path.canonicalize().unwrap_or(path);

        projects.push(Project {
            path: project_path,
            encoded_name,
            cwd,
            sessions,
        });
    }

    projects.sort_by(compare_projects);

    Ok(projects)
}

fn compare_sessions(left: &SessionMeta, right: &SessionMeta) -> Ordering {
    right
        .updated_at
        .cmp(&left.updated_at)
        .then_with(|| right.started_at.cmp(&left.started_at))
        .then_with(|| session_file_name(left).cmp(&session_file_name(right)))
}

fn compare_projects(left: &Project, right: &Project) -> Ordering {
    project_most_recent(right)
        .cmp(&project_most_recent(left))
        .then_with(|| left.encoded_name.cmp(&right.encoded_name))
}

fn project_most_recent(project: &Project) -> Option<DateTime<Utc>> {
    project
        .sessions
        .iter()
        .filter_map(|session| session.updated_at.or(session.started_at))
        .max()
}

fn session_file_name(session: &SessionMeta) -> String {
    session
        .file_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{self, File},
        io::Write,
        path::Path,
    };

    use tempfile::TempDir;

    use super::*;

    fn project_dir(root: &Path, name: &str) -> PathBuf {
        let path = root.join(name);
        fs::create_dir(&path).expect("create project dir");
        path
    }

    fn write_session(
        project: &Path,
        name: &str,
        cwd: &str,
        timestamp: &str,
        title: &str,
    ) -> PathBuf {
        let path = project.join(name);
        let mut file = File::create(&path).expect("create session file");
        writeln!(
            file,
            r#"{{"type":"user","cwd":"{cwd}","timestamp":"{timestamp}","message":{{"role":"user","content":"{title}"}}}}"#
        )
        .expect("write session");
        path
    }

    #[test]
    fn empty_root_returns_empty_vec() {
        let temp = TempDir::new().expect("create temp dir");

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert!(projects.is_empty());
    }

    #[test]
    fn non_existent_root_returns_empty_vec() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("missing");

        let projects = discover_projects(&root).expect("discover projects");

        assert!(projects.is_empty());
    }

    #[test]
    fn root_with_no_project_subdirs_returns_empty_vec() {
        let temp = TempDir::new().expect("create temp dir");
        File::create(temp.path().join("session.jsonl")).expect("create root file");

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert!(projects.is_empty());
    }

    #[test]
    fn project_with_no_jsonl_returns_empty_vec() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        File::create(project.join("notes.txt")).expect("create non-session file");

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert!(projects.is_empty());
    }

    #[test]
    fn project_with_one_valid_session_returns_project_and_session() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-home-user-code-app");
        let session_path = write_session(
            &project,
            "session-a.jsonl",
            "/home/user/code/app",
            "2026-02-27T15:28:15.962Z",
            "first session",
        );

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].path, project);
        assert_eq!(projects[0].encoded_name, "-home-user-code-app");
        assert_eq!(projects[0].cwd, Some(PathBuf::from("/home/user/code/app")));
        assert_eq!(projects[0].sessions.len(), 1);
        assert_eq!(projects[0].sessions[0].file_path, session_path);
    }

    #[test]
    fn project_with_two_sessions_sorts_by_updated_at_desc() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        write_session(
            &project,
            "older.jsonl",
            "/tmp/project",
            "2026-02-27T15:28:15.962Z",
            "older",
        );
        write_session(
            &project,
            "newer.jsonl",
            "/tmp/project",
            "2026-02-27T15:30:15.962Z",
            "newer",
        );

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(session_file_name(&projects[0].sessions[0]), "newer.jsonl");
        assert_eq!(session_file_name(&projects[0].sessions[1]), "older.jsonl");
    }

    #[test]
    fn two_projects_sort_by_most_recent_session() {
        let temp = TempDir::new().expect("create temp dir");
        let older_project = project_dir(temp.path(), "-tmp-older");
        let newer_project = project_dir(temp.path(), "-tmp-newer");
        write_session(
            &older_project,
            "session.jsonl",
            "/tmp/older",
            "2026-02-27T15:28:15.962Z",
            "older",
        );
        write_session(
            &newer_project,
            "session.jsonl",
            "/tmp/newer",
            "2026-02-27T15:30:15.962Z",
            "newer",
        );

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects[0].encoded_name, "-tmp-newer");
        assert_eq!(projects[1].encoded_name, "-tmp-older");
    }

    #[test]
    fn non_jsonl_files_in_project_dir_are_ignored() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        write_session(
            &project,
            "session.jsonl",
            "/tmp/project",
            "2026-02-27T15:28:15.962Z",
            "session",
        );
        File::create(project.join("session.txt")).expect("create non-jsonl file");

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 1);
    }

    #[test]
    fn subdirectories_inside_project_dir_are_ignored() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        let memory = project.join("memory");
        fs::create_dir(&memory).expect("create memory dir");
        write_session(
            &project,
            "session.jsonl",
            "/tmp/project",
            "2026-02-27T15:28:15.962Z",
            "session",
        );
        write_session(
            &memory,
            "nested.jsonl",
            "/tmp/project",
            "2026-02-27T15:30:15.962Z",
            "nested",
        );

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 1);
        assert_eq!(session_file_name(&projects[0].sessions[0]), "session.jsonl");
    }

    #[test]
    fn corrupt_jsonl_line_does_not_fail_discovery() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        let path = project.join("session.jsonl");
        let mut file = File::create(&path).expect("create session file");
        writeln!(file, "not json").expect("write corrupt line");
        writeln!(
            file,
            r#"{{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:28:15.962Z","message":{{"role":"user","content":"valid"}}}}"#
        )
        .expect("write valid line");

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 1);
        assert_eq!(projects[0].sessions[0].file_path, path);
    }

    #[test]
    fn non_utf8_file_is_skipped_without_panicking() {
        let temp = TempDir::new().expect("create temp dir");
        let project = project_dir(temp.path(), "-tmp-project");
        fs::write(project.join("broken.jsonl"), [0xff, 0xfe, 0xfd]).expect("write non-utf8 file");
        write_session(
            &project,
            "valid.jsonl",
            "/tmp/project",
            "2026-02-27T15:28:15.962Z",
            "valid",
        );

        let projects = discover_projects(temp.path()).expect("discover projects");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 1);
        assert_eq!(session_file_name(&projects[0].sessions[0]), "valid.jsonl");
    }
}
