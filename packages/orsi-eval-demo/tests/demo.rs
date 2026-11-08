use orsi_eval_demo::evaluator;
use orsi_eval_demo::fixtures;
use orsi_eval_demo::model::{ClaimGrade, Decision, EvalReport, Split, SplitSummary};

fn report(id: &str) -> EvalReport {
    let tasks = fixtures::tasks();
    let baseline = fixtures::baseline_skill();
    let candidate = fixtures::candidate(id);
    evaluator::evaluate(&baseline, &candidate, &tasks)
}

fn summary(report: &EvalReport, split: Split) -> &SplitSummary {
    report
        .splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

#[test]
fn baseline_is_2_of_3_gate_4_of_4_anchor_0_of_2_transfer() {
    let report = report("good");
    assert_eq!(summary(&report, Split::Gate).baseline_passed, 2);
    assert_eq!(summary(&report, Split::Gate).total, 3);
    assert_eq!(summary(&report, Split::Anchor).baseline_passed, 4);
    assert_eq!(summary(&report, Split::Anchor).total, 4);
    assert_eq!(summary(&report, Split::Transfer).baseline_passed, 0);
    assert_eq!(summary(&report, Split::Transfer).total, 2);
}

#[test]
fn good_candidate_reaches_c3() {
    let report = report("good");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 4);
    assert_eq!(summary(&report, Split::Transfer).candidate_passed, 2);
    assert_eq!(report.gate_gain, 1);
    assert!(report.anchor_retained);
    assert_eq!(report.transfer_gain, 2);
    assert_eq!(report.claim_grade, ClaimGrade::C3);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn gate_only_candidate_is_c2_not_c3() {
    let report = report("gate-only");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 4);
    assert_eq!(summary(&report, Split::Transfer).candidate_passed, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C2);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn harmful_candidate_is_rejected_for_anchor_regression() {
    let report = report("harmful");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).baseline_passed, 4);
    assert!(!report.anchor_retained);
    assert_eq!(report.claim_grade, ClaimGrade::Reject);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn placebo_candidate_earns_c0() {
    let report = report("placebo");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 2);
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn gate_only_run_is_c1_without_an_anchor_split() {
    let tasks: Vec<_> = fixtures::tasks()
        .into_iter()
        .filter(|task| task.split == Split::Gate)
        .collect();
    let baseline = fixtures::baseline_skill();
    let candidate = fixtures::candidate("good");
    let report = evaluator::evaluate(&baseline, &candidate, &tasks);
    assert_eq!(summary(&report, Split::Anchor).total, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn report_is_deterministic_and_serializable() {
    let first = serde_json::to_string(&report("good")).expect("serialize");
    let second = serde_json::to_string(&report("good")).expect("serialize");
    assert_eq!(first, second);
    assert!(first.contains("\"claim_grade\":\"C3\""));
    assert!(first.contains("\"decision\":\"ACCEPT\""));
}

#[test]
fn real_smoke_bigcodebench_case_is_c1() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| !output.status.success())
        .unwrap_or(true)
    {
        eprintln!("python3 not available; skipping real smoke");
        return;
    }
    let report = orsi_eval_demo::real_smoke::run(&fixtures::real_case()).expect("real smoke runs");
    assert!(!report.baseline.passed);
    assert!(report.candidate.passed);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}
