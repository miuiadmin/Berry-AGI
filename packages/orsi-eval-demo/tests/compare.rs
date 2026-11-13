//! `--compare` ledger comparison tests.

use std::process::{Command, Output};

use orsi_eval_demo::bfcl_pins::BfclCategory;
use orsi_eval_demo::compare::{
    self, CandidateStatus, CompareError, DeltaDirection, MIN_PREFIX_LEN, SCHEMA_VERSION,
};
use orsi_eval_demo::ledger::{
    self, LedgerCandidate, LedgerRecord, SCHEMA_VERSION as LEDGER_SCHEMA_VERSION,
};
use orsi_eval_demo::provenance::Provenance;

#[test]
fn compare_requires_the_same_measurement_id() {
    let from = record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]);
    let mut to = record("toy", "run-bbbb2222", 200, 12, "C2", "ACCEPT", &[]);
    to.measurement_id = "f".repeat(64);

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(
        !comparison.regression,
        "different measurements are not a regression"
    );
    assert_eq!(
        comparison.claim_grade.direction,
        DeltaDirection::NotComparable
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("measurement_id differs")),
        "reason names the measurement id: {:?}",
        comparison.not_comparable
    );
    assert_eq!(comparison.from_measurement_id, from.measurement_id);
    assert_eq!(comparison.to_measurement_id, to.measurement_id);
}

#[test]
fn compare_tool_same_measurement_c1_to_c0_is_a_regression() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0", "simple_1"],
    );
    let to = tool_record(
        "run-tool0002",
        200,
        5,
        "C0",
        "REJECT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0", "simple_1"],
    );

    let comparison = compare::compare_records(&from, &to).expect("tool records compare");
    assert!(comparison.comparable, "same measurement inputs");
    assert!(comparison.regression);
    assert!(
        comparison
            .regressions
            .iter()
            .any(|reason| reason.contains("suite claim_grade C1 -> C0")),
        "regression names the grade change: {:?}",
        comparison.regressions
    );
}

#[test]
fn compare_tool_different_predictions_is_not_comparable() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0", "simple_1"],
    );
    let to = tool_record(
        "run-tool0002",
        200,
        5,
        "C0",
        "REJECT",
        Some("rev-a"),
        &"b".repeat(64),
        &["simple_0", "simple_1"],
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(
        !comparison.regression,
        "different predictions are not a regression"
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("predictions_sha256 differs")),
        "reason names predictions: {:?}",
        comparison.not_comparable
    );
}

#[test]
fn compare_tool_different_revision_is_not_comparable() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0"],
    );
    let to = tool_record(
        "run-tool0002",
        200,
        5,
        "C0",
        "REJECT",
        Some("rev-b"),
        &"a".repeat(64),
        &["simple_0"],
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(!comparison.regression);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("dataset revision differs")),
        "reason names the revision: {:?}",
        comparison.not_comparable
    );
}

#[test]
fn compare_tool_different_selected_ids_is_not_comparable() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0", "simple_1"],
    );
    let to = tool_record(
        "run-tool0002",
        200,
        5,
        "C0",
        "REJECT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0", "simple_2"],
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(!comparison.regression);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("selected ids differ")),
        "reason names selected ids: {:?}",
        comparison.not_comparable
    );
}

#[test]
fn compare_tool_different_dataset_file_bytes_is_not_comparable() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0"],
    );
    let other_questions = with_tool_dataset(
        tool_record(
            "run-tool0002",
            200,
            5,
            "C1",
            "ACCEPT",
            Some("rev-a"),
            &"a".repeat(64),
            &["simple_0"],
        ),
        &"r".repeat(64),
        &"p".repeat(64),
    );
    let comparison =
        compare::compare_records(&from, &other_questions).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(
        !comparison.regression,
        "different question bytes are not a regression"
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("questions_sha256 differs")),
        "reason names the question digest: {:?}",
        comparison.not_comparable
    );

    let other_answers = with_tool_dataset(
        tool_record(
            "run-tool0003",
            300,
            5,
            "C1",
            "ACCEPT",
            Some("rev-a"),
            &"a".repeat(64),
            &["simple_0"],
        ),
        &"q".repeat(64),
        &"s".repeat(64),
    );
    let comparison = compare::compare_records(&from, &other_answers).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(!comparison.regression);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("possible_answer_sha256 differs")),
        "reason names the possible-answer digest: {:?}",
        comparison.not_comparable
    );

    // The same ids, predictions bytes and revision but different dataset
    // content must not share a measurement id.
    assert_ne!(from.measurement_id, other_questions.measurement_id);
    assert_ne!(from.measurement_id, other_answers.measurement_id);
}

#[test]
fn compare_tool_executor_version_is_not_comparable() {
    let from = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0"],
    );
    let mut other = provenance();
    other.orsi_version = "9.9.9".to_string();
    let to = with_tool_provenance(
        tool_record(
            "run-tool0002",
            200,
            5,
            "C0",
            "REJECT",
            Some("rev-a"),
            &"a".repeat(64),
            &["simple_0"],
        ),
        other,
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(!comparison.comparable);
    assert!(
        !comparison.regression,
        "an executor-version change is not a candidate regression"
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("measurement_id differs")),
        "reason names the measurement change: {:?}",
        comparison.not_comparable
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("orsi_version differs")),
        "reason names the executor change: {:?}",
        comparison.not_comparable
    );
}

#[test]
fn compare_tool_default_pairs_same_measurement_across_runs() {
    let first = tool_record(
        "run-tool0001",
        100,
        5,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0"],
    );
    let different_prediction = tool_record(
        "run-tool0002",
        200,
        5,
        "REJECT",
        "REJECT",
        Some("rev-a"),
        &"b".repeat(64),
        &["simple_0"],
    );
    let same_measurement = tool_record(
        "run-tool0003",
        300,
        5,
        "C0",
        "REJECT",
        Some("rev-a"),
        &"a".repeat(64),
        &["simple_0"],
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[first, different_prediction, same_measurement]);
    let comparisons = compare::load_and_compare(&path, None, None, None).expect("default compare");
    assert_eq!(comparisons.len(), 1);
    assert_eq!(comparisons[0].from_run_id, "run-tool0001");
    assert_eq!(comparisons[0].to_run_id, "run-tool0003");
    assert!(comparisons[0].comparable);
    assert!(comparisons[0].regression);
}

