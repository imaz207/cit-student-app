//! OpenAI-compatible provider client.
//!
//! Works with Token Harbor and any other service exposing
//! `POST {base}/chat/completions` and `GET {base}/models` (the de-facto
//! standard used by OpenAI, OpenRouter, Groq, Together, Ollama, LM Studio...).
//!
//! Streaming is parsed from Server-Sent Events (`text/event-stream`). Text
//! deltas are coalesced to ~40ms / 80 chars before being emitted. If a server
//! ignores `stream: true` and replies with a JSON completion, it is accepted
//! transparently.

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use url::Url;
use zeroize::Zeroize;

use crate::error::AiError;
use crate::events::AiEvent;

#[cfg(target_os = "android")]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Android)");
#[cfg(not(target_os = "android"))]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Windows)");
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Max time to wait for response headers.
const HEADERS_TIMEOUT: Duration = Duration::from_secs(90);
/// Max idle time between two stream chunks.
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
const TEXT_FLUSH_MS: u64 = 40;
const TEXT_FLUSH_CHARS: usize = 80;

/// Hard limits on provider responses (defence against a misbehaving server
/// exhausting memory). The API key is never forwarded through redirects.
const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
const MAX_JSON_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_MODELS_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_SSE_LINE_BYTES: usize = 1024 * 1024;
const MAX_SSE_TOTAL_BYTES: usize = 32 * 1024 * 1024;
const MAX_MODELS: usize = 1000;
const MAX_BASE_URL_CHARS: usize = 500;

/// Read a response body while enforcing a hard byte limit.
async fn read_text_limited(mut resp: Response, max: usize, label: &str) -> Result<String, AiError> {
    if let Some(len) = resp.content_length() {
        if len > max as u64 {
            return Err(AiError::Protocol(format!("{label} أكبر من الحد المسموح.")));
        }
    }
    let mut out: Vec<u8> = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| AiError::Network(e.to_string()))?
    {
        if out.len().saturating_add(chunk.len()) > max {
            return Err(AiError::Protocol(format!("{label} أكبر من الحد المسموح.")));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// A fully assembled tool call requested by the model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// Raw JSON arguments as emitted by the model (may be empty or invalid).
    pub arguments: String,
}

/// One assistant response (text + optional tool calls).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AssistantTurn {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: Option<String>,
}

/// Input for one chat completion request.
pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub messages: &'a [Value],
    pub tools: Option<&'a [Value]>,
    pub stream: bool,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

/// Result of a connection test.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCheck {
    pub ok: bool,
    pub models: Vec<String>,
    /// False when the gateway has no `/models` endpoint and we verified the
    /// key with a minimal chat completion instead.
    pub models_endpoint: bool,
    pub message: String,
}

