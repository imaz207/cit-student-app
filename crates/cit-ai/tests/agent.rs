//! End-to-end assistant turn tests against a fake OpenAI-compatible provider
//! (wiremock) with real cached portal fixtures and a SQLite store.

mod common;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use cit_ai::events::AiEvent;
use cit_ai::settings::{AiSettings, ToolMode};
use cit_ai::{AssistantService, RunRequest};

use common::{cached_from_fixtures, test_env, RecordingBackend, TestEnv};

const CHAT_PATH: &str = "/v1/chat/completions";

struct Rig {
    env: TestEnv,
    server: MockServer,
    service: AssistantService,
    backend: Arc<RecordingBackend>,
    account_id: String,
}

async fn make_rig() -> Rig {
    let server = MockServer::start().await;
    let env = test_env();
    let now = cit_core::now_unix();
    env.store
        .upsert_account(&cit_core::store::AccountRecord {
            account_id: "acc_test".to_string(),
            student_id: "999999999".to_string(),
            display_name: "طالب تجريبي".to_string(),
            department: Some("قسم".to_string()),
            term: Some("فصل".to_string()),
            created_at: now,
            last_used_at: now,
        })
        .unwrap();
    let service = AssistantService::new(env.store.clone(), env.secrets.clone());
    let settings = AiSettings {
        provider_id: "test-provider".to_string(),
        base_url: format!("{}/v1", server.uri()),
        model: "test-model".to_string(),
        ..Default::default()
    };
    service.save_settings(&settings).unwrap();
    service
        .save_api_key(&settings.provider_id, "sk-test")
        .unwrap();
    let backend = Arc::new(RecordingBackend::new(cached_from_fixtures()));
    Rig {
        env,
        server,
        service,
        backend,
        account_id: "acc_test".to_string(),
    }
}

fn sse_text(text: &str) -> String {
    let first = json!({"choices": [{"delta": {"role": "assistant", "content": text}}]});
    let done = json!({"choices": [{"delta": {}, "finish_reason": "stop"}]});
    format!("data: {first}\n\ndata: {done}\n\ndata: [DONE]\n\n")
}

fn sse_tool_call(call_id: &str, name: &str, arguments: &str) -> String {
    // Split arguments across two deltas (on a char boundary) to exercise accumulation.
    let chars: Vec<char> = arguments.chars().collect();
    let mid = chars.len() / 2;
    let a: String = chars[..mid].iter().collect();
    let b: String = chars[mid..].iter().collect();
    let (a, b) = (a.as_str(), b.as_str());
    let start = json!({"choices": [{"delta": {"role": "assistant", "tool_calls": [{
        "index": 0, "id": call_id, "type": "function",
        "function": {"name": name, "arguments": ""}
    }]}}]});
    let part1 = json!({"choices": [{"delta": {"tool_calls": [{
        "index": 0, "function": {"arguments": a}
    }]}}]});
    let part2 = json!({"choices": [{"delta": {"tool_calls": [{
        "index": 0, "function": {"arguments": b}
    }]}}]});
    let done = json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]});
    format!("data: {start}\n\ndata: {part1}\n\ndata: {part2}\n\ndata: {done}\n\ndata: [DONE]\n\n")
}

async fn mock_sse(server: &MockServer, body: String) {
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(body),
        )
        .mount(server)
        .await;
}

fn request_json(req: &Request) -> Value {
    serde_json::from_slice(&req.body).expect("request body is JSON")
}

async fn run_turn(
    rig: &Rig,
    conversation_id: Option<String>,
    text: &str,
) -> (Vec<AiEvent>, Option<String>) {
    let (tx, mut rx) = unbounded_channel();
    rig.service
        .run_turn(RunRequest {
            account_id: rig.account_id.clone(),
            conversation_id,
            text: text.to_string(),
            backend: rig.backend.clone(),
            tx,
            cancel: CancellationToken::new(),
        })
        .await;
    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    let conv_id = events.iter().find_map(|e| match e {
        AiEvent::ConversationCreated {
            conversation_id, ..
        }
        | AiEvent::Done {
            conversation_id, ..
        }
        | AiEvent::Cancelled {
            conversation_id, ..
        } => Some(conversation_id.clone()),
        _ => None,
    });
    (events, conv_id)
}

fn text_of(events: &[AiEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            AiEvent::TextDelta { delta } => Some(delta.as_str()),
            _ => None,
        })
        .collect()
}

fn terminal(events: &[AiEvent]) -> &AiEvent {
    events
        .iter()
        .rev()
        .find(|e| {
            matches!(
                e,
                AiEvent::Done { .. } | AiEvent::Cancelled { .. } | AiEvent::Error { .. }
            )
        })
        .expect("a terminal event")
}

