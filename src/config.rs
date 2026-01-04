use std::env;

/// Application configuration
#[derive(Clone, Debug)]
pub struct Config {
    /// HTTP server port
    pub port: u16,
    /// Service name for telemetry
    pub service_name: String,
    /// Environment (development, staging, production)
    pub environment: String,
    /// OpenTelemetry OTLP endpoint
    pub otlp_endpoint: String,
}

impl Config {
    /// Load configuration from environment variables
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse()
                .expect("PORT must be a valid u16"),
            service_name: env::var("OTEL_SERVICE_NAME")
                .unwrap_or_else(|_| "rust-otel-sample".to_string()),
            environment: env::var("ENVIRONMENT").unwrap_or_else(|_| "development".to_string()),
            otlp_endpoint: env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
                .unwrap_or_else(|_| "localhost:4317".to_string()),
        }
    }
}
