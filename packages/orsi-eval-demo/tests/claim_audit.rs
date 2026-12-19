//! `--audit-report` claim self-consistency tests.
//!
//! Every test writes one synthetic local JSON report into a temp directory and
//! runs the binary. The audit is read-only, so the tests also assert that the
//! report is the only file left behind.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::claim_audit::{
    self, STATUS_CLEAN, STATUS_INSUFFICIENT, STATUS_MECHANISM_ONLY, STATUS_VIOLATION,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("orsi-eval-demo binary runs")
}

fn write_report(dir: &TempDir, name: &str, value: &Value) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(value).expect("serialize report"),
    )
    .expect("write report");
    path
}

/// Write raw JSON text directly, so tests can inject duplicate object keys
/// that `serde_json::to_vec_pretty` would never emit.
fn write_raw(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, text).expect("write raw report");
    path
}

fn audit_text(dir: &TempDir, name: &str, value: &Value) -> (Output, claim_audit::AuditReport) {
    let path = write_report(dir, name, value);
    let output = run(&[
        "--audit-report",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    let report: claim_audit::AuditReport =
        serde_json::from_slice(&output.stdout).expect("stdout is a claim audit report");
    (output, report)
}

fn audit_value(value: &Value) -> claim_audit::AuditReport {
    claim_audit::audit_value("<test>", value).expect("supported schema")
}

fn entry<'a>(report: &'a claim_audit::AuditReport, suite: &str) -> &'a claim_audit::AuditEntry {
    report
        .entries
        .iter()
        .find(|entry| entry.suite == suite)
        .unwrap_or_else(|| panic!("entry for `{suite}` exists"))
}

fn iso_report(grade: &str, decision: &str) -> Value {
    json!({
        "schema_version": "res0-isolated-3",
        "source": "synthetic",
        "license": "synthetic",
        "module": "mod",
        "verifier": "reference",
        "independent_verifier": true,
        "same_source": false,
        "shared_change": true,
        "provenance": "fixture-declared",
        "attestation": "local_process_isolation",
        "evidence_level": "mechanism_demo",
        "verifier_execution": "separate_process",
        "candidate_runs_in_verifier_process": false,
        "pins_verified": true,
        "security_events": [],
        "splits": [],
        "gate_gain": 6,
        "anchor_measured": true,
        "anchor_frozen": false,
        "anchor_direction_only": true,
        "anchor_same_code_cases": 0,
        "anchor_regressions": [],
        "anchor_retained": true,
        "transfer_gain": 2,
        "transfer_measured": true,
        "transfer_family_disjoint": true,
        "measurement_failures": [],
        "c3_qualifiers": [
            "synthetic fixture; anchor retention is direction-only",
            "local same-UID process isolation, not an OS sandbox",
            "fixture-declared independence",
            "no external attestation"
        ],
        "claim_grade": grade,
        "decision": decision,
        "scope": "isolated mechanism demo",
        "cases": [
            {"case_id": "a1", "split": "anchor", "anchor_regression": false},
            {"case_id": "a2", "split": "anchor", "anchor_regression": false},
            {"case_id": "a3", "split": "anchor", "anchor_regression": false},
            {"case_id": "a4", "split": "anchor", "anchor_regression": false},
            {"case_id": "a5", "split": "anchor", "anchor_regression": false},
            {"case_id": "a6", "split": "anchor", "anchor_regression": false},
            {"case_id": "g1", "split": "gate", "anchor_regression": false},
            {"case_id": "t1", "split": "transfer", "anchor_regression": false}
        ]
    })
}

fn tool_report(grade: &str, decision: &str, baseline: i64, candidate: i64) -> Value {
    json!({
        "schema_version": "res0-tool-call-3",
        "category": "simple",
        "matching_scope": "single_call",
        "dataset": {"name": "bfcl", "pin_verified": true},
        "sample": {"requested": 3, "selected": 3, "available": 3, "seed": 7, "ids": [], "coverage": 1.0},
        "oracle": {},
        "baseline": {"passed": baseline, "total": 3},
        "candidate": {"passed": candidate, "total": 3},
        "gain": candidate - baseline,
        "claim_grade": grade,
        "decision": decision,
        "caveats": [],
        "verifier": "derived_expected_call_match",
        "results": []
    })
}

fn real_suite_report(grade: &str, decision: &str, gain: i64) -> Value {
    json!({
        "schema_version": "res0-real-suite-2",
        "source": "bigcodebench",
        "license": "apache-2.0",
        "url": "https://example.invalid",
        "splits": [],
        "gate_gain": gain,
        "anchor_measured": false,
        "anchor_same_code_cases": 6,
        "anchor_regressions": [],
        "anchor_retained": false,
        "transfer_gain": 4,
        "transfer_measured": true,
        "verification": {"verifier": "unittest", "independent": false, "same_source": true},
        "attribution": {"single_change": false, "confounders": []},
        "cost": {"task_runs": 44, "measured_task_runs": 44, "model_calls": 0, "tokens": 0, "wall_ms": 1},
        "measurement_failures": [],
        "claim_grade": grade,
        "decision": decision,
        "scope": "harness smoke",
        "cases": [
            {"task_id": "g1", "split": "gate"},
            {"task_id": "a1", "split": "anchor"},
            {"task_id": "a2", "split": "anchor"},
            {"task_id": "a3", "split": "anchor"},
            {"task_id": "a4", "split": "anchor"},
            {"task_id": "a5", "split": "anchor"},
            {"task_id": "a6", "split": "anchor"}
        ]
    })
}

