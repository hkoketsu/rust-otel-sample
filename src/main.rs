mod config;
mod handler;
mod model;
mod repository;
mod telemetry;

use axum::{
    routing::{delete, get, post, put},
    Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::signal;
use tower_http::trace::TraceLayer;
use tracing::info;

use config::Config;
use handler::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load environment variables from .env file if present
    let _ = dotenvy::dotenv();

    // Load configuration
    let config = Config::from_env();

    // Initialize telemetry (traces, metrics, logs)
    let _telemetry_guard = telemetry::init_telemetry(&config)?;

    info!(
        service = %config.service_name,
        environment = %config.environment,
        port = %config.port,
        "Starting server"
    );

    // Create application state
    let state = Arc::new(AppState::new());

    // Build router
    let app = Router::new()
        .route("/health", get(handler::health))
        .route("/api/v1/tasks", get(handler::list_tasks))
        .route("/api/v1/tasks", post(handler::create_task))
        .route("/api/v1/tasks/{id}", get(handler::get_task))
        .route("/api/v1/tasks/{id}", put(handler::update_task))
        .route("/api/v1/tasks/{id}", delete(handler::delete_task))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    // Create server address
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));

    info!("Server listening on {}", addr);

    // Start server with graceful shutdown
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info!("Server shutdown complete");

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C signal");
        }
        _ = terminate => {
            info!("Received terminate signal");
        }
    }
}