fn provenance() -> Provenance {
    Provenance {
        orsi_version: "0.1.0".to_string(),
        build_commit: "unknown".to_string(),
        target_os: "test".to_string(),
        target_arch: "test".to_string(),
        fixture_digest: "0".repeat(64),
        python_version: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn record(
    suite: &str,
    run_id: &str,
    created_at_unix: u64,
    case_count: usize,
    claim_grade: &str,
    decision: &str,
    candidates: &[(&str, &str, &str)],
) -> LedgerRecord {
    let provenance = provenance();
    let candidates: Vec<LedgerCandidate> = candidates
        .iter()
        .map(|(id, grade, decision)| LedgerCandidate {
            id: id.to_string(),
            grade: grade.to_string(),
            decision: decision.to_string(),
        })
        .collect();
    let measurement_id = ledger::suite_measurement_id(suite, case_count, &candidates, &provenance);
    LedgerRecord {
        schema_version: LEDGER_SCHEMA_VERSION.to_string(),
        run_id: run_id.to_string(),
        created_at_unix,
        suite: suite.to_string(),
        case_count,
        claim_grade: claim_grade.to_string(),
        decision: decision.to_string(),
        claim_scope: ledger::claim_scope_for_suite(suite).to_string(),
        evidence_level: ledger::evidence_level_for_suite(suite).to_string(),
        measurement_id,
        category: None,
        dataset_revision: None,
        questions_sha256: None,
        possible_answer_sha256: None,
        predictions_sha256: None,
        dataset_pin_verified: None,
        dataset_sha256sums_verified: None,
        selected_ids: Vec::new(),
        candidates,
        provenance,
        report_sha256: "0".repeat(64),
    }
}

#[allow(clippy::too_many_arguments)]
fn tool_record(
    run_id: &str,
    created_at_unix: u64,
    case_count: usize,
    claim_grade: &str,
    decision: &str,
    dataset_revision: Option<&str>,
    predictions_sha256: &str,
    selected_ids: &[&str],
) -> LedgerRecord {
    let selected_ids: Vec<String> = selected_ids.iter().map(|id| id.to_string()).collect();
    let questions_sha256 = "q".repeat(64);
    let possible_answer_sha256 = "p".repeat(64);
    let provenance = provenance();
    let measurement_id = ledger::tool_measurement_id(
        BfclCategory::Simple,
        dataset_revision,
        &questions_sha256,
        &possible_answer_sha256,
        predictions_sha256,
        &selected_ids,
        &provenance,
    );
    LedgerRecord {
        schema_version: LEDGER_SCHEMA_VERSION.to_string(),
        run_id: run_id.to_string(),
        created_at_unix,
        suite: "tool".to_string(),
        case_count,
        claim_grade: claim_grade.to_string(),
        decision: decision.to_string(),
        claim_scope: "tool_call_correctness_only".to_string(),
        evidence_level: "real_public_harness_smoke".to_string(),
        measurement_id,
        category: Some(BfclCategory::Simple),
        dataset_revision: dataset_revision.map(str::to_string),
        questions_sha256: Some(questions_sha256),
        possible_answer_sha256: Some(possible_answer_sha256),
        predictions_sha256: Some(predictions_sha256.to_string()),
        dataset_pin_verified: Some(false),
        dataset_sha256sums_verified: None,
        selected_ids,
        candidates: Vec::new(),
        provenance,
        report_sha256: "0".repeat(64),
    }
}

fn with_tool_dataset(
    mut record: LedgerRecord,
    questions_sha256: &str,
    possible_answer_sha256: &str,
) -> LedgerRecord {
    record.questions_sha256 = Some(questions_sha256.to_string());
    record.possible_answer_sha256 = Some(possible_answer_sha256.to_string());
    record.measurement_id = ledger::tool_measurement_id(
        record.tool_category(),
        record.dataset_revision.as_deref(),
        questions_sha256,
        possible_answer_sha256,
        record.predictions_sha256.as_deref().unwrap_or_default(),
        &record.selected_ids,
        &record.provenance,
    );
    record
}

fn with_tool_provenance(mut record: LedgerRecord, provenance: Provenance) -> LedgerRecord {
    record.measurement_id = ledger::tool_measurement_id(
        record.tool_category(),
        record.dataset_revision.as_deref(),
        record.questions_sha256.as_deref().unwrap_or_default(),
        record.possible_answer_sha256.as_deref().unwrap_or_default(),
        record.predictions_sha256.as_deref().unwrap_or_default(),
        &record.selected_ids,
        &provenance,
    );
    record.provenance = provenance;
    record
}

fn with_provenance(mut record: LedgerRecord, provenance: Provenance) -> LedgerRecord {
    record.measurement_id = ledger::suite_measurement_id(
        &record.suite,
        record.case_count,
        &record.candidates,
        &provenance,
    );
    record.provenance = provenance;
    record
}

fn write_ledger(dir: &tempfile::TempDir, records: &[LedgerRecord]) -> std::path::PathBuf {
    let path = dir.path().join("ledger.jsonl");
    ledger::append_records(&path, records).expect("append ledger records");
    path
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args(args)
        .output()
        .expect("run orsi-eval-demo")
}

fn cli_compare(path: &std::path::Path, extra: &[&str]) -> Output {
    let mut args = vec!["--compare", path.to_str().expect("utf-8 path")];
    args.extend_from_slice(extra);
    run_cli(&args)
}

#[test]
fn compare_same_suite_reports_grade_drop_as_regression() {
    let from = record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]);
    let to = record("toy", "run-bbbb2222", 200, 12, "C2", "ACCEPT", &[]);

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert_eq!(comparison.suite, "toy");
    assert_eq!(comparison.claim_grade.from, "C3");
    assert_eq!(comparison.claim_grade.to, "C2");
    assert_eq!(comparison.claim_grade.direction, DeltaDirection::Regressed);
    assert_eq!(comparison.decision.direction, DeltaDirection::Unchanged);
    assert_eq!(comparison.case_count.delta, 0);
    assert!(comparison.comparable, "same key and measured values");
    assert!(comparison.not_comparable.is_empty());
    assert!(comparison.regression, "a grade drop is a regression");
    assert_eq!(comparison.regressions.len(), 1);
    assert!(
        comparison.regressions[0].contains("C3 -> C2"),
        "regression reason names the grade change: {:?}",
        comparison.regressions
    );
}

#[test]
fn compare_same_suite_reports_improvement() {
    let from = record("toy", "run-aaaa1111", 100, 12, "C1", "ACCEPT", &[]);
    let to = record("toy", "run-bbbb2222", 200, 12, "C3", "ACCEPT", &[]);

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert_eq!(comparison.claim_grade.direction, DeltaDirection::Improved);
    assert!(comparison.comparable);
    assert!(!comparison.regression);
    assert!(comparison.regressions.is_empty());
}

