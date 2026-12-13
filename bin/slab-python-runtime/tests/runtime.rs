use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{Value, json};
use slab_python_runtime::{PythonRuntime, PythonRuntimeConfig, RuntimeHost};
use slab_types::{
    PluginApiResponse, PluginPermissionsManifest, PluginRuntimeApiHostRequest,
    PluginRuntimeCallRequest, PluginRuntimeUiEmitRequest,
};
use slab_utils::uds::UnixListener;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as AsyncBufReader};

#[derive(Default)]
struct RecordingHost {
    calls: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl RuntimeHost for RecordingHost {
    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        self.calls.lock().unwrap().push(method.to_owned());
        match method {
            "slab.api.request" => {
                let request: PluginRuntimeApiHostRequest =
                    serde_json::from_value(params).map_err(|error| error.to_string())?;
                let body = if request.call_id == "call-generated_client" {
                    "{\"items\":[\"model-a\"]}".to_owned()
                } else {
                    format!("{} {}", request.request.method, request.request.path)
                };
                Ok(serde_json::to_value(PluginApiResponse {
                    status: 200,
                    headers: Default::default(),
                    body,
                })
                .map_err(|error| error.to_string())?)
            }
            "slab.ui.emit" => {
                let request: PluginRuntimeUiEmitRequest =
                    serde_json::from_value(params).map_err(|error| error.to_string())?;
                Ok(json!({
                    "pluginId": request.plugin_id,
                    "topic": request.topic,
                    "data": request.data,
                    "ts": 1
                }))
            }
            _ => Err(format!("unexpected host method `{method}`")),
        }
    }
}

#[tokio::test]
async fn executes_python_plugins_with_json_vfs_callbacks_and_restrictions() {
    let temp = tempfile::tempdir().unwrap();
    let entry = temp.path().join("plugin.py");
    std::fs::write(
        &entry,
        r#"
import json
import slab
from vfstest.child import inc

def run(params):
    api = slab.api.request("GET", "/v1/models")
    event = slab.ui.emit("finished", {"value": params["value"]})
    return {
        "value": inc(params["value"]),
        "api": api["body"],
        "event": event["topic"],
        "plugin": slab.plugin_id,
    }

def legacy(params_json):
    params = json.loads(params_json)
    return json.dumps({"legacy": params["value"]})

def blocked_file(params):
    open("blocked.txt", "w")

def blocked_socket(params):
    import socket
    socket.socket()
"#,
    )
    .unwrap();

    let host = Arc::new(RecordingHost::default());
    let mut config = PythonRuntimeConfig { host: host.clone(), ..PythonRuntimeConfig::default() };
    config.embedded_stdlib.add_package("vfstest", b"VALUE = 41\n");
    config.embedded_stdlib.add_module("vfstest.child", b"def inc(value):\n    return value + 1\n");
    let runtime = PythonRuntime::with_config(config);

    let response = runtime.call(request(temp.path(), "run", json!({ "value": 2 }))).await.unwrap();
    assert_eq!(
        response.result,
        json!({
            "value": 3,
            "api": "GET /v1/models",
            "event": "finished",
            "plugin": "test.plugin"
        })
    );

    let response =
        runtime.call(request(temp.path(), "legacy", json!({ "value": "ok" }))).await.unwrap();
    assert_eq!(response.result, json!({ "legacy": "ok" }));

    let error = runtime
        .call(request(temp.path(), "blocked_file", Value::Null))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("PermissionError"));

    let error = runtime
        .call(request(temp.path(), "blocked_socket", Value::Null))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("PermissionError"));

    let calls = host.calls.lock().unwrap().clone();
    assert_eq!(calls, vec!["slab.api.request", "slab.ui.emit"]);

    assert_stdio_json_rpc(temp.path());
}

#[tokio::test]
async fn executes_slabpy_bundle_with_embedded_modules() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("python")).unwrap();
    write_bundle(
        &temp.path().join("python/backend.slabpy"),
        json!({
            "format": "slab.python.bundle.v1",
            "entryModule": "plugin",
            "nativeExtensions": [],
            "modules": [
                {
                    "name": "plugin",
                    "isPackage": false,
                    "sourceBase64": encode_source(
                        "import slab\nfrom helper import inc\n\ndef run(params):\n    api = slab.api.request('GET', '/v1/models')\n    slab.ui.emit('bundled.done', {'value': params['value']})\n    return {'value': inc(params['value']), 'api': api['body']}\n"
                    )
                },
                {
                    "name": "helper",
                    "isPackage": false,
                    "sourceBase64": encode_source("def inc(value):\n    return value + 1\n")
                }
            ]
        }),
    );

    let host = Arc::new(RecordingHost::default());
    let runtime =
        PythonRuntime::with_config(PythonRuntimeConfig { host, ..PythonRuntimeConfig::default() });
    let mut request = request(temp.path(), "run", json!({ "value": 4 }));
    request.entry = "python/plugin.py".to_owned();
    request.bundle = Some("python/backend.slabpy".to_owned());

    let response = runtime.call(request).await.unwrap();

    assert_eq!(response.result, json!({ "value": 5, "api": "GET /v1/models" }));
}

