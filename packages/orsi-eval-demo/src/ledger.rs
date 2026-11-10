//! Append-only JSONL run ledger and history reader.
//!
//! The ledger is a local demo archive: every invocation appends one summary
//! record per suite so results can be compared across runs. It is not a public
//! benchmark, model-capability evidence, a signature, or an external
//! attestation. `run_id` is derived from the report bytes and the write
//! timestamp, never a random value, and `report_sha256` is a local integrity
//! label for the same JSON payload. Anyone who can write the file can append
//! to or edit it; append-only here means the writer never rewrites the file,
//! not that the content is tamper-proof.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::provenance::Provenance;

pub const SCHEMA_VERSION: &str = "res0-ledger-2";

/// One per-candidate row inside a ledger record. Toy and selection records
/// carry four rows; single-report suites carry an empty array.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerCandidate {
    pub id: String,
    pub grade: String,
    pub decision: String,
}

/// One JSONL line: a suite-level summary copied from the run that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRecord {
    pub schema_version: String,
    pub run_id: String,
    pub created_at_unix: u64,
    pub suite: String,
    pub case_count: usize,
    pub claim_grade: String,
    pub decision: String,
    pub candidates: Vec<LedgerCandidate>,
    /// Local, self-reported run metadata. Not a signature or external
    /// attestation. It is required in `res0-ledger-2`; `res0-ledger-1` records
    /// (which predate the field) are rejected by version before the body is
    /// deserialized, not silently defaulted.
    pub provenance: Provenance,
    pub report_sha256: String,
}

/// Typed ledger failures. A parse failure always carries the 1-based line
/// number so a damaged JSONL file is never skipped silently.
#[derive(Debug)]
pub enum LedgerError {
    ParentMissing(PathBuf),
    ParentNotDirectory(PathBuf),
    NotAFile(PathBuf),
    Serialize(serde_json::Error),
    Io {
        path: PathBuf,
        source: io::Error,
    },
    ParseLine {
        line: usize,
        source: serde_json::Error,
    },
    /// The file does not end with a newline. A writer always terminates a
    /// record with `\n`, so a non-terminated final line is treated as a
    /// truncated append instead of a valid record.
    TrailingIncompleteLine {
        line: usize,
    },
    /// An existing file does not end with a newline, so the last append was
    /// interrupted. Appending now would glue the new record onto the partial
    /// line; refuses instead of corrupting both.
    TruncatedTail {
        path: PathBuf,
    },
    UnsupportedSchema {
        line: usize,
        found: String,
    },
}

impl fmt::Display for LedgerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ParentMissing(path) => write!(
                formatter,
                "ledger directory does not exist: {} (--ledger does not create directories)",
                path.display()
            ),
            Self::ParentNotDirectory(path) => write!(
                formatter,
                "ledger parent is not a directory: {}",
                path.display()
            ),
            Self::NotAFile(path) => write!(
                formatter,
                "ledger path is a directory, expected a file: {}",
                path.display()
            ),
            Self::Serialize(error) => write!(formatter, "serialize ledger record: {error}"),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::ParseLine { line, source } => {
                write!(formatter, "line {line}: invalid ledger record: {source}")
            }
            Self::TrailingIncompleteLine { line } => write!(
                formatter,
                "line {line}: incomplete trailing line (ledger records must end with a newline)"
            ),
            Self::TruncatedTail { path } => write!(
                formatter,
                "ledger file does not end with a newline, refusing to append: {} (a previous write was interrupted; move the file aside or truncate the incomplete trailing line first)",
                path.display()
            ),
            Self::UnsupportedSchema { line, found } => write!(
                formatter,
                "line {line}: unsupported schema_version {found:?}, expected {SCHEMA_VERSION}"
            ),
        }
    }
}

impl std::error::Error for LedgerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Serialize(error) | Self::ParseLine { source: error, .. } => Some(error),
            Self::Io { source, .. } => Some(source),
            Self::ParentMissing(_)
            | Self::ParentNotDirectory(_)
            | Self::NotAFile(_)
            | Self::TrailingIncompleteLine { .. }
            | Self::TruncatedTail { .. }
            | Self::UnsupportedSchema { .. } => None,
        }
    }
}

/// Seconds since the Unix epoch, or 0 when the clock is unavailable. The
/// ledger schema uses a plain integer so it does not need a calendar crate.
pub fn current_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// A per-record uniqueness nonce for `run_id`: nanosecond clock plus a
/// process-local counter. Two identical runs in the same second therefore get
/// different `run_id`s instead of colliding. The nonce is not random and is
/// not a signature; it only keeps the ledger's per-record identifier distinct.
pub fn unique_run_nonce() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{nanos}-{sequence}")
}

