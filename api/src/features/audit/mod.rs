mod capture;
mod handlers;
mod request_type;
mod store;

pub use capture::log_exchange;
pub(crate) use handlers::authorize as authorize_operator;
pub use store::{AuditLogger, init_schema};

use crate::core::{config::Config, error::AppError, state::AppState};
use axum::{Router, middleware, routing::get};
use std::sync::Arc;

const LOGS_PATH: &str = "/api/v1/audit-logs";

pub fn validate_token(config: &Config) -> Result<(), AppError> {
    if let Some(token) = &config.audit_log_token
        && (token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(AppError::Internal(
            "AUDIT_LOG_TOKEN must be a 64-character hex string".to_string(),
        ));
    }
    Ok(())
}

pub fn router(config: Arc<Config>) -> Router<AppState> {
    Router::new()
        .route(LOGS_PATH, get(handlers::list))
        .route(&format!("{LOGS_PATH}/stats"), get(handlers::stats))
        .route(&format!("{LOGS_PATH}/{{id}}"), get(handlers::detail))
        .route_layer(middleware::from_fn_with_state(config, authorize_operator))
}
