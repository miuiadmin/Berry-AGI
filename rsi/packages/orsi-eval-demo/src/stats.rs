//! `--stats`: a read-only statistical companion for existing RES-0 reports.
//!
//! It reads one local JSON report, computes per-suite/per-candidate/per-split
//! in-sample statistics, and prints `res0-stats-1`. It does not run a suite,
//! call a model, write a file, or change any suite's claim grade or decision.
//!
//! Supported inputs are `res0-demo-1` (a top-level array with one element per
//! candidate), `res0-real-suite-2`, `res0-shared-4`, `res0-isolated-3` and,
//! optionally, `res0-tool-call-3`. The tool schema has no split and no
//! baseline calls: its results are grouped under `split=all` and
//! `baseline_passed` is always 0.
//!
//! Statistical scope: Wilson score intervals describe a single split as a
//! sequence of independent Bernoulli trials; the paired delta interval is a
//! percentile bootstrap over paired cases. Both are in-sample uncertainty
//! descriptions, not population estimates, not model-capability evidence, and
//! not a multiple-comparison-corrected decision procedure. A degenerate
//! bootstrap (all pairs contribute the same delta, or n=1) reports `delta_ci`
//! as null rather than a zero-width point. The command also refuses empty
//! `cases`/`results` and reports whose per-split totals disagree with their
//! own case list, so a truncated report cannot silently under-count `n`.
//! Claim qualifiers such as `same_code_baseline` and anchor direction-only
//! thresholds are not evaluated; `--audit-report` owns claim self-consistency.
//!
//! Duplicate object keys are a parse-layer typed error for `stats_path` and the
//! CLI: the raw bytes are scanned once before `serde_json` parses them, and the
//! first repeated key at any depth (objects inside arrays and unknown fields
//! included) is an `InvalidReport` whose RFC 6901 pointer names the later
//! occurrence. Keys compare after JSON decoding; the scan never preempts
//! `serde_json`, so syntax, number-range and recursion-depth errors still win
//! and a duplicate is reported only after the whole document parses. Unknown
//! fields are otherwise ignored. `stats_value` receives an already-parsed
//! `Value`, where last-wins has already collapsed any duplicate, so this
//! guarantee is `stats_path`/CLI-only.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};
use crate::model::Split;

pub const SCHEMA_VERSION: &str = "res0-stats-1";

/// Two-sided 95% normal quantile used by the Wilson score interval.
pub const WILSON_Z: f64 = 1.959_963_984_540_054;

/// Fixed paired-bootstrap resample count. Recorded in every report.
pub const BOOTSTRAP_ITERATIONS: usize = 2_000;

/// Fixed bootstrap seed (`"ORSI"` as bytes). Recorded in every report.
pub const BOOTSTRAP_SEED: u64 = 0x4F52_5349;

/// Input schemas this command accepts. `res0-demo-1` is the only top-level
/// array; the other four are single report objects.
pub const SUPPORTED_SCHEMAS: [&str; 5] = [
    "res0-demo-1",
    "res0-real-suite-2",
    "res0-shared-4",
    "res0-isolated-3",
    "res0-tool-call-3",
];

/// The `res0-stats-1` JSON report printed by `--stats`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsReport {
    pub schema_version: String,
    /// Path of the source report, as given on the command line.
    pub source: String,
    /// `schema_version` of the source report.
    pub report_schema: String,
    pub bootstrap_seed: u64,
    pub bootstrap_iterations: usize,
    /// Ids declared in `measurement_failures` that match no case in `cases`.
    /// They cannot be assigned to a split, so they are counted here instead of
    /// in any entry's `missing`.
    #[serde(default)]
    pub unaccounted_missing: usize,
    pub entries: Vec<StatsEntry>,
    pub caveats: Vec<String>,
}

