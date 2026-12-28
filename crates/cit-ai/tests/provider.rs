//! Provider client tests against mock HTTP servers (SSE, JSON, errors, UTF-8
//! chunk boundaries).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use cit_ai::error::AiError;
use cit_ai::events::AiEvent;
use cit_ai::provider::{normalize_base_url, AiClient, ChatRequest};

fn sse_body() -> String {
    [
        r#"data: {"choices":[{"delta":{"role":"assistant","content":"مرح"}}]}"#,
        "",
        r#"data: {"choices":[{"delta":{"content":"باً بك"}}]}"#,
        "",
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"get_exams","arguments":"{\"x\":"}}]}}]}"#,
        "",
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"1}"}}]}}]}"#,
        "",
        r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
        "",
        "data: [DONE]",
        "",
    ]
    .join("\n")
}

#[tokio::test]
async fn streams_sse_text_and_tool_calls_with_auth_header() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer sk-test"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_body()),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = AiClient::new(&format!("{}/v1/", server.uri()), "sk-test").unwrap();
    assert_eq!(client.base_url(), format!("{}/v1", server.uri()));

    let messages = vec![json!({"role": "user", "content": "جدول الامتحانات؟"})];
    let tools = vec![
        json!({"type": "function", "function": {"name": "get_exams", "parameters": {"type": "object"}}}),
    ];
    let req = ChatRequest {
        model: "test-model",
        messages: &messages,
        tools: Some(&tools),
        stream: true,
        max_tokens: None,
        temperature: None,
    };
    let (tx, mut rx) = unbounded_channel();
    let cancel = CancellationToken::new();
    let turn = client.chat_stream(&req, Some(tx), &cancel).await.unwrap();

    assert_eq!(turn.content, "مرحباً بك");
    assert_eq!(turn.finish_reason.as_deref(), Some("tool_calls"));
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(turn.tool_calls[0].id, "call_a");
    assert_eq!(turn.tool_calls[0].name, "get_exams");
    assert_eq!(turn.tool_calls[0].arguments, r#"{"x":1}"#);

    let mut streamed = String::new();
    while let Ok(ev) = rx.try_recv() {
        if let AiEvent::TextDelta { delta } = ev {
            streamed.push_str(&delta);
        }
    }
    assert_eq!(streamed, "مرحباً بك");

    // Verify what was sent to the provider.
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["stream"], true);
    assert_eq!(body["tool_choice"], "auto");
    assert_eq!(body["tools"][0]["function"]["name"], "get_exams");
    assert_eq!(body["messages"][0]["content"], "جدول الامتحانات؟");
}

#[tokio::test]
async fn accepts_plain_json_completion_when_stream_requested() {
    let server = MockServer::start().await;
    let completion = json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": "إجابة غير متدفقة",
                "tool_calls": [{
                    "id": "call_json",
                    "type": "function",
                    "function": {"name": "get_overview", "arguments": {}}
                }]
            },
            "finish_reason": "tool_calls"
        }]
    });
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_json(completion),
        )
        .mount(&server)
        .await;

    let client = AiClient::new(&format!("{}/v1", server.uri()), "sk-test").unwrap();
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let req = ChatRequest {
        model: "m",
        messages: &messages,
        tools: None,
        stream: true,
        max_tokens: Some(123),
        temperature: Some(0.2),
    };
    let (tx, mut rx) = unbounded_channel();
    let turn = client
        .chat_stream(&req, Some(tx), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(turn.content, "إجابة غير متدفقة");
    assert_eq!(turn.tool_calls[0].id, "call_json");
    assert_eq!(turn.tool_calls[0].name, "get_overview");
    assert_eq!(turn.tool_calls[0].arguments, "{}");
    let mut deltas = 0;
    while let Ok(ev) = rx.try_recv() {
        if matches!(ev, AiEvent::TextDelta { .. }) {
            deltas += 1;
        }
    }
    assert_eq!(deltas, 1);

    let requests = server.received_requests().await.unwrap();
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["max_tokens"], 123);
    assert!((body["temperature"].as_f64().unwrap() - 0.2).abs() < 1e-6);
    assert!(body.get("tools").is_none());
}

