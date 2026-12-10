use super::event::{EVENT_FIELDS, Event, OUTGOING, number};
use chrono::{NaiveDate, Timelike};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};

const ACCOUNT: &str = "account_id";
const CUSTOMER: &str = "customer.id";
const PAYEE: &str = "counterparty.account_id";
const CARD: &str = "card_id";
const DEVICE: &str = "device_id";
const TRANSFER: &[&str] = &["TRANSFER"];
const CASH: &[&str] = &["MFS_CASHOUT"];
const CARDS: &[&str] = &["CARD_TXN"];
const LOGINS: &[&str] = &["LOGIN"];
const RESETS: &[&str] = &["PASSWORD_RESET"];
const DEVICE_CHANGES: &[&str] = &["DEVICE_CHANGE"];

pub const BUILTINS: &[(&str, &str)] = &[
    ("account.balance", "available funds before the payment"),
    ("txn.hour", "local Dhaka clock hour"),
    ("txn.geo_is_home", "payment location equals home location"),
    (
        "txn.amount_pct_of_monthly_avg",
        "payment as whole percent of normal monthly spending",
    ),
    (
        "counterparty.is_new",
        "transfer to a payee this customer has never paid",
    ),
    (
        "counterparty.first_seen_days",
        "Dhaka calendar days since first payment to payee",
    ),
    (
        "counterparty.confirmed_fraud",
        "payee confirmed fraudulent by analysts",
    ),
    (
        "counterparty.mins_since_beneficiary_add",
        "minutes since customer last added this payee as beneficiary",
    ),
];

