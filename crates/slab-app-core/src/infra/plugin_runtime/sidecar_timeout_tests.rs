//! What the host does with a runtime that stops answering, against a real
//! process: the test executable started again as the runtime.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use slab_types::{PluginPermissionsManifest, PluginRuntimeCallRequest, PluginRuntimeCallResponse};
use tokio::io::AsyncBufReadExt;

use super::{PluginSidecarRuntimeClient, PluginSidecarRuntimeKind};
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
        vec![
            "--exact".to_owned(),
            "infra::plugin_runtime::sidecar_timeout_tests::answers_calls_unless_told_to_hold"
                .to_owned(),
            "--nocapture".to_owned(),
            "--".to_owned(),
            dir.path().to_string_lossy().into_owned(),
        ],
        Duration::from_secs(4),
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

async fn call(
    client: PluginSidecarRuntimeClient,
    call_id: &str,
) -> Result<PluginRuntimeCallResponse, AppCoreError> {
    client
        .call(PluginRuntimeCallRequest {
            call_id: call_id.to_owned(),
            plugin_id: "test.plugin".to_owned(),
            root_dir: String::new(),
            entry: "plugin.js".to_owned(),
            bundle: None,
            export_name: "run".to_owned(),
            params: Value::Null,
            permissions: PluginPermissionsManifest::default(),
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

/// The runtime of [`a_runtime_that_stops_answering_is_replaced`]: this test
/// executable started again with `--exact` on this test and, behind `--`, a
/// directory. It writes its process id into the directory and answers every
/// call, unless the directory holds a file named `hold`. Started as part of
/// the suite, without `--`, it does nothing.
#[tokio::test]
async fn answers_calls_unless_told_to_hold() {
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
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if directory.join("hold").exists() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = frame.get("id") else {
            continue;
        };
        writeln!(
            stdout,
            r#"{{"jsonrpc":"2.0","id":{id},"result":{{"result":{{"answered":true}}}}}}"#
        )
        .expect("answer the call");
        stdout.flush().expect("answer the call");
    }
}
