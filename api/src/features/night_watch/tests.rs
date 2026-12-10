use super::*;
use crate::features::ai::client::AiClient;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::net::TcpListener;
use tower::ServiceExt;

fn app() -> Router {
    router(AiConfig {
        provider: String::new(),
        model: String::new(),
        api_key: None,
    })
}

async fn deliver(app: &Router, value: &Value) -> (u16, Value) {
    let response = app
        .clone()
        .oneshot(
            Request::post("/decide")
                .header("content-type", "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status().as_u16();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

fn event(seq: u64, kind: &str) -> Value {
    let ts = format!("2026-08-04T22:{:02}:{:02}+06:00", seq / 60, seq % 60);
    json!({"session_id":"test-night", "seq":seq,"type":kind,"ts":ts,"received_at":ts})
}

fn rules(texts: &[&str]) -> Value {
    let rules: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, text)| json!({"id":format!("rule-{i}"),"priority":i,"enabled":true,"text":text}))
        .collect();
    json!({"version":"test","default":{"decision":"APPROVE","reason":"NONE"},"rules":rules})
}

fn start(texts: &[&str]) -> Value {
    let mut start = event(1, "SESSION_START");
    start["config"] = json!({"night_start":"2026-08-04T22:00:00+06:00","night_end":"2026-08-05T04:00:00+06:00",
        "hold_capacity_per_hour":1,"gap_timeout_ms":75,"accounts":[{"customer_id":"C-a","account_id":"A-a","balance":1000},{"customer_id":"C-b","account_id":"A-b","balance":0}],"rules":rules(texts)});
    start
}

fn transfer(seq: u64, amount: u64) -> Value {
    let mut e = event(seq, "TRANSFER");
    let fields = json!({"account_id":"A-a", "amount":amount, "rail":"INTERNAL", "device_id":"device", "geo":"Khulna",
        "counterparty":{"account_id":"A-b","bank":"City","name":"Recipient","first_seen":null},
        "customer":{"id":"C-a","segment":"GENERAL","age_band":"36-45","account_age_days":400,"last_active_days":4,"avg_monthly_out":0,"home_geo":"Khulna"}});
    e.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    e
}

struct RuleCase {
    text: &'static str,
    when: Value,
    decision: &'static str,
    facts: Value,
}

fn audit_cases() -> [RuleCase; 4] {
    [
        RuleCase {
            text: "If the amount is 40 percent or more of the customer's average monthly outgoing amount, hold it as mule activity and keep checking the rest.",
            when: json!({"fact":"txn.amount_pct_of_monthly_avg","op":"gte","value":40}),
            decision: "HOLD",
            facts: json!({"txn.amount_pct_of_monthly_avg":50}),
        },
        RuleCase {
            text: "Hold it for the analysts as mule activity when whether the payment was made in the customer's home city is false. Keep checking the rest.",
            when: json!({"fact":"txn.geo_is_home","op":"eq","value":false}),
            decision: "HOLD",
            facts: json!({"txn.geo_is_home":false}),
        },
        RuleCase {
            text: r#"If the customer's age band is 26-35 and the memo contains any of these, ignoring case: "bonus", "বেতন", decline it as mule activity and don't check any further rules."#,
            when: json!({"all":[{"fact":"event.customer.age_band","op":"eq","value":"26-35"},{"fact":"event.memo","op":"contains_any","value":["bonus","বেতন"]}]}),
            decision: "DECLINE",
            facts: json!({}),
        },
        RuleCase {
            text: "Decline it as mule activity if the hour a clock in Dhaka showed when it happened is 23 or more. Don't check any further rules.",
            when: json!({"fact":"txn.hour","op":"gte","value":23}),
            decision: "DECLINE",
            facts: json!({"txn.hour":23}),
        },
    ]
}

fn regression_start(session: &str, texts: &[&str]) -> Value {
    let mut opening = start(texts);
    opening["session_id"] = json!(session);
    opening["config"]["accounts"][0]["balance"] = json!(30_000);
    opening
}

fn regression_transfer(session: &str, age_band: &str) -> Value {
    let mut payment = transfer(2, 15_000);
    payment["session_id"] = json!(session);
    payment["ts"] = json!("2026-08-04T23:04:00+06:00");
    payment["received_at"] = payment["ts"].clone();
    payment["customer"]["avg_monthly_out"] = json!(30_000);
    payment["customer"]["age_band"] = json!(age_band);
    payment["geo"] = json!("Dhaka");
    payment["memo"] = json!("monthly বেতন");
    payment
}

async fn check_audit_cases(app: &Router) {
    for (index, case) in audit_cases().into_iter().enumerate() {
        let session = format!("audit-{index}");
        let opening = regression_start(&session, &[case.text]);
        let (status, reply) = deliver(app, &opening).await;
        assert_eq!(status, 200, "{session}: {reply}");
        let (status, reply) = deliver(app, &regression_transfer(&session, "26-35")).await;
        assert_eq!(status, 200);
        assert_eq!(reply["decision"], case.decision, "{session}: {reply}");
        assert_eq!(reply["reason_codes"], json!(["MULE_ACTIVITY"]));
        assert_eq!(reply["matched_rules"], json!(["rule-0"]));
        assert_eq!(reply["facts"], case.facts, "{session}: {reply}");
    }

    let age_test = &audit_cases()[2];
    let absent = "memo-matches-but-age-does-not";
    assert_eq!(
        deliver(app, &regression_start(absent, &[age_test.text]))
            .await
            .0,
        200
    );
    let (_, reply) = deliver(app, &regression_transfer(absent, "36-45")).await;
    assert_eq!(reply["decision"], "APPROVE");
    let missing = "age-matches-but-memo-does-not";
    assert_eq!(
        deliver(app, &regression_start(missing, &[age_test.text]))
            .await
            .0,
        200
    );
    let mut payment = regression_transfer(missing, "26-35");
    payment["memo"] = Value::Null;
    let (_, reply) = deliver(app, &payment).await;
    assert_eq!(reply["decision"], "APPROVE");
}

async fn mock_model(upstream: Router) -> AiClient {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    AiClient::from_config(&AiConfig {
        provider: "deepseek".to_owned(),
        model: "deepseek-flash".to_owned(),
        api_key: Some(uuid::Uuid::new_v4().to_string()),
    })
    .unwrap()
    .with_test_base_url(base_url)
}

fn model_reply(rules: Vec<Value>) -> Json<Value> {
    Json(
        json!({"id":"compiler-test", "object":"chat.completion", "created":1, "model":"deepseek-flash",
        "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":json!({"rules":rules}).to_string()}}]}),
    )
}

