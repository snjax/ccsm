//! Markdown rendering for parsed Claude Code sessions.

use chrono::{DateTime, Utc};
use pulldown_cmark::{html, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use serde_json::Value;

use crate::{
    role::{classify_message, RenderRole, Segment},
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

/// Renders a parsed Claude Code session as HTML.
#[must_use]
pub fn render_html(session: &Session) -> String {
    let parts = render_html_parts(session);
    format!("{}{}", parts.head, parts.sections.concat())
}

/// The HTML rendering of a session, split so callers can append incrementally.
#[derive(Debug, Clone)]
pub struct RenderedHtml {
    /// The `<header>` + embedded `<style>` prelude (everything before message sections).
    pub head: String,
    /// One HTML string per rendered message `<section>` (role classification already applied).
    pub sections: Vec<String>,
}

/// Renders a session into head + per-section HTML.
#[must_use]
pub fn render_html_parts(session: &Session) -> RenderedHtml {
    let mut head = String::new();
    let mut sections = Vec::new();

    push_html_header(&mut head, session);
    highlight::push_stylesheet(&mut head);
    for message in &session.messages {
        sections.extend(render_html_message(message));
    }

    RenderedHtml { head, sections }
}

fn push_html_header(output: &mut String, session: &Session) {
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

    output.push_str("<header class=\"session-meta\"><h1>");
    push_escaped_html(output, session.meta.title.trim());
    output.push_str("</h1><dl>");
    push_html_meta_item(output, "Session", &session_id);
    push_html_meta_item(output, "Started", &started_at);
    push_html_meta_item(output, "Updated", &updated_at);
    push_html_meta_item(output, "Cwd", &cwd);
    push_html_meta_item(output, "Messages", &session.meta.message_count.to_string());
    output.push_str("</dl></header>");
}

fn push_html_meta_item(output: &mut String, term: &str, value: &str) {
    output.push_str("<dt>");
    push_escaped_html(output, term);
    output.push_str("</dt><dd>");
    push_escaped_html(output, value);
    output.push_str("</dd>");
}

fn render_html_message(message: &Message) -> Vec<String> {
    let segments = classify_message(message);
    segments.iter().map(render_html_segment).collect()
}

fn render_html_segment(segment: &Segment) -> String {
    if segment.role == RenderRole::SlashCommand {
        return render_html_command_segment(segment);
    }

    let markdown = match segment.role {
        RenderRole::ToolResult => markdown_for_tool_result(&segment.body_md),
        _ => segment.body_md.trim().to_owned(),
    };
    render_html_message_section(
        role_class(segment.role),
        role_label(segment.role),
        segment.timestamp,
        &markdown,
    )
}

fn render_html_command_segment(segment: &Segment) -> String {
    let mut output = String::new();
    output.push_str("<section class=\"msg msg-command\"><header class=\"msg-head\"><span class=\"role\">Slash command</span><span class=\"dot\">&middot;</span>");
    push_html_time(&mut output, segment.timestamp);
    output.push_str("</header><div class=\"msg-body\">");
    if let Some(label) = segment
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
    {
        output.push_str("<code class=\"cmd-name\">");
        push_escaped_html(&mut output, label);
        output.push_str("</code>");
    }
    if !segment.body_md.trim().is_empty() {
        output.push_str("<p class=\"cmd-args\">");
        push_escaped_html(&mut output, segment.body_md.trim());
        output.push_str("</p>");
    }
    output.push_str("</div></section>");
    output
}

fn render_html_message_section(
    role_class: &str,
    role_label: &str,
    timestamp: Option<DateTime<Utc>>,
    markdown: &str,
) -> String {
    let body = markdown.trim();
    let mut output = String::new();
    output.push_str("<section class=\"msg msg-");
    push_escaped_html(&mut output, role_class);
    output.push_str("\"><header class=\"msg-head\"><span class=\"role\">");
    push_escaped_html(&mut output, role_label);
    output.push_str("</span><span class=\"dot\">&middot;</span>");
    push_html_time(&mut output, timestamp);
    output.push_str("</header><div class=\"msg-body\">");
    output.push_str(&markdown_to_html(body));
    output.push_str("</div></section>");
    output
}

fn role_class(role: RenderRole) -> &'static str {
    match role {
        RenderRole::User => "user",
        RenderRole::Assistant => "assistant",
        RenderRole::System => "system",
        RenderRole::ToolResult => "tool-result",
        RenderRole::SlashCommand => "command",
        RenderRole::SkillContent => "skill",
    }
}

fn role_label(role: RenderRole) -> &'static str {
    match role {
        RenderRole::User => "User",
        RenderRole::Assistant => "Assistant",
        RenderRole::System => "System",
        RenderRole::ToolResult => "Tool result",
        RenderRole::SlashCommand => "Slash command",
        RenderRole::SkillContent => "Skill",
    }
}

