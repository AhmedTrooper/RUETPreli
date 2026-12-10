pub mod client;
pub mod dto;
pub mod handlers;

use crate::{
    core::{AppState, Config},
    features::audit::authorize_operator,
};
use axum::{
    Extension, Router, middleware,
    routing::{get, post},
};
use std::sync::Arc;

pub fn router(config: Arc<Config>) -> Router<AppState> {
    Router::new()
        .route("/api/v1/ai/generate", post(handlers::generate))
        .route(
            "/api/v1/ai/response-check",
            post(handlers::test_response)
                .layer(Extension(Arc::new(handlers::CheckLimit::default()))),
        )
        .route_layer(middleware::from_fn_with_state(config, authorize_operator))
        .route("/api/v1/ai/connection", get(handlers::connection))
}