fn model_rule(when: Value) -> Value {
    json!({"when":when,"decision":"APPROVE","reason":"NONE","freeze":true,"stop":false})
}

#[tokio::test]
async fn audit_rules_still_work_when_the_provider_is_unavailable() {
    check_audit_cases(&app()).await;
}

#[tokio::test]
async fn six_rule_batch_uses_the_model_before_regex_and_caches_by_rule_text() {
    let checks = audit_cases();
    let mut texts: Vec<_> = checks.iter().map(|check| check.text).collect();
    texts.push("If the payment amount is at least 50000 Taka, approve it with no fraud reason and keep checking the rest.");
    texts.push("If a secret risk score is missing or null, hold it as mule activity and keep checking the rest.");
    let mut trees: Vec<_> = checks
        .into_iter()
        .map(|check| model_rule(check.when))
        .collect();
    trees.push(model_rule(
        json!({"fact":"event.amount","op":"gte","value":50_000}),
    ));
    trees.push(model_rule(
        json!({"fact":"event.undocumented_risk_score","op":"is_missing","value":null}),
    ));
    let call_count = Arc::new(AtomicUsize::new(0));
    let calls = call_count.clone();
    let expected = json!(texts);
    let client = mock_model(Router::new().route(
        "/chat/completions",
        post(move |Json(body): Json<Value>| async move {
            calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(body["temperature"].as_f64(), Some(0.0));
            assert_eq!(body["response_format"]["type"], "json_object");
            let system = body["messages"][0]["content"].as_str().unwrap();
            assert!(
                system.contains("Example payload")
                    && system.contains("Example response")
                    && system.contains("বেতন")
            );
            let input: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            assert_eq!(input["payload"]["texts"], expected);
            model_reply(trees)
        }),
    ))
    .await;
    let app = router_with_compiler(Arc::new(Compiler::with_client(Some(client))));
    let mut opening = regression_start("batch", &texts);
    opening["config"]["rules"]["rules"].as_array_mut().unwrap().push(json!({"id":"off","enabled":false,"priority":9,"text":"Do not send this disabled rule."}));
    assert_eq!(
        tokio::time::timeout(compiler::MODEL_BUDGET, deliver(&app, &opening))
            .await
            .unwrap()
            .0,
        200
    );
    check_audit_cases(&app).await;
    let missing = "last-rule";
    assert_eq!(
        deliver(&app, &regression_start(missing, &texts[5..]))
            .await
            .0,
        200
    );
    let (_, reply) = deliver(&app, &regression_transfer(missing, "26-35")).await;
    assert_eq!(reply["decision"], "HOLD");
    assert_eq!(reply["facts"], json!({}));
    assert_eq!(call_count.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn invalid_model_rules_are_retried_once_without_resending_valid_rules() {
    let tests = audit_cases();
    let texts = vec![tests[0].text, tests[1].text];
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let first_tree = tests[0].when.clone();
    let second = texts[1];
    let client = mock_model(Router::new().route(
        "/chat/completions",
        post(move |Json(body): Json<Value>| async move {
            let input: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            let invalid =
                model_rule(json!({"fact":"txn.geo_is_home","op":"gt","value":"not an integer"}));
            if counter.fetch_add(1, Ordering::Relaxed) == 0 {
                model_reply(vec![model_rule(first_tree), invalid])
            } else {
                assert_eq!(input["payload"]["texts"], json!([second]));
                model_reply(vec![invalid])
            }
        }),
    ))
    .await;
    let app = router_with_compiler(Arc::new(Compiler::with_client(Some(client))));
    assert_eq!(
        deliver(&app, &regression_start("retry", &texts)).await.0,
        200
    );
    let (_, response) = deliver(&app, &regression_transfer("retry", "26-35")).await;
    assert_eq!(response["matched_rules"], json!(["rule-0", "rule-1"]));
    assert_eq!(
        response["facts"],
        json!({"txn.amount_pct_of_monthly_avg":50,"txn.geo_is_home":false})
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn model_timeout_respects_the_remaining_request_budget() {
    let client =
        mock_model(Router::new().route("/chat/completions", post(std::future::pending::<String>)))
            .await;
    let compiler = Compiler::with_client(Some(client));
    let data = rules(&[audit_cases()[0].text]);
    let source = serde_json::from_value(data).unwrap();
    let deadline = Instant::now() + Duration::from_millis(75);
    let result = tokio::time::timeout(
        Duration::from_millis(500),
        compiler.compile(&source, deadline),
    )
    .await;
    assert!(result.unwrap().is_ok());
}

#[tokio::test]
async fn a_paraphrased_review_uses_the_model_once_and_replays_the_held_payment() {
    let text = "If the amount is at least 70 Taka, refer it to the analysts as mule activity and don't check any further rules.";
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let client = mock_model(Router::new().route(
        "/chat/completions",
        post(move |Json(body): Json<Value>| async move {
            count.fetch_add(1, Ordering::Relaxed);
            let input: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            assert_eq!(input["payload"]["texts"], json!([text]));
            model_reply(vec![
                json!({"when":{"fact":"event.amount","op":"gte","value":70},
                "decision":"HOLD","reason":"MULE_ACTIVITY","freeze":false,"stop":true}),
            ])
        }),
    ))
    .await;
    let app = router_with_compiler(Arc::new(Compiler::with_client(Some(client))));
    for id in ["review-a", "review-b"] {
        let mut opening = start(&[text, text]);
        opening["session_id"] = json!(id);
        opening["config"]["rules"]["rules"][0]["id"] = json!(id);
        assert_eq!(deliver(&app, &opening).await.0, 200);
        let mut payment = transfer(2, 70);
        payment["session_id"] = json!(id);
        let result = deliver(&app, &payment).await;
        assert_eq!(result.0, 200);
        assert_eq!(result.1["decision"], "HOLD");
        assert_eq!(result.1["matched_rules"], json!([id]));
        assert_eq!(result.1["reason_codes"], json!(["MULE_ACTIVITY"]));
        assert_eq!(result.1["actions"], json!([]));
        assert_eq!(result.1["balance_after"], 930);
        assert_eq!(deliver(&app, &payment).await, result);
    }
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn an_unresolved_or_contradictory_outcome_keeps_the_previous_rules() {
    let client = mock_model(Router::new().route(
        "/chat/completions",
        post(|| async {
            model_reply(vec![json!({"when":{"all":[]},"decision":"HOLD",
            "reason":"ACCOUNT_FROZEN","freeze":true,"stop":true})])
        }),
    ))
    .await;
    let app = router_with_compiler(Arc::new(Compiler::with_client(Some(client))));
    let mut opening = start(&[]);
    opening["config"]["rules"]["default"] = json!({"decision":"DECLINE","reason":"CARD_TESTING"});
    assert_eq!(deliver(&app, &opening).await.0, 200);
    for (seq, text) in [
        "If the amount is more than 10, send it for manual review as mule activity and keep checking the rest.",
        r#"If the memo is "as mule activity", hold it and keep checking the rest."#,
        "If the amount is more than 10, hold it as mule activity.",
    ].into_iter().enumerate() {
        let mut update = event(seq as u64 + 2, "RULES_UPDATE");
        update["rules"] = rules(&[text]);
        let failure = (422, json!({"error":"COMPILATION_FAILED"}));
        assert_eq!(deliver(&app, &update).await, failure);
        assert_eq!(deliver(&app, &update).await, failure);
    }
    let (_, reply) = deliver(&app, &transfer(5, 90)).await;
    assert_eq!(reply["decision"], "DECLINE");
    assert_eq!(reply["reason_codes"], json!(["CARD_TESTING"]));
    assert_eq!(reply["balance_after"], 1000);
}

#[tokio::test]
async fn a_fraud_family_in_an_undefined_fact_is_not_the_spoken_reason() {
    let app = app();
    let text = "If the account takeover risk score is missing or null, hold it as mule activity and keep checking the rest.";
    assert_eq!(deliver(&app, &start(&[text])).await.0, 200);
    let (_, reply) = deliver(&app, &transfer(2, 70)).await;
    assert_eq!(reply["facts"], json!({}));
    assert_eq!(reply["decision"], "HOLD");
    assert_eq!(reply["reason_codes"], json!(["MULE_ACTIVITY"]));
    let mut update = event(3, "RULES_UPDATE");
    update["rules"] = rules(&[
        "If the account takeover risk score is missing or null, hold it and keep checking the rest.",
    ]);
    assert_eq!(
        deliver(&app, &update).await,
        (422, json!({"error":"COMPILATION_FAILED"}))
    );
}

#[tokio::test]
async fn invalid_requests_leave_the_slot_free_and_duplicates_replay_the_original_body() {
    let app = app();
    assert_eq!(
        deliver(&app, &transfer(2, 70)).await,
        (400, json!({"error":"UNKNOWN_SESSION"}))
    );
    assert_eq!(
        deliver(&app, &start(&[])).await.1,
        json!({"decision":"ACK","actions":[],"reason_codes":["NONE"],"matched_rules":[]})
    );
    for (field, value, code) in [
        ("amount", json!(false), "INVALID_FIELD"),
        ("account_id", json!("A-no"), "UNKNOWN_ACCOUNT"),
        ("geo", Value::Null, "MISSING_FIELD"),
        ("type", json!("OTHER"), "UNKNOWN_TYPE"),
    ] {
        let mut invalid = transfer(2, 70);
        invalid[field] = value;
        assert_eq!(deliver(&app, &invalid).await, (400, json!({"error":code})));
    }
    let original = transfer(2, 70);
    let first = deliver(&app, &original).await;
    assert_eq!(first.1["balance_after"], 930);
    assert_eq!(
        deliver(&app, &transfer(3, 80)).await.1["balance_after"],
        850
    );
    assert_eq!(deliver(&app, &original).await, first);
    assert_eq!(
        deliver(&app, &transfer(2, 71)).await,
        (409, json!({"error":"PAYLOAD_MISMATCH"}))
    );
}

#[tokio::test]
async fn multiple_missing_slots_expire_together_and_sessions_do_not_block_each_other() {
    let app = app();
    deliver(&app, &start(&[])).await;
    let pending_app = app.clone();
    let future = tokio::spawn(async move { deliver(&pending_app, &transfer(8, 100)).await });
    let mut second = start(&[]);
    second["session_id"] = json!("second");
    assert_eq!(deliver(&app, &second).await.0, 200);
    let mut concurrent = transfer(2, 400);
    concurrent["session_id"] = json!("second");
    assert_eq!(deliver(&app, &concurrent).await.1["balance_after"], 600);
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_millis(450), future)
            .await
            .unwrap()
            .unwrap()
            .1["balance_after"],
        900
    );
    assert_eq!(
        deliver(&app, &transfer(4, 50)).await,
        (409, json!({"error":"STALE_SEQ"}))
    );
}

#[tokio::test]
async fn rush_hour_is_ordered_and_never_spends_the_same_money_twice() {
    let app = app();
    deliver(&app, &start(&[])).await;
    let deliveries = (2..32).rev().map(|seq| {
        let app = app.clone();
        async move { (seq, deliver(&app, &transfer(seq, 90)).await) }
    });
    for (seq, (status, body)) in futures_util::future::join_all(deliveries).await {
        assert_eq!(status, 200);
        if seq <= 12 {
            assert_eq!(body["balance_after"], 1000 - 90 * (seq - 1));
        } else {
            assert_eq!(body["reason_codes"], json!(["INSUFFICIENT_FUNDS"]));
            assert_eq!(body["balance_after"], 10);
        }
    }
}

#[tokio::test]
async fn holds_verdicts_and_fraud_labels_survive_replacements() {
    let app = app();
    let hold = "If the amount is at least 70 Taka, hold it for the analysts as mule activity and keep checking the rest.";
    assert_eq!(deliver(&app, &start(&[hold])).await.0, 200);
    assert_eq!(deliver(&app, &transfer(2, 90)).await.1["decision"], "HOLD");
    assert_eq!(
        deliver(&app, &transfer(3, 80)).await.1["reason_codes"],
        json!(["HOLD_CAPACITY_EXCEEDED"])
    );
    let mut verdict = event(4, "ANALYST_VERDICT");
    verdict["ref_seq"] = json!(2);
    verdict["verdict"] = json!("FRAUD");
    deliver(&app, &verdict).await;
    let mut update = event(5, "RULES_UPDATE");
    update["rules"] = rules(&[
        "If the payee is a confirmed fraudster, decline it as mule activity and freeze the account, and don't check any further rules.",
    ]);
    assert_eq!(deliver(&app, &update).await.0, 200);
    let decision = deliver(&app, &transfer(6, 50)).await.1;
    assert_eq!(decision["balance_after"], 920);
    assert_eq!(
        decision["facts"],
        json!({"counterparty.confirmed_fraud":true})
    );
    assert_eq!(
        decision["actions"],
        json!([{"type":"FREEZE","account_id":"A-a"}])
    );
    assert_eq!(
        deliver(&app, &transfer(7, 2000)).await.1["reason_codes"],
        json!(["ACCOUNT_FROZEN"])
    );
}

#[tokio::test]
async fn overlapping_matches_keep_reasons_in_order_and_choose_the_strongest_decision() {
    let app = app();
    let texts = [
        "If the amount is at least 5, hold it as card testing and keep checking the rest.",
        "If the amount is more than 6, decline it as mule activity and keep checking the rest.",
        "If the amount is more than 7, approve it as card testing and don't check any further rules.",
    ];
    assert_eq!(deliver(&app, &start(&texts)).await.0, 200);
    let body = deliver(&app, &transfer(2, 30)).await.1;
    assert_eq!(body["decision"], "DECLINE");
    assert_eq!(
        body["reason_codes"],
        json!(["CARD_TESTING", "MULE_ACTIVITY"])
    );
    assert_eq!(body["matched_rules"], json!(["rule-0", "rule-1", "rule-2"]));
}

#[tokio::test]
async fn bad_json_and_non_objects_get_the_exact_error_body() {
    let app = app();
    for input in ["{", "[]", "null"] {
        let response = app
            .clone()
            .oneshot(Request::post("/decide").body(Body::from(input)).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
        assert_eq!(
            serde_json::from_slice::<Value>(&to_bytes(response.into_body(), 128).await.unwrap())
                .unwrap(),
            json!({"error":"MALFORMED_JSON"})
        );
    }
}

#[tokio::test]
async fn failed_rules_consume_their_slot_and_retry_with_the_same_response() {
    let app = app();
    let mut opening = start(&[
        "Check whether the unrecognized gadget oscillates, then hold it as mule activity and keep checking the rest.",
    ]);
    opening["config"]["rules"]["default"] = json!({"decision":"HOLD","reason":"MULE_ACTIVITY"});
    let failure = (422, json!({"error":"COMPILATION_FAILED"}));
    assert_eq!(deliver(&app, &opening).await, failure);
    assert_eq!(deliver(&app, &opening).await, failure);
    assert_eq!(deliver(&app, &transfer(2, 60)).await.1["decision"], "HOLD");
    let mut update = event(3, "RULES_UPDATE");
    update["rules"] = rules(&[
        "If the amount is at least 21, decline it as card testing and keep checking the rest.",
    ]);
    assert_eq!(deliver(&app, &update).await.0, 200);
    let mut invalid = event(4, "RULES_UPDATE");
    invalid["rules"] = opening["config"]["rules"].clone();
    assert_eq!(deliver(&app, &invalid).await, failure);
    assert_eq!(
        deliver(&app, &transfer(5, 32)).await.1["decision"],
        "DECLINE"
    );
}

#[tokio::test]
async fn a_legitimate_verdict_credits_an_internal_payee_once_and_credits_bypass_freezes() {
    let app = app();
    let t =
        "If the amount is at least 10, hold it as card testing and don't check any further rules.";
    deliver(&app, &start(&[t])).await;
    assert_eq!(
        deliver(&app, &transfer(2, 65)).await.1["balance_after"],
        935
    );
    for seq in [3, 4] {
        let mut verdict = event(seq, "ANALYST_VERDICT");
        verdict["ref_seq"] = json!(2);
        verdict["verdict"] = json!("LEGIT");
        deliver(&app, &verdict).await;
    }
    let mut receiver = transfer(5, 40);
    receiver["account_id"] = json!("A-b");
    receiver["customer"]["id"] = json!("C-b");
    receiver["counterparty"]["account_id"] = json!("A-a");
    assert_eq!(deliver(&app, &receiver).await.1["balance_after"], 25);
    let mut update = event(6, "RULES_UPDATE");
    update["rules"] = rules(&[
        "If the amount is at least 1, decline it as mule activity and freeze the account, and don't check any further rules.",
    ]);
    deliver(&app, &update).await;
    assert_eq!(
        deliver(&app, &transfer(7, 10)).await.1["decision"],
        "DECLINE"
    );
    let mut credit = event(8, "SALARY_CREDIT");
    credit["account_id"] = json!("A-a");
    credit["customer"] = transfer(8, 1)["customer"].clone();
    credit["amount"] = json!(40);
    credit["source"] = json!("work");
    let reply = deliver(&app, &credit).await.1;
    assert_eq!(reply["decision"], "APPROVE");
    assert_eq!(reply["balance_after"], 1015);
    assert!(reply.get("facts").is_none());
}

#[test]
fn history_features_distinguish_window_edges_current_events_keys_and_missing_values() {
    use super::facts::Context;
    let make = |seq: u64, minute: u64, amount: u64| {
        let mut e = transfer(seq, amount);
        let t = format!("2026-08-04T22:{minute:02}:05+06:00");
        e["ts"] = json!(t);
        e["received_at"] = json!(t);
        e
    };
    let mut at_edge = make(2, 10, 21);
    at_edge["memo"] = json!("older note");
    let history: Vec<_> = [make(1, 9, 500), at_edge, make(3, 16, 38)]
        .into_iter()
        .map(|e| Arc::new(Event::parse(e).unwrap()))
        .collect();
    let mut raw = make(4, 20, 4_500_000_000);
    raw["merchant"] = json!({"country":"extra field"});
    let e = Event::parse(raw).unwrap();
    let fraud = std::collections::HashSet::new();
    let ctx = Context {
        event: &e,
        history: &history,
        balance: 9_000_000_000,
        fraud_payees: &fraud,
    };
    for (name, expected) in [
        ("f.out_count_10m", json!(2)),
        ("f.out_sum_30m_inc", json!(4_500_000_559u64)),
        ("f.out_sum_30m", json!(559)),
        ("f.payers_60m", json!(1)),
        ("f.card_30m", Value::Null),
        ("f.last_memo", Value::Null),
        ("f.tr_max_60m", json!(500)),
        ("f.mins_since_out", json!(4)),
        ("txn.amount_pct_of_monthly_avg", json!(450_000_000_000u64)),
        ("event.merchant.country", Value::Null),
        ("counterparty.first_seen_days", Value::Null),
    ] {
        assert_eq!(ctx.fact(name), expected, "{name}");
    }
}

#[test]
fn typed_comparisons_preserve_missing_values_unicode_and_empty_lists() {
    use super::rules::Op;
    assert!(!Op::NotIn.test(&Value::Null, &json!([])));
    assert!(!Op::Neq.test(&json!(true), &json!(1)));
    assert!(Op::NotIn.test(&json!(7), &json!(["7"])));
    assert!(Op::IsMissing.test(&Value::Null, &json!(12)));
    assert!(Op::ContainsAny.test(&json!("CAFÉ"), &json!(["cafe\u{301}"])));
    assert!(Op::ContainsAny.test(&json!(""), &json!([""])));
    assert!(!Op::ContainsAny.test(&json!(5), &json!([""])));
}

#[tokio::test]
async fn replay_external_practice_night() {
    let Ok(path) = std::env::var("NIGHT_WATCH_FIXTURE") else {
        return;
    };
    let night: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let app = app();
    let deliveries = night["deliveries"].as_array().unwrap();
    let check = |delivery: Value, app: Router| async move {
        let (status, mut actual) = deliver(&app, &delivery["event"]).await;
        assert_eq!(json!(status), delivery["status"]);
        let mut expected = delivery["body"].clone();
        if expected
            .as_object_mut()
            .unwrap()
            .remove("explanation")
            .is_some()
        {
            assert!(
                !actual
                    .as_object_mut()
                    .unwrap()
                    .remove("explanation")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .is_empty()
            );
        }
        assert_eq!(actual, expected, "seq {}", delivery["event"]["seq"]);
    };
    let mut i = 0;
    while i < deliveries.len() {
        let d = &deliveries[i];
        if d["wave"] == "ooo" {
            let order = night["waves"][d["block"].as_u64().unwrap() as usize]["order"]
                .as_array()
                .unwrap();
            futures_util::future::join_all(order.iter().map(|seq| {
                check(
                    deliveries
                        .iter()
                        .find(|d| d["event"]["seq"] == *seq)
                        .unwrap()
                        .clone(),
                    app.clone(),
                )
            }))
            .await;
            i += order.len();
        } else {
            check(d.clone(), app.clone()).await;
            i += 1;
        }
    }
}
