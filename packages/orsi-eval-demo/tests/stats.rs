//! `--stats` statistical companion tests.
//!
//! Most tests call `stats::stats_value` on synthetic local reports. CLI tests
//! write one report into a temp directory and run the binary, so exit codes,
//! conflicts and the read-only guarantee are covered end to end.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::stats::{self, StatsEntry, StatsReport};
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

fn stats_json(dir: &TempDir, name: &str, value: &Value) -> (Output, StatsReport) {
    let path = write_report(dir, name, value);
    let output = run(&["--stats", path.to_str().expect("utf-8 path"), "--json"]);
    let report: StatsReport =
        serde_json::from_slice(&output.stdout).expect("stdout is a stats report");
    (output, report)
}

fn stats_value(value: &Value) -> StatsReport {
    stats::stats_value("<test>", value).expect("supported report")
}

fn entry<'a>(
    report: &'a StatsReport,
    suite: &str,
    candidate: Option<&str>,
    split: &str,
) -> &'a StatsEntry {
    report
        .entries
        .iter()
        .find(|entry| {
            entry.suite == suite
                && entry.candidate_id.as_deref() == candidate
                && entry.split == split
        })
        .unwrap_or_else(|| {
            panic!("entry for suite {suite}, candidate {candidate:?}, split {split} exists")
        })
}

fn approx(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("process exits with a code")
}

fn demo_result(id: &str, split: &str, baseline: bool, candidate: bool) -> Value {
    json!({
        "task_id": id,
        "split": split,
        "baseline_pass": baseline,
        "candidate_pass": candidate,
    })
}

fn demo_candidate(id: &str, results: Vec<Value>) -> Value {
    json!({
        "schema_version": "res0-demo-1",
        "candidate_id": id,
        "results": results,
    })
}

fn real_case(id: &str, split: &str, baseline: bool, candidate: bool) -> Value {
    json!({
        "task_id": id,
        "split": split,
        "baseline_passed": baseline,
        "candidate_passed": candidate,
        "baseline_outcome": if baseline { "passed" } else { "failed" },
        "candidate_outcome": if candidate { "passed" } else { "failed" },
    })
}

fn shared_case(id: &str, split: &str, baseline: bool, candidate: bool) -> Value {
    json!({
        "case_id": id,
        "split": split,
        "baseline_passed": baseline,
        "candidate_passed": candidate,
    })
}

fn single_report(schema: &str, cases: Vec<Value>) -> Value {
    json!({
        "schema_version": schema,
        "cases": cases,
    })
}

#[test]
fn toy_fixture_output_has_all_four_candidates() {
    let dir = TempDir::new().expect("temp dir");
    let fixture = run(&["--json"]);
    assert!(fixture.status.success(), "toy run succeeds");
    let fixture_report: Value =
        serde_json::from_slice(&fixture.stdout).expect("toy stdout is JSON");
    let (output, report) = stats_json(&dir, "toy.json", &fixture_report);
    assert!(output.status.success(), "stats run succeeds");
    assert_eq!(report.schema_version, "res0-stats-1");
    assert_eq!(report.report_schema, "res0-demo-1");

    for candidate in ["good", "gate-only", "harmful", "placebo"] {
        assert!(
            report
                .entries
                .iter()
                .any(|entry| entry.suite == "toy"
                    && entry.candidate_id.as_deref() == Some(candidate)),
            "candidate {candidate} has stats entries"
        );
    }

    let good_gate = entry(&report, "toy", Some("good"), "gate");
    assert_eq!(good_gate.n, 3);
    assert_eq!(good_gate.missing, 0);
    assert_eq!(good_gate.baseline_passed, 2);
    assert_eq!(good_gate.candidate_passed, 3);
    approx(good_gate.delta.expect("delta"), 1.0 / 3.0);
    assert_eq!(good_gate.discordant, stats::Discordant { b: 0, c: 1 });

    let harmful_anchor = entry(&report, "toy", Some("harmful"), "anchor");
    assert_eq!(harmful_anchor.n, 4);
    assert_eq!(harmful_anchor.baseline_passed, 4);
    assert_eq!(harmful_anchor.candidate_passed, 3);
    approx(harmful_anchor.delta.expect("delta"), -0.25);
    assert_eq!(harmful_anchor.discordant, stats::Discordant { b: 1, c: 0 });

    let placebo_gate = entry(&report, "toy", Some("placebo"), "gate");
    assert_eq!(placebo_gate.baseline_passed, 2);
    assert_eq!(placebo_gate.candidate_passed, 2);
    approx(placebo_gate.delta.expect("delta"), 0.0);
    approx(placebo_gate.mcnemar_p, 1.0);

    let gate_only_transfer = entry(&report, "toy", Some("gate-only"), "transfer");
    assert_eq!(gate_only_transfer.n, 2);
    assert_eq!(gate_only_transfer.candidate_passed, 0);
    approx(gate_only_transfer.delta.expect("delta"), 0.0);

    let good_transfer = entry(&report, "toy", Some("good"), "transfer");
    assert_eq!(good_transfer.discordant, stats::Discordant { b: 0, c: 2 });
    approx(good_transfer.mcnemar_p, 0.5);
}

