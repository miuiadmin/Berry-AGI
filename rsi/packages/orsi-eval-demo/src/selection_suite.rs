//! Multi-candidate grade discrimination demo: send several candidate changes
//! through the same isolated evaluator and report the grade each one earns.
//!
//! This module owns no scoring logic. Every candidate is evaluated by the
//! isolated suite; the demo layer only clones the base suite, installs the
//! candidate code as an unpinned proposal, and collects the reports in fixture
//! order. It does not rank candidates, apply a threshold, choose a best pick,
//! or generate candidates. The point is that one evaluator distinguishes a
//! correct change (C3), a gate-only change (C2), a change that silently breaks
//! the anchor (REJECT), and a change that earns nothing (C0).
//!
//! Pin boundary: the base fixture is verified against the lock file before any
//! candidate runs, so a drifted anchor manifest, baseline, verifier receipt or
//! provenance is a typed error rather than a silently accepted report. The
//! candidate digest is not in the base lock file, so every row is marked
//! `candidate_pin_scope=proposal_not_in_lock`; fixture pins remain verified.
//! This is still a `mechanism_demo`, not external attestation, a public
//! benchmark, or model-capability evidence.

use serde::{Deserialize, Serialize};

use crate::isolated_suite::{self, IsolatedSuite, IsolatedSuiteError, IsolatedSuiteReport};

/// One candidate change for the selection demo. Candidate fixtures store code
/// only, never an expected grade or decision: the grade must come from the
/// isolated evaluator.
#[derive(Debug, Clone, Deserialize)]
pub struct SelectionCandidate {
    pub id: String,
    pub description: String,
    pub code: String,
}

/// One selection row: candidate identity plus the report produced by the
/// shared isolated evaluator.
#[derive(Debug, Clone, Serialize)]
pub struct SelectionRow {
    pub candidate_id: String,
    pub description: String,
    pub report: IsolatedSuiteReport,
}

/// Evaluate every candidate with the isolated suite.
///
/// The base suite's fixture pins are checked against the lock file first; any
/// drift is returned as a typed error before a worker starts. Each candidate
/// then replaces `candidate_code` and runs as an unpinned proposal: the
/// candidate digest is reported but is not compared with the base lock's
/// `candidate_sha256`, while anchor manifest, baseline, verifier receipt and
/// provenance pins stay enforced.
pub fn run_selection(
    base_suite: &IsolatedSuite,
    candidates: &[SelectionCandidate],
) -> Result<Vec<IsolatedSuiteReport>, IsolatedSuiteError> {
    base_suite.verify_fixture_pins()?;
    candidates
        .iter()
        .map(|candidate| {
            let mut suite = base_suite.clone();
            suite.candidate_code = candidate.code.clone();
            isolated_suite::run_proposal(&suite)
        })
        .collect()
}

/// Pair each candidate with its report, preserving fixture order.
pub fn run_selection_rows(
    base_suite: &IsolatedSuite,
    candidates: &[SelectionCandidate],
) -> Result<Vec<SelectionRow>, IsolatedSuiteError> {
    Ok(run_selection(base_suite, candidates)?
        .into_iter()
        .zip(candidates)
        .map(|(report, candidate)| SelectionRow {
            candidate_id: candidate.id.clone(),
            description: candidate.description.clone(),
            report,
        })
        .collect())
}
