//! `--ledger` and `--history` tests.

use std::fs;
use std::process::{Command, Output};
use std::sync::Mutex;

use orsi_eval_demo::ledger::{self, LedgerCandidate, LedgerError, LedgerRecord, SCHEMA_VERSION};
use orsi_eval_demo::provenance::Provenance;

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

fn sample_record(suite: &str, created_at_unix: u64) -> LedgerRecord {
    ledger::build_record(
        suite,
        12,
        "C3",
        "ACCEPT",
        vec![LedgerCandidate {
            id: "good".to_string(),
            grade: "C3".to_string(),
            decision: "ACCEPT".to_string(),
        }],
        &serde_json::json!({"schema_version": "res0-demo-summary-1", "suite": suite}),
        created_at_unix,
        "sample-nonce",
        &Provenance::collect(),
    )
    .expect("sample record builds")
}

#[test]
fn ledger_writes_records_for_selected_mode() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated --ledger");
        return;
    }
    let _guard = suite_guard();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let output = run_cli(&[
        "--isolated-suite",
        "--ledger",
        path.to_str().expect("utf-8 path"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let records = ledger::read_records(&path).expect("ledger parses");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.schema_version, SCHEMA_VERSION);
    assert!(
        record.run_id.starts_with("run-"),
        "run_id: {}",
        record.run_id
    );
    assert_eq!(record.run_id.len(), 20, "run- plus 16 hex characters");
    assert!(
        record.run_id[4..].chars().all(|ch| ch.is_ascii_hexdigit()),
        "run_id suffix is hex: {}",
        record.run_id
    );
    assert_eq!(record.suite, "isolated");
    assert_eq!(record.case_count, 14);
    assert_eq!(record.claim_grade, "C3");
    assert_eq!(record.decision, "ACCEPT");
    assert!(record.candidates.is_empty());
    assert_eq!(record.report_sha256.len(), 64);
    assert!(
        record
            .report_sha256
            .chars()
            .all(|ch| ch.is_ascii_hexdigit())
    );

    let raw = fs::read_to_string(&path).expect("ledger file exists");
    assert!(raw.ends_with('\n'), "records must be newline-terminated");
    assert_eq!(raw.lines().count(), 1);
    let parsed: serde_json::Value = serde_json::from_str(raw.trim_end()).expect("line is JSON");
    assert_eq!(parsed["schema_version"], SCHEMA_VERSION);
    assert_eq!(parsed["suite"], "isolated");
}

#[test]
fn ledger_run_all_writes_five_records() {
    if !python3_available() {
        eprintln!("python3 not available; skipping run-all --ledger");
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
    let suites: Vec<&str> = records.iter().map(|record| record.suite.as_str()).collect();
    assert_eq!(
        suites,
        ["toy", "real", "shared", "isolated", "selection"],
        "run-all must append records in summary order"
    );
    assert_eq!(records[0].case_count, 12);
    assert_eq!(records[0].candidates.len(), 4, "toy carries candidates");
    assert_eq!(records[1].case_count, 22);
    assert!(records[1].candidates.is_empty());
    assert_eq!(records[2].case_count, 14);
    assert!(records[2].candidates.is_empty());
    assert_eq!(records[3].case_count, 14);
    assert!(records[3].candidates.is_empty());
    assert_eq!(records[4].case_count, 14);
    assert_eq!(
        records[4].candidates.len(),
        4,
        "selection carries candidates"
    );
    assert!(
        records
            .iter()
            .all(|record| record.created_at_unix == records[0].created_at_unix),
        "one run-all batch shares a timestamp"
    );
}

#[test]
fn ledger_selection_record_has_four_candidates() {
    if !python3_available() {
        eprintln!("python3 not available; skipping selection --ledger");
        return;
    }
    let _guard = suite_guard();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let output = run_cli(&[
        "--selection-suite",
        "--ledger",
        path.to_str().expect("utf-8 path"),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let records = ledger::read_records(&path).expect("ledger parses");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.suite, "selection");
    assert_eq!(record.claim_grade, "C3");
    assert_eq!(record.decision, "ACCEPT");
    let ids: Vec<&str> = record
        .candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();
    assert_eq!(ids, ["good", "gate-only", "harmful", "placebo"]);
    let grades: Vec<&str> = record
        .candidates
        .iter()
        .map(|candidate| candidate.grade.as_str())
        .collect();
    assert_eq!(grades, ["C3", "C2", "REJECT", "C0"]);
    let decisions: Vec<&str> = record
        .candidates
        .iter()
        .map(|candidate| candidate.decision.as_str())
        .collect();
    assert_eq!(decisions, ["ACCEPT", "ACCEPT", "REJECT", "REJECT"]);
}

#[test]
fn ledger_history_reads_records_and_json_shape() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let records = vec![sample_record("toy", 100), sample_record("real", 200)];
    ledger::append_records(&path, &records).expect("append sample records");

    let table = run_cli(&["--history", path.to_str().expect("utf-8 path")]);
    assert!(
        table.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&table.stderr)
    );
    let stdout = String::from_utf8_lossy(&table.stdout);
    assert!(stdout.contains("run_id"), "table header: {stdout}");
    assert!(stdout.contains("suite"), "table header: {stdout}");
    assert!(stdout.contains("toy"), "table rows: {stdout}");
    assert!(stdout.contains("real"), "table rows: {stdout}");
    assert!(
        stdout.contains("good:C3/ACCEPT"),
        "candidates column: {stdout}"
    );
    assert!(stdout.contains("run-"), "short run id is shown: {stdout}");

    let json = run_cli(&["--history", path.to_str().expect("utf-8 path"), "--json"]);
    assert!(
        json.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json.stderr)
    );
    let parsed: Vec<serde_json::Value> =
        serde_json::from_slice(&json.stdout).expect("history --json is an array");
    assert_eq!(parsed.len(), 2);
    for record in &parsed {
        for key in [
            "schema_version",
            "run_id",
            "created_at_unix",
            "suite",
            "case_count",
            "claim_grade",
            "decision",
            "candidates",
            "report_sha256",
            "provenance",
        ] {
            assert!(record.get(key).is_some(), "record is missing {key}");
        }
        assert_eq!(record["schema_version"], SCHEMA_VERSION);
        assert!(record["candidates"].is_array());
    }
    assert_eq!(parsed[0]["suite"], "toy");
    assert_eq!(parsed[1]["created_at_unix"], 200);
}

