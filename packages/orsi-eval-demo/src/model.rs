//! RES-0 demo types: tasks, skill rules, candidates, and the report shape.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    Dev,
    Gate,
    Anchor,
    Transfer,
}

impl Split {
    pub const ALL: [Split; 4] = [Split::Dev, Split::Gate, Split::Anchor, Split::Transfer];

    pub fn as_str(self) -> &'static str {
        match self {
            Split::Dev => "dev",
            Split::Gate => "gate",
            Split::Anchor => "anchor",
            Split::Transfer => "transfer",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub id: String,
    pub keyword: String,
    pub category: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Skill {
    pub rules: Vec<Rule>,
    pub fallback: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InsertAt {
    Front,
    End,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub description: String,
    pub insert_at: InsertAt,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Task {
    pub id: String,
    pub split: Split,
    pub family: String,
    pub input: String,
    pub expected: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskResult {
    pub task_id: String,
    pub split: Split,
    pub family: String,
    pub input: String,
    pub expected: String,
    pub baseline_output: String,
    pub candidate_output: String,
    pub baseline_pass: bool,
    pub candidate_pass: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SplitSummary {
    pub split: Split,
    pub baseline_passed: usize,
    pub candidate_passed: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ClaimGrade {
    C0,
    C1,
    C2,
    C3,
    C4,
    Reject,
    /// The run did not produce a usable measurement for the decision split.
    /// UNSCORED is not FAIL: the candidate was not measured, so no claim is
    /// made either way.
    Unscored,
}

impl ClaimGrade {
    pub fn as_str(self) -> &'static str {
        match self {
            ClaimGrade::C0 => "C0",
            ClaimGrade::C1 => "C1",
            ClaimGrade::C2 => "C2",
            ClaimGrade::C3 => "C3",
            ClaimGrade::C4 => "C4",
            ClaimGrade::Reject => "REJECT",
            ClaimGrade::Unscored => "UNSCORED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Decision {
    Accept,
    Reject,
    /// The run produced no usable measurement, so there is no accept/reject
    /// judgment of the candidate. UNSCORED is not FAIL.
    Unscored,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Accept => "ACCEPT",
            Decision::Reject => "REJECT",
            Decision::Unscored => "UNSCORED",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CostReport {
    pub task_runs: usize,
    pub baseline_rules: usize,
    pub candidate_rules: usize,
    pub rules_added: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvalReport {
    pub schema_version: String,
    pub candidate_id: String,
    pub candidate_description: String,
    /// Scope of this toy report's claim. `toy_rule_engine_demo` means the
    /// grade is a synthetic rule-engine demonstration, not production
    /// retention/transfer evidence.
    pub claim_scope: String,
    /// Evidence tier of this toy report. Always `synthetic_mechanism_demo`:
    /// `--audit-report` reports toy C2/C3 as `mechanism_only`.
    pub evidence_level: String,
    /// True when the anchor split is a synthetic direction-only set (not a
    /// frozen hold-out, or fewer than five cases). The toy fixture's four-case
    /// anchor is always direction-only.
    pub anchor_direction_only: bool,
    pub splits: Vec<SplitSummary>,
    pub gate_gain: i32,
    pub anchor_regressions: Vec<String>,
    pub anchor_retained: bool,
    pub transfer_gain: i32,
    pub cost: CostReport,
    pub claim_grade: ClaimGrade,
    pub decision: Decision,
    pub results: Vec<TaskResult>,
}
