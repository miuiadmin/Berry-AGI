//! `--res1-anchor-manifest`: deterministic anchor manifests from a local frame.
//!
//! It reads one local `res1-anchor-frame-1` JSON file and emits
//! `res1-anchor-manifest-1`: for every requested target size `n`, a nested
//! anchor manifest with the selected task ids, the covered families, a
//! `task_set_digest`, a `selection_digest`, a `freeze_receipt` and a
//! task-ID-level disjointness report against the frame's optional
//! `other_splits`. It does not call a model, run a suite, write a file or use
//! the network.
//!
//! Two digests with distinct jobs:
//!
//! - `task_set_digest = sha256(canonical(sorted([{task_id, content_sha256}])))`
//!   is pure task-set identity. It does not depend on the frame, the requested
//!   `n` or input order, so the same task set has the same digest across
//!   frames. A claim's `splits[].task_set_digest` for this anchor takes this
//!   value.
//! - `selection_digest = sha256(canonical({frame_digest, n, selected}))` binds
//!   the exact selection to its frame and requested size; `selected` is in
//!   selection order. `freeze_receipt.digest` binds `task_set_digest`,
//!   `selection_digest`, `frame_digest`, `n` and `recorded_at`.
//!
//! Selection is deterministic, not random. Tasks are grouped by family in
//! byte-wise `BTreeMap` order and, inside each family, sorted ascending by
//! `sha256(seed + "\n" + task_id + "\n" + content_sha256)` with `task_id` as
//! the tie-breaker. One task per family is taken per round, in family order,
//! until `n` tasks are selected or the pool is exhausted. Because the
//! round-robin sequence does not depend on `n` and `target_sizes` is strictly
//! ascending, the `n` set is a prefix of every larger set in the same frame
//! (nested superset).
//!
//! `min_per_family` is a selection floor, not a frame-wide pool gate: a
//! manifest is `ok` only when it selects at least `min_per_family` tasks from
//! every family in the frame. A smaller `n`, or a family whose pool is below
//! the floor, therefore yields `insufficient` for that manifest with a
//! machine-readable reason (`n_exceeds_available` and/or
//! `family_below_min_per_family`), while selection still runs.
//!
//! Status precedence: `insufficient` (fewer than `n` tasks available, or a
//! family selected below `min_per_family`) wins over `overlap` (a selected task
//! id also appears in an `other_splits` entry), which wins over `ok`. Every
//! `other_splits` entry is always reported, including zero-overlap entries.
//!
//! `disjointness[].checked_digest` is the other split's declared
//! `task_set_digest`, echoed verbatim from the frame. That is exactly the value
//! `--res1-check` compares with `splits[].disjoint_from[].checked_digest`, so a
//! claim author can copy it unchanged; `selected_ids_digest` is the separate
//! fingerprint of the selected anchor ids that was checked. The declared
//! `other_splits[].task_set_digest` is part of the canonical frame, so
//! `frame_digest` (and therefore `selection_digest` and the freeze receipt)
//! binds it; changing only that field changes every manifest digest except the
//! pure task-set identity.
//!
//! Canonical JSON: objects carry lexicographically sorted keys, no whitespace
//! and UTF-8 text; arrays keep their documented order. All digests are
//! lowercase SHA-256 hex. `content_sha256` accepts `sha256:<64 hex>` or
//! `<64 hex>` in either hex case and is normalized to `sha256:<64 lowercase
//! hex>` before selection and hashing, so equivalent spellings produce the
//! same `frame_digest`, order and task-set digest.
//!
//! The output is a selection record, not evidence: the frame is self-attested
//! local input, deterministic selection is not a random sample, and
//! disjointness compares task-ID strings only. It is not a statistical proof,
//! a measurement, a claim certification or an owner signature.
//!
//! Duplicate object keys are a parse-layer typed error for `manifest_path` and
//! the CLI: the raw bytes are scanned once before `serde_json` parses them, and
//! the first repeated key at any depth (objects inside arrays and unknown
//! fields included) is an `InvalidFrame` whose RFC 6901 pointer names the later
//! occurrence. Keys compare after JSON decoding; the scan never preempts
//! `serde_json`, so syntax, number-range and recursion-depth errors still win
//! and a duplicate is reported only after the whole document parses. Unknown
//! fields are otherwise ignored. `manifest_value` receives an already-parsed
//! `Value`, where last-wins has already collapsed any duplicate, so this
//! guarantee is `manifest_path`/CLI-only.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};

