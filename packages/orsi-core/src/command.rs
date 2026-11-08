//! Command semantics: entity identity, event type, payload, and preconditions.
//! The Kernel validates a command against the current projection inside the
//! append transaction, then builds the event from that same snapshot.

use crate::error::{OrsiError, Result};
use crate::state;
use crate::types::{Command, EntityStatus};
use serde_json::{Value, json};

/// Step kinds accepted by `CreateStep`. Matching is case-sensitive.
pub const STEP_KINDS: &[&str] = &["model", "tool", "agent", "human", "workflow", "eval"];

pub fn is_valid_step_kind(kind: &str) -> bool {
    STEP_KINDS.contains(&kind)
}

impl Command {
    pub fn entity_id(&self) -> &str {
        match self {
            Self::CreateTask { task_id, .. } | Self::TransitionTask { task_id, .. } => task_id,
            Self::CreateRun { run_id, .. } | Self::TransitionRun { run_id, .. } => run_id,
            Self::CreateStep { step_id, .. } | Self::TransitionStep { step_id, .. } => step_id,
            Self::CreateProposal { proposal_id } | Self::TransitionProposal { proposal_id, .. } => {
                proposal_id
            }
        }
    }

    pub fn entity_kind(&self) -> &'static str {
        match self {
            Self::CreateTask { .. } | Self::TransitionTask { .. } => "task",
            Self::CreateRun { .. } | Self::TransitionRun { .. } => "run",
            Self::CreateStep { .. } | Self::TransitionStep { .. } => "step",
            Self::CreateProposal { .. } | Self::TransitionProposal { .. } => "proposal",
        }
    }

    pub fn event_type(&self) -> &'static str {
        match self {
            Self::CreateTask { .. } => "task/created",
            Self::TransitionTask { .. } => "task/transitioned",
            Self::CreateRun { .. } => "run/created",
            Self::TransitionRun { .. } => "run/transitioned",
            Self::CreateStep { .. } => "step/created",
            Self::TransitionStep { .. } => "step/transitioned",
            Self::CreateProposal { .. } => "proposal/created",
            Self::TransitionProposal { .. } => "proposal/transitioned",
        }
    }

    /// Build the event payload. Transition payloads record the status the
    /// projection held when the command was validated (`from`) so replay can
    /// re-check the state machine instead of trusting the log blindly.
    pub fn payload(&self, current: Option<&EntityStatus>) -> Value {
        match self {
            Self::CreateTask {
                goal, parent_id, ..
            } => json!({
                "goal": goal,
                "parent_id": parent_id,
            }),
            Self::TransitionTask { to, reason, .. } => {
                transition_payload(current, to.as_str(), reason)
            }
            Self::CreateRun { task_id, .. } => json!({
                "task_id": task_id,
            }),
            Self::TransitionRun { to, reason, .. } => {
                transition_payload(current, to.as_str(), reason)
            }
            Self::CreateStep { run_id, kind, .. } => json!({
                "run_id": run_id,
                "kind": kind,
            }),
            Self::TransitionStep { to, reason, .. } => {
                transition_payload(current, to.as_str(), reason)
            }
            Self::CreateProposal { proposal_id } => json!({
                "proposal_id": proposal_id,
            }),
            Self::TransitionProposal {
                proposal_id,
                to,
                reason,
            } => json!({
                "proposal_id": proposal_id,
                "from": current.map(status_str),
                "to": to.as_str(),
                "reason": reason,
            }),
        }
    }

    pub fn validate(&self, current: Option<&EntityStatus>) -> Result<()> {
        match self {
            Self::CreateTask {
                task_id,
                goal,
                parent_id,
            } => {
                require_id("task", task_id)?;
                if goal.is_empty() {
                    return Err(OrsiError::Message(
                        "task goal must not be empty".to_string(),
                    ));
                }
                if let Some(parent_id) = parent_id {
                    require_id("parent", parent_id)?;
                    if parent_id == task_id {
                        return Err(OrsiError::InvalidId(format!(
                            "task {task_id} cannot be its own parent"
                        )));
                    }
                }
                require_absent(task_id, current)
            }
            Self::TransitionTask { task_id, to, .. } => match current {
                None => Err(OrsiError::NotFound(task_id.clone())),
                Some(EntityStatus::Task(from)) => state::validate_task_transition(*from, *to),
                Some(other) => Err(type_mismatch(other, to.as_str())),
            },
            Self::CreateRun { run_id, task_id } => {
                require_id("run", run_id)?;
                require_id("task", task_id)?;
                require_absent(run_id, current)
            }
            Self::TransitionRun { run_id, to, .. } => match current {
                None => Err(OrsiError::NotFound(run_id.clone())),
                Some(EntityStatus::Run(from)) => state::validate_run_transition(*from, *to),
                Some(other) => Err(type_mismatch(other, to.as_str())),
            },
            Self::CreateStep {
                step_id,
                run_id,
                kind,
            } => {
                require_id("step", step_id)?;
                require_id("run", run_id)?;
                if !is_valid_step_kind(kind) {
                    return Err(OrsiError::Message(format!(
                        "invalid step kind `{kind}`; allowed values: {}",
                        STEP_KINDS.join(", ")
                    )));
                }
                require_absent(step_id, current)
            }
            Self::TransitionStep { step_id, to, .. } => match current {
                None => Err(OrsiError::NotFound(step_id.clone())),
                Some(EntityStatus::Step(from)) => state::validate_step_transition(*from, *to),
                Some(other) => Err(type_mismatch(other, to.as_str())),
            },
            Self::CreateProposal { proposal_id } => {
                require_id("proposal", proposal_id)?;
                require_absent(proposal_id, current)
            }
            Self::TransitionProposal {
                proposal_id, to, ..
            } => match current {
                None => Err(OrsiError::NotFound(proposal_id.clone())),
                Some(EntityStatus::Proposal(from)) => {
                    state::validate_proposal_transition(*from, *to)
                }
                Some(other) => Err(type_mismatch(other, to.as_str())),
            },
        }
    }
}