#[test]
fn toy_array_emits_split_order_and_both_pass_aliases() {
    let report = stats_value(&json!([demo_candidate(
        "candidate-a",
        vec![
            demo_result("t", "transfer", false, true),
            demo_result("a", "anchor", true, true),
            demo_result("g", "gate", false, true),
            demo_result("d", "dev", true, false),
        ],
    ),]));
    let splits: Vec<&str> = report
        .entries
        .iter()
        .map(|entry| entry.split.as_str())
        .collect();
    assert_eq!(splits, ["dev", "gate", "anchor", "transfer"]);
    assert_eq!(report.entries[0].both_fail, 0);
    assert_eq!(report.entries[0].both_pass, 0);
    assert_eq!(report.entries[2].both_pass, 1);
}

#[test]
fn wilson_interval_matches_known_six_of_six_and_zero_of_six() {
    let mut cases = Vec::new();
    for index in 0..6 {
        cases.push(real_case(&format!("g{index}"), "gate", true, true));
        cases.push(real_case(&format!("a{index}"), "anchor", false, false));
    }
    let report = stats_value(&single_report("res0-real-suite-2", cases));

    let gate = entry(&report, "real", None, "gate");
    let gate_baseline = gate.baseline_ci.expect("baseline CI");
    let gate_candidate = gate.candidate_ci.expect("candidate CI");
    approx(gate_baseline[0], 0.609_665_712_097_834_6);
    approx(gate_baseline[1], 1.0);
    approx(gate_candidate[0], 0.609_665_712_097_834_6);
    approx(gate_candidate[1], 1.0);

    let anchor = entry(&report, "real", None, "anchor");
    let anchor_baseline = anchor.baseline_ci.expect("baseline CI");
    let anchor_candidate = anchor.candidate_ci.expect("candidate CI");
    assert!(anchor_baseline[0].abs() < 1e-12);
    approx(anchor_baseline[1], 0.390_334_287_902_165_3);
    approx(anchor_candidate[1], 0.390_334_287_902_165_3);
}

#[test]
fn wilson_interval_three_of_three_is_not_certainty() {
    let report = stats_value(&single_report(
        "res0-isolated-3",
        vec![
            shared_case("g1", "gate", true, true),
            shared_case("g2", "gate", true, true),
            shared_case("g3", "gate", true, true),
        ],
    ));
    let gate = entry(&report, "isolated", None, "gate");
    let ci = gate.candidate_ci.expect("candidate CI");
    approx(ci[0], 0.438_502_968_244_954_6);
    approx(ci[1], 1.0);
}

#[test]
fn mcnemar_zero_b_two_c_is_half() {
    let report = stats_value(&single_report(
        "res0-real-suite-2",
        vec![
            real_case("g1", "gate", false, true),
            real_case("g2", "gate", false, true),
        ],
    ));
    let gate = entry(&report, "real", None, "gate");
    assert_eq!(gate.discordant, stats::Discordant { b: 0, c: 2 });
    approx(gate.mcnemar_p, 0.5);
}

