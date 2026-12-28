use serde::{Deserialize, Serialize};

/// Streaming events emitted while the assistant answers.
///
/// The frontend listens to these events to update the chat UI live. Every run
/// ends with exactly one terminal event: `Done`, `Cancelled` or `Error`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AiEvent {
    /// A conversation was created for this message.
    ConversationCreated {
        conversation_id: String,
        title: String,
    },
    /// A chunk of assistant text (coalesced to roughly 30–50ms intervals).
    TextDelta { delta: String },
    /// The model requested a tool call; a tool card should show a spinner.
    ToolCallStarted {
        id: String,
        name: String,
        label: String,
    },
    /// The tool finished; `summary` is a short Arabic description for the card.
    ToolCallFinished {
        id: String,
        name: String,
        ok: bool,
        summary: String,
    },
    /// Terminal event on success.
    Done {
        conversation_id: String,
        message_id: String,
        content: String,
        /// True when the answer was produced without tools (context fallback).
        fallback: bool,
        tool_rounds: usize,
    },
    /// Terminal event when the user stopped generation.
    Cancelled {
        conversation_id: String,
        message_id: Option<String>,
        partial: String,
    },
    /// Terminal event on failure.
    Error { code: String, message: String },
}

/// Convenience constructor for a terminal error event.
pub fn error_event(err: &crate::error::AiError) -> AiEvent {
    AiEvent::Error {
        code: err.code().to_string(),
        message: err.to_string(),
    }
}
