//! Replay semantic checks: an event whose hash was recomputed must still be
//! rejected when the projection re-runs the kernel-equivalent preconditions.
//! The snapshot replay used by `replay verify` and the explicit rebuild path
//! must both refuse the forged log without rewriting projection rows.

use orsi_core::error::OrsiError;
use orsi_core::event::{GENESIS_HASH, compute_event_hash};
use orsi_core::kernel::Kernel;
use orsi_core::schema;
use orsi_core::store::EventStore;
use orsi_core::types::{
    Actor, ActorKind, Command, EntityStatus, Event, EventDraft, ProposalStatus, RunStatus,
    StepStatus, TaskStatus,
};
use serde_json::json;

fn draft(event_type: &str, payload: serde_json::Value) -> EventDraft {
    let mut draft = EventDraft::new(event_type, Actor::kernel(), payload);
    draft.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
    draft
}

fn actor_kind_str(kind: ActorKind) -> &'static str {
    match kind {
        ActorKind::User => "user",
        ActorKind::Agent => "agent",
        ActorKind::Kernel => "kernel",
        ActorKind::Adapter => "adapter",
        ActorKind::System => "system",
    }
}

/// Insert an event with a correctly recomputed hash and matching meta rows,
/// bypassing `EventStore::append` to model a forger that can write the database.
fn forge(store: &EventStore, draft: EventDraft) -> Result<Event, OrsiError> {
    let (seq, prev_hash) = match store.head()? {
        Some(head) => (head.seq + 1, head.hash),
        None => (1, GENESIS_HASH.to_string()),
    };
    let hash = compute_event_hash(seq, &prev_hash, &draft)?;
    let event = Event {
        seq,
        event_id: draft.event_id,
        event_type: draft.event_type,
        actor: draft.actor,
        task_id: draft.task_id,
        run_id: draft.run_id,
        attempt_id: draft.attempt_id,
        step_id: draft.step_id,
        payload: draft.payload,
        prev_hash,
        hash,
        recorded_at: draft.recorded_at,
    };

    store.conn().execute(
        "INSERT INTO events (seq, event_id, event_type, actor_kind, actor_id, task_id, run_id, \
         attempt_id, step_id, payload_json, prev_hash, hash, recorded_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        rusqlite::params![
            event.seq as i64,
            event.event_id,
            event.event_type,
            actor_kind_str(event.actor.kind),
            event.actor.id,
            event.task_id,
            event.run_id,
            event.attempt_id,
            event.step_id,
            serde_json::to_string(&event.payload)?,
            event.prev_hash,
            event.hash,
            event.recorded_at,
        ],
    )?;
    store.conn().execute(
        "UPDATE meta SET value = ?1 WHERE key = ?2",
        rusqlite::params![event.seq.to_string(), schema::META_EVENT_COUNT],
    )?;
    store.conn().execute(
        "UPDATE meta SET value = ?1 WHERE key = ?2",
        rusqlite::params![event.hash, schema::META_HEAD_HASH],
    )?;
    Ok(event)
}

fn not_found(error: &OrsiError) -> bool {
    matches!(error, OrsiError::NotFound(_))
}

fn already_exists(error: &OrsiError) -> bool {
    matches!(error, OrsiError::AlreadyExists(_))
}

fn corrupt_content(error: &OrsiError) -> bool {
    matches!(error, OrsiError::CorruptContent(_))
}

fn message_error(error: &OrsiError) -> bool {
    matches!(error, OrsiError::Message(_))
}