#[test]
fn mcnemar_zero_b_six_c_is_point_zero_three_one_two_five() {
    let report = stats_value(&single_report(
        "res0-real-suite-2",
        (0..6)
            .map(|index| real_case(&format!("g{index}"), "gate", false, true))
            .collect(),
    ));
    let gate = entry(&report, "real", None, "gate");
    assert_eq!(gate.discordant, stats::Discordant { b: 0, c: 6 });
    approx(gate.mcnemar_p, 0.031_25);
}

#[test]
fn mcnemar_two_b_zero_c_is_half() {
    let report = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("a1", "anchor", true, false),
            shared_case("a2", "anchor", true, false),
        ],
    ));
    let anchor = entry(&report, "shared", None, "anchor");
    assert_eq!(anchor.discordant, stats::Discordant { b: 2, c: 0 });
    approx(anchor.mcnemar_p, 0.5);
    approx(anchor.delta.expect("delta"), -1.0);
}

#[test]
fn mcnemar_concordant_pairs_give_p_one() {
    let report = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", true, true),
            shared_case("g2", "gate", false, false),
        ],
    ));
    let gate = entry(&report, "shared", None, "gate");
    assert_eq!(gate.discordant, stats::Discordant { b: 0, c: 0 });
    assert_eq!(gate.both_pass, 1);
    assert_eq!(gate.both_fail, 1);
    approx(gate.mcnemar_p, 1.0);
}

#[test]
fn bootstrap_is_deterministic_and_records_seed() {
    let cases: Vec<Value> = (0..10)
        .map(|index| real_case(&format!("g{index}"), "gate", index < 7, index < 4))
        .collect();
    let value = single_report("res0-real-suite-2", cases);
    let first = stats_value(&value);
    let second = stats_value(&value);
    assert_eq!(first.bootstrap_seed, stats::BOOTSTRAP_SEED);
    assert_eq!(first.bootstrap_iterations, 2000);
    assert_eq!(
        serde_json::to_value(&first.entries).expect("serialize"),
        serde_json::to_value(&second.entries).expect("serialize")
    );
    let gate = entry(&first, "real", None, "gate");
    let ci = gate.delta_ci.expect("delta CI");
    assert!(ci[0] <= ci[1]);
    assert!(ci[0] >= -1.0 && ci[1] <= 1.0);
    approx(gate.delta.expect("delta"), -0.3);
}

#[test]
fn missing_cases_are_excluded_and_counted() {
    let value = json!({
        "schema_version": "res0-real-suite-2",
        "measurement_failures": ["a2"],
        "cases": [
            real_case("g1", "gate", true, false),
            real_case("g2", "gate", false, true),
            {
                "task_id": "a1",
                "split": "anchor",
                "baseline_outcome": "measurement_failure",
                "candidate_outcome": "failed"
            },
            {
                "task_id": "a2",
                "split": "anchor",
                "baseline_passed": true,
                "candidate_passed": true
            },
            {
                "task_id": "a3",
                "split": "anchor",
                "unscored": true,
                "baseline_passed": false,
                "candidate_passed": false
            }
        ]
    });
    let report = stats_value(&value);
    let gate = entry(&report, "real", None, "gate");
    assert_eq!(gate.n, 2);
    assert_eq!(gate.missing, 0);
    let anchor = entry(&report, "real", None, "anchor");
    assert_eq!(anchor.n, 0);
    assert_eq!(anchor.missing, 3);
    assert_eq!(anchor.baseline_rate, None);
    assert_eq!(anchor.delta, None);
    assert_eq!(anchor.baseline_ci, None);
    assert_eq!(anchor.delta_ci, None);
    approx(anchor.mcnemar_p, 1.0);
}

#[test]
fn measurement_failure_ids_without_outcome_are_excluded() {
    let value = json!({
        "schema_version": "res0-shared-4",
        "measurement_failures": ["g2"],
        "cases": [
            shared_case("g1", "gate", true, false),
            shared_case("g2", "gate", true, true),
            shared_case("g3", "gate", false, true)
        ]
    });
    let report = stats_value(&value);
    let gate = entry(&report, "shared", None, "gate");
    assert_eq!(gate.n, 2);
    assert_eq!(gate.missing, 1);
    assert_eq!(gate.baseline_passed, 1);
    assert_eq!(gate.candidate_passed, 1);
}

