//! Isolated shared-change suite: one candidate change spans gate, anchor and
//! transfer, with candidate and baseline code executed in nested Python worker
//! processes behind a trusted runner.
//!
//! This is the C3 mechanism demo that the same-process shared suite cannot
//! provide. The verifier lives in the Rust parent process. For every case it
//! starts one trusted runner (`python3 -s -B -c <runner> <module> <timeout_ms>`)
//! per baseline/candidate directory. The runner never imports the candidate:
//! it spawns a nested `python3 -s -B -c <inner> <module>` worker whose stdout
//! and stderr are captured by the runner, validates that the inner worker
//! produced exactly one JSON response, and relays one status line to the
//! parent. Candidate code therefore never shares a process with the result
//! channel: appending an `atexit` line or calling `os.write(1, fake_json)` only
//! reaches the runner's private pipe, where multiple or candidate-shaped
//! responses are rejected as measurement failures.
//!
//! Expected values are computed at run time by the Rust parent from the pinned
//! inputs using a small trusted reference implementation. They are never
//! stored in the fixture, the lock file, or the report, so a candidate cannot
//! read an answer key from the repository and echo it back.
//!
//! The limits are deliberate and are reported as such:
//!
//! - This is local process isolation, not an OS sandbox. Candidate code runs
//!   under the same UID and can still read/write files and use the network.
//! - A candidate that tampers with verifier files or processes outside this
//!   protocol is out of scope; the lock file is a fixture-drift check, not
//!   external attestation.
//! - Provenance and independence flags are fixture-declared. A suite-level
//!   provenance digest pins them, so an uncoordinated fixture edit is visible,
//!   but a coordinated fixture+lock edit is not prevented.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::model::{ClaimGrade, Decision, Split, SplitSummary};
use crate::real_smoke::{CaseOutcome, SuiteCost, truncate};

static RUN_SEQ: AtomicUsize = AtomicUsize::new(0);

/// A runner that does not finish in this window is a measurement failure. The
/// timeout is deliberately short: every case is a small pure function call.
const WORKER_TIMEOUT: Duration = Duration::from_secs(10);

/// Hard cap per captured stream. A candidate that floods stdout is cut off and
/// then killed by the timeout instead of exhausting parent memory.
const MAX_WORKER_OUTPUT: u64 = 1 << 20;

/// Identifier pinned into verifier receipts and provenance digests. Changing
/// the reference semantics below must change this string.
const REFERENCE_ID: &str = "orsi-rust-reference-v1";

/// Trusted runner. It never imports candidate code. It starts the inner worker
/// in its own session so a timeout can kill the worker and its descendants,
/// captures both streams, and relays exactly one status line to the parent.
const TRUSTED_RUNNER_SCRIPT: &str = r#"import json
import os
import signal
import subprocess
import sys
import tempfile

try:
    import resource
except BaseException:
    resource = None

MAX_INNER_OUTPUT = 1024 * 1024


def emit(payload):
    sys.stdout.write(json.dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def limit_child():
    if resource is not None:
        try:
            resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_INNER_OUTPUT, MAX_INNER_OUTPUT))
        except BaseException:
            pass


def main():
    module_name = sys.argv[1]
    timeout_ms = int(sys.argv[2])
    inner_script = sys.argv[3]
    request = sys.stdin.read()
    runner_pid = os.getpid()
    runner_ppid = os.getppid()
    stdout_file = tempfile.TemporaryFile()
    stderr_file = tempfile.TemporaryFile()
    options = {}
    if resource is not None:
        options["preexec_fn"] = limit_child
    try:
        process = subprocess.Popen(
            [sys.executable, "-s", "-B", "-c", inner_script, module_name],
            stdin=subprocess.PIPE,
            stdout=stdout_file,
            stderr=stderr_file,
            start_new_session=True,
            **options,
        )
    except BaseException as error:
        stdout_file.close()
        stderr_file.close()
        emit({"status": "measurement_failure", "reason": "spawn inner worker: " + type(error).__name__ + ": " + str(error), "runner_pid": runner_pid, "runner_ppid": runner_ppid})
        return
    emit({"status": "started", "runner_pid": runner_pid, "runner_ppid": runner_ppid, "worker_pid": process.pid})
    inner_timeout = max(0.2, (timeout_ms / 1000.0) * 0.8)
    try:
        process.communicate(request.encode("utf-8"), timeout=inner_timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except BaseException:
            pass
        try:
            process.communicate(timeout=0.5)
        except BaseException:
            pass
        stdout_file.close()
        stderr_file.close()
        emit({"status": "measurement_failure", "reason": "inner worker timed out", "runner_pid": runner_pid, "runner_ppid": runner_ppid, "worker_pid": process.pid})
        return
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except BaseException:
        pass
    stdout_file.seek(0)
    stdout = stdout_file.read(MAX_INNER_OUTPUT + 1)
    stdout_file.close()
    stderr_file.close()
    if len(stdout) > MAX_INNER_OUTPUT:
        emit({"status": "measurement_failure", "reason": "inner worker output exceeded the limit", "runner_pid": runner_pid, "runner_ppid": runner_ppid, "worker_pid": process.pid})
        return
    responses = []
    for line in stdout.decode("utf-8", "replace").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            value = json.loads(line)
        except BaseException:
            continue
        if isinstance(value, dict) and isinstance(value.get("ok"), bool):
            responses.append(value)
    if len(responses) != 1:
        reason = "inner worker produced no usable JSON response" if not responses else "inner worker produced multiple JSON responses"
        emit({"status": "measurement_failure", "reason": reason, "runner_pid": runner_pid, "runner_ppid": runner_ppid, "worker_pid": process.pid})
        return
    response = responses[0]
    emit({
        "status": "ok",
        "ok": response["ok"],
        "result": response.get("result"),
        "error": response.get("error"),
        "runner_pid": runner_pid,
        "runner_ppid": runner_ppid,
        "worker_pid": process.pid,
        "worker_reported_pid": response.get("pid"),
        "worker_reported_ppid": response.get("ppid"),
    })


main()
"#;

/// Inner worker. Candidate code is imported here; every reference used after
/// the import is captured before it runs. This process's stdout is a private
/// pipe to the trusted runner, not the verifier channel.
const INNER_WORKER_SCRIPT: &str = r#"import importlib
import json
import os
import sys


def main():
    module_name = sys.argv[1]
    loads = json.loads
    dumps = json.dumps
    write = sys.stdout.write
    flush = sys.stdout.flush
    stdin = sys.stdin
    import_module = importlib.import_module
    pid = os.getpid()
    ppid = os.getppid()
    try:
        request = loads(stdin.read())
        module = import_module(module_name)
        function = getattr(module, request["function"])
        result = function(*request["args"])
        payload = {"ok": True, "result": result, "pid": pid, "ppid": ppid}
    except BaseException as error:
        payload = {"ok": False, "error": type(error).__name__ + ": " + str(error), "pid": pid, "ppid": ppid}
    write(dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n")
    flush()


main()
"#;

/// Typed isolated-suite failures. A bad or missing anchor manifest aborts
/// before any case runs; it is not a measurement failure and must not produce
/// a report. A fixture pin mismatch for the baseline, verifier receipt or
/// provenance also aborts before any case runs when the caller asks for
/// fail-closed fixture verification. An invalid reference case aborts before
/// any case runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsolatedSuiteError {
    AnchorManifestMissing,
    AnchorManifestMismatch { declared: String, computed: String },
    FixturePinsMismatch { failures: Vec<String> },
    InvalidCase { case_id: String, reason: String },
    Io(String),
}

impl fmt::Display for IsolatedSuiteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnchorManifestMissing => write!(
                formatter,
                "anchor manifest is missing; refusing to evaluate the isolated suite"
            ),
            Self::AnchorManifestMismatch { declared, computed } => write!(
                formatter,
                "anchor manifest mismatch: declared {declared}, computed {computed}; refusing to evaluate the isolated suite"
            ),
            Self::FixturePinsMismatch { failures } => write!(
                formatter,
                "fixture lock pins do not match: {}; refusing to evaluate the isolated suite",
                failures.join("; ")
            ),
            Self::InvalidCase { case_id, reason } => write!(
                formatter,
                "isolated case {case_id} cannot be evaluated by the trusted reference: {reason}"
            ),
            Self::Io(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for IsolatedSuiteError {}

/// Fail-closed default for provenance flags: an omitted flag means the less
/// generous reading.
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct IsolatedSuite {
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
    /// The synthetic fixture leaves this false, so retention is direction-only.
    #[serde(default)]
    pub anchor_frozen: bool,
    /// Expected digests pinned in a separate lock file. A missing pin is
    /// fail-closed: the run is capped at C1. The lock file is a fixture-drift
    /// artifact, not external attestation.
    #[serde(default)]
    pub pins: Option<IsolatedSuitePins>,
    pub baseline_code: String,
    pub candidate_code: String,
    pub cases: Vec<IsolatedSuiteCase>,
}

/// Expected digests pinned outside the fixture data. Keeping them in a separate
/// lock file makes an edit of `isolated_suite.json` visible as a digest mismatch
/// instead of a self-consistent fixture declaration. The provenance digest
/// covers the suite-level independence/provenance flags and every case entry,
/// so flipping a flag such as `same_source` or `anchor_frozen` is visible.
/// This does not stop a coordinated edit of both files, and it is not external
/// attestation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct IsolatedSuitePins {
    pub anchor_manifest_sha256: String,
    pub verifier_receipt_sha256: String,
    pub baseline_sha256: String,
    pub candidate_sha256: String,
    #[serde(default)]
    pub provenance_sha256: String,
}

/// Whether the candidate digest is one of the lock-file pins or an unpinned
/// proposal supplied by a higher-level screening layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidatePinScope {
    /// The candidate digest must match `pins.candidate_sha256`.
    LockFile,
    /// The candidate code is a proposal that is not in the base lock file. The
    /// fixture pins (anchor manifest, baseline, verifier receipt, provenance)
    /// are still enforced; the candidate digest is reported but not claimed as
    /// pinned.
    ProposalNotInLock,
}

