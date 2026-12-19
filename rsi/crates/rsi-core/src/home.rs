//! RSI home layout: database, CAS, adapters, and config.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{RsiError, Result};
use crate::schema;
use crate::store::EventStore;

pub struct RsiHome {
    root: PathBuf,
}

impl RsiHome {
    pub fn discover(explicit: Option<PathBuf>) -> Result<Self> {
        if let Some(root) = explicit {
            return Self::open(root);
        }
        if let Some(root) = std::env::var_os("RSI_HOME").filter(|root| !root.is_empty()) {
            return Self::open(PathBuf::from(root));
        }
        let home = std::env::var_os("HOME").ok_or_else(|| {
            RsiError::Message("HOME is not set; pass --home or RSI_HOME".to_string())
        })?;
        if home.is_empty() {
            return Err(RsiError::Message(
                "HOME is empty; pass --home or RSI_HOME".to_string(),
            ));
        }
        Self::open(PathBuf::from(home).join(".rsi"))
    }

    pub fn init(root: impl AsRef<Path>) -> Result<Self> {
        let home = Self {
            root: root.as_ref().to_path_buf(),
        };
        EventStore::preflight_create(&home.db_path())?;
        fs::create_dir_all(&home.root)?;
        fs::create_dir_all(home.cas_path())?;
        fs::create_dir_all(home.adapters_path())?;

        if !home.config_path().exists() {
            let config = serde_json::json!({
                "schema_version": schema::SCHEMA_VERSION,
                "created_at": chrono::Utc::now().to_rfc3339(),
                "version": env!("CARGO_PKG_VERSION"),
            });
            fs::write(home.config_path(), serde_json::to_vec_pretty(&config)?)?;
        }

        let _store = EventStore::create(home.db_path())?;
        Ok(home)
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let home = Self {
            root: root.as_ref().to_path_buf(),
        };
        let root_metadata = fs::metadata(&home.root).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                RsiError::NotFound(format!("rsi home: {}", home.root.display()))
            } else {
                RsiError::Io(error)
            }
        })?;
        if !root_metadata.is_dir() {
            return Err(RsiError::NotFound(format!(
                "rsi home is not a directory: {}",
                home.root.display()
            )));
        }

        let db_path = home.db_path();
        let db_metadata = fs::metadata(&db_path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                RsiError::NotFound(format!("rsi database: {}", db_path.display()))
            } else {
                RsiError::Io(error)
            }
        })?;
        if !db_metadata.is_file() {
            return Err(RsiError::NotFound(format!(
                "rsi database is not a file: {}",
                db_path.display()
            )));
        }
        Ok(home)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join("rsi.db")
    }

    pub fn cas_path(&self) -> PathBuf {
        self.root.join("cas")
    }

    pub fn adapters_path(&self) -> PathBuf {
        self.root.join("adapters")
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_creates_layout_and_reopens() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("home");
        let home = RsiHome::init(&root)?;

        assert!(home.db_path().is_file());
        assert!(home.cas_path().is_dir());
        assert!(home.adapters_path().is_dir());
        assert!(home.config_path().is_file());

        let config: serde_json::Value = serde_json::from_slice(&fs::read(home.config_path())?)?;
        assert_eq!(config["schema_version"], schema::SCHEMA_VERSION);
        assert!(config["created_at"].is_string());
        assert!(config["version"].is_string());

        let reopened = RsiHome::open(&root)?;
        assert_eq!(reopened.root(), home.root());
        Ok(())
    }

    #[test]
    fn init_refuses_an_orphaned_wal() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("home");
        fs::create_dir_all(&root)?;
        let wal = root.join("rsi.db-wal");
        fs::write(&wal, b"committed-events")?;

        assert!(RsiHome::init(&root).is_err());
        assert!(!root.join("rsi.db").exists());
        assert!(!root.join("config.json").exists());
        assert_eq!(fs::read(&wal)?, b"committed-events");
        Ok(())
    }

    #[test]
    fn open_rejects_missing_home() -> Result<()> {
        let dir = tempfile::tempdir()?;
        assert!(matches!(
            RsiHome::open(dir.path().join("missing")),
            Err(RsiError::NotFound(_))
        ));
        Ok(())
    }

    #[test]
    fn init_refuses_an_existing_database_with_an_unknown_schema_version() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("home");
        let home = RsiHome::init(&root)?;
        {
            let conn = rusqlite::Connection::open(home.db_path())?;
            conn.execute(
                "UPDATE meta SET value = '2' WHERE key = ?1",
                [schema::META_SCHEMA_VERSION],
            )?;
        }

        assert!(
            RsiHome::init(&root).is_err(),
            "init must refuse a database it cannot migrate"
        );

        let conn = rusqlite::Connection::open(home.db_path())?;
        let version: String = conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [schema::META_SCHEMA_VERSION],
            |row| row.get(0),
        )?;
        assert_eq!(
            version, "2",
            "a failed init must not rewrite schema_version"
        );
        Ok(())
    }
}