/// Assert both replay paths reject a log whose chain hash is valid.
fn assert_forged_replay_rejected(
    store: &mut EventStore,
    check: fn(&OrsiError) -> bool,
    context: &str,
) -> Result<(), OrsiError> {
    assert!(
        store.verify_chain().is_ok(),
        "{context}: the recomputed hash must keep the chain verifiable"
    );

    let snapshot = store.snapshot()?;
    assert_eq!(
        snapshot.verify_chain()?.events,
        snapshot.events.len() as u64,
        "{context}: snapshot chain must verify"
    );
    let mut replay = EventStore::open_in_memory()?;
    let replay_error = snapshot
        .events
        .iter()
        .find_map(|event| replay.append(event.draft()).err())
        .expect("snapshot replay must reject the forged event");
    assert!(
        check(&replay_error),
        "{context}: wrong snapshot replay error: {replay_error:?}"
    );

    let before = store.state_digest()?;
    let rebuild_error = store
        .rebuild_projection()
        .expect_err("explicit rebuild must reject the forged event");
    assert!(
        check(&rebuild_error),
        "{context}: wrong rebuild error: {rebuild_error:?}"
    );
    assert_eq!(
        store.state_digest()?,
        before,
        "{context}: a failed rebuild must leave the projection untouched"
    );
    Ok(())
}

#[test]
fn appending_a_forged_create_is_rejected_before_any_event_is_stored() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut run = draft("run/created", json!({"task_id": "missing"}));
    run.event_id = "forged-append".to_string();
    run.task_id = Some("missing".to_string());
    run.run_id = Some("r1".to_string());

    match store.append(run) {
        Err(OrsiError::NotFound(id)) => assert_eq!(id, "missing"),
        Ok(result) => panic!(
            "expected NotFound from append, but seq {} was stored",
            result.event.seq
        ),
        Err(other) => panic!("expected NotFound from append, got {other:?}"),
    }
    assert_eq!(store.event_count()?, 0);
    assert_eq!(store.verify_chain()?.events, 0);
    Ok(())
}

#[test]
fn appending_a_cross_type_duplicate_id_is_rejected() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship".to_string(),
        parent_id: None,
    })?;

    let mut run = draft("run/created", json!({"task_id": "t1"}));
    run.event_id = "forged-append-duplicate".to_string();
    run.task_id = Some("t1".to_string());
    run.run_id = Some("t1".to_string());
    match kernel.store_mut().append(run) {
        Err(OrsiError::AlreadyExists(id)) => assert_eq!(id, "t1"),
        Ok(result) => panic!(
            "expected AlreadyExists from append, but seq {} was stored",
            result.event.seq
        ),
        Err(other) => panic!("expected AlreadyExists from append, got {other:?}"),
    }
    assert_eq!(kernel.store().event_count()?, 1);
    Ok(())
}

#[test]
fn forged_run_created_with_missing_task_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut run = draft("run/created", json!({"task_id": "missing"}));
    run.event_id = "forged-run-created".to_string();
    run.task_id = Some("missing".to_string());
    run.run_id = Some("r1".to_string());
    let forged = forge(&store, run)?;
    assert_eq!(forged.seq, 1);

    assert_forged_replay_rejected(&mut store, not_found, "run/created with a missing task")?;
    assert_eq!(store.event_count()?, 1);
    assert_eq!(store.entity_status("r1")?, None);
    Ok(())
}

#[test]
fn forged_step_created_with_missing_run_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut step = draft("step/created", json!({"run_id": "missing", "kind": "tool"}));
    step.event_id = "forged-step-created".to_string();
    step.run_id = Some("missing".to_string());
    step.step_id = Some("s1".to_string());
    let forged = forge(&store, step)?;
    assert_eq!(forged.seq, 1);

    assert_forged_replay_rejected(&mut store, not_found, "step/created with a missing run")?;
    assert_eq!(store.event_count()?, 1);
    assert_eq!(store.entity_status("s1")?, None);
    Ok(())
}

#[test]
fn forged_task_with_missing_parent_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut task = draft(
        "task/created",
        json!({"goal": "ship", "parent_id": "missing"}),
    );
    task.event_id = "forged-task-parent".to_string();
    task.task_id = Some("t1".to_string());
    let forged = forge(&store, task)?;
    assert_eq!(forged.seq, 1);

    assert_forged_replay_rejected(&mut store, not_found, "task/created with a missing parent")?;
    assert_eq!(store.entity_status("t1")?, None);
    Ok(())
}

