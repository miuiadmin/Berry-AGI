//! Synthetic shared-change suite: one candidate code change spans gate, anchor
//! and transfer splits.
//!
//! This is the C3 mechanism demo that the real suites cannot provide: the same
//! `candidate_code` is executed in every split, the anchor split runs
//! `baseline_code` as its baseline (so anchor retention is measured against a
//! distinct baseline, not the candidate itself), and the verifier is a
//! fixture-owned unittest file that does not come from candidate code.
//!
//! The fixture is synthetic. It demonstrates the C3 reporting mechanism; it is
//! not a public benchmark result and not model-capability evidence. Provenance
//! and independence flags are fixture-declared, not externally attested.
//!
//! Tests run in a temporary directory. Each case gets its own `baseline/`,
//! `candidate/` and `verifier/` directories: the module under test goes into
//! the candidate directory, the unittest file goes into the verifier
//! directory, and the verifier file is made read-only (`0444`, directory
//! `0555`). Python runs from the module directory as `python3 -s -B -m
//! unittest discover -s <verifier dir> -p <case_id>_test.py`, with
//! `PYTHONPATH` pointing at the module directory. The candidate's working
//! directory therefore does not contain the verifier source. Isolated mode
//! (`-I`) is not used because it drops the working directory from `sys.path`
//! and breaks the local module import.
//!
//! The limits are deliberate and are reported as such:
//!
//! - The anchor manifest is a fixture-drift check. The expected digest lives
//!   in a separate lock file, but a coordinated edit of both the fixture and
//!   the lock file is not prevented, and neither file is external attestation.
//! - The read-only verifier guard is a same-UID file-mode mechanism. It stops
//!   an ordinary `open(..., "w")` or `unlink`, but the candidate runs under the
//!   same UID and can `chmod` the file and directory back. The harness re-reads
//!   the verifier bytes and mode after every run and records a security event
//!   if they changed, which detects but does not prevent a chmod bypass.
//! - Candidate code is imported by the unittest process. It can monkeypatch
//!   `unittest` assertions or print a fake `Ran N tests ... OK` summary before
//!   calling `os._exit(0)`. That is why the shared suite caps its claim at C1;
//!   it does not award C2/C3 while the candidate shares the verifier
//!   interpreter.
//!
//! These are local mechanisms, not OS sandboxes or external attestation.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::{ClaimGrade, Decision, Split, SplitSummary};
use crate::real_smoke::{CaseOutcome, RunResult, SuiteCost, run_result};

static RUN_SEQ: AtomicUsize = AtomicUsize::new(0);

/// Typed shared-suite failures. A bad or missing anchor manifest aborts before
/// any case runs; it is not a measurement failure and must not produce a
/// report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedSuiteError {
    AnchorManifestMissing,
    AnchorManifestMismatch { declared: String, computed: String },
    Io(String),
}

