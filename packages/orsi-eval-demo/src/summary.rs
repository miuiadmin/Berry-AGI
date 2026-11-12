//! `--run-all` aggregation and the `res0-demo-summary-2` JSON shape.
//!
//! This module only calls the existing suite runners and copies their reported
//! claim grade, decision and case counts. It does not rescore, rank, or change
//! any suite's grade or conclusion. The optional tool suite is measured first
//! (so a tool failure does not discard in-repo work) and appended as one extra
//! row: it is `NOT_RUN` when no external BFCL data was supplied, and it reports
//! the existing `tool_suite::run` result otherwise. The summary is a demo
//! aggregate, not a public benchmark result or model-capability evidence.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::evaluator;
use crate::fixtures;
use crate::isolated_suite::{self, IsolatedSuite, IsolatedSuiteError, IsolatedSuiteReport};
use crate::model::{ClaimGrade, Decision, EvalReport};
use crate::provenance::Provenance;
use crate::real_smoke;
use crate::selection_suite::{self, SelectionCandidate, SelectionRow};
use crate::shared_suite::{self, SharedSuiteError};
use crate::tool_suite::{self, BfclDataset, Predictions, ToolSuiteError, ToolSuiteOptions};

pub const SCHEMA_VERSION: &str = "res0-demo-summary-2";
/// Suite status for a suite that ran and produced a report.
pub const STATUS_RUN: &str = "run";
/// Status for the optional tool row when no external BFCL data was supplied.
pub const STATUS_NOT_RUN: &str = "not_run";
/// Grade/decision label for a suite that did not run. `NOT_RUN` is not `C0`
/// and is not a failure: it means no measurement was attempted.
pub const NOT_RUN: &str = "NOT_RUN";

/// Top-level summary written by `--run-all --out`.
#[derive(Debug, Clone, Serialize)]
pub struct DemoSummary {
    pub schema_version: String,
    /// Seconds since the Unix epoch, or null when the clock is unavailable.
    pub generated_at_unix: Option<u64>,
    /// Local, self-reported run metadata. Not a signature or external
    /// attestation; see [`Provenance`].
    pub provenance: Provenance,
    /// Scope notes that apply to the whole summary.
    pub notes: Vec<String>,
    pub suites: Vec<SuiteSummary>,
}

/// One suite row in the summary. Toy and selection summaries also carry
/// per-candidate rows under `candidates`; suites that run a single report omit
/// the key entirely. `status` is `run` for a suite that produced a report and
/// `not_run` for the optional tool row when no external data was supplied.
/// The claim/evaluation metadata fields are optional: the tool row populates
/// them when it runs, and they are omitted for a not-run row.
#[derive(Debug, Clone, Serialize)]
pub struct SuiteSummary {
    pub name: String,
    pub status: Option<String>,
    /// Cases in the suite. For multi-candidate suites every candidate runs the
    /// same cases, so this is the per-candidate count, not the total number of
    /// case executions. For the tool suite this is the number of selected
    /// cases, or 0 when not run.
    pub case_count: usize,
    /// For a multi-candidate suite this is the strongest single candidate's
    /// grade, not a suite-wide verdict; `caveats` and `candidates` are
    /// authoritative. `NOT_RUN` means no measurement was attempted and is not
    /// `C0`.
    pub claim_grade: String,
    /// Decision of the candidate that holds `claim_grade`, not a suite-wide
    /// verdict. `NOT_RUN` means no measurement was attempted.
    pub decision: String,
    /// What the row's grade is evidence for. The tool row uses
    /// `tool_call_correctness_only`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim_scope: Option<String>,
    /// How strong the evidence is. The tool row uses
    /// `real_public_harness_smoke` when it ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_level: Option<String>,
    /// Dataset revision sidecar supplied with the tool data, if any. It is an
    /// additional label; the two dataset file hashes below identify the bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset_revision: Option<String>,
    /// SHA-256 of the BFCL questions file bytes loaded by the tool suite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions_sha256: Option<String>,
    /// SHA-256 of the BFCL possible-answer file bytes loaded by the tool suite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub possible_answer_sha256: Option<String>,
    /// SHA-256 of the exact predictions JSONL bytes scored by the tool suite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub predictions_sha256: Option<String>,
    /// Whether both dataset file hashes match the documented BFCL v3 simple
    /// pin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset_pin_verified: Option<bool>,
    /// `SHA256SUMS` sidecar status; omitted when no sidecar was present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset_sha256sums_verified: Option<bool>,
    /// Where the tool gold lives. The tool suite reports `repo_external`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gold_visibility: Option<String>,
    /// The tool suite's declared contamination status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contamination_status: Option<String>,
    /// Sorted case ids selected by the tool sample. Present only when the tool
    /// suite ran; the ledger uses the same list to derive its measurement id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_ids: Option<Vec<String>>,
    /// Per-candidate grades, present for the toy and selection suites.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidates: Option<Vec<SuiteCandidate>>,
    pub caveats: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuiteCandidate {
    pub candidate_id: String,
    pub claim_grade: String,
    pub decision: String,
}

/// Loaded external inputs for the optional tool row. The caller loads the data
/// so `--run-all` can fail with the suite's own typed errors before any other
/// suite runs.
#[derive(Debug, Clone, Copy)]
pub struct ToolRun<'a> {
    pub dataset: &'a BfclDataset,
    pub predictions: &'a Predictions,
    pub options: &'a ToolSuiteOptions,
}