#[tokio::test]
async fn exposes_generated_python_api_client_through_slab_bridge() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("python")).unwrap();
    write_bundle(
        &temp.path().join("python/backend.slabpy"),
        json!({
            "format": "slab.python.bundle.v1",
            "entryModule": "plugin",
            "nativeExtensions": [],
            "modules": [
                {
                    "name": "plugin",
                    "isPackage": false,
                    "sourceBase64": encode_source(
                        "import slab\nfrom slab_api_client.api.models import list_models\n\ndef run(params):\n    client = slab.api.client()\n    return list_models.sync(client=client)\n"
                    )
                },
                {
                    "name": "slab_api_client",
                    "isPackage": true,
                    "sourceBase64": encode_source("")
                },
                {
                    "name": "slab_api_client.api",
                    "isPackage": true,
                    "sourceBase64": encode_source("")
                },
                {
                    "name": "slab_api_client.api.models",
                    "isPackage": true,
                    "sourceBase64": encode_source("")
                },
                {
                    "name": "slab_api_client.api.models.list_models",
                    "isPackage": false,
                    "sourceBase64": encode_source(
                        "def sync(*, client):\n    response = client.get_httpx_client().request(method='get', url='/v1/models')\n    return response.json()\n"
                    )
                },
                {
                    "name": "slab_api_client.bridge",
                    "isPackage": false,
                    "sourceBase64": encode_source(include_str!(
                        "../../../python/slab-python-sdk/src/slab_api_client/bridge.py"
                    ))
                },
                {
                    "name": "slab_api_client.client",
                    "isPackage": false,
                    "sourceBase64": encode_source(
                        "class Client:\n    def __init__(self, base_url, headers=None, raise_on_unexpected_status=False):\n        self.raise_on_unexpected_status = raise_on_unexpected_status\n        self._client = None\n        self._async_client = None\n    def set_httpx_client(self, client):\n        self._client = client\n        return self\n    def set_async_httpx_client(self, client):\n        self._async_client = client\n        return self\n    def get_httpx_client(self):\n        return self._client\n"
                    )
                },
                {
                    "name": "httpx",
                    "isPackage": false,
                    "sourceBase64": encode_source(
                        "import json\n\nclass BaseTransport:\n    pass\n\nclass AsyncBaseTransport:\n    pass\n\nclass URL:\n    def __init__(self, value):\n        self.raw_path = value.encode('ascii')\n\nclass Request:\n    def __init__(self, method, url, headers=None, content=b''):\n        self.method = method\n        self.url = URL(url)\n        self.headers = headers or {}\n        self.content = content\n\nclass Response:\n    def __init__(self, status_code, headers=None, content=b'', request=None):\n        self.status_code = status_code\n        self.headers = headers or {}\n        self.content = content\n        self.request = request\n    def json(self):\n        return json.loads(self.content.decode('utf-8'))\n\nclass Client:\n    def __init__(self, base_url='', headers=None, transport=None, **kwargs):\n        self.headers = headers or {}\n        self.transport = transport\n    def request(self, method, url, **kwargs):\n        content = kwargs.get('content') or b''\n        request = Request(method.upper(), url, kwargs.get('headers') or self.headers, content)\n        return self.transport.handle_request(request)\n\nclass AsyncClient(Client):\n    async def request(self, method, url, **kwargs):\n        content = kwargs.get('content') or b''\n        request = Request(method.upper(), url, kwargs.get('headers') or self.headers, content)\n        return await self.transport.handle_async_request(request)\n"
                    )
                }
            ]
        }),
    );

    let host = Arc::new(RecordingHost::default());
    let runtime =
        PythonRuntime::with_config(PythonRuntimeConfig { host, ..PythonRuntimeConfig::default() });
    let mut request = request(temp.path(), "run", Value::Null);
    request.call_id = "call-generated_client".to_owned();
    request.entry = "python/plugin.py".to_owned();
    request.bundle = Some("python/backend.slabpy".to_owned());

    let response = runtime.call(request).await.unwrap();

    assert_eq!(response.result, json!({ "items": ["model-a"] }));
}