/// One suite/candidate/split row of the statistical companion report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsEntry {
    pub suite: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_id: Option<String>,
    pub split: String,
    /// Measured cases only (measurement failures are excluded).
    pub n: usize,
    /// Cases excluded because they were not measured.
    pub missing: usize,
    pub baseline_passed: usize,
    pub candidate_passed: usize,
    /// `candidate_rate - baseline_rate`; null when `n = 0`.
    pub delta: Option<f64>,
    pub baseline_rate: Option<f64>,
    pub candidate_rate: Option<f64>,
    /// Wilson score interval for the baseline pass rate; null when `n = 0`.
    pub baseline_ci: Option<[f64; 2]>,
    /// Wilson score interval for the candidate pass rate; null when `n = 0`.
    pub candidate_ci: Option<[f64; 2]>,
    /// Percentile bootstrap interval for the paired delta; null when `n = 0`.
    pub delta_ci: Option<[f64; 2]>,
    /// Exact McNemar two-sided p-value over discordant pairs; 1 when b+c=0.
    pub mcnemar_p: f64,
    pub discordant: Discordant,
    pub both_pass: usize,
    pub both_fail: usize,
}

/// Discordant pairs. `b` is baseline pass / candidate fail (regressions),
/// `c` is baseline fail / candidate pass (improvements).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discordant {
    pub b: usize,
    pub c: usize,
}

/// Typed `--stats` failures. Every one maps to exit code 1: the command could
/// not read or understand the source report, so it makes no claim either way.
#[derive(Debug)]
pub enum StatsError {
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
    InvalidReport {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for StatsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse { path, source } => {
                write!(
                    formatter,
                    "{}: invalid JSON report: {source}",
                    path.display()
                )
            }
            Self::MissingSchemaVersion { path } => write!(
                formatter,
                "{}: report has no string schema_version",
                path.display()
            ),
            Self::UnsupportedSchema { path, found } => write!(
                formatter,
                "{}: unsupported report {found}; expected one of {}; res0-demo-1 is a top-level array of candidate objects, all other schemas are single objects",
                path.display(),
                SUPPORTED_SCHEMAS.join(", ")
            ),
            Self::InvalidReport { path, message } => {
                write!(formatter, "{}: invalid report: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for StatsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::MissingSchemaVersion { .. }
            | Self::UnsupportedSchema { .. }
            | Self::InvalidReport { .. } => None,
        }
    }
}

impl StatsError {
    fn with_path(self, path: &Path) -> Self {
        match self {
            Self::MissingSchemaVersion { .. } => Self::MissingSchemaVersion {
                path: path.to_path_buf(),
            },
            Self::UnsupportedSchema { found, .. } => Self::UnsupportedSchema {
                path: path.to_path_buf(),
                found,
            },
            Self::InvalidReport { message, .. } => Self::InvalidReport {
                path: path.to_path_buf(),
                message,
            },
            other => other,
        }
    }
}

/// Read and summarize one local JSON report. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidReport` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn stats_path(path: &Path) -> Result<StatsReport, StatsError> {
    let bytes = fs::read(path).map_err(|source| StatsError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| StatsError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return Err(StatsError::InvalidReport {
            path: path.to_path_buf(),
            message: format!(
                "{}: {}",
                duplicate.pointer,
                duplicate_key_message(&duplicate.key)
            ),
        });
    }
    stats_value(&path.display().to_string(), &value).map_err(|error| error.with_path(path))
}

/// Summarize an already-parsed report. `source` is only echoed into the
/// output.
///
/// A top-level array is the toy evaluator's multi-candidate `res0-demo-1`
/// report; every other supported schema is a JSON object.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is a `stats_path`/CLI
/// guarantee and does not apply here.
pub fn stats_value(source: &str, value: &Value) -> Result<StatsReport, StatsError> {
    if let Some(array) = value.as_array() {
        if array.is_empty() {
            return Err(StatsError::UnsupportedSchema {
                path: PathBuf::from(source),
                found:
                    "empty top-level array (a res0-demo-1 report carries one element per candidate)"
                        .to_string(),
            });
        }
        let summary = summarize_toy(source, array)?;
        return Ok(build_report(source, "res0-demo-1", summary));
    }

    let schema = value
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| StatsError::MissingSchemaVersion {
            path: PathBuf::from(source),
        })?;
    let summary = match schema {
        "res0-real-suite-2" => summarize_single(source, value, "real")?,
        "res0-shared-4" => summarize_single(source, value, "shared")?,
        "res0-isolated-3" => summarize_single(source, value, "isolated")?,
        "res0-tool-call-3" => summarize_tool(source, value)?,
        "res0-demo-1" => {
            return Err(StatsError::UnsupportedSchema {
                path: PathBuf::from(source),
                found: "schema_version \"res0-demo-1\" as a single object (res0-demo-1 is a top-level array only)"
                    .to_string(),
            });
        }
        other => {
            return Err(StatsError::UnsupportedSchema {
                path: PathBuf::from(source),
                found: other.to_string(),
            });
        }
    };
    Ok(build_report(source, schema, summary))
}