#[derive(Clone, Copy, Debug)]
enum Measure {
    Count,
    Sum,
    Max,
    Distinct(&'static str),
    Since,
    Last(&'static str),
}
#[derive(Clone, Copy, Debug)]
enum Filter {
    All,
    Failed,
    Success,
    AtLeast(i128),
    AtMost(i128),
    NewPayee,
}

struct Feature {
    key: &'static str,
    kinds: &'static [&'static str],
    minutes: Option<i64>,
    current: bool,
    measure: Measure,
    filter: Filter,
}

static FEATURES: LazyLock<HashMap<String, Feature>> = LazyLock::new(|| {
    use Filter::*;
    use Measure::*;
    let mut defs = HashMap::new();
    let mut add = |name: String, key, kinds, minutes, current, measure, filter| {
        defs.insert(
            format!("f.{name}"),
            Feature {
                key,
                kinds,
                minutes,
                current,
                measure,
                filter,
            },
        );
    };
    for (name, key, kinds, w, current, measure, filter) in [
        (
            "agents_90m",
            ACCOUNT,
            CASH,
            90,
            true,
            Distinct("agent_id"),
            All,
        ),
        (
            "bills_20m",
            ACCOUNT,
            &["BILL_PAY"][..],
            20,
            false,
            Count,
            All,
        ),
        ("card_30m", CARD, CARDS, 30, false, Count, All),
        ("card_cnt_5m", CARD, CARDS, 5, false, Count, All),
        ("card_count_10m", CARD, CARDS, 10, false, Count, All),
        ("card_max_120m", CARD, CARDS, 120, true, Max, All),
        ("card_max_30m", CARD, CARDS, 30, false, Max, All),
        ("card_txn_15m", CARD, CARDS, 15, false, Count, All),
        ("cash_count_60m", CUSTOMER, CASH, 60, false, Count, All),
        ("cash_max_45m", ACCOUNT, CASH, 45, false, Max, All),
        ("cashouts_10m", ACCOUNT, CASH, 10, false, Count, All),
        (
            "cp_senders_30m",
            PAYEE,
            TRANSFER,
            30,
            true,
            Distinct(ACCOUNT),
            All,
        ),
        (
            "cust_amt_60m",
            CUSTOMER,
            &["TRANSFER", "LOGIN"][..],
            60,
            false,
            Sum,
            All,
        ),
        (
            "dev_big_60m",
            DEVICE,
            &["TRANSFER", "MFS_CASHOUT"][..],
            60,
            false,
            Count,
            AtLeast(10000),
        ),
        ("dev_fail_30m", DEVICE, LOGINS, 30, false, Count, Failed),
        (
            "dev_people_60m",
            DEVICE,
            &["LOGIN", "TRANSFER"][..],
            60,
            false,
            Distinct(CUSTOMER),
            All,
        ),
        (
            "devices_60m",
            CUSTOMER,
            LOGINS,
            60,
            false,
            Distinct(DEVICE),
            All,
        ),
        ("failed_25m", CUSTOMER, LOGINS, 25, false, Count, Failed),
        ("out_cnt_60m", ACCOUNT, OUTGOING, 60, false, Count, All),
        (
            "out_new_sum_90m",
            ACCOUNT,
            TRANSFER,
            90,
            false,
            Sum,
            NewPayee,
        ),
        ("out_sum_30m_inc", ACCOUNT, OUTGOING, 30, true, Sum, All),
        (
            "payers_60m",
            PAYEE,
            TRANSFER,
            60,
            false,
            Distinct(ACCOUNT),
            All,
        ),
        (
            "senders_15m",
            PAYEE,
            TRANSFER,
            15,
            true,
            Distinct(ACCOUNT),
            All,
        ),
        (
            "senders_to_cp_60m",
            PAYEE,
            TRANSFER,
            60,
            true,
            Distinct(ACCOUNT),
            All,
        ),
        ("small_card_10m", CARD, CARDS, 10, false, Count, AtMost(100)),
        ("tr_max_60m", ACCOUNT, TRANSFER, 60, false, Max, All),
    ] {
        add(name.into(), key, kinds, Some(w), current, measure, filter);
    }
    for w in [20, 30, 45, 60] {
        add(
            format!("failed_logins_{w}m"),
            CUSTOMER,
            LOGINS,
            Some(w),
            false,
            Count,
            Failed,
        );
    }
    for w in [10, 15, 20, 25, 30] {
        add(
            format!("out_count_{w}m"),
            ACCOUNT,
            OUTGOING,
            Some(w),
            false,
            Count,
            All,
        );
    }
    for w in [15, 30, 60, 90] {
        add(
            format!("out_sum_{w}m"),
            ACCOUNT,
            OUTGOING,
            Some(w),
            false,
            Sum,
            All,
        );
    }
    for (name, key, kinds, measure, filter) in [
        ("last_memo", ACCOUNT, TRANSFER, Last("memo"), All),
        (
            "last_out_memo",
            ACCOUNT,
            &["TRANSFER", "MFS_CASHOUT"][..],
            Last("memo"),
            All,
        ),
        ("last_reset_method", CUSTOMER, RESETS, Last("method"), All),
        (
            "new_device",
            CUSTOMER,
            DEVICE_CHANGES,
            Last("new_device_id"),
            All,
        ),
        (
            "mins_since_device_change",
            CUSTOMER,
            DEVICE_CHANGES,
            Since,
            All,
        ),
        ("mins_since_fail", CUSTOMER, LOGINS, Since, Failed),
        ("mins_since_login", CUSTOMER, LOGINS, Since, Success),
        ("mins_since_out", ACCOUNT, OUTGOING, Since, All),
        ("mins_since_reset", CUSTOMER, RESETS, Since, All),
        (
            "mins_since_sim_swap",
            CUSTOMER,
            &["SIM_SWAP"][..],
            Since,
            All,
        ),
    ] {
        add(name.into(), key, kinds, None, false, measure, filter);
    }
    defs
});

pub fn catalog() -> String {
    let mut entries:Vec<_>=FEATURES.iter().map(|(name,f)| format!("{name}: {:?}, same {}, events {}, filter {:?}, window {:?} minutes, include current {}",f.measure,f.key,f.kinds.join("/"),f.filter,f.minutes,f.current)).collect();
    entries.sort();
    entries.extend(BUILTINS.iter().map(|(k, v)| format!("{k}: {v}")));
    entries.push(format!(
        "Event paths (prefix event.): {}",
        EVENT_FIELDS.join(", ")
    ));
    entries.join("\n")
}

pub fn is_derived(name: &str) -> bool {
    FEATURES.contains_key(name) || BUILTINS.iter().any(|(k, _)| *k == name)
}

fn matches_filter(e: &Event, filter: Filter) -> bool {
    match filter {
        Filter::All => true,
        Filter::Failed => e.raw["success"] == false,
        Filter::Success => e.raw["success"] == true,
        Filter::AtLeast(n) => e.amount().is_some_and(|a| a >= n),
        Filter::AtMost(n) => e.amount().is_some_and(|a| a <= n),
        Filter::NewPayee => e
            .field("counterparty.first_seen")
            .is_none_or(Value::is_null),
    }
}

impl Feature {
    fn compute(&self, current: &Event, history: &[Arc<Event>]) -> Value {
        let Some(key) = current.field(self.key).filter(|v| !v.is_null()) else {
            return Value::Null;
        };
        let oldest = self
            .minutes
            .map_or(i64::MIN, |w| current.ts.timestamp() - w * 60);
        let mut events = std::iter::once(current)
            .filter(|_| self.current)
            .chain(history.iter().rev().map(AsRef::as_ref))
            .take_while(|e| e.ts.timestamp() >= oldest)
            .filter(|e| {
                self.kinds.contains(&e.kind)
                    && e.field(self.key) == Some(key)
                    && matches_filter(e, self.filter)
            });
        match self.measure {
            Measure::Count => json!(events.count()),
            Measure::Sum => json!(
                events
                    .filter_map(Event::amount)
                    .fold(0i128, i128::saturating_add)
            ),
            Measure::Max => json!(events.filter_map(Event::amount).max()),
            Measure::Distinct(path) => json!(
                events
                    .filter_map(|e| e.field(path))
                    .filter(|v| !v.is_null())
                    .map(Value::to_string)
                    .collect::<HashSet<_>>()
                    .len()
            ),
            Measure::Last(path) => events
                .next()
                .and_then(|e| e.field(path))
                .cloned()
                .unwrap_or_default(),
            Measure::Since => json!(events.next().map(|e| (current.ts - e.ts).num_minutes())),
        }
    }
}

pub struct Context<'a> {
    pub event: &'a Event,
    pub history: &'a [Arc<Event>],
    pub balance: i128,
    pub fraud_payees: &'a HashSet<String>,
}