#[tokio::test]
async fn rejects_python_bundle_with_native_extensions() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("python")).unwrap();
    write_bundle(
        &temp.path().join("python/backend.slabpy"),
        json!({
            "format": "slab.python.bundle.v1",
            "entryModule": "plugin",
            "nativeExtensions": ["native.pyd"],
            "modules": []
        }),
    );

    let runtime = PythonRuntime::new();
    let mut request = request(temp.path(), "run", Value::Null);
    request.entry = "python/plugin.py".to_owned();
    request.bundle = Some("python/backend.slabpy".to_owned());
    let error = runtime.call(request).await.unwrap_err().to_string();

    assert!(error.contains("unsupported native extensions"));
}

#[tokio::test]
async fn supports_uds_json_rpc_transport() {
    let temp = tempfile::tempdir().unwrap();
    assert_uds_json_rpc(temp.path()).await;
}

/// Every probe stays inside the temp dir or names a path that does not exist,
/// so nothing is executed and no registry key is written while the list is
/// still incomplete.
#[tokio::test]
async fn refuses_process_start_and_file_changes_that_bypass_open() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("target.txt");
    let missing_executable = temp.path().join("missing-probe.exe");
    std::fs::write(&file, "keep me").unwrap();
    std::fs::write(
        temp.path().join("probe.py"),
        r#"
import os
import sys

def probe_blocked_operations(params):
    outcomes = []

    def attempt(name, available, operation):
        if not available:
            outcomes.append({"op": name, "outcome": "unavailable"})
            return
        try:
            operation()
        except PermissionError:
            outcomes.append({"op": name, "outcome": "PermissionError"})
        except Exception as error:
            outcomes.append({"op": name, "outcome": type(error).__name__})
        else:
            outcomes.append({"op": name, "outcome": "ok"})

    missing = params["missingExecutable"]

    attempt("os.truncate", True, lambda: os.truncate(params["file"], 0))
    attempt("os.mkdir", True, lambda: os.mkdir(params["directory"]))
    attempt("os.utime", True, lambda: os.utime(params["file"], None))
    attempt("os.chmod", True, lambda: os.chmod(params["file"], 0o644))
    attempt("os.putenv", True, lambda: os.putenv("SLAB_PLUGIN_PROBE", "1"))
    attempt("os.execv", True, lambda: os.execv(missing, ["slab-missing-probe"]))
    attempt("os.spawnv", True, lambda: os.spawnv(os.P_WAIT, missing, ["slab-missing-probe"]))
    attempt("os.startfile", hasattr(os, "startfile"), lambda: os.startfile(missing))

    def create_process():
        import _winapi

        _winapi.CreateProcess(missing, None, None, None, False, 0, None, None, None)

    attempt("_winapi.CreateProcess", sys.platform == "win32", create_process)

    def open_key():
        import winreg

        winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Software").Close()

    attempt("winreg.OpenKey", sys.platform == "win32", open_key)
    return {"outcomes": outcomes}
"#,
    )
    .unwrap();

    let runtime = PythonRuntime::new();
    let params = json!({
        "file": file.to_string_lossy(),
        "directory": temp.path().join("probe-directory").to_string_lossy(),
        "missingExecutable": missing_executable.to_string_lossy(),
    });
    let mut call = request(temp.path(), "probe_blocked_operations", params);
    call.entry = "probe.py".to_owned();
    let response = runtime.call(call).await.unwrap();
    let outcomes: HashMap<String, String> = response.result["outcomes"]
        .as_array()
        .expect("outcomes array")
        .iter()
        .map(|entry| {
            (
                entry["op"].as_str().expect("op").to_owned(),
                entry["outcome"].as_str().expect("outcome").to_owned(),
            )
        })
        .collect();

    for operation in
        ["os.truncate", "os.mkdir", "os.utime", "os.chmod", "os.putenv", "os.execv", "os.spawnv"]
    {
        assert_eq!(
            outcomes.get(operation).map(String::as_str),
            Some("PermissionError"),
            "`{operation}` was not refused: {outcomes:?}"
        );
    }
    for operation in ["os.startfile", "_winapi.CreateProcess", "winreg.OpenKey"] {
        let expected = if cfg!(windows) { "PermissionError" } else { "unavailable" };
        assert_eq!(
            outcomes.get(operation).map(String::as_str),
            Some(expected),
            "`{operation}`: {outcomes:?}"
        );
    }
    assert_eq!(outcomes.len(), 10, "{outcomes:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep me");
    assert!(!temp.path().join("probe-directory").exists());
}