#[tokio::test]
async fn tool_call_round_trip_streams_and_persists() {
    let rig = make_rig().await;
    // Second request (history now contains the tool result) -> final answer.
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("أقرب امتحان هو رياضة 1 بتاريخ 2027-01-02.")),
        )
        .expect(1)
        .mount(&rig.server)
        .await;
    // First request -> ask for the exams tool.
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call("call_exams", "get_exams", "{}")),
        )
        .expect(1)
        .mount(&rig.server)
        .await;

    let (events, conv_id) = run_turn(&rig, None, "متى أقرب امتحان؟").await;
    let conv_id = conv_id.expect("conversation id");

    // Event sequence.
    assert!(matches!(
        &events[0],
        AiEvent::ConversationCreated { title, .. } if title == "متى أقرب امتحان؟"
    ));
    let started = events
        .iter()
        .find(|e| matches!(e, AiEvent::ToolCallStarted { .. }))
        .unwrap();
    assert!(matches!(
        started,
        AiEvent::ToolCallStarted { id, name, label }
            if id == "call_exams" && name == "get_exams" && label == "جدول الامتحانات"
    ));
    let finished = events
        .iter()
        .find(|e| matches!(e, AiEvent::ToolCallFinished { .. }))
        .unwrap();
    assert!(matches!(
        finished,
        AiEvent::ToolCallFinished { id, name, ok, summary }
            if id == "call_exams" && name == "get_exams" && *ok && summary.contains("6 مواعيد")
    ));
    let final_text = "أقرب امتحان هو رياضة 1 بتاريخ 2027-01-02.";
    assert_eq!(text_of(&events), final_text);
    match terminal(&events) {
        AiEvent::Done {
            conversation_id,
            content,
            fallback,
            tool_rounds,
            ..
        } => {
            assert_eq!(conversation_id, &conv_id);
            assert_eq!(content, final_text);
            assert!(!*fallback);
            assert_eq!(*tool_rounds, 1);
        }
        other => panic!("expected Done, got {other:?}"),
    }
    // Done must be the last event.
    assert!(matches!(events.last(), Some(AiEvent::Done { .. })));

    // Provider requests: first offered tools, second carried the tool result.
    let requests = rig.server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let first = request_json(&requests[0]);
    assert_eq!(first["model"], "test-model");
    assert_eq!(first["stream"], true);
    assert_eq!(first["tools"].as_array().unwrap().len(), 15);
    assert_eq!(first["messages"][0]["role"], "system");
    assert_eq!(first["messages"][1]["role"], "user");
    assert_eq!(first["messages"][1]["content"], "متى أقرب امتحان؟");
    let first_text = first.to_string();
    assert!(!first_text.contains("طالب تجريبي"));
    assert!(!first_text.contains("999999999"));

    let second = request_json(&requests[1]);
    let msgs = second["messages"].as_array().unwrap();
    let asst = msgs
        .iter()
        .find(|m| m["role"] == "assistant" && m.get("tool_calls").is_some())
        .expect("assistant tool call message");
    assert_eq!(asst["tool_calls"][0]["id"], "call_exams");
    assert_eq!(asst["tool_calls"][0]["function"]["name"], "get_exams");
    assert_eq!(asst["tool_calls"][0]["function"]["arguments"], "{}");
    let tool_msg = msgs
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool message");
    assert_eq!(tool_msg["tool_call_id"], "call_exams");
    let tool_data: Value = serde_json::from_str(tool_msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(tool_data["ok"], true);
    assert_eq!(tool_data["count"], 6);
    assert_eq!(tool_data["exams"][0]["dateRaw"], "02/01/2027");
    assert!(!tool_msg["content"]
        .as_str()
        .unwrap()
        .contains("طالب تجريبي"));

    // Persistence: rows, metadata, conversation list.
    let convs = rig.service.list_conversations(&rig.account_id).unwrap();
    assert_eq!(convs.len(), 1);
    assert_eq!(convs[0].id, conv_id);
    assert_eq!(convs[0].title, "متى أقرب امتحان؟");

    let rows = rig.service.messages(&conv_id).unwrap();
    let roles: Vec<&str> = rows.iter().map(|r| r.role.as_str()).collect();
    assert_eq!(roles, vec!["user", "assistant", "tool", "assistant"]);
    assert_eq!(rows[0].content, "متى أقرب امتحان؟");
    let assistant_calls: Value =
        serde_json::from_str(rows[1].meta_json.as_deref().unwrap()).unwrap();
    assert_eq!(assistant_calls["toolCalls"][0]["id"], "call_exams");
    assert_eq!(assistant_calls["toolCalls"][0]["name"], "get_exams");
    assert_eq!(rows[2].name.as_deref(), Some("get_exams"));
    assert_eq!(rows[2].tool_call_id.as_deref(), Some("call_exams"));
    let tool_meta: Value = serde_json::from_str(rows[2].meta_json.as_deref().unwrap()).unwrap();
    assert_eq!(tool_meta["ok"], true);
    assert_eq!(tool_meta["args"], json!({}));
    assert_eq!(rows[3].content, final_text);
    let answer_meta: Value = serde_json::from_str(rows[3].meta_json.as_deref().unwrap()).unwrap();
    assert_eq!(answer_meta["model"], "test-model");
    assert_eq!(answer_meta["fallback"], false);
    assert_eq!(answer_meta["toolRounds"], 1);

    // Learned capability persisted in settings.
    assert_eq!(rig.service.settings().supports_tools, Some(true));
}

