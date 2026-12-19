//! End-to-end CLI coverage: init, task lifecycle, events, replay, and doctor.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use rsi_core::event::{GENESIS_HASH, compute_event_hash};
use rsi_core::store::EventStore;
use rsi_core::types::{Actor, ActorKind, EntityStatus, Event, EventDraft, TaskStatus};
use serde_json::Value;

fn rsi(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rsi"))
        .arg("--home")
        .arg(home)
        .args(args)
        .env_remove("RSI_HOME")
        .output()
        .expect("spawn rsi")
}

fn assert_success(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed with {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn init_home(home: &Path) {
    let output = rsi(home, &["init"]);
    assert_success(&output, "rsi init");
    assert!(home.join("rsi.db").is_file(), "init must create rsi.db");
    assert!(
        home.join("config.json").is_file(),
        "init must create config.json"
    );
    assert!(home.join("cas").is_dir(), "init must create cas/");
    assert!(home.join("adapters").is_dir(), "init must create adapters/");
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

/// Insert an event with a correctly recomputed hash and matching meta rows, as
/// a forger with database access would. Replay must still reject it.
fn forge_event(db: &Path, draft: EventDraft) {
    let store = EventStore::open(db).expect("open store for forge");
    let (seq, prev_hash) = match store.head().expect("read head") {
        Some(head) => (head.seq + 1, head.hash),
        None => (1, GENESIS_HASH.to_string()),
    };
    let hash = compute_event_hash(seq, &prev_hash, &draft).expect("recompute hash");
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
    let payload_json = serde_json::to_string(&event.payload).expect("serialize payload");
    store
        .conn()
        .execute(
            "INSERT INTO events (seq, event_id, event_type, actor_kind, actor_id, task_id, run_id, \
             attempt_id, step_id, payload_json, prev_hash, hash, recorded_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            (
                event.seq as i64,
                event.event_id.as_str(),
                event.event_type.as_str(),
                actor_kind_str(event.actor.kind),
                event.actor.id.as_str(),
                event.task_id.as_deref(),
                event.run_id.as_deref(),
                event.attempt_id.as_deref(),
                event.step_id.as_deref(),
                payload_json.as_str(),
                event.prev_hash.as_str(),
                event.hash.as_str(),
                event.recorded_at.as_str(),
            ),
        )
        .expect("insert forged event");
    store
        .conn()
        .execute(
            "UPDATE meta SET value = ?1 WHERE key = 'event_count'",
            (event.seq.to_string(),),
        )
        .expect("update meta event_count");
    store
        .conn()
        .execute(
            "UPDATE meta SET value = ?1 WHERE key = 'head_hash'",
            (event.hash.as_str(),),
        )
        .expect("update meta head_hash");
}

/// Dump every projection table as stable text rows. `quote()` converts NULL
/// and integer columns to text so rows can be compared without naming
/// rusqlite types from the CLI test crate.
fn projection_rows(store: &rsi_core::store::EventStore) -> Vec<String> {
    const QUERIES: &[&str] = &[
        "SELECT quote(task_id), quote(goal), quote(parent_id), quote(status), quote(updated_seq) FROM tasks ORDER BY task_id",
        "SELECT quote(run_id), quote(task_id), quote(status), quote(updated_seq) FROM runs ORDER BY run_id",
        "SELECT quote(step_id), quote(run_id), quote(kind), quote(status), quote(updated_seq) FROM steps ORDER BY step_id",
        "SELECT quote(proposal_id), quote(status), quote(updated_seq) FROM proposals ORDER BY proposal_id",
    ];
    let mut rows = Vec::new();
    for sql in QUERIES {
        let mut statement = store.conn().prepare(sql).expect("prepare projection query");
        let mut query = statement.query([]).expect("query projection table");
        while let Some(row) = query.next().expect("read projection row") {
            let mut values = Vec::new();
            let mut index = 0usize;
            while let Ok(value) = row.get::<_, String>(index) {
                values.push(value);
                index += 1;
            }
            rows.push(format!("{sql} => {}", values.join("|")));
        }
    }
    rows
}

#[test]
fn cli_lifecycle_commands_succeed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let version = rsi(&home, &["version"]);
    assert_success(&version, "rsi version");
    let version_text = stdout(&version);
    assert!(version_text.to_lowercase().contains("rsi"));
    assert!(version_text.contains(env!("CARGO_PKG_VERSION")));

    let create = rsi(
        &home,
        &["task", "create", "--goal", "ship M0", "--id", "t1"],
    );
    assert_success(&create, "rsi task create");

    let status = rsi(&home, &["status", "t1", "--json"]);
    assert_success(&status, "rsi status (created)");
    let status_value: Value =
        serde_json::from_slice(&status.stdout).expect("status --json must be valid JSON");
    assert!(
        status_value.to_string().contains("created"),
        "new task must report created, got {status_value}"
    );

    let transition = rsi(
        &home,
        &["task", "transition", "--id", "t1", "--to", "planning"],
    );
    assert_success(&transition, "rsi task transition");

    let status = rsi(&home, &["status", "t1", "--json"]);
    assert_success(&status, "rsi status (planning)");
    let status_value: Value =
        serde_json::from_slice(&status.stdout).expect("status --json must be valid JSON");
    assert!(
        status_value.to_string().contains("planning"),
        "task must report planning, got {status_value}"
    );

    let events = rsi(&home, &["events", "--limit", "10", "--json"]);
    assert_success(&events, "rsi events");
    let events_value: Value =
        serde_json::from_slice(&events.stdout).expect("events --json must be valid JSON");
    let event_list = events_value
        .as_array()
        .expect("events --json must be a JSON array");
    assert_eq!(event_list.len(), 2);
    assert_eq!(event_list[0]["seq"], 1);
    assert_eq!(event_list[0]["event_type"], "task/created");
    assert_eq!(event_list[1]["seq"], 2);
    assert_eq!(event_list[1]["event_type"], "task/transitioned");
    assert_eq!(event_list[1]["payload"]["from"], "created");
    assert_eq!(event_list[1]["payload"]["to"], "planning");

    let replay = rsi(&home, &["replay", "verify"]);
    assert_success(&replay, "rsi replay verify");

    let doctor = rsi(&home, &["doctor", "--json"]);
    assert_success(&doctor, "rsi doctor --json");
    let report: Value =
        serde_json::from_slice(&doctor.stdout).expect("doctor --json must be valid JSON");
    assert_eq!(report["ok"], true);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["event_count"], 2);
    let checks = report["checks"].as_array().expect("checks array");
    assert!(!checks.is_empty());
    for check in checks {
        assert_eq!(check["ok"], true, "doctor check failed: {check}");
    }
}

