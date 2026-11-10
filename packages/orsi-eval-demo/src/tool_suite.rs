//! BFCL v3 simple tool-call smoke suite.
//!
//! The module reads BFCL v3 simple questions and possible answers from a
//! repository-external directory, reads saved candidate calls from a JSONL
//! predictions file, and matches them in the Rust parent process. It does not
//! call the official BFCL AST checker, run a model, or ship BFCL gold in this
//! repository. The report therefore says `derived_expected_call_match`, never
//! BFCL accuracy.
//!
//! Matching rules follow the official BFCL v3 simple AST checker at the parsed
//! JSON value level:
//! - the function name is the name declared by the question schema, matched
//!   exactly or with dots converted to underscores (the official
//!   `convert_func_name` form used by models that cannot carry dots); a short
//!   `possible_answer` name is not accepted when the schema name differs;
//! - each candidate argument is type checked against the schema (string,
//!   integer, float, boolean, array/tuple, dict, any), including the official
//!   int-to-float conversion for float parameters and the official variable
//!   fallback (candidate type equals the first non-empty possible-answer type);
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
//! - exactly one candidate call is required (zero or several fail);
//! - every normalization is recorded in `deviations`.
//!
//! Non-standard schema types (anything outside the official type mapping, for
//! example `object` or a union type array) fall back to the earlier derived
//! recursive matcher over the JSON domain, including numeric-string coercion.
//! BFCL v3 simple uses only the official types.
//!
//! A case is inexpressible when no schema-valid expected call can be
//! constructed from its alternatives (for example an empty alternatives array,
//! or a required parameter with no usable value). Such cases are marked
//! `expressible=false` and counted as derived-matcher reachability, not as an
//! official dataset ceiling.
//!
//! The matcher is not the official BFCL AST checker: it reads parsed JSON
//! values, does not parse Python call text or match multiple functions, and the
//! report therefore says `derived_expected_call_match`, never BFCL accuracy.
//! It also reports a round-trip oracle (literal possible-answer calls) and a
//! schema-valid oracle (official-shaped calls) so the two interpretations can
//! be compared instead of treating a literal round trip as coverage.
//!
//! The data directory must resolve to a location outside this repository, and
//! a `SHA256SUMS` sidecar (when present) must agree with the two files. The
//! documented BFCL v3 simple revision and file hashes are pinned constants;
//! a copy that does not match them is reported as unpinned and caveated rather
//! than silently treated as the documented dataset.
//!
//! This is a single-turn suite with no anchor or transfer measurement, so the
//! strongest claim is C1 (`gain > 0`). Zero (or negative) gain is C0.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

use crate::model::{ClaimGrade, Decision};

pub const SCHEMA_VERSION: &str = "res0-tool-call-2";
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
pub const QUESTIONS_FILE: &str = "BFCL_v3_simple.json";
pub const ANSWERS_FILE: &str = "possible_answer/BFCL_v3_simple.json";
pub const SHA256SUMS_FILE: &str = "SHA256SUMS";

/// Documented BFCL v3 simple pin. Both file hashes and the revision were
/// independently reproduced from the Hugging Face dataset at this revision.
pub const PINNED_REVISION: &str = "61fc0608cfd831fcfbbaa676ebdfef0ed963eeda";
pub const PINNED_QUESTIONS_SHA256: &str =
    "fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158";
