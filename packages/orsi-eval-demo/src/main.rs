//! CLI for the RES-0 demo. No model, no network, no persistence.

use orsi_eval_demo::evaluator;
use orsi_eval_demo::fixtures;
use orsi_eval_demo::model::{EvalReport, Split, SplitSummary};
use orsi_eval_demo::real_smoke;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|arg| arg == "--json");
    if args.iter().any(|arg| arg == "--real") {
        run_real(json);
        return;
    }
    let only = args
        .iter()
        .position(|arg| arg == "--candidate")
        .and_then(|index| args.get(index + 1))
        .cloned();

    let tasks = fixtures::tasks();
    let baseline = fixtures::baseline_skill();
    let candidates = fixtures::candidates();
    let selected: Vec<_> = candidates
        .into_iter()
        .filter(|candidate| only.as_deref().is_none_or(|id| candidate.id == id))
        .collect();

    if selected.is_empty() {
        eprintln!("no candidate matched; known ids: good, gate-only, harmful, placebo");
        std::process::exit(2);
    }

    let reports: Vec<EvalReport> = selected
        .into_iter()
        .map(|candidate| evaluator::evaluate(&baseline, &candidate, &tasks))
        .collect();

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&reports).expect("report is serializable")
        );
        return;
    }

    println!(
        "RES-0 demo: {} tasks, baseline {}",
        tasks.len(),
        baseline_line(&reports[0])
    );
    println!(
        "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
        "candidate", "gate", "anchor", "transfer", "grade", "decision"
    );
    println!(
        "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
        "baseline",
        baseline_count(&reports[0], Split::Gate),
        baseline_count(&reports[0], Split::Anchor),
        baseline_count(&reports[0], Split::Transfer),
        "-",
        "-"
    );
    for report in &reports {
        println!(
            "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
            report.candidate_id,
            count(summary(report, Split::Gate)),
            count(summary(report, Split::Anchor)),
            count(summary(report, Split::Transfer)),
            report.claim_grade.as_str(),
            report.decision.as_str()
        );
    }
    println!();
    println!("use --json for per-task results, cost, and claim-grade fields");
}

fn run_real(json: bool) {
    let case = fixtures::real_case();
    match real_smoke::run(&case) {
        Ok(report) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("report is serializable")
                );
                return;
            }
            println!(
                "RES-0 real smoke: {} ({}, {})",
                report.task_id, report.source, report.license
            );
            println!(
                "baseline: {} (exit {:?})",
                pass_label(report.baseline.passed),
                report.baseline.exit_code
            );
            println!(
                "candidate: {} (exit {:?})",
                pass_label(report.candidate.passed),
                report.candidate.exit_code
            );
            println!(
                "claim_grade: {} ({})",
                report.claim_grade.as_str(),
                report.scope
            );
            println!("decision: {}", report.decision.as_str());
        }
        Err(error) => {
            eprintln!("real smoke failed: {error}");
            std::process::exit(1);
        }
    }
}

fn pass_label(passed: bool) -> &'static str {
    if passed { "PASS" } else { "FAIL" }
}

fn summary(report: &EvalReport, split: Split) -> &SplitSummary {
    report
        .splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

fn count(summary: &SplitSummary) -> String {
    format!("{}/{}", summary.candidate_passed, summary.total)
}

fn baseline_line(report: &EvalReport) -> String {
    format!(
        "gate={} anchor={} transfer={}",
        baseline_count(report, Split::Gate),
        baseline_count(report, Split::Anchor),
        baseline_count(report, Split::Transfer)
    )
}

fn baseline_count(report: &EvalReport, split: Split) -> String {
    let summary = summary(report, split);
    format!("{}/{}", summary.baseline_passed, summary.total)
}