#[test]
fn forged_task_with_self_parent_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut task = draft("task/created", json!({"goal": "ship", "parent_id": "t1"}));
    task.event_id = "forged-self-parent".to_string();
    task.task_id = Some("t1".to_string());
    let forged = forge(&store, task)?;
    assert_eq!(forged.seq, 1);

    assert_forged_replay_rejected(
        &mut store,
        corrupt_content,
        "task/created that names itself as its parent",
    )?;
    assert_eq!(store.entity_status("t1")?, None);
    Ok(())
}

#[test]
fn forged_cross_type_duplicate_id_fails_replay() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship".to_string(),
        parent_id: None,
    })?;

    let mut run = draft("run/created", json!({"task_id": "t1"}));
    run.event_id = "forged-duplicate-id".to_string();
    run.task_id = Some("t1".to_string());
    run.run_id = Some("t1".to_string());
    let forged = forge(kernel.store(), run)?;
    assert_eq!(forged.seq, 2);

    assert_forged_replay_rejected(
        kernel.store_mut(),
        already_exists,
        "run/created reusing a task id",
    )?;
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Created))
    );
    Ok(())
}

#[test]
fn forged_run_created_referencing_a_non_task_is_a_message() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship".to_string(),
        parent_id: None,
    })?;
    kernel.execute(Command::CreateRun {
        run_id: "r1".to_string(),
        task_id: "t1".to_string(),
    })?;

    let mut run = draft("run/created", json!({"task_id": "r1"}));
    run.event_id = "forged-wrong-task-kind".to_string();
    run.task_id = Some("r1".to_string());
    run.run_id = Some("r2".to_string());
    forge(kernel.store(), run)?;

    assert_forged_replay_rejected(
        kernel.store_mut(),
        message_error,
        "run/created whose task id names a run",
    )?;
    assert_eq!(kernel.status("r2")?, None);
    Ok(())
}

#[test]
fn forged_task_parent_pointing_at_a_run_is_corrupt_content() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship".to_string(),
        parent_id: None,
    })?;
    kernel.execute(Command::CreateRun {
        run_id: "r1".to_string(),
        task_id: "t1".to_string(),
    })?;

    let mut task = draft("task/created", json!({"goal": "child", "parent_id": "r1"}));
    task.event_id = "forged-wrong-parent-kind".to_string();
    task.task_id = Some("child".to_string());
    forge(kernel.store(), task)?;

    assert_forged_replay_rejected(
        kernel.store_mut(),
        corrupt_content,
        "task/created whose parent id names a run",
    )?;
    assert_eq!(kernel.status("child")?, None);
    Ok(())
}

#[test]
fn forged_create_with_empty_goal_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut task = draft("task/created", json!({"goal": "", "parent_id": null}));
    task.event_id = "forged-empty-goal".to_string();
    task.task_id = Some("t1".to_string());
    forge(&store, task)?;

    assert_forged_replay_rejected(
        &mut store,
        corrupt_content,
        "task/created with an empty goal",
    )?;
    assert_eq!(store.entity_status("t1")?, None);
    Ok(())
}

#[test]
fn forged_create_with_empty_id_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut proposal = draft("proposal/created", json!({"proposal_id": ""}));
    proposal.event_id = "forged-empty-id".to_string();
    forge(&store, proposal)?;

    assert_forged_replay_rejected(
        &mut store,
        corrupt_content,
        "proposal/created with an empty id",
    )?;
    assert_eq!(store.event_count()?, 1);
    Ok(())
}