/// Typed `--run-all` failures. Each variant carries the suite error unchanged;
/// no suite is silently skipped.
#[derive(Debug)]
pub enum RunAllError {
    Real(String),
    Shared(SharedSuiteError),
    Isolated(IsolatedSuiteError),
    Tool(ToolSuiteError),
    /// A candidate byte-identical to the isolated suite's base candidate got a
    /// different grade or decision in the selection run. Emitting both rows
    /// would make the summary self-contradictory, so the aggregate fails.
    Inconsistent(String),
}

impl fmt::Display for RunAllError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Real(message) => write!(formatter, "real suite: {message}"),
            Self::Shared(error) => write!(formatter, "shared suite: {error}"),
            Self::Isolated(error) => write!(formatter, "isolated/selection suite: {error}"),
            Self::Tool(error) => write!(formatter, "tool suite: {error}"),
            Self::Inconsistent(message) => write!(formatter, "consistency check: {message}"),
        }
    }
}

impl std::error::Error for RunAllError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Real(_) | Self::Inconsistent(_) => None,
            Self::Shared(error) => Some(error),
            Self::Isolated(error) => Some(error),
            Self::Tool(error) => Some(error),
        }
    }
}

/// Run every demo suite once and aggregate their reported results.
///
/// The optional tool suite is measured first so a tool failure never discards
/// completed in-repo work, but its row is always placed last. The remaining
/// order is: toy evaluator (4 candidates), real suite, shared suite, isolated
/// suite, selection suite (4 candidates). The tool row is always present:
/// `tool: Some(..)` runs the existing `tool_suite::run`, `None` emits a
/// `not_run` row without a measurement. Any suite failure aborts the summary
/// instead of producing a partial aggregate.
pub fn run_all(tool: Option<ToolRun<'_>>) -> Result<DemoSummary, RunAllError> {
    // Run the optional tool suite first so a tool data/measurement failure
    // never discards completed in-repo suite work. The row is still appended
    // last, preserving the documented summary order.
    let tool_row = tool_suite_row(tool)?;

    let tasks = fixtures::tasks();
    let baseline = fixtures::baseline_skill();
    let toy_reports: Vec<EvalReport> = fixtures::candidates()
        .iter()
        .map(|candidate| evaluator::evaluate(&baseline, candidate, &tasks))
        .collect();

    let real = real_smoke::run_suite(&fixtures::combined_suite()).map_err(RunAllError::Real)?;
    let shared = shared_suite::run(&fixtures::shared_suite()).map_err(RunAllError::Shared)?;
    let base_suite = fixtures::isolated_suite();
    let selection_candidates = fixtures::isolated_candidates();
    let isolated = isolated_suite::run(&base_suite).map_err(RunAllError::Isolated)?;
    let selection = selection_suite::run_selection_rows(&base_suite, &selection_candidates)
        .map_err(RunAllError::Isolated)?;
    check_base_candidate_consistency(&base_suite, &selection_candidates, &selection, &isolated)?;

    let toy_grade = strongest_grade(toy_reports.iter().map(|report| report.claim_grade));
    let toy_decision = strongest_decision(
        toy_reports
            .iter()
            .map(|report| (report.claim_grade, report.decision)),
    );
    let selection_grade = strongest_grade(selection.iter().map(|row| row.report.claim_grade));
    let selection_decision = strongest_decision(
        selection
            .iter()
            .map(|row| (row.report.claim_grade, row.report.decision)),
    );

    let mut suites = vec![
        suite_row(
            "toy",
            tasks.len(),
            toy_grade,
            toy_decision,
            Some(
                toy_reports
                    .iter()
                    .map(|report| SuiteCandidate {
                        candidate_id: report.candidate_id.clone(),
                        claim_grade: report.claim_grade.as_str().to_string(),
                        decision: report.decision.as_str().to_string(),
                    })
                    .collect(),
            ),
            vec![
                "synthetic/mechanism_demo: deterministic toy rule engine and four hand-written candidates; suite-level claim_grade/decision is the strongest single candidate, not a suite verdict; per-candidate grades are a discrimination demo, not model capability or a public benchmark."
                    .to_string(),
            ],
        ),
        suite_row(
            "real",
            real.cases.len(),
            real.claim_grade.as_str().to_string(),
            real.decision.as_str().to_string(),
            None,
            vec![
                "real C1: split/verifier harness smoke only; the anchor baseline is same-code, candidates are per-case canonical solutions, and the verifier is same-source; not model capability."
                    .to_string(),
            ],
        ),
        suite_row(
            "shared",
            shared.cases.len(),
            shared.claim_grade.as_str().to_string(),
            shared.decision.as_str().to_string(),
            None,
            vec![
                "shared C1: synthetic shared-change fixture; candidate code runs in the verifier interpreter, so the claim is capped at C1 despite passing gate/anchor/transfer counts."
                    .to_string(),
            ],
        ),
        suite_row(
            "isolated",
            isolated.cases.len(),
            isolated.claim_grade.as_str().to_string(),
            isolated.decision.as_str().to_string(),
            None,
            vec![
                "isolated C3 mechanism: synthetic fixture, local same-UID process isolation (not an OS sandbox or external attestation), and direction-only anchor retention; this is a mechanism_demo."
                    .to_string(),
            ],
        ),
        suite_row(
            "selection",
            selection
                .first()
                .map(|row| row.report.cases.len())
                .unwrap_or(0),
            selection_grade,
            selection_decision,
            Some(
                selection
                    .iter()
                    .map(|row| SuiteCandidate {
                        candidate_id: row.candidate_id.clone(),
                        claim_grade: row.report.claim_grade.as_str().to_string(),
                        decision: row.report.decision.as_str().to_string(),
                    })
                    .collect(),
            ),
            vec![
                "suite-level claim_grade/decision is the strongest single candidate (good), not a suite verdict: the candidates include harmful REJECT and placebo C0. Selection does no ranking, threshold, best-pick, or candidate generation; it only shows one isolated evaluator grading four hand-written candidates, and isolated C3 remains a mechanism_demo."
                    .to_string(),
            ],
        ),
    ];
    suites.push(tool_row);

    Ok(DemoSummary {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at_unix: generated_at_unix(),
        provenance: Provenance::collect(),
        notes: vec![
            "This summary aggregates the RES-0 demo suites. It is not a public benchmark, a model-capability claim, or selection-policy evidence."
                .to_string(),
            "Per-suite caveats are authoritative: the toy, shared, isolated and selection suites use synthetic fixtures and hand-written candidates."
                .to_string(),
            "The tool row is always present. status=not_run with claim_grade=NOT_RUN and decision=NOT_RUN means no external BFCL data was supplied: NOT_RUN is not C0 and is not a failure, and no tool ledger record is written."
                .to_string(),
            "Tool C1/C0 is single-turn tool-call correctness only (derived expected-call match), not BFCL accuracy, Agent/model capability, or RSI evidence; anchor/transfer are NOT_RUN by construction."
                .to_string(),
            "provenance is self-reported local metadata, not a signature or external attestation: build_commit may be unknown or an unverified build-time declaration, fixture_digest is a drift check over embedded fixture bytes (not a supply-chain pin), and python_version is null when the local probe fails."
                .to_string(),
        ],
        suites,
    })
}