/// Entries plus the declared measurement failures that could not be assigned
/// to a split.
struct Summary {
    entries: Vec<StatsEntry>,
    unaccounted_missing: usize,
}

#[derive(Default)]
struct SplitBucket {
    measured: Vec<(bool, bool)>,
    missing: usize,
}

fn summarize_toy(source: &str, array: &[Value]) -> Result<Summary, StatsError> {
    let mut entries = Vec::new();
    for (index, candidate) in array.iter().enumerate() {
        if candidate.get("schema_version").and_then(Value::as_str) != Some("res0-demo-1") {
            let found = candidate
                .get("schema_version")
                .and_then(Value::as_str)
                .map_or_else(
                    || format!("top-level array element {index} without schema_version"),
                    |schema| format!("top-level array element {index} with schema {schema}"),
                );
            return Err(StatsError::UnsupportedSchema {
                path: PathBuf::from(source),
                found,
            });
        }
        let candidate_id = required_string(candidate, "candidate_id", source)?;
        let results = required_non_empty_array(
            candidate,
            "results",
            source,
            &format!("candidate {candidate_id}"),
        )?;
        let mut buckets: HashMap<Split, SplitBucket> = HashMap::new();
        for (result_index, result) in results.iter().enumerate() {
            let split = parse_split(
                result,
                &format!("candidate {candidate_id} result {result_index}"),
                source,
            )?;
            let bucket = buckets.entry(split).or_default();
            if is_missing_case(result, source)? {
                bucket.missing += 1;
                continue;
            }
            let pair = parse_pair(
                result,
                &format!("candidate {candidate_id} result {result_index}"),
                source,
            )?;
            bucket.measured.push(pair);
        }
        validate_split_totals(
            candidate,
            &buckets,
            source,
            &format!("candidate {candidate_id}"),
        )?;
        push_entries(&mut entries, "toy", Some(&candidate_id), &buckets);
    }
    Ok(Summary {
        entries,
        unaccounted_missing: 0,
    })
}

fn summarize_single(source: &str, value: &Value, suite: &str) -> Result<Summary, StatsError> {
    let candidate_id = value
        .get("candidate_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let failures: HashSet<String> = value
        .get("measurement_failures")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let cases = required_non_empty_array(value, "cases", source, "report")?;
    let mut matched_failures: HashSet<String> = HashSet::new();
    let mut buckets: HashMap<Split, SplitBucket> = HashMap::new();
    for (index, case) in cases.iter().enumerate() {
        let label = case_label(case, index);
        let split = parse_split(case, &label, source)?;
        let bucket = buckets.entry(split).or_default();
        if let Some(id) = case_id(case)
            && failures.contains(id)
        {
            matched_failures.insert(id.to_string());
            bucket.missing += 1;
            continue;
        }
        if is_missing_case(case, source)? {
            bucket.missing += 1;
            continue;
        }
        bucket.measured.push(parse_pair(case, &label, source)?);
    }
    let unaccounted_missing = failures.difference(&matched_failures).count();
    validate_split_totals(value, &buckets, source, "report")?;
    let mut entries = Vec::new();
    push_entries(&mut entries, suite, candidate_id.as_deref(), &buckets);
    Ok(Summary {
        entries,
        unaccounted_missing,
    })
}

fn summarize_tool(source: &str, value: &Value) -> Result<Summary, StatsError> {
    let candidate_id = value
        .get("candidate_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let results = required_non_empty_array(value, "results", source, "tool report")?;
    validate_tool_totals(value, results.len(), source)?;
    let mut measured = Vec::with_capacity(results.len());
    for (index, result) in results.iter().enumerate() {
        let passed = result
            .get("passed")
            .and_then(Value::as_bool)
            .ok_or_else(|| StatsError::InvalidReport {
                path: PathBuf::from(source),
                message: format!("tool result {index} has no boolean passed"),
            })?;
        // The tool suite has no baseline predictions: every baseline result is
        // a no-call failure, so baseline_passed is structurally 0.
        measured.push((false, passed));
    }
    let candidate_passed = measured.iter().filter(|(_, passed)| *passed).count();
    if let Some(declared) = value.pointer("/candidate/passed").and_then(Value::as_u64)
        && declared as usize != candidate_passed
    {
        return Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!(
                "/candidate/passed={declared} but results contain {candidate_passed} passed entries; the report looks truncated or inconsistent"
            ),
        });
    }
    if let Some(declared) = value.pointer("/baseline/passed").and_then(Value::as_u64)
        && declared != 0
    {
        return Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!(
                "/baseline/passed={declared} but the tool suite has no baseline calls; baseline is structurally 0"
            ),
        });
    }
    let entries = vec![compute_entry(
        "tool",
        candidate_id.as_deref(),
        "all",
        &SplitBucket {
            measured,
            missing: 0,
        },
    )];
    Ok(Summary {
        entries,
        unaccounted_missing: 0,
    })
}