#[test]
fn illegal_transition_exits_nonzero_and_appends_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let create = rsi(
        &home,
        &["task", "create", "--goal", "ship M0", "--id", "t1"],
    );
    assert_success(&create, "rsi task create");

    let illegal = rsi(
        &home,
        &["task", "transition", "--id", "t1", "--to", "succeeded"],
    );
    assert!(
        !illegal.status.success(),
        "created -> succeeded must fail\nstdout:\n{}\nstderr:\n{}",
        stdout(&illegal),
        stderr(&illegal),
    );
    assert!(
        stderr(&illegal)
            .to_lowercase()
            .contains("invalid transition"),
        "expected an invalid transition error, got:\n{}",
        stderr(&illegal)
    );

    let status = rsi(&home, &["status", "t1", "--json"]);
    assert_success(&status, "rsi status after rejected transition");
    let status_value: Value =
        serde_json::from_slice(&status.stdout).expect("status --json must be valid JSON");
    assert!(status_value.to_string().contains("created"));

    let events = rsi(&home, &["events", "--limit", "10", "--json"]);
    assert_success(&events, "rsi events after rejected transition");
    let events_value: Value =
        serde_json::from_slice(&events.stdout).expect("events --json must be valid JSON");
    assert_eq!(events_value.as_array().expect("events array").len(), 1);
}

#[test]
fn doctor_json_is_parseable_on_empty_home() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let doctor = rsi(&home, &["doctor", "--json"]);
    assert_success(&doctor, "rsi doctor --json on empty home");
    let report: Value =
        serde_json::from_slice(&doctor.stdout).expect("doctor --json must be valid JSON");
    assert_eq!(report["ok"], true);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["event_count"], 0);

    let checks = report["checks"].as_array().expect("checks array");
    for name in [
        "schema",
        "event_count",
        "head",
        "chain",
        "projection",
        "cas",
        "adapters",
    ] {
        let check = checks
            .iter()
            .find(|check| check["name"] == name)
            .unwrap_or_else(|| panic!("doctor check {name} is missing: {report}"));
        assert_eq!(check["ok"], true, "doctor check {name} failed: {check}");
    }
}