fn suite_row(
    name: &str,
    case_count: usize,
    claim_grade: String,
    decision: String,
    candidates: Option<Vec<SuiteCandidate>>,
    caveats: Vec<String>,
) -> SuiteSummary {
    SuiteSummary {
        name: name.to_string(),
        status: Some(STATUS_RUN.to_string()),
        case_count,
        claim_grade,
        decision,
        claim_scope: Some(crate::ledger::claim_scope_for_suite(name).to_string()),
        evidence_level: Some(crate::ledger::evidence_level_for_suite(name).to_string()),
        dataset_revision: None,
        questions_sha256: None,
        possible_answer_sha256: None,
        predictions_sha256: None,
        dataset_pin_verified: None,
        dataset_sha256sums_verified: None,
        gold_visibility: None,
        contamination_status: None,
        selected_ids: None,
        candidates,
        caveats,
    }
}

fn tool_suite_row(tool: Option<ToolRun<'_>>) -> Result<SuiteSummary, RunAllError> {
    let Some(tool) = tool else {
        return Ok(SuiteSummary {
            name: "tool".to_string(),
            status: Some(STATUS_NOT_RUN.to_string()),
            case_count: 0,
            claim_grade: NOT_RUN.to_string(),
            decision: NOT_RUN.to_string(),
            claim_scope: None,
            evidence_level: None,
            dataset_revision: None,
            questions_sha256: None,
            possible_answer_sha256: None,
            predictions_sha256: None,
            dataset_pin_verified: None,
            dataset_sha256sums_verified: None,
            gold_visibility: None,
            contamination_status: None,
            selected_ids: None,
            candidates: None,
            caveats: vec![
                "tool NOT_RUN: no --bfcl-data/--tool-predictions were supplied, so the external BFCL tool-call suite did not run. NOT_RUN is not C0, not a failure, and not evidence about an Agent, model, or RSI; no tool ledger record is written."
                    .to_string(),
            ],
        });
    };

    let report =
        tool_suite::run(tool.dataset, tool.predictions, tool.options).map_err(RunAllError::Tool)?;
    let mut selected_ids = report.sample.ids.clone();
    selected_ids.sort();
    Ok(SuiteSummary {
        name: "tool".to_string(),
        status: Some(STATUS_RUN.to_string()),
        case_count: report.sample.selected,
        claim_grade: report.claim_grade.as_str().to_string(),
        decision: report.decision.as_str().to_string(),
        claim_scope: Some(tool_suite::CLAIM_SCOPE.to_string()),
        evidence_level: Some(tool_suite::EVIDENCE_LEVEL.to_string()),
        dataset_revision: report.dataset.revision.clone(),
        questions_sha256: Some(report.dataset.questions_sha256.clone()),
        possible_answer_sha256: Some(report.dataset.possible_answer_sha256.clone()),
        predictions_sha256: Some(report.predictions_sha256.clone()),
        dataset_pin_verified: Some(report.dataset.pin_verified),
        dataset_sha256sums_verified: report.dataset.sha256sums_verified,
        gold_visibility: Some(report.gold_visibility.clone()),
        contamination_status: Some(report.contamination_status.clone()),
        selected_ids: Some(selected_ids),
        candidates: None,
        caveats: vec![format!(
            "tool C1/C0 is single-turn tool-call correctness only (category {}, matching_scope {}, verifier {}, derived expected-call match, not the official BFCL AST checker or BFCL accuracy); anchor/transfer NOT_RUN; gold_visibility={}, contamination_status={}, dataset pin_verified={}; not Agent/model capability or RSI evidence.",
            report.category,
            report.matching_scope,
            report.verifier,
            report.gold_visibility,
            report.contamination_status,
            report.dataset.pin_verified
        )],
    })
}

