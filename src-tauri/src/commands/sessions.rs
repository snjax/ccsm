use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, UNIX_EPOCH},
};

use ccsm_parser::{
    discover_projects, parse_session, parse_session_meta, render_html_parts, render_markdown,
    MatchKind, Project, RenderedHtml, SearchIndex, SessionMatch, SessionMeta,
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

/// Serializable HTML render returned to the frontend.
#[derive(Serialize, Clone)]
pub struct SessionRender {
    /// HTML to insert. For a full render this is head + all sections;
    /// for a tail render this is only the new sections.
    pub html: String,
    /// Total number of message sections in the session right now.
    pub section_count: usize,
    /// True when `html` is a full document (head + sections), false when it is only a tail.
    pub full: bool,
}

/// Shared parser state owned by the Tauri runtime.
pub struct AppState {
    /// Claude Code projects root.
    pub root: PathBuf,
    pub terminal_template: Option<TerminalTemplate>,
    pub claude_bin: String,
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
    html: Arc<RenderedHtml>,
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
        let claude_bin = crate::terminal::detect_claude_bin();
        eprintln!("ccsm: claude = {}", claude_bin);
        Self {
            root,
            terminal_template,
            claude_bin,
            inner: Mutex::new(Inner {
                projects,
                index,
                discovered_at: Instant::now(),
            }),
            markdown_cache: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn refresh(&self) -> Result<(), String> {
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

    pub(crate) fn snapshot_project_dtos(&self) -> Vec<ProjectDto> {
        self.snapshot_projects()
            .into_iter()
            .map(to_project_dto)
            .collect()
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
    ) -> Result<Arc<RenderedHtml>, String>
    where
        F: FnOnce(&Path) -> Result<RenderedHtml, String>,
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

    /// Surgically re-parses one session file and patches the cached project list.
    /// Returns true if the cached state actually changed.
    pub fn apply_file_change(&self, path: &Path) -> bool {
        let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let project_dir = canonical_path
            .parent()
            .map(Path::to_path_buf)
            .or_else(|| path.parent().map(Path::to_path_buf));

        self.invalidate_render_cache(path);
        self.invalidate_render_cache(&canonical_path);

        let mut guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => {
                eprintln!("ccsm: state poisoned while applying file change");
                return false;
            }
        };

        let changed = if !path.exists() && !canonical_path.exists() {
            remove_session_from_projects(&mut guard.projects, path, &canonical_path)
        } else {
            let meta = match parse_session_meta(&canonical_path) {
                Ok(meta) => meta,
                Err(error) => {
                    eprintln!(
                        "ccsm: failed to parse changed session {}: {error}",
                        canonical_path.display()
                    );
                    return false;
                }
            };
            let Some(project_dir) = project_dir else {
                return false;
            };
            upsert_session_into_projects(&mut guard.projects, project_dir, meta)
        };

        if changed {
            dedup_projects(&mut guard.projects);
            guard.projects.sort_by(compare_projects);
            guard.index = SearchIndex::build(&guard.projects);
            guard.discovered_at = Instant::now();
        }

        changed
    }

    fn invalidate_render_cache(&self, path: &Path) {
        if let Ok(mut cache) = self.markdown_cache.lock() {
            cache.remove(path);
        }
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

    Ok(state.snapshot_project_dtos())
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
    let parts = cached_session_render_parts(&state, &path)?;

    Ok(full_html(&parts))
}

/// Full HTML render of a session, plus the current section count.
#[tauri::command]
pub fn get_session_render(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<SessionRender, String> {
    let path = validate_session_path(&file_path, &state.root)?;
    session_render(&path, &state)
}

/// Only the sections at index >= from_section. If from_section is past the
/// current count, or 0, returns a full render (full = true) so the caller can replace.
#[tauri::command]
pub fn get_session_render_tail(
    file_path: String,
    from_section: usize,
    state: State<'_, AppState>,
) -> Result<SessionRender, String> {
    let path = validate_session_path(&file_path, &state.root)?;
    session_render_tail(&path, from_section, &state)
}

fn session_render(path: &Path, state: &AppState) -> Result<SessionRender, String> {
    let parts = cached_session_render_parts(state, path)?;

    Ok(SessionRender {
        html: full_html(&parts),
        section_count: parts.sections.len(),
        full: true,
    })
}

fn session_render_tail(
    path: &Path,
    from_section: usize,
    state: &AppState,
) -> Result<SessionRender, String> {
    let parts = cached_session_render_parts(state, path)?;

    if from_section == 0 || from_section >= parts.sections.len() {
        return Ok(SessionRender {
            html: full_html(&parts),
            section_count: parts.sections.len(),
            full: true,
        });
    }

    Ok(SessionRender {
        html: parts.sections[from_section..].concat(),
        section_count: parts.sections.len(),
        full: false,
    })
}

fn cached_session_render_parts(state: &AppState, path: &Path) -> Result<Arc<RenderedHtml>, String> {
    let mtime_secs = file_mtime_secs(path)?;
    state.cached_session_html(path, mtime_secs, |path| {
        let session = parse_session(path).map_err(|e| format!("{e}"))?;
        Ok(render_html_parts(&session))
    })
}

fn full_html(parts: &RenderedHtml) -> String {
    format!("{}{}", parts.head, parts.sections.concat())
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

fn upsert_session_into_projects(
    projects: &mut Vec<Project>,
    project_dir: PathBuf,
    meta: SessionMeta,
) -> bool {
    let project_path = project_dir
        .canonicalize()
        .unwrap_or_else(|_| project_dir.clone());

    if let Some(project) = projects
        .iter_mut()
        .find(|project| paths_match(&project.path, &project_path))
    {
        if let Some(existing) = project
            .sessions
            .iter_mut()
            .find(|session| paths_match(&session.file_path, &meta.file_path))
        {
            if session_meta_same(existing, &meta) {
                return false;
            }
            *existing = meta;
        } else {
            project.sessions.push(meta);
        }

        project.sessions.sort_by(compare_sessions);
        project.cwd = project
            .sessions
            .first()
            .and_then(|session| session.cwd.clone());
        return true;
    }

    let encoded_name = project_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cwd = meta.cwd.clone();
    projects.insert(
        0,
        Project {
            path: project_path,
            encoded_name,
            cwd,
            sessions: vec![meta],
        },
    );

    true
}

fn dedup_projects(projects: &mut Vec<Project>) -> bool {
    let original_project_count = projects.len();
    let original_session_count: usize = projects.iter().map(|project| project.sessions.len()).sum();
    let mut merged: Vec<Project> = Vec::with_capacity(projects.len());
    let mut seen = HashMap::<PathBuf, usize>::new();

    for mut project in std::mem::take(projects) {
        dedup_project_sessions(&mut project);
        let key = canonical_or_lexical(&project.path);

        if let Some(&index) = seen.get(&key) {
            merged[index].sessions.extend(project.sessions);
            dedup_project_sessions(&mut merged[index]);
        } else {
            project.sessions.sort_by(compare_sessions);
            project.cwd = project
                .sessions
                .first()
                .and_then(|session| session.cwd.clone());
            seen.insert(key, merged.len());
            merged.push(project);
        }
    }

    let deduped_session_count: usize = merged.iter().map(|project| project.sessions.len()).sum();
    *projects = merged;

    projects.len() != original_project_count || deduped_session_count != original_session_count
}

fn dedup_project_sessions(project: &mut Project) -> bool {
    let original_len = project.sessions.len();
    let mut seen = HashSet::<PathBuf>::new();
    project
        .sessions
        .retain(|session| seen.insert(canonical_or_lexical(&session.file_path)));
    project.sessions.sort_by(compare_sessions);
    project.cwd = project
        .sessions
        .first()
        .and_then(|session| session.cwd.clone());

    project.sessions.len() != original_len
}

fn remove_session_from_projects(
    projects: &mut Vec<Project>,
    path: &Path,
    canonical_path: &Path,
) -> bool {
    let mut changed = false;
    projects.retain_mut(|project| {
        let original_len = project.sessions.len();
        project.sessions.retain(|session| {
            !paths_match(&session.file_path, path)
                && !paths_match(&session.file_path, canonical_path)
        });
        if project.sessions.len() != original_len {
            changed = true;
            project.cwd = project
                .sessions
                .first()
                .and_then(|session| session.cwd.clone());
        }
        !project.sessions.is_empty()
    });
    changed
}

fn paths_match(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }

    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => lexical_normalize(left) == lexical_normalize(right),
    }
}

fn canonical_or_lexical(path: &Path) -> PathBuf {
    path.canonicalize()
        .unwrap_or_else(|_| lexical_normalize(path))
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    normalized.push(component.as_os_str());
                }
            }
            Component::Normal(part) => normalized.push(part),
            Component::RootDir | Component::Prefix(_) => normalized.push(component.as_os_str()),
        }
    }

    normalized
}