#[test]
fn doctor_json_stays_json_when_the_home_is_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("missing-home");

    let doctor = rsi(&home, &["doctor", "--json"]);
    assert_eq!(
        doctor.status.code(),
        Some(1),
        "doctor --json on a missing home must fail\nstdout:{}\nstderr:{}",
        stdout(&doctor),
        stderr(&doctor),
    );
    let report: Value = serde_json::from_slice(&doctor.stdout)
        .expect("doctor --json must emit JSON even when discovery fails");
    assert_eq!(report["ok"], false);
    assert!(
        report["error"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "expected an error message, got {report}"
    );
}

#[test]
fn status_missing_is_exit_one_and_json_says_not_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let text = rsi(&home, &["status", "missing"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(stdout(&text).contains("not found"));

    let json = rsi(&home, &["status", "missing", "--json"]);
    assert_eq!(json.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&json.stdout)
        .expect("status --json must be valid JSON when missing");
    assert_eq!(value["id"], "missing");
    assert_eq!(value["found"], false);
}

#[test]
fn replay_verify_reports_a_broken_chain_without_rewriting_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let create = rsi(
        &home,
        &["task", "create", "--goal", "ship M0", "--id", "t1"],
    );
    assert_success(&create, "rsi task create");

    {
        let store = rsi_core::store::EventStore::open(home.join("rsi.db")).expect("open store");
        store
            .conn()
            .execute(
                "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
                [],
            )
            .expect("tamper");
    }

    let verify = rsi(&home, &["replay", "verify"]);
    assert_eq!(
        verify.status.code(),
        Some(1),
        "broken chain must fail verification\nstdout:{}\nstderr:{}",
        stdout(&verify),
        stderr(&verify),
    );
    assert!(
        stderr(&verify).contains("chain broken"),
        "expected a chain error, got {}",
        stderr(&verify)
    );

    let store = rsi_core::store::EventStore::open(home.join("rsi.db")).expect("reopen store");
    let events = store.events().expect("events");
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].event_type, "task/tampered",
        "verify must not repair or rewrite the log"
    );
    assert!(store.verify_chain().is_err());
}

#[test]
fn doctor_on_a_truncated_database_fails_and_stays_read_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    let db = home.join("rsi.db");
    assert!(
        fs::metadata(&db).expect("db metadata").len() > 0,
        "init must leave a populated database"
    );

    // Truncate the database in place, leaving the rest of the home intact.
    fs::OpenOptions::new()
        .write(true)
        .open(&db)
        .expect("open db for truncation")
        .set_len(0)
        .expect("truncate db");
    assert_eq!(fs::metadata(&db).expect("truncated metadata").len(), 0);

    let doctor = rsi(&home, &["doctor", "--json"]);
    assert_eq!(
        doctor.status.code(),
        Some(1),
        "doctor must fail on a truncated database\nstdout:\n{}\nstderr:\n{}",
        stdout(&doctor),
        stderr(&doctor),
    );
    let report: Value =
        serde_json::from_slice(&doctor.stdout).expect("doctor --json must stay valid JSON");
    assert_eq!(report["ok"], false);
    let checks = report["checks"].as_array().expect("checks array");
    assert!(
        checks
            .iter()
            .any(|check| check["name"] == "database" && check["ok"] == false),
        "expected a database failure, got {report}"
    );

    assert_eq!(
        fs::metadata(&db).expect("post-doctor metadata").len(),
        0,
        "doctor must not recreate schema or meta rows in a truncated database"
    );
    assert!(
        fs::read(&db).expect("read truncated db").is_empty(),
        "doctor must leave the truncated database byte-for-byte empty"
    );
}

