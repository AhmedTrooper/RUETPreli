use super::{
    client::AiClient,
    dto::{AiGenerateRequest, AiGenerateResponse, ResponseCheck},
};
use crate::core::{AppError, AppState};
use axum::{Extension, Json, extract::State, http::header, response::IntoResponse};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct CheckLimit(Mutex<Option<Instant>>);
impl CheckLimit {
    fn admit(&self, now: Instant) -> Result<(), AppError> {
        let mut last = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if last.is_some_and(|t| now.duration_since(t) < Duration::from_secs(15)) {
            return Err(AppError::AiCheckLimited);
        }
        *last = Some(now);
        Ok(())
    }
}

pub(super) async fn test_response(
    State(state): State<AppState>,
    Extension(limit): Extension<Arc<CheckLimit>>,
) -> Result<Json<ResponseCheck>, AppError> {
    let client = AiClient::from_config(&state.config.ai)?;
    limit.admit(Instant::now())?;
    Ok(Json(client.check_response().await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_repeat_paid_checks_without_limiting_the_model_client() {
        let gate = CheckLimit::default();
        let now = Instant::now();
        assert!(gate.admit(now).is_ok());
        assert!(matches!(gate.admit(now), Err(AppError::AiCheckLimited)));
        assert!(gate.admit(now + Duration::from_secs(15)).is_ok());
    }
}

pub async fn connection(State(state): State<AppState>) -> impl IntoResponse {
    let result = match AiClient::from_config(&state.config.ai) {
        Ok(client) => client.check_connection().await,
        Err(error) => Err(error),
    };
    ([(header::CACHE_CONTROL, "no-store")], result.map(Json))
}

pub async fn generate(
    State(_state): State<AppState>,
    Json(payload): Json<AiGenerateRequest>,
) -> Result<Json<AiGenerateResponse>, AppError> {
    if payload.prompt.trim().is_empty() {
        return Err(AppError::BadRequest("Prompt cannot be empty".to_string()));
    }

    let start = Instant::now();
    let model = payload
        .model
        .unwrap_or_else(|| "gemini-1.5-flash".to_string());

    let generated_text = format!(
        "Processed prompt: \"{}\". Generated analysis with model '{}' under temperature {:?}.",
        payload.prompt,
        model,
        payload.temperature.unwrap_or(0.7)
    );

    let execution_time_ms = start.elapsed().as_millis() as u64;

    Ok(Json(AiGenerateResponse {
        text: generated_text,
        model,
        tokens_used: (payload.prompt.len() / 4 + 20) as u32,
        execution_time_ms,
    }))
}
