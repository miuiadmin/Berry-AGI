//! Append-only event store and SQLite projection. One transaction covers the
//! event row, chain metadata, and projection update.
//!
//! Opening an existing database never creates schema: [`EventStore::create`] is
//! the only constructor that initializes tables and meta defaults.
//! [`EventStore::open_read_only`] is used by diagnostics: it never opens the
//! original database file, and copies a stable snapshot into a temporary
//! directory instead of touching the original or its sidecars.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Row, Transaction, TransactionBehavior, params,
};
use tempfile::TempDir;

use crate::error::{OrsiError, Result};
use crate::event::{GENESIS_HASH, compute_event_hash, verify_event_hash};
use crate::projection;
use crate::schema;
use crate::types::{Actor, ActorKind, EntityStatus, Event, EventDraft};

pub struct EventStore {
    conn: Connection,
    path: Option<PathBuf>,
    /// Keeps the temporary snapshot directory alive for the lifetime of a
    /// read-only store that had to copy a live WAL database. Declared after
    /// `conn` so the connection is dropped before the directory is removed.
    _snapshot_dir: Option<TempDir>,
}

pub struct AppendResult {
    pub event: Event,
    pub appended: bool,
}

pub struct ChainReport {
    pub events: u64,
    pub head_hash: String,
}

/// A single read-transaction view of the database: chain metadata, event rows,
/// and the projected state digest are all captured atomically.
pub struct StoreSnapshot {
    pub meta_schema_version: Option<String>,
    pub meta_event_count: Option<String>,
    pub meta_head_hash: Option<String>,
    pub event_count: u64,
    pub head: Option<Event>,
    pub events: Vec<Event>,
    pub state_digest: String,
}

impl StoreSnapshot {
    /// Verify the captured chain without touching the database again.
    pub fn verify_chain(&self) -> Result<ChainReport> {
        verify_event_list(
            &self.events,
            self.meta_event_count.as_deref(),
            self.meta_head_hash.as_deref(),
        )
    }
}

const EVENT_FIELDS: &str = "seq, event_id, event_type, actor_kind, actor_id, task_id, run_id, \
     attempt_id, step_id, payload_json, prev_hash, hash, recorded_at";

impl EventStore {
    /// Create a database, including schema and meta defaults. This is the only
    /// constructor that runs DDL.
    ///
    /// An existing file is validated before anything is initialized: an
    /// unknown schema version or a missing table/meta key is an error. Without
    /// that check `CREATE TABLE IF NOT EXISTS` / `INSERT OR IGNORE` would
    /// silently report success on a database this build cannot understand.
    pub fn create(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        Self::preflight_create(&path)?;
        let existed = path.is_file();
        let conn = Connection::open(&path)?;
        if existed {
            validate_initialized(&conn, &path)?;
        }
        initialize(&conn)?;
        Ok(Self {
            conn,
            path: Some(path),
            _snapshot_dir: None,
        })
    }

    /// Refuse to create a database when a missing main file still has a
    /// non-empty WAL. Opening the new file would let SQLite discard that WAL.
    pub fn preflight_create(path: &Path) -> Result<()> {
        reject_orphaned_wal(path)?;
        reject_empty_database(path)
    }

