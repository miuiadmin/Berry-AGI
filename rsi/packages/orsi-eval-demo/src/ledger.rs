//! Append-only JSONL run ledger and history reader.
//!
//! The ledger is a local demo archive: every invocation appends one summary
//! record per suite so results can be compared across runs. It is not a public
//! benchmark, model-capability evidence, a signature, or an external
//! attestation. `run_id` is derived from the report bytes and the write
//! timestamp, never a random value, and `report_sha256` is a local integrity
//! label for the same JSON payload. `measurement_id` names the measurement
//! inputs (suite/case set/fixture version for demo suites; BFCL category,
//! dataset file bytes, predictions bytes, selected ids and executor labels for
//! the tool suite), not the result: it deliberately excludes grade and
//! decision so one measurement can be compared before and after a result
//! change. It is a local identity, not a signature.
//! Anyone who can write the file can append to or edit it; append-only here
//! means the writer never rewrites the file, not that the content is
//! tamper-proof.
//!
//! Duplicate object keys in any ledger line are a parse-layer typed error for
//! the JSONL reader (`read_records`, used by `--history` and `--compare`): each
//! line's raw bytes are scanned once before `serde_json` parses them, and the
//! first repeated key at any depth is a `DuplicateKeyLine` carrying the 1-based
//! line number and the RFC 6901 pointer to the later occurrence. Keys compare
//! after JSON decoding; the scan never preempts `serde_json`, so syntax errors
//! still win and a duplicate is reported only after the whole line parses.
//! Unknown fields are otherwise ignored (and dropped when `--history --json`
//! re-serializes a record).

use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::bfcl_pins::BfclCategory;
use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};
use crate::provenance::Provenance;

pub const SCHEMA_VERSION: &str = "res0-ledger-4";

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
    /// Tool records carry the BFCL category (`simple`, `multiple`,
    /// `live-simple` or `parallel`). Records written before this field existed
    /// omit it and are treated as `simple` by [`LedgerRecord::tool_category`];
    /// demo-suite records leave it `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<BfclCategory>,
    pub case_count: usize,
    pub claim_grade: String,
    pub decision: String,
    /// What the grade is evidence for, for example `tool_call_correctness_only`
    /// or `split_verifier_harness_smoke`.
    pub claim_scope: String,
    /// How strong the evidence is, for example `real_public_harness_smoke` or
    /// `synthetic_mechanism_demo`.
    pub evidence_level: String,
    /// Local identity of the measurement inputs. Equal ids mean the two
    /// records measured the same inputs and may be compared; the value is not
    /// a signature and does not cover grade or decision.
    pub measurement_id: String,
    /// Tool records carry the dataset revision sidecar when one was supplied.
    /// The revision is an additional label, not the dataset identity: the two
    /// file digests below are what make different dataset bytes incomparable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_revision: Option<String>,
    /// Tool records carry the SHA-256 of the questions file bytes that were
    /// loaded and scored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions_sha256: Option<String>,
    /// Tool records carry the SHA-256 of the possible-answer file bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub possible_answer_sha256: Option<String>,
    /// Tool records carry the SHA-256 of the exact predictions bytes scored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predictions_sha256: Option<String>,
    /// Tool records carry the dataset pin status derived from the two dataset
    /// file digests against the documented BFCL v3 simple pin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_pin_verified: Option<bool>,
    /// Tool records carry the `SHA256SUMS` sidecar status; `None` when no
    /// sidecar was present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_sha256sums_verified: Option<bool>,
    /// Tool records carry the sorted selected case ids. Demo suites leave this
    /// empty; their candidate ids live in `candidates`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected_ids: Vec<String>,
    pub candidates: Vec<LedgerCandidate>,
    /// Local, self-reported run metadata. Not a signature or external
    /// attestation. It is required in `res0-ledger-4`; `res0-ledger-1`,
    /// `res0-ledger-2` and `res0-ledger-3` records are rejected by version
    /// before the body is deserialized, not silently defaulted.
    pub provenance: Provenance,
    pub report_sha256: String,
}

impl LedgerRecord {
    /// Category of a tool record. Older records omit the field and therefore
    /// default to `simple`; the stored `measurement_id` of such a record was
    /// derived without the category piece, so `--compare` still treats it as a
    /// different measurement instead of silently mixing it with a new run.
    pub fn tool_category(&self) -> BfclCategory {
        self.category.unwrap_or(BfclCategory::Simple)
    }
}