fn push_entries(
    entries: &mut Vec<StatsEntry>,
    suite: &str,
    candidate_id: Option<&str>,
    buckets: &HashMap<Split, SplitBucket>,
) {
    for split in Split::ALL {
        if let Some(bucket) = buckets.get(&split) {
            entries.push(compute_entry(suite, candidate_id, split.as_str(), bucket));
        }
    }
}

fn compute_entry(
    suite: &str,
    candidate_id: Option<&str>,
    split: &str,
    bucket: &SplitBucket,
) -> StatsEntry {
    let n = bucket.measured.len();
    let mut both_pass = 0;
    let mut both_fail = 0;
    let mut discordant = Discordant { b: 0, c: 0 };
    for &(baseline_pass, candidate_pass) in &bucket.measured {
        match (baseline_pass, candidate_pass) {
            (true, true) => both_pass += 1,
            (false, false) => both_fail += 1,
            (true, false) => discordant.b += 1,
            (false, true) => discordant.c += 1,
        }
    }
    let baseline_passed = both_pass + discordant.b;
    let candidate_passed = both_pass + discordant.c;
    let (baseline_rate, candidate_rate, delta) = if n == 0 {
        (None, None, None)
    } else {
        let baseline_rate = baseline_passed as f64 / n as f64;
        let candidate_rate = candidate_passed as f64 / n as f64;
        (
            Some(baseline_rate),
            Some(candidate_rate),
            Some(candidate_rate - baseline_rate),
        )
    };
    StatsEntry {
        suite: suite.to_string(),
        candidate_id: candidate_id.map(str::to_string),
        split: split.to_string(),
        n,
        missing: bucket.missing,
        baseline_passed,
        candidate_passed,
        delta,
        baseline_rate,
        candidate_rate,
        baseline_ci: (n > 0).then(|| wilson_interval(baseline_passed, n)),
        candidate_ci: (n > 0).then(|| wilson_interval(candidate_passed, n)),
        delta_ci: bootstrap_delta_ci(&bucket.measured, BOOTSTRAP_SEED, BOOTSTRAP_ITERATIONS),
        mcnemar_p: round_probability(mcnemar_exact(discordant.b as u64, discordant.c as u64)),
        discordant,
        both_pass,
        both_fail,
    }
}

