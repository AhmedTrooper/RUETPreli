use super::{WatchError, rules::Ruleset};
use chrono::{DateTime, FixedOffset, NaiveDate};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

pub const OUTGOING: &[&str] = &["TRANSFER", "MFS_CASHOUT", "CARD_TXN", "BILL_PAY"];
pub const INCOMING: &[&str] = &["SALARY_CREDIT", "REMITTANCE_IN"];
pub const TYPES: &[&str] = &[
    "TRANSFER",
    "MFS_CASHOUT",
    "CARD_TXN",
    "BILL_PAY",
    "SALARY_CREDIT",
    "REMITTANCE_IN",
    "LOGIN",
    "SIM_SWAP",
    "DEVICE_CHANGE",
    "PASSWORD_RESET",
    "BENEFICIARY_ADD",
    "ANALYST_VERDICT",
    "SESSION_START",
    "RULES_UPDATE",
    "SESSION_END",
];
pub const EVENT_FIELDS: &[&str] = &[
    "type",
    "amount",
    "account_id",
    "customer.id",
    "customer.segment",
    "customer.age_band",
    "customer.account_age_days",
    "customer.last_active_days",
    "customer.avg_monthly_out",
    "customer.home_geo",
    "geo",
    "device_id",
    "rail",
    "memo",
    "counterparty.account_id",
    "counterparty.bank",
    "counterparty.name",
    "counterparty.first_seen",
    "agent_id",
    "card_id",
    "merchant.id",
    "merchant.category",
    "merchant.country",
    "entry_mode",
    "biller_category",
    "source",
    "source_country",
    "success",
    "old_device_id",
    "new_device_id",
    "method",
    "beneficiary.account_id",
    "beneficiary.bank",
    "beneficiary.name",
    "ref_seq",
    "verdict",
];

pub struct Opening {
    pub balances: HashMap<String, i128>,
    pub capacity: u64,
    pub gap: Duration,
}

pub struct Event {
    pub raw: Value,
    pub kind: &'static str,
    pub seq: u64,
    pub ts: DateTime<FixedOffset>,
    pub rules: Option<Ruleset>,
    pub opening: Option<Opening>,
}

pub fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}

pub fn number(v: &Value) -> Option<i128> {
    v.as_number()?.as_i128()
}

fn required<'a>(v: &'a Value, name: &str) -> Result<&'a Value, WatchError> {
    v.get(name)
        .filter(|v| !v.is_null())
        .ok_or(WatchError::MissingField)
}

fn string<'a>(v: &'a Value, name: &str) -> Result<&'a str, WatchError> {
    required(v, name)?.as_str().ok_or(WatchError::InvalidField)
}

fn object<'a>(v: &'a Value, name: &str) -> Result<&'a Value, WatchError> {
    let v = required(v, name)?;
    if v.is_object() {
        Ok(v)
    } else {
        Err(WatchError::InvalidField)
    }
}

fn strings(v: &Value, names: &[&str]) -> Result<(), WatchError> {
    for name in names {
        string(v, name)?;
    }
    Ok(())
}

fn choice(v: &Value, name: &str, choices: &[&str]) -> Result<(), WatchError> {
    if choices.contains(&string(v, name)?) {
        Ok(())
    } else {
        Err(WatchError::InvalidField)
    }
}

fn unsigned(v: &Value, name: &str) -> Result<u64, WatchError> {
    required(v, name)?.as_u64().ok_or(WatchError::InvalidField)
}

fn money(v: &Value, name: &str) -> Result<i128, WatchError> {
    number(required(v, name)?)
        .filter(|n| *n >= 0)
        .ok_or(WatchError::InvalidField)
}

fn timestamp(v: &Value, name: &str) -> Result<DateTime<FixedOffset>, WatchError> {
    let s = string(v, name)?;
    if s.len() != 25 || !s.ends_with("+06:00") || s.as_bytes()[10] != b'T' {
        return Err(WatchError::InvalidField);
    }
    DateTime::parse_from_rfc3339(s).map_err(|_| WatchError::InvalidField)
}

