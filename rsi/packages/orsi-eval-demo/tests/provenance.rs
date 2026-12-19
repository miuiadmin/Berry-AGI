//! Provenance attached to `--run-all --out` summaries and `--ledger` records.
//!
//! Provenance is self-reported local metadata, not a signature or external
//! attestation. These tests fix its presence, determinism and documented
//! boundaries; they do not try to prove that a recorded binary produced a
//! recorded result.

use std::process::{Command, Output};
use std::sync::Mutex;

use orsi_eval_demo::ledger;
use orsi_eval_demo::provenance::Provenance;
use orsi_eval_demo::summary;

/// Suite runs touch shared `/tmp` fixtures and worker processes, so the
/// CLI-heavy tests in this binary are serialized.
static SUITE_LOCK: Mutex<()> = Mutex::new(());

fn suite_guard() -> std::sync::MutexGuard<'static, ()> {
    SUITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(args)
        .output()
        .expect("run orsi-eval-demo")
}

fn python3_available() -> bool {
    Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn provenance_fields_are_present_and_deterministic() {
    if !python3_available() {
        eprintln!("python3 not available; skipping provenance determinism");
        return;
    }
    let _guard = suite_guard();

    let first = summary::run_all(None)
        .expect("first run-all aggregates every suite")
        .provenance;
    let second = summary::run_all(None)
        .expect("second run-all aggregates every suite")
        .provenance;

    assert_eq!(first, second, "two consecutive run_all provenance values");
    assert_eq!(
        first.fixture_digest.len(),
        64,
        "fixture_digest is sha256 hex"
    );
    assert!(
        first
            .fixture_digest
            .chars()
            .all(|character| character.is_ascii_hexdigit()),
        "fixture_digest is hex: {}",
        first.fixture_digest
    );
    assert!(!first.orsi_version.is_empty());
    assert!(!first.build_commit.is_empty());
    assert!(!first.target_os.is_empty());
    assert!(!first.target_arch.is_empty());
}

#[test]
fn ledger_records_include_provenance() {
    if !python3_available() {
        eprintln!("python3 not available; skipping ledger provenance");
        return;
    }
    let _guard = suite_guard();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let output = run_cli(&["--run-all", "--ledger", path.to_str().expect("utf-8 path")]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let records = ledger::read_records(&path).expect("ledger parses");
    assert_eq!(records.len(), 5, "run-all writes five suite records");
    let expected = &records[0].provenance;
    for record in &records {
        assert_eq!(
            &record.provenance, expected,
            "one run-all batch shares provenance across {}",
            record.suite
        );
        assert_eq!(record.provenance.fixture_digest.len(), 64);
    }

    let raw = std::fs::read_to_string(&path).expect("ledger file exists");
    let first_line: serde_json::Value =
        serde_json::from_str(raw.lines().next().expect("ledger has a line"))
            .expect("ledger line is JSON");
    let provenance = first_line
        .get("provenance")
        .and_then(serde_json::Value::as_object)
        .expect("record carries a provenance object");
    for key in [
        "orsi_version",
        "build_commit",
        "target_os",
        "target_arch",
        "fixture_digest",
        "python_version",
    ] {
        assert!(provenance.contains_key(key), "provenance is missing {key}");
    }
}

#[test]
fn summary_json_includes_provenance() {
    if !python3_available() {
        eprintln!("python3 not available; skipping summary provenance");
        return;
    }
    let _guard = suite_guard();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("summary.json");
    let output = run_cli(&["--run-all", "--out", path.to_str().expect("utf-8 path")]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("summary file exists"))
            .expect("summary JSON parses");
    let provenance = value
        .get("provenance")
        .and_then(serde_json::Value::as_object)
        .expect("summary carries a provenance object");
    for key in [
        "orsi_version",
        "build_commit",
        "target_os",
        "target_arch",
        "fixture_digest",
        "python_version",
    ] {
        assert!(provenance.contains_key(key), "provenance is missing {key}");
    }
    assert_eq!(
        provenance["orsi_version"],
        env!("CARGO_PKG_VERSION"),
        "orsi_version comes from the package version"
    );
    assert_eq!(
        provenance["fixture_digest"]
            .as_str()
            .expect("fixture_digest is a string")
            .len(),
        64
    );
}

#[test]
fn missing_python_version_serializes_as_null_and_reads_as_unavailable() {
    let provenance = Provenance {
        orsi_version: "0.1.0".to_string(),
        build_commit: "unknown".to_string(),
        target_os: "test-os".to_string(),
        target_arch: "test-arch".to_string(),
        fixture_digest: "0".repeat(64),
        python_version: None,
    };

    let json = serde_json::to_value(&provenance).expect("provenance serializes");
    assert!(
        json["python_version"].is_null(),
        "python_version=None must serialize as null: {json}"
    );
    let line = provenance.summary_line();
    assert!(
        line.contains("python unavailable"),
        "summary line names the missing interpreter: {line}"
    );
    assert!(
        !line.contains('\n'),
        "summary line stays physical-line only"
    );
}

#[test]
fn summary_line_collapses_embedded_newlines_and_control_characters() {
    let provenance = Provenance {
        orsi_version: "0.1.0".to_string(),
        build_commit: "unknown".to_string(),
        target_os: "test-os".to_string(),
        target_arch: "test-arch".to_string(),
        fixture_digest: "0".repeat(64),
        python_version: Some("Python 3.12.1\nwarning:\tcontrol\u{1b}byte".to_string()),
    };

    let line = provenance.summary_line();
    assert!(!line.contains('\n'), "no newline in {line:?}");
    assert!(!line.contains('\r'), "no carriage return in {line:?}");
    assert!(!line.contains('\t'), "no tab in {line:?}");
    assert!(!line.contains('\u{1b}'), "no escape byte in {line:?}");
    assert!(
        line.contains("python Python 3.12.1 warning: control byte"),
        "whitespace is collapsed to single spaces: {line}"
    );
    assert_eq!(
        json_python_version(&provenance),
        "Python 3.12.1\nwarning:\tcontrol\u{1b}byte",
        "JSON keeps the raw probe value"
    );
}

fn json_python_version(provenance: &Provenance) -> String {
    let json = serde_json::to_value(provenance).expect("provenance serializes");
    json["python_version"]
        .as_str()
        .expect("python_version is a string")
        .to_string()
}

#[test]
fn unknown_build_commit_is_allowed() {
    let provenance = Provenance::collect();
    match option_env!("ORSI_BUILD_COMMIT") {
        Some(expected) => assert_eq!(
            provenance.build_commit, expected,
            "a build that set ORSI_BUILD_COMMIT reports it unchanged"
        ),
        None => assert_eq!(
            provenance.build_commit, "unknown",
            "without ORSI_BUILD_COMMIT the value stays unknown instead of being invented"
        ),
    }
    assert!(!provenance.build_commit.is_empty());
}
