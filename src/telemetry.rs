use opentelemetry::{global, trace::TracerProvider, KeyValue};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{LogExporter, MetricExporter, SpanExporter, WithExportConfig};
use opentelemetry_sdk::{
    logs::LoggerProvider,
    metrics::{PeriodicReader, SdkMeterProvider},
    runtime,
    trace::{RandomIdGenerator, Sampler, TracerProvider as SdkTracerProvider},
    Resource,
};
use opentelemetry_semantic_conventions::resource::{SERVICE_NAME, SERVICE_VERSION};
use std::time::Duration;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::config::Config;

/// Format the OTLP endpoint to ensure it has a valid scheme
fn format_otlp_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{}", trimmed)
    }
}

/// Initialize OpenTelemetry with traces, metrics, and logs
pub fn init_telemetry(config: &Config) -> Result<TelemetryGuard, Box<dyn std::error::Error>> {
    // Create resource with service information
    let resource = Resource::new(vec![
        KeyValue::new(SERVICE_NAME, config.service_name.clone()),
        KeyValue::new(SERVICE_VERSION, env!("CARGO_PKG_VERSION")),
        KeyValue::new("environment", config.environment.clone()),
    ]);

    // Initialize tracer provider
    let tracer_provider = init_tracer_provider(&config.otlp_endpoint, resource.clone())?;

    // Initialize meter provider
    let meter_provider = init_meter_provider(&config.otlp_endpoint, resource.clone())?;

    // Initialize logger provider
    let logger_provider = init_logger_provider(&config.otlp_endpoint, resource)?;

    // Set global providers
    global::set_tracer_provider(tracer_provider.clone());
    global::set_meter_provider(meter_provider.clone());

    // Get tracer for the OpenTelemetry layer
    let tracer = tracer_provider.tracer("rust-otel-sample");

    // Create OpenTelemetry tracing layer
    let otel_layer = OpenTelemetryLayer::new(tracer);

    // Create OpenTelemetry logging bridge
    let otel_log_layer = OpenTelemetryTracingBridge::new(&logger_provider);

    // Set up tracing subscriber with OpenTelemetry layers
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,rust_otel_sample=debug"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer().json())
        .with(otel_layer)
        .with(otel_log_layer)
        .init();

    tracing::info!("Telemetry initialized successfully");

    Ok(TelemetryGuard {
        tracer_provider,
        meter_provider,
        logger_provider,
    })
}

fn init_tracer_provider(
    endpoint: &str,
    resource: Resource,
) -> Result<SdkTracerProvider, Box<dyn std::error::Error>> {
    let endpoint_url = format_otlp_endpoint(endpoint);

    let exporter = SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint_url)
        .build()?;

    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_sampler(Sampler::AlwaysOn)
        .with_id_generator(RandomIdGenerator::default())
        .with_resource(resource)
        .build();

    Ok(provider)
}

fn init_meter_provider(
    endpoint: &str,
    resource: Resource,
) -> Result<SdkMeterProvider, Box<dyn std::error::Error>> {
    let endpoint_url = format_otlp_endpoint(endpoint);

    let exporter = MetricExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint_url)
        .build()?;

    let reader = PeriodicReader::builder(exporter, runtime::Tokio)
        .with_interval(Duration::from_secs(10))
        .build();

    let provider = SdkMeterProvider::builder()
        .with_reader(reader)
        .with_resource(resource)
        .build();

    Ok(provider)
}

fn init_logger_provider(
    endpoint: &str,
    resource: Resource,
) -> Result<LoggerProvider, Box<dyn std::error::Error>> {
    let endpoint_url = format_otlp_endpoint(endpoint);

    let exporter = LogExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint_url)
        .build()?;

    let provider = LoggerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_resource(resource)
        .build();

    Ok(provider)
}

/// Guard that handles cleanup of telemetry resources
pub struct TelemetryGuard {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
    logger_provider: LoggerProvider,
}

impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        tracing::info!("Shutting down telemetry...");

        if let Err(e) = self.tracer_provider.shutdown() {
            eprintln!("Error shutting down tracer provider: {:?}", e);
        }
        if let Err(e) = self.meter_provider.shutdown() {
            eprintln!("Error shutting down meter provider: {:?}", e);
        }
        if let Err(e) = self.logger_provider.shutdown() {
            eprintln!("Error shutting down logger provider: {:?}", e);
        }
    }
}