/// Inputs for one ledger record. `measurement_id: None` derives the demo-suite
/// measurement from suite, case count, candidate ids and provenance;
/// `Some(..)` is used for tool records whose measurement key covers the dataset
/// file digests, predictions digest, selected ids and executor labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSpec<'a> {
    pub suite: &'a str,
    pub case_count: usize,
    pub claim_grade: &'a str,
    pub decision: &'a str,
    pub claim_scope: &'a str,
    pub evidence_level: &'a str,
    pub candidates: Vec<LedgerCandidate>,
    pub measurement_id: Option<String>,
    /// Tool-only BFCL category; demo suites pass `None`.
    pub category: Option<BfclCategory>,
    pub dataset_revision: Option<String>,
    pub questions_sha256: Option<String>,
    pub possible_answer_sha256: Option<String>,
    pub predictions_sha256: Option<String>,
    pub dataset_pin_verified: Option<bool>,
    pub dataset_sha256sums_verified: Option<bool>,
    pub selected_ids: Vec<String>,
}

/// Claim scope for a demo suite. The values describe what the suite's grade is
/// evidence for; they are not benchmark claims.
pub fn claim_scope_for_suite(suite: &str) -> &'static str {
    match suite {
        "toy" => "toy_rule_engine_demo",
        "real" => "split_verifier_harness_smoke",
        "shared" => "shared_change_claim_demo",
        "isolated" => "isolated_process_claim_demo",
        "selection" => "candidate_grade_discrimination_demo",
        "tool" => crate::tool_suite::CLAIM_SCOPE,
        _ => "unknown_suite",
    }
}

/// Evidence level for a demo suite. Only `real` and `tool` read external public
/// data; the rest are synthetic mechanism demos.
///
/// This is a coarse strength tier, not a suite identity: `real` and `tool`
/// intentionally share `real_public_harness_smoke` because both are harness
/// smokes over external public data. Aggregate with `claim_scope` (or the suite
/// name), not with `evidence_level`; `--compare` only compares within one suite.
pub fn evidence_level_for_suite(suite: &str) -> &'static str {
    match suite {
        "real" | "tool" => crate::tool_suite::EVIDENCE_LEVEL,
        "toy" | "shared" | "isolated" | "selection" => "synthetic_mechanism_demo",
        _ => "unknown_evidence",
    }
}

/// Whether a demo suite executes Python code under its verifier. The toy suite
/// is pure Rust; `real`, `shared`, `isolated` and `selection` run Python
/// subprocesses, so their comparability also depends on the target and the
/// resolved interpreter.
pub(crate) fn suite_executes_python(suite: &str) -> bool {
    matches!(suite, "real" | "shared" | "isolated" | "selection")
}

/// Derive the demo-suite measurement id.
///
/// Canonical encoding: SHA-256 over length-prefixed UTF-8 pieces, where each
/// piece is encoded as its `u64` little-endian byte length followed by its
/// bytes. Pieces are, in order: suite, `case_count` in decimal, each
/// sorted-and-deduplicated candidate id, the provenance fixture digest, and the
/// provenance `orsi_version`. Grade and decision are deliberately absent so the
/// same measurement can be compared across result changes. The fixture digest
/// covers the whole embedded fixture set, not only this suite's fixtures: an
/// unrelated fixture edit therefore invalidates the comparison as well. That
/// conservative over-invalidation is deliberate (fail closed); it cannot turn
/// different inputs into a false regression.
pub fn suite_measurement_id(
    suite: &str,
    case_count: usize,
    candidates: &[LedgerCandidate],
    provenance: &Provenance,
) -> String {
    let ids: BTreeSet<&str> = candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();
    let mut pieces = vec![suite.to_string(), case_count.to_string()];
    pieces.extend(ids.iter().map(|id| (*id).to_string()));
    pieces.push(provenance.fixture_digest.clone());
    pieces.push(provenance.orsi_version.clone());
    measurement_sha256(&pieces)
}

/// Derive the tool-suite measurement id.
///
/// Canonical encoding matches [`suite_measurement_id`]. Pieces are, in order:
/// the literal `tool`, the BFCL category (`simple`, `multiple`,
/// `live-simple` or `parallel`), the dataset revision (empty string when absent), the
/// questions file SHA-256, the possible-answer file SHA-256, the predictions
/// SHA-256, the tool report schema version, the verifier label, the claim
/// scope, the evidence level, the provenance `orsi_version`, then each
/// sorted-and-deduplicated selected id. Grade and decision are deliberately
/// absent. The category makes different BFCL semantics incomparable even when
/// two categories happened to share file bytes; the two file digests make
/// dataset content part of the measurement even when no `REVISION` sidecar
/// exists or its text is wrong; the verifier, schema, scope, evidence and
/// crate-version labels make an executor change visible even when the data and
/// predictions bytes are unchanged.
pub fn tool_measurement_id(
    category: BfclCategory,
    dataset_revision: Option<&str>,
    questions_sha256: &str,
    possible_answer_sha256: &str,
    predictions_sha256: &str,
    selected_ids: &[String],
    provenance: &Provenance,
) -> String {
    let ids: BTreeSet<&str> = selected_ids.iter().map(String::as_str).collect();
    let mut pieces = vec![
        "tool".to_string(),
        category.as_str().to_string(),
        dataset_revision.unwrap_or("").to_string(),
        questions_sha256.to_string(),
        possible_answer_sha256.to_string(),
        predictions_sha256.to_string(),
        crate::tool_suite::SCHEMA_VERSION.to_string(),
        crate::tool_suite::VERIFIER.to_string(),
        crate::tool_suite::CLAIM_SCOPE.to_string(),
        crate::tool_suite::EVIDENCE_LEVEL.to_string(),
        provenance.orsi_version.clone(),
    ];
    pieces.extend(ids.iter().map(|id| (*id).to_string()));
    measurement_sha256(&pieces)
}

