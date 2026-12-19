//! Kernel command surface: validate, append, and expose projected status.
//! Validation reads the projection inside the append transaction, so the state
//! a command is checked against is exactly the state its event is appended to.

use std::path::Path;

use rusqlite::Connection;

use crate::error::{OrsiError, Result};
use crate::projection;
use crate::store::EventStore;
use crate::types::{Actor, Command, EntityStatus, Event, EventDraft};

pub struct Kernel {
    store: EventStore,
}

impl Kernel {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            store: EventStore::open(path)?,
        })
    }

    /// Read-only kernel for `status`/`events` surfaces. It uses the read-only
    /// store path, so it does not require write permission on the home and
    /// never checkpoints or applies data changes.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let store = EventStore::open_read_only(path)?;
        store.validate_schema()?;
        Ok(Self { store })
    }

    pub fn open_in_memory() -> Result<Self> {
        Ok(Self {
            store: EventStore::open_in_memory()?,
        })
    }

    pub fn execute(&mut self, command: Command) -> Result<Vec<Event>> {
        let result = self.store.append_guarded(|tx| {
            let current = projection::entity_status(tx, command.entity_id())?;
            command.validate(current.as_ref())?;
            validate_references(tx, &command)?;
            Ok(draft_for(&command, current.as_ref()))
        })?;
        Ok(vec![result.event])
    }

    pub fn status(&self, id: &str) -> Result<Option<EntityStatus>> {
        self.store.entity_status(id)
    }

    pub fn store(&self) -> &EventStore {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut EventStore {
        &mut self.store
    }
}

fn validate_references(tx: &Connection, command: &Command) -> Result<()> {
    match command {
        Command::CreateTask {
            task_id,
            parent_id: Some(parent_id),
            ..
        } => {
            if parent_id == task_id {
                return Err(OrsiError::InvalidId(format!(
                    "task {task_id} cannot be its own parent"
                )));
            }
            require_entity(tx, parent_id, "task", |status| {
                matches!(status, EntityStatus::Task(_))
            })
        }
        Command::CreateRun { task_id, .. } => require_entity(tx, task_id, "task", |status| {
            matches!(status, EntityStatus::Task(_))
        }),
        Command::CreateStep { run_id, .. } => require_entity(tx, run_id, "run", |status| {
            matches!(status, EntityStatus::Run(_))
        }),
        _ => Ok(()),
    }
}

fn require_entity(
    tx: &Connection,
    id: &str,
    kind: &str,
    matches_kind: impl Fn(&EntityStatus) -> bool,
) -> Result<()> {
    match projection::entity_status(tx, id)? {
        Some(status) if matches_kind(&status) => Ok(()),
        Some(_) => Err(OrsiError::Message(format!("{id} is not a {kind}"))),
        None => Err(OrsiError::NotFound(id.to_string())),
    }
}

