//! What the host does with the runtime process it owns, against a real
//! process: the test executable started again as the runtime.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use slab_types::{PluginPermissionsManifest, PluginRuntimeCallRequest, PluginRuntimeCallResponse};
use tokio::io::AsyncBufReadExt;

use super::PluginSidecarRuntimeClient;
use super::PluginSidecarRuntimeKind;
use super::sidecar::CALLBACK_CONCURRENCY;
use crate::error::AppCoreError;

/// A runtime that never answers is ended once a call has waited on it for the
/// call limit. The calls in flight on it fail with it, its process is gone,
/// and the next call runs on a new one.
#[tokio::test]
async fn a_runtime_that_stops_answering_is_replaced() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join("hold"), "").expect("hold the calls");
    let client = PluginSidecarRuntimeClient::for_test(
        PluginSidecarRuntimeKind::JavaScript,
        std::env::current_exe().expect("current test executable"),
        runtime_arguments(dir.path()),
        Duration::from_secs(4),
        "http://127.0.0.1:1".to_owned(),
    );

    let first = tokio::spawn(call(client.clone(), "first"));
    tokio::time::sleep(Duration::from_secs(1)).await;
    let second = call(client.clone(), "second").await;
    assert!(
        matches!(
            &second,
            Err(AppCoreError::BadRequest(message))
                if message.contains("slab-js-runtime was ended because a call on it timed out")
        ),
        "the call next to the one that timed out: {second:?}"
    );
    let first = first.await.expect("the first call joins");
    assert!(
        matches!(
            &first,
            Err(AppCoreError::Internal(message))
                if message.contains("JS plugin runtime call timed out after 4000ms")
        ),
        "{first:?}"
    );

    let held = runtime_pids(dir.path());
    assert_eq!(held.len(), 1, "the runtimes that started: {held:?}");
    assert!(has_ended(held[0]).await, "the runtime that was ended is still running");

    std::fs::remove_file(dir.path().join("hold")).expect("let the calls through");
    let third = call(client, "third").await.expect("the call on the new runtime");
    assert_eq!(third.result, json!({ "answered": true }));

    let started = runtime_pids(dir.path());
    assert_eq!(started.len(), 2, "the runtimes that started: {started:?}");
    assert_ne!(started[0], started[1], "the call ran on the runtime that was ended");
}

/// A callback that takes its time does not hold up what the runtime sends
/// after it: the host handles each callback on its own.
#[tokio::test]
async fn a_slow_callback_does_not_hold_up_what_the_runtime_sends_after_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let api = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("the API server");
    let client = runtime_client(
        dir.path(),
        format!("http://{}", api.local_addr().expect("the API server's address")),
        Duration::from_secs(15),
    );

    let slow = tokio::spawn(call(client.clone(), "slow"));
    // The callback is in flight once the API server has its request.
    let (held, _) = tokio::time::timeout(Duration::from_secs(10), api.accept())
        .await
        .expect("the callback reaches the API server")
        .expect("the API server takes the request");
    assert!(!slow.is_finished(), "the slow call ended before its callback was settled");

    let started = std::time::Instant::now();
    let next = call(client, "next").await.expect("the call sent after the slow one");
    assert_eq!(next.result, json!({ "answered": true }));
    assert!(
        started.elapsed() < Duration::from_millis(1_500),
        "the answer waited behind the callback: {:?}",
        started.elapsed()
    );

    // Letting the held request go fails the callback, which ends the slow call.
    drop(held);
    let slow = slow.await.expect("the slow call joins").expect("the slow call is answered");
    assert_eq!(slow.result, json!({ "answered": 1, "refused": 0 }));
}

/// How many callbacks the `fan-out` call asks for at once: more than run side
/// by side.
const CALLBACKS_PER_FAN_OUT: usize = CALLBACK_CONCURRENCY + 4;
const _: () = assert!(CALLBACKS_PER_FAN_OUT > CALLBACK_CONCURRENCY);

/// Only so many callbacks run at once. One more than that is refused on the
/// spot, and the runtime is told why.
#[tokio::test]
async fn callbacks_beyond_the_limit_are_refused_at_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let api = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("the API server");
    let api_base_url = format!("http://{}", api.local_addr().expect("the API server's address"));
    tokio::spawn(hold_every_request(api));
    let client = runtime_client(dir.path(), api_base_url, Duration::from_secs(60));

    let started = std::time::Instant::now();
    let fan_out = call(client, "fan-out").await.expect("the call is answered");
    assert_eq!(
        fan_out.result,
        json!({
            "answered": CALLBACK_CONCURRENCY,
            "refused": CALLBACKS_PER_FAN_OUT - CALLBACK_CONCURRENCY,
        }),
        "{fan_out:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the callbacks did not run next to each other: {:?}",
        started.elapsed()
    );
}

/// Takes every request and answers none of them.
async fn hold_every_request(listener: tokio::net::TcpListener) {
    use tokio::io::AsyncReadExt;

    let mut held = Vec::new();
    while let Ok((mut socket, _)) = listener.accept().await {
        let mut request = [0u8; 1024];
        let _ = socket.read(&mut request).await;
        held.push(socket);
    }
}

fn runtime_client(
    dir: &Path,
    api_base_url: String,
    call_timeout: Duration,
) -> PluginSidecarRuntimeClient {
    PluginSidecarRuntimeClient::for_test(
        PluginSidecarRuntimeKind::JavaScript,
        std::env::current_exe().expect("current test executable"),
        runtime_arguments(dir),
        call_timeout,
        api_base_url,
    )
}