fn ruleset(v: &Value) -> Result<Ruleset, WatchError> {
    let rules = object(v, "rules")?;
    serde_json::from_value(rules.clone()).map_err(|_| WatchError::InvalidField)
}

impl Opening {
    fn parse(v: &Value) -> Result<Self, WatchError> {
        if timestamp(v, "night_end")? < timestamp(v, "night_start")? {
            return Err(WatchError::InvalidField);
        }
        let capacity = unsigned(v, "hold_capacity_per_hour")?;
        let gap = Duration::from_millis(unsigned(v, "gap_timeout_ms")?);
        let accounts = required(v, "accounts")?
            .as_array()
            .ok_or(WatchError::InvalidField)?;
        let mut balances = HashMap::new();
        for account in accounts {
            if !account.is_object() {
                return Err(WatchError::InvalidField);
            }
            string(account, "customer_id")?;
            let id = string(account, "account_id")?;
            if balances
                .insert(id.to_owned(), money(account, "balance")?)
                .is_some()
            {
                return Err(WatchError::InvalidField);
            }
        }
        Ok(Self {
            balances,
            capacity,
            gap,
        })
    }
}

impl Event {
    pub fn parse(raw: Value) -> Result<Self, WatchError> {
        if !raw.is_object() {
            return Err(WatchError::MalformedJson);
        }
        string(&raw, "session_id")?;
        let seq = unsigned(&raw, "seq")?;
        let name = string(&raw, "type")?;
        let kind = TYPES
            .iter()
            .copied()
            .find(|s| *s == name)
            .ok_or(WatchError::UnknownType)?;
        if seq == 0 || (kind == "SESSION_START" && seq != 1) {
            return Err(WatchError::InvalidField);
        }
        let ts = timestamp(&raw, "ts")?;
        if timestamp(&raw, "received_at")? < ts {
            return Err(WatchError::InvalidField);
        }
        let mut rules = None;
        let mut opening = None;
        match kind {
            "SESSION_START" => {
                let cfg = object(&raw, "config")?;
                opening = Some(Opening::parse(cfg)?);
                rules = Some(ruleset(cfg)?);
            }
            "RULES_UPDATE" => rules = Some(ruleset(&raw)?),
            "SESSION_END" => (),
            "ANALYST_VERDICT" => {
                if unsigned(&raw, "ref_seq")? == 0 {
                    return Err(WatchError::InvalidField);
                }
                choice(&raw, "verdict", &["FRAUD", "LEGIT"])?;
            }
            _ => validate_customer_event(kind, &raw)?,
        }
        Ok(Self {
            raw,
            seq,
            kind,
            ts,
            opening,
            rules,
        })
    }

    pub fn field(&self, path: &str) -> Option<&Value> {
        let applies = match path.split('.').next()? {
            "account_id" | "amount" => self.is_money(),
            "rail" | "counterparty" => self.kind == "TRANSFER",
            "memo" => matches!(self.kind, "TRANSFER" | "MFS_CASHOUT"),
            "merchant" | "card_id" | "entry_mode" => self.kind == "CARD_TXN",
            "device_id" => matches!(self.kind, "LOGIN" | "PASSWORD_RESET" | "TRANSFER"),
            "geo" => matches!(self.kind, "LOGIN" | "TRANSFER" | "MFS_CASHOUT"),
            "agent_id" => self.kind == "MFS_CASHOUT",
            "biller_category" => self.kind == "BILL_PAY",
            "source" => self.kind == "SALARY_CREDIT",
            "source_country" => self.kind == "REMITTANCE_IN",
            "beneficiary" => self.kind == "BENEFICIARY_ADD",
            "success" => self.kind == "LOGIN",
            "method" => self.kind == "PASSWORD_RESET",
            "old_device_id" | "new_device_id" => self.kind == "DEVICE_CHANGE",
            "ref_seq" | "verdict" => self.kind == "ANALYST_VERDICT",
            "customer" => !matches!(
                self.kind,
                "SESSION_START" | "SESSION_END" | "RULES_UPDATE" | "ANALYST_VERDICT"
            ),
            _ => true,
        };
        if applies { at(&self.raw, path) } else { None }
    }
    pub fn text(&self, path: &str) -> Option<&str> {
        self.field(path)?.as_str()
    }
    pub fn amount(&self) -> Option<i128> {
        number(self.field("amount")?)
    }
    pub fn is_money(&self) -> bool {
        OUTGOING.contains(&self.kind) || INCOMING.contains(&self.kind)
    }
    pub fn internal_payee(&self) -> Option<&str> {
        if self.kind == "TRANSFER" && self.text("rail") == Some("INTERNAL") {
            self.text("counterparty.account_id")
        } else {
            None
        }
    }
}