impl fmt::Display for SharedSuiteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnchorManifestMissing => write!(
                formatter,
                "anchor manifest is missing; refusing to evaluate the shared suite"
            ),
            Self::AnchorManifestMismatch { declared, computed } => write!(
                formatter,
                "anchor manifest mismatch: declared {declared}, computed {computed}; refusing to evaluate the shared suite"
            ),
            Self::Io(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for SharedSuiteError {}

/// Fail-closed default for provenance flags: an omitted flag means the less
/// generous reading.
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct SharedSuite {
    pub source: String,
    pub license: String,
    pub module: String,
    #[serde(default)]
    pub notes: String,
    /// Verifier provenance. C3 requires a non-empty verifier string and
    /// `independent_verifier = true`.
    #[serde(default)]
    pub verifier: String,
    #[serde(default)]
    pub independent_verifier: bool,
    /// True when the verifier and candidate share a source. Fail-closed: an
    /// omitted field defaults to true, so only an explicit `false` can support
    /// C3.
    #[serde(default = "default_true")]
    pub same_source: bool,
    /// True only when the same candidate change is evaluated on every split.
    #[serde(default)]
    pub shared_change: bool,
    /// True when the anchor set was frozen before the candidate was written.
    /// Synthetic fixtures leave this false, which makes retention direction-only.
    #[serde(default)]
    pub anchor_frozen: bool,
    /// Expected digests pinned in a separate lock file. A missing pin is
    /// fail-closed: the run is capped at C1. The lock file is a fixture-drift
    /// artifact, not external attestation.
    #[serde(default)]
    pub pins: Option<SharedSuitePins>,
    pub baseline_code: String,
    pub candidate_code: String,
    pub cases: Vec<SharedSuiteCase>,
}

/// Expected digests pinned outside the fixture data. Keeping them in a separate
/// lock file makes an edit of `shared_suite.json` visible as a digest mismatch
/// instead of a self-consistent fixture declaration. It does not stop a
/// coordinated edit of both files, and it is not external attestation.
#[derive(Debug, Clone, Deserialize)]
pub struct SharedSuitePins {
    pub anchor_manifest_sha256: String,
    pub verifier_receipt_sha256: String,
    pub baseline_sha256: String,
    pub candidate_sha256: String,
}

impl SharedSuite {
    /// Recompute all pinned digests and store them on the in-memory suite.
    /// Tests that intentionally mutate fixture content must call this before
    /// running; an edited fixture without a refreshed pin is an integrity
    /// failure, not a silently accepted new claim.
    pub fn refresh_pins(&mut self) {
        self.pins = Some(SharedSuitePins {
            anchor_manifest_sha256: anchor_manifest_sha256(self),
            verifier_receipt_sha256: verifier_receipt(self).unwrap_or_default(),
            baseline_sha256: sha256_hex(&self.baseline_code),
            candidate_sha256: sha256_hex(&self.candidate_code),
        });
    }

    /// Verify the pinned anchor manifest against the anchor cases in this
    /// suite, returning the recomputed digest on success.
    pub fn verify_anchor_manifest(&self) -> Result<String, SharedSuiteError> {
        let computed = anchor_manifest_sha256(self);
        match self
            .pins
            .as_ref()
            .map(|pins| pins.anchor_manifest_sha256.as_str())
        {
            None => Err(SharedSuiteError::AnchorManifestMissing),
            Some(declared) if declared != computed => {
                Err(SharedSuiteError::AnchorManifestMismatch {
                    declared: declared.to_string(),
                    computed,
                })
            }
            Some(_) => Ok(computed),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SharedSuiteCase {
    pub case_id: String,
    pub split: Split,
    /// Task family. C3 requires the transfer family set to be disjoint from the
    /// gate family set.
    pub family: String,
    /// Full standalone unittest file (`import unittest` + module import +
    /// test class). It must not depend on candidate-authored code.
    pub test: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharedCaseResult {
    pub case_id: String,
    pub split: Split,
    pub family: String,
    pub baseline_passed: bool,
    pub candidate_passed: bool,
    pub baseline_exit: Option<i32>,
    pub candidate_exit: Option<i32>,
    pub baseline_outcome: CaseOutcome,
    pub candidate_outcome: CaseOutcome,
    pub baseline_stdout: String,
    pub candidate_stdout: String,
    pub baseline_stderr: String,
    pub candidate_stderr: String,
    /// True when `baseline_code` and `candidate_code` are identical, so the
    /// comparison cannot establish retention.
    pub same_code_baseline: bool,
    /// True only for an anchor case whose baseline passed and candidate failed.
    pub anchor_regression: bool,
}

impl SharedCaseResult {
    pub fn is_measurement_failure(&self) -> bool {
        self.baseline_outcome == CaseOutcome::MeasurementFailure
            || self.candidate_outcome == CaseOutcome::MeasurementFailure
    }
}

/// Attribution axis in the flat demo schema (production uses the nested M2
/// EvalReport shape).
#[derive(Debug, Clone, Serialize)]
pub struct SharedAttributionReport {
    pub single_change: bool,
    pub confounders: Vec<String>,
    pub deviations: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharedSuiteReport {
    pub schema_version: String,
    pub source: String,
    pub license: String,
    pub module: String,
    pub verifier: String,
    pub independent_verifier: bool,
    pub same_source: bool,
    pub shared_change: bool,
    /// Fixture-declared provenance; independence flags are not attested.
    pub provenance: String,
    /// `none`: nothing in this run is externally attested. The demo has no
    /// external signer or reviewer artifact.
    pub attestation: String,
    /// `mechanism_demo`: the run demonstrates report mechanics, not a public
    /// benchmark claim or model-capability evidence.
    pub evidence_level: String,
    pub baseline_digest: Option<String>,
    pub candidate_digest: Option<String>,
    /// SHA-256 of a length-prefixed canonical serialization of
    /// `(case_id, split, family, test)` in fixture order.
    pub verifier_receipt: Option<String>,
    /// Recomputable lock-file pins for baseline, candidate, verifier receipt and
    /// anchor manifest. A missing or mismatched pin caps the claim at C1.
    pub pins_verified: bool,
    pub pin_failures: Vec<String>,
    /// Recomputed anchor manifest digest. The value is compared with the
    /// separate lock file at run time; a mismatch aborts before a report
    /// exists, so emitted reports carry `matches_fixture = true`.
    pub anchor_manifest_sha256: Option<String>,
    pub anchor_manifest_matches_fixture: bool,
    /// Always `fixture_drift_check_only`: the lock file is not external
    /// attestation and a coordinated fixture+lock edit is not prevented.
    pub anchor_manifest_scope: String,
    /// True when the read-only file/directory modes were applied, read back,
    /// passed an effective same-UID write/delete probe, and the verifier bytes
    /// and mode were unchanged after both runs. This is a same-UID guard, not a
    /// tamper boundary.
    pub verifier_readonly_guard: bool,
    /// How the read-only guard is enforced for this run.
    pub verifier_readonly_guard_method: String,
    /// Per-case guard failures, empty when the guard held.
    pub verifier_readonly_guard_failures: Vec<String>,
    /// Where candidate code executes. Always `same_process_same_uid`: the
    /// unittest process imports the module under test.
    pub verifier_execution: String,
    /// True because candidate code is imported by the verifier interpreter and
    /// can monkeypatch unittest or forge the result summary.
    pub candidate_runs_in_verifier_process: bool,
    /// Scope qualifier for the read-only guard.
    pub verifier_isolation_scope: String,
    /// Detected boundary crossings (verifier bytes or modes changed during a
    /// run, or the effective write/delete probe succeeded).
    pub security_events: Vec<String>,
    /// Machine-readable reasons the run did not earn C2/C3.
    pub c3_blockers: Vec<String>,
    /// Machine-readable qualifiers that remain true even when C3 is earned
    /// (for example a synthetic direction-only anchor set).
    pub c3_qualifiers: Vec<String>,
    pub splits: Vec<SplitSummary>,
    pub gate_gain: i32,
    /// Null for deterministic runs: there is no sampling distribution to
    /// interval-estimate.
    pub gain_ci: Option<[f64; 2]>,
    pub gate_families: Vec<String>,
    pub anchor_measured: bool,
    pub anchor_frozen: bool,
    /// True when the anchor set is synthetic (not a frozen hold-out) or has
    /// fewer than five cases, so retention is direction-only.
    pub anchor_direction_only: bool,
    pub anchor_same_code_cases: usize,
    pub anchor_baseline_failures: Vec<String>,
    pub anchor_regressions: Vec<String>,
    pub anchor_retained: bool,
    pub transfer_gain: i32,
    pub transfer_measured: bool,
    pub transfer_families: Vec<String>,
    pub transfer_family_disjoint: bool,
    /// Case ids excluded from gain denominators because unittest did not run.
    pub measurement_failures: Vec<String>,
    pub attribution: SharedAttributionReport,
    pub cost: SuiteCost,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub scope: String,
    /// Fixture-authored notes, kept separate and unverified.
    pub fixture_notes: String,
    pub cases: Vec<SharedCaseResult>,
}

/// Test-only switches. Production callers use [`run`], which keeps both
/// switches off. The forced failure exists so the C1 cap for an unavailable
/// read-only guard is covered by an automated test without relying on a
/// privileged or mode-ignoring filesystem.
#[derive(Debug, Clone, Copy, Default)]
pub struct SharedSuiteOptions {
    pub force_readonly_guard_failure: bool,
}

pub fn run(suite: &SharedSuite) -> Result<SharedSuiteReport, SharedSuiteError> {
    run_with_options(suite, SharedSuiteOptions::default())
}

pub fn run_with_options(
    suite: &SharedSuite,
    options: SharedSuiteOptions,
) -> Result<SharedSuiteReport, SharedSuiteError> {
    // Fail fast: a missing or stale anchor manifest means the anchor set is not
    // the one the lock file pinned, so no case may be evaluated.
    let anchor_manifest_digest = suite.verify_anchor_manifest()?;
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orsi-eval-shared-{}-{seq}", std::process::id()));
    force_remove_dir_all(&dir);
    fs::create_dir_all(&dir)
        .map_err(|error| SharedSuiteError::Io(format!("create temp dir: {error}")))?;

    let result = run_in_dir(suite, &dir, anchor_manifest_digest, options);
    force_remove_dir_all(&dir);
    result
}

fn run_in_dir(
    suite: &SharedSuite,
    dir: &Path,
    anchor_manifest_digest: String,
    options: SharedSuiteOptions,
) -> Result<SharedSuiteReport, SharedSuiteError> {
    let started = Instant::now();
    let same_code_baseline = suite.baseline_code == suite.candidate_code;
    let mut cases = Vec::with_capacity(suite.cases.len());
    let mut readonly_guard_failures = Vec::new();
    let mut security_events = Vec::new();
    for (index, case) in suite.cases.iter().enumerate() {
        let prepared = prepare_case(
            dir,
            index,
            &suite.module,
            &suite.baseline_code,
            &suite.candidate_code,
            case,
            options,
        )?;
        if !prepared.readonly_guard_ok {
            readonly_guard_failures.push(prepared.readonly_guard_detail.clone());
            if prepared.effective_probe_bypass {
                security_events.push(prepared.readonly_guard_detail.clone());
            }
        }
        let baseline = run_prepared(&prepared, CaseRole::Baseline)?;
        if let Err(detail) = verify_verifier_integrity(&prepared) {
            let event = format!("{} after baseline run: {detail}", case.case_id);
            readonly_guard_failures.push(event.clone());
            security_events.push(event);
        }
        let candidate = run_prepared(&prepared, CaseRole::Candidate)?;
        if let Err(detail) = verify_verifier_integrity(&prepared) {
            let event = format!("{} after candidate run: {detail}", case.case_id);
            readonly_guard_failures.push(event.clone());
            security_events.push(event);
        }
        prepared.restore_permissions();
        cases.push(SharedCaseResult {
            case_id: case.case_id.clone(),
            split: case.split,
            family: case.family.clone(),
            baseline_passed: baseline.outcome == CaseOutcome::Passed,
            candidate_passed: candidate.outcome == CaseOutcome::Passed,
            baseline_exit: baseline.exit_code,
            candidate_exit: candidate.exit_code,
            baseline_outcome: baseline.outcome,
            candidate_outcome: candidate.outcome,
            baseline_stdout: baseline.stdout,
            candidate_stdout: candidate.stdout,
            baseline_stderr: baseline.stderr,
            candidate_stderr: candidate.stderr,
            same_code_baseline,
            anchor_regression: is_anchor_regression(
                case.split,
                baseline.outcome,
                candidate.outcome,
            ),
        });
    }

    let verifier_readonly_guard = readonly_guard_failures.is_empty();
    let verifier_readonly_guard_method = "per-case baseline/candidate/verifier directories; verifier file mode 0444 and verifier dir mode 0555 with mode readback and an effective same-UID write/delete probe; verifier bytes and modes re-checked after every run; python3 -s -B -m unittest discover runs from the module dir with the verifier dir as the discovery start (no -I)".to_string();

    // Measurement failures (unittest never ran) are NOT_RUN, not FAIL: they are
    // excluded from split totals and gain denominators, and they cap the claim.
    let measured: Vec<&SharedCaseResult> = cases
        .iter()
        .filter(|case| !case.is_measurement_failure())
        .collect();

    let splits: Vec<SplitSummary> = Split::ALL
        .iter()
        .map(|&split| {
            let mut baseline_passed = 0;
            let mut candidate_passed = 0;
            let mut total = 0;
            for case in measured.iter().filter(|case| case.split == split) {
                total += 1;
                if case.baseline_passed {
                    baseline_passed += 1;
                }
                if case.candidate_passed {
                    candidate_passed += 1;
                }
            }
            SplitSummary {
                split,
                baseline_passed,
                candidate_passed,
                total,
            }
        })
        .collect();

    let gate = split_summary(&splits, Split::Gate);
    let anchor = split_summary(&splits, Split::Anchor);
    let transfer = split_summary(&splits, Split::Transfer);
    let gate_gain = gate.candidate_passed as i32 - gate.baseline_passed as i32;
    let transfer_gain = transfer.candidate_passed as i32 - transfer.baseline_passed as i32;
    let transfer_measured = transfer.total > 0;

    let gate_families = case_families(suite, Split::Gate);
    let transfer_families = case_families(suite, Split::Transfer);
    let transfer_family_disjoint = !transfer_families.is_empty()
        && transfer_families
            .iter()
            .all(|family| !gate_families.contains(family));

    let anchor_declared = suite
        .cases
        .iter()
        .filter(|case| case.split == Split::Anchor)
        .count();
    let anchor_same_code_cases = measured
        .iter()
        .filter(|case| case.split == Split::Anchor && case.same_code_baseline)
        .count();
    let anchor_baseline_failures: Vec<String> = cases
        .iter()
        .filter(|case| case.split == Split::Anchor && !case.baseline_passed)
        .map(|case| case.case_id.clone())
        .collect();

    let baseline_digest = content_digest(&suite.baseline_code);
    let candidate_digest = content_digest(&suite.candidate_code);
    let verifier_receipt = verifier_receipt(suite);

    // Lock-file pins are compared with the digests recomputed from the fixture
    // data. A missing pin is fail-closed. This catches an uncoordinated fixture
    // edit but not an edit of both the fixture and the lock file.
    let mut pin_failures = Vec::new();
    match &suite.pins {
        Some(pins) => {
            if baseline_digest.as_deref() != Some(pins.baseline_sha256.as_str()) {
                pin_failures.push("baseline digest does not match the lock file".to_string());
            }
            if candidate_digest.as_deref() != Some(pins.candidate_sha256.as_str()) {
                pin_failures.push("candidate digest does not match the lock file".to_string());
            }
            if verifier_receipt.as_deref() != Some(pins.verifier_receipt_sha256.as_str()) {
                pin_failures.push("verifier receipt does not match the lock file".to_string());
            }
        }
        None => pin_failures.push("no lock-file pins declared".to_string()),
    }
    let pins_verified = pin_failures.is_empty();

    let anchor_manifest_matches_fixture = true;
    let anchor_measured = pins_verified
        && anchor_manifest_matches_fixture
        && anchor_declared > 0
        && anchor.total == anchor_declared
        && anchor_same_code_cases == 0
        && anchor_baseline_failures.is_empty();
    let anchor_frozen = suite.anchor_frozen;
    let anchor_direction_only = anchor_declared > 0 && (!anchor_frozen || anchor_declared < 5);
    let anchor_regressions: Vec<String> = cases
        .iter()
        .filter(|case| case.anchor_regression)
        .map(|case| case.case_id.clone())
        .collect();
    let anchor_retained = anchor_measured && anchor_regressions.is_empty();

    let measurement_failures: Vec<String> = cases
        .iter()
        .filter(|case| case.is_measurement_failure())
        .map(|case| case.case_id.clone())
        .collect();

    let independent_verifier = suite.independent_verifier && !suite.verifier.trim().is_empty();
    let same_source = suite.same_source;
    let shared_change = suite.shared_change && !suite.candidate_code.trim().is_empty();
    let integrity = baseline_digest.is_some()
        && candidate_digest.is_some()
        && verifier_receipt.is_some()
        && pins_verified;

    // There is no process, UID, or OS sandbox between the candidate module and
    // the unittest assertions: candidate code is imported by the verifier
    // interpreter and can monkeypatch unittest or print a fake summary. Keep
    // this false until candidate code runs in an isolated runner whose result
    // channel the verifier alone can write.
    let verifier_execution_isolated = false;

    let mut c3_blockers = Vec::new();
    if gate_gain <= 0 {
        c3_blockers.push("gate gain is not positive".to_string());
    }
    // The candidate module is imported by the verifier interpreter, so
    // assertions and the result summary are candidate-writable. Keep this
    // blocker until candidate code runs in an isolated runner whose result
    // channel the verifier alone can write.
    if !verifier_execution_isolated {
        c3_blockers.push(
            "candidate code executes in the verifier interpreter (same process, same UID); unittest assertions and the result summary are candidate-writable"
                .to_string(),
        );
    }
    if anchor_declared == 0 {
        c3_blockers.push("anchor split is missing".to_string());
    } else if !anchor_measured {
        c3_blockers.push(
            "anchor retention was not measured: lock pins missing or stale, anchor case missing, same-code baseline, or a baseline failure"
                .to_string(),
        );
    }
    if !anchor_regressions.is_empty() {
        c3_blockers.push(format!(
            "anchor regressions: {}",
            anchor_regressions.join(", ")
        ));
    }
    if !transfer_measured {
        c3_blockers.push("transfer split is missing".to_string());
    } else if transfer_gain <= 0 {
        c3_blockers.push("transfer gain is not positive".to_string());
    }
    if transfer_measured && !transfer_family_disjoint {
        c3_blockers.push(format!(
            "transfer families overlap gate families: {}",
            transfer_families.join(", ")
        ));
    }
    if !shared_change {
        c3_blockers.push("candidate change is not shared across splits".to_string());
    }
    if same_source {
        c3_blockers.push("verifier and candidate share a source".to_string());
    }
    if !independent_verifier {
        c3_blockers.push("verifier is not declared independent".to_string());
    }
    if !verifier_readonly_guard {
        c3_blockers.push("verifier read-only guard did not hold".to_string());
    }
    if !pins_verified {
        c3_blockers.push("lock-file pins are missing or stale".to_string());
    }
    if !measurement_failures.is_empty() {
        c3_blockers.push(format!(
            "{} measurement failure(s): {}",
            measurement_failures.len(),
            measurement_failures.join(", ")
        ));
    }
    if !security_events.is_empty() {
        c3_blockers.push(format!(
            "{} security event(s) recorded during the run",
            security_events.len()
        ));
    }
    // RES-0 allows a mechanism C3 to use a synthetic, unfrozen or fewer than
    // five-case anchor when the report states that retention is direction-only.
    // That is a qualifier, not a blocker (the isolated suite uses the same
    // rule); it also stays in `attribution.confounders` and `scope`.
    let mut c3_qualifiers = Vec::new();
    if anchor_direction_only {
        c3_qualifiers.push(
            "anchor retention is direction-only: the fixture is synthetic and not a frozen hold-out"
                .to_string(),
        );
    }
    c3_qualifiers.push(
        "provenance and independence flags are fixture-declared with no external attestation"
            .to_string(),
    );

    // Sequential veto as in RES-0. Any anchor regression rejects. Missing or
    // stale lock pins (including a missing baseline digest), a non-independent
    // verifier, an unmeasured anchor, a non-shared change, a failed read-only
    // guard, any measurement failure, or an unisolated verifier process caps
    // the claim at C1. C2/C3 stay unreachable while candidate code shares the
    // verifier interpreter.
    let local_evidence_ok = integrity
        && independent_verifier
        && anchor_measured
        && shared_change
        && verifier_readonly_guard
        && measurement_failures.is_empty();
    let (claim_grade, decision) = if gate_gain <= 0 {
        (ClaimGrade::C0, Decision::Reject)
    } else if !anchor_regressions.is_empty() {
        (ClaimGrade::Reject, Decision::Reject)
    } else if !local_evidence_ok || !verifier_execution_isolated {
        (ClaimGrade::C1, Decision::Accept)
    } else if transfer_measured
        && transfer_gain > 0
        && transfer_family_disjoint
        && !same_source
        && c3_blockers.is_empty()
    {
        (ClaimGrade::C3, Decision::Accept)
    } else {
        (ClaimGrade::C2, Decision::Accept)
    };

    let provenance =
        "fixture-declared; the anchor manifest is a lock-file drift check only (a coordinated fixture+lock edit is not prevented); the verifier read-only guard is a same-UID file-mode mechanism, and candidate code executes in the verifier interpreter; none of this is external attestation or an OS sandbox"
            .to_string();

    let mut confounders = Vec::new();
    if !shared_change {
        confounders.push("candidate code is not shared across splits".to_string());
    }
    if same_source {
        confounders.push("verifier and candidate share a source (fixture-declared)".to_string());
    }
    if !anchor_frozen {
        confounders.push("anchor is a synthetic fixture set, not a frozen hold-out".to_string());
    }
    if anchor_declared > 0 && anchor_declared < 5 {
        confounders.push(format!(
            "anchor has only {anchor_declared} cases; direction-only"
        ));
    }
    if anchor_same_code_cases > 0 {
        confounders.push("anchor baseline equals candidate code".to_string());
    }
    if !anchor_baseline_failures.is_empty() {
        confounders.push(format!(
            "anchor baseline failed for {} case(s)",
            anchor_baseline_failures.len()
        ));
    }
    if !transfer_family_disjoint {
        confounders.push(format!(
            "transfer families overlap gate families: {}",
            transfer_families.join(", ")
        ));
    }
    if !measurement_failures.is_empty() {
        confounders.push(format!(
            "{} measurement failure(s) excluded from gain denominators",
            measurement_failures.len()
        ));
    }
    if !verifier_readonly_guard {
        confounders.push(format!(
            "verifier read-only guard failed for {} case(s); claim capped at C1",
            readonly_guard_failures.len()
        ));
    }
    if !pins_verified {
        confounders.push(format!(
            "{} lock-file pin failure(s); claim capped at C1",
            pin_failures.len()
        ));
    }
    confounders.push(
        "candidate code executes in the verifier interpreter; verifier results are not trustworthy against adversarial candidate code"
            .to_string(),
    );
    confounders.push(
        "provenance and independence flags are fixture-declared with no external attestation"
            .to_string(),
    );
    if !security_events.is_empty() {
        confounders.push(format!(
            "{} security event(s) recorded during the run",
            security_events.len()
        ));
    }
    let attribution = SharedAttributionReport {
        single_change: shared_change,
        confounders,
        deviations: vec![
            "provenance and independence flags are fixture-declared, not externally attested"
                .to_string(),
            "anchor manifest is a lock-file drift check, not external attestation".to_string(),
            "verifier read-only guard is a same-UID file-mode mechanism, not a tamper boundary"
                .to_string(),
            "candidate code executes in the verifier interpreter; assertions are not isolated"
                .to_string(),
        ],
    };

    let mut scope_parts = vec![format!("{} cases", suite.cases.len())];
    scope_parts.push(if shared_change {
        "one shared candidate change across gate/anchor/transfer".to_string()
    } else {
        "no shared candidate change".to_string()
    });
    scope_parts.push(if independent_verifier {
        "verifier declared independent".to_string()
    } else {
        "verifier NOT declared independent".to_string()
    });
    if anchor_measured {
        scope_parts.push(format!("anchor measured ({} cases)", anchor.total));
    } else if anchor_declared == 0 {
        scope_parts.push("anchor NOT_RUN".to_string());
    } else {
        scope_parts.push(format!(
            "anchor NOT measured ({} of {} declared cases measured; {} baseline failure(s), {} same-code)",
            anchor.total,
            anchor_declared,
            anchor_baseline_failures.len(),
            anchor_same_code_cases
        ));
    }
    if anchor_direction_only {
        scope_parts.push(
            "anchor retention is direction-only (synthetic set, not a frozen hold-out)".to_string(),
        );
    }
    if transfer_measured {
        scope_parts.push(format!(
            "transfer split ran ({} cases, gain {transfer_gain}, families [{}]; {}disjoint from gate)",
            transfer.total,
            transfer_families.join(", "),
            if transfer_family_disjoint { "" } else { "NOT " }
        ));
    } else {
        scope_parts.push("transfer NOT_RUN".to_string());
    }
    if same_source {
        scope_parts.push("verifier and candidate share a source (declared)".to_string());
    }
    if !measurement_failures.is_empty() {
        scope_parts.push(format!(
            "{} measurement failures excluded and claim capped at C1",
            measurement_failures.len()
        ));
    }
    scope_parts.push(format!(
        "anchor manifest matches the lock file (fixture drift check only; sha256 {anchor_manifest_digest})"
    ));
    scope_parts.push(if verifier_readonly_guard {
        "verifier read-only guard held (same-UID file modes only; not a tamper boundary)"
            .to_string()
    } else {
        format!(
            "verifier read-only guard NOT held for {} case(s); claim capped at C1",
            readonly_guard_failures.len()
        )
    });
    if !pins_verified {
        scope_parts.push(format!(
            "{} lock-file pin failure(s); claim capped at C1",
            pin_failures.len()
        ));
    }
    if !security_events.is_empty() {
        scope_parts.push(format!(
            "{} security event(s) recorded",
            security_events.len()
        ));
    }
    scope_parts.push(format!(
        "candidate code executed in the verifier interpreter; claim capped at C1 (blockers: {})",
        c3_blockers.join("; ")
    ));
    scope_parts.push("attestation: none; evidence level: mechanism_demo".to_string());
    scope_parts.push(provenance.clone());
    let scope = scope_parts.join("; ");

    Ok(SharedSuiteReport {
        schema_version: "res0-shared-4".to_string(),
        source: suite.source.clone(),
        license: suite.license.clone(),
        module: suite.module.clone(),
        verifier: if suite.verifier.trim().is_empty() {
            "not declared".to_string()
        } else {
            suite.verifier.clone()
        },
        independent_verifier,
        same_source,
        shared_change,
        provenance,
        attestation: "none".to_string(),
        evidence_level: "mechanism_demo".to_string(),
        baseline_digest,
        candidate_digest,
        verifier_receipt,
        pins_verified,
        pin_failures,
        anchor_manifest_sha256: Some(anchor_manifest_digest),
        anchor_manifest_matches_fixture,
        anchor_manifest_scope: "fixture_drift_check_only".to_string(),
        verifier_readonly_guard,
        verifier_readonly_guard_method,
        verifier_readonly_guard_failures: readonly_guard_failures,
        verifier_execution: "same_process_same_uid".to_string(),
        candidate_runs_in_verifier_process: true,
        verifier_isolation_scope:
            "same_uid_file_modes_only; detects but does not prevent chmod; not a tamper boundary"
                .to_string(),
        security_events,
        c3_blockers,
        c3_qualifiers,
        splits,
        gate_gain,
        gain_ci: None,
        gate_families,
        anchor_measured,
        anchor_frozen,
        anchor_direction_only,
        anchor_same_code_cases,
        anchor_baseline_failures,
        anchor_regressions,
        anchor_retained,
        transfer_gain,
        transfer_measured,
        transfer_families,
        transfer_family_disjoint,
        measurement_failures,
        attribution,
        cost: SuiteCost {
            task_runs: cases.len() * 2,
            measured_task_runs: measured.len() * 2,
            model_calls: 0,
            tokens: 0,
            wall_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        },
        claim_grade,
        decision,
        scope,
        fixture_notes: suite.notes.clone(),
        cases,
    })
}

fn case_families(suite: &SharedSuite, split: Split) -> Vec<String> {
    let mut families = Vec::new();
    for case in suite.cases.iter().filter(|case| case.split == split) {
        if !families.contains(&case.family) {
            families.push(case.family.clone());
        }
    }
    families
}

/// Append one length-prefixed `(case_id, split, family, test)` entry. Length
/// prefixes keep case boundaries unambiguous, so moving a test between cases or
/// splits and relabelling a family changes any digest built from this encoding.
fn push_manifest_entry(material: &mut String, case: &SharedSuiteCase) {
    material.push_str(&format!(
        "{}:{}:{}:{}:{}:{}:{}:{};",
        case.case_id.len(),
        case.case_id,
        case.split.as_str().len(),
        case.split.as_str(),
        case.family.len(),
        case.family,
        case.test.len(),
        case.test
    ));
}

/// SHA-256 of a length-prefixed canonical serialization of
/// `(case_id, split, family, test)` for every case in fixture order.
pub fn verifier_receipt(suite: &SharedSuite) -> Option<String> {
    if suite.cases.is_empty() || suite.cases.iter().all(|case| case.test.trim().is_empty()) {
        return None;
    }
    let mut material = String::new();
    for case in &suite.cases {
        push_manifest_entry(&mut material, case);
    }
    Some(sha256_hex(&material))
}

/// SHA-256 of the same length-prefixed encoding restricted to anchor cases, in
/// fixture order. An empty anchor set hashes the empty string.
pub fn anchor_manifest_sha256(suite: &SharedSuite) -> String {
    let mut material = String::new();
    for case in suite
        .cases
        .iter()
        .filter(|case| case.split == Split::Anchor)
    {
        push_manifest_entry(&mut material, case);
    }
    sha256_hex(&material)
}

/// Lowercase SHA-256 hex digest of a string.
pub fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn content_digest(code: &str) -> Option<String> {
    if code.trim().is_empty() {
        None
    } else {
        Some(sha256_hex(code))
    }
}

#[derive(Debug, Clone, Copy)]
enum CaseRole {
    Baseline,
    Candidate,
}

/// One case's isolated layout:
/// `case-NN/{baseline,candidate}/<module>.py` and
/// `case-NN/verifier/<case_id>_test.py`.
struct PreparedCase {
    baseline_dir: PathBuf,
    candidate_dir: PathBuf,
    verifier_dir: PathBuf,
    verifier_file: PathBuf,
    probe_file: PathBuf,
    test_file: String,
    expected_verifier: String,
    readonly_guard_ok: bool,
    readonly_guard_detail: String,
    /// True when the effective same-UID write or delete probe succeeded, which
    /// means the mode bits are not enforced (for example under root).
    effective_probe_bypass: bool,
}

impl PreparedCase {
    /// Restore write permission on the verifier file and directory so the
    /// temporary tree can be removed, and remove the probe file. Best effort:
    /// cleanup also force-chmods the tree.
    fn restore_permissions(&self) {
        let _ = set_mode(&self.verifier_dir, 0o755);
        let _ = set_mode(&self.verifier_file, 0o644);
        let _ = fs::remove_file(&self.probe_file);
    }
}

fn prepare_case(
    root: &Path,
    index: usize,
    module: &str,
    baseline_code: &str,
    candidate_code: &str,
    case: &SharedSuiteCase,
    options: SharedSuiteOptions,
) -> Result<PreparedCase, SharedSuiteError> {
    let case_dir = root.join(format!("case-{index:02}"));
    let baseline_dir = case_dir.join("baseline");
    let candidate_dir = case_dir.join("candidate");
    let verifier_dir = case_dir.join("verifier");
    for dir in [&baseline_dir, &candidate_dir, &verifier_dir] {
        fs::create_dir_all(dir)
            .map_err(|error| SharedSuiteError::Io(format!("create {}: {error}", dir.display())))?;
    }
    fs::write(baseline_dir.join(format!("{module}.py")), baseline_code)
        .map_err(|error| SharedSuiteError::Io(format!("write baseline {module}.py: {error}")))?;
    fs::write(candidate_dir.join(format!("{module}.py")), candidate_code)
        .map_err(|error| SharedSuiteError::Io(format!("write candidate {module}.py: {error}")))?;

    let test_file = format!("{}_test.py", case.case_id);
    let verifier_file = verifier_dir.join(&test_file);
    fs::write(&verifier_file, &case.test)
        .map_err(|error| SharedSuiteError::Io(format!("write {test_file}: {error}")))?;
    let probe_file = verifier_dir.join(".orsi-write-probe");
    fs::write(&probe_file, b"")
        .map_err(|error| SharedSuiteError::Io(format!("write write-probe: {error}")))?;

    // Both the file and its directory are made read-only. The mode bits stop an
    // ordinary open/write and unlink. They do not stop the same-UID candidate
    // from chmod-ing them back, so the guard is verified by readback and an
    // effective same-UID write/delete probe, and the verifier bytes and modes
    // are re-checked after every run.
    let mut guard_parts = Vec::new();
    let mut effective_probe_bypass = false;
    if let Err(error) = set_mode(&verifier_file, 0o444) {
        guard_parts.push(format!("verifier file 0444: {error}"));
    }
    if let Err(error) = set_mode(&verifier_dir, 0o555) {
        guard_parts.push(format!("verifier dir 0555: {error}"));
    }
    if guard_parts.is_empty() {
        if let Err(detail) = check_no_write_bits(&verifier_file) {
            guard_parts.push(detail);
        }
        if let Err(detail) = check_no_write_bits(&verifier_dir) {
            guard_parts.push(detail);
        }
        // Effective same-UID write probe. Opening for write without truncation
        // leaves the verifier bytes untouched; success means the mode bits are
        // not being enforced (for example under root).
        if let Ok(handle) = fs::OpenOptions::new().write(true).open(&verifier_file) {
            drop(handle);
            effective_probe_bypass = true;
            guard_parts.push(
                "effective write probe succeeded: the same-UID process can still open the verifier file for writing"
                    .to_string(),
            );
        }
        if fs::remove_file(&probe_file).is_ok() {
            effective_probe_bypass = true;
            guard_parts.push(
                "effective delete probe succeeded: the same-UID process can still unlink inside the verifier directory"
                    .to_string(),
            );
        }
    }
    if options.force_readonly_guard_failure {
        guard_parts.push("forced read-only guard failure (test-only option)".to_string());
    }
    let readonly_guard_ok = guard_parts.is_empty();
    let readonly_guard_detail = if readonly_guard_ok {
        String::new()
    } else {
        format!("{}: {}", case.case_id, guard_parts.join("; "))
    };

    Ok(PreparedCase {
        baseline_dir,
        candidate_dir,
        verifier_dir,
        verifier_file,
        probe_file,
        test_file,
        expected_verifier: case.test.clone(),
        readonly_guard_ok,
        readonly_guard_detail,
        effective_probe_bypass,
    })
}

/// Re-read the verifier bytes and modes after a run. A change means the
/// candidate crossed the verifier boundary; the harness records a security
/// event and stops trusting the guard for that case. This detects a chmod
/// bypass but cannot prevent it, because the candidate runs as the same UID.
fn verify_verifier_integrity(prepared: &PreparedCase) -> Result<(), String> {
    let content = fs::read_to_string(&prepared.verifier_file)
        .map_err(|error| format!("re-read verifier file: {error}"))?;
    if content != prepared.expected_verifier {
        return Err("verifier bytes changed during the run".to_string());
    }
    if let Err(detail) = check_no_write_bits(&prepared.verifier_file) {
        return Err(format!("verifier mode changed during the run: {detail}"));
    }
    if let Err(detail) = check_no_write_bits(&prepared.verifier_dir) {
        return Err(format!(
            "verifier directory mode changed during the run: {detail}"
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn check_no_write_bits(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path)
        .map_err(|error| format!("stat {}: {error}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o222 != 0 {
        return Err(format!(
            "{} still has write bits (mode {:03o})",
            path.display(),
            mode & 0o777
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_no_write_bits(path: &Path) -> Result<(), String> {
    Err(format!(
        "file modes are not supported on this platform: {}",
        path.display()
    ))
}

fn run_prepared(prepared: &PreparedCase, role: CaseRole) -> Result<RunResult, SharedSuiteError> {
    let python_path = match role {
        CaseRole::Baseline => &prepared.baseline_dir,
        CaseRole::Candidate => &prepared.candidate_dir,
    };
    // Run from the module directory and point discovery at the verifier
    // directory, so the candidate's working directory does not contain a
    // readable verifier source. The verifier still runs in the same interpreter
    // and the same UID; this only removes the most obvious path.
    let output = Command::new(crate::provenance::python3_executable())
        .args(["-s", "-B", "-m", "unittest", "discover", "-s"])
        .arg(&prepared.verifier_dir)
        .args(["-p", &prepared.test_file, "-q"])
        .current_dir(python_path)
        .env("PYTHONPATH", python_path)
        .output()
        .map_err(|error| SharedSuiteError::Io(format!("run python3: {error}")))?;

    Ok(run_result(output))
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "file modes are only supported on Unix",
    ))
}

/// Remove the temporary tree even when a verifier directory was left read-only.
fn force_remove_dir_all(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fn make_writable(path: &Path) {
            if let Ok(metadata) = fs::symlink_metadata(path) {
                let mode = if metadata.is_dir() { 0o755 } else { 0o644 };
                let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
                if metadata.is_dir()
                    && let Ok(entries) = fs::read_dir(path)
                {
                    for entry in entries.flatten() {
                        make_writable(&entry.path());
                    }
                }
            }
        }
        make_writable(path);
    }
    let _ = fs::remove_dir_all(path);
}

fn split_summary(splits: &[SplitSummary], split: Split) -> &SplitSummary {
    splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

fn is_anchor_regression(split: Split, baseline: CaseOutcome, candidate: CaseOutcome) -> bool {
    split == Split::Anchor && baseline == CaseOutcome::Passed && candidate == CaseOutcome::Failed
}

#[cfg(test)]
mod tests {
    use super::{
        SharedSuite, SharedSuiteCase, SharedSuiteError, anchor_manifest_sha256, content_digest,
        sha256_hex, verifier_receipt,
    };
    use crate::model::Split;

    fn suite_with(cases: Vec<SharedSuiteCase>) -> SharedSuite {
        SharedSuite {
            source: String::new(),
            license: String::new(),
            module: "m".to_string(),
            notes: String::new(),
            verifier: String::new(),
            independent_verifier: false,
            same_source: false,
            shared_change: false,
            anchor_frozen: false,
            pins: None,
            baseline_code: "b".to_string(),
            candidate_code: "c".to_string(),
            cases,
        }
    }

    fn case(case_id: &str, split: Split, family: &str, test: &str) -> SharedSuiteCase {
        SharedSuiteCase {
            case_id: case_id.to_string(),
            split,
            family: family.to_string(),
            test: test.to_string(),
        }
    }

    #[test]
    fn content_digest_is_none_for_empty_code_and_stable_otherwise() {
        assert_eq!(content_digest(""), None);
        assert_eq!(content_digest("   \n"), None);
        assert_eq!(content_digest("x"), Some(sha256_hex("x")));
        assert_eq!(content_digest("x"), content_digest("x"));
    }

    #[test]
    fn verifier_receipt_requires_tests_and_binds_case_identity() {
        assert_eq!(verifier_receipt(&suite_with(vec![])), None);
        assert_eq!(
            verifier_receipt(&suite_with(vec![case("a", Split::Gate, "f", "   ")])),
            None
        );

        let base = suite_with(vec![
            case("a", Split::Gate, "f", "first"),
            case("b", Split::Anchor, "f", "second"),
        ]);
        let receipt = verifier_receipt(&base);
        assert!(receipt.is_some());
        assert_eq!(receipt, verifier_receipt(&base));

        let changed_split = suite_with(vec![
            case("a", Split::Transfer, "f", "first"),
            case("b", Split::Anchor, "f", "second"),
        ]);
        assert_ne!(receipt, verifier_receipt(&changed_split));

        let changed_id = suite_with(vec![
            case("c", Split::Gate, "f", "first"),
            case("b", Split::Anchor, "f", "second"),
        ]);
        assert_ne!(receipt, verifier_receipt(&changed_id));

        let changed_family = suite_with(vec![
            case("a", Split::Gate, "other_family", "first"),
            case("b", Split::Anchor, "f", "second"),
        ]);
        assert_ne!(receipt, verifier_receipt(&changed_family));

        // Length prefixes keep case boundaries unambiguous: ["ab","c"] and
        // ["a","bc"] must not collapse to the same receipt.
        let one = suite_with(vec![case("ab", Split::Gate, "f", "c")]);
        let two = suite_with(vec![case("a", Split::Gate, "f", "bc")]);
        assert_ne!(verifier_receipt(&one), verifier_receipt(&two));
    }

    #[test]
    fn anchor_manifest_binds_only_anchor_cases_in_order() {
        let base = suite_with(vec![
            case("g", Split::Gate, "f", "gate"),
            case("a1", Split::Anchor, "f", "first"),
            case("a2", Split::Anchor, "f", "second"),
        ]);
        let manifest = anchor_manifest_sha256(&base);
        assert_eq!(manifest.len(), 64);
        assert_eq!(manifest, anchor_manifest_sha256(&base));

        // A gate-side edit is not part of the anchor manifest.
        let mut gate_changed = base.clone();
        gate_changed.cases[0].test = "different gate".to_string();
        assert_eq!(manifest, anchor_manifest_sha256(&gate_changed));

        // Anchor order and content are bound.
        let mut anchor_changed = base.clone();
        anchor_changed.cases[1].test = "different anchor".to_string();
        assert_ne!(manifest, anchor_manifest_sha256(&anchor_changed));
        let mut family_changed = base.clone();
        family_changed.cases[1].family = "relabelled_family".to_string();
        assert_ne!(manifest, anchor_manifest_sha256(&family_changed));
        let mut order_changed = base.clone();
        order_changed.cases.swap(1, 2);
        assert_ne!(manifest, anchor_manifest_sha256(&order_changed));

        // Same length-prefix boundary protection as the verifier receipt.
        let one = suite_with(vec![case("a", Split::Anchor, "f", "bc")]);
        let two = suite_with(vec![case("ab", Split::Anchor, "f", "c")]);
        assert_ne!(anchor_manifest_sha256(&one), anchor_manifest_sha256(&two));

        // The empty anchor set has a stable digest.
        assert_eq!(anchor_manifest_sha256(&suite_with(vec![])), sha256_hex(""));
    }

    #[test]
    fn anchor_manifest_verification_is_typed_and_fail_closed() {
        let mut suite = suite_with(vec![case("a", Split::Anchor, "f", "test")]);
        assert_eq!(
            suite.verify_anchor_manifest(),
            Err(SharedSuiteError::AnchorManifestMissing)
        );

        suite.refresh_pins();
        assert_eq!(
            suite.verify_anchor_manifest(),
            Ok(anchor_manifest_sha256(&suite))
        );
        let pins = suite.pins.as_ref().expect("pins set");
        assert_eq!(
            pins.verifier_receipt_sha256,
            verifier_receipt(&suite).unwrap()
        );
        assert_eq!(pins.baseline_sha256, sha256_hex("b"));
        assert_eq!(pins.candidate_sha256, sha256_hex("c"));

        let declared = pins.anchor_manifest_sha256.clone();
        suite.cases[0].test = "tampered".to_string();
        match suite.verify_anchor_manifest() {
            Err(SharedSuiteError::AnchorManifestMismatch {
                declared: seen,
                computed,
            }) => {
                assert_eq!(seen, declared);
                assert_ne!(seen, computed);
            }
            other => panic!("expected AnchorManifestMismatch, got {other:?}"),
        }
    }

    #[test]
    fn same_source_defaults_to_true_when_omitted() {
        let json = r#"{
            "source": "s",
            "license": "l",
            "module": "m",
            "baseline_code": "b",
            "candidate_code": "c",
            "cases": []
        }"#;
        let suite: SharedSuite = serde_json::from_str(json).expect("fixture parses");
        assert!(suite.same_source);
        assert!(!suite.shared_change);
        assert!(!suite.independent_verifier);
        assert!(!suite.anchor_frozen);
        assert!(suite.pins.is_none());
    }
}
