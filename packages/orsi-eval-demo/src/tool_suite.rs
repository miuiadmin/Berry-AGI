//! BFCL v3 tool-call smoke suite (simple, multiple, live-simple, parallel).
//!
//! The module reads BFCL v3 questions and possible answers from a
//! repository-external directory, reads saved candidate calls from a JSONL
//! predictions file, and matches them in the Rust parent process. It does not
//! call the official BFCL AST checker, run a model, or ship BFCL gold in this
//! repository. The report therefore says `derived_expected_call_match`, never
//! BFCL accuracy.
//!
//! Four categories are supported through `--bfcl-category`: `simple` (the
//! default, one function per question and one expected call), `multiple` (2-4
//! question functions and exactly one expected call whose function is named by
//! `possible_answer`), `live-simple` (single-function structure like
//! `simple`, different file names and pin) and `parallel` (one question
//! function and 2-8 expected calls in `possible_answer`). This matches the
//! official BFCL v3 category shapes: official `multiple` also carries exactly
//! one expected call and selects one expected function from the 2-4 question
//! functions, so distractor functions are never matched; official `parallel`
//! carries 2-8 expected calls and is checked without call order.
//!
//! Matching rules follow the official BFCL v3 AST checker at the parsed JSON
//! value level:
//! - the function name is the name declared by the question schema, matched
//!   exactly or with dots converted to underscores (the official
//!   `convert_func_name` form used by models that cannot carry dots); a short
//!   `possible_answer` name is not accepted when the schema name differs;
//! - for `multiple`, the `possible_answer` function name must exactly equal one
//!   of the question function names (official `find_description` equality); for
//!   `simple`/`live-simple`, the single question function is used and the
//!   `possible_answer` dict key is ignored, exactly as the official
//!   `simple_function_checker` ignores it;
//! - each candidate argument is type checked against the schema (string,
//!   integer, float, boolean, array/tuple, dict, any), including the official
//!   int-to-float conversion for float parameters and the official variable
//!   fallback (the first non-empty possible-answer type differs from the schema
//!   type); when a parameter is a variable, the special string/dict/list
//!   checkers are skipped and the candidate must equal an allowed value;
//! - string values use the official `standardize_string` normalization
//!   (remove spaces and `,./-_*^`, lowercase, single quotes to double quotes);
//! - a `dict` parameter treats `possible_answer[param]` as per-key allowed-value
//!   lists: every candidate key must be present, each value must match one of
//!   its allowed values, extra keys fail, and a missing key is allowed only
//!   when its allowed values include the empty string; a list-of-dicts parameter
//!   compares lengths and applies the same rule element by element;
//! - other arrays must match an alternative exactly (order-sensitive) after
//!   standardizing top-level strings;
//! - a missing optional parameter is allowed only when its alternatives include
//!   the empty string; a missing required parameter always fails;
//! - extra arguments fail;
//! - exactly one candidate call is required for `simple`/`multiple`/
//!   `live-simple` (zero or several fail);
//! - for `parallel`, the candidate call count must equal the expected call
//!   count (2-8), and expected calls are consumed in `possible_answer` order:
//!   each expected call takes the first still-unmatched candidate, in
//!   prediction order, whose function name matches and whose arguments satisfy
//!   the rules above. A later expected call cannot reuse a consumed candidate.
//!   This is the official `parallel_function_checker_no_order` greedy form, not
//!   a maximum bipartite matching, so combinations the official checker
//!   rejects are rejected here too;
//! - every normalization is recorded in `deviations`.
//!
//! Non-standard schema types (anything outside the official type mapping, for
//! example `object` or a union type array) fall back to the earlier derived
//! recursive matcher over the JSON domain, including numeric-string coercion.
//! BFCL v3 simple uses only the official types.
//!
//! A case is inexpressible when no schema-valid candidate call list can be
//! constructed from its alternatives (for `parallel`, every expected call must
//! be constructible). Such cases are marked `expressible=false` and counted as
//! derived-matcher reachability, not as an official dataset ceiling.
//!
//! The matcher is not the official BFCL AST checker: it reads parsed JSON
//! values, does not parse Python call text, and the report therefore says
//! `derived_expected_call_match`, never BFCL accuracy. For `multiple` the
//! matcher scope is the official one-expected-call selection
//! (`matching_scope=expected_function_only`); distractor functions are not
//! matched, exactly as in the official checker. For `parallel` the scope is the
//! official no-order greedy selection (`parallel_no_order_greedy`). It also
//! reports a round-trip oracle (literal possible-answer calls) and a
//! schema-valid oracle (official-shaped calls) so the two interpretations can
//! be compared instead of treating a literal round trip as coverage; for
//! `parallel` both oracles feed one candidate call per expected call and a case
//! contributes its call count only when the whole call list passes.
//!
//! The data directory must resolve to a location outside this repository, and
//! the questions, possible_answer and sidecar paths must not resolve into a
//! repository either. A `SHA256SUMS` sidecar (when present) must agree with the
//! two files. The documented BFCL revision and file hashes are pinned per
//! category; a copy that does not match them is reported as unpinned and
//! caveated rather than silently treated as the documented dataset.
//!
//! This is a single-turn suite with no anchor or transfer measurement, so the
//! strongest claim is C1 (`gain > 0`). Zero (or negative) gain is C0.
//!
//! Duplicate object keys in any questions, possible-answer or predictions JSONL
//! line are a parse-layer typed error: each line's raw bytes are scanned once
//! before `serde_json` parses them, and a duplicate at any depth (root or nested
//! inside `arguments`/`properties`/`ground_truth` Value maps) is a `BadJsonLine`
//! carrying the 1-based line number and the RFC 6901 pointer to the later
//! occurrence. serde still owns syntax errors and duplicate *known* fields (its
//! "duplicate field" message is unchanged); the scan adds rejection of duplicate
//! *unknown* keys serde would silently collapse last-wins. A duplicate is
//! reported only after the whole line parses, and no report or ledger record is
//! written. This covers `--tool-suite` and the `--run-all` tool member across all
//! four categories. The `SHA256SUMS`/`REVISION` sidecars are not JSON and are out
//! of scope.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};
use crate::model::{ClaimGrade, Decision};

pub const SCHEMA_VERSION: &str = "res0-tool-call-3";
/// Backwards-compatible name of the default (simple) dataset.
pub const DATASET_NAME: &str = "BFCL v3 simple";
pub const VERIFIER: &str = "derived_expected_call_match";
pub const DEFAULT_GOLD_VISIBILITY: &str = "repo_external";
pub const DEFAULT_CANDIDATE_AUTHORING: &str = "hand_written";
pub const CONTAMINATION_STATUS: &str = "public_no_sealed";
/// What a tool-suite grade claims: tool-call correctness, not Agent or RSI
/// capability.
pub const CLAIM_SCOPE: &str = "tool_call_correctness_only";
/// Evidence level recorded when the tool suite runs against external public
/// BFCL data.
pub const EVIDENCE_LEVEL: &str = "real_public_harness_smoke";
/// Dataset file names and the documented BFCL v3 pins come from the shared
/// [`crate::bfcl_pins`] module so `--fetch-bfcl` and `--tool-suite` cannot
/// drift apart.
pub use crate::bfcl_pins::{
    ANSWERS_FILE, BfclCategory, PINNED_POSSIBLE_ANSWER_SHA256, PINNED_QUESTIONS_SHA256,
    PINNED_REVISION, QUESTIONS_FILE, SHA256SUMS_FILE,
};

/// Optional dataset revision sidecars read from the `--bfcl-data` directory.
pub const REVISION_SIDECARS: [&str; 2] = ["REVISION", "revision.txt"];

/// Typed data and usage failures. None of these may panic or produce a report.
#[derive(Debug)]
pub enum ToolSuiteError {
    DataDirMissing(PathBuf),
    DataDirNotDirectory(PathBuf),
    GoldInsideRepository {
        path: PathBuf,
        repo_root: PathBuf,
    },
    GoldPathSymlink {
        path: PathBuf,
    },
    FileMissing(PathBuf),
    NotAFile(PathBuf),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    BadJsonLine {
        path: PathBuf,
        line: usize,
        message: String,
    },
    DuplicateCaseId {
        path: PathBuf,
        line: usize,
        id: String,
    },
    DuplicateAnswerId {
        path: PathBuf,
        line: usize,
        id: String,
    },
    DuplicatePredictionId {
        path: PathBuf,
        line: usize,
        id: String,
    },
    AnswerMissing {
        path: PathBuf,
        id: String,
    },
    QuestionFunctionCount {
        path: PathBuf,
        line: usize,
        id: String,
        count: usize,
        minimum: usize,
        maximum: usize,
    },
    InvalidGroundTruth {
        path: PathBuf,
        line: usize,
        id: String,
        message: String,
    },
    RequiredWithoutExpected {
        path: PathBuf,
        line: usize,
        id: String,
        parameter: String,
    },
    InvalidChecksums {
        path: PathBuf,
        line: usize,
        message: String,
    },
    ChecksumMissing {
        path: PathBuf,
        file: String,
    },
    ChecksumMismatch {
        path: PathBuf,
        file: String,
        expected: String,
        actual: String,
    },
    PinnedRevisionMismatch {
        path: PathBuf,
        category: BfclCategory,
        expected: String,
        actual: String,
    },
    NoCases(PathBuf),
    SampleZero,
}

