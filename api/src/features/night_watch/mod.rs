mod bank;
mod compiler;
mod event;
mod facts;
mod language;
mod rules;

use crate::core::{AppError, config::AiConfig};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{State, rejection::BytesRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use bank::Bank;
use compiler::Compiler;
use event::Event;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::Instant,
};

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WatchError {
    MalformedJson,
    MissingField,
    InvalidField,
    UnknownType,
    UnknownSession,
    UnknownAccount,
    PayloadMismatch,
    StaleSeq,
    CompilationFailed,
    InternalError,
}
impl IntoResponse for WatchError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::PayloadMismatch | Self::StaleSeq => StatusCode::CONFLICT,
            Self::CompilationFailed => StatusCode::UNPROCESSABLE_ENTITY,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::BAD_REQUEST,
        };
        (status, Json(json!({"error":self}))).into_response()
    }
}

type Reply = Result<Value, WatchError>;
type Sender = oneshot::Sender<Reply>;
const APPLY_BUDGET: Duration = Duration::from_millis(7_300);
struct Delivery {
    event: Arc<Event>,
    received: Instant,
    reply: Sender,
}
struct Pending {
    event: Arc<Event>,
    received: Instant,
    waiters: Vec<Sender>,
}
struct Session {
    bank: Bank,
    gap: Duration,
    next: u64,
    pending: BTreeMap<u64, Pending>,
    processed: HashMap<u64, (Arc<Event>, Reply)>,
}

impl Session {
    fn receive(&mut self, delivery: Delivery) {
        let Delivery {
            event,
            received,
            reply,
        } = delivery;
        let seq = event.seq;
        if !self.bank.known_accounts(&event) {
            let _ = reply.send(Err(WatchError::UnknownAccount));
        } else if let Some((original, result)) = self.processed.get(&seq) {
            let _ = reply.send(if original.raw == event.raw {
                result.clone()
            } else {
                Err(WatchError::PayloadMismatch)
            });
        } else if seq < self.next {
            let _ = reply.send(Err(WatchError::StaleSeq));
        } else if let Some(pending) = self.pending.get_mut(&seq) {
            if pending.event.raw == event.raw {
                pending.waiters.push(reply)
            } else {
                let _ = reply.send(Err(WatchError::PayloadMismatch));
            }
        } else {
            self.pending.insert(
                seq,
                Pending {
                    event,
                    received,
                    waiters: vec![reply],
                },
            );
        }
    }

    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Delivery>, compiler: Arc<Compiler>) {
        loop {
            while let Some(pending) = self.pending.remove(&self.next) {
                let result = self
                    .bank
                    .apply(
                        pending.event.clone(),
                        &compiler,
                        pending.received + APPLY_BUDGET,
                    )
                    .await;
                self.processed
                    .insert(self.next, (pending.event, result.clone()));
                self.next = self.next.saturating_add(1);
                for waiter in pending.waiters {
                    let _ = waiter.send(result.clone());
                }
            }
            let incoming = if let Some(deadline) =
                self.pending.values().map(|p| p.received + self.gap).min()
            {
                tokio::select! {biased;d=rx.recv()=>d, _=tokio::time::sleep_until(deadline)=>{
                    if let Some((&first,_))=self.pending.first_key_value(){self.next=first;} continue;
                }}
            } else {
                rx.recv().await
            };
            let Some(delivery) = incoming else { return };
            self.receive(delivery);
        }
    }
}

struct Desk {
    sessions: Mutex<HashMap<String, mpsc::UnboundedSender<Delivery>>>,
    compiler: Arc<Compiler>,
}
impl Desk {
    fn enqueue(&self, mut event: Event) -> Result<oneshot::Receiver<Reply>, WatchError> {
        let id = event
            .text("session_id")
            .ok_or(WatchError::MissingField)?
            .to_owned();
        let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        let target = match sessions.entry(id) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let opening = event.opening.take().ok_or(WatchError::UnknownSession)?;
                let default = event
                    .rules
                    .as_ref()
                    .ok_or(WatchError::InvalidField)?
                    .default
                    .clone();
                let gap = opening.gap;
                let session = Session {
                    bank: Bank::new(opening, default),
                    gap,
                    next: 1,
                    pending: BTreeMap::new(),
                    processed: HashMap::new(),
                };
                let (tx, rx) = mpsc::unbounded_channel();
                tokio::spawn(session.run(rx, self.compiler.clone()));
                entry.insert(tx)
            }
        };
        let (reply, receive) = oneshot::channel();
        target
            .send(Delivery {
                event: Arc::new(event),
                received: Instant::now(),
                reply,
            })
            .map_err(|_| WatchError::InternalError)?;
        Ok(receive)
    }
}

async fn decide(
    State(desk): State<Arc<Desk>>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, AppError> {
    let body = body.map_err(|_| AppError::NightWatch(WatchError::MalformedJson))?;
    let value = serde_json::from_slice(&body)
        .map_err(|_| AppError::NightWatch(WatchError::MalformedJson))?;
    let event = Event::parse(value).map_err(AppError::NightWatch)?;
    desk.enqueue(event)
        .map_err(AppError::NightWatch)?
        .await
        .map_err(|_| AppError::NightWatch(WatchError::InternalError))?
        .map(Json)
        .map_err(AppError::NightWatch)
}

pub fn router(config: AiConfig) -> Router {
    let compiler = Arc::new(Compiler::new(config));
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        let compiler = compiler.clone();
        runtime.spawn(async move { compiler.warmup().await });
    }
    router_with_compiler(compiler)
}

fn router_with_compiler(compiler: Arc<Compiler>) -> Router {
    Router::new()
        .route("/decide", post(decide))
        .with_state(Arc::new(Desk {
            sessions: Mutex::new(HashMap::new()),
            compiler,
        }))
}

#[cfg(test)]
mod tests;