/// A real-suite report with every C2 evidence field present and consistent, so
/// tests can remove or flip one field at a time.
fn c2_report() -> Value {
    let mut value = real_suite_report("C2", "ACCEPT", 12);
    value["anchor_measured"] = json!(true);
    value["anchor_same_code_cases"] = json!(0);
    value["anchor_retained"] = json!(true);
    value["anchor_regressions"] = json!([]);
    value["anchor_frozen"] = json!(true);
    value["verification"] = json!({
        "verifier": "unittest",
        "independent": true,
        "same_source": false
    });
    value["budget_matched"] = json!(true);
    value
}

/// A real-suite C3 report with the C2 evidence plus transfer/independence.
fn c3_report() -> Value {
    let mut value = c2_report();
    value["claim_grade"] = json!("C3");
    value["attribution"] = json!({"single_change": true, "confounders": []});
    value["transfer_measured"] = json!(true);
    value["transfer_gain"] = json!(4);
    value["transfer_family_disjoint"] = json!(true);
    value["shared_change"] = json!(true);
    value["candidate_runs_in_verifier_process"] = json!(false);
    value["verifier_execution"] = json!("separate_process");
    value["pins_verified"] = json!(true);
    value["security_events"] = json!([]);
    value
}

fn summary(suites: Vec<Value>) -> Value {
    json!({
        "schema_version": "res0-demo-summary-2",
        "generated_at_unix": 1,
        "provenance": {"orsi_version": "0.1.0"},
        "notes": [],
        "suites": suites
    })
}

fn summary_row(
    name: &str,
    grade: &str,
    decision: &str,
    scope: &str,
    evidence: Option<&str>,
) -> Value {
    let mut row = json!({
        "name": name,
        "status": "run",
        "case_count": 6,
        "claim_grade": grade,
        "decision": decision,
        "claim_scope": scope,
        "caveats": []
    });
    if let Some(evidence) = evidence {
        row["evidence_level"] = json!(evidence);
    }
    row
}

fn candidates(rows: &[(&str, &str, &str)]) -> Value {
    Value::Array(
        rows.iter()
            .map(|(id, grade, decision)| {
                json!({"candidate_id": id, "claim_grade": grade, "decision": decision})
            })
            .collect(),
    )
}

/// One toy `res0-demo-1` candidate report. The toy fixture is 3 dev + 3 gate
/// + 4 anchor + 2 transfer, so the default anchor set is direction-only.
fn toy_candidate(
    id: &str,
    grade: &str,
    decision: &str,
    gate_gain: i64,
    anchor_regressions: &[&str],
    anchor_retained: bool,
    transfer_gain: i64,
) -> Value {
    let regressions: Vec<Value> = anchor_regressions.iter().map(|id| json!(id)).collect();
    json!({
        "schema_version": "res0-demo-1",
        "candidate_id": id,
        "candidate_description": format!("synthetic {id} candidate"),
        "splits": [
            {"split": "dev", "baseline_passed": 3, "candidate_passed": 3, "total": 3},
            {"split": "gate", "baseline_passed": 0, "candidate_passed": 3, "total": 3},
            {"split": "anchor", "baseline_passed": 4, "candidate_passed": 4, "total": 4},
            {"split": "transfer", "baseline_passed": 0, "candidate_passed": 2, "total": 2}
        ],
        "gate_gain": gate_gain,
        "anchor_regressions": regressions,
        "anchor_retained": anchor_retained,
        "transfer_gain": transfer_gain,
        "cost": {"task_runs": 24, "baseline_rules": 2, "candidate_rules": 3, "rules_added": 1},
        "claim_grade": grade,
        "decision": decision,
        "results": []
    })
}

/// The four toy fixture candidates: good C3, gate-only C2, harmful REJECT and
/// placebo C0, with the same 4-case direction-only anchor split.
fn toy_fixture_reports() -> Value {
    json!([
        toy_candidate("good", "C3", "ACCEPT", 1, &[], true, 2),
        toy_candidate("gate-only", "C2", "ACCEPT", 1, &[], true, 0),
        toy_candidate("harmful", "REJECT", "REJECT", 1, &["anchor_add"], false, 2),
        toy_candidate("placebo", "C0", "REJECT", 0, &[], true, 0)
    ])
}

