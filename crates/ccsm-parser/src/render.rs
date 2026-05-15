//! Markdown rendering for parsed Claude Code sessions.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::{
    AssistantMessage, ContentBlock, Message, Session, SystemMessage, UserContent, UserMessage,
};

/// Renders a parsed Claude Code session as clean, human-readable markdown.
#[must_use]
pub fn render_markdown(session: &Session) -> String {
    let mut output = String::new();

    push_header(&mut output, session);

    let mut rendered_any = false;
    for message in &session.messages {
        let Some(rendered) = render_message(message) else {
            continue;
        };

        if rendered_any {
            output.push_str("\n---\n\n");
        }
        output.push_str(&rendered);
        rendered_any = true;
    }

    trim_trailing_blank_lines(&mut output);
    output
}

fn push_header(output: &mut String, session: &Session) {
    output.push_str("# ");
    output.push_str(session.meta.title.trim());
    output.push_str("\n\n");

    let session_id = session
        .meta
        .id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "unknown".to_owned());
    let started_at = session
        .meta
        .started_at
        .map(format_timestamp)
        .unwrap_or_else(|| "unknown".to_owned());
    let updated_at = session
        .meta
        .updated_at
        .map(format_timestamp)
        .unwrap_or_else(|| "unknown".to_owned());
    let cwd = session
        .meta
        .cwd
        .as_ref()
        .map(|cwd| cwd.display().to_string())
        .unwrap_or_else(|| "unknown".to_owned());

    output.push_str("Session: `");
    output.push_str(&session_id);
    output.push_str("`  \nStarted: ");
    output.push_str(&started_at);
    output.push_str("  \nUpdated: ");
    output.push_str(&updated_at);
    output.push_str("  \nCwd: `");
    output.push_str(&cwd);
    output.push_str("`  \nMessages: ");
    output.push_str(&session.meta.message_count.to_string());
    output.push_str("\n\n---\n\n");
}

fn render_message(message: &Message) -> Option<String> {
    match message {
        Message::User(message) => Some(render_user_message(message)),
        Message::Assistant(message) => Some(render_assistant_message(message)),
        Message::System(message) => Some(render_system_message(message)),
        Message::Summary(_)
        | Message::FileHistorySnapshot(_)
        | Message::PermissionMode(_)
        | Message::Other(_) => None,
    }
}

fn render_user_message(message: &UserMessage) -> String {
    let mut output = String::new();
    output.push_str("## User");
    push_timestamp_suffix(&mut output, message.timestamp);
    output.push_str("\n\n");

    let rendered = match &message.content {
        UserContent::Text(text) => render_text(text),
        UserContent::Blocks(blocks) => render_blocks(blocks),
    };

    push_content_or_empty(&mut output, &rendered);
    output
}

fn render_assistant_message(message: &AssistantMessage) -> String {
    let mut output = String::new();
    output.push_str("## Assistant");
    if let Some(model) = message
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
    {
        output.push_str(" (`");
        output.push_str(model);
        output.push_str("`)");
    }
    push_timestamp_suffix(&mut output, message.timestamp);
    output.push_str("\n\n");

    let rendered = render_blocks(&message.content);
    push_content_or_empty(&mut output, &rendered);
    output
}

fn render_system_message(message: &SystemMessage) -> String {
    let subtype = message
        .subtype
        .as_deref()
        .map(str::trim)
        .filter(|subtype| !subtype.is_empty())
        .unwrap_or("unknown");

    if let Some(summary) = summarize_system_message(message) {
        format!("> _System ({subtype}): {summary}_")
    } else {
        "> _System message_".to_owned()
    }
}