#[test]
fn real_suite_single_report_is_summarized() {
    let cases = vec![
        real_case("g1", "gate", false, true),
        real_case("g2", "gate", false, true),
        real_case("g3", "gate", true, true),
        real_case("a1", "anchor", true, true),
        real_case("a2", "anchor", true, false),
        real_case("t1", "transfer", false, true),
    ];
    let report = stats_value(&single_report("res0-real-suite-2", cases));
    assert_eq!(report.report_schema, "res0-real-suite-2");
    let gate = entry(&report, "real", None, "gate");
    assert_eq!(gate.n, 3);
    assert_eq!(gate.baseline_passed, 1);
    assert_eq!(gate.candidate_passed, 3);
    let anchor = entry(&report, "real", None, "anchor");
    assert_eq!(anchor.discordant, stats::Discordant { b: 1, c: 0 });
    let transfer = entry(&report, "real", None, "transfer");
    assert_eq!(transfer.n, 1);
    approx(transfer.delta.expect("delta"), 1.0);
}

#[test]
fn shared_suite_single_report_is_summarized() {
    let report = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", true, false),
            shared_case("g2", "gate", false, true),
            shared_case("g3", "gate", false, true),
        ],
    ));
    assert_eq!(report.report_schema, "res0-shared-4");
    let gate = entry(&report, "shared", None, "gate");
    assert_eq!(gate.n, 3);
    assert_eq!(gate.baseline_passed, 1);
    assert_eq!(gate.candidate_passed, 2);
    assert_eq!(gate.discordant, stats::Discordant { b: 1, c: 2 });
}

#[test]
fn isolated_suite_single_report_is_summarized() {
    let report = stats_value(&single_report(
        "res0-isolated-3",
        vec![
            shared_case("g1", "gate", false, true),
            shared_case("g2", "gate", false, true),
        ],
    ));
    assert_eq!(report.report_schema, "res0-isolated-3");
    let gate = entry(&report, "isolated", None, "gate");
    assert_eq!(gate.n, 2);
    assert_eq!(gate.candidate_passed, 2);
    // The suite uses `case_id`; `task_id` is the real-suite spelling.
    assert_eq!(report.entries.len(), 1);
}

#[test]
fn tool_report_baseline_is_zero_and_split_is_all() {
    let value = json!({
        "schema_version": "res0-tool-call-3",
        "candidate_id": "tool-candidate",
        "results": [
            {"id": "1", "passed": true},
            {"id": "2", "passed": true},
            {"id": "3", "passed": false}
        ]
    });
    let report = stats_value(&value);
    assert_eq!(report.report_schema, "res0-tool-call-3");
    let tool = entry(&report, "tool", Some("tool-candidate"), "all");
    assert_eq!(tool.n, 3);
    assert_eq!(tool.baseline_passed, 0);
    assert_eq!(tool.candidate_passed, 2);
    approx(tool.delta.expect("delta"), 2.0 / 3.0);
    assert_eq!(tool.discordant, stats::Discordant { b: 0, c: 2 });
    approx(tool.mcnemar_p, 0.5);
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("baseline_passed is always 0"))
    );
}

#[test]
fn unknown_schema_value_is_error() {
    let error = stats::stats_value("<test>", &json!({"schema_version": "res0-nope-1"}))
        .expect_err("unknown schema is rejected");
    assert!(matches!(error, stats::StatsError::UnsupportedSchema { .. }));
}

#[test]
fn missing_schema_version_is_error() {
    let error = stats::stats_value("<test>", &json!({"cases": []}))
        .expect_err("missing schema is rejected");
    assert!(matches!(
        error,
        stats::StatsError::MissingSchemaVersion { .. }
    ));
}

