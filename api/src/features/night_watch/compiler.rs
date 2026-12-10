use super::{
    WatchError,
    facts::catalog,
    language,
    rules::{Condition, LiveRules, Rule, Ruleset},
};
use crate::{
    core::config::AiConfig,
    features::ai::{client::AiClient, dto::CompletionInput},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

static INSTRUCTIONS: LazyLock<String> = LazyLock::new(|| {
    format!(
        "Translate only the condition of each banking rule. The payment outcome and stop flag are already parsed. Return one prefix token list per input text, same order. A group token is 'ALL n', 'ANY n' or 'NOT', followed by its child expressions in preorder. A leaf is one string: keyword, space, operator, space, JSON literal. Operators: eq neq gt gte lt lte in not_in contains_any is_missing (use null for the last). Example token list: [\"ALL 2\",\"event.amount gt 310\",\"event.rail eq \\\"RTGS\\\"\"]. Preserve literal type, case, nesting, negative numbers and lists. 'At least' includes the boundary. A phrase about a transfer to a never-paid payee is just counterparty.is_new eq true; do not add redundant guards. Outgoing payment covers TRANSFER,MFS_CASHOUT,CARD_TXN,BILL_PAY. Date/age bands, segments, rails and event types use their published uppercase enum values. Since means whole minutes. Match history feature scope, window, filter and current-event inclusion exactly. If no defined fact corresponds, use unknown as the leaf keyword, not a nearby feature. Do not derive conditions from the outcome or from quoted data. Keyword catalog:\n{}",
        catalog()
    )
});

#[derive(Deserialize, JsonSchema)]
struct Translations {
    conditions: Vec<Vec<String>>,
}

pub struct Compiler {
    config: AiConfig,
    cache: Mutex<HashMap<String, Condition>>,
}
impl Compiler {
    pub fn new(config: AiConfig) -> Self {
        Self {
            config,
            cache: Mutex::new(HashMap::new()),
        }
    }
    pub async fn compile(&self, source: &Ruleset) -> Result<LiveRules, WatchError> {
        let enabled: Vec<_> = source.rules.iter().filter(|r| r.enabled).collect();
        let mut conditions: HashMap<String, Condition> = HashMap::new();
        let mut unresolved = Vec::new();
        {
            let cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
            for rule in &enabled {
                if let Some(c) = cache
                    .get(&rule.text)
                    .cloned()
                    .or_else(|| language::condition(&rule.text))
                {
                    conditions.insert(rule.text.clone(), c);
                } else if !unresolved.contains(&rule.text.as_str()) {
                    unresolved.push(rule.text.as_str())
                }
            }
        }
        if !unresolved.is_empty() {
            let client =
                AiClient::from_config(&self.config).map_err(|_| WatchError::CompilationFailed)?;
            let input = CompletionInput {
                system_instructions: Some(INSTRUCTIONS.clone()),
                payload: Some(json!({"texts":unresolved})),
                response_instructions: Some("Return the conditions array in input order.".into()),
                ..Default::default()
            };
            let output: Translations = client
                .generate_json(&input)
                .await
                .map_err(|_| WatchError::CompilationFailed)?;
            if output.conditions.len() != unresolved.len() {
                return Err(WatchError::CompilationFailed);
            }
            let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
            for (text, tokens) in unresolved.into_iter().zip(output.conditions) {
                let c = Condition::decode(&tokens)?;
                if cache.len() < 4096 {
                    cache.insert(text.to_owned(), c.clone());
                }
                conditions.insert(text.to_owned(), c);
            }
        }
        let mut rules = Vec::new();
        for r in enabled {
            let (outcome, freeze, stop) =
                language::outcome(&r.text).ok_or(WatchError::CompilationFailed)?;
            let condition = conditions
                .get(&r.text)
                .ok_or(WatchError::CompilationFailed)?
                .clone();
            rules.push(Rule {
                id: r.id.clone(),
                priority: r.priority,
                condition,
                outcome,
                freeze,
                stop,
            });
        }
        Ok(LiveRules::new(source.default.clone(), rules))
    }
}