#[test]
fn ledger_invalid_line_reports_line_number() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("broken.jsonl");
    let good = serde_json::to_string(&sample_record("toy", 1)).expect("record serializes");
    fs::write(&path, format!("{good}\nnot json\n")).expect("write broken ledger");

    match ledger::read_records(&path) {
        Err(LedgerError::ParseLine { line: 2, .. }) => {}
        other => panic!("expected ParseLine at line 2, got {other:?}"),
    }

    let output = run_cli(&["--history", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("line 2"), "stderr: {stderr}");
    assert!(stderr.contains("invalid ledger record"), "stderr: {stderr}");
}

#[test]
fn ledger_trailing_incomplete_line_reports_line_number() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("truncated.jsonl");
    let good = serde_json::to_string(&sample_record("toy", 1)).expect("record serializes");
    fs::write(&path, format!("{good}\n{good}")).expect("write truncated ledger");

    match ledger::read_records(&path) {
        Err(LedgerError::TrailingIncompleteLine { line: 2 }) => {}
        other => panic!("expected TrailingIncompleteLine at line 2, got {other:?}"),
    }

    let output = run_cli(&["--history", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("line 2"), "stderr: {stderr}");
    assert!(
        stderr.contains("incomplete trailing line"),
        "stderr: {stderr}"
    );
}

#[test]
fn ledger_missing_parent_is_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("missing").join("ledger.jsonl");
    let record = sample_record("toy", 1);

    match ledger::append_records(&path, &[record]) {
        Err(LedgerError::ParentMissing(parent)) => {
            assert_eq!(parent, path.parent().expect("path has a parent"));
        }
        other => panic!("expected ParentMissing, got {other:?}"),
    }
    assert!(
        !dir.path().join("missing").exists(),
        "--ledger must not create the parent directory"
    );
}

#[test]
fn ledger_directory_path_is_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let record = sample_record("toy", 1);

    match ledger::append_records(dir.path(), &[record]) {
        Err(LedgerError::NotAFile(path)) => assert_eq!(path, dir.path()),
        other => panic!("expected NotAFile from append, got {other:?}"),
    }
    match ledger::read_records(dir.path()) {
        Err(LedgerError::NotAFile(path)) => assert_eq!(path, dir.path()),
        other => panic!("expected NotAFile from read, got {other:?}"),
    }
}

#[test]
fn ledger_appends_not_overwrites() {
    if !python3_available() {
        eprintln!("python3 not available; skipping append test");
        return;
    }
    let _guard = suite_guard();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");

    let real = run_cli(&["--real", "--ledger", path.to_str().expect("utf-8 path")]);
    assert!(
        real.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&real.stderr)
    );
    let after_first = fs::read_to_string(&path).expect("first record exists");
    assert_eq!(after_first.lines().count(), 1);

    let isolated = run_cli(&[
        "--isolated-suite",
        "--ledger",
        path.to_str().expect("utf-8 path"),
    ]);
    assert!(
        isolated.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&isolated.stderr)
    );
    let after_second = fs::read_to_string(&path).expect("second record exists");
    assert_eq!(after_second.lines().count(), 2);
    assert!(
        after_second.starts_with(&after_first),
        "the first record must be preserved byte-for-byte"
    );

    let records = ledger::read_records(&path).expect("ledger parses");
    let suites: Vec<&str> = records.iter().map(|record| record.suite.as_str()).collect();
    assert_eq!(suites, ["real", "isolated"]);
}

