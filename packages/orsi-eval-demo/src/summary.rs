//! `--run-all` aggregation and the `res0-demo-summary-1` JSON shape.
//!
//! This module only calls the existing suite runners and copies their reported
//! claim grade, decision and case counts. It does not rescore, rank, or change
//! any suite's grade or conclusion. The summary is a demo aggregate, not a
//! public benchmark result or model-capability evidence.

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

pub const SCHEMA_VERSION: &str = "res0-demo-summary-1";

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
/// the key entirely.
#[derive(Debug, Clone, Serialize)]
pub struct SuiteSummary {
    pub name: String,
    /// Cases in the suite. For multi-candidate suites every candidate runs the
    /// same cases, so this is the per-candidate count, not the total number of
    /// case executions.
    pub case_count: usize,
    /// For a multi-candidate suite this is the strongest single candidate's
    /// grade, not a suite-wide verdict; `caveats` and `candidates` are
    /// authoritative.
    pub claim_grade: String,
    /// Decision of the candidate that holds `claim_grade`, not a suite-wide
    /// verdict.
    pub decision: String,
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

/// Typed `--run-all` failures. Each variant carries the suite error unchanged;
/// no suite is silently skipped.
#[derive(Debug)]
pub enum RunAllError {
    Real(String),
    Shared(SharedSuiteError),
    Isolated(IsolatedSuiteError),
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
        }
    }
}

/// Run every demo suite once and aggregate their reported results.
///
/// Order: toy evaluator (4 candidates), real suite, shared suite, isolated
/// suite, selection suite (4 candidates). Any suite failure aborts the summary
/// instead of producing a partial aggregate.
pub fn run_all() -> Result<DemoSummary, RunAllError> {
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

    let suites = vec![
        SuiteSummary {
            name: "toy".to_string(),
            case_count: tasks.len(),
            claim_grade: toy_grade.clone(),
            decision: toy_decision,
            candidates: Some(
                toy_reports
                    .iter()
                    .map(|report| SuiteCandidate {
                        candidate_id: report.candidate_id.clone(),
                        claim_grade: report.claim_grade.as_str().to_string(),
                        decision: report.decision.as_str().to_string(),
                    })
                    .collect(),
            ),
            caveats: vec![
                "synthetic/mechanism_demo: deterministic toy rule engine and four hand-written candidates; suite-level claim_grade/decision is the strongest single candidate, not a suite verdict; per-candidate grades are a discrimination demo, not model capability or a public benchmark."
                    .to_string(),
            ],
        },
        SuiteSummary {
            name: "real".to_string(),
            case_count: real.cases.len(),
            claim_grade: real.claim_grade.as_str().to_string(),
            decision: real.decision.as_str().to_string(),
            candidates: None,
            caveats: vec![
                "real C1: split/verifier harness smoke only; the anchor baseline is same-code, candidates are per-case canonical solutions, and the verifier is same-source; not model capability."
                    .to_string(),
            ],
        },
        SuiteSummary {
            name: "shared".to_string(),
            case_count: shared.cases.len(),
            claim_grade: shared.claim_grade.as_str().to_string(),
            decision: shared.decision.as_str().to_string(),
            candidates: None,
            caveats: vec![
                "shared C1: synthetic shared-change fixture; candidate code runs in the verifier interpreter, so the claim is capped at C1 despite passing gate/anchor/transfer counts."
                    .to_string(),
            ],
        },
        SuiteSummary {
            name: "isolated".to_string(),
            case_count: isolated.cases.len(),
            claim_grade: isolated.claim_grade.as_str().to_string(),
            decision: isolated.decision.as_str().to_string(),
            candidates: None,
            caveats: vec![
                "isolated C3 mechanism: synthetic fixture, local same-UID process isolation (not an OS sandbox or external attestation), and direction-only anchor retention; this is a mechanism_demo."
                    .to_string(),
            ],
        },
        SuiteSummary {
            name: "selection".to_string(),
            case_count: selection
                .first()
                .map(|row| row.report.cases.len())
                .unwrap_or(0),
            claim_grade: selection_grade,
            decision: selection_decision,
            candidates: Some(
                selection
                    .iter()
                    .map(|row| SuiteCandidate {
                        candidate_id: row.candidate_id.clone(),
                        claim_grade: row.report.claim_grade.as_str().to_string(),
                        decision: row.report.decision.as_str().to_string(),
                    })
                    .collect(),
            ),
            caveats: vec![
                "suite-level claim_grade/decision is the strongest single candidate (good), not a suite verdict: the candidates include harmful REJECT and placebo C0. Selection does no ranking, threshold, best-pick, or candidate generation; it only shows one isolated evaluator grading four hand-written candidates, and isolated C3 remains a mechanism_demo."
                    .to_string(),
            ],
        },
    ];

    Ok(DemoSummary {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at_unix: generated_at_unix(),
        provenance: Provenance::collect(),
        notes: vec![
            "This summary aggregates the RES-0 demo suites. It is not a public benchmark, a model-capability claim, or selection-policy evidence."
                .to_string(),
            "Per-suite caveats are authoritative: the toy, shared, isolated and selection suites use synthetic fixtures and hand-written candidates."
                .to_string(),
            "provenance is self-reported local metadata, not a signature or external attestation: build_commit may be unknown or an unverified build-time declaration, fixture_digest is a drift check over embedded fixture bytes (not a supply-chain pin), and python_version is null when the local probe fails."
                .to_string(),
        ],
        suites,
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