#[test]
fn missing_file_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let missing = dir.path().join("missing.json");
    let output = run(&["--stats", missing.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("stats failed"),
        "stderr names the stats failure"
    );
}

#[test]
fn bad_json_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("bad.json");
    fs::write(&path, "{not json").expect("write bad report");
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid JSON"));
}

#[test]
fn unknown_schema_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "unknown.json",
        &json!({"schema_version": "res0-nope-1"}),
    );
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported report"));
}

#[test]
fn demo_single_object_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "single.json",
        &demo_candidate("good", vec![demo_result("g1", "gate", true, true)]),
    );
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("top-level array"),
        "error explains the required shape: {stderr}"
    );
}

#[test]
fn empty_toy_array_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(&dir, "empty.json", &json!([]));
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("empty top-level array"));
}

#[test]
fn stats_without_value_exits_2() {
    let output = run(&["--stats"]);
    assert_eq!(exit_code(&output), 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a file path"));
}

#[test]
fn stats_conflicts_exit_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "toy.json",
        &json!([demo_candidate(
            "good",
            vec![demo_result("g1", "gate", true, true)]
        )]),
    );
    let report = path.to_str().expect("utf-8 path");
    let conflicts: &[&[&str]] = &[
        &["--run-all"],
        &["--tool-suite"],
        &["--isolated-suite"],
        &["--selection-suite"],
        &["--shared-suite"],
        &["--real-suite"],
        &["--real"],
        &["--ledger", "/tmp/orsi-stats-ledger.jsonl"],
        &["--compare", "/tmp/orsi-stats-ledger.jsonl"],
        &["--history", "/tmp/orsi-stats-ledger.jsonl"],
        &["--out", "/tmp/orsi-stats-out.json"],
        &["--audit-report", "/tmp/orsi-stats-audit.json"],
        &["--list-datasets"],
        &["--fetch-bfcl", "/tmp/orsi-stats-bfcl"],
        &["--fetch-dataset", "humaneval"],
        &["--suite", "real"],
    ];
    for extra in conflicts {
        let mut args = vec!["--stats", report];
        args.extend_from_slice(extra);
        let output = run(&args);
        assert_eq!(
            exit_code(&output),
            2,
            "stats with {extra:?} is a usage error"
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be combined"));
    }
}

#[test]
fn stats_does_not_write_files() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "toy.json",
        &json!([demo_candidate(
            "good",
            vec![demo_result("g1", "gate", true, true)]
        )]),
    );
    let before: Vec<String> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    let output = run(&["--stats", path.to_str().expect("utf-8 path"), "--json"]);
    assert!(output.status.success());
    let mut after: Vec<String> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    let mut before = before;
    before.sort();
    after.sort();
    assert_eq!(before, after, "stats leaves the directory untouched");
    assert_eq!(before, ["toy.json"]);
}

#[test]
fn stats_json_shape_and_no_grade_fields() {
    let dir = TempDir::new().expect("temp dir");
    let value = json!([demo_candidate(
        "good",
        vec![
            demo_result("g1", "gate", false, true),
            demo_result("g2", "gate", false, true),
        ],
    )]);
    let path = write_report(&dir, "toy.json", &value);
    let output = run(&["--stats", path.to_str().expect("utf-8 path"), "--json"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("claim_grade"));
    assert!(!stdout.contains("\"decision\""));
    let report: StatsReport = serde_json::from_slice(&output.stdout).expect("stats JSON");
    assert_eq!(report.schema_version, "res0-stats-1");
    assert_eq!(report.source, path.to_str().expect("utf-8 path"));
    assert_eq!(report.report_schema, "res0-demo-1");
    assert_eq!(report.bootstrap_seed, stats::BOOTSTRAP_SEED);
    assert_eq!(report.bootstrap_iterations, 2000);
    assert!(!report.caveats.is_empty());
    let entry = &report.entries[0];
    let serialized = serde_json::to_value(entry).expect("serialize entry");
    for key in [
        "suite",
        "candidate_id",
        "split",
        "n",
        "missing",
        "baseline_passed",
        "candidate_passed",
        "delta",
        "baseline_rate",
        "candidate_rate",
        "baseline_ci",
        "candidate_ci",
        "delta_ci",
        "mcnemar_p",
        "discordant",
        "both_pass",
        "both_fail",
    ] {
        assert!(serialized.get(key).is_some(), "entry has {key}");
    }
}

#[test]
fn stats_human_output_mentions_seed_and_p_value() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_report(
        &dir,
        "toy.json",
        &json!([demo_candidate(
            "good",
            vec![demo_result("g1", "gate", false, true)]
        )]),
    );
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("RES-0 stats:"));
    assert!(stdout.contains("bootstrap: 2000 paired resamples"));
    assert!(stdout.contains("McNemar p"));
    assert!(stdout.contains("caveat:"));
    assert!(stdout.contains("good"));
}