#[test]
fn summary_reports_mechanism_rows_as_mechanism_only_and_missing_gain_as_insufficient() {
    let mut toy = summary_row(
        "toy",
        "C3",
        "ACCEPT",
        "toy_rule_engine_demo",
        Some("synthetic_mechanism_demo"),
    );
    toy["candidates"] = candidates(&[
        ("good", "C3", "ACCEPT"),
        ("gate-only", "C2", "ACCEPT"),
        ("harmful", "REJECT", "REJECT"),
        ("placebo", "C0", "REJECT"),
    ]);
    let report = audit_value(&summary(vec![
        toy,
        summary_row(
            "real",
            "C1",
            "ACCEPT",
            "split_verifier_harness_smoke",
            Some("real_public_harness_smoke"),
        ),
        summary_row(
            "shared",
            "C1",
            "ACCEPT",
            "shared_change_claim_demo",
            Some("synthetic_mechanism_demo"),
        ),
        summary_row(
            "isolated",
            "C3",
            "ACCEPT",
            "isolated_process_claim_demo",
            Some("synthetic_mechanism_demo"),
        ),
        summary_row(
            "selection",
            "C3",
            "ACCEPT",
            "candidate_grade_discrimination_demo",
            Some("synthetic_mechanism_demo"),
        ),
        json!({
            "name": "tool",
            "status": "not_run",
            "case_count": 0,
            "claim_grade": "NOT_RUN",
            "decision": "NOT_RUN",
            "caveats": []
        }),
    ]));

    assert_eq!(report.counts.total, 6);
    assert_eq!(entry(&report, "toy").status, STATUS_MECHANISM_ONLY);
    assert_eq!(entry(&report, "real").status, STATUS_INSUFFICIENT);
    assert_eq!(entry(&report, "shared").status, STATUS_INSUFFICIENT);
    assert_eq!(entry(&report, "isolated").status, STATUS_MECHANISM_ONLY);
    assert_eq!(entry(&report, "selection").status, STATUS_MECHANISM_ONLY);
    assert_eq!(entry(&report, "tool").status, STATUS_CLEAN);
    assert_eq!(report.counts.clean, 1);
    assert_eq!(report.counts.mechanism_only, 3);
    assert_eq!(report.counts.insufficient, 2);
    assert_eq!(report.counts.violation, 0);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("no gate gain field")),
        "insufficient reason names the missing gain: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn summary_json_shape_and_exit_zero() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "summary.json",
        &summary(vec![summary_row(
            "real",
            "C1",
            "ACCEPT",
            "split_verifier_harness_smoke",
            Some("real_public_harness_smoke"),
        )]),
    );
    let output = run(&["--audit-report", path.to_str().unwrap(), "--json"]);
    assert!(output.status.success(), "no violation exits 0");
    let value: Value = serde_json::from_slice(&output.stdout).expect("json output");
    assert_eq!(value["schema_version"], "res0-claim-audit-1");
    assert_eq!(value["report_schema"], "res0-demo-summary-2");
    assert_eq!(value["source"], path.to_str().unwrap());
    assert_eq!(value["entries"][0]["suite"], "real");
    assert_eq!(value["entries"][0]["status"], STATUS_INSUFFICIENT);
    assert_eq!(value["counts"]["total"], 1);
    assert!(
        value["caveats"]
            .as_array()
            .expect("caveats array")
            .iter()
            .any(|caveat| caveat
                .as_str()
                .unwrap()
                .contains("not a substitute for external audit")),
        "caveats state the audit boundary"
    );
}

#[test]
fn summary_row_stronger_than_its_candidates_is_a_violation() {
    let mut row = summary_row(
        "toy",
        "C2",
        "ACCEPT",
        "toy_rule_engine_demo",
        Some("synthetic_mechanism_demo"),
    );
    row["candidates"] = candidates(&[("good", "C1", "ACCEPT")]);
    let report = audit_value(&summary(vec![row]));
    assert_eq!(entry(&report, "toy").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "toy")
            .reasons
            .iter()
            .any(|reason| reason.contains("not the strongest candidate grade")),
        "reason names the mismatch: {:?}",
        entry(&report, "toy").reasons
    );
}

#[test]
fn isolated_mechanism_c3_is_mechanism_only_not_a_violation() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "isolated.json", &iso_report("C3", "ACCEPT"));
    assert!(output.status.success(), "mechanism_only exits 0");
    assert_eq!(entry(&report, "isolated").status, STATUS_MECHANISM_ONLY);
    assert!(entry(&report, "isolated").reasons[0].contains("not a real C3"));
}

#[test]
fn c4_is_always_a_violation() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "isolated.json", &iso_report("C4", "ACCEPT"));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
    assert!(entry(&report, "isolated").reasons[0].contains("C4 is reserved"));
}

#[test]
fn tool_c3_is_a_violation_because_tool_scope_is_capped_at_c1() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "tool.json", &tool_report("C3", "ACCEPT", 0, 3));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("capped at C1")),
        "reason names the tool scope cap: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn tool_c1_with_positive_gain_is_clean() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "tool.json", &tool_report("C1", "ACCEPT", 0, 3));
    assert!(output.status.success());
    assert_eq!(entry(&report, "tool").status, STATUS_CLEAN);
}

#[test]
fn c1_with_zero_gain_is_a_violation() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "tool.json", &tool_report("C1", "ACCEPT", 2, 2));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("requires gate_gain > 0")),
        "reason names the non-positive gain: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn c2_with_explicitly_unmeasured_anchor_is_a_violation() {
    let mut value = real_suite_report("C2", "ACCEPT", 12);
    value["anchor_measured"] = json!(false);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor_measured=true")),
        "reason names the unmeasured anchor: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_summary_row_without_anchor_fields_is_insufficient() {
    let report = audit_value(&summary(vec![summary_row(
        "real",
        "C2",
        "ACCEPT",
        "split_verifier_harness_smoke",
        Some("real_public_harness_smoke"),
    )]));
    assert_eq!(entry(&report, "real").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor_measured")),
        "reason names the missing anchor field: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_with_anchor_regression_is_a_violation() {
    let mut value = real_suite_report("C2", "ACCEPT", 12);
    value["anchor_measured"] = json!(true);
    value["anchor_retained"] = json!(false);
    value["anchor_regressions"] = json!(["anchor_auth"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("regressions: anchor_auth")),
        "reason names the regression: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn not_run_is_not_c0_and_is_clean_when_consistent() {
    let report = audit_value(&summary(vec![json!({
        "name": "tool",
        "status": "not_run",
        "case_count": 0,
        "claim_grade": "NOT_RUN",
        "decision": "NOT_RUN",
        "caveats": []
    })]));
    assert_eq!(entry(&report, "tool").status, STATUS_CLEAN);
    assert!(
        entry(&report, "tool").reasons[0].contains("not C0"),
        "reason states NOT_RUN is not C0"
    );
}

#[test]
fn not_run_with_a_scored_decision_is_a_violation() {
    let report = audit_value(&summary(vec![json!({
        "name": "tool",
        "status": "not_run",
        "case_count": 0,
        "claim_grade": "C0",
        "decision": "REJECT",
        "caveats": []
    })]));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("NOT_RUN must not be written as a scored grade"))
    );
}

