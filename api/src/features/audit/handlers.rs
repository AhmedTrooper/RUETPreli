use super::{
    request_type::RequestType,
    store::{self, AuditLog, Filters, LogPage, LogStats},
};
use crate::core::{config::Config, error::AppError, state::AppState};
use axum::{
    Json,
    extract::{
        Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub(crate) async fn authorize(
    State(config): State<Arc<Config>>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = match config.audit_log_token.as_deref() {
        None => {
            AppError::Forbidden("Operator access is not configured".to_string()).into_response()
        }
        Some(expected) if has_access_token(&request, expected) => next.run(request).await,
        Some(_) => AppError::Unauthorized("A valid audit access token is required".to_string())
            .into_response(),
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn has_access_token(request: &Request, expected: &str) -> bool {
    let bearer = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '));
    bearer.is_some_and(|(scheme, token)| {
        scheme.eq_ignore_ascii_case("bearer")
            && bool::from(token.as_bytes().ct_eq(expected.as_bytes()))
    })
}

pub(super) async fn list(
    State(state): State<AppState>,
    filters: Result<Query<Filters>, QueryRejection>,
) -> Result<Json<LogPage>, AppError> {
    let Query(filters) =
        filters.map_err(|_| AppError::BadRequest("Invalid audit log filters".to_string()))?;
    Ok(Json(store::list(&state.db, filters).await?))
}

pub(super) async fn stats(
    State(state): State<AppState>,
    filters: Result<Query<Filters>, QueryRejection>,
) -> Result<Json<LogStats>, AppError> {
    let Query(filters) =
        filters.map_err(|_| AppError::BadRequest("Invalid audit log filters".to_string()))?;
    Ok(Json(store::stats(&state.db, filters).await?))
}

#[derive(Deserialize)]
pub(super) struct DetailScope {
    #[serde(rename = "type")]
    request_type: Option<RequestType>,
}

pub(super) async fn detail(
    State(state): State<AppState>,
    id: Result<Path<Uuid>, PathRejection>,
    scope: Result<Query<DetailScope>, QueryRejection>,
) -> Result<Json<AuditLog>, AppError> {
    let Path(id) = id.map_err(|_| AppError::BadRequest("Invalid audit log ID".to_string()))?;
    let Query(scope) =
        scope.map_err(|_| AppError::BadRequest("Invalid audit request type".to_string()))?;
    Ok(Json(
        store::detail(&state.db, id, scope.request_type).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::StatusCode, middleware, routing::get};
    use tower::ServiceExt;

    #[tokio::test]
    async fn audit_access_is_separate_from_dashboard_jwt_and_never_cached() {
        let path = "/api/v1/audit-logs";
        let configured_token = "ac".repeat(32);
        let mut config = Config::from_env();
        let jwt = crate::core::security::create_access_token("admin", &config).unwrap();
        let make_router = |config| {
            Router::new()
                .route(path, get(|| async { StatusCode::OK }))
                .route_layer(middleware::from_fn_with_state(Arc::new(config), authorize))
        };

        config.audit_log_token = None;
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = make_router(config.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        config.audit_log_token = Some("short".to_string());
        assert!(super::super::validate_token(&config).is_err());
        config.audit_log_token = Some(configured_token.clone());
        assert!(super::super::validate_token(&config).is_ok());
        let router = make_router(config);

        for (token, status) in [
            (jwt.as_str(), StatusCode::UNAUTHORIZED),
            (configured_token.as_str(), StatusCode::OK),
        ] {
            let response = router
                .clone()
                .oneshot(
                    Request::get(path)
                        .header(header::AUTHORIZATION, format!("Bearer {token}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        }
    }
}