    /// Open an already initialized database for read/write use. Never creates
    /// schema; a missing schema or meta key is an error.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        reject_empty_database(&path)?;
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_millis(5_000))?;
        validate_initialized(&conn, &path)?;
        Ok(Self {
            conn,
            path: Some(path),
            _snapshot_dir: None,
        })
    }

    /// Open an existing database without allowing any data change. The
    /// original file is never opened by SQLite: a stable copy of the database
    /// and its existing `-wal`/`-shm` sidecars is taken into a temporary
    /// directory. The main database and every sidecar must have identical
    /// `(len, mtime, dev, ino)` before and after the copy; otherwise the copy is
    /// discarded and retried. Once the copy is stable, a copy without a WAL is
    /// opened `READ_ONLY`, while a copy with a WAL is opened read/write so SQLite
    /// can recover the WAL, then pinned with `PRAGMA query_only = ON`.
    ///
    /// A zero-length main database is rejected before any sidecar is inspected:
    /// opening it can discard a WAL that still holds committed rows.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let metadata = fs::metadata(&path).map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                OrsiError::NotFound(format!("orsi database: {}", path.display()))
            } else {
                OrsiError::Io(error)
            }
        })?;
        if !metadata.is_file() {
            return Err(OrsiError::NotFound(format!(
                "orsi database is not a file: {}",
                path.display()
            )));
        }
        if metadata.len() == 0 {
            return Err(OrsiError::Message(format!(
                "orsi database is empty: {}",
                path.display()
            )));
        }

        let snapshot = TempDir::new()?;
        let snapshot_db = snapshot.path().join("orsi.db");
        for _ in 0..SNAPSHOT_ATTEMPTS {
            let before = snapshot_signature(&path)?;
            remove_snapshot_copy(&snapshot_db)?;
            match copy_snapshot(&path, &snapshot_db) {
                Ok(()) => {}
                // The source vanished mid-copy; retry against its new state.
                Err(error) if is_not_found(&error) => continue,
                Err(error) => return Err(error),
            }
            let after = snapshot_signature(&path)?;
            if before != after {
                continue;
            }

            let has_wal = after.1.is_some();
            // A copied wal-index can describe frames that are absent from the
            // copied WAL if a writer advanced it between the two copies.
            // Dropping the copied shm makes SQLite rebuild the index from the
            // copied WAL, so the snapshot cannot report SQLITE_CORRUPT.
            remove_file_if_exists(&sidecar_path(&snapshot_db, "-shm"))?;
            let conn = open_snapshot_connection(&snapshot_db, has_wal)?;
            validate_initialized(&conn, &path)?;
            return Ok(Self {
                conn,
                path: Some(path),
                _snapshot_dir: Some(snapshot),
            });
        }

        Err(OrsiError::Message(
            "database is changing; retry".to_string(),
        ))
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        initialize(&conn)?;
        Ok(Self {
            conn,
            path: None,
            _snapshot_dir: None,
        })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Validate tables and meta keys without taking a write lock. Read-only
    /// surfaces also run this against the temporary snapshot that
    /// [`EventStore::open_read_only`] opens, so a database this build cannot
    /// understand is rejected instead of being reported as healthy.
    pub fn validate_schema(&self) -> Result<()> {
        let fallback = Path::new("<memory>");
        let path = self.path.as_deref().unwrap_or(fallback);
        validate_initialized(&self.conn, path)
    }

    pub fn append(&mut self, draft: EventDraft) -> Result<AppendResult> {
        self.append_guarded(|_| Ok(draft))
    }

    /// Append an event built inside the same IMMEDIATE transaction that guards
    /// the chain. The closure receives the transaction so a command can inspect
    /// projected state and produce its draft atomically with the append.
    pub fn append_guarded<F>(&mut self, build: F) -> Result<AppendResult>
    where
        F: FnOnce(&Transaction<'_>) -> Result<EventDraft>,
    {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;

        // Verify the complete chain before any event is built or assigned a
        // seq/hash. Head-only checks cannot see a tampered middle row whose
        // meta count and head still happen to agree.
        let report = verify_chain_in(&tx)?;

        // The online projection must equal a fresh fold of the event log.
        // Otherwise a command would be validated against state the log cannot
        // reproduce, so refuse the append until an explicit replay rebuild.
        verify_projection_in(&tx)?;

        let draft = build(&tx)?;

        let existing = tx
            .query_row(
                &format!("SELECT {EVENT_FIELDS} FROM events WHERE event_id = ?1"),
                [&draft.event_id],
                read_event_row,
            )
            .optional()?;
        if let Some(raw) = existing {
            let stored = raw.into_event()?;
            if !verify_event_hash(&stored)? {
                return Err(OrsiError::ChainBroken {
                    seq: stored.seq,
                    reason: "stored event hash does not match its content".to_string(),
                });
            }
            let derived = compute_event_hash(stored.seq, &stored.prev_hash, &draft)?;
            if derived == stored.hash {
                return Ok(AppendResult {
                    event: stored,
                    appended: false,
                });
            }
            return Err(OrsiError::EventIdConflict(draft.event_id));
        }

        let (seq, prev_hash) = (report.events + 1, report.head_hash);
        let hash = compute_event_hash(seq, &prev_hash, &draft)?;
        let payload_json = serde_json::to_string(&draft.payload)?;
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

        tx.execute(
            &format!(
                "INSERT INTO events ({EVENT_FIELDS}) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
            ),
            params![
                event.seq as i64,
                event.event_id,
                event.event_type,
                actor_kind_str(event.actor.kind),
                event.actor.id,
                event.task_id,
                event.run_id,
                event.attempt_id,
                event.step_id,
                payload_json,
                event.prev_hash,
                event.hash,
                event.recorded_at,
            ],
        )?;

        projection::apply_event(&tx, &event)?;
        set_meta(&tx, schema::META_EVENT_COUNT, &event.seq.to_string())?;
        set_meta(&tx, schema::META_HEAD_HASH, &event.hash)?;
        tx.commit()?;

        Ok(AppendResult {
            event,
            appended: true,
        })
    }

    pub fn events(&self) -> Result<Vec<Event>> {
        read_all_events(&self.conn)
    }

    pub fn head(&self) -> Result<Option<Event>> {
        head_in(&self.conn)
    }

    pub fn event_count(&self) -> Result<u64> {
        event_count_in(&self.conn)
    }

    /// Verify the whole chain from one read transaction, so events and meta
    /// cannot be observed at different moments.
    pub fn verify_chain(&self) -> Result<ChainReport> {
        let tx = self.conn.unchecked_transaction()?;
        let result = verify_chain_in(&tx);
        tx.rollback()?;
        result
    }

    /// Capture meta, count, head, events, and state digest in one read
    /// transaction for diagnostics.
    pub fn snapshot(&self) -> Result<StoreSnapshot> {
        let tx = self.conn.unchecked_transaction()?;
        let result = snapshot_in(&tx);
        tx.rollback()?;
        result
    }

    /// Verify the chain and rebuild the projection inside one write
    /// transaction; a broken chain rolls back without clearing projection rows.
    pub fn rebuild_projection(&mut self) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        verify_chain_in(&tx)?;
        projection::reset(&tx)?;
        let events = read_all_events(&tx)?;
        for event in &events {
            projection::apply_event(&tx, event)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn state_digest(&self) -> Result<String> {
        let tx = self.conn.unchecked_transaction()?;
        let digest = projection::state_digest(&tx)?;
        tx.rollback()?;
        Ok(digest)
    }

    pub fn entity_status(&self, id: &str) -> Result<Option<EntityStatus>> {
        projection::entity_status(&self.conn, id)
    }
}

fn initialize(conn: &Connection) -> Result<()> {
    configure(conn)?;
    conn.execute_batch(schema::SCHEMA_SQL)?;

    let defaults = [
        (
            schema::META_SCHEMA_VERSION,
            schema::SCHEMA_VERSION.to_string(),
        ),
        (schema::META_EVENT_COUNT, "0".to_string()),
        (schema::META_HEAD_HASH, GENESIS_HASH.to_string()),
        (schema::META_CREATED_AT, chrono::Utc::now().to_rfc3339()),
    ];
    for (key, value) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
    }
    Ok(())
}

fn configure(conn: &Connection) -> Result<()> {
    // The schema declares no foreign keys, so no foreign_keys pragma is set.
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA busy_timeout = 5000;",
    )?;
    Ok(())
}

/// Append a suffix to the full database file name, as SQLite names its
/// sidecars: `orsi.db` -> `orsi.db-wal`. `Path::with_extension` would replace
/// an existing extension instead of appending.
fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Number of stable-copy attempts before reporting a changing database.
const SNAPSHOT_ATTEMPTS: usize = 5;

/// A file's identity and size at one instant. Two snapshots are stable when
/// every value matches, which rules out a checkpoint or append between the
/// metadata reads surrounding a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FileSignature {
    len: u64,
    modified: Option<SystemTime>,
    dev: u64,
    ino: u64,
}

type SnapshotSignature = (
    Option<FileSignature>,
    Option<FileSignature>,
    Option<FileSignature>,
);

fn file_signature(path: &Path) -> Result<Option<FileSignature>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(FileSignature {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            dev: metadata_dev(&metadata),
            ino: metadata_ino(&metadata),
        })),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(OrsiError::Io(error)),
    }
}

#[cfg(unix)]
fn metadata_dev(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    metadata.dev()
}

#[cfg(unix)]
fn metadata_ino(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    metadata.ino()
}

#[cfg(not(unix))]
fn metadata_dev(_metadata: &fs::Metadata) -> u64 {
    0
}

#[cfg(not(unix))]
fn metadata_ino(_metadata: &fs::Metadata) -> u64 {
    0
}

fn snapshot_signature(path: &Path) -> Result<SnapshotSignature> {
    Ok((
        file_signature(path)?,
        file_signature(&sidecar_path(path, "-wal"))?,
        file_signature(&sidecar_path(path, "-shm"))?,
    ))
}