pub const SCHEMA_VERSION: &str = "res1-anchor-manifest-1";
pub const FRAME_SCHEMA: &str = "res1-anchor-frame-1";
/// Fixed freeze receipt kind for an anchor manifest derived from a frame.
pub const FREEZE_KIND: &str = "anchor-frame-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceClass {
    RealTask,
    PublicBenchmarkProxy,
    Synthetic,
}

impl ProvenanceClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RealTask => "real_task",
            Self::PublicBenchmarkProxy => "public_benchmark_proxy",
            Self::Synthetic => "synthetic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExposureStatus {
    NotExposed,
    GateRead,
    FeedbackExposed,
    SealedRead,
}

impl ExposureStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotExposed => "not_exposed",
            Self::GateRead => "gate_read",
            Self::FeedbackExposed => "feedback_exposed",
            Self::SealedRead => "sealed_read",
        }
    }
}

/// One task in the normalized frame. `content_sha256` is stored in its
/// normalized `sha256:<64 lowercase hex>` form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameTask {
    pub task_id: String,
    pub family: String,
    pub provenance_class: ProvenanceClass,
    pub source: String,
    pub content_sha256: String,
    pub exposure_status: ExposureStatus,
}

/// One comparison split. `task_ids` is deduplicated and sorted so the set
/// intersection does not depend on input order. `task_set_digest` is the
/// claim-side `splits[].task_set_digest` declared for this split; it is echoed
/// verbatim into `disjointness[].checked_digest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherSplit {
    pub split_id: String,
    pub task_set_digest: String,
    pub task_ids: Vec<String>,
}

