//! A worker process for every plugin call.
//!
//! The sidecar used to run each call in its own process, so every Python
//! plugin shared one interpreter: what a plugin left behind in `builtins`, in
//! `sys` or in the C modules was there for the next one, and a call that never
//! returned held the interpreter for good.
//!
//! [`WorkerSupervisor`] starts a worker for each call, from the executable it
//! runs in with [`WORKER_MODE_ARGUMENT`], passes the call's host callbacks
//! between the worker and the host, and ends the worker when the call runs
//! longer than [`CALL_LIMIT`]. A worker does not outlive its supervisor: it
//! exits as soon as its standard input closes.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use serde_json::Value;
use slab_jsonrpc::host::{parse_wire_message, serialize_wire_message};
use slab_jsonrpc::{
    APPLICATION_ERROR, JSONRPCError, JSONRPCErrorError, JSONRPCMessage, JSONRPCRequest,
    JSONRPCResponse, RequestId,
};
use slab_types::{PluginRuntimeCallRequest, PluginRuntimeCallResponse};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::oneshot;

use crate::domain::RuntimeHost;
use crate::executor::PluginExecutor;

/// How long one call may take, the start of its worker included. It is the
/// limit the JS runtime gives a call as well.
pub const CALL_LIMIT: Duration = Duration::from_secs(30);

/// The argument that makes this executable run one call for a supervisor.
pub const WORKER_MODE_ARGUMENT: &str = "--plugin-worker";

/// How long a worker that has answered is given to exit by itself.
const EXIT_GRACE: Duration = Duration::from_secs(2);

pub struct WorkerSupervisor {
    host: Arc<dyn RuntimeHost>,
    worker_executable: PathBuf,
    call_limit: Duration,
}

impl WorkerSupervisor {
    /// Starts workers from the executable this runs in.
    pub fn new(host: Arc<dyn RuntimeHost>) -> Self {
        let worker_executable =
            std::env::current_exe().unwrap_or_else(|_| PathBuf::from("slab-python-runtime"));
        Self { host, worker_executable, call_limit: CALL_LIMIT }
    }
}

#[async_trait::async_trait]
impl PluginExecutor for WorkerSupervisor {
    async fn execute(
        &self,
        request: PluginRuntimeCallRequest,
    ) -> anyhow::Result<PluginRuntimeCallResponse> {
        let mut worker = Command::new(&self.worker_executable)
            .arg(WORKER_MODE_ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| {
                format!(
                    "failed to start the Python plugin worker from {}",
                    self.worker_executable.display()
                )
            })?;
        let mut stdin =
            worker.stdin.take().context("the Python plugin worker has no standard input")?;
        let stdout =
            worker.stdout.take().context("the Python plugin worker has no standard output")?;

        let call = JSONRPCMessage::Request(JSONRPCRequest {
            id: RequestId::String(request.call_id.clone()),
            method: "plugin.call".to_owned(),
            params: Some(serde_json::to_value(&request)?),
            trace: None,
        });
        write_line(&mut stdin, &serialize_wire_message(&call)?).await?;

        let (answer, answered) = oneshot::channel();
        let relaying = tokio::spawn(relay_frames(stdout, stdin, Arc::clone(&self.host), answer));

        let result = match tokio::time::timeout(self.call_limit, answered).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => bail!("the Python plugin worker stopped relaying"),
            Err(_) => {
                // A call that runs too long cannot be stopped from inside the
                // worker: it may sit in Python with the interpreter held. The
                // worker is ended instead, and takes the call with it.
                relaying.abort();
                let _ = worker.kill().await;
                bail!("Python plugin execution timed out after {}s", self.call_limit.as_secs());
            }
        };
        // A worker exits by itself once it has answered; one that does not is
        // not kept.
        let status = match tokio::time::timeout(EXIT_GRACE, worker.wait()).await {
            Ok(status) => status.ok(),
            Err(_) => {
                let _ = worker.kill().await;
                worker.wait().await.ok()
            }
        };
        relaying.abort();
        match result {
            Ok(result) => Ok(PluginRuntimeCallResponse { result }),
            // The exit status says how a worker that did not answer ended.
            Err(message) => match status {
                Some(status) if !status.success() => bail!("{message} ({status})"),
                _ => bail!("{message}"),
            },
        }
    }
}

/// Passes the worker's frames on: the call's answer goes to whoever waits for
/// it, and each host callback goes to the host, which authorizes it against
/// the call the same way it would from this process.
async fn relay_frames(
    stdout: ChildStdout,
    mut stdin: ChildStdin,
    host: Arc<dyn RuntimeHost>,
    answer: oneshot::Sender<Result<Value, String>>,
) {
    let mut answer = Some(answer);
    let mut frames = BufReader::new(stdout).lines();
    let silence = loop {
        let frame = match frames.next_line().await {
            Ok(Some(frame)) => frame,
            Ok(None) => break "the Python plugin worker exited without answering".to_owned(),
            Err(error) => break format!("failed to read from the Python plugin worker: {error}"),
        };
        if frame.trim().is_empty() {
            continue;
        }
        match parse_wire_message(&frame) {
            Ok(JSONRPCMessage::Response(response)) => {
                if let Some(answer) = answer.take() {
                    let _ = answer.send(Ok(response.result));
                }
            }
            Ok(JSONRPCMessage::Error(error)) => {
                if let Some(answer) = answer.take() {
                    let _ = answer.send(Err(error.error.message));
                }
            }
            Ok(JSONRPCMessage::Request(callback)) => {
                let result =
                    host.request(&callback.method, callback.params.unwrap_or(Value::Null)).await;
                if write_line(&mut stdin, &answer_frame(callback.id, result)).await.is_err() {
                    break "the Python plugin worker is not listening for callback answers"
                        .to_owned();
                }
            }
            Ok(JSONRPCMessage::Notification(_)) => {}
            Err(error) => {
                tracing::warn!(?error, "invalid JSON-RPC line from the Python plugin worker");
            }
        }
    };
    if let Some(answer) = answer.take() {
        let _ = answer.send(Err(silence));
    }
}

/// A frame carrying the outcome of a request: a response, or an error frame
/// with why it was refused.
pub(crate) fn answer_frame(id: RequestId, result: Result<Value, String>) -> String {
    let frame = match result {
        Ok(result) => JSONRPCMessage::Response(JSONRPCResponse { id, result }),
        Err(message) => JSONRPCMessage::Error(JSONRPCError {
            error: JSONRPCErrorError { code: APPLICATION_ERROR, data: None, message },
            id,
        }),
    };
    serialize_wire_message(&frame).unwrap_or_default()
}

async fn write_line(stdin: &mut ChildStdin, line: &str) -> std::io::Result<()> {
    stdin.write_all(line.as_bytes()).await?;
    stdin.write_all(b"\n").await?;
    stdin.flush().await
}
