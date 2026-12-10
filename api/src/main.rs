use hackathon::{
    core::{AppState, Config, telemetry},
    create_router,
    features::audit::{self, AuditLogger},
    infra::{self, S3Service},
    servers,
};
use std::time::Duration;
use tokio::sync::watch;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tls_provider();
    let config = Config::from_env();
    telemetry::init_telemetry(&config.log_level);
    audit::validate_token(&config)?;

    tracing::info!("Initializing Hackathon Core platform...");

    tracing::info!("Connecting to PostgreSQL database");
    let pool = infra::init_pool(&config.database_url).await?;
    infra::init_schema(&pool).await?;
    audit::init_schema(&pool).await?;
    tracing::info!("PostgreSQL connected and schema verified.");

    tracing::info!("Connecting to Redis");
    let redis_conn = infra::init_redis(&config.redis_url).await?;
    tracing::info!("Redis connection manager established.");

    tracing::info!("Connecting to NATS");
    let nats_client = infra::init_nats(&config.nats_url, config.nats_auth_token.as_deref()).await?;
    tracing::info!("NATS client connected.");

    tracing::info!(
        "Initializing S3 object storage (bucket: {})...",
        config.s3_bucket
    );
    let s3_service = S3Service::new(&config).await;
    if let Err(err) = s3_service.ensure_bucket(&config.s3_bucket).await {
        tracing::warn!(
            "Could not pre-initialize S3 bucket (will retry on demand): {:?}",
            err
        );
    } else {
        tracing::info!("S3 bucket ready: {}", config.s3_bucket);
    }

    let (audit_logger, mut audit_writer) = AuditLogger::spawn(pool.clone());
    let app_state = AppState::new(pool, redis_conn, nats_client, s3_service, config).await;
    let router = create_router(app_state.clone(), audit_logger);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    tokio::spawn(shutdown_signal(shutdown_tx));

    servers::spawn_background_workers(&app_state, shutdown_rx.clone());
    let result = servers::run_http_server(app_state, router, shutdown_rx).await;
    match tokio::time::timeout(Duration::from_secs(5), &mut audit_writer).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::error!(%error, "Audit log writer stopped unexpectedly"),
        Err(_) => {
            audit_writer.abort();
            tracing::error!("Audit log writer did not drain before shutdown");
        }
    }
    result?;

    tracing::info!("All servers shut down gracefully. Exiting.");
    Ok(())
}

fn init_tls_provider() {
    // Both Rustls providers are enabled by the API's dependencies.
    let _ = async_nats::rustls::crypto::ring::default_provider().install_default();
}

async fn shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C signal handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install SIGTERM signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received Ctrl+C interrupt signal");
        }
        _ = terminate => {
            tracing::info!("Received SIGTERM terminate signal");
        }
    }

    let _ = shutdown_tx.send(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_clients_can_build_with_both_providers_enabled() {
        init_tls_provider();
        let _config = async_nats::rustls::ClientConfig::builder()
            .with_root_certificates(async_nats::rustls::RootCertStore::empty())
            .with_no_client_auth();
    }
}
