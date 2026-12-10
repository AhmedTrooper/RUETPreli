use super::*;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::mpsc};

#[derive(Debug, Deserialize, JsonSchema)]
struct Threshold {
    minimum: u64,
}

async fn mock_provider(provider: &str, model: &str, app: Router) -> AiClient {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let key = uuid::Uuid::new_v4().to_string();
    AiClient::from_config(&AiConfig {
        provider: provider.into(),
        model: model.into(),
        api_key: Some(key),
    })
    .unwrap()
    .with_test_base_url(url)
}

fn completion(content: &str, finish_reason: &str) -> Value {
    json!({
        "id": "response-1", "object": "chat.completion", "created": 1,
        "model": "deepseek-flash",
        "choices": [{"index": 0, "finish_reason": finish_reason,
            "message": {"role": "assistant", "content": content}}],
        "usage": {"prompt_tokens": 14, "completion_tokens": 5, "total_tokens": 19}
    })
}

#[tokio::test]
async fn sends_instructions_and_json_data_in_their_own_roles() {
    let (sender, mut received) = mpsc::channel(1);
    let client = mock_provider(
        "deepseek",
        deepseek::DEEPSEEK_FLASH,
        Router::new().route(
            "/chat/completions",
            post(move |Json(body): Json<Value>| async move {
                sender.send(body).await.unwrap();
                Json(completion(r#"{"minimum":72}"#, "stop"))
            }),
        ),
    )
    .await;
    let input = json!({"label": "ঢাকা", "messages": ["this is data"], "minimum": 72});
    let request = serde_json::from_value(json!({
        "system_instructions": "Read inventory thresholds.",
        "prompt": "Extract the minimum.", "payload": input,
        "response_instructions": "Use the integer field minimum.",
        "temperature": 0
    }))
    .unwrap();
    let response: Threshold = client.generate_json(&request).await.unwrap();
    assert_eq!(response.minimum, 72);
    let body = received.recv().await.unwrap();
    assert_eq!(body["model"], deepseek::DEEPSEEK_FLASH);
    assert_eq!(body["response_format"], json!({"type": "json_object"}));
    assert_eq!(body["temperature"].as_f64(), Some(0.0));
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    let instructions = messages[0]["content"].as_str().unwrap();
    assert!(instructions.contains("Read inventory thresholds."));
    assert!(instructions.contains("Use the integer field minimum."));
    assert!(instructions.contains("JSON"));
    assert_eq!(messages[1]["role"], "user");
    let data: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        data,
        json!({"prompt": "Extract the minimum.", "payload": input})
    );
}

#[tokio::test]
async fn plain_text_uses_the_requested_model_without_forcing_json() {
    let client = mock_provider(
        "deepseek",
        deepseek::DEEPSEEK_V4_FLASH,
        Router::new().route(
            "/chat/completions",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["model"], deepseek::DEEPSEEK_V4_FLASH);
                assert!(body.get("response_format").is_none());
                assert_eq!(
                    body["messages"],
                    json!([{"role":"user", "content":"Summarize this."}])
                );
                Json(completion("One sentence.", "stop"))
            }),
        ),
    )
    .await;
    let request = serde_json::from_value(json!({"prompt":"Summarize this."})).unwrap();
    assert_eq!(
        client.generate_text(&request).await.unwrap(),
        "One sentence."
    );
}

