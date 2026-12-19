//! Integration coverage for the append-only event chain and SQLite projection.

use orsi_core::error::OrsiError;
use orsi_core::event::{GENESIS_HASH, compute_event_hash};
use orsi_core::kernel::Kernel;
use orsi_core::schema;
use orsi_core::store::EventStore;
use orsi_core::types::{Actor, Command, EntityStatus, EventDraft, TaskStatus};

fn create_task(task_id: &str, goal: &str) -> Command {
    Command::CreateTask {
        task_id: task_id.to_string(),
        goal: goal.to_string(),
        parent_id: None,
    }
}

fn transition(task_id: &str, to: TaskStatus) -> Command {
    Command::TransitionTask {
        task_id: task_id.to_string(),
        to,
        reason: None,
    }
}

fn draft(event_id: &str, goal: &str) -> EventDraft {
    let mut draft = EventDraft::new(
        "task/created",
        Actor::kernel(),
        serde_json::json!({"goal": goal, "parent_id": null}),
    );
    draft.event_id = event_id.to_string();
    draft.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
    draft.task_id = Some("t1".to_string());
    draft
}

#[test]
fn commands_build_contiguous_hash_chain() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(create_task("t1", "ship M0"))?;
    kernel.execute(transition("t1", TaskStatus::Planning))?;
    kernel.execute(transition("t1", TaskStatus::Running))?;

    let store = kernel.store();
    assert_eq!(store.event_count()?, 3);

    let events = store.events()?;
    assert_eq!(events.len(), 3);
    for (index, event) in events.iter().enumerate() {
        assert_eq!(event.seq, index as u64 + 1, "seq must be contiguous from 1");
    }
    assert_eq!(events[0].prev_hash, GENESIS_HASH);
    assert_eq!(events[1].prev_hash, events[0].hash);
    assert_eq!(events[2].prev_hash, events[1].hash);

    let head = store.head()?.expect("head event");
    assert_eq!(head.seq, 3);
    assert_eq!(head.hash, events[2].hash);

    let report = store.verify_chain()?;
    assert_eq!(report.events, 3);
    assert_eq!(report.head_hash, head.hash);
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Running))
    );
    Ok(())
}

#[test]
fn tampered_payload_breaks_chain() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(create_task("t1", "ship M0"))?;
    kernel.execute(transition("t1", TaskStatus::Planning))?;

    kernel.store().conn().execute(
        "UPDATE events SET payload_json = '{\"to\":\"succeeded\",\"reason\":null}' WHERE seq = 2",
        [],
    )?;

    match kernel.store().verify_chain() {
        Err(OrsiError::ChainBroken { seq, .. }) => assert_eq!(seq, 2),
        Err(error) => panic!("expected ChainBroken at seq 2, got {error:?}"),
        Ok(report) => panic!(
            "expected ChainBroken at seq 2, chain verified {} events",
            report.events
        ),
    }
    Ok(())
}

#[test]
fn append_is_idempotent_and_rejects_conflicting_content() -> Result<(), OrsiError> {
    let mut store = EventStore::open_in_memory()?;

    let first = store.append(draft("e1", "ship M0"))?;
    assert!(first.appended);
    assert_eq!(first.event.seq, 1);

    let repeated = store.append(draft("e1", "ship M0"))?;
    assert!(!repeated.appended);
    assert_eq!(repeated.event.hash, first.event.hash);
    assert_eq!(store.event_count()?, 1);

    let conflicted = store.append(draft("e1", "different goal"));
    assert!(matches!(conflicted, Err(OrsiError::EventIdConflict(id)) if id == "e1"));
    assert_eq!(store.event_count()?, 1);
    assert_eq!(store.verify_chain()?.events, 1);
    Ok(())
}

#[test]
fn rebuild_projection_preserves_state_digest() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(create_task("t1", "ship M0"))?;
    kernel.execute(transition("t1", TaskStatus::Planning))?;
    kernel.execute(transition("t1", TaskStatus::Running))?;

    let before = kernel.store().state_digest()?;
    kernel.store_mut().rebuild_projection()?;
    let after = kernel.store().state_digest()?;

    assert_eq!(before, after);
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Running))
    );
    assert_eq!(kernel.store().verify_chain()?.events, 3);
    Ok(())
}

#[test]
fn file_backed_chain_and_state_survive_reopen() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let db_path = dir.path().join("orsi.db");
    EventStore::create(&db_path)?;

    let head_hash = {
        let mut kernel = Kernel::open(&db_path)?;
        kernel.execute(create_task("t1", "ship M0"))?;
        kernel.execute(transition("t1", TaskStatus::Planning))?;
        assert_eq!(kernel.store().event_count()?, 2);
        kernel.store().head()?.expect("head event").hash
    };

    let reopened = Kernel::open(&db_path)?;
    assert_eq!(reopened.store().event_count()?, 2);
    assert_eq!(
        reopened.store().head()?.expect("head event").hash,
        head_hash
    );
    assert_eq!(reopened.store().verify_chain()?.events, 2);
    assert_eq!(
        reopened.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Planning))
    );
    let events = reopened.store().events()?;
    assert_eq!(events[1].prev_hash, events[0].hash);
    assert_eq!(events[1].hash, head_hash);
    Ok(())
}

