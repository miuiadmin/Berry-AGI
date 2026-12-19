//! Minimal state machines from architecture v1 §3. Illegal transitions are
//! rejected before an event is appended.

use crate::error::{OrsiError, Result};
use crate::types::{ProposalStatus, RunStatus, StepStatus, TaskStatus};

fn ensure(allowed: bool, from: &'static str, to: &'static str) -> Result<()> {
    if allowed {
        Ok(())
    } else {
        Err(OrsiError::InvalidTransition {
            from: from.to_string(),
            to: to.to_string(),
        })
    }
}

pub fn validate_task_transition(from: TaskStatus, to: TaskStatus) -> Result<()> {
    let allowed = matches!(
        (from, to),
        (TaskStatus::Created, TaskStatus::Planning)
            | (TaskStatus::Created, TaskStatus::Cancelled)
            | (TaskStatus::Planning, TaskStatus::Running)
            | (TaskStatus::Planning, TaskStatus::Cancelled)
            | (TaskStatus::Running, TaskStatus::Waiting)
            | (TaskStatus::Running, TaskStatus::Succeeded)
            | (TaskStatus::Running, TaskStatus::Failed)
            | (TaskStatus::Running, TaskStatus::Cancelled)
            | (TaskStatus::Waiting, TaskStatus::Running)
            | (TaskStatus::Waiting, TaskStatus::Failed)
            | (TaskStatus::Waiting, TaskStatus::Cancelled)
    );
    ensure(allowed, from.as_str(), to.as_str())
}

pub fn validate_run_transition(from: RunStatus, to: RunStatus) -> Result<()> {
    let allowed = matches!(
        (from, to),
        (RunStatus::Started, RunStatus::Running)
            | (RunStatus::Started, RunStatus::Cancelled)
            | (RunStatus::Running, RunStatus::Waiting)
            | (RunStatus::Running, RunStatus::Succeeded)
            | (RunStatus::Running, RunStatus::Failed)
            | (RunStatus::Running, RunStatus::Cancelled)
            | (RunStatus::Waiting, RunStatus::Running)
            | (RunStatus::Waiting, RunStatus::Failed)
            | (RunStatus::Waiting, RunStatus::Cancelled)
    );
    ensure(allowed, from.as_str(), to.as_str())
}

pub fn validate_step_transition(from: StepStatus, to: StepStatus) -> Result<()> {
    let allowed = matches!(
        (from, to),
        (StepStatus::Pending, StepStatus::Ready)
            | (StepStatus::Pending, StepStatus::Cancelled)
            | (StepStatus::Ready, StepStatus::Running)
            | (StepStatus::Ready, StepStatus::Skipped)
            | (StepStatus::Ready, StepStatus::Cancelled)
            | (StepStatus::Running, StepStatus::Succeeded)
            | (StepStatus::Running, StepStatus::Failed)
            | (StepStatus::Running, StepStatus::Cancelled)
    );
    ensure(allowed, from.as_str(), to.as_str())
}

pub fn validate_proposal_transition(from: ProposalStatus, to: ProposalStatus) -> Result<()> {
    let allowed = matches!(
        (from, to),
        (ProposalStatus::Draft, ProposalStatus::Evaluating)
            | (ProposalStatus::Evaluating, ProposalStatus::Approved)
            | (ProposalStatus::Evaluating, ProposalStatus::Rejected)
            | (ProposalStatus::Approved, ProposalStatus::Applied)
            | (ProposalStatus::Applied, ProposalStatus::RolledBack)
    );
    ensure(allowed, from.as_str(), to.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_allows_and_rejects() {
        assert!(validate_task_transition(TaskStatus::Created, TaskStatus::Planning).is_ok());
        assert!(validate_task_transition(TaskStatus::Running, TaskStatus::Waiting).is_ok());
        let error =
            validate_task_transition(TaskStatus::Created, TaskStatus::Succeeded).unwrap_err();
        assert!(matches!(
            error,
            OrsiError::InvalidTransition { from, to }
                if from == "created" && to == "succeeded"
        ));
    }

    #[test]
    fn terminal_states_do_not_move() {
        assert!(validate_task_transition(TaskStatus::Succeeded, TaskStatus::Running).is_err());
        assert!(validate_run_transition(RunStatus::Failed, RunStatus::Running).is_err());
        assert!(validate_step_transition(StepStatus::Skipped, StepStatus::Ready).is_err());
        assert!(
            validate_proposal_transition(ProposalStatus::Rejected, ProposalStatus::Applied)
                .is_err()
        );
    }

    #[test]
    fn proposal_happy_path() {
        assert!(
            validate_proposal_transition(ProposalStatus::Draft, ProposalStatus::Evaluating).is_ok()
        );
        assert!(
            validate_proposal_transition(ProposalStatus::Evaluating, ProposalStatus::Approved)
                .is_ok()
        );
        assert!(
            validate_proposal_transition(ProposalStatus::Approved, ProposalStatus::Applied).is_ok()
        );
        assert!(
            validate_proposal_transition(ProposalStatus::Applied, ProposalStatus::RolledBack)
                .is_ok()
        );
        assert!(
            validate_proposal_transition(ProposalStatus::RolledBack, ProposalStatus::Draft)
                .is_err()
        );
    }
}
