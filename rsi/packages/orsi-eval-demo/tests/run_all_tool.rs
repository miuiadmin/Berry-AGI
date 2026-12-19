//! `--run-all` integration with the optional external BFCL tool suite.
//!
//! The BFCL-format fixtures here are synthesized in a tempdir. These tests
//! never read `/tmp/orsi-bfcl-v3-simple` or any checked-in gold.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::bfcl_pins::BfclCategory;
use orsi_eval_demo::ledger;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

struct Fixture {
    _temp: TempDir,
    dataset: PathBuf,
    predictions: PathBuf,
    empty_predictions: PathBuf,
}

fn write_fixture() -> Fixture {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    fs::create_dir_all(dataset.join("possible_answer")).expect("create dataset dirs");

    let mut questions = String::new();
    let mut answers = String::new();
    for index in 0..5 {
        let id = format!("run_all_{index}");
        let function = format!("run_all_tool_{index}");
        let question = json!({
            "id": id,
            "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
            "function": [{
                "name": function,
                "description": "synthesized BFCL fixture",
                "parameters": {
                    "type": "dict",
                    "properties": {"value": {"type": "string"}},
                    "required": ["value"]
                }
            }]
        });
        questions.push_str(&serde_json::to_string(&question).expect("question JSON"));
        questions.push('\n');

        let answer = json!({
            "id": id,
            "ground_truth": [{
                function: {"value": ["ok"]}
            }]
        });
        answers.push_str(&serde_json::to_string(&answer).expect("answer JSON"));
        answers.push('\n');
    }
    fs::write(dataset.join("BFCL_v3_simple.json"), questions).expect("write questions");
    fs::write(dataset.join("possible_answer/BFCL_v3_simple.json"), answers).expect("write answers");
    fs::write(dataset.join("REVISION"), "run-all-revision-test\n").expect("write revision");

    let predictions = temp.path().join("predictions.jsonl");
    let correct = json!({
        "id": "run_all_0",
        "calls": [{"name": "run_all_tool_0", "arguments": {"value": "ok"}}]
    });
    fs::write(
        &predictions,
        format!(
            "{}\n",
            serde_json::to_string(&correct).expect("prediction JSON")
        ),
    )
    .expect("write predictions");
    let empty_predictions = temp.path().join("empty-predictions.jsonl");
    fs::write(&empty_predictions, "").expect("write empty predictions");

    Fixture {
        _temp: temp,
        dataset,
        predictions,
        empty_predictions,
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run orsi-eval-demo")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn parse_stdout(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON: {error}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            stderr(output)
        )
    })
}

fn suite<'a>(summary: &'a Value, name: &str) -> &'a Value {
    summary["suites"]
        .as_array()
        .expect("suites array")
        .iter()
        .find(|suite| suite["name"] == name)
        .unwrap_or_else(|| panic!("summary has no {name} suite"))
}