#[test]
fn truncated_tail_cannot_be_healed_by_a_later_append() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let db_path = dir.path().join("orsi.db");
    EventStore::create(&db_path)?;

    {
        let mut store = EventStore::open(&db_path)?;
        store.append(draft("e1", "first"))?;
        let mut second = draft("e2", "second");
        second.task_id = Some("t2".to_string());
        store.append(second)?;
        assert_eq!(store.event_count()?, 2);

        // Simulate a truncated tail: the event row disappears while the meta
        // head and count still describe the old chain.
        store
            .conn()
            .execute("DELETE FROM events WHERE seq = 2", [])?;
        assert_eq!(store.event_count()?, 1);

        for (index, event_id) in ["e3", "e4"].iter().enumerate() {
            let mut attempt = draft(event_id, "after truncation");
            attempt.task_id = Some(format!("t{}", index + 3));
            match store.append(attempt) {
                Err(OrsiError::ChainBroken { .. }) => {}
                Err(other) => {
                    panic!("append {index} after a truncated tail must be refused, got {other:?}")
                }
                Ok(result) => panic!(
                    "append {index} after a truncated tail was accepted as seq {}",
                    result.event.seq
                ),
            }
            assert_eq!(
                store.event_count()?,
                1,
                "a refused append must not add an event"
            );
        }

        let meta_count: String = store.conn().query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [schema::META_EVENT_COUNT],
            |row| row.get(0),
        )?;
        assert_eq!(
            meta_count, "2",
            "a refused append must not rewrite meta event_count"
        );
        assert!(matches!(
            store.verify_chain(),
            Err(OrsiError::ChainBroken { .. })
        ));
    }

    // Reopening and appending again must not silently accept the gap either.
    let mut reopened = EventStore::open(&db_path)?;
    assert_eq!(reopened.event_count()?, 1);
    assert!(matches!(
        reopened.append(draft("e5", "still broken")),
        Err(OrsiError::ChainBroken { .. })
    ));
    assert_eq!(reopened.event_count()?, 1);
    assert!(reopened.verify_chain().is_err());
    Ok(())
}

#[test]
fn transition_events_must_record_a_matching_from_status() -> Result<(), OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(create_task("t1", "ship M0"))?;
    kernel.execute(transition("t1", TaskStatus::Planning))?;

    let events = kernel.store().events()?;
    assert_eq!(events[1].payload["from"], "created");
    assert_eq!(events[1].payload["to"], "planning");

    // The projection refuses a forged `from` inside the append transaction.
    for payload in [
        serde_json::json!({"from": "running", "to": "succeeded", "reason": null}),
        serde_json::json!({"to": "running", "reason": null}),
    ] {
        let mut forged = EventDraft::new("task/transitioned", Actor::kernel(), payload.clone());
        forged.task_id = Some("t1".to_string());
        match kernel.store_mut().append(forged) {
            Err(OrsiError::CorruptContent(_)) => {}
            Err(other) => panic!("payload {payload} must be rejected, got {other:?}"),
            Ok(result) => panic!(
                "payload {payload} must be rejected, but seq {} was appended",
                result.event.seq
            ),
        }
        assert_eq!(kernel.store().event_count()?, 2);
        assert_eq!(
            kernel.status("t1")?,
            Some(EntityStatus::Task(TaskStatus::Planning))
        );
    }

    // A forger who recomputes the chain hash still cannot replay the event:
    // rebuild_projection re-runs the state machine and checks `from`.
    {
        let store = kernel.store_mut();
        let events = store.events()?;
        let mut tampered = events[1].draft();
        tampered.payload =
            serde_json::json!({"from": "running", "to": "succeeded", "reason": null});
        let forged_hash = compute_event_hash(events[1].seq, &events[1].prev_hash, &tampered)?;
        store.conn().execute(
            "UPDATE events SET payload_json = ?1, hash = ?2 WHERE seq = ?3",
            [
                serde_json::to_string(&tampered.payload)?,
                forged_hash.clone(),
                events[1].seq.to_string(),
            ],
        )?;
        store.conn().execute(
            "UPDATE meta SET value = ?1 WHERE key = ?2",
            [forged_hash.as_str(), schema::META_HEAD_HASH],
        )?;
        assert_eq!(
            store.verify_chain()?.events,
            2,
            "the forged chain hash must verify so replay is reached"
        );

        match store.rebuild_projection() {
            Err(OrsiError::CorruptContent(detail)) => {
                assert!(
                    detail.contains("from") || detail.contains("running"),
                    "unexpected replay error: {detail}"
                );
            }
            other => panic!("replay must reject a mismatched from, got {other:?}"),
        }
        assert_eq!(
            store.entity_status("t1")?,
            Some(EntityStatus::Task(TaskStatus::Planning)),
            "a failed replay must not clear or rewrite projection rows"
        );
    }
    Ok(())
}