fn markdown_for_tool_result(body: &str) -> String {
    if should_fence_tool_result(body) {
        fenced_code("text", body)
    } else {
        body.trim().to_owned()
    }
}

fn should_fence_tool_result(body: &str) -> bool {
    let trimmed = body.trim();
    if trimmed.is_empty()
        || trimmed.contains("```")
        || trimmed.contains('\n') && trimmed.lines().any(|line| line.starts_with("# "))
        || trimmed.contains("**")
        || trimmed.contains("[") && trimmed.contains("](") && trimmed.find('[') < trimmed.find("](")
    {
        return false;
    }

    let indented_lines = trimmed
        .lines()
        .filter(|line| line.starts_with("  ") || line.starts_with('\t'))
        .count();

    indented_lines >= 3 || !has_markdown_structure(trimmed)
}

fn has_markdown_structure(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("# ")
            || trimmed.starts_with("## ")
            || trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed.starts_with("> ")
            || trimmed.starts_with('|')
            || trimmed.starts_with("```")
            || trimmed.contains("`")
            || trimmed.contains("**")
            || trimmed.contains("](")
    })
}

fn push_html_time(output: &mut String, timestamp: Option<DateTime<Utc>>) {
    match timestamp {
        Some(timestamp) => {
            output.push_str("<time datetime=\"");
            push_escaped_html(output, &timestamp.to_rfc3339());
            output.push_str("\">");
            push_escaped_html(output, &format_timestamp(timestamp));
            output.push_str("</time>");
        }
        None => output.push_str("<time>unknown</time>"),
    }
}

fn markdown_to_html(markdown: &str) -> String {
    let sanitized = Parser::new_ext(markdown, Options::all()).map(|event| match event {
        Event::Html(raw) if is_allowed_renderer_html(&raw) => Event::Html(raw),
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        other => other,
    });
    let events = highlight_code_blocks(sanitized);
    let mut output = String::new();

    html::push_html(&mut output, events.into_iter());
    output
}

fn highlight_code_blocks<'a>(parser: impl Iterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    let mut events = Vec::new();
    let mut iter = parser.into_iter();

    'events: while let Some(event) = iter.next() {
        let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang))) = event else {
            events.push(event);
            continue;
        };

        let lang = lang.to_string();
        let mut code = String::new();
        for event in iter.by_ref() {
            match event {
                Event::Text(text) => code.push_str(&text),
                Event::End(TagEnd::CodeBlock) => break,
                other => {
                    events.push(Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(
                        CowStr::from(lang),
                    ))));
                    events.push(Event::Text(CowStr::from(code)));
                    events.push(other);
                    continue 'events;
                }
            }
        }

        events.push(Event::Html(CowStr::from(highlight::highlight_block(
            first_language_token(&lang),
            &code,
        ))));
    }

    events
}

fn first_language_token(lang: &str) -> &str {
    lang.split_whitespace().next().unwrap_or_default()
}

fn is_allowed_renderer_html(html: &str) -> bool {
    let trimmed = html.trim();
    matches!(
        trimmed,
        "<details><summary>Thinking</summary>"
            | "<details><summary>Other content</summary>"
            | "</details>"
    )
}