#[test]
fn compare_candidate_added_removed() {
    let from = record(
        "selection",
        "run-aaaa1111",
        100,
        14,
        "C3",
        "ACCEPT",
        &[
            ("good", "C3", "ACCEPT"),
            ("old-only", "C1", "ACCEPT"),
            ("dropped", "C2", "ACCEPT"),
        ],
    );
    let to = record(
        "selection",
        "run-bbbb2222",
        200,
        14,
        "C3",
        "ACCEPT",
        &[
            ("good", "C3", "ACCEPT"),
            ("new-only", "C2", "ACCEPT"),
            ("dropped", "C1", "ACCEPT"),
        ],
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    let by_id = |id: &str| {
        comparison
            .candidates
            .iter()
            .find(|candidate| candidate.id == id)
            .unwrap_or_else(|| panic!("candidate {id} is missing"))
    };

    let good = by_id("good");
    assert_eq!(good.status, CandidateStatus::Retained);
    assert_eq!(good.from_grade.as_deref(), Some("C3"));
    assert_eq!(good.to_grade.as_deref(), Some("C3"));
    assert_eq!(
        good.grade.as_ref().expect("retained has grade").direction,
        DeltaDirection::Unchanged
    );

    let old = by_id("old-only");
    assert_eq!(old.status, CandidateStatus::Removed);
    assert_eq!(old.from_grade.as_deref(), Some("C1"));
    assert!(old.to_grade.is_none());
    assert!(old.grade.is_none());

    let new = by_id("new-only");
    assert_eq!(new.status, CandidateStatus::Added);
    assert!(new.from_grade.is_none());
    assert_eq!(new.to_grade.as_deref(), Some("C2"));
    assert!(new.grade.is_none());

    // The candidate set changed, so the measurement id differs and retained
    // candidate rows are shown without an improved/regressed direction.
    let dropped = by_id("dropped");
    assert_eq!(dropped.status, CandidateStatus::Retained);
    assert_eq!(
        dropped
            .grade
            .as_ref()
            .expect("retained has grade")
            .direction,
        DeltaDirection::NotComparable
    );
    assert!(!comparison.comparable, "the candidate set changed");
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("candidate set")),
        "reason lists the candidate set change: {:?}",
        comparison.not_comparable
    );
    assert!(
        !comparison.regression,
        "a different candidate set is not comparable, so it is not a regression"
    );
    assert!(comparison.regressions.is_empty());
}

#[test]
fn compare_retained_grade_drop_is_a_regression() {
    let from = record(
        "selection",
        "run-aaaa1111",
        100,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT"), ("dropped", "C2", "ACCEPT")],
    );
    let to = record(
        "selection",
        "run-bbbb2222",
        200,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT"), ("dropped", "C1", "ACCEPT")],
    );

    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert!(comparison.comparable, "same measurement inputs");
    let dropped = comparison
        .candidates
        .iter()
        .find(|candidate| candidate.id == "dropped")
        .expect("retained candidate");
    assert_eq!(
        dropped.grade.as_ref().expect("grade").direction,
        DeltaDirection::Regressed
    );
    assert!(comparison.regression);
    assert!(
        comparison
            .regressions
            .iter()
            .any(|reason| reason.contains("candidate dropped claim_grade C2 -> C1")),
        "candidate regression is listed: {:?}",
        comparison.regressions
    );
}

#[test]
fn compare_last_two_records_per_suite() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-toy0002", 200, 12, "C2", "ACCEPT", &[]),
            record("real", "run-real001", 100, 22, "C1", "ACCEPT", &[]),
            record("real", "run-real002", 200, 22, "C2", "ACCEPT", &[]),
            record("shared", "run-shared1", 100, 14, "C1", "ACCEPT", &[]),
        ],
    );

    let comparisons = compare::load_and_compare(&path, None, None, None).expect("compare last two");
    assert_eq!(
        comparisons.len(),
        2,
        "suites with fewer than two records are skipped"
    );
    assert_eq!(comparisons[0].suite, "toy", "first-appearance order");
    assert_eq!(comparisons[0].from_run_id, "run-toy0001");
    assert_eq!(comparisons[0].to_run_id, "run-toy0002");
    assert_eq!(
        comparisons[0].from_evidence_level,
        "synthetic_mechanism_demo"
    );
    assert_eq!(comparisons[0].to_evidence_level, "synthetic_mechanism_demo");
    assert!(comparisons[0].regression);
    assert_eq!(comparisons[1].suite, "real");
    assert_eq!(comparisons[1].from_run_id, "run-real001");
    assert_eq!(comparisons[1].to_run_id, "run-real002");
    assert_eq!(
        comparisons[1].claim_grade.direction,
        DeltaDirection::Improved
    );

    let toy = compare::load_and_compare(&path, Some("toy"), None, None).expect("suite filter");
    assert_eq!(toy.len(), 1);
    assert_eq!(toy[0].suite, "toy");

    // A ledger with exactly two toy records compares those two.
    let toy_only_dir = tempfile::tempdir().expect("temp dir");
    let toy_only_path = write_ledger(
        &toy_only_dir,
        &[
            record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-toy0002", 200, 12, "C2", "ACCEPT", &[]),
        ],
    );
    let toy_only =
        compare::load_and_compare(&toy_only_path, None, None, None).expect("two toy records");
    assert_eq!(toy_only.len(), 1);
    assert_eq!(toy_only[0].suite, "toy");
    assert_eq!(toy_only[0].from_run_id, "run-toy0001");
    assert_eq!(toy_only[0].to_run_id, "run-toy0002");
}

#[test]
fn compare_missing_from_to_errors() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-toy0002", 200, 12, "C2", "ACCEPT", &[]),
        ],
    );

    match compare::load_and_compare(&path, None, Some("run-toy0001"), None) {
        Err(error @ CompareError::FromWithoutTo) => assert_eq!(error.exit_code(), 2),
        other => panic!("expected FromWithoutTo, got {other:?}"),
    }
    match compare::load_and_compare(&path, None, None, Some("run-toy0002")) {
        Err(error @ CompareError::ToWithoutFrom) => assert_eq!(error.exit_code(), 2),
        other => panic!("expected ToWithoutFrom, got {other:?}"),
    }
    match compare::load_and_compare(&path, None, Some("run-nope"), Some("run-toy0002")) {
        Err(error @ CompareError::RecordNotFound { .. }) => assert_eq!(error.exit_code(), 1),
        other => panic!("expected RecordNotFound, got {other:?}"),
    }
    match compare::load_and_compare(&path, None, Some("run"), Some("run-toy0002")) {
        Err(error @ CompareError::PrefixTooShort { min, .. }) => {
            assert_eq!(min, MIN_PREFIX_LEN);
            assert_eq!(error.exit_code(), 2);
        }
        other => panic!("expected PrefixTooShort, got {other:?}"),
    }
}