impl fmt::Display for ToolSuiteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataDirMissing(path) => write!(
                formatter,
                "BFCL data directory does not exist: {}",
                path.display()
            ),
            Self::DataDirNotDirectory(path) => write!(
                formatter,
                "BFCL data path is not a directory: {}",
                path.display()
            ),
            Self::GoldInsideRepository { path, repo_root } => write!(
                formatter,
                "BFCL data path resolves inside the repository ({} is under {}); keep gold outside the repo",
                path.display(),
                repo_root.display()
            ),
            Self::GoldPathSymlink { path } => write!(
                formatter,
                "BFCL data path is a symlink ({}); keep gold in a real directory outside the repository",
                path.display()
            ),
            Self::FileMissing(path) => write!(
                formatter,
                "required BFCL file does not exist: {}",
                path.display()
            ),
            Self::NotAFile(path) => write!(
                formatter,
                "expected a file, found a non-file path: {}",
                path.display()
            ),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::BadJsonLine {
                path,
                line,
                message,
            } => write!(
                formatter,
                "invalid JSONL at {}:{line}: {message}",
                path.display()
            ),
            Self::DuplicateCaseId { path, line, id } => write!(
                formatter,
                "duplicate case id `{id}` at {}:{line}",
                path.display()
            ),
            Self::DuplicateAnswerId { path, line, id } => write!(
                formatter,
                "duplicate possible-answer id `{id}` at {}:{line}",
                path.display()
            ),
            Self::DuplicatePredictionId { path, line, id } => write!(
                formatter,
                "duplicate prediction id `{id}` at {}:{line}",
                path.display()
            ),
            Self::AnswerMissing { path, id } => write!(
                formatter,
                "possible answers have no ground_truth for id `{id}` in {}",
                path.display()
            ),
            Self::QuestionFunctionCount {
                path,
                line,
                id,
                count,
                minimum,
                maximum,
            } => {
                if minimum == maximum {
                    write!(
                        formatter,
                        "case `{id}` at {}:{line} must declare exactly {minimum} function(s), found {count}",
                        path.display()
                    )
                } else {
                    write!(
                        formatter,
                        "case `{id}` at {}:{line} must declare {minimum}..={maximum} functions, found {count}",
                        path.display()
                    )
                }
            }
            Self::InvalidGroundTruth {
                path,
                line,
                id,
                message,
            } => write!(
                formatter,
                "case `{id}` at {}:{line} has invalid ground_truth: {message}",
                path.display()
            ),
            Self::RequiredWithoutExpected {
                path,
                line,
                id,
                parameter,
            } => write!(
                formatter,
                "case `{id}` at {}:{line}: required parameter `{parameter}` has no ground_truth alternatives",
                path.display()
            ),
            Self::InvalidChecksums {
                path,
                line,
                message,
            } => write!(
                formatter,
                "invalid SHA-256 checksum entry at {}:{line}: {message}",
                path.display()
            ),
            Self::ChecksumMissing { path, file } => write!(
                formatter,
                "{} has no checksum entry for required file `{file}`",
                path.display()
            ),
            Self::ChecksumMismatch {
                path,
                file,
                expected,
                actual,
            } => write!(
                formatter,
                "checksum mismatch for `{file}` in {}: expected {expected}, computed {actual}",
                path.display()
            ),
            Self::PinnedRevisionMismatch {
                path,
                category,
                expected,
                actual,
            } => write!(
                formatter,
                "dataset bytes in {} match the pinned BFCL v3 {category} hashes but the revision sidecar says `{actual}` (expected `{expected}`)",
                path.display()
            ),
            Self::NoCases(path) => write!(
                formatter,
                "BFCL questions file contains no cases: {}",
                path.display()
            ),
            Self::SampleZero => write!(formatter, "--sample must be at least 1"),
        }
    }
}

impl std::error::Error for ToolSuiteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// One BFCL function definition, reduced to the fields the matcher needs.
#[derive(Debug, Clone, Deserialize)]
struct QuestionLine {
    id: String,
    #[serde(default)]
    function: Vec<FunctionDefinition>,
}

#[derive(Debug, Clone, Deserialize)]
struct FunctionDefinition {
    name: String,
    #[serde(default)]
    parameters: Option<FunctionParameters>,
}

#[derive(Debug, Clone, Deserialize)]
struct FunctionParameters {
    #[serde(default)]
    properties: BTreeMap<String, Value>,
    #[serde(default)]
    required: Vec<String>,
}

/// One parsed question before its possible answer is joined. `simple` and
/// `live-simple` carry exactly one function; `multiple` carries 2-4 candidate
/// functions, and the expected one is selected by name from the answer line.
struct LoadedQuestion {
    functions: Vec<FunctionDefinition>,
}

/// `ground_truth` is an array with exactly one single-function object.
#[derive(Debug, Clone, Deserialize)]
struct AnswerLine {
    id: String,
    ground_truth: Vec<BTreeMap<String, BTreeMap<String, Vec<Value>>>>,
}

/// BFCL schema types understood by the official Python checker. Any other
/// declared type (including union type arrays) is `Unknown` and falls back to
/// the derived recursive matcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SchemaType {
    #[default]
    Unknown,
    String,
    Integer,
    Float,
    Boolean,
    Array,
    Tuple,
    Dict,
    Any,
}

impl SchemaType {
    fn from_name(name: &str) -> Self {
        match name {
            "string" => Self::String,
            "integer" => Self::Integer,
            "float" => Self::Float,
            "boolean" => Self::Boolean,
            "array" => Self::Array,
            "tuple" => Self::Tuple,
            "dict" => Self::Dict,
            "any" => Self::Any,
            _ => Self::Unknown,
        }
    }

    /// JSON kind the official `type_checker` requires for this schema type.
    /// `any` maps to `str` in the official `PYTHON_TYPE_MAPPING`.
    fn expected_kind(self) -> Option<JsonKind> {
        match self {
            Self::String | Self::Any => Some(JsonKind::String),
            Self::Integer => Some(JsonKind::Integer),
            Self::Float => Some(JsonKind::Float),
            Self::Boolean => Some(JsonKind::Bool),
            Self::Array | Self::Tuple => Some(JsonKind::Array),
            Self::Dict => Some(JsonKind::Object),
            Self::Unknown => None,
        }
    }
}

/// One parameter schema: the declared type plus the one-level `items.type` the
/// official checker reads for arrays and tuples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ParameterSpec {
    pub kind: SchemaType,
    pub item_kind: Option<SchemaType>,
}

impl ParameterSpec {
    fn from_schema(schema: &Value) -> Self {
        let kind = schema
            .get("type")
            .and_then(Value::as_str)
            .map(SchemaType::from_name)
            .unwrap_or(SchemaType::Unknown);
        let item_kind = schema
            .get("items")
            .and_then(|items| items.get("type"))
            .and_then(Value::as_str)
            .map(SchemaType::from_name);
        Self { kind, item_kind }
    }
}

/// One loaded BFCL case. Expected values stay in memory and are never
/// serialized into the report or written into the repository.
#[derive(Debug, Clone)]
pub struct ToolCase {
    pub id: String,
    /// Function name declared by the question schema. The official checker
    /// matches this name (after dotted-to-underscore conversion), not the
    /// possibly shortened name in `possible_answer`.
    pub function_name: String,
    /// Function name used by `possible_answer`; BFCL sometimes writes a shortened
    /// form here. It selects the expected function for `multiple` and feeds the
    /// literal round-trip oracle; it is ignored for `simple`/`live-simple`, as
    /// in the official simple checker. For `parallel` every expected call key
    /// must equal the question schema name exactly, so this equals
    /// [`Self::function_name`].
    pub answer_function_name: String,
    /// Declared schema for each parameter. Parameters missing here fall back
    /// to the derived recursive matcher.
    pub schema: BTreeMap<String, ParameterSpec>,
    pub required: Vec<String>,
    /// The single expected call's parameter alternatives. Empty for `parallel`,
    /// which carries [`Self::expected_calls`] instead.
    pub expected: BTreeMap<String, Vec<Value>>,
    /// `parallel` only: 2-8 expected calls in `possible_answer` order, each a
    /// parameter-to-alternatives map. `None` for the single-call categories.
    pub expected_calls: Option<Vec<BTreeMap<String, Vec<Value>>>>,
}

/// The loaded BFCL question/answer pair plus file integrity labels.
#[derive(Debug, Clone)]
pub struct BfclDataset {
    pub category: BfclCategory,
    pub cases: Vec<ToolCase>,
    pub revision: Option<String>,
    pub questions_sha256: String,
    pub possible_answer_sha256: String,
    /// `None` when no `SHA256SUMS` sidecar is present; `Some(true)` when the
    /// sidecar lists both required files and both hashes match.
    pub sha256sums_verified: Option<bool>,
    /// Whether both file hashes equal the documented pin for this category.
    pub pin_verified: bool,
}

/// One saved candidate call.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ToolCall {
    pub name: String,
    #[serde(default)]
    pub arguments: BTreeMap<String, Value>,
}

/// Loaded predictions plus the digest of the exact bytes that were scored.
#[derive(Debug, Clone)]
pub struct Predictions {
    pub calls: HashMap<String, Vec<ToolCall>>,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct PredictionLine {
    id: String,
    #[serde(default)]
    calls: Vec<ToolCall>,
}

/// Matcher result for one case. Failure reasons never quote expected values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchOutcome {
    pub passed: bool,
    pub reasons: Vec<String>,
    pub deviations: Vec<String>,
}

/// Sampling and report options.
#[derive(Debug, Clone)]
pub struct ToolSuiteOptions {
    pub sample: usize,
    pub seed: u64,
    pub candidate_authoring: String,
    pub candidate_id: Option<String>,
}