fn measurement_sha256(pieces: &[String]) -> String {
    let mut hasher = Sha256::new();
    for piece in pieces {
        hasher.update((piece.len() as u64).to_le_bytes());
        hasher.update(piece.as_bytes());
    }
    hex_digest(&hasher.finalize())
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
    /// A line parsed as JSON but repeats an object key at any depth. The
    /// 1-based line number and the RFC 6901 pointer to the later occurrence
    /// are both reported; last-wins would otherwise silently keep the later
    /// value. Checked after the line parses but before the schema version, so
    /// an old-version line with a duplicate reports the duplicate.
    DuplicateKeyLine {
        line: usize,
        pointer: String,
        key: String,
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
            Self::DuplicateKeyLine { line, pointer, key } => write!(
                formatter,
                "line {line}: {pointer}: {}",
                duplicate_key_message(key)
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
            | Self::UnsupportedSchema { .. }
            | Self::DuplicateKeyLine { .. } => None,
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
/// `spec.measurement_id` is used verbatim when supplied (tool records); demo
/// records derive it from [`suite_measurement_id`]. Neither hash covers
/// `provenance` or the surrounding record envelope, so editing those fields is
/// not detected; the ledger is not tamper-proof.
pub fn build_record<T>(
    spec: RecordSpec<'_>,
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
    let measurement_id = spec.measurement_id.unwrap_or_else(|| {
        suite_measurement_id(spec.suite, spec.case_count, &spec.candidates, provenance)
    });

    Ok(LedgerRecord {
        schema_version: SCHEMA_VERSION.to_string(),
        run_id: format!("run-{}", &run_hash[..16]),
        created_at_unix,
        suite: spec.suite.to_string(),
        category: spec.category,
        case_count: spec.case_count,
        claim_grade: spec.claim_grade.to_string(),
        decision: spec.decision.to_string(),
        claim_scope: spec.claim_scope.to_string(),
        evidence_level: spec.evidence_level.to_string(),
        measurement_id,
        dataset_revision: spec.dataset_revision,
        questions_sha256: spec.questions_sha256,
        possible_answer_sha256: spec.possible_answer_sha256,
        predictions_sha256: spec.predictions_sha256,
        dataset_pin_verified: spec.dataset_pin_verified,
        dataset_sha256sums_verified: spec.dataset_sha256sums_verified,
        selected_ids: spec.selected_ids,
        candidates: spec.candidates,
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
/// checked before the record body is deserialized, so an old `res0-ledger-1`,
/// `res0-ledger-2` or `res0-ledger-3` line reports the version mismatch rather
/// than a missing-field error. No line is skipped. An empty file is a valid
/// empty ledger.
///
/// Each line's raw bytes are also scanned once for duplicate object keys
/// before `serde_json` parses them. A duplicate at any object depth is a
/// `DuplicateKeyLine` carrying the 1-based line number and the RFC 6901
/// pointer to the later occurrence; it is reported after the line parses but
/// before the schema-version check, so an old-version line that also repeats
/// a key reports the duplicate. Syntax errors keep precedence, and a duplicate
/// is reported only after the whole line parses. This covers both `--history`
/// and `--compare`; an old ledger containing duplicate-key lines becomes
/// unreadable instead of being silently misread.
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
        // Cached until the line parses; a duplicate only matters when the
        // bytes are a well-formed JSON document, so serde syntax errors win.
        let duplicate_keys = scan_duplicate_object_keys(line_bytes);
        let value: serde_json::Value = serde_json::from_slice(line_bytes)
            .map_err(|source| LedgerError::ParseLine { line, source })?;
        // Duplicates are reported before the schema-version check, mirroring
        // check_path's duplicates-before-semantics order: an old-version line
        // that also repeats a key reports the duplicate, not the version.
        if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
            return Err(LedgerError::DuplicateKeyLine {
                line,
                pointer: duplicate.pointer,
                key: duplicate.key,
            });
        }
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
