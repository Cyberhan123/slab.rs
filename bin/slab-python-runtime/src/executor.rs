use anyhow::Result;
use async_trait::async_trait;
use slab_types::{PluginRuntimeCallRequest, PluginRuntimeCallResponse};

/// Runs one plugin call.
///
/// [`PythonRuntime`](crate::PythonRuntime) runs it in this process.
/// [`WorkerSupervisor`](crate::WorkerSupervisor) runs it in a worker process
/// started for the call, and is what the sidecar serves with.
#[async_trait]
pub trait PluginExecutor: Send + Sync {
    async fn execute(&self, request: PluginRuntimeCallRequest)
    -> Result<PluginRuntimeCallResponse>;
}