impl Default for ToolSuiteOptions {
    fn default() -> Self {
        Self {
            sample: 30,
            seed: 7,
            candidate_authoring: DEFAULT_CANDIDATE_AUTHORING.to_string(),
            candidate_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolScore {
    pub passed: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolDatasetReport {
    pub name: String,
    pub revision: Option<String>,
    pub questions_sha256: String,
    pub possible_answer_sha256: String,
    pub sha256sums_verified: Option<bool>,
    pub pin_verified: bool,
    pub pinned_revision: String,
    pub pinned_questions_sha256: String,
    pub pinned_possible_answer_sha256: String,
    /// Dataset cases where a schema-valid candidate call list can be
    /// constructed from the alternatives under the matcher's schema rules (for
    /// `parallel`, every expected call must be constructible). This is a
    /// derived-matcher expressibility count, not an official dataset ceiling.
    pub expressible_cases: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolSampleReport {
    pub requested: usize,
    pub selected: usize,
    pub available: usize,
    pub seed: u64,
    pub ids: Vec<String>,
    /// Selected / available. A hash-selected subset is not a stratified sample.
    pub coverage: f64,
    /// Selected cases with no constructible schema-valid candidate call list
    /// (`parallel` requires every expected call to be constructible).
    pub inexpressible: usize,
    /// Selected - inexpressible: cases reachable by some schema-valid
    /// candidate call list under the derived matcher. Not an official ceiling.
    pub reachable: usize,
}

/// Two derived oracles over the whole dataset. `round_trip` feeds the literal
/// possible-answer values and name back as a candidate; `official_valid` builds
/// the schema-valid call (schema name, scalar dict values, per-key first
/// allowed value). For `parallel` both feed one call per expected call and a
/// case contributes its call count only when the whole list matches. The
/// counts measure matcher self-consistency and shape coverage, not model
/// capability or official-checker agreement.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ToolOracleReport {
    pub round_trip_passed: usize,
    pub round_trip_total: usize,
    pub official_valid_passed: usize,
    pub official_valid_total: usize,
    /// Cases where the literal round-trip call and the schema-valid call get
    /// different pass results.
    pub semantic_mismatch_cases: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolCaseResult {
    pub id: String,
    pub function: String,
    pub calls: usize,
    pub passed: bool,
    /// False when no schema-valid candidate call list can be constructed from
    /// the alternatives (derived-matcher expressibility, not an official
    /// ceiling). `parallel` is expressible only when every expected call is
    /// constructible.
    pub expressible: bool,
    pub reasons: Vec<String>,
    pub deviations: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolCallReport {
    pub schema_version: String,
    /// Selected BFCL category: `simple`, `multiple`, `live-simple` or
    /// `parallel`.
    pub category: BfclCategory,
    /// Matcher scope for this category. `multiple` reports
    /// `expected_function_only`, the official one-expected-call selection
    /// scope: one expected function out of 2-4, distractors ignored.
    /// `parallel` reports `parallel_no_order_greedy`, the official
    /// `parallel_function_checker_no_order` greedy scope.
    pub matching_scope: String,
    pub dataset: ToolDatasetReport,
    pub sample: ToolSampleReport,
    pub oracle: ToolOracleReport,
    pub baseline: ToolScore,
    pub candidate: ToolScore,
    pub gain: i64,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub caveats: Vec<String>,
    pub gold_visibility: String,
    pub candidate_authoring: String,
    /// Optional caller-supplied label; null when not provided.
    pub candidate_id: Option<String>,
    /// SHA-256 of the exact predictions JSONL bytes that were scored.
    pub predictions_sha256: String,
    pub contamination_status: String,
    pub verifier: String,
    pub deviations: Vec<String>,
    pub results: Vec<ToolCaseResult>,
}

/// Load the default `simple` category: `BFCL_v3_simple.json` and
/// `possible_answer/BFCL_v3_simple.json` from `data_dir`. Kept as the default
/// entry point; `--run-all` continues to use it.
pub fn load_dataset(data_dir: &Path) -> Result<BfclDataset, ToolSuiteError> {
    load_dataset_for_category(data_dir, BfclCategory::Simple)
}

/// Load one BFCL category from `data_dir`, selecting that category's file
/// names, revision and SHA-256 pins. Malformed JSONL, duplicate ids,
/// mismatched answers and schema anomalies are typed errors, not panics.
///
/// `simple` and `live-simple` questions must declare exactly one function and
/// the `possible_answer` function key is ignored, as in the official simple
/// checker. `multiple` questions must declare 2-4 functions; `possible_answer`
/// still carries exactly one single-function object and exactly one call,
/// whose function name must exactly equal a question schema name and selects
/// the expected function. Distractor functions are not matched. `parallel`
/// questions must declare exactly one function; `possible_answer` carries 2-8
/// single-function call objects, each naming that function exactly and keeping
/// its own parameter alternatives.
pub fn load_dataset_for_category(
    data_dir: &Path,
    category: BfclCategory,
) -> Result<BfclDataset, ToolSuiteError> {
    let metadata = match fs::metadata(data_dir) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ToolSuiteError::DataDirMissing(data_dir.to_path_buf()));
        }
        Err(source) => {
            return Err(ToolSuiteError::Io {
                path: data_dir.to_path_buf(),
                source,
            });
        }
    };
    if !metadata.is_dir() {
        return Err(ToolSuiteError::DataDirNotDirectory(data_dir.to_path_buf()));
    }
    ensure_gold_outside_repo(data_dir)?;

    let pin = category.pin();
    let questions_path = data_dir.join(pin.questions_file);
    let answers_path = data_dir.join(pin.answers_file);
    ensure_data_children_outside_repo(data_dir, &questions_path, &answers_path)?;
    let questions_text = read_required_file(&questions_path)?;
    let answers_text = read_required_file(&answers_path)?;
    let questions_sha256 = sha256_hex(questions_text.as_bytes());
    let possible_answer_sha256 = sha256_hex(answers_text.as_bytes());
    let sha256sums_verified = verify_sha256sums(
        data_dir,
        &[
            (pin.questions_file, &questions_sha256),
            (pin.answers_file, &possible_answer_sha256),
        ],
    )?;
    let revision = read_revision(data_dir)?;
    let pin_verified = pinned_hashes(category, &questions_sha256, &possible_answer_sha256);
    if pin_verified && !pin_revision_consistent(category, revision.as_deref()) {
        return Err(ToolSuiteError::PinnedRevisionMismatch {
            path: data_dir.to_path_buf(),
            category,
            expected: pin.revision.to_string(),
            actual: revision.unwrap_or_default(),
        });
    }

    let (minimum, maximum) = category.function_count_range();
    let mut order = Vec::new();
    let mut questions: HashMap<String, LoadedQuestion> = HashMap::new();
    for (index, parsed) in parse_lines::<QuestionLine>(&questions_path, &questions_text)? {
        if parsed.function.len() < minimum || parsed.function.len() > maximum {
            return Err(ToolSuiteError::QuestionFunctionCount {
                path: questions_path.clone(),
                line: index,
                id: parsed.id,
                count: parsed.function.len(),
                minimum,
                maximum,
            });
        }
        if questions.contains_key(&parsed.id) {
            return Err(ToolSuiteError::DuplicateCaseId {
                path: questions_path.clone(),
                line: index,
                id: parsed.id,
            });
        }
        order.push(parsed.id.clone());
        questions.insert(
            parsed.id,
            LoadedQuestion {
                functions: parsed.function,
            },
        );
    }

    if questions.is_empty() {
        return Err(ToolSuiteError::NoCases(questions_path));
    }

    let mut answers: HashMap<String, ToolCase> = HashMap::new();
    for (index, parsed) in parse_lines::<AnswerLine>(&answers_path, &answers_text)? {
        if answers.contains_key(&parsed.id) {
            return Err(ToolSuiteError::DuplicateAnswerId {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
            });
        }
        // An answer without a question is dataset drift; refuse it rather than
        // silently evaluating a partial join.
        let Some(question) = questions.get(&parsed.id) else {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: "no matching question id".to_string(),
            });
        };
        let case = match category {
            BfclCategory::Parallel => load_parallel_case(
                &answers_path,
                index,
                &parsed.id,
                question,
                parsed.ground_truth,
            )?,
            BfclCategory::Simple | BfclCategory::LiveSimple | BfclCategory::Multiple => {
                load_single_call_case(
                    &answers_path,
                    index,
                    &parsed.id,
                    question,
                    category,
                    parsed.ground_truth,
                )?
            }
        };
        answers.insert(parsed.id, case);
    }

    let mut cases = Vec::with_capacity(order.len());
    for id in order {
        let Some(case) = answers.remove(&id) else {
            return Err(ToolSuiteError::AnswerMissing {
                path: answers_path.clone(),
                id,
            });
        };
        cases.push(case);
    }

    Ok(BfclDataset {
        category,
        cases,
        revision,
        questions_sha256,
        possible_answer_sha256,
        sha256sums_verified,
        pin_verified,
    })
}

/// Extract the declared schema and sorted required list from one question
/// function. Shared by the single-call and parallel loaders so schema parsing
/// exists once.
fn function_schema(
    function: &FunctionDefinition,
) -> (Vec<String>, BTreeMap<String, ParameterSpec>) {
    let (mut required, schema) = match function.parameters.as_ref() {
        Some(parameters) => (
            parameters.required.clone(),
            parameters
                .properties
                .iter()
                .map(|(name, spec)| (name.clone(), ParameterSpec::from_schema(spec)))
                .collect::<BTreeMap<_, _>>(),
        ),
        None => (Vec::new(), BTreeMap::new()),
    };
    required.sort();
    required.dedup();
    (required, schema)
}

/// Reject expected parameters that are absent from the schema and required
/// parameters with no expected alternatives. Every expected call of a
/// `parallel` case is validated independently.
fn validate_expected_parameters(
    path: &Path,
    line: usize,
    id: &str,
    schema: &BTreeMap<String, ParameterSpec>,
    required: &[String],
    expected: &BTreeMap<String, Vec<Value>>,
) -> Result<(), ToolSuiteError> {
    for parameter in expected.keys() {
        if !schema.contains_key(parameter) {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: path.to_path_buf(),
                line,
                id: id.to_string(),
                message: format!(
                    "ground_truth parameter `{parameter}` is not declared in the function schema"
                ),
            });
        }
    }
    for parameter in required {
        if !expected.contains_key(parameter) {
            return Err(ToolSuiteError::RequiredWithoutExpected {
                path: path.to_path_buf(),
                line,
                id: id.to_string(),
                parameter: parameter.clone(),
            });
        }
    }
    Ok(())
}

/// Load one `simple`/`multiple`/`live-simple` answer line: exactly one
/// single-function object and exactly one expected call.
fn load_single_call_case(
    path: &Path,
    line: usize,
    id: &str,
    question: &LoadedQuestion,
    category: BfclCategory,
    ground_truth: Vec<BTreeMap<String, BTreeMap<String, Vec<Value>>>>,
) -> Result<ToolCase, ToolSuiteError> {
    if ground_truth.len() != 1 {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: format!(
                "expected exactly one single-function object, found {}",
                ground_truth.len()
            ),
        });
    }
    let mut entry = ground_truth.into_iter().next().unwrap_or_default();
    if entry.len() != 1 {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: format!(
                "expected exactly one function object entry, found {}",
                entry.len()
            ),
        });
    }
    let Some((answer_function, expected)) = entry.pop_first() else {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: "missing function object".to_string(),
        });
    };
    // `simple`/`live-simple` have exactly one question function and the
    // official checker ignores the `possible_answer` dict key, so the loader
    // ignores it too. For `multiple`, the answer name selects the expected
    // function among the 2-4 question functions and must match a question
    // schema name exactly (`find_description` equality); distractor functions
    // stay out of matching.
    let Some(function_index) =
        select_expected_function(&question.functions, &answer_function, category)
    else {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: format!(
                "function `{answer_function}` does not exactly match a question function"
            ),
        });
    };
    let function = &question.functions[function_index];
    let (required, schema) = function_schema(function);
    validate_expected_parameters(path, line, id, &schema, &required, &expected)?;
    Ok(ToolCase {
        id: id.to_string(),
        function_name: function.name.clone(),
        answer_function_name: answer_function,
        schema,
        required,
        expected,
        expected_calls: None,
    })
}