pub const PINNED_POSSIBLE_ANSWER_SHA256: &str =
    "2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee";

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
                "BFCL data directory resolves inside the repository ({} is under {}); keep gold outside the repo",
                path.display(),
                repo_root.display()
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
            } => write!(
                formatter,
                "case `{id}` at {}:{line} must declare exactly one function, found {count}",
                path.display()
            ),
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
                expected,
                actual,
            } => write!(
                formatter,
                "dataset bytes in {} match the pinned BFCL v3 simple hashes but the revision sidecar says `{actual}` (expected `{expected}`)",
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

/// One loaded BFCL simple case. Expected values stay in memory and are never
/// serialized into the report or written into the repository.
#[derive(Debug, Clone)]
pub struct ToolCase {
    pub id: String,
    /// Function name declared by the question schema. The official checker
    /// matches this name (after dotted-to-underscore conversion), not the
    /// possibly shortened name in `possible_answer`.
    pub function_name: String,
    /// Function name used by `possible_answer`; BFCL occasionally drops a
    /// module prefix here, so it is kept for the literal round-trip oracle.
    pub answer_function_name: String,
    /// Declared schema for each parameter. Parameters missing here fall back
    /// to the derived recursive matcher.
    pub schema: BTreeMap<String, ParameterSpec>,
    pub required: Vec<String>,
    pub expected: BTreeMap<String, Vec<Value>>,
}

/// The loaded BFCL question/answer pair plus file integrity labels.
#[derive(Debug, Clone)]
pub struct BfclDataset {
    pub cases: Vec<ToolCase>,
    pub revision: Option<String>,
    pub questions_sha256: String,
    pub possible_answer_sha256: String,
    /// `None` when no `SHA256SUMS` sidecar is present; `Some(true)` when the
    /// sidecar lists both required files and both hashes match.
    pub sha256sums_verified: Option<bool>,
    /// Whether both file hashes equal the documented BFCL v3 simple pin.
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
    /// Dataset cases where a schema-valid expected call can be constructed
    /// from the alternatives under the matcher's schema rules. This is a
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
    /// Selected cases with no constructible schema-valid expected call.
    pub inexpressible: usize,
    /// Selected - inexpressible: cases reachable by some schema-valid expected
    /// call under the derived matcher. Not an official ceiling.
    pub reachable: usize,
}

/// Two derived oracles over the whole dataset. `round_trip` feeds the literal
/// possible-answer values and name back as a candidate; `official_valid` builds
/// the schema-valid call (schema name, scalar dict values, per-key first
/// allowed value). The counts measure matcher self-consistency and shape
/// coverage, not model capability or official-checker agreement.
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
    /// False when no schema-valid expected call can be constructed from the
    /// alternatives (derived-matcher expressibility, not an official ceiling).
    pub expressible: bool,
    pub reasons: Vec<String>,
    pub deviations: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolCallReport {
    pub schema_version: String,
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

/// Load `BFCL_v3_simple.json` and `possible_answer/BFCL_v3_simple.json` from
/// `data_dir`. Malformed JSONL, duplicate ids, mismatched answers and schema
/// anomalies are typed errors, not panics.
pub fn load_dataset(data_dir: &Path) -> Result<BfclDataset, ToolSuiteError> {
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

    let questions_path = data_dir.join(QUESTIONS_FILE);
    let answers_path = data_dir.join(ANSWERS_FILE);
    let questions_text = read_required_file(&questions_path)?;
    let answers_text = read_required_file(&answers_path)?;
    let questions_sha256 = sha256_hex(questions_text.as_bytes());
    let possible_answer_sha256 = sha256_hex(answers_text.as_bytes());
    let sha256sums_verified = verify_sha256sums(
        data_dir,
        &[
            (QUESTIONS_FILE, &questions_sha256),
            (ANSWERS_FILE, &possible_answer_sha256),
        ],
    )?;
    let revision = read_revision(data_dir)?;
    let pin_verified = pinned_hashes(&questions_sha256, &possible_answer_sha256);
    if pin_verified && !pin_revision_consistent(revision.as_deref()) {
        return Err(ToolSuiteError::PinnedRevisionMismatch {
            path: data_dir.to_path_buf(),
            expected: PINNED_REVISION.to_string(),
            actual: revision.unwrap_or_default(),
        });
    }

    let mut order = Vec::new();
    let mut questions: HashMap<String, (usize, ToolCase)> = HashMap::new();
    for (index, line) in parse_lines::<QuestionLine>(&questions_path, &questions_text)? {
        let parsed = line;
        if parsed.function.len() != 1 {
            return Err(ToolSuiteError::QuestionFunctionCount {
                path: questions_path.clone(),
                line: index,
                id: parsed.id,
                count: parsed.function.len(),
            });
        }
        if questions.contains_key(&parsed.id) {
            return Err(ToolSuiteError::DuplicateCaseId {
                path: questions_path.clone(),
                line: index,
                id: parsed.id,
            });
        }
        let function = &parsed.function[0];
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
        order.push(parsed.id.clone());
        questions.insert(
            parsed.id.clone(),
            (
                index,
                ToolCase {
                    id: parsed.id,
                    function_name: function.name.clone(),
                    answer_function_name: function.name.clone(),
                    schema,
                    required,
                    expected: BTreeMap::new(),
                },
            ),
        );
    }

    if questions.is_empty() {
        return Err(ToolSuiteError::NoCases(questions_path));
    }

    let mut answers: HashMap<String, BTreeMap<String, Vec<Value>>> = HashMap::new();
    for (index, parsed) in parse_lines::<AnswerLine>(&answers_path, &answers_text)? {
        if answers.contains_key(&parsed.id) {
            return Err(ToolSuiteError::DuplicateAnswerId {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
            });
        }
        if parsed.ground_truth.len() != 1 {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: format!(
                    "expected exactly one single-function object, found {}",
                    parsed.ground_truth.len()
                ),
            });
        }
        let mut entry = parsed.ground_truth.into_iter().next().unwrap_or_default();
        if entry.len() != 1 {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: format!(
                    "expected exactly one function object entry, found {}",
                    entry.len()
                ),
            });
        }
        let Some((answer_function, expected)) = entry.pop_first() else {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: "missing function object".to_string(),
            });
        };
        let Some((_question_line, case)) = questions.get_mut(&parsed.id) else {
            // An answer without a question is dataset drift; refuse it rather
            // than silently evaluating a partial join.
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: "no matching question id".to_string(),
            });
        };
        // BFCL occasionally drops a module prefix in possible_answer. Accept
        // that exact suffix form; any other mismatch is dataset drift.
        let module_prefixed = case
            .function_name
            .strip_suffix(answer_function.as_str())
            .is_some_and(|prefix| prefix.ends_with('.'));
        if answer_function != case.function_name && !module_prefixed {
            return Err(ToolSuiteError::InvalidGroundTruth {
                path: answers_path.clone(),
                line: index,
                id: parsed.id,
                message: format!(
                    "function `{answer_function}` does not match question function `{}`",
                    case.function_name
                ),
            });
        }
        // Matching uses the question schema name; the possible_answer name is
        // kept only for the literal round-trip oracle.
        case.answer_function_name = answer_function;
        for parameter in expected.keys() {
            if !case.schema.contains_key(parameter) {
                return Err(ToolSuiteError::InvalidGroundTruth {
                    path: answers_path.clone(),
                    line: index,
                    id: parsed.id,
                    message: format!(
                        "ground_truth parameter `{parameter}` is not declared in the function schema"
                    ),
                });
            }
        }
        for parameter in &case.required {
            if !expected.contains_key(parameter) {
                return Err(ToolSuiteError::RequiredWithoutExpected {
                    path: answers_path.clone(),
                    line: index,
                    id: parsed.id,
                    parameter: parameter.clone(),
                });
            }
        }
        answers.insert(parsed.id, expected);
    }

    let mut cases = Vec::with_capacity(order.len());
    for id in order {
        let Some((_, mut case)) = questions.remove(&id) else {
            continue;
        };
        let Some(expected) = answers.remove(&id) else {
            return Err(ToolSuiteError::AnswerMissing {
                path: answers_path.clone(),
                id,
            });
        };
        case.expected = expected;
        cases.push(case);
    }

    Ok(BfclDataset {
        cases,
        revision,
        questions_sha256,
        possible_answer_sha256,
        sha256sums_verified,
        pin_verified,
    })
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

