//! Doctor checks: schema, chain, projection replay, CAS integrity, and adapter
//! manifests. The database is opened read-only; replay happens in an in-memory
//! store, so a diagnostic run can never repair or mutate the real home.

use std::fs;

use serde::{Deserialize, Serialize};

use crate::adapter::AdapterManifest;
use crate::cas::ContentStore;
use crate::error::{OrsiError, Result};
use crate::event::GENESIS_HASH;
use crate::home::OrsiHome;
use crate::schema;
use crate::store::{EventStore, StoreSnapshot};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub schema_version: i64,
    pub event_count: u64,
    pub head_hash: String,
    pub checks: Vec<CheckResult>,
}

pub fn run(home: &OrsiHome) -> Result<DoctorReport> {
    let mut checks = Vec::new();
    let mut schema_version = 0i64;
    let mut event_count = 0u64;
    let mut head_hash = String::new();

    // One read transaction supplies meta, count, head, events, and the state
    // digest. If the database is missing, empty, or unstructured, the report is
    // a failure rather than a repair.
    match EventStore::open_read_only(home.db_path()) {
        Ok(store) => match store.snapshot() {
            Ok(snapshot) => {
                schema_version = snapshot
                    .meta_schema_version
                    .as_deref()
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(0);
                event_count = snapshot
                    .meta_event_count
                    .as_deref()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0);
                head_hash = snapshot.meta_head_hash.clone().unwrap_or_default();

                checks.push(schema_check(&snapshot.meta_schema_version));
                checks.push(count_check(
                    &snapshot.meta_event_count,
                    snapshot.event_count,
                ));
                checks.push(head_check(&snapshot.meta_head_hash, snapshot.head.as_ref()));
                checks.push(chain_check(&snapshot));
                checks.push(projection_check(&snapshot));
            }
            Err(error) => checks.extend(unreadable_checks(&error)),
        },
        Err(error) => checks.extend(unreadable_checks(&error)),
    }

    // A corrupt CAS root is a diagnostic finding, not a reason to abort the
    // rest of the report: the database checks above still matter.
    let cas = match ContentStore::new(home.cas_path()) {
        Ok(cas) => cas_check(&cas),
        Err(error) => fail("cas", error.to_string()),
    };
    checks.push(cas);
    checks.push(adapters_check(home));

    let ok = checks.iter().all(|check| check.ok);
    Ok(DoctorReport {
        ok,
        schema_version,
        event_count,
        head_hash,
        checks,
    })
}

fn unreadable_checks(error: &OrsiError) -> Vec<CheckResult> {
    let detail = error.to_string();
    vec![
        fail("database", detail),
        fail("schema", "database is unreadable"),
        fail("event_count", "database is unreadable"),
        fail("head", "database is unreadable"),
        fail("chain", "database is unreadable"),
        fail("projection", "database is unreadable"),
    ]
}

fn schema_check(raw: &Option<String>) -> CheckResult {
    match raw.as_deref().and_then(|value| value.parse::<i64>().ok()) {
        Some(value) => CheckResult {
            name: "schema".to_string(),
            ok: value == schema::SCHEMA_VERSION,
            detail: format!("meta={value} expected={}", schema::SCHEMA_VERSION),
        },
        None => fail("schema", "meta schema_version is missing or not an integer"),
    }
}

fn count_check(raw: &Option<String>, actual: u64) -> CheckResult {
    match raw.as_deref().and_then(|value| value.parse::<u64>().ok()) {
        Some(meta) if meta == actual => pass("event_count", format!("meta={meta} actual={actual}")),
        Some(meta) => fail("event_count", format!("meta={meta} actual={actual}")),
        None => fail("event_count", "meta event_count is missing or not a number"),
    }
}

fn head_check(raw: &Option<String>, head: Option<&crate::types::Event>) -> CheckResult {
    let actual = head
        .map(|event| event.hash.as_str())
        .unwrap_or(GENESIS_HASH);
    match raw.as_deref() {
        Some(value) if value == actual => pass("head", format!("head={actual}")),
        Some(value) => fail("head", format!("meta={value} actual={actual}")),
        None => fail("head", "meta head_hash is missing"),
    }
}

fn chain_check(snapshot: &StoreSnapshot) -> CheckResult {
    match snapshot.verify_chain() {
        Ok(report) => pass(
            "chain",
            format!("{} events, head {}", report.events, report.head_hash),
        ),
        Err(error) => fail("chain", error.to_string()),
    }
}