fn build_report(source: &str, report_schema: &str, summary: Summary) -> StatsReport {
    let Summary {
        entries,
        unaccounted_missing,
    } = summary;
    let family_size = entries.iter().filter(|entry| entry.n > 0).count();
    let mut caveats = vec![
        "These statistics describe in-sample uncertainty only. They are not population estimates, not model-capability evidence, and not a claim grade or an accept/reject decision.".to_string(),
        format!(
            "Wilson score intervals use z={WILSON_Z} (95%) and treat each measured case in a split as an independent Bernoulli trial; small n produces wide intervals. Cases in the shared and isolated suites are grouped by `family`, and this independence assumption ignores within-family correlation, so those intervals can be too narrow."
        ),
        format!(
            "Paired delta is candidate_rate - baseline_rate. Its 95% interval is a percentile bootstrap over paired cases resampled with replacement, {BOOTSTRAP_ITERATIONS} resamples with fixed seed {BOOTSTRAP_SEED}; the result is deterministic but approximate. When every pair contributes the same delta (for example all cases flip in the same direction, all pairs are concordant, or n=1), the percentile interval is a zero-width point; this command then reports delta_ci as null instead of [d,d], because that would imply certainty the sample does not support."
        ),
        {
            let multiplicity = if family_size > 0 {
                format!(
                    "{family_size} per-row p-values are reported unadjusted (family size {family_size}); apply your own correction, for example Bonferroni alpha/{family_size}, if needed."
                )
            } else {
                "No entry has measured cases, so no p-value is based on data; nothing is corrected or decided.".to_string()
            };
            format!(
                "McNemar exact two-sided p-value uses only discordant pairs (b = baseline pass / candidate fail, c = baseline fail / candidate pass); b+c=0 gives p=1. {multiplicity} Nothing is automatically accepted or rejected."
            )
        },
        "Cases with measurement_failure or UNSCORED are excluded from n and counted in missing; missing is not a failure and is not scored as 0.".to_string(),
        "Stats does not evaluate claim qualifiers or claim gating: `same_code_baseline`, `anchor_measured`, `anchor_same_code_cases`, anchor `underpowered`/direction-only thresholds and `family` clustering are ignored. A row is not retention evidence; read it together with the source report and `--audit-report`.".to_string(),
    ];
    if unaccounted_missing > 0 {
        caveats.push(format!(
            "{unaccounted_missing} id(s) in measurement_failures match no case and cannot be assigned to a split; they are counted in unaccounted_missing, not in any entry's missing."
        ));
    }
    if report_schema == "res0-tool-call-3" {
        caveats.push(
            "res0-tool-call-3 has no split field and no baseline calls; results are grouped under split=all and baseline_passed is always 0.".to_string(),
        );
    }
    StatsReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        report_schema: report_schema.to_string(),
        bootstrap_seed: BOOTSTRAP_SEED,
        bootstrap_iterations: BOOTSTRAP_ITERATIONS,
        unaccounted_missing,
        entries,
        caveats,
    }
}

/// Compare measured per-split counts with the report's own `splits` summary.
/// A truncated or inconsistent report must not silently under-count `n`.
fn validate_split_totals(
    value: &Value,
    buckets: &HashMap<Split, SplitBucket>,
    source: &str,
    label: &str,
) -> Result<(), StatsError> {
    let Some(splits) = value.get("splits").and_then(Value::as_array) else {
        return Ok(());
    };
    let mut listed: HashSet<Split> = HashSet::new();
    for (index, item) in splits.iter().enumerate() {
        let Some(split) = split_from_name(item.get("split").and_then(Value::as_str)) else {
            continue;
        };
        listed.insert(split);
        let Some(total) = item.get("total").and_then(Value::as_u64) else {
            continue;
        };
        let bucket = buckets.get(&split);
        let measured = bucket.map_or(0, |bucket| bucket.measured.len());
        if measured as u64 != total {
            return Err(StatsError::InvalidReport {
                path: PathBuf::from(source),
                message: format!(
                    "{label} splits[{index}] ({}) declares total={total} but cases contain {measured} measured cases; the report looks truncated or inconsistent",
                    split.as_str()
                ),
            });
        }
        let baseline_passed = bucket.map_or(0, |bucket| {
            bucket
                .measured
                .iter()
                .filter(|(baseline, _)| *baseline)
                .count()
        });
        let candidate_passed = bucket.map_or(0, |bucket| {
            bucket
                .measured
                .iter()
                .filter(|(_, candidate)| *candidate)
                .count()
        });
        if let Some(declared) = item.get("baseline_passed").and_then(Value::as_u64)
            && declared != baseline_passed as u64
        {
            return Err(StatsError::InvalidReport {
                path: PathBuf::from(source),
                message: format!(
                    "{label} splits[{index}] ({}) declares baseline_passed={declared} but cases contain {baseline_passed}",
                    split.as_str()
                ),
            });
        }
        if let Some(declared) = item.get("candidate_passed").and_then(Value::as_u64)
            && declared != candidate_passed as u64
        {
            return Err(StatsError::InvalidReport {
                path: PathBuf::from(source),
                message: format!(
                    "{label} splits[{index}] ({}) declares candidate_passed={declared} but cases contain {candidate_passed}",
                    split.as_str()
                ),
            });
        }
    }
    if let Some(unlisted) = buckets.keys().find(|split| !listed.contains(split)) {
        return Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!(
                "{label} has cases in split `{}` but no matching entry in splits",
                unlisted.as_str()
            ),
        });
    }
    Ok(())
}

