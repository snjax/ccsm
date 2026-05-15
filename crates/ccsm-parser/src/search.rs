//! Search engine for Claude Code session metadata and content.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};

use crate::{
    discovery::Project,
    message::{ContentBlock, Message, UserContent},
    session::{parse_session, SessionMeta},
};

/// A single search hit.
#[derive(Debug, Clone)]
pub struct SessionMatch {
    /// The matched session metadata.
    pub session: SessionMeta,
    /// Path of the project the session belongs to.
    pub project_path: PathBuf,
    /// Encoded project name.
    pub project_encoded_name: String,
    /// What kind of field matched.
    pub matched_field: MatchKind,
    /// Optional snippet from the matched content, for content matches.
    pub snippet: Option<String>,
}

/// The kind of field that matched a search query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatchKind {
    /// The query matched a project encoded name.
    ProjectName,
    /// The query matched a project path.
    Path,
    /// The query matched session content.
    Content,
}

/// Static index over discovered projects and their sessions, with lazy content caching.
pub struct SearchIndex {
    projects: Vec<Project>,
    cache: Mutex<HashMap<PathBuf, CachedContent>>,
}

#[derive(Debug, Clone)]
struct CachedContent {
    mtime_secs: i64,
    text: String,
}

impl SearchIndex {
    /// Builds a static search index over project metadata.
    #[must_use]
    pub fn build(projects: &[Project]) -> Self {
        Self {
            projects: projects.to_vec(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Searches project names, paths, and session content for the given query.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<SessionMatch> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }

        let needle = query.to_lowercase();
        let mut name_hits = Vec::new();
        let mut path_hits = Vec::new();
        let mut content_hits = Vec::new();

        for project in &self.projects {
            let encoded_lc = project.encoded_name.to_lowercase();
            let cwd_lc = project
                .cwd
                .as_ref()
                .map(|path| path.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let name_match = encoded_lc.contains(&needle);
            let path_match = !cwd_lc.is_empty() && cwd_lc.contains(&needle);

            for session in &project.sessions {
                if name_match {
                    name_hits.push(session_match(
                        project,
                        session,
                        MatchKind::ProjectName,
                        None,
                    ));
                } else if path_match {
                    path_hits.push(session_match(project, session, MatchKind::Path, None));
                } else if let Some(snippet) = self.match_content(session, &needle) {
                    content_hits.push(session_match(
                        project,
                        session,
                        MatchKind::Content,
                        Some(snippet),
                    ));
                }
            }
        }

        for tier in [&mut name_hits, &mut path_hits, &mut content_hits] {
            tier.sort_by(compare_session_matches);
        }

        let mut results = name_hits;
        results.extend(path_hits);
        results.extend(content_hits);
        results
    }

    fn match_content(&self, session: &SessionMeta, needle: &str) -> Option<String> {
        let mtime = file_mtime(&session.file_path);
        let cache_text = {
            let cache = self.cache.lock().ok()?;
            if let Some(cached) = cache.get(&session.file_path) {
                if cached.mtime_secs == mtime {
                    cached.text.clone()
                } else {
                    drop(cache);
                    self.load_into_cache(session, mtime)?
                }
            } else {
                drop(cache);
                self.load_into_cache(session, mtime)?
            }
        };

        cache_text
            .find(needle)
            .map(|position| content_snippet(&cache_text, position, needle.len()))
    }

    fn load_into_cache(&self, session: &SessionMeta, mtime: i64) -> Option<String> {
        let parsed = parse_session(&session.file_path).ok()?;
        let mut text = String::new();

        for message in &parsed.messages {
            extract_text(message, &mut text);
        }

        let text = text.to_lowercase();
        let mut cache = self.cache.lock().ok()?;
        cache.insert(
            session.file_path.clone(),
            CachedContent {
                mtime_secs: mtime,
                text: text.clone(),
            },
        );

        Some(text)
    }
}

fn session_match(
    project: &Project,
    session: &SessionMeta,
    matched_field: MatchKind,
    snippet: Option<String>,
) -> SessionMatch {
    SessionMatch {
        session: session.clone(),
        project_path: project.path.clone(),
        project_encoded_name: project.encoded_name.clone(),
        matched_field,
        snippet,
    }
}

fn compare_session_matches(left: &SessionMatch, right: &SessionMatch) -> std::cmp::Ordering {
    right
        .session
        .updated_at
        .cmp(&left.session.updated_at)
        .then_with(|| right.session.started_at.cmp(&left.session.started_at))
}

fn file_mtime(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn content_snippet(text: &str, position: usize, needle_len: usize) -> String {
    let start = floor_char_boundary(text, position.saturating_sub(40));
    let end = ceil_char_boundary(text, (position + needle_len + 40).min(text.len()));

    text.get(start..end)
        .unwrap_or(text)
        .replace('\n', " ")
        .trim()
        .to_owned()
}

fn floor_char_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());

    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }

