//! `--run-all`, `--out` and summary JSON tests.

use std::fs;
use std::process::Command;

use orsi_eval_demo::report_io::{self, ReportIoError};
use orsi_eval_demo::summary::{self, DemoSummary, SuiteCandidate, SuiteSummary};

fn find_suite<'a>(summary: &'a DemoSummary, name: &str) -> &'a SuiteSummary {
    summary
        .suites
        .iter()
        .find(|suite| suite.name == name)
        .unwrap_or_else(|| panic!("summary has no {name} suite"))
}

fn find_candidate<'a>(rows: &'a [SuiteCandidate], id: &str) -> &'a SuiteCandidate {
    rows.iter()
        .find(|row| row.candidate_id == id)
        .unwrap_or_else(|| panic!("row {id} is missing"))
}

#[test]
fn run_all_summary_has_expected_grades() {
    if !python3_available() {
        eprintln!("python3 not available; skipping run-all summary");
        return;
    }
    let summary = summary::run_all(None).expect("run-all aggregates every suite");

    assert_eq!(summary.schema_version, "res0-demo-summary-2");
    assert_eq!(summary.suites.len(), 6, "the tool row is always present");
    assert!(summary.generated_at_unix.is_some());
    let notes = summary.notes.join(" ");
    assert!(notes.contains("not a public benchmark"));
    assert!(notes.contains("model-capability"));
    assert!(
        notes.contains("NOT_RUN is not C0"),
        "notes must state that NOT_RUN is not C0: {notes}"
    );

    let toy = find_suite(&summary, "toy");
    assert_eq!(toy.case_count, 12);
    assert_eq!(toy.claim_grade, "C3");
    assert_eq!(toy.decision, "ACCEPT");
    assert!(
        toy.caveats
            .iter()
            .any(|caveat| caveat.contains("synthetic") && caveat.contains("mechanism_demo"))
    );
    let toy_candidates = toy.candidates.as_deref().expect("toy carries candidates");
    let good = find_candidate(toy_candidates, "good");
    assert_eq!(good.claim_grade, "C3");
    assert_eq!(good.decision, "ACCEPT");

    let real = find_suite(&summary, "real");
    assert_eq!(real.case_count, 22);
    assert_eq!(real.claim_grade, "C1");
    assert_eq!(real.decision, "ACCEPT");
    assert!(real.caveats.iter().any(|caveat| caveat.contains("C1")));

    let shared = find_suite(&summary, "shared");
    assert_eq!(shared.case_count, 14);
    assert_eq!(shared.claim_grade, "C1");
    assert_eq!(shared.decision, "ACCEPT");
    assert!(shared.caveats.iter().any(|caveat| caveat.contains("C1")));

    let isolated = find_suite(&summary, "isolated");
    assert_eq!(isolated.case_count, 14);
    assert_eq!(isolated.claim_grade, "C3");
    assert_eq!(isolated.decision, "ACCEPT");
    assert!(
        isolated
            .caveats
            .iter()
            .any(|caveat| caveat.contains("mechanism") && caveat.contains("not an OS sandbox"))
    );

    let selection = find_suite(&summary, "selection");
    assert_eq!(selection.case_count, 14);
    assert_eq!(selection.claim_grade, "C3");
    assert_eq!(selection.decision, "ACCEPT");
    let candidates = selection
        .candidates
        .as_deref()
        .expect("selection carries candidates");
    assert_eq!(candidates.len(), 4);
    assert_eq!(find_candidate(candidates, "good").claim_grade, "C3");
    assert_eq!(find_candidate(candidates, "gate-only").claim_grade, "C2");
    assert_eq!(find_candidate(candidates, "harmful").claim_grade, "REJECT");
    assert_eq!(find_candidate(candidates, "harmful").decision, "REJECT");
    assert_eq!(find_candidate(candidates, "placebo").claim_grade, "C0");
    assert!(
        selection
            .caveats
            .iter()
            .any(|caveat| caveat.contains("ranking"))
    );
    assert!(
        selection
            .caveats
            .iter()
            .any(|caveat| caveat.contains("not a suite verdict")),
        "the suite-level max must not read as a suite-wide verdict"
    );

    let tool = find_suite(&summary, "tool");
    assert_eq!(tool.status.as_deref(), Some("not_run"));
    assert_eq!(tool.case_count, 0);
    assert_eq!(tool.claim_grade, "NOT_RUN");
    assert_eq!(tool.decision, "NOT_RUN");
    assert_ne!(tool.claim_grade, "C0", "NOT_RUN is not C0");
    assert!(tool.claim_scope.is_none());
    assert!(tool.dataset_revision.is_none());
    assert!(tool.predictions_sha256.is_none());
    assert!(
        tool.caveats
            .iter()
            .any(|caveat| caveat.contains("NOT_RUN is not C0")),
        "not-run caveat explains that NOT_RUN is not C0: {:?}",
        tool.caveats
    );

    // The aggregate is deterministic apart from its clock label.
    let mut first = serde_json::to_value(&summary).expect("summary serializes");
    let second = summary::run_all(None).expect("second run-all aggregates every suite");
    let mut second = serde_json::to_value(&second).expect("summary serializes");
    assert!(
        first
            .as_object_mut()
            .expect("summary is an object")
            .remove("generated_at_unix")
            .is_some()
    );
    assert!(
        second
            .as_object_mut()
            .expect("summary is an object")
            .remove("generated_at_unix")
            .is_some()
    );
    assert_eq!(
        first, second,
        "summary must be stable apart from generated_at_unix"
    );
}