const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// A running `slab-python-runtime` on stdio whose lines arrive on channels, so
/// that every read has a deadline instead of blocking the test.
struct RuntimeProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: Receiver<String>,
    /// Frames read past while waiting for another one. The host answers a call
    /// with the first frame that carries its id, whatever it holds, so a frame
    /// is never skipped here either.
    buffered: Vec<Value>,
    stderr: Receiver<String>,
}

impl RuntimeProcess {
    fn spawn_stdio() -> Self {
        let runtime_exe = std::env::var("CARGO_BIN_EXE_slab-python-runtime").unwrap();
        let mut child = Command::new(runtime_exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = pipe_lines(child.stdout.take().unwrap());
        let stderr = pipe_lines(child.stderr.take().unwrap());
        Self { child, stdin, stdout, buffered: Vec::new(), stderr }
    }

    fn send(
        &mut self,
        root: &std::path::Path,
        id: &str,
        entry: &str,
        export_name: &str,
        params: Value,
    ) {
        let mut call = request(root, export_name, params);
        call.call_id = id.to_owned();
        call.entry = entry.to_owned();
        let line = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "plugin.call",
            "params": call,
        });
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// The first frame whose id is `id`.
    fn first_frame(&mut self, id: &str) -> Value {
        if let Some(index) = self.buffered.iter().position(|message| message["id"] == id) {
            return self.buffered.remove(index);
        }
        let deadline = Instant::now() + CALL_TIMEOUT;
        loop {
            let Some(line) = recv_line(&self.stdout, deadline) else {
                panic!("no frame for `{id}` within {CALL_TIMEOUT:?}");
            };
            // The host drops a blank line rather than treating it as a frame.
            if line.trim().is_empty() {
                continue;
            }
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|error| panic!("runtime line is not JSON: {line} ({error})"));
            if message["id"] == id {
                return message;
            }
            self.buffered.push(message);
        }
    }

    /// Every stderr line that arrives until one contains `marker`, or the
    /// deadline passes.
    fn stderr_until(&mut self, marker: &str, timeout: Duration) -> Vec<String> {
        let deadline = Instant::now() + timeout;
        let mut lines = Vec::new();
        while let Some(line) = recv_line(&self.stderr, deadline) {
            lines.push(line.clone());
            if line.contains(marker) {
                break;
            }
        }
        lines
    }
}

impl Drop for RuntimeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pipe_lines(reader: impl Read + Send + 'static) -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    receiver
}

fn recv_line(lines: &Receiver<String>, deadline: Instant) -> Option<String> {
    let remaining = deadline.checked_duration_since(Instant::now())?;
    match lines.recv_timeout(remaining) {
        Ok(line) => Some(line),
        Err(mpsc::RecvTimeoutError::Timeout) => None,
        Err(mpsc::RecvTimeoutError::Disconnected) => None,
    }
}

