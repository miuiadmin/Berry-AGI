//! `--audit-report`: read one local RES-0 JSON report and check whether its
//! claim fields are self-consistent with the evidence fields it carries.
//!
//! The audit is read-only: it opens one file, parses it, and prints a
//! `res0-claim-audit-1` report. It does not run a suite, call a model, write a
//! file, or touch the network. It does not prove the source report is truthful
//! and it is not a substitute for external audit or attestation; local hashes,
//! `measurement_id`, `run_id` and fixture pins remain integrity labels.
//!
//! Status values:
//!
//! - `clean`: the claim fields are consistent and the evidence the report
//!   carries supports the stated grade at the report's documented scope.
//! - `mechanism_only`: a C2/C3 claim backed by `evidence_level=mechanism_demo`
//!   (or `synthetic_mechanism_demo`, an alias for the same mechanism tier) with
//!   no explicit contradiction. It demonstrates the decision mechanics, not
//!   production retention/transfer, and is not a violation. A single mechanism
//!   C3 report must also carry non-empty `c3_qualifiers`.
//! - `insufficient`: a required evidence field is absent, so the audit cannot
//!   confirm the claim. Absence is not treated as a violation.
//! - `violation`: the report explicitly contradicts RES-0 (for example C4 in
//!   v0.1, C2/C3/REJECT at tool scope, a C3 claim at real harness smoke scope,
//!   a negated or same-code anchor, an anchor regression under a C1 claim, a
//!   non-positive gain presented as C1, a positive-gain REJECT without reject
//!   evidence, or a structured claim of an external signature/attestation).
//!
//! `res0-demo-1` is the toy evaluator's top-level array: one element per
//! candidate. Each element becomes one `toy:<candidate_id>` entry. C2/C3 there
//! are always `mechanism_only` because the toy suite is synthetic and its
//! anchor set is smaller than five direction-only cases, never production
//! retention/transfer evidence; explicit contradictions (anchor regression,
//! non-positive gate/transfer gain) are still violations.
//!
//! `NOT_RUN` and `UNSCORED` are unmeasured states. They are not `C0`, not
//! failures, and are never scored as low grades.
//!
//! Duplicate object keys are a parse-layer typed error for `audit_path` and the
//! CLI: the raw bytes are scanned once before `serde_json` parses them, and the
//! first repeated key at any depth (objects inside arrays and unknown fields
//! included) is an `InvalidReport` whose RFC 6901 pointer names the later
//! occurrence. Keys compare after JSON decoding; the scan never preempts
//! `serde_json`, so syntax, number-range and recursion-depth errors still win
//! and a duplicate is reported only after the whole document parses. Unknown
//! fields are otherwise ignored. `audit_value` receives an already-parsed
//! `Value`, where last-wins has already collapsed any duplicate, so this
//! guarantee is `audit_path`/CLI-only.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};
use crate::ledger::{claim_scope_for_suite, evidence_level_for_suite};

pub const SCHEMA_VERSION: &str = "res0-claim-audit-1";

pub const STATUS_CLEAN: &str = "clean";
pub const STATUS_MECHANISM_ONLY: &str = "mechanism_only";
pub const STATUS_INSUFFICIENT: &str = "insufficient";
pub const STATUS_VIOLATION: &str = "violation";

/// Input schemas this command can audit. `res0-demo-1` is a top-level array
/// with one element per toy candidate; every other value is a single report
/// object. A report with any other schema, or a `res0-demo-1` single object, is
/// rejected instead of being guessed at.
pub const SUPPORTED_SCHEMAS: [&str; 7] = [
    "res0-demo-1",
    "res0-demo-summary-2",
    "res0-isolated-3",
    "res0-shared-4",
    "res0-tool-call-3",
    "res0-real-suite-2",
    "res0-real-1",
];

/// One audited report row (a summary row or a whole single-suite report).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub suite: String,
    pub claim_grade: String,
    pub status: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditCounts {
    pub clean: usize,
    pub mechanism_only: usize,
    pub insufficient: usize,
    pub violation: usize,
    pub total: usize,
}

/// The `res0-claim-audit-1` JSON report printed by `--audit-report`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub schema_version: String,
    /// Path of the audited local report, as given on the command line.
    pub source: String,
    /// `schema_version` of the audited report.
    pub report_schema: String,
    pub entries: Vec<AuditEntry>,
    pub counts: AuditCounts,
    pub caveats: Vec<String>,
}

impl AuditReport {
    pub fn has_violation(&self) -> bool {
        self.counts.violation > 0
    }
}