/// A tool report declares its own selected/total counts; all of them must
/// agree with the number of scored results.
fn validate_tool_totals(value: &Value, results_len: usize, source: &str) -> Result<(), StatsError> {
    for pointer in ["/candidate/total", "/sample/selected", "/baseline/total"] {
        let Some(declared) = value.pointer(pointer).and_then(Value::as_u64) else {
            continue;
        };
        if declared as usize != results_len {
            return Err(StatsError::InvalidReport {
                path: PathBuf::from(source),
                message: format!(
                    "{pointer}={declared} but results contains {results_len} entries; the report looks truncated or inconsistent"
                ),
            });
        }
    }
    Ok(())
}

fn split_from_name(name: Option<&str>) -> Option<Split> {
    match name {
        Some("dev") => Some(Split::Dev),
        Some("gate") => Some(Split::Gate),
        Some("anchor") => Some(Split::Anchor),
        Some("transfer") => Some(Split::Transfer),
        _ => None,
    }
}

fn required_string(value: &Value, key: &str, source: &str) -> Result<String, StatsError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("report has no string {key}"),
        })
}

fn required_array<'a>(
    value: &'a Value,
    key: &str,
    source: &str,
) -> Result<&'a [Value], StatsError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("report has no array {key}"),
        })
}

/// Like `required_array`, but an empty array is rejected: a report with no
/// cases or results is indistinguishable from a truncated one, and an empty
/// summary row would look like a successful measurement.
fn required_non_empty_array<'a>(
    value: &'a Value,
    key: &str,
    source: &str,
    label: &str,
) -> Result<&'a [Value], StatsError> {
    let array = required_array(value, key, source)?;
    if array.is_empty() {
        return Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!(
                "{label} has an empty {key} array; refusing to summarize a truncated report"
            ),
        });
    }
    Ok(array)
}

fn parse_split(value: &Value, label: &str, source: &str) -> Result<Split, StatsError> {
    match value.get("split").and_then(Value::as_str) {
        Some("dev") => Ok(Split::Dev),
        Some("gate") => Ok(Split::Gate),
        Some("anchor") => Ok(Split::Anchor),
        Some("transfer") => Ok(Split::Transfer),
        Some(other) => Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("{label} has unknown split `{other}`"),
        }),
        None => Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("{label} has no string split"),
        }),
    }
}

fn parse_pair(value: &Value, label: &str, source: &str) -> Result<(bool, bool), StatsError> {
    let baseline = get_bool_alias(value, "baseline_passed", "baseline_pass");
    let candidate = get_bool_alias(value, "candidate_passed", "candidate_pass");
    match (baseline, candidate) {
        (Some(baseline), Some(candidate)) => Ok((baseline, candidate)),
        (None, _) => Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("{label} has no boolean baseline_passed/baseline_pass"),
        }),
        (_, None) => Err(StatsError::InvalidReport {
            path: PathBuf::from(source),
            message: format!("{label} has no boolean candidate_passed/candidate_pass"),
        }),
    }
}

fn get_bool_alias(value: &Value, primary: &str, alias: &str) -> Option<bool> {
    value
        .get(primary)
        .and_then(Value::as_bool)
        .or_else(|| value.get(alias).and_then(Value::as_bool))
}

/// A case is missing when its report marks it as a measurement failure or as
/// UNSCORED. Absence of an outcome field is not missing: legacy reports carry
/// only the two pass booleans.
fn is_missing_case(value: &Value, source: &str) -> Result<bool, StatsError> {
    if value.get("measurement_failure").and_then(Value::as_bool) == Some(true)
        || value.get("unscored").and_then(Value::as_bool) == Some(true)
    {
        return Ok(true);
    }
    for key in ["baseline_outcome", "candidate_outcome"] {
        let Some(outcome) = value.get(key).and_then(Value::as_str) else {
            continue;
        };
        match outcome.to_ascii_lowercase().as_str() {
            "passed" | "failed" => {}
            "measurement_failure" | "unscored" => return Ok(true),
            other => {
                return Err(StatsError::InvalidReport {
                    path: PathBuf::from(source),
                    message: format!("unknown {key} `{other}`"),
                });
            }
        }
    }
    Ok(false)
}

fn case_id(value: &Value) -> Option<&str> {
    value
        .get("task_id")
        .and_then(Value::as_str)
        .or_else(|| value.get("case_id").and_then(Value::as_str))
}