/// Validate and canonicalize a user-supplied base URL.
///
/// - Must be absolute `https://` (plain `http://` is accepted only for
///   localhost, e.g. Ollama or tests).
/// - Trailing slashes and accidental `/chat/completions` or `/models` suffixes
///   are stripped so pasting the full endpoint still works.
/// - No query string or fragment allowed.
pub fn normalize_base_url(raw: &str) -> Result<String, AiError> {
    let mut s = raw.trim().trim_end_matches('/').to_string();
    if s.is_empty() {
        return Err(AiError::InvalidConfig(
            "أدخل عنوان خدمة المزوّد (Base URL).".into(),
        ));
    }
    if s.chars().count() > MAX_BASE_URL_CHARS {
        return Err(AiError::InvalidConfig(
            "عنوان الخدمة أطول من الحد المسموح.".into(),
        ));
    }
    for suffix in ["/chat/completions", "/models"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim_end_matches('/').to_string();
        }
    }
    let url = Url::parse(&s).map_err(|_| {
        AiError::InvalidConfig("عنوان الخدمة غير صالح. يجب أن يبدأ بـ https://".into())
    })?;
    let scheme = url.scheme();
    let host = url.host_str().unwrap_or("");
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if host.is_empty() {
        return Err(AiError::InvalidConfig(
            "عنوان الخدمة يجب أن يحتوي على اسم النطاق.".into(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AiError::InvalidConfig(
            "عنوان الخدمة يجب ألا يحتوي على اسم مستخدم أو كلمة مرور.".into(),
        ));
    }
    if scheme != "https" && !(scheme == "http" && is_local) {
        return Err(AiError::InvalidConfig(
            "يجب أن يكون عنوان الخدمة https:// (يُسمح بـ http للمضيف المحلي فقط).".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AiError::InvalidConfig(
            "عنوان الخدمة يجب ألا يحتوي على معاملات استعلام أو أجزاء إضافية.".into(),
        ));
    }
    Ok(s)
}

/// HTTP client for an OpenAI-compatible provider.
pub struct AiClient {
    http: Client,
    base_url: String,
    api_key: String,
}

impl AiClient {
    pub fn new(base_url: &str, api_key: &str) -> Result<Self, AiError> {
        let base_url = normalize_base_url(base_url)?;
        let key = api_key.trim();
        if key.is_empty() {
            return Err(AiError::NotConfigured);
        }
        if key.len() > 4096 || key.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(AiError::InvalidConfig(
                "مفتاح API غير صالح. الصق المفتاح كما هو دون مسافات أو أسطر إضافية.".into(),
            ));
        }
        let http = Client::builder()
            // Never forward the API key through redirects.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|e| AiError::Network(e.to_string()))?;
        Ok(Self {
            http,
            base_url,
            api_key: key.to_string(),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base_url, path)
    }

    // The API key lives in memory only for the lifetime of the client and is
    // wiped when the client is dropped.

    async fn send_with_timeout(
        &self,
        fut: impl std::future::Future<Output = Result<Response, reqwest::Error>>,
        timeout: Duration,
    ) -> Result<Response, AiError> {
        match tokio::time::timeout(timeout, fut).await {
            Err(_) => Err(AiError::Network(
                "انتهت مهلة انتظار الرد من مزوّد الذكاء الاصطناعي.".into(),
            )),
            Ok(Err(e)) => Err(AiError::Network(e.to_string())),
            Ok(Ok(resp)) => Ok(resp),
        }
    }

    async fn map_error(resp: Response) -> AiError {
        let status = resp.status().as_u16();
        let text = read_text_limited(resp, MAX_ERROR_BODY_BYTES, "رسالة الخطأ من المزوّد")
            .await
            .unwrap_or_default();
        let msg = extract_error_message(&text);
        match status {
            401 | 403 => AiError::Unauthorized,
            429 => AiError::RateLimited,
            404 => {
                if msg.to_ascii_lowercase().contains("model") {
                    AiError::ModelNotFound(msg)
                } else {
                    AiError::Http {
                        status,
                        message: msg,
                    }
                }
            }
            400 | 422 => AiError::BadRequest(msg),
            _ => AiError::Http {
                status,
                message: msg,
            },
        }
    }

    /// `GET {base}/models` -> sorted list of model ids.
    pub async fn list_models(&self) -> Result<Vec<String>, AiError> {
        let resp = self
            .send_with_timeout(
                self.http
                    .get(self.url("models"))
                    .bearer_auth(&self.api_key)
                    .header(ACCEPT, "application/json")
                    .send(),
                HEADERS_TIMEOUT,
            )
            .await?;
        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }
        let text = read_text_limited(resp, MAX_MODELS_BODY_BYTES, "قائمة الموديلات").await?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| AiError::Protocol(format!("قائمة الموديلات غير صالحة: {e}")))?;
        let mut models: Vec<String> = Vec::new();
        let array = value
            .get("data")
            .and_then(Value::as_array)
            .or_else(|| value.get("models").and_then(Value::as_array))
            .or_else(|| value.as_array());
        if let Some(array) = array {
            for item in array {
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .or_else(|| item.get("name").and_then(Value::as_str))
                    .or_else(|| item.as_str());
                if let Some(id) = id {
                    let id = id.trim();
                    if !id.is_empty() {
                        models.push(id.to_string());
                    }
                }
            }
        }
        models.sort();
        models.dedup();
        models.truncate(MAX_MODELS);
        Ok(models)
    }

    /// Verify that the base URL and API key work. Uses `/models` when
    /// available, otherwise a minimal chat completion.
    pub async fn check(&self, model: &str) -> Result<ConnectionCheck, AiError> {
        match self.list_models().await {
            Ok(models) => Ok(ConnectionCheck {
                ok: true,
                models,
                models_endpoint: true,
                message: "تم الاتصال بالمزوّد بنجاح.".into(),
            }),
            Err(AiError::Http { status, .. }) if status == 404 || status == 405 => {
                let m = if model.trim().is_empty() {
                    "gpt-4o-mini"
                } else {
                    model.trim()
                };
                let body = json!({
                    "model": m,
                    "messages": [{"role": "user", "content": "ping"}],
                    "max_tokens": 1,
                    "stream": false
                });
                let resp = self
                    .send_with_timeout(
                        self.http
                            .post(self.url("chat/completions"))
                            .bearer_auth(&self.api_key)
                            .header(ACCEPT, "application/json")
                            .json(&body)
                            .send(),
                        HEADERS_TIMEOUT,
                    )
                    .await?;
                if resp.status().is_success() {
                    Ok(ConnectionCheck {
                        ok: true,
                        models: Vec::new(),
                        models_endpoint: false,
                        message: "تم الاتصال بالمزوّد بنجاح (الخدمة لا توفّر قائمة موديلات).".into(),
                    })
                } else {
                    Err(Self::map_error(resp).await)
                }
            }
            Err(e) => Err(e),
        }
    }

    fn request_body(&self, req: &ChatRequest<'_>) -> Value {
        let mut body = json!({
            "model": req.model,
            "messages": req.messages,
            "stream": req.stream,
        });
        if let Some(tools) = req.tools {
            if !tools.is_empty() {
                body["tools"] = json!(tools);
                body["tool_choice"] = json!("auto");
            }
        }
        if let Some(max_tokens) = req.max_tokens {
            body["max_tokens"] = json!(max_tokens);
        }
        if let Some(temperature) = req.temperature {
            body["temperature"] = json!(temperature);
        }
        body
    }

    /// Send a chat completion request and stream the answer.
    ///
    /// Text deltas are sent on `tx` as [`AiEvent::TextDelta`]; tool calls are
    /// returned once assembled. The caller is responsible for emitting tool
    /// events.
    pub async fn chat_stream(
        &self,
        req: &ChatRequest<'_>,
        tx: Option<UnboundedSender<AiEvent>>,
        cancel: &CancellationToken,
    ) -> Result<AssistantTurn, AiError> {
        let tx_ref = tx.as_ref();
        let body = self.request_body(req);
        let accept = if req.stream {
            "text/event-stream, application/json"
        } else {
            "application/json"
        };
        let fut = self
            .http
            .post(self.url("chat/completions"))
            .bearer_auth(&self.api_key)
            .header(ACCEPT, accept)
            .json(&body)
            .send();
        let resp = tokio::select! {
            _ = cancel.cancelled() => return Err(AiError::Cancelled),
            r = self.send_with_timeout(fut, HEADERS_TIMEOUT) => r?,
        };
        if !resp.status().is_success() {
            return Err(Self::map_error(resp).await);
        }

        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if !req.stream || !content_type.contains("text/event-stream") {
            let text = match tokio::time::timeout(
                STREAM_IDLE_TIMEOUT,
                read_text_limited(resp, MAX_JSON_BODY_BYTES, "استجابة المزوّد"),
            )
            .await
            {
                Err(_) => return Err(AiError::Network("انتهت مهلة انتظار استجابة المزوّد.".into())),
                Ok(r) => r?,
            };
            if content_type.contains("text/event-stream") || text.trim_start().starts_with("data:")
            {
                return self.parse_sse_body(&text, tx_ref);
            }
            return self.parse_json_completion(&text, tx_ref);
        }

        // True SSE streaming. Work on raw bytes and split on `\n` so that
        // multi-byte UTF-8 characters (Arabic) split across network chunks are
        // reassembled correctly before decoding.
        let mut acc = StreamAccumulator::new();
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        let mut total: usize = 0;
        let mut done = false;

        while !done {
            let next = tokio::select! {
                _ = cancel.cancelled() => {
                    acc.flush(tx_ref, true);
                    return Err(AiError::Cancelled);
                }
                n = tokio::time::timeout(STREAM_IDLE_TIMEOUT, stream.next()) => match n {
                    Err(_) => return Err(AiError::Network("انتهت مهلة انتظار استجابة المزوّد.".into())),
                    Ok(n) => n,
                },
            };
            let Some(chunk) = next else { break };
            let chunk = chunk.map_err(|e| AiError::Network(e.to_string()))?;
            total = total.saturating_add(chunk.len());
            if total > MAX_SSE_TOTAL_BYTES {
                return Err(AiError::Protocol(
                    "استجابة المزوّد أكبر من الحد المسموح.".into(),
                ));
            }
            buf.extend_from_slice(&chunk);

            while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line_bytes);
                let line = line.trim_end_matches('\n').trim_end_matches('\r');
                if let Some(stop) = acc.handle_sse_line(line, tx_ref)? {
                    if stop {
                        done = true;
                        break;
                    }
                }
            }
            if buf.len() > MAX_SSE_LINE_BYTES {
                return Err(AiError::Protocol(
                    "سطر استجابة المزوّد أطول من الحد المسموح.".into(),
                ));
            }
        }
        // Leftover without trailing newline.
        if !done && !buf.is_empty() {
            let line = String::from_utf8_lossy(&buf);
            if !line.trim().is_empty() {
                acc.handle_sse_line(line.trim(), tx_ref)?;
            }
        }
        Ok(acc.finish(tx_ref))
    }

    /// Parse an SSE body delivered as a plain string (non-streaming content
    /// type or `stream: false`).
    fn parse_sse_body(
        &self,
        text: &str,
        tx: Option<&UnboundedSender<AiEvent>>,
    ) -> Result<AssistantTurn, AiError> {
        let mut acc = StreamAccumulator::new();
        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches('\r');
            if let Some(stop) = acc.handle_sse_line(line, tx)? {
                if stop {
                    break;
                }
            }
        }
        Ok(acc.finish(tx))
    }

    fn parse_json_completion(
        &self,
        text: &str,
        tx: Option<&UnboundedSender<AiEvent>>,
    ) -> Result<AssistantTurn, AiError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|e| AiError::Protocol(format!("استجابة المزوّد غير صالحة: {e}")))?;
        if let Some(err) = value.get("error") {
            let msg = error_value_text(err);
            return Err(AiError::BadRequest(if msg.is_empty() {
                "خطأ غير معروف من المزوّد.".into()
            } else {
                msg
            }));
        }
        let choice = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .ok_or_else(|| AiError::Protocol("استجابة المزوّد لا تحتوي على أي اختيار.".into()))?;
        let message = choice.get("message").cloned().unwrap_or(Value::Null);
        let content = message
            .get("content")
            .and_then(extract_text_value)
            .unwrap_or_default();
        if !content.is_empty() {
            if let Some(tx) = tx {
                let _ = tx.send(AiEvent::TextDelta {
                    delta: content.clone(),
                });
            }
        }
        let mut tool_calls = Vec::new();
        if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
            for (i, tc) in calls.iter().enumerate() {
                let name = tc
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                let args = match tc.pointer("/function/arguments") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Null) | None => "{}".to_string(),
                    Some(other) => other.to_string(),
                };
                let id = tc
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("call_{i}"));
                tool_calls.push(ToolCall {
                    id,
                    name: name.to_string(),
                    arguments: args,
                });
            }
        }
        let finish_reason = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(AssistantTurn {
            content,
            tool_calls,
            finish_reason,
        })
    }
}