fn push_escaped_html(output: &mut String, text: &str) {
    for char in text.chars() {
        match char {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(char),
        }
    }
}

mod highlight {
    use crate::contrast;
    use once_cell::sync::Lazy;
    use std::fmt::Write;
    use syntect::highlighting::{Theme, ThemeSet};
    use syntect::html::{css_for_theme_with_class_style, ClassStyle, ClassedHTMLGenerator};
    use syntect::parsing::SyntaxSet;
    use syntect::util::LinesWithEndings;

    const CLASS_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "syntect-" };

    static SYNTAX_SET: Lazy<SyntaxSet> = Lazy::new(SyntaxSet::load_defaults_newlines);
    // Use GitHub-like light colors and base16-ocean dark colors to match the
    // previous dual-theme output while emitting one class-based code block.
    static THEME_LIGHT: Lazy<Theme> =
        Lazy::new(|| ThemeSet::load_defaults().themes["InspiredGitHub"].clone());
    static THEME_DARK: Lazy<Theme> =
        Lazy::new(|| ThemeSet::load_defaults().themes["base16-ocean.dark"].clone());

    pub(super) fn push_stylesheet(output: &mut String) {
        let css_light_raw =
            css_for_theme_with_class_style(&THEME_LIGHT, CLASS_STYLE).unwrap_or_default();
        let css_dark_raw =
            css_for_theme_with_class_style(&THEME_DARK, CLASS_STYLE).unwrap_or_default();
        let css_light = enforce_css_contrast(&css_light_raw, "#ffffff");
        let css_dark = enforce_css_contrast(&css_dark_raw, "#2b303b");

        write!(
            output,
            "<style data-ccsm-syntect=\"true\">\n{}\n@media (prefers-color-scheme: dark) {{\n{}\n}}\n</style>\n",
            css_light, css_dark
        )
        .expect("writing syntect CSS to a String should not fail");
    }

    fn enforce_css_contrast(css: &str, fallback_background: &str) -> String {
        let default_background = default_background(css)
            .or_else(|| contrast::parse_hex(fallback_background))
            .unwrap_or([1.0, 1.0, 1.0]);
        let mut output = String::with_capacity(css.len());

        for rule in css.split_inclusive('}') {
            let Some((selector, rest)) = rule.split_once('{') else {
                output.push_str(rule);
                continue;
            };
            let Some((declarations, suffix)) = rest.rsplit_once('}') else {
                output.push_str(rule);
                continue;
            };

            let color = declaration_hex(declarations, "color");
            let background = declaration_hex(declarations, "background-color");
            let effective_background = background.unwrap_or(default_background);

            if let Some(color) = color {
                if contrast::contrast_ratio(color, effective_background) < 3.0 {
                    output.push_str(selector);
                    output.push('{');
                    output.push_str(&replace_color_declaration(
                        declarations,
                        accessible_color(effective_background),
                    ));
                    output.push('}');
                    output.push_str(suffix);
                    continue;
                }
            }

            output.push_str(rule);
        }

        output
    }

    fn default_background(css: &str) -> Option<[f32; 3]> {
        css.split('}').find_map(|rule| {
            let (selector, declarations) = rule.split_once('{')?;
            (selector.trim() == ".syntect-code")
                .then(|| declaration_hex(declarations, "background-color"))
                .flatten()
        })
    }

    fn declaration_hex(declarations: &str, property: &str) -> Option<[f32; 3]> {
        declarations
            .split(';')
            .filter_map(|declaration| declaration.split_once(':'))
            .find_map(|(name, value)| {
                (name.trim() == property)
                    .then(|| value.trim())
                    .and_then(first_hex_color)
                    .and_then(contrast::parse_hex)
            })
    }

    fn first_hex_color(value: &str) -> Option<&str> {
        let start = value.find('#')?;
        let color = value[start..]
            .split(|char: char| !char.is_ascii_hexdigit() && char != '#')
            .next()?;
        Some(color)
    }

    fn accessible_color(background: [f32; 3]) -> &'static str {
        let dark = contrast::parse_hex("#24292f").expect("valid hex color");
        let light = contrast::parse_hex("#f6f8fa").expect("valid hex color");

        if contrast::contrast_ratio(dark, background) >= contrast::contrast_ratio(light, background)
        {
            "#24292f"
        } else {
            "#f6f8fa"
        }
    }

    fn replace_color_declaration(declarations: &str, replacement: &str) -> String {
        declarations
            .split_inclusive(';')
            .map(|declaration| {
                let Some((name, _)) = declaration.split_once(':') else {
                    return declaration.to_owned();
                };

                if name.trim() == "color" {
                    let suffix = if declaration.ends_with(';') { ";" } else { "" };
                    format!(" color: {replacement}{suffix}")
                } else {
                    declaration.to_owned()
                }
            })
            .collect()
    }

    pub(super) fn highlight_block(lang: &str, code: &str) -> String {
        let syntax = SYNTAX_SET
            .find_syntax_by_token(lang)
            .or_else(|| SYNTAX_SET.find_syntax_by_extension(lang))
            .unwrap_or_else(|| SYNTAX_SET.find_syntax_plain_text());
        let mut generator =
            ClassedHTMLGenerator::new_with_class_style(syntax, &SYNTAX_SET, CLASS_STYLE);

        for line in LinesWithEndings::from(code) {
            generator
                .parse_html_for_line_which_includes_newline(line)
                .expect("writing highlighted HTML to a String should not fail");
        }

        format!(
            "<pre class=\"hl\"><code class=\"syntect-code\">{}</code></pre>",
            generator.finalize()
        )
    }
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
    fenced_code("json", json)
}

