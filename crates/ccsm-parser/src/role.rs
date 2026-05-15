//! Message role classification for HTML rendering.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::{AssistantMessage, ContentBlock, Message, SystemMessage, UserContent, UserMessage};

/// Render-facing message role after Claude Code user-envelope content is split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderRole {
    /// A real user-authored message segment.
    User,
    /// An assistant-authored message segment.
    Assistant,
    /// A system or internal-reminder segment.
    System,
    /// A tool-result segment carried in a user-envelope message.
    ToolResult,
    /// A slash-command invocation segment.
    SlashCommand,
    /// Skill body content that follows a slash command.
    SkillContent,
}

/// A renderable, ordered message segment.
#[derive(Debug, Clone)]
pub struct Segment {
    /// Segment role used for CSS classes and labels.
    pub role: RenderRole,
    /// Segment body as markdown.
    pub body_md: String,
    /// Segment timestamp inherited from the source message.
    pub timestamp: Option<DateTime<Utc>>,
    /// Optional display label, currently used for slash-command names.
    pub label: Option<String>,
}

/// Splits a [`Message`] into ordered render segments.
///
/// Returns an empty vector when the message produces no visible content.
#[must_use]
pub fn classify_message(msg: &Message) -> Vec<Segment> {
    match msg {
        Message::User(message) => classify_user_message(message),
        Message::Assistant(message) => classify_assistant_message(message),
        Message::System(message) => classify_system_message(message),
        Message::Summary(_)
        | Message::FileHistorySnapshot(_)
        | Message::PermissionMode(_)
        | Message::Other(_) => Vec::new(),
    }
}

fn classify_user_message(message: &UserMessage) -> Vec<Segment> {
    let mut segments = match &message.content {
        UserContent::Text(text) => classify_user_text(text, message.timestamp),
        UserContent::Blocks(blocks) => blocks
            .iter()
            .flat_map(|block| classify_user_block(block, message.timestamp))
            .collect(),
    };

    drop_empty_segments(&mut segments);
    segments
}

fn classify_assistant_message(message: &AssistantMessage) -> Vec<Segment> {
    let body = render_assistant_blocks(&message.content);
    if body.trim().is_empty() {
        return Vec::new();
    }

    split_system_reminders(&body, RenderRole::Assistant, message.timestamp, None)
}

fn classify_system_message(message: &SystemMessage) -> Vec<Segment> {
    system_body(message)
        .filter(|body| !body.trim().is_empty())
        .map(|body| {
            vec![Segment {
                role: RenderRole::System,
                body_md: body,
                timestamp: message.timestamp,
                label: None,
            }]
        })
        .unwrap_or_default()
}

fn classify_user_block(block: &ContentBlock, timestamp: Option<DateTime<Utc>>) -> Vec<Segment> {
    match block {
        ContentBlock::Text { text } => classify_user_text(text, timestamp),
        ContentBlock::ToolResult { content, .. } => {
            let body = tool_result_body(content);
            split_system_reminders(&body, RenderRole::ToolResult, timestamp, None)
        }
        ContentBlock::Image { .. } => vec![Segment {
            role: RenderRole::User,
            body_md: "_[image]_".to_owned(),
            timestamp,
            label: None,
        }],
        ContentBlock::Thinking { thinking } => segment_if_visible(
            RenderRole::User,
            format!("<details><summary>Thinking</summary>\n\n{thinking}\n\n</details>"),
            timestamp,
            None,
        ),
        ContentBlock::ToolUse { name, id, input } => segment_if_visible(
            RenderRole::User,
            format!(
                "**Tool use**: `{name}` (id: `{id}`)\n\n{}",
                fenced_code("json", &pretty_json(input))
            ),
            timestamp,
            None,
        ),
        ContentBlock::Other(value) => segment_if_visible(
            RenderRole::User,
            format!(
                "<details><summary>Other content</summary>\n\n{}\n\n</details>",
                fenced_code("json", &pretty_json(value))
            ),
            timestamp,
            None,
        ),
    }
}

