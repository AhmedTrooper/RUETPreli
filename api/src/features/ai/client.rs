use super::dto::{
    AiConnection, AiGenerateRequest, AiGenerateResponse, CompletionInput, ResponseCheck,
};
use crate::core::{AppError, config::AiConfig};
use rig_core::{
    completion::{CompletionRequest, FinishReason, Reasoning},
    error::ProviderError,
    providers::{anthropic::Anthropic, deepseek, gemini::Gemini, openai::OpenAI},
};
use schemars::{JsonSchema, Schema, schema_for};
use serde::de::DeserializeOwned;
use serde_json::json;
use std::time::{Duration, Instant};

const PROVIDER_TIMEOUT: Duration = Duration::from_secs(6);

enum Provider {
    DeepSeek(OpenAI),
    Gemini(Gemini),
    Anthropic(Anthropic),
    OpenAi(OpenAI),
}

impl Provider {
    fn name(&self) -> &'static str {
        match self {
            Self::DeepSeek(_) => "deepseek",
            Self::Gemini(_) => "gemini",
            Self::Anthropic(_) => "anthropic",
            Self::OpenAi(_) => "openai",
        }
    }
}

pub struct AiClient {
    provider: Provider,
    model: String,
}

impl AiClient {
    pub fn from_config(config: &AiConfig) -> Result<Self, AppError> {
        let model = config.model.trim();
        if model.is_empty() {
            return Err(AppError::AiUnavailable("Set AI_MODEL on the API service"));
        }
        let key = config
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .ok_or(AppError::AiUnavailable("Set AI_API_KEY on the API service"))?
            .to_owned();
        let provider = match config.provider.trim().to_ascii_lowercase().as_str() {
            "deepseek" => Provider::DeepSeek(deepseek::new(key)),
            "gemini" => Provider::Gemini(Gemini::new(key)),
            "anthropic" => Provider::Anthropic(Anthropic::new(key)),
            "openai" => Provider::OpenAi(OpenAI::new(key)),
            _ => {
                return Err(AppError::AiUnavailable(
                    "AI_PROVIDER must be deepseek, gemini, anthropic or openai",
                ));
            }
        };
        Ok(Self {
            provider,
            model: model.to_owned(),
        })
    }

    #[cfg(test)]
    pub(crate) fn with_test_base_url(mut self, url: String) -> Self {
        match &mut self.provider {
            Provider::DeepSeek(client) | Provider::OpenAi(client) => {
                *client = client.config().clone().with_base_url(url).client();
            }
            Provider::Gemini(client) => {
                *client = client.config().clone().with_base_url(url).client()
            }
            Provider::Anthropic(client) => {
                *client = client.config().clone().with_base_url(url).client()
            }
        }
        self
    }

    pub async fn check_connection(&self) -> Result<AiConnection, AppError> {
        let list = match &self.provider {
            Provider::DeepSeek(client) | Provider::OpenAi(client) => {
                provider_call(client.list_models()).await?
            }
            Provider::Gemini(client) => provider_call(client.list_models()).await?,
            Provider::Anthropic(client) => provider_call(client.list_models()).await?,
        };
        if !list.iter().any(|model| model.id == self.model) {
            return Err(AppError::AiUnavailable(
                "The provider did not list the configured AI_MODEL for this key",
            ));
        }
        Ok(AiConnection {
            status: "connected",
            provider: self.provider.name(),
            model: self.model.clone(),
        })
    }

    pub async fn check_response(&self) -> Result<ResponseCheck, AppError> {
        let input = CompletionInput {
            prompt: "Reply with one short sentence confirming Night Watch is online.".into(),
            max_tokens: Some(128),
            ..Default::default()
        };
        let text = self.generate_text(&input).await?;
        Ok(ResponseCheck {
            provider: self.provider.name(),
            model: self.model.clone(),
            text,
        })
    }

    pub async fn generate_text(&self, input: &CompletionInput) -> Result<String, AppError> {
        Ok(self.complete(input, None).await?.text)
    }

    pub async fn generate(
        &self,
        request: AiGenerateRequest,
    ) -> Result<AiGenerateResponse, AppError> {
        if request.model.as_deref().is_some_and(|id| id != self.model) {
            return Err(AppError::BadRequest(
                "Use the configured AI_MODEL or omit model".into(),
            ));
        }
        let input = CompletionInput {
            prompt: request.prompt,
            temperature: Some(request.temperature.unwrap_or(0.7)),
            max_tokens: Some(4096),
            ..Default::default()
        };
        self.complete(&input, None).await
    }