#[tokio::test]
async fn follow_up_turn_reuses_conversation_history() {
    let rig = make_rig().await;
    // Register the follow-up (more specific) mock first: wiremock resolves
    // equal-priority matches in registration order.
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("سؤال ثاني"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("الرد الثاني")),
        )
        .mount(&rig.server)
        .await;
    mock_sse(&rig.server, sse_text("الرد الأول")).await;
    let (_, conv_id) = run_turn(&rig, None, "سؤال أول").await;
    let conv_id = conv_id.unwrap();

    let (events, same_id) = run_turn(&rig, Some(conv_id.clone()), "سؤال ثاني").await;
    assert_eq!(same_id.as_deref(), Some(conv_id.as_str()));
    // Existing conversations don't emit ConversationCreated.
    assert!(!events
        .iter()
        .any(|e| matches!(e, AiEvent::ConversationCreated { .. })));
    assert!(matches!(terminal(&events), AiEvent::Done { content, .. } if content == "الرد الثاني"));

    let requests = rig.server.received_requests().await.unwrap();
    let last = request_json(requests.last().unwrap());
    let msgs = last["messages"].as_array().unwrap();
    let roles: Vec<&str> = msgs.iter().map(|m| m["role"].as_str().unwrap()).collect();
    assert_eq!(roles, vec!["system", "user", "assistant", "user"]);
    assert_eq!(msgs[1]["content"], "سؤال أول");
    assert_eq!(msgs[2]["content"], "الرد الأول");
    assert_eq!(msgs[3]["content"], "سؤال ثاني");

    let rows = rig.service.messages(&conv_id).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rig.service
            .list_conversations(&rig.account_id)
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn tool_rejection_falls_back_to_context_mode_and_is_remembered() {
    let rig = make_rig().await;
    // Any request that offers tools gets a 400 from this provider.
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"tools\":"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"message": "tools are not supported by this model"}
        })))
        .mount(&rig.server)
        .await;
    // Requests without tools succeed.
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("إجابة من ملف البيانات")),
        )
        .mount(&rig.server)
        .await;

    let (events, conv_id) = run_turn(&rig, None, "لخص وضعي").await;
    assert!(conv_id.is_some());
    match terminal(&events) {
        AiEvent::Done {
            content,
            fallback,
            tool_rounds,
            ..
        } => {
            assert_eq!(content, "إجابة من ملف البيانات");
            assert!(*fallback);
            assert_eq!(*tool_rounds, 0);
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(text_of(&events), "إجابة من ملف البيانات");

    // Two requests: tools rejected, then context-only retry.
    let requests = rig.server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let first = request_json(&requests[0]);
    assert!(first.get("tools").is_some());
    let second = request_json(&requests[1]);
    assert!(second.get("tools").is_none());
    let msgs = second["messages"].as_array().unwrap();
    assert_eq!(msgs[0]["role"], "system");
    assert_eq!(msgs[1]["role"], "system");
    let data_block = msgs[1]["content"].as_str().unwrap();
    assert!(data_block.contains("```json"));
    assert!(data_block.contains("\"timetable\""));
    assert!(data_block.contains("\"exams\""));
    assert!(data_block.contains("2027-01-02"));
    assert!(
        data_block.len() < 31_000,
        "fallback context too big: {}",
        data_block.len()
    );
    // Redaction on by default.
    assert!(!data_block.contains("طالب تجريبي"));
    assert!(!data_block.contains("999999999"));
    assert!(!data_block.contains("student@example.com"));
    // System prompt switched to fallback instructions.
    assert!(msgs[0]["content"]
        .as_str()
        .unwrap()
        .contains("بيانات الطالب"));

    assert_eq!(rig.service.settings().supports_tools, Some(false));

    // Next turn/new conversation goes straight to fallback: exactly one new request.
    let (events2, _) = run_turn(&rig, None, "سؤال ثاني").await;
    assert!(matches!(
        terminal(&events2),
        AiEvent::Done { fallback: true, .. }
    ));
    let requests = rig.server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    let third = request_json(&requests[2]);
    assert!(third.get("tools").is_none());
}

#[tokio::test]
async fn tool_mode_on_does_not_fall_back_and_off_always_uses_context() {
    let rig = make_rig().await;
    let mut settings = rig.service.settings();
    settings.tool_mode = ToolMode::On;
    rig.service.save_settings(&settings).unwrap();

    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"message": "tool_choice is not supported"}
        })))
        .mount(&rig.server)
        .await;

    let (events, conv_id) = run_turn(&rig, None, "سؤال").await;
    assert!(conv_id.is_some());
    match terminal(&events) {
        AiEvent::Error { code, message } => {
            assert_eq!(code, "bad_request");
            assert!(message.contains("tool_choice"));
        }
        other => panic!("expected Error, got {other:?}"),
    }
    // Only one request: no silent fallback in On mode.
    assert_eq!(rig.server.received_requests().await.unwrap().len(), 1);
    assert_eq!(rig.service.settings().supports_tools, None);
    // The user message is kept so the UI can show it; no assistant row.
    let rows = rig.service.messages(conv_id.as_ref().unwrap()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].role, "user");

    // Switch to Off: no tools are sent at all and fallback context is used.
    let rig2 = make_rig().await;
    let mut settings = rig2.service.settings();
    settings.tool_mode = ToolMode::Off;
    rig2.service.save_settings(&settings).unwrap();
    mock_sse(&rig2.server, sse_text("إجابة مباشرة")).await;
    let (events, _) = run_turn(&rig2, None, "سؤال مباشر").await;
    match terminal(&events) {
        AiEvent::Done {
            fallback, content, ..
        } => {
            assert!(*fallback);
            assert_eq!(content, "إجابة مباشرة");
        }
        other => panic!("expected Done, got {other:?}"),
    }
    let requests = rig2.server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let body = request_json(&requests[0]);
    assert!(body.get("tools").is_none());
    let roles: Vec<&str> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, vec!["system", "system", "user"]);
}

