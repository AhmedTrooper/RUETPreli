use super::rules::{Condition, Decision, Op};
use regex::{Captures, Regex};
use serde_json::{Value, json};
use std::sync::LazyLock;

static QUOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""(?:\\.|[^"\\])*""#).unwrap());
static KINDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\([^()]*\b(?:transfers?|cash-outs?|card payments?|logins?)\b[^()]*\)").unwrap()
});
static WINDOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d+) minutes?\b").unwrap());
static PREFIX_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(no more than|at most|at least|more than|less than) (?:the number )?(-?\d+)\b")
        .unwrap()
});
static SUFFIX_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(-?\d+) (?:taka |percent |minutes? |days? |hours? |times? )?(?:ago )?(or_more|or_less)\b",
    )
    .unwrap()
});
const REASON_PHRASE: &str = r"\b(?:as (?:an? )?(?<family>account takeover|mule activity|social engineering scam|card testing|dormant reactivation)|with no fraud reason)\b";
static REASON: LazyLock<Regex> = LazyLock::new(|| Regex::new(REASON_PHRASE).unwrap());
static OUTCOME_VERB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"\b(approve|hold|decline)(?: it| the (?:payment|transaction|event))?[, ]+(?:for the analysts[, ]+)?{REASON_PHRASE}")).unwrap()
});
const LIST_OPERATORS: [&str; 3] = ["contains any of these", "is none of", "is one of"];

fn masked(text: &str) -> (String, Vec<String>) {
    let mut values = Vec::new();
    let text = QUOTES.replace_all(text, |m: &Captures<'_>| {
        let n = values.len();
        values.push(
            serde_json::from_str::<String>(&m[0]).unwrap_or_else(|_| m[0].trim_matches('"').into()),
        );
        format!(" quoted{n} ")
    });
    (
        text.to_lowercase()
            .replace('’', "'")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        values,
    )
}

#[derive(Clone, Copy)]
pub(super) struct SpokenOutcome {
    pub decision: Option<Decision>,
    pub reason: &'static str,
    pub freeze: bool,
    pub stop: bool,
}

pub(super) fn outcome(text: &str) -> Option<SpokenOutcome> {
    let (s, _) = masked(text);
    let clause = OUTCOME_VERB.captures(&s).or_else(|| REASON.captures(&s))?;
    let reason = match clause.name("family").map(|word| word.as_str()) {
        Some("account takeover") => "ACCOUNT_TAKEOVER",
        Some("mule activity") => "MULE_ACTIVITY",
        Some("social engineering scam") => "SOCIAL_ENGINEERING_SCAM",
        Some("card testing") => "CARD_TESTING",
        Some("dormant reactivation") => "DORMANT_REACTIVATION",
        None => "NONE",
        _ => return None,
    };
    let stop = if s.contains("don't check any further rules")
        || s.contains("do not check any further rules")
    {
        true
    } else if s.contains("keep checking the rest") {
        false
    } else {
        return None;
    };
    Some(SpokenOutcome {
        decision: decision_start(&s).map(|(_, decision)| decision),
        reason,
        freeze: s.contains("freeze the account"),
        stop,
    })
}
fn decision_start(s: &str) -> Option<(usize, Decision)> {
    if let Some(captures) = OUTCOME_VERB.captures(s) {
        let verb = captures.get(1)?;
        let decision = match verb.as_str() {
            "approve" => Decision::Approve,
            "hold" => Decision::Hold,
            "decline" => Decision::Decline,
            _ => return None,
        };
        return Some((verb.start(), decision));
    }
    [
        ("approve it", Decision::Approve),
        ("hold it", Decision::Hold),
        ("decline it", Decision::Decline),
    ]
    .into_iter()
    .filter_map(|(p, d)| s.find(p).map(|i| (i, d)))
    .min_by_key(|(i, _)| *i)
}