impl CandidatePinScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LockFile => "lock_file",
            Self::ProposalNotInLock => "proposal_not_in_lock",
        }
    }
}

impl IsolatedSuite {
    /// Recompute all pinned digests and store them on the in-memory suite.
    /// Tests that intentionally mutate fixture content must call this before
    /// running; an edited fixture without a refreshed pin is an integrity
    /// failure, not a silently accepted new claim. The selection layer does
    /// not call this: it verifies the fixture pins from the lock file and
    /// evaluates candidates as unpinned proposals.
    pub fn refresh_pins(&mut self) {
        self.pins = Some(IsolatedSuitePins {
            anchor_manifest_sha256: anchor_manifest_sha256(self),
            verifier_receipt_sha256: verifier_receipt(self).unwrap_or_default(),
            baseline_sha256: sha256_hex(&self.baseline_code),
            candidate_sha256: sha256_hex(&self.candidate_code),
            provenance_sha256: provenance_sha256(self),
        });
    }

    /// Fail-closed check of the lock pins that describe the fixture itself:
    /// anchor manifest, baseline code, verifier receipt and provenance. The
    /// candidate digest is deliberately excluded because the selection layer
    /// evaluates proposals that are not in the base lock file. Missing pins
    /// are an error.
    pub fn verify_fixture_pins(&self) -> Result<(), IsolatedSuiteError> {
        let Some(pins) = self.pins.as_ref() else {
            return Err(IsolatedSuiteError::AnchorManifestMissing);
        };
        self.verify_anchor_manifest()?;
        let mut failures = Vec::new();
        if content_digest(&self.baseline_code).as_deref() != Some(pins.baseline_sha256.as_str()) {
            failures.push("baseline digest does not match the lock file".to_string());
        }
        match verifier_receipt(self) {
            Some(receipt) if receipt == pins.verifier_receipt_sha256 => {}
            Some(_) => failures.push("verifier receipt does not match the lock file".to_string()),
            None => failures.push("verifier receipt is missing".to_string()),
        }
        if provenance_sha256(self) != pins.provenance_sha256 {
            failures.push("suite provenance digest does not match the lock file".to_string());
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(IsolatedSuiteError::FixturePinsMismatch { failures })
        }
    }

