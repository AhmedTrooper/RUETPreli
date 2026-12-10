use super::{LOGS_PATH, store::AuditLogger};
use crate::REQUEST_ID_HEADER;
use axum::{
    Error,
    body::{Body, Bytes},
    extract::{OriginalUri, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, Uri, header},
    middleware::Next,
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use http_body::{Body as HttpBody, Frame, SizeHint};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Instant,
};
use uuid::Uuid;

pub(super) const BODY_LIMIT: usize = 64 * 1024;
pub(super) const PATH_LIMIT: usize = 4096;
pub(super) const REQUEST_ID_LIMIT: usize = 256;
const QUERY_LIMIT: usize = 4096;

pub(super) type CapturedHeaders = BTreeMap<String, Vec<String>>;

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct Summary {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub request_id: Option<String>,
    pub method: String,
    pub path: String,
    pub status_code: Option<i16>,
    pub latency_ms: i64,
}

pub(super) struct Exchange {
    pub summary: Summary,
    pub query_string: Option<String>,
    pub query_omitted: bool,
    pub request_headers: CapturedHeaders,
    pub response_headers: CapturedHeaders,
    pub request_body: CapturedBody,
    pub response_body: CapturedBody,
}

#[derive(Default)]
pub(super) struct CapturedBody {
    bytes: Vec<u8>,
    observed_bytes: usize,
    complete: bool,
    omitted: bool,
}

impl CapturedBody {
    fn new(omitted: bool) -> Self {
        Self {
            omitted,
            ..Self::default()
        }
    }

    fn record(&mut self, bytes: &Bytes) {
        self.observed_bytes = self.observed_bytes.saturating_add(bytes.len());
        if !self.omitted {
            let take = bytes.len().min(BODY_LIMIT - self.bytes.len());
            self.bytes.extend_from_slice(&bytes[..take]);
        }
    }

