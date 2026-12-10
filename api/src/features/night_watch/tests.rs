use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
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