fn classify_user_text(text: &str, timestamp: Option<DateTime<Utc>>) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut cursor = 0;

    while cursor < text.len() {
        let Some(marker) = find_next_tag(text, cursor) else {
            push_segment(
                &mut segments,
                RenderRole::User,
                &text[cursor..],
                timestamp,
                None,
            );
            break;
        };

        if marker.start > cursor {
            push_segment(
                &mut segments,
                RenderRole::User,
                &text[cursor..marker.start],
                timestamp,
                None,
            );
        }

        match marker.name {
            "system-reminder" => {
                if let Some((body, end)) = extract_tag_at(text, marker.start, marker.name) {
                    push_segment(&mut segments, RenderRole::System, body, timestamp, None);
                    cursor = end;
                } else {
                    push_segment(
                        &mut segments,
                        RenderRole::User,
                        &text[marker.start..],
                        timestamp,
                        None,
                    );
                    break;
                }
            }
            "command-name" | "command-message" | "command-args" => {
                let (command_segments, end) =
                    classify_command_group_at(text, marker.start, timestamp);
                segments.extend(command_segments);
                cursor = end;
            }
            _ => {
                push_segment(
                    &mut segments,
                    RenderRole::User,
                    &text[marker.start..],
                    timestamp,
                    None,
                );
                break;
            }
        }
    }

    segments
}

fn classify_command_group_at(
    text: &str,
    start: usize,
    timestamp: Option<DateTime<Utc>>,
) -> (Vec<Segment>, usize) {
    let mut cursor = start;
    let mut label = "";
    let mut body = "";
    let mut consumed_any = false;
    let mut consumed_args = false;

    loop {
        cursor = skip_ascii_whitespace(text, cursor);
        let Some(name) = command_tag_at(text, cursor) else {
            break;
        };
        let Some((value, end)) = extract_tag_at(text, cursor, name) else {
            break;
        };

        consumed_any = true;
        match name {
            "command-name" => label = value,
            "command-args" => {
                body = value;
                consumed_args = true;
            }
            "command-message" => {}
            _ => unreachable!("command_tag_at only returns command tag names"),
        }
        cursor = end;
    }

    if !consumed_any {
        return (
            segment_if_visible(RenderRole::User, text[start..].to_owned(), timestamp, None),
            text.len(),
        );
    }

    let mut segments = Vec::new();
    push_segment(
        &mut segments,
        RenderRole::SlashCommand,
        body,
        timestamp,
        Some(label.trim().to_owned()),
    );

    let next = find_next_tag(text, cursor).map_or(text.len(), |marker| marker.start);
    if consumed_args && next > cursor {
        push_segment(
            &mut segments,
            RenderRole::SkillContent,
            &text[cursor..next],
            timestamp,
            None,
        );
    }

    (segments, next)
}

fn command_tag_at(text: &str, start: usize) -> Option<&'static str> {
    ["command-name", "command-message", "command-args"]
        .into_iter()
        .find(|name| starts_with_open_tag(text, start, name))
}

fn split_system_reminders(
    body: &str,
    default_role: RenderRole,
    timestamp: Option<DateTime<Utc>>,
    label: Option<String>,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut cursor = 0;

    while cursor < body.len() {
        let Some(marker) = find_next_tag(body, cursor) else {
            push_segment(
                &mut segments,
                default_role,
                &body[cursor..],
                timestamp,
                label.clone(),
            );
            break;
        };

        if marker.start > cursor {
            push_segment(
                &mut segments,
                default_role,
                &body[cursor..marker.start],
                timestamp,
                label.clone(),
            );
        }

        if marker.name == "system-reminder" {
            if let Some((reminder, end)) = extract_tag_at(body, marker.start, marker.name) {
                push_segment(&mut segments, RenderRole::System, reminder, timestamp, None);
                cursor = end;
            } else {
                push_segment(
                    &mut segments,
                    default_role,
                    &body[marker.start..],
                    timestamp,
                    label.clone(),
                );
                break;
            }
        } else {
            push_segment(
                &mut segments,
                default_role,
                &body[marker.start..],
                timestamp,
                label.clone(),
            );
            break;
        }
    }

    segments
}