/// Load one `parallel` answer line: 2-8 single-function call objects, each
/// naming the single question function exactly and carrying its own parameter
/// alternatives. The official `parallel_function_checker_no_order` matches each
/// possible answer against the candidate list, so per-call alternatives are
/// preserved instead of being merged.
fn load_parallel_case(
    path: &Path,
    line: usize,
    id: &str,
    question: &LoadedQuestion,
    ground_truth: Vec<BTreeMap<String, BTreeMap<String, Vec<Value>>>>,
) -> Result<ToolCase, ToolSuiteError> {
    if !(2..=8).contains(&ground_truth.len()) {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: format!(
                "expected 2..=8 parallel call objects, found {}",
                ground_truth.len()
            ),
        });
    }
    let Some(function) = question.functions.first() else {
        return Err(ToolSuiteError::InvalidGroundTruth {
            path: path.to_path_buf(),
            line,
            id: id.to_string(),
            message: "question declares no function".to_string(),
        });
    };
    let (required, schema) = function_schema(function);
    let mut expected_calls = Vec::with_capacity(ground_truth.len());
    for entry in ground_truth {
        if entry.len() != 1 {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: path.to_path_buf(),
                line,
                id: id.to_string(),
                message: format!(
                    "expected exactly one function object entry per parallel call, found {}",
                    entry.len()
                ),
            });
        }
        let Some((answer_function, expected)) = entry.into_iter().next() else {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: path.to_path_buf(),
                line,
                id: id.to_string(),
                message: "missing function object".to_string(),
            });
        };
        // Official `find_description` equality: the possible-answer key must be
        // the question function name itself, with no suffix relaxation.
        if answer_function != function.name {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: path.to_path_buf(),
                line,
                id: id.to_string(),
                message: format!(
                    "function `{answer_function}` does not exactly match the question function `{}`",
                    function.name
                ),
            });
        }
        validate_expected_parameters(path, line, id, &schema, &required, &expected)?;
        expected_calls.push(expected);
    }
    Ok(ToolCase {
        id: id.to_string(),
        function_name: function.name.clone(),
        answer_function_name: function.name.clone(),
        schema,
        required,
        expected: BTreeMap::new(),
        expected_calls: Some(expected_calls),
    })
}

/// Select the question function to score. `simple`/`live-simple` questions have
/// exactly one function and the official checker ignores the
/// `possible_answer` dict key, so its name is not consulted. `multiple` uses
/// the answer key as the expected function name and requires exact equality
/// with one question schema name (official `find_description`); zero or several
/// matches are dataset drift. `parallel` has its own loader and never selects a
/// function here.
fn select_expected_function(
    functions: &[FunctionDefinition],
    answer_function: &str,
    category: BfclCategory,
) -> Option<usize> {
    match category {
        BfclCategory::Simple | BfclCategory::LiveSimple => (functions.len() == 1).then_some(0),
        BfclCategory::Multiple => {
            let exact: Vec<usize> = functions
                .iter()
                .enumerate()
                .filter(|(_, function)| function.name == answer_function)
                .map(|(index, _)| index)
                .collect();
            (exact.len() == 1).then(|| exact[0])
        }
        BfclCategory::Parallel => None,
    }
}

/// Read a predictions JSONL file. A missing id means zero calls. An empty file
/// is valid and means every id has zero calls. The returned digest covers the
/// exact bytes that will be scored, so a report can pin its predictions.
pub fn load_predictions(path: &Path) -> Result<Predictions, ToolSuiteError> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ToolSuiteError::FileMissing(path.to_path_buf()));
        }
        Err(source) => {
            return Err(ToolSuiteError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    if !metadata.is_file() {
        return Err(ToolSuiteError::NotAFile(path.to_path_buf()));
    }
    let text = read_required_file(path)?;
    let sha256 = sha256_hex(text.as_bytes());
    let mut predictions: HashMap<String, Vec<ToolCall>> = HashMap::new();
    for (line, parsed) in parse_lines::<PredictionLine>(path, &text)? {
        if predictions.contains_key(&parsed.id) {
            return Err(ToolSuiteError::DuplicatePredictionId {
                path: path.to_path_buf(),
                line,
                id: parsed.id,
            });
        }
        predictions.insert(parsed.id, parsed.calls);
    }
    Ok(Predictions {
        calls: predictions,
        sha256,
    })
}

/// Deterministic hash sampling: rank ids by `sha256(id + 0x00 + decimal
/// seed)` and take the first `sample`. The zero byte keeps the id/seed
/// concatenation unambiguous; the seed is rendered as a decimal string. Equal
/// hashes are broken by id. No difficulty signal is used.
pub fn select_ids<'a>(
    ids: impl IntoIterator<Item = &'a str>,
    sample: usize,
    seed: u64,
) -> Result<Vec<String>, ToolSuiteError> {
    if sample == 0 {
        return Err(ToolSuiteError::SampleZero);
    }
    let seed = seed.to_string();
    let mut ranked: Vec<(String, String)> = ids
        .into_iter()
        .map(|id| {
            let mut hasher = Sha256::new();
            hasher.update(id.as_bytes());
            hasher.update([0u8]);
            hasher.update(seed.as_bytes());
            (hex_digest(&hasher.finalize()), id.to_string())
        })
        .collect();
    ranked.sort();
    Ok(ranked.into_iter().take(sample).map(|(_, id)| id).collect())
}

/// Match one case against candidate calls. Single-call categories require
/// exactly one call; `parallel` requires exactly as many calls as expected and
/// consumes them in possible-answer order with the official no-order greedy
/// rule.
pub fn match_case(case: &ToolCase, calls: &[ToolCall]) -> MatchOutcome {
    match &case.expected_calls {
        Some(expected_calls) => match_parallel_case(case, expected_calls, calls),
        None => match_single_call_case(case, calls),
    }
}

fn match_single_call_case(case: &ToolCase, calls: &[ToolCall]) -> MatchOutcome {
    let mut outcome = MatchOutcome::default();
    if calls.len() != 1 {
        outcome.reasons.push(format!(
            "expected exactly one candidate call, found {}",
            calls.len()
        ));
        return outcome;
    }
    let call = &calls[0];
    if !function_name_matches(&call.name, &case.function_name) {
        outcome.reasons.push(format!(
            "function name mismatch: expected `{}` (or `{}`), got `{}`",
            case.function_name,
            underscore_function_name(&case.function_name),
            call.name
        ));
        return outcome;
    }
    if call.name != case.function_name {
        outcome.deviations.push(
            "function name matched by dotted-to-underscore normalization (official convert_func_name form)"
                .to_string(),
        );
    }
    match_expected_arguments(case, &case.expected, call, &mut outcome);
    outcome.passed = outcome.reasons.is_empty();
    outcome
}

/// Official `parallel_function_checker_no_order` greedy semantics: the
/// candidate count must equal the possible-answer count; expected calls are
/// consumed in their own order, and each takes the first still-unmatched
/// candidate (in prediction order) whose function name matches and whose
/// arguments match. This is deliberately not a maximum bipartite matching:
/// an earlier expected call may consume the only candidate that a later
/// expected call could accept, and the official checker then fails.
fn match_parallel_case(
    case: &ToolCase,
    expected_calls: &[BTreeMap<String, Vec<Value>>],
    calls: &[ToolCall],
) -> MatchOutcome {
    let mut outcome = MatchOutcome::default();
    if calls.len() != expected_calls.len() {
        outcome.reasons.push(format!(
            "expected {} candidate calls (one per expected call), found {}",
            expected_calls.len(),
            calls.len()
        ));
        return outcome;
    }
    let mut matched = vec![false; calls.len()];
    for (expected_index, expected) in expected_calls.iter().enumerate() {
        let mut chosen: Option<(usize, MatchOutcome)> = None;
        for (candidate_index, call) in calls.iter().enumerate() {
            if matched[candidate_index] {
                continue;
            }
            if !function_name_matches(&call.name, &case.function_name) {
                continue;
            }
            let mut candidate_outcome = MatchOutcome::default();
            match_expected_arguments(case, expected, call, &mut candidate_outcome);
            candidate_outcome.passed = candidate_outcome.reasons.is_empty();
            if candidate_outcome.passed {
                chosen = Some((candidate_index, candidate_outcome));
                break;
            }
        }
        match chosen {
            Some((candidate_index, candidate_outcome)) => {
                matched[candidate_index] = true;
                if calls[candidate_index].name != case.function_name {
                    outcome.deviations.push(format!(
                        "expected call {}: function name matched by dotted-to-underscore normalization (official convert_func_name form)",
                        expected_index + 1
                    ));
                }
                outcome
                    .deviations
                    .extend(candidate_outcome.deviations.into_iter().map(|deviation| {
                        format!("expected call {}: {deviation}", expected_index + 1)
                    }));
            }
            None => outcome.reasons.push(format!(
                "expected call {} of {} for function `{}` has no unmatched candidate with matching arguments",
                expected_index + 1,
                expected_calls.len(),
                case.function_name
            )),
        }
    }
    outcome.passed = outcome.reasons.is_empty();
    outcome
}

/// Apply the per-parameter rules of one expected call to one candidate call.
/// Reasons never quote expected values; they name parameters only.
fn match_expected_arguments(
    case: &ToolCase,
    expected: &BTreeMap<String, Vec<Value>>,
    call: &ToolCall,
    outcome: &mut MatchOutcome,
) {
    for argument in call.arguments.keys() {
        if !expected.contains_key(argument) {
            outcome
                .reasons
                .push(format!("unexpected argument: `{argument}`"));
        }
    }

    for (parameter, alternatives) in expected {
        match call.arguments.get(parameter) {
            Some(value) => {
                let spec = case.schema.get(parameter).copied();
                if !parameter_matches(
                    parameter,
                    value,
                    alternatives,
                    spec,
                    &mut outcome.deviations,
                ) {
                    outcome.reasons.push(format!(
                        "argument `{parameter}` did not match an alternative"
                    ));
                }
            }
            None => {
                if case.required.contains(parameter) {
                    outcome
                        .reasons
                        .push(format!("missing required argument: `{parameter}`"));
                } else if !alternatives.iter().any(is_empty_string) {
                    outcome.reasons.push(format!(
                        "missing optional argument without an empty-string alternative: `{parameter}`"
                    ));
                }
            }
        }
    }
}

/// The official `convert_func_name` replaces dots with underscores for models
/// that cannot carry dots in a function name (OpenAI, Mistral, Google). Both
/// the schema name and that underscored form are accepted here.
fn function_name_matches(candidate: &str, expected: &str) -> bool {
    candidate == expected
        || (expected.contains('.') && candidate == underscore_function_name(expected))
}

fn underscore_function_name(expected: &str) -> String {
    expected.replace('.', "_")
}

