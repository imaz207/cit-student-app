//! AI assistant core: OpenAI-compatible providers, streaming, tool calling,
//! redacted context building and chat persistence.
//!
//! The desktop app and the CLI both drive the assistant through
//! [`AssistantService`]: settings and conversations live in the shared SQLite
//! store, the API key lives in the OS secret store, and each turn streams
//! [`AiEvent`]s while [`ToolEngine`] answers questions from the local portal
//! cache.

pub mod agent;
pub mod assistant;
pub mod context;
pub mod error;
pub mod events;
pub mod provider;
pub mod settings;
pub mod tools;

pub use assistant::{AssistantService, RunRequest};
pub use error::AiError;
pub use events::AiEvent;
pub use provider::{AiClient, AssistantTurn, ChatRequest, ConnectionCheck, ToolCall};
pub use settings::{AiSettings, ProviderPreset, ToolMode};
pub use tools::{SyncToolOutcome, ToolBackend, ToolEngine, ToolOutput};
