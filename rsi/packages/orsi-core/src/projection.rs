//! Read projections. The event log is authoritative; these tables are derived
//! state and must be rebuildable by folding events in seq order. Replay re-runs
//! the state machine and revalidates creation references, envelope/payload
//! parent agreement, global id uniqueness, empty ids/goals, and transition
//! `from` status, so a forged event whose hash was recomputed is still rejected
//! when appended or replayed.

use crate::canonical::sha256_json;
use crate::command::is_valid_step_kind;
use crate::error::{OrsiError, Result};
use crate::state;
use crate::types::{EntityStatus, Event, ProposalStatus, RunStatus, StepStatus, TaskStatus};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};

pub fn apply_event(tx: &Transaction<'_>, event: &Event) -> Result<()> {
    match event.event_type.as_str() {
        "task/created" => {
            require_envelope_absent("task/created", "run_id", event.run_id.as_deref())?;
            require_envelope_absent("task/created", "step_id", event.step_id.as_deref())?;
            let task_id = required_event_id(event.task_id.as_deref(), "task_id")?;
            require_non_empty_id("task", task_id)?;
            require_unique_id(tx, task_id)?;
            let goal = payload_str(&event.payload, "goal")?;
            if goal.is_empty() {
                return Err(OrsiError::CorruptContent(
                    "task/created payload has an empty goal".to_string(),
                ));
            }
            let parent_id = payload_optional_str(&event.payload, "parent_id")?;
            if let Some(parent_id) = parent_id {
                require_non_empty_id("parent", parent_id)?;
                if parent_id == task_id {
                    return Err(OrsiError::CorruptContent(format!(
                        "task {task_id} cannot be its own parent"
                    )));
                }
                require_entity(
                    tx,
                    parent_id,
                    "task",
                    |status| matches!(status, EntityStatus::Task(_)),
                    OrsiError::CorruptContent,
                )?;
            }
            tx.execute(
                "INSERT INTO tasks (task_id, goal, parent_id, status, updated_seq)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    task_id,
                    goal,
                    parent_id,
                    TaskStatus::Created.as_str(),
                    seq_i64(event.seq)?
                ],
            )?;
        }
        "task/transitioned" => {
            let task_id = required_event_id(event.task_id.as_deref(), "task_id")?;
            require_non_empty_id("task", task_id)?;
            let to = checked_transition(
                tx,
                &event.payload,
                TransitionTarget {
                    kind: "task",
                    lookup_sql: "SELECT status FROM tasks WHERE task_id = ?1",
                    id: task_id,
                    parse: TaskStatus::parse,
                    name: TaskStatus::as_str,
                },
                state::validate_task_transition,
            )?;
            let changed = tx.execute(
                "UPDATE tasks SET status = ?1, updated_seq = ?2 WHERE task_id = ?3",
                params![to.as_str(), seq_i64(event.seq)?, task_id],
            )?;
            if changed == 0 {
                return Err(OrsiError::NotFound(task_id.to_string()));
            }
        }
        "run/created" => {
            let run_id = required_event_id(event.run_id.as_deref(), "run_id")?;
            require_non_empty_id("run", run_id)?;
            require_unique_id(tx, run_id)?;
            let task_id = payload_str(&event.payload, "task_id")?;
            require_envelope_match("run/created", "task_id", event.task_id.as_deref(), task_id)?;
            require_non_empty_id("task", task_id)?;
            require_entity(
                tx,
                task_id,
                "task",
                |status| matches!(status, EntityStatus::Task(_)),
                OrsiError::Message,
            )?;
            tx.execute(
                "INSERT INTO runs (run_id, task_id, status, updated_seq)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    run_id,
                    task_id,
                    RunStatus::Started.as_str(),
                    seq_i64(event.seq)?
                ],
            )?;
        }
        "run/transitioned" => {
            let run_id = required_event_id(event.run_id.as_deref(), "run_id")?;
            require_non_empty_id("run", run_id)?;
            let to = checked_transition(
                tx,
                &event.payload,
                TransitionTarget {
                    kind: "run",
                    lookup_sql: "SELECT status FROM runs WHERE run_id = ?1",
                    id: run_id,
                    parse: RunStatus::parse,
                    name: RunStatus::as_str,
                },
                state::validate_run_transition,
            )?;
            let changed = tx.execute(
                "UPDATE runs SET status = ?1, updated_seq = ?2 WHERE run_id = ?3",
                params![to.as_str(), seq_i64(event.seq)?, run_id],
            )?;
            if changed == 0 {
                return Err(OrsiError::NotFound(run_id.to_string()));
            }
        }
        "step/created" => {
            let step_id = required_event_id(event.step_id.as_deref(), "step_id")?;
            require_non_empty_id("step", step_id)?;
            require_unique_id(tx, step_id)?;
            let run_id = payload_str(&event.payload, "run_id")?;
            require_envelope_match("step/created", "run_id", event.run_id.as_deref(), run_id)?;
            require_non_empty_id("run", run_id)?;
            let kind = payload_str(&event.payload, "kind")?;
            if !is_valid_step_kind(kind) {
                return Err(OrsiError::CorruptContent(format!(
                    "invalid step kind: {kind}"
                )));
            }
            require_entity(
                tx,
                run_id,
                "run",
                |status| matches!(status, EntityStatus::Run(_)),
                OrsiError::CorruptContent,
            )?;
            tx.execute(
                "INSERT INTO steps (step_id, run_id, kind, status, updated_seq)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    step_id,
                    run_id,
                    kind,
                    StepStatus::Pending.as_str(),
                    seq_i64(event.seq)?
                ],
            )?;
        }
        "step/transitioned" => {
            let step_id = required_event_id(event.step_id.as_deref(), "step_id")?;
            require_non_empty_id("step", step_id)?;
            let to = checked_transition(
                tx,
                &event.payload,
                TransitionTarget {
                    kind: "step",
                    lookup_sql: "SELECT status FROM steps WHERE step_id = ?1",
                    id: step_id,
                    parse: StepStatus::parse,
                    name: StepStatus::as_str,
                },
                state::validate_step_transition,
            )?;
            let changed = tx.execute(
                "UPDATE steps SET status = ?1, updated_seq = ?2 WHERE step_id = ?3",
                params![to.as_str(), seq_i64(event.seq)?, step_id],
            )?;
            if changed == 0 {
                return Err(OrsiError::NotFound(step_id.to_string()));
            }
        }
        "proposal/created" => {
            require_envelope_absent("proposal/created", "task_id", event.task_id.as_deref())?;
            require_envelope_absent("proposal/created", "run_id", event.run_id.as_deref())?;
            require_envelope_absent("proposal/created", "step_id", event.step_id.as_deref())?;
            let proposal_id = payload_str(&event.payload, "proposal_id")?;
            require_non_empty_id("proposal", proposal_id)?;
            require_unique_id(tx, proposal_id)?;
            tx.execute(
                "INSERT INTO proposals (proposal_id, status, updated_seq)
                 VALUES (?1, ?2, ?3)",
                params![
                    proposal_id,
                    ProposalStatus::Draft.as_str(),
                    seq_i64(event.seq)?
                ],
            )?;
        }
        "proposal/transitioned" => {
            let proposal_id = payload_str(&event.payload, "proposal_id")?;
            require_non_empty_id("proposal", proposal_id)?;
            let to = checked_transition(
                tx,
                &event.payload,
                TransitionTarget {
                    kind: "proposal",
                    lookup_sql: "SELECT status FROM proposals WHERE proposal_id = ?1",
                    id: proposal_id,
                    parse: ProposalStatus::parse,
                    name: ProposalStatus::as_str,
                },
                state::validate_proposal_transition,
            )?;
            let changed = tx.execute(
                "UPDATE proposals SET status = ?1, updated_seq = ?2 WHERE proposal_id = ?3",
                params![to.as_str(), seq_i64(event.seq)?, proposal_id],
            )?;
            if changed == 0 {
                return Err(OrsiError::NotFound(proposal_id.to_string()));
            }
        }
        _ => {}
    }
    Ok(())
}