#[test]
fn out_writes_valid_json_and_leaves_no_temp() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("summary.json");
    let value = serde_json::json!({
        "schema_version": "res0-demo-summary-1",
        "suites": [],
    });

    report_io::write_json_atomic(&path, &value).expect("atomic write succeeds");

    let parsed: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).expect("report file exists")).expect("valid JSON");
    assert_eq!(parsed, value);

    let names: Vec<String> = fs::read_dir(dir.path())
        .expect("list temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(names.iter().any(|name| name == "summary.json"));
    assert!(
        names.iter().all(|name| !name.ends_with(".tmp")),
        "temporary files left behind: {names:?}"
    );
}

#[test]
fn out_missing_parent_is_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("missing-parent").join("summary.json");

    match report_io::write_json_atomic(&path, &serde_json::json!({"schema_version": "x"})) {
        Err(ReportIoError::ParentMissing(parent)) => {
            assert_eq!(parent, path.parent().expect("path has a parent"));
        }
        other => panic!("expected ParentMissing, got {other:?}"),
    }
    assert!(
        !dir.path().join("missing-parent").exists(),
        "--out must not create the parent directory"
    );
}

#[test]
fn out_directory_path_is_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("reports");
    fs::create_dir(&target).expect("create directory target");

    match report_io::write_json_atomic(&target, &serde_json::json!({"schema_version": "x"})) {
        Err(ReportIoError::NotAFile(path)) => assert_eq!(path, target),
        other => panic!("expected NotAFile, got {other:?}"),
    }
}

#[test]
fn out_with_selection_writes_array() {
    if !python3_available() {
        eprintln!("python3 not available; skipping selection --out");
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("selection.json");
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .arg("--selection-suite")
        .arg("--out")
        .arg(&path)
        .output()
        .expect("run orsi-eval-demo");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).expect("selection file exists"))
            .expect("selection JSON parses");
    let rows = value.as_array().expect("selection output is an array");
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["candidate_id"], "good");
    assert_eq!(rows[0]["report"]["claim_grade"], "C3");
}

#[test]
fn out_with_isolated_writes_single_report() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated --out");
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("isolated.json");
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .arg("--isolated-suite")
        .arg("--out")
        .arg(&path)
        .output()
        .expect("run orsi-eval-demo");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).expect("isolated file exists"))
            .expect("isolated JSON parses");
    assert!(value.is_object(), "isolated output is one report object");
    assert_eq!(value["schema_version"], "res0-isolated-3");
    assert_eq!(value["claim_grade"], "C3");
    assert_eq!(value["decision"], "ACCEPT");
}

