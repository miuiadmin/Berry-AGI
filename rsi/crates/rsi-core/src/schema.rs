//! SQLite schema for the event log and read projections. The event log is the
//! sole ordering authority; projections are rebuildable from it.

pub const SCHEMA_VERSION: i64 = 1;

pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS events (
    seq         INTEGER PRIMARY KEY,
    event_id    TEXT NOT NULL UNIQUE,
    event_type  TEXT NOT NULL,
    actor_kind  TEXT NOT NULL,
    actor_id    TEXT NOT NULL,
    task_id     TEXT,
    run_id      TEXT,
    attempt_id  TEXT,
    step_id     TEXT,
    payload_json TEXT NOT NULL,
    prev_hash   TEXT NOT NULL,
    hash        TEXT NOT NULL UNIQUE,
    recorded_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS events_task_id ON events(task_id, seq);
CREATE INDEX IF NOT EXISTS events_run_id ON events(run_id, seq);
CREATE INDEX IF NOT EXISTS events_type ON events(event_type, seq);

CREATE TABLE IF NOT EXISTS tasks (
    task_id     TEXT PRIMARY KEY,
    goal        TEXT NOT NULL,
    parent_id   TEXT,
    status      TEXT NOT NULL,
    updated_seq INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS runs (
    run_id      TEXT PRIMARY KEY,
    task_id     TEXT NOT NULL,
    status      TEXT NOT NULL,
    updated_seq INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS steps (
    step_id     TEXT PRIMARY KEY,
    run_id      TEXT NOT NULL,
    kind        TEXT NOT NULL,
    status      TEXT NOT NULL,
    updated_seq INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS proposals (
    proposal_id TEXT PRIMARY KEY,
    status      TEXT NOT NULL,
    updated_seq INTEGER NOT NULL
);
"#;

pub const META_SCHEMA_VERSION: &str = "schema_version";
pub const META_EVENT_COUNT: &str = "event_count";
pub const META_HEAD_HASH: &str = "head_hash";
pub const META_CREATED_AT: &str = "created_at";