/// The projection row a transition targets: which table to read, which id to
/// look up, and how to parse and render its status.
struct TransitionTarget<'a, T> {
    kind: &'a str,
    lookup_sql: &'a str,
    id: &'a str,
    parse: fn(&str) -> Option<T>,
    name: fn(T) -> &'static str,
}

/// Replay a transition: the row must exist, its status must equal the status
/// recorded in `from`, and `from -> to` must be a legal state machine move.
fn checked_transition<T>(
    tx: &Connection,
    payload: &Value,
    target: TransitionTarget<'_, T>,
    validate: fn(T, T) -> Result<()>,
) -> Result<T>
where
    T: Copy + PartialEq,
{
    let TransitionTarget {
        kind,
        lookup_sql,
        id,
        parse,
        name,
    } = target;
    let current = row_status(tx, lookup_sql, id, kind, parse)?
        .ok_or_else(|| OrsiError::NotFound(id.to_string()))?;
    let from = payload_status_key(payload, "from", kind, parse)?;
    if current != from {
        return Err(OrsiError::CorruptContent(format!(
            "{kind} {id} transition says from {} but projection holds {}",
            name(from),
            name(current)
        )));
    }
    let to = payload_status_key(payload, "to", kind, parse)?;
    validate(from, to)?;
    Ok(to)
}