#[test]
fn unscored_is_not_c0_and_is_clean_when_consistent() {
    let report = audit_value(&iso_report("UNSCORED", "UNSCORED"));
    assert_eq!(entry(&report, "isolated").status, STATUS_CLEAN);
    assert!(entry(&report, "isolated").reasons[0].contains("not C0"));
}

#[test]
fn unscored_with_accept_decision_is_a_violation() {
    let report = audit_value(&iso_report("UNSCORED", "ACCEPT"));
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
}

#[test]
fn unknown_schema_exits_one() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "unknown.json",
        &json!({"schema_version": "res0-unknown-9"}),
    );
    let output = run(&["--audit-report", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unsupported report schema_version"),
        "{stderr}"
    );
}

#[test]
fn missing_file_exits_one() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("missing.json");
    let output = run(&["--audit-report", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("missing.json"),
        "stderr names the missing file"
    );
}

#[test]
fn invalid_json_exits_one() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("broken.json");
    fs::write(&path, b"{not json").expect("write broken report");
    let output = run(&["--audit-report", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid JSON report"));
}

#[test]
fn audit_report_conflicts_with_ledger_exit_two() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(&dir, "summary.json", &summary(vec![]));
    let ledger = dir.path().join("ledger.jsonl");
    let output = run(&[
        "--audit-report",
        path.to_str().unwrap(),
        "--ledger",
        ledger.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--ledger"));
}

#[test]
fn audit_report_conflicts_with_run_all_exit_two() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(&dir, "summary.json", &summary(vec![]));
    let output = run(&["--audit-report", path.to_str().unwrap(), "--run-all"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--run-all"));
}

#[test]
fn audit_report_missing_value_exits_two() {
    let output = run(&["--audit-report"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a file path"));
}

#[test]
fn audit_report_writes_no_files() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "summary.json",
        &summary(vec![summary_row(
            "real",
            "C1",
            "ACCEPT",
            "split_verifier_harness_smoke",
            Some("real_public_harness_smoke"),
        )]),
    );
    let before: Vec<_> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    let output = run(&["--audit-report", path.to_str().unwrap()]);
    assert!(output.status.success());
    let after: Vec<_> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    assert_eq!(before, after, "audit writes no files");
    assert_eq!(after.len(), 1);
}

#[test]
fn real_suite_c1_with_positive_gain_is_clean() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "real.json", &real_suite_report("C1", "ACCEPT", 12));
    assert!(output.status.success());
    assert_eq!(entry(&report, "real").status, STATUS_CLEAN);
}

#[test]
fn c0_with_only_measurement_failures_is_a_violation() {
    let mut value = real_suite_report("C0", "REJECT", 0);
    value["cases"] = json!([
        {"task_id": "g1", "split": "gate", "baseline_outcome": "measurement_failure"},
        {"task_id": "a1", "split": "anchor", "baseline_outcome": "measurement_failure"}
    ]);
    value["measurement_failures"] = json!(["g1", "a1"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("no measured gate cases")),
        "reason names the missing measured gate cases: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn not_run_row_with_external_attestation_is_a_violation() {
    let mut row = summary_row(
        "tool",
        "NOT_RUN",
        "NOT_RUN",
        "tool_call_correctness_only",
        None,
    );
    row["attestation"] = json!("external_signature_signed_by_third_party");
    let report = audit_value(&summary(vec![row]));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("attestation")),
        "reason names the attestation claim: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn mechanism_c2_with_candidate_in_verifier_process_is_a_violation() {
    let mut value = iso_report("C2", "ACCEPT");
    value["candidate_runs_in_verifier_process"] = json!(true);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("candidate_runs_in_verifier_process=true")),
        "reason names the process violation: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn real_smoke_derives_gain_from_the_paired_outcomes() {
    let report = audit_value(&json!({
        "schema_version": "res0-real-1",
        "task_id": "BigCodeBench/0",
        "source": "bigcodebench",
        "license": "apache-2.0",
        "url": "https://example.invalid",
        "baseline": {"outcome": "failed", "passed": false, "exit_code": 1, "stdout": "", "stderr": ""},
        "candidate": {"outcome": "passed", "passed": true, "exit_code": 0, "stdout": "", "stderr": ""},
        "claim_grade": "C1",
        "decision": "ACCEPT",
        "scope": "single case; anchor/transfer NOT_RUN"
    }));
    assert_eq!(entry(&report, "real").status, STATUS_CLEAN);
}

#[test]
fn real_smoke_measurement_failure_cannot_be_scored_as_c1() {
    let report = audit_value(&json!({
        "schema_version": "res0-real-1",
        "task_id": "BigCodeBench/0",
        "source": "bigcodebench",
        "license": "apache-2.0",
        "url": "https://example.invalid",
        "baseline": {"outcome": "measurement_failure", "passed": false, "exit_code": null, "stdout": "", "stderr": ""},
        "candidate": {"outcome": "passed", "passed": true, "exit_code": 0, "stdout": "", "stderr": ""},
        "claim_grade": "C1",
        "decision": "ACCEPT",
        "scope": "single case"
    }));
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("measurement failure"))
    );
}

#[test]
fn c2_at_tool_scope_is_a_violation() {
    let report = audit_value(&tool_report("C2", "ACCEPT", 0, 3));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("capped at C1")),
        "reason names the tool cap: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn c2_with_all_evidence_is_clean() {
    let report = audit_value(&c2_report());
    assert_eq!(entry(&report, "real").status, STATUS_CLEAN);
}