impl Context<'_> {
    pub fn fact(&self, name: &str) -> Value {
        let e = self.event;
        if let Some(path) = name.strip_prefix("event.") {
            return if EVENT_FIELDS.contains(&path) {
                e.field(path).cloned().unwrap_or_default()
            } else {
                Value::Null
            };
        }
        if let Some(feature) = FEATURES.get(name) {
            return feature.compute(e, self.history);
        }
        match name {
            "account.balance" => json!(self.balance),
            "txn.hour" => json!(e.ts.hour()),
            "txn.geo_is_home" => json!(
                e.text("geo")
                    .map(|geo| Some(geo) == e.text("customer.home_geo"))
            ),
            "txn.amount_pct_of_monthly_avg" => json!(
                e.amount().unwrap_or_default().saturating_mul(100)
                    / e.field("customer.avg_monthly_out")
                        .and_then(number)
                        .unwrap_or(1)
                        .max(1)
            ),
            _ if e.kind != "TRANSFER" => Value::Null,
            "counterparty.is_new" => json!(e.raw["counterparty"]["first_seen"].is_null()),
            "counterparty.first_seen_days" => json!(
                e.text("counterparty.first_seen")
                    .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                    .map(|d| (e.ts.date_naive() - d).num_days())
            ),
            "counterparty.confirmed_fraud" => {
                json!(e.text(PAYEE).is_some_and(|p| self.fraud_payees.contains(p)))
            }
            "counterparty.mins_since_beneficiary_add" => json!(
                self.history
                    .iter()
                    .rev()
                    .find(|p| p.kind == "BENEFICIARY_ADD"
                        && p.text(CUSTOMER) == e.text(CUSTOMER)
                        && p.text("beneficiary.account_id") == e.text(PAYEE))
                    .map(|p| (e.ts - p.ts).num_minutes())
            ),
            _ => Value::Null,
        }
    }
}
