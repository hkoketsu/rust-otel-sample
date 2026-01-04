use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, instrument};
use uuid::Uuid;

use crate::model::{Task, UpdateTaskRequest};

/// In-memory task repository
#[derive(Clone, Default)]
pub struct TaskRepository {
    tasks: Arc<RwLock<HashMap<Uuid, Task>>>,
}

impl TaskRepository {
    /// Create a new task repository
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Create a new task
    #[instrument(skip(self), fields(task.title = %task.title))]
    pub async fn create(&self, task: Task) -> Task {
        let mut tasks = self.tasks.write().await;
        let task_clone = task.clone();
        tasks.insert(task.id, task);
        info!(task.id = %task_clone.id, "Task created");
        task_clone
    }

    /// Get a task by ID
    #[instrument(skip(self))]
    pub async fn get_by_id(&self, id: Uuid) -> Option<Task> {
        let tasks = self.tasks.read().await;
        let result = tasks.get(&id).cloned();
        if result.is_some() {
            info!(task.id = %id, "Task found");
        } else {
            info!(task.id = %id, "Task not found");
        }
        result
    }

    /// List all tasks
    #[instrument(skip(self))]
    pub async fn list(&self) -> Vec<Task> {
        let tasks = self.tasks.read().await;
        let result: Vec<Task> = tasks.values().cloned().collect();
        info!(count = result.len(), "Listed tasks");
        result
    }

    /// Update an existing task
    #[instrument(skip(self, update))]
    pub async fn update(&self, id: Uuid, update: UpdateTaskRequest) -> Option<Task> {
        let mut tasks = self.tasks.write().await;

        if let Some(task) = tasks.get_mut(&id) {
            if let Some(title) = update.title {
                task.title = title;
            }
            if let Some(description) = update.description {
                task.description = Some(description);
            }
            if let Some(done) = update.done {
                task.done = done;
            }
            task.updated_at = Utc::now();
            let updated = task.clone();
            info!(task.id = %id, "Task updated");
            Some(updated)
        } else {
            info!(task.id = %id, "Task not found for update");
            None
        }
    }

    /// Delete a task
    #[instrument(skip(self))]
    pub async fn delete(&self, id: Uuid) -> bool {
        let mut tasks = self.tasks.write().await;
        let removed = tasks.remove(&id).is_some();
        if removed {
            info!(task.id = %id, "Task deleted");
        } else {
            info!(task.id = %id, "Task not found for deletion");
        }
        removed
    }

    /// Get the count of tasks
    pub async fn count(&self) -> usize {
        self.tasks.read().await.len()
    }
}
