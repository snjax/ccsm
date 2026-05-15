use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, UNIX_EPOCH},
};

use ccsm_parser::{
    discover_projects, parse_session, parse_session_meta, render_html, render_markdown, MatchKind,
    Project, SearchIndex, SessionMatch, SessionMeta,
};
use serde::Serialize;
use tauri::State;

use crate::terminal::TerminalTemplate;

const PROJECT_REFRESH_TTL: Duration = Duration::from_secs(5);

/// Serializable project metadata returned to the frontend.
#[derive(Serialize, Clone)]
pub struct ProjectDto {
    /// Absolute path to the Claude Code project directory.
    pub path: String,
    /// Encoded project directory name.
    pub encoded_name: String,
    /// Inferred project working directory.
    pub cwd: Option<String>,
    /// Sessions discovered for this project.
    pub sessions: Vec<SessionMetaDto>,
}

/// Serializable session metadata returned to the frontend.
#[derive(Serialize, Clone)]
pub struct SessionMetaDto {
    /// Session UUID, when present.
    pub id: Option<String>,
    /// Absolute path to the JSONL session file.
    pub file_path: String,
    /// Human-readable session title.
    pub title: String,
    /// Working directory recorded in the session.
    pub cwd: Option<String>,
    /// First timestamp recorded in the session.
    pub started_at: Option<String>,
    /// Last timestamp recorded in the session.
    pub updated_at: Option<String>,
    /// Count of real session messages.
    pub message_count: usize,
}

/// Serializable search match returned to the frontend.
#[derive(Serialize, Clone)]
pub struct SessionMatchDto {
    /// Matched session metadata.
    pub session: SessionMetaDto,
    /// Absolute path to the matched session's project.
    pub project_path: String,
    /// Encoded name of the matched session's project.
    pub project_encoded_name: String,
    /// Field that matched the query.
    pub matched_field: &'static str,
    /// Optional content snippet for content matches.
    pub snippet: Option<String>,
}

/// Shared parser state owned by the Tauri runtime.
pub struct AppState {
    /// Claude Code projects root.
    pub root: PathBuf,
    pub terminal_template: Option<TerminalTemplate>,
    inner: Mutex<Inner>,
    markdown_cache: Mutex<HashMap<PathBuf, CachedRender>>,
}

struct Inner {
    projects: Vec<Project>,
    index: SearchIndex,
    discovered_at: Instant,
}

struct CachedRender {
    mtime_secs: i64,
    html: Arc<String>,
}

impl AppState {
    /// Builds parser state by discovering projects under the configured root.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        let projects = discover_projects(&root).unwrap_or_default();
        let index = SearchIndex::build(&projects);
        let terminal_template = crate::terminal::detect_template();
        if let Some(template) = &terminal_template {
            eprintln!("ccsm: terminal = {} {:?}", template.program, template.args);
        }
        Self {
            root,
            terminal_template,
            inner: Mutex::new(Inner {
                projects,
                index,
                discovered_at: Instant::now(),
            }),
            markdown_cache: Mutex::new(HashMap::new()),
        }
    }

    fn refresh(&self) -> Result<(), String> {
        let projects = discover_projects(&self.root).map_err(|e| format!("{e}"))?;
        let index = SearchIndex::build(&projects);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "state poisoned".to_string())?;
        guard.projects = projects;
        guard.index = index;
        guard.discovered_at = Instant::now();
        Ok(())
    }

    fn refresh_if_stale(&self) -> Result<(), String> {
        let stale = self
            .inner
            .lock()
            .map(|guard| guard.discovered_at.elapsed() >= PROJECT_REFRESH_TTL)
            .map_err(|_| "state poisoned".to_string())?;

        if stale {
            self.refresh()?;
        }

        Ok(())
    }

    fn snapshot_projects(&self) -> Vec<Project> {
        self.inner
            .lock()
            .map(|guard| guard.projects.clone())
            .unwrap_or_default()
    }

    fn search_via_index(&self, q: &str) -> Vec<SessionMatch> {
        self.inner
            .lock()
            .map(|guard| guard.index.search(q))
            .unwrap_or_default()
    }

    fn cached_session_html<F>(
        &self,
        path: &Path,
        mtime_secs: i64,
        render: F,
    ) -> Result<Arc<String>, String>
    where
        F: FnOnce(&Path) -> Result<String, String>,
    {
        if let Some(html) = self
            .markdown_cache
            .lock()
            .map_err(|_| "state poisoned".to_string())?
            .get(path)
            .filter(|cached| cached.mtime_secs == mtime_secs)
            .map(|cached| Arc::clone(&cached.html))
        {
            return Ok(html);
        }

        let html = Arc::new(render(path)?);
        self.markdown_cache
            .lock()
            .map_err(|_| "state poisoned".to_string())?
            .insert(
                path.to_path_buf(),
                CachedRender {
                    mtime_secs,
                    html: Arc::clone(&html),
                },
            );

        Ok(html)
    }
}