/// The normalized `res1-anchor-frame-1` input. Unknown fields are ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorFrame {
    pub schema_version: String,
    pub frame_id: String,
    pub recorded_at: String,
    pub seed: String,
    pub target_sizes: Vec<usize>,
    pub min_per_family: usize,
    pub tasks: Vec<FrameTask>,
    pub other_splits: Vec<OtherSplit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestReport {
    pub schema_version: String,
    /// Path of the frame, as given on the command line.
    pub source: String,
    pub frame_id: String,
    /// SHA-256 of the canonical normalized frame.
    pub frame_digest: String,
    /// Frame-wide task count per family. Every manifest's selection is drawn
    /// from this pool; a family below `min_per_family` here makes every
    /// manifest that covers it `insufficient`.
    pub family_pool_counts: BTreeMap<String, usize>,
    pub manifests: Vec<AnchorManifest>,
    pub caveats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorManifest {
    /// Requested size. Equals `required_n`; kept as the manifest's identity.
    pub n: usize,
    /// Selected task ids in round-robin selection order.
    pub task_ids: Vec<String>,
    /// Families actually covered by the selection, sorted.
    pub families: Vec<String>,
    /// Pure task-set identity:
    /// `sha256(canonical(sorted([{task_id, content_sha256}])))`. Independent of
    /// the frame, `n` and input order. A claim's `splits[].task_set_digest`
    /// for this anchor takes this value.
    pub task_set_digest: String,
    /// `sha256(canonical({frame_digest, n, selected}))` with `selected` in
    /// selection order. Binds the exact selection to its frame and requested
    /// size.
    pub selection_digest: String,
    pub freeze_receipt: FreezeReceipt,
    /// One entry per `other_splits` split, sorted by `split_id`.
    pub disjointness: Vec<SplitDisjointness>,
    /// `ok`, `insufficient` or `overlap`.
    pub status: String,
    /// Empty for `ok`/`overlap`; otherwise the applicable reasons in fixed
    /// order: `n_exceeds_available`, `family_below_min_per_family`.
    pub insufficient_reasons: Vec<String>,
    pub required_n: usize,
    pub available_n: usize,
    /// Selected task count per frame family, including zero for families the
    /// selection does not cover. `status=ok` requires every entry to be at
    /// least `min_per_family`.
    pub family_selected_counts: BTreeMap<String, usize>,
}

impl AnchorManifest {
    pub fn is_ok(&self) -> bool {
        self.status == "ok"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeReceipt {
    pub kind: String,
    pub digest: String,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitDisjointness {
    pub split_id: String,
    pub task_overlap_count: usize,
    /// The other split's declared `task_set_digest`, echoed verbatim from the
    /// frame. Copy this into `splits[].disjoint_from[].checked_digest`:
    /// `--res1-check` compares it with that split's `task_set_digest`.
    pub checked_digest: String,
    /// SHA-256 of the canonical sorted selected anchor task ids: the
    /// selection-side fingerprint this entry was checked against.
    pub selected_ids_digest: String,
}

/// Typed `--res1-anchor-manifest` failures. Every one maps to exit code 1: the
/// frame could not be read or understood, so no manifest is produced.
#[derive(Debug)]
pub enum ManifestError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    MissingSchemaVersion {
        path: PathBuf,
    },
    UnsupportedSchema {
        path: PathBuf,
        found: String,
    },
    InvalidFrame {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse { path, source } => write!(
                formatter,
                "{}: invalid JSON anchor frame: {source}",
                path.display()
            ),
            Self::MissingSchemaVersion { path } => write!(
                formatter,
                "{}: anchor frame has no string schema_version",
                path.display()
            ),
            Self::UnsupportedSchema { path, found } => write!(
                formatter,
                "{}: unsupported anchor frame schema {found}; expected {FRAME_SCHEMA}",
                path.display()
            ),
            Self::InvalidFrame { path, message } => {
                write!(
                    formatter,
                    "{}: invalid anchor frame: {message}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for ManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::MissingSchemaVersion { .. }
            | Self::UnsupportedSchema { .. }
            | Self::InvalidFrame { .. } => None,
        }
    }
}

/// Read and evaluate one local JSON anchor frame. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidFrame` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn manifest_path(path: &Path) -> Result<ManifestReport, ManifestError> {
    let bytes = fs::read(path).map_err(|source| ManifestError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| ManifestError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return Err(invalid(
            path,
            format!(
                "{}: {}",
                duplicate.pointer,
                duplicate_key_message(&duplicate.key)
            ),
        ));
    }
    manifest_value_with_path(path, &path.display().to_string(), &value)
}

/// Evaluate an already-parsed anchor frame. `source` is only echoed into the
/// output. This is the entry point used by tests.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is a
/// `manifest_path`/CLI guarantee and does not apply here.
pub fn manifest_value(source: &str, value: &Value) -> Result<ManifestReport, ManifestError> {
    manifest_value_with_path(Path::new(source), source, value)
}

fn manifest_value_with_path(
    path: &Path,
    source: &str,
    value: &Value,
) -> Result<ManifestReport, ManifestError> {
    let frame = parse_frame(path, value)?;
    let frame_digest = frame_digest(&frame);
    let ordered = selection_order(&frame);
    let family_counts = family_counts(&frame);
    let family_pool_counts: BTreeMap<String, usize> = family_counts
        .iter()
        .map(|(family, count)| ((*family).to_string(), *count))
        .collect();
    let family_names: Vec<&str> = family_counts.keys().copied().collect();
    let available_n = frame.tasks.len();

    let manifests = frame
        .target_sizes
        .iter()
        .map(|&n| {
            let selected: Vec<&FrameTask> = ordered.iter().take(n).copied().collect();
            let disjointness = disjointness(&selected, &frame.other_splits);
            let overlap = disjointness
                .iter()
                .any(|entry| entry.task_overlap_count > 0);
            let family_selected_counts = selected_family_counts(&selected, &family_names);
            let mut insufficient_reasons = Vec::new();
            if selected.len() < n {
                insufficient_reasons.push("n_exceeds_available".to_string());
            }
            if family_selected_counts
                .values()
                .any(|&count| count < frame.min_per_family)
            {
                insufficient_reasons.push("family_below_min_per_family".to_string());
            }
            let status = if !insufficient_reasons.is_empty() {
                "insufficient"
            } else if overlap {
                "overlap"
            } else {
                "ok"
            };
            let task_ids: Vec<String> = selected.iter().map(|task| task.task_id.clone()).collect();
            let families: Vec<String> = selected
                .iter()
                .map(|task| task.family.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let task_set_digest = task_set_digest(&selected);
            let selection_digest = selection_digest(&frame_digest, n, &selected);
            let receipt_digest = freeze_receipt_digest(
                &task_set_digest,
                &selection_digest,
                &frame_digest,
                n,
                &frame.recorded_at,
            );
            AnchorManifest {
                n,
                task_ids,
                families,
                task_set_digest,
                selection_digest,
                freeze_receipt: FreezeReceipt {
                    kind: FREEZE_KIND.to_string(),
                    digest: receipt_digest,
                    recorded_at: frame.recorded_at.clone(),
                },
                disjointness,
                status: status.to_string(),
                insufficient_reasons,
                required_n: n,
                available_n,
                family_selected_counts,
            }
        })
        .collect();

    Ok(ManifestReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        frame_id: frame.frame_id.clone(),
        frame_digest,
        family_pool_counts,
        manifests,
        caveats: caveats(),
    })
}

fn parse_frame(path: &Path, value: &Value) -> Result<AnchorFrame, ManifestError> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(path, "frame must be a JSON object"))?;
    let schema = object
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| ManifestError::MissingSchemaVersion {
            path: path.to_path_buf(),
        })?;
    if schema != FRAME_SCHEMA {
        return Err(ManifestError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: schema.to_string(),
        });
    }

    let frame_id =
        required_non_empty_string(object, "frame_id").map_err(|message| invalid(path, message))?;
    let recorded_at = required_non_empty_string(object, "recorded_at")
        .map_err(|message| invalid(path, message))?;
    if parse_date(&recorded_at).is_none() {
        return Err(invalid(
            path,
            format!("field `recorded_at` must be a real YYYY-MM-DD date, got `{recorded_at}`"),
        ));
    }
    let seed =
        required_non_empty_string(object, "seed").map_err(|message| invalid(path, message))?;

    let raw_target_sizes =
        required_array(object, "target_sizes").map_err(|message| invalid(path, message))?;
    if raw_target_sizes.is_empty() {
        return Err(invalid(path, "field `target_sizes` must not be empty"));
    }
    let mut target_sizes = Vec::with_capacity(raw_target_sizes.len());
    for (index, item) in raw_target_sizes.iter().enumerate() {
        let value = item
            .as_u64()
            .ok_or_else(|| invalid(path, format!("target_sizes[{index}] must be an integer")))?;
        let size = usize::try_from(value)
            .map_err(|_| invalid(path, format!("target_sizes[{index}] is too large: {value}")))?;
        if size == 0 {
            return Err(invalid(
                path,
                format!("target_sizes[{index}] must be at least 1"),
            ));
        }
        if let Some(previous) = target_sizes.last()
            && size <= *previous
        {
            return Err(invalid(
                path,
                "target_sizes must be strictly ascending and deduplicated",
            ));
        }
        target_sizes.push(size);
    }

    let min_per_family =
        required_usize(object, "min_per_family").map_err(|message| invalid(path, message))?;
    if min_per_family == 0 {
        return Err(invalid(path, "field `min_per_family` must be at least 1"));
    }

    let raw_tasks = required_array(object, "tasks").map_err(|message| invalid(path, message))?;
    if raw_tasks.is_empty() {
        return Err(invalid(path, "field `tasks` must not be empty"));
    }
    let mut tasks = Vec::with_capacity(raw_tasks.len());
    let mut task_ids = HashSet::with_capacity(raw_tasks.len());
    for (index, item) in raw_tasks.iter().enumerate() {
        let task = parse_task(path, index, item)?;
        if !task_ids.insert(task.task_id.clone()) {
            return Err(invalid(
                path,
                format!("duplicate task_id `{}`", task.task_id),
            ));
        }
        tasks.push(task);
    }

    let other_splits = parse_other_splits(path, object)?;

    Ok(AnchorFrame {
        schema_version: schema.to_string(),
        frame_id,
        recorded_at,
        seed,
        target_sizes,
        min_per_family,
        tasks,
        other_splits,
    })
}