fn render_assistant_blocks(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .filter_map(render_assistant_block)
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn render_assistant_block(block: &ContentBlock) -> Option<String> {
    match block {
        ContentBlock::Text { text } => non_empty_trimmed(text).map(ToOwned::to_owned),
        ContentBlock::Thinking { thinking } => non_empty_trimmed(thinking).map(|thinking| {
            format!("<details><summary>Thinking</summary>\n\n{thinking}\n\n</details>")
        }),
        ContentBlock::ToolUse { name, id, input } => Some(format!(
            "**Tool use**: `{name}` (id: `{id}`)\n\n{}",
            fenced_code("json", &pretty_json(input))
        )),
        ContentBlock::ToolResult {
            tool_use_id,
            content,
        } => Some(format!(
            "**Tool result** for `{tool_use_id}`:\n\n{}",
            fenced_code("json", &pretty_json(content))
        )),
        ContentBlock::Image { .. } => Some("_[image elided]_".to_owned()),
        ContentBlock::Other(value) => Some(format!(
            "<details><summary>Other content</summary>\n\n{}\n\n</details>",
            fenced_code("json", &pretty_json(value))
        )),
    }
}

fn tool_result_body(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let text_items = items
                .iter()
                .filter_map(|item| match item.get("type").and_then(Value::as_str) {
                    Some("text") => item.get("text").and_then(Value::as_str),
                    _ => None,
                })
                .collect::<Vec<_>>();

            if text_items.is_empty() {
                pretty_json(content)
            } else {
                text_items.join("\n")
            }
        }
        _ => pretty_json(content),
    }
}

fn system_body(message: &SystemMessage) -> Option<String> {
    message
        .raw
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| {
            message
                .raw
                .get("message")
                .and_then(|message| message.get("content"))
                .and_then(Value::as_str)
        })
        .map(ToOwned::to_owned)
}

#[derive(Debug, Clone, Copy)]
struct TagMarker<'a> {
    start: usize,
    name: &'a str,
}

fn find_next_tag(text: &str, start: usize) -> Option<TagMarker<'static>> {
    const TAGS: [&str; 4] = [
        "command-name",
        "command-message",
        "command-args",
        "system-reminder",
    ];

    TAGS.iter()
        .filter_map(|name| {
            text[start..].find(&open_tag(name)).map(|offset| TagMarker {
                start: start + offset,
                name,
            })
        })
        .min_by_key(|marker| marker.start)
}

fn extract_tag_at<'a>(text: &'a str, start: usize, name: &str) -> Option<(&'a str, usize)> {
    let open = open_tag(name);
    if !text[start..].starts_with(&open) {
        return None;
    }

    let body_start = start + open.len();
    let close = close_tag(name);
    let close_offset = text[body_start..].find(&close)?;
    let body_end = body_start + close_offset;

    Some((&text[body_start..body_end], body_end + close.len()))
}

fn starts_with_open_tag(text: &str, start: usize, name: &str) -> bool {
    text[start..].starts_with(&open_tag(name))
}

fn open_tag(name: &str) -> String {
    format!("<{name}>")
}

fn close_tag(name: &str) -> String {
    format!("</{name}>")
}