#[tokio::test]
async fn not_configured_and_validation_errors_emit_error_without_creating_conversation() {
    // No API key.
    let server = MockServer::start().await;
    let env = test_env();
    let service = AssistantService::new(env.store.clone(), env.secrets.clone());
    let settings = AiSettings {
        provider_id: "test-provider".into(),
        base_url: format!("{}/v1", server.uri()),
        model: "m".into(),
        ..Default::default()
    };
    service.save_settings(&settings).unwrap();
    let backend = Arc::new(RecordingBackend::new(cached_from_fixtures()));

    let (tx, mut rx) = unbounded_channel();
    service
        .run_turn(RunRequest {
            account_id: "acc_test".into(),
            conversation_id: None,
            text: "مرحبا".into(),
            backend: backend.clone(),
            tx,
            cancel: CancellationToken::new(),
        })
        .await;
    let events: Vec<AiEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(matches!(
        terminal(&events),
        AiEvent::Error { code, .. } if code == "not_configured"
    ));
    assert!(service.list_conversations("acc_test").unwrap().is_empty());
    assert!(server.received_requests().await.unwrap().is_empty());

    // Missing base URL is rejected on save. A legacy row that already lacks a
    // URL is still rejected at run time before any request/conversation.
    service.save_api_key("openai-compatible", "sk-x").unwrap();
    let mut bad = settings.clone();
    bad.provider_id = "openai-compatible".into();
    bad.base_url = String::new();
    bad.model = "some-model".into();
    assert!(matches!(
        service.save_settings(&bad),
        Err(cit_ai::AiError::InvalidConfig(_))
    ));
    env.store
        .set_setting_json(cit_ai::settings::SETTINGS_KEY, &bad)
        .unwrap();
    let (tx, mut rx) = unbounded_channel();
    service
        .run_turn(RunRequest {
            account_id: "acc_test".into(),
            conversation_id: None,
            text: "مرحبا".into(),
            backend: backend.clone(),
            tx,
            cancel: CancellationToken::new(),
        })
        .await;
    let events: Vec<AiEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    match terminal(&events) {
        AiEvent::Error { code, message } => {
            assert_eq!(code, "invalid_config");
            assert!(message.contains("Base URL"));
        }
        other => panic!("expected Error, got {other:?}"),
    }

    // Blank message.
    service.save_settings(&settings).unwrap();
    let (tx, mut rx) = unbounded_channel();
    service
        .run_turn(RunRequest {
            account_id: "acc_test".into(),
            conversation_id: None,
            text: "   ".into(),
            backend: backend.clone(),
            tx,
            cancel: CancellationToken::new(),
        })
        .await;
    let events: Vec<AiEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(matches!(terminal(&events), AiEvent::Error { code, .. } if code == "invalid_config"));
    assert!(service.list_conversations("acc_test").unwrap().is_empty());
}

