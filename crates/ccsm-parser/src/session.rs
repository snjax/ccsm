//! Session-level parsing and metadata derivation.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    str,
};

use chrono::{DateTime, Utc};
use tracing::warn;
use uuid::Uuid;

use crate::{
    error::{ParseError, Result},
    message::{Message, UserContent},
};

/// Metadata derived from a Claude Code session file.
#[derive(Debug, Clone)]
pub struct SessionMeta {
    /// Session UUID, when present in the file.
    pub id: Option<Uuid>,
    /// Path to the JSONL session file.
    pub file_path: PathBuf,
    /// Human-readable title derived from summary or first user message.
    pub title: String,
    /// First working directory found in the session.
    pub cwd: Option<PathBuf>,
    /// Timestamp of the first message with a timestamp.
    pub started_at: Option<DateTime<Utc>>,
    /// Timestamp of the last message with a timestamp.
    pub updated_at: Option<DateTime<Utc>>,
    /// Count of real messages, excluding known noise lines.
    pub message_count: usize,
}

/// A parsed Claude Code session.
#[derive(Debug, Clone)]
pub struct Session {
    /// Derived session metadata.
    pub meta: SessionMeta,
    /// Parsed session messages.
    pub messages: Vec<Message>,
}

/// Parses a Claude Code JSONL session file.
///
/// Malformed JSON lines are logged and skipped. Unknown valid JSON lines are
/// retained as [`Message::Other`].
pub fn parse_session(path: &Path) -> Result<Session> {
    let file = File::open(path).map_err(|source| ParseError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut reader = BufReader::new(file);
    let mut messages = Vec::new();

    let mut line_number = 0;
    let mut line = Vec::new();

    loop {
        line.clear();
        let bytes_read = reader
            .read_until(b'\n', &mut line)
            .map_err(|source| ParseError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        if bytes_read == 0 {
            break;
        }

        line_number += 1;
        let line = str::from_utf8(&line).map_err(|source| ParseError::Utf8 {
            path: path.to_path_buf(),
            line: line_number,
            source,
        })?;
        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        match serde_json::from_str(line) {
            Ok(value) => messages.push(Message::from_value(value)),
            Err(error) => warn!(
                path = %path.display(),
                line = line_number,
                %error,
                "skipping malformed Claude Code session line"
            ),
        }
    }

    let meta = build_meta(path, &messages);

    Ok(Session { meta, messages })
}

/// Parses only session metadata from a Claude Code JSONL session file.
///
/// This currently parses the whole file and projects metadata because session
/// files are typically small.
pub fn parse_session_meta(path: &Path) -> Result<SessionMeta> {
    parse_session(path).map(|session| session.meta)
}

fn build_meta(path: &Path, messages: &[Message]) -> SessionMeta {
    SessionMeta {
        id: messages.iter().find_map(Message::session_id),
        file_path: path.to_path_buf(),
        title: derive_title(messages),
        cwd: messages.iter().find_map(|message| message.cwd().cloned()),
        started_at: messages.iter().find_map(Message::timestamp),
        updated_at: messages.iter().rev().find_map(Message::timestamp),
        message_count: messages
            .iter()
            .filter(|message| message.is_counted_message())
            .count(),
    }
}

fn derive_title(messages: &[Message]) -> String {
    messages
        .iter()
        .find_map(|message| match message {
            Message::Summary(summary) if !summary.summary.is_empty() => {
                Some(summary.summary.as_str())
            }
            _ => None,
        })
        .or_else(|| {
            messages.iter().find_map(|message| match message {
                Message::User(user) => first_user_text(&user.content),
                _ => None,
            })
        })
        .map(truncate_title)
        .unwrap_or_else(|| "Untitled session".to_owned())
}

fn first_user_text(content: &UserContent) -> Option<&str> {
    match content {
        UserContent::Text(text) if !text.is_empty() => Some(text.as_str()),
        UserContent::Blocks(blocks) => blocks.iter().find_map(|block| match block {
            crate::message::ContentBlock::Text { text } if !text.is_empty() => Some(text.as_str()),
            _ => None,
        }),
        _ => None,
    }
}

fn truncate_title(title: &str) -> String {
    let single_line = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let char_count = single_line.chars().count();

    if char_count <= 80 {
        return single_line;
    }

    let mut truncated = single_line.chars().take(80).collect::<String>();
    truncated.push('…');
    truncated
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use tempfile::NamedTempFile;

    use super::*;

    fn write_session(lines: &[&str]) -> NamedTempFile {
        let mut file = NamedTempFile::new().expect("create temp file");
        for line in lines {
            writeln!(file, "{line}").expect("write temp line");
        }
        file
    }

    #[test]
    fn parse_session_skips_malformed_lines() {
        let file = write_session(&[
            r#"{"type":"user","message":{"role":"user","content":"first"}}"#,
            "not json",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"ok"}]}}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.messages.len(), 2);
        assert!(matches!(session.messages[0], Message::User(_)));
        assert!(matches!(session.messages[1], Message::Assistant(_)));
    }

    #[test]
    fn parse_session_handles_mixed_file_and_counts_messages() {
        let file = write_session(&[
            r#"{"type":"permission-mode","mode":"default"}"#,
            r#"{"type":"summary","summary":"Session summary"}"#,
            r#"{"type":"user","message":{"role":"user","content":"first"},"timestamp":"2026-02-27T15:28:15.962Z"}"#,
            r#"{"type":"user","message":{"role":"user","content":"second"}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"a"}]}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"b"}]}}"#,
            "broken",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"c"}]},"timestamp":"2026-02-27T15:29:15.962Z"}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.messages.len(), 7);
        assert_eq!(session.meta.message_count, 5);
        assert_eq!(session.meta.title, "Session summary");
    }

    #[test]
    fn title_derivation_prefers_summary() {
        let file = write_session(&[
            r#"{"type":"user","message":{"role":"user","content":"first user"}}"#,
            r#"{"type":"summary","summary":"summary title"}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.meta.title, "summary title");
    }

    #[test]
    fn title_derivation_uses_truncated_first_user_content() {
        let long =
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabc";
        let line = format!(r#"{{"type":"user","message":{{"role":"user","content":"{long}"}}}}"#);
        let file = write_session(&[&line]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(
            session.meta.title,
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzab…"
        );
    }

    #[test]
    fn title_is_untitled_without_user_or_summary() {
        let file = write_session(&[
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"answer"}]}}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.meta.title, "Untitled session");
    }

    #[test]
    fn cwd_populated_from_first_message_with_cwd() {
        let file = write_session(&[
            r#"{"type":"user","message":{"role":"user","content":"first"}}"#,
            r#"{"type":"assistant","cwd":"/tmp/first","message":{"role":"assistant","content":[]}}"#,
            r#"{"type":"user","cwd":"/tmp/second","message":{"role":"user","content":"second"}}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.meta.cwd, Some(PathBuf::from("/tmp/first")));
    }

    #[test]
    fn timestamps_use_first_and_last_timestamped_messages() {
        let file = write_session(&[
            r#"{"type":"user","message":{"role":"user","content":"first"},"timestamp":"2026-02-27T15:28:15.962Z"}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[]}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[]},"timestamp":"2026-02-27T15:29:15.962Z"}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(
            session
                .meta
                .started_at
                .map(|timestamp| timestamp.to_rfc3339()),
            Some("2026-02-27T15:28:15.962+00:00".to_owned())
        );
        assert_eq!(
            session
                .meta
                .updated_at
                .map(|timestamp| timestamp.to_rfc3339()),
            Some("2026-02-27T15:29:15.962+00:00".to_owned())
        );
    }

    #[test]
    fn message_count_excludes_noise_and_unknown_lines() {
        let file = write_session(&[
            r#"{"type":"permission-mode","mode":"default"}"#,
            r#"{"type":"file-history-snapshot","files":[]}"#,
            r#"{"type":"user","message":{"role":"user","content":"first"}}"#,
            r#"{"type":"unknown","payload":true}"#,
        ]);

        let session = parse_session(file.path()).expect("parse session");

        assert_eq!(session.meta.message_count, 1);
    }
}