fn sha256_hex(bytes: &[u8]) -> String {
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

#[test]
fn run_all_without_tool_reports_not_run_row_and_five_records() {
    if !python3_available() {
        eprintln!("python3 not available; skipping run-all not-run tool row");
        return;
    }
    let temp = TempDir::new().expect("tempdir");
    let ledger_path = temp.path().join("ledger.jsonl");
    let output = run(&[
        "--run-all",
        "--json",
        "--ledger",
        ledger_path.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let summary = parse_stdout(&output);

    assert_eq!(summary["schema_version"], "res0-demo-summary-2");
    let names: Vec<&str> = summary["suites"]
        .as_array()
        .expect("suites array")
        .iter()
        .map(|suite| suite["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        names,
        ["toy", "real", "shared", "isolated", "selection", "tool"],
        "the tool row is always present"
    );

    let tool = suite(&summary, "tool");
    assert_eq!(tool["status"], "not_run");
    assert_eq!(tool["case_count"], 0);
    assert_eq!(tool["claim_grade"], "NOT_RUN");
    assert_eq!(tool["decision"], "NOT_RUN");
    assert_ne!(tool["claim_grade"], "C0");
    assert!(tool.get("claim_scope").is_none());
    assert!(tool.get("dataset_revision").is_none());
    assert!(tool.get("questions_sha256").is_none());
    assert!(tool.get("possible_answer_sha256").is_none());
    assert!(tool.get("predictions_sha256").is_none());
    assert!(tool.get("dataset_pin_verified").is_none());
    assert!(tool.get("selected_ids").is_none());
    assert!(
        tool["caveats"]
            .as_array()
            .expect("caveats")
            .iter()
            .any(|caveat| caveat
                .as_str()
                .is_some_and(|text| text.contains("NOT_RUN is not C0"))),
        "not-run caveat: {tool}"
    );

    let records = ledger::read_records(&ledger_path).expect("ledger parses");
    assert_eq!(records.len(), 5, "a not-run tool row writes no record");
    let suites: Vec<&str> = records.iter().map(|record| record.suite.as_str()).collect();
    assert_eq!(suites, ["toy", "real", "shared", "isolated", "selection"]);
}

#[test]
fn run_all_with_tool_records_tool_row_and_six_records() {
    if !python3_available() {
        eprintln!("python3 not available; skipping run-all tool integration");
        return;
    }
    let fixture = write_fixture();
    let temp = TempDir::new().expect("tempdir");
    let ledger_path = temp.path().join("ledger.jsonl");
    let output = run(&[
        "--run-all",
        "--json",
        "--ledger",
        ledger_path.to_str().expect("path"),
        "--bfcl-data",
        fixture.dataset.to_str().expect("path"),
        "--tool-predictions",
        fixture.predictions.to_str().expect("path"),
        "--tool-sample",
        "30",
        "--tool-seed",
        "7",
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let summary = parse_stdout(&output);

    assert_eq!(summary["schema_version"], "res0-demo-summary-2");
    assert_eq!(summary["suites"].as_array().expect("suites").len(), 6);
    let tool = suite(&summary, "tool");
    assert_eq!(tool["status"], "run");
    assert_eq!(tool["case_count"], 5, "all five cases are selected");
    assert_eq!(tool["claim_grade"], "C1");
    assert_eq!(tool["decision"], "ACCEPT");
    assert_eq!(tool["claim_scope"], "tool_call_correctness_only");
    assert_eq!(tool["evidence_level"], "real_public_harness_smoke");
    assert_eq!(tool["dataset_revision"], "run-all-revision-test");
    assert_eq!(tool["gold_visibility"], "repo_external");
    assert_eq!(tool["contamination_status"], "public_no_sealed");
    let questions_sha256 =
        sha256_hex(&fs::read(fixture.dataset.join("BFCL_v3_simple.json")).expect("read questions"));
    let possible_answer_sha256 = sha256_hex(
        &fs::read(fixture.dataset.join("possible_answer/BFCL_v3_simple.json"))
            .expect("read possible answers"),
    );
    assert_eq!(tool["questions_sha256"], questions_sha256);
    assert_eq!(tool["possible_answer_sha256"], possible_answer_sha256);
    assert_eq!(tool["dataset_pin_verified"], false);
    let predictions_sha256 = sha256_hex(&fs::read(&fixture.predictions).expect("read predictions"));
    assert_eq!(tool["predictions_sha256"], predictions_sha256);
    let selected: Vec<&str> = tool["selected_ids"]
        .as_array()
        .expect("selected ids")
        .iter()
        .map(|id| id.as_str().expect("id"))
        .collect();
    assert_eq!(selected.len(), 5);
    let mut sorted = selected.clone();
    sorted.sort();
    assert_eq!(selected, sorted, "selected ids are sorted");

    let records = ledger::read_records(&ledger_path).expect("ledger parses");
    assert_eq!(records.len(), 6);
    let suites: Vec<&str> = records.iter().map(|record| record.suite.as_str()).collect();
    assert_eq!(
        suites,
        ["toy", "real", "shared", "isolated", "selection", "tool"]
    );
    let record = records.last().expect("tool record");
    assert_eq!(record.category, Some(BfclCategory::Simple));
    assert_eq!(record.claim_grade, "C1");
    assert_eq!(record.decision, "ACCEPT");
    assert_eq!(record.claim_scope, "tool_call_correctness_only");
    assert_eq!(record.evidence_level, "real_public_harness_smoke");
    assert_eq!(
        record.dataset_revision.as_deref(),
        Some("run-all-revision-test")
    );
    assert_eq!(
        record.predictions_sha256.as_deref(),
        Some(predictions_sha256.as_str())
    );
    assert_eq!(
        record.questions_sha256.as_deref(),
        Some(questions_sha256.as_str())
    );
    assert_eq!(
        record.possible_answer_sha256.as_deref(),
        Some(possible_answer_sha256.as_str())
    );
    assert_eq!(record.dataset_pin_verified, Some(false));
    assert_eq!(record.dataset_sha256sums_verified, None);
    assert_eq!(record.selected_ids, selected);
    assert_eq!(
        record.measurement_id,
        ledger::tool_measurement_id(
            BfclCategory::Simple,
            record.dataset_revision.as_deref(),
            record
                .questions_sha256
                .as_deref()
                .expect("questions digest"),
            record
                .possible_answer_sha256
                .as_deref()
                .expect("possible-answer digest"),
            record.predictions_sha256.as_deref().expect("digest"),
            &record.selected_ids,
            &record.provenance,
        )
    );

    let history = run(&["--history", ledger_path.to_str().expect("path")]);
    assert!(history.status.success(), "stderr: {}", stderr(&history));
    let stdout = String::from_utf8_lossy(&history.stdout);
    assert!(stdout.contains("tool"), "history shows tool: {stdout}");
    assert!(
        stdout.contains(&record.measurement_id[..12]),
        "history shows measurement: {stdout}"
    );
}

#[test]
fn run_all_tool_empty_predictions_are_c0_not_not_run() {
    if !python3_available() {
        eprintln!("python3 not available; skipping run-all tool C0");
        return;
    }
    let fixture = write_fixture();
    let output = run(&[
        "--run-all",
        "--json",
        "--bfcl-data",
        fixture.dataset.to_str().expect("path"),
        "--tool-predictions",
        fixture.empty_predictions.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let summary = parse_stdout(&output);
    let tool = suite(&summary, "tool");
    assert_eq!(tool["status"], "run");
    assert_eq!(tool["case_count"], 5);
    assert_eq!(tool["claim_grade"], "C0");
    assert_eq!(tool["decision"], "REJECT");
}

#[test]
fn run_all_tool_requires_both_data_and_predictions() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    let predictions = temp.path().join("predictions.jsonl");
    let dataset = dataset.to_str().expect("path");
    let predictions = predictions.to_str().expect("path");

    for (args, needle) in [
        (
            vec!["--run-all", "--bfcl-data", dataset],
            "requires --tool-predictions",
        ),
        (
            vec!["--run-all", "--tool-predictions", predictions],
            "requires --bfcl-data",
        ),
        (
            vec!["--run-all", "--tool-sample", "5"],
            "requires --bfcl-data",
        ),
        (
            vec!["--run-all", "--tool-seed", "5"],
            "requires --bfcl-data",
        ),
        (
            vec![
                "--run-all",
                "--bfcl-data",
                dataset,
                "--tool-predictions",
                predictions,
                "--tool-sample",
                "0",
            ],
            "--tool-sample must be at least 1",
        ),
        (
            vec![
                "--run-all",
                "--bfcl-data",
                dataset,
                "--tool-predictions",
                predictions,
                "--tool-sample",
                "not-a-number",
            ],
            "non-negative integer",
        ),
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(
            stderr(&output).contains(needle),
            "args: {args:?}, stderr: {}",
            stderr(&output)
        );
    }
}

#[test]
fn run_all_tool_flags_remain_cli_conflicts() {
    let temp = TempDir::new().expect("tempdir");
    let ledger_path = temp.path().join("ledger.jsonl");
    let ledger_path = ledger_path.to_str().expect("path");
    let predictions = temp.path().join("predictions.jsonl");
    let predictions = predictions.to_str().expect("path");

    for args in [
        vec!["--run-all", "--candidate", "good"],
        vec!["--run-all", "--predictions", predictions],
        vec!["--run-all", "--sample", "5"],
        vec!["--tool-suite", "--run-all"],
        vec!["--compare", ledger_path, "--tool-predictions", predictions],
        vec!["--history", ledger_path, "--bfcl-data", "/tmp/nowhere"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
}