pub fn condition(text: &str) -> Option<Condition> {
    let (s, quotes) = masked(text);
    let (i, _) = decision_start(&s)?;
    let before = s[..i].trim_matches(|c: char| c.is_whitespace() || ",;:".contains(c));
    let condition = if before.is_empty() || before == "then" {
        let offset = [" when ", " if ", " whenever "]
            .into_iter()
            .filter_map(|word| s.find(word).map(|index| (index, word.len())))
            .min()?;
        let rest = &s[offset.0 + offset.1..];
        let condition = rest.split('.').next()?;
        [
            " and keep checking the rest",
            " and don't check any further rules",
            " and do not check any further rules",
        ]
        .iter()
        .find_map(|suffix| condition.strip_suffix(suffix))
        .unwrap_or(condition)
    } else {
        before.trim_end_matches("then")
    };
    let condition = KINDS
        .replace_all(condition, " ")
        .replace("or more", "or_more")
        .replace("or less", "or_less")
        .replace("missing or null", "missing_or_null")
        .replace("on top of both of those ", "");
    parse_group(&condition, &quotes, 0)
}

fn parse_group(s: &str, quotes: &[String], depth: usize) -> Option<Condition> {
    if depth > 10 {
        return None;
    }
    let mut s = s.trim_matches(|c: char| c.is_whitespace() || ",;:.".contains(c));
    for prefix in ["if ", "when ", "whenever ", "and ", "then "] {
        s = s.strip_prefix(prefix).unwrap_or(s).trim()
    }
    if s.contains("empty list of conditions") {
        return if s.starts_with("all ") {
            Some(Condition::All(vec![]))
        } else if s.starts_with("any ") {
            Some(Condition::Any(vec![]))
        } else {
            None
        };
    }
    if let Some(rest) = s.strip_prefix("it is not the case that ") {
        return Some(Condition::Not(Box::new(parse_group(
            rest,
            quotes,
            depth + 1,
        )?)));
    }
    let list_start = LIST_OPERATORS
        .iter()
        .filter_map(|marker| s.find(marker))
        .min();
    let list = list_start.is_some();
    let group = |s: &str, sep: &str, any: bool| {
        let children = s
            .split(sep)
            .map(|part| parse_group(part, quotes, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        Some(if any {
            Condition::Any(children)
        } else {
            Condition::All(children)
        })
    };
    if let Some((intro, rest)) = s.split_once(':')
        && (intro.contains("things")
            || intro.contains("all of these")
            || intro.contains("any one of these"))
    {
        let sep = if rest.contains(';') { ";" } else { "," };
        if list {
            return None;
        }
        return group(rest, sep, intro.contains("any one"));
    }
    if !list && s.contains(',') {
        return group(s, ",", false);
    }
    if !list && s.contains(';') {
        return group(s, ";", false);
    }
    if let Some(list_start) = list_start {
        let (body, offset, separator, any) = if let Some(rest) = s.strip_prefix("either ") {
            (rest, "either ".len(), " or ", true)
        } else if let Some(rest) = s.strip_prefix("both ") {
            (rest, "both ".len(), " and ", false)
        } else {
            (s, 0, " and ", false)
        };
        for (index, _) in body.match_indices(separator) {
            let right = &body[index + separator.len()..];
            if index + offset < list_start
                || LIST_OPERATORS.iter().any(|marker| right.contains(marker))
                || !right.starts_with("quoted") && right.contains(" is ")
            {
                let left = parse_group(&body[..index], quotes, depth + 1)?;
                let right = parse_group(right, quotes, depth + 1)?;
                return Some(if any {
                    Condition::Any(vec![left, right])
                } else {
                    Condition::All(vec![left, right])
                });
            }
        }
        return leaf(body, quotes);
    }
    if let Some(rest) = s.strip_prefix("either ") {
        return group(rest, " or ", true);
    }
    if let Some(rest) = s.strip_prefix("both ") {
        return group(rest, " and ", false);
    }
    if s.contains(" and ") {
        return group(s, " and ", false);
    }
    if s.contains(" or ") {
        return group(s, " or ", true);
    }
    leaf(s, quotes)
}

fn keyword(s: &str) -> Option<&'static str> {
    let w = WINDOW
        .captures_iter(s)
        .last()
        .and_then(|m| m[1].parse::<i64>().ok());
    let failed = s.contains("fail") || s.contains("unsuccessful");
    let sum = s.contains("sum") || s.contains("total amount") || s.contains("combined amount");
    let latest = s.contains("latest") || s.contains("last ") || s.contains("most recent");
    if s.contains("sim") && (s.contains("swapp") || s.contains("swap")) {
        return Some("f.mins_since_sim_swap");
    }
    if failed && (s.contains("log in") || s.contains("login") || s.contains("log-in")) {
        if s.contains("minutes since") || s.contains("minutes ago") {
            return Some("f.mins_since_fail");
        }
        if s.contains("same device") || s.contains("this device") {
            return Some(if w == Some(30) {
                "f.dev_fail_30m"
            } else {
                "unknown"
            });
        }
        return Some(match w? {
            20 => "f.failed_logins_20m",
            25 => "f.failed_25m",
            30 => "f.failed_logins_30m",
            45 => "f.failed_logins_45m",
            60 => "f.failed_logins_60m",
            _ => "unknown",
        });
    }
    if s.contains("outgoing payment") {
        if s.contains("minutes since") || s.contains("minutes ago") {
            return Some("f.mins_since_out");
        }
        return Some(if sum {
            match w? {
                15 => "f.out_sum_15m",
                30 if s.contains("including") || s.contains("also counts") => "f.out_sum_30m_inc",
                30 => "f.out_sum_30m",
                60 => "f.out_sum_60m",
                90 => "f.out_sum_90m",
                _ => "unknown",
            }
        } else {
            match w? {
                10 => "f.out_count_10m",
                15 => "f.out_count_15m",
                20 => "f.out_count_20m",
                25 => "f.out_count_25m",
                30 => "f.out_count_30m",
                60 => "f.out_cnt_60m",
                _ => "unknown",
            }
        });
    }
    if s.contains("payee") || s.contains("beneficiary") {
        if s.contains("confirm") && (s.contains("fraud") || s.contains("fraudster")) {
            return Some("counterparty.confirmed_fraud");
        }
        if (s.contains("never paid") || s.contains("payee is new") || s.contains("new payee"))
            && w.is_none()
        {
            return Some("counterparty.is_new");
        }
        if s.contains("added") && s.contains("beneficiar") {
            return Some("counterparty.mins_since_beneficiary_add");
        }
        if s.contains("days") && s.contains("first paid") {
            return Some("counterparty.first_seen_days");
        }
    }
    if latest && s.contains("memo") {
        return Some(if s.contains("cash-out") {
            "f.last_out_memo"
        } else {
            "f.last_memo"
        });
    }
    if latest && s.contains("reset method") {
        return Some("f.last_reset_method");
    }
    if latest && s.contains("new device") {
        return Some("f.new_device");
    }
    if s.contains("minutes since") || s.contains("minutes ago") {
        if s.contains("device change") {
            return Some("f.mins_since_device_change");
        }
        if s.contains("password") && s.contains("reset") {
            return Some("f.mins_since_reset");
        }
        if s.contains("successful login") {
            return Some("f.mins_since_login");
        }
    }
    if let Some(w) = w {
        return window_feature(s, w, sum);
    }
    let names = [
        ("available balance", "account.balance"),
        ("available funds", "account.balance"),
        ("could still spend", "account.balance"),
        ("percent", "txn.amount_pct_of_monthly_avg"),
        ("monthly outgoing", "event.customer.avg_monthly_out"),
        ("clock", "txn.hour"),
        ("hour of", "txn.hour"),
        ("is at home", "txn.geo_is_home"),
        ("at their home", "txn.geo_is_home"),
        ("made in the customer's home city", "txn.geo_is_home"),
        ("made outside the customer's home city", "txn.geo_is_home"),
        ("age band", "event.customer.age_band"),
        ("aged ", "event.customer.age_band"),
        ("segment", "event.customer.segment"),
        ("elderly customer", "event.customer.segment"),
        ("student customer", "event.customer.segment"),
        ("last active", "event.customer.last_active_days"),
        ("last activity", "event.customer.last_active_days"),
        ("account was opened", "event.customer.account_age_days"),
        ("account age", "event.customer.account_age_days"),
        ("merchant's country", "event.merchant.country"),
        ("merchant country", "event.merchant.country"),
        ("merchant's category", "event.merchant.category"),
        ("merchant category", "event.merchant.category"),
        ("merchant id", "event.merchant.id"),
        ("biller category", "event.biller_category"),
        ("entry mode", "event.entry_mode"),
        ("payee's bank", "event.counterparty.bank"),
        ("payee's name", "event.counterparty.name"),
        ("payee account", "event.counterparty.account_id"),
        ("payee's account", "event.counterparty.account_id"),
        ("customer's usual city", "event.customer.home_geo"),
        ("home city", "event.customer.home_geo"),
        ("device id", "event.device_id"),
        ("agent id", "event.agent_id"),
        ("card id", "event.card_id"),
        ("memo", "event.memo"),
        ("rail", "event.rail"),
        ("sent by", "event.rail"),
        ("amount", "event.amount"),
        ("risk score", "unknown"),
    ];
    names
        .into_iter()
        .find(|(p, _)| s.contains(p))
        .map(|(_, f)| f)
        .or_else(|| event_type(s).map(|_| "event.type"))
}

fn window_feature(s: &str, w: i64, sum: bool) -> Option<&'static str> {
    let max = s.contains("largest")
        || s.contains("maximum")
        || s.contains("highest")
        || s.contains("biggest");
    let distinct = s.contains("different") || s.contains("distinct");
    let includes = s.contains("including this")
        || s.contains("including the current")
        || s.contains("current event also counts")
        || s.contains("this one also counts");
    let transfer = s.contains("transfer");
    let card = s.contains("card payment") || s.contains("card transaction");
    let cash = s.contains("cash-out") || s.contains("cash out");
    let login = s.contains("login") || s.contains("log-in");
    Some(if card && !cash && !transfer {
        if max {
            match (w, includes) {
                (120, true) => "f.card_max_120m",
                (30, false) => "f.card_max_30m",
                _ => return None,
            }
        } else if s.contains("100")
            && (s.contains("at most 100")
                || s.contains("100 taka or_less")
                || s.contains("100 or_less"))
        {
            if w == 10 {
                "f.small_card_10m"
            } else {
                "unknown"
            }
        } else if !sum {
            match w {
                5 => "f.card_cnt_5m",
                10 => "f.card_count_10m",
                15 => "f.card_txn_15m",
                30 => "f.card_30m",
                _ => "unknown",
            }
        } else {
            return None;
        }
    } else if cash && !transfer {
        if distinct && s.contains("agent") && w == 90 {
            "f.agents_90m"
        } else if max && w == 45 {
            "f.cash_max_45m"
        } else if w == 60 && s.contains("customer") {
            "f.cash_count_60m"
        } else if w == 10 && s.contains("account") {
            "f.cashouts_10m"
        } else {
            return None;
        }
    } else if transfer && cash && w == 60 && s.contains("device") && s.contains("10000") {
        "f.dev_big_60m"
    } else if login && transfer && w == 60 && distinct && s.contains("device") {
        "f.dev_people_60m"
    } else if login && transfer && w == 60 && sum {
        "f.cust_amt_60m"
    } else if login && distinct && s.contains("device") && w == 60 {
        "f.devices_60m"
    } else if transfer && max && w == 60 {
        "f.tr_max_60m"
    } else if transfer
        && sum
        && w == 90
        && (s.contains("never paid") || s.contains("new payee") || s.contains("missing_or_null"))
    {
        "f.out_new_sum_90m"
    } else if distinct
        && (s.contains("payee") || s.contains("recipient"))
        && (s.contains("sender")
            || s.contains("sending account")
            || s.contains("source account")
            || s.contains("account"))
    {
        match (w, includes) {
            (30, true) => "f.cp_senders_30m",
            (15, true) => "f.senders_15m",
            (60, true) => "f.senders_to_cp_60m",
            (60, false) => "f.payers_60m",
            _ => return None,
        }
    } else if s.contains("bill payment") && w == 20 && !sum {
        "f.bills_20m"
    } else {
        return None;
    })
}