#[tokio::test]
async fn lists_models_sorted_and_deduplicated() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(header("authorization", "Bearer sk-list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [{"id": "zeta"}, {"id": "alpha"}, {"id": "zeta"}, {"id": "beta-1"}]
        })))
        .mount(&server)
        .await;

    let client = AiClient::new(&format!("{}/v1", server.uri()), "sk-list").unwrap();
    let models = client.list_models().await.unwrap();
    assert_eq!(models, vec!["alpha", "beta-1", "zeta"]);
}

#[tokio::test]
async fn check_falls_back_to_minimal_completion_when_models_endpoint_is_missing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer sk-check"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{"message": {"role": "assistant", "content": "pong"}}]
        })))
        .mount(&server)
        .await;

    let client = AiClient::new(&format!("{}/v1", server.uri()), "sk-check").unwrap();
    let check = client.check("my-model").await.unwrap();
    assert!(check.ok);
    assert!(!check.models_endpoint);
    assert!(check.models.is_empty());

    let requests = server.received_requests().await.unwrap();
    let ping = requests
        .iter()
        .find(|r| r.method == "POST")
        .expect("ping request");
    let body: Value = serde_json::from_slice(&ping.body).unwrap();
    assert_eq!(body["model"], "my-model");
    assert_eq!(body["stream"], false);
    assert_eq!(body["max_tokens"], 1);
}

#[tokio::test]
async fn check_uses_models_endpoint_when_available() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "model-b"}, {"id": "model-a"}]
        })))
        .mount(&server)
        .await;
    let client = AiClient::new(&format!("{}/v1", server.uri()), "k").unwrap();
    let check = client.check("whatever").await.unwrap();
    assert!(check.ok);
    assert!(check.models_endpoint);
    assert_eq!(check.models, vec!["model-a", "model-b"]);
}

#[tokio::test]
async fn maps_provider_errors() {
    async fn client_for(status: u16, body: Value) -> (MockServer, AiClient) {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&server)
            .await;
        let client = AiClient::new(&format!("{}/v1", server.uri()), "k").unwrap();
        (server, client)
    }

    let (_s, c) = client_for(401, json!({"error": {"message": "invalid api key"}})).await;
    assert!(matches!(
        c.list_models().await.unwrap_err(),
        AiError::Unauthorized
    ));

    let (_s, c) = client_for(429, json!({"error": {"message": "slow down"}})).await;
    assert!(matches!(
        c.list_models().await.unwrap_err(),
        AiError::RateLimited
    ));

    let (_s, c) = client_for(400, json!({"error": {"message": "bad request detail"}})).await;
    match c.list_models().await.unwrap_err() {
        AiError::BadRequest(m) => assert!(m.contains("bad request detail")),
        other => panic!("unexpected: {other:?}"),
    }

    let (_s, c) = client_for(404, json!({"error": {"message": "model not found: xyz"}})).await;
    match c.list_models().await.unwrap_err() {
        AiError::ModelNotFound(m) => assert!(m.contains("xyz")),
        other => panic!("unexpected: {other:?}"),
    }

    let (_s, c) = client_for(404, json!({"error": {"message": "route not found"}})).await;
    match c.list_models().await.unwrap_err() {
        AiError::Http { status, message } => {
            assert_eq!(status, 404);
            assert!(message.contains("route not found"));
        }
        other => panic!("unexpected: {other:?}"),
    }

    let (_s, c) = client_for(500, json!({"error": {"message": "boom"}})).await;
    match c.list_models().await.unwrap_err() {
        AiError::Http { status, .. } => assert_eq!(status, 500),
        other => panic!("unexpected: {other:?}"),
    }
}

#[tokio::test]
async fn rejects_insecure_or_malformed_base_urls() {
    assert!(normalize_base_url("http://api.example.com/v1").is_err());
    assert!(normalize_base_url("ftp://example.com").is_err());
    assert!(normalize_base_url("").is_err());
    assert!(normalize_base_url("https://api.example.com/v1?x=1").is_err());
    assert!(AiClient::new("https://api.example.com/v1", "   ").is_err());
}

