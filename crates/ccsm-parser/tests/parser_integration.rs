use std::{fs, path::Path};

use ccsm_parser::{
    discover_projects, parse_session, render_html, render_markdown, ContentBlock, MatchKind,
    Message, SearchIndex,
};
use tempfile::TempDir;

fn fixture_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn minimal_session_parses_metadata_and_messages() {
    let session = parse_session(&fixture_path("minimal_session.jsonl")).expect("parse session");

    assert!(session.meta.id.is_some());
    assert_eq!(session.meta.message_count, 2);
    assert_eq!(session.meta.title, "Minimal parser fixture summary");
}

#[test]
fn with_tools_parses_content_blocks() {
    let session = parse_session(&fixture_path("with_tools.jsonl")).expect("parse session");

    assert_eq!(session.meta.message_count, 4);

    let assistant = session
        .messages
        .iter()
        .find_map(|message| match message {
            Message::Assistant(assistant) => Some(assistant),
            _ => None,
        })
        .expect("assistant message");

    assert_eq!(assistant.content.len(), 3);
    assert!(matches!(
        &assistant.content[2],
        ContentBlock::ToolUse { name, .. } if name == "Read"
    ));
}

#[test]
fn with_summary_uses_summary_title() {
    let session = parse_session(&fixture_path("with_summary.jsonl")).expect("parse session");

    assert_eq!(session.meta.title, "A great summary");
}

#[test]
fn malformed_lines_skip_invalid_json_and_keep_valid_lines() {
    let session = parse_session(&fixture_path("malformed_lines.jsonl")).expect("parse session");

    assert_eq!(session.messages.len(), 5);
}

#[test]
fn noise_only_has_no_conversation_messages() {
    let session = parse_session(&fixture_path("noise_only.jsonl")).expect("parse session");

    assert_eq!(session.meta.message_count, 0);
}

#[test]
fn render_minimal_session_includes_roles() {
    let session = parse_session(&fixture_path("minimal_session.jsonl")).expect("parse session");
    let markdown = render_markdown(&session);

    assert!(markdown.contains("## User"));
    assert!(markdown.contains("## Assistant"));
}

#[test]
fn render_minimal_session_html_includes_heading_tags() {
    let session = parse_session(&fixture_path("minimal_session.jsonl")).expect("parse session");
    let html = render_html(&session);

    assert!(html.contains("<header class=\"session-meta\"><h1>"));
    assert!(html.contains("<section class=\"msg msg-user\">"));
    assert!(html.contains("<section class=\"msg msg-assistant\">"));
}

#[test]
fn render_with_tools_includes_tool_use_json() {
    let session = parse_session(&fixture_path("with_tools.jsonl")).expect("parse session");
    let markdown = render_markdown(&session);

    assert!(markdown.contains("Tool use"));
    assert!(markdown.contains("```json"));
}

#[test]
fn discovery_integration_discovers_projects_and_sorts_by_recency() {
    let temp = fixture_projects().expect("build fixture projects");
    let projects = discover_projects(temp.path()).expect("discover projects");

    assert_eq!(projects.len(), 2);
    assert_eq!(projects[0].encoded_name, "-workspace-synthetic-tool-app");
    assert_eq!(projects[0].sessions.len(), 1);
    assert_eq!(projects[1].encoded_name, "-workspace-synthetic-minimal-app");
    assert_eq!(projects[1].sessions.len(), 1);
}

#[test]
fn search_integration_matches_project_path_and_content() {
    let temp = fixture_projects().expect("build fixture projects");
    let projects = discover_projects(temp.path()).expect("discover projects");
    let index = SearchIndex::build(&projects);

    let name_hits = index.search("tool-app");
    assert_eq!(name_hits.len(), 1);
    assert_eq!(name_hits[0].matched_field, MatchKind::ProjectName);
    assert_eq!(
        name_hits[0].project_encoded_name,
        "-workspace-synthetic-tool-app"
    );

    let path_hits = index.search("synthetic/minimal");
    assert_eq!(path_hits.len(), 1);
    assert_eq!(path_hits[0].matched_field, MatchKind::Path);

    let content_hits = index.search("inspect the parser fixture");
    assert_eq!(content_hits.len(), 1);
    assert_eq!(content_hits[0].matched_field, MatchKind::Content);
    assert!(content_hits[0]
        .snippet
        .as_deref()
        .is_some_and(|snippet| !snippet.is_empty()));
}

#[ignore]
#[test]
fn parse_session_performance_smoke_for_large_fixture() {
    let temp = TempDir::new().expect("create temp dir");
    let path = temp.path().join("large.jsonl");
    let mut body = String::new();

    for index in 0..10_000 {
        body.push_str(&format!(
            "{{\"parentUuid\":null,\"isSidechain\":false,\"userType\":\"external\",\"cwd\":\"/workspace/synthetic/perf-app\",\"sessionId\":\"66666666-6666-4666-8666-666666666666\",\"version\":\"1.2.3\",\"gitBranch\":\"main\",\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"Synthetic performance message {index}\"}},\"uuid\":\"00000000-0000-4000-8000-{index:012}\",\"timestamp\":\"2026-03-01T15:00:00.000Z\"}}\n"
        ));
    }

    fs::write(&path, body).expect("write large fixture");

    let started = std::time::Instant::now();
    let session = parse_session(&path).expect("parse large fixture");
    let elapsed = started.elapsed();

    assert_eq!(session.meta.message_count, 10_000);
    assert!(elapsed < std::time::Duration::from_secs(5));
}

fn fixture_projects() -> std::io::Result<TempDir> {
    let temp = TempDir::new()?;
    let minimal = temp.path().join("-workspace-synthetic-minimal-app");
    let tools = temp.path().join("-workspace-synthetic-tool-app");

    fs::create_dir(&minimal)?;
    fs::create_dir(&tools)?;
    fs::copy(
        fixture_path("minimal_session.jsonl"),
        minimal.join("minimal_session.jsonl"),
    )?;
    fs::copy(
        fixture_path("with_tools.jsonl"),
        tools.join("with_tools.jsonl"),
    )?;

    Ok(temp)
}
