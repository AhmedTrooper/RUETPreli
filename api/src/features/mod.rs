pub mod ai;
pub mod audit;
pub mod auth;
pub mod cache;
pub mod health;
pub mod items;
pub mod nats_pubsub;
pub mod night_watch;
pub mod rtc;
pub mod storage;
pub mod streams;

use crate::core::state::AppState;
use axum::Router;

pub fn configure_routes(state: AppState) -> Router {
    let decisions = night_watch::router(state.config.ai.clone());
    Router::new()
        .merge(health::router())
        .merge(audit::router(state.config.clone()))
        .merge(auth::router())
        .merge(ai::router(state.config.clone()))
        .merge(items::router())
        .merge(cache::router())
        .merge(streams::router())
        .merge(nats_pubsub::router())
        .merge(storage::router())
        .merge(rtc::router())
        .with_state(state)
        .merge(decisions)
}
