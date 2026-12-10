pub mod client;
pub mod dto;
pub mod handlers;

use crate::core::state::AppState;
use axum::{
    Extension, Router,
    routing::{get, post},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ai/generate", post(handlers::generate))
        .route("/api/v1/ai/connection", get(handlers::connection))
        .route(
            "/api/v1/ai/response-check",
            post(handlers::test_response).layer(Extension(std::sync::Arc::new(
                handlers::CheckLimit::default(),
            ))),
        )
}