#[test]
fn c2_real_with_non_independent_verifier_is_a_violation() {
    let mut value = c2_report();
    value["verification"] =
        json!({"verifier": "unittest", "independent": false, "same_source": true});
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("independent_verifier=false")),
        "reason names the non-independent verifier: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_without_frozen_anchor_evidence_is_insufficient() {
    let mut value = c2_report();
    value
        .as_object_mut()
        .expect("object")
        .remove("anchor_frozen");
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor_frozen")),
        "reason names the missing field: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_with_unfrozen_anchor_is_a_violation() {
    let mut value = c2_report();
    value["anchor_frozen"] = json!(false);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("frozen anchor")),
        "reason names the unfrozen anchor: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_with_same_code_anchor_is_a_violation() {
    let mut value = c2_report();
    value["anchor_same_code_cases"] = json!(6);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("same-code baseline")),
        "reason names the same-code anchor: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_with_gate_anchor_task_overlap_is_a_violation() {
    let mut value = c2_report();
    value["cases"] = json!([
        {"task_id": "shared", "split": "gate"},
        {"task_id": "shared", "split": "anchor"},
        {"task_id": "a2", "split": "anchor"},
        {"task_id": "a3", "split": "anchor"},
        {"task_id": "a4", "split": "anchor"},
        {"task_id": "a5", "split": "anchor"}
    ]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("task ids appear in both")),
        "reason names the overlap: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c2_counts_only_measured_anchor_cases() {
    let mut value = c2_report();
    value["measurement_failures"] = json!(["a1", "a2", "a3"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("at least 5 measured anchor cases")),
        "reason names the measured count: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn c1_with_measured_anchor_regression_is_a_violation() {
    let mut value = real_suite_report("C1", "ACCEPT", 12);
    value["anchor_measured"] = json!(true);
    value["anchor_retained"] = json!(false);
    value["anchor_regressions"] = json!(["a1"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor regression rejects the change")),
        "reason names the regression: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn real_smoke_measurement_failure_cannot_be_scored_as_c0() {
    let report = audit_value(&json!({
        "schema_version": "res0-real-1",
        "task_id": "BigCodeBench/0",
        "source": "bigcodebench",
        "license": "apache-2.0",
        "url": "https://example.invalid",
        "baseline": {"outcome": "measurement_failure", "passed": false, "exit_code": null, "stdout": "", "stderr": ""},
        "candidate": {"outcome": "failed", "passed": false, "exit_code": 1, "stdout": "", "stderr": ""},
        "claim_grade": "C0",
        "decision": "REJECT",
        "scope": "single case"
    }));
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("measurement failure"))
    );
}

#[test]
fn mechanism_c3_with_anchor_regression_is_a_violation() {
    let mut value = iso_report("C3", "ACCEPT");
    value["anchor_retained"] = json!(false);
    value["anchor_regressions"] = json!(["anchor_add_large_integer"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor regression rejects the change")),
        "reason names the regression: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn mechanism_c3_with_candidate_in_verifier_process_is_a_violation() {
    let mut value = iso_report("C3", "ACCEPT");
    value["candidate_runs_in_verifier_process"] = json!(true);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("candidate_runs_in_verifier_process=true")),
        "reason names the process violation: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn mechanism_c3_without_qualifiers_is_insufficient() {
    let mut value = iso_report("C3", "ACCEPT");
    value
        .as_object_mut()
        .expect("object")
        .remove("c3_qualifiers");
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("c3_qualifiers")),
        "reason names the missing qualifiers: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn mechanism_c3_with_empty_qualifiers_is_a_violation() {
    let mut value = iso_report("C3", "ACCEPT");
    value["c3_qualifiers"] = json!([]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
}

#[test]
fn summary_row_with_relabeled_scope_is_a_violation() {
    let report = audit_value(&summary(vec![summary_row(
        "tool",
        "C3",
        "ACCEPT",
        "toy_rule_engine_demo",
        Some("synthetic_mechanism_demo"),
    )]));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("contradicts the canonical")),
        "reason names the relabeling: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn summary_row_with_unknown_suite_name_is_a_violation() {
    let report = audit_value(&summary(vec![summary_row(
        "mystery",
        "C1",
        "ACCEPT",
        "toy_rule_engine_demo",
        Some("synthetic_mechanism_demo"),
    )]));
    assert_eq!(entry(&report, "mystery").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "mystery")
            .reasons
            .iter()
            .any(|reason| reason.contains("unknown suite"))
    );
}

#[test]
fn empty_suites_summary_is_a_violation() {
    let report = audit_value(&summary(vec![]));
    assert_eq!(report.counts.total, 1);
    assert_eq!(report.counts.violation, 1);
    assert!(report.entries[0].reasons[0].contains("empty `suites` array"));
}

#[test]
fn tool_reject_with_positive_gain_is_a_violation() {
    let report = audit_value(&tool_report("REJECT", "REJECT", 0, 1));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("only C1/C0")),
        "reason names the tool claim contract: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn reject_with_positive_gain_and_no_reject_evidence_is_a_violation() {
    let report = audit_value(&real_suite_report("REJECT", "REJECT", 12));
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("cannot be labeled REJECT"))
    );
}

#[test]
fn reject_with_anchor_regression_evidence_is_clean() {
    let mut value = real_suite_report("REJECT", "REJECT", 12);
    value["anchor_measured"] = json!(true);
    value["anchor_retained"] = json!(false);
    value["anchor_regressions"] = json!(["a1"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "real").status, STATUS_CLEAN);
}

#[test]
fn attestation_claiming_external_signature_is_a_violation() {
    let mut value = iso_report("C1", "ACCEPT");
    value["attestation"] = json!("external_signature_signed_by_third_party");
    value["caveats"] = json!(["signed by external auditor"]);
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("attestation")),
        "reason names the attestation claim: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn mechanism_c3_with_local_attestation_is_still_mechanism_only() {
    let report = audit_value(&iso_report("C3", "ACCEPT"));
    assert_eq!(entry(&report, "isolated").status, STATUS_MECHANISM_ONLY);
}