/// A hand-rolled HTTP server that streams an SSE response one byte at a time
/// (with tiny delays) so multi-byte Arabic characters are split across TCP
/// chunks and the client's UTF-8 buffering is exercised.
#[tokio::test]
async fn reassembles_utf8_split_across_stream_chunks() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"مرحباً يا طالب\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n".to_string();

    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 4096];
        // Read the request headers (and likely body) first.
        let _ = socket.read(&mut buf).await.unwrap();
        let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
        socket.write_all(header.as_bytes()).await.unwrap();
        // Write the body in tiny chunks, deliberately splitting UTF-8 sequences.
        let bytes = sse.as_bytes();
        for chunk in bytes.chunks(7) {
            let frame = format!("{:x}\r\n", chunk.len());
            let _ = socket.write_all(frame.as_bytes()).await;
            let _ = socket.write_all(chunk).await;
            let _ = socket.write_all(b"\r\n").await;
            let _ = socket.flush().await;
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let _ = socket.write_all(b"0\r\n\r\n").await;
        let _ = socket.shutdown().await;
    });

    let client = AiClient::new(&format!("http://{addr}/v1"), "k").unwrap();
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let req = ChatRequest {
        model: "m",
        messages: &messages,
        tools: None,
        stream: true,
        max_tokens: None,
        temperature: None,
    };
    let (tx, mut rx) = unbounded_channel();
    let turn = client
        .chat_stream(&req, Some(tx), &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(turn.content, "مرحباً يا طالب");
    assert!(!turn.content.contains('\u{FFFD}'));
    let mut streamed = String::new();
    while let Ok(ev) = rx.try_recv() {
        if let AiEvent::TextDelta { delta } = ev {
            assert!(!delta.contains('\u{FFFD}'));
            streamed.push_str(&delta);
        }
    }
    assert_eq!(streamed, "مرحباً يا طالب");
    server.await.unwrap();
}

#[tokio::test]
async fn cancel_before_response_headers_returns_cancelled() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_body())
                .set_delay(Duration::from_millis(800)),
        )
        .mount(&server)
        .await;

    let client = Arc::new(AiClient::new(&format!("{}/v1", server.uri()), "k").unwrap());
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        c2.cancel();
    });
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let req = ChatRequest {
        model: "m",
        messages: &messages,
        tools: None,
        stream: true,
        max_tokens: None,
        temperature: None,
    };
    let err = client
        .chat_stream(&req, None, &cancel)
        .await
        .expect_err("should be cancelled");
    assert!(matches!(err, AiError::Cancelled));
}

#[test]
fn rejects_base_url_with_credentials_or_excessive_length() {
    assert!(normalize_base_url("https://user:pass@api.example.com/v1").is_err());
    assert!(normalize_base_url("https://user@api.example.com/v1").is_err());
    let long = format!("https://api.example.com/{}", "a".repeat(600));
    assert!(normalize_base_url(&long).is_err());
}

#[tokio::test]
async fn rejects_oversized_sse_line_and_non_stream_body() {
    let server = MockServer::start().await;
    // One giant SSE line without a newline.
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            format!("data: {}", "a".repeat(1024 * 1024 + 64)),
            "text/event-stream",
        ))
        .mount(&server)
        .await;

    let client = AiClient::new(&format!("{}/v1", server.uri()), "k").unwrap();
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let req = ChatRequest {
        model: "m",
        messages: &messages,
        tools: None,
        stream: true,
        max_tokens: None,
        temperature: None,
    };
    let err = client
        .chat_stream(&req, None, &CancellationToken::new())
        .await
        .expect_err("oversized SSE line should be rejected");
    match err {
        AiError::Protocol(m) => assert!(m.contains("أطول من الحد"), "{m}"),
        other => panic!("unexpected: {other:?}"),
    }

    // A plain JSON response bigger than the non-stream limit.
    let server2 = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw("x".repeat(8 * 1024 * 1024 + 64), "application/json"),
        )
        .mount(&server2)
        .await;
    let client2 = AiClient::new(&format!("{}/v1", server2.uri()), "k").unwrap();
    let err = client2
        .chat_stream(&req, None, &CancellationToken::new())
        .await
        .expect_err("oversized body should be rejected");
    match err {
        AiError::Protocol(m) => assert!(m.contains("أكبر من الحد"), "{m}"),
        other => panic!("unexpected: {other:?}"),
    }
}

#[tokio::test]
async fn models_list_is_capped() {
    let server = MockServer::start().await;
    let data: Vec<Value> = (0..1500)
        .map(|i| json!({"id": format!("model-{i:04}")}))
        .collect();
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": data})))
        .mount(&server)
        .await;
    let client = AiClient::new(&format!("{}/v1", server.uri()), "k").unwrap();
    let models = client.list_models().await.unwrap();
    assert_eq!(models.len(), 1000);
    assert_eq!(models.first().unwrap(), "model-0000");
    assert_eq!(models.last().unwrap(), "model-0999");
}