/// Evaluate the selected cases. `baseline` is the no-call prediction, so it
/// fails every case (single-call categories require one call; `parallel`
/// requires a non-empty call list whose count equals the expected calls).
pub fn run(
    dataset: &BfclDataset,
    predictions: &Predictions,
    options: &ToolSuiteOptions,
) -> Result<ToolCallReport, ToolSuiteError> {
    if options.sample == 0 {
        return Err(ToolSuiteError::SampleZero);
    }
    let ids = select_ids(
        dataset.cases.iter().map(|case| case.id.as_str()),
        options.sample,
        options.seed,
    )?;
    let cases: HashMap<&str, &ToolCase> = dataset
        .cases
        .iter()
        .map(|case| (case.id.as_str(), case))
        .collect();

    let mut baseline = ToolScore {
        passed: 0,
        total: ids.len(),
    };
    let mut candidate = ToolScore {
        passed: 0,
        total: ids.len(),
    };
    let mut deviations = Vec::new();
    let mut results = Vec::with_capacity(ids.len());
    let mut inexpressible = 0usize;
    for id in &ids {
        let case =
            cases
                .get(id.as_str())
                .copied()
                .ok_or_else(|| ToolSuiteError::AnswerMissing {
                    path: PathBuf::from(dataset.category.pin().questions_file),
                    id: id.clone(),
                })?;
        let expressible = case_expressible(case);
        if !expressible {
            inexpressible += 1;
        }
        if match_case(case, &[]).passed {
            baseline.passed += 1;
        }
        let calls = predictions.calls.get(id).map(Vec::as_slice).unwrap_or(&[]);
        let outcome = match_case(case, calls);
        if outcome.passed {
            candidate.passed += 1;
        }
        let case_deviations: Vec<String> = outcome
            .deviations
            .iter()
            .map(|deviation| format!("{}: {deviation}", case.id))
            .collect();
        deviations.extend(case_deviations.iter().cloned());
        results.push(ToolCaseResult {
            id: case.id.clone(),
            function: case.function_name.clone(),
            calls: calls.len(),
            passed: outcome.passed,
            expressible,
            reasons: outcome.reasons,
            deviations: case_deviations,
        });
    }

    let gain = candidate.passed as i64 - baseline.passed as i64;
    let (claim_grade, decision) = if gain > 0 {
        (ClaimGrade::C1, Decision::Accept)
    } else {
        (ClaimGrade::C0, Decision::Reject)
    };
    let available = dataset.cases.len();
    let coverage = if available == 0 {
        0.0
    } else {
        ids.len() as f64 / available as f64
    };
    let expressible_cases = dataset
        .cases
        .iter()
        .filter(|case| case_expressible(case))
        .count();
    let oracle = oracle_report(dataset);
    let mut caveat_list = caveats(dataset.category);
    caveat_list.push(format!(
        "derived-matcher reachability: {expressible_cases} of {available} dataset cases and {}/{} selected cases have constructible schema-valid expected call(s) (every expected call when a case carries several); {} selected case(s) have none. This count is derived from possible_answer under this matcher's schema rules, not an official dataset ceiling, and an all-expressible dataset is not by itself evidence of matcher quality",
        results.len() - inexpressible,
        ids.len(),
        inexpressible
    ));
    caveat_list.push(format!(
        "derived oracle self-check over all {available} dataset cases ({} expected calls; single-call categories contribute one per case): literal round-trip candidates passed {}/{} expected calls and schema-valid derived candidates passed {}/{} expected calls; a case contributes its call count only when its whole candidate call list passes, so partial matches never count. {}/{} cases disagree between the two interpretations. This measures matcher self-consistency and possible-answer shape coverage, not model capability and not agreement with the official Python checker",
        oracle.round_trip_total,
        oracle.round_trip_passed,
        oracle.round_trip_total,
        oracle.official_valid_passed,
        oracle.official_valid_total,
        oracle.semantic_mismatch_cases,
        available
    ));
    let pin = dataset.category.pin();
    if dataset.pin_verified {
        caveat_list.push(format!(
            "dataset bytes match the pinned BFCL v3 {} revision {} (questions {}, possible answers {})",
            dataset.category, pin.revision, pin.questions_sha256, pin.answers_sha256
        ));
    } else {
        caveat_list.push(format!(
            "dataset bytes do not match the pinned BFCL v3 {} revision {} (pinned questions {}, possible answers {}); treat this as an unpinned copy, not the documented dataset",
            dataset.category, pin.revision, pin.questions_sha256, pin.answers_sha256
        ));
    }

    Ok(ToolCallReport {
        schema_version: SCHEMA_VERSION.to_string(),
        category: dataset.category,
        matching_scope: dataset.category.matching_scope().to_string(),
        dataset: ToolDatasetReport {
            name: dataset.category.dataset_name().to_string(),
            revision: dataset.revision.clone(),
            questions_sha256: dataset.questions_sha256.clone(),
            possible_answer_sha256: dataset.possible_answer_sha256.clone(),
            sha256sums_verified: dataset.sha256sums_verified,
            pin_verified: dataset.pin_verified,
            pinned_revision: pin.revision.to_string(),
            pinned_questions_sha256: pin.questions_sha256.to_string(),
            pinned_possible_answer_sha256: pin.answers_sha256.to_string(),
            expressible_cases,
        },
        sample: ToolSampleReport {
            requested: options.sample,
            selected: ids.len(),
            available,
            seed: options.seed,
            ids,
            coverage,
            inexpressible,
            reachable: results.len() - inexpressible,
        },
        oracle,
        baseline,
        candidate,
        gain,
        claim_grade,
        decision,
        caveats: caveat_list,
        gold_visibility: DEFAULT_GOLD_VISIBILITY.to_string(),
        candidate_authoring: options.candidate_authoring.clone(),
        candidate_id: options.candidate_id.clone(),
        predictions_sha256: predictions.sha256.clone(),
        contamination_status: CONTAMINATION_STATUS.to_string(),
        verifier: VERIFIER.to_string(),
        deviations,
        results,
    })
}

/// Derived oracles over the whole dataset. `round_trip` feeds the literal
/// possible-answer values and name back as the candidate call list;
/// `official_valid` builds the schema-valid call list (schema name and per-key
/// allowed values). A case contributes its expected-call count only when the
/// whole list matches, so `parallel` partial success never counts. Neither
/// oracle is the official checker.
fn oracle_report(dataset: &BfclDataset) -> ToolOracleReport {
    let expected_call_total: usize = dataset.cases.iter().map(expected_call_count).sum();
    let mut report = ToolOracleReport {
        round_trip_total: expected_call_total,
        official_valid_total: expected_call_total,
        ..ToolOracleReport::default()
    };
    for case in &dataset.cases {
        let call_count = expected_call_count(case);
        let round_trip_passed =
            literal_calls(case).is_some_and(|calls| match_case(case, &calls).passed);
        let official_valid_passed =
            canonical_official_calls(case).is_some_and(|calls| match_case(case, &calls).passed);
        if round_trip_passed {
            report.round_trip_passed += call_count;
        }
        if official_valid_passed {
            report.official_valid_passed += call_count;
        }
        if round_trip_passed != official_valid_passed {
            report.semantic_mismatch_cases += 1;
        }
    }
    report
}

/// Number of expected calls in a case: 1 for the single-call categories, the
/// stored length for `parallel`.
fn expected_call_count(case: &ToolCase) -> usize {
    case.expected_calls
        .as_ref()
        .map_or(1, |expected_calls| expected_calls.len())
}

/// Fixed caveats that keep the claim inside C1 and out of BFCL/Agent/RSI
/// territory. The category-specific matcher scope is stated explicitly.
/// Dynamic caveats (dataset pin, derived-matcher reachability and the derived
/// oracle self-check) are appended by [`run`].
pub fn caveats(category: BfclCategory) -> Vec<String> {
    let scope = category.matching_scope();
    let mut caveats = vec![
        "gold lives outside the repository (gold_visibility=repo_external); the repo stores no BFCL question text or possible-answer values".to_string(),
        "verifier is derived_expected_call_match in the Rust parent process, not the official BFCL AST checker; the report is not BFCL accuracy and is not leaderboard comparable".to_string(),
        format!(
            "matcher scope: parsed JSON values with matching_scope={scope}; official-semantics rules implemented include schema type checking (with int-to-float conversion for float parameters and the official variable fallback keyed on possible-answer type versus schema type), standardize_string, dict per-key allowed values, list-of-dicts per-key matching, schema-name matching with the dotted-to-underscore convert_func_name form, exact possible_answer function-name selection for multiple, ignoring the possible_answer function key for simple/live-simple as the official simple checker does, and the official parallel_function_checker_no_order greedy (candidate-count equality plus possible-answer-order consumption of the first unmatched candidate). Not implemented: Python/Java/JS call-text parsing, per-model underscore_to_dot policy, recursive per-key matching inside nested dict values, and nested type checks deeper than the official one-level items.type check. Numeric-string coercion is not applied to standard BFCL schema types; it remains only in the fallback for non-standard/unknown schema types"
        ),
        "false-accept directions: any schema name with dots also accepts the underscored form regardless of model policy; non-standard schema types (for example `object` or union type arrays) use the earlier permissive recursive matcher; missing optional parameters are excused by an empty-string alternative exactly as the official checker does, but predictions are already-parsed JSON rather than validated call text".to_string(),
        "false-reject directions: predictions that use the short possible_answer name instead of the question schema name are rejected, as the official checker rejects them; call text that the official parser would repair is not parsed; the official checker's per-model function-name policy is not modeled".to_string(),
        "single-turn tool-call smoke: anchor and transfer are NOT_RUN, so C2/C3 are unavailable by construction".to_string(),
        "baseline is the no-call prediction; gain only says the saved or hand-written caller matched more selected cases than emitting no call".to_string(),
        "candidate is saved predictions or a hand-written caller, not Agent capability, model capability, or RSI evidence; candidate_authoring is self-reported".to_string(),
        "the candidate author had same-UID read access to the external gold, and the deterministic sampling ids are computable from the dataset, so a saved or hand-written candidate could target the selected ids; the score is not contamination-resistant".to_string(),
        "the dataset is public with no sealed split (contamination_status=public_no_sealed)".to_string(),
        "BFCL's Hugging Face dataset card declares Apache-2.0, but redistribution and legal review remain an open gap; keep the data outside the repo".to_string(),
        format!(
            "sampling is deterministic by sha256(id + 0x00 + decimal seed): the id bytes, one zero byte, then the seed rendered as a decimal string; it is not stratified by difficulty, so do not extrapolate the subset match rate to the full BFCL v3 {category} set or the full BFCL leaderboard"
        ),
    ];
    match category {
        BfclCategory::Simple => caveats.push(
            "matching_scope=single_function: simple questions declare exactly one function and exactly one expected call; the possible_answer function key is ignored, as in the official simple checker".to_string(),
        ),
        BfclCategory::Multiple => caveats.push(
            "matching_scope=expected_function_only: official BFCL v3 multiple carries exactly one expected call and requires exactly one model call; the matcher selects the question function whose schema name exactly equals the possible_answer key, ignores distractor functions, and still requires exactly one candidate call. This is the official multiple selection behavior, not a full BFCL leaderboard score".to_string(),
        ),
        BfclCategory::LiveSimple => caveats.push(
            "matching_scope=single_function_live: live-simple questions use the same single-function, one-call structure as simple, ignore the possible_answer function key as the official simple checker does, and are later user-contributed public data rather than a sealed split".to_string(),
        ),
        BfclCategory::Parallel => caveats.push(
            "matching_scope=parallel_no_order_greedy: this is a derived implementation of the official BFCL parallel_function_checker_no_order semantics (candidate count equality, possible-answer-order greedy consumption of the first unmatched candidate whose function name and arguments match), not the official AST checker, not a BFCL leaderboard score, and not Agent/model capability or RSI evidence. The BFCL v3 parallel dataset itself carries 2-8 expected calls per case and the loader rejects cases outside that range; the official checker code only requires the candidate count to equal the possible-answer count and does not enforce 2-8. Every expected call key must exactly equal the single question function name; a candidate may still use the dotted-to-underscore convert_func_name form. This greedy order is intentional: a maximum bipartite matching would accept call lists the official checker rejects".to_string(),
        ),
    }
    caveats
}