#[test]
fn missing_pass_boolean_is_an_error() {
    let dir = TempDir::new().expect("temp dir");
    let value = json!([{
        "schema_version": "res0-demo-1",
        "candidate_id": "broken",
        "results": [{"task_id": "g1", "split": "gate", "baseline_pass": true}]
    }]);
    let path = write_report(&dir, "broken.json", &value);
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("candidate_passed"));
}

#[test]
fn unknown_split_is_an_error() {
    let dir = TempDir::new().expect("temp dir");
    let value = json!([{
        "schema_version": "res0-demo-1",
        "candidate_id": "broken",
        "results": [{
            "task_id": "x1",
            "split": "sealed",
            "baseline_pass": true,
            "candidate_pass": true
        }]
    }]);
    let path = write_report(&dir, "broken-split.json", &value);
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown split"));
}

#[test]
fn unknown_outcome_is_an_error() {
    let dir = TempDir::new().expect("temp dir");
    let value = json!({
        "schema_version": "res0-real-suite-2",
        "cases": [{
            "task_id": "g1",
            "split": "gate",
            "baseline_passed": true,
            "candidate_passed": true,
            "baseline_outcome": "not_run"
        }]
    });
    let path = write_report(&dir, "bad-outcome.json", &value);
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown baseline_outcome"));
}

#[test]
fn mcnemar_three_b_five_c_is_point_seven_two_six_five_six_two_five() {
    let mut cases = Vec::new();
    for index in 0..3 {
        cases.push(shared_case(&format!("b{index}"), "gate", true, false));
    }
    for index in 0..5 {
        cases.push(shared_case(&format!("c{index}"), "gate", false, true));
    }
    let report = stats_value(&single_report("res0-shared-4", cases));
    let gate = entry(&report, "shared", None, "gate");
    assert_eq!(gate.discordant, stats::Discordant { b: 3, c: 5 });
    approx(gate.mcnemar_p, 0.726_562_5);
}

#[test]
fn wilson_zero_of_three_lower_bound_snaps_to_exact_zero() {
    let report = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", false, false),
            shared_case("g2", "gate", false, false),
            shared_case("g3", "gate", false, false),
        ],
    ));
    let gate = entry(&report, "shared", None, "gate");
    let ci = gate.baseline_ci.expect("baseline CI");
    assert_eq!(ci[0], 0.0, "float noise is snapped to exactly 0.0");
    approx(ci[1], 0.561_497_031_755_045_4);
}

#[test]
fn degenerate_delta_ci_is_null_not_a_point() {
    let all_improve = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", false, true),
            shared_case("g2", "gate", false, true),
            shared_case("g3", "gate", false, true),
        ],
    ));
    assert_eq!(entry(&all_improve, "shared", None, "gate").delta_ci, None);

    let all_concordant = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", true, true),
            shared_case("g2", "gate", false, false),
        ],
    ));
    assert_eq!(
        entry(&all_concordant, "shared", None, "gate").delta_ci,
        None
    );

    let single = stats_value(&single_report(
        "res0-shared-4",
        vec![shared_case("g1", "gate", false, true)],
    ));
    assert_eq!(entry(&single, "shared", None, "gate").delta_ci, None);

    let mixed = stats_value(&single_report(
        "res0-shared-4",
        vec![
            shared_case("g1", "gate", false, true),
            shared_case("g2", "gate", true, true),
        ],
    ));
    assert!(entry(&mixed, "shared", None, "gate").delta_ci.is_some());
}