impl Drop for AiClient {
    fn drop(&mut self) {
        self.api_key.zeroize();
    }
}

// --------------------------------------------------------------- SSE state

#[derive(Debug, Default)]
struct PartialTool {
    id: String,
    name: String,
    arguments: String,
}

struct StreamAccumulator {
    content: String,
    pending: String,
    tool_calls: Vec<PartialTool>,
    finish_reason: Option<String>,
    last_flush: Instant,
}

impl StreamAccumulator {
    fn new() -> Self {
        Self {
            content: String::new(),
            pending: String::new(),
            tool_calls: Vec::new(),
            finish_reason: None,
            last_flush: Instant::now(),
        }
    }

    /// Process one SSE line. Returns `Ok(Some(true))` on `[DONE]`.
    fn handle_sse_line(
        &mut self,
        line: &str,
        tx: Option<&UnboundedSender<AiEvent>>,
    ) -> Result<Option<bool>, AiError> {
        let line = line.trim_end_matches('\r');
        let Some(rest) = line.strip_prefix("data:") else {
            // Comments (`:`), `event:`, `id:`, `retry:` and blank lines.
            return Ok(None);
        };
        let data = rest.trim();
        if data.is_empty() {
            return Ok(None);
        }
        if data == "[DONE]" {
            return Ok(Some(true));
        }
        let chunk: StreamChunk = serde_json::from_str(data)
            .map_err(|e| AiError::Protocol(format!("تعذر تحليل تدفق المزوّد: {e}")))?;
        if let Some(err) = chunk.error {
            let msg = error_value_text(&Value::Object(err));
            return Err(AiError::BadRequest(if msg.is_empty() {
                "خطأ غير معروف من المزوّد.".into()
            } else {
                msg
            }));
        }
        if let Some(choices) = chunk.choices {
            for choice in choices {
                if let Some(fr) = choice.finish_reason {
                    if !fr.is_empty() {
                        self.finish_reason = Some(fr);
                    }
                }
                if let Some(delta) = choice.delta {
                    if let Some(text) = delta.content.as_ref().and_then(extract_text_value) {
                        if !text.is_empty() {
                            self.content.push_str(&text);
                            self.pending.push_str(&text);
                        }
                    }
                    if let Some(calls) = delta.tool_calls {
                        for tc in calls {
                            merge_tool_delta(&mut self.tool_calls, tc);
                        }
                    }
                }
            }
        }
        self.flush(tx, false);
        Ok(Some(false))
    }

