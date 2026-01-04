use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use opentelemetry::{global, KeyValue};
use std::sync::Arc;
use tracing::{info, instrument, warn};
use uuid::Uuid;

use crate::model::{CreateTaskRequest, ErrorResponse, HealthResponse, Task, UpdateTaskRequest};
use crate::repository::TaskRepository;

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub repository: TaskRepository,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            repository: TaskRepository::new(),
        }
    }
}

/// Health check endpoint
#[instrument]
pub async fn health() -> impl IntoResponse {
    info!("Health check requested");
    Json(HealthResponse {
        status: "healthy".to_string(),
        service: "rust-otel-sample".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

/// List all tasks
#[instrument(skip(state))]
pub async fn list_tasks(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let tasks = state.repository.list().await;
    record_request_metrics("GET", "/api/v1/tasks", 200);
    record_tasks_gauge(state.repository.count().await);
    Json(tasks)
}

/// Create a new task
#[instrument(skip(state))]
pub async fn create_task(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateTaskRequest>,
) -> impl IntoResponse {
    if payload.title.is_empty() {
        record_request_metrics("POST", "/api/v1/tasks", 400);
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::to_value(ErrorResponse {
                error: "validation_error".to_string(),
                message: "Title cannot be empty".to_string(),
            })
            .unwrap()),
        );
    }

    let task = Task::new(payload.title, payload.description);
    let created = state.repository.create(task).await;
    record_request_metrics("POST", "/api/v1/tasks", 201);
    record_tasks_gauge(state.repository.count().await);

    (
        StatusCode::CREATED,
        Json(serde_json::to_value(created).unwrap()),
    )
}

/// Get a task by ID
#[instrument(skip(state))]
pub async fn get_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match state.repository.get_by_id(id).await {
        Some(task) => {
            record_request_metrics("GET", "/api/v1/tasks/{id}", 200);
            (StatusCode::OK, Json(serde_json::to_value(task).unwrap()))
        }
        None => {
            warn!(task.id = %id, "Task not found");
            record_request_metrics("GET", "/api/v1/tasks/{id}", 404);
            (
                StatusCode::NOT_FOUND,
                Json(
                    serde_json::to_value(ErrorResponse {
                        error: "not_found".to_string(),
                        message: format!("Task {} not found", id),
                    })
                    .unwrap(),
                ),
            )
        }
    }
}

/// Update a task
#[instrument(skip(state))]
pub async fn update_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateTaskRequest>,
) -> impl IntoResponse {
    match state.repository.update(id, payload).await {
        Some(task) => {
            record_request_metrics("PUT", "/api/v1/tasks/{id}", 200);
            (StatusCode::OK, Json(serde_json::to_value(task).unwrap()))
        }
        None => {
            warn!(task.id = %id, "Task not found for update");
            record_request_metrics("PUT", "/api/v1/tasks/{id}", 404);
            (
                StatusCode::NOT_FOUND,
                Json(
                    serde_json::to_value(ErrorResponse {
                        error: "not_found".to_string(),
                        message: format!("Task {} not found", id),
                    })
                    .unwrap(),
                ),
            )
        }
    }
}

/// Delete a task
#[instrument(skip(state))]
pub async fn delete_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if state.repository.delete(id).await {
        record_request_metrics("DELETE", "/api/v1/tasks/{id}", 204);
        record_tasks_gauge(state.repository.count().await);
        StatusCode::NO_CONTENT
    } else {
        warn!(task.id = %id, "Task not found for deletion");
        record_request_metrics("DELETE", "/api/v1/tasks/{id}", 404);
        StatusCode::NOT_FOUND
    }
}

/// Record HTTP request metrics
fn record_request_metrics(method: &str, path: &str, status_code: u16) {
    let meter = global::meter("rust-otel-sample");
    let counter = meter
        .u64_counter("rust_samples_http_requests_total")
        .with_description("Total number of HTTP requests")
        .build();

    counter.add(
        1,
        &[
            KeyValue::new("http_method", method.to_string()),
            KeyValue::new("http_route", path.to_string()),
            KeyValue::new("http_status_code", status_code.to_string()),
        ],
    );
}

/// Record tasks gauge metric
fn record_tasks_gauge(count: usize) {
    let meter = global::meter("rust-otel-sample");
    let gauge = meter
        .u64_gauge("rust_samples_tasks_total")
        .with_description("Current number of tasks")
        .build();

    gauge.record(count as u64, &[]);
}