pub fn reset(tx: &Transaction<'_>) -> Result<()> {
    tx.execute("DELETE FROM steps", [])?;
    tx.execute("DELETE FROM runs", [])?;
    tx.execute("DELETE FROM tasks", [])?;
    tx.execute("DELETE FROM proposals", [])?;
    Ok(())
}

pub fn state_digest(tx: &Transaction<'_>) -> Result<String> {
    let tasks = task_rows(tx)?;
    let runs = run_rows(tx)?;
    let steps = step_rows(tx)?;
    let proposals = proposal_rows(tx)?;
    let value = json!({
        "tasks": tasks,
        "runs": runs,
        "steps": steps,
        "proposals": proposals,
    });
    sha256_json(&value)
}

pub fn entity_status(conn: &Connection, id: &str) -> Result<Option<EntityStatus>> {
    if let Some(raw) = lookup_status(conn, "SELECT status FROM tasks WHERE task_id = ?1", id)? {
        let status = TaskStatus::parse(&raw)
            .ok_or_else(|| OrsiError::CorruptContent(format!("invalid task status: {raw}")))?;
        return Ok(Some(EntityStatus::Task(status)));
    }
    if let Some(raw) = lookup_status(conn, "SELECT status FROM runs WHERE run_id = ?1", id)? {
        let status = RunStatus::parse(&raw)
            .ok_or_else(|| OrsiError::CorruptContent(format!("invalid run status: {raw}")))?;
        return Ok(Some(EntityStatus::Run(status)));
    }
    if let Some(raw) = lookup_status(conn, "SELECT status FROM steps WHERE step_id = ?1", id)? {
        let status = StepStatus::parse(&raw)
            .ok_or_else(|| OrsiError::CorruptContent(format!("invalid step status: {raw}")))?;
        return Ok(Some(EntityStatus::Step(status)));
    }
    if let Some(raw) = lookup_status(
        conn,
        "SELECT status FROM proposals WHERE proposal_id = ?1",
        id,
    )? {
        let status = ProposalStatus::parse(&raw)
            .ok_or_else(|| OrsiError::CorruptContent(format!("invalid proposal status: {raw}")))?;
        return Ok(Some(EntityStatus::Proposal(status)));
    }
    Ok(None)
}

fn lookup_status(conn: &Connection, sql: &str, id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(sql, params![id], |row| row.get::<_, String>(0))
        .optional()?)
}

fn task_rows(tx: &Transaction<'_>) -> Result<Vec<Value>> {
    let mut statement = tx.prepare(
        "SELECT task_id, goal, parent_id, status, updated_seq FROM tasks ORDER BY task_id",
    )?;
    let rows = statement.query_map([], |row| {
        let task_id = row.get::<_, String>(0)?;
        let goal = row.get::<_, String>(1)?;
        let parent_id = row.get::<_, Option<String>>(2)?;
        let status = row.get::<_, String>(3)?;
        let updated_seq = row.get::<_, i64>(4)?;
        Ok(json!({
            "task_id": task_id,
            "goal": goal,
            "parent_id": parent_id,
            "status": status,
            "updated_seq": updated_seq,
        }))
    })?;
    collect(rows)
}

