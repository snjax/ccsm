//! Headless parser for Claude Code session files.
#![deny(missing_docs)]

pub(crate) mod contrast;
pub mod discovery;
pub mod error;
pub mod message;
pub mod render;
pub mod role;
pub mod search;
pub mod session;

pub use discovery::{default_root, discover_projects, Project};
pub use error::{ParseError, Result};
pub use message::{
    AssistantMessage, ContentBlock, Message, RawLine, SummaryMessage, SystemMessage, UserContent,
    UserMessage,
};
pub use render::{render_html, render_html_parts, render_markdown, RenderedHtml};
pub use search::{MatchKind, SearchIndex, SessionMatch};
pub use session::{parse_session, parse_session_meta, Session, SessionMeta};

/// Returns the parser crate version.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
