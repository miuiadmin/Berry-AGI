//! End-to-end check that the fixture passes the kernel's adapter conformance.

use orsi_core::adapter::conformance;
use orsi_core::error::OrsiError;

fn write_manifest(dir: &std::path::Path, protocol: &str) -> std::path::PathBuf {
    let manifest_path = dir.join("orsi-adapter.json");
    let manifest = serde_json::json!({
        "id": "fixture",
        "kind": "host",
        "protocol": protocol,
        "version": "0.1.0",
        "capabilities": {"hook": true, "skill": true},
        "limits": {},
        "permissions": [],
        "artifacts": [],
    });
    std::fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("manifest"),
    )
    .expect("write manifest");
    manifest_path
}

#[test]
fn fixture_passes_conformance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest_path = write_manifest(dir.path(), "0.1");

    let binary = env!("CARGO_BIN_EXE_orsi-adapter-fixture");
    let report = conformance(&manifest_path, &[binary.to_string()]).expect("conformance runs");

    assert!(
        report.ok,
        "conformance checks: {:?}",
        report
            .checks
            .iter()
            .map(|check| (&check.name, check.ok, &check.detail))
            .collect::<Vec<_>>()
    );
    assert_eq!(report.manifest.id, "fixture");
    assert_eq!(report.checks.len(), 5);
}

#[test]
fn protocol_version_mismatch_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest_path = write_manifest(dir.path(), "0.2");

    let binary = env!("CARGO_BIN_EXE_orsi-adapter-fixture");
    let result = conformance(&manifest_path, &[binary.to_string()]);

    assert!(
        result.is_err(),
        "protocol 0.2 must not be accepted by a 0.1 kernel"
    );
    assert!(matches!(result, Err(OrsiError::InvalidManifest(_))));
}

#[cfg(unix)]
#[test]
fn multi_line_stdout_flood_fails_and_reaps_the_child() {
    use orsi_core::adapter::AdapterClient;
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().expect("tempdir");
    let pid_path = dir.path().join("fixture.pid");
    let binary = env!("CARGO_BIN_EXE_orsi-adapter-fixture");

    // The fixture floods 40 MiB of valid, non-matching lines and exits
    // without answering initialize. The kernel must fail on closed stdout
    // without buffering the whole stream or waiting for the request timeout.
    let script = "echo $$ > \"$0\"; ORSI_FIXTURE_FLOOD=stream exec \"$1\"";
    let command = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        script.to_string(),
        pid_path.to_string_lossy().into_owned(),
        binary.to_string(),
    ];

    let started = Instant::now();
    let mut client = AdapterClient::spawn(&command).expect("spawn adapter");
    match client.initialize() {
        Err(OrsiError::AdapterProtocol(detail)) => assert!(
            detail.contains("stdout closed") || detail.contains("unconsumed"),
            "expected the bounded reader to fail, got: {detail}"
        ),
        other => panic!("expected AdapterProtocol, got {other:?}"),
    }
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the flood must fail without waiting for the request timeout"
    );

    drop(client);
    let pid = std::fs::read_to_string(&pid_path)
        .expect("the wrapper must record the adapter pid")
        .trim()
        .to_string();
    assert!(!pid.is_empty(), "adapter pid must not be empty");
    wait_until_pid_exits(&pid);
}

#[cfg(unix)]
fn wait_until_pid_exits(pid: &str) {
    use std::process::Command;
    use std::time::{Duration, Instant};

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let alive = Command::new("kill")
            .arg("-0")
            .arg(pid)
            .status()
            .expect("run kill -0")
            .success();
        if !alive {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "adapter child {pid} was not cleaned up"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn oversized_initialize_line_fails_conformance_and_reaps_the_child() {
    use std::process::Command;
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().expect("tempdir");
    let manifest_path = write_manifest(dir.path(), "0.1");
    let pid_path = dir.path().join("fixture.pid");
    let binary = env!("CARGO_BIN_EXE_orsi-adapter-fixture");

    // A shell wrapper sets ORSI_FIXTURE_FLOOD for the fixture only and records
    // the process id before `exec`, so the pid file identifies the adapter
    // child (exec preserves the pid).
    let script = "echo $$ > \"$0\"; ORSI_FIXTURE_FLOOD=initialize exec \"$1\"";
    let command = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        script.to_string(),
        pid_path.to_string_lossy().into_owned(),
        binary.to_string(),
    ];

    let report = conformance(&manifest_path, &command).expect("conformance runs");
    assert!(!report.ok, "flooding initialize must fail conformance");
    let initialize = report
        .checks
        .iter()
        .find(|check| check.name == "initialize")
        .expect("initialize check");
    assert!(!initialize.ok, "initialize must be reported as failed");
    assert!(
        initialize.detail.contains("exceeded"),
        "expected the stdout line cap to trigger, got: {}",
        initialize.detail
    );

    let pid = std::fs::read_to_string(&pid_path)
        .expect("the wrapper must record the adapter pid")
        .trim()
        .to_string();
    assert!(!pid.is_empty(), "adapter pid must not be empty");

    // The adapter client kills and reaps its child; confirm the recorded pid is
    // no longer alive instead of trusting Drop.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let alive = Command::new("kill")
            .arg("-0")
            .arg(&pid)
            .status()
            .expect("run kill -0")
            .success();
        if !alive {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "adapter child {pid} was not cleaned up after conformance failed"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