    fn flush(&mut self, tx: Option<&UnboundedSender<AiEvent>>, force: bool) {
        if self.pending.is_empty() {
            return;
        }
        let elapsed = self.last_flush.elapsed();
        let enough = self.pending.chars().count() >= TEXT_FLUSH_CHARS
            || elapsed >= Duration::from_millis(TEXT_FLUSH_MS);
        if force || enough {
            if let Some(tx) = tx {
                let delta = std::mem::take(&mut self.pending);
                let _ = tx.send(AiEvent::TextDelta { delta });
            } else {
                self.pending.clear();
            }
            self.last_flush = Instant::now();
        }
    }

    fn finish(mut self, tx: Option<&UnboundedSender<AiEvent>>) -> AssistantTurn {
        self.flush(tx, true);
        let tool_calls = self
            .tool_calls
            .into_iter()
            .enumerate()
            .filter(|(_, t)| !t.name.is_empty())
            .map(|(i, t)| ToolCall {
                id: if t.id.is_empty() {
                    format!("call_{i}")
                } else {
                    t.id
                },
                name: t.name,
                arguments: if t.arguments.trim().is_empty() {
                    "{}".to_string()
                } else {
                    t.arguments
                },
            })
            .collect();
        AssistantTurn {
            content: self.content,
            tool_calls,
            finish_reason: self.finish_reason,
        }
    }
}