/// A zero-length main database may still have a WAL holding committed rows.
/// SQLite can discard that WAL while opening the database, so reject it before
/// any connection is created. A missing file is left for the constructor to
/// report (or create).
fn reject_empty_database(path: &Path) -> Result<()> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() == 0 => Err(OrsiError::Message(format!(
            "orsi database is empty: {}",
            path.display()
        ))),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(OrsiError::Io(error)),
    }
}

/// A missing main database with a non-empty WAL may still hold the only copy
/// of committed events. Creating a fresh database would make SQLite discard
/// that WAL, so refuse before any connection is opened.
fn reject_orphaned_wal(path: &Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    let wal = sidecar_path(path, "-wal");
    match fs::metadata(&wal) {
        Ok(metadata) if metadata.len() > 0 => Err(OrsiError::Message(format!(
            "orsi database is missing but its WAL is not empty: {}; move the WAL aside before init",
            wal.display()
        ))),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(OrsiError::Io(error)),
    }
}

fn is_not_found(error: &OrsiError) -> bool {
    matches!(error, OrsiError::Io(io) if io.kind() == ErrorKind::NotFound)
}

/// Copy the main database and any existing sidecars into the snapshot
/// directory. A sidecar that disappears between `is_file` and the copy is
/// treated as an unstable source by the caller.
fn copy_snapshot(source: &Path, snapshot_db: &Path) -> Result<()> {
    copy_snapshot_file(source, snapshot_db)?;
    for suffix in ["-wal", "-shm"] {
        let sidecar = sidecar_path(source, suffix);
        if sidecar.is_file() {
            copy_snapshot_file(&sidecar, &sidecar_path(snapshot_db, suffix))?;
        }
    }
    Ok(())
}

fn remove_snapshot_copy(snapshot_db: &Path) -> Result<()> {
    remove_file_if_exists(snapshot_db)?;
    for suffix in ["-wal", "-shm"] {
        remove_file_if_exists(&sidecar_path(snapshot_db, suffix))?;
    }
    Ok(())
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(OrsiError::Io(error)),
    }
}

/// Open the copied database without ever giving SQLite a handle to the
/// original. A WAL copy is opened read/write so SQLite can recover committed
/// frames, then `query_only` rejects every SQL-level write.
fn open_snapshot_connection(snapshot_db: &Path, has_wal: bool) -> Result<Connection> {
    let flags = if has_wal {
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
    };
    let conn = Connection::open_with_flags(snapshot_db, flags)?;
    conn.busy_timeout(Duration::from_millis(5_000))?;
    conn.execute_batch("PRAGMA query_only = ON;")?;
    Ok(conn)
}

fn copy_snapshot_file(source: &Path, destination: &Path) -> Result<()> {
    fs::copy(source, destination)?;
    // `fs::copy` preserves permissions; a database in a read-only home is not
    // writable, but the copy must be so SQLite can recover the WAL. Only the
    // owner write bit is added: `Permissions::set_readonly(false)` would widen
    // the file to mode 0666 on Unix.
    make_owner_writable(destination)?;
    Ok(())
}

#[cfg(unix)]
fn make_owner_writable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)?.permissions();
    let mode = permissions.mode();
    if mode & 0o200 == 0 {
        permissions.set_mode(mode | 0o200);
        fs::set_permissions(path, permissions)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn make_owner_writable(path: &Path) -> Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions)?;
    }
    Ok(())
}

const REQUIRED_TABLES: [&str; 6] = ["meta", "events", "tasks", "runs", "steps", "proposals"];

fn validate_initialized(conn: &Connection, path: &Path) -> Result<()> {
    for table in REQUIRED_TABLES {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(OrsiError::Message(format!(
                "orsi database is not initialized (missing table {table}): {}",
                path.display()
            )));
        }
    }

    for key in [
        schema::META_SCHEMA_VERSION,
        schema::META_EVENT_COUNT,
        schema::META_HEAD_HASH,
    ] {
        if meta_string(conn, key)?.is_none() {
            return Err(OrsiError::Message(format!(
                "orsi database is not initialized (missing meta key {key}): {}",
                path.display()
            )));
        }
    }

    let version_raw = meta_string(conn, schema::META_SCHEMA_VERSION)?
        .ok_or_else(|| OrsiError::Message("meta schema_version is missing".to_string()))?;
    let version = version_raw.parse::<i64>().map_err(|_| {
        OrsiError::Message(format!(
            "orsi database has an invalid schema_version: {version_raw}"
        ))
    })?;
    if version != schema::SCHEMA_VERSION {
        return Err(OrsiError::Message(format!(
            "orsi database schema version {version} does not match supported version {}",
            schema::SCHEMA_VERSION
        )));
    }
    Ok(())
}

fn verify_chain_in(tx: &Transaction<'_>) -> Result<ChainReport> {
    let events = read_all_events(tx)?;
    let meta_count = meta_string(tx, schema::META_EVENT_COUNT)?;
    let meta_head = meta_string(tx, schema::META_HEAD_HASH)?;
    verify_event_list(&events, meta_count.as_deref(), meta_head.as_deref())
}

/// Compare the online projection with a fresh fold of the event log. Replay
/// goes through `projection::reset` + `projection::apply_event` directly; using
/// [`EventStore::append`] here would re-enter the guard it is meant to verify.
fn verify_projection_in(tx: &Transaction<'_>) -> Result<()> {
    let events = read_all_events(tx)?;
    let stored_digest = projection::state_digest(tx)?;

    let replay = EventStore::open_in_memory()?;
    let replay_tx = replay.conn.unchecked_transaction()?;
    projection::reset(&replay_tx)?;
    for event in &events {
        projection::apply_event(&replay_tx, event).map_err(|error| {
            OrsiError::ProjectionMismatch(format!(
                "event log replay failed at seq {}: {error}; run `orsi replay rebuild` before \
                 appending",
                event.seq
            ))
        })?;
    }
    let replayed_digest = projection::state_digest(&replay_tx)?;
    replay_tx.rollback()?;

    if replayed_digest != stored_digest {
        return Err(OrsiError::ProjectionMismatch(format!(
            "online projection digest {stored_digest} does not match replay {replayed_digest}; \
             run `orsi replay rebuild` before appending"
        )));
    }
    Ok(())
}