    pub async fn generate_json<T: DeserializeOwned + JsonSchema>(
        &self,
        input: &CompletionInput,
    ) -> Result<T, AppError> {
        let text = self.complete(input, Some(schema_for!(T))).await?.text;
        if !text.trim_start().starts_with('{') {
            return Err(AppError::AiOutput(
                "The provider did not return a JSON object",
            ));
        }
        serde_json::from_str(&text).map_err(|_| {
            AppError::AiOutput("The returned JSON does not match the requested response type")
        })
    }

    async fn complete(
        &self,
        input: &CompletionInput,
        schema: Option<Schema>,
    ) -> Result<AiGenerateResponse, AppError> {
        let request = self.completion_request(input, schema)?;
        let start = Instant::now();
        let reply = match &self.provider {
            Provider::DeepSeek(client) => {
                provider_call(client.chat(&self.model).call(request)).await?
            }
            Provider::Gemini(client) => {
                provider_call(client.completion(&self.model).call(request)).await?
            }
            Provider::Anthropic(client) => {
                provider_call(
                    client
                        .completion(&self.model)
                        .call(request.max_tokens(input.max_tokens.unwrap_or(4096))),
                )
                .await?
            }
            Provider::OpenAi(client) => {
                provider_call(client.completion(&self.model).call(request)).await?
            }
        };
        let text = reply.text();
        if reply.finish_reason() != Some(FinishReason::Stop) || text.trim().is_empty() {
            return Err(AppError::AiOutput(
                "The provider returned an empty or incomplete answer",
            ));
        }
        Ok(AiGenerateResponse {
            text,
            model: reply.model().unwrap_or(&self.model).to_owned(),
            tokens_used: reply.usage.total_tokens,
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn completion_request(
        &self,
        input: &CompletionInput,
        schema: Option<Schema>,
    ) -> Result<CompletionRequest, AppError> {
        let user_message = match &input.payload {
            Some(payload) => json!({"prompt": input.prompt, "payload": payload}).to_string(),
            None if input.prompt.trim().is_empty() => {
                return Err(AppError::BadRequest(
                    "A prompt or payload is required".into(),
                ));
            }
            None => input.prompt.clone(),
        };
        if input.temperature.is_some_and(|t| !(0.0..=2.0).contains(&t)) {
            return Err(AppError::BadRequest(
                "Temperature must be between 0 and 2".into(),
            ));
        }
        if input.max_tokens == Some(0) {
            return Err(AppError::BadRequest("max_tokens must be positive".into()));
        }
        let mut request = CompletionRequest::new(user_message.as_str())
            .temperature(input.temperature)
            .max_tokens(input.max_tokens);
        let mut instructions: Vec<String> = [
            input.system_instructions.as_deref(),
            input.response_instructions.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .collect();
        if matches!(self.provider, Provider::DeepSeek(_)) {
            request = request.reasoning(Reasoning::Off);
            if let Some(schema) = schema {
                instructions.push(format!(
                    "Return one JSON object matching this schema: {}",
                    schema.as_value()
                ));
                request =
                    request.additional_params(json!({"response_format": {"type": "json_object"}}));
            }
        } else {
            request = request.output_schema(schema);
        }
        if !instructions.is_empty() {
            let system = instructions.join("\n\n");
            if matches!(self.provider, Provider::DeepSeek(_)) {
                // DeepSeek specifies a string for system content; Rig's shared chat wire sends text parts.
                request = request.additional_params(json!({"messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": user_message}
                ]}));
            } else {
                request = request.preamble(system);
            }
        }
        Ok(request)
    }
}

async fn provider_call<T>(
    call: impl Future<Output = Result<T, ProviderError>>,
) -> Result<T, AppError> {
    tokio::time::timeout(PROVIDER_TIMEOUT, call)
        .await
        .map_err(|_| AppError::AiTimeout)?
        .map_err(|error| {
            let status = error
                .provider_response()
                .and_then(|reply| reply.status)
                .map(|status| status.as_u16());
            tracing::error!(
                kind = error.kind().code(),
                http_status = status,
                "AI provider request failed"
            );
            match status {
                Some(401 | 403) => {
                    AppError::AiProvider("The provider rejected the configured API key")
                }
                Some(429) => AppError::AiProvider("Provider rate limit reached; retry shortly"),
                _ => AppError::AiProvider("The provider could not complete the request"),
            }
        })
}

#[cfg(test)]
mod tests;