#[test]
fn bootstrap_delta_ci_matches_fixed_golden_vector() {
    let cases: Vec<Value> = (0..10)
        .map(|index| real_case(&format!("g{index}"), "gate", index < 7, index < 4))
        .collect();
    let report = stats_value(&single_report("res0-real-suite-2", cases));
    let gate = entry(&report, "real", None, "gate");
    let ci = gate.delta_ci.expect("golden delta CI");
    approx(ci[0], -0.6);
    approx(ci[1], 0.0);
}

#[test]
fn human_prints_tiny_p_as_less_than_point_zero_zero_zero_one() {
    let dir = TempDir::new().expect("temp dir");
    let cases: Vec<Value> = (0..30)
        .map(|index| real_case(&format!("g{index}"), "gate", false, true))
        .collect();
    let path = write_report(
        &dir,
        "tiny-p.json",
        &single_report("res0-real-suite-2", cases),
    );
    let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("<0.0001"),
        "tiny p is not rounded to 0.0000: {stdout}"
    );
}

#[test]
fn empty_cases_or_results_are_rejected() {
    for value in [
        json!({"schema_version": "res0-real-suite-2", "cases": []}),
        json!({"schema_version": "res0-shared-4", "cases": []}),
        json!({"schema_version": "res0-isolated-3", "cases": []}),
        json!({"schema_version": "res0-tool-call-3", "results": []}),
        json!([demo_candidate("empty", Vec::new())]),
    ] {
        let error = stats::stats_value("<test>", &value).expect_err("empty input is rejected");
        assert!(
            matches!(error, stats::StatsError::InvalidReport { .. }),
            "empty cases/results is an invalid report: {error:?}"
        );
    }
}

#[test]
fn split_totals_must_match_the_case_list() {
    let value = json!({
        "schema_version": "res0-real-suite-2",
        "splits": [
            {"split": "gate", "total": 2, "baseline_passed": 1, "candidate_passed": 2}
        ],
        "cases": [real_case("g1", "gate", true, true)]
    });
    let error = stats::stats_value("<test>", &value).expect_err("truncated report is rejected");
    let stats::StatsError::InvalidReport { message, .. } = error else {
        panic!("expected invalid report, got {error:?}");
    };
    assert!(
        message.contains("truncated"),
        "message explains truncation: {message}"
    );
}

#[test]
fn split_pass_counts_must_match_the_case_list() {
    let value = json!({
        "schema_version": "res0-real-suite-2",
        "splits": [
            {"split": "gate", "total": 1, "baseline_passed": 0, "candidate_passed": 1}
        ],
        "cases": [real_case("g1", "gate", true, true)]
    });
    let error = stats::stats_value("<test>", &value).expect_err("inconsistent passes are rejected");
    assert!(matches!(error, stats::StatsError::InvalidReport { .. }));
}

#[test]
fn tool_totals_must_match_the_results_list() {
    let value = json!({
        "schema_version": "res0-tool-call-3",
        "candidate": {"passed": 1, "total": 3},
        "sample": {"selected": 3},
        "results": [{"id": "1", "passed": true}]
    });
    let error =
        stats::stats_value("<test>", &value).expect_err("truncated tool report is rejected");
    let stats::StatsError::InvalidReport { message, .. } = error else {
        panic!("expected invalid report, got {error:?}");
    };
    assert!(
        message.contains("truncated"),
        "message explains truncation: {message}"
    );
}

#[test]
fn tool_candidate_passed_must_match_the_results_list() {
    let value = json!({
        "schema_version": "res0-tool-call-3",
        "candidate": {"passed": 2, "total": 2},
        "results": [
            {"id": "1", "passed": true},
            {"id": "2", "passed": false}
        ]
    });
    let error =
        stats::stats_value("<test>", &value).expect_err("pass aggregate mismatch is rejected");
    let stats::StatsError::InvalidReport { message, .. } = error else {
        panic!("expected invalid report, got {error:?}");
    };
    assert!(
        message.contains("candidate/passed"),
        "message names the pass aggregate: {message}"
    );
}