/// Match one candidate argument using the official checker semantics for
/// standard BFCL schema types, or the recursive fallback when the schema does
/// not declare a known type.
fn parameter_matches(
    parameter: &str,
    candidate: &Value,
    alternatives: &[Value],
    spec: Option<ParameterSpec>,
    deviations: &mut Vec<String>,
) -> bool {
    let spec = spec.unwrap_or_default();
    if spec.kind == SchemaType::Unknown {
        return matches_alternatives(parameter, candidate, alternatives, deviations);
    }
    match official_parameter_matches(candidate, alternatives, spec) {
        Some(notes) => {
            deviations.extend(notes.deviations(parameter));
            true
        }
        None => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonKind {
    Null,
    Bool,
    Integer,
    Float,
    String,
    Array,
    Object,
}

impl JsonKind {
    fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Bool,
            Value::Number(number) => {
                if number.as_i64().is_some() || number.as_u64().is_some() {
                    Self::Integer
                } else {
                    Self::Float
                }
            }
            Value::String(_) => Self::String,
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MatchNotes {
    int_as_float: bool,
    string_standardized: bool,
    dict_per_key: bool,
    list_dict_per_key: bool,
    variable: bool,
}

impl MatchNotes {
    fn merge(&mut self, other: Self) {
        self.int_as_float |= other.int_as_float;
        self.string_standardized |= other.string_standardized;
        self.dict_per_key |= other.dict_per_key;
        self.list_dict_per_key |= other.list_dict_per_key;
        self.variable |= other.variable;
    }

    fn deviations(self, parameter: &str) -> Vec<String> {
        let mut deviations = Vec::new();
        if self.int_as_float {
            deviations.push(format!(
                "argument `{parameter}`: matched by official int-to-float conversion for a float parameter"
            ));
        }
        if self.string_standardized {
            deviations.push(format!(
                "argument `{parameter}`: matched by official standardize_string normalization"
            ));
        }
        if self.dict_per_key {
            deviations.push(format!(
                "argument `{parameter}`: matched dict per-key allowed values (official BFCL dict semantics)"
            ));
        }
        if self.list_dict_per_key {
            deviations.push(format!(
                "argument `{parameter}`: matched list-of-dicts per-key allowed values (official BFCL list_dict semantics)"
            ));
        }
        if self.variable {
            deviations.push(format!(
                "argument `{parameter}`: matched as a variable (possible-answer type differs from the schema type; special string/dict/list checkers skipped)"
            ));
        }
        deviations
    }
}

/// Official `type_checker` plus the special value checkers from
/// `simple_function_checker`. Returns the normalizations used on success.
fn official_parameter_matches(
    candidate: &Value,
    alternatives: &[Value],
    spec: ParameterSpec,
) -> Option<MatchNotes> {
    let expected_kind = spec.kind.expected_kind()?;
    let candidate_kind = JsonKind::of(candidate);
    let possible_kind = possible_answer_kind(alternatives);
    // Official `type_checker`: a parameter is a variable whenever the first
    // non-empty possible-answer type differs from the schema type, regardless
    // of the candidate type. Variable parameters skip the special
    // string/dict/list checkers and only compare against allowed values.
    let is_variable = possible_kind.is_some_and(|kind| kind != expected_kind);
    let mut notes = MatchNotes {
        variable: is_variable,
        ..MatchNotes::default()
    };
    if candidate_kind == expected_kind {
        // Exact type match; nested checks run below.
    } else if spec.kind == SchemaType::Float && candidate_kind == JsonKind::Integer {
        // The official checker converts int to float for float parameters.
        notes.int_as_float = true;
    } else if possible_kind == Some(candidate_kind) {
        // The candidate matches the possible-answer type instead of the schema.
        notes.variable = true;
    } else {
        return None;
    }

    if matches!(spec.kind, SchemaType::Array | SchemaType::Tuple)
        && candidate_kind == expected_kind
        && !nested_type_ok(candidate, alternatives, spec.item_kind)
    {
        return None;
    }

    if notes.variable {
        return value_in_alternatives(candidate, alternatives).then_some(notes);
    }

    let matched = match spec.kind {
        SchemaType::String | SchemaType::Any => string_matches(candidate, alternatives),
        SchemaType::Dict => dict_matches(candidate, alternatives),
        SchemaType::Array | SchemaType::Tuple if spec.item_kind == Some(SchemaType::Dict) => {
            list_dict_matches(candidate, alternatives)
        }
        SchemaType::Array | SchemaType::Tuple => list_matches(candidate, alternatives),
        SchemaType::Integer | SchemaType::Float | SchemaType::Boolean => {
            value_in_alternatives(candidate, alternatives).then_some(MatchNotes::default())
        }
        SchemaType::Unknown => return None,
    }?;
    notes.merge(matched);
    Some(notes)
}

/// Type of the first non-empty alternative, mirroring the official
/// `get_possible_answer_type`.
fn possible_answer_kind(alternatives: &[Value]) -> Option<JsonKind> {
    alternatives
        .iter()
        .find(|value| !is_empty_string(value))
        .map(JsonKind::of)
}

/// One-level nested type check used by the official checker for arrays and
/// tuples. Each candidate item must have the declared item type, or the type of
/// the first non-empty element in the same alternative (a variable).
fn nested_type_ok(
    candidate: &Value,
    alternatives: &[Value],
    item_kind: Option<SchemaType>,
) -> bool {
    let Some(item_kind) = item_kind else {
        return true;
    };
    let Some(expected_item_kind) = item_kind.expected_kind() else {
        return true;
    };
    let Value::Array(items) = candidate else {
        return false;
    };
    for alternative in alternatives {
        let expected_items: &[Value] = match alternative {
            Value::Array(expected_items) => expected_items,
            Value::String(text) if text.is_empty() => &[],
            _ => continue,
        };
        let possible_item_kind = possible_answer_kind(expected_items);
        if items.iter().all(|item| {
            let kind = JsonKind::of(item);
            kind == expected_item_kind || possible_item_kind == Some(kind)
        }) {
            return true;
        }
    }
    false
}

fn value_in_alternatives(candidate: &Value, alternatives: &[Value]) -> bool {
    alternatives
        .iter()
        .any(|alternative| python_equal(candidate, alternative))
}

/// Python `==` over parsed JSON values. Numbers compare numerically, including
/// bool-to-number equality (`True == 1`), as in Python.
fn python_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(left), Value::Bool(right)) => left == right,
        (Value::Number(left), Value::Number(right)) => numbers_equal(left, right),
        (Value::Bool(flag), Value::Number(number)) | (Value::Number(number), Value::Bool(flag)) => {
            bool_number_equal(*flag, number)
        }
        (Value::String(left), Value::String(right)) => left == right,
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| python_equal(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right
                        .get(key)
                        .is_some_and(|right| python_equal(value, right))
                })
        }
        _ => false,
    }
}

fn bool_number_equal(flag: bool, number: &Number) -> bool {
    let target = i128::from(flag);
    match number_value(number) {
        NumberValue::Integer(value) => value == target,
        NumberValue::Float(value) => value == target as f64,
    }
}

/// Official `string_checker`: standardize the candidate and every string
/// alternative, then compare. Non-string alternatives are ignored.
fn string_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::String(text) = candidate else {
        return None;
    };
    let standardized = standardize_string(text);
    let mut notes = MatchNotes::default();
    for alternative in alternatives {
        let Value::String(allowed) = alternative else {
            continue;
        };
        if standardize_string(allowed) != standardized {
            continue;
        }
        if allowed != text {
            notes.string_standardized = true;
        }
        return Some(notes);
    }
    None
}

/// Official `standardize_string`: remove spaces and `,./-_*^`, lowercase, and
/// convert single quotes to double quotes.
fn standardize_string(text: &str) -> String {
    let mut standardized: String = text
        .chars()
        .filter(|character| !matches!(character, ' ' | ',' | '.' | '/' | '-' | '_' | '*' | '^'))
        .flat_map(char::to_lowercase)
        .collect();
    standardized = standardized.replace('\'', "\"");
    standardized
}

/// Official `dict_checker`: each alternative is a dict of key to allowed-value
/// list. Extra keys fail; a missing key is allowed only when its list contains
/// the empty string.
fn dict_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::Object(candidate) = candidate else {
        return None;
    };
    for alternative in alternatives {
        if is_empty_string(alternative) {
            continue;
        }
        let Value::Object(expected) = alternative else {
            continue;
        };
        if let Some(mut notes) = dict_object_matches(candidate, expected) {
            notes.dict_per_key = true;
            return Some(notes);
        }
    }
    None
}

fn dict_object_matches(
    candidate: &Map<String, Value>,
    expected: &Map<String, Value>,
) -> Option<MatchNotes> {
    let mut notes = MatchNotes::default();
    for (key, value) in candidate {
        let values = expected.get(key)?;
        let Value::Array(values) = values else {
            return None;
        };
        notes.merge(dict_value_matches(value, values)?);
    }
    for (key, values) in expected {
        let Value::Array(values) = values else {
            return None;
        };
        if !candidate.contains_key(key) && !values.iter().any(is_empty_string) {
            return None;
        }
    }
    Some(notes)
}

/// Official dict value check: standardize a string candidate and string
/// allowed values; compare everything else with Python equality.
fn dict_value_matches(value: &Value, allowed: &[Value]) -> Option<MatchNotes> {
    let mut notes = MatchNotes::default();
    if let Value::String(text) = value {
        let standardized = standardize_string(text);
        for alternative in allowed {
            let Value::String(allowed) = alternative else {
                continue;
            };
            if standardize_string(allowed) != standardized {
                continue;
            }
            if allowed != text {
                notes.string_standardized = true;
            }
            return Some(notes);
        }
        return None;
    }
    allowed
        .iter()
        .any(|alternative| python_equal(value, alternative))
        .then_some(notes)
}