#[test]
fn compare_ambiguous_prefix_errors() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-aaaa2222", 200, 12, "C2", "ACCEPT", &[]),
        ],
    );

    match compare::load_and_compare(&path, None, Some("run-aaaa"), Some("run-aaaa2222")) {
        Err(ref error @ CompareError::AmbiguousPrefix { ref matches, .. }) => {
            assert_eq!(matches.len(), 2);
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected AmbiguousPrefix, got {other:?}"),
    }

    let output = cli_compare(&path, &["--from", "run-aaaa", "--to", "run-aaaa2222"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ambiguous"), "stderr: {stderr}");
}

#[test]
fn compare_different_suite_errors() {
    let toy = record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]);
    let real = record("real", "run-real001", 200, 22, "C1", "ACCEPT", &[]);

    match compare::compare_records(&toy, &real) {
        Err(error @ CompareError::DifferentSuite { .. }) => assert_eq!(error.exit_code(), 1),
        other => panic!("expected DifferentSuite, got {other:?}"),
    }

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[toy, real]);
    match compare::load_and_compare(&path, None, Some("run-toy0001"), Some("run-real001")) {
        Err(error @ CompareError::DifferentSuite { .. }) => assert_eq!(error.exit_code(), 1),
        other => panic!("expected DifferentSuite from load_and_compare, got {other:?}"),
    }

    let output = cli_compare(&path, &["--from", "run-toy0001", "--to", "run-real001"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("different suites are not comparable"),
        "stderr: {stderr}"
    );

    match compare::load_and_compare(&path, Some("toy"), Some("run-real001"), Some("run-real001")) {
        Err(error @ CompareError::SuiteFilterMismatch { .. }) => assert_eq!(error.exit_code(), 2),
        other => panic!("expected SuiteFilterMismatch, got {other:?}"),
    }
}

#[test]
fn compare_json_shape() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record(
                "toy",
                "run-aaaa1111",
                100,
                12,
                "C3",
                "ACCEPT",
                &[("good", "C3", "ACCEPT"), ("old", "C1", "ACCEPT")],
            ),
            record(
                "toy",
                "run-bbbb2222",
                200,
                12,
                "C2",
                "REJECT",
                &[("good", "C2", "REJECT"), ("new", "C0", "REJECT")],
            ),
        ],
    );

    let output = cli_compare(&path, &["--json"]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("--compare --json is an object");
    assert_eq!(value["schema_version"], SCHEMA_VERSION);
    let comparisons = value["comparisons"]
        .as_array()
        .expect("comparisons is an array");
    assert_eq!(comparisons.len(), 1);
    let row = &comparisons[0];
    assert_eq!(row["suite"], "toy");
    assert_eq!(row["from_run_id"], "run-aaaa1111");
    assert_eq!(row["to_run_id"], "run-bbbb2222");
    assert_eq!(row["from_created_at_unix"], 100);
    assert_eq!(row["to_created_at_unix"], 200);
    assert_eq!(row["case_count"]["from"], 12);
    assert_eq!(row["case_count"]["to"], 12);
    assert_eq!(row["case_count"]["delta"], 0);
    assert_eq!(row["claim_grade"]["from"], "C3");
    assert_eq!(row["claim_grade"]["to"], "C2");
    assert_eq!(
        row["claim_grade"]["direction"], "not_comparable",
        "the candidate set changed, so the suite-level strongest grade is not comparable"
    );
    assert_eq!(row["decision"]["from"], "ACCEPT");
    assert_eq!(row["decision"]["to"], "REJECT");
    assert_eq!(row["decision"]["direction"], "not_comparable");
    assert_eq!(row["comparable"], false);
    assert!(
        row["not_comparable"]
            .as_array()
            .expect("not_comparable array")
            .iter()
            .any(|reason| reason.as_str().unwrap_or("").contains("candidate set")),
        "the JSON carries the not-comparable reason: {row}"
    );
    assert_eq!(row["regression"], false);
    assert!(row["regressions"].is_array());
    assert_eq!(row["provenance"]["from_fixture_digest"], "0".repeat(64));
    assert_eq!(row["provenance"]["from_orsi_version"], "0.1.0");
    assert!(row["provenance"]["warnings"].is_array());
    let candidates = row["candidates"].as_array().expect("candidates array");
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0]["id"], "good");
    assert_eq!(candidates[0]["status"], "retained");
    assert_eq!(candidates[0]["from_grade"], "C3");
    assert_eq!(candidates[0]["to_grade"], "C2");
    assert_eq!(candidates[0]["grade"]["direction"], "not_comparable");
    assert_eq!(candidates[1]["id"], "old");
    assert_eq!(candidates[1]["status"], "removed");
    assert_eq!(candidates[1]["from_grade"], "C1");
    assert!(candidates[1]["to_grade"].is_null());
    assert_eq!(candidates[2]["id"], "new");
    assert_eq!(candidates[2]["status"], "added");
    assert_eq!(candidates[2]["to_grade"], "C0");
}

#[test]
fn compare_fail_on_regression_exits_one() {
    let dir = tempfile::tempdir().expect("temp dir");
    let regression_path = write_ledger(
        &dir,
        &[
            record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-bbbb2222", 200, 12, "C2", "ACCEPT", &[]),
        ],
    );

    let default = cli_compare(&regression_path, &[]);
    assert_eq!(
        default.status.code(),
        Some(0),
        "a regression is reported but exits 0 by default"
    );
    let stdout = String::from_utf8_lossy(&default.stdout);
    for header in [
        "suite",
        "from",
        "to",
        "cases",
        "grade change",
        "decision change",
        "regressions",
    ] {
        assert!(stdout.contains(header), "table header {header:?}: {stdout}");
    }
    assert!(
        stdout.contains("C3 -> C2 (regressed)"),
        "table row: {stdout}"
    );

    let failing = cli_compare(&regression_path, &["--fail-on-regression"]);
    assert_eq!(failing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&failing.stdout).contains("C3 -> C2 (regressed)"),
        "the table is still printed before the policy exit"
    );

    let improvement_dir = tempfile::tempdir().expect("temp dir");
    let improvement_path = write_ledger(
        &improvement_dir,
        &[
            record("toy", "run-cccc1111", 100, 12, "C1", "ACCEPT", &[]),
            record("toy", "run-dddd2222", 200, 12, "C3", "ACCEPT", &[]),
        ],
    );
    let improvement = cli_compare(&improvement_path, &["--fail-on-regression"]);
    assert_eq!(improvement.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&improvement.stdout).contains("C1 -> C3 (improved)"),
        "stdout: {}",
        String::from_utf8_lossy(&improvement.stdout)
    );

    // REJECT is the special worst outcome: recovering from it is an
    // improvement, and falling into it is a regression.
    let reject_dir = tempfile::tempdir().expect("temp dir");
    let reject_path = write_ledger(
        &reject_dir,
        &[
            record("toy", "run-eeee1111", 100, 12, "REJECT", "REJECT", &[]),
            record("toy", "run-eeee2222", 200, 12, "C0", "ACCEPT", &[]),
        ],
    );
    let recovered = cli_compare(&reject_path, &["--fail-on-regression"]);
    assert_eq!(recovered.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&recovered.stdout).contains("REJECT -> C0 (improved)"),
        "stdout: {}",
        String::from_utf8_lossy(&recovered.stdout)
    );
}