fn parse_task(path: &Path, index: usize, value: &Value) -> Result<FrameTask, ManifestError> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(path, format!("tasks[{index}] must be a JSON object")))?;
    let task_id = required_non_empty_string(object, "task_id")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let family = required_non_empty_string(object, "family")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let provenance_class = required_non_empty_string(object, "provenance_class")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let provenance_class = parse_provenance_class(path, index, &provenance_class)?;
    let source = required_non_empty_string(object, "source")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let content_sha256 = required_non_empty_string(object, "content_sha256")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let content_sha256 = normalize_content_sha256(path, index, &content_sha256)?;
    let exposure_status = required_non_empty_string(object, "exposure_status")
        .map_err(|message| invalid(path, format!("tasks[{index}]: {message}")))?;
    let exposure_status = parse_exposure_status(path, index, &exposure_status)?;
    Ok(FrameTask {
        task_id,
        family,
        provenance_class,
        source,
        content_sha256,
        exposure_status,
    })
}

fn parse_provenance_class(
    path: &Path,
    index: usize,
    raw: &str,
) -> Result<ProvenanceClass, ManifestError> {
    match raw {
        "real_task" => Ok(ProvenanceClass::RealTask),
        "public_benchmark_proxy" => Ok(ProvenanceClass::PublicBenchmarkProxy),
        "synthetic" => Ok(ProvenanceClass::Synthetic),
        other => Err(invalid(
            path,
            format!(
                "tasks[{index}]: unknown provenance_class `{other}`; expected real_task, public_benchmark_proxy or synthetic"
            ),
        )),
    }
}