#[test]
fn mechanism_c3_with_missing_transfer_family_disjoint_is_insufficient() {
    let mut value = iso_report("C3", "ACCEPT");
    value
        .as_object_mut()
        .expect("object")
        .remove("transfer_family_disjoint");
    let report = audit_value(&value);
    assert_eq!(entry(&report, "isolated").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "isolated")
            .reasons
            .iter()
            .any(|reason| reason.contains("transfer_family_disjoint")),
        "reason names the missing field: {:?}",
        entry(&report, "isolated").reasons
    );
}

#[test]
fn c3_real_harness_smoke_is_a_violation() {
    let report = audit_value(&c3_report());
    assert_eq!(entry(&report, "real").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "real")
            .reasons
            .iter()
            .any(|reason| reason.contains("capped at C1")),
        "reason names the harness smoke cap: {:?}",
        entry(&report, "real").reasons
    );
}

#[test]
fn summary_candidate_not_run_is_clean_when_consistent() {
    let mut row = summary_row("toy", "NOT_RUN", "NOT_RUN", "toy_rule_engine_demo", None);
    row["status"] = json!("not_run");
    row["candidates"] = candidates(&[("c1", "NOT_RUN", "NOT_RUN")]);
    let report = audit_value(&summary(vec![row]));
    assert_eq!(entry(&report, "toy").status, STATUS_CLEAN);
}

#[test]
fn claim_audit_error_type_reports_unsupported_schema() {
    let error = claim_audit::audit_value("<test>", &json!({"schema_version": "nope"}))
        .expect_err("unknown schema is rejected");
    assert!(error.to_string().contains("nope"));
}

#[test]
fn toy_array_marks_c3_and_c2_as_mechanism_only_and_reject_c0_as_clean() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "toy.json", &toy_fixture_reports());
    assert!(output.status.success(), "mechanism_only/clean exits 0");
    assert_eq!(report.report_schema, "res0-demo-1");
    assert_eq!(report.counts.total, 4);
    assert_eq!(report.counts.mechanism_only, 2);
    assert_eq!(report.counts.clean, 2);
    assert_eq!(report.counts.insufficient, 0);
    assert_eq!(report.counts.violation, 0);

    let good = entry(&report, "toy:good");
    assert_eq!(good.status, STATUS_MECHANISM_ONLY);
    assert_eq!(good.claim_grade, "C3");
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("evidence_level=synthetic_mechanism_demo"))
    );
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("synthetic toy"))
    );
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("anchor 4 < 5 (direction-only)"))
    );
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("not production retention/transfer evidence"))
    );
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("not a real C3"))
    );

    let gate_only = entry(&report, "toy:gate-only");
    assert_eq!(gate_only.status, STATUS_MECHANISM_ONLY);
    assert!(
        gate_only
            .reasons
            .iter()
            .any(|reason| reason.contains("not a real C2"))
    );

    assert_eq!(entry(&report, "toy:harmful").status, STATUS_CLEAN);
    assert_eq!(entry(&report, "toy:placebo").status, STATUS_CLEAN);
}

#[test]
fn toy_four_case_anchor_is_direction_only_and_not_a_violation() {
    let report = audit_value(&json!([toy_candidate(
        "good",
        "C3",
        "ACCEPT",
        1,
        &[],
        true,
        2
    )]));
    let good = entry(&report, "toy:good");
    assert_eq!(good.status, STATUS_MECHANISM_ONLY);
    assert_eq!(report.counts.violation, 0);
    assert!(
        good.reasons
            .iter()
            .any(|reason| reason.contains("4 < 5") && reason.contains("direction-only")),
        "reason states the under-five anchor is direction-only: {:?}",
        good.reasons
    );
}

#[test]
fn toy_c3_with_non_positive_transfer_gain_is_a_violation() {
    for transfer_gain in [0, -1] {
        let report = audit_value(&json!([toy_candidate(
            "good",
            "C3",
            "ACCEPT",
            1,
            &[],
            true,
            transfer_gain
        )]));
        assert_eq!(entry(&report, "toy:good").status, STATUS_VIOLATION);
        assert!(
            entry(&report, "toy:good")
                .reasons
                .iter()
                .any(|reason| reason.contains("transfer_gain > 0")),
            "reason names the non-positive transfer gain: {:?}",
            entry(&report, "toy:good").reasons
        );
    }
}

#[test]
fn toy_c3_with_anchor_regression_is_a_violation() {
    let report = audit_value(&json!([toy_candidate(
        "good",
        "C3",
        "ACCEPT",
        1,
        &["anchor_add"],
        false,
        2
    )]));
    assert_eq!(entry(&report, "toy:good").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "toy:good")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor regression")),
        "reason names the anchor regression: {:?}",
        entry(&report, "toy:good").reasons
    );
}

#[test]
fn toy_empty_array_is_a_violation() {
    let dir = TempDir::new().expect("temp dir");
    let (output, report) = audit_text(&dir, "toy.json", &json!([]));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(report.report_schema, "res0-demo-1");
    assert_eq!(report.counts.total, 1);
    assert_eq!(report.counts.violation, 1);
    assert!(
        report.entries[0].reasons[0].contains("empty array"),
        "reason names the empty array: {:?}",
        report.entries[0].reasons
    );
}