fn projection_check(snapshot: &StoreSnapshot) -> CheckResult {
    let mut replay = match EventStore::open_in_memory() {
        Ok(replay) => replay,
        Err(error) => return fail("projection", error.to_string()),
    };
    for event in &snapshot.events {
        if let Err(error) = replay.append(event.draft()) {
            return fail(
                "projection",
                format!("replay at seq {}: {error}", event.seq),
            );
        }
    }
    let replay_digest = match replay.state_digest() {
        Ok(digest) => digest,
        Err(error) => return fail("projection", error.to_string()),
    };
    if replay_digest == snapshot.state_digest {
        pass(
            "projection",
            format!(
                "digest {} over {} events",
                snapshot.state_digest,
                snapshot.events.len()
            ),
        )
    } else {
        fail(
            "projection",
            format!(
                "replay digest {replay_digest} does not match store digest {}",
                snapshot.state_digest
            ),
        )
    }
}

fn cas_check(cas: &ContentStore) -> CheckResult {
    let entries = match cas.scan() {
        Ok(entries) => entries,
        Err(error) => return fail("cas", error.to_string()),
    };
    for entry in &entries {
        if let Err(error) = cas.verify(&entry.digest) {
            return fail("cas", format!("{}: {error}", entry.digest));
        }
    }
    pass("cas", format!("{} objects verified", entries.len()))
}

fn adapters_check(home: &OrsiHome) -> CheckResult {
    let entries = match fs::read_dir(home.adapters_path()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return pass("adapters", "no adapters");
        }
        Err(error) => return fail("adapters", error.to_string()),
    };

    let mut checked = 0usize;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => return fail("adapters", error.to_string()),
        };
        let adapter_dir = entry.path();
        if !adapter_dir.is_dir() {
            continue;
        }
        let manifest_path = adapter_dir.join("orsi-adapter.json");
        if !manifest_path.is_file() {
            continue;
        }
        let outcome =
            AdapterManifest::load(&manifest_path).and_then(|manifest| manifest.validate());
        match outcome {
            Ok(()) => checked += 1,
            Err(error) => {
                return fail("adapters", format!("{}: {error}", manifest_path.display()));
            }
        }
    }
    pass("adapters", format!("{checked} adapter manifests valid"))
}

fn pass(name: &str, detail: impl Into<String>) -> CheckResult {
    CheckResult {
        name: name.to_string(),
        ok: true,
        detail: detail.into(),
    }
}