#[test]
fn replay_verify_checks_the_chain_first_and_never_touches_the_projection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);

    assert_success(
        &rsi(
            &home,
            &["task", "create", "--goal", "ship M0", "--id", "t1"],
        ),
        "rsi task create",
    );
    assert_success(
        &rsi(
            &home,
            &["task", "transition", "--id", "t1", "--to", "planning"],
        ),
        "rsi task transition",
    );

    let db = home.join("rsi.db");
    let (before_rows, before_digest) = {
        let store =
            rsi_core::store::EventStore::open_read_only(&db).expect("read-only open before");
        (
            projection_rows(&store),
            store.state_digest().expect("state digest before"),
        )
    };
    assert!(
        before_rows.iter().any(|row| row.contains("'planning'")),
        "the projection should contain the planning task: {before_rows:?}"
    );

    // Tamper with the second event's payload. Its stored hash no longer
    // matches, so replay verify must stop at chain verification.
    {
        let store = rsi_core::store::EventStore::open(&db).expect("open store");
        let changed = store
            .conn()
            .execute(
                "UPDATE events SET payload_json = ?1 WHERE seq = 2",
                [r#"{"from":"created","to":"running","reason":null}"#],
            )
            .expect("tamper payload");
        assert_eq!(changed, 1);
    }

    for attempt in 1..=2 {
        let verify = rsi(&home, &["replay", "verify"]);
        assert_eq!(
            verify.status.code(),
            Some(1),
            "verify attempt {attempt} must fail on a tampered payload\nstdout:\n{}\nstderr:\n{}",
            stdout(&verify),
            stderr(&verify),
        );
        assert!(
            stderr(&verify).contains("chain broken"),
            "verify attempt {attempt} must report a broken chain, got:\n{}",
            stderr(&verify)
        );
    }

    let store =
        rsi_core::store::EventStore::open_read_only(&db).expect("read-only open after verify");
    assert_eq!(
        projection_rows(&store),
        before_rows,
        "replay verify must not rewrite projection table contents"
    );
    assert_eq!(
        store.state_digest().expect("state digest after"),
        before_digest,
        "replay verify must not change the projection digest"
    );
    let events = store.events().expect("events after verify");
    assert_eq!(
        events[1].payload["to"], "running",
        "replay verify must not repair the tampered event log"
    );
}

#[test]
fn replay_verify_and_rebuild_reject_a_rehashed_semantic_forgery() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);
    assert_success(
        &rsi(
            &home,
            &["task", "create", "--goal", "ship M0", "--id", "t1"],
        ),
        "rsi task create",
    );

    // Forge a run/created event whose task does not exist, then repair the hash
    // and meta rows so chain verification alone cannot catch it.
    let mut forged = EventDraft::new(
        "run/created",
        Actor::kernel(),
        serde_json::json!({"task_id": "missing"}),
    );
    forged.event_id = "forged-run-created".to_string();
    forged.task_id = Some("missing".to_string());
    forged.run_id = Some("r1".to_string());
    forged.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
    forge_event(&home.join("rsi.db"), forged);

    {
        let store = EventStore::open(home.join("rsi.db")).expect("open store");
        assert_eq!(
            store
                .verify_chain()
                .expect("the recomputed hash must verify")
                .events,
            2
        );
    }

    let verify = rsi(&home, &["replay", "verify"]);
    assert_eq!(
        verify.status.code(),
        Some(1),
        "semantic forgery must fail replay verify\nstdout:\n{}\nstderr:\n{}",
        stdout(&verify),
        stderr(&verify),
    );
    assert!(
        stderr(&verify).contains("missing"),
        "expected the missing task reference in stderr, got:\n{}",
        stderr(&verify)
    );

    let before_digest = {
        let store =
            EventStore::open_read_only(home.join("rsi.db")).expect("read-only open after verify");
        assert_eq!(
            store.event_count().expect("event count after verify"),
            2,
            "verify must not append or repair events"
        );
        assert_eq!(
            store.entity_status("r1").expect("forged run status"),
            None,
            "verify must not apply the forged run"
        );
        assert_eq!(
            store.entity_status("t1").expect("task status"),
            Some(EntityStatus::Task(TaskStatus::Created))
        );
        store.state_digest().expect("digest after verify")
    };

    let rebuild = rsi(&home, &["replay", "rebuild"]);
    assert_eq!(
        rebuild.status.code(),
        Some(1),
        "semantic forgery must fail replay rebuild\nstdout:\n{}\nstderr:\n{}",
        stdout(&rebuild),
        stderr(&rebuild),
    );

    let store =
        EventStore::open_read_only(home.join("rsi.db")).expect("read-only open after rebuild");
    assert_eq!(
        store.state_digest().expect("digest after rebuild"),
        before_digest,
        "a failed rebuild must leave the projection untouched"
    );
    assert_eq!(
        store.event_count().expect("event count after rebuild"),
        2,
        "a failed rebuild must not rewrite the event log"
    );
    assert_eq!(
        store
            .entity_status("r1")
            .expect("forged run status after rebuild"),
        None
    );
    assert!(
        store.verify_chain().is_ok(),
        "a failed rebuild must leave the forged chain internally consistent"
    );
}

