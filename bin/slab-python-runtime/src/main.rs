use std::path::PathBuf;
use std::sync::Arc;

use slab_python_runtime::api::jsonrpc::{JsonRpcRuntimeHost, serve_stdio, serve_uds};
use slab_python_runtime::{
    PluginExecutor, WORKER_MODE_ARGUMENT, WorkerSupervisor, serve_worker_call,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    slab_utils::log::init_stderr_tracing("info");

    let command = RuntimeCommand::parse(std::env::args().skip(1))?;
    if let RuntimeCommand::PluginWorker = command {
        return serve_worker_call().await;
    }
    let (host, outbound) = JsonRpcRuntimeHost::new();
    let host = Arc::new(host);
    // Each call runs in a worker process of its own; this process only starts
    // them and passes the callbacks.
    let executor: Arc<dyn PluginExecutor> = Arc::new(WorkerSupervisor::new(host.clone()));
    match command {
        RuntimeCommand::PluginJsonRpc { socket: Some(socket) } => {
            serve_uds(host, executor, outbound, &socket).await
        }
        RuntimeCommand::PluginJsonRpc { socket: None } => {
            serve_stdio(host, executor, outbound).await
        }
        RuntimeCommand::PluginWorker => unreachable!("handled above"),
    }
}

enum RuntimeCommand {
    PluginJsonRpc {
        socket: Option<PathBuf>,
    },
    /// Runs the one call a supervisor sends on standard input, then exits.
    PluginWorker,
}

impl RuntimeCommand {
    fn parse<I>(args: I) -> anyhow::Result<Self>
    where
        I: Iterator<Item = String>,
    {
        Self::parse_plugin_args(args)
    }

    fn parse_plugin_args<I>(mut args: I) -> anyhow::Result<Self>
    where
        I: Iterator<Item = String>,
    {
        let mut socket = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--socket" => {
                    let Some(value) = args.next() else {
                        anyhow::bail!("--socket requires a value");
                    };
                    socket = Some(PathBuf::from(value));
                }
                WORKER_MODE_ARGUMENT => {
                    if let Some(other) = args.next() {
                        anyhow::bail!(
                            "`{WORKER_MODE_ARGUMENT}` takes no other argument, got `{other}`"
                        );
                    }
                    return Ok(Self::PluginWorker);
                }
                _ => anyhow::bail!("unknown slab-python-runtime plugin argument `{arg}`"),
            }
        }

        Ok(Self::PluginJsonRpc { socket })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::RuntimeCommand;

    #[test]
    fn parses_default_plugin_json_rpc_mode() {
        let command = RuntimeCommand::parse([].into_iter()).unwrap();

        assert!(matches!(command, RuntimeCommand::PluginJsonRpc { socket: None }));
    }

    #[test]
    fn parses_plugin_mode_socket() {
        let command =
            RuntimeCommand::parse(["--socket", "runtime.sock"].into_iter().map(str::to_owned))
                .unwrap();

        let RuntimeCommand::PluginJsonRpc { socket } = command else {
            panic!("`--socket` was not read as the JSON-RPC mode");
        };
        assert_eq!(socket, Some(PathBuf::from("runtime.sock")));
    }

    #[test]
    fn parses_the_worker_mode() {
        let command =
            RuntimeCommand::parse([super::WORKER_MODE_ARGUMENT].into_iter().map(str::to_owned))
                .unwrap();

        assert!(matches!(command, RuntimeCommand::PluginWorker));
    }

    #[test]
    fn refuses_the_worker_mode_next_to_another_argument() {
        let error = match RuntimeCommand::parse(
            [super::WORKER_MODE_ARGUMENT, "--socket"].into_iter().map(str::to_owned),
        ) {
            Ok(_) => panic!("the worker mode took another argument"),
            Err(error) => error,
        };

        assert!(error.to_string().contains("takes no other argument"), "{error}");
    }
}