fn run_rows(tx: &Transaction<'_>) -> Result<Vec<Value>> {
    let mut statement =
        tx.prepare("SELECT run_id, task_id, status, updated_seq FROM runs ORDER BY run_id")?;
    let rows = statement.query_map([], |row| {
        let run_id = row.get::<_, String>(0)?;
        let task_id = row.get::<_, String>(1)?;
        let status = row.get::<_, String>(2)?;
        let updated_seq = row.get::<_, i64>(3)?;
        Ok(json!({
            "run_id": run_id,
            "task_id": task_id,
            "status": status,
            "updated_seq": updated_seq,
        }))
    })?;
    collect(rows)
}

fn step_rows(tx: &Transaction<'_>) -> Result<Vec<Value>> {
    let mut statement = tx
        .prepare("SELECT step_id, run_id, kind, status, updated_seq FROM steps ORDER BY step_id")?;
    let rows = statement.query_map([], |row| {
        let step_id = row.get::<_, String>(0)?;
        let run_id = row.get::<_, String>(1)?;
        let kind = row.get::<_, String>(2)?;
        let status = row.get::<_, String>(3)?;
        let updated_seq = row.get::<_, i64>(4)?;
        Ok(json!({
            "step_id": step_id,
            "run_id": run_id,
            "kind": kind,
            "status": status,
            "updated_seq": updated_seq,
        }))
    })?;
    collect(rows)
}

fn proposal_rows(tx: &Transaction<'_>) -> Result<Vec<Value>> {
    let mut statement =
        tx.prepare("SELECT proposal_id, status, updated_seq FROM proposals ORDER BY proposal_id")?;
    let rows = statement.query_map([], |row| {
        let proposal_id = row.get::<_, String>(0)?;
        let status = row.get::<_, String>(1)?;
        let updated_seq = row.get::<_, i64>(2)?;
        Ok(json!({
            "proposal_id": proposal_id,
            "status": status,
            "updated_seq": updated_seq,
        }))
    })?;
    collect(rows)
}

fn collect<F>(rows: rusqlite::MappedRows<'_, F>) -> Result<Vec<Value>>
where
    F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Value>,
{
    let mut values = Vec::new();
    for row in rows {
        values.push(row?);
    }
    Ok(values)
}

fn required_event_id<'a>(value: Option<&'a str>, field: &str) -> Result<&'a str> {
    value.ok_or_else(|| OrsiError::CorruptContent(format!("event is missing {field}")))
}

/// Replay requires the envelope and the payload to name the same parent. Both
/// are persisted (and both are hash covered), but only the payload is used to
/// build the projection row, so a forger who recomputes the hash could
/// otherwise attach a child to one entity while the envelope claims another.
/// A missing envelope field is the same violation as a different value.
fn require_envelope_match(
    event_type: &str,
    field: &str,
    envelope: Option<&str>,
    payload: &str,
) -> Result<()> {
    match envelope {
        Some(value) if value == payload => Ok(()),
        Some(value) => Err(OrsiError::CorruptContent(format!(
            "{event_type} envelope {field} `{value}` does not match payload {field} `{payload}`"
        ))),
        None => Err(OrsiError::CorruptContent(format!(
            "{event_type} envelope is missing {field}"
        ))),
    }
}

/// Creation events that sit at the top of the entity hierarchy must not claim
/// a parent in the envelope.
fn require_envelope_absent(event_type: &str, field: &str, envelope: Option<&str>) -> Result<()> {
    match envelope {
        None => Ok(()),
        Some(value) => Err(OrsiError::CorruptContent(format!(
            "{event_type} envelope must not carry {field} `{value}`"
        ))),
    }
}

/// Replay rejects empty entity ids before touching the projection tables.
fn require_non_empty_id(kind: &str, id: &str) -> Result<()> {
    if id.is_empty() {
        Err(OrsiError::CorruptContent(format!("empty {kind} id")))
    } else {
        Ok(())
    }
}

