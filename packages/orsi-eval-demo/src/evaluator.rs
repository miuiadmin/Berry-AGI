//! Minimal RES-0 evaluator: apply a candidate skill patch, run the same tasks
//! with the baseline and the candidate, and grade the change.

use crate::model::{
    Candidate, ClaimGrade, CostReport, Decision, EvalReport, InsertAt, Skill, Split, SplitSummary,
    Task, TaskResult,
};

pub fn apply_candidate(baseline: &Skill, candidate: &Candidate) -> Skill {
    let mut rules = Vec::with_capacity(baseline.rules.len() + candidate.rules.len());
    match candidate.insert_at {
        InsertAt::Front => {
            rules.extend(candidate.rules.iter().cloned());
            rules.extend(baseline.rules.iter().cloned());
        }
        InsertAt::End => {
            rules.extend(baseline.rules.iter().cloned());
            rules.extend(candidate.rules.iter().cloned());
        }
    }
    Skill {
        rules,
        fallback: baseline.fallback.clone(),
    }
}

pub fn classify(skill: &Skill, input: &str) -> String {
    let lower = input.to_lowercase();
    for rule in &skill.rules {
        if lower.contains(&rule.keyword.to_lowercase()) {
            return rule.category.clone();
        }
    }
    skill.fallback.clone()
}

pub fn evaluate(baseline: &Skill, candidate: &Candidate, tasks: &[Task]) -> EvalReport {
    let candidate_skill = apply_candidate(baseline, candidate);
    let results: Vec<TaskResult> = tasks
        .iter()
        .map(|task| {
            let baseline_output = classify(baseline, &task.input);
            let candidate_output = classify(&candidate_skill, &task.input);
            TaskResult {
                task_id: task.id.clone(),
                split: task.split,
                family: task.family.clone(),
                input: task.input.clone(),
                expected: task.expected.clone(),
                baseline_pass: baseline_output == task.expected,
                candidate_pass: candidate_output == task.expected,
                baseline_output,
                candidate_output,
            }
        })
        .collect();

    let splits: Vec<SplitSummary> = Split::ALL
        .iter()
        .map(|&split| {
            let mut baseline_passed = 0;
            let mut candidate_passed = 0;
            let mut total = 0;
            for result in results.iter().filter(|result| result.split == split) {
                total += 1;
                if result.baseline_pass {
                    baseline_passed += 1;
                }
                if result.candidate_pass {
                    candidate_passed += 1;
                }
            }
            SplitSummary {
                split,
                baseline_passed,
                candidate_passed,
                total,
            }
        })
        .collect();

    let gate = split_summary(&splits, Split::Gate);
    let anchor = split_summary(&splits, Split::Anchor);
    let transfer = split_summary(&splits, Split::Transfer);

    let gate_gain = gate.candidate_passed as i32 - gate.baseline_passed as i32;
    let has_anchor = anchor.total > 0;
    let has_transfer = transfer.total > 0;
    // Per-task regressions, not split totals: one anchor regression must not be
    // masked by another anchor gain.
    let anchor_regressions: Vec<String> = results
        .iter()
        .filter(|result| {
            result.split == Split::Anchor && result.baseline_pass && !result.candidate_pass
        })
        .map(|result| result.task_id.clone())
        .collect();
    let anchor_retained = anchor_regressions.is_empty();
    let transfer_gain = transfer.candidate_passed as i32 - transfer.baseline_passed as i32;

    // C0 = no gain; C1 = gain without an anchor split; C2 = gain + retention;
    // C3 = C2 + transfer gain. A failed anchor is a rejection, not a low grade.
    // C4 (compounding) is reserved and not produced by this demo.
    let (claim_grade, decision) = if gate_gain <= 0 {
        (ClaimGrade::C0, Decision::Reject)
    } else if has_anchor && !anchor_retained {
        (ClaimGrade::Reject, Decision::Reject)
    } else if !has_anchor {
        (ClaimGrade::C1, Decision::Accept)
    } else if !has_transfer || transfer_gain <= 0 {
        (ClaimGrade::C2, Decision::Accept)
    } else {
        (ClaimGrade::C3, Decision::Accept)
    };

    EvalReport {
        schema_version: "res0-demo-1".to_string(),
        candidate_id: candidate.id.clone(),
        candidate_description: candidate.description.clone(),
        claim_scope: "toy_rule_engine_demo".to_string(),
        evidence_level: "synthetic_mechanism_demo".to_string(),
        // The toy anchor is a synthetic fixture, never a frozen hold-out; any
        // anchor split it carries is direction-only.
        anchor_direction_only: has_anchor,
        splits,
        gate_gain,
        anchor_regressions,
        anchor_retained,
        transfer_gain,
        cost: CostReport {
            task_runs: tasks.len() * 2,
            baseline_rules: baseline.rules.len(),
            candidate_rules: candidate_skill.rules.len(),
            rules_added: candidate.rules.len(),
        },
        claim_grade,
        decision,
        results,
    }
}

fn split_summary(splits: &[SplitSummary], split: Split) -> &SplitSummary {
    splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are always summarized")
}