#[tokio::test]
async fn tool_errors_are_reported_back_to_the_model() {
    let rig = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("لا يوجد مقرر بهذا الاسم.")),
        )
        .mount(&rig.server)
        .await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call(
                    "call_bad",
                    "get_lectures",
                    r#"{"course":"كيمياء"}"#,
                )),
        )
        .mount(&rig.server)
        .await;

    let (events, conv_id) = run_turn(&rig, None, "محاضرات كيمياء").await;
    let finished = events
        .iter()
        .find(|e| matches!(e, AiEvent::ToolCallFinished { .. }))
        .unwrap();
    assert!(
        matches!(finished, AiEvent::ToolCallFinished { ok: false, summary, .. } if summary.contains("لا يوجد مقرر"))
    );
    assert!(matches!(terminal(&events), AiEvent::Done { .. }));

    let rows = rig.service.messages(conv_id.as_ref().unwrap()).unwrap();
    let tool_row = rows.iter().find(|r| r.role == "tool").unwrap();
    let data: Value = serde_json::from_str(&tool_row.content).unwrap();
    assert_eq!(data["ok"], false);
    assert!(data["error"].as_str().unwrap().contains("لا يوجد مقرر"));
    let meta: Value = serde_json::from_str(tool_row.meta_json.as_deref().unwrap()).unwrap();
    assert_eq!(meta["ok"], false);
    assert_eq!(meta["args"]["course"], "كيمياء");
}

#[tokio::test]
async fn unknown_tool_and_invalid_arguments_become_tool_errors() {
    // Unknown tool.
    let rig = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("لا أستطيع فعل ذلك.")),
        )
        .mount(&rig.server)
        .await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call("call_x", "delete_everything", "{}")),
        )
        .mount(&rig.server)
        .await;
    let (events, conv_id) = run_turn(&rig, None, "احذف كل شيء").await;
    let finished = events
        .iter()
        .find(|e| matches!(e, AiEvent::ToolCallFinished { .. }))
        .unwrap();
    assert!(
        matches!(finished, AiEvent::ToolCallFinished { ok: false, summary, .. } if summary.contains("أداة غير معروفة"))
    );
    assert!(matches!(terminal(&events), AiEvent::Done { .. }));
    let rows = rig.service.messages(conv_id.as_ref().unwrap()).unwrap();
    let tool_row = rows.iter().find(|r| r.role == "tool").unwrap();
    assert!(tool_row.content.contains("أداة غير معروفة"));

    // Invalid JSON arguments.
    let rig2 = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("حسناً.")),
        )
        .mount(&rig2.server)
        .await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call("call_y", "get_timetable", "{broken")),
        )
        .mount(&rig2.server)
        .await;
    let (events, conv_id) = run_turn(&rig2, None, "جدولي").await;
    let finished = events
        .iter()
        .find(|e| matches!(e, AiEvent::ToolCallFinished { .. }))
        .unwrap();
    assert!(
        matches!(finished, AiEvent::ToolCallFinished { ok: false, summary, .. } if summary.contains("غير صالحة"))
    );
    assert!(matches!(terminal(&events), AiEvent::Done { .. }));
    let rows = rig2.service.messages(conv_id.as_ref().unwrap()).unwrap();
    let tool_row = rows.iter().find(|r| r.role == "tool").unwrap();
    assert!(tool_row.content.contains("غير صالحة"));
}

