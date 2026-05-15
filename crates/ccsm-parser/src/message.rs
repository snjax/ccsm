//! Message and content block types for Claude Code session JSONL lines.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// A raw JSONL line that has been parsed as JSON but not normalized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawLine(pub Value);

/// A parsed Claude Code session line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Message {
    /// A user-authored message.
    User(UserMessage),
    /// An assistant-authored message.
    Assistant(AssistantMessage),
    /// A system message such as hook output or status.
    System(SystemMessage),
    /// A session summary line.
    Summary(SummaryMessage),
    /// A file history snapshot line, retained as raw JSON noise.
    FileHistorySnapshot(Value),
    /// A permission mode line, retained as raw JSON noise.
    PermissionMode(Value),
    /// Any unknown or malformed-but-valid JSON line, retained as raw JSON.
    Other(Value),
}

impl Message {
    /// Converts a raw JSON value into a parsed message while preserving unknown lines.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        let message_type = value.get("type").and_then(Value::as_str);

        match message_type {
            Some("user") => Self::User(UserMessage::from_value(value)),
            Some("assistant") => Self::Assistant(AssistantMessage::from_value(value)),
            Some("system") => Self::System(SystemMessage::from_value(value)),
            Some("summary") => Self::Summary(SummaryMessage::from_value(value)),
            Some("file-history-snapshot") => Self::FileHistorySnapshot(value),
            Some("permission-mode") => Self::PermissionMode(value),
            _ => Self::Other(value),
        }
    }

    /// Returns true when this line is a real conversation/session message for counts.
    #[must_use]
    pub fn is_counted_message(&self) -> bool {
        matches!(self, Self::User(_) | Self::Assistant(_) | Self::System(_))
    }

    /// Returns the first working directory recorded on this message, if any.
    #[must_use]
    pub fn cwd(&self) -> Option<&PathBuf> {
        match self {
            Self::User(message) => message.cwd.as_ref(),
            Self::Assistant(message) => message.cwd.as_ref(),
            Self::System(message) => message.cwd.as_ref(),
            _ => None,
        }
    }

    /// Returns the first session UUID recorded on this message, if any.
    #[must_use]
    pub fn session_id(&self) -> Option<Uuid> {
        match self {
            Self::User(message) => message.session_id,
            Self::Assistant(message) => message.session_id,
            Self::System(message) => message.session_id,
            _ => None,
        }
    }

    /// Returns the timestamp recorded on this message, if any.
    #[must_use]
    pub fn timestamp(&self) -> Option<DateTime<Utc>> {
        match self {
            Self::User(message) => message.timestamp,
            Self::Assistant(message) => message.timestamp,
            Self::System(message) => message.timestamp,
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        Ok(Self::from_value(value))
    }
}

/// A normalized user message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserMessage {
    /// Message UUID.
    pub uuid: Option<Uuid>,
    /// Parent message UUID.
    pub parent_uuid: Option<Uuid>,
    /// Session UUID.
    pub session_id: Option<Uuid>,
    /// Working directory associated with the message.
    pub cwd: Option<PathBuf>,
    /// Git branch associated with the message.
    pub git_branch: Option<String>,
    /// Claude Code version recorded on the message.
    pub version: Option<String>,
    /// Message timestamp.
    pub timestamp: Option<DateTime<Utc>>,
    /// User message content.
    pub content: UserContent,
}

impl UserMessage {
    fn from_value(value: Value) -> Self {
        let message = value.get("message").unwrap_or(&Value::Null);
        let content = message
            .get("content")
            .map(UserContent::from_value)
            .unwrap_or_else(|| UserContent::Blocks(Vec::new()));

        Self {
            uuid: parse_uuid_field(&value, "uuid"),
            parent_uuid: parse_uuid_field(&value, "parentUuid"),
            session_id: parse_uuid_field(&value, "sessionId"),
            cwd: parse_path_field(&value, "cwd"),
            git_branch: parse_string_field(&value, "gitBranch"),
            version: parse_string_field(&value, "version"),
            timestamp: parse_timestamp_field(&value, "timestamp"),
            content,
        }
    }
}

/// User message content, which may be a plain string or structured blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UserContent {
    /// Plain text user content.
    Text(String),
    /// Structured user content blocks.
    Blocks(Vec<ContentBlock>),
}

impl UserContent {
    fn from_value(value: &Value) -> Self {
        match value {
            Value::String(text) => Self::Text(text.clone()),
            Value::Array(blocks) => Self::Blocks(
                blocks
                    .iter()
                    .cloned()
                    .map(ContentBlock::from_value)
                    .collect(),
            ),
            other => Self::Blocks(vec![ContentBlock::Other(other.clone())]),
        }
    }
}