#[test]
fn compare_unscored_is_not_measured() {
    let cases = [
        ("C3", "ACCEPT", "UNSCORED", "UNSCORED"),
        ("REJECT", "REJECT", "UNSCORED", "UNSCORED"),
        ("UNSCORED", "UNSCORED", "C3", "ACCEPT"),
    ];
    for (from_grade, from_decision, to_grade, to_decision) in cases {
        let from = record(
            "toy",
            "run-aaaa1111",
            100,
            12,
            from_grade,
            from_decision,
            &[],
        );
        let to = record("toy", "run-bbbb2222", 200, 12, to_grade, to_decision, &[]);
        let comparison = compare::compare_records(&from, &to).expect("same suite compares");
        assert_eq!(
            comparison.claim_grade.direction,
            DeltaDirection::NotMeasured,
            "{from_grade} -> {to_grade} must not be ranked"
        );
        assert_eq!(
            comparison.decision.direction,
            DeltaDirection::NotMeasured,
            "{from_decision} -> {to_decision} must not be ranked"
        );
        assert!(!comparison.regression, "UNSCORED is not a regression");
        assert!(
            !comparison.comparable,
            "UNSCORED makes the pair not comparable"
        );
        assert!(
            comparison
                .not_comparable
                .iter()
                .any(|reason| reason.contains("UNSCORED")),
            "reason names UNSCORED: {:?}",
            comparison.not_comparable
        );
    }

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-bbbb2222", 200, 12, "UNSCORED", "UNSCORED", &[]),
        ],
    );

    let plain = cli_compare(&path, &[]);
    assert_eq!(plain.status.code(), Some(0), "reporting is not a failure");
    let stdout = String::from_utf8_lossy(&plain.stdout);
    assert!(
        stdout.contains("C3 -> UNSCORED (not_measured)"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("not comparable"), "stdout: {stdout}");

    let failing = cli_compare(&path, &["--fail-on-regression"]);
    assert_eq!(
        failing.status.code(),
        Some(1),
        "not measured must fail closed instead of reporting regression-free"
    );
    assert!(
        String::from_utf8_lossy(&failing.stderr).contains("not comparable"),
        "stderr: {}",
        String::from_utf8_lossy(&failing.stderr)
    );
}

#[test]
fn compare_unknown_grade_on_added_removed_errors() {
    let removed = record(
        "selection",
        "run-aaaa1111",
        100,
        14,
        "C3",
        "ACCEPT",
        &[("old", "C9", "ACCEPT")],
    );
    let empty = record("selection", "run-bbbb2222", 200, 14, "C3", "ACCEPT", &[]);
    match compare::compare_records(&removed, &empty) {
        Err(ref error @ CompareError::UnknownGrade { ref value, .. }) => {
            assert_eq!(value, "C9");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownGrade for a removed candidate, got {other:?}"),
    }

    let added = record(
        "selection",
        "run-dddd3333",
        400,
        14,
        "C3",
        "ACCEPT",
        &[("new", "BOGUS", "ACCEPT")],
    );
    match compare::compare_records(&empty, &added) {
        Err(ref error @ CompareError::UnknownGrade { ref value, .. }) => {
            assert_eq!(value, "BOGUS");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownGrade for an added candidate, got {other:?}"),
    }

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[removed, empty]);
    let output = cli_compare(&path, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown claim_grade"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn compare_case_count_mismatch_is_not_comparable() {
    // `--real` (1 case) and `--real-suite` (22 cases) share the `real` label.
    let from = record("real", "run-real001", 100, 1, "C1", "ACCEPT", &[]);
    let to = record("real", "run-real002", 200, 22, "C1", "ACCEPT", &[]);
    let comparison = compare::compare_records(&from, &to).expect("same suite compares");
    assert_eq!(comparison.case_count.from, 1);
    assert_eq!(comparison.case_count.to, 22);
    assert_eq!(comparison.case_count.delta, 21);
    assert!(
        !comparison.comparable,
        "a different case set is not comparable"
    );
    assert!(!comparison.regression);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("case_count differs")),
        "reason lists the case count: {:?}",
        comparison.not_comparable
    );
    assert_eq!(
        comparison.claim_grade.direction,
        DeltaDirection::Unchanged,
        "equal values stay unchanged even when the records are not comparable"
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[from, to]);
    let plain = cli_compare(&path, &[]);
    assert_eq!(plain.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&plain.stdout);
    assert!(
        stdout.contains("1 -> 22"),
        "human output shows cases: {stdout}"
    );
    assert!(
        stdout.contains("case_count differs"),
        "human output shows the reason: {stdout}"
    );

    let failing = cli_compare(&path, &["--fail-on-regression"]);
    assert_eq!(
        failing.status.code(),
        Some(1),
        "a not-comparable pair must fail closed"
    );
}