fn merge_tool_delta(acc: &mut Vec<PartialTool>, delta: ToolCallDelta) {
    let idx = match delta.index {
        Some(i) => i,
        None => acc.len().saturating_sub(1),
    };
    while acc.len() <= idx {
        acc.push(PartialTool::default());
    }
    let slot = &mut acc[idx];
    if let Some(id) = delta.id {
        if !id.is_empty() {
            slot.id = id;
        }
    }
    if let Some(function) = delta.function {
        if let Some(name) = function.name {
            if !name.is_empty() && slot.name.is_empty() {
                slot.name = name;
            }
        }
        if let Some(args) = function.arguments {
            slot.arguments.push_str(&args);
        }
    }
}

// ------------------------------------------------------ response extraction

/// Extract plain text from an OpenAI `content` value which may be a string or
/// an array of content parts.
fn extract_text_value(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Array(parts) => {
            let mut out = String::new();
            for part in parts {
                match part {
                    Value::String(s) => out.push_str(s),
                    Value::Object(_) => {
                        if let Some(t) = part.get("text").and_then(Value::as_str) {
                            out.push_str(t);
                        }
                    }
                    _ => {}
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn error_value_text(err: &Value) -> String {
    match err {
        Value::String(s) => truncate_for_display(s),
        Value::Object(map) => {
            if let Some(msg) = map.get("message").and_then(Value::as_str) {
                truncate_for_display(msg)
            } else if let Some(code) = map.get("code").and_then(Value::as_str) {
                truncate_for_display(code)
            } else {
                truncate_for_display(&Value::Object(map.clone()).to_string())
            }
        }
        other => truncate_for_display(&other.to_string()),
    }
}

fn truncate_for_display(s: &str) -> String {
    let s = s.trim();
    let mut out: String = s.chars().take(400).collect();
    if s.chars().count() > 400 {
        out.push('…');
    }
    out
}

fn extract_error_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "استجابة فارغة من المزوّد.".to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(err) = value.get("error") {
            let msg = error_value_text(err);
            if !msg.is_empty() {
                return msg;
            }
        }
        if let Some(msg) = value.get("message").and_then(Value::as_str) {
            return truncate_for_display(msg);
        }
        if let Some(detail) = value.get("detail").and_then(Value::as_str) {
            return truncate_for_display(detail);
        }
    }
    truncate_for_display(trimmed)
}

// ------------------------------------------------------ serde wire structs

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Option<Vec<StreamChoice>>,
    #[serde(default)]
    error: Option<serde_json::Map<String, Value>>,
}

#[derive(Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: Option<StreamDelta>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<Value>,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCallDelta>>,
}