#[test]
fn forged_run_created_with_mismatched_envelope_task_fails_replay() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    for task_id in ["t1", "t2"] {
        kernel.execute(Command::CreateTask {
            task_id: task_id.to_string(),
            goal: format!("ship {task_id}"),
            parent_id: None,
        })?;
    }

    // Both task ids exist, so only the envelope/payload disagreement itself can
    // reject the event: the envelope claims t1 while the payload names t2.
    let mut run = draft("run/created", json!({"task_id": "t2"}));
    run.event_id = "forged-run-envelope-task".to_string();
    run.task_id = Some("t1".to_string());
    run.run_id = Some("r1".to_string());
    forge(kernel.store(), run)?;

    assert_forged_replay_rejected(
        kernel.store_mut(),
        corrupt_content,
        "run/created whose envelope task_id disagrees with the payload",
    )?;
    assert_eq!(kernel.status("r1")?, None);
    Ok(())
}

#[test]
fn forged_step_created_with_mismatched_envelope_run_fails_replay() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship".to_string(),
        parent_id: None,
    })?;
    for run_id in ["r1", "r2"] {
        kernel.execute(Command::CreateRun {
            run_id: run_id.to_string(),
            task_id: "t1".to_string(),
        })?;
    }

    // Both run ids exist, so only the envelope/payload disagreement itself can
    // reject the event: the envelope claims r1 while the payload names r2.
    let mut step = draft("step/created", json!({"run_id": "r2", "kind": "tool"}));
    step.event_id = "forged-step-envelope-run".to_string();
    step.run_id = Some("r1".to_string());
    step.step_id = Some("s1".to_string());
    forge(kernel.store(), step)?;

    assert_forged_replay_rejected(
        kernel.store_mut(),
        corrupt_content,
        "step/created whose envelope run_id disagrees with the payload",
    )?;
    assert_eq!(kernel.status("s1")?, None);
    Ok(())
}

#[test]
fn forged_task_created_with_envelope_parent_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut task = draft("task/created", json!({"goal": "ship", "parent_id": null}));
    task.event_id = "forged-task-envelope-parent".to_string();
    task.task_id = Some("t1".to_string());
    task.run_id = Some("r1".to_string());
    forge(&store, task)?;

    assert_forged_replay_rejected(
        &mut store,
        corrupt_content,
        "task/created carrying a run_id in the envelope",
    )?;
    assert_eq!(store.entity_status("t1")?, None);
    Ok(())
}

#[test]
fn forged_proposal_created_with_envelope_parent_fails_replay() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;
    let mut proposal = draft("proposal/created", json!({"proposal_id": "p1"}));
    proposal.event_id = "forged-proposal-envelope-parent".to_string();
    proposal.task_id = Some("t1".to_string());
    forge(&store, proposal)?;

    assert_forged_replay_rejected(
        &mut store,
        corrupt_content,
        "proposal/created carrying a task_id in the envelope",
    )?;
    assert_eq!(store.entity_status("p1")?, None);
    Ok(())
}

#[test]
fn a_valid_log_replays_and_rebuilds_to_the_same_state() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship M0".to_string(),
        parent_id: None,
    })?;
    kernel.execute(Command::TransitionTask {
        task_id: "t1".to_string(),
        to: TaskStatus::Planning,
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

    let snapshot = kernel.store().snapshot()?;
    let report = snapshot.verify_chain()?;
    assert_eq!(report.events, 8);
    assert_eq!(snapshot.events.len(), 8);
    assert_eq!(
        snapshot.head.as_ref().map(|event| event.hash.clone()),
        Some(report.head_hash)
    );

    let mut replay = EventStore::open_in_memory()?;
    for event in &snapshot.events {
        replay.append(event.draft())?;
    }
    assert_eq!(replay.state_digest()?, snapshot.state_digest);
    assert_eq!(
        replay.head()?.map(|event| event.hash),
        snapshot.head.as_ref().map(|event| event.hash.clone())
    );

    let before = kernel.store().state_digest()?;
    kernel.store_mut().rebuild_projection()?;
    assert_eq!(kernel.store().state_digest()?, before);
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Planning))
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
    Ok(())
}