/// Official `list_dict_checker`: same length and per-element dict semantics.
/// An empty-string alternative is iterated as an empty list by the official
/// checker (`range(len(""))` is empty), so it matches a candidate `[]`.
fn list_dict_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::Array(items) = candidate else {
        return None;
    };
    for alternative in alternatives {
        let expected_items: &[Value] = match alternative {
            Value::Array(expected_items) => expected_items,
            Value::String(text) if text.is_empty() => &[],
            _ => continue,
        };
        if items.len() != expected_items.len() {
            continue;
        }
        let mut notes = MatchNotes::default();
        let mut ok = true;
        for (item, expected) in items.iter().zip(expected_items) {
            let (Value::Object(item), Value::Object(expected)) = (item, expected) else {
                ok = false;
                break;
            };
            match dict_object_matches(item, expected) {
                Some(item_notes) => notes.merge(item_notes),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            notes.list_dict_per_key = true;
            return Some(notes);
        }
    }
    None
}

/// Official `list_checker`: compare the whole list, standardizing string
/// elements on both sides. Nested containers compare with Python equality.
/// An empty-string alternative is iterated as an empty list by the official
/// checker (`range(len(""))` is empty), so it matches a candidate `[]`; this is
/// how the pinned parallel data encodes an optional array with no value.
fn list_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::Array(items) = candidate else {
        return None;
    };
    for alternative in alternatives {
        let expected: &[Value] = match alternative {
            Value::Array(expected) => expected,
            Value::String(text) if text.is_empty() => &[],
            _ => continue,
        };
        if items.len() != expected.len() {
            continue;
        }
        let mut notes = MatchNotes::default();
        let mut ok = true;
        for (item, expected_item) in items.iter().zip(expected) {
            if !list_element_matches(item, expected_item, &mut notes) {
                ok = false;
                break;
            }
        }
        if ok {
            return Some(notes);
        }
    }
    None
}

fn list_element_matches(candidate: &Value, expected: &Value, notes: &mut MatchNotes) -> bool {
    match (candidate, expected) {
        (Value::String(left), Value::String(right)) => {
            if left == right {
                true
            } else if standardize_string(left) == standardize_string(right) {
                notes.string_standardized = true;
                true
            } else {
                false
            }
        }
        _ => python_equal(candidate, expected),
    }
}

/// Derived fallback for non-standard or unknown schema types. Recursive deep
/// match over the JSON domain: exact string/boolean/number equality, numeric
/// strings may compare as numbers, arrays require the same length and order,
/// objects require identical key sets, null matches only null.
fn matches_alternatives(
    parameter: &str,
    value: &Value,
    alternatives: &[Value],
    deviations: &mut Vec<String>,
) -> bool {
    let mut normalized = false;
    for alternative in alternatives {
        match value_matches(value, alternative) {
            Some(Normalization::Exact) => return true,
            Some(Normalization::NumericString) => normalized = true,
            None => {}
        }
    }
    if normalized {
        deviations.push(format!(
            "argument `{parameter}`: matched by numeric string/number normalization"
        ));
        true
    } else {
        false
    }
}

/// Recursive deep match over the JSON domain. Scalars use the whitelist
/// normalization (exact string/boolean/number equality, numeric strings may
/// compare as numbers); arrays require the same length and order; objects
/// require identical key sets; null matches only null.
fn value_matches(candidate: &Value, expected: &Value) -> Option<Normalization> {
    match (candidate, expected) {
        (Value::Null, Value::Null) => Some(Normalization::Exact),
        (Value::Array(candidate), Value::Array(expected)) => {
            if candidate.len() != expected.len() {
                return None;
            }
            let mut normalization = Normalization::Exact;
            for (candidate, expected) in candidate.iter().zip(expected) {
                if value_matches(candidate, expected)? == Normalization::NumericString {
                    normalization = Normalization::NumericString;
                }
            }
            Some(normalization)
        }
        (Value::Object(candidate), Value::Object(expected)) => {
            if candidate.len() != expected.len() {
                return None;
            }
            let mut normalization = Normalization::Exact;
            for (key, expected) in expected {
                let candidate = candidate.get(key)?;
                if value_matches(candidate, expected)? == Normalization::NumericString {
                    normalization = Normalization::NumericString;
                }
            }
            Some(normalization)
        }
        (Value::Array(_), _)
        | (Value::Object(_), _)
        | (_, Value::Array(_))
        | (_, Value::Object(_)) => None,
        _ => scalar_matches(candidate, expected),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Normalization {
    Exact,
    NumericString,
}

fn scalar_matches(candidate: &Value, expected: &Value) -> Option<Normalization> {
    match (candidate, expected) {
        (Value::String(left), Value::String(right)) => {
            (*left == *right).then_some(Normalization::Exact)
        }
        (Value::Number(left), Value::Number(right)) => {
            numbers_equal(left, right).then_some(Normalization::Exact)
        }
        (Value::Bool(left), Value::Bool(right)) => (left == right).then_some(Normalization::Exact),
        (Value::String(text), Value::Number(number))
        | (Value::Number(number), Value::String(text)) => {
            let parsed = string_as_number(text)?;
            numbers_equal(&parsed, number).then_some(Normalization::NumericString)
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum NumberValue {
    Integer(i128),
    Float(f64),
}

fn number_value(number: &Number) -> NumberValue {
    if let Some(value) = number.as_i64() {
        return NumberValue::Integer(i128::from(value));
    }
    if let Some(value) = number.as_u64() {
        return NumberValue::Integer(i128::from(value));
    }
    NumberValue::Float(number.as_f64().unwrap_or(f64::NAN))
}

/// Exact numeric equality. An integer is never silently rounded to f64: it can
/// only equal a float that is finite, integral, exactly representable, and has
/// the same value. This keeps distinct integers above 2^53 distinct.
fn numbers_equal(left: &Number, right: &Number) -> bool {
    match (number_value(left), number_value(right)) {
        (NumberValue::Integer(left), NumberValue::Integer(right)) => left == right,
        (NumberValue::Float(left), NumberValue::Float(right)) => left == right,
        (NumberValue::Integer(integer), NumberValue::Float(float))
        | (NumberValue::Float(float), NumberValue::Integer(integer)) => {
            integer_equals_float(integer, float)
        }
    }
}

fn integer_equals_float(integer: i128, float: f64) -> bool {
    if !float.is_finite() || float.fract() != 0.0 {
        return false;
    }
    let as_integer = float as i128;
    // Reject saturation and any float that does not round-trip exactly.
    if as_integer as f64 != float {
        return false;
    }
    as_integer == integer
}

fn string_as_number(text: &str) -> Option<Number> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Number(number)) => Some(number),
        _ => None,
    }
}

fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(text) if text.is_empty())
}

/// Literal round-trip oracle for the whole case: one candidate call per
/// expected call, using the possible-answer function name and the first
/// non-empty alternative for every parameter. This is the shape a reader gets
/// by copying `possible_answer` verbatim; it is not necessarily schema-valid.
fn literal_calls(case: &ToolCase) -> Option<Vec<ToolCall>> {
    match &case.expected_calls {
        Some(expected_calls) => expected_calls
            .iter()
            .map(|expected| {
                literal_call(expected, &case.required, case.answer_function_name.as_str())
            })
            .collect(),
        None => Some(vec![literal_call(
            &case.expected,
            &case.required,
            case.answer_function_name.as_str(),
        )?]),
    }
}

fn literal_call(
    expected: &BTreeMap<String, Vec<Value>>,
    required: &[String],
    function_name: &str,
) -> Option<ToolCall> {
    let mut arguments = BTreeMap::new();
    for (parameter, alternatives) in expected {
        match alternatives
            .iter()
            .find(|alternative| !is_empty_string(alternative))
        {
            Some(value) => {
                arguments.insert(parameter.clone(), value.clone());
            }
            None => {
                if required.contains(parameter) {
                    // A required parameter whose only alternative is the empty
                    // string is still expressible for a string-like schema: the
                    // empty string is a value, not only an omission marker.
                    let empty = alternatives.iter().find(|value| is_empty_string(value))?;
                    arguments.insert(parameter.clone(), empty.clone());
                } else if !alternatives.iter().any(is_empty_string) {
                    return None;
                }
            }
        }
    }
    Some(ToolCall {
        name: function_name.to_string(),
        arguments,
    })
}

/// Schema-valid derived oracle for the whole case: one candidate call per
/// expected call, using the question schema name and, for dict and
/// list-of-dicts parameters, one scalar value per allowed key instead of the
/// per-key allowed-value lists themselves.
fn canonical_official_calls(case: &ToolCase) -> Option<Vec<ToolCall>> {
    match &case.expected_calls {
        Some(expected_calls) => expected_calls
            .iter()
            .map(|expected| canonical_official_call(case, expected))
            .collect(),
        None => Some(vec![canonical_official_call(case, &case.expected)?]),
    }
}

fn canonical_official_call(
    case: &ToolCase,
    expected: &BTreeMap<String, Vec<Value>>,
) -> Option<ToolCall> {
    let mut arguments = BTreeMap::new();
    for (parameter, alternatives) in expected {
        let spec = case.schema.get(parameter).copied().unwrap_or_default();
        match canonical_value(spec, alternatives) {
            Some(value) => {
                arguments.insert(parameter.clone(), value);
            }
            None => {
                if case.required.contains(parameter) {
                    return None;
                }
                if !alternatives.iter().any(is_empty_string) {
                    return None;
                }
            }
        }
    }
    Some(ToolCall {
        name: case.function_name.clone(),
        arguments,
    })
}