fn skip_ascii_whitespace(text: &str, mut cursor: usize) -> usize {
    while cursor < text.len() && text.as_bytes()[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn push_segment(
    segments: &mut Vec<Segment>,
    role: RenderRole,
    body_md: &str,
    timestamp: Option<DateTime<Utc>>,
    label: Option<String>,
) {
    if body_md.trim().is_empty() && label.as_deref().unwrap_or_default().trim().is_empty() {
        return;
    }

    segments.push(Segment {
        role,
        body_md: body_md.trim().to_owned(),
        timestamp,
        label,
    });
}

fn segment_if_visible(
    role: RenderRole,
    body_md: String,
    timestamp: Option<DateTime<Utc>>,
    label: Option<String>,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    push_segment(&mut segments, role, &body_md, timestamp, label);
    segments
}

fn drop_empty_segments(segments: &mut Vec<Segment>) {
    segments.retain(|segment| {
        !segment.body_md.trim().is_empty()
            || !segment
                .label
                .as_deref()
                .unwrap_or_default()
                .trim()
                .is_empty()
    });
}

fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

fn fenced_code(lang: &str, body: &str) -> String {
    let fence = if body.contains("```") { "````" } else { "```" };
    format!("{fence}{lang}\n{body}\n{fence}")
}

fn non_empty_trimmed(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

#[cfg(test)]
mod role_tests {
    use serde_json::json;

    use super::*;

    fn user_text(text: &str) -> Message {
        Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text(text.to_owned()),
        })
    }

    fn user_blocks(blocks: Vec<ContentBlock>) -> Message {
        Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Blocks(blocks),
        })
    }

    fn assistant(blocks: Vec<ContentBlock>) -> Message {
        Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: None,
            content: blocks,
        })
    }

    #[test]
    fn user_text_is_user_segment() {
        let segments = classify_message(&user_text("hello world"));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::User);
        assert_eq!(segments[0].body_md, "hello world");
    }

    #[test]
    fn slash_command_without_skill_body_is_command_segment() {
        let segments = classify_message(&user_text(
            "<command-name>/foo</command-name><command-message>foo</command-message><command-args>arg</command-args>",
        ));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::SlashCommand);
        assert_eq!(segments[0].label.as_deref(), Some("/foo"));
        assert_eq!(segments[0].body_md, "arg");
    }

    #[test]
    fn slash_command_with_skill_body_keeps_order() {
        let segments = classify_message(&user_text(
            "<command-name>/foo</command-name><command-message>foo</command-message><command-args>arg</command-args>\n# Skill\nBody",
        ));

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].role, RenderRole::SlashCommand);
        assert_eq!(segments[0].label.as_deref(), Some("/foo"));
        assert_eq!(segments[0].body_md, "arg");
        assert_eq!(segments[1].role, RenderRole::SkillContent);
        assert_eq!(segments[1].body_md, "# Skill\nBody");
    }

    #[test]
    fn slash_command_allows_command_message_before_name() {
        let segments = classify_message(&user_text(
            "<command-message>foo</command-message>\n<command-name>/foo</command-name>\n<command-args>arg</command-args>",
        ));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::SlashCommand);
        assert_eq!(segments[0].label.as_deref(), Some("/foo"));
        assert_eq!(segments[0].body_md, "arg");
    }

    #[test]
    fn system_reminder_only_is_system_segment() {
        let segments = classify_message(&user_text("<system-reminder>X</system-reminder>"));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::System);
        assert_eq!(segments[0].body_md, "X");
    }

    #[test]
    fn user_tool_result_block_is_tool_result_segment() {
        let segments = classify_message(&user_blocks(vec![ContentBlock::ToolResult {
            tool_use_id: "toolu_1".to_owned(),
            content: json!("output"),
        }]));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::ToolResult);
        assert_eq!(segments[0].body_md, "output");
    }

    #[test]
    fn user_tool_result_then_text_keeps_roles() {
        let segments = classify_message(&user_blocks(vec![
            ContentBlock::ToolResult {
                tool_use_id: "toolu_1".to_owned(),
                content: json!("output"),
            },
            ContentBlock::Text {
                text: "Then user followed up".to_owned(),
            },
        ]));

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].role, RenderRole::ToolResult);
        assert_eq!(segments[1].role, RenderRole::User);
        assert_eq!(segments[1].body_md, "Then user followed up");
    }

    #[test]
    fn tool_result_array_text_blocks_are_concatenated() {
        let segments = classify_message(&user_blocks(vec![ContentBlock::ToolResult {
            tool_use_id: "toolu_1".to_owned(),
            content: json!([
                { "type": "text", "text": "hi" },
                { "type": "text", "text": "there" }
            ]),
        }]));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::ToolResult);
        assert_eq!(segments[0].body_md, "hi\nthere");
    }

    #[test]
    fn assistant_blocks_are_single_assistant_segment() {
        let segments = classify_message(&assistant(vec![
            ContentBlock::Text {
                text: "answer".to_owned(),
            },
            ContentBlock::ToolUse {
                id: "toolu_1".to_owned(),
                name: "Read".to_owned(),
                input: json!({ "file_path": "src/lib.rs" }),
            },
        ]));

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].role, RenderRole::Assistant);
        assert!(segments[0].body_md.contains("answer"));
        assert!(segments[0].body_md.contains("**Tool use**: `Read`"));
    }

    #[test]
    fn assistant_system_reminders_are_split_out() {
        let segments = classify_message(&assistant(vec![ContentBlock::Text {
            text: "answer <system-reminder>X</system-reminder>".to_owned(),
        }]));

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].role, RenderRole::Assistant);
        assert_eq!(segments[0].body_md, "answer");
        assert_eq!(segments[1].role, RenderRole::System);
        assert_eq!(segments[1].body_md, "X");
    }

    #[test]
    fn empty_user_content_is_empty() {
        let segments = classify_message(&user_blocks(Vec::new()));

        assert!(segments.is_empty());
    }

    #[test]
    fn whitespace_user_text_is_empty() {
        let segments = classify_message(&user_text("\n   \n"));

        assert!(segments.is_empty());
    }
}
