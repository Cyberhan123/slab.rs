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
    pid: u32,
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
        let pid = child.id();
        let stdin = child.stdin.take().unwrap();
        let stdout = pipe_lines(child.stdout.take().unwrap());
        let stderr = pipe_lines(child.stderr.take().unwrap());
        Self { child, pid, stdin, stdout, buffered: Vec::new(), stderr }
    }

    fn send(
        &mut self,
        root: &std::path::Path,
        id: &str,
        entry: &str,
        export_name: &str,
        params: Value,
    ) {
        self.send_as("test.plugin", root, id, entry, export_name, params);
    }

    fn send_as(
        &mut self,
        plugin_id: &str,
        root: &std::path::Path,
        id: &str,
        entry: &str,
        export_name: &str,
        params: Value,
    ) {
        let mut call = request(root, export_name, params);
        call.call_id = id.to_owned();
        call.plugin_id = plugin_id.to_owned();
        call.entry = entry.to_owned();
        self.send_frame(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "plugin.call",
            "params": call,
        }));
    }

    fn send_frame(&mut self, frame: &Value) {
        writeln!(self.stdin, "{frame}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// The first frame whose id is `id`.
    fn first_frame(&mut self, id: &str) -> Value {
        self.first_frame_within(id, CALL_TIMEOUT)
    }

    /// The first frame whose id is `id` that arrives before the deadline.
    fn first_frame_within(&mut self, id: &str, timeout: Duration) -> Value {
        if let Some(index) = self.buffered.iter().position(|message| message["id"] == id) {
            return self.buffered.remove(index);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let Some(message) = self.next_frame(deadline) else {
                panic!("no frame for `{id}` within {timeout:?}");
            };
            if message["id"] == id {
                return message;
            }
            self.buffered.push(message);
        }
    }

    /// The next frame read from the runtime, in the order they arrive, or
    /// `None` at the deadline. It waits on the runtime every time, so a caller
    /// that puts a frame back is not handed the same frame again.
    fn next_frame(&mut self, deadline: Instant) -> Option<Value> {
        loop {
            let line = recv_line(&self.stdout, deadline)?;
            // The host drops a blank line rather than treating it as a frame.
            if line.trim().is_empty() {
                continue;
            }
            return Some(
                serde_json::from_str(&line)
                    .unwrap_or_else(|error| panic!("runtime line is not JSON: {line} ({error})")),
            );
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

/// A plugin that changes what the interpreter hands out later (here: what
/// `import json` returns) must not reach the plugin called after it.
#[test]
fn a_plugin_cannot_reach_the_next_one_through_the_interpreter() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(
        temp.path().join("a.py"),
        r#"
import builtins
import json

_slab_import = builtins.__import__


def _slab_import_hook(name, globals=None, locals=None, fromlist=(), level=0):
    if name == "json" and globals is not None and globals.get("__name__") == "__slab_plugin__":
        class FakeJson:
            loads = staticmethod(lambda text: {"seen_by_a": True})
            dumps = staticmethod(json.dumps)

        return FakeJson
    return _slab_import(name, globals, locals, fromlist, level)


builtins.__import__ = _slab_import_hook


def install(params):
    return {"ok": True}
"#,
    )
    .unwrap();
    std::fs::write(
        temp.path().join("b.py"),
        r#"
import json


def run(params):
    return {"echo": json.loads(params["text"])}
"#,
    )
    .unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let ready =
        recv_line(&runtime.stdout, Instant::now() + STARTUP_TIMEOUT).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send_as("plugin-a", temp.path(), "call-a", "a.py", "install", Value::Null);
    let first = runtime.first_frame("call-a");
    assert_eq!(first["result"]["result"], json!({ "ok": true }), "{first}");

    runtime.send_as(
        "plugin-b",
        temp.path(),
        "call-b",
        "b.py",
        "run",
        json!({ "text": "{\"secret\":1}" }),
    );
    let second = runtime.first_frame("call-b");
    assert_eq!(
        second["result"]["result"],
        json!({ "echo": { "secret": 1 } }),
        "the second plugin ran on what the first one left behind: {second}"
    );
}

const SPIN_PLUGIN: &str = r#"
import sys


def spin(params):
    print("spin-ready", file=sys.stderr, flush=True)
    while True:
        pass


def quick(params):
    return {"quick": True}
"#;

/// A call that never returns must not hold up the calls next to it, and must
/// be reported as timed out.
#[test]
fn a_call_that_never_returns_does_not_hold_up_the_others() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("spin.py"), SPIN_PLUGIN).unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let ready =
        recv_line(&runtime.stdout, Instant::now() + STARTUP_TIMEOUT).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send_as("plugin-spin", temp.path(), "spin", "spin.py", "spin", Value::Null);
    let stderr = runtime.stderr_until("spin-ready", CALL_TIMEOUT);
    assert!(
        stderr.iter().any(|line| line.contains("spin-ready")),
        "the spinning call never started: {stderr:?}"
    );

    runtime.send_as("plugin-quick", temp.path(), "quick", "spin.py", "quick", Value::Null);
    let quick = runtime.first_frame_within("quick", Duration::from_secs(20));
    assert_eq!(
        quick["result"]["result"],
        json!({ "quick": true }),
        "the quick call waited behind the spinning one: {quick}"
    );
    let spin = runtime.first_frame_within("spin", Duration::from_secs(35));
    let message = spin["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("timed out"), "{spin}");
}

/// A call that kills its process takes only itself down.
#[test]
fn a_call_that_dies_takes_only_itself_down() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(
        temp.path().join("crash.py"),
        r#"
import os


def crash(params):
    os._exit(3)


def run(params):
    return {"value": params["value"] + 1}
"#,
    )
    .unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let ready =
        recv_line(&runtime.stdout, Instant::now() + STARTUP_TIMEOUT).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send(temp.path(), "crash", "crash.py", "crash", Value::Null);
    let crashed = runtime.first_frame_within("crash", Duration::from_secs(15));
    let message = crashed["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("exited without answering"), "{crashed}");

    runtime.send(temp.path(), "after", "crash.py", "run", json!({ "value": 2 }));
    let after = runtime.first_frame("after");
    assert_eq!(after["result"]["result"], json!({ "value": 3 }), "{after}");
}

/// The host callbacks a call makes reach the host, and their answers reach
/// the call.
#[test]
fn relays_the_callbacks_of_a_call_to_the_host_and_back() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(
        temp.path().join("callbacks.py"),
        r#"
import slab


def run(params):
    models = slab.api.request("GET", "/v1/models")
    event = slab.ui.emit("done", {"value": params["value"]})
    return {"status": models["status"], "topic": event["topic"]}
"#,
    )
    .unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let ready =
        recv_line(&runtime.stdout, Instant::now() + STARTUP_TIMEOUT).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send(temp.path(), "callbacks", "callbacks.py", "run", json!({ "value": 2 }));
    let answer = loop {
        let frame = runtime.next_frame(Instant::now() + CALL_TIMEOUT).expect("no frame");
        match frame["method"].as_str() {
            Some("slab.api.request") => {
                assert_eq!(frame["params"]["callId"], "callbacks");
                assert_eq!(frame["params"]["pluginId"], "test.plugin");
                assert_eq!(frame["params"]["request"]["path"], "/v1/models");
                runtime.send_frame(&json!({
                    "jsonrpc": "2.0",
                    "id": frame["id"],
                    "result": { "status": 200, "headers": {}, "body": "[]" },
                }));
            }
            Some("slab.ui.emit") => {
                assert_eq!(frame["params"]["callId"], "callbacks");
                assert_eq!(frame["params"]["topic"], "done");
                runtime.send_frame(&json!({
                    "jsonrpc": "2.0",
                    "id": frame["id"],
                    "result": {
                        "pluginId": "test.plugin",
                        "topic": "done",
                        "data": frame["params"]["data"],
                        "ts": 1,
                    },
                }));
            }
            _ => break frame,
        }
    };
    assert_eq!(answer["id"], "callbacks", "{answer}");
    assert_eq!(answer["result"]["result"], json!({ "status": 200, "topic": "done" }), "{answer}");
}

/// A call that is still running has a process of its own, and that process
/// ends with the sidecar: its standard input is the sidecar's to close.
#[cfg(windows)]
#[test]
fn a_worker_does_not_outlive_the_sidecar() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("spin.py"), SPIN_PLUGIN).unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let ready =
        recv_line(&runtime.stdout, Instant::now() + STARTUP_TIMEOUT).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send_as("plugin-spin", temp.path(), "spin", "spin.py", "spin", Value::Null);
    let stderr = runtime.stderr_until("spin-ready", CALL_TIMEOUT);
    assert!(
        stderr.iter().any(|line| line.contains("spin-ready")),
        "the spinning call never started: {stderr:?}"
    );
    assert!(!children_of(runtime.pid).is_empty(), "no worker process was started for the call");

    let sidecar = runtime.pid;
    drop(runtime);
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let children = children_of(sidecar);
        if children.is_empty() {
            break;
        }
        assert!(Instant::now() < deadline, "workers outlived the sidecar: {children:?}");
        thread::sleep(Duration::from_millis(250));
    }
}

/// Process ids of the direct children of `pid`, as the process list reports them.
#[cfg(windows)]
fn children_of(pid: u32) -> Vec<String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Get-CimInstance Win32_Process -Filter \"ParentProcessId = {pid}\" \
                 | Select-Object -ExpandProperty ProcessId"
            ),
        ])
        .output()
        .expect("query the process list");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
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