fn event_type(s: &str) -> Option<&'static str> {
    [
        ("transfer", "TRANSFER"),
        ("mfs cash-out", "MFS_CASHOUT"),
        ("card payment", "CARD_TXN"),
        ("bill payment", "BILL_PAY"),
        ("login", "LOGIN"),
    ]
    .into_iter()
    .find(|(p, _)| s.contains(p))
    .map(|(_, k)| k)
}

fn numeric(s: &str) -> Option<(Op, Value)> {
    let mut found = Vec::new();
    for m in PREFIX_NUMBER.captures_iter(s) {
        let op = match &m[1] {
            "at least" => Op::Gte,
            "more than" => Op::Gt,
            "less than" => Op::Lt,
            _ => Op::Lte,
        };
        found.push((op, json!(m[2].parse::<i128>().ok()?)));
    }
    for m in SUFFIX_NUMBER.captures_iter(s) {
        found.push((
            if &m[2] == "or_more" { Op::Gte } else { Op::Lte },
            json!(m[1].parse::<i128>().ok()?),
        ));
    }
    if found.len() == 1 { found.pop() } else { None }
}

fn literal(s: &str, quotes: &[String]) -> Option<Value> {
    let s = s.trim_matches(|c: char| c.is_whitespace() || ":,.".contains(c));
    let s = s
        .strip_prefix("the string ")
        .or_else(|| s.strip_prefix("the number "))
        .unwrap_or(s);
    if let Some(index) = s.strip_prefix("quoted") {
        return quotes
            .get(index.trim().parse::<usize>().ok()?)
            .cloned()
            .map(Value::String);
    }
    if let Ok(v) = serde_json::from_str::<Value>(s) {
        return Some(v);
    }
    let word = match s
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("an ")
    {
        "elderly" => "ELDERLY",
        "students" | "student" => "STUDENT",
        "salaried" => "SALARIED",
        "business" => "BUSINESS",
        "general" => "GENERAL",
        "expat family" => "EXPAT_FAMILY",
        "online" => "ONLINE",
        "point of sale" | "pos" => "POS",
        "npsb" => "NPSB",
        "beftn" => "BEFTN",
        "rtgs" => "RTGS",
        "internal" => "INTERNAL",
        "transfer" => "TRANSFER",
        "card payment" => "CARD_TXN",
        "bill payment" => "BILL_PAY",
        "mfs cash-out" => "MFS_CASHOUT",
        "login" => "LOGIN",
        "60+" => "60+",
        "18-25" => "18-25",
        "26-35" => "26-35",
        "36-45" => "36-45",
        "46-59" => "46-59",
        _ => return None,
    };
    Some(json!(word))
}