fn render_blocks(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .filter_map(render_block)
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn render_block(block: &ContentBlock) -> Option<String> {
    match block {
        ContentBlock::Text { text } => non_empty_trimmed(text).map(ToOwned::to_owned),
        ContentBlock::Thinking { thinking } => non_empty_trimmed(thinking).map(|thinking| {
            format!("<details><summary>Thinking</summary>\n\n{thinking}\n\n</details>")
        }),
        ContentBlock::ToolUse { name, id, input } => {
            let json = pretty_json(input);
            Some(format!(
                "**Tool use**: `{name}` (id: `{id}`)\n\n{}",
                fenced_json(&json)
            ))
        }
        ContentBlock::ToolResult {
            tool_use_id,
            content,
        } => {
            let json = pretty_json(content);
            Some(format!(
                "**Tool result** for `{tool_use_id}`:\n\n{}",
                fenced_json(&json)
            ))
        }
        ContentBlock::Image { .. } => Some("_[image elided]_".to_owned()),
        ContentBlock::Other(value) => {
            let json = pretty_json(value);
            Some(format!(
                "<details><summary>Other content</summary>\n\n{}\n\n</details>",
                fenced_json(&json)
            ))
        }
    }
}

fn render_text(text: &str) -> String {
    non_empty_trimmed(text).unwrap_or_default().to_owned()
}

fn push_content_or_empty(output: &mut String, rendered: &str) {
    if rendered.trim().is_empty() {
        output.push_str("_(empty)_");
    } else {
        output.push_str(rendered.trim());
    }
}

fn push_timestamp_suffix(output: &mut String, timestamp: Option<DateTime<Utc>>) {
    if let Some(timestamp) = timestamp {
        output.push_str(" (");
        output.push_str(&format_timestamp(timestamp));
        output.push(')');
    }
}

fn format_timestamp(timestamp: DateTime<Utc>) -> String {
    timestamp.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

fn fenced_json(json: &str) -> String {
    let fence = if json.contains("```") { "````" } else { "```" };
    format!("{fence}json\n{json}\n{fence}")
}

fn summarize_system_message(message: &SystemMessage) -> Option<String> {
    let text = message
        .raw
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| {
            message
                .raw
                .get("message")
                .and_then(|message| message.get("content"))
                .and_then(Value::as_str)
        })?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");

    non_empty_trimmed(&text).map(truncate_chars)
}

fn truncate_chars(text: &str) -> String {
    let mut chars = text.chars();
    let truncated = chars.by_ref().take(200).collect::<String>();

    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

fn non_empty_trimmed(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn trim_trailing_blank_lines(output: &mut String) {
    while output.ends_with('\n') {
        output.pop();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::{TimeZone, Utc};
    use serde_json::json;
    use uuid::Uuid;

    use super::*;
    use crate::{SessionMeta, SummaryMessage};

    fn session(messages: Vec<Message>) -> Session {
        Session {
            meta: SessionMeta {
                id: Some(Uuid::parse_str("bde8d132-4e62-4a86-9b64-617e38383a6b").unwrap()),
                file_path: PathBuf::from("/tmp/session.jsonl"),
                title: "Test Session".to_owned(),
                cwd: Some(PathBuf::from("/tmp/project")),
                started_at: Some(Utc.with_ymd_and_hms(2026, 2, 27, 15, 28, 15).unwrap()),
                updated_at: Some(Utc.with_ymd_and_hms(2026, 2, 27, 15, 29, 15).unwrap()),
                message_count: messages.len(),
            },
            messages,
        }
    }

    #[test]
    fn empty_session_renders_header_without_message_bodies() {
        let markdown = render_markdown(&session(Vec::new()));

        assert!(markdown.contains("# Test Session"));
        assert!(markdown.contains("Session: `bde8d132-4e62-4a86-9b64-617e38383a6b`"));
        assert!(markdown.contains("Started: 2026-02-27 15:28:15 UTC"));
        assert!(markdown.contains("Updated: 2026-02-27 15:29:15 UTC"));
        assert!(markdown.contains("Cwd: `/tmp/project`"));
        assert!(markdown.contains("Messages: 0"));
        assert!(!markdown.contains("## User"));
        assert!(!markdown.contains("## Assistant"));
    }

    #[test]
    fn single_user_text_message_renders_heading_and_text() {
        let markdown = render_markdown(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: Some(Utc.with_ymd_and_hms(2026, 2, 27, 15, 28, 15).unwrap()),
            content: UserContent::Text("Please explain this.".to_owned()),
        })]));

        assert!(markdown.contains("## User (2026-02-27 15:28:15 UTC)"));
        assert!(markdown.contains("Please explain this."));
    }

    #[test]
    fn assistant_message_renders_text_thinking_tool_use_and_tool_result() {
        let markdown = render_markdown(&session(vec![Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: Some("claude-test".to_owned()),
            content: vec![
                ContentBlock::Text {
                    text: "Answer text".to_owned(),
                },
                ContentBlock::Thinking {
                    thinking: "Private reasoning".to_owned(),
                },
                ContentBlock::ToolUse {
                    id: "toolu_1".to_owned(),
                    name: "Read".to_owned(),
                    input: json!({ "file_path": "src/lib.rs" }),
                },
                ContentBlock::ToolResult {
                    tool_use_id: "toolu_1".to_owned(),
                    content: json!({ "ok": true }),
                },
            ],
        })]));

        assert!(markdown.contains("## Assistant (`claude-test`)"));
        assert!(markdown.contains("Answer text"));
        assert!(markdown.contains("<details><summary>Thinking</summary>"));
        assert!(markdown.contains("Private reasoning"));
        assert!(markdown.contains("**Tool use**: `Read` (id: `toolu_1`)"));
        assert!(markdown.contains("\"file_path\": \"src/lib.rs\""));
        assert!(markdown.contains("**Tool result** for `toolu_1`:"));
        assert!(markdown.contains("\"ok\": true"));
    }

    #[test]
    fn json_fence_uses_four_backticks_when_content_contains_triple_backticks() {
        let markdown = render_markdown(&session(vec![Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: None,
            content: vec![
                ContentBlock::Text {
                    text: "Plain text with ``` backticks remains markdown text.".to_owned(),
                },
                ContentBlock::ToolUse {
                    id: "toolu_1".to_owned(),
                    name: "Write".to_owned(),
                    input: json!({ "content": "```rust\nfn main() {}\n```" }),
                },
            ],
        })]));

        assert!(markdown.contains("Plain text with ``` backticks remains markdown text."));
        assert!(markdown.contains("````json\n{"));
        assert!(markdown.contains("\n````"));
    }

    #[test]
    fn system_message_renders_as_blockquote_with_subtype() {
        let markdown = render_markdown(&session(vec![Message::System(SystemMessage {
            uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            subtype: Some("stop_hook_summary".to_owned()),
            level: None,
            raw: json!({
                "type": "system",
                "subtype": "stop_hook_summary",
                "message": "Hook completed successfully"
            }),
        })]));

        assert!(markdown.contains("> _System (stop_hook_summary): Hook completed successfully_"));
    }

    #[test]
    fn file_history_snapshot_and_permission_mode_are_not_rendered() {
        let markdown = render_markdown(&session(vec![
            Message::FileHistorySnapshot(json!({ "type": "file-history-snapshot" })),
            Message::PermissionMode(json!({ "type": "permission-mode" })),
            Message::Summary(SummaryMessage {
                summary: "Already title".to_owned(),
                leaf_uuid: None,
            }),
        ]));

        assert!(!markdown.contains("file-history-snapshot"));
        assert!(!markdown.contains("permission-mode"));
        assert!(!markdown.contains("Already title"));
    }

    #[test]
    fn empty_assistant_content_renders_empty_marker() {
        let markdown = render_markdown(&session(vec![Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: None,
            content: Vec::new(),
        })]));

        assert!(markdown.contains("## Assistant\n\n_(empty)_"));
    }
}