fn verify_event_list(
    events: &[Event],
    meta_count: Option<&str>,
    meta_head: Option<&str>,
) -> Result<ChainReport> {
    let mut prev_hash = GENESIS_HASH.to_string();
    for (expected_seq, event) in (1_u64..).zip(events.iter()) {
        if event.seq != expected_seq {
            return Err(OrsiError::ChainBroken {
                seq: event.seq,
                reason: format!("expected seq {expected_seq}, found {}", event.seq),
            });
        }
        if event.prev_hash != prev_hash {
            return Err(OrsiError::ChainBroken {
                seq: event.seq,
                reason: "prev_hash does not match the preceding hash".to_string(),
            });
        }
        let computed = compute_event_hash(event.seq, &event.prev_hash, &event.draft())?;
        if computed != event.hash {
            return Err(OrsiError::ChainBroken {
                seq: event.seq,
                reason: "stored hash does not match the recomputed hash".to_string(),
            });
        }
        prev_hash = event.hash.clone();
    }

    let count = events.len() as u64;
    let head_hash = match events.last() {
        Some(event) => event.hash.clone(),
        None => GENESIS_HASH.to_string(),
    };

    let meta_count = match meta_count {
        Some(value) => value.parse::<u64>().map_err(|_| OrsiError::ChainBroken {
            seq: count,
            reason: format!("meta event_count is not a number: {value}"),
        })?,
        None => {
            return Err(OrsiError::ChainBroken {
                seq: count,
                reason: "meta event_count is missing".to_string(),
            });
        }
    };
    if meta_count != count {
        return Err(OrsiError::ChainBroken {
            seq: count,
            reason: format!("meta event_count {meta_count} does not match {count} events"),
        });
    }

    let meta_head = match meta_head {
        Some(value) => value,
        None => {
            return Err(OrsiError::ChainBroken {
                seq: count,
                reason: "meta head_hash is missing".to_string(),
            });
        }
    };
    if meta_head != head_hash {
        return Err(OrsiError::ChainBroken {
            seq: count,
            reason: "meta head_hash does not match the actual head".to_string(),
        });
    }

    Ok(ChainReport {
        events: count,
        head_hash,
    })
}

fn snapshot_in(tx: &Transaction<'_>) -> Result<StoreSnapshot> {
    let meta_schema_version = meta_string(tx, schema::META_SCHEMA_VERSION)?;
    let meta_event_count = meta_string(tx, schema::META_EVENT_COUNT)?;
    let meta_head_hash = meta_string(tx, schema::META_HEAD_HASH)?;
    let event_count = event_count_in(tx)?;
    let head = head_in(tx)?;
    let events = read_all_events(tx)?;
    let state_digest = projection::state_digest(tx)?;
    Ok(StoreSnapshot {
        meta_schema_version,
        meta_event_count,
        meta_head_hash,
        event_count,
        head,
        events,
        state_digest,
    })
}

fn read_all_events(conn: &Connection) -> Result<Vec<Event>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {EVENT_FIELDS} FROM events ORDER BY seq ASC"
    ))?;
    let rows = statement.query_map([], read_event_row)?;
    let mut events = Vec::new();
    for row in rows {
        events.push(row?.into_event()?);
    }
    Ok(events)
}

fn head_in(conn: &Connection) -> Result<Option<Event>> {
    let raw = conn
        .query_row(
            &format!("SELECT {EVENT_FIELDS} FROM events ORDER BY seq DESC LIMIT 1"),
            [],
            read_event_row,
        )
        .optional()?;
    match raw {
        Some(raw) => Ok(Some(raw.into_event()?)),
        None => Ok(None),
    }
}

fn event_count_in(conn: &Connection) -> Result<u64> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))?;
    u64::try_from(count).map_err(|_| OrsiError::Message(format!("invalid event count: {count}")))
}

