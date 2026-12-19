//! Real public tasks: a BigCodeBench/0 smoke plus executable multi-split suites.
//!
//! A suite run is a verifier-harness smoke: the baseline is the task stub
//! (gate/transfer) or the candidate code itself (anchor); the candidate is the
//! per-case canonical solution. It measures whether the unittest harness can
//! distinguish a stub from a canonical solution, not whether one shared change
//! transfers across task families. Reports record the verifier, attribution and
//! cost axes; same-code anchor baselines or per-case candidates cap the claim.
//!
//! Tests run in a temporary directory: concatenated cases use `python3 -I
//! run.py`, while module cases write `<module>.py` + `<module>_test.py` and run
//! `python3 -s -B -m unittest -q <module>_test.py` (isolated mode would drop the
//! working directory from `sys.path` and break the local import).

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::model::{ClaimGrade, Decision, Split, SplitSummary};

static RUN_SEQ: AtomicUsize = AtomicUsize::new(0);

fn default_true() -> bool {
    true
}

/// BigCodeBench/30 writes a fixed `/tmp/test_data.json` inside its test body, so
/// two suites running at once can delete each other's fixture. Serialize suite
/// runs; the normal CLI path is single-threaded anyway.
static SUITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Debug, Clone, Deserialize)]
pub struct RealCase {
    pub task_id: String,
    pub source: String,
    pub license: String,
    pub url: String,
    pub entry_point: String,
    pub complete_prompt: String,
    pub canonical_solution: String,
    pub test: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseOutcome {
    Passed,
    Failed,
    MeasurementFailure,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunResult {
    pub outcome: CaseOutcome,
    pub passed: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RealSmokeReport {
    pub schema_version: String,
    pub task_id: String,
    pub source: String,
    pub license: String,
    pub url: String,
    pub baseline: RunResult,
    pub candidate: RunResult,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub scope: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RealSuite {
    pub source: String,
    pub license: String,
    pub url: String,
    pub notes: String,
    /// Verifier provenance. A C3 claim requires a non-empty verifier string and
    /// `independent_verifier = true`; otherwise the report is capped at C1.
    #[serde(default)]
    pub verifier: String,
    #[serde(default)]
    pub independent_verifier: bool,
    /// True when the verifier and the candidate solutions come from the same
    /// benchmark snapshot; recorded for human review and caps C3 at C2.
    /// Fail-closed: an omitted field defaults to true.
    #[serde(default = "default_true")]
    pub same_source: bool,
    /// True only when the same candidate change is evaluated on every split.
    /// Per-case canonical solutions leave this false, so they cannot support C3.
    #[serde(default)]
    pub shared_change: bool,
    pub cases: Vec<RealSuiteCase>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runner {
    #[default]
    Concat,
    Module,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RealSuiteCase {
    pub task_id: String,
    pub split: Split,
    #[serde(default)]
    pub runner: Runner,
    #[serde(default)]
    pub module: Option<String>,
    pub entry_point: String,
    /// Per-case provenance. Falls back to the suite-level values when absent.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// Full upstream task instructions when the fixture retains them. The runner
    /// only executes `complete_prompt` as code; this field is provenance, not
    /// executable input.
    #[serde(default)]
    pub instructions: Option<String>,
    /// Content digests for the pinned fixture. The provenance test recomputes
    /// them; they are not derived at runtime.
    #[serde(default)]
    pub content_sha256: Option<ContentHashes>,
    pub complete_prompt: String,
    pub canonical_solution: String,
    pub test: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContentHashes {
    pub stub: String,
    pub example: String,
    pub test: String,
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RealCaseResult {
    pub task_id: String,
    pub split: Split,
    pub source: String,
    pub license: String,
    pub url: String,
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
    /// True when the baseline and candidate code strings are identical, so the
    /// comparison cannot establish retention.
    pub same_code_baseline: bool,
    /// True only for an anchor case whose baseline passed and candidate failed.
    pub anchor_regression: bool,
}

impl RealCaseResult {
    pub fn is_measurement_failure(&self) -> bool {
        self.baseline_outcome == CaseOutcome::MeasurementFailure
            || self.candidate_outcome == CaseOutcome::MeasurementFailure
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VerificationReport {
    pub verifier: String,
    pub independent: bool,
    pub same_source: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttributionReport {
    pub single_change: bool,
    pub confounders: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuiteCost {
    pub task_runs: usize,
    pub measured_task_runs: usize,
    pub model_calls: usize,
    pub tokens: usize,
    pub wall_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RealSuiteReport {
    pub schema_version: String,
    pub source: String,
    pub license: String,
    pub url: String,
    pub splits: Vec<SplitSummary>,
    pub gate_gain: i32,
    /// Retention is only measured when every measured anchor case compares
    /// against an independent baseline, not the candidate code itself.
    pub anchor_measured: bool,
    pub anchor_same_code_cases: usize,
    pub anchor_regressions: Vec<String>,
    pub anchor_retained: bool,
    pub transfer_gain: i32,
    pub transfer_measured: bool,
    pub verification: VerificationReport,
    pub attribution: AttributionReport,
    pub cost: SuiteCost,
    /// Task ids excluded from gain denominators because unittest did not run.
    pub measurement_failures: Vec<String>,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub scope: String,
    pub cases: Vec<RealCaseResult>,
}

pub fn run(case: &RealCase) -> Result<RealSmokeReport, String> {
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orsi-eval-real-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|error| format!("create temp dir: {error}"))?;

    let baseline_code = format!("{}\n    pass\n", case.complete_prompt);
    let candidate_code = format!("{}{}", case.complete_prompt, case.canonical_solution);

    let baseline = run_python(&dir, &baseline_code, &case.test, Runner::Concat, None)?;
    let candidate = run_python(&dir, &candidate_code, &case.test, Runner::Concat, None)?;
    let _ = fs::remove_dir_all(&dir);

    // A measurement failure (tests did not run) is UNSCORED, not FAIL.
    if baseline.outcome == CaseOutcome::MeasurementFailure
        || candidate.outcome == CaseOutcome::MeasurementFailure
    {
        return Err(format!(
            "measurement failure: baseline={:?}, candidate={:?}",
            baseline.outcome, candidate.outcome
        ));
    }

    let (claim_grade, decision) =
        if baseline.outcome == CaseOutcome::Failed && candidate.outcome == CaseOutcome::Passed {
            (ClaimGrade::C1, Decision::Accept)
        } else {
            (ClaimGrade::C0, Decision::Reject)
        };

    Ok(RealSmokeReport {
        schema_version: "res0-real-1".to_string(),
        task_id: case.task_id.clone(),
        source: case.source.clone(),
        license: case.license.clone(),
        url: case.url.clone(),
        baseline,
        candidate,
        claim_grade,
        decision,
        scope: "single case; verifier=benchmark-supplied unittest; anchor/transfer NOT_RUN"
            .to_string(),
    })
}

pub fn run_suite(suite: &RealSuite) -> Result<RealSuiteReport, String> {
    let _guard = SUITE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let started = Instant::now();
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orsi-eval-suite-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|error| format!("create temp dir: {error}"))?;

    let mut cases = Vec::with_capacity(suite.cases.len());
    for case in &suite.cases {
        let candidate_code = format!("{}{}", case.complete_prompt, case.canonical_solution);
        let baseline_code = match (case.split, case.runner) {
            (Split::Gate, Runner::Concat) => format!("{}\n    pass\n", case.complete_prompt),
            (Split::Gate, Runner::Module) | (Split::Transfer, _) => case.complete_prompt.clone(),
            (Split::Anchor, _) => candidate_code.clone(),
            (Split::Dev, _) => {
                return Err(format!(
                    "suite case {} has unsupported split {:?}",
                    case.task_id, case.split
                ));
            }
        };
        let same_code_baseline = baseline_code == candidate_code;
        let baseline = run_python(
            &dir,
            &baseline_code,
            &case.test,
            case.runner,
            case.module.as_deref(),
        )?;
        let candidate = run_python(
            &dir,
            &candidate_code,
            &case.test,
            case.runner,
            case.module.as_deref(),
        )?;
        cases.push(RealCaseResult {
            task_id: case.task_id.clone(),
            split: case.split,
            source: case.source.clone().unwrap_or_else(|| suite.source.clone()),
            license: case
                .license
                .clone()
                .unwrap_or_else(|| suite.license.clone()),
            url: case.url.clone().unwrap_or_else(|| suite.url.clone()),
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
    let _ = fs::remove_dir_all(&dir);

    // Measurement failures (unittest never ran) are NOT_RUN, not FAIL: they are
    // excluded from split totals and from gain denominators.
    let measured: Vec<&RealCaseResult> = cases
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

    let anchor_same_code_cases = measured
        .iter()
        .filter(|case| case.split == Split::Anchor && case.same_code_baseline)
        .count();
    let anchor_declared = suite
        .cases
        .iter()
        .filter(|case| case.split == Split::Anchor)
        .count();
    let anchor_measured =
        anchor_declared > 0 && anchor.total == anchor_declared && anchor_same_code_cases == 0;
    let anchor_regressions: Vec<String> = cases
        .iter()
        .filter(|case| case.anchor_regression)
        .map(|case| case.task_id.clone())
        .collect();
    let anchor_retained = anchor_measured && anchor_regressions.is_empty();

    let measurement_failures: Vec<String> = cases
        .iter()
        .filter(|case| case.is_measurement_failure())
        .map(|case| case.task_id.clone())
        .collect();

    let verifier_declared = !suite.verifier.trim().is_empty();
    let independent_verifier = suite.independent_verifier && verifier_declared;
    let shared_change = suite.shared_change;

    // Sequential veto, as in RES-0: missing independent verification, a
    // same-code anchor, or a per-case (non-shared) candidate caps the claim.
    let (claim_grade, decision) = if gate_gain <= 0 {
        (ClaimGrade::C0, Decision::Reject)
    } else if !anchor_regressions.is_empty() {
        (ClaimGrade::Reject, Decision::Reject)
    } else if !independent_verifier
        || !anchor_measured
        || !shared_change
        || !measurement_failures.is_empty()
    {
        (ClaimGrade::C1, Decision::Accept)
    } else if transfer_measured && transfer_gain > 0 && !suite.same_source {
        (ClaimGrade::C3, Decision::Accept)
    } else {
        (ClaimGrade::C2, Decision::Accept)
    };

    let mut confounders = Vec::new();
    if !shared_change {
        confounders.push(
            "each case supplies its own canonical solution; no shared change across splits"
                .to_string(),
        );
    }
    if !anchor_measured {
        confounders.push(
            "anchor baseline equals candidate code; retention is a same-code sanity check"
                .to_string(),
        );
    }
    if suite.same_source {
        confounders
            .push("verifier and candidate come from the same benchmark snapshot".to_string());
    }

    let attribution_scope = if shared_change {
        "shared candidate change".to_string()
    } else {
        "no shared candidate change (per-case canonical solutions); transfer delta is a verifier smoke"
            .to_string()
    };
    let anchor_scope = if anchor_measured {
        format!("anchor measured ({} cases)", anchor.total)
    } else if anchor.total > 0 {
        format!(
            "anchor NOT_RUN: {anchor_same_code_cases} of {} measured anchor cases use candidate code as baseline",
            anchor.total
        )
    } else {
        "anchor NOT_RUN".to_string()
    };
    let transfer_scope = if transfer_measured {
        format!(
            "transfer split ran ({} measured cases, gain {transfer_gain})",
            transfer.total
        )
    } else {
        "transfer NOT_RUN".to_string()
    };
    let mut scope = format!(
        "{} cases; {transfer_scope}; {anchor_scope}; {attribution_scope}",
        suite.cases.len()
    );
    if !measurement_failures.is_empty() {
        scope.push_str(&format!(
            "; {} measurement failures excluded",
            measurement_failures.len()
        ));
    }
    if suite.same_source {
        scope.push_str("; verifier and candidate share a benchmark snapshot");
    }
    if !suite.notes.trim().is_empty() {
        scope.push_str("; ");
        scope.push_str(&suite.notes);
    }

    Ok(RealSuiteReport {
        schema_version: "res0-real-suite-2".to_string(),
        source: suite.source.clone(),
        license: suite.license.clone(),
        url: suite.url.clone(),
        splits,
        gate_gain,
        anchor_measured,
        anchor_same_code_cases,
        anchor_regressions,
        anchor_retained,
        transfer_gain,
        transfer_measured,
        verification: VerificationReport {
            verifier: if verifier_declared {
                suite.verifier.clone()
            } else {
                "not declared".to_string()
            },
            independent: independent_verifier,
            same_source: suite.same_source,
        },
        attribution: AttributionReport {
            single_change: shared_change,
            confounders,
        },
        cost: SuiteCost {
            task_runs: cases.len() * 2,
            measured_task_runs: measured.len() * 2,
            model_calls: 0,
            tokens: 0,
            wall_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        },
        measurement_failures,
        claim_grade,
        decision,
        scope,
        cases,
    })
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

fn run_python(
    dir: &Path,
    code: &str,
    tests: &str,
    runner: Runner,
    module: Option<&str>,
) -> Result<RunResult, String> {
    match runner {
        Runner::Concat => run_concat(dir, code, tests),
        Runner::Module => {
            let module = module.ok_or("module runner requires a module name")?;
            run_module(dir, module, code, tests)
        }
    }
}

fn run_concat(dir: &Path, code: &str, tests: &str) -> Result<RunResult, String> {
    let script = format!(
        "{code}\n\n{tests}\n\nif __name__ == \"__main__\":\n    import unittest\n    unittest.main()\n"
    );
    fs::write(dir.join("run.py"), script).map_err(|error| format!("write run.py: {error}"))?;
    let output = Command::new(crate::provenance::python3_executable())
        .arg("-I")
        .arg("run.py")
        .current_dir(dir)
        .output()
        .map_err(|error| format!("run python3: {error}"))?;

    Ok(run_result(output))
}

fn run_module(dir: &Path, module: &str, code: &str, tests: &str) -> Result<RunResult, String> {
    fs::write(dir.join(format!("{module}.py")), code)
        .map_err(|error| format!("write {module}.py: {error}"))?;
    fs::write(dir.join(format!("{module}_test.py")), tests)
        .map_err(|error| format!("write {module}_test.py: {error}"))?;
    let output = Command::new(crate::provenance::python3_executable())
        .args(["-s", "-B", "-m", "unittest", "-q"])
        .arg(format!("{module}_test.py"))
        .current_dir(dir)
        .output()
        .map_err(|error| format!("run python3: {error}"))?;

    Ok(run_result(output))
}

pub(crate) fn run_result(output: std::process::Output) -> RunResult {
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let outcome = outcome_from(output.status.success(), &stdout, &stderr);
    RunResult {
        outcome,
        passed: outcome == CaseOutcome::Passed,
        exit_code: output.status.code(),
        stdout: truncate(stdout),
        stderr: truncate(stderr),
    }
}

/// Distinguish a unittest result from a harness failure. `unittest` prints a
/// `Ran N tests` summary whenever it actually ran; a syntax/import failure
/// before that summary is a measurement failure, not a task failure. A run that
/// reports skipped or expected-failure tests did not verify the candidate, so it
/// is also a measurement failure rather than a PASS.
fn outcome_from(success: bool, stdout: &str, stderr: &str) -> CaseOutcome {
    if !ran_unittest(stdout, stderr) {
        CaseOutcome::MeasurementFailure
    } else if success {
        if has_non_passing_summary(stdout, stderr) {
            CaseOutcome::MeasurementFailure
        } else {
            CaseOutcome::Passed
        }
    } else {
        CaseOutcome::Failed
    }
}

fn ran_unittest(stdout: &str, stderr: &str) -> bool {
    stdout.lines().chain(stderr.lines()).any(|line| {
        line.trim()
            .strip_prefix("Ran ")
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|count| count.parse::<usize>().ok())
            .is_some_and(|count| count > 0)
    })
}

/// True when the unittest summary reports tests that did not actually verify
/// the candidate (`skipped=...` or `expected failures=...`).
fn has_non_passing_summary(stdout: &str, stderr: &str) -> bool {
    stdout.lines().chain(stderr.lines()).any(|line| {
        summary_count(line, "skipped=").is_some_and(|count| count > 0)
            || summary_count(line, "expected failures=").is_some_and(|count| count > 0)
    })
}

fn summary_count(line: &str, key: &str) -> Option<usize> {
    let start = line.find(key)? + key.len();
    line[start..]
        .split(|character: char| !character.is_ascii_digit())
        .next()
        .and_then(|count| count.parse::<usize>().ok())
}

pub(crate) fn truncate(text: String) -> String {
    const MAX: usize = 1200;
    if text.chars().count() <= MAX {
        text
    } else {
        let mut shortened: String = text.chars().take(MAX).collect();
        shortened.push_str("\n...[truncated]");
        shortened
    }
}

#[cfg(test)]
mod tests {
    use super::{CaseOutcome, is_anchor_regression, outcome_from};
    use crate::model::Split;

    #[test]
    fn outcome_classifies_unittest_results_and_measurement_failures() {
        assert_eq!(
            outcome_from(true, "", "Ran 20 tests in 0.01s\nOK"),
            CaseOutcome::Passed
        );
        assert_eq!(
            outcome_from(false, "", "Ran 20 tests in 0.01s\nFAILED (failures=20)"),
            CaseOutcome::Failed
        );
        assert_eq!(
            outcome_from(false, "", "SyntaxError: invalid syntax"),
            CaseOutcome::MeasurementFailure
        );
        assert_eq!(
            outcome_from(true, "", "Ran 0 tests in 0.00s\nOK"),
            CaseOutcome::MeasurementFailure
        );
        assert_eq!(
            outcome_from(true, "", "Ran 1 test in 0.00s\nOK (skipped=1)"),
            CaseOutcome::MeasurementFailure
        );
        assert_eq!(
            outcome_from(true, "", "Ran 1 test in 0.00s\nOK (expected failures=1)"),
            CaseOutcome::MeasurementFailure
        );
        assert_eq!(
            outcome_from(true, "", "Ran 1 test in 0.00s\nOK (skipped=0)"),
            CaseOutcome::Passed
        );
    }

    #[test]
    fn anchor_regression_requires_a_passing_baseline_and_failing_candidate() {
        assert!(is_anchor_regression(
            Split::Anchor,
            CaseOutcome::Passed,
            CaseOutcome::Failed
        ));
        assert!(!is_anchor_regression(
            Split::Anchor,
            CaseOutcome::Passed,
            CaseOutcome::Passed
        ));
        assert!(!is_anchor_regression(
            Split::Gate,
            CaseOutcome::Passed,
            CaseOutcome::Failed
        ));
        assert!(!is_anchor_regression(
            Split::Anchor,
            CaseOutcome::MeasurementFailure,
            CaseOutcome::Failed
        ));
    }
}