/// Build one record from an already-computed suite result.
///
/// `report` is serialized as compact JSON; the same bytes feed both hashes.
/// `run_id` is `"run-"` plus the first 16 hex characters of
/// `sha256(report_json + created_at_unix_decimal + run_nonce)`. The nonce is
/// supplied by the caller (the CLI uses [`unique_run_nonce`]), so two identical
/// reports written in the same second still get distinct ids. `report_sha256`
/// is the full SHA-256 of `report_json`. `provenance` is copied into the record
/// unchanged; callers running one batch pass the same value to every record.
/// Neither hash covers `provenance` or the surrounding record envelope, so
/// editing those fields is not detected; the ledger is not tamper-proof.
#[allow(clippy::too_many_arguments)]
pub fn build_record<T>(
    suite: &str,
    case_count: usize,
    claim_grade: &str,
    decision: &str,
    candidates: Vec<LedgerCandidate>,
    report: &T,
    created_at_unix: u64,
    run_nonce: &str,
    provenance: &Provenance,
) -> Result<LedgerRecord, LedgerError>
where
    T: Serialize + ?Sized,
{
    let report_json = serde_json::to_vec(report).map_err(LedgerError::Serialize)?;

    let mut run_hasher = Sha256::new();
    run_hasher.update(&report_json);
    run_hasher.update(created_at_unix.to_string().as_bytes());
    run_hasher.update(run_nonce.as_bytes());
    let run_hash = hex_digest(&run_hasher.finalize());

    let report_sha256 = hex_digest(&Sha256::digest(&report_json));

    Ok(LedgerRecord {
        schema_version: SCHEMA_VERSION.to_string(),
        run_id: format!("run-{}", &run_hash[..16]),
        created_at_unix,
        suite: suite.to_string(),
        case_count,
        claim_grade: claim_grade.to_string(),
        decision: decision.to_string(),
        candidates,
        provenance: provenance.clone(),
        report_sha256,
    })
}

/// Append `records` to `path` as complete JSONL lines.
///
/// The file is opened with `create(true).append(true)`, so existing content is
/// never truncated or rewritten. Each record is serialized before the file is
/// opened; a serialization failure leaves the file untouched. Every line is
/// written with one `write_all` and synced with `sync_all`. A missing parent
/// is a typed error and is not created; a directory target is rejected.
///
/// An existing file that does not end with a newline is rejected with
/// `TruncatedTail` before anything is written: appending after a partial line
/// would make both the old partial record and the new record unparseable.
/// When the file is created by this call, the parent directory is fsynced
/// (best effort) so the new directory entry is as durable as the file bytes.
pub fn append_records(path: &Path, records: &[LedgerRecord]) -> Result<(), LedgerError> {
    if path.as_os_str().is_empty() {
        return Err(LedgerError::NotAFile(path.to_path_buf()));
    }

    let mut lines = Vec::with_capacity(records.len());
    for record in records {
        let mut line = serde_json::to_vec(record).map_err(LedgerError::Serialize)?;
        line.push(b'\n');
        lines.push(line);
    }

    let parent = parent_dir(path);
    match fs::metadata(parent) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(LedgerError::ParentNotDirectory(parent.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(LedgerError::ParentMissing(parent.to_path_buf()));
        }
        Err(source) => {
            return Err(LedgerError::Io {
                path: parent.to_path_buf(),
                source,
            });
        }
    }

    let existed = match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            return Err(LedgerError::NotAFile(path.to_path_buf()));
        }
        Ok(_) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(source) => {
            return Err(LedgerError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    if existed && !ends_with_newline(path)? {
        return Err(LedgerError::TruncatedTail {
            path: path.to_path_buf(),
        });
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    for line in lines {
        file.write_all(&line).map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        file.sync_all().map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    drop(file);
    if !existed {
        crate::report_io::sync_directory(parent);
    }
    Ok(())
}

/// Whether a non-empty ledger ends with `\n`. An empty file returns `true`
/// because there is no partial line to protect.
fn ends_with_newline(path: &Path) -> Result<bool, LedgerError> {
    let mut file = File::open(path).map_err(|source| LedgerError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let length = file
        .metadata()
        .map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?
        .len();
    if length == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))
        .map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    let mut byte = [0u8; 1];
    file.read_exact(&mut byte)
        .map_err(|source| LedgerError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(byte[0] == b'\n')
}

/// Read every record from a JSONL ledger.
///
/// Parsing is strict: a bad line returns `ParseLine` with its 1-based line
/// number, a missing final newline returns `TrailingIncompleteLine`, and a
/// different `schema_version` returns `UnsupportedSchema`. The version is
/// checked before the record body is deserialized, so an old `res0-ledger-1`
/// line reports the version mismatch rather than a missing-field error. No line
/// is skipped. An empty file is a valid empty ledger.
pub fn read_records(path: &Path) -> Result<Vec<LedgerRecord>, LedgerError> {
    if path.as_os_str().is_empty() {
        return Err(LedgerError::NotAFile(path.to_path_buf()));
    }

    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            return Err(LedgerError::NotAFile(path.to_path_buf()));
        }
        Ok(_) => {}
        Err(source) => {
            return Err(LedgerError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    }

    let bytes = fs::read(path).map_err(|source| LedgerError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut records = Vec::new();
    if bytes.is_empty() {
        return Ok(records);
    }

    let terminated = bytes.ends_with(b"\n");
    let body = if terminated {
        &bytes[..bytes.len() - 1]
    } else {
        &bytes[..]
    };
    let lines: Vec<&[u8]> = body.split(|byte| *byte == b'\n').collect();
    for (index, line_bytes) in lines.iter().enumerate() {
        let line = index + 1;
        if !terminated && line == lines.len() {
            return Err(LedgerError::TrailingIncompleteLine { line });
        }
        let value: serde_json::Value = serde_json::from_slice(line_bytes)
            .map_err(|source| LedgerError::ParseLine { line, source })?;
        let fallback = "<missing>";
        let found = value
            .get("schema_version")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(fallback);
        if found != SCHEMA_VERSION {
            return Err(LedgerError::UnsupportedSchema {
                line,
                found: found.to_string(),
            });
        }
        let record: LedgerRecord = serde_json::from_value(value)
            .map_err(|source| LedgerError::ParseLine { line, source })?;
        records.push(record);
    }
    Ok(records)
}

fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push(HEX[(byte >> 4) as usize] as char);
        hex.push(HEX[(byte & 0x0f) as usize] as char);
    }
    hex
}