#[test]
fn status_not_found_exit_code_and_json_shape_are_stable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);
    assert_success(
        &rsi(
            &home,
            &["task", "create", "--goal", "ship M0", "--id", "t1"],
        ),
        "rsi task create",
    );

    let text = rsi(&home, &["status", "missing"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(stdout(&text).contains("not found"));

    let missing = rsi(&home, &["status", "missing", "--json"]);
    assert_eq!(missing.status.code(), Some(1));
    let value: Value =
        serde_json::from_slice(&missing.stdout).expect("status --json must be valid JSON");
    assert_eq!(value["id"], "missing");
    assert_eq!(value["found"], false);

    let found = rsi(&home, &["status", "t1", "--json"]);
    assert_eq!(found.status.code(), Some(0));
    let value: Value =
        serde_json::from_slice(&found.stdout).expect("found status --json must be valid JSON");
    assert_eq!(value["id"], "t1");
    assert_eq!(value["type"], "task");
    assert_eq!(value["status"], "created");
}

#[cfg(unix)]
#[test]
fn status_and_events_work_in_a_read_only_home() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);
    assert_success(
        &rsi(
            &home,
            &["task", "create", "--goal", "ship M0", "--id", "t1"],
        ),
        "rsi task create",
    );

    fs::set_permissions(&home, fs::Permissions::from_mode(0o555)).expect("make home read-only");
    let status = rsi(&home, &["status", "t1", "--json"]);
    let events = rsi(&home, &["events", "--json"]);
    fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).expect("restore home");

    assert_success(&status, "rsi status on a read-only home");
    let status_value: Value =
        serde_json::from_slice(&status.stdout).expect("status --json must be valid JSON");
    assert_eq!(status_value["id"], "t1");
    assert_eq!(status_value["type"], "task");
    assert_eq!(status_value["status"], "created");

    assert_success(&events, "rsi events on a read-only home");
    let events_value: Value =
        serde_json::from_slice(&events.stdout).expect("events --json must be valid JSON");
    assert_eq!(
        events_value.as_array().expect("events array").len(),
        1,
        "events must be readable without write access"
    );

    assert!(
        !home.join("rsi.db-wal").exists() && !home.join("rsi.db-shm").exists(),
        "read-only commands must not create WAL/SHM sidecars"
    );
}

#[test]
fn doctor_and_replay_verify_leave_a_clean_database_untouched() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("rsi-home");
    init_home(&home);
    assert_success(
        &rsi(
            &home,
            &["task", "create", "--goal", "ship M0", "--id", "t1"],
        ),
        "rsi task create",
    );

    let entries = |path: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(path)
            .expect("read home")
            .map(|entry| {
                entry
                    .expect("directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    };

    let db = home.join("rsi.db");
    let before_bytes = fs::read(&db).expect("read database before diagnostics");
    let before_entries = entries(&home);

    assert_success(&rsi(&home, &["doctor"]), "rsi doctor");
    assert_eq!(
        fs::read(&db).expect("read database after doctor"),
        before_bytes,
        "doctor must not modify the database file"
    );
    assert_eq!(
        entries(&home),
        before_entries,
        "doctor must not create WAL/SHM sidecars"
    );

    assert_success(&rsi(&home, &["replay", "verify"]), "rsi replay verify");
    assert_eq!(
        fs::read(&db).expect("read database after replay verify"),
        before_bytes,
        "replay verify must not modify the database file"
    );
    assert_eq!(
        entries(&home),
        before_entries,
        "replay verify must not create WAL/SHM sidecars"
    );
    assert!(!home.join("rsi.db-wal").exists());
    assert!(!home.join("rsi.db-shm").exists());
}