fn parse_exposure_status(
    path: &Path,
    index: usize,
    raw: &str,
) -> Result<ExposureStatus, ManifestError> {
    match raw {
        "not_exposed" => Ok(ExposureStatus::NotExposed),
        "gate_read" => Ok(ExposureStatus::GateRead),
        "feedback_exposed" => Ok(ExposureStatus::FeedbackExposed),
        "sealed_read" => Ok(ExposureStatus::SealedRead),
        other => Err(invalid(
            path,
            format!(
                "tasks[{index}]: unknown exposure_status `{other}`; expected not_exposed, gate_read, feedback_exposed or sealed_read"
            ),
        )),
    }
}

fn normalize_content_sha256(path: &Path, index: usize, raw: &str) -> Result<String, ManifestError> {
    let hex = raw.strip_prefix("sha256:").unwrap_or(raw);
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid(
            path,
            format!(
                "tasks[{index}]: content_sha256 must be `sha256:<64 hex>` or 64 hex, got `{raw}`"
            ),
        ));
    }
    Ok(format!("sha256:{}", hex.to_ascii_lowercase()))
}

fn parse_other_splits(
    path: &Path,
    object: &Map<String, Value>,
) -> Result<Vec<OtherSplit>, ManifestError> {
    let raw_splits = match object.get("other_splits") {
        Some(Value::Null) | None => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(invalid(
                path,
                "field `other_splits` must be an array when present",
            ));
        }
    };
    let mut seen = HashSet::with_capacity(raw_splits.len());
    let mut splits = Vec::with_capacity(raw_splits.len());
    for (index, item) in raw_splits.iter().enumerate() {
        let split = item
            .as_object()
            .ok_or_else(|| invalid(path, format!("other_splits[{index}] must be a JSON object")))?;
        let split_id = required_non_empty_string(split, "split_id")
            .map_err(|message| invalid(path, format!("other_splits[{index}]: {message}")))?;
        if !seen.insert(split_id.clone()) {
            return Err(invalid(path, format!("duplicate split_id `{split_id}`")));
        }
        let task_set_digest = required_non_empty_string(split, "task_set_digest")
            .map_err(|message| invalid(path, format!("other_splits[{index}]: {message}")))?;
        let raw_ids = required_array(split, "task_ids")
            .map_err(|message| invalid(path, format!("other_splits[{index}]: {message}")))?;
        let mut task_ids = BTreeSet::new();
        for (task_index, task_id) in raw_ids.iter().enumerate() {
            let Some(task_id) = task_id.as_str() else {
                return Err(invalid(
                    path,
                    format!("other_splits[{index}].task_ids[{task_index}] must be a string"),
                ));
            };
            task_ids.insert(task_id.to_string());
        }
        splits.push(OtherSplit {
            split_id,
            task_set_digest,
            task_ids: task_ids.into_iter().collect(),
        });
    }
    splits.sort_by(|left, right| left.split_id.cmp(&right.split_id));
    Ok(splits)
}

fn required_string(object: &Map<String, Value>, key: &str) -> Result<String, String> {
    match object.get(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(format!("field `{key}` must be a string")),
        None => Err(format!("missing string field `{key}`")),
    }
}

fn required_non_empty_string(object: &Map<String, Value>, key: &str) -> Result<String, String> {
    let value = required_string(object, key)?;
    if value.is_empty() {
        Err(format!("field `{key}` must be non-empty"))
    } else {
        Ok(value)
    }
}

fn required_usize(object: &Map<String, Value>, key: &str) -> Result<usize, String> {
    let raw = object
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing non-negative integer field `{key}`"))?;
    usize::try_from(raw).map_err(|_| format!("field `{key}` is too large: {raw}"))
}