#[test]
fn toy_unknown_candidate_fields_are_insufficient_not_guessed() {
    let mut no_gain = toy_candidate("good", "C3", "ACCEPT", 1, &[], true, 2);
    no_gain.as_object_mut().expect("object").remove("gate_gain");
    let report = audit_value(&json!([no_gain]));
    assert_eq!(entry(&report, "toy:good").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "toy:good")
            .reasons
            .iter()
            .any(|reason| reason.contains("does not carry gate_gain")),
        "reason names the missing gain: {:?}",
        entry(&report, "toy:good").reasons
    );

    let mut no_grade = toy_candidate("mystery", "C1", "ACCEPT", 1, &[], true, 0);
    no_grade
        .as_object_mut()
        .expect("object")
        .remove("claim_grade");
    let report = audit_value(&json!([no_grade]));
    assert_eq!(entry(&report, "toy:mystery").status, STATUS_INSUFFICIENT);
    assert!(
        entry(&report, "toy:mystery")
            .reasons
            .iter()
            .any(|reason| reason.contains("no claim_grade")),
        "reason names the missing grade: {:?}",
        entry(&report, "toy:mystery").reasons
    );
}

#[test]
fn toy_array_with_non_toy_schema_is_unsupported() {
    let error = claim_audit::audit_value("<test>", &json!([iso_report("C3", "ACCEPT")]))
        .expect_err("a non-toy array is not a res0-demo-1 report");
    assert!(matches!(
        error,
        claim_audit::AuditError::UnsupportedSchema { .. }
    ));
    let text = error.to_string();
    assert!(
        text.contains("top-level array of `res0-isolated-3` elements"),
        "the error names the array shape instead of quoting a fake schema_version: {text}"
    );
}

#[test]
fn toy_c1_requires_positive_gain_and_c0_requires_reject() {
    let report = audit_value(&json!([
        toy_candidate("c1", "C1", "ACCEPT", 1, &[], true, 0),
        toy_candidate("bad-c0", "C0", "REJECT", 1, &[], true, 0),
        toy_candidate("bad-c1", "C1", "ACCEPT", 0, &[], true, 0)
    ]));
    assert_eq!(entry(&report, "toy:c1").status, STATUS_CLEAN);
    assert_eq!(entry(&report, "toy:bad-c0").status, STATUS_VIOLATION);
    assert_eq!(entry(&report, "toy:bad-c1").status, STATUS_VIOLATION);
}

#[test]
fn toy_c1_with_anchor_retained_false_is_a_violation() {
    let report = audit_value(&json!([toy_candidate(
        "c1",
        "C1",
        "ACCEPT",
        1,
        &[],
        false,
        0
    )]));
    assert_eq!(entry(&report, "toy:c1").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "toy:c1")
            .reasons
            .iter()
            .any(|reason| reason.contains("anchor_retained=false")),
        "reason names the explicit anchor regression: {:?}",
        entry(&report, "toy:c1").reasons
    );
}

#[test]
fn summary_accepts_mechanism_demo_alias_for_mechanism_suites() {
    let report = audit_value(&summary(vec![
        summary_row(
            "toy",
            "C3",
            "ACCEPT",
            "toy_rule_engine_demo",
            Some("mechanism_demo"),
        ),
        summary_row(
            "shared",
            "C1",
            "ACCEPT",
            "shared_change_claim_demo",
            Some("mechanism_demo"),
        ),
        summary_row(
            "isolated",
            "C3",
            "ACCEPT",
            "isolated_process_claim_demo",
            Some("mechanism_demo"),
        ),
        summary_row(
            "selection",
            "C3",
            "ACCEPT",
            "candidate_grade_discrimination_demo",
            Some("mechanism_demo"),
        ),
    ]));
    assert_eq!(
        report.counts.violation, 0,
        "mechanism_demo is an alias for synthetic_mechanism_demo: {:?}",
        report.entries
    );
    assert_eq!(entry(&report, "toy").status, STATUS_MECHANISM_ONLY);
    assert_eq!(entry(&report, "shared").status, STATUS_INSUFFICIENT);
    assert_eq!(entry(&report, "isolated").status, STATUS_MECHANISM_ONLY);
    assert_eq!(entry(&report, "selection").status, STATUS_MECHANISM_ONLY);
}

#[test]
fn summary_mechanism_alias_does_not_relabel_tool_rows() {
    let report = audit_value(&summary(vec![summary_row(
        "tool",
        "C1",
        "ACCEPT",
        "tool_call_correctness_only",
        Some("mechanism_demo"),
    )]));
    assert_eq!(entry(&report, "tool").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "tool")
            .reasons
            .iter()
            .any(|reason| reason.contains("contradicts the canonical")),
        "a tool row cannot claim mechanism evidence: {:?}",
        entry(&report, "tool").reasons
    );
}

#[test]
fn toy_single_object_is_rejected_with_top_level_array_hint() {
    let error = claim_audit::audit_value(
        "<test>",
        &toy_candidate("good", "C3", "ACCEPT", 1, &[], true, 2),
    )
    .expect_err("a single res0-demo-1 object is not an auditable report");
    assert!(matches!(
        error,
        claim_audit::AuditError::UnsupportedSchema { .. }
    ));
    let text = error.to_string();
    assert!(
        text.contains("top-level array only"),
        "the error says res0-demo-1 is array-only: {text}"
    );
    assert!(
        text.contains("res0-demo-1"),
        "the error still names the schema: {text}"
    );
}

#[test]
fn toy_mechanism_reason_marks_an_inferred_evidence_level() {
    let report = audit_value(&json!([toy_candidate(
        "good",
        "C3",
        "ACCEPT",
        1,
        &[],
        true,
        2
    )]));
    assert!(
        entry(&report, "toy:good")
            .reasons
            .iter()
            .any(|reason| reason.contains("synthetic_mechanism_demo (inferred from res0-demo-1)")),
        "the reason distinguishes an inferred field from a recorded one: {:?}",
        entry(&report, "toy:good").reasons
    );
}