    index
}

fn ceil_char_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());

    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }

    index
}

fn extract_text(message: &Message, text: &mut String) {
    match message {
        Message::User(user) => match &user.content {
            UserContent::Text(content) => push_line(text, content),
            UserContent::Blocks(blocks) => {
                for block in blocks {
                    extract_block_text(block, text);
                }
            }
        },
        Message::Assistant(assistant) => {
            for block in &assistant.content {
                extract_block_text(block, text);
            }
        }
        Message::System(system) => {
            if let Ok(raw) = serde_json::to_string_pretty(&system.raw) {
                push_line(text, &raw);
            }
        }
        Message::Summary(summary) => push_line(text, &summary.summary),
        Message::FileHistorySnapshot(_) | Message::PermissionMode(_) | Message::Other(_) => {}
    }
}

fn extract_block_text(block: &ContentBlock, text: &mut String) {
    match block {
        ContentBlock::Text { text: content } => push_line(text, content),
        ContentBlock::Thinking { thinking } => push_line(text, thinking),
        ContentBlock::ToolUse { name, input, .. } => {
            push_line(text, name);
            if let Ok(input) = serde_json::to_string(input) {
                push_line(text, &input);
            }
        }
        ContentBlock::ToolResult { content, .. } => {
            if let Ok(content) = serde_json::to_string(content) {
                push_line(text, &content);
            }
        }
        ContentBlock::Image { .. } | ContentBlock::Other(_) => {}
    }
}

