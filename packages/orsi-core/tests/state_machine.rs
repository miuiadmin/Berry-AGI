//! Integration coverage for the four minimal state machines.

use orsi_core::error::OrsiError;
use orsi_core::state::{
    validate_proposal_transition, validate_run_transition, validate_step_transition,
    validate_task_transition,
};
use orsi_core::types::{ProposalStatus, RunStatus, StepStatus, TaskStatus};

fn assert_outcome(outcome: Result<(), OrsiError>, allowed: bool, from: &str, to: &str) {
    if allowed {
        assert!(
            outcome.is_ok(),
            "{from} -> {to} should be allowed, got {outcome:?}"
        );
        return;
    }
    match outcome {
        Err(OrsiError::InvalidTransition {
            from: actual_from,
            to: actual_to,
        }) => {
            assert_eq!(actual_from, from);
            assert_eq!(actual_to, to);
        }
        other => panic!("{from} -> {to} should fail with InvalidTransition, got {other:?}"),
    }
}

#[test]
fn task_state_machine_enforces_all_edges() {
    use TaskStatus::*;
    let statuses = [
        Created, Planning, Running, Waiting, Succeeded, Failed, Cancelled,
    ];
    let legal = [
        (Created, Planning),
        (Created, Cancelled),
        (Planning, Running),
        (Planning, Cancelled),
        (Running, Waiting),
        (Running, Succeeded),
        (Running, Failed),
        (Running, Cancelled),
        (Waiting, Running),
        (Waiting, Failed),
        (Waiting, Cancelled),
    ];

    for &from in &statuses {
        for &to in &statuses {
            assert_outcome(
                validate_task_transition(from, to),
                legal.contains(&(from, to)),
                from.as_str(),
                to.as_str(),
            );
        }
    }
}

#[test]
fn run_state_machine_enforces_all_edges() {
    use RunStatus::*;
    let statuses = [Started, Running, Waiting, Succeeded, Failed, Cancelled];
    let legal = [
        (Started, Running),
        (Started, Cancelled),
        (Running, Waiting),
        (Running, Succeeded),
        (Running, Failed),
        (Running, Cancelled),
        (Waiting, Running),
        (Waiting, Failed),
        (Waiting, Cancelled),
    ];

    for &from in &statuses {
        for &to in &statuses {
            assert_outcome(
                validate_run_transition(from, to),
                legal.contains(&(from, to)),
                from.as_str(),
                to.as_str(),
            );
        }
    }
}

#[test]
fn step_state_machine_enforces_all_edges() {
    use StepStatus::*;
    let statuses = [
        Pending, Ready, Running, Succeeded, Failed, Skipped, Cancelled,
    ];
    let legal = [
        (Pending, Ready),
        (Pending, Cancelled),
        (Ready, Running),
        (Ready, Skipped),
        (Ready, Cancelled),
        (Running, Succeeded),
        (Running, Failed),
        (Running, Cancelled),
    ];

    for &from in &statuses {
        for &to in &statuses {
            assert_outcome(
                validate_step_transition(from, to),
                legal.contains(&(from, to)),
                from.as_str(),
                to.as_str(),
            );
        }
    }
}

#[test]
fn proposal_state_machine_enforces_all_edges() {
    use ProposalStatus::*;
    let statuses = [Draft, Evaluating, Approved, Rejected, Applied, RolledBack];
    let legal = [
        (Draft, Evaluating),
        (Evaluating, Approved),
        (Evaluating, Rejected),
        (Approved, Applied),
        (Applied, RolledBack),
    ];

    for &from in &statuses {
        for &to in &statuses {
            assert_outcome(
                validate_proposal_transition(from, to),
                legal.contains(&(from, to)),
                from.as_str(),
                to.as_str(),
            );
        }
    }
}