/// Entity ids are globally unique across tasks, runs, steps, and proposals.
fn require_unique_id(conn: &Connection, id: &str) -> Result<()> {
    if entity_status(conn, id)?.is_some() {
        return Err(OrsiError::AlreadyExists(id.to_string()));
    }
    Ok(())
}

/// References must name an already projected entity of the expected kind.
/// `mismatch` picks the error for an id that exists under another entity kind:
/// `Message` mirrors the kernel's command validation, while `CorruptContent`
/// marks a replay-time semantic violation.
fn require_entity(
    conn: &Connection,
    id: &str,
    kind: &str,
    matches_kind: impl Fn(&EntityStatus) -> bool,
    mismatch: fn(String) -> OrsiError,
) -> Result<()> {
    match entity_status(conn, id)? {
        Some(status) if matches_kind(&status) => Ok(()),
        Some(_) => Err(mismatch(format!("{id} is not a {kind}"))),
        None => Err(OrsiError::NotFound(id.to_string())),
    }
}

fn row_status<T>(
    conn: &Connection,
    sql: &str,
    id: &str,
    kind: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<Option<T>> {
    match lookup_status(conn, sql, id)? {
        None => Ok(None),
        Some(raw) => parse(&raw)
            .map(Some)
            .ok_or_else(|| OrsiError::CorruptContent(format!("invalid {kind} status: {raw}"))),
    }
}

fn payload_str<'a>(payload: &'a Value, key: &str) -> Result<&'a str> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| OrsiError::CorruptContent(format!("payload is missing string field {key}")))
}

fn payload_optional_str<'a>(payload: &'a Value, key: &str) -> Result<Option<&'a str>> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(OrsiError::CorruptContent(format!(
            "payload field {key} must be a string or null"
        ))),
    }
}