fn required_array<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a Vec<Value>, String> {
    match object.get(key) {
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(format!("field `{key}` must be an array")),
        None => Err(format!("missing array field `{key}`")),
    }
}

fn invalid(path: &Path, message: impl Into<String>) -> ManifestError {
    ManifestError::InvalidFrame {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

fn family_counts(frame: &AnchorFrame) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for task in &frame.tasks {
        *counts.entry(task.family.as_str()).or_insert(0) += 1;
    }
    counts
}

/// Selected task count per family, keyed by every family in the frame and
/// defaulting to zero, so an uncovered family is visible and fails the floor.
fn selected_family_counts(
    selected: &[&FrameTask],
    family_names: &[&str],
) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = family_names
        .iter()
        .map(|family| ((*family).to_string(), 0))
        .collect();
    for task in selected {
        *counts.entry(task.family.clone()).or_insert(0) += 1;
    }
    counts
}

/// The deterministic round-robin sequence. Every `n` selection is a prefix of
/// this sequence, which is what makes the nested-superset property hold.
fn selection_order(frame: &AnchorFrame) -> Vec<&FrameTask> {
    let mut by_family: BTreeMap<&str, Vec<&FrameTask>> = BTreeMap::new();
    for task in &frame.tasks {
        by_family
            .entry(task.family.as_str())
            .or_default()
            .push(task);
    }
    for tasks in by_family.values_mut() {
        tasks.sort_by(|left, right| {
            selection_hash(&frame.seed, left)
                .cmp(&selection_hash(&frame.seed, right))
                .then_with(|| left.task_id.cmp(&right.task_id))
        });
    }
    let mut order = Vec::with_capacity(frame.tasks.len());
    let mut round = 0;
    loop {
        let mut added = false;
        for tasks in by_family.values() {
            if let Some(task) = tasks.get(round) {
                order.push(*task);
                added = true;
            }
        }
        if !added {
            return order;
        }
        round += 1;
    }
}

fn selection_hash(seed: &str, task: &FrameTask) -> String {
    sha256_hex(format!("{seed}\n{}\n{}", task.task_id, task.content_sha256).as_bytes())
}

fn disjointness(selected: &[&FrameTask], splits: &[OtherSplit]) -> Vec<SplitDisjointness> {
    let selected_set: BTreeSet<&str> = selected.iter().map(|task| task.task_id.as_str()).collect();
    let mut sorted_ids: Vec<&str> = selected.iter().map(|task| task.task_id.as_str()).collect();
    sorted_ids.sort_unstable();
    let selected_ids_digest = sha256_hex(canonical_json(&json!(sorted_ids)).as_bytes());
    splits
        .iter()
        .map(|split| SplitDisjointness {
            split_id: split.split_id.clone(),
            task_overlap_count: split
                .task_ids
                .iter()
                .filter(|task_id| selected_set.contains(task_id.as_str()))
                .count(),
            // Echoed verbatim: this is the claim-side identity the checker
            // compares against, not a digest computed from `task_ids`.
            checked_digest: split.task_set_digest.clone(),
            selected_ids_digest: selected_ids_digest.clone(),
        })
        .collect()
}

/// Pure task-set identity: `sha256(canonical(sorted([{task_id,
/// content_sha256}])))`. Sorting by `task_id` makes it independent of the
/// selection order, the frame and the requested `n`.
fn task_set_digest(selected: &[&FrameTask]) -> String {
    let mut entries: Vec<(&str, &str)> = selected
        .iter()
        .map(|task| (task.task_id.as_str(), task.content_sha256.as_str()))
        .collect();
    entries.sort_unstable_by(|left, right| left.0.cmp(right.0));
    let entries: Vec<Value> = entries
        .into_iter()
        .map(|(task_id, content_sha256)| {
            json!({
                "task_id": task_id,
                "content_sha256": content_sha256,
            })
        })
        .collect();
    sha256_hex(canonical_json(&Value::Array(entries)).as_bytes())
}

/// Selection identity: `sha256(canonical({frame_digest, n, selected}))` with
/// `selected` in selection order.
fn selection_digest(frame_digest: &str, n: usize, selected: &[&FrameTask]) -> String {
    let selected: Vec<Value> = selected
        .iter()
        .map(|task| {
            json!({
                "task_id": task.task_id,
                "content_sha256": task.content_sha256,
            })
        })
        .collect();
    let value = json!({
        "frame_digest": frame_digest,
        "n": n,
        "selected": selected,
    });
    sha256_hex(canonical_json(&value).as_bytes())
}