#[test]
fn cli_missing_out_value_exits_two() {
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(["--isolated-suite", "--out"])
        .output()
        .expect("run orsi-eval-demo");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--out requires a file path"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_empty_out_value_exits_two() {
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(["--isolated-suite", "--out", ""])
        .output()
        .expect("run orsi-eval-demo");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--out requires a file path"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn out_parent_file_is_parent_not_directory() {
    let dir = tempfile::tempdir().expect("temp dir");
    let parent = dir.path().join("not-a-directory");
    fs::write(&parent, b"regular file").expect("create regular file");
    let path = parent.join("summary.json");

    match report_io::write_json_atomic(&path, &serde_json::json!({"schema_version": "x"})) {
        Err(ReportIoError::ParentNotDirectory(reported)) => assert_eq!(reported, parent),
        other => panic!("expected ParentNotDirectory, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn out_preserves_existing_file_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("report.json");
    fs::write(&path, b"{}").expect("create existing report");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("set mode 0600");

    report_io::write_json_atomic(&path, &serde_json::json!({"ok": true}))
        .expect("atomic write succeeds");

    let mode = fs::metadata(&path)
        .expect("report exists")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "replacing a file must preserve its mode");
}

#[test]
fn cli_conflicting_out_values_exits_two() {
    let dir = tempfile::tempdir().expect("temp dir");
    let first = dir.path().join("first.json");
    let second = dir.path().join("second.json");
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .arg("--isolated-suite")
        .arg("--out")
        .arg(&first)
        .arg("--out")
        .arg(&second)
        .output()
        .expect("run orsi-eval-demo");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("conflicting --out values"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!first.exists(), "conflicting --out must not write a file");
    assert!(!second.exists(), "conflicting --out must not write a file");
}

#[test]
fn cli_run_all_rejects_candidate_filter() {
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(["--run-all", "--candidate", "harmful"])
        .output()
        .expect("run orsi-eval-demo");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--run-all does not accept --candidate"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_run_all_json_out_matches_stdout() {
    if !python3_available() {
        eprintln!("python3 not available; skipping --run-all --json --out");
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("summary.json");
    let output = Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(["--run-all", "--json", "--out"])
        .arg(&path)
        .output()
        .expect("run orsi-eval-demo");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let file = fs::read(&path).expect("summary file exists");
    assert_eq!(
        output.stdout, file,
        "--json stdout and --out file must be byte-identical"
    );

    let value: serde_json::Value = serde_json::from_slice(&file).expect("summary JSON parses");
    assert_eq!(value["schema_version"], "res0-demo-summary-2");
    let suites = value["suites"].as_array().expect("suites is an array");
    assert_eq!(suites.len(), 6);
    assert!(suites[0]["candidates"].is_array(), "toy carries candidates");
    assert!(
        suites[0].get("rows").is_none(),
        "rows was unified into candidates"
    );
    assert!(
        suites[3].get("candidates").is_none(),
        "single-report suites omit candidates"
    );
    assert!(
        suites[4]["candidates"].is_array(),
        "selection carries candidates"
    );
    assert_eq!(suites[5]["name"], "tool");
    assert_eq!(suites[5]["status"], "not_run");
    assert_eq!(suites[5]["claim_grade"], "NOT_RUN");
    assert_eq!(suites[5]["decision"], "NOT_RUN");
    assert_eq!(suites[5]["case_count"], 0);
    assert!(
        suites[5].get("claim_scope").is_none(),
        "a not-run tool row claims no scope"
    );

    let names: Vec<String> = fs::read_dir(dir.path())
        .expect("list temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names.iter().all(|name| !name.ends_with(".tmp")),
        "temporary files left behind: {names:?}"
    );
}

fn python3_available() -> bool {
    Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}
