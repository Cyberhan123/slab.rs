//! The `--plugin-worker` mode: run the one call the supervisor sends, answer
//! it, and exit.

use std::sync::Arc;

use anyhow::{anyhow, bail};
use serde_json::Value;
use slab_jsonrpc::JSONRPCMessage;
use slab_jsonrpc::host::{JsonRpcRuntimeHost, parse_wire_message};
use slab_jsonrpc::stdio::split_process_stdout;
use slab_types::PluginRuntimeCallRequest;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

use crate::executor::PluginExecutor;
use crate::supervisor::answer_frame;
use crate::{PythonRuntime, PythonRuntimeConfig};

/// Serves the call that arrives on standard input, then ends the process.
pub async fn serve_worker_call() -> anyhow::Result<()> {
    // Standard output is the channel to the supervisor; what the plugin prints
    // leaves through standard error instead.
    let protocol = tokio::fs::File::from_std(split_process_stdout()?);

    let (callback_host, callbacks) = JsonRpcRuntimeHost::new();
    let callback_host = Arc::new(callback_host);
    let runtime = Arc::new(PythonRuntime::with_config(PythonRuntimeConfig {
        host: callback_host.clone(),
        ..PythonRuntimeConfig::default()
    }));
    runtime.initialize()?;

    let (answer, answered) = oneshot::channel::<String>();
    let (notify, written) = oneshot::channel::<()>();
    tokio::spawn(write_frames(callbacks, answered, protocol, notify));

    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let Some(call) = input.next_line().await? else {
        return Ok(());
    };
    let request = match parse_wire_message(&call) {
        Ok(JSONRPCMessage::Request(request)) => request,
        Ok(_) | Err(_) => bail!("the first frame from the supervisor is not a request"),
    };
    let id = request.id;
    let outcome = run_call(runtime, request.params.unwrap_or(Value::Null));
    tokio::pin!(outcome);
    let line = loop {
        tokio::select! {
            result = &mut outcome => {
                break answer_frame(id, result.map_err(|error| error.to_string()));
            }
            frame = input.next_line() => match frame {
                // The supervisor's answer to a callback goes to whoever waits for it.
                Ok(Some(frame)) => match parse_wire_message(&frame) {
                    Ok(JSONRPCMessage::Response(response)) => {
                        callback_host.resolve_response(response.id, Ok(response.result)).await;
                    }
                    Ok(JSONRPCMessage::Error(error)) => {
                        callback_host.resolve_response(error.id, Err(error.error)).await;
                    }
                    _ => {}
                },
                // The supervisor is gone. A call that is still running cannot
                // be stopped from in here, so the process ends instead.
                Ok(None) | Err(_) => std::process::exit(0),
            },
        }
    };
    let _ = answer.send(line);
    let _ = written.await;
    std::process::exit(0)
}

/// Runs the call. Only the call's own result travels: the response envelope
/// is the supervisor's to write.
async fn run_call(runtime: Arc<PythonRuntime>, params: Value) -> anyhow::Result<Value> {
    let request: PluginRuntimeCallRequest = serde_json::from_value(params)
        .map_err(|error| anyhow!("invalid plugin.call params: {error}"))?;
    let response = runtime.execute(request).await?;
    Ok(response.result)
}

/// Writes the callback frames as they come, then the answer, and reports once
/// the answer is out.
async fn write_frames(
    mut callbacks: mpsc::UnboundedReceiver<String>,
    mut answered: oneshot::Receiver<String>,
    mut protocol: tokio::fs::File,
    written: oneshot::Sender<()>,
) {
    loop {
        tokio::select! {
            frame = callbacks.recv() => {
                let Some(frame) = frame else { break };
                if write_frame(&mut protocol, &frame).await.is_err() {
                    break;
                }
            }
            answer = &mut answered => {
                let Ok(answer) = answer else { break };
                let _ = write_frame(&mut protocol, &answer).await;
                let _ = written.send(());
                break;
            }
        }
    }
}

async fn write_frame(protocol: &mut tokio::fs::File, frame: &str) -> std::io::Result<()> {
    protocol.write_all(frame.as_bytes()).await?;
    protocol.write_all(b"\n").await?;
    protocol.flush().await
}