fn fenced_code(lang: &str, body: &str) -> String {
    let fence = if body.contains("```") { "````" } else { "```" };
    format!("{fence}{lang}\n{body}\n{fence}")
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

    #[test]
    fn html_render_preserves_renderer_details() {
        let html = render_html(&session(vec![Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: None,
            content: vec![ContentBlock::Thinking {
                thinking: "Private reasoning".to_owned(),
            }],
        })]));

        assert!(html.contains("<details><summary>Thinking</summary>"));
        assert!(html.contains("Private reasoning"));
    }

    #[test]
    fn html_render_escapes_transcript_html() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("<script>alert(1)</script>".to_owned()),
        })]));

        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn render_html_wraps_user_message_in_section() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("Hello".to_owned()),
        })]));

        assert!(html.contains("<section class=\"msg msg-user\">"));
        assert!(html.contains("<div class=\"msg-body\"><p>Hello</p>"));
    }

    #[test]
    fn render_html_parts_concat_equals_render_html() {
        let session = session(vec![
            Message::User(UserMessage {
                uuid: None,
                parent_uuid: None,
                session_id: None,
                cwd: None,
                git_branch: None,
                version: None,
                timestamp: None,
                content: UserContent::Text("Hello".to_owned()),
            }),
            Message::Assistant(AssistantMessage {
                uuid: None,
                parent_uuid: None,
                session_id: None,
                cwd: None,
                timestamp: None,
                model: None,
                content: vec![ContentBlock::Text {
                    text: "Hi".to_owned(),
                }],
            }),
        ]);

        let parts = render_html_parts(&session);
        let joined = format!("{}{}", parts.head, parts.sections.concat());

        assert_eq!(joined, render_html(&session));
    }

    #[test]
    fn render_html_parts_section_count() {
        let parts = render_html_parts(&session(vec![
            Message::User(UserMessage {
                uuid: None,
                parent_uuid: None,
                session_id: None,
                cwd: None,
                git_branch: None,
                version: None,
                timestamp: None,
                content: UserContent::Text("First".to_owned()),
            }),
            Message::Assistant(AssistantMessage {
                uuid: None,
                parent_uuid: None,
                session_id: None,
                cwd: None,
                timestamp: None,
                model: None,
                content: vec![ContentBlock::Text {
                    text: "Answer".to_owned(),
                }],
            }),
            Message::User(UserMessage {
                uuid: None,
                parent_uuid: None,
                session_id: None,
                cwd: None,
                git_branch: None,
                version: None,
                timestamp: None,
                content: UserContent::Text("Second".to_owned()),
            }),
        ]));

        assert_eq!(parts.sections.len(), 3);
    }

    #[test]
    fn render_html_renders_slash_command_without_user_section() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text(
                "<command-name>/beads:workflow-setup</command-name><command-message>workflow</command-message><command-args>custom workflow</command-args>"
                    .to_owned(),
            ),
        })]));

        assert!(html.contains("<section class=\"msg msg-command\">"));
        assert!(html.contains("<code class=\"cmd-name\">/beads:workflow-setup</code>"));
        assert!(html.contains("<p class=\"cmd-args\">custom workflow</p>"));
        assert!(!html.contains("<section class=\"msg msg-user\">"));
    }

    #[test]
    fn render_html_renders_tool_result_without_user_section() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Blocks(vec![ContentBlock::ToolResult {
                tool_use_id: "toolu_1".to_owned(),
                content: json!("command output"),
            }]),
        })]));

        assert!(html.contains("<section class=\"msg msg-tool-result\">"));
        assert!(!html.contains("<section class=\"msg msg-user\">"));
    }

    #[test]
    fn render_html_splits_system_reminders_from_user_content() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text(
                "hello <system-reminder>Remember</system-reminder>".to_owned(),
            ),
        })]));

        assert!(html.contains("<section class=\"msg msg-user\">"));
        assert!(html.contains("<section class=\"msg msg-system\">"));
        assert!(html.contains("<p>Remember</p>"));
    }

    #[test]
    fn render_html_skips_empty_system_messages() {
        let html = render_html(&session(vec![Message::System(SystemMessage {
            uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            subtype: None,
            level: None,
            raw: json!({ "type": "system" }),
        })]));

        assert!(!html.contains("<section class=\"msg"));
    }

    #[test]
    fn render_html_wraps_assistant_message_with_role_label() {
        let html = render_html(&session(vec![Message::Assistant(AssistantMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            timestamp: None,
            model: None,
            content: vec![ContentBlock::Text {
                text: "Answer".to_owned(),
            }],
        })]));

        assert!(html.contains("<section class=\"msg msg-assistant\">"));
        assert!(html.contains("<header class=\"msg-head\""));
        assert!(html.contains("<span class=\"role\">Assistant</span>"));
        assert!(html.contains("<span class=\"dot\">&middot;</span>"));
    }

    #[test]
    fn render_html_highlights_rust_code_block() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("```rust\nfn main() {}\n```".to_owned()),
        })]));

        assert_eq!(
            html.matches("<pre class=\"hl\"><code class=\"syntect-code\">")
                .count(),
            1
        );
        assert!(!html.contains("hl-light"));
        assert!(!html.contains("hl-dark"));
        assert!(!html.contains("style="));
        assert!(html.contains("fn"));
    }

    #[test]
    fn render_html_highlights_long_single_line_code_and_frontend_wraps_it() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text(format!(
                "```rust\nconst URL: &str = \"{}\";\n```",
                "https://example.com/".repeat(24)
            )),
        })]));
        let markdown_view = include_str!("../../../src/lib/components/MarkdownView.svelte");

        assert!(html.contains("<pre class=\"hl\"><code class=\"syntect-code\">"));
        assert!(markdown_view.contains(".markdown :global(pre.hl)"));
        assert!(markdown_view.contains("white-space: pre-wrap;"));
        assert!(markdown_view.contains("word-break: break-word;"));
        assert!(markdown_view.contains("overflow-wrap: anywhere;"));
    }

    #[test]
    fn render_html_embeds_syntect_stylesheet() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("Hello".to_owned()),
        })]));

        assert_eq!(
            html.matches("<style data-ccsm-syntect=\"true\">").count(),
            1
        );
    }

    #[test]
    fn render_html_uses_spaced_prefixed_classes() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("```rust\nfn main() {}\n```".to_owned()),
        })]));

        assert!(html.contains("class=\"syntect-"));
    }

    #[test]
    fn render_html_skips_noise_messages() {
        let html = render_html(&session(vec![
            Message::FileHistorySnapshot(json!({ "type": "file-history-snapshot" })),
            Message::PermissionMode(json!({ "type": "permission-mode" })),
            Message::Summary(SummaryMessage {
                summary: "Already title".to_owned(),
                leaf_uuid: None,
            }),
        ]));

        assert!(!html.contains("file-history-snapshot"));
        assert!(!html.contains("permission-mode"));
        assert!(!html.contains("Already title"));
        assert!(!html.contains("<section class=\"msg"));
    }

    #[test]
    fn embedded_syntect_css_meets_contrast_threshold() {
        let html = render_html(&session(vec![Message::User(UserMessage {
            uuid: None,
            parent_uuid: None,
            session_id: None,
            cwd: None,
            git_branch: None,
            version: None,
            timestamp: None,
            content: UserContent::Text("```rust\nfn main() {}\n```".to_owned()),
        })]));
        let style = extract_style_block(&html).expect("style block present");
        let pairs = extract_color_pairs(style);
        let threshold = 3.0;
        let mut failures: Vec<(String, String, String, f32)> = Vec::new();

        for (selector, color, bg) in pairs {
            let ratio = crate::contrast::contrast_ratio(color, bg);
            if ratio < threshold {
                failures.push((selector, format_hex(color), format_hex(bg), ratio));
            }
        }

        assert!(failures.is_empty(), "low-contrast pairs: {failures:#?}");
    }

    fn extract_style_block(html: &str) -> Option<&str> {
        let start_marker = "<style data-ccsm-syntect=\"true\">";
        let start = html.find(start_marker)? + start_marker.len();
        let end = html[start..].find("</style>")?;
        Some(&html[start..start + end])
    }

    fn extract_color_pairs(style: &str) -> Vec<(String, [f32; 3], [f32; 3])> {
        let Some(media_start) = style.find("@media (prefers-color-scheme: dark)") else {
            return extract_color_pairs_for_css(style);
        };
        let mut pairs = extract_color_pairs_for_css(&style[..media_start]);

        if let Some(dark_open) = style[media_start..].find('{') {
            let dark_start = media_start + dark_open + 1;
            let dark_end = style.rfind('}').unwrap_or(style.len());
            pairs.extend(extract_color_pairs_for_css(&style[dark_start..dark_end]));
        }

        pairs
    }

    fn extract_color_pairs_for_css(style: &str) -> Vec<(String, [f32; 3], [f32; 3])> {
        let mut pairs = Vec::new();
        let mut default_bg = crate::contrast::parse_hex("#ffffff").unwrap();

        for rule in style.split('}') {
            let Some((selector, declarations)) = rule.split_once('{') else {
                continue;
            };
            let selector = selector.trim();
            let color = declaration_hex(declarations, "color");
            let background = declaration_hex(declarations, "background-color");

            if selector.trim().ends_with(".syntect-code") {
                if let Some(background) = background {
                    default_bg = background;
                }
            }

            match (color, background) {
                (Some(color), Some(background)) => {
                    pairs.push((selector.to_owned(), color, background));
                }
                (Some(color), None) => {
                    pairs.push((selector.to_owned(), color, default_bg));
                }
                _ => {}
            }
        }

        pairs
    }

    fn declaration_hex(declarations: &str, property: &str) -> Option<[f32; 3]> {
        declarations
            .split(';')
            .filter_map(|declaration| declaration.split_once(':'))
            .find_map(|(name, value)| {
                (name.trim() == property)
                    .then(|| value.trim())
                    .and_then(first_hex_color)
                    .and_then(crate::contrast::parse_hex)
            })
    }

    fn first_hex_color(value: &str) -> Option<&str> {
        let start = value.find('#')?;
        let color = value[start..]
            .split(|char: char| !char.is_ascii_hexdigit() && char != '#')
            .next()?;
        Some(color)
    }

    fn format_hex(rgb: [f32; 3]) -> String {
        let [r, g, b] = rgb.map(|channel| (channel * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}