#[test]
fn cli_ledger_history_missing_value_exits_two() {
    let output = run_cli(&["--isolated-suite", "--ledger"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--ledger requires a file path"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = run_cli(&["--history"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--history requires a file path"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_history_with_suite_mode_exits_two() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let path = path.to_str().expect("utf-8 path");

    let output = run_cli(&["--history", path, "--isolated-suite"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--history cannot be combined with --isolated-suite"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = run_cli(&["--history", path, "--run-all"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--history cannot be combined with --run-all"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = run_cli(&["--history", path, "--ledger", path]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--history cannot be combined with --ledger"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_out_and_ledger_same_path_exits_two() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("same.jsonl");
    let path_str = path.to_str().expect("utf-8 path");

    let output = run_cli(&[
        "--candidate",
        "good",
        "--out",
        path_str,
        "--ledger",
        path_str,
    ]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--out and --ledger must point to different files"),
        "stderr: {stderr}"
    );
    assert!(
        !path.exists(),
        "a rejected same-path run must not create the target"
    );

    // `dir/./same.jsonl` resolves to the same directory entry.
    let alias = dir.path().join(".").join("same.jsonl");
    let output = run_cli(&[
        "--candidate",
        "good",
        "--out",
        path_str,
        "--ledger",
        alias.to_str().expect("utf-8 path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!path.exists());
}

#[test]
fn cli_out_and_ledger_different_paths_coexist() {
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("report.json");
    let ledger_path = dir.path().join("ledger.jsonl");
    let out_str = out.to_str().expect("utf-8 path");
    let ledger_str = ledger_path.to_str().expect("utf-8 path");

    let first = run_cli(&[
        "--candidate",
        "good",
        "--out",
        out_str,
        "--ledger",
        ledger_str,
    ]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(&out).expect("--out exists")).expect("--out is JSON");
    assert!(report.is_array(), "toy --out is a candidate array");
    let first_ledger = fs::read_to_string(&ledger_path).expect("ledger exists");
    assert_eq!(first_ledger.lines().count(), 1);
    assert!(first_ledger.ends_with('\n'));
    let record: LedgerRecord =
        serde_json::from_str(first_ledger.trim_end()).expect("ledger line parses");
    assert_eq!(record.suite, "toy");

    let second = run_cli(&[
        "--candidate",
        "harmful",
        "--out",
        out_str,
        "--ledger",
        ledger_str,
    ]);
    assert!(
        second.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    let after = fs::read_to_string(&ledger_path).expect("ledger exists after second run");
    assert_eq!(after.lines().count(), 2);
    assert!(
        after.starts_with(&first_ledger),
        "the first ledger record must be preserved byte-for-byte"
    );
}

#[test]
fn ledger_append_refuses_truncated_tail() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let good = serde_json::to_string(&sample_record("toy", 1)).expect("record serializes");
    let partial = "{\"schema_version\":\"res0-ledger-2\",\"run_id\":\"run-deadbeef";
    fs::write(&path, format!("{good}\n{partial}")).expect("seed a truncated tail");
    let before = fs::read(&path).expect("read seeded ledger");

    match ledger::append_records(&path, &[sample_record("real", 2)]) {
        Err(LedgerError::TruncatedTail { path: reported }) => assert_eq!(reported, path),
        other => panic!("expected TruncatedTail, got {other:?}"),
    }
    assert_eq!(
        fs::read(&path).expect("read after refused append"),
        before,
        "a refused append must not touch the file"
    );

    let output = run_cli(&["--candidate", "good", "--ledger", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("does not end with a newline"),
        "stderr: {stderr}"
    );
    assert_eq!(fs::read(&path).expect("read after CLI refusal"), before);
}

#[test]
fn ledger_run_id_and_report_sha256_are_reproducible() {
    let report = serde_json::json!({"schema_version": "res0-demo-summary-1", "value": 7});
    let provenance = Provenance::collect();
    let first = ledger::build_record(
        "toy",
        3,
        "C3",
        "ACCEPT",
        vec![],
        &report,
        1_700_000_000,
        "fixed-nonce",
        &provenance,
    )
    .expect("record builds");
    let second = ledger::build_record(
        "toy",
        3,
        "C3",
        "ACCEPT",
        vec![],
        &report,
        1_700_000_000,
        "fixed-nonce",
        &provenance,
    )
    .expect("record builds");
    assert_eq!(
        first, second,
        "the same report, timestamp and nonce are reproducible"
    );

    let compact = serde_json::to_vec(&report).expect("report serializes");
    assert_eq!(first.report_sha256, hex_sha256(&compact));

    let mut run_input = compact;
    run_input.extend_from_slice(b"1700000000");
    run_input.extend_from_slice(b"fixed-nonce");
    assert_eq!(
        first.run_id,
        format!("run-{}", &hex_sha256(&run_input)[..16])
    );

    let later = ledger::build_record(
        "toy",
        3,
        "C3",
        "ACCEPT",
        vec![],
        &report,
        1_700_000_001,
        "fixed-nonce",
        &provenance,
    )
    .expect("record builds");
    assert_eq!(
        later.report_sha256, first.report_sha256,
        "the timestamp does not feed report_sha256"
    );
    assert_ne!(later.run_id, first.run_id);
}

#[test]
fn ledger_run_id_is_unique_within_same_second() {
    let report = serde_json::json!({"schema_version": "res0-demo-summary-1", "value": 7});
    let provenance = Provenance::collect();
    let first = ledger::build_record(
        "toy",
        3,
        "C3",
        "ACCEPT",
        vec![],
        &report,
        1_700_000_000,
        &ledger::unique_run_nonce(),
        &provenance,
    )
    .expect("record builds");
    let second = ledger::build_record(
        "toy",
        3,
        "C3",
        "ACCEPT",
        vec![],
        &report,
        1_700_000_000,
        &ledger::unique_run_nonce(),
        &provenance,
    )
    .expect("record builds");
    assert_ne!(
        first.run_id, second.run_id,
        "two same-second runs of the same report must not share a run_id"
    );
    assert_ne!(ledger::unique_run_nonce(), ledger::unique_run_nonce());
}

#[test]
fn ledger_unknown_schema_reports_line_number() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("future.jsonl");
    let good = serde_json::to_string(&sample_record("toy", 1)).expect("record serializes");
    let mut future = sample_record("real", 2);
    future.schema_version = "res0-ledger-3".to_string();
    let future = serde_json::to_string(&future).expect("record serializes");
    fs::write(&path, format!("{good}\n{future}\n")).expect("write mixed-schema ledger");

    match ledger::read_records(&path) {
        Err(LedgerError::UnsupportedSchema { line: 2, found }) => {
            assert_eq!(found, "res0-ledger-3");
        }
        other => panic!("expected UnsupportedSchema at line 2, got {other:?}"),
    }

    let output = run_cli(&["--history", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("line 2"), "stderr: {stderr}");
    assert!(
        stderr.contains("unsupported schema_version"),
        "stderr: {stderr}"
    );
}

#[test]
fn ledger_old_schema_is_rejected_by_version_not_missing_field() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("old.jsonl");
    let old = serde_json::json!({
        "schema_version": "res0-ledger-1",
        "run_id": "run-deadbeefdeadbeef",
        "created_at_unix": 1,
        "suite": "toy",
        "case_count": 12,
        "claim_grade": "C3",
        "decision": "ACCEPT",
        "candidates": [],
        "report_sha256": "0".repeat(64),
    });
    fs::write(
        &path,
        format!(
            "{}\n",
            serde_json::to_string(&old).expect("old record serializes")
        ),
    )
    .expect("write old-schema ledger");

    match ledger::read_records(&path) {
        Err(LedgerError::UnsupportedSchema { line: 1, found }) => {
            assert_eq!(found, "res0-ledger-1");
        }
        other => panic!("expected UnsupportedSchema for the old schema, got {other:?}"),
    }
}

#[test]
fn history_keeps_distinct_provenance_that_shares_a_truncated_digest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ledger.jsonl");
    let mut first = sample_record("toy", 100);
    first.provenance.fixture_digest = format!("{}a", "0".repeat(63));
    let mut second = sample_record("real", 200);
    second.provenance.fixture_digest = format!("{}b", "0".repeat(63));
    ledger::append_records(&path, &[first, second]).expect("append records");

    let output = run_cli(&["--history", path.to_str().expect("utf-8 path")]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("provenance[0]:"),
        "first provenance line: {stdout}"
    );
    assert!(
        stdout.contains("provenance[1]:"),
        "distinct full digest must not be merged by the truncated display: {stdout}"
    );
    assert!(
        stdout.contains("prov"),
        "table carries a provenance index column: {stdout}"
    );
}

#[test]
fn cli_history_with_out_exits_two() {
    let dir = tempfile::tempdir().expect("temp dir");
    let ledger_path = dir.path().join("ledger.jsonl");
    let out = dir.path().join("out.json");

    let output = run_cli(&[
        "--history",
        ledger_path.to_str().expect("utf-8 path"),
        "--out",
        out.to_str().expect("utf-8 path"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--history cannot be combined with --out"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn hex_sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn python3_available() -> bool {
    Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}