fn validate_customer_event(kind: &str, raw: &Value) -> Result<(), WatchError> {
    let c = object(raw, "customer")?;
    strings(c, &["id", "home_geo"])?;
    choice(
        c,
        "segment",
        &[
            "STUDENT",
            "SALARIED",
            "BUSINESS",
            "ELDERLY",
            "EXPAT_FAMILY",
            "GENERAL",
        ],
    )?;
    choice(c, "age_band", &["18-25", "26-35", "36-45", "46-59", "60+"])?;
    for name in ["account_age_days", "last_active_days", "avg_monthly_out"] {
        money(c, name)?;
    }
    if OUTGOING.contains(&kind) || INCOMING.contains(&kind) {
        string(raw, "account_id")?;
        if money(raw, "amount")? == 0 {
            return Err(WatchError::InvalidField);
        }
    }
    match kind {
        "TRANSFER" => {
            strings(raw, &["device_id", "geo"])?;
            choice(raw, "rail", &["NPSB", "BEFTN", "RTGS", "INTERNAL"])?;
            let cp = object(raw, "counterparty")?;
            strings(cp, &["account_id", "bank", "name"])?;
            let date = cp.get("first_seen").ok_or(WatchError::MissingField)?;
            if !date.is_null() {
                let s = date.as_str().ok_or(WatchError::InvalidField)?;
                if s.len() != 10 || NaiveDate::parse_from_str(s, "%Y-%m-%d").is_err() {
                    return Err(WatchError::InvalidField);
                }
            }
        }
        "CARD_TXN" => {
            string(raw, "card_id")?;
            choice(raw, "entry_mode", &["POS", "ONLINE"])?;
            strings(object(raw, "merchant")?, &["id", "category", "country"])?;
        }
        "MFS_CASHOUT" => strings(raw, &["agent_id", "geo"])?,
        "BILL_PAY" => {
            string(raw, "biller_category")?;
        }
        "SALARY_CREDIT" => {
            string(raw, "source")?;
        }
        "REMITTANCE_IN" => {
            string(raw, "source_country")?;
        }
        "LOGIN" => {
            strings(raw, &["geo", "device_id"])?;
            required(raw, "success")?
                .as_bool()
                .ok_or(WatchError::InvalidField)?;
        }
        "DEVICE_CHANGE" => strings(raw, &["old_device_id", "new_device_id"])?,
        "PASSWORD_RESET" => strings(raw, &["device_id", "method"])?,
        "BENEFICIARY_ADD" => strings(object(raw, "beneficiary")?, &["account_id", "bank", "name"])?,
        _ => (),
    }
    if matches!(kind, "TRANSFER" | "MFS_CASHOUT")
        && raw
            .get("memo")
            .is_some_and(|v| !v.is_null() && !v.is_string())
    {
        return Err(WatchError::InvalidField);
    }
    Ok(())
}
