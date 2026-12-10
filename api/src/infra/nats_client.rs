use crate::core::error::AppError;
use async_nats::{Client, ConnectOptions};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsMessagePayload {
    pub subject: String,
    pub message: String,
    pub timestamp: i64,
}

pub async fn init_nats(nats_url: &str, auth_token: Option<&str>) -> Result<Client, AppError> {
    let options = match auth_token {
        Some(token) => ConnectOptions::with_token(token.to_owned()),
        None => ConnectOptions::new(),
    };
    options
        .connect(nats_url)
        .await
        .map_err(|e| AppError::Nats(e.to_string()))
}

pub async fn publish_message(
    client: &Client,
    subject: &str,
    message: &str,
) -> Result<(), AppError> {
    let payload = NatsMessagePayload {
        subject: subject.to_string(),
        message: message.to_string(),
        timestamp: chrono::Utc::now().timestamp_millis(),
    };

    let bytes = serde_json::to_vec(&payload)
        .map_err(|e| AppError::Internal(format!("Failed to serialize NATS message: {e}")))?;

    client
        .publish(subject.to_string(), bytes.into())
        .await
        .map_err(|e| AppError::NatsPublish(e.to_string()))?;

    Ok(())
}

pub fn spawn_nats_subscriber(
    client: Client,
    subject: String,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        tracing::info!("Started background NATS subscriber on subject: {}", subject);

        match client.subscribe(subject.clone()).await {
            Ok(mut subscriber) => loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            tracing::info!("Shutting down NATS subscriber on subject: {}", subject);
                            break;
                        }
                    }
                    maybe_msg = subscriber.next() => {
                        match maybe_msg {
                            Some(msg) => {
                                let payload_str = String::from_utf8_lossy(&msg.payload);
                                tracing::info!(
                                    "NATS message received on [{}]: {}",
                                    msg.subject,
                                    payload_str
                                );
                            }
                            None => break,
                        }
                    }
                }
            },
            Err(err) => {
                tracing::error!("Failed to subscribe to NATS subject {}: {:?}", subject, err);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    #[tokio::test]
    async fn nats_connect_sends_optional_auth_token() {
        for token in [None, Some("test-nats-token")] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("nats://{}", listener.local_addr().unwrap());
            let broker = async {
                let (socket, _) = listener.accept().await.unwrap();
                let mut reader = BufReader::new(socket);
                let info = format!("INFO {{\"auth_required\":{}}}\r\n", token.is_some());
                reader.get_mut().write_all(info.as_bytes()).await.unwrap();

                let mut line = String::new();
                reader.read_line(&mut line).await.unwrap();
                let connect: serde_json::Value =
                    serde_json::from_str(line.strip_prefix("CONNECT ").unwrap()).unwrap();
                assert_eq!(connect["auth_token"].as_str(), token);

                line.clear();
                reader.read_line(&mut line).await.unwrap();
                assert_eq!(line, "PING\r\n");
                reader.get_mut().write_all(b"PONG\r\n").await.unwrap();
            };
            let (connected, ()) = tokio::time::timeout(Duration::from_secs(5), async {
                tokio::join!(init_nats(&url, token), broker)
            })
            .await
            .unwrap();
            assert!(connected.is_ok());
        }
    }

    #[test]
    fn test_nats_payload_serialization() {
        let payload = NatsMessagePayload {
            subject: "events.notification".to_string(),
            message: "System deployed".to_string(),
            timestamp: 1700000000,
        };

        let json = serde_json::to_string(&payload).unwrap();
        let decoded: NatsMessagePayload = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, payload);
    }
}