#[test]
fn tool_baseline_passed_must_be_zero() {
    let value = json!({
        "schema_version": "res0-tool-call-3",
        "baseline": {"passed": 1, "total": 1},
        "results": [{"id": "1", "passed": true}]
    });
    let error = stats::stats_value("<test>", &value).expect_err("non-zero baseline is rejected");
    let stats::StatsError::InvalidReport { message, .. } = error else {
        panic!("expected invalid report, got {error:?}");
    };
    assert!(
        message.contains("baseline/passed"),
        "message names the baseline aggregate: {message}"
    );
}

#[test]
fn mcnemar_p_is_rounded_without_float_noise() {
    let cases = (0..6)
        .map(|index| shared_case(&format!("g{index}"), "gate", false, true))
        .collect();
    let report = stats_value(&single_report("res0-shared-4", cases));
    let gate = entry(&report, "shared", None, "gate");
    assert_eq!(gate.mcnemar_p, 0.03125, "exact tail is serialized cleanly");
}

#[test]
fn unaccounted_measurement_failures_are_reported_not_dropped() {
    let value = json!({
        "schema_version": "res0-real-suite-2",
        "measurement_failures": ["ghost"],
        "cases": [real_case("g1", "gate", true, true)]
    });
    let report = stats_value(&value);
    assert_eq!(report.unaccounted_missing, 1);
    assert_eq!(entry(&report, "real", None, "gate").missing, 0);
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("unaccounted_missing")),
        "caveat explains the unaccounted id"
    );
}

#[test]
fn matched_measurement_failures_are_not_unaccounted() {
    let value = json!({
        "schema_version": "res0-shared-4",
        "measurement_failures": ["g2"],
        "cases": [
            shared_case("g1", "gate", true, false),
            shared_case("g2", "gate", true, true)
        ]
    });
    let report = stats_value(&value);
    assert_eq!(report.unaccounted_missing, 0);
    assert_eq!(entry(&report, "shared", None, "gate").missing, 1);
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan (stats_path/CLI).
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    // res0-demo-1 is a top-level array; summary-2 is not a supported --stats
    // input, so the toy array is the duplicate-injection surface here.
    let clean = json!([demo_candidate(
        "good",
        vec![
            demo_result("g1", "gate", true, true),
            demo_result("a1", "anchor", true, false),
        ]
    )]);
    let pretty = serde_json::to_string_pretty(&clean).expect("serialize toy array");

    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };
    let bs = char::from(0x5c);
    let escaped_id = format!("\"candidate_id\": \"bad\", \"{bs}u0063andidate_id\": \"good\"");

    let cases = [
        (
            "root-candidate-id.json",
            inject(
                &pretty,
                "\"candidate_id\": \"good\"",
                "\"candidate_id\": \"bad\", \"candidate_id\": \"good\"",
            ),
            "/0/candidate_id",
        ),
        (
            "nested-result-task-id.json",
            inject(
                &pretty,
                "\"task_id\": \"g1\"",
                "\"task_id\": \"g0\", \"task_id\": \"g1\"",
            ),
            "/0/results/0/task_id",
        ),
        (
            "escaped-candidate-id.json",
            inject(&pretty, "\"candidate_id\": \"good\"", &escaped_id),
            "/0/candidate_id",
        ),
        (
            "unknown-slash.json",
            inject(
                &pretty,
                "\"schema_version\": \"res0-demo-1\"",
                "\"schema_version\": \"res0-demo-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/0/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &pretty,
                "\"schema_version\": \"res0-demo-1\"",
                "\"schema_version\": \"res0-demo-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/0/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write stats: {}",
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

    // A duplicate-free pretty report keeps the accepted surface and entries.
    let path = write_raw(&dir, "clean.json", &pretty);
    let output = run(&["--stats", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    let expected = serde_json::to_value(stats_value(&clean).entries).expect("entries");
    assert_eq!(value["entries"], expected);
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
        let output = run(&["--stats", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce stats"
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
