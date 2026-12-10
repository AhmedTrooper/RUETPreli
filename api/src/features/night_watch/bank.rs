use super::{
    Reply, WatchError,
    compiler::Compiler,
    event::{Event, INCOMING, Opening},
    facts::Context,
    rules::{Decision, LiveRules, Outcome},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use tokio::time::Instant;

struct Hold {
    source: String,
    payee: Option<String>,
    amount: i128,
}
pub struct Bank {
    balances: HashMap<String, i128>,
    frozen: HashSet<String>,
    fraud_payees: HashSet<String>,
    holds: HashMap<u64, Hold>,
    capacity: u64,
    used: HashMap<i64, u64>,
    history: Vec<Arc<Event>>,
    rules: LiveRules,
}

impl Bank {
    pub fn new(opening: Opening, default: Outcome) -> Self {
        Self {
            balances: opening.balances,
            capacity: opening.capacity,
            frozen: HashSet::new(),
            fraud_payees: HashSet::new(),
            holds: HashMap::new(),
            used: HashMap::new(),
            history: Vec::new(),
            rules: LiveRules::new(default, Vec::new()),
        }
    }

    pub fn known_accounts(&self, e: &Event) -> bool {
        !e.is_money()
            || e.text("account_id")
                .is_some_and(|id| self.balances.contains_key(id))
                && e.internal_payee()
                    .is_none_or(|id| self.balances.contains_key(id))
    }

    pub async fn apply(&mut self, e: Arc<Event>, compiler: &Compiler, deadline: Instant) -> Reply {
        let result = if let Some(source) = &e.rules {
            match compiler.compile(source, deadline).await {
                Ok(compiled) => {
                    self.rules = compiled;
                    Ok(ack())
                }
                Err(_) => Err(WatchError::CompilationFailed),
            }
        } else if e.is_money() {
            Ok(self.payment(&e))
        } else {
            if e.kind == "ANALYST_VERDICT" {
                self.verdict(&e)
            }
            Ok(ack())
        };
        self.history.push(e);
        result
    }

    fn adjust(&mut self, id: &str, delta: i128) {
        if let Some(balance) = self.balances.get_mut(id) {
            *balance = balance.saturating_add(delta)
        }
    }

    fn verdict(&mut self, e: &Event) {
        let Some(seq) = e.raw["ref_seq"].as_u64() else {
            return;
        };
        let fraud = e.text("verdict") == Some("FRAUD");
        if let Some(hold) = self.holds.remove(&seq) {
            if fraud {
                self.adjust(&hold.source, hold.amount)
            } else if let Some(payee) = hold.payee {
                self.adjust(&payee, hold.amount)
            }
        }
        if fraud
            && let Ok(i) = self.history.binary_search_by_key(&seq, |e| e.seq)
            && self.history[i].kind == "TRANSFER"
            && let Some(payee) = self.history[i].text("counterparty.account_id")
        {
            self.fraud_payees.insert(payee.to_owned());
        }
    }

    fn payment(&mut self, e: &Event) -> Value {
        let account = e.text("account_id").unwrap_or_default();
        let amount = e.amount().unwrap_or_default();
        let balance = self.balances.get(account).copied().unwrap_or_default();
        if INCOMING.contains(&e.kind) {
            self.adjust(account, amount);
            return system_money(
                "APPROVE",
                "NONE",
                self.balances[account],
                "Incoming funds credited",
            );
        }
        if self.frozen.contains(account) {
            return system_money(
                "DECLINE",
                "ACCOUNT_FROZEN",
                balance,
                "The source account is frozen",
            );
        }
        if amount > balance {
            return system_money(
                "DECLINE",
                "INSUFFICIENT_FUNDS",
                balance,
                "The available balance is below the requested amount",
            );
        }
        let ctx = Context {
            event: e,
            history: &self.history,
            balance,
            fraud_payees: &self.fraud_payees,
        };
        let mut result = self.rules.evaluate(&ctx);
        if result.decision == Decision::Hold {
            let used = self
                .used
                .entry(e.ts.timestamp().div_euclid(3600))
                .or_default();
            if *used >= self.capacity {
                result.decision = Decision::Approve;
                result.reasons = vec!["HOLD_CAPACITY_EXCEEDED".into()];
            } else {
                *used += 1;
            }
        }
        let mut actions = Vec::new();
        match result.decision {
            Decision::Approve => {
                self.adjust(account, -amount);
                if let Some(payee) = e.internal_payee() {
                    self.adjust(payee, amount)
                }
            }
            Decision::Hold => {
                self.adjust(account, -amount);
                self.holds.insert(
                    e.seq,
                    Hold {
                        source: account.into(),
                        payee: e.internal_payee().map(str::to_owned),
                        amount,
                    },
                );
            }
            Decision::Decline if result.freeze => {
                self.frozen.insert(account.into());
                actions.push(json!({"type":"FREEZE","account_id":account}));
            }
            Decision::Decline => (),
        }
        let source = if result.matched.is_empty() {
            "ruleset default".into()
        } else {
            format!("matched {}", result.matched.join(", "))
        };
        let explanation = format!(
            "{}: {} ({}).",
            result.decision.name(),
            source,
            result.reasons.join(", ")
        );
        json!({"decision":result.decision.name(),"reason_codes":result.reasons,"matched_rules":result.matched,"actions":actions,"facts":result.facts,"balance_after":self.balances[account],"explanation":explanation})
    }
}

fn ack() -> Value {
    json!({"decision":"ACK","reason_codes":["NONE"],"matched_rules":[],"actions":[]})
}
fn system_money(decision: &str, reason: &str, balance: i128, explanation: &str) -> Value {
    json!({"decision":decision,"reason_codes":[reason],"matched_rules":[],"actions":[],"balance_after":balance,"explanation":explanation})
}