/// A normalized assistant message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantMessage {
    /// Message UUID.
    pub uuid: Option<Uuid>,
    /// Parent message UUID.
    pub parent_uuid: Option<Uuid>,
    /// Session UUID.
    pub session_id: Option<Uuid>,
    /// Working directory associated with the message.
    pub cwd: Option<PathBuf>,
    /// Message timestamp.
    pub timestamp: Option<DateTime<Utc>>,
    /// Assistant model name.
    pub model: Option<String>,
    /// Assistant content blocks.
    pub content: Vec<ContentBlock>,
}

impl AssistantMessage {
    fn from_value(value: Value) -> Self {
        let message = value.get("message").unwrap_or(&Value::Null);
        let content = message
            .get("content")
            .and_then(Value::as_array)
            .map(|blocks| {
                blocks
                    .iter()
                    .cloned()
                    .map(ContentBlock::from_value)
                    .collect()
            })
            .unwrap_or_default();

        Self {
            uuid: parse_uuid_field(&value, "uuid"),
            parent_uuid: parse_uuid_field(&value, "parentUuid"),
            session_id: parse_uuid_field(&value, "sessionId"),
            cwd: parse_path_field(&value, "cwd"),
            timestamp: parse_timestamp_field(&value, "timestamp"),
            model: parse_string_field(message, "model"),
            content,
        }
    }
}

/// A normalized system message with raw JSON retained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemMessage {
    /// Message UUID.
    pub uuid: Option<Uuid>,
    /// Session UUID.
    pub session_id: Option<Uuid>,
    /// Working directory associated with the message.
    pub cwd: Option<PathBuf>,
    /// Message timestamp.
    pub timestamp: Option<DateTime<Utc>>,
    /// System subtype, when present.
    pub subtype: Option<String>,
    /// System severity or level, when present.
    pub level: Option<String>,
    /// Original raw JSON line.
    pub raw: Value,
}

impl SystemMessage {
    fn from_value(value: Value) -> Self {
        let message = value.get("message").unwrap_or(&Value::Null);

        Self {
            uuid: parse_uuid_field(&value, "uuid"),
            session_id: parse_uuid_field(&value, "sessionId"),
            cwd: parse_path_field(&value, "cwd"),
            timestamp: parse_timestamp_field(&value, "timestamp"),
            subtype: parse_string_field(&value, "subtype")
                .or_else(|| parse_string_field(message, "subtype")),
            level: parse_string_field(&value, "level")
                .or_else(|| parse_string_field(message, "level")),
            raw: value,
        }
    }
}

/// A normalized session summary line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryMessage {
    /// Summary text.
    pub summary: String,
    /// Leaf message UUID referenced by the summary, when present.
    pub leaf_uuid: Option<Uuid>,
}

impl SummaryMessage {
    fn from_value(value: Value) -> Self {
        Self {
            summary: parse_string_field(&value, "summary").unwrap_or_default(),
            leaf_uuid: parse_uuid_field(&value, "leafUuid"),
        }
    }
}

/// A structured content block inside a user or assistant message.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum ContentBlock {
    /// Plain text content.
    Text {
        /// Text body.
        text: String,
    },
    /// Claude thinking content.
    Thinking {
        /// Thinking text.
        thinking: String,
    },
    /// Tool invocation content.
    ToolUse {
        /// Tool use identifier.
        id: String,
        /// Tool name.
        name: String,
        /// Tool input payload.
        input: Value,
    },
    /// Tool result content.
    ToolResult {
        /// Tool use identifier that produced this result.
        tool_use_id: String,
        /// Tool result payload.
        content: Value,
    },
    /// Image content.
    Image {
        /// Image source payload.
        source: Value,
    },
    /// Any unknown content block, retained as raw JSON.
    Other(Value),
}

impl ContentBlock {
    /// Converts a raw JSON value into a content block while preserving unknown blocks.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        match value.get("type").and_then(Value::as_str) {
            Some("text") => parse_string_field(&value, "text")
                .map(|text| Self::Text { text })
                .unwrap_or(Self::Other(value)),
            Some("thinking") => parse_string_field(&value, "thinking")
                .map(|thinking| Self::Thinking { thinking })
                .unwrap_or(Self::Other(value)),
            Some("tool_use") => {
                let id = parse_string_field(&value, "id");
                let name = parse_string_field(&value, "name");
                let input = value.get("input").cloned().unwrap_or(Value::Null);

                match (id, name) {
                    (Some(id), Some(name)) => Self::ToolUse { id, name, input },
                    _ => Self::Other(value),
                }
            }
            Some("tool_result") => parse_string_field(&value, "tool_use_id")
                .map(|tool_use_id| Self::ToolResult {
                    tool_use_id,
                    content: value.get("content").cloned().unwrap_or(Value::Null),
                })
                .unwrap_or(Self::Other(value)),
            Some("image") => Self::Image {
                source: value.get("source").cloned().unwrap_or(Value::Null),
            },
            _ => Self::Other(value),
        }
    }
}