#[tokio::test]
async fn navigate_and_sync_tools_reach_the_backend() {
    let rig = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("تم فتح المقرر وتبويب الدرجات.")),
        )
        .mount(&rig.server)
        .await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call(
                    "call_nav",
                    "navigate",
                    r#"{"screen":"courses","params":{"course":"رياضة 1","tab":"grades"}}"#,
                )),
        )
        .mount(&rig.server)
        .await;

    let (events, _) = run_turn(&rig, None, "افتح درجات رياضة 1").await;
    assert!(matches!(terminal(&events), AiEvent::Done { .. }));
    let calls = rig.backend.nav_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "courses");
    assert_eq!(calls[0].1["course"], "101103");
    assert_eq!(calls[0].1["courseName"], "رياضة 1");
    assert_eq!(calls[0].1["tab"], "grades");

    // sync_now
    let rig2 = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .and(body_string_contains("\"role\":\"tool\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("تم التحديث.")),
        )
        .mount(&rig2.server)
        .await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_tool_call("call_sync", "sync_now", "")),
        )
        .mount(&rig2.server)
        .await;
    let (events, conv_id) = run_turn(&rig2, None, "حدّث بياناتي").await;
    assert!(matches!(terminal(&events), AiEvent::Done { .. }));
    assert_eq!(rig2.backend.sync_calls.load(Ordering::SeqCst), 1);
    let rows = rig2.service.messages(conv_id.as_ref().unwrap()).unwrap();
    let tool_row = rows.iter().find(|r| r.role == "tool").unwrap();
    let data: Value = serde_json::from_str(&tool_row.content).unwrap();
    assert_eq!(data["ok"], true);
    assert_eq!(data["freshSections"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn cancellation_emits_cancelled_event() {
    let rig = make_rig().await;
    Mock::given(method("POST"))
        .and(path(CHAT_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_text("لن تصل"))
                .set_delay(Duration::from_millis(900)),
        )
        .mount(&rig.server)
        .await;

    let (tx, mut rx) = unbounded_channel();
    let cancel = CancellationToken::new();
    let service = AssistantService::new(rig.env.store.clone(), rig.env.secrets.clone());
    let backend = rig.backend.clone();
    let account = rig.account_id.clone();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move {
        service
            .run_turn(RunRequest {
                account_id: account,
                conversation_id: None,
                text: "سؤال بطيء".into(),
                backend,
                tx,
                cancel: cancel_clone,
            })
            .await;
    });
    tokio::time::sleep(Duration::from_millis(120)).await;
    cancel.cancel();
    tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("turn should stop promptly after cancel")
        .unwrap();

    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    match terminal(&events) {
        AiEvent::Cancelled {
            conversation_id,
            message_id,
            partial,
        } => {
            assert!(message_id.is_none());
            assert_eq!(partial, "");
            let rows = rig.service.messages(conversation_id).unwrap();
            let roles: Vec<&str> = rows.iter().map(|r| r.role.as_str()).collect();
            assert_eq!(roles, vec!["user"]);
        }
        other => panic!("expected Cancelled, got {other:?}"),
    }
}

#[tokio::test]
async fn pre_cancelled_turn_does_not_create_conversation() {
    let rig = make_rig().await;
    let (tx, mut rx) = unbounded_channel();
    let cancel = CancellationToken::new();
    cancel.cancel();
    rig.service
        .run_turn(RunRequest {
            account_id: rig.account_id.clone(),
            conversation_id: None,
            text: "سؤال".into(),
            backend: rig.backend.clone(),
            tx,
            cancel,
        })
        .await;
    let events: Vec<AiEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(matches!(terminal(&events), AiEvent::Cancelled { .. }));
    assert!(rig
        .service
        .list_conversations(&rig.account_id)
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn deleted_account_cannot_receive_new_conversation_rows() {
    let rig = make_rig().await;
    rig.env.store.remove_account(&rig.account_id).unwrap();
    let (events, _) = run_turn(&rig, None, "مرحبا").await;
    assert!(matches!(
        terminal(&events),
        AiEvent::Error { code, .. } if code == "invalid_config"
    ));
    assert!(rig
        .service
        .store()
        .list_conversations(&rig.account_id)
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn conversation_ownership_and_crud() {
    let rig = make_rig().await;
    let conv = rig.service.create_conversation("acc_a", "محادثة").unwrap();
    assert_eq!(conv.title, "محادثة");
    rig.service
        .rename_conversation(&conv.id, "عنوان جديد")
        .unwrap();
    assert_eq!(
        rig.service
            .store()
            .get_conversation(&conv.id)
            .unwrap()
            .unwrap()
            .title,
        "عنوان جديد"
    );
    // Rename to blank is ignored.
    rig.service.rename_conversation(&conv.id, "  ").unwrap();
    assert_eq!(
        rig.service
            .store()
            .get_conversation(&conv.id)
            .unwrap()
            .unwrap()
            .title,
        "عنوان جديد"
    );
    assert_eq!(rig.service.list_conversations("acc_a").unwrap().len(), 1);
    assert!(rig.service.list_conversations("acc_b").unwrap().is_empty());

    // Add rows then try deleting from the wrong account: nothing happens.
    rig.service
        .store()
        .add_chat_message(&conv.id, "user", "مرحبا", None, None, None)
        .unwrap();
    rig.service.delete_conversation("acc_b", &conv.id).unwrap();
    assert_eq!(rig.service.messages(&conv.id).unwrap().len(), 1);
    rig.service.delete_conversation("acc_a", &conv.id).unwrap();
    assert!(rig
        .service
        .store()
        .get_conversation(&conv.id)
        .unwrap()
        .is_none());
    assert!(rig.service.list_conversations("acc_a").unwrap().is_empty());

    // run_turn rejects foreign or missing conversation ids.
    mock_sse(&rig.server, sse_text("ok")).await;
    let foreign = rig
        .service
        .create_conversation("acc_other", "أخرى")
        .unwrap();
    let (events, _) = run_turn(&rig, Some(foreign.id.clone()), "مرحبا").await;
    assert!(matches!(terminal(&events), AiEvent::Error { code, .. } if code == "invalid_config"));
    assert!(events.len() == 1);
    let (events, _) = run_turn(&rig, Some("does-not-exist".into()), "مرحبا").await;
    assert!(matches!(terminal(&events), AiEvent::Error { code, .. } if code == "invalid_config"));
}

#[tokio::test]
async fn settings_keys_connection_test_and_unredacted_mode() {
    let rig = make_rig().await;

    // Settings sanitisation + presets (a curated list of known providers plus
    // a custom "add provider" entry at the end).
    let presets = AssistantService::presets();
    assert!(presets.len() >= 15);
    assert_eq!(presets[0].id, "token-harbor");
    let custom = presets.last().unwrap();
    assert_eq!(custom.id, "openai-compatible");
    assert!(custom.needs_base_url);
    for p in presets {
        if !p.needs_base_url {
            assert!(
                !p.default_base_url.is_empty(),
                "preset {} lacks a URL",
                p.id
            );
            assert_eq!(p.id.trim(), p.id);
        }
    }
    let mut s = rig.service.settings();
    s.model = "  test-model  ".into();
    s.base_url = format!("  {}/v1/  ", rig.server.uri());
    s.custom_instructions = "  كن موجزاً  ".into();
    s.models = vec!["b".into(), "a".into(), "b".into(), " ".into()];
    let saved = rig.service.save_settings(&s).unwrap();
    assert_eq!(saved.model, "test-model");
    assert!(saved.base_url.ends_with("/v1") && !saved.base_url.ends_with('/'));
    assert_eq!(saved.custom_instructions, "كن موجزاً");
    assert_eq!(saved.models, vec!["a", "b"]);
    assert!(AssistantService::validate_base_url("http://remote.example.com/v1").is_err());
    assert_eq!(
        AssistantService::validate_base_url("https://gw.example.com/v1/chat/completions/").unwrap(),
        "https://gw.example.com/v1"
    );
    let mut p = AiSettings::default();
    assert!(p.apply_preset("openai"));
    assert_eq!(p.base_url, "https://api.openai.com/v1");
    assert!(!p.apply_preset("missing"));

    // API key storage (separate per provider).
    assert!(rig.service.has_api_key("test-provider").unwrap());
    assert!(!rig.service.has_api_key("token-harbor").unwrap());
    assert!(!rig.service.has_api_key("openai").unwrap());
    rig.service.save_api_key("openai", "sk-openai").unwrap();
    assert_eq!(
        rig.service.api_key("openai").unwrap().as_deref(),
        Some("sk-openai")
    );
    rig.service.delete_api_key("openai").unwrap();
    assert_eq!(rig.service.api_key("openai").unwrap(), None);
    // Storing an empty key clears it.
    rig.service.save_api_key("tmp-provider", "k").unwrap();
    assert!(rig.service.has_api_key("tmp-provider").unwrap());
    rig.service.save_api_key("tmp-provider", "  ").unwrap();
    assert!(!rig.service.has_api_key("tmp-provider").unwrap());

    // Connection test returns models without persisting settings/models/key.
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "zeta"}, {"id": "alpha"}]
        })))
        .mount(&rig.server)
        .await;
    let before = rig.service.settings();
    let mut probe = before.clone();
    probe.model = String::new();
    let check = rig.service.test_connection(&probe, None).await.unwrap();
    assert!(check.ok);
    assert_eq!(check.models, vec!["alpha", "zeta"]);
    let after = rig.service.settings();
    assert_eq!(after.models, before.models);
    assert_eq!(after.model, before.model);
    assert_eq!(after, before);

    // Listing models likewise does not persist the fetched list.
    let models = rig.service.list_models(&probe, None).await.unwrap();
    assert_eq!(models, vec!["alpha", "zeta"]);
    assert_eq!(rig.service.settings(), before);

    // Key override works even without a stored key for that provider, and is
    // never persisted by a test.
    let mut other = rig.service.settings();
    other.provider_id = "no-key-saved".into();
    let check = rig
        .service
        .test_connection(&other, Some("sk-inline"))
        .await
        .unwrap();
    assert!(check.ok);
    assert!(!rig.service.has_api_key("no-key-saved").unwrap());

    // Unredacted mode includes identity fields in fallback context.
    let rig2 = make_rig().await;
    let mut s = rig2.service.settings();
    s.tool_mode = ToolMode::Off;
    s.redact_personal = false;
    rig2.service.save_settings(&s).unwrap();
    mock_sse(&rig2.server, sse_text("اسمك طالب تجريبي")).await;
    let (_, _) = run_turn(&rig2, None, "ما اسمي؟").await;
    let requests = rig2.server.received_requests().await.unwrap();
    let body = request_json(&requests[0]);
    let block = body["messages"][1]["content"].as_str().unwrap();
    assert!(block.contains("طالب تجريبي"));
    assert!(block.contains("999999999"));

    // Fresh settings have no provider or model selected: the user must pick one.
    let def = AiSettings::default();
    assert!(def.provider_id.is_empty());
    assert!(def.base_url.is_empty());
    assert!(def.model.is_empty());
    assert!(def.redact_personal);
    let fresh_env = test_env();
    let fresh = AssistantService::new(fresh_env.store.clone(), fresh_env.secrets.clone());
    let fresh_settings = fresh.settings();
    assert!(fresh_settings.provider_id.is_empty());
    assert!(fresh_settings.base_url.is_empty());
    assert!(fresh_settings.model.is_empty());
    assert!(!fresh.has_api_key("").unwrap_or(false));
    assert!(fresh.save_settings(&AiSettings::default()).is_err());
    assert!(fresh.save_api_key("", "k").is_err());

    // Rows saved earlier with Token Harbor and a missing URL/model are upgraded
    // from the selected preset when loaded.
    let rig3 = make_rig().await;
    let legacy = AiSettings {
        provider_id: "token-harbor".into(),
        base_url: "  ".into(),
        model: String::new(),
        ..Default::default()
    };
    rig3.service.save_settings(&legacy).unwrap();
    let loaded = rig3.service.settings();
    assert_eq!(loaded.base_url, "https://tokenharbor.ai/v1");
    assert_eq!(loaded.model, "deepseek-v4.1-flash:free");
    assert!(rig3.service.has_api_key("test-provider").unwrap());

    // A bare Token Harbor site URL is healed to the /v1 API base.
    let bare = AiSettings {
        provider_id: "token-harbor".into(),
        base_url: "https://tokenharbor.ai/".into(),
        model: "  ".into(),
        ..Default::default()
    };
    rig3.service.save_settings(&bare).unwrap();
    let healed = rig3.service.settings();
    assert_eq!(healed.base_url, "https://tokenharbor.ai/v1");
    assert_eq!(healed.model, "deepseek-v4.1-flash:free");
}

