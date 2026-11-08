//! Error types shared by the kernel, CLI, and adapters.

#[derive(Debug, thiserror::Error)]
pub enum OrsiError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("json: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid id: {0}")]
    InvalidId(String),

    #[error("entity not found: {0}")]
    NotFound(String),

    #[error("entity already exists: {0}")]
    AlreadyExists(String),

    #[error("event id conflict: {0}")]
    EventIdConflict(String),

    #[error("event chain broken at seq {seq}: {reason}")]
    ChainBroken { seq: u64, reason: String },

    #[error("invalid transition: {from} -> {to}")]
    InvalidTransition { from: String, to: String },

    #[error("projection mismatch: {0}")]
    ProjectionMismatch(String),

    #[error("corrupt content: {0}")]
    CorruptContent(String),

    #[error("adapter protocol: {0}")]
    AdapterProtocol(String),

    #[error("adapter timeout: {0}")]
    AdapterTimeout(String),

    #[error("invalid adapter manifest: {0}")]
    InvalidManifest(String),

    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, OrsiError>;