    pub fn into_payload(self) -> Payload {
        let (encoding, body) = if self.bytes.is_empty() {
            (None, None)
        } else {
            match String::from_utf8(self.bytes) {
                Ok(body) if !body.contains('\0') => (Some(Encoding::Utf8), Some(body)),
                Ok(body) => (Some(Encoding::Base64), Some(STANDARD.encode(body))),
                Err(error) => (
                    Some(Encoding::Base64),
                    Some(STANDARD.encode(error.as_bytes())),
                ),
            }
        };
        Payload {
            encoding,
            body,
            observed_bytes: self.observed_bytes,
            complete: self.complete,
            truncated: !self.omitted && self.observed_bytes > BODY_LIMIT,
            omitted: self.omitted,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Encoding {
    Utf8,
    Base64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Payload {
    encoding: Option<Encoding>,
    body: Option<String>,
    observed_bytes: usize,
    complete: bool,
    truncated: bool,
    omitted: bool,
}

struct ObservedBody<F: FnOnce(CapturedBody)> {
    inner: Body,
    capture: CapturedBody,
    on_finish: Option<F>,
}

impl<F: FnOnce(CapturedBody) + Send + Unpin + 'static> ObservedBody<F> {
    fn wrap(inner: Body, omitted: bool, on_finish: F) -> Body {
        let mut capture = CapturedBody::new(omitted);
        if inner.is_end_stream() {
            capture.complete = true;
            on_finish(capture);
            return inner;
        }
        Body::new(Self {
            inner,
            capture,
            on_finish: Some(on_finish),
        })
    }
}

impl<F: FnOnce(CapturedBody)> ObservedBody<F> {
    fn finish(&mut self, complete: bool) {
        if let Some(on_finish) = self.on_finish.take() {
            self.capture.complete = complete;
            on_finish(std::mem::take(&mut self.capture));
        }
    }
}

impl<F: FnOnce(CapturedBody) + Unpin> HttpBody for ObservedBody<F> {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        let poll = Pin::new(&mut self.inner).poll_frame(context);
        match &poll {
            Poll::Ready(Some(Ok(frame))) => {
                if let Some(data) = frame.data_ref() {
                    self.capture.record(data);
                }
                if self.inner.is_end_stream() {
                    self.finish(true);
                }
            }
            Poll::Ready(Some(Err(_))) => self.finish(false),
            Poll::Ready(None) => self.finish(true),
            Poll::Pending => {}
        }
        poll
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }
}

impl<F: FnOnce(CapturedBody)> Drop for ObservedBody<F> {
    fn drop(&mut self) {
        let complete = self.inner.is_end_stream();
        // An echoed request body must finish before its response is recorded.
        drop(std::mem::take(&mut self.inner));
        self.finish(complete);
    }
}

struct PendingExchange {
    exchange: Option<Exchange>,
    logger: AuditLogger,
    start: Instant,
    request_body: Arc<Mutex<CapturedBody>>,
}

impl PendingExchange {
    fn finish(mut self, response_body: CapturedBody) {
        if let Some(exchange) = &mut self.exchange {
            exchange.response_body = response_body;
        }
    }
}

impl Drop for PendingExchange {
    fn drop(&mut self) {
        if let Some(mut exchange) = self.exchange.take() {
            exchange.summary.latency_ms = self.start.elapsed().as_millis() as i64;
            exchange.request_body = std::mem::take(
                &mut *self
                    .request_body
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            );
            self.logger.enqueue(exchange);
        }
    }
}

pub async fn log_exchange(
    State(logger): State<AuditLogger>,
    mut request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let method = request.method().clone();
    let uri = request
        .extensions()
        .get::<OriginalUri>()
        .map_or(request.uri(), |original| &original.0);
    let path = uri.path();
    let omit = path == "/api/v1/auth/login"
        || path == LOGS_PATH
        || path
            .strip_prefix(LOGS_PATH)
            .is_some_and(|suffix| suffix.starts_with('/'));
    let omit_response = omit || path.starts_with("/api/v1/storage/url/");
    let (query_string, query_omitted) = captured_query(uri, omit_response);
    let request_body = Arc::new(Mutex::new(CapturedBody::new(omit)));
    let mut pending = PendingExchange {
        exchange: Some(Exchange {
            summary: Summary {
                id: Uuid::new_v4(),
                created_at: Utc::now(),
                request_id: request
                    .headers()
                    .get(&REQUEST_ID_HEADER)
                    .and_then(|value| value.to_str().ok())
                    .filter(|id| id.len() <= REQUEST_ID_LIMIT)
                    .map(str::to_owned),
                method: method.as_str().to_owned(),
                path: path.chars().take(PATH_LIMIT).collect(),
                status_code: None,
                latency_ms: 0,
            },
            query_string,
            query_omitted,
            request_headers: captured_headers(request.headers()),
            response_headers: CapturedHeaders::new(),
            request_body: CapturedBody::default(),
            response_body: CapturedBody::new(omit_response),
        }),
        start,
        logger,
        request_body: request_body.clone(),
    };

    let body = std::mem::take(request.body_mut());
    *request.body_mut() = ObservedBody::wrap(body, omit, move |body| {
        *request_body.lock().unwrap_or_else(PoisonError::into_inner) = body;
    });

    let response = next.run(request).await;
    let status = response.status();
    if let Some(exchange) = &mut pending.exchange {
        exchange.summary.status_code = Some(status.as_u16() as i16);
        exchange.response_headers = captured_headers(response.headers());
    }

    if method == Method::HEAD
        || (method == Method::CONNECT && status.is_success())
        || status.is_informational()
        || matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
    {
        pending.finish(CapturedBody {
            complete: true,
            ..CapturedBody::new(omit_response)
        });
        return response;
    }

    response.map(|body| ObservedBody::wrap(body, omit_response, move |body| pending.finish(body)))
}

fn captured_headers(headers: &HeaderMap) -> CapturedHeaders {
    [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_ENCODING,
        header::ACCEPT,
    ]
    .into_iter()
    .filter_map(|name| {
        let values: Vec<_> = headers
            .get_all(&name)
            .iter()
            .take(4)
            .filter_map(|value| value.to_str().ok())
            .filter(|value| value.len() <= 512)
            .map(str::to_owned)
            .collect();
        (!values.is_empty()).then(|| (name.to_string(), values))
    })
    .collect()
}

fn captured_query(uri: &Uri, omit: bool) -> (Option<String>, bool) {
    let Some(query) = uri.query() else {
        return (None, false);
    };
    if omit || query.len() > QUERY_LIMIT {
        return (None, true);
    }
    let parsed = Query::<Vec<(String, String)>>::try_from_uri(uri);
    match parsed {
        Ok(Query(pairs)) if !pairs.iter().any(|(name, _)| is_credential_key(name)) => {
            (Some(query.to_owned()), false)
        }
        _ => (None, true),
    }
}

fn is_credential_key(name: &str) -> bool {
    let name: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    matches!(
        name.as_str(),
        "authorization" | "cookie" | "code" | "passwd" | "sessionid"
    ) || [
        "token",
        "password",
        "secret",
        "apikey",
        "signature",
        "credential",
    ]
    .iter()
    .any(|key| name.ends_with(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::to_bytes, middleware, routing::post};
    use tokio::sync::mpsc;
    use tower::ServiceExt;
    use tower_http::timeout::TimeoutLayer;

    fn audited(router: Router) -> (Router, mpsc::Receiver<Exchange>) {
        let (sender, receiver) = mpsc::channel(8);
        let router = router
            .layer(middleware::from_fn_with_state(
                AuditLogger(sender),
                log_exchange,
            ))
            .layer(middleware::from_fn(crate::request_id_middleware));
        (router, receiver)
    }

    #[tokio::test]
    async fn preserves_exact_json_and_filters_headers() {
        let raw = "{\n  \"z\": 1.00, \"a\": \"line\\nbreak\"\n}";
        let stream = futures_util::stream::iter([
            Ok::<_, std::io::Error>(Bytes::from_static(&raw.as_bytes()[..8])),
            Ok(Bytes::from_static(&raw.as_bytes()[8..])),
        ]);
        let (router, mut logs) = audited(Router::new().route(
            "/api/evaluate",
            post(|request: Request| async {
                (
                    StatusCode::CREATED,
                    [
                        (header::CONTENT_TYPE, "application/json"),
                        (header::SET_COOKIE, "sid=private"),
                    ],
                    request.into_body(),
                )
            }),
        ));
        let response = router
            .oneshot(
                Request::post("/api/evaluate?round=1&tag=a%2Bb")
                    .header(header::AUTHORIZATION, "Bearer private")
                    .header(header::COOKIE, "sid=private")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from_stream(stream))
                    .unwrap(),
            )
            .await
            .unwrap();
        let request_id = response.headers()[&REQUEST_ID_HEADER]
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            to_bytes(response.into_body(), usize::MAX).await.unwrap(),
            raw
        );

        let log = logs.try_recv().unwrap();
        assert_eq!(log.summary.status_code, Some(201));
        assert_eq!(log.summary.request_id.as_deref(), Some(request_id.as_str()));
        assert_eq!(log.summary.path, "/api/evaluate");
        assert_eq!(log.query_string.as_deref(), Some("round=1&tag=a%2Bb"));
        assert!(!log.query_omitted);
        assert_eq!(log.request_headers["content-type"], ["application/json"]);
        assert!(!log.request_headers.contains_key("authorization"));
        assert!(!log.request_headers.contains_key("cookie"));
        assert!(!log.response_headers.contains_key("set-cookie"));
        for capture in [log.request_body, log.response_body] {
            let payload = capture.into_payload();
            assert_eq!(payload.body.as_deref(), Some(raw));
            assert!(payload.complete);
            assert!(!payload.truncated);
        }
        assert!(logs.try_recv().is_err());
    }

    #[tokio::test]
    async fn truncation_preserves_the_live_body_and_binary_bytes() {
        let bytes = vec![0xff; BODY_LIMIT + 12];
        let (router, mut logs) = audited(Router::new().route(
            "/echo",
            post(|request: Request| async { request.into_body() }),
        ));
        let response = router
            .oneshot(
                Request::post("/echo")
                    .body(Body::from(bytes.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            to_bytes(response.into_body(), usize::MAX).await.unwrap(),
            bytes
        );
        let log = logs.try_recv().unwrap();
        for capture in [log.request_body, log.response_body] {
            let payload = capture.into_payload();
            assert!(payload.complete && payload.truncated);
            assert!(matches!(payload.encoding, Some(Encoding::Base64)));
            assert_eq!(payload.observed_bytes, bytes.len());
            assert_eq!(
                STANDARD.decode(payload.body.unwrap()).unwrap(),
                &bytes[..BODY_LIMIT]
            );
        }
    }

    #[tokio::test]
    async fn sensitive_bodies_and_query_values_are_omitted() {
        let path = "/api/v1/auth/login";
        let raw = r#"{"password":"private"}"#;
        let (router, mut logs) =
            audited(Router::new().route(path, post(|_: String| async { "issued-token" })));
        let response = router
            .oneshot(Request::post(path).body(Body::from(raw)).unwrap())
            .await
            .unwrap();
        assert_eq!(
            to_bytes(response.into_body(), usize::MAX).await.unwrap(),
            "issued-token"
        );
        let log = logs.try_recv().unwrap();
        for capture in [log.request_body, log.response_body] {
            let payload = capture.into_payload();
            assert!(payload.omitted);
            assert!(payload.body.is_none());
        }

        let signed = "/api?round=1&X-Amz-%53ignature=private".parse().unwrap();
        assert_eq!(captured_query(&signed, false), (None, true));
    }

    #[tokio::test]
    async fn records_unread_request_bodies_and_timeouts() {
        let (router, mut logs) = audited(
            Router::new()
                .route("/slow", post(|| std::future::pending::<()>()))
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::REQUEST_TIMEOUT,
                    std::time::Duration::from_millis(1),
                )),
        );
        let response = router
            .clone()
            .oneshot(
                Request::post("/missing")
                    .body(Body::from("unread"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let log = logs.try_recv().unwrap();
        assert_eq!(log.summary.status_code, Some(404));
        assert!(!log.request_body.into_payload().complete);

        let response = router
            .oneshot(Request::post("/slow").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        let log = logs.try_recv().unwrap();
        assert_eq!(log.summary.status_code, Some(408));
        assert!(log.response_body.into_payload().complete);
    }

    #[tokio::test]
    async fn records_partial_streams_when_the_response_is_dropped() {
        let stream = futures_util::stream::iter([
            Ok::<_, std::io::Error>(Bytes::from_static(b"first")),
            Ok(Bytes::from_static(b"second")),
        ]);
        let (router, mut logs) = audited(Router::new().route(
            "/echo",
            post(|request: Request| async { request.into_body() }),
        ));
        let mut response = router
            .oneshot(
                Request::post("/echo")
                    .body(Body::from_stream(stream))
                    .unwrap(),
            )
            .await
            .unwrap();
        let frame =
            std::future::poll_fn(|context| Pin::new(response.body_mut()).poll_frame(context))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(frame.data_ref().unwrap(), "first");
        drop(response);

        let log = logs.try_recv().unwrap();
        assert_eq!(log.summary.status_code, Some(200));
        for capture in [log.request_body, log.response_body] {
            let payload = capture.into_payload();
            assert!(!payload.complete);
            assert_eq!(payload.body.as_deref(), Some("first"));
        }
    }
}