fn runtime_arguments(dir: &Path) -> Vec<String> {
    vec![
        "--exact".to_owned(),
        "infra::plugin_runtime::sidecar_process_tests::acts_as_the_runtime_of_the_other_tests"
            .to_owned(),
        "--nocapture".to_owned(),
        "--".to_owned(),
        dir.to_string_lossy().into_owned(),
    ]
}

async fn call(
    client: PluginSidecarRuntimeClient,
    call_id: &str,
) -> Result<PluginRuntimeCallResponse, AppCoreError> {
    let mut permissions = PluginPermissionsManifest::default();
    permissions.slab_api.push("models:read".to_owned());
    client
        .call(PluginRuntimeCallRequest {
            call_id: call_id.to_owned(),
            plugin_id: "test.plugin".to_owned(),
            root_dir: String::new(),
            entry: "plugin.js".to_owned(),
            bundle: None,
            export_name: "run".to_owned(),
            params: Value::Null,
            permissions,
            file_grants: Vec::new(),
            blocked_fetch_origins: Vec::new(),
        })
        .await
}

/// The process ids the runtimes wrote down, in the order they started.
fn runtime_pids(dir: &Path) -> Vec<u32> {
    std::fs::read_to_string(dir.join("started"))
        .expect("the runtimes write their process id down")
        .lines()
        .map(|line| line.parse().expect("a process id"))
        .collect()
}

/// Whether the process is gone. The runtime is killed shortly after the host
/// lets go of it, so this is polled rather than read once.
async fn has_ended(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    for _ in 0..50 {
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        match system.process(pid) {
            None => return true,
            Some(process) if process.status() == sysinfo::ProcessStatus::Zombie => return true,
            Some(_) => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
    false
}

/// The runtime of the tests above: this test executable started again with
/// `--exact` on this test and, behind `--`, a directory. It writes its process
/// id into the directory and answers every call with `{"answered": true}`,
/// unless the directory holds a file named `hold`. Two calls stand for a
/// runtime that asks the host for something: `slow` makes one API request and
/// answers once it is settled; `fan-out` makes [`CALLBACKS_PER_FAN_OUT`] at
/// once and answers with how many were answered and how many refused. Started
/// as part of the suite, without `--`, it does nothing.
#[tokio::test]
async fn acts_as_the_runtime_of_the_other_tests() {
    let directory = match std::env::args().skip_while(|arg| arg != "--").nth(1) {
        Some(directory) => PathBuf::from(directory),
        None => return,
    };
    let mut started = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join("started"))
        .expect("write the process id down");
    writeln!(started, "{}", std::process::id()).expect("process id");

    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, r#"{{"jsonrpc":"2.0","method":"runtime.ready","params":{{}}}}"#)
        .expect("report ready");
    stdout.flush().expect("report ready");
    let mut waiting = HashMap::<String, Tally>::new();
    let mut callbacks = HashMap::<String, String>::new();
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(frame) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = frame["id"].as_str() else {
            continue;
        };
        if frame["method"] == "plugin.call" {
            if directory.join("hold").exists() {
                continue;
            }
            let (call_id, count) = match frame["params"]["callId"].as_str() {
                Some("slow") => ("slow", 1),
                Some("fan-out") => ("fan-out", CALLBACKS_PER_FAN_OUT),
                _ => {
                    answer(&mut stdout, id, json!({ "answered": true }));
                    continue;
                }
            };
            waiting.insert(id.to_owned(), Tally { left: count, answered: 0, refused: 0 });
            for index in 0..count {
                let callback = format!("cb-{index}");
                callbacks.insert(callback.clone(), id.to_owned());
                writeln!(
                    stdout,
                    "{}",
                    callback_request(&callback, call_id, &frame["params"]["pluginId"])
                )
                .expect("ask the host");
            }
            stdout.flush().expect("ask the host");
            continue;
        }
        // Anything else that carries an id is the host's answer to a callback.
        let Some(call) = callbacks.remove(id) else {
            continue;
        };
        let tally = waiting.get_mut(&call).expect("the call waits for this callback");
        tally.left -= 1;
        if frame["error"]["message"].as_str().is_some_and(|message| message.contains("in flight")) {
            tally.refused += 1;
        } else {
            tally.answered += 1;
        }
        if tally.left == 0 {
            let settled = json!({ "answered": tally.answered, "refused": tally.refused });
            waiting.remove(&call);
            answer(&mut stdout, &call, settled);
        }
    }
}

/// A call that still waits for the host to settle its callbacks.
struct Tally {
    left: usize,
    answered: usize,
    refused: usize,
}

/// How long the host is told to wait for an API request that nothing answers.
const HELD_REQUEST_MS: u64 = 2_000;

/// A `slab.api.request` for the call with the id `call_id`.
fn callback_request(callback: &str, call_id: &str, plugin_id: &Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": callback,
        "method": "slab.api.request",
        "params": {
            "callId": call_id,
            "pluginId": plugin_id,
            "request": {
                "method": "GET",
                "path": "/v1/models",
                "headers": {},
                "body": null,
                "timeoutMs": HELD_REQUEST_MS,
            },
        },
    })
    .to_string()
}

fn answer(stdout: &mut impl Write, id: &str, result: Value) {
    writeln!(stdout, "{}", json!({ "jsonrpc": "2.0", "id": id, "result": { "result": result } }))
        .expect("answer the call");
    stdout.flush().expect("answer the call");
}
