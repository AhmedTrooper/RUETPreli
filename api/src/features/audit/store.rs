use super::capture::{CapturedHeaders, Exchange, PATH_LIMIT, Payload, REQUEST_ID_LIMIT, Summary};
use super::request_type::RequestType;
use crate::core::error::AppError;
use axum::http::Method;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, QueryBuilder, types::Json};
use std::time::Duration;
use tokio::{sync::mpsc, task::JoinHandle};
use uuid::Uuid;

const QUEUE_SIZE: usize = 256;
const BATCH_SIZE: usize = 32;
const PAGE_SIZE: usize = 25;
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const SUMMARY_COLUMNS: &str = "id, created_at, request_id, method, path, status_code, latency_ms";

#[derive(Clone)]
pub struct AuditLogger(pub(super) mpsc::Sender<Exchange>);

impl AuditLogger {
    pub fn spawn(db: PgPool) -> (Self, JoinHandle<()>) {
        let (sender, receiver) = mpsc::channel(QUEUE_SIZE);
        (Self(sender), tokio::spawn(write_logs(db, receiver)))
    }

    pub(super) fn enqueue(&self, exchange: Exchange) {
        let id = exchange.summary.id;
        if let Err(error) = self.0.try_send(exchange) {
            let reason = match error {
                mpsc::error::TrySendError::Full(_) => "queue is full",
                mpsc::error::TrySendError::Closed(_) => "writer is closed",
            };
            tracing::error!(%id, reason, "Could not queue API audit log");
        }
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct AuditLog {
    #[serde(flatten)]
    #[sqlx(flatten)]
    summary: Summary,
    query_string: Option<String>,
    query_omitted: bool,
    request_headers: Json<CapturedHeaders>,
    response_headers: Json<CapturedHeaders>,
    request_payload: Json<Payload>,
    response_payload: Json<Payload>,
}

impl From<Exchange> for AuditLog {
    fn from(exchange: Exchange) -> Self {
        Self {
            summary: exchange.summary,
            query_string: exchange.query_string,
            query_omitted: exchange.query_omitted,
            request_headers: Json(exchange.request_headers),
            response_headers: Json(exchange.response_headers),
            request_payload: Json(exchange.request_body.into_payload()),
            response_payload: Json(exchange.response_body.into_payload()),
        }
    }
}

pub async fn init_schema(db: &PgPool) -> Result<(), AppError> {
    sqlx::raw_sql(
        r#"
        SELECT pg_advisory_xact_lock(hashtext('api_audit_logs_schema'));
        CREATE TABLE IF NOT EXISTS api_audit_logs (
            id UUID PRIMARY KEY,
            created_at TIMESTAMPTZ NOT NULL,
            request_id TEXT,
            method TEXT NOT NULL,
            path TEXT NOT NULL,
            query_string TEXT,
            query_omitted BOOLEAN NOT NULL,
            status_code SMALLINT CHECK (status_code BETWEEN 100 AND 999),
            latency_ms BIGINT NOT NULL CHECK (latency_ms >= 0),
            request_headers JSONB NOT NULL,
            response_headers JSONB NOT NULL,
            request_payload JSONB NOT NULL,
            response_payload JSONB NOT NULL
        );
        CREATE INDEX IF NOT EXISTS api_audit_logs_time_idx ON api_audit_logs (created_at, id);
        CREATE INDEX IF NOT EXISTS api_audit_logs_latency_idx ON api_audit_logs (latency_ms, created_at, id);
        CREATE INDEX IF NOT EXISTS api_audit_logs_request_id_idx ON api_audit_logs (request_id);
        CREATE INDEX IF NOT EXISTS api_audit_logs_path_time_idx ON api_audit_logs (path, created_at);
        "#,
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn write_logs(db: PgPool, mut receiver: mpsc::Receiver<Exchange>) {
    let mut batch = Vec::with_capacity(BATCH_SIZE);
    while receiver.recv_many(&mut batch, BATCH_SIZE).await != 0 {
        let logs: Vec<_> = batch.drain(..).map(AuditLog::from).collect();
        if let Err(error) = insert_logs(&db, &logs).await {
            tracing::warn!(%error, "Retrying API audit log write");
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Err(error) = insert_logs(&db, &logs).await {
                tracing::error!(%error, count = logs.len(), "Could not save API audit logs");
            }
        }
    }
}

async fn insert_logs(db: &PgPool, logs: &[AuditLog]) -> Result<(), AppError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "INSERT INTO api_audit_logs (id, created_at, request_id, method, path, status_code, latency_ms, \
         query_string, query_omitted, request_headers, response_headers, request_payload, response_payload) ",
    );
    query.push_values(logs, |mut row, log| {
        row.push_bind(log.summary.id)
            .push_bind(log.summary.created_at)
            .push_bind(&log.summary.request_id)
            .push_bind(&log.summary.method)
            .push_bind(&log.summary.path)
            .push_bind(log.summary.status_code)
            .push_bind(log.summary.latency_ms)
            .push_bind(&log.query_string)
            .push_bind(log.query_omitted)
            .push_bind(&log.request_headers)
            .push_bind(&log.response_headers)
            .push_bind(&log.request_payload)
            .push_bind(&log.response_payload);
    });
    let write = query
        .push(" ON CONFLICT (id) DO NOTHING")
        .build()
        .execute(db);
    tokio::time::timeout(WRITE_TIMEOUT, write)
        .await
        .map_err(|_| AppError::Internal("Audit log insert timed out".to_string()))??;
    Ok(())
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Sort {
    #[default]
    Newest,
    Oldest,
    Slowest,
    Fastest,
}

impl Sort {
    fn by_latency(self) -> bool {
        matches!(self, Self::Slowest | Self::Fastest)
    }

    fn ascending(self) -> bool {
        matches!(self, Self::Oldest | Self::Fastest)
    }
}

#[derive(Default, Deserialize)]
pub(super) struct Filters {
    #[serde(rename = "type")]
    request_type: Option<RequestType>,
    method: Option<String>,
    path: Option<String>,
    request_id: Option<String>,
    status: Option<i16>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    #[serde(default)]
    sort: Sort,
    cursor: Option<String>,
}

impl Filters {
    fn validate(&self) -> Result<(), AppError> {
        if self
            .method
            .as_deref()
            .is_some_and(|method| Method::from_bytes(method.as_bytes()).is_err())
        {
            return Err(AppError::BadRequest("Invalid HTTP method".to_string()));
        }
        if self
            .path
            .as_deref()
            .is_some_and(|path| path.len() > PATH_LIMIT || path.contains('\0'))
            || self
                .request_id
                .as_deref()
                .is_some_and(|id| id.len() > REQUEST_ID_LIMIT || id.contains('\0'))
        {
            return Err(AppError::BadRequest(
                "Invalid path or request ID filter".to_string(),
            ));
        }
        if self
            .status
            .is_some_and(|status| !(100..=999).contains(&status))
        {
            return Err(AppError::BadRequest("Invalid HTTP status".to_string()));
        }
        if self.from.zip(self.to).is_some_and(|(from, to)| from > to) {
            return Err(AppError::BadRequest(
                "Start time must be before or equal to end time".to_string(),
            ));
        }
        Ok(())
    }

    fn apply_where(&self, query: &mut QueryBuilder<Postgres>) {
        if let Some(request_type) = self.request_type {
            request_type.apply(query);
        }
        if let Some(method) = &self.method {
            query.push(" AND method = ").push_bind(method);
        }
        if let Some(path) = &self.path {
            query
                .push(" AND strpos(path, ")
                .push_bind(path)
                .push(") > 0");
        }
        if let Some(request_id) = &self.request_id {
            query.push(" AND request_id = ").push_bind(request_id);
        }
        if let Some(status) = self.status {
            query.push(" AND status_code = ").push_bind(status);
        }
        if let Some(from) = self.from {
            query.push(" AND created_at >= ").push_bind(from);
        }
        if let Some(to) = self.to {
            query.push(" AND created_at <= ").push_bind(to);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    sort: Sort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_type: Option<RequestType>,
    created_at: DateTime<Utc>,
    id: Uuid,
    latency_ms: i64,
}

impl Cursor {
    fn parse(value: &str, sort: Sort, request_type: Option<RequestType>) -> Result<Self, AppError> {
        let invalid = || AppError::BadRequest("Invalid audit log cursor".to_string());
        if value.len() > 256 {
            return Err(invalid());
        }
        let bytes = URL_SAFE_NO_PAD.decode(value).map_err(|_| invalid())?;
        let cursor: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if cursor.sort != sort || cursor.request_type != request_type || cursor.latency_ms < 0 {
            return Err(invalid());
        }
        Ok(cursor)
    }
}

#[derive(Serialize)]
pub(super) struct LogPage {
    entries: Vec<Summary>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct StatusCount {
    pub status_code: Option<i16>,
    pub count: i64,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct RouteCount {
    pub path: String,
    pub count: i64,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct OutcomeCount {
    pub outcome: String,
    pub count: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow, PartialEq, Eq)]
pub(super) struct LogStats {
    pub total_requests: i64,
    pub decide_requests: i64,
    pub avg_latency_ms: Option<i64>,
    pub p95_latency_ms: Option<i64>,
    pub max_latency_ms: Option<i64>,
    pub first_request_at: Option<DateTime<Utc>>,
    pub last_request_at: Option<DateTime<Utc>>,
    pub status_counts: Json<Vec<StatusCount>>,
    pub route_counts: Json<Vec<RouteCount>>,
    pub decide_outcomes: Json<Vec<OutcomeCount>>,
}

pub(super) async fn list(db: &PgPool, filters: Filters) -> Result<LogPage, AppError> {
    filters.validate()?;
    let mut query = QueryBuilder::<Postgres>::new("SELECT ");
    query
        .push(SUMMARY_COLUMNS)
        .push(" FROM api_audit_logs WHERE TRUE");
    filters.apply_where(&mut query);

    let sort = filters.sort;
    if let Some(cursor) = &filters.cursor {
        let cursor = Cursor::parse(cursor, sort, filters.request_type)?;
        let op = if sort.ascending() { " > " } else { " < " };
        query.push(" AND (");
        if sort.by_latency() {
            query.push("latency_ms, ");
        }
        query.push("created_at, id)").push(op).push("(");
        if sort.by_latency() {
            query.push_bind(cursor.latency_ms).push(", ");
        }
        query
            .push_bind(cursor.created_at)
            .push(", ")
            .push_bind(cursor.id)
            .push(")");
    }

    let direction = if sort.ascending() { " ASC" } else { " DESC" };
    query.push(" ORDER BY ");
    if sort.by_latency() {
        query.push("latency_ms").push(direction).push(", ");
    }
    query
        .push("created_at")
        .push(direction)
        .push(", id")
        .push(direction)
        .push(" LIMIT ")
        .push_bind((PAGE_SIZE + 1) as i64);

    let mut entries: Vec<Summary> = query.build_query_as().fetch_all(db).await?;
    let next_cursor = if entries.len() > PAGE_SIZE {
        entries.truncate(PAGE_SIZE);
        entries
            .last()
            .map(|entry| Cursor {
                sort,
                request_type: filters.request_type,
                created_at: entry.created_at,
                id: entry.id,
                latency_ms: entry.latency_ms,
            })
            .map(|cursor| serde_json::to_vec(&cursor).map(|bytes| URL_SAFE_NO_PAD.encode(bytes)))
            .transpose()
            .map_err(|error| {
                AppError::Internal(format!("Failed to encode audit log cursor: {error}"))
            })?
    } else {
        None
    };
    Ok(LogPage {
        entries,
        next_cursor,
    })
}

pub(super) async fn stats(db: &PgPool, filters: Filters) -> Result<LogStats, AppError> {
    filters.validate()?;
    let mut query = QueryBuilder::<Postgres>::new(
        r#"
        WITH filtered AS (
            SELECT
                status_code,
                path,
                latency_ms,
                created_at,
                CASE
                    WHEN path = '/decide' OR starts_with(path, '/decide/') THEN
                        COALESCE(
                            substring(response_payload->>'body' FROM '"decision"\s*:\s*"(APPROVE|HOLD|DECLINE|ACK)"'),
                            substring(response_payload->>'body' FROM '"error"\s*:\s*"([A-Z_]+)"')
                        )
                END AS decide_outcome
            FROM api_audit_logs
            WHERE TRUE
        "#,
    );
    filters.apply_where(&mut query);
    query.push(
        r#"
        ),
        statuses AS (
            SELECT status_code, COUNT(*)::BIGINT AS count
            FROM filtered
            GROUP BY status_code
        ),
        routes AS (
            SELECT path, COUNT(*)::BIGINT AS count
            FROM filtered
            GROUP BY path
            ORDER BY count DESC, path ASC
            LIMIT 8
        ),
        outcomes AS (
            SELECT decide_outcome AS outcome, COUNT(*)::BIGINT AS count
            FROM filtered
            WHERE decide_outcome IS NOT NULL
            GROUP BY decide_outcome
        )
        SELECT
            COUNT(*)::BIGINT AS total_requests,
            COUNT(*) FILTER (WHERE path = '/decide' OR starts_with(path, '/decide/'))::BIGINT AS decide_requests,
            ROUND(AVG(latency_ms))::BIGINT AS avg_latency_ms,
            ROUND(PERCENTILE_CONT(0.95) WITHIN GROUP (ORDER BY latency_ms)::NUMERIC)::BIGINT AS p95_latency_ms,
            MAX(latency_ms) AS max_latency_ms,
            MIN(created_at) AS first_request_at,
            MAX(created_at) AS last_request_at,
            COALESCE(
                (SELECT jsonb_agg(jsonb_build_object('status_code', status_code, 'count', count) ORDER BY count DESC, status_code ASC NULLS LAST) FROM statuses),
                '[]'::jsonb
            ) AS status_counts,
            COALESCE(
                (SELECT jsonb_agg(jsonb_build_object('path', path, 'count', count) ORDER BY count DESC, path ASC) FROM routes),
                '[]'::jsonb
            ) AS route_counts,
            COALESCE(
                (SELECT jsonb_agg(jsonb_build_object('outcome', outcome, 'count', count) ORDER BY count DESC, outcome ASC) FROM outcomes),
                '[]'::jsonb
            ) AS decide_outcomes
        FROM filtered
        "#,
    );
    Ok(query.build_query_as().fetch_one(db).await?)
}

pub(super) async fn detail(
    db: &PgPool,
    id: Uuid,
    request_type: Option<RequestType>,
) -> Result<AuditLog, AppError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT id, created_at, request_id, method, path, status_code, latency_ms, query_string, \
         query_omitted, request_headers, response_headers, request_payload, response_payload \
         FROM api_audit_logs WHERE id = ",
    );
    query.push_bind(id);
    if let Some(request_type) = request_type {
        request_type.apply(&mut query);
    }
    query
        .build_query_as()
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::NotFound("Audit log entry was not found".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::audit::log_exchange;
    use axum::{
        Router,
        body::{Body, to_bytes},
        extract::{Query, Request},
        http::StatusCode,
        middleware,
        routing::post,
    };
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    async fn test_db() -> Option<PgPool> {
        let database_url = std::env::var("TEST_DATABASE_URL").ok()?;
        let db = PgPoolOptions::new()
            .max_connections(1)
            .after_connect(|connection, _| {
                Box::pin(async move {
                    sqlx::raw_sql(
                        "CREATE TEMP TABLE audit_test_session(); SET search_path = pg_temp;",
                    )
                    .execute(connection)
                    .await?;
                    Ok(())
                })
            })
            .connect(&database_url)
            .await
            .unwrap();
        init_schema(&db).await.unwrap();
        Some(db)
    }

    #[tokio::test]
    async fn postgres_drains_and_pages_without_skipping_equal_sort_keys() {
        let Some(db) = test_db().await else { return };
        init_schema(&db).await.unwrap();
        let (logger, writer) = AuditLogger::spawn(db.clone());
        let path = "/api/v1/audit-test-%25";
        let raw = "{\n\"number\":1.00,\"message\":\"line\\nbreak\"\n}";
        let router = Router::new()
            .route(
                path,
                post(|body: String| async { (StatusCode::CREATED, body) }),
            )
            .layer(middleware::from_fn_with_state(logger.clone(), log_exchange));
        let response = router
            .oneshot(
                Request::post(path)
                    .header("x-request-id", "test-exact-body")
                    .body(Body::from(raw))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            to_bytes(response.into_body(), usize::MAX).await.unwrap(),
            raw
        );

        let timestamp = "2026-12-10T06:50:12.143Z".parse::<DateTime<Utc>>().unwrap();
        let mut ids = Vec::new();
        for index in 0..PAGE_SIZE + 2 {
            let id = Uuid::from_u128(index as u128 + 1);
            ids.push(id);
            logger.enqueue(Exchange {
                summary: Summary {
                    id,
                    created_at: timestamp,
                    method: "GET".into(),
                    path: path.into(),
                    status_code: Some(200),
                    request_id: None,
                    latency_ms: 10,
                },
                query_string: None,
                query_omitted: false,
                request_headers: Default::default(),
                response_headers: Default::default(),
                request_body: Default::default(),
                response_body: Default::default(),
            });
        }
        drop(logger);
        writer.await.unwrap();

        for sort in [Sort::Newest, Sort::Oldest, Sort::Slowest, Sort::Fastest] {
            let filters = |cursor| Filters {
                method: Some("GET".into()),
                path: Some("test-%25".into()),
                status: Some(200),
                from: Some(timestamp),
                to: Some(timestamp),
                sort,
                cursor,
                ..Filters::default()
            };
            let first = list(&db, filters(None)).await.unwrap();
            assert_eq!(first.entries.len(), PAGE_SIZE);
            assert!(first.next_cursor.is_some());
            let next = list(&db, filters(first.next_cursor)).await.unwrap();
            assert!(next.next_cursor.is_none());
            let found: Vec<_> = first
                .entries
                .into_iter()
                .chain(next.entries)
                .map(|entry| entry.id)
                .collect();
            let expected: Vec<_> = if sort.ascending() {
                ids.clone()
            } else {
                ids.iter().rev().copied().collect()
            };
            assert_eq!(found, expected);
        }

        let page = list(
            &db,
            Filters {
                request_id: Some("test-exact-body".into()),
                ..Filters::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].status_code, Some(201));
        let record =
            serde_json::to_value(detail(&db, page.entries[0].id, None).await.unwrap()).unwrap();
        assert_eq!(record["request_payload"]["body"], raw);
        assert_eq!(record["response_payload"]["body"], raw);
        assert!(matches!(
            list(
                &db,
                Filters {
                    cursor: Some("bad-cursor".into()),
                    ..Filters::default()
                }
            )
            .await,
            Err(AppError::BadRequest(_))
        ));
        db.close().await;
    }

    #[test]
    fn request_type_query_rejects_unknown_values() {
        let uri = "/api/v1/audit-logs?type=redis".parse().unwrap();
        let Query(filters) = Query::<Filters>::try_from_uri(&uri).unwrap();
        assert_eq!(filters.request_type, Some(RequestType::Redis));
        let decide_uri = "/api/v1/audit-logs?type=decide".parse().unwrap();
        let Query(decide_filters) = Query::<Filters>::try_from_uri(&decide_uri).unwrap();
        assert_eq!(decide_filters.request_type, Some(RequestType::Decide));
        let uri = "/api/v1/audit-logs?type=missing".parse().unwrap();
        assert!(Query::<Filters>::try_from_uri(&uri).is_err());
    }

    #[tokio::test]
    async fn postgres_aggregates_range_stats_statuses_routes_and_decide_outcomes() {
        let Some(db) = test_db().await else { return };
        let empty = stats(&db, Filters::default()).await.unwrap();
        assert_eq!(empty.total_requests, 0);
        assert_eq!(empty.decide_requests, 0);
        assert_eq!(empty.avg_latency_ms, None);
        assert!(empty.status_counts.0.is_empty());
        assert!(empty.route_counts.0.is_empty());
        assert!(empty.decide_outcomes.0.is_empty());

        let (logger, writer) = AuditLogger::spawn(db.clone());
        let router = Router::new()
            .route(
                "/decide",
                post(|body: String| async move {
                    match body.as_str() {
                        "hold" => (
                            StatusCode::OK,
                            r#"{"decision":"HOLD","reason_codes":["MULE_ACTIVITY"]}"#,
                        ),
                        "stale" => (StatusCode::CONFLICT, r#"{"error":"STALE_SEQ"}"#),
                        _ => (
                            StatusCode::OK,
                            r#"{"decision":"ACK","reason_codes":["NONE"]}"#,
                        ),
                    }
                }),
            )
            .route(
                "/health",
                post(|| async { (StatusCode::OK, r#"{"status":"ok"}"#) }),
            )
            .layer(middleware::from_fn_with_state(logger.clone(), log_exchange));

        for (path, payload) in [
            ("/decide", "ack"),
            ("/decide", "hold"),
            ("/decide", "ack"),
            ("/decide", "stale"),
            ("/health", ""),
        ] {
            let response = router
                .clone()
                .oneshot(Request::post(path).body(Body::from(payload)).unwrap())
                .await
                .unwrap();
            let _ = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        }
        drop(router);
        drop(logger);
        writer.await.unwrap();

        let all = stats(&db, Filters::default()).await.unwrap();
        assert_eq!(all.total_requests, 5);
        assert_eq!(all.decide_requests, 4);
        assert!(all.avg_latency_ms.is_some());
        assert!(all.p95_latency_ms.is_some());
        assert_eq!(
            all.status_counts.0,
            vec![
                StatusCount {
                    status_code: Some(200),
                    count: 4,
                },
                StatusCount {
                    status_code: Some(409),
                    count: 1,
                },
            ]
        );
        assert_eq!(
            all.route_counts.0,
            vec![
                RouteCount {
                    path: "/decide".into(),
                    count: 4,
                },
                RouteCount {
                    path: "/health".into(),
                    count: 1,
                },
            ]
        );
        assert_eq!(
            all.decide_outcomes.0,
            vec![
                OutcomeCount {
                    outcome: "ACK".into(),
                    count: 2,
                },
                OutcomeCount {
                    outcome: "HOLD".into(),
                    count: 1,
                },
                OutcomeCount {
                    outcome: "STALE_SEQ".into(),
                    count: 1,
                },
            ]
        );

        let decide_only = stats(
            &db,
            Filters {
                request_type: Some(RequestType::Decide),
                ..Filters::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(decide_only.total_requests, 4);
        assert_eq!(decide_only.decide_requests, 4);

        let other = list(
            &db,
            Filters {
                request_type: Some(RequestType::Other),
                ..Filters::default()
            },
        )
        .await
        .unwrap();
        assert!(other.entries.is_empty());
        db.close().await;
    }

    #[tokio::test]
    async fn postgres_scopes_existing_rows_details_and_cursors_by_request_type() {
        let Some(db) = test_db().await else { return };
        let timestamp = Utc::now();
        let paths = [
            "/api/v1/cache",
            "/api/v1/streams/publish",
            "/api/v1/cache/a-key",
            "/api/v1/cache-old",
            "/api/v1/items",
            "/api/evaluate",
            "/health/ready",
            "/ws/rtc",
        ];
        let records = paths
            .into_iter()
            .chain(std::iter::repeat_n("/api/v1/cache/key", PAGE_SIZE))
            .enumerate()
            .map(|(index, path)| {
                AuditLog::from(Exchange {
                    summary: Summary {
                        id: Uuid::from_u128((index + 1) as u128),
                        created_at: timestamp,
                        method: "GET".into(),
                        path: path.into(),
                        status_code: Some(200),
                        request_id: None,
                        latency_ms: 10,
                    },
                    query_string: None,
                    query_omitted: false,
                    request_headers: Default::default(),
                    response_headers: Default::default(),
                    request_body: Default::default(),
                    response_body: Default::default(),
                })
            })
            .collect::<Vec<_>>();
        insert_logs(&db, &records).await.unwrap();

        let redis = |cursor| Filters {
            request_type: Some(RequestType::Redis),
            sort: Sort::Oldest,
            cursor,
            ..Filters::default()
        };
        let first = list(&db, redis(None)).await.unwrap();
        assert_eq!(first.entries.len(), PAGE_SIZE);
        let cursor = first.next_cursor.unwrap();
        let second = list(&db, redis(Some(cursor.clone()))).await.unwrap();
        let grouped: Vec<_> = first
            .entries
            .iter()
            .chain(&second.entries)
            .map(|row| row.path.as_str())
            .collect();
        assert_eq!(grouped.len(), PAGE_SIZE + 3);
        assert_eq!(&grouped[..3], &paths[..3]);
        assert!(grouped[3..].iter().all(|path| *path == "/api/v1/cache/key"));
        assert!(matches!(
            list(
                &db,
                Filters {
                    request_type: Some(RequestType::Other),
                    sort: Sort::Oldest,
                    cursor: Some(cursor),
                    ..Filters::default()
                }
            )
            .await,
            Err(AppError::BadRequest(_))
        ));

        let other = list(
            &db,
            Filters {
                request_type: Some(RequestType::Other),
                sort: Sort::Oldest,
                ..Filters::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            other
                .entries
                .iter()
                .map(|row| row.path.as_str())
                .collect::<Vec<_>>(),
            ["/api/v1/cache-old", "/api/evaluate"]
        );
        let conflicting = list(
            &db,
            Filters {
                request_type: Some(RequestType::Redis),
                path: Some("/api/v1/items".into()),
                ..Filters::default()
            },
        )
        .await
        .unwrap();
        assert!(conflicting.entries.is_empty());
        assert!(
            detail(&db, records[0].summary.id, Some(RequestType::Redis))
                .await
                .is_ok()
        );
        assert!(matches!(
            detail(&db, records[4].summary.id, Some(RequestType::Redis)).await,
            Err(AppError::NotFound(_))
        ));
        db.close().await;
    }
}