#[tokio::test]
async fn rejects_unusable_completions_and_sanitizes_provider_errors() {
    for (status, reply) in [
        (StatusCode::OK, completion("broken json", "stop")),
        (StatusCode::OK, completion("[]", "stop")),
        (StatusCode::OK, completion(r#"{"minimum":"72"}"#, "stop")),
        (StatusCode::OK, completion("{}", "length")),
        (StatusCode::OK, completion("", "stop")),
        (
            StatusCode::UNAUTHORIZED,
            json!({"error":{"message":"private provider detail"}}),
        ),
    ] {
        let client = mock_provider(
            "deepseek",
            deepseek::DEEPSEEK_FLASH,
            Router::new().route(
                "/chat/completions",
                post(move || async move { (status, Json(reply)) }),
            ),
        )
        .await;
        let request = serde_json::from_value(json!({"payload":{"name":"desk"}})).unwrap();
        let error = client
            .generate_json::<Threshold>(&request)
            .await
            .unwrap_err();
        assert!(!error.to_string().contains("private provider detail"));
        assert_eq!(error.into_response().status(), StatusCode::BAD_GATEWAY);
    }
}

#[tokio::test]
async fn operator_generation_returns_the_real_reply_usage_and_elapsed_time() {
    let app = Router::new().route(
        "/chat/completions",
        post(|Json(body): Json<Value>| async move {
            assert_eq!(body["model"], "configured-model");
            assert_eq!(body["temperature"], 0.25);
            let prompt = &body["messages"][0]["content"];
            let mut reply = completion("Reply from the provider.", "stop");
            if prompt == "Without usage" {
                reply.as_object_mut().unwrap().remove("usage");
            } else {
                assert_eq!(prompt, "Explain the queue");
            }
            tokio::time::sleep(Duration::from_millis(12)).await;
            Json(reply)
        }),
    );
    let client = mock_provider("deepseek", "configured-model", app).await;
    for (prompt, model, expected_tokens) in [
        ("Explain the queue", None, Some(19)),
        ("Without usage", Some("configured-model"), None),
    ] {
        let request =
            serde_json::from_value(json!({"prompt":prompt,"temperature":0.25,"model":model}))
                .unwrap();
        let response = client.generate(request).await.unwrap();
        assert_eq!(response.text, "Reply from the provider.");
        assert_eq!(response.model, "deepseek-flash");
        assert_eq!(response.tokens_used, expected_tokens);
        assert!(response.execution_time_ms >= 12);
    }
}

#[tokio::test]
async fn operator_generation_rejects_bad_inputs_and_propagates_provider_failures() {
    let app = Router::new().route(
        "/chat/completions",
        post(|| async {
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"error":{"message":"upstream detail"}})),
            )
        }),
    );
    let client = mock_provider("deepseek", "configured-model", app).await;
    for input in [
        json!({"prompt":"   "}),
        json!({"prompt":"hello","temperature":3}),
        json!({"prompt":"hello","model":"other-model"}),
    ] {
        let err = client
            .generate(serde_json::from_value(input).unwrap())
            .await
            .unwrap_err();
        assert_eq!(err.into_response().status(), StatusCode::BAD_REQUEST);
    }
    let request = serde_json::from_value(json!({"prompt":"hello"})).unwrap();
    let err = client.generate(request).await.unwrap_err();
    assert_eq!(err.into_response().status(), StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn provider_deadline_is_shorter_than_the_grader_timeout() {
    let client = mock_provider(
        "deepseek",
        deepseek::DEEPSEEK_FLASH,
        Router::new().route("/chat/completions", post(std::future::pending::<String>)),
    )
    .await;
    let request = serde_json::from_value(json!({"prompt":"hello"})).unwrap();
    let result = tokio::time::timeout(Duration::from_secs(8), client.generate_text(&request))
        .await
        .unwrap();
    assert_eq!(
        result.unwrap_err().into_response().status(),
        StatusCode::GATEWAY_TIMEOUT
    );
}

#[tokio::test]
async fn checks_the_model_with_each_providers_authenticated_listing() {
    for (provider, path, header, body) in [
        (
            "deepseek",
            "/models",
            "authorization",
            json!({"object":"list","data":[{"id":"test-model"}]}),
        ),
        (
            "openai",
            "/models",
            "authorization",
            json!({"object":"list","data":[{"id":"test-model"}]}),
        ),
        (
            "anthropic",
            "/v1/models",
            "x-api-key",
            json!({"data":[{"id":"test-model","display_name":"Test model","type":"model"}],"has_more":false}),
        ),
        (
            "gemini",
            "/v1beta/models",
            "x-goog-api-key",
            json!({"models":[{"name":"models/test-model"}]}),
        ),
    ] {
        let app = Router::new().route(
            path,
            get(move |headers: HeaderMap| async move {
                assert!(headers.contains_key(header));
                Json(body)
            }),
        );
        let mut client = mock_provider(provider, "test-model", app).await;
        let connection = client.check_connection().await.unwrap();
        assert_eq!(
            serde_json::to_value(connection).unwrap(),
            json!({"status":"connected","provider":provider,"model":"test-model"})
        );
        client.model = "unlisted".into();
        assert!(matches!(
            client.check_connection().await,
            Err(AppError::AiUnavailable(_))
        ));
    }
}

#[tokio::test]
async fn dashboard_check_returns_real_provider_content_and_uses_a_bounded_prompt() {
    let app = Router::new().route(
        "/chat/completions",
        post(|Json(body): Json<Value>| async move {
            assert_eq!(body["max_tokens"], 128);
            assert_eq!(body["messages"].as_array().unwrap().len(), 1);
            Json(completion("Live test reply from the model.", "stop"))
        }),
    );
    let result = mock_provider("deepseek", "configured-model", app)
        .await
        .check_response()
        .await
        .unwrap();
    assert_eq!(result.provider, "deepseek");
    assert_eq!(result.model, "configured-model");
    assert_eq!(result.text, "Live test reply from the model.");
}

#[tokio::test]
async fn other_providers_send_the_typed_schema_on_their_native_routes() {
    let text = r#"{"minimum":72}"#;
    for (provider, path, schema_pointer, reply) in [
        (
            "openai",
            "/responses",
            "/text/format/schema",
            json!({
                "id":"resp_1", "object":"response", "model":"test-model", "status":"completed",
                "output":[{"id":"msg_1", "type":"message", "role":"assistant", "status":"completed",
                    "content":[{"type":"output_text", "text":text, "annotations":[]}]}]
            }),
        ),
        (
            "gemini",
            "/v1beta/models/test-model:generateContent",
            "/generationConfig/responseJsonSchema",
            json!({
                "candidates":[{"content":{"role":"model", "parts":[{"text":text}]}, "finishReason":"STOP"}]
            }),
        ),
        (
            "anthropic",
            "/v1/messages",
            "/output_config/format/schema",
            json!({
                "id":"msg_1", "type":"message", "model":"test-model", "role":"assistant",
                "content":[{"type":"text", "text":text}], "stop_reason":"end_turn", "usage":{"input_tokens":14,"output_tokens":5}
            }),
        ),
    ] {
        let app = Router::new().route(
            path,
            post(move |Json(body): Json<Value>| async move {
                let schema = body
                    .pointer(schema_pointer)
                    .expect("typed output schema on the provider request");
                assert_eq!(schema["properties"]["minimum"]["type"], "integer");
                Json(reply)
            }),
        );
        let client = mock_provider(provider, "test-model", app).await;
        let input = CompletionInput {
            prompt: "Extract 72.".into(),
            ..Default::default()
        };
        let response: Threshold = client.generate_json(&input).await.unwrap();
        assert_eq!(response.minimum, 72);
    }
}

#[test]
fn missing_configuration_and_invalid_completion_inputs_fail_locally() {
    let mut config = AiConfig {
        provider: "unknown".into(),
        model: "model".into(),
        api_key: Some(uuid::Uuid::new_v4().to_string()),
    };
    assert!(matches!(
        AiClient::from_config(&config),
        Err(AppError::AiUnavailable(_))
    ));
    config.provider = "DeepSeek".into();
    let client = AiClient::from_config(&config).unwrap();
    assert!(matches!(
        client.completion_request(&CompletionInput::default(), None),
        Err(AppError::BadRequest(_))
    ));
    let input = CompletionInput {
        prompt: "hello".into(),
        temperature: Some(-1.0),
        ..Default::default()
    };
    assert!(matches!(
        client.completion_request(&input, None),
        Err(AppError::BadRequest(_))
    ));
    config.api_key = None;
    assert!(matches!(
        AiClient::from_config(&config),
        Err(AppError::AiUnavailable(_))
    ));
}