fn require_id(kind: &str, id: &str) -> Result<()> {
    if id.is_empty() {
        Err(OrsiError::InvalidId(format!("empty {kind} id")))
    } else {
        Ok(())
    }
}

fn transition_payload(current: Option<&EntityStatus>, to: &str, reason: &Option<String>) -> Value {
    json!({
        "from": current.map(status_str),
        "to": to,
        "reason": reason,
    })
}

fn require_absent(id: &str, current: Option<&EntityStatus>) -> Result<()> {
    if current.is_some() {
        Err(OrsiError::AlreadyExists(id.to_string()))
    } else {
        Ok(())
    }
}

fn status_str(status: &EntityStatus) -> &'static str {
    match status {
        EntityStatus::Task(value) => value.as_str(),
        EntityStatus::Run(value) => value.as_str(),
        EntityStatus::Step(value) => value.as_str(),
        EntityStatus::Proposal(value) => value.as_str(),
    }
}

fn type_mismatch(current: &EntityStatus, to: &'static str) -> OrsiError {
    OrsiError::InvalidTransition {
        from: status_str(current).to_string(),
        to: to.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ProposalStatus, TaskStatus};

    #[test]
    fn create_requires_empty_projection_and_fields() {
        let valid = Command::CreateTask {
            task_id: "t1".to_string(),
            goal: "do work".to_string(),
            parent_id: None,
        };
        assert!(valid.validate(None).is_ok());
        assert!(
            valid
                .validate(Some(&EntityStatus::Task(TaskStatus::Created)))
                .is_err()
        );

        let empty_goal = Command::CreateTask {
            task_id: "t2".to_string(),
            goal: String::new(),
            parent_id: None,
        };
        assert!(empty_goal.validate(None).is_err());
    }

    #[test]
    fn transition_requires_matching_kind_and_legal_move() {
        let command = Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Planning,
            reason: None,
        };
        assert!(command.validate(None).is_err());
        assert!(
            command
                .validate(Some(&EntityStatus::Task(TaskStatus::Created)))
                .is_ok()
        );
        assert!(
            command
                .validate(Some(&EntityStatus::Proposal(ProposalStatus::Draft)))
                .is_err()
        );
        assert!(
            command
                .validate(Some(&EntityStatus::Task(TaskStatus::Succeeded)))
                .is_err()
        );
    }

    #[test]
    fn payload_and_type_are_stable() {
        let command = Command::CreateRun {
            run_id: "r1".to_string(),
            task_id: "t1".to_string(),
        };
        assert_eq!(command.entity_id(), "r1");
        assert_eq!(command.entity_kind(), "run");
        assert_eq!(command.event_type(), "run/created");
        assert_eq!(command.payload(None), json!({"task_id": "t1"}));
    }

    #[test]
    fn transition_payload_records_from_status() {
        let command = Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Planning,
            reason: Some("start".to_string()),
        };
        assert_eq!(
            command.payload(Some(&EntityStatus::Task(TaskStatus::Created))),
            json!({"from": "created", "to": "planning", "reason": "start"})
        );
        assert_eq!(
            command.payload(Some(&EntityStatus::Task(TaskStatus::Created)))["from"],
            "created"
        );
    }

    #[test]
    fn create_step_rejects_unknown_or_mis_cased_kinds() {
        for kind in ["", "Tool", "shell", " model"] {
            let command = Command::CreateStep {
                step_id: "s1".to_string(),
                run_id: "r1".to_string(),
                kind: kind.to_string(),
            };
            match command.validate(None) {
                Err(OrsiError::Message(message)) => {
                    assert!(message.contains("allowed values"), "{message}");
                    for allowed in STEP_KINDS {
                        assert!(message.contains(allowed), "{message}");
                    }
                }
                other => panic!("expected a kind error for {kind:?}, got {other:?}"),
            }
        }
        for kind in STEP_KINDS {
            let command = Command::CreateStep {
                step_id: "s1".to_string(),
                run_id: "r1".to_string(),
                kind: kind.to_string(),
            };
            assert!(command.validate(None).is_ok(), "{kind}");
        }
    }

    #[test]
    fn create_task_rejects_self_parent() {
        let command = Command::CreateTask {
            task_id: "t1".to_string(),
            goal: "ship".to_string(),
            parent_id: Some("t1".to_string()),
        };
        assert!(matches!(
            command.validate(None),
            Err(OrsiError::InvalidId(_))
        ));
    }
}