#[test]
fn toy_report_can_record_its_scope_and_evidence_level() {
    let mut candidate = toy_candidate("good", "C3", "ACCEPT", 1, &[], true, 2);
    candidate["claim_scope"] = json!("toy_rule_engine_demo");
    candidate["evidence_level"] = json!("synthetic_mechanism_demo");
    candidate["anchor_direction_only"] = json!(true);
    let report = audit_value(&json!([candidate]));
    assert_eq!(entry(&report, "toy:good").status, STATUS_MECHANISM_ONLY);
    assert!(
        entry(&report, "toy:good")
            .reasons
            .iter()
            .any(|reason| reason.contains("synthetic_mechanism_demo (recorded in the report)")),
        "the reason uses the recorded evidence level: {:?}",
        entry(&report, "toy:good").reasons
    );
}

#[test]
fn toy_report_claiming_real_harness_evidence_is_a_violation() {
    let mut candidate = toy_candidate("good", "C3", "ACCEPT", 1, &[], true, 2);
    candidate["evidence_level"] = json!("real_public_harness_smoke");
    let report = audit_value(&json!([candidate]));
    assert_eq!(entry(&report, "toy:good").status, STATUS_VIOLATION);
    assert!(
        entry(&report, "toy:good")
            .reasons
            .iter()
            .any(|reason| reason.contains("cannot claim real-harness")),
        "reason names the relabeling: {:?}",
        entry(&report, "toy:good").reasons
    );
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan (audit_path/CLI).
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    let summary_clean = summary(vec![summary_row(
        "toy",
        "C3",
        "ACCEPT",
        "toy_rule_engine_demo",
        Some("synthetic_mechanism_demo"),
    )]);
    let summary_pretty = serde_json::to_string_pretty(&summary_clean).expect("serialize summary");
    let real_pretty = serde_json::to_string_pretty(&c2_report()).expect("serialize real suite");

    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };
    let bs = char::from(0x5c);
    let escaped_grade = format!("\"claim_grade\": \"C1\", \"{bs}u0063laim_grade\": \"C3\"");

    let cases = [
        (
            "summary-toy-grade.json",
            inject(
                &summary_pretty,
                "\"claim_grade\": \"C3\"",
                "\"claim_grade\": \"C1\", \"claim_grade\": \"C3\"",
            ),
            "/suites/0/claim_grade",
        ),
        (
            "real-suite-grade.json",
            inject(
                &real_pretty,
                "\"claim_grade\": \"C2\"",
                "\"claim_grade\": \"C1\", \"claim_grade\": \"C2\"",
            ),
            "/claim_grade",
        ),
        (
            "escaped-grade.json",
            inject(&summary_pretty, "\"claim_grade\": \"C3\"", &escaped_grade),
            "/suites/0/claim_grade",
        ),
        (
            "unknown-slash.json",
            inject(
                &summary_pretty,
                "\"schema_version\": \"res0-demo-summary-2\"",
                "\"schema_version\": \"res0-demo-summary-2\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &summary_pretty,
                "\"schema_version\": \"res0-demo-summary-2\"",
                "\"schema_version\": \"res0-demo-summary-2\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--audit-report", path.to_str().expect("utf-8 path")]);
        assert_eq!(output.status.code().expect("exit code"), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write an audit: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{pointer}: duplicate object key")),
            "case {name} stderr must carry the exact pointer {pointer} before the duplicate-key message: {stderr}"
        );
        assert!(
            stderr.contains("invalid report"),
            "case {name} must be the typed InvalidReport surface: {stderr}"
        );
    }

    // The typed variant is AuditError::InvalidReport, not a serde Parse error.
    let path = write_raw(
        &dir,
        "variant.json",
        &inject(
            &summary_pretty,
            "\"claim_grade\": \"C3\"",
            "\"claim_grade\": \"C1\", \"claim_grade\": \"C3\"",
        ),
    );
    match claim_audit::audit_path(&path) {
        Err(claim_audit::AuditError::InvalidReport { message, .. }) => {
            assert!(
                message.contains("/suites/0/claim_grade: duplicate object key"),
                "message: {message}"
            );
        }
        other => panic!("expected AuditError::InvalidReport, got {other:?}"),
    }

    // A duplicate-free pretty report keeps the accepted surface and counts.
    let path = write_raw(&dir, "clean.json", &summary_pretty);
    let output = run(&[
        "--audit-report",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(output.status.code().expect("exit code"), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    let expected = serde_json::to_value(audit_value(&summary_clean).counts).expect("counts");
    assert_eq!(value["counts"], expected);
}

#[test]
fn duplicate_key_scan_does_not_preempt_serde_errors() {
    let dir = TempDir::new().expect("temp dir");
    let mut deep = vec![b'['; 200];
    deep.extend_from_slice(br#"{"a":1,"a":2}"#);
    deep.extend(vec![b']'; 200]);
    let deep = String::from_utf8(deep).expect("ascii nesting");

    let cases = [
        ("trailing-comma.json", r#"{"a":1,"a":2,}"#.to_string()),
        ("number-range.json", r#"{"a":1,"a":1e999}"#.to_string()),
        ("bom.json", "\u{feff}{\"a\":1,\"a\":2}".to_string()),
        ("deep.json", deep),
    ];

    for (name, text) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--audit-report", path.to_str().expect("utf-8 path")]);
        assert_eq!(output.status.code().expect("exit code"), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce an audit"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid JSON report"),
            "case {name} must remain a serde parse error: {stderr}"
        );
        assert!(
            !stderr.contains("duplicate object key"),
            "case {name} must not be reported as a duplicate key: {stderr}"
        );
    }
}
