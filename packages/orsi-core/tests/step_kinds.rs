//! Step kind allow-list: only the six documented kinds are accepted, and an
//! invalid kind must never append an event.

use orsi_core::command::STEP_KINDS;
use orsi_core::error::OrsiError;
use orsi_core::kernel::Kernel;
use orsi_core::types::{Command, EntityStatus, StepStatus};

const DOCUMENTED_KINDS: [&str; 6] = ["model", "tool", "agent", "human", "workflow", "eval"];
const INVALID_KINDS: [&str; 7] = ["", "Tool", "shell", " model", "model ", "MODEL", "unknown"];

fn kernel_with_run() -> Result<Kernel, OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship M0".to_string(),
        parent_id: None,
    })?;
    kernel.execute(Command::CreateRun {
        run_id: "r1".to_string(),
        task_id: "t1".to_string(),
    })?;
    assert_eq!(kernel.store().event_count()?, 2);
    Ok(kernel)
}

#[test]
fn the_allow_list_is_exactly_the_six_documented_kinds() {
    assert_eq!(STEP_KINDS, DOCUMENTED_KINDS.as_slice());
}

#[test]
fn invalid_step_kinds_are_rejected_without_appending() -> Result<(), OrsiError> {
    let mut kernel = kernel_with_run()?;
    let baseline = kernel.store().event_count()?;

    for kind in INVALID_KINDS {
        let outcome = kernel.execute(Command::CreateStep {
            step_id: format!("s-{}", kind.trim().to_lowercase()),
            run_id: "r1".to_string(),
            kind: kind.to_string(),
        });
        match outcome {
            Err(OrsiError::Message(message)) => {
                assert!(
                    message.contains("allowed values"),
                    "kind {kind:?} error should list allowed values, got {message}"
                );
                for allowed in DOCUMENTED_KINDS {
                    assert!(
                        message.contains(allowed),
                        "kind {kind:?} error should mention {allowed}: {message}"
                    );
                }
            }
            other => panic!("kind {kind:?} must be rejected, got {other:?}"),
        }
        assert_eq!(
            kernel.store().event_count()?,
            baseline,
            "kind {kind:?} must not append an event"
        );
    }
    Ok(())
}

#[test]
fn all_six_documented_step_kinds_are_accepted() -> Result<(), OrsiError> {
    let mut kernel = kernel_with_run()?;

    for (index, kind) in DOCUMENTED_KINDS.iter().enumerate() {
        let step_id = format!("s{index}");
        kernel.execute(Command::CreateStep {
            step_id: step_id.clone(),
            run_id: "r1".to_string(),
            kind: (*kind).to_string(),
        })?;
        assert_eq!(
            kernel.status(&step_id)?,
            Some(EntityStatus::Step(StepStatus::Pending))
        );
        let stored_kind: String = kernel.store().conn().query_row(
            "SELECT kind FROM steps WHERE step_id = ?1",
            [step_id.as_str()],
            |row| row.get(0),
        )?;
        assert_eq!(stored_kind, *kind);
    }

    assert_eq!(
        kernel.store().event_count()?,
        2 + DOCUMENTED_KINDS.len() as u64
    );
    Ok(())
}
