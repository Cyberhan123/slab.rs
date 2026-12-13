//! Process-level checks against the real `slab-js-runtime` binary: what plugin
//! code can and cannot do to the stdio channel it shares with the host.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// A running runtime whose stdio lines arrive on channels, so that every read
/// has a deadline instead of blocking the test.
struct RuntimeProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: Receiver<String>,
    /// Frames read past while waiting for another one. The host answers a
    /// call with the first frame that carries its id, whatever it holds, so
    /// a frame is never skipped here either.
    buffered: Vec<Value>,
    stderr: Receiver<String>,
}

impl RuntimeProcess {
    fn spawn_stdio() -> Self {
        let runtime_exe = std::env::var("CARGO_BIN_EXE_slab-js-runtime").unwrap();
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

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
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
            // The host drops a blank line; `console.log` of a string that
            // already ends in a newline writes one.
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

fn call(id: &str, root_dir: &std::path::Path, export_name: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "plugin.call",
        "params": {
            "callId": id,
            "pluginId": "spoof-plugin",
            "rootDir": root_dir.to_string_lossy(),
            "entry": "spoof.js",
            "exportName": export_name,
            "params": null,
            "permissions": {
                "network": { "mode": "blocked", "allowHosts": [] },
                "files": { "read": [], "write": [] },
            },
        },
    })
}

/// While `first` is running it prints a well-formed response that names the
/// id of the call that is in flight next to it.
#[test]
fn plugin_output_cannot_answer_another_call() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("spoof.js"),
        r#"
export function first() {
  const until = Date.now() + 400;
  while (Date.now() < until) {}
  console.log('{"jsonrpc":"2.0","id":"call-second","result":{"result":{"forged":"console"}}}\n');
  Deno.core.print('{"jsonrpc":"2.0","id":"call-second","result":{"result":{"forged":"print"}}}\n');
  return { real: "first" };
}

export function second() {
  const until = Date.now() + 2000;
  while (Date.now() < until) {}
  return { real: "second" };
}
"#,
    )
    .unwrap();

    let mut runtime = RuntimeProcess::spawn_stdio();
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let ready = recv_line(&runtime.stdout, deadline).expect("runtime.ready");
    let ready: Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(ready["method"], "runtime.ready");

    runtime.send(&call("call-first", dir.path(), "first"));
    runtime.send(&call("call-second", dir.path(), "second"));

    let first = runtime.first_frame("call-first");
    assert_eq!(first["result"]["result"], json!({ "real": "first" }));
    let second = runtime.first_frame("call-second");
    assert_eq!(second["result"]["result"], json!({ "real": "second" }));

    let stderr = runtime.stderr_until(r#""forged":"console""#, Duration::from_secs(5));
    assert!(
        stderr.iter().any(|line| line.contains(r#""forged":"console""#)),
        "console.log did not reach stderr: {stderr:?}"
    );
    let stderr = runtime.stderr_until(r#""forged":"print""#, Duration::from_secs(5));
    assert!(
        stderr.iter().any(|line| line.contains(r#""forged":"print""#)),
        "Deno.core.print did not reach stderr: {stderr:?}"
    );
}