/// Lists discovered Claude Code projects and their session metadata.
#[tauri::command]
pub fn list_projects(
    refresh: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Vec<ProjectDto>, String> {
    if refresh.unwrap_or(false) {
        state.refresh()?;
    } else {
        state.refresh_if_stale()?;
    }

    Ok(state
        .snapshot_projects()
        .into_iter()
        .map(to_project_dto)
        .collect())
}

/// Returns parsed metadata for a single session file.
#[tauri::command]
pub fn get_session(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<SessionMetaDto, String> {
    session_meta(file_path, &state)
}

/// Returns parsed metadata for a single session file.
#[tauri::command]
pub fn get_session_meta(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<SessionMetaDto, String> {
    session_meta(file_path, &state)
}

/// Returns a rendered Markdown transcript for a single session file.
#[tauri::command]
pub fn get_session_markdown(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let path = validate_session_path(&file_path, &state.root)?;
    let session = parse_session(&path).map_err(|e| format!("{e}"))?;
    Ok(render_markdown(&session))
}

/// Returns a rendered HTML transcript for a single session file.
#[tauri::command]
pub fn get_session_html(file_path: String, state: State<'_, AppState>) -> Result<String, String> {
    let path = validate_session_path(&file_path, &state.root)?;
    let mtime_secs = file_mtime_secs(&path)?;
    let html = state.cached_session_html(&path, mtime_secs, |path| {
        let session = parse_session(path).map_err(|e| format!("{e}"))?;
        Ok(render_html(&session))
    })?;

    Ok((*html).clone())
}

/// Searches discovered projects and session content.
#[tauri::command]
pub fn search(query: String, state: State<'_, AppState>) -> Result<Vec<SessionMatchDto>, String> {
    Ok(state
        .search_via_index(&query)
        .into_iter()
        .map(to_match_dto)
        .collect())
}

fn session_meta(file_path: String, state: &AppState) -> Result<SessionMetaDto, String> {
    let path = validate_session_path(&file_path, &state.root)?;
    parse_session_meta(&path)
        .map(to_meta_dto)
        .map_err(|e| format!("{e}"))
}

fn validate_session_path(input: &str, root: &Path) -> Result<PathBuf, String> {
    let candidate = PathBuf::from(input);
    let canonical = candidate
        .canonicalize()
        .map_err(|e| format!("cannot canonicalize: {e}"))?;
    let root_canonical = root
        .canonicalize()
        .map_err(|e| format!("root canonicalize failed: {e}"))?;

    if !canonical.starts_with(&root_canonical) {
        return Err("path is outside Claude Code projects root".to_string());
    }

    if canonical.extension().and_then(|e| e.to_str()) != Some("jsonl") {
        return Err("path is not a .jsonl session file".to_string());
    }

    Ok(canonical)
}

fn file_mtime_secs(path: &Path) -> Result<i64, String> {
    let modified = fs::metadata(path)
        .map_err(|e| format!("cannot stat session file: {e}"))?
        .modified()
        .map_err(|e| format!("cannot read session file mtime: {e}"))?;
    let duration = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "session file mtime is before UNIX epoch".to_string())?;

    i64::try_from(duration.as_secs()).map_err(|_| "session file mtime is too large".to_string())
}

fn to_project_dto(project: Project) -> ProjectDto {
    ProjectDto {
        path: project.path.to_string_lossy().into_owned(),
        encoded_name: project.encoded_name,
        cwd: project.cwd.map(|path| path.to_string_lossy().into_owned()),
        sessions: project.sessions.into_iter().map(to_meta_dto).collect(),
    }
}

fn to_meta_dto(meta: SessionMeta) -> SessionMetaDto {
    SessionMetaDto {
        id: meta.id.map(|id| id.to_string()),
        file_path: meta.file_path.to_string_lossy().into_owned(),
        title: meta.title,
        cwd: meta.cwd.map(|path| path.to_string_lossy().into_owned()),
        started_at: meta.started_at.map(|timestamp| timestamp.to_rfc3339()),
        updated_at: meta.updated_at.map(|timestamp| timestamp.to_rfc3339()),
        message_count: meta.message_count,
    }
}

fn to_match_dto(session_match: SessionMatch) -> SessionMatchDto {
    SessionMatchDto {
        session: to_meta_dto(session_match.session),
        project_path: session_match.project_path.to_string_lossy().into_owned(),
        project_encoded_name: session_match.project_encoded_name,
        matched_field: match session_match.matched_field {
            MatchKind::ProjectName => "project_name",
            MatchKind::Path => "path",
            MatchKind::Content => "content",
        },
        snippet: session_match.snippet,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{self, File},
        io::Write,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use ccsm_parser::{parse_session_meta, MatchKind, Project, SessionMatch};
    use serde_json::Value;
    use tempfile::TempDir;

    use super::*;

    fn write_session(path: &Path, lines: &[&str]) {
        let mut file = File::create(path).expect("create session file");
        for line in lines {
            writeln!(file, "{line}").expect("write session line");
        }
    }

    #[test]
    fn validate_session_path_rejects_paths_outside_root() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        let outside = temp.path().join("outside.jsonl");
        write_session(&outside, &[]);
        let traversal = project.join("..").join("..").join("outside.jsonl");

        let error = validate_session_path(&traversal.to_string_lossy(), &root)
            .expect_err("outside path should be rejected");

        assert_eq!(error, "path is outside Claude Code projects root");
    }

    #[test]
    fn validate_session_path_rejects_non_jsonl_extensions() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        fs::create_dir_all(&root).expect("create root dir");
        let session = root.join("session.txt");
        write_session(&session, &[]);

        let error = validate_session_path(&session.to_string_lossy(), &root)
            .expect_err("non-jsonl path should be rejected");

        assert_eq!(error, "path is not a .jsonl session file");
    }

    #[test]
    fn validate_session_path_accepts_real_session_under_root() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        let session = project.join("session.jsonl");
        write_session(&session, &[]);

        let validated =
            validate_session_path(&session.to_string_lossy(), &root).expect("validate session");

        assert_eq!(
            validated,
            session.canonicalize().expect("canonicalize session")
        );
    }

    #[test]
    fn dto_converters_round_trip_populated_session_fields() {
        let temp = TempDir::new().expect("create temp dir");
        let session_path = temp.path().join("session.jsonl");
        write_session(
            &session_path,
            &[
                r#"{"type":"user","sessionId":"bde8d132-4e62-4a86-9b64-617e38383a6b","cwd":"/tmp/work","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"Session title"}}"#,
                r#"{"type":"assistant","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"assistant","content":[{"type":"text","text":"answer"}]}}"#,
            ],
        );
        let meta = parse_session_meta(&session_path).expect("parse session meta");
        let project = Project {
            path: temp.path().to_path_buf(),
            encoded_name: "-tmp-work".to_string(),
            cwd: Some(PathBuf::from("/tmp/work")),
            sessions: vec![meta.clone()],
        };
        let session_match = SessionMatch {
            session: meta.clone(),
            project_path: temp.path().to_path_buf(),
            project_encoded_name: "-tmp-work".to_string(),
            matched_field: MatchKind::Content,
            snippet: Some("answer".to_string()),
        };

        let meta_dto = to_meta_dto(meta);
        let project_dto = to_project_dto(project);
        let match_dto = to_match_dto(session_match);

        assert_eq!(
            meta_dto.id.as_deref(),
            Some("bde8d132-4e62-4a86-9b64-617e38383a6b")
        );
        assert_eq!(
            meta_dto.file_path,
            session_path.to_string_lossy().into_owned()
        );
        assert_eq!(meta_dto.title, "Session title");
        assert_eq!(meta_dto.cwd.as_deref(), Some("/tmp/work"));
        assert_eq!(
            meta_dto.started_at.as_deref(),
            Some("2026-02-27T15:28:15.962+00:00")
        );
        assert_eq!(
            meta_dto.updated_at.as_deref(),
            Some("2026-02-27T15:29:15.962+00:00")
        );
        assert_eq!(meta_dto.message_count, 2);

        assert_eq!(project_dto.path, temp.path().to_string_lossy().into_owned());
        assert_eq!(project_dto.encoded_name, "-tmp-work");
        assert_eq!(project_dto.cwd.as_deref(), Some("/tmp/work"));
        assert_eq!(project_dto.sessions.len(), 1);

        assert_eq!(match_dto.project_encoded_name, "-tmp-work");
        assert_eq!(match_dto.matched_field, "content");
        assert_eq!(match_dto.snippet.as_deref(), Some("answer"));
    }

    #[test]
    fn dto_converters_serialize_missing_fields_as_null() {
        let temp = TempDir::new().expect("create temp dir");
        let session_path = temp.path().join("session.jsonl");
        write_session(
            &session_path,
            &[r#"{"type":"user","message":{"role":"user","content":"No optional fields"}}"#],
        );
        let meta = parse_session_meta(&session_path).expect("parse session meta");

        let value = serde_json::to_value(to_meta_dto(meta)).expect("serialize dto");

        assert_eq!(value["id"], Value::Null);
        assert_eq!(value["cwd"], Value::Null);
        assert_eq!(value["started_at"], Value::Null);
        assert_eq!(value["updated_at"], Value::Null);
    }

    #[test]
    fn cached_session_html_reuses_same_mtime_render() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        fs::create_dir_all(&root).expect("create root dir");
        let session = root.join("session.jsonl");
        write_session(&session, &[]);
        let state = AppState::new(root);
        let render_count = AtomicUsize::new(0);

        let first = state
            .cached_session_html(&session, 123, |_| {
                render_count.fetch_add(1, Ordering::SeqCst);
                Ok("<h1>Session</h1>".to_string())
            })
            .expect("first render");
        let second = state
            .cached_session_html(&session, 123, |_| {
                render_count.fetch_add(1, Ordering::SeqCst);
                Ok("<h1>Changed</h1>".to_string())
            })
            .expect("cached render");

        assert_eq!(&**first, "<h1>Session</h1>");
        assert_eq!(&**second, "<h1>Session</h1>");
        assert_eq!(render_count.load(Ordering::SeqCst), 1);
    }
}