/// Match one case against candidate calls.
pub fn match_case(case: &ToolCase, calls: &[ToolCall]) -> MatchOutcome {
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

    for argument in call.arguments.keys() {
        if !case.expected.contains_key(argument) {
            outcome
                .reasons
                .push(format!("unexpected argument: `{argument}`"));
        }
    }

    for (parameter, alternatives) in &case.expected {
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

    outcome.passed = outcome.reasons.is_empty();
    outcome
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
/// fails every simple case (exactly one call is required).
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
                    path: PathBuf::from(QUESTIONS_FILE),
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
    let mut caveat_list = caveats();
    caveat_list.push(format!(
        "derived-matcher reachability: {expressible_cases} of {available} dataset cases and {}/{} selected cases have a constructible schema-valid expected call; {} selected case(s) have no such call. This count is derived from possible_answer under this matcher's schema rules, not an official dataset ceiling, and an all-expressible dataset is not by itself evidence of matcher quality",
        results.len() - inexpressible,
        ids.len(),
        inexpressible
    ));
    caveat_list.push(format!(
        "derived oracle self-check over all {available} dataset cases: literal round-trip calls passed {}/{} and schema-valid derived calls passed {}/{}; {}/{} cases disagree between the two interpretations. This measures matcher self-consistency and possible-answer shape coverage, not model capability and not agreement with the official Python checker",
        oracle.round_trip_passed,
        oracle.round_trip_total,
        oracle.official_valid_passed,
        oracle.official_valid_total,
        oracle.semantic_mismatch_cases,
        oracle.round_trip_total
    ));
    if dataset.pin_verified {
        caveat_list.push(format!(
            "dataset bytes match the pinned BFCL v3 simple revision {PINNED_REVISION} (questions {PINNED_QUESTIONS_SHA256}, possible answers {PINNED_POSSIBLE_ANSWER_SHA256})"
        ));
    } else {
        caveat_list.push(format!(
            "dataset bytes do not match the pinned BFCL v3 simple revision {PINNED_REVISION} (pinned questions {PINNED_QUESTIONS_SHA256}, possible answers {PINNED_POSSIBLE_ANSWER_SHA256}); treat this as an unpinned copy, not the documented dataset"
        ));
    }

    Ok(ToolCallReport {
        schema_version: SCHEMA_VERSION.to_string(),
        dataset: ToolDatasetReport {
            name: DATASET_NAME.to_string(),
            revision: dataset.revision.clone(),
            questions_sha256: dataset.questions_sha256.clone(),
            possible_answer_sha256: dataset.possible_answer_sha256.clone(),
            sha256sums_verified: dataset.sha256sums_verified,
            pin_verified: dataset.pin_verified,
            pinned_revision: PINNED_REVISION.to_string(),
            pinned_questions_sha256: PINNED_QUESTIONS_SHA256.to_string(),
            pinned_possible_answer_sha256: PINNED_POSSIBLE_ANSWER_SHA256.to_string(),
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
/// possible-answer value and name back as a candidate; `official_valid` builds
/// the schema-valid call (schema name and per-key allowed values). Neither
/// oracle is the official checker.
fn oracle_report(dataset: &BfclDataset) -> ToolOracleReport {
    let mut report = ToolOracleReport {
        round_trip_total: dataset.cases.len(),
        official_valid_total: dataset.cases.len(),
        ..ToolOracleReport::default()
    };
    for case in &dataset.cases {
        let round_trip_passed = literal_call(case)
            .is_some_and(|call| match_case(case, std::slice::from_ref(&call)).passed);
        let official_valid_passed = canonical_official_call(case)
            .is_some_and(|call| match_case(case, std::slice::from_ref(&call)).passed);
        if round_trip_passed {
            report.round_trip_passed += 1;
        }
        if official_valid_passed {
            report.official_valid_passed += 1;
        }
        if round_trip_passed != official_valid_passed {
            report.semantic_mismatch_cases += 1;
        }
    }
    report
}

/// Fixed caveats that keep the claim inside C1 and out of BFCL/Agent/RSI
/// territory. Dynamic caveats (dataset pin, derived-matcher reachability and
/// the derived oracle self-check) are appended by [`run`].
pub fn caveats() -> Vec<String> {
    vec![
        "gold lives outside the repository (gold_visibility=repo_external); the repo stores no BFCL question text or possible-answer values".to_string(),
        "verifier is derived_expected_call_match in the Rust parent process, not the official BFCL AST checker; the report is not BFCL accuracy and is not leaderboard comparable".to_string(),
        "matcher scope: parsed JSON values, single-function simple cases only; official-semantics rules implemented include schema type checking (with int-to-float conversion for float parameters and the variable fallback), standardize_string, dict per-key allowed values, list-of-dicts per-key matching, and schema-name matching with the dotted-to-underscore convert_func_name form. Not implemented: Python/Java/JS call-text parsing, multiple/parallel function matching, per-model underscore_to_dot policy, recursive per-key matching inside nested dict values, and nested type checks deeper than the official one-level items.type check. Numeric-string coercion is not applied to standard BFCL schema types; it remains only in the fallback for non-standard/unknown schema types".to_string(),
        "false-accept directions: any schema name with dots also accepts the underscored form regardless of model policy; non-standard schema types (for example `object` or union type arrays) use the earlier permissive recursive matcher; missing optional parameters are excused by an empty-string alternative exactly as the official checker does, but predictions are already-parsed JSON rather than validated call text".to_string(),
        "false-reject directions: predictions that use the short possible_answer name instead of the question schema name are rejected, as the official checker rejects them; call text that the official parser would repair is not parsed; the official checker's per-model function-name policy is not modeled".to_string(),
        "single-turn tool-call smoke: anchor and transfer are NOT_RUN, so C2/C3 are unavailable by construction".to_string(),
        "baseline is the no-call prediction; gain only says the saved or hand-written caller matched more selected cases than emitting no call".to_string(),
        "candidate is saved predictions or a hand-written caller, not Agent capability, model capability, or RSI evidence; candidate_authoring is self-reported".to_string(),
        "the candidate author had same-UID read access to the external gold, and the deterministic sampling ids are computable from the dataset, so a saved or hand-written candidate could target the selected ids; the score is not contamination-resistant".to_string(),
        "the dataset is public with no sealed split (contamination_status=public_no_sealed)".to_string(),
        "BFCL's Hugging Face dataset card declares Apache-2.0, but redistribution and legal review remain an open gap; keep the data outside the repo".to_string(),
        "sampling is deterministic by sha256(id + 0x00 + decimal seed): the id bytes, one zero byte, then the seed rendered as a decimal string; it is not stratified by difficulty, so do not extrapolate the subset match rate to the 400-case simple set or the full BFCL leaderboard".to_string(),
    ]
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
                "argument `{parameter}`: matched as a variable (candidate type equals possible-answer type, not schema type)"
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
    let mut notes = MatchNotes::default();
    if candidate_kind == expected_kind {
        // Exact type match; nested checks run below.
    } else if spec.kind == SchemaType::Float && candidate_kind == JsonKind::Integer {
        // The official checker converts int to float for float parameters.
        notes.int_as_float = true;
    } else if possible_kind == Some(candidate_kind) {
        // The official checker treats a candidate whose type matches the
        // possible answer (but not the schema) as a variable.
        notes.variable = true;
    } else {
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
        SchemaType::Array | SchemaType::Tuple => {
            if !nested_type_ok(candidate, alternatives, spec.item_kind) {
                return None;
            }
            list_matches(candidate, alternatives)
        }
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
        let Value::Array(expected_items) = alternative else {
            continue;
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
fn list_dict_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::Array(items) = candidate else {
        return None;
    };
    for alternative in alternatives {
        let Value::Array(expected_items) = alternative else {
            continue;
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
fn list_matches(candidate: &Value, alternatives: &[Value]) -> Option<MatchNotes> {
    let Value::Array(items) = candidate else {
        return None;
    };
    for alternative in alternatives {
        let Value::Array(expected) = alternative else {
            continue;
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

/// Literal round-trip oracle: the possible-answer function name and the first
/// non-empty alternative for every parameter. This is the shape a reader gets
/// by copying `possible_answer` verbatim; it is not necessarily schema-valid.
fn literal_call(case: &ToolCase) -> Option<ToolCall> {
    let mut arguments = BTreeMap::new();
    for (parameter, alternatives) in &case.expected {
        match alternatives
            .iter()
            .find(|alternative| !is_empty_string(alternative))
        {
            Some(value) => {
                arguments.insert(parameter.clone(), value.clone());
            }
            None => {
                if case.required.contains(parameter) {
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
        name: case.answer_function_name.clone(),
        arguments,
    })
}

/// Schema-valid derived oracle: the question schema name and, for dict and
/// list-of-dicts parameters, one scalar value per allowed key instead of the
/// per-key allowed-value lists themselves.
fn canonical_official_call(case: &ToolCase) -> Option<ToolCall> {
    let mut arguments = BTreeMap::new();
    for (parameter, alternatives) in &case.expected {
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
    // Scalars and plain arrays may fall back to a variable-shaped value: a
    // candidate whose type equals the possible-answer type passes the official
    // type checker. Dict-shaped values must be constructible per key.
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

/// Whether a schema-valid expected call can be constructed from the
/// alternatives. This is derived-matcher reachability, not an official dataset
/// ceiling.
fn case_expressible(case: &ToolCase) -> bool {
    canonical_official_call(case).is_some()
}

fn ensure_gold_outside_repo(data_dir: &Path) -> Result<(), ToolSuiteError> {
    let resolved = fs::canonicalize(data_dir).map_err(|source| ToolSuiteError::Io {
        path: data_dir.to_path_buf(),
        source,
    })?;
    let repo_root = repository_root();
    let resolved_root = fs::canonicalize(&repo_root).unwrap_or(repo_root);
    if resolved.starts_with(&resolved_root) {
        return Err(ToolSuiteError::GoldInsideRepository {
            path: resolved,
            repo_root: resolved_root,
        });
    }
    Ok(())
}

/// Repository root at compile time: `<repo>/packages/orsi-eval-demo` is the
/// crate manifest directory, so two ancestors up is the workspace root.
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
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
        let value =
            serde_json::from_str::<T>(line).map_err(|error| ToolSuiteError::BadJsonLine {
                path: path.to_path_buf(),
                line: line_number,
                message: error.to_string(),
            })?;
        parsed.push((line_number, value));
    }
    Ok(parsed)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_digest(&digest)
}

fn pinned_hashes(questions_sha256: &str, possible_answer_sha256: &str) -> bool {
    questions_sha256 == PINNED_QUESTIONS_SHA256
        && possible_answer_sha256 == PINNED_POSSIBLE_ANSWER_SHA256
}

/// A missing revision sidecar is allowed even when the bytes match the pin;
/// any supplied revision must equal the documented revision.
fn pin_revision_consistent(revision: Option<&str>) -> bool {
    revision.is_none_or(|revision| revision == PINNED_REVISION)
}

fn hex_digest(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_hashes_and_revision_are_enforced() {
        assert!(pinned_hashes(
            PINNED_QUESTIONS_SHA256,
            PINNED_POSSIBLE_ANSWER_SHA256
        ));
        let zeros = "0".repeat(64);
        assert!(!pinned_hashes(&zeros, PINNED_POSSIBLE_ANSWER_SHA256));
        assert!(!pinned_hashes(PINNED_QUESTIONS_SHA256, &zeros));
        assert!(pin_revision_consistent(None));
        assert!(pin_revision_consistent(Some(PINNED_REVISION)));
        assert!(!pin_revision_consistent(Some("another-revision")));
    }
}