#[test]
fn compare_candidate_subset_is_not_comparable() {
    let full = record(
        "toy",
        "run-full0001",
        100,
        12,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT"), ("harmful", "REJECT", "REJECT")],
    );
    let subset = record(
        "toy",
        "run-sub00002",
        200,
        12,
        "REJECT",
        "REJECT",
        &[("harmful", "REJECT", "REJECT")],
    );

    let comparison = compare::compare_records(&full, &subset).expect("same suite compares");
    assert!(
        !comparison.comparable,
        "a candidate subset run is not comparable"
    );
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("candidate set differs")),
        "reason lists the candidate set: {:?}",
        comparison.not_comparable
    );
    assert!(
        !comparison.regression,
        "the suite-level strongest-grade change is caused by the filtered candidate set, not a regression"
    );
    assert_eq!(
        comparison.claim_grade.direction,
        DeltaDirection::NotComparable
    );
    let retained = comparison
        .candidates
        .iter()
        .find(|candidate| candidate.id == "harmful")
        .expect("retained candidate");
    assert_eq!(retained.status, CandidateStatus::Retained);
    assert_eq!(
        retained.grade.as_ref().expect("grade").direction,
        DeltaDirection::Unchanged,
        "retained candidates are still compared when the case key matches"
    );

    // Default mode with only a full run and a subset run has no same-key pair;
    // it must report the last two as not comparable instead of misclassifying the
    // candidate-set change as a regression.
    let only_two_dir = tempfile::tempdir().expect("temp dir");
    let only_two_path = write_ledger(&only_two_dir, &[full.clone(), subset.clone()]);
    let fallback =
        compare::load_and_compare(&only_two_path, None, None, None).expect("fallback comparison");
    assert_eq!(fallback.len(), 1);
    assert!(!fallback[0].comparable);
    assert!(!fallback[0].regression);
    assert!(
        fallback[0]
            .not_comparable
            .iter()
            .any(|reason| reason.contains("candidate set differs")),
        "fallback explains the candidate set: {:?}",
        fallback[0].not_comparable
    );
    let failing = cli_compare(&only_two_path, &["--fail-on-regression"]);
    assert_eq!(
        failing.status.code(),
        Some(1),
        "a fallback not-comparable pair must fail closed"
    );

    // Default mode pairs the latest record with the latest earlier record
    // that has the same comparability key: the two full runs, not the subset.
    let full_again = record(
        "toy",
        "run-full0003",
        300,
        12,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT"), ("harmful", "REJECT", "REJECT")],
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[full, subset, full_again]);
    let comparisons = compare::load_and_compare(&path, None, None, None).expect("default compare");
    assert_eq!(comparisons.len(), 1);
    assert_eq!(comparisons[0].from_run_id, "run-full0001");
    assert_eq!(comparisons[0].to_run_id, "run-full0003");
    assert!(comparisons[0].comparable);
    assert!(!comparisons[0].regression);

    let failing = cli_compare(&path, &["--fail-on-regression"]);
    assert_eq!(
        failing.status.code(),
        Some(0),
        "comparing the two full runs has no regression"
    );
}

#[test]
fn compare_from_to_order_and_self_errors() {
    let early = record("toy", "run-early001", 100, 12, "C3", "ACCEPT", &[]);
    let late = record("toy", "run-late0002", 200, 12, "C0", "REJECT", &[]);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[early, late]);

    let forward = compare::load_and_compare(&path, None, Some("run-early"), Some("run-late"))
        .expect("forward");
    assert_eq!(forward.len(), 1);
    assert!(forward[0].regression);

    match compare::load_and_compare(&path, None, Some("run-late"), Some("run-early")) {
        Err(error @ CompareError::FromAfterTo { .. }) => assert_eq!(error.exit_code(), 2),
        other => panic!("expected FromAfterTo, got {other:?}"),
    }
    match compare::load_and_compare(&path, None, Some("run-early"), Some("run-early")) {
        Err(error @ CompareError::SameRecord { .. }) => assert_eq!(error.exit_code(), 2),
        other => panic!("expected SameRecord, got {other:?}"),
    }

    let output = cli_compare(&path, &["--from", "run-late", "--to", "run-early"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("earlier record"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = cli_compare(&path, &["--from", "run-early", "--to", "run-early"]);
    assert_eq!(output.status.code(), Some(2));

    // File order says early -> late, but timestamps say early is newer.
    let reversed_dir = tempfile::tempdir().expect("temp dir");
    let reversed_time = write_ledger(
        &reversed_dir,
        &[
            record("toy", "run-time0001", 200, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-time0002", 100, 12, "C0", "REJECT", &[]),
        ],
    );
    match compare::load_and_compare(
        &reversed_time,
        None,
        Some("run-time0001"),
        Some("run-time0002"),
    ) {
        Err(error @ CompareError::TimestampOrderReversed { .. }) => {
            assert_eq!(error.exit_code(), 2);
        }
        other => panic!("expected TimestampOrderReversed, got {other:?}"),
    }
}

#[test]
fn compare_suite_filter_checks_both_records() {
    let toy = record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]);
    let real = record("real", "run-real001", 200, 22, "C1", "ACCEPT", &[]);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[toy, real]);

    match compare::load_and_compare(&path, Some("toy"), Some("run-toy0001"), Some("run-real001")) {
        Err(
            ref error @ CompareError::SuiteFilterMismatch {
                ref record_suite, ..
            },
        ) => {
            assert_eq!(record_suite, "real");
            assert_eq!(error.exit_code(), 2);
        }
        other => panic!("expected SuiteFilterMismatch for the --to record, got {other:?}"),
    }

    let output = cli_compare(
        &path,
        &[
            "--suite",
            "toy",
            "--from",
            "run-toy0001",
            "--to",
            "run-real001",
        ],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--suite"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn compare_duplicate_run_id_errors() {
    let first = record("toy", "run-dup00001", 100, 12, "C3", "ACCEPT", &[]);
    let second = record("toy", "run-dup00001", 200, 12, "C2", "ACCEPT", &[]);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[first, second]);

    match compare::load_and_compare(&path, None, None, None) {
        Err(error @ CompareError::DuplicateRunId { count, .. }) => {
            assert_eq!(count, 2);
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected DuplicateRunId, got {other:?}"),
    }

    let output = cli_compare(&path, &[]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("appears 2 times"), "stderr: {stderr}");
}

#[test]
fn compare_provenance_mismatch_is_not_comparable() {
    let base = record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]);

    let mut other = provenance();
    other.fixture_digest = "1".repeat(64);
    let fixture_changed = with_provenance(
        record("toy", "run-bbbb2222", 200, 12, "C3", "ACCEPT", &[]),
        other,
    );
    let comparison = compare::compare_records(&base, &fixture_changed).expect("same suite");
    assert!(!comparison.comparable);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("fixture_digest")),
        "reason lists the fixture digest: {:?}",
        comparison.not_comparable
    );
    assert!(!comparison.regression);

    let mut other = provenance();
    other.orsi_version = "9.9.9".to_string();
    let version_changed = with_provenance(
        record("toy", "run-cccc3333", 300, 12, "C3", "ACCEPT", &[]),
        other,
    );
    let comparison = compare::compare_records(&base, &version_changed).expect("same suite");
    assert!(!comparison.comparable);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("orsi_version")),
        "reason lists the tool version: {:?}",
        comparison.not_comparable
    );

    // build_commit is an unverified declaration, so a difference is a warning,
    // not a hard comparability failure.
    let mut other = provenance();
    other.build_commit = "abc123".to_string();
    let build_changed = with_provenance(
        record("toy", "run-dddd4444", 400, 12, "C3", "ACCEPT", &[]),
        other,
    );
    let comparison = compare::compare_records(&base, &build_changed).expect("same suite");
    assert!(comparison.comparable);
    assert!(
        comparison
            .provenance
            .warnings
            .iter()
            .any(|warning| warning.contains("build_commit")),
        "warning lists build_commit: {:?}",
        comparison.provenance.warnings
    );
}