fn freeze_receipt_digest(
    task_set_digest: &str,
    selection_digest: &str,
    frame_digest: &str,
    n: usize,
    recorded_at: &str,
) -> String {
    let value = json!({
        "task_set_digest": task_set_digest,
        "selection_digest": selection_digest,
        "frame_digest": frame_digest,
        "n": n,
        "recorded_at": recorded_at,
    });
    sha256_hex(canonical_json(&value).as_bytes())
}

fn frame_digest(frame: &AnchorFrame) -> String {
    sha256_hex(canonical_json(&canonical_frame(frame)).as_bytes())
}

/// The canonical frame: known fields only, tasks sorted by `task_id`, splits
/// sorted by `split_id` with deduplicated sorted `task_ids` and their declared
/// `task_set_digest`, and normalized `content_sha256` values. Absent and empty
/// `other_splits` are identical.
fn canonical_frame(frame: &AnchorFrame) -> Value {
    let mut tasks: Vec<&FrameTask> = frame.tasks.iter().collect();
    tasks.sort_by(|left, right| left.task_id.cmp(&right.task_id));
    let tasks: Vec<Value> = tasks
        .iter()
        .map(|task| {
            json!({
                "task_id": task.task_id,
                "family": task.family,
                "provenance_class": task.provenance_class.as_str(),
                "source": task.source,
                "content_sha256": task.content_sha256,
                "exposure_status": task.exposure_status.as_str(),
            })
        })
        .collect();
    let other_splits: Vec<Value> = frame
        .other_splits
        .iter()
        .map(|split| {
            json!({
                "split_id": split.split_id,
                "task_set_digest": split.task_set_digest,
                "task_ids": split.task_ids,
            })
        })
        .collect();
    json!({
        "schema_version": frame.schema_version,
        "frame_id": frame.frame_id,
        "recorded_at": frame.recorded_at,
        "seed": frame.seed,
        "target_sizes": frame.target_sizes,
        "min_per_family": frame.min_per_family,
        "tasks": tasks,
        "other_splits": other_splits,
    })
}

fn caveats() -> Vec<String> {
    vec![
        "self_attested: the frame is local, self-declared input. The digests and freeze receipt are computed from it, not independently attested; anyone who can edit the frame can produce a different digest.".to_string(),
        "not a statistical proof: an anchor manifest is a deterministic selection record. It does not measure performance, non-inferiority, contamination or coverage, and it is not evidence for a claim grade.".to_string(),
        "selection is deterministic not random: families are ordered and tasks are ranked by a seeded hash, then taken round-robin. The result is reproducible but is not a random sample and supports no sampling-theory inference.".to_string(),
        "disjointness is task-ID level only: overlap counts compare task_id strings against other_splits. checked_digest is the other split's declared task_set_digest, echoed from the frame and not recomputed here; selected_ids_digest is only a fingerprint of the selected anchor ids. Neither inspects content, lineage, near-duplicates or semantic overlap, and a zero count does not prove the splits are independent.".to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Canonical JSON and hashing
// ---------------------------------------------------------------------------

fn canonical_json(value: &Value) -> String {
    let mut output = String::new();
    write_canonical(value, &mut output);
    output
}

fn write_canonical(value: &Value, output: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            output.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(
                    &serde_json::to_string(key).expect("JSON object key is serializable"),
                );
                output.push(':');
                let item = map
                    .get(key.as_str())
                    .expect("key came from the same object");
                write_canonical(item, output);
            }
            output.push('}');
        }
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_canonical(item, output);
            }
            output.push(']');
        }
        scalar => {
            output.push_str(&serde_json::to_string(scalar).expect("JSON scalar is serializable"))
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------

fn parse_date(raw: &str) -> Option<(u32, u32, u32)> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let mut digits = [0u32; 8];
    for (slot, index) in [0, 1, 2, 3, 5, 6, 8, 9].into_iter().enumerate() {
        let byte = bytes[index];
        if !byte.is_ascii_digit() {
            return None;
        }
        digits[slot] = u32::from(byte - b'0');
    }
    let year = digits[0] * 1000 + digits[1] * 100 + digits[2] * 10 + digits[3];
    let month = digits[4] * 10 + digits[5];
    let day = digits[6] * 10 + digits[7];
    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}