fn session_meta_same(left: &SessionMeta, right: &SessionMeta) -> bool {
    left.id == right.id
        && paths_match(&left.file_path, &right.file_path)
        && left.title == right.title
        && left.cwd == right.cwd
        && left.started_at == right.started_at
        && left.updated_at == right.updated_at
        && left.message_count == right.message_count
}

fn compare_sessions(left: &SessionMeta, right: &SessionMeta) -> Ordering {
    right
        .updated_at
        .cmp(&left.updated_at)
        .then_with(|| right.started_at.cmp(&left.started_at))
        .then_with(|| session_file_name(left).cmp(&session_file_name(right)))
}

fn compare_projects(left: &Project, right: &Project) -> Ordering {
    let left_recent = left
        .sessions
        .iter()
        .filter_map(|session| session.updated_at.or(session.started_at))
        .max();
    let right_recent = right
        .sessions
        .iter()
        .filter_map(|session| session.updated_at.or(session.started_at))
        .max();

    right_recent
        .cmp(&left_recent)
        .then_with(|| left.encoded_name.cmp(&right.encoded_name))
}

fn session_file_name(session: &SessionMeta) -> String {
    session
        .file_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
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
        sync::atomic::{AtomicUsize, Ordering as AtomicOrdering},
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

    fn write_titled_session(path: &Path, cwd: &str, title: &str, timestamp: &str) {
        write_session(
            path,
            &[&format!(
                r#"{{"type":"user","cwd":"{cwd}","timestamp":"{timestamp}","message":{{"role":"user","content":"{title}"}}}}"#
            )],
        );
    }

    fn project_names(projects: &[Project]) -> Vec<String> {
        projects
            .iter()
            .map(|project| project.encoded_name.clone())
            .collect()
    }

    fn assert_projects_sorted_by_recency(projects: &[Project]) {
        assert!(
            projects
                .windows(2)
                .all(|pair| compare_projects(&pair[0], &pair[1]) != Ordering::Greater),
            "projects should be sorted by recency: {:?}",
            project_names(projects)
        );
    }

    fn assert_no_duplicate_project_paths(projects: &[Project]) {
        let mut seen = HashSet::new();
        for project in projects {
            assert!(
                seen.insert(canonical_or_lexical(&project.path)),
                "duplicate project path: {}",
                project.path.display()
            );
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
                render_count.fetch_add(1, AtomicOrdering::SeqCst);
                Ok(RenderedHtml {
                    head: "<h1>Session</h1>".to_string(),
                    sections: Vec::new(),
                })
            })
            .expect("first render");
        let second = state
            .cached_session_html(&session, 123, |_| {
                render_count.fetch_add(1, AtomicOrdering::SeqCst);
                Ok(RenderedHtml {
                    head: "<h1>Changed</h1>".to_string(),
                    sections: Vec::new(),
                })
            })
            .expect("cached render");

        assert_eq!(first.head, "<h1>Session</h1>");
        assert_eq!(second.head, "<h1>Session</h1>");
        assert_eq!(render_count.load(AtomicOrdering::SeqCst), 1);
    }

    #[test]
    fn apply_file_change_adds_session_to_existing_project() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        write_session(
            &project.join("one.jsonl"),
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"one"}}"#,
            ],
        );
        let state = AppState::new(root);
        let new_session = project.join("two.jsonl");
        write_session(
            &new_session,
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"user","content":"two"}}"#,
            ],
        );

        assert!(state.apply_file_change(&new_session));
        let projects = state.snapshot_projects();

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 2);
    }

    #[test]
    fn apply_file_change_resorts_projects_by_recency() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let oldest = root.join("oldest");
        let middle = root.join("middle");
        let newest = root.join("newest");
        fs::create_dir_all(&oldest).expect("create oldest project dir");
        fs::create_dir_all(&middle).expect("create middle project dir");
        fs::create_dir_all(&newest).expect("create newest project dir");
        write_titled_session(
            &oldest.join("one.jsonl"),
            "/tmp/oldest",
            "oldest",
            "2026-02-27T15:28:15.962Z",
        );
        write_titled_session(
            &middle.join("one.jsonl"),
            "/tmp/middle",
            "middle",
            "2026-02-27T15:29:15.962Z",
        );
        write_titled_session(
            &newest.join("one.jsonl"),
            "/tmp/newest",
            "newest",
            "2026-02-27T15:30:15.962Z",
        );
        let state = AppState::new(root);
        assert_eq!(
            project_names(&state.snapshot_projects()),
            ["newest", "middle", "oldest"]
        );

        let new_session = oldest.join("two.jsonl");
        write_titled_session(
            &new_session,
            "/tmp/oldest",
            "oldest updated",
            "2026-02-27T15:31:15.962Z",
        );

        assert!(state.apply_file_change(&new_session));
        let projects = state.snapshot_projects();

        assert_eq!(project_names(&projects), ["oldest", "newest", "middle"]);
        assert_projects_sorted_by_recency(&projects);
    }

    #[test]
    fn apply_file_change_never_duplicates_project() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        let first = project.join("one.jsonl");
        write_titled_session(&first, "/tmp/project", "one", "2026-02-27T15:28:15.962Z");
        let state = AppState::new(root);

        assert!(!state.apply_file_change(&first));
        assert!(!state.apply_file_change(&first));

        let second = project.join("two.jsonl");
        write_titled_session(&second, "/tmp/project", "two", "2026-02-27T15:29:15.962Z");
        assert!(state.apply_file_change(&second));

        write_titled_session(
            &first,
            "/tmp/project",
            "one updated",
            "2026-02-27T15:30:15.962Z",
        );
        assert!(state.apply_file_change(&first));

        let projects = state.snapshot_projects();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 2);
        assert_no_duplicate_project_paths(&projects);
    }

    #[test]
    fn dedup_projects_merges_collisions() {
        let temp = TempDir::new().expect("create temp dir");
        let project_dir = temp.path().join("project");
        fs::create_dir_all(&project_dir).expect("create project dir");
        let first = project_dir.join("one.jsonl");
        let second = project_dir.join("two.jsonl");
        write_titled_session(&first, "/tmp/project", "one", "2026-02-27T15:28:15.962Z");
        write_titled_session(&second, "/tmp/project", "two", "2026-02-27T15:29:15.962Z");
        let first_meta = parse_session_meta(&first).expect("parse first meta");
        let second_meta = parse_session_meta(&second).expect("parse second meta");
        let mut projects = vec![
            Project {
                path: project_dir.clone(),
                encoded_name: "project".to_string(),
                cwd: Some(PathBuf::from("/tmp/project")),
                sessions: vec![first_meta.clone()],
            },
            Project {
                path: project_dir.join("."),
                encoded_name: "project".to_string(),
                cwd: Some(PathBuf::from("/tmp/project")),
                sessions: vec![second_meta, first_meta],
            },
        ];

        assert!(dedup_projects(&mut projects));

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 2);
        assert!(paths_match(&projects[0].sessions[0].file_path, &second));
        assert!(paths_match(&projects[0].sessions[1].file_path, &first));
    }

    #[test]
    fn apply_file_change_adds_brand_new_project() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        write_session(
            &project.join("one.jsonl"),
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"one"}}"#,
            ],
        );
        let state = AppState::new(root.clone());
        let new_project = root.join("new-project");
        fs::create_dir_all(&new_project).expect("create new project dir");
        let new_session = new_project.join("new.jsonl");
        write_session(
            &new_session,
            &[
                r#"{"type":"user","cwd":"/tmp/new","timestamp":"2026-02-27T15:30:15.962Z","message":{"role":"user","content":"new"}}"#,
            ],
        );

        assert!(state.apply_file_change(&new_session));
        let projects = state.snapshot_projects();

        assert_eq!(projects.len(), 2);
        assert_eq!(projects[0].encoded_name, "new-project");
        assert_eq!(projects[0].sessions.len(), 1);
    }

    #[test]
    fn apply_file_change_removes_deleted_session() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        let first = project.join("one.jsonl");
        let second = project.join("two.jsonl");
        write_session(
            &first,
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"one"}}"#,
            ],
        );
        write_session(
            &second,
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"user","content":"two"}}"#,
            ],
        );
        let state = AppState::new(root);
        fs::remove_file(&second).expect("remove session");

        assert!(state.apply_file_change(&second));
        let projects = state.snapshot_projects();

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].sessions.len(), 1);
        assert!(paths_match(&projects[0].sessions[0].file_path, &first));
    }

    #[test]
    fn paths_match_handles_canonicalize_failure() {
        let temp = TempDir::new().expect("create temp dir");
        let missing = temp.path().join("missing").join("session.jsonl");
        let lexical = temp
            .path()
            .join("missing")
            .join(".")
            .join("nested")
            .join("..")
            .join("session.jsonl");

        assert!(paths_match(&missing, &missing));
        assert!(paths_match(&missing, &lexical));
    }

    #[test]
    fn session_render_tail_returns_incremental_sections() {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().join("root");
        let project = root.join("project");
        fs::create_dir_all(&project).expect("create project dir");
        let session = project.join("session.jsonl");
        write_session(
            &session,
            &[
                r#"{"type":"user","cwd":"/tmp/project","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"one"}}"#,
                r#"{"type":"assistant","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"assistant","content":[{"type":"text","text":"two"}]}}"#,
            ],
        );
        let state = AppState::new(root);
        let full = session_render(&session, &state).expect("full render");

        let tail =
            session_render_tail(&session, full.section_count - 1, &state).expect("tail render");
        let replacement = session_render_tail(&session, 0, &state).expect("replacement render");

        assert_eq!(tail.html.matches("<section").count(), 1);
        assert!(!tail.full);
        assert_eq!(tail.section_count, full.section_count);
        assert!(replacement.full);
    }
}