fn case_label(value: &Value, index: usize) -> String {
    case_id(value).map_or_else(|| format!("case {index}"), |id| format!("case {id}"))
}

/// Wilson score interval for `passed / n`, clamped to `[0, 1]`. Bounds within
/// `1e-12` of 0 or 1 are snapped exactly, so float noise does not serialize as
/// values like `5.55e-17`.
fn wilson_interval(passed: usize, n: usize) -> [f64; 2] {
    debug_assert!(n > 0);
    let n = n as f64;
    let p = passed as f64 / n;
    let z2 = WILSON_Z * WILSON_Z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let half = WILSON_Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    [
        snap_probability((center - half).clamp(0.0, 1.0)),
        snap_probability((center + half).clamp(0.0, 1.0)),
    ]
}

fn snap_probability(value: f64) -> f64 {
    if value.abs() < 1e-12 {
        0.0
    } else if (value - 1.0).abs() < 1e-12 {
        1.0
    } else {
        value
    }
}

/// McNemar's exact tail is summed in log space, so a value such as 0.03125 can
/// serialize as 0.031250000000000014. Round to 12 decimal places (well below
/// any meaningful p-value difference) while preserving exact 0/1 snapping.
fn round_probability(value: f64) -> f64 {
    snap_probability((value * 1e12).round() / 1e12)
}

/// Deterministic percentile bootstrap for the paired delta. Returns `None`
/// when there is nothing to resample or when every pair contributes the same
/// delta, because the percentile interval would then collapse to a zero-width
/// point that reads as certainty.
fn bootstrap_delta_ci(measured: &[(bool, bool)], seed: u64, iterations: usize) -> Option<[f64; 2]> {
    if measured.is_empty() || iterations == 0 || !delta_has_resampling_variability(measured) {
        return None;
    }
    let n = measured.len();
    let mut rng = XorShift64::new(seed);
    let mut deltas = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let mut baseline_passed = 0;
        let mut candidate_passed = 0;
        for _ in 0..n {
            let index = (rng.next_u64() % n as u64) as usize;
            let (baseline, candidate) = measured[index];
            baseline_passed += usize::from(baseline);
            candidate_passed += usize::from(candidate);
        }
        deltas.push(candidate_passed as f64 / n as f64 - baseline_passed as f64 / n as f64);
    }
    deltas.sort_by(f64::total_cmp);
    Some([percentile(&deltas, 0.025), percentile(&deltas, 0.975)])
}

/// Each pair contributes -1 (regression), 0 (concordant) or +1 (improvement)
/// to the delta. The resampled delta can vary only when those contributions are
/// not all identical.
fn delta_has_resampling_variability(measured: &[(bool, bool)]) -> bool {
    let mut first: Option<i8> = None;
    for &(baseline, candidate) in measured {
        let contribution = match (baseline, candidate) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        match first {
            None => first = Some(contribution),
            Some(value) if value != contribution => return true,
            _ => {}
        }
    }
    false
}

fn percentile(sorted: &[f64], quantile: f64) -> f64 {
    debug_assert!(!sorted.is_empty());
    let position = quantile * (sorted.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    if lower == upper {
        sorted[lower]
    } else {
        let weight = position - lower as f64;
        sorted[lower] * (1.0 - weight) + sorted[upper] * weight
    }
}

/// Exact McNemar two-sided p-value: `2 * sum_{k=0}^{min(b,c)} C(b+c,k) / 2^(b+c)`,
/// capped at 1. The sum is evaluated in log space so moderate `b+c` does not
/// overflow.
fn mcnemar_exact(b: u64, c: u64) -> f64 {
    let n = b + c;
    if n == 0 {
        return 1.0;
    }
    let k_max = b.min(c);
    let n_ln2 = (n as f64) * std::f64::consts::LN_2;
    let mut ln_combination = 0.0;
    let mut tail = 0.0;
    for k in 0..=k_max {
        if k > 0 {
            ln_combination += ((n - k + 1) as f64).ln() - (k as f64).ln();
        }
        tail += (ln_combination - n_ln2).exp();
    }
    (2.0 * tail).min(1.0)
}

/// Small dependency-free xorshift64* PRNG. The fixed seed makes every
/// bootstrap run reproducible.
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}