fn leaf(s: &str, quotes: &[String]) -> Option<Condition> {
    let key = keyword(s)?;
    let make = |op, v| Some(Condition::Leaf(key.into(), op, v));
    if s.ends_with("missing_or_null") {
        return make(Op::IsMissing, Value::Null);
    }
    if key == "event.customer.age_band" && s.contains("aged 60 or_more") {
        return make(Op::Eq, json!("60+"));
    }
    for (marker, op) in LIST_OPERATORS
        .into_iter()
        .zip([Op::ContainsAny, Op::NotIn, Op::In])
    {
        if let Some((_, values)) = s.split_once(marker) {
            if values.contains("empty list") {
                return make(op, json!([]));
            }
            let values = values
                .split_once(':')
                .map(|(_, v)| v)
                .unwrap_or(values)
                .trim();
            let values = values.replace(" or ", ", ").replace(" and ", ", ");
            let list = values
                .split(',')
                .filter(|v| !v.trim().is_empty())
                .map(|v| literal(v, quotes))
                .collect::<Option<Vec<_>>>()?;
            return make(op, Value::Array(list));
        }
    }
    if let Some((op, v)) = numeric(s) {
        return make(op, v);
    }
    for (m, op) in [
        (" is not equal to ", Op::Neq),
        (" is something other than ", Op::Neq),
        (" is equal to ", Op::Eq),
        (" equals ", Op::Eq),
        (" is ", Op::Eq),
    ] {
        if let Some((_, rhs)) = s.rsplit_once(m)
            && let Some(v) = literal(rhs, quotes)
        {
            return make(op, v);
        }
    }
    match key {
        "counterparty.is_new" | "counterparty.confirmed_fraud" | "txn.geo_is_home" => make(
            Op::Eq,
            json!(!s.contains("false") && !s.contains("outside the customer's home city")),
        ),
        "event.type" => make(Op::Eq, json!(event_type(s)?)),
        "event.rail" => make(Op::Eq, literal(s.split("sent by ").nth(1)?, quotes)?),
        "event.customer.segment" if s.contains("elderly") => make(Op::Eq, json!("ELDERLY")),
        "event.customer.segment" if s.contains("student") => make(Op::Eq, json!("STUDENT")),
        _ => None,
    }
}