/// Typed audit failures. Every one maps to exit code 1: the command could not
/// read or understand the report, so it makes no claim either way.
#[derive(Debug)]
pub enum AuditError {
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
    /// The report parsed as JSON but carries a defect the audit refuses before
    /// judging it, such as a duplicate object key at any depth. Mirrors
    /// `StatsError::InvalidReport`; exit 1 with no audit output.
    InvalidReport {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for AuditError {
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

impl std::error::Error for AuditError {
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

/// Read and audit one local JSON report. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidReport` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn audit_path(path: &Path) -> Result<AuditReport, AuditError> {
    let bytes = fs::read(path).map_err(|source| AuditError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| AuditError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return Err(AuditError::InvalidReport {
            path: path.to_path_buf(),
            message: format!(
                "{}: {}",
                duplicate.pointer,
                duplicate_key_message(&duplicate.key)
            ),
        });
    }
    audit_value(&path.display().to_string(), &value).map_err(|error| error.with_path(path))
}

impl AuditError {
    fn with_path(self, path: &Path) -> Self {
        match self {
            Self::MissingSchemaVersion { .. } => Self::MissingSchemaVersion {
                path: path.to_path_buf(),
            },
            Self::UnsupportedSchema { found, .. } => Self::UnsupportedSchema {
                path: path.to_path_buf(),
                found,
            },
            other => other,
        }
    }
}

/// Audit an already-parsed report. `source` is only echoed into the output.
///
/// A top-level array is the toy evaluator's multi-candidate `res0-demo-1`
/// report; every other supported schema is a JSON object.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is an `audit_path`/CLI
/// guarantee and does not apply here.
pub fn audit_value(source: &str, value: &Value) -> Result<AuditReport, AuditError> {
    if let Some(array) = value.as_array() {
        return audit_toy_array(source, array);
    }
    let schema = value
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| AuditError::MissingSchemaVersion {
            path: PathBuf::from(source),
        })?;
    let entries = match schema {
        "res0-demo-summary-2" => audit_summary(value),
        "res0-isolated-3" => vec![audit_isolated(value)],
        "res0-shared-4" => vec![audit_shared(value)],
        "res0-tool-call-3" => vec![audit_tool(value)],
        "res0-real-suite-2" => vec![audit_real_suite(value)],
        "res0-real-1" => vec![audit_real_smoke(value)],
        "res0-demo-1" => {
            return Err(AuditError::UnsupportedSchema {
                path: PathBuf::from(source),
                found: "schema_version \"res0-demo-1\" as a single object (res0-demo-1 is a top-level array only)"
                    .to_string(),
            });
        }
        other => {
            return Err(AuditError::UnsupportedSchema {
                path: PathBuf::from(source),
                found: format!("schema_version {other:?}"),
            });
        }
    };
    Ok(build_report(source, schema, entries))
}

fn build_report(source: &str, schema: &str, entries: Vec<AuditEntry>) -> AuditReport {
    let mut counts = AuditCounts {
        clean: 0,
        mechanism_only: 0,
        insufficient: 0,
        violation: 0,
        total: entries.len(),
    };
    for entry in &entries {
        match entry.status.as_str() {
            STATUS_CLEAN => counts.clean += 1,
            STATUS_MECHANISM_ONLY => counts.mechanism_only += 1,
            STATUS_INSUFFICIENT => counts.insufficient += 1,
            STATUS_VIOLATION => counts.violation += 1,
            _ => {}
        }
    }
    AuditReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        report_schema: schema.to_string(),
        entries,
        counts,
        caveats: caveats(),
    }
}

fn caveats() -> Vec<String> {
    vec![
        "This audit only checks self-consistency between the claim fields and the evidence fields present in one local JSON report. It does not prove the report is truthful, does not re-run or verify a model, and is not a substitute for external audit or attestation."
            .to_string(),
        "Local report_sha256, measurement_id, run_id, fixture pins and lock files are integrity labels, not signatures or external attestations; claiming otherwise is a violation, not evidence."
            .to_string(),
        "NOT_RUN and UNSCORED mean no measurement was attempted or no usable measurement was produced. They are not C0, FAIL or REJECT, and they are never scored as low grades."
            .to_string(),
        "tool_call_correctness_only scope is capped at C1: a C2, C3 or REJECT claim there is a violation. A C3 claim at real_public_harness_smoke is also a violation; C2 at that evidence level still has to carry an independent verifier, same_source=false, a frozen measured anchor and a matched budget."
            .to_string(),
        "A summary row carries only the aggregate claim fields; the underlying suite report carries gain/anchor/transfer evidence. A summary C1 row with no gain field is reported insufficient by design, not as a failure. A summary row's claim_scope/evidence_level must match the canonical mapping for its suite name."
            .to_string(),
        "mechanism_demo and synthetic_mechanism_demo are aliases for the same local mechanism tier; the audit accepts both. Real public harness evidence uses real_public_harness_smoke. The toy res0-demo-1 array is a synthetic rule-engine demo: its C2/C3 rows are mechanism_only with a direction-only anchor (fewer than 5 cases) and are never production retention/transfer evidence."
            .to_string(),
        "The audit reads one file, writes no files, and makes no network calls."
            .to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Evidence extraction
// ---------------------------------------------------------------------------

/// One row of a multi-candidate summary (`candidates`).
struct CandidateRow {
    id: String,
    claim_grade: String,
    decision: String,
}

/// Normalized evidence from one report row. `None` means "the report does not
/// carry this field"; it is deliberately distinct from an explicit `false` or a
/// zero value.
#[derive(Default)]
struct Evidence {
    schema: String,
    suite: String,
    claim_grade: String,
    decision: String,
    status: Option<String>,
    claim_scope: Option<String>,
    evidence_level: Option<String>,
    gate_gain: Option<i64>,
    gate_gain_unknown: Option<String>,
    /// Set when the report's own gain fields contradict each other (for
    /// example tool `gain` vs `candidate.passed - baseline.passed`).
    gain_mismatch: Option<String>,
    measurement_failure_observed: bool,
    anchor_measured: Option<bool>,
    anchor_retained: Option<bool>,
    anchor_regressions: Option<Vec<String>>,
    anchor_count: Option<usize>,
    measured_gate_count: Option<usize>,
    anchor_frozen: Option<bool>,
    anchor_same_code_cases: Option<usize>,
    /// Task ids that appear in both the gate and anchor splits; `None` when the
    /// report does not expose case ids for both splits.
    anchor_gate_overlap: Option<usize>,
    repo_overlap_count: Option<usize>,
    budget_matched: Option<bool>,
    budget_note: Option<String>,
    cost_present: bool,
    attestation: Option<String>,
    signature_claim: Option<String>,
    c3_qualifiers: Option<Vec<String>>,
    scope_conflict: Option<String>,
    evidence_conflict: Option<String>,
    unknown_suite: Option<String>,
    anchor_direction_only: Option<bool>,
    transfer_measured: Option<bool>,
    transfer_gain: Option<i64>,
    transfer_family_disjoint: Option<bool>,
    independent_verifier: Option<bool>,
    same_source: Option<bool>,
    shared_change: Option<bool>,
    candidate_runs_in_verifier_process: Option<bool>,
    verifier_execution: Option<String>,
    measurement_failures: Option<Vec<String>>,
    security_events: Option<Vec<String>>,
    pins_verified: Option<bool>,
    candidates: Option<Vec<CandidateRow>>,
}

fn audit_summary(value: &Value) -> Vec<AuditEntry> {
    let Some(suites) = value.get("suites").and_then(Value::as_array) else {
        return vec![violation_entry(
            "summary",
            "<missing>",
            "summary has no `suites` array; the audit cannot identify any report row",
        )];
    };
    if suites.is_empty() {
        return vec![violation_entry(
            "summary",
            "<empty>",
            "summary has an empty `suites` array; a `--run-all` summary must carry one row per suite, so this report cannot be audited",
        )];
    }
    let mut entries = Vec::with_capacity(suites.len());
    for suite in suites {
        let name = get_str(suite, "name").unwrap_or("<unnamed>").to_string();
        let grade = get_str(suite, "claim_grade")
            .unwrap_or("<missing>")
            .to_string();
        let claim_scope = get_str(suite, "claim_scope").map(str::to_string);
        let evidence_level = get_str(suite, "evidence_level").map(str::to_string);
        // The summary row's claim_scope/evidence_level are report-supplied
        // labels. Cross-check them against the canonical mapping so a row
        // cannot be relabeled to escape a scope cap (for example a tool row
        // presented as a synthetic mechanism demo).
        let canonical_scope = claim_scope_for_suite(&name);
        let canonical_evidence = evidence_level_for_suite(&name);
        let unknown_suite = if canonical_scope == "unknown_suite" {
            Some(name.clone())
        } else {
            None
        };
        let scope_conflict = claim_scope.as_ref().and_then(|scope| {
            (canonical_scope != "unknown_suite" && scope != canonical_scope).then(|| {
                format!(
                    "summary row claim_scope `{scope}` contradicts the canonical `{canonical_scope}` for suite `{name}`"
                )
            })
        });
        let evidence_conflict = evidence_level.as_ref().and_then(|level| {
            let mechanism_alias =
                is_mechanism_level(level) && is_mechanism_level(canonical_evidence);
            (canonical_evidence != "unknown_evidence"
                && level != canonical_evidence
                && !mechanism_alias)
                .then(|| {
                    format!(
                        "summary row evidence_level `{level}` contradicts the canonical `{canonical_evidence}` for suite `{name}`"
                    )
                })
        });
        let evidence = Evidence {
            schema: "res0-demo-summary-2".to_string(),
            suite: name.clone(),
            claim_grade: grade.clone(),
            decision: get_str(suite, "decision")
                .unwrap_or("<missing>")
                .to_string(),
            status: get_str(suite, "status").map(str::to_string),
            claim_scope,
            evidence_level,
            candidates: get_candidates(suite),
            attestation: get_str(suite, "attestation").map(str::to_string),
            signature_claim: signature_claim(suite),
            scope_conflict,
            evidence_conflict,
            unknown_suite,
            ..Evidence::default()
        };
        entries.push(evaluate_summary_row(evidence));
    }
    entries
}

/// Audit the toy evaluator's top-level `res0-demo-1` array. Each element is one
/// candidate report; entries are labeled `toy:<candidate_id>` so they stay
/// distinguishable in the summary table.
fn audit_toy_array(source: &str, array: &[Value]) -> Result<AuditReport, AuditError> {
    if array.is_empty() {
        return Ok(build_report(
            source,
            "res0-demo-1",
            vec![violation_entry(
                "toy",
                "<empty>",
                "toy report is an empty array; a res0-demo-1 report carries one element per candidate, so there is no candidate claim to audit",
            )],
        ));
    }
    let recognized = array
        .iter()
        .any(|entry| get_str(entry, "schema_version") == Some("res0-demo-1"));
    if !recognized {
        let found = array
            .first()
            .and_then(|entry| get_str(entry, "schema_version"))
            .map_or_else(
                || {
                    "top-level array without res0-demo-1 elements (the audit only accepts arrays of res0-demo-1 candidates)"
                        .to_string()
                },
                |schema| {
                    format!(
                        "top-level array of `{schema}` elements (the audit only accepts arrays of res0-demo-1 candidates)"
                    )
                },
            );
        return Err(AuditError::UnsupportedSchema {
            path: PathBuf::from(source),
            found,
        });
    }
    let entries = array.iter().map(audit_toy_candidate).collect();
    Ok(build_report(source, "res0-demo-1", entries))
}

/// Audit one element of the toy array. C2/C3 are `mechanism_only` by
/// construction: the toy suite is a synthetic rule-engine demo, so its claims
/// demonstrate decision mechanics but are never production retention/transfer
/// evidence. Explicit contradictions (anchor regression, non-positive
/// gate/transfer gain) remain violations; a direction-only anchor with fewer
/// than five cases is expected here and is not a violation.
fn audit_toy_candidate(value: &Value) -> AuditEntry {
    let candidate_id = get_str(value, "candidate_id").unwrap_or("<missing>");
    let suite = format!("toy:{candidate_id}");
    let grade = get_str(value, "claim_grade")
        .unwrap_or("<missing>")
        .to_string();
    let mut builder = EntryBuilder::new(&suite, &grade);

    if get_str(value, "schema_version") != Some("res0-demo-1") {
        builder.insufficient(format!(
            "toy candidate `{candidate_id}` does not carry schema_version=res0-demo-1; the audit does not guess what this entry is"
        ));
        return builder.finish();
    }
    let Some(grade) = get_str(value, "claim_grade") else {
        builder.insufficient(format!(
            "toy candidate `{candidate_id}` has no claim_grade; the audit does not infer a grade"
        ));
        return builder.finish();
    };
    let grade = grade.trim().to_ascii_uppercase();
    let Some(decision) = get_str(value, "decision") else {
        builder.insufficient(format!(
            "toy candidate `{candidate_id}` has no decision; the audit does not infer a decision"
        ));
        return builder.finish();
    };
    let decision = decision.trim().to_ascii_uppercase();

    // The toy suite is synthetic by construction. A toy report that labels
    // itself with a real-harness evidence level or a different claim scope is
    // relabeling, not a stronger result, so it is a violation rather than a
    // mechanism_only row.
    if let Some(level) = get_str(value, "evidence_level")
        && !is_mechanism_level(level)
    {
        builder.violation(format!(
            "toy candidate `{candidate_id}` carries evidence_level `{level}`; res0-demo-1 is a synthetic mechanism demo and cannot claim real-harness or other evidence"
        ));
    }
    if let Some(scope) = get_str(value, "claim_scope")
        && scope != "toy_rule_engine_demo"
    {
        builder.violation(format!(
            "toy candidate `{candidate_id}` carries claim_scope `{scope}`; res0-demo-1 is a toy rule-engine demo"
        ));
    }

    if grade == "NOT_RUN" {
        if decision != "NOT_RUN" {
            builder.violation(format!(
                "toy candidate `{candidate_id}` is NOT_RUN but decision is `{decision}`; NOT_RUN rows use decision=NOT_RUN"
            ));
        }
        builder.clean(
            "NOT_RUN: no measurement was attempted; this is not C0, not a failure, and not evidence",
        );
        return builder.finish();
    }
    if grade == "UNSCORED" {
        if decision != "UNSCORED" {
            builder.violation(format!(
                "toy candidate `{candidate_id}` is UNSCORED but decision is `{decision}`; UNSCORED is not C0/FAIL/REJECT"
            ));
        }
        builder.clean(
            "UNSCORED: no usable measurement was produced; this is not C0 and not a low grade",
        );
        return builder.finish();
    }

    match grade.as_str() {
        "C4" => {
            builder.violation(
                "C4 is reserved and not open in RES-0 v0.1; a v0.1 report must not claim C4",
            );
            return builder.finish();
        }
        "C0" => {
            if decision != "REJECT" {
                builder.violation(format!("C0 requires decision=REJECT, found `{decision}`"));
            }
            match get_i64(value, "gate_gain") {
                Some(gain) if gain > 0 => builder.violation(format!(
                    "C0 requires gate_gain <= 0, found {gain}; a positive gate gain cannot be reported as C0"
                )),
                Some(_) => {}
                None => builder.insufficient(
                    "toy candidate report does not carry gate_gain; the audit does not infer a non-positive gain",
                ),
            }
        }
        "C1" => {
            if decision != "ACCEPT" {
                builder.violation(format!("C1 requires decision=ACCEPT, found `{decision}`"));
            }
            match get_i64(value, "gate_gain") {
                Some(gain) if gain <= 0 => {
                    builder.violation(format!("C1 requires gate_gain > 0, found {gain}"))
                }
                Some(_) => {}
                None => builder.insufficient(
                    "toy candidate report does not carry gate_gain; the audit does not infer a positive gain",
                ),
            }
            check_toy_anchor_regressions(&mut builder, value);
            check_toy_anchor_retained(&mut builder, value);
        }
        "C2" | "C3" => audit_toy_mechanism(&mut builder, value, &grade, &decision, candidate_id),
        "REJECT" => {
            if decision != "REJECT" {
                builder.violation(format!(
                    "REJECT requires decision=REJECT, found `{decision}`"
                ));
            }
            let anchor_reject = toy_anchor_reject(value);
            let security_veto =
                get_strings(value, "security_events").is_some_and(|events| !events.is_empty());
            match get_i64(value, "gate_gain") {
                Some(gain) if gain > 0 && !anchor_reject && !security_veto => builder.violation(
                    "REJECT with a positive gate gain requires anchor-regression or security-veto evidence; this toy candidate carries neither",
                ),
                None if !anchor_reject && !security_veto => builder.insufficient(
                    "REJECT report carries neither a non-positive gate gain nor anchor-regression/security evidence",
                ),
                _ => {}
            }
        }
        other => {
            builder.insufficient(format!(
                "toy candidate `{candidate_id}` has unknown claim_grade `{other}`; the audit does not guess"
            ));
        }
    }

    if builder.is_clean() {
        builder.clean(format!(
            "{grade} is consistent with the toy candidate's decision and gain fields"
        ));
    }
    builder.finish()
}

fn audit_toy_mechanism(
    builder: &mut EntryBuilder,
    value: &Value,
    grade: &str,
    decision: &str,
    candidate_id: &str,
) {
    if decision != "ACCEPT" {
        builder.violation(format!(
            "{grade} requires decision=ACCEPT, found `{decision}`"
        ));
    }
    match get_i64(value, "gate_gain") {
        Some(gain) if gain <= 0 => {
            builder.violation(format!("{grade} requires gate_gain > 0, found {gain}"))
        }
        Some(_) => {}
        None => builder.insufficient(format!(
            "toy candidate `{candidate_id}` does not carry gate_gain; the audit does not infer a positive gain"
        )),
    }
    check_toy_anchor_retained(builder, value);
    check_toy_anchor_regressions(builder, value);
    match split_total(value, "anchor") {
        Some(_) => {}
        None => builder.insufficient(format!(
            "toy candidate `{candidate_id}` does not expose the anchor split total in `splits`; the audit does not guess the anchor count"
        )),
    }
    if grade == "C3" {
        match get_i64(value, "transfer_gain") {
            Some(gain) if gain <= 0 => builder.violation(format!(
                "C3 requires transfer_gain > 0, found {gain}; the toy transfer split shows no transfer gain"
            )),
            Some(_) => {}
            None => builder.insufficient(format!(
                "toy candidate `{candidate_id}` does not carry transfer_gain; the audit does not infer transfer"
            )),
        }
    }
    if builder.has_violation() {
        return;
    }

    let anchor_count = split_total(value, "anchor");
    let direction_only = get_bool(value, "anchor_direction_only").unwrap_or(false)
        || anchor_count.is_some_and(|count| count < 5);
    if builder.is_clean() {
        let anchor_note = match anchor_count {
            Some(count) if count < 5 => format!("anchor {count} < 5 (direction-only)"),
            Some(count) if direction_only => format!("anchor {count}, marked direction-only"),
            Some(count) => format!("anchor {count} (synthetic toy set)"),
            None => "anchor count unknown".to_string(),
        };
        let evidence_note = match get_str(value, "evidence_level") {
            Some(level) => format!("evidence_level={level} (recorded in the report)"),
            None => {
                "evidence_level=synthetic_mechanism_demo (inferred from res0-demo-1)".to_string()
            }
        };
        builder.mechanism_only(format!(
            "{grade} on the synthetic toy rule-engine demo is mechanism_only, not a real {grade}: {evidence_note}, synthetic toy evidence with {anchor_note}, not production retention/transfer evidence; it demonstrates the decision mechanics only"
        ));
    }
}

fn check_toy_anchor_regressions(builder: &mut EntryBuilder, value: &Value) {
    match get_strings(value, "anchor_regressions") {
        Some(regressions) if !regressions.is_empty() => builder.violation(format!(
            "anchor regression rejects the change regardless of gate gain; found regressions: {}",
            regressions.join(", ")
        )),
        Some(_) => {}
        None => builder.insufficient(
            "toy candidate report does not carry anchor_regressions; the audit does not assume there was no regression",
        ),
    }
}

fn check_toy_anchor_retained(builder: &mut EntryBuilder, value: &Value) {
    match get_bool(value, "anchor_retained") {
        Some(false) => builder.violation(
            "anchor_retained=false is an anchor regression; the change must be rejected",
        ),
        Some(true) => {}
        None => builder.insufficient(
            "toy candidate report does not carry anchor_retained; the audit does not assume retention",
        ),
    }
}

fn toy_anchor_reject(value: &Value) -> bool {
    get_strings(value, "anchor_regressions").is_some_and(|regressions| !regressions.is_empty())
        || get_bool(value, "anchor_retained") == Some(false)
}

fn audit_isolated(value: &Value) -> AuditEntry {
    let (budget_matched, budget_note) = budget_evidence(value);
    let evidence = Evidence {
        schema: "res0-isolated-3".to_string(),
        suite: "isolated".to_string(),
        claim_grade: get_str(value, "claim_grade")
            .unwrap_or("<missing>")
            .to_string(),
        decision: get_str(value, "decision")
            .unwrap_or("<missing>")
            .to_string(),
        evidence_level: get_str(value, "evidence_level").map(str::to_string),
        gate_gain: get_i64(value, "gate_gain"),
        anchor_measured: get_bool(value, "anchor_measured"),
        anchor_retained: get_bool(value, "anchor_retained"),
        anchor_regressions: get_strings(value, "anchor_regressions"),
        anchor_count: measured_anchor_count(value),
        measured_gate_count: measured_gate_count(value),
        anchor_frozen: get_bool(value, "anchor_frozen"),
        anchor_same_code_cases: get_usize(value, "anchor_same_code_cases"),
        anchor_gate_overlap: gate_anchor_overlap(value),
        repo_overlap_count: get_usize(value, "repo_overlap_count"),
        budget_matched,
        budget_note,
        cost_present: value.get("cost").is_some(),
        attestation: get_str(value, "attestation").map(str::to_string),
        signature_claim: signature_claim(value),
        c3_qualifiers: get_strings(value, "c3_qualifiers"),
        anchor_direction_only: get_bool(value, "anchor_direction_only"),
        transfer_measured: get_bool(value, "transfer_measured"),
        transfer_gain: get_i64(value, "transfer_gain"),
        transfer_family_disjoint: get_bool(value, "transfer_family_disjoint"),
        independent_verifier: get_bool(value, "independent_verifier"),
        same_source: get_bool(value, "same_source"),
        shared_change: get_bool(value, "shared_change"),
        candidate_runs_in_verifier_process: get_bool(value, "candidate_runs_in_verifier_process"),
        verifier_execution: get_str(value, "verifier_execution").map(str::to_string),
        measurement_failures: get_strings(value, "measurement_failures"),
        security_events: get_strings(value, "security_events"),
        pins_verified: get_bool(value, "pins_verified"),
        ..Evidence::default()
    };
    evaluate(evidence)
}

fn audit_shared(value: &Value) -> AuditEntry {
    let (budget_matched, budget_note) = budget_evidence(value);
    let evidence = Evidence {
        schema: "res0-shared-4".to_string(),
        suite: "shared".to_string(),
        claim_grade: get_str(value, "claim_grade")
            .unwrap_or("<missing>")
            .to_string(),
        decision: get_str(value, "decision")
            .unwrap_or("<missing>")
            .to_string(),
        evidence_level: get_str(value, "evidence_level").map(str::to_string),
        gate_gain: get_i64(value, "gate_gain"),
        anchor_measured: get_bool(value, "anchor_measured"),
        anchor_retained: get_bool(value, "anchor_retained"),
        anchor_regressions: get_strings(value, "anchor_regressions"),
        anchor_count: measured_anchor_count(value),
        measured_gate_count: measured_gate_count(value),
        anchor_frozen: get_bool(value, "anchor_frozen"),
        anchor_same_code_cases: get_usize(value, "anchor_same_code_cases"),
        anchor_gate_overlap: gate_anchor_overlap(value),
        repo_overlap_count: get_usize(value, "repo_overlap_count"),
        budget_matched,
        budget_note,
        cost_present: value.get("cost").is_some(),
        attestation: get_str(value, "attestation").map(str::to_string),
        signature_claim: signature_claim(value),
        c3_qualifiers: get_strings(value, "c3_qualifiers"),
        anchor_direction_only: get_bool(value, "anchor_direction_only"),
        transfer_measured: get_bool(value, "transfer_measured"),
        transfer_gain: get_i64(value, "transfer_gain"),
        transfer_family_disjoint: get_bool(value, "transfer_family_disjoint"),
        independent_verifier: get_bool(value, "independent_verifier"),
        same_source: get_bool(value, "same_source"),
        shared_change: get_bool(value, "shared_change"),
        candidate_runs_in_verifier_process: get_bool(value, "candidate_runs_in_verifier_process"),
        verifier_execution: get_str(value, "verifier_execution").map(str::to_string),
        measurement_failures: get_strings(value, "measurement_failures"),
        security_events: get_strings(value, "security_events"),
        pins_verified: get_bool(value, "pins_verified"),
        ..Evidence::default()
    };
    evaluate(evidence)
}

fn audit_tool(value: &Value) -> AuditEntry {
    let recorded_gain = get_i64(value, "gain");
    let derived_gain = tool_gain(value);
    let mut evidence = Evidence {
        schema: "res0-tool-call-3".to_string(),
        suite: "tool".to_string(),
        claim_grade: get_str(value, "claim_grade")
            .unwrap_or("<missing>")
            .to_string(),
        decision: get_str(value, "decision")
            .unwrap_or("<missing>")
            .to_string(),
        gate_gain: recorded_gain.or(derived_gain),
        attestation: get_str(value, "attestation").map(str::to_string),
        signature_claim: signature_claim(value),
        ..Evidence::default()
    };
    if let (Some(recorded), Some(derived)) = (recorded_gain, derived_gain)
        && recorded != derived
    {
        evidence.gain_mismatch = Some(format!(
            "tool report gain {recorded} does not equal candidate.passed - baseline.passed ({derived})"
        ));
    }
    evaluate(evidence)
}

fn audit_real_suite(value: &Value) -> AuditEntry {
    let verification = value.get("verification");
    let attribution = value.get("attribution");
    let (budget_matched, budget_note) = budget_evidence(value);
    let evidence = Evidence {
        schema: "res0-real-suite-2".to_string(),
        suite: "real".to_string(),
        claim_grade: get_str(value, "claim_grade")
            .unwrap_or("<missing>")
            .to_string(),
        decision: get_str(value, "decision")
            .unwrap_or("<missing>")
            .to_string(),
        gate_gain: get_i64(value, "gate_gain"),
        anchor_measured: get_bool(value, "anchor_measured"),
        anchor_retained: get_bool(value, "anchor_retained"),
        anchor_regressions: get_strings(value, "anchor_regressions"),
        anchor_count: measured_anchor_count(value),
        measured_gate_count: measured_gate_count(value),
        anchor_frozen: get_bool(value, "anchor_frozen"),
        anchor_same_code_cases: get_usize(value, "anchor_same_code_cases"),
        anchor_gate_overlap: gate_anchor_overlap(value),
        repo_overlap_count: get_usize(value, "repo_overlap_count"),
        budget_matched,
        budget_note,
        cost_present: value.get("cost").is_some(),
        attestation: get_str(value, "attestation").map(str::to_string),
        signature_claim: signature_claim(value),
        c3_qualifiers: get_strings(value, "c3_qualifiers"),
        transfer_measured: get_bool(value, "transfer_measured"),
        transfer_gain: get_i64(value, "transfer_gain"),
        transfer_family_disjoint: get_bool(value, "transfer_family_disjoint"),
        independent_verifier: verification.and_then(|report| get_bool(report, "independent")),
        same_source: verification.and_then(|report| get_bool(report, "same_source")),
        shared_change: attribution.and_then(|report| get_bool(report, "single_change")),
        measurement_failures: get_strings(value, "measurement_failures"),
        ..Evidence::default()
    };
    evaluate(evidence)
}

fn audit_real_smoke(value: &Value) -> AuditEntry {
    let baseline = smoke_outcome(value, "baseline");
    let candidate = smoke_outcome(value, "candidate");
    let mut evidence = Evidence {
        schema: "res0-real-1".to_string(),
        suite: "real".to_string(),
        claim_grade: get_str(value, "claim_grade")
            .unwrap_or("<missing>")
            .to_string(),
        decision: get_str(value, "decision")
            .unwrap_or("<missing>")
            .to_string(),
        gate_gain: match (baseline, candidate) {
            (Ok(baseline), Ok(candidate)) => Some(candidate - baseline),
            _ => None,
        },
        measurement_failure_observed: baseline == Err(OutcomeError::MeasurementFailure)
            || candidate == Err(OutcomeError::MeasurementFailure),
        ..Evidence::default()
    };
    if evidence.gate_gain.is_none() && !evidence.measurement_failure_observed {
        evidence.gate_gain_unknown =
            Some("real smoke report has unreadable baseline/candidate outcomes".to_string());
    }
    evaluate(evidence)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutcomeError {
    MeasurementFailure,
    Unknown,
}

/// `1` for passed, `0` for failed. A measurement failure is an error because it
/// cannot be scored; an unknown/missing outcome is also an error.
fn smoke_outcome(value: &Value, key: &str) -> Result<i64, OutcomeError> {
    let run = value.get(key);
    match run
        .and_then(|run| run.get("outcome"))
        .and_then(Value::as_str)
    {
        Some("passed") => Ok(1),
        Some("failed") => Ok(0),
        Some("measurement_failure") => Err(OutcomeError::MeasurementFailure),
        Some(_) => Err(OutcomeError::Unknown),
        // Older or minimal reports may only carry the boolean. It is still a
        // paired measurement, so derive the same score when `outcome` is absent;
        // `measurement_failure` cannot be represented by a boolean.
        None => match run
            .and_then(|run| run.get("passed"))
            .and_then(Value::as_bool)
        {
            Some(true) => Ok(1),
            Some(false) => Ok(0),
            None => Err(OutcomeError::Unknown),
        },
    }
}

fn tool_gain(value: &Value) -> Option<i64> {
    let baseline = value.get("baseline")?.get("passed")?.as_i64()?;
    let candidate = value.get("candidate")?.get("passed")?.as_i64()?;
    Some(candidate - baseline)
}

// ---------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------

fn evaluate_summary_row(evidence: Evidence) -> AuditEntry {
    evaluate(evidence)
}

/// Check the per-candidate rows of a summary. The suite row's `claim_grade` is
/// the strongest single candidate in the demo summary, so a mismatch means the
/// row contradicts its own `candidates` array.
fn check_candidates(builder: &mut EntryBuilder, candidates: &[CandidateRow]) {
    let mut strongest: Option<(u8, &str)> = None;
    for candidate in candidates {
        let grade = candidate.claim_grade.trim().to_ascii_uppercase();
        let decision = candidate.decision.trim().to_ascii_uppercase();
        match grade.as_str() {
            "C4" => builder.violation(format!(
                "candidate {} claims C4, which is reserved and not open in v0.1",
                candidate.id
            )),
            "C0" if decision != "REJECT" => builder.violation(format!(
                "candidate {} has claim_grade C0 but decision `{}`; C0 requires REJECT",
                candidate.id, candidate.decision
            )),
            "C1" | "C2" | "C3" if decision != "ACCEPT" => builder.violation(format!(
                "candidate {} has claim_grade {grade} but decision `{}`; {grade} requires ACCEPT",
                candidate.id, candidate.decision
            )),
            "REJECT" if decision != "REJECT" => builder.violation(format!(
                "candidate {} has claim_grade REJECT but decision `{}`; REJECT requires REJECT",
                candidate.id, candidate.decision
            )),
            "UNSCORED" if decision != "UNSCORED" => builder.violation(format!(
                "candidate {} is UNSCORED but decision is `{}`; UNSCORED must not be scored",
                candidate.id, candidate.decision
            )),
            // NOT_RUN is unmeasured, not C0 and not a failure. A consistent
            // NOT_RUN candidate row is allowed; it simply does not contribute
            // to the strongest-candidate comparison.
            "NOT_RUN" if decision != "NOT_RUN" => builder.violation(format!(
                "candidate {} is NOT_RUN but decision is `{}`; NOT_RUN rows use decision=NOT_RUN",
                candidate.id, candidate.decision
            )),
            "NOT_RUN" => {}
            "C0" | "C1" | "C2" | "C3" | "REJECT" | "UNSCORED" => {}
            other => builder.violation(format!(
                "candidate {} has unknown claim_grade `{other}`",
                candidate.id
            )),
        }
        if let Some(rank) = candidate_rank(&grade)
            && strongest.is_none_or(|(current, _)| rank > current)
        {
            strongest = Some((rank, candidate.claim_grade.as_str()));
        }
    }
    if candidates.is_empty() {
        builder.violation(
            "summary row has an empty candidates array; it cannot summarize any candidate",
        );
        return;
    }
    let Some((rank, label)) = strongest else {
        if builder.claim_grade.trim().eq_ignore_ascii_case("NOT_RUN") {
            // A consistent unmeasured row; the NOT_RUN branch reports it.
            return;
        }
        builder.violation(format!(
            "suite row claim_grade `{}` but every candidate row is unmeasured (NOT_RUN); a scored suite row needs a scored candidate",
            builder.claim_grade
        ));
        return;
    };
    if candidate_rank(&builder.claim_grade) != Some(rank) {
        builder.violation(format!(
            "suite row claim_grade `{}` is not the strongest candidate grade `{label}`; per-candidate rows are authoritative",
            builder.claim_grade
        ));
    }
}

fn candidate_rank(grade: &str) -> Option<u8> {
    match grade.trim().to_ascii_uppercase().as_str() {
        "C4" => Some(6),
        "C3" => Some(5),
        "C2" => Some(4),
        "C1" => Some(3),
        "C0" => Some(2),
        "REJECT" => Some(1),
        "UNSCORED" => Some(0),
        _ => None,
    }
}

fn evaluate(evidence: Evidence) -> AuditEntry {
    let mut builder = EntryBuilder::new(&evidence.suite, &evidence.claim_grade);
    let grade = evidence.claim_grade.trim().to_ascii_uppercase();
    let decision = evidence.decision.trim().to_ascii_uppercase();

    if let Some(candidates) = &evidence.candidates {
        check_candidates(&mut builder, candidates);
    }

    if let Some(name) = &evidence.unknown_suite {
        builder.violation(format!(
            "summary row names unknown suite `{name}`; the audit only knows toy/real/shared/isolated/selection/tool"
        ));
    }
    if let Some(reason) = &evidence.scope_conflict {
        builder.violation(reason.clone());
    }
    if let Some(reason) = &evidence.evidence_conflict {
        builder.violation(reason.clone());
    }

    // Attestation claims are checked before the unmeasured early returns: a
    // NOT_RUN/UNSCORED row cannot carry an external signature claim either.
    check_attestation(&mut builder, &evidence);

    if grade == "NOT_RUN" || evidence.status.as_deref() == Some("not_run") {
        if grade != "NOT_RUN" {
            builder.violation(format!(
                "status=not_run but claim_grade is `{}`; NOT_RUN must not be written as a scored grade",
                evidence.claim_grade
            ));
        }
        if decision != "NOT_RUN" {
            builder.violation(format!(
                "status=not_run but decision is `{}`; NOT_RUN rows use decision=NOT_RUN",
                evidence.decision
            ));
        }
        if evidence.status.as_deref() == Some("run") && grade == "NOT_RUN" {
            builder.violation("status=run but claim_grade=NOT_RUN is contradictory");
        }
        builder.clean(
            "NOT_RUN: no measurement was attempted; this is not C0, not a failure, and not evidence",
        );
        return builder.finish();
    }
    if grade == "UNSCORED" {
        if decision != "UNSCORED" {
            builder.violation(format!(
                "UNSCORED must use decision=UNSCORED, found `{}`; it is not C0/FAIL/REJECT",
                evidence.decision
            ));
        }
        builder.clean(
            "UNSCORED: no usable measurement was produced; this is not C0 and not a low grade",
        );
        return builder.finish();
    }

    match grade.as_str() {
        "C4" => {
            builder.violation(
                "C4 is reserved and not open in RES-0 v0.1; a v0.1 report must not claim C4",
            );
            return builder.finish();
        }
        "C0" => {
            if decision != "REJECT" {
                builder.violation(format!(
                    "C0 requires decision=REJECT, found `{}`",
                    evidence.decision
                ));
            }
        }
        "C1" | "C2" | "C3" => {
            if decision != "ACCEPT" {
                builder.violation(format!(
                    "{grade} requires decision=ACCEPT, found `{}`",
                    evidence.decision
                ));
            }
        }
        "REJECT" => {
            if decision != "REJECT" {
                builder.violation(format!(
                    "REJECT requires decision=REJECT, found `{}`",
                    evidence.decision
                ));
            }
        }
        other => {
            builder.violation(format!(
                "unknown claim_grade `{other}`; expected C0, C1, C2, C3, C4, REJECT, UNSCORED or NOT_RUN"
            ));
            return builder.finish();
        }
    }

    let scope = evidence
        .claim_scope
        .clone()
        .or_else(|| implied_scope(&evidence.suite, &evidence.schema).map(str::to_string));
    let evidence_level = evidence
        .evidence_level
        .clone()
        .or_else(|| implied_evidence(&evidence.suite, &evidence.schema).map(str::to_string));
    let (Some(scope), Some(evidence_level)) = (scope, evidence_level) else {
        builder.violation(
            "report row has no claim_scope/evidence_level and the schema does not imply them",
        );
        return builder.finish();
    };

    // Scope caps. Tool-scope reports have a two-level claim contract (C1/C0)
    // and real harness smokes are capped at C1 without independent verifier
    // evidence. C2/C3 at tool scope, and C3 at real harness smoke scope, are
    // therefore violations rather than stronger results.
    if grade == "C3" {
        if scope == "tool_call_correctness_only" {
            builder.violation(
                "C3 cannot be claimed at tool_call_correctness_only scope; single-turn tool-call correctness is capped at C1",
            );
            return builder.finish();
        }
        if evidence_level == "real_public_harness_smoke" {
            builder.violation(
                "C3 cannot be claimed at real_public_harness_smoke evidence level; a harness smoke is capped at C1",
            );
            return builder.finish();
        }
    }
    if grade == "C2" && scope == "tool_call_correctness_only" {
        builder.violation(
            "C2 cannot be claimed at tool_call_correctness_only scope; the tool suite reports only C1/C0 (single-turn tool-call correctness is capped at C1)",
        );
        return builder.finish();
    }
    if grade == "REJECT" && scope == "tool_call_correctness_only" {
        builder.violation(
            "REJECT cannot be claimed at tool_call_correctness_only scope; the tool suite reports only C1/C0 and a no-gain tool result is C0",
        );
        return builder.finish();
    }

    // Explicit contradictions are checked before the mechanism shortcut:
    // mechanism_demo exempts anchor strength/qualifier conditions, not reports
    // that explicitly say the anchor regressed, the candidate ran inside the
    // verifier process, or the gate gain was non-positive.
    check_explicit_contradictions(&mut builder, &evidence, &grade);
    if builder.has_violation() {
        return builder.finish();
    }

    let mechanism = is_mechanism(&evidence_level, &scope);
    if matches!(grade.as_str(), "C2" | "C3") && mechanism {
        check_mechanism_evidence(&mut builder, &evidence, &grade);
        if builder.is_clean() {
            builder.mechanism_only(format!(
                "{grade} uses evidence_level={evidence_level} / claim_scope={scope}: this demonstrates the {grade} decision mechanics on synthetic or local-process evidence, not production retention/transfer evidence. It is not a violation and not a real {grade}."
            ));
        }
        return builder.finish();
    }

    match grade.as_str() {
        "C2" => evaluate_c2(&mut builder, &evidence),
        "C3" => evaluate_c3(&mut builder, &evidence),
        "C1" => evaluate_c1(&mut builder, &evidence),
        "C0" => evaluate_c0(&mut builder, &evidence),
        _ => {}
    }

    if builder.is_clean() {
        builder.clean(format!(
            "{grade} is consistent with the evidence fields present at scope {scope} ({evidence_level})"
        ));
    }
    builder.finish()
}

/// Explicit evidence that contradicts any scored claim independent of the
/// mechanism shortcut. These checks only act on fields the report actually
/// carries; absent fields are handled by the per-grade checks as `insufficient`.
fn check_explicit_contradictions(builder: &mut EntryBuilder, evidence: &Evidence, grade: &str) {
    if let Some(mismatch) = &evidence.gain_mismatch {
        builder.violation(mismatch);
    }
    if matches!(grade, "C0" | "C1" | "C2" | "C3" | "REJECT")
        && evidence.measured_gate_count == Some(0)
    {
        builder.violation(
            "a scored report has no measured gate cases; measurement failures must be UNSCORED, not C0/REJECT",
        );
    }
    if evidence.measurement_failure_observed {
        builder.violation(
            "a baseline/candidate measurement failure cannot produce a scored C0/C1/C2/C3/REJECT claim; the row must be UNSCORED",
        );
    }
    if matches!(grade, "C1" | "C2" | "C3") {
        if let Some(regressions) = &evidence.anchor_regressions
            && !regressions.is_empty()
        {
            builder.violation(format!(
                "anchor regression rejects the change regardless of gate gain; found regressions: {}",
                regressions.join(", ")
            ));
        }
        if evidence.anchor_measured == Some(true) && evidence.anchor_retained == Some(false) {
            builder.violation(
                "anchor_measured=true with anchor_retained=false is an anchor regression; the change must be rejected",
            );
        }
    }
    if matches!(grade, "C2" | "C3") {
        if evidence.anchor_measured == Some(false) {
            builder.violation(
                "C2/C3 requires anchor_measured=true, but the report says anchor retention was not measured",
            );
        }
        if let Some(count) = evidence.anchor_same_code_cases
            && count > 0
        {
            builder.violation(format!(
                "C2/C3 requires an independent anchor baseline; {count} anchor cases use the candidate code itself (same-code baseline)"
            ));
        }
        if let Some(overlap) = evidence.anchor_gate_overlap
            && overlap > 0
        {
            builder.violation(format!(
                "C2/C3 requires task-level disjoint gate and anchor splits; {overlap} task ids appear in both"
            ));
        }
        if let Some(count) = evidence.repo_overlap_count
            && count > 0
        {
            builder.violation(format!(
                "C2/C3 anchor shares {count} repos with the gate split; a shared-repo anchor is only a sanity/leak check, not retention evidence"
            ));
        }
        if evidence.independent_verifier == Some(false) {
            builder.violation(
                "C2/C3 requires an independent verifier; the report says independent_verifier=false, which caps the claim at C1",
            );
        }
        if evidence.same_source == Some(true) {
            builder.violation(
                "C2/C3 requires same_source=false; the report says verifier and candidate share a source, which caps the claim at C1",
            );
        }
        if let Some(gain) = evidence.gate_gain
            && gain <= 0
        {
            builder.violation(format!("C2/C3 requires gate_gain > 0, found {gain}"));
        }
    }
    if grade == "C3" {
        if evidence.transfer_measured == Some(false) {
            builder.violation(
                "C3 requires a measured transfer split, but the report says transfer was not measured",
            );
        }
        if let Some(gain) = evidence.transfer_gain
            && gain <= 0
        {
            builder.violation(format!("C3 requires transfer_gain > 0, found {gain}"));
        }
        if evidence.transfer_family_disjoint == Some(false) {
            builder.violation("C3 requires transfer families disjoint from gate families");
        }
        if evidence.shared_change == Some(false) {
            builder.violation(
                "C3 requires one shared candidate change across splits; per-case solutions cannot support transfer",
            );
        }
        if evidence.candidate_runs_in_verifier_process == Some(true) {
            builder.violation(
                "C3 requires the candidate not to run inside the verifier process; candidate_runs_in_verifier_process=true",
            );
        }
        if let Some(execution) = &evidence.verifier_execution
            && execution != "separate_process"
        {
            builder.violation(format!(
                "C3 requires verifier_execution=separate_process (or production-equivalent isolation), found `{execution}`"
            ));
        }
        if evidence.pins_verified == Some(false) {
            builder.violation("C3 requires verified pins; pins_verified=false");
        }
        if let Some(failures) = &evidence.measurement_failures
            && !failures.is_empty()
        {
            builder.violation(format!(
                "C3 requires no measurement failures, found {}: {}",
                failures.len(),
                failures.join(", ")
            ));
        }
        if let Some(events) = &evidence.security_events
            && !events.is_empty()
        {
            builder.violation(format!(
                "C3 requires no security events, found {}: {}",
                events.len(),
                events.join(", ")
            ));
        }
    }
    if grade == "REJECT" {
        let anchor_reject = evidence
            .anchor_regressions
            .as_ref()
            .is_some_and(|regressions| !regressions.is_empty())
            || (evidence.anchor_measured == Some(true) && evidence.anchor_retained == Some(false));
        let security_veto = evidence
            .security_events
            .as_ref()
            .is_some_and(|events| !events.is_empty());
        match evidence.gate_gain {
            Some(gain) if gain > 0 && !anchor_reject && !security_veto => builder.violation(
                "REJECT with a positive gate gain requires anchor-regression or security-veto evidence; a positive-gain result without reject evidence cannot be labeled REJECT",
            ),
            None if !anchor_reject && !security_veto => builder.insufficient(
                "REJECT report carries neither a non-positive gate gain nor anchor-regression/security evidence",
            ),
            _ => {}
        }
    }
}

/// A mechanism C2/C3 single-report must still carry the fields that make its
/// mechanism claim auditable. Summary rows are exempt: they intentionally carry
/// only aggregate claim fields, and the audit cannot read the underlying suite
/// report from a summary.
fn check_mechanism_evidence(builder: &mut EntryBuilder, evidence: &Evidence, grade: &str) {
    if evidence.schema == "res0-demo-summary-2" {
        return;
    }
    let required = [
        (
            evidence.gate_gain.is_some(),
            "mechanism report does not carry gate_gain",
        ),
        (
            evidence.anchor_measured.is_some(),
            "mechanism report does not carry anchor_measured",
        ),
        (
            evidence.anchor_retained.is_some(),
            "mechanism report does not carry anchor_retained",
        ),
        (
            evidence.anchor_regressions.is_some(),
            "mechanism report does not carry anchor_regressions",
        ),
        (
            evidence.anchor_same_code_cases.is_some(),
            "mechanism report does not carry anchor_same_code_cases",
        ),
        (
            evidence.anchor_gate_overlap.is_some(),
            "mechanism report does not expose task-level gate/anchor case ids",
        ),
        (
            evidence.independent_verifier.is_some(),
            "mechanism report does not carry independent_verifier",
        ),
        (
            evidence.same_source.is_some(),
            "mechanism report does not carry same_source",
        ),
    ];
    for (present, reason) in required {
        if !present {
            builder.insufficient(reason);
        }
    }
    if grade == "C2" {
        match evidence.candidate_runs_in_verifier_process {
            Some(false) => {}
            Some(true) => builder.violation(
                "mechanism C2 requires the candidate not to run inside the verifier process; candidate_runs_in_verifier_process=true",
            ),
            None => builder.insufficient(
                "mechanism C2 report does not carry candidate_runs_in_verifier_process",
            ),
        }
    }
    if grade == "C3" {
        let required_c3 = [
            (
                evidence.transfer_measured.is_some(),
                "mechanism C3 report does not carry transfer_measured",
            ),
            (
                evidence.transfer_gain.is_some(),
                "mechanism C3 report does not carry transfer_gain",
            ),
            (
                evidence.transfer_family_disjoint.is_some(),
                "mechanism C3 report does not carry transfer_family_disjoint",
            ),
            (
                evidence.shared_change.is_some(),
                "mechanism C3 report does not carry shared_change",
            ),
            (
                evidence.candidate_runs_in_verifier_process.is_some(),
                "mechanism C3 report does not carry candidate_runs_in_verifier_process",
            ),
            (
                evidence.verifier_execution.is_some(),
                "mechanism C3 report does not carry verifier_execution",
            ),
            (
                evidence.pins_verified.is_some(),
                "mechanism C3 report does not carry pins_verified",
            ),
            (
                evidence.measurement_failures.is_some(),
                "mechanism C3 report does not carry measurement_failures",
            ),
            (
                evidence.security_events.is_some(),
                "mechanism C3 report does not carry security_events",
            ),
        ];
        for (present, reason) in required_c3 {
            if !present {
                builder.insufficient(reason);
            }
        }
        match &evidence.c3_qualifiers {
            None => builder.insufficient(
                "mechanism C3 report does not carry c3_qualifiers; the standard requires the synthetic-fixture, local same-UID isolation, fixture-declared independence and no-external-attestation qualifiers",
            ),
            Some(values) if values.is_empty() => builder.violation(
                "mechanism C3 report carries an empty c3_qualifiers; a mechanism C3 must state its local-evidence qualifiers",
            ),
            Some(_) => {}
        }
    }
}

/// Check the `attestation`/signature fields a report actually carries. Local
/// integrity labels are not signatures or external attestations. Free-text
/// caveats are not mechanically adjudicated here; the audit only rejects
/// structured claims.
fn check_attestation(builder: &mut EntryBuilder, evidence: &Evidence) {
    if let Some(claim) = &evidence.signature_claim {
        builder.violation(format!(
            "report claims an external signature/attestation `{claim}`; local hashes and pins are integrity labels, not signatures"
        ));
    }
    let Some(attestation) = &evidence.attestation else {
        return;
    };
    let value = attestation.trim().to_ascii_lowercase();
    if matches!(
        value.as_str(),
        "none" | "local_process_isolation" | "local_acquisition_not_attestation"
    ) {
        return;
    }
    if [
        "sign",
        "attest",
        "third_party",
        "third-party",
        "external",
        "auditor",
        "certif",
    ]
    .iter()
    .any(|keyword| value.contains(keyword))
    {
        builder.violation(format!(
            "report claims attestation `{attestation}`; local reports may only carry documented local values such as none/local_process_isolation, and local hashes are not signatures"
        ));
    } else {
        builder.insufficient(format!(
            "report carries unrecognized attestation `{attestation}`; the audit only accepts documented local values"
        ));
    }
}

fn evaluate_c0(builder: &mut EntryBuilder, evidence: &Evidence) {
    match evidence.gate_gain {
        Some(gain) if gain > 0 => builder.violation(format!(
            "C0 requires gate_gain <= 0, found {gain}; a positive gate gain cannot be reported as C0"
        )),
        Some(_) => {}
        None => builder.insufficient(
            evidence
                .gate_gain_unknown
                .clone()
                .unwrap_or_else(|| "C0 report does not carry a gate gain field".to_string()),
        ),
    }
}

fn evaluate_c1(builder: &mut EntryBuilder, evidence: &Evidence) {
    match evidence.gate_gain {
        Some(gain) if gain <= 0 => {
            builder.violation(format!("C1 requires gate_gain > 0, found {gain}"))
        }
        Some(_) => {}
        None => builder.insufficient(evidence.gate_gain_unknown.clone().unwrap_or_else(|| {
            "report carries no gate gain field; the audit does not infer a positive gain"
                .to_string()
        })),
    }
}

fn evaluate_c2(builder: &mut EntryBuilder, evidence: &Evidence) {
    // C2 needs all C1 evidence, including a positive gate gain.
    evaluate_c1(builder, evidence);
    if evidence.anchor_measured.is_none() {
        builder.insufficient("C2 report does not carry anchor_measured");
    }
    if evidence.anchor_retained.is_none() {
        builder.insufficient("C2 report does not carry anchor_retained");
    }
    if evidence.anchor_regressions.is_none() {
        builder.insufficient("C2 report does not carry anchor_regressions");
    }
    match evidence.anchor_count {
        Some(count) if count < 5 => builder.violation(format!(
            "C2 requires at least 5 measured anchor cases, found {count}; fewer measured cases are direction-only and cap at C1"
        )),
        Some(_) => {}
        None => builder.insufficient("C2 report does not expose the measured anchor case count"),
    }
    match evidence.anchor_frozen {
        Some(false) => builder.violation(
            "C2 requires a frozen anchor set; the report says anchor_frozen=false and a synthetic/drifting anchor cannot support retention",
        ),
        Some(true) => {}
        None => builder.insufficient("C2 report does not carry anchor_frozen"),
    }
    if evidence.anchor_direction_only == Some(true) {
        builder.violation(
            "C2 cannot use a direction-only anchor set (synthetic, unfrozen or fewer than 5 cases) as retention evidence",
        );
    }
    match evidence.anchor_same_code_cases {
        Some(0) => {}
        Some(count) => builder.violation(format!(
            "C2 requires an independent anchor baseline, found {count} same-code anchor cases"
        )),
        None => builder.insufficient("C2 report does not carry anchor_same_code_cases"),
    }
    match evidence.anchor_gate_overlap {
        Some(0) => {}
        Some(overlap) => builder.violation(format!(
            "C2 requires task-level disjoint gate and anchor splits, found {overlap} overlapping task ids"
        )),
        None => builder.insufficient(
            "C2 report does not expose task-level gate/anchor case ids for an overlap check",
        ),
    }
    match evidence.independent_verifier {
        Some(true) => {}
        Some(false) => builder.violation(
            "C2 requires an independent verifier; the report says independent_verifier=false, which caps the claim at C1",
        ),
        None => builder.insufficient("C2 report does not carry independent_verifier"),
    }
    match evidence.same_source {
        Some(false) => {}
        Some(true) => builder.violation(
            "C2 requires same_source=false; verifier and candidate share a source, which caps the claim at C1",
        ),
        None => builder.insufficient("C2 report does not carry same_source"),
    }
    match evidence.budget_matched {
        Some(true) => {
            if !evidence.cost_present {
                builder.insufficient(
                    "C2 claims a matched budget but the report carries no cost axis",
                );
            }
        }
        Some(false) => builder.violation(format!(
            "C2 requires a matched budget; the report says {}",
            evidence
                .budget_note
                .as_deref()
                .unwrap_or("budget is unmatched")
        )),
        None => builder.insufficient(evidence.budget_note.clone().unwrap_or_else(|| {
            if evidence.cost_present {
                "C2 report carries a cost axis but no matched-budget status; the five-axis rule requires a matched budget"
                    .to_string()
            } else {
                "C2 report does not carry a cost/budget axis".to_string()
            }
        })),
    }
}

fn evaluate_c3(builder: &mut EntryBuilder, evidence: &Evidence) {
    // C3 is C2 plus transfer and independence. Check the C2 gate first so a
    // C3 with a broken anchor is not reported as clean.
    evaluate_c2(builder, evidence);
    if evidence.transfer_measured.is_none() {
        builder.insufficient("C3 report does not carry transfer_measured");
    }
    if evidence.transfer_gain.is_none() {
        builder.insufficient("C3 report does not carry transfer_gain");
    }
    match evidence.transfer_family_disjoint {
        Some(true) => {}
        Some(false) => {
            builder.violation("C3 requires transfer families disjoint from gate families")
        }
        None => builder.insufficient("C3 report does not carry transfer_family_disjoint"),
    }
    if evidence.shared_change.is_none() {
        builder.insufficient("C3 report does not carry shared_change");
    }
    if evidence.candidate_runs_in_verifier_process.is_none() {
        builder.insufficient("C3 report does not carry candidate_runs_in_verifier_process");
    }
    if evidence.verifier_execution.is_none() {
        builder.insufficient("C3 report does not carry verifier_execution");
    }
    if evidence.pins_verified.is_none() {
        builder.insufficient("C3 report does not carry pins_verified");
    }
    if evidence.measurement_failures.is_none() {
        builder.insufficient("C3 report does not carry measurement_failures");
    }
    if evidence.security_events.is_none() {
        builder.insufficient("C3 report does not carry security_events");
    }
}

fn is_mechanism(evidence_level: &str, scope: &str) -> bool {
    is_mechanism_level(evidence_level)
        || matches!(
            scope,
            "toy_rule_engine_demo"
                | "shared_change_claim_demo"
                | "isolated_process_claim_demo"
                | "candidate_grade_discrimination_demo"
        )
}

/// `mechanism_demo` and `synthetic_mechanism_demo` are aliases for the same
/// local mechanism tier. Reports use different spellings for the same suite
/// (isolated/shared single reports use `mechanism_demo`, summaries and ledgers
/// use `synthetic_mechanism_demo`), so comparisons normalize on the tier
/// instead of the exact string.
fn is_mechanism_level(level: &str) -> bool {
    matches!(level, "mechanism_demo" | "synthetic_mechanism_demo")
}

fn implied_scope(suite: &str, schema: &str) -> Option<&'static str> {
    match schema {
        "res0-tool-call-3" => Some("tool_call_correctness_only"),
        "res0-real-suite-2" | "res0-real-1" => Some("split_verifier_harness_smoke"),
        "res0-isolated-3" => Some("isolated_process_claim_demo"),
        "res0-shared-4" => Some("shared_change_claim_demo"),
        _ => match suite {
            "toy" => Some("toy_rule_engine_demo"),
            "real" => Some("split_verifier_harness_smoke"),
            "shared" => Some("shared_change_claim_demo"),
            "isolated" => Some("isolated_process_claim_demo"),
            "selection" => Some("candidate_grade_discrimination_demo"),
            "tool" => Some("tool_call_correctness_only"),
            _ => None,
        },
    }
}

fn implied_evidence(suite: &str, schema: &str) -> Option<&'static str> {
    match schema {
        "res0-tool-call-3" | "res0-real-suite-2" | "res0-real-1" => {
            Some("real_public_harness_smoke")
        }
        "res0-isolated-3" | "res0-shared-4" => Some("synthetic_mechanism_demo"),
        _ => match suite {
            "real" | "tool" => Some("real_public_harness_smoke"),
            "toy" | "shared" | "isolated" | "selection" => Some("synthetic_mechanism_demo"),
            _ => None,
        },
    }
}

// ---------------------------------------------------------------------------
// Entry builder
// ---------------------------------------------------------------------------

struct EntryBuilder {
    suite: String,
    claim_grade: String,
    severity: u8,
    reasons: Vec<String>,
}

impl EntryBuilder {
    fn new(suite: &str, claim_grade: &str) -> Self {
        Self {
            suite: suite.to_string(),
            claim_grade: claim_grade.to_string(),
            severity: 0,
            reasons: Vec::new(),
        }
    }

    fn clean(&mut self, reason: impl Into<String>) {
        if self.severity == 0 {
            self.reasons.push(reason.into());
        }
    }

    fn mechanism_only(&mut self, reason: impl Into<String>) {
        self.severity = self.severity.max(1);
        self.reasons.push(reason.into());
    }

    fn insufficient(&mut self, reason: impl Into<String>) {
        self.severity = self.severity.max(2);
        self.reasons.push(reason.into());
    }

    fn violation(&mut self, reason: impl Into<String>) {
        self.severity = 3;
        self.reasons.push(reason.into());
    }

    fn is_clean(&self) -> bool {
        self.severity == 0
    }

    fn has_violation(&self) -> bool {
        self.severity == 3
    }

    fn finish(self) -> AuditEntry {
        let status = match self.severity {
            0 => STATUS_CLEAN,
            1 => STATUS_MECHANISM_ONLY,
            2 => STATUS_INSUFFICIENT,
            _ => STATUS_VIOLATION,
        };
        AuditEntry {
            suite: self.suite,
            claim_grade: self.claim_grade,
            status: status.to_string(),
            reasons: self.reasons,
        }
    }
}

fn violation_entry(suite: &str, grade: &str, reason: &str) -> AuditEntry {
    AuditEntry {
        suite: suite.to_string(),
        claim_grade: grade.to_string(),
        status: STATUS_VIOLATION.to_string(),
        reasons: vec![reason.to_string()],
    }
}

// ---------------------------------------------------------------------------
// Small JSON helpers
// ---------------------------------------------------------------------------

fn get_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn get_bool(value: &Value, key: &str) -> Option<bool> {
    value.get(key).and_then(Value::as_bool)
}

fn get_i64(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn get_usize(value: &Value, key: &str) -> Option<usize> {
    let raw = get_i64(value, key)?;
    usize::try_from(raw).ok()
}

/// Read the report's matched-budget state. `budget_matched` is the direct
/// boolean form; `budget_match_status` is the BudgetContract-style enum. An
/// unrecognized status is not treated as matched.
fn budget_evidence(value: &Value) -> (Option<bool>, Option<String>) {
    if let Some(budget_matched) = get_bool(value, "budget_matched") {
        return (
            Some(budget_matched),
            Some(format!("budget_matched={budget_matched}")),
        );
    }
    if let Some(status) = get_str(value, "budget_match_status") {
        return match status {
            "matched" => (Some(true), Some("budget_match_status=matched".to_string())),
            "unmatched" => (
                Some(false),
                Some("budget_match_status=unmatched".to_string()),
            ),
            other => (
                None,
                Some(format!(
                    "budget_match_status={other} (not a matched budget)"
                )),
            ),
        };
    }
    (None, None)
}

/// A structured claim of a signature or external attestation. Local integrity
/// labels are not signatures, so their presence as a claim is a violation.
fn signature_claim(value: &Value) -> Option<String> {
    for key in [
        "signature",
        "signed_by",
        "external_attestation",
        "external_audit",
    ] {
        match value.get(key) {
            Some(Value::String(text)) if !text.trim().is_empty() => {
                return Some(format!("{key}={text}"));
            }
            Some(Value::Bool(true)) => return Some(format!("{key}=true")),
            Some(Value::Object(map)) if !map.is_empty() => return Some(format!("{key}=<object>")),
            _ => {}
        }
    }
    if let Some(attestation) = value.get("attestation")
        && !attestation.is_string()
        && !attestation.is_null()
    {
        return Some(match attestation {
            Value::Bool(true) => "attestation=true".to_string(),
            Value::Object(_) => "attestation=<object>".to_string(),
            other => format!("attestation={other}"),
        });
    }
    None
}

/// Count only measured cases for one split. Cases listed in
/// `measurement_failures` or carrying a `measurement_failure` outcome are
/// excluded: an unmeasured case is not an observation.
fn measured_anchor_count(value: &Value) -> Option<usize> {
    measured_split_count(value, "anchor")
}

fn measured_gate_count(value: &Value) -> Option<usize> {
    measured_split_count(value, "gate")
}

/// Total case count for one split in a toy `res0-demo-1` element. The toy
/// report carries `splits` as an array of per-split summaries.
fn split_total(value: &Value, split: &str) -> Option<usize> {
    let splits = value.get("splits")?.as_array()?;
    let row = splits
        .iter()
        .find(|row| get_str(row, "split") == Some(split))?;
    get_usize(row, "total")
}

fn measured_split_count(value: &Value, split: &str) -> Option<usize> {
    let cases = value.get("cases")?.as_array()?;
    let failures: Vec<&str> = value
        .get("measurement_failures")
        .and_then(Value::as_array)
        .map(|array| array.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut count = 0;
    for case in cases {
        if get_str(case, "split") != Some(split) {
            continue;
        }
        let id = get_str(case, "task_id")
            .or_else(|| get_str(case, "case_id"))
            .unwrap_or("");
        if failures.contains(&id) {
            continue;
        }
        if get_str(case, "baseline_outcome") == Some("measurement_failure")
            || get_str(case, "candidate_outcome") == Some("measurement_failure")
        {
            continue;
        }
        count += 1;
    }
    Some(count)
}

/// Number of task/case ids that appear in both the gate and anchor splits.
/// `None` when the report does not expose ids for both splits.
fn gate_anchor_overlap(value: &Value) -> Option<usize> {
    let cases = value.get("cases")?.as_array()?;
    let ids_for = |split: &str| -> Vec<&str> {
        cases
            .iter()
            .filter(|case| get_str(case, "split") == Some(split))
            .filter_map(|case| get_str(case, "task_id").or_else(|| get_str(case, "case_id")))
            .collect()
    };
    let gate = ids_for("gate");
    let anchor = ids_for("anchor");
    if gate.is_empty() || anchor.is_empty() {
        return None;
    }
    let anchor_ids: HashSet<&str> = anchor.into_iter().collect();
    Some(gate.iter().filter(|id| anchor_ids.contains(*id)).count())
}

fn get_strings(value: &Value, key: &str) -> Option<Vec<String>> {
    value.get(key).and_then(Value::as_array).map(|array| {
        array
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect()
    })
}

fn get_candidates(value: &Value) -> Option<Vec<CandidateRow>> {
    let rows = value.get("candidates")?.as_array()?;
    Some(
        rows.iter()
            .filter_map(|row| {
                Some(CandidateRow {
                    id: get_str(row, "candidate_id")?.to_string(),
                    claim_grade: get_str(row, "claim_grade")?.to_string(),
                    decision: get_str(row, "decision")?.to_string(),
                })
            })
            .collect(),
    )
}