    /// Verify the pinned anchor manifest against the anchor cases in this
    /// suite, returning the recomputed digest on success.
    pub fn verify_anchor_manifest(&self) -> Result<String, IsolatedSuiteError> {
        let computed = anchor_manifest_sha256(self);
        match self
            .pins
            .as_ref()
            .map(|pins| pins.anchor_manifest_sha256.as_str())
        {
            None => Err(IsolatedSuiteError::AnchorManifestMissing),
            Some(declared) if declared != computed => {
                Err(IsolatedSuiteError::AnchorManifestMismatch {
                    declared: declared.to_string(),
                    computed,
                })
            }
            Some(_) => Ok(computed),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct IsolatedSuiteCase {
    pub case_id: String,
    pub split: Split,
    /// Task family. C3 requires the transfer family set to be disjoint from the
    /// gate family set.
    pub family: String,
    /// Function name in the module under test.
    pub function: String,
    /// Positional JSON arguments. The worker receives these verbatim; they are
    /// inputs, not answers.
    pub args: Vec<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IsolatedCaseResult {
    pub case_id: String,
    pub split: Split,
    pub family: String,
    pub function: String,
    pub args: Vec<Value>,
    pub baseline_passed: bool,
    pub candidate_passed: bool,
    pub baseline_outcome: CaseOutcome,
    pub candidate_outcome: CaseOutcome,
    pub baseline_exit: Option<i32>,
    pub candidate_exit: Option<i32>,
    /// Raw streams are verifier-side diagnostics. They are candidate-controlled
    /// and may contain gold if a candidate echoes it, so they are never
    /// serialized into the public report.
    #[serde(skip)]
    pub baseline_stdout: String,
    #[serde(skip)]
    pub candidate_stdout: String,
    #[serde(skip)]
    pub baseline_stderr: String,
    #[serde(skip)]
    pub candidate_stderr: String,
    /// Parsed worker values are answer-bearing for passing cases and are kept
    /// only for Rust-side debugging, never serialized.
    #[serde(skip)]
    pub baseline_result: Option<Value>,
    #[serde(skip)]
    pub candidate_result: Option<Value>,
    #[serde(skip)]
    pub baseline_error: Option<String>,
    #[serde(skip)]
    pub candidate_error: Option<String>,
    /// Observed process topology. `Some(true)` means the trusted runner and the
    /// inner worker reported pids consistent with
    /// verifier parent -> runner -> worker. `None` means the topology could not
    /// be observed (for example a spawn failure).
    pub baseline_topology_verified: Option<bool>,
    pub candidate_topology_verified: Option<bool>,
    pub baseline_runner_pid: Option<u32>,
    pub candidate_runner_pid: Option<u32>,
    pub baseline_worker_pid: Option<u32>,
    pub candidate_worker_pid: Option<u32>,
    pub baseline_worker_ppid: Option<u32>,
    pub candidate_worker_ppid: Option<u32>,
    /// True when `baseline_code` and `candidate_code` are identical, so the
    /// comparison cannot establish retention.
    pub same_code_baseline: bool,
    /// True only for an anchor case whose baseline passed and candidate failed.
    pub anchor_regression: bool,
}

impl IsolatedCaseResult {
    pub fn is_measurement_failure(&self) -> bool {
        self.baseline_outcome == CaseOutcome::MeasurementFailure
            || self.candidate_outcome == CaseOutcome::MeasurementFailure
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IsolatedAttributionReport {
    pub single_change: bool,
    pub confounders: Vec<String>,
    pub deviations: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IsolatedSuiteReport {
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
    /// `local_process_isolation`: the verifier parent and the candidate worker
    /// are separate processes behind a trusted runner. This is a local
    /// mechanism, not external attestation.
    pub attestation: String,
    /// `mechanism_demo`: the run demonstrates report mechanics, not a public
    /// benchmark claim or model-capability evidence.
    pub evidence_level: String,
    pub baseline_digest: Option<String>,
    pub candidate_digest: Option<String>,
    /// SHA-256 of a length-prefixed canonical serialization of the reference id
    /// and `(case_id, split, family, function, args)` in fixture order.
    pub verifier_receipt: Option<String>,
    /// Recomputable lock-file pins for baseline, candidate, verifier receipt,
    /// provenance and anchor manifest. A missing or mismatched non-manifest pin
    /// caps the claim at C1; an anchor manifest mismatch aborts before a report.
    /// For an unpinned proposal this reports the fixture pins (all pins the run
    /// claims to enforce); read `candidate_pin_scope` and
    /// `candidate_pin_verified` for the candidate-specific state.
    pub pins_verified: bool,
    pub pin_failures: Vec<String>,
    /// True when the fixture pins (anchor manifest, baseline, verifier receipt,
    /// provenance) matched the lock file. The candidate digest is not part of
    /// this check.
    pub fixture_pins_verified: bool,
    /// True only when the candidate digest matched `pins.candidate_sha256`.
    /// False for an unpinned selection proposal.
    pub candidate_pin_verified: bool,
    /// `lock_file` when the candidate digest is checked against the lock file;
    /// `proposal_not_in_lock` when the candidate is an unpinned proposal whose
    /// digest is reported but not claimed as pinned. Fixture pins are verified
    /// against the lock file in both cases.
    pub candidate_pin_scope: String,
    /// Recomputed anchor manifest digest. A mismatch aborts before a report
    /// exists, so emitted reports carry `matches_fixture = true`.
    pub anchor_manifest_sha256: Option<String>,
    pub anchor_manifest_matches_fixture: bool,
    /// Always `fixture_drift_check_only`: the lock file is not external
    /// attestation and a coordinated fixture+lock edit is not prevented.
    pub anchor_manifest_scope: String,
    /// Suite-level provenance digest recomputed at run time and pinned in the
    /// lock file. It covers source/license/module/verifier and the
    /// independence flags plus every case entry.
    pub provenance_digest: Option<String>,
    /// Observed as `separate_process` only when every measured case reports a
    /// trusted runner and inner worker with pids consistent with
    /// verifier parent -> runner -> worker; otherwise `in_process` or
    /// `unverified_process_topology`.
    pub verifier_execution: String,
    /// True only when an observed worker pid equals the verifier parent pid.
    pub candidate_runs_in_verifier_process: bool,
    /// Scope qualifier for the process split.
    pub verifier_isolation_scope: String,
    /// Human-readable description of the worker protocol.
    pub worker_protocol: String,
    /// Observed process chain, including pid expectations.
    pub process_topology: String,
    /// Machine-readable reasons the run did not earn C3.
    pub c3_blockers: Vec<String>,
    /// Machine-readable qualifiers that remain true even when C3 is earned.
    pub c3_qualifiers: Vec<String>,
    /// Process-topology violations observed on the result channel.
    pub security_events: Vec<String>,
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
    /// Case ids excluded from gain denominators because the worker did not
    /// produce a usable result.
    pub measurement_failures: Vec<String>,
    pub attribution: IsolatedAttributionReport,
    pub cost: SuiteCost,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub scope: String,
    /// Fixture-authored notes, kept separate and unverified.
    pub fixture_notes: String,
    pub cases: Vec<IsolatedCaseResult>,
}

pub fn run(suite: &IsolatedSuite) -> Result<IsolatedSuiteReport, IsolatedSuiteError> {
    run_with_timeout(suite, WORKER_TIMEOUT)
}

/// Run a candidate that is an unpinned proposal. The fixture pins from the
/// lock file are still enforced, but the candidate digest is reported instead
/// of being compared with `pins.candidate_sha256`. The selection layer uses
/// this entry point; it must verify the base suite's fixture pins first.
pub fn run_proposal(suite: &IsolatedSuite) -> Result<IsolatedSuiteReport, IsolatedSuiteError> {
    run_with_timeout_and_scope(suite, WORKER_TIMEOUT, CandidatePinScope::ProposalNotInLock)
}

/// Run with an explicit per-worker timeout. Tests use a short timeout to cover
/// timeout and descendant-process behavior without slow suites.
pub fn run_with_timeout(
    suite: &IsolatedSuite,
    timeout: Duration,
) -> Result<IsolatedSuiteReport, IsolatedSuiteError> {
    run_with_timeout_and_scope(suite, timeout, CandidatePinScope::LockFile)
}

fn run_with_timeout_and_scope(
    suite: &IsolatedSuite,
    timeout: Duration,
    candidate_pin_scope: CandidatePinScope,
) -> Result<IsolatedSuiteReport, IsolatedSuiteError> {
    // Fail fast: a missing or stale anchor manifest means the anchor set is not
    // the one the lock file pinned, so no case may be evaluated.
    let anchor_manifest_digest = suite.verify_anchor_manifest()?;
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orsi-eval-isolated-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)
        .map_err(|error| IsolatedSuiteError::Io(format!("create temp dir: {error}")))?;

    let result = run_in_dir(
        suite,
        &dir,
        anchor_manifest_digest,
        timeout,
        candidate_pin_scope,
    );
    let _ = fs::remove_dir_all(&dir);
    result
}

fn run_in_dir(
    suite: &IsolatedSuite,
    dir: &Path,
    anchor_manifest_digest: String,
    timeout: Duration,
    candidate_pin_scope: CandidatePinScope,
) -> Result<IsolatedSuiteReport, IsolatedSuiteError> {
    let started = Instant::now();
    let same_code_baseline = suite.baseline_code == suite.candidate_code;
    let expected: Vec<Value> = suite
        .cases
        .iter()
        .map(reference_result)
        .collect::<Result<_, _>>()?;
    let mut cases = Vec::with_capacity(suite.cases.len());
    let mut security_events = Vec::new();
    for (index, case) in suite.cases.iter().enumerate() {
        let prepared = prepare_case(
            dir,
            index,
            &suite.module,
            &suite.baseline_code,
            &suite.candidate_code,
        )?;
        let baseline = run_worker(
            &prepared.baseline_dir,
            &suite.module,
            case,
            &expected[index],
            timeout,
        );
        let candidate = run_worker(
            &prepared.candidate_dir,
            &suite.module,
            case,
            &expected[index],
            timeout,
        );
        // Remove the case directory before the next case starts, so a candidate
        // process cannot pre-edit a later case's baseline or module files.
        let _ = fs::remove_dir_all(&prepared.case_dir);
        security_events.extend(baseline.security_events.iter().cloned());
        security_events.extend(candidate.security_events.iter().cloned());
        cases.push(IsolatedCaseResult {
            case_id: case.case_id.clone(),
            split: case.split,
            family: case.family.clone(),
            function: case.function.clone(),
            args: case.args.clone(),
            baseline_passed: baseline.passed,
            candidate_passed: candidate.passed,
            baseline_outcome: baseline.outcome,
            candidate_outcome: candidate.outcome,
            baseline_exit: baseline.exit_code,
            candidate_exit: candidate.exit_code,
            baseline_stdout: baseline.stdout,
            candidate_stdout: candidate.stdout,
            baseline_stderr: baseline.stderr,
            candidate_stderr: candidate.stderr,
            baseline_result: baseline.result,
            candidate_result: candidate.result,
            baseline_error: baseline.error,
            candidate_error: candidate.error,
            baseline_topology_verified: baseline.topology_verified,
            candidate_topology_verified: candidate.topology_verified,
            baseline_runner_pid: baseline.runner_pid,
            candidate_runner_pid: candidate.runner_pid,
            baseline_worker_pid: baseline.worker_pid,
            candidate_worker_pid: candidate.worker_pid,
            baseline_worker_ppid: baseline.worker_ppid,
            candidate_worker_ppid: candidate.worker_ppid,
            same_code_baseline,
            anchor_regression: is_anchor_regression(
                case.split,
                baseline.outcome,
                candidate.outcome,
            ),
        });
    }

    // Measurement failures (worker did not produce a usable JSON result) are
    // NOT_RUN, not FAIL: they are excluded from split totals and gain
    // denominators, and they cap the claim. UNSCORED is not FAIL.
    let measured: Vec<&IsolatedCaseResult> = cases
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
    let gate_declared = suite
        .cases
        .iter()
        .filter(|case| case.split == Split::Gate)
        .count();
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
        .filter(|case| {
            case.split == Split::Anchor && !case.is_measurement_failure() && !case.baseline_passed
        })
        .map(|case| case.case_id.clone())
        .collect();

    let baseline_digest = content_digest(&suite.baseline_code);
    let candidate_digest = content_digest(&suite.candidate_code);
    let verifier_receipt = verifier_receipt(suite);
    let provenance_digest = provenance_sha256(suite);

    let mut fixture_pin_failures = Vec::new();
    let mut candidate_pin_verified = false;
    let fixture_pins_verified = match &suite.pins {
        Some(pins) => {
            if baseline_digest.as_deref() != Some(pins.baseline_sha256.as_str()) {
                fixture_pin_failures
                    .push("baseline digest does not match the lock file".to_string());
            }
            candidate_pin_verified =
                candidate_digest.as_deref() == Some(pins.candidate_sha256.as_str());
            if verifier_receipt.as_deref() != Some(pins.verifier_receipt_sha256.as_str()) {
                fixture_pin_failures
                    .push("verifier receipt does not match the lock file".to_string());
            }
            if provenance_digest != pins.provenance_sha256 {
                fixture_pin_failures
                    .push("suite provenance digest does not match the lock file".to_string());
            }
            fixture_pin_failures.is_empty()
        }
        None => {
            fixture_pin_failures.push("no lock-file pins declared".to_string());
            false
        }
    };
    let mut pin_failures = fixture_pin_failures;
    if candidate_pin_scope == CandidatePinScope::LockFile && !candidate_pin_verified {
        pin_failures.push("candidate digest does not match the lock file".to_string());
    }
    let pins_verified = fixture_pins_verified
        && (candidate_pin_scope == CandidatePinScope::ProposalNotInLock || candidate_pin_verified);

    let anchor_manifest_matches_fixture = suite
        .pins
        .as_ref()
        .is_some_and(|pins| pins.anchor_manifest_sha256 == anchor_manifest_digest);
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

    let parent_pid = std::process::id();
    let topology_failures = cases
        .iter()
        .filter(|case| {
            case.baseline_topology_verified == Some(false)
                || case.candidate_topology_verified == Some(false)
        })
        .count();
    let measured_topology = measured
        .iter()
        .filter(|case| {
            case.baseline_topology_verified == Some(true)
                && case.candidate_topology_verified == Some(true)
        })
        .count();
    let candidate_in_parent = cases.iter().any(|case| {
        case.candidate_worker_pid == Some(parent_pid)
            || case.candidate_runner_pid == Some(parent_pid)
    });
    let verifier_execution = if candidate_in_parent {
        "in_process"
    } else if topology_failures == 0 && measured_topology == measured.len() && !measured.is_empty()
    {
        "separate_process"
    } else {
        "unverified_process_topology"
    };
    let candidate_runs_in_verifier_process = candidate_in_parent;

    let mut c3_blockers = Vec::new();
    if gate_declared == 0 || gate.total == 0 {
        c3_blockers.push("gate split produced no usable measurement".to_string());
    } else if gate_gain <= 0 {
        c3_blockers.push("gate gain is not positive".to_string());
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
    if !transfer_family_disjoint {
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
    if verifier_execution != "separate_process" {
        c3_blockers.push(format!(
            "process topology is not verifiably separate: {verifier_execution}"
        ));
    }
    if !security_events.is_empty() {
        c3_blockers.push(format!(
            "{} process-topology security event(s)",
            security_events.len()
        ));
    }

    let mut c3_qualifiers = Vec::new();
    if anchor_direction_only {
        c3_qualifiers.push(
            "anchor retention is direction-only: the fixture is synthetic and not a frozen hold-out"
                .to_string(),
        );
    }
    c3_qualifiers.push(
        "process isolation is local same-UID isolation, not an OS sandbox; expected values are computed in the verifier parent and are not stored in the fixture or report"
            .to_string(),
    );
    c3_qualifiers.push(
        "the inner worker shares a process with candidate code, so candidate code can write the single allowed inner result line; because no answer key is stored, forging a PASS requires computing the correct result"
            .to_string(),
    );

    // Sequential veto as in RES-0. Any anchor regression rejects. Missing or
    // stale lock pins, a non-independent verifier, an unmeasured anchor, a
    // non-shared change, or any measurement failure caps the claim at C1.
    // C3 additionally requires positive gate and transfer gains, disjoint
    // transfer families, an explicit `same_source = false`, and observed
    // process isolation between the candidate and the verifier.
    let local_evidence_ok = integrity
        && independent_verifier
        && anchor_measured
        && shared_change
        && measurement_failures.is_empty()
        && verifier_execution == "separate_process";
    let (claim_grade, decision) = if measured.is_empty() || gate_declared == 0 || gate.total == 0 {
        (ClaimGrade::Unscored, Decision::Unscored)
    } else if gate_gain <= 0 {
        (ClaimGrade::C0, Decision::Reject)
    } else if !anchor_regressions.is_empty() {
        (ClaimGrade::Reject, Decision::Reject)
    } else if !local_evidence_ok {
        (ClaimGrade::C1, Decision::Accept)
    } else if c3_blockers.is_empty() {
        (ClaimGrade::C3, Decision::Accept)
    } else {
        (ClaimGrade::C2, Decision::Accept)
    };

    let provenance = "fixture-declared; expected values are computed at run time by the Rust verifier parent from pinned inputs and a pinned reference id, and are never stored in the fixture, lock file or report; the lock file is a drift check, not external attestation; candidate and baseline code run in nested worker processes behind a trusted runner, but this is local same-UID process isolation, not an OS sandbox, and independence flags are not externally attested".to_string();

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
    confounders.push(
        "process isolation is local and same-UID; filesystem and network are not isolated"
            .to_string(),
    );
    confounders.push(
        "provenance and independence flags are fixture-declared with no external attestation"
            .to_string(),
    );
    let attribution = IsolatedAttributionReport {
        single_change: shared_change,
        confounders,
        deviations: vec![
            "provenance and independence flags are fixture-declared, not externally attested"
                .to_string(),
            "anchor manifest is a lock-file drift check, not external attestation".to_string(),
            "candidate code runs in a nested worker behind a trusted runner, but local process isolation is not an OS sandbox"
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
    if claim_grade == ClaimGrade::Unscored {
        scope_parts.push(format!(
            "UNSCORED: no gate case produced a usable measurement ({} measurement failure(s)); UNSCORED is not FAIL",
            measurement_failures.len()
        ));
    }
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
            "{} measurement failures excluded and claim cannot exceed C1",
            measurement_failures.len()
        ));
    }
    scope_parts.push(
        format!(
            "candidate and baseline code executed in nested python3 workers behind a trusted runner; the verifier parent computed expected values from pinned inputs and never sent them (verifier_execution={verifier_execution}, candidate_runs_in_verifier_process={candidate_runs_in_verifier_process})"
        ),
    );
    scope_parts.push(
        "local process isolation only: not an OS sandbox; candidate code can still read/write files and use the network; filesystem and network are not isolated"
            .to_string(),
    );
    if !pins_verified {
        scope_parts.push(format!(
            "{} lock-file pin failure(s); claim capped at C1",
            pin_failures.len()
        ));
    }
    scope_parts.push(format!(
        "candidate pin scope: {} (candidate digest is {}verified against the lock file)",
        candidate_pin_scope.as_str(),
        if candidate_pin_verified { "" } else { "not " }
    ));
    if candidate_pin_scope == CandidatePinScope::ProposalNotInLock {
        scope_parts.push(if candidate_pin_verified {
            "candidate is an unpinned proposal: fixture pins were verified against the lock file before evaluation; this proposal happens to match the pinned candidate digest"
                .to_string()
        } else {
            "candidate is an unpinned proposal: fixture pins were verified against the lock file before evaluation, but the candidate digest is not in the lock file"
                .to_string()
        });
    }
    scope_parts.push(format!(
        "anchor manifest matches the lock file (fixture drift check only; sha256 {anchor_manifest_digest})"
    ));
    scope_parts
        .push("attestation: local_process_isolation; evidence level: mechanism_demo".to_string());
    if claim_grade == ClaimGrade::C1 {
        scope_parts.push(format!(
            "claim capped at C1 (blockers: {})",
            c3_blockers.join("; ")
        ));
    }
    if claim_grade == ClaimGrade::C3 && !c3_qualifiers.is_empty() {
        scope_parts.push(format!("C3 qualifiers: {}", c3_qualifiers.join("; ")));
    }
    scope_parts.push(
        "independence and provenance flags are fixture-declared; not a public benchmark or model-capability claim"
            .to_string(),
    );
    scope_parts.push(provenance.clone());
    let scope = scope_parts.join("; ");

    Ok(IsolatedSuiteReport {
        schema_version: "res0-isolated-3".to_string(),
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
        attestation: "local_process_isolation".to_string(),
        evidence_level: "mechanism_demo".to_string(),
        baseline_digest,
        candidate_digest,
        verifier_receipt,
        pins_verified,
        pin_failures,
        fixture_pins_verified,
        candidate_pin_verified,
        candidate_pin_scope: candidate_pin_scope.as_str().to_string(),
        anchor_manifest_sha256: Some(anchor_manifest_digest),
        anchor_manifest_matches_fixture,
        anchor_manifest_scope: "fixture_drift_check_only".to_string(),
        provenance_digest: Some(provenance_digest),
        verifier_execution: verifier_execution.to_string(),
        candidate_runs_in_verifier_process,
        verifier_isolation_scope:
            "verifier_parent -> trusted_runner -> candidate_worker; expected values are computed in the verifier parent and never sent to the worker; candidate stdout/stderr are captured by the trusted runner and not relayed; multiple or candidate-shaped result lines are rejected; same UID local process isolation, not an OS sandbox (filesystem and network are not isolated)"
                .to_string(),
        worker_protocol:
            "python3 -s -B -c <trusted_runner> <module> <timeout_ms> <inner_script>; the verifier parent sends only {function,args} on stdin; the trusted runner spawns a nested python3 -s -B -c inner worker, validates exactly one inner JSON response, and relays one status line; expected values are computed in the Rust parent from pinned inputs and never sent to or stored for the worker"
                .to_string(),
        process_topology:
            "verifier_parent -> trusted_runner -> candidate_worker; verified from runner/worker pids reported on the result channel"
                .to_string(),
        c3_blockers,
        c3_qualifiers,
        security_events,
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

fn case_families(suite: &IsolatedSuite, split: Split) -> Vec<String> {
    let mut families = Vec::new();
    for case in suite.cases.iter().filter(|case| case.split == split) {
        if !families.contains(&case.family) {
            families.push(case.family.clone());
        }
    }
    families
}

/// Compact JSON text for a value, used as the canonical payload in the
/// verifier receipt and the anchor manifest.
fn canonical_json(value: &Value) -> String {
    serde_json::to_string(value).expect("JSON values are serializable")
}

fn push_field(material: &mut String, label: &str, value: &str) {
    material.push_str(&format!(
        "{}:{}:{}:{};",
        label.len(),
        label,
        value.len(),
        value
    ));
}

/// Append one length-prefixed `(case_id, split, family, function, args)`
/// entry. Length prefixes keep case boundaries unambiguous. Expected values
/// are deliberately not part of the fixture or the receipt: they are computed
/// by the trusted reference at run time from these inputs.
fn push_manifest_entry(material: &mut String, case: &IsolatedSuiteCase) {
    let args = canonical_json(&Value::Array(case.args.clone()));
    material.push_str(&format!(
        "{}:{}:{}:{}:{}:{}:{}:{}:{}:{};",
        case.case_id.len(),
        case.case_id,
        case.split.as_str().len(),
        case.split.as_str(),
        case.family.len(),
        case.family,
        case.function.len(),
        case.function,
        args.len(),
        args
    ));
}

/// SHA-256 of the length-prefixed canonical serialization of the reference id
/// and `(case_id, split, family, function, args)` for every case in fixture
/// order.
pub fn verifier_receipt(suite: &IsolatedSuite) -> Option<String> {
    if suite.cases.is_empty()
        || suite
            .cases
            .iter()
            .all(|case| case.function.trim().is_empty())
    {
        return None;
    }
    let mut material = String::new();
    push_field(&mut material, "reference", REFERENCE_ID);
    for case in &suite.cases {
        push_manifest_entry(&mut material, case);
    }
    Some(sha256_hex(&material))
}

/// SHA-256 of the same length-prefixed encoding restricted to anchor cases, in
/// fixture order.
pub fn anchor_manifest_sha256(suite: &IsolatedSuite) -> String {
    let mut material = String::new();
    push_field(&mut material, "reference", REFERENCE_ID);
    for case in suite
        .cases
        .iter()
        .filter(|case| case.split == Split::Anchor)
    {
        push_manifest_entry(&mut material, case);
    }
    sha256_hex(&material)
}

/// Suite-level provenance digest: source/license/module/verifier, the
/// fixture-declared independence flags, the reference id, and every case entry.
pub fn provenance_sha256(suite: &IsolatedSuite) -> String {
    let mut material = String::new();
    push_field(&mut material, "source", &suite.source);
    push_field(&mut material, "license", &suite.license);
    push_field(&mut material, "module", &suite.module);
    push_field(&mut material, "verifier", &suite.verifier);
    push_field(
        &mut material,
        "independent_verifier",
        if suite.independent_verifier {
            "true"
        } else {
            "false"
        },
    );
    push_field(
        &mut material,
        "same_source",
        if suite.same_source { "true" } else { "false" },
    );
    push_field(
        &mut material,
        "shared_change",
        if suite.shared_change { "true" } else { "false" },
    );
    push_field(
        &mut material,
        "anchor_frozen",
        if suite.anchor_frozen { "true" } else { "false" },
    );
    push_field(&mut material, "reference", REFERENCE_ID);
    for case in &suite.cases {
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

fn invalid_case(case_id: &str, reason: impl Into<String>) -> IsolatedSuiteError {
    IsolatedSuiteError::InvalidCase {
        case_id: case_id.to_string(),
        reason: reason.into(),
    }
}

/// Mimic Python `int(Decimal(str(value)))`: parse a decimal string and
/// truncate toward zero. Exponent notation is rejected rather than guessed.
fn truncating_int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (negative, rest) = match trimmed.as_bytes().first()? {
        b'-' => (true, &trimmed[1..]),
        b'+' => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if rest.contains(['e', 'E']) {
        return None;
    }
    let integer_part = rest.split('.').next().unwrap_or("");
    let magnitude: i64 = if integer_part.is_empty() {
        if rest.starts_with('.') {
            0
        } else {
            return None;
        }
    } else {
        if !integer_part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        integer_part.parse().ok()?
    };
    Some(if negative { -magnitude } else { magnitude })
}

fn plain_int(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

fn argument<'a>(
    arguments: &'a [String],
    index: usize,
    case_id: &str,
) -> Result<&'a str, IsolatedSuiteError> {
    arguments
        .get(index)
        .map(String::as_str)
        .ok_or_else(|| invalid_case(case_id, format!("expected argument #{index}")))
}

/// Trusted reference implementation for the synthetic fixture families. The
/// candidate must reproduce these semantics to pass; there is no answer table
/// to read.
fn reference_result(case: &IsolatedSuiteCase) -> Result<Value, IsolatedSuiteError> {
    let mut arguments = Vec::with_capacity(case.args.len());
    for value in &case.args {
        match value {
            Value::String(text) => arguments.push(text.clone()),
            Value::Number(number) => arguments.push(number.to_string()),
            _ => {
                return Err(invalid_case(
                    &case.case_id,
                    "arguments must be JSON strings or numbers",
                ));
            }
        }
    }
    let case_id = case.case_id.as_str();
    let result = match case.function.as_str() {
        "add" => {
            let left = truncating_int(argument(&arguments, 0, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "add argument 0 is not a truncatable decimal")
            })?;
            let right = truncating_int(argument(&arguments, 1, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "add argument 1 is not a truncatable decimal")
            })?;
            let sum = left
                .checked_add(right)
                .ok_or_else(|| invalid_case(case_id, "add overflows the reference integer"))?;
            json!(sum)
        }
        "repeat" => {
            let count = truncating_int(argument(&arguments, 1, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "repeat count is not a truncatable decimal")
            })?;
            if count <= 0 {
                json!("")
            } else {
                let count = usize::try_from(count)
                    .map_err(|_| invalid_case(case_id, "repeat count does not fit usize"))?;
                if count > 1_000_000 {
                    return Err(invalid_case(case_id, "repeat count exceeds the demo limit"));
                }
                json!(argument(&arguments, 0, case_id)?.repeat(count))
            }
        }
        "day_offset" => {
            let day = plain_int(argument(&arguments, 0, case_id)?)
                .ok_or_else(|| invalid_case(case_id, "day argument is not a plain integer"))?;
            let offset = truncating_int(argument(&arguments, 1, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "day_offset argument is not a truncatable decimal")
            })?;
            let total = day.checked_add(offset).ok_or_else(|| {
                invalid_case(case_id, "day_offset overflows the reference integer")
            })?;
            json!(total)
        }
        "scale" => {
            let value = truncating_int(argument(&arguments, 0, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "scale argument 0 is not a truncatable decimal")
            })?;
            let factor = truncating_int(argument(&arguments, 1, case_id)?).ok_or_else(|| {
                invalid_case(case_id, "scale argument 1 is not a truncatable decimal")
            })?;
            let product = value
                .checked_mul(factor)
                .ok_or_else(|| invalid_case(case_id, "scale overflows the reference integer"))?;
            json!(product)
        }
        other => {
            return Err(invalid_case(
                case_id,
                format!("unsupported reference function {other}"),
            ));
        }
    };
    Ok(result)
}

fn worker_request(function: &str, args: &[Value]) -> Value {
    json!({
        "function": function,
        "args": args,
    })
}

#[derive(Debug, Clone)]
struct RunnerResult {
    ok: bool,
    result: Option<Value>,
    error: Option<String>,
    runner_pid: u32,
    runner_ppid: u32,
    worker_pid: u32,
    worker_reported_pid: Option<u32>,
    worker_reported_ppid: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
struct StartedWorker {
    worker_pid: u32,
}

#[derive(Debug, Default)]
struct ParsedWorkerOutput {
    started: Option<StartedWorker>,
    response: Option<RunnerResult>,
    measurement_failure: Option<String>,
    error: Option<String>,
}

fn json_u32(object: &serde_json::Map<String, Value>, key: &str) -> Option<u32> {
    object
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

fn parse_ok_response(object: &serde_json::Map<String, Value>) -> Result<RunnerResult, String> {
    let ok = object
        .get("ok")
        .and_then(Value::as_bool)
        .ok_or_else(|| "ok response without a boolean ok field".to_string())?;
    let runner_pid = json_u32(object, "runner_pid")
        .ok_or_else(|| "ok response without runner_pid".to_string())?;
    let runner_ppid = json_u32(object, "runner_ppid")
        .ok_or_else(|| "ok response without runner_ppid".to_string())?;
    let worker_pid = json_u32(object, "worker_pid")
        .ok_or_else(|| "ok response without worker_pid".to_string())?;
    Ok(RunnerResult {
        ok,
        result: object.get("result").cloned(),
        error: object
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string),
        runner_pid,
        runner_ppid,
        worker_pid,
        worker_reported_pid: json_u32(object, "worker_reported_pid"),
        worker_reported_ppid: json_u32(object, "worker_reported_ppid"),
    })
}

/// Parse the trusted runner's status lines. Exactly one terminal response is
/// allowed. A JSON object that looks like a candidate response (`ok` boolean
/// without `status`) is rejected outright: it must never reach this channel.
fn parse_worker_output(stdout: &str) -> ParsedWorkerOutput {
    let mut parsed = ParsedWorkerOutput::default();
    let mut terminal_count = 0;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(object) = value.as_object() else {
            continue;
        };
        let Some(status) = object.get("status").and_then(Value::as_str) else {
            if object.get("ok").and_then(Value::as_bool).is_some() {
                parsed.error = Some(
                    "unexpected candidate-shaped result line on the verifier result channel"
                        .to_string(),
                );
            }
            continue;
        };
        match status {
            "started" => {
                if let Some(worker_pid) = json_u32(object, "worker_pid") {
                    parsed.started = Some(StartedWorker { worker_pid });
                } else {
                    parsed.error = Some("started line without worker_pid".to_string());
                }
            }
            "ok" => {
                terminal_count += 1;
                match parse_ok_response(object) {
                    Ok(response) => parsed.response = Some(response),
                    Err(reason) => parsed.error = Some(reason),
                }
            }
            "measurement_failure" => {
                terminal_count += 1;
                parsed.measurement_failure = Some(
                    object
                        .get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or("worker measurement failure")
                        .to_string(),
                );
            }
            other => {
                parsed.error = Some(format!("unknown trusted-runner status {other}"));
            }
        }
    }
    if terminal_count > 1 {
        parsed.error =
            Some("multiple terminal worker responses on the verifier result channel".to_string());
        parsed.response = None;
        parsed.measurement_failure = None;
    }
    parsed
}

struct WorkerRun {
    outcome: CaseOutcome,
    passed: bool,
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
    result: Option<Value>,
    error: Option<String>,
    topology_verified: Option<bool>,
    runner_pid: Option<u32>,
    worker_pid: Option<u32>,
    worker_ppid: Option<u32>,
    security_events: Vec<String>,
}

impl WorkerRun {
    fn measurement_failure(message: String) -> Self {
        Self {
            outcome: CaseOutcome::MeasurementFailure,
            passed: false,
            exit_code: None,
            stdout: String::new(),
            stderr: message,
            result: None,
            error: None,
            topology_verified: None,
            runner_pid: None,
            worker_pid: None,
            worker_ppid: None,
            security_events: Vec::new(),
        }
    }
}

struct PreparedCase {
    case_dir: PathBuf,
    baseline_dir: PathBuf,
    candidate_dir: PathBuf,
}

fn prepare_case(
    root: &Path,
    index: usize,
    module: &str,
    baseline_code: &str,
    candidate_code: &str,
) -> Result<PreparedCase, IsolatedSuiteError> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let case_dir = root.join(format!("case-{index:02}-{nanos}"));
    let baseline_dir = case_dir.join("baseline");
    let candidate_dir = case_dir.join("candidate");
    for dir in [&baseline_dir, &candidate_dir] {
        fs::create_dir_all(dir).map_err(|error| {
            IsolatedSuiteError::Io(format!("create {}: {error}", dir.display()))
        })?;
    }
    fs::write(baseline_dir.join(format!("{module}.py")), baseline_code)
        .map_err(|error| IsolatedSuiteError::Io(format!("write baseline {module}.py: {error}")))?;
    fs::write(candidate_dir.join(format!("{module}.py")), candidate_code)
        .map_err(|error| IsolatedSuiteError::Io(format!("write candidate {module}.py: {error}")))?;
    Ok(PreparedCase {
        case_dir,
        baseline_dir,
        candidate_dir,
    })
}

fn spawn_reader<R>(mut reader: R) -> thread::JoinHandle<Vec<u8>>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut limited = reader.by_ref().take(MAX_WORKER_OUTPUT);
        let _ = limited.read_to_end(&mut buffer);
        buffer
    })
}

#[cfg(unix)]
fn kill_process_group(pid: u32) {
    let group = format!("-{pid}");
    let _ = Command::new("kill")
        .args(["-KILL", "--", &group])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_process_group(_pid: u32) {}

fn worker_command(dir: &Path, module: &str, timeout: Duration) -> Command {
    let timeout_ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    let mut command = Command::new(crate::provenance::python3_executable());
    command
        .args(["-s", "-B", "-c", TRUSTED_RUNNER_SCRIPT])
        .arg(module)
        .arg(timeout_ms.to_string())
        .arg(INNER_WORKER_SCRIPT)
        .current_dir(dir)
        .env_clear()
        .env("PWD", dir)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    for key in ["LANG", "LC_ALL", "LC_CTYPE", "TMPDIR"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
}

fn run_worker(
    dir: &Path,
    module: &str,
    case: &IsolatedSuiteCase,
    expected: &Value,
    timeout: Duration,
) -> WorkerRun {
    let request = worker_request(&case.function, &case.args);
    let request_text = serde_json::to_string(&request).expect("worker request is serializable");
    let mut child = match worker_command(dir, module, timeout).spawn() {
        Ok(child) => child,
        Err(error) => {
            return WorkerRun::measurement_failure(format!("spawn python3: {error}"));
        }
    };
    let child_pid = child.id();

    if let Some(mut stdin) = child.stdin.take()
        && let Err(error) = stdin.write_all(request_text.as_bytes())
    {
        kill_process_group(child_pid);
        let _ = child.kill();
        let _ = child.wait();
        return WorkerRun::measurement_failure(format!("write worker stdin: {error}"));
    }

    let stdout_handle = child.stdout.take().map(spawn_reader);
    let stderr_handle = child.stderr.take().map(spawn_reader);

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    kill_process_group(child_pid);
                    let _ = child.kill();
                    break child.wait().ok();
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                kill_process_group(child_pid);
                let _ = child.kill();
                break child.wait().ok();
            }
        }
    };

    let stdout = stdout_handle
        .map(|handle| String::from_utf8_lossy(&handle.join().unwrap_or_default()).into_owned())
        .unwrap_or_default();
    let stderr = stderr_handle
        .map(|handle| String::from_utf8_lossy(&handle.join().unwrap_or_default()).into_owned())
        .unwrap_or_default();

    let parsed = parse_worker_output(&stdout);
    // The runner is gone; kill its inner worker session if it started one.
    if let Some(started) = parsed.started {
        kill_process_group(started.worker_pid);
    }
    // Best-effort cleanup of any descendants left in the runner's group.
    kill_process_group(child_pid);

    let exit_code = status.and_then(|status| status.code());
    if timed_out {
        let mut run = WorkerRun::measurement_failure(format!(
            "worker timed out after {}ms",
            timeout.as_millis()
        ));
        run.exit_code = exit_code;
        run.stdout = truncate(stdout);
        run.stderr = truncate(stderr);
        if let Some(started) = parsed.started {
            run.worker_pid = Some(started.worker_pid);
        }
        return run;
    }
    if let Some(error) = parsed.error {
        let mut run = WorkerRun::measurement_failure(error.clone());
        run.exit_code = exit_code;
        run.stdout = truncate(stdout);
        run.stderr = truncate(stderr);
        if error.contains("candidate-shaped") || error.contains("multiple terminal") {
            run.security_events
                .push(format!("case {}: {error}", case.case_id));
        }
        return run;
    }
    if let Some(reason) = parsed.measurement_failure {
        let mut run = WorkerRun::measurement_failure(reason);
        run.exit_code = exit_code;
        run.stdout = truncate(stdout);
        run.stderr = truncate(stderr);
        return run;
    }
    let Some(response) = parsed.response else {
        let mut run =
            WorkerRun::measurement_failure("worker produced no usable JSON response".to_string());
        run.exit_code = exit_code;
        run.stdout = truncate(stdout);
        run.stderr = truncate(stderr);
        return run;
    };

    let topology_verified = response.runner_pid != std::process::id()
        && response.runner_ppid == std::process::id()
        && response.worker_pid != std::process::id()
        && response.worker_reported_pid == Some(response.worker_pid)
        && response.worker_reported_ppid == Some(response.runner_pid);
    let mut security_events = Vec::new();
    if !topology_verified {
        security_events.push(format!(
            "case {}: unexpected process topology (parent {}, runner {}/{}, worker {}/{})",
            case.case_id,
            std::process::id(),
            response.runner_pid,
            response.runner_ppid,
            response.worker_pid,
            response
                .worker_reported_ppid
                .map_or_else(|| "unknown".to_string(), |pid| pid.to_string())
        ));
    }

    let (outcome, result, error) = if !topology_verified {
        (
            CaseOutcome::MeasurementFailure,
            None,
            Some("worker process topology could not be verified".to_string()),
        )
    } else if response.ok {
        let passed = response.result.as_ref() == Some(expected);
        (
            if passed {
                CaseOutcome::Passed
            } else {
                CaseOutcome::Failed
            },
            response.result,
            None,
        )
    } else {
        (CaseOutcome::Failed, None, response.error)
    };

    WorkerRun {
        outcome,
        passed: outcome == CaseOutcome::Passed,
        exit_code,
        stdout: truncate(stdout),
        stderr: truncate(stderr),
        result,
        error,
        topology_verified: Some(topology_verified),
        runner_pid: Some(response.runner_pid),
        worker_pid: Some(response.worker_pid),
        worker_ppid: response.worker_reported_ppid,
        security_events,
    }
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
        IsolatedSuite, IsolatedSuiteCase, IsolatedSuiteError, anchor_manifest_sha256,
        parse_worker_output, provenance_sha256, reference_result, sha256_hex, verifier_receipt,
        worker_request,
    };
    use crate::model::Split;
    use serde_json::json;