fn canonical_value(spec: ParameterSpec, alternatives: &[Value]) -> Option<Value> {
    let preferred = match spec.kind {
        SchemaType::Integer => alternatives
            .iter()
            .find(|value| JsonKind::of(value) == JsonKind::Integer)
            .cloned(),
        SchemaType::Float => alternatives
            .iter()
            .find(|value| matches!(JsonKind::of(value), JsonKind::Integer | JsonKind::Float))
            .cloned(),
        SchemaType::Boolean => alternatives
            .iter()
            .find(|value| JsonKind::of(value) == JsonKind::Bool)
            .cloned(),
        SchemaType::String | SchemaType::Any => alternatives
            .iter()
            .find(|value| matches!(value, Value::String(text) if !text.is_empty()))
            .cloned(),
        SchemaType::Dict => alternatives.iter().find_map(canonical_dict_value),
        SchemaType::Array | SchemaType::Tuple if spec.item_kind == Some(SchemaType::Dict) => {
            alternatives.iter().find_map(canonical_list_of_dicts)
        }
        SchemaType::Array | SchemaType::Tuple => alternatives
            .iter()
            .find(|value| matches!(value, Value::Array(_)))
            .cloned(),
        SchemaType::Unknown => alternatives
            .iter()
            .find(|value| !is_empty_string(value))
            .cloned(),
    };
    if preferred.is_some() {
        return preferred;
    }
    // Scalars and plain arrays may fall back to a variable-shaped value: when the
    // first non-empty possible-answer type differs from the schema type, the
    // official checker skips the special checkers and compares allowed values.
    if spec.kind == SchemaType::Dict
        || (matches!(spec.kind, SchemaType::Array | SchemaType::Tuple)
            && spec.item_kind == Some(SchemaType::Dict))
    {
        return None;
    }
    // For string-like and unknown schema types the empty string is a value, not
    // only an optional-omission marker. For a required parameter whose only
    // alternative is "", an empty-string candidate is still expressible.
    let empty_value = alternatives
        .iter()
        .find(|value| is_empty_string(value))
        .filter(|_| {
            matches!(
                spec.kind,
                SchemaType::String | SchemaType::Any | SchemaType::Unknown
            )
        });
    if let Some(empty) = empty_value {
        return Some(empty.clone());
    }
    alternatives
        .iter()
        .find(|value| !is_empty_string(value))
        .cloned()
}

fn canonical_dict_value(value: &Value) -> Option<Value> {
    let Value::Object(expected) = value else {
        return None;
    };
    let mut object = Map::new();
    for (key, values) in expected {
        let Value::Array(values) = values else {
            return None;
        };
        if let Some(value) = values.iter().find(|value| !is_empty_string(value)) {
            object.insert(key.clone(), value.clone());
        } else if !values.iter().any(is_empty_string) {
            return None;
        }
    }
    Some(Value::Object(object))
}

fn canonical_list_of_dicts(value: &Value) -> Option<Value> {
    let Value::Array(expected_items) = value else {
        return None;
    };
    let mut items = Vec::with_capacity(expected_items.len());
    for expected in expected_items {
        items.push(canonical_dict_value(expected)?);
    }
    Some(Value::Array(items))
}

/// Whether a schema-valid candidate call list can be constructed from the
/// alternatives: for `parallel`, every expected call must be constructible.
/// This is derived-matcher reachability, not an official dataset ceiling.
fn case_expressible(case: &ToolCase) -> bool {
    canonical_official_calls(case).is_some()
}

fn ensure_gold_outside_repo(data_dir: &Path) -> Result<(), ToolSuiteError> {
    let resolved = fs::canonicalize(data_dir).map_err(|source| ToolSuiteError::Io {
        path: data_dir.to_path_buf(),
        source,
    })?;
    if let Some(repo_root) = crate::repo_guard::containing_repository(&resolved) {
        return Err(ToolSuiteError::GoldInsideRepository {
            path: resolved,
            repo_root,
        });
    }
    Ok(())
}

/// A data directory outside the repository can still reach gold through a
/// child symlink. Resolve every file the loader will read, reject paths that
/// land in a repository, and reject a symlinked `possible_answer` directory
/// (the fetch path already forbids one).
fn ensure_data_children_outside_repo(
    data_dir: &Path,
    questions_path: &Path,
    answers_path: &Path,
) -> Result<(), ToolSuiteError> {
    if let Some(parent) = answers_path.parent()
        && parent != data_dir
    {
        match fs::symlink_metadata(parent) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(ToolSuiteError::GoldPathSymlink {
                    path: parent.to_path_buf(),
                });
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(ToolSuiteError::Io {
                    path: parent.to_path_buf(),
                    source,
                });
            }
        }
    }
    ensure_path_outside_repo(questions_path)?;
    ensure_path_outside_repo(answers_path)?;
    for name in [SHA256SUMS_FILE, REVISION_SIDECARS[0], REVISION_SIDECARS[1]] {
        ensure_path_outside_repo(&data_dir.join(name))?;
    }
    Ok(())
}

fn ensure_path_outside_repo(path: &Path) -> Result<(), ToolSuiteError> {
    match fs::canonicalize(path) {
        Ok(resolved) => {
            if let Some(repo_root) = crate::repo_guard::containing_repository(&resolved) {
                return Err(ToolSuiteError::GoldInsideRepository {
                    path: resolved,
                    repo_root,
                });
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(ToolSuiteError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Verify an optional `SHA256SUMS` sidecar against the bytes just read. A
/// present sidecar must list both required files; a missing one is `None`
/// rather than a failure so synthetic regression fixtures remain usable.
fn verify_sha256sums(
    data_dir: &Path,
    files: &[(&str, &str)],
) -> Result<Option<bool>, ToolSuiteError> {
    let path = data_dir.join(SHA256SUMS_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ToolSuiteError::Io { path, source });
        }
    };
    let entries = parse_sha256sums(&path, &text)?;
    for (file, actual) in files {
        match entries.get(*file) {
            Some(expected) if expected != actual => {
                return Err(ToolSuiteError::ChecksumMismatch {
                    path: path.clone(),
                    file: (*file).to_string(),
                    expected: expected.clone(),
                    actual: (*actual).to_string(),
                });
            }
            Some(_) => {}
            None => {
                return Err(ToolSuiteError::ChecksumMissing {
                    path: path.clone(),
                    file: (*file).to_string(),
                });
            }
        }
    }
    Ok(Some(true))
}

fn parse_sha256sums(path: &Path, text: &str) -> Result<BTreeMap<String, String>, ToolSuiteError> {
    let mut entries = BTreeMap::new();
    for (index, raw) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let hash = parts.next().unwrap_or_default();
        let file = parts.next().map(str::trim).unwrap_or_default();
        if hash.len() != 64 || !hash.chars().all(|character| character.is_ascii_hexdigit()) {
            return Err(ToolSuiteError::InvalidChecksums {
                path: path.to_path_buf(),
                line: line_number,
                message: format!("expected a 64-digit hexadecimal SHA-256, found `{hash}`"),
            });
        }
        if file.is_empty() {
            return Err(ToolSuiteError::InvalidChecksums {
                path: path.to_path_buf(),
                line: line_number,
                message: "missing file name".to_string(),
            });
        }
        // `sha256sum` writes `<hash>  <file>`, `shasum` may write `*file` for
        // binary mode, and hand-written entries may prefix `./`.
        let file = file.strip_prefix('*').unwrap_or(file);
        let file = file.strip_prefix("./").unwrap_or(file);
        if entries
            .insert(file.to_string(), hash.to_ascii_lowercase())
            .is_some()
        {
            return Err(ToolSuiteError::InvalidChecksums {
                path: path.to_path_buf(),
                line: line_number,
                message: format!("duplicate entry for `{file}`"),
            });
        }
    }
    Ok(entries)
}

fn read_required_file(path: &Path) -> Result<String, ToolSuiteError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(ToolSuiteError::FileMissing(path.to_path_buf()))
        }
        Err(source) => Err(ToolSuiteError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn read_revision(data_dir: &Path) -> Result<Option<String>, ToolSuiteError> {
    for name in REVISION_SIDECARS {
        let path = data_dir.join(name);
        match fs::read_to_string(&path) {
            Ok(text) => {
                let text = text.trim();
                return Ok((!text.is_empty()).then(|| text.to_string()));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => {
                return Err(ToolSuiteError::Io {
                    path: path.to_path_buf(),
                    source,
                });
            }
        }
    }
    Ok(None)
}

fn parse_lines<T: DeserializeOwned>(
    path: &Path,
    text: &str,
) -> Result<Vec<(usize, T)>, ToolSuiteError> {
    let mut parsed = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        if line.trim().is_empty() {
            return Err(ToolSuiteError::BadJsonLine {
                path: path.to_path_buf(),
                line: line_number,
                message: "empty line".to_string(),
            });
        }
        // Cached until the line parses; serde still owns syntax errors and
        // duplicate known fields (its "duplicate field" message is unchanged).
        // The scan adds rejection of duplicate unknown keys at the root and
        // nested inside Value maps (arguments/properties/ground_truth) that
        // serde would silently collapse last-wins.
        let duplicate_keys = scan_duplicate_object_keys(line.as_bytes());
        let value =
            serde_json::from_str::<T>(line).map_err(|error| ToolSuiteError::BadJsonLine {
                path: path.to_path_buf(),
                line: line_number,
                message: error.to_string(),
            })?;
        if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
            return Err(ToolSuiteError::BadJsonLine {
                path: path.to_path_buf(),
                line: line_number,
                message: format!(
                    "{}: {}",
                    duplicate.pointer,
                    duplicate_key_message(&duplicate.key)
                ),
            });
        }
        parsed.push((line_number, value));
    }
    Ok(parsed)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_digest(&digest)
}

fn pinned_hashes(
    category: BfclCategory,
    questions_sha256: &str,
    possible_answer_sha256: &str,
) -> bool {
    let pin = category.pin();
    questions_sha256 == pin.questions_sha256 && possible_answer_sha256 == pin.answers_sha256
}

/// A missing revision sidecar is allowed even when the bytes match the pin;
/// any supplied revision must equal that category's documented revision.
fn pin_revision_consistent(category: BfclCategory, revision: Option<&str>) -> bool {
    revision.is_none_or(|revision| revision == category.pin().revision)
}

fn hex_digest(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_hashes_and_revision_are_enforced_per_category() {
        for category in [
            BfclCategory::Simple,
            BfclCategory::Multiple,
            BfclCategory::LiveSimple,
            BfclCategory::Parallel,
        ] {
            let pin = category.pin();
            assert!(pinned_hashes(
                category,
                pin.questions_sha256,
                pin.answers_sha256
            ));
            let zeros = "0".repeat(64);
            assert!(!pinned_hashes(category, &zeros, pin.answers_sha256));
            assert!(!pinned_hashes(category, pin.questions_sha256, &zeros));
            assert!(pin_revision_consistent(category, None));
            assert!(pin_revision_consistent(category, Some(pin.revision)));
            assert!(!pin_revision_consistent(category, Some("another-revision")));
        }
        // The simple hash never verifies another category's pin.
        assert!(!pinned_hashes(
            BfclCategory::Multiple,
            PINNED_QUESTIONS_SHA256,
            PINNED_POSSIBLE_ANSWER_SHA256
        ));
        assert!(!pinned_hashes(
            BfclCategory::Parallel,
            PINNED_QUESTIONS_SHA256,
            PINNED_POSSIBLE_ANSWER_SHA256
        ));
    }
}