#[tokio::test]
async fn hardening_input_limits_and_identifier_sanitisation() {
    let rig = make_rig().await;

    // Oversized user messages are rejected before any conversation is created.
    let too_long = "س".repeat(cit_ai::assistant::MAX_USER_MESSAGE_CHARS + 1);
    let (events, _) = run_turn(&rig, None, &too_long).await;
    assert!(matches!(
        terminal(&events),
        AiEvent::Error { code, .. } if code == "invalid_config"
    ));
    assert!(rig
        .service
        .list_conversations("acc_test")
        .unwrap()
        .is_empty());

    // Conversation titles are flattened and capped.
    let long_title = format!("  عنوان\n طويل {}  ", "ج".repeat(300));
    let conv = rig
        .service
        .create_conversation("acc_test", &long_title)
        .unwrap();
    assert!(conv.title.chars().count() <= cit_ai::assistant::MAX_CONVERSATION_TITLE_CHARS);
    assert!(!conv.title.contains('\n'));
    rig.service
        .rename_conversation(&conv.id, &long_title)
        .unwrap();
    let renamed = rig
        .service
        .store()
        .get_conversation(&conv.id)
        .unwrap()
        .unwrap();
    assert!(renamed.title.chars().count() <= cit_ai::assistant::MAX_CONVERSATION_TITLE_CHARS);

    // Provider ids that could escape the secret-store key namespace are rejected.
    assert!(rig.service.save_api_key("bad id/../x", "k").is_err());
    assert!(rig.service.has_api_key("bad\nid").is_err());
    assert!(rig.service.delete_api_key("").is_err());

    // Invalid settings are rejected instead of silently rewritten/truncated.
    let base = rig.service.settings();
    let mut s = base.clone();
    s.provider_id = " custom id/../ ".into();
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.provider_id = format!("p{}", "a".repeat(70));
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.base_url = format!("https://api.example.com/{}", "a".repeat(700));
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.base_url = "http://remote.example.com/v1".into();
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.model = "   ".into();
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.model = "bad model".into();
    assert!(rig.service.save_settings(&s).is_err());

    let mut s = base.clone();
    s.model = "m".repeat(300);
    assert!(rig.service.save_settings(&s).is_err());

    // API keys reject whitespace/control characters and absurd lengths.
    assert!(rig
        .service
        .save_api_key("test-provider", "sk test")
        .is_err());
    assert!(rig
        .service
        .save_api_key("test-provider", "sk-test\nline2")
        .is_err());
    assert!(rig
        .service
        .save_api_key("test-provider", &"k".repeat(4097))
        .is_err());
    assert!(rig
        .service
        .test_connection(&base, Some("sk inline"))
        .await
        .is_err());
    // The failed attempts did not replace the stored valid key/settings.
    assert_eq!(
        rig.service.api_key("test-provider").unwrap().as_deref(),
        Some("sk-test")
    );
    assert_eq!(rig.service.settings(), base);

    // Long free-form instructions are bounded and the model list is normalised.
    let mut s = base.clone();
    s.custom_instructions = "ت".repeat(2500);
    s.models = vec![
        " b ".into(),
        "b".into(),
        "   ".into(),
        format!("  {}  ", "x".repeat(300)),
    ];
    let saved = rig.service.save_settings(&s).unwrap();
    assert_eq!(saved.custom_instructions.chars().count(), 2000);
    assert_eq!(saved.models, vec!["b"]);
}