fn payload_status_key<T>(
    payload: &Value,
    key: &str,
    kind: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<T> {
    let raw = payload.get(key).and_then(Value::as_str).ok_or_else(|| {
        OrsiError::CorruptContent(format!(
            "{kind}/transitioned payload is missing string field {key}"
        ))
    })?;
    parse(raw).ok_or_else(|| OrsiError::CorruptContent(format!("invalid {kind} status: {raw}")))
}

fn seq_i64(seq: u64) -> Result<i64> {
    i64::try_from(seq).map_err(|_| OrsiError::Message("event seq out of range".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::SCHEMA_SQL;
    use crate::types::Actor;
    use rusqlite::Connection;

    fn event(seq: u64, event_type: &str, payload: Value) -> Event {
        Event {
            seq,
            event_id: format!("event-{seq}"),
            event_type: event_type.to_string(),
            actor: Actor::kernel(),
            task_id: None,
            run_id: None,
            attempt_id: None,
            step_id: None,
            payload,
            prev_hash: format!("prev-{seq}"),
            hash: format!("hash-{seq}"),
            recorded_at: "2026-01-01T00:00:00+00:00".to_string(),
        }
    }

    #[test]
    fn folds_lifecycle_into_statuses() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        {
            let tx = conn.transaction()?;

            let mut task_created = event(
                1,
                "task/created",
                json!({"goal": "ship", "parent_id": null}),
            );
            task_created.task_id = Some("t1".to_string());
            apply_event(&tx, &task_created)?;

            let mut task_moved = event(
                2,
                "task/transitioned",
                json!({"from": "created", "to": "planning", "reason": null}),
            );
            task_moved.task_id = Some("t1".to_string());
            apply_event(&tx, &task_moved)?;

            let mut run_created = event(3, "run/created", json!({"task_id": "t1"}));
            run_created.run_id = Some("r1".to_string());
            run_created.task_id = Some("t1".to_string());
            apply_event(&tx, &run_created)?;

            let mut run_moved = event(
                4,
                "run/transitioned",
                json!({"from": "started", "to": "running", "reason": null}),
            );
            run_moved.run_id = Some("r1".to_string());
            apply_event(&tx, &run_moved)?;

            let mut step_created =
                event(5, "step/created", json!({"run_id": "r1", "kind": "tool"}));
            step_created.run_id = Some("r1".to_string());
            step_created.step_id = Some("s1".to_string());
            apply_event(&tx, &step_created)?;

            let mut step_moved = event(
                6,
                "step/transitioned",
                json!({"from": "pending", "to": "ready", "reason": "deps met"}),
            );
            step_moved.step_id = Some("s1".to_string());
            apply_event(&tx, &step_moved)?;

            let proposal_created = event(7, "proposal/created", json!({"proposal_id": "p1"}));
            apply_event(&tx, &proposal_created)?;

            let proposal_moved = event(
                8,
                "proposal/transitioned",
                json!({"proposal_id": "p1", "from": "draft", "to": "evaluating", "reason": null}),
            );
            apply_event(&tx, &proposal_moved)?;

            apply_event(&tx, &event(9, "future/unknown", json!({})))?;

            assert_eq!(state_digest(&tx)?.len(), 64);
            tx.commit()?;
        }

        assert_eq!(
            entity_status(&conn, "t1")?,
            Some(EntityStatus::Task(TaskStatus::Planning))
        );
        assert_eq!(
            entity_status(&conn, "r1")?,
            Some(EntityStatus::Run(RunStatus::Running))
        );
        assert_eq!(
            entity_status(&conn, "s1")?,
            Some(EntityStatus::Step(StepStatus::Ready))
        );
        assert_eq!(
            entity_status(&conn, "p1")?,
            Some(EntityStatus::Proposal(ProposalStatus::Evaluating))
        );
        assert_eq!(entity_status(&conn, "missing")?, None);
        Ok(())
    }

    #[test]
    fn transition_without_row_is_not_found() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        let tx = conn.transaction()?;
        let mut moved = event(
            1,
            "step/transitioned",
            json!({"from": "pending", "to": "ready", "reason": null}),
        );
        moved.step_id = Some("s1".to_string());
        assert!(matches!(
            apply_event(&tx, &moved),
            Err(OrsiError::NotFound(_))
        ));
        Ok(())
    }

    #[test]
    fn transition_from_must_match_the_row_and_target_must_be_legal() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        {
            let tx = conn.transaction()?;
            let mut created = event(1, "task/created", json!({"goal": "g", "parent_id": null}));
            created.task_id = Some("t1".to_string());
            apply_event(&tx, &created)?;

            for (seq, payload) in [
                (
                    2,
                    json!({"from": "running", "to": "planning", "reason": null}),
                ),
                (3, json!({"to": "planning", "reason": null})),
                (4, json!({"from": "created", "to": "bogus", "reason": null})),
            ] {
                let mut forged = event(seq, "task/transitioned", payload);
                forged.task_id = Some("t1".to_string());
                assert!(
                    matches!(apply_event(&tx, &forged), Err(OrsiError::CorruptContent(_))),
                    "expected corrupt content at seq {seq}"
                );
            }

            let mut illegal = event(
                5,
                "task/transitioned",
                json!({"from": "created", "to": "succeeded", "reason": null}),
            );
            illegal.task_id = Some("t1".to_string());
            assert!(matches!(
                apply_event(&tx, &illegal),
                Err(OrsiError::InvalidTransition { .. })
            ));

            let mut legal = event(
                6,
                "task/transitioned",
                json!({"from": "created", "to": "planning", "reason": null}),
            );
            legal.task_id = Some("t1".to_string());
            apply_event(&tx, &legal)?;
            assert_eq!(
                entity_status(&tx, "t1")?,
                Some(EntityStatus::Task(TaskStatus::Planning))
            );
            tx.commit()?;
        }
        Ok(())
    }

    #[test]
    fn step_created_rejects_unknown_kind_on_replay() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        let tx = conn.transaction()?;
        let mut created = event(1, "step/created", json!({"run_id": "r1", "kind": "shell"}));
        created.run_id = Some("r1".to_string());
        created.step_id = Some("s1".to_string());
        assert!(matches!(
            apply_event(&tx, &created),
            Err(OrsiError::CorruptContent(_))
        ));
        Ok(())
    }

    #[test]
    fn created_events_reject_envelope_payload_parent_disagreement() -> Result<()> {
        let mut run_mismatch = event(1, "run/created", json!({"task_id": "payload-task"}));
        run_mismatch.task_id = Some("envelope-task".to_string());
        run_mismatch.run_id = Some("r1".to_string());

        let mut run_missing = event(1, "run/created", json!({"task_id": "payload-task"}));
        run_missing.run_id = Some("r1".to_string());

        let mut step_mismatch = event(
            1,
            "step/created",
            json!({"run_id": "payload-run", "kind": "tool"}),
        );
        step_mismatch.run_id = Some("envelope-run".to_string());
        step_mismatch.step_id = Some("s1".to_string());

        let mut step_missing = event(
            1,
            "step/created",
            json!({"run_id": "payload-run", "kind": "tool"}),
        );
        step_missing.step_id = Some("s1".to_string());

        for (case, fragment) in [
            (run_mismatch, "does not match payload"),
            (run_missing, "is missing task_id"),
            (step_mismatch, "does not match payload"),
            (step_missing, "is missing run_id"),
        ] {
            let mut conn = Connection::open_in_memory()?;
            conn.execute_batch(SCHEMA_SQL)?;
            let tx = conn.transaction()?;
            match apply_event(&tx, &case) {
                Err(OrsiError::CorruptContent(detail)) => assert!(
                    detail.contains(fragment),
                    "unexpected detail for {}: {detail}",
                    case.event_type
                ),
                Err(other) => panic!(
                    "expected CorruptContent for {}, got {other:?}",
                    case.event_type
                ),
                Ok(()) => panic!("{} must be rejected", case.event_type),
            }
        }
        Ok(())
    }

    #[test]
    fn parentless_creations_reject_parent_envelope_fields() -> Result<()> {
        let mut task_with_run = event(1, "task/created", json!({"goal": "g", "parent_id": null}));
        task_with_run.task_id = Some("t1".to_string());
        task_with_run.run_id = Some("r1".to_string());

        let mut task_with_step = event(1, "task/created", json!({"goal": "g", "parent_id": null}));
        task_with_step.task_id = Some("t1".to_string());
        task_with_step.step_id = Some("s1".to_string());

        let mut proposal_with_task = event(1, "proposal/created", json!({"proposal_id": "p1"}));
        proposal_with_task.task_id = Some("t1".to_string());

        let mut proposal_with_run = event(1, "proposal/created", json!({"proposal_id": "p1"}));
        proposal_with_run.run_id = Some("r1".to_string());

        let mut proposal_with_step = event(1, "proposal/created", json!({"proposal_id": "p1"}));
        proposal_with_step.step_id = Some("s1".to_string());

        for (case, field) in [
            (task_with_run, "run_id"),
            (task_with_step, "step_id"),
            (proposal_with_task, "task_id"),
            (proposal_with_run, "run_id"),
            (proposal_with_step, "step_id"),
        ] {
            let mut conn = Connection::open_in_memory()?;
            conn.execute_batch(SCHEMA_SQL)?;
            let tx = conn.transaction()?;
            match apply_event(&tx, &case) {
                Err(OrsiError::CorruptContent(detail)) => {
                    assert!(
                        detail.contains("must not carry") && detail.contains(field),
                        "unexpected detail for {}: {detail}",
                        case.event_type
                    );
                }
                Err(other) => panic!(
                    "expected CorruptContent for {}, got {other:?}",
                    case.event_type
                ),
                Ok(()) => panic!("{} with envelope {field} must be rejected", case.event_type),
            }
        }
        Ok(())
    }

    #[test]
    fn reset_clears_projection_and_digest_is_stable() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        let tx = conn.transaction()?;

        let mut task_created = event(1, "task/created", json!({"goal": "g", "parent_id": null}));
        task_created.task_id = Some("t1".to_string());
        apply_event(&tx, &task_created)?;

        let populated = state_digest(&tx)?;
        reset(&tx)?;
        let empty = state_digest(&tx)?;
        let expected = sha256_json(&json!({
            "tasks": [],
            "runs": [],
            "steps": [],
            "proposals": [],
        }))?;
        assert_eq!(empty, expected);
        assert_ne!(populated, empty);
        Ok(())
    }
}