fn fail(name: &str, detail: impl Into<String>) -> CheckResult {
    CheckResult {
        name: name.to_string(),
        ok: false,
        detail: detail.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Actor, EventDraft};

    fn draft(event_id: &str) -> EventDraft {
        let mut draft = EventDraft::new(
            "task/created",
            Actor::kernel(),
            serde_json::json!({"goal": "g", "parent_id": null}),
        );
        draft.event_id = event_id.to_string();
        draft.recorded_at = "2026-11-02T00:00:00+00:00".to_string();
        draft.task_id = Some("t1".to_string());
        draft
    }

    fn remove_database_files(home: &OrsiHome) -> Result<()> {
        let db = home.db_path();
        for path in [
            db.clone(),
            db.with_extension("db-wal"),
            db.with_extension("db-shm"),
        ] {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(OrsiError::Io(error)),
            }
        }
        Ok(())
    }

    fn directory_entries(path: &std::path::Path) -> Result<Vec<String>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            entries.push(entry?.file_name().to_string_lossy().into_owned());
        }
        entries.sort();
        Ok(entries)
    }

    #[cfg(unix)]
    #[test]
    fn doctor_reports_a_symlinked_cas_root_without_aborting() -> Result<()> {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        let outside = dir.path().join("outside");
        fs::create_dir(&outside)?;
        fs::remove_dir_all(home.cas_path())?;
        symlink(&outside, home.cas_path())?;

        let report = run(&home)?;
        assert!(!report.ok);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "cas" && !check.ok),
            "a symlinked CAS root must be reported as a failed check: {:?}",
            report.checks
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "chain" && check.ok),
            "the database checks must still run: {:?}",
            report.checks
        );
        Ok(())
    }

    #[test]
    fn doctor_reports_healthy_home() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        let mut store = EventStore::open(home.db_path())?;
        let head_hash = store.append(draft("e1"))?.event.hash;
        drop(store);

        let report = run(&home)?;
        assert!(report.ok, "checks: {:?}", report.checks);
        assert_eq!(report.schema_version, schema::SCHEMA_VERSION);
        assert_eq!(report.event_count, 1);
        assert_eq!(report.head_hash, head_hash);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "projection" && check.ok)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "cas" && check.ok)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "adapters" && check.ok)
        );
        Ok(())
    }

    #[test]
    fn doctor_detects_chain_tampering() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        let mut store = EventStore::open(home.db_path())?;
        store.append(draft("e1"))?;
        store.conn().execute(
            "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
            [],
        )?;
        drop(store);

        let report = run(&home)?;
        assert!(!report.ok);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "chain" && !check.ok)
        );
        Ok(())
    }

    #[test]
    fn doctor_does_not_modify_healthy_database() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        {
            let mut store = EventStore::open(home.db_path())?;
            store.append(draft("e1"))?;
        }

        let before = fs::read(home.db_path())?;
        let before_entries = directory_entries(home.root())?;
        let report = run(&home)?;
        assert!(report.ok, "checks: {:?}", report.checks);
        assert_eq!(
            before,
            fs::read(home.db_path())?,
            "doctor must not modify the database file"
        );
        assert_eq!(
            directory_entries(home.root())?,
            before_entries,
            "doctor must not create WAL/SHM sidecars"
        );
        assert!(!home.root().join("orsi.db-wal").exists());
        assert!(!home.root().join("orsi.db-shm").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn doctor_reads_a_read_only_home() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        {
            let mut store = EventStore::open(home.db_path())?;
            store.append(draft("e1"))?;
        }
        let before = fs::read(home.db_path())?;

        fs::set_permissions(home.root(), fs::Permissions::from_mode(0o555))?;
        let report = run(&home);
        fs::set_permissions(home.root(), fs::Permissions::from_mode(0o755))?;

        let report = report?;
        assert!(report.ok, "checks: {:?}", report.checks);
        assert_eq!(fs::read(home.db_path())?, before);
        Ok(())
    }

    #[test]
    fn doctor_reports_missing_database_without_creating_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        remove_database_files(&home)?;

        let report = run(&home)?;
        assert!(!report.ok);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "database" && !check.ok)
        );
        assert!(
            !home.db_path().exists(),
            "doctor must not create a missing database"
        );
        Ok(())
    }

    #[test]
    fn doctor_reports_empty_database_without_initializing_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        remove_database_files(&home)?;
        fs::write(home.db_path(), b"")?;

        let report = run(&home)?;
        assert!(!report.ok);
        assert_eq!(
            fs::metadata(home.db_path())?.len(),
            0,
            "doctor must not initialize an empty database"
        );
        Ok(())
    }

    #[test]
    fn doctor_does_not_discard_a_wal_when_the_main_database_is_empty() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        {
            let mut store = EventStore::open(home.db_path())?;
            store.append(draft("e1"))?;
        }

        // A live writer keeps the WAL from being checkpointed on close.
        let writer = rusqlite::Connection::open(home.db_path())?;
        writer.busy_timeout(std::time::Duration::from_millis(5_000))?;
        writer.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA wal_autocheckpoint = 0;
             INSERT INTO meta (key, value) VALUES ('live', '1');",
        )?;
        let wal = home.root().join("orsi.db-wal");
        assert!(wal.is_file(), "the writer must leave a live WAL");
        assert!(
            fs::metadata(&wal)?.len() > 0,
            "the live WAL must be non-empty"
        );
        fs::write(home.db_path(), b"")?;
        let wal_bytes = fs::read(&wal)?;

        let report = run(&home)?;
        assert!(!report.ok);
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "database" && !check.ok),
            "an empty main database must fail the database check: {:?}",
            report.checks
        );
        assert_eq!(
            fs::read(&wal)?,
            wal_bytes,
            "doctor must not delete or rewrite the WAL of an empty database"
        );
        assert_eq!(
            fs::metadata(home.db_path())?.len(),
            0,
            "doctor must leave the empty database empty"
        );

        drop(writer);
        Ok(())
    }

    #[test]
    fn doctor_reports_missing_tables_without_creating_schema() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        remove_database_files(&home)?;
        {
            let conn = rusqlite::Connection::open(home.db_path())?;
            conn.execute_batch("CREATE TABLE unrelated (x INTEGER);")?;
        }

        let report = run(&home)?;
        assert!(!report.ok);

        let conn = rusqlite::Connection::open(home.db_path())?;
        let tables: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'table' AND name IN ('meta', 'events')",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(tables, 0, "doctor must not create schema");
        Ok(())
    }

    #[test]
    fn doctor_reports_missing_meta_without_restoring_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = OrsiHome::init(dir.path().join("home"))?;
        {
            let store = EventStore::open(home.db_path())?;
            store.conn().execute(
                "DELETE FROM meta WHERE key = ?1",
                [schema::META_EVENT_COUNT],
            )?;
        }

        let report = run(&home)?;
        assert!(!report.ok);

        let conn = rusqlite::Connection::open(home.db_path())?;
        let rows: i64 = conn.query_row(
            "SELECT COUNT(*) FROM meta WHERE key = ?1",
            [schema::META_EVENT_COUNT],
            |row| row.get(0),
        )?;
        assert_eq!(rows, 0, "doctor must not restore meta rows");
        Ok(())
    }
}