fn push_line(text: &mut String, line: &str) {
    if !text.is_empty() {
        text.push('\n');
    }

    text.push_str(line);
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        path::{Path, PathBuf},
    };

    use chrono::{DateTime, Utc};
    use tempfile::NamedTempFile;

    use super::*;
    use crate::session::parse_session_meta;

    fn write_session(lines: &[&str]) -> NamedTempFile {
        let mut file = NamedTempFile::new().expect("create temp session");
        for line in lines {
            writeln!(file, "{line}").expect("write session line");
        }
        file.flush().expect("flush session");
        file
    }

    fn project(
        encoded_name: &str,
        cwd: &str,
        project_path: &Path,
        sessions: Vec<SessionMeta>,
    ) -> Project {
        Project {
            path: project_path.to_path_buf(),
            encoded_name: encoded_name.to_owned(),
            cwd: Some(PathBuf::from(cwd)),
            sessions,
        }
    }

    fn meta_for(file: &NamedTempFile) -> SessionMeta {
        parse_session_meta(file.path()).expect("parse session metadata")
    }

    fn timestamp(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(value)
            .expect("parse timestamp")
            .into()
    }

    #[test]
    fn empty_index_returns_empty_results() {
        let index = SearchIndex::build(&[]);

        assert!(index.search("anything").is_empty());
    }

    #[test]
    fn search_by_exact_project_encoded_name_returns_project_sessions() {
        let alpha_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/alpha","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"alpha session"}}"#,
        ]);
        let beta_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/beta","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"user","content":"beta session"}}"#,
        ]);
        let projects = vec![
            project(
                "-tmp-alpha",
                "/tmp/alpha",
                Path::new("/tmp/projects/-tmp-alpha"),
                vec![meta_for(&alpha_file)],
            ),
            project(
                "-tmp-beta",
                "/tmp/beta",
                Path::new("/tmp/projects/-tmp-beta"),
                vec![meta_for(&beta_file)],
            ),
        ];
        let index = SearchIndex::build(&projects);

        let results = index.search("-tmp-alpha");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].project_encoded_name, "-tmp-alpha");
        assert_eq!(results[0].matched_field, MatchKind::ProjectName);
    }

    #[test]
    fn search_by_project_path_returns_matches() {
        let file = write_session(&[
            r#"{"type":"user","cwd":"/home/user/code/tauri-app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"path session"}}"#,
        ]);
        let projects = vec![project(
            "-home-user-code-tauri-app",
            "/home/user/code/tauri-app",
            Path::new("/tmp/projects/-home-user-code-tauri-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("/home/user/code");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::Path);
    }

    #[test]
    fn search_by_user_message_content_returns_content_match_with_snippet() {
        let file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"Please inspect the Quasar routing setup"}}"#,
        ]);
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("QUASAR");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::Content);
        assert!(results[0]
            .snippet
            .as_deref()
            .expect("snippet")
            .contains("quasar"));
    }

    #[test]
    fn search_by_assistant_thinking_content_returns_content_match() {
        let file = write_session(&[
            r#"{"type":"assistant","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"assistant","content":[{"type":"thinking","thinking":"Need to preserve allocator invariants"}]}}"#,
        ]);
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("allocator");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::Content);
    }

    #[test]
    fn search_by_tool_use_input_json_returns_content_match() {
        let file = write_session(&[
            r#"{"type":"assistant","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"src/search.rs","purpose":"needle payload"}}]}}"#,
        ]);
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("needle payload");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::Content);
    }

    #[test]
    fn project_name_matches_are_prioritized_over_content_matches() {
        let name_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/name","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"ordinary content"}}"#,
        ]);
        let content_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/content","timestamp":"2026-02-27T15:29:15.962Z","message":{"role":"user","content":"shared-token appears here"}}"#,
        ]);
        let projects = vec![
            project(
                "shared-token-project",
                "/tmp/name",
                Path::new("/tmp/projects/shared-token-project"),
                vec![meta_for(&name_file)],
            ),
            project(
                "other-project",
                "/tmp/content",
                Path::new("/tmp/projects/other-project"),
                vec![meta_for(&content_file)],
            ),
        ];
        let index = SearchIndex::build(&projects);

        let results = index.search("shared-token");

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].matched_field, MatchKind::ProjectName);
        assert_eq!(results[1].matched_field, MatchKind::Content);
    }

    #[test]
    fn sorting_within_tier_uses_most_recent_updated_session_first() {
        let older_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"older"}}"#,
        ]);
        let newer_file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T16:28:15.962Z","message":{"role":"user","content":"newer"}}"#,
        ]);
        let mut older_meta = meta_for(&older_file);
        let mut newer_meta = meta_for(&newer_file);
        older_meta.updated_at = Some(timestamp("2026-02-27T15:28:15.962Z"));
        newer_meta.updated_at = Some(timestamp("2026-02-27T16:28:15.962Z"));
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![older_meta, newer_meta],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("-tmp-app");

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].session.title, "newer");
        assert_eq!(results[1].session.title, "older");
    }

    #[test]
    fn empty_query_returns_empty_results() {
        let file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"content"}}"#,
        ]);
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        assert!(index.search("  ").is_empty());
    }

    #[test]
    fn search_is_case_insensitive() {
        let file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/tauri","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"content"}}"#,
        ]);
        let projects = vec![project(
            "-tmp-tauri",
            "/tmp/tauri",
            Path::new("/tmp/projects/-tmp-tauri"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        let results = index.search("TauRi");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::ProjectName);
    }

    #[test]
    fn mtime_based_cache_invalidation_reloads_changed_content() {
        let file = write_session(&[
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"first cache token"}}"#,
        ]);
        let projects = vec![project(
            "-tmp-app",
            "/tmp/app",
            Path::new("/tmp/projects/-tmp-app"),
            vec![meta_for(&file)],
        )];
        let index = SearchIndex::build(&projects);

        assert_eq!(index.search("first cache token").len(), 1);

        std::fs::write(
            file.path(),
            r#"{"type":"user","cwd":"/tmp/app","timestamp":"2026-02-27T15:28:15.962Z","message":{"role":"user","content":"second cache token"}}"#,
        )
        .expect("rewrite session");

        let results = index.search("second cache token");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].matched_field, MatchKind::Content);
    }
}