fn meta_string(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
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

fn parse_actor_kind(value: &str) -> Result<ActorKind> {
    Ok(match value {
        "user" => ActorKind::User,
        "agent" => ActorKind::Agent,
        "kernel" => ActorKind::Kernel,
        "adapter" => ActorKind::Adapter,
        "system" => ActorKind::System,
        other => {
            return Err(OrsiError::Message(format!("unknown actor kind: {other}")));
        }
    })
}

struct RawEvent {
    seq: i64,
    event_id: String,
    event_type: String,
    actor_kind: String,
    actor_id: String,
    task_id: Option<String>,
    run_id: Option<String>,
    attempt_id: Option<String>,
    step_id: Option<String>,
    payload_json: String,
    prev_hash: String,
    hash: String,
    recorded_at: String,
}

impl RawEvent {
    fn into_event(self) -> Result<Event> {
        let seq = u64::try_from(self.seq)
            .map_err(|_| OrsiError::Message(format!("invalid event seq: {}", self.seq)))?;
        let payload = serde_json::from_str(&self.payload_json)?;
        Ok(Event {
            seq,
            event_id: self.event_id,
            event_type: self.event_type,
            actor: Actor {
                kind: parse_actor_kind(&self.actor_kind)?,
                id: self.actor_id,
            },
            task_id: self.task_id,
            run_id: self.run_id,
            attempt_id: self.attempt_id,
            step_id: self.step_id,
            payload,
            prev_hash: self.prev_hash,
            hash: self.hash,
            recorded_at: self.recorded_at,
        })
    }
}

fn read_event_row(row: &Row<'_>) -> rusqlite::Result<RawEvent> {
    Ok(RawEvent {
        seq: row.get(0)?,
        event_id: row.get(1)?,
        event_type: row.get(2)?,
        actor_kind: row.get(3)?,
        actor_id: row.get(4)?,
        task_id: row.get(5)?,
        run_id: row.get(6)?,
        attempt_id: row.get(7)?,
        step_id: row.get(8)?,
        payload_json: row.get(9)?,
        prev_hash: row.get(10)?,
        hash: row.get(11)?,
        recorded_at: row.get(12)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical::sha256_hex;
    use crate::types::TaskStatus;

    fn draft(
        event_id: &str,
        event_type: &str,
        actor: Actor,
        payload: serde_json::Value,
    ) -> EventDraft {
        let mut draft = EventDraft::new(event_type, actor, payload);
        draft.event_id = event_id.to_string();
        draft.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
        draft
    }

    fn task_created(event_id: &str, goal: &str) -> EventDraft {
        draft(
            event_id,
            "task/created",
            Actor::kernel(),
            serde_json::json!({"goal": goal, "parent_id": null}),
        )
        .with_task("t1")
    }

    fn file_hash(path: &Path) -> Result<String> {
        Ok(sha256_hex(&fs::read(path)?))
    }

    fn directory_entries(path: &Path) -> Result<Vec<String>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            entries.push(entry?.file_name().to_string_lossy().into_owned());
        }
        entries.sort();
        Ok(entries)
    }

    #[test]
    fn empty_chain_verifies() -> Result<()> {
        let store = EventStore::open_in_memory()?;
        assert_eq!(store.event_count()?, 0);
        assert!(store.head()?.is_none());
        assert!(store.events()?.is_empty());
        let report = store.verify_chain()?;
        assert_eq!(report.events, 0);
        assert_eq!(report.head_hash, GENESIS_HASH);
        Ok(())
    }

    #[test]
    fn append_links_chain_and_is_idempotent() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        let first = store.append(task_created("e1", "g"))?;
        assert!(first.appended);
        assert_eq!(first.event.seq, 1);
        assert_eq!(first.event.prev_hash, GENESIS_HASH);

        let second = store.append(
            draft(
                "e2",
                "task/transitioned",
                Actor::agent("a1"),
                serde_json::json!({"from": "created", "to": "planning", "reason": null}),
            )
            .with_task("t1"),
        )?;
        assert!(second.appended);
        assert_eq!(second.event.seq, 2);
        assert_eq!(second.event.prev_hash, first.event.hash);

        let repeated = store.append(task_created("e1", "g"))?;
        assert!(!repeated.appended);
        assert_eq!(repeated.event.hash, first.event.hash);
        assert_eq!(store.event_count()?, 2);

        let events = store.events()?;
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].actor, Actor::agent("a1"));
        assert_eq!(
            events[1].payload,
            serde_json::json!({"from": "created", "to": "planning", "reason": null})
        );

        let report = store.verify_chain()?;
        assert_eq!(report.events, 2);
        assert_eq!(report.head_hash, second.event.hash);
        assert_eq!(
            store.entity_status("t1")?,
            Some(EntityStatus::Task(TaskStatus::Planning))
        );
        Ok(())
    }

    #[test]
    fn same_event_id_with_different_content_conflicts() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        let conflicted = store.append(task_created("e1", "other"));
        assert!(matches!(conflicted, Err(OrsiError::EventIdConflict(_))));
        assert_eq!(store.event_count()?, 1);
        assert!(store.verify_chain().is_ok());
        Ok(())
    }

    #[test]
    fn projection_failure_rolls_back() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        let result = store.append(
            draft(
                "e1",
                "task/transitioned",
                Actor::kernel(),
                serde_json::json!({"to": "planning", "reason": null}),
            )
            .with_task("missing"),
        );
        assert!(matches!(result, Err(OrsiError::NotFound(_))));
        assert_eq!(store.event_count()?, 0);
        assert!(store.head()?.is_none());
        assert!(store.verify_chain().is_ok());
        Ok(())
    }

    #[test]
    fn rebuild_reproduces_digest() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        let before = store.state_digest()?;
        store.rebuild_projection()?;
        assert_eq!(store.state_digest()?, before);
        assert_eq!(store.verify_chain()?.events, 1);
        Ok(())
    }

    #[test]
    fn verify_detects_tampering() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        store.conn().execute(
            "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
            [],
        )?;
        assert!(matches!(
            store.verify_chain(),
            Err(OrsiError::ChainBroken { seq: 1, .. })
        ));
        Ok(())
    }

    #[test]
    fn verify_detects_meta_mismatch() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        set_meta(store.conn(), schema::META_EVENT_COUNT, "9")?;
        assert!(matches!(
            store.verify_chain(),
            Err(OrsiError::ChainBroken { .. })
        ));
        Ok(())
    }

    #[test]
    fn snapshot_captures_meta_events_and_digest() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        let appended = store.append(task_created("e1", "g"))?;
        let snapshot = store.snapshot()?;
        assert_eq!(snapshot.event_count, 1);
        assert_eq!(snapshot.events.len(), 1);
        assert_eq!(
            snapshot.head.as_ref().map(|event| event.hash.as_str()),
            Some(appended.event.hash.as_str())
        );
        assert_eq!(snapshot.meta_event_count.as_deref(), Some("1"));
        assert_eq!(snapshot.meta_schema_version.as_deref(), Some("1"));
        assert_eq!(snapshot.state_digest, store.state_digest()?);
        assert!(snapshot.verify_chain().is_ok());
        Ok(())
    }

    #[test]
    fn append_guarded_builds_draft_inside_transaction() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        let result = store.append_guarded(|tx| {
            let count: i64 = tx.query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))?;
            Ok(task_created("e1", &format!("g{count}")))
        })?;
        assert!(result.appended);
        assert_eq!(result.event.seq, 1);
        assert_eq!(store.event_count()?, 1);
        assert_eq!(
            store.events()?[0].payload,
            serde_json::json!({"goal": "g0", "parent_id": null})
        );
        Ok(())
    }

    #[test]
    fn append_guarded_propagates_build_error_without_appending() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        let result = store.append_guarded(|_| Err(OrsiError::Message("build failed".to_string())));
        assert!(matches!(result, Err(OrsiError::Message(_))));
        assert_eq!(store.event_count()?, 0);
        assert!(store.verify_chain().is_ok());
        Ok(())
    }

    #[test]
    fn append_refuses_truncated_tail() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        let mut second = task_created("e2", "g");
        second.task_id = Some("t2".to_string());
        store.append(second)?;
        store
            .conn()
            .execute("DELETE FROM events WHERE seq = 2", [])?;

        let mut third = task_created("e3", "g");
        third.task_id = Some("t3".to_string());
        let result = store.append(third);
        assert!(matches!(result, Err(OrsiError::ChainBroken { .. })));
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    #[test]
    fn append_refuses_meta_count_mismatch() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        set_meta(store.conn(), schema::META_EVENT_COUNT, "9")?;
        let result = store.append(task_created("e2", "g"));
        assert!(matches!(result, Err(OrsiError::ChainBroken { .. })));
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    #[test]
    fn append_refuses_meta_head_mismatch() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        set_meta(store.conn(), schema::META_HEAD_HASH, GENESIS_HASH)?;
        let result = store.append(task_created("e2", "g"));
        assert!(matches!(result, Err(OrsiError::ChainBroken { .. })));
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    #[test]
    fn append_refuses_corrupted_duplicate_row() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        store.conn().execute(
            "UPDATE events SET event_type = 'task/tampered' WHERE event_id = 'e1'",
            [],
        )?;
        let result = store.append(task_created("e1", "g"));
        assert!(matches!(result, Err(OrsiError::ChainBroken { seq: 1, .. })));
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    #[test]
    fn rebuild_projection_refuses_broken_chain_without_clearing_state() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        store.conn().execute(
            "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
            [],
        )?;

        let result = store.rebuild_projection();
        assert!(matches!(result, Err(OrsiError::ChainBroken { seq: 1, .. })));
        assert_eq!(
            store.entity_status("t1")?,
            Some(EntityStatus::Task(TaskStatus::Created))
        );
        Ok(())
    }

    #[test]
    fn open_rejects_uninitialized_database_without_creating_schema() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("empty.db");
        std::fs::write(&path, b"")?;

        assert!(EventStore::open(&path).is_err());
        assert_eq!(std::fs::metadata(&path)?.len(), 0);
        Ok(())
    }

    #[test]
    fn create_initializes_and_open_reopens() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        let store = EventStore::open(&path)?;
        assert_eq!(store.event_count()?, 1);
        assert_eq!(store.verify_chain()?.events, 1);
        Ok(())
    }

    #[test]
    fn read_only_store_rejects_writes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        let store = EventStore::open_read_only(&path)?;
        assert_eq!(store.event_count()?, 1);
        assert!(
            store
                .conn()
                .execute("INSERT INTO meta (key, value) VALUES ('x', 'y')", [])
                .is_err()
        );
        assert!(store.conn().execute("DELETE FROM events", []).is_err());
        assert!(store.state_digest()?.len() == 64);
        Ok(())
    }

    #[test]
    fn clean_wal_read_only_open_leaves_database_and_directory_untouched() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }
        // A clean last-connection close checkpoints and removes the sidecars.
        assert!(!sidecar_path(&path, "-wal").exists());
        assert!(!sidecar_path(&path, "-shm").exists());
        let before_hash = file_hash(&path)?;
        let before_entries = directory_entries(dir.path())?;

        {
            let store = EventStore::open_read_only(&path)?;
            assert_eq!(store.verify_chain()?.events, 1);
            assert_eq!(store.event_count()?, 1);
            assert_eq!(store.snapshot()?.events.len(), 1);
        }

        assert_eq!(file_hash(&path)?, before_hash);
        assert_eq!(directory_entries(dir.path())?, before_entries);
        assert!(!sidecar_path(&path, "-wal").exists());
        assert!(!sidecar_path(&path, "-shm").exists());
        Ok(())
    }

    #[test]
    fn read_only_open_percent_encodes_special_characters_in_the_path() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("weird #?% name.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        let store = EventStore::open_read_only(&path)?;
        assert_eq!(store.verify_chain()?.events, 1);
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    #[test]
    fn replay_verification_leaves_a_clean_wal_database_untouched() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }
        let before_hash = file_hash(&path)?;
        let before_entries = directory_entries(dir.path())?;

        // Mirrors `orsi replay verify`: read-only open, chain check, event
        // read, stored digest, and an in-memory replay comparison.
        let (events, stored_digest, replayed_digest, replayed_head) = {
            let store = EventStore::open_read_only(&path)?;
            let report = store.verify_chain()?;
            let events = store.events()?;
            let stored_digest = store.state_digest()?;
            let mut replay = EventStore::open_in_memory()?;
            for event in &events {
                replay.append(event.draft())?;
            }
            let replayed_report = replay.verify_chain()?;
            assert_eq!(replayed_report.head_hash, report.head_hash);
            (
                events.len(),
                stored_digest,
                replay.state_digest()?,
                replayed_report.head_hash,
            )
        };
        assert_eq!(events, 1);
        assert_eq!(replayed_digest, stored_digest);
        assert!(!replayed_head.is_empty());

        assert_eq!(file_hash(&path)?, before_hash);
        assert_eq!(directory_entries(dir.path())?, before_entries);
        assert!(!sidecar_path(&path, "-wal").exists());
        assert!(!sidecar_path(&path, "-shm").exists());
        Ok(())
    }

    #[test]
    fn read_only_open_under_a_live_writer_does_not_modify_the_main_database() -> Result<()> {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc;

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        EventStore::create(&path)?;

        let stop = Arc::new(AtomicBool::new(false));
        // The reader pauses the writer for the snapshot: an append every
        // millisecond would legitimately exhaust the stable-copy retries.
        let paused = Arc::new(AtomicBool::new(false));
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let writer_path = path.clone();
        let writer_stop = Arc::clone(&stop);
        let writer_pause = Arc::clone(&paused);
        let writer = std::thread::spawn(move || -> Result<()> {
            let mut store = EventStore::open(&writer_path)?;
            // Keep the main database stable while the WAL grows.
            store
                .conn()
                .execute_batch("PRAGMA wal_autocheckpoint = 0;")?;
            let mut index = 0u64;
            loop {
                if writer_stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                if writer_pause.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                index += 1;
                let mut event = EventDraft::new(
                    "task/created",
                    Actor::kernel(),
                    serde_json::json!({"goal": format!("hot {index}"), "parent_id": null}),
                );
                event.event_id = format!("hot-{index}");
                event.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
                event.task_id = Some(format!("hot-task-{index}"));
                store.append(event)?;
                if index == 1 {
                    started_tx
                        .send(())
                        .map_err(|_| OrsiError::Message("reader went away".to_string()))?;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });

        started_rx
            .recv()
            .map_err(|_| OrsiError::Message("writer failed to start".to_string()))?;
        assert!(
            sidecar_path(&path, "-wal").is_file(),
            "the writer must leave a live WAL behind"
        );
        paused.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        let before_hash = file_hash(&path)?;

        {
            let store = EventStore::open_read_only(&path)?;
            assert!(store.verify_chain()?.events >= 1);
            let snapshot = store.snapshot()?;
            assert!(!snapshot.events.is_empty());
        }

        assert_eq!(
            file_hash(&path)?,
            before_hash,
            "a read-only open must never change the original database"
        );

        paused.store(false, Ordering::SeqCst);
        stop.store(true, Ordering::SeqCst);
        writer
            .join()
            .map_err(|_| OrsiError::Message("writer thread panicked".to_string()))??;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn read_only_open_works_in_a_read_only_home() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir()?;
        let root = dir.path().join("home");
        fs::create_dir_all(&root)?;
        let path = root.join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        let before_hash = file_hash(&path)?;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o555))?;
        let result = (|| -> Result<()> {
            let store = EventStore::open_read_only(&path)?;
            assert_eq!(store.verify_chain()?.events, 1);
            assert_eq!(store.event_count()?, 1);
            Ok(())
        })();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755))?;

        result?;
        assert_eq!(file_hash(&path)?, before_hash);
        assert!(!sidecar_path(&path, "-wal").exists());
        assert!(!sidecar_path(&path, "-shm").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn read_only_open_copies_a_hot_wal_that_cannot_be_opened_in_place() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir()?;
        let root = dir.path().join("home");
        fs::create_dir_all(&root)?;
        let path = root.join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        // A live writer keeps the WAL hot. Removing the -shm file while the
        // directory is read-only makes a read-only in-place open impossible, so
        // the store must copy the database and sidecars instead.
        let writer = Connection::open(&path)?;
        writer.execute_batch(
            "PRAGMA journal_mode = WAL;
             INSERT INTO meta (key, value) VALUES ('hot', '1');",
        )?;
        assert!(sidecar_path(&path, "-wal").is_file());
        fs::remove_file(sidecar_path(&path, "-shm"))?;

        let before_hash = file_hash(&path)?;
        let before_entries = directory_entries(&root)?;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o555))?;
        let result = (|| -> Result<()> {
            let store = EventStore::open_read_only(&path)?;
            assert_eq!(store.verify_chain()?.events, 1);
            assert_eq!(store.event_count()?, 1);
            let hot: String =
                store
                    .conn()
                    .query_row("SELECT value FROM meta WHERE key = 'hot'", [], |row| {
                        row.get(0)
                    })?;
            assert_eq!(hot, "1", "the snapshot must include committed WAL rows");
            Ok(())
        })();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755))?;
        result?;

        assert_eq!(file_hash(&path)?, before_hash);
        assert_eq!(directory_entries(&root)?, before_entries);
        drop(writer);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_copy_is_owner_writable_without_widening_permissions() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.db");
        let destination = dir.path().join("snapshot.db");
        fs::write(&source, b"database bytes")?;
        fs::set_permissions(&source, fs::Permissions::from_mode(0o444))?;

        copy_snapshot_file(&source, &destination)?;

        let mode = fs::metadata(&destination)?.permissions().mode() & 0o777;
        assert_eq!(
            mode & 0o200,
            0o200,
            "the snapshot copy must be owner-writable so SQLite can recover a WAL"
        );
        assert_eq!(
            mode & 0o002,
            0,
            "the snapshot copy must not become world-writable"
        );
        Ok(())
    }

    #[test]
    fn read_only_open_rejects_empty_database_and_keeps_it_empty() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("empty.db");
        fs::write(&path, b"")?;

        let error = EventStore::open_read_only(&path);
        assert!(matches!(error, Err(OrsiError::Message(_))));
        assert_eq!(fs::metadata(&path)?.len(), 0);
        assert!(!sidecar_path(&path, "-wal").exists());
        assert!(!sidecar_path(&path, "-shm").exists());
        Ok(())
    }

    #[test]
    fn create_rejects_an_unknown_schema_version_without_changing_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let store = EventStore::create(&path)?;
            store.conn().execute(
                "UPDATE meta SET value = '2' WHERE key = ?1",
                [schema::META_SCHEMA_VERSION],
            )?;
        }

        let error = EventStore::create(&path);
        assert!(matches!(error, Err(OrsiError::Message(_))));
        assert!(
            EventStore::open(&path).is_err(),
            "open must reject the future schema version too"
        );

        let conn = Connection::open(&path)?;
        let version: String = conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [schema::META_SCHEMA_VERSION],
            |row| row.get(0),
        )?;
        assert_eq!(version, "2", "create must not rewrite schema_version");
        Ok(())
    }

    #[test]
    fn create_rejects_an_existing_database_with_a_missing_table() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let store = EventStore::create(&path)?;
            store.conn().execute("DROP TABLE tasks", [])?;
        }

        assert!(EventStore::create(&path).is_err());

        let conn = Connection::open(&path)?;
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tasks'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(exists, 0, "create must not silently recreate the table");
        Ok(())
    }

    #[test]
    fn append_refuses_an_internal_seq_gap_with_matching_meta_count() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        for index in 1..=3 {
            let mut event = task_created(&format!("e{index}"), "g");
            event.task_id = Some(format!("t{index}"));
            store.append(event)?;
        }
        store
            .conn()
            .execute("DELETE FROM events WHERE seq = 2", [])?;
        set_meta(store.conn(), schema::META_EVENT_COUNT, "2")?;

        let mut fourth = task_created("e4", "g");
        fourth.task_id = Some("t4".to_string());
        let result = store.append(fourth);
        assert!(matches!(result, Err(OrsiError::ChainBroken { .. })));
        assert_eq!(store.event_count()?, 2);
        Ok(())
    }

    #[test]
    fn append_refuses_a_tampered_tail_row_whose_hash_was_not_updated() -> Result<()> {
        let mut store = EventStore::open_in_memory()?;
        store.append(task_created("e1", "g"))?;
        store.conn().execute(
            "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
            [],
        )?;

        let result = store.append(task_created("e2", "g"));
        assert!(matches!(result, Err(OrsiError::ChainBroken { seq: 1, .. })));
        assert_eq!(store.event_count()?, 1);
        Ok(())
    }

    fn seeded_three_event_store() -> Result<EventStore> {
        let mut store = EventStore::open_in_memory()?;
        for index in 1..=3 {
            let mut event = task_created(&format!("e{index}"), "g");
            event.task_id = Some(format!("t{index}"));
            store.append(event)?;
        }
        Ok(store)
    }

    #[test]
    fn append_refuses_middle_rows_tampered_in_payload_prev_hash_or_seq() -> Result<()> {
        let tampers = [
            r#"UPDATE events SET payload_json = '{"goal":"tampered","parent_id":null}' WHERE seq = 2"#
                .to_string(),
            format!(
                "UPDATE events SET prev_hash = '{}' WHERE seq = 2",
                "f".repeat(64)
            ),
            "UPDATE events SET seq = 9 WHERE seq = 2".to_string(),
        ];

        for sql in tampers {
            let mut store = seeded_three_event_store()?;
            store.conn().execute(&sql, [])?;
            let mut next = task_created("e4", "g");
            next.task_id = Some("t4".to_string());

            let result = store.append(next);
            match result {
                Err(OrsiError::ChainBroken { .. }) => {}
                Err(other) => panic!("tamper must be refused before build: {sql} -> {other:?}"),
                Ok(appended) => panic!("tamper was accepted as seq {}: {sql}", appended.event.seq),
            }
            assert_eq!(
                store.event_count()?,
                3,
                "a refused append must not add an event: {sql}"
            );
            assert!(store.head()?.is_some());
        }
        Ok(())
    }

    #[test]
    fn append_refuses_when_the_online_projection_drifts() -> Result<()> {
        use crate::kernel::Kernel;
        use crate::types::Command;

        let mut kernel = Kernel::open_in_memory()?;
        kernel.execute(Command::CreateTask {
            task_id: "t1".to_string(),
            goal: "ship".to_string(),
            parent_id: None,
        })?;
        kernel.store().conn().execute(
            "UPDATE tasks SET status = 'failed' WHERE task_id = 't1'",
            [],
        )?;
        let before_count = kernel.store().event_count()?;
        let before_digest = kernel.store().state_digest()?;

        let result = kernel.execute(Command::TransitionTask {
            task_id: "t1".to_string(),
            to: TaskStatus::Planning,
            reason: None,
        });
        match result {
            Err(OrsiError::ProjectionMismatch(message)) => {
                assert!(
                    message.contains("replay rebuild"),
                    "the error must point at the repair path: {message}"
                );
            }
            other => panic!("expected ProjectionMismatch, got {other:?}"),
        }
        assert_eq!(
            kernel.store().event_count()?,
            before_count,
            "a refused transition must not append"
        );
        assert_eq!(
            kernel.store().state_digest()?,
            before_digest,
            "a refused transition must not rewrite the projection"
        );
        assert!(kernel.store().verify_chain().is_ok());
        Ok(())
    }

    #[test]
    fn snapshots_survive_concurrent_appends_and_wal_checkpoints() -> Result<()> {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        EventStore::create(&path)?;

        let stop = Arc::new(AtomicBool::new(false));

        let writer_path = path.clone();
        let writer_stop = Arc::clone(&stop);
        let writer = std::thread::spawn(move || -> Result<()> {
            let mut store = EventStore::open(&writer_path)?;
            store
                .conn()
                .execute_batch("PRAGMA wal_autocheckpoint = 0;")?;
            let mut index = 0u64;
            while !writer_stop.load(Ordering::SeqCst) && index < 200 {
                index += 1;
                let mut event = EventDraft::new(
                    "task/created",
                    Actor::kernel(),
                    serde_json::json!({"goal": format!("hot {index}"), "parent_id": null}),
                );
                event.event_id = format!("hot-{index}");
                event.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
                event.task_id = Some(format!("hot-task-{index}"));
                store.append(event)?;
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        });

        let checkpoint_path = path.clone();
        let checkpoint_stop = Arc::clone(&stop);
        let checkpointer = std::thread::spawn(move || -> Result<()> {
            let conn = Connection::open(&checkpoint_path)?;
            conn.busy_timeout(Duration::from_millis(5_000))?;
            while !checkpoint_stop.load(Ordering::SeqCst) {
                // PASSIVE checkpoints while the writer appends. A busy
                // checkpoint is reported in the result row, not an error.
                conn.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |row| {
                    row.get::<_, i64>(0)
                })?;
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        });

        let wal = sidecar_path(&path, "-wal");
        for _ in 0..200 {
            if fs::metadata(&wal).is_ok_and(|metadata| metadata.len() > 0) {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            fs::metadata(&wal)?.len() > 0,
            "the writer must leave a hot WAL behind"
        );

        let mut stable = 0u32;
        let mut retried = 0u32;
        for _ in 0..25 {
            match EventStore::open_read_only(&path) {
                Ok(store) => {
                    let snapshot = store.snapshot()?;
                    assert!(
                        snapshot.verify_chain().is_ok(),
                        "a stable snapshot must verify its chain"
                    );
                    stable += 1;
                }
                Err(OrsiError::Message(message)) if message.contains("database is changing") => {
                    retried += 1;
                }
                Err(error) => panic!("snapshot must not fail with corruption: {error:?}"),
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        stop.store(true, Ordering::SeqCst);
        writer
            .join()
            .map_err(|_| OrsiError::Message("writer thread panicked".to_string()))??;
        checkpointer
            .join()
            .map_err(|_| OrsiError::Message("checkpointer thread panicked".to_string()))??;

        assert!(
            stable > 0,
            "at least one stable snapshot must succeed (retries: {retried})"
        );
        Ok(())
    }

    #[test]
    fn zero_length_main_database_never_discards_its_wal() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        // Keep a live writer so the WAL is not checkpointed away, then
        // truncate the main database as a torn restore would.
        let writer = Connection::open(&path)?;
        writer.busy_timeout(Duration::from_millis(5_000))?;
        writer.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA wal_autocheckpoint = 0;
             INSERT INTO meta (key, value) VALUES ('live', '1');",
        )?;
        let wal = sidecar_path(&path, "-wal");
        assert!(wal.is_file(), "the writer must leave a live WAL");
        assert!(
            fs::metadata(&wal)?.len() > 0,
            "the live WAL must not be empty"
        );
        fs::write(&path, b"")?;

        let wal_bytes = fs::read(&wal)?;
        let entries_before = directory_entries(dir.path())?;

        // `status` opens through the read-only kernel.
        match crate::kernel::Kernel::open_read_only(&path) {
            Err(OrsiError::Message(message)) if message.contains("empty") => {}
            Err(other) => panic!("status must reject an empty main database: {other:?}"),
            Ok(_) => panic!("status must reject an empty main database"),
        }

        // So does the doctor read path.
        match EventStore::open_read_only(&path) {
            Err(OrsiError::Message(message)) if message.contains("empty") => {}
            Err(other) => panic!("read-only diagnostics must reject an empty database: {other:?}"),
            Ok(_) => panic!("read-only diagnostics must reject an empty database"),
        }

        // Read/write open and init must also refuse before SQLite can recover
        // (and therefore delete) the WAL.
        match EventStore::open(&path) {
            Err(OrsiError::Message(_)) => {}
            Err(other) => panic!("open must reject an empty database: {other:?}"),
            Ok(_) => panic!("open must reject an empty database"),
        }
        match EventStore::create(&path) {
            Err(OrsiError::Message(_)) => {}
            Err(other) => panic!("create must reject an empty database: {other:?}"),
            Ok(_) => panic!("create must reject an empty database"),
        }

        assert_eq!(
            fs::read(&wal)?,
            wal_bytes,
            "the WAL must survive every path"
        );
        assert_eq!(
            fs::metadata(&path)?.len(),
            0,
            "the empty database must stay empty"
        );
        assert_eq!(
            directory_entries(dir.path())?,
            entries_before,
            "no path may add or remove files next to the empty database"
        );

        drop(writer);
        Ok(())
    }

    #[test]
    fn missing_main_database_with_wal_is_not_recreated() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("orsi.db");
        {
            let mut store = EventStore::create(&path)?;
            store.append(task_created("e1", "g"))?;
        }

        let writer = Connection::open(&path)?;
        writer.busy_timeout(Duration::from_millis(5_000))?;
        writer.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA wal_autocheckpoint = 0;
             INSERT INTO meta (key, value) VALUES ('live', '1');",
        )?;
        let wal = sidecar_path(&path, "-wal");
        assert!(wal.is_file(), "the writer must leave a live WAL");
        assert!(fs::metadata(&wal)?.len() > 0, "the WAL must not be empty");

        fs::remove_file(&path)?;
        let wal_bytes = fs::read(&wal)?;

        match EventStore::create(&path) {
            Err(OrsiError::Message(message)) if message.contains("WAL") => {}
            Err(other) => panic!("create must refuse an orphaned WAL: {other:?}"),
            Ok(_) => panic!("create must refuse an orphaned WAL"),
        }
        assert!(!path.exists(), "create must not recreate the main database");
        assert_eq!(
            fs::read(&wal)?,
            wal_bytes,
            "create must not discard the orphaned WAL"
        );

        drop(writer);
        Ok(())
    }
}