fn draft_for(command: &Command, current: Option<&EntityStatus>) -> EventDraft {
    let draft = EventDraft::new(
        command.event_type(),
        Actor::kernel(),
        command.payload(current),
    );
    match command {
        Command::CreateTask { task_id, .. } | Command::TransitionTask { task_id, .. } => {
            draft.with_task(task_id.clone())
        }
        Command::CreateRun { run_id, task_id } => {
            draft.with_run(run_id.clone()).with_task(task_id.clone())
        }
        Command::TransitionRun { run_id, .. } => draft.with_run(run_id.clone()),
        Command::CreateStep {
            step_id, run_id, ..
        } => draft.with_run(run_id.clone()).with_step(step_id.clone()),
        Command::TransitionStep { step_id, .. } => draft.with_step(step_id.clone()),
        Command::CreateProposal { .. } | Command::TransitionProposal { .. } => draft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ProposalStatus, RunStatus, StepStatus, TaskStatus};

    fn task(id: &str) -> Command {
        Command::CreateTask {
            task_id: id.to_string(),
            goal: "ship".to_string(),
            parent_id: None,
        }
    }

    #[test]
    fn open_read_only_validates_schema_without_repairing_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let store = EventStore::create(&path)?;
            store.conn().execute("DROP TABLE tasks", [])?;
        }

        assert!(Kernel::open_read_only(&path).is_err());

        let conn = Connection::open(&path)?;
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tasks'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(exists, 0, "a read-only open must not recreate schema");
        Ok(())
    }

    #[test]
    fn executes_lifecycle_and_reports_status() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;

        kernel.execute(task("t1"))?;
        kernel.execute(Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Planning,
            reason: None,
        })?;
        kernel.execute(Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Running,
            reason: None,
        })?;
        kernel.execute(Command::CreateRun {
            run_id: "r1".to_string(),
            task_id: "t1".to_string(),
        })?;
        kernel.execute(Command::TransitionRun {
            run_id: "r1".to_string(),
            to: RunStatus::Running,
            reason: None,
        })?;
        kernel.execute(Command::CreateStep {
            step_id: "s1".to_string(),
            run_id: "r1".to_string(),
            kind: "tool".to_string(),
        })?;
        kernel.execute(Command::TransitionStep {
            step_id: "s1".to_string(),
            to: StepStatus::Ready,
            reason: None,
        })?;
        kernel.execute(Command::CreateProposal {
            proposal_id: "p1".to_string(),
        })?;
        kernel.execute(Command::TransitionProposal {
            proposal_id: "p1".to_string(),
            to: ProposalStatus::Evaluating,
            reason: None,
        })?;

        assert_eq!(
            kernel.status("t1")?,
            Some(EntityStatus::Task(TaskStatus::Running))
        );
        assert_eq!(
            kernel.status("r1")?,
            Some(EntityStatus::Run(RunStatus::Running))
        );
        assert_eq!(
            kernel.status("s1")?,
            Some(EntityStatus::Step(StepStatus::Ready))
        );
        assert_eq!(
            kernel.status("p1")?,
            Some(EntityStatus::Proposal(ProposalStatus::Evaluating))
        );
        assert_eq!(kernel.status("missing")?, None);
        assert_eq!(kernel.store().event_count()?, 9);
        Ok(())
    }

    #[test]
    fn rejects_missing_references_and_illegal_transitions() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;

        assert!(matches!(
            kernel.execute(Command::CreateRun {
                run_id: "r1".to_string(),
                task_id: "missing".to_string(),
            }),
            Err(OrsiError::NotFound(_))
        ));
        assert!(matches!(
            kernel.execute(Command::CreateStep {
                step_id: "s1".to_string(),
                run_id: "missing".to_string(),
                kind: "tool".to_string(),
            }),
            Err(OrsiError::NotFound(_))
        ));

        kernel.execute(task("t1"))?;
        assert!(matches!(
            kernel.execute(Command::TransitionTask {
                task_id: "t1".to_string(),
                to: TaskStatus::Succeeded,
                reason: None,
            }),
            Err(OrsiError::InvalidTransition { .. })
        ));
        assert!(matches!(
            kernel.execute(task("t1")),
            Err(OrsiError::AlreadyExists(_))
        ));
        assert_eq!(kernel.store().event_count()?, 1);
        Ok(())
    }

    #[test]
    fn create_task_validates_parent_inside_the_transaction() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;

        assert!(matches!(
            kernel.execute(Command::CreateTask {
                task_id: "child".to_string(),
                goal: "ship".to_string(),
                parent_id: Some("missing".to_string()),
            }),
            Err(OrsiError::NotFound(_))
        ));
        assert_eq!(kernel.store().event_count()?, 0);

        assert!(matches!(
            kernel.execute(Command::CreateTask {
                task_id: "t1".to_string(),
                goal: "ship".to_string(),
                parent_id: Some("t1".to_string()),
            }),
            Err(OrsiError::InvalidId(_))
        ));
        assert_eq!(kernel.store().event_count()?, 0);

        kernel.execute(task("t1"))?;
        kernel.execute(Command::CreateTask {
            task_id: "child".to_string(),
            goal: "ship".to_string(),
            parent_id: Some("t1".to_string()),
        })?;
        assert_eq!(kernel.store().event_count()?, 2);
        Ok(())
    }

    #[test]
    fn references_must_point_at_the_expected_entity_kind() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;
        kernel.execute(task("t1"))?;
        kernel.execute(Command::CreateRun {
            run_id: "r1".to_string(),
            task_id: "t1".to_string(),
        })?;

        assert!(matches!(
            kernel.execute(Command::CreateRun {
                run_id: "r2".to_string(),
                task_id: "r1".to_string(),
            }),
            Err(OrsiError::Message(message)) if message.contains("not a task")
        ));
        assert!(matches!(
            kernel.execute(Command::CreateStep {
                step_id: "s1".to_string(),
                run_id: "t1".to_string(),
                kind: "tool".to_string(),
            }),
            Err(OrsiError::Message(message)) if message.contains("not a run")
        ));
        assert_eq!(kernel.store().event_count()?, 2);
        Ok(())
    }

    #[test]
    fn create_step_rejects_unknown_kinds_without_appending() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;
        kernel.execute(task("t1"))?;
        kernel.execute(Command::CreateRun {
            run_id: "r1".to_string(),
            task_id: "t1".to_string(),
        })?;

        match kernel.execute(Command::CreateStep {
            step_id: "s1".to_string(),
            run_id: "r1".to_string(),
            kind: "Tool".to_string(),
        }) {
            Err(OrsiError::Message(message)) => {
                assert!(message.contains("allowed values"), "{message}");
                for kind in ["model", "tool", "agent", "human", "workflow", "eval"] {
                    assert!(message.contains(kind), "{message}");
                }
            }
            other => panic!("expected an invalid kind error, got {other:?}"),
        }
        assert_eq!(kernel.store().event_count()?, 2);
        Ok(())
    }

    #[test]
    fn transition_payloads_record_the_previous_status() -> Result<()> {
        let mut kernel = Kernel::open_in_memory()?;
        kernel.execute(task("t1"))?;
        let events = kernel.execute(Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Planning,
            reason: Some("go".to_string()),
        })?;
        assert_eq!(
            events[0].payload,
            serde_json::json!({"from": "created", "to": "planning", "reason": "go"})
        );
        Ok(())
    }
}