impl<'de> Deserialize<'de> for ContentBlock {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        Ok(Self::from_value(value))
    }
}

fn parse_string_field(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn parse_uuid_field(value: &Value, field: &str) -> Option<Uuid> {
    value
        .get(field)
        .and_then(Value::as_str)
        .and_then(|value| value.parse().ok())
}

fn parse_path_field(value: &Value, field: &str) -> Option<PathBuf> {
    value.get(field).and_then(Value::as_str).map(PathBuf::from)
}

fn parse_timestamp_field(value: &Value, field: &str) -> Option<DateTime<Utc>> {
    value
        .get(field)
        .and_then(Value::as_str)
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .map(DateTime::from)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_minimal_user_message_line() {
        let message = Message::from_value(json!({
            "type": "user",
            "message": { "role": "user", "content": "some text" },
            "uuid": "b7a538d4-a8a9-4903-8c85-02f86430fe4f",
            "parentUuid": null,
            "sessionId": "bde8d132-4e62-4a86-9b64-617e38383a6b",
            "cwd": "/tmp/project",
            "gitBranch": "main",
            "version": "2.1.62",
            "timestamp": "2026-02-27T15:28:15.962Z"
        }));

        let Message::User(user) = message else {
            panic!("expected user message");
        };

        assert_eq!(user.content, UserContent::Text("some text".to_owned()));
        assert_eq!(user.cwd, Some(PathBuf::from("/tmp/project")));
    }

    #[test]
    fn parses_user_message_with_content_blocks() {
        let message = Message::from_value(json!({
            "type": "user",
            "message": {
                "role": "user",
                "content": [
                    { "type": "text", "text": "hello" },
                    { "type": "unknown_block", "payload": true }
                ]
            }
        }));

        let Message::User(user) = message else {
            panic!("expected user message");
        };
        let UserContent::Blocks(blocks) = user.content else {
            panic!("expected blocks");
        };

        assert!(matches!(blocks[0], ContentBlock::Text { ref text } if text == "hello"));
        assert!(matches!(blocks[1], ContentBlock::Other(_)));
    }

    #[test]
    fn parses_assistant_message_blocks() {
        let message = Message::from_value(json!({
            "type": "assistant",
            "message": {
                "role": "assistant",
                "model": "claude-test",
                "content": [
                    { "type": "text", "text": "answer" },
                    { "type": "thinking", "thinking": "thought" },
                    { "type": "tool_use", "id": "toolu_1", "name": "Read", "input": { "file_path": "x" } }
                ]
            }
        }));

        let Message::Assistant(assistant) = message else {
            panic!("expected assistant message");
        };

        assert_eq!(assistant.model.as_deref(), Some("claude-test"));
        assert_eq!(assistant.content.len(), 3);
        assert!(
            matches!(assistant.content[0], ContentBlock::Text { ref text } if text == "answer")
        );
        assert!(
            matches!(assistant.content[1], ContentBlock::Thinking { ref thinking } if thinking == "thought")
        );
        assert!(
            matches!(assistant.content[2], ContentBlock::ToolUse { ref name, .. } if name == "Read")
        );
    }

    #[test]
    fn parses_system_message_and_preserves_raw() {
        let message = Message::from_value(json!({
            "type": "system",
            "subtype": "stop_hook_summary",
            "level": "info",
            "message": { "content": "done" },
            "extra": { "kept": true }
        }));

        let Message::System(system) = message else {
            panic!("expected system message");
        };

        assert_eq!(system.subtype.as_deref(), Some("stop_hook_summary"));
        assert_eq!(system.raw["extra"]["kept"], true);
    }

    #[test]
    fn parses_summary_line() {
        let message = Message::from_value(json!({
            "type": "summary",
            "summary": "A compact summary",
            "leafUuid": "b7a538d4-a8a9-4903-8c85-02f86430fe4f"
        }));

        let Message::Summary(summary) = message else {
            panic!("expected summary message");
        };

        assert_eq!(summary.summary, "A compact summary");
        assert!(summary.leaf_uuid.is_some());
    }

    #[test]
    fn unknown_type_preserves_raw() {
        let message = Message::from_value(json!({
            "type": "future-message",
            "payload": { "kept": true }
        }));

        let Message::Other(raw) = message else {
            panic!("expected other message");
        };

        assert_eq!(raw["payload"]["kept"], true);
    }
}
