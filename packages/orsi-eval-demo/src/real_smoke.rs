//! A single real public task: BigCodeBench/0 from BigCodeBench v0.1.4.
//!
//! The baseline is the function stub; the candidate is the canonical solution.
//! Tests run under `python3 -I` in a temporary directory. This is a smoke test,
//! not a benchmark run: one case can earn at most C1 because anchor and transfer
//! splits are not measured.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};

use crate::model::{ClaimGrade, Decision};

static RUN_SEQ: AtomicUsize = AtomicUsize::new(0);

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

#[derive(Debug, Clone, Serialize)]
pub struct RunResult {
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

pub fn run(case: &RealCase) -> Result<RealSmokeReport, String> {
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orsi-eval-real-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|error| format!("create temp dir: {error}"))?;

    let baseline_code = format!("{}\n    pass\n", case.complete_prompt);
    let candidate_code = format!("{}{}", case.complete_prompt, case.canonical_solution);

    let baseline = run_python(&dir, &baseline_code, &case.test)?;
    let candidate = run_python(&dir, &candidate_code, &case.test)?;
    let _ = fs::remove_dir_all(&dir);

    let (claim_grade, decision) = if candidate.passed && !baseline.passed {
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
        scope: "single case; anchor/transfer NOT_RUN".to_string(),
    })
}

fn run_python(dir: &Path, code: &str, tests: &str) -> Result<RunResult, String> {
    let script = format!(
        "{code}\n\n{tests}\n\nif __name__ == \"__main__\":\n    import unittest\n    unittest.main()\n"
    );
    fs::write(dir.join("run.py"), script).map_err(|error| format!("write run.py: {error}"))?;
    let output = Command::new("python3")
        .arg("-I")
        .arg("run.py")
        .current_dir(dir)
        .output()
        .map_err(|error| format!("run python3: {error}"))?;

    Ok(RunResult {
        passed: output.status.success(),
        exit_code: output.status.code(),
        stdout: truncate(String::from_utf8_lossy(&output.stdout).into_owned()),
        stderr: truncate(String::from_utf8_lossy(&output.stderr).into_owned()),
    })
}

fn truncate(text: String) -> String {
    const MAX: usize = 1200;
    if text.chars().count() <= MAX {
        text
    } else {
        let mut shortened: String = text.chars().take(MAX).collect();
        shortened.push_str("\n...[truncated]");
        shortened
    }
}
