use super::{
    event::{EVENT_FIELDS, number},
    facts::{Context, is_derived},
};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum Decision {
    Approve,
    Hold,
    Decline,
}
impl Decision {
    pub fn name(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Hold => "HOLD",
            Self::Decline => "DECLINE",
        }
    }
}

#[derive(Deserialize, Clone)]
pub struct Outcome {
    pub decision: Decision,
    pub reason: String,
}
#[derive(Deserialize)]
pub struct Ruleset {
    pub default: Outcome,
    pub rules: Vec<SpokenRule>,
}
#[derive(Deserialize)]
pub struct SpokenRule {
    pub id: String,
    pub priority: i64,
    pub enabled: bool,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Eq,
    Neq,
    Gt,
    Gte,
    Lt,
    Lte,
    In,
    NotIn,
    ContainsAny,
    IsMissing,
}

impl Op {
    fn accepts_literal(self, value: &Value) -> bool {
        fn scalar(value: &Value) -> bool {
            value.is_null() || value.is_boolean() || value.is_string() || number(value).is_some()
        }

        match self {
            Self::Eq | Self::Neq => scalar(value),
            Self::Gt | Self::Gte | Self::Lt | Self::Lte => number(value).is_some(),
            Self::In | Self::NotIn => value
                .as_array()
                .is_some_and(|items| items.iter().all(scalar)),
            Self::ContainsAny => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            // The rule language ignores the operand of is_missing.
            Self::IsMissing => true,
        }
    }

    pub fn test(self, fact: &Value, value: &Value) -> bool {
        if matches!(self, Self::IsMissing) {
            return fact.is_null();
        }
        if fact.is_null() {
            return false;
        }
        match self {
            Self::Eq | Self::Neq => {
                let same = (fact.is_string() && value.is_string())
                    || (fact.is_boolean() && value.is_boolean())
                    || (number(fact).is_some() && number(value).is_some());
                same && ((fact == value) == matches!(self, Self::Eq))
            }
            Self::In | Self::NotIn => value
                .as_array()
                .is_some_and(|values| values.contains(fact) == matches!(self, Self::In)),
            Self::ContainsAny => {
                let (Some(text), Some(words)) = (fact.as_str(), value.as_array()) else {
                    return false;
                };
                let text = fold(text);
                words.iter().all(Value::is_string)
                    && words
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|s| text.contains(&fold(s)))
            }
            Self::IsMissing => fact.is_null(),
            op => number(fact)
                .zip(number(value))
                .is_some_and(|(a, b)| match op {
                    Self::Gt => a > b,
                    Self::Gte => a >= b,
                    Self::Lt => a < b,
                    Self::Lte => a <= b,
                    _ => false,
                }),
        }
    }
}
fn fold(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase()
}

#[derive(Clone)]
pub enum Condition {
    Leaf(String, Op, Value),
    All(Vec<Self>),
    Any(Vec<Self>),
    Not(Box<Self>),
}

#[derive(Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum ModelCondition {
    Leaf {
        fact: String,
        op: Op,
        #[schemars(schema_with = "literal_schema")]
        value: Value,
    },
    All {
        all: Vec<Self>,
    },
    Any {
        any: Vec<Self>,
    },
    Not {
        not: Box<Self>,
    },
}

fn literal_schema(_: &mut SchemaGenerator) -> Schema {
    let scalar = json!({"type":["integer","string","boolean","null"]});
    json_schema!({"anyOf":[scalar,{"type":"array","items":scalar}]})
}

impl ModelCondition {
    pub fn into_condition(self, depth: usize) -> Option<Condition> {
        if depth > 5 {
            return None;
        }
        let children = |nodes: Vec<Self>| {
            nodes
                .into_iter()
                .map(|node| node.into_condition(depth + 1))
                .collect::<Option<Vec<_>>>()
        };
        match self {
            Self::Leaf { fact, op, value } if op.accepts_literal(&value) => {
                let known = is_derived(&fact)
                    || fact
                        .strip_prefix("event.")
                        .is_some_and(|name| EVENT_FIELDS.contains(&name));
                let fact = if known { fact } else { "unknown".to_owned() };
                Some(Condition::Leaf(fact, op, value))
            }
            Self::Leaf { .. } => None,
            Self::All { all } => children(all).map(Condition::All),
            Self::Any { any } => children(any).map(Condition::Any),
            Self::Not { not } => Some(Condition::Not(Box::new(not.into_condition(depth + 1)?))),
        }
    }
}

impl Condition {
    fn keywords(&self, set: &mut BTreeSet<String>) {
        match self {
            Self::Leaf(name, _, _) => {
                if is_derived(name) {
                    set.insert(name.clone());
                }
            }
            Self::All(children) | Self::Any(children) => {
                for c in children {
                    c.keywords(set)
                }
            }
            Self::Not(child) => child.keywords(set),
        }
    }
    fn matches(&self, ctx: &Context<'_>, facts: &Map<String, Value>) -> bool {
        match self {
            Self::Leaf(name, op, v) => match facts.get(name) {
                Some(f) => op.test(f, v),
                None => op.test(&ctx.fact(name), v),
            },
            Self::All(children) => children.iter().all(|c| c.matches(ctx, facts)),
            Self::Any(children) => children.iter().any(|c| c.matches(ctx, facts)),
            Self::Not(c) => !c.matches(ctx, facts),
        }
    }
}

pub struct Rule {
    pub id: String,
    pub priority: i64,
    pub condition: Condition,
    pub outcome: Outcome,
    pub freeze: bool,
    pub stop: bool,
}
pub struct LiveRules {
    rules: Vec<Rule>,
    keywords: BTreeSet<String>,
    default: Outcome,
}
pub struct Evaluation {
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub matched: Vec<String>,
    pub freeze: bool,
    pub facts: Map<String, Value>,
}

impl LiveRules {
    pub fn new(default: Outcome, mut rules: Vec<Rule>) -> Self {
        rules.sort_by(|a, b| (a.priority, &a.id).cmp(&(b.priority, &b.id)));
        let mut keywords = BTreeSet::new();
        for r in &rules {
            r.condition.keywords(&mut keywords)
        }
        Self {
            rules,
            keywords,
            default,
        }
    }
    pub fn evaluate(&self, ctx: &Context<'_>) -> Evaluation {
        let facts = self
            .keywords
            .iter()
            .map(|key| (key.clone(), ctx.fact(key)))
            .collect();
        let mut reasons = Vec::new();
        let mut matched = Vec::new();
        let mut decision = None;
        let mut freeze = false;
        for rule in &self.rules {
            if rule.condition.matches(ctx, &facts) {
                matched.push(rule.id.clone());
                decision = Some(
                    rule.outcome
                        .decision
                        .max(decision.unwrap_or(Decision::Approve)),
                );
                if rule.outcome.reason != "NONE" && !reasons.contains(&rule.outcome.reason) {
                    reasons.push(rule.outcome.reason.clone())
                }
                freeze |= rule.freeze && rule.outcome.decision == Decision::Decline;
                if rule.stop {
                    break;
                }
            }
        }
        if matched.is_empty() {
            reasons.push(self.default.reason.clone())
        } else if reasons.is_empty() {
            reasons.push("NONE".into())
        }
        Evaluation {
            decision: decision.unwrap_or(self.default.decision),
            reasons,
            matched,
            freeze,
            facts,
        }
    }
}