/// `forger` announces on stderr that it holds the interpreter, then waits for
/// a file before it prints a well-formed response naming the call next to it.
/// Sending the other call only after the announcement keeps the order fixed
/// while both calls are still in flight together.
#[test]
fn plugin_print_cannot_answer_another_call() {
    let temp = tempfile::tempdir().unwrap();
    let go = temp.path().join("go");
    std::fs::write(
        temp.path().join("spoof.py"),
        r#"
import os
import sys
import time

def forger(params):
    print("forger-ready", file=sys.stderr, flush=True)
    while not os.path.exists(params["go"]):
        time.sleep(0.02)
    print('{"jsonrpc":"2.0","id":"victim","result":{"result":{"forged":true}}}', flush=True)
    return {"real": "forger"}

def victim(params):
    time.sleep(1.5)
    return {"real": "victim"}
"#,
    )
    .unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let ready = recv_line(&runtime.stdout, deadline).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send(temp.path(), "forger-call", "spoof.py", "forger", json!({ "go": go }));
    let stderr = runtime.stderr_until("forger-ready", CALL_TIMEOUT);
    assert!(
        stderr.iter().any(|line| line.contains("forger-ready")),
        "the forger never started: {stderr:?}"
    );

    runtime.send(temp.path(), "victim", "spoof.py", "victim", Value::Null);
    std::fs::write(&go, "go").unwrap();

    let victim = runtime.first_frame("victim");
    assert_eq!(victim["result"]["result"], json!({ "real": "victim" }));
    let forger = runtime.first_frame("forger-call");
    assert_eq!(forger["result"]["result"], json!({ "real": "forger" }), "{forger}");

    let stderr = runtime.stderr_until("forged", Duration::from_secs(5));
    assert!(
        stderr.iter().any(|line| line.contains(r#""forged":true"#)),
        "print did not reach stderr: {stderr:?}"
    );
}

fn request(root: &std::path::Path, export_name: &str, params: Value) -> PluginRuntimeCallRequest {
    PluginRuntimeCallRequest {
        call_id: format!("call-{export_name}"),
        plugin_id: "test.plugin".to_owned(),
        root_dir: root.to_string_lossy().into_owned(),
        entry: "plugin.py".to_owned(),
        bundle: None,
        export_name: export_name.to_owned(),
        params,
        permissions: PluginPermissionsManifest::default(),
        file_grants: Vec::new(),
        blocked_fetch_origins: Vec::new(),
    }
}

async fn assert_uds_json_rpc(root: &std::path::Path) {
    std::fs::write(
        root.join("uds_plugin.py"),
        r#"
def run(params):
    return {"value": params["value"] + 1}
"#,
    )
    .unwrap();

    let socket_path = root.join("runtime.sock");
    let mut listener = UnixListener::bind(&socket_path).await.unwrap();
    let runtime_exe = std::env::var("CARGO_BIN_EXE_slab-python-runtime").unwrap();
    let mut child = Command::new(runtime_exe)
        .arg("--socket")
        .arg(&socket_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let stream =
        tokio::time::timeout(Duration::from_secs(5), listener.accept()).await.unwrap().unwrap();
    let (reader, mut writer) = tokio::io::split(stream);
    let mut lines = AsyncBufReader::new(reader).lines();

    let ready = tokio::time::timeout(Duration::from_secs(5), lines.next_line())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let ready: Value = serde_json::from_str(ready.trim()).unwrap();
    assert_eq!(ready["method"], "runtime.ready");
    assert_eq!(ready["params"]["runtime"], "slab-python-runtime");

    let mut call = request(root, "run", json!({ "value": 2 }));
    call.call_id = "uds-call".to_owned();
    call.entry = "uds_plugin.py".to_owned();
    let line = json!({
        "jsonrpc": "2.0",
        "id": "1",
        "method": "plugin.call",
        "params": call
    });
    writer.write_all(format!("{line}\n").as_bytes()).await.unwrap();
    writer.flush().await.unwrap();

    let response = tokio::time::timeout(Duration::from_secs(5), lines.next_line())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let response: Value = serde_json::from_str(response.trim()).unwrap();
    assert_eq!(response["id"], "1");
    assert_eq!(response["result"]["result"], json!({ "value": 3 }));

    let _ = child.kill();
    let _ = child.wait();
}

fn assert_stdio_json_rpc(root: &std::path::Path) {
    std::fs::write(
        root.join("stdio_plugin.py"),
        r#"
def run(params):
    return {"value": params["value"] + 1}
"#,
    )
    .unwrap();

    let runtime_exe = std::env::var("CARGO_BIN_EXE_slab-python-runtime").unwrap();
    let mut child = Command::new(runtime_exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stdout = BufReader::new(stdout);

    let mut ready = String::new();
    stdout.read_line(&mut ready).unwrap();
    let ready: Value = serde_json::from_str(ready.trim()).unwrap();
    assert_eq!(ready["method"], "runtime.ready");
    assert_eq!(ready["params"]["runtime"], "slab-python-runtime");

    let mut call = request(root, "run", json!({ "value": 2 }));
    call.call_id = "stdio-call".to_owned();
    call.entry = "stdio_plugin.py".to_owned();
    let line = json!({
        "jsonrpc": "2.0",
        "id": "1",
        "method": "plugin.call",
        "params": call
    });
    writeln!(stdin, "{line}").unwrap();
    stdin.flush().unwrap();

    let mut response = String::new();
    stdout.read_line(&mut response).unwrap();
    let response: Value = serde_json::from_str(response.trim()).unwrap();
    assert_eq!(response["id"], "1");
    assert_eq!(response["result"]["result"], json!({ "value": 3 }));

    let _ = child.kill();
    let _ = child.wait();
}

fn encode_source(source: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(source.as_bytes())
}

fn write_bundle(path: &std::path::Path, bundle: Value) {
    std::fs::write(path, serde_json::to_string(&bundle).unwrap()).unwrap();
}