    fn case(
        case_id: &str,
        split: Split,
        function: &str,
        args: Vec<serde_json::Value>,
    ) -> IsolatedSuiteCase {
        IsolatedSuiteCase {
            case_id: case_id.to_string(),
            split,
            family: "f".to_string(),
            function: function.to_string(),
            args,
        }
    }

    fn suite_with(cases: Vec<IsolatedSuiteCase>) -> IsolatedSuite {
        IsolatedSuite {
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

    #[test]
    fn worker_request_carries_only_function_and_args() {
        let request = worker_request("add", &[json!("1.5"), json!("2.5")]);
        let text = serde_json::to_string(&request).expect("request serializes");
        assert!(text.contains("\"function\":\"add\""));
        assert!(text.contains("\"args\":[\"1.5\",\"2.5\"]"));
        assert!(!text.contains("expected"));
        assert_eq!(request.as_object().map(|object| object.len()), Some(2));
    }

    #[test]
    fn worker_output_requires_exactly_one_terminal_status_line() {
        let stdout = "noise\n{\"status\":\"started\",\"runner_pid\":10,\"runner_ppid\":9,\"worker_pid\":11}\n{\"status\":\"ok\",\"ok\":false,\"error\":\"ValueError: x\",\"runner_pid\":10,\"runner_ppid\":9,\"worker_pid\":11,\"worker_reported_pid\":11,\"worker_reported_ppid\":10}\n";
        let parsed = parse_worker_output(stdout);
        assert!(parsed.error.is_none());
        assert_eq!(parsed.started.map(|started| started.worker_pid), Some(11));
        let response = parsed.response.expect("response parsed");
        assert!(!response.ok);
        assert_eq!(response.error.as_deref(), Some("ValueError: x"));

        let ok = parse_worker_output(
            "{\"status\":\"ok\",\"ok\":true,\"result\":3,\"runner_pid\":10,\"runner_ppid\":9,\"worker_pid\":11}\n",
        );
        assert!(ok.error.is_none());
        assert_eq!(ok.response.expect("response").result, Some(json!(3)));

        let none = parse_worker_output("plain text");
        assert!(none.response.is_none());
        assert!(none.error.is_none());

        let candidate_shaped = parse_worker_output("{\"ok\":true,\"result\":9007199254740993}");
        assert!(
            candidate_shaped
                .error
                .as_deref()
                .is_some_and(|error| error.contains("candidate-shaped"))
        );

        let duplicate = parse_worker_output(
            "{\"status\":\"ok\",\"ok\":true,\"result\":3,\"runner_pid\":10,\"runner_ppid\":9,\"worker_pid\":11}\n{\"status\":\"ok\",\"ok\":true,\"result\":3,\"runner_pid\":10,\"runner_ppid\":9,\"worker_pid\":11}\n",
        );
        assert!(
            duplicate
                .error
                .as_deref()
                .is_some_and(|error| error.contains("multiple terminal"))
        );
    }

    #[test]
    fn reference_matches_fixture_semantics() {
        let add = case("g", Split::Gate, "add", vec![json!("1.5"), json!("2.5")]);
        assert_eq!(reference_result(&add), Ok(json!(3)));
        let truncating = case("g", Split::Gate, "add", vec![json!("0.9"), json!("0.1")]);
        assert_eq!(reference_result(&truncating), Ok(json!(0)));
        let large = case(
            "a",
            Split::Anchor,
            "add",
            vec![json!("9007199254740993"), json!("0")],
        );
        assert_eq!(reference_result(&large), Ok(json!(9007199254740993i64)));
        let repeat = case("g", Split::Gate, "repeat", vec![json!("ab"), json!("3.0")]);
        assert_eq!(reference_result(&repeat), Ok(json!("ababab")));
        let truncating_repeat = case("g", Split::Gate, "repeat", vec![json!("x"), json!("0.5")]);
        assert_eq!(reference_result(&truncating_repeat), Ok(json!("")));
        let day = case(
            "g",
            Split::Gate,
            "day_offset",
            vec![json!("10"), json!("2.5")],
        );
        assert_eq!(reference_result(&day), Ok(json!(12)));
        let scale = case(
            "t",
            Split::Transfer,
            "scale",
            vec![json!("3"), json!("2.5")],
        );
        assert_eq!(reference_result(&scale), Ok(json!(6)));
        assert_eq!(
            reference_result(&case("x", Split::Gate, "unknown", vec![])),
            Err(IsolatedSuiteError::InvalidCase {
                case_id: "x".to_string(),
                reason: "unsupported reference function unknown".to_string()
            })
        );
    }

    #[test]
    fn verifier_receipt_binds_function_and_args() {
        let base = suite_with(vec![case(
            "a",
            Split::Gate,
            "add",
            vec![json!("1"), json!("2")],
        )]);
        let receipt = verifier_receipt(&base);
        assert!(receipt.is_some());
        assert_eq!(receipt, verifier_receipt(&base));

        let mut changed_function = base.clone();
        changed_function.cases[0].function = "scale".to_string();
        assert_ne!(receipt, verifier_receipt(&changed_function));

        let mut changed_args = base.clone();
        changed_args.cases[0].args = vec![json!("1"), json!("3")];
        assert_ne!(receipt, verifier_receipt(&changed_args));

        assert_eq!(verifier_receipt(&suite_with(vec![])), None);
        assert_eq!(
            verifier_receipt(&suite_with(vec![case("a", Split::Gate, "   ", vec![],)])),
            None
        );
    }

    #[test]
    fn anchor_manifest_binds_only_anchor_cases_and_pins_are_fail_closed() {
        let mut suite = suite_with(vec![
            case("g", Split::Gate, "add", vec![json!("1")]),
            case("a1", Split::Anchor, "add", vec![json!("1")]),
            case("a2", Split::Anchor, "add", vec![json!("2")]),
        ]);
        let manifest = anchor_manifest_sha256(&suite);
        assert_eq!(manifest.len(), 64);
        assert_eq!(manifest, anchor_manifest_sha256(&suite));

        let mut gate_changed = suite.clone();
        gate_changed.cases[0].args = vec![json!("9")];
        assert_eq!(manifest, anchor_manifest_sha256(&gate_changed));

        let mut anchor_changed = suite.clone();
        anchor_changed.cases[1].args = vec![json!("9")];
        assert_ne!(manifest, anchor_manifest_sha256(&anchor_changed));

        assert_eq!(
            suite.verify_anchor_manifest(),
            Err(IsolatedSuiteError::AnchorManifestMissing)
        );
        suite.refresh_pins();
        assert_eq!(
            suite.verify_anchor_manifest(),
            Ok(anchor_manifest_sha256(&suite))
        );
        assert_eq!(
            suite.pins.as_ref().expect("pins set").baseline_sha256,
            sha256_hex("b")
        );

        let declared = suite
            .pins
            .as_ref()
            .expect("pins set")
            .anchor_manifest_sha256
            .clone();
        suite.cases[1].args = vec![json!("7")];
        match suite.verify_anchor_manifest() {
            Err(IsolatedSuiteError::AnchorManifestMismatch {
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
    fn provenance_digest_binds_fixture_flags_and_cases() {
        let mut suite = suite_with(vec![case(
            "a",
            Split::Gate,
            "add",
            vec![json!("1"), json!("2")],
        )]);
        let base = provenance_sha256(&suite);
        assert_eq!(base.len(), 64);

        suite.same_source = true;
        assert_ne!(base, provenance_sha256(&suite));

        suite.same_source = false;
        suite.anchor_frozen = true;
        assert_ne!(base, provenance_sha256(&suite));

        suite.anchor_frozen = false;
        suite.cases[0].args = vec![json!("2"), json!("3")];
        assert_ne!(base, provenance_sha256(&suite));
    }
}