#[derive(Deserialize)]
struct ToolCallDelta {
    #[serde(default)]
    index: Option<usize>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<FunctionDelta>,
}

#[derive(Deserialize)]
struct FunctionDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_validation() {
        assert_eq!(
            normalize_base_url("https://api.example.com/v1/").unwrap(),
            "https://api.example.com/v1"
        );
        assert_eq!(
            normalize_base_url("https://api.example.com/v1/chat/completions").unwrap(),
            "https://api.example.com/v1"
        );
        assert_eq!(
            normalize_base_url(" http://127.0.0.1:8080/v1 ").unwrap(),
            "http://127.0.0.1:8080/v1"
        );
        assert_eq!(
            normalize_base_url("http://localhost:11434/v1").unwrap(),
            "http://localhost:11434/v1"
        );
        // http to a remote host is rejected (API key would travel in clear).
        assert!(normalize_base_url("http://api.example.com/v1").is_err());
        assert!(normalize_base_url("ftp://example.com").is_err());
        assert!(normalize_base_url("").is_err());
        assert!(normalize_base_url("not a url").is_err());
        assert!(normalize_base_url("https://api.example.com/v1?key=abc").is_err());
        // A suffix without /v1 keeps whatever the user gave.
        assert_eq!(
            normalize_base_url("https://gateway.example.com/openai/v1/models").unwrap(),
            "https://gateway.example.com/openai/v1"
        );
    }

    #[test]
    fn sse_accumulator_merges_content_and_tool_calls() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut acc = StreamAccumulator::new();
        let lines = [
            r#"data: {"choices":[{"delta":{"role":"assistant","content":"مرح"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"باً"}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"get_exams","arguments":"{\"x\":"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"1}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
            "data: [DONE]",
        ];
        for line in lines {
            let stop = acc.handle_sse_line(line, Some(&tx)).unwrap();
            if stop == Some(true) {
                break;
            }
        }
        let turn = acc.finish(Some(&tx));
        assert_eq!(turn.content, "مرحباً");
        assert_eq!(turn.finish_reason.as_deref(), Some("tool_calls"));
        assert_eq!(turn.tool_calls.len(), 1);
        assert_eq!(turn.tool_calls[0].id, "call_a");
        assert_eq!(turn.tool_calls[0].name, "get_exams");
        assert_eq!(turn.tool_calls[0].arguments, r#"{"x":1}"#);
        // All text flushed to the channel.
        let mut text = String::new();
        while let Ok(ev) = rx.try_recv() {
            if let AiEvent::TextDelta { delta } = ev {
                text.push_str(&delta);
            }
        }
        assert_eq!(text, "مرحباً");
    }

    #[test]
    fn sse_comments_and_error_events() {
        let mut acc = StreamAccumulator::new();
        assert_eq!(acc.handle_sse_line(": keepalive", None).unwrap(), None);
        assert_eq!(acc.handle_sse_line("", None).unwrap(), None);
        let err = acc
            .handle_sse_line(r#"data: {"error":{"message":"quota exceeded"}}"#, None)
            .unwrap_err();
        assert!(matches!(err, AiError::BadRequest(m) if m.contains("quota")));
    }

    #[test]
    fn extracts_text_from_content_parts() {
        let v = json!([{"type": "text", "text": "أ"}, {"type": "text", "text": "ب"}]);
        assert_eq!(extract_text_value(&v).as_deref(), Some("أب"));
        assert_eq!(extract_text_value(&json!("x")).as_deref(), Some("x"));
        assert_eq!(extract_text_value(&Value::Null), None);
    }
}