#[test]
fn compare_python_environment_differences_are_not_comparable_for_python_suites() {
    let mut base = provenance();
    base.python_version = Some("Python 3.11.0".to_string());

    let from = with_provenance(
        record("real", "run-real001", 100, 22, "C1", "ACCEPT", &[]),
        base.clone(),
    );
    let mut other_python = base.clone();
    other_python.python_version = Some("Python 3.12.1".to_string());
    let python_changed = with_provenance(
        record("real", "run-real002", 200, 22, "C1", "ACCEPT", &[]),
        other_python,
    );
    let comparison = compare::compare_records(&from, &python_changed).expect("same suite");
    assert!(
        !comparison.comparable,
        "a known different Python interpreter is not comparable"
    );
    assert!(!comparison.regression);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("python_version differs")),
        "reason names the interpreter: {:?}",
        comparison.not_comparable
    );
    assert!(
        !comparison
            .provenance
            .warnings
            .iter()
            .any(|warning| warning.contains("python_version")),
        "a hard environment key is not duplicated as a warning: {:?}",
        comparison.provenance.warnings
    );

    let mut other_target = base.clone();
    other_target.target_os = "other-os".to_string();
    let target_changed = with_provenance(
        record("real", "run-real003", 300, 22, "C1", "ACCEPT", &[]),
        other_target,
    );
    let comparison = compare::compare_records(&from, &target_changed).expect("same suite");
    assert!(!comparison.comparable);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("target differs")),
        "reason names the target: {:?}",
        comparison.not_comparable
    );

    // A missing probe is not a hard difference; it stays a warning.
    let missing = with_provenance(
        record("real", "run-real004", 400, 22, "C1", "ACCEPT", &[]),
        {
            let mut value = provenance();
            value.python_version = Some("Python 3.12.1".to_string());
            value
        },
    );
    let no_probe = record("real", "run-real005", 500, 22, "C1", "ACCEPT", &[]);
    let comparison = compare::compare_records(&no_probe, &missing).expect("same suite");
    assert!(
        comparison.comparable,
        "a missing Python probe must not hard-fail comparability"
    );
    assert!(
        comparison
            .provenance
            .warnings
            .iter()
            .any(|warning| warning.contains("python_version")),
        "a missing probe is still warned: {:?}",
        comparison.provenance.warnings
    );

    // The toy suite is pure Rust: even a known interpreter difference stays a
    // warning.
    let toy_from = with_provenance(
        record("toy", "run-toy0001", 100, 12, "C3", "ACCEPT", &[]),
        base.clone(),
    );
    let toy_to = with_provenance(
        record("toy", "run-toy0002", 200, 12, "C3", "ACCEPT", &[]),
        {
            let mut value = base.clone();
            value.python_version = Some("Python 3.12.1".to_string());
            value
        },
    );
    let comparison = compare::compare_records(&toy_from, &toy_to).expect("same suite");
    assert!(comparison.comparable);
    assert!(
        comparison
            .provenance
            .warnings
            .iter()
            .any(|warning| warning.contains("python_version")),
        "toy keeps the interpreter difference as a warning: {:?}",
        comparison.provenance.warnings
    );
}

#[test]
fn compare_default_pair_skips_a_different_python_environment() {
    let mut base = provenance();
    base.python_version = Some("Python 3.11.0".to_string());
    let mut other = base.clone();
    other.python_version = Some("Python 3.12.1".to_string());

    let first = with_provenance(
        record("real", "run-real001", 100, 22, "C1", "ACCEPT", &[]),
        base.clone(),
    );
    let second = with_provenance(
        record("real", "run-real002", 200, 22, "C1", "ACCEPT", &[]),
        other.clone(),
    );
    let third = with_provenance(
        record("real", "run-real003", 300, 22, "C0", "REJECT", &[]),
        other,
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[first, second, third]);
    let comparisons = compare::load_and_compare(&path, None, None, None).expect("default compare");
    assert_eq!(comparisons.len(), 1);
    assert_eq!(
        comparisons[0].from_run_id, "run-real002",
        "the latest earlier record with the same environment is selected"
    );
    assert_eq!(comparisons[0].to_run_id, "run-real003");
    assert!(comparisons[0].comparable);
}

#[test]
fn compare_decision_only_change_labels_decision() {
    let from = record(
        "toy",
        "run-aaaa1111",
        100,
        12,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT")],
    );
    let to = record(
        "toy",
        "run-bbbb2222",
        200,
        12,
        "C3",
        "ACCEPT",
        &[("good", "C3", "REJECT")],
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[from, to]);

    let comparisons = compare::load_and_compare(&path, None, None, None).expect("default compare");
    let comparison = &comparisons[0];
    assert!(comparison.comparable);
    let good = comparison
        .candidates
        .iter()
        .find(|candidate| candidate.id == "good")
        .expect("retained candidate");
    assert_eq!(
        good.grade.as_ref().expect("grade").direction,
        DeltaDirection::Unchanged
    );
    assert_eq!(
        good.decision.as_ref().expect("decision").direction,
        DeltaDirection::Regressed
    );
    assert!(comparison.regression);
    assert!(
        comparison
            .regressions
            .iter()
            .any(|reason| reason.contains("candidate good decision ACCEPT -> REJECT")),
        "regression lists the decision: {:?}",
        comparison.regressions
    );

    let output = cli_compare(&path, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            "candidate good: C3/ACCEPT -> C3/REJECT (grade: unchanged, decision: regressed)"
        ),
        "candidate row shows both axes: {stdout}"
    );
}