/// The selection suite re-evaluates a candidate whose code is byte-identical to
/// the isolated suite's base candidate. If the two runs disagree (for example,
/// after a transient worker failure), the summary would carry contradictory
/// rows; fail instead of writing it.
fn check_base_candidate_consistency(
    base_suite: &IsolatedSuite,
    candidates: &[SelectionCandidate],
    selection: &[SelectionRow],
    isolated: &IsolatedSuiteReport,
) -> Result<(), RunAllError> {
    for candidate in candidates {
        if candidate.code != base_suite.candidate_code {
            continue;
        }
        let Some(row) = selection
            .iter()
            .find(|row| row.candidate_id == candidate.id)
        else {
            continue;
        };
        if row.report.claim_grade != isolated.claim_grade
            || row.report.decision != isolated.decision
        {
            return Err(RunAllError::Inconsistent(format!(
                "candidate {} is byte-identical to the isolated suite's base candidate but reported {}/{} in selection and {}/{} in isolated; refusing to emit a contradictory summary",
                candidate.id,
                row.report.claim_grade.as_str(),
                row.report.decision.as_str(),
                isolated.claim_grade.as_str(),
                isolated.decision.as_str(),
            )));
        }
    }
    Ok(())
}

fn generated_at_unix() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}

fn grade_rank(grade: ClaimGrade) -> u8 {
    match grade {
        ClaimGrade::C4 => 6,
        ClaimGrade::C3 => 5,
        ClaimGrade::C2 => 4,
        ClaimGrade::C1 => 3,
        ClaimGrade::C0 => 2,
        ClaimGrade::Reject => 1,
        ClaimGrade::Unscored => 0,
    }
}

/// Suite-level label for a multi-candidate demo: the strongest grade any
/// candidate earned. The per-candidate rows remain authoritative. The ledger
/// uses the same rule so a toy/selection record matches the summary.
pub fn strongest_grade(grades: impl Iterator<Item = ClaimGrade>) -> String {
    grades
        .max_by_key(|grade| grade_rank(*grade))
        .unwrap_or(ClaimGrade::Unscored)
        .as_str()
        .to_string()
}

pub fn strongest_decision(rows: impl Iterator<Item = (ClaimGrade, Decision)>) -> String {
    rows.max_by_key(|(grade, _)| grade_rank(*grade))
        .map(|(_, decision)| decision.as_str().to_string())
        .unwrap_or_else(|| Decision::Unscored.as_str().to_string())
}
