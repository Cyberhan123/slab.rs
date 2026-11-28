mod media;

pub(crate) use media::{
    cleanup_dir, parse_json_payload, parse_json_payload_optional, read_managed_file, save_rgb_png,
    serialize_json_payload,
};

use tracing::info;

use super::ModelService;
use super::model::MODEL_DOWNLOAD_TASK_TYPE;
use crate::context::WorkerState;
use crate::domain::models::{TaskResult, TaskStatus, TaskView};
use crate::error::AppCoreError;
use crate::infra::db::TaskStore;

#[derive(Clone)]
pub struct TaskApplicationService {
    state: WorkerState,
    model_service: ModelService,
}

impl TaskApplicationService {
    pub fn new(state: WorkerState, model_service: ModelService) -> Self {
        Self { state, model_service }
    }

    pub async fn list_tasks(&self, task_type: Option<&str>) -> Result<Vec<TaskView>, AppCoreError> {
        let records = self.state.store().list_tasks(task_type).await?;
        Ok(records.into_iter().map(|record| TaskView::from(&record)).collect())
    }

    pub async fn get_task(&self, id: &str) -> Result<TaskView, AppCoreError> {
        let record = self
            .state
            .store()
            .get_task(id)
            .await?
            .ok_or_else(|| AppCoreError::NotFound(format!("task {id} not found")))?;

        Ok(TaskView::from(&record))
    }

    pub async fn get_task_result(&self, id: &str) -> Result<TaskResult, AppCoreError> {
        let record = self
            .state
            .store()
            .get_task(id)
            .await?
            .ok_or_else(|| AppCoreError::NotFound(format!("task {id} not found")))?;

        match record.status {
            TaskStatus::Succeeded => Ok(record
                .result_data
                .map(|data| {
                    deserialize_task_result(&data)
                        .unwrap_or(TaskResult { text: Some(data), ..TaskResult::default() })
                })
                .unwrap_or_default()),
            status => {
                Err(AppCoreError::BadRequest(format!("task is not succeeded (status: {status})")))
            }
        }
    }

    pub async fn cancel_task(&self, id: &str) -> Result<TaskView, AppCoreError> {
        let record = self
            .state
            .store()
            .get_task(id)
            .await?
            .ok_or_else(|| AppCoreError::NotFound(format!("task {id} not found")))?;

        if !record.status.is_cancellable() {
            return Err(AppCoreError::BadRequest(format!(
                "task {id} is not cancellable (status: {})",
                record.status
            )));
        }

        // The status write is conditional on the task still being active: a task
        // that finishes between the check above and this write keeps its result
        // instead of being flipped to `cancelled`.
        let cancelled = self
            .state
            .store()
            .update_task_status_if_active(id, TaskStatus::Cancelled, None, None)
            .await?;
        if !cancelled {
            let status = self
                .state
                .store()
                .get_task(id)
                .await?
                .map_or("gone".to_owned(), |record| record.status.to_string());
            return Err(AppCoreError::BadRequest(format!(
                "task {id} is not cancellable (status: {status})"
            )));
        }
        self.state.cancel_operation(id);

        info!(task_id = %id, "task cancelled");
        let updated =
            self.state.store().get_task(id).await?.ok_or_else(|| {
                AppCoreError::NotFound(format!("task {id} not found after cancel"))
            })?;
        Ok(TaskView::from(&updated))
    }

    pub async fn restart_task(&self, id: &str) -> Result<TaskView, AppCoreError> {
        let record = self
            .state
            .store()
            .get_task(id)
            .await?
            .ok_or_else(|| AppCoreError::NotFound(format!("task {id} not found")))?;

        if record.task_type != MODEL_DOWNLOAD_TASK_TYPE {
            return Err(AppCoreError::BadRequest(format!(
                "task type `{}` does not support restart",
                record.task_type
            )));
        }

        self.model_service.restart_model_download_task(record).await?;
        let updated =
            self.state.store().get_task(id).await?.ok_or_else(|| {
                AppCoreError::NotFound(format!("task {id} not found after restart"))
            })?;
        Ok(TaskView::from(&updated))
    }
}

fn deserialize_task_result(raw: &str) -> Result<TaskResult, serde_json::Error> {
    serde_json::from_str(raw)
}

#[cfg(test)]
mod tests {
    use super::deserialize_task_result;

    #[test]
    fn deserializes_structured_task_result() {
        let result = deserialize_task_result(
            r#"{"text":"done","images":["a.png","b.png"],"segments":[{"start_ms":0,"end_ms":120,"text":"hello"}]}"#,
        )
        .expect("task result should deserialize");

        assert_eq!(result.text.as_deref(), Some("done"));
        assert_eq!(result.images.as_deref(), Some(&["a.png".to_owned(), "b.png".to_owned()][..]));
        let segments = result.segments.expect("segments should be present");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text.as_deref(), Some("hello"));
    }

    #[test]
    fn rejects_non_object_task_result_json() {
        assert!(deserialize_task_result(r#""plain text""#).is_err());
    }
}