#[test]
fn compare_suite_time_order_violation_errors() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-time0001", 200, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-time0002", 100, 12, "C2", "ACCEPT", &[]),
        ],
    );

    match compare::load_and_compare(&path, None, None, None) {
        Err(error @ CompareError::NonMonotonicSuiteTime { .. }) => {
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected NonMonotonicSuiteTime, got {other:?}"),
    }

    match compare::load_and_compare(&path, Some("toy"), None, None) {
        Err(error @ CompareError::NonMonotonicSuiteTime { .. }) => {
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected NonMonotonicSuiteTime with --suite, got {other:?}"),
    }

    let output = cli_compare(&path, &[]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not time order"), "stderr: {stderr}");
}

#[test]
fn compare_cli_missing_value_exits_two() {
    let output = run_cli(&["--compare"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--compare requires a file path"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    for flag in ["--suite", "--from", "--to"] {
        let output = run_cli(&["--compare", "/tmp/ledger.jsonl", flag]);
        assert_eq!(output.status.code(), Some(2), "{flag} without a value");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("requires a value"),
            "stderr for {flag}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn compare_cli_rejects_suite_modes_and_writer_flags() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(
        &dir,
        &[
            record("toy", "run-aaaa1111", 100, 12, "C3", "ACCEPT", &[]),
            record("toy", "run-bbbb2222", 200, 12, "C2", "ACCEPT", &[]),
        ],
    );
    let path_str = path.to_str().expect("utf-8 path");

    for flag in [
        "--isolated-suite",
        "--run-all",
        "--ledger",
        "--history",
        "--out",
    ] {
        let output = run_cli(&["--compare", path_str, flag, path_str]);
        assert_eq!(output.status.code(), Some(2), "conflict with {flag}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains(&format!("--compare cannot be combined with {flag}")),
            "stderr for {flag}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let output = run_cli(&["--suite", "toy"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("require --compare"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = run_cli(&["--fail-on-regression"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn compare_ledger_parse_failure_exits_one() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("broken.jsonl");
    std::fs::write(&path, b"not json\n").expect("write broken ledger");

    let output = cli_compare(&path, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("line 1"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn compare_unknown_grade_on_retained_and_suite_errors() {
    let from = record(
        "selection",
        "run-aaaa1111",
        100,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT")],
    );
    let retained = record(
        "selection",
        "run-bbbb2222",
        200,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C9", "ACCEPT")],
    );
    match compare::compare_records(&from, &retained) {
        Err(ref error @ CompareError::UnknownGrade { ref value, .. }) => {
            assert_eq!(value, "C9");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownGrade for a retained candidate, got {other:?}"),
    }

    let suite = record("selection", "run-cccc3333", 300, 14, "C9", "ACCEPT", &[]);
    match compare::compare_records(&from, &suite) {
        Err(ref error @ CompareError::UnknownGrade { ref value, .. }) => {
            assert_eq!(value, "C9");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownGrade for a suite grade, got {other:?}"),
    }
}

#[test]
fn compare_not_run_decision_is_rejected() {
    // The grade axis already rejects NOT_RUN; the decision axis must reject it
    // too so a hand-edited `C0`/`NOT_RUN` row is never treated as measured.
    let from = record("toy", "run-aaaa1111", 100, 12, "C0", "NOT_RUN", &[]);
    let to = record("toy", "run-bbbb2222", 200, 12, "C0", "ACCEPT", &[]);
    match compare::compare_records(&from, &to) {
        Err(ref error @ CompareError::UnknownDecision { ref value, .. }) => {
            assert_eq!(value, "NOT_RUN");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownDecision for the suite decision, got {other:?}"),
    }

    // Added and removed candidates validate the decision axis as well.
    let removed = record(
        "selection",
        "run-cccc3333",
        300,
        14,
        "C3",
        "ACCEPT",
        &[("old", "C0", "NOT_RUN")],
    );
    let empty = record("selection", "run-dddd4444", 400, 14, "C3", "ACCEPT", &[]);
    match compare::compare_records(&removed, &empty) {
        Err(ref error @ CompareError::UnknownDecision { ref value, .. }) => {
            assert_eq!(value, "NOT_RUN");
            assert_eq!(error.exit_code(), 1);
        }
        other => panic!("expected UnknownDecision for a removed candidate, got {other:?}"),
    }
    match compare::compare_records(&empty, &removed) {
        Err(CompareError::UnknownDecision { .. }) => {}
        other => panic!("expected UnknownDecision for an added candidate, got {other:?}"),
    }

    // Retained candidates go through decision_delta, which validates too.
    let retained = record(
        "selection",
        "run-eeee5555",
        500,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C3", "NOT_RUN")],
    );
    let good = record(
        "selection",
        "run-ffff6666",
        600,
        14,
        "C3",
        "ACCEPT",
        &[("good", "C3", "ACCEPT")],
    );
    match compare::compare_records(&good, &retained) {
        Err(CompareError::UnknownDecision { .. }) => {}
        other => panic!("expected UnknownDecision for a retained candidate, got {other:?}"),
    }

    // A hand-written ledger row with decision=NOT_RUN exits 1 from the CLI.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_ledger(&dir, &[from, to]);
    let output = cli_compare(&path, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown decision"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn compare_usage_errors_precede_ledger_read_errors() {
    let missing = std::path::Path::new("/definitely/not-a-ledger.jsonl");
    match compare::load_and_compare(missing, None, Some("run-aaaa"), None) {
        Err(CompareError::FromWithoutTo) => {}
        other => panic!("expected FromWithoutTo before ledger read, got {other:?}"),
    }
    match compare::load_and_compare(missing, None, Some("run"), Some("run-bbbb")) {
        Err(CompareError::PrefixTooShort { flag, .. }) => assert_eq!(flag, "--from"),
        other => panic!("expected PrefixTooShort before ledger read, got {other:?}"),
    }
}

#[test]
fn tool_records_with_parallel_category_are_not_comparable_to_simple() {
    let predictions = "a".repeat(64);
    let from = tool_record(
        "run-aaaa1111",
        100,
        2,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &predictions,
        &["tool_0", "tool_1"],
    );
    let mut to = tool_record(
        "run-bbbb2222",
        200,
        2,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &predictions,
        &["tool_0", "tool_1"],
    );
    to.category = Some(BfclCategory::Parallel);
    to.measurement_id = ledger::tool_measurement_id(
        BfclCategory::Parallel,
        to.dataset_revision.as_deref(),
        &"q".repeat(64),
        &"p".repeat(64),
        &predictions,
        &to.selected_ids,
        &to.provenance,
    );
    assert_ne!(from.measurement_id, to.measurement_id);
    let comparison = compare::compare_records(&from, &to).expect("tool records compare");
    assert!(!comparison.comparable);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("bfcl category differs (simple -> parallel)")),
        "parallel category difference must be named: {:?}",
        comparison.not_comparable
    );
}

#[test]
fn tool_records_with_different_bfcl_categories_are_not_comparable() {
    let predictions = "a".repeat(64);
    let from = tool_record(
        "run-aaaa1111",
        100,
        2,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &predictions,
        &["tool_0", "tool_1"],
    );
    let mut to = tool_record(
        "run-bbbb2222",
        200,
        2,
        "C1",
        "ACCEPT",
        Some("rev-a"),
        &predictions,
        &["tool_0", "tool_1"],
    );
    to.category = Some(BfclCategory::Multiple);
    to.measurement_id = ledger::tool_measurement_id(
        BfclCategory::Multiple,
        to.dataset_revision.as_deref(),
        &"q".repeat(64),
        &"p".repeat(64),
        &predictions,
        &to.selected_ids,
        &to.provenance,
    );
    assert_ne!(from.measurement_id, to.measurement_id);
    let comparison = compare::compare_records(&from, &to).expect("tool records compare");
    assert!(!comparison.comparable);
    assert!(
        comparison
            .not_comparable
            .iter()
            .any(|reason| reason.contains("bfcl category differs (simple -> multiple)")),
        "category difference must be named: {:?}",
        comparison.not_comparable
    );
}
