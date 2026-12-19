//! `--res1-check`: a read-only checker for `res1-claim-1` claim envelopes.
//!
//! It reads one local JSON claim, checks a deliberately small set of
//! mechanical invariants (required shape, grade/cap arithmetic, split-role
//! coverage and digest overlap, date order, re-grade direction, and defeater
//! structure), and prints `res1-check-1`.
//!
//! The checker does **not** prove that any evidence is true, re-measure a
//! suite, certify that a grade is earned, perform an accept/reject decision,
//! or replace an owner signature. `valid = true` means only that no mechanical
//! rule in this module produced an error finding.
//!
//! Duplicate object keys are a parse-layer typed error for `check_path` and
//! the CLI: the raw bytes are scanned once before `serde_json` parses them,
//! and the first repeated key at any depth (objects inside arrays and unknown
//! fields included) is reported as an `InvalidClaim` whose RFC 6901 pointer
//! names the later occurrence. Keys compare after JSON decoding, so `a` and
//! `\u0061` are duplicates while `a` and `A` are not; no Unicode
//! normalization is applied. The scan never preempts `serde_json`: syntax,
//! number-range and recursion-depth errors still win, and a duplicate is
//! reported only after the whole document parses. `check_value` receives an
//! already-parsed `Value`, where last-wins has already collapsed any
//! duplicate, so this guarantee does not extend to that entry point.
//!
//! Lineage is mechanical too: `change.generation` (default 0, max 1000000)
//! and `change.parent_claim_id` must agree (a root generation cannot name a
//! parent; a later generation must name a different, non-blank parent), and an
//! anchor split may not explicitly opt into candidate selection or mutation
//! feedback. The parent claim is never loaded, so lineage is not resolved
//! beyond one file. These rules never change `effective_grade` and never open
//! C4.
//!
//! Grade arithmetic follows the RES-1 severity total order, written from most
//! to least restrictive:
//!
//! - C chain: `REJECT ≻ UNSCORED ≻ C0 ≻ C1 ≻ C2 ≻ C3 ≻ C4`.
//!   `effective_grade` is the most restrictive of the declared grade and every
//!   applicable cap.
//! - D chain: `REJECT ≻ UNSCORED ≻ D0 ≻ D1 ≻ D2`.
//! - C and D grades are incomparable. Diagnostic claims never receive a
//!   C-chain cap: `effective_grade` is the most restrictive of the declared D
//!   grade, the D-path gates and the family-neutral `UNSCORED`/`REJECT` caps,
//!   and the report says so with `W_DIAGNOSTIC_CAPS_NOT_MODELED`. A C cap is
//!   never combined with a D grade.
//!
//! Cap rules implemented here (the full RES-1 matrix is explicitly out of
//! scope and is called out in every report's `caveats`):
//!
//! - `profile`: improvement claims are capped at C1 (lite), C3 (full) or C4
//!   (external). Diagnostic claims have no profile cap and receive
//!   `W_DIAGNOSTIC_PROFILE_UNCAPPED`.
//! - `evidence_level = mechanism_demo`: cap C1 and record `mechanism_only`.
//! - `budget.design_match = false`: cap C1 for improvement claims and
//!   `UNSCORED` for diagnostic claims (the D path must pass the budget gate).
//!   `budget.usage_match = unknown`: record `UNSCORED` (more restrictive than
//!   C1; applies to both families).
//! - `verifier.same_source = true`: cap C1. `vq_status` `CONDITIONAL`,
//!   `UNMEASURED` or `REJECTED`: cap C1. `vi_level` `VI0`/`VI1`/`VI2b` caps C1
//!   (`VI0` also records `mechanism_only`, and `VI2b` records same-UID process
//!   isolation); `VI2a` caps C2 and `VI3` caps C3. `VI4` is the C4 external
//!   anchor condition and imposes no lower cap.
//! - `verifier.judge` (optional, v0.1 advisory-only): `advisory_only != true`
//!   (explicit false or missing) is `E_JUDGE_AUTHORITY` plus a family-neutral
//!   `judge.authority` REJECT cap. A missing `same_source` is the same error
//!   and cap only on improvement claims, because `same_source` only feeds the
//!   C-chain `judge.same_source` C1 cap; a diagnostic claim has no C chain to
//!   cap, and a family-neutral REJECT for it is not owner-signed. A compliant
//!   judge adds no finding and no cap and never changes `effective_grade`; the
//!   checker cannot detect a judge-produced verdict or a calibration-driven
//!   grade increase. `judge.calibration` contents never enter a finding, cap
//!   or digest, and since 2026-11-17 the `judge` and `calibration` objects
//!   reject unknown keys at parse time (typed error, no report); a present
//!   non-null `calibration` must be an object, and its present non-null
//!   `gold_set`/`metrics`/`thresholds` must be objects, matching the schema's
//!   `[object, null]` types. `verifier_id`
//!   and
//!   `calibration_id` are not read for any finding or cap, but a present,
//!   non-null value is projected into `request_digest` as an identity binding
//!   and must match the schema shape first: `verifier_id` is a non-empty
//!   string, `calibration_id` is any string (the schema sets no minLength), so
//!   a wrong type or an empty `verifier_id` is a typed `InvalidClaim`.
//!   `jvr` is shape-checked only: absent, `null` or an object is legal and any
//!   other type is a typed `InvalidClaim`, while the object's contents and
//!   J-09's unsigned `diagnostic_only` semantics are not read and `jvr` never
//!   enters `request_digest`. `visibility_receipt_digest` is shape-checked the
//!   same way: absent, `null` or any string (including an empty one) is legal,
//!   any other type is a typed `InvalidClaim`, and it never enters the digest.
//!   The judge's presence and its two booleans enter `request_digest`;
//!   absent, null and default identity fields write no key, so a claim written
//!   before those fields existed keeps its previous digest.
//! - `splits`: a declared C1+ needs a `gate`; C2+ needs `gate` + `anchor`;
//!   C3+ needs `gate` + `anchor` + `transfer`. A missing `gate` caps at
//!   `UNSCORED`, a missing `anchor` at C1 and a missing `transfer` at C2,
//!   independent of the declared level, so raising the declaration never
//!   raises the effective grade. `anchor` is accepted both as a literal
//!   `role` alias and as `execution_role = "anchor"` on a `sealed` or
//!   `confirmation` split (the design's execution-role shape); on `train` or
//!   `gate` it does not satisfy the anchor requirement. A `gate` and
//!   `anchor` sharing a `task_set_digest` caps at C1; a `transfer` sharing a
//!   digest with `gate` or `anchor` caps at C2; an `anchor` sharing a digest
//!   with `train`, `confirmation` or a non-anchor `sealed` split also caps at
//!   C1. Two anchor splits may share a digest (nested anchor sets).
//! - Diagnostic D1+ claims need an `anchor` split (the D path must pass anchor
//!   regression); without one they are capped at the `D0` floor.
//! - `change.recursion_degree = d1` without `external_anchor = true`: cap C1
//!   (improvement only). A `d1` improvement claim must also carry a one-shot
//!   `change.approval_grant` (`owner`, `scope`, `max_uses`, `expires_at`,
//!   `rollback_ref`; `approval_mode` absent or `one_shot`); without one it is
//!   `E_D1_NO_APPROVAL_GRANT` / `E_D1_APPROVAL_MODE`
//!   (`UnsupportedChangeClass`) and also caps at `REJECT` on the
//!   `change.approval_grant` dimension, so `effective_grade` becomes
//!   `REJECT` while `valid` stays `false`. Any present `approval_grant` is
//!   shape-checked before the d1 rule: `approval_mode` must be one of the
//!   schema's four enum values, `linkage` must be one of its three string
//!   values or null, a present non-null `grant_ref` must be a
//!   closed object with non-empty string `grant_id`/`grant_digest`/
//!   `grant_version`, and the grant itself is closed over the schema's eight
//!   keys; a violation is a typed `InvalidClaim` with no report. The
//!   `verifier` object is likewise closed over its eight schema keys, so a
//!   misspelled identity field (`approvalMode`, `verifierId`) is a typed
//!   error instead of a silently ignored key.
//!   `d2`: `REJECT` (both families).
//!   `impact_radius` must
//!   stay within the degree's range: `d0` allows R0/R1, `d1` needs at least
//!   R2 and `d2` needs R3; a violation is `UnsupportedChangeClass`. `d1` on
//!   a diagnostic claim is an error because d1 is not the D path.
//! - `declared_grade = C4`: `E_C4_NOT_OPEN` on improvement claims. C4 is
//!   reserved/closed in RES-1 v0.1 and none of its preconditions are modeled.
//!
//! S2 anchor thresholds are opt-in. An optional top-level `anchor` object
//! carries `split_refs` and `non_inferiority` (prereg, `min_anchor_n`,
//! `margin_pp`, fixed `direction = degradation_is_positive`, `method`, `rule`,
//! point/upper/lower estimates and `regression_events`). When it is present,
//! every ref must resolve to an anchor split, coverage is the sum of the
//! referenced splits' `measured_n`, and the claim's own thresholds drive
//! caps or a `REJECT` finding. Per-split evidence checks cover freeze (a
//! frozen anchor needs `frozen_at` and a dated `freeze_receipt` no later than
//! `measured_at`), the declared `task_count` invariant, same-code,
//! provenance, exposure, single-arm and disjointness. `disjoint_from`
//! entries with positive overlap cap C1 against `gate`, `train`,
//! `confirmation` or non-anchor `sealed`, C2 against `transfer`, and an
//! unresolved target or stale `checked_digest` caps C1. A shared
//! `task_set_digest` counts as overlap even without a `disjoint_from` entry;
//! nested anchors may share. The interval must satisfy
//! `lower_bound_pp <= point_estimate_pp <= upper_bound_pp`; a contradictory
//! interval is a typed input error before the regression branches run. The
//! checker never hard-codes 5/10/29/59: the thresholds are read from the
//! claim. When the object is absent, a C2/C3 improvement claim gets
//! `W_ANCHOR_NOT_MODELED` and an `anchor.not_modeled` C1 cap because anchor
//! evidence is NOT_RUN; C4 is not re-graded by this cap and stays closed by
//! `E_C4_NOT_OPEN`, so old claims keep their previous grade and digest only
//! when they are below C2/C3 or declare C4. An anchor split that omits
//! `provenance_class` cannot support C2 and is capped at C1 with
//! `W_ANCHOR_PROVENANCE_MISSING`; `method=exact_zero_event_upper` requires
//! `regression_events=0` (a positive count is `E_ANCHOR_EVENTS` plus an
//! `anchor.method` C1 cap), while `tost` ignores `regression_events`.
//!
//! Defeater semantics are structural only: fields, enums, duplicate ids,
//! JSON Pointer syntax and resolution are checked, but defeaters never change
//! `effective_grade` in this round. Since 2026-12-19 the schema's
//! `unevaluatedProperties: false` closure is enforced at parse time for each
//! `defeaters[]` object (eight declared keys), `re_grade` (`from`/`to`/
//! `rule_version`) and `re_assessment` (`trigger`/`evidence_refs`): an unknown
//! key is a typed `InvalidClaim` naming the lexicographically first offender,
//! while known-field semantics and non-object shapes keep their existing
//! finding paths.
//!
//! Schema-declared root fields the checker does not consume are shape-checked
//! only, and their contents never enter a finding, cap or `request_digest`:
//! `transfer_edges` must be an array of objects (or absent/null),
//! `evidence_refs` an array of non-empty strings (or absent/null), and
//! `plan_ref` an object (or absent/null). Any other shape is a typed
//! `InvalidClaim`; the pending M2/S2 semantics of `transfer_edges` and
//! `plan_ref` stay unread.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub const SCHEMA_VERSION: &str = "res1-check-1";
pub const CLAIM_SCHEMA: &str = "res1-claim-1";
/// Upper bound accepted for `change.generation`. The checker only validates
/// that the integer is non-negative and within this bound; a larger value is a
/// typed input error rather than a finding.
pub const MAX_GENERATION: u64 = 1_000_000;

/// Typed `--res1-check` failures. Every one maps to exit code 1: the claim
/// could not be read or is too malformed to produce a report.
#[derive(Debug)]
pub enum CheckError {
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
    InvalidClaim {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse { path, source } => {
                write!(
                    formatter,
                    "{}: invalid JSON claim: {source}",
                    path.display()
                )
            }
            Self::MissingSchemaVersion { path } => write!(
                formatter,
                "{}: claim has no string schema_version",
                path.display()
            ),
            Self::UnsupportedSchema { path, found } => write!(
                formatter,
                "{}: unsupported claim schema {found}; expected {CLAIM_SCHEMA}",
                path.display()
            ),
            Self::InvalidClaim { path, message } => {
                write!(formatter, "{}: invalid claim: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::MissingSchemaVersion { .. }
            | Self::UnsupportedSchema { .. }
            | Self::InvalidClaim { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckReport {
    pub schema_version: String,
    /// Path of the claim, as given on the command line.
    pub source: String,
    /// SHA-256 of the normalized claim (unknown fields excluded,
    /// `change.external_anchor` defaults to `false`).
    pub request_digest: String,
    /// True when no error finding was produced.
    pub valid: bool,
    pub claim_family: String,
    pub profile: String,
    pub declared_grade: String,
    pub effective_grade: String,
    pub caps: Vec<CapReport>,
    pub findings: Vec<Finding>,
    pub defeater_summary: DefeaterSummary,
    /// Lineage/generation identity. Always present in reports from this
    /// version; a legacy `res1-check-1` report without this section
    /// deserializes with the all-default `LineageReport` (generation 0,
    /// `parent_claim_id` null, both flags false).
    #[serde(default)]
    pub lineage: LineageReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re_grade: Option<ReGradeReport>,
    /// Optional S2 anchor summary. Omitted when the claim has no `anchor`
    /// object, so a legacy `res1-check-1` report and a legacy claim keep the
    /// same JSON shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<AnchorReport>,
    pub caveats: Vec<String>,
}

/// Mechanical summary of the optional S2 anchor object. `count` is the sum of
/// `measured_n` over the splits named by `anchor.split_refs`; the thresholds
/// are echoed from the claim, never from checker constants. `status` is `ok`
/// (clean), `warned` (non-error anchor findings without an applied C cap, e.g.
/// on a diagnostic claim), `capped` (at least one anchor cap applied) or
/// `rejected` (an anchor error such as `E_ANCHOR_REGRESSION`, or the
/// anchor-scoped `E_DATE_ORDER` on
/// `/anchor/non_inferiority/prereg/frozen_at`; that date-order error adds no
/// cap, so `rejected` here does not imply a REJECT grade). `caps` lists the
/// applied anchor cap dimensions in first-fire order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorReport {
    pub count: usize,
    pub min_anchor_n: usize,
    pub margin_pp: f64,
    pub method: String,
    pub rule: String,
    pub status: String,
    pub caps: Vec<String>,
}

/// Lineage identity echoed from the claim. `generation` defaults to 0,
/// `parent_claim_id` is omitted from the normalized claim when absent, and
/// `parent_resolved` stays `false` because a single-file check cannot load or
/// resolve the parent claim.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineageReport {
    pub generation: usize,
    pub parent_claim_id: Option<String>,
    pub parent_resolved: bool,
    pub anchor_selection_checked: bool,
}

/// One applied cap. `cap` is a grade string; `dimension` names the rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapReport {
    pub dimension: String,
    pub cap: String,
    pub reason: String,
}

/// One mechanical finding. `severity` is `error` or `warning`; errors use the
/// `E_` code prefix and warnings use `W_`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub code: String,
    pub severity: String,
    pub path: String,
    pub message: String,
}

/// Structural defeater counts. Defeaters with an invalid `status` are not
/// counted in the three status buckets but still count in `total`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefeaterSummary {
    pub total: usize,
    pub active: usize,
    pub defeated: usize,
    pub unresolved: usize,
}

/// Re-grade outcome. `status` is `ok` when the rule is valid, otherwise
/// `invalid` (the corresponding finding carries the reason).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReGradeReport {
    pub from: String,
    pub to: String,
    pub rule_version: String,
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClaimFamily {
    Improvement,
    Diagnostic,
}

impl ClaimFamily {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "improvement" => Some(Self::Improvement),
            "diagnostic" => Some(Self::Diagnostic),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Improvement => "improvement",
            Self::Diagnostic => "diagnostic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    Lite,
    Full,
    External,
}

impl Profile {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "lite" => Some(Self::Lite),
            "full" => Some(Self::Full),
            "external" => Some(Self::External),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Lite => "lite",
            Self::Full => "full",
            Self::External => "external",
        }
    }
}

/// A C0-C4 / D0-D2 / UNSCORED / REJECT grade. `UNSCORED` and `REJECT` belong
/// to both chains; C and D levels are incomparable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grade {
    C(u8),
    D(u8),
    Unscored,
    Reject,
}

impl Grade {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "UNSCORED" => Some(Self::Unscored),
            "REJECT" => Some(Self::Reject),
            _ => {
                let bytes = raw.as_bytes();
                if bytes.len() != 2 {
                    return None;
                }
                let level = bytes[1].checked_sub(b'0')?;
                match bytes[0] {
                    b'C' if level <= 4 => Some(Self::C(level)),
                    b'D' if level <= 2 => Some(Self::D(level)),
                    _ => None,
                }
            }
        }
    }

    fn label(self) -> String {
        match self {
            Self::C(level) => format!("C{level}"),
            Self::D(level) => format!("D{level}"),
            Self::Unscored => "UNSCORED".to_string(),
            Self::Reject => "REJECT".to_string(),
        }
    }

    fn family(self) -> Option<ClaimFamily> {
        match self {
            Self::C(_) => Some(ClaimFamily::Improvement),
            Self::D(_) => Some(ClaimFamily::Diagnostic),
            Self::Unscored | Self::Reject => None,
        }
    }

    fn matches_family(self, family: ClaimFamily) -> bool {
        match self {
            Self::C(_) => family == ClaimFamily::Improvement,
            Self::D(_) => family == ClaimFamily::Diagnostic,
            Self::Unscored | Self::Reject => true,
        }
    }

    /// Restrictiveness rank inside `family`: larger is more restrictive.
    /// `C4=0 < C3=1 < C2=2 < C1=3 < C0=4 < UNSCORED=5 < REJECT=6`, and
    /// `D2=0 < D1=1 < D0=2 < UNSCORED=5 < REJECT=6`. Returns `None` for a C
    /// grade inside the D chain (and vice versa): the two chains are
    /// incomparable.
    fn severity_rank(self, family: ClaimFamily) -> Option<i32> {
        match self {
            Self::Reject => Some(6),
            Self::Unscored => Some(5),
            Self::C(level) if family == ClaimFamily::Improvement => Some(4 - i32::from(level)),
            Self::D(level) if family == ClaimFamily::Diagnostic => Some(2 - i32::from(level)),
            Self::C(_) | Self::D(_) => None,
        }
    }

    /// Capability rank used by re-grade direction. `UNSCORED` and `REJECT`
    /// rank below every C/D level, so re-grading from one of them to a
    /// measured C/D grade is an upgrade and is rejected.
    fn capability_rank(self) -> i32 {
        match self {
            Self::C(level) => i32::from(level),
            Self::D(level) => i32::from(level),
            Self::Unscored => -1,
            Self::Reject => -2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SplitRole {
    Train,
    Gate,
    Anchor,
    Transfer,
    Confirmation,
    Sealed,
}

impl SplitRole {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "train" => Some(Self::Train),
            "gate" => Some(Self::Gate),
            "anchor" => Some(Self::Anchor),
            "transfer" => Some(Self::Transfer),
            "confirmation" => Some(Self::Confirmation),
            "sealed" => Some(Self::Sealed),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Train => "train",
            Self::Gate => "gate",
            Self::Anchor => "anchor",
            Self::Transfer => "transfer",
            Self::Confirmation => "confirmation",
            Self::Sealed => "sealed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExecutionRole {
    Anchor,
}

impl ExecutionRole {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "anchor" => Some(Self::Anchor),
            _ => None,
        }
    }
}

/// Split-level freeze state. The semantic default is `declared`, so a claim
/// that never froze its anchor cannot silently pass the freeze check. Only a
/// non-default (`frozen`) value enters `request_digest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FreezeState {
    Declared,
    Frozen,
}

impl FreezeState {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "declared" => Some(Self::Declared),
            "frozen" => Some(Self::Frozen),
            _ => None,
        }
    }
}

/// Task provenance. The semantic default is `real_task` (no anchor cap), so
/// `public_benchmark_proxy` and `synthetic` change the digest and trigger
/// direction-only/mechanism-only caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProvenanceClass {
    RealTask,
    PublicBenchmarkProxy,
    Synthetic,
}

impl ProvenanceClass {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "real_task" => Some(Self::RealTask),
            "public_benchmark_proxy" => Some(Self::PublicBenchmarkProxy),
            "synthetic" => Some(Self::Synthetic),
            _ => None,
        }
    }
}

/// Whether the anchor was read by selection/gate/feedback. The semantic
/// default is `not_exposed`, which does not satisfy the design requirement that
/// an anchor be `sealed_read`; an explicit `not_exposed` therefore hashes the
/// same as an absent field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExposureStatus {
    NotExposed,
    GateRead,
    FeedbackExposed,
    SealedRead,
}

impl ExposureStatus {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "not_exposed" => Some(Self::NotExposed),
            "gate_read" => Some(Self::GateRead),
            "feedback_exposed" => Some(Self::FeedbackExposed),
            "sealed_read" => Some(Self::SealedRead),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::NotExposed => "not_exposed",
            Self::GateRead => "gate_read",
            Self::FeedbackExposed => "feedback_exposed",
            Self::SealedRead => "sealed_read",
        }
    }
}

/// Evaluation arm present in an anchor split. A single arm supports at most
/// C1/direction-only, so both `baseline` and `candidate` are required for a
/// regression comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EvaluationPoint {
    Baseline,
    Candidate,
}

impl EvaluationPoint {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "baseline" => Some(Self::Baseline),
            "candidate" => Some(Self::Candidate),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Candidate => "candidate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NonInferiorityMethod {
    Tost,
    ExactZeroEventUpper,
}

impl NonInferiorityMethod {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "tost" => Some(Self::Tost),
            "exact_zero_event_upper" => Some(Self::ExactZeroEventUpper),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Tost => "tost",
            Self::ExactZeroEventUpper => "exact_zero_event_upper",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NonInferiorityRule {
    PointOnlyRejects,
    PointOrUpperRejects,
}

impl NonInferiorityRule {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "point_only_rejects" => Some(Self::PointOnlyRejects),
            "point_or_upper_rejects" => Some(Self::PointOrUpperRejects),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::PointOnlyRejects => "point_only_rejects",
            Self::PointOrUpperRejects => "point_or_upper_rejects",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecursionDegree {
    D0,
    D1,
    D2,
}

impl RecursionDegree {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "d0" => Some(Self::D0),
            "d1" => Some(Self::D1),
            "d2" => Some(Self::D2),
            _ => None,
        }
    }
}

/// `impact_radius` ordered from narrowest to widest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ImpactRadius {
    R0,
    R1,
    R2,
    R3,
}

impl ImpactRadius {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "R0" => Some(Self::R0),
            "R1" => Some(Self::R1),
            "R2" => Some(Self::R2),
            "R3" => Some(Self::R3),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::R0 => "R0",
            Self::R1 => "R1",
            Self::R2 => "R2",
            Self::R3 => "R3",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UsageMatch {
    Known,
    Unknown,
}

impl UsageMatch {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "known" => Some(Self::Known),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VqStatus {
    Admitted,
    Conditional,
    Unmeasured,
    Rejected,
}

impl VqStatus {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ADMITTED" => Some(Self::Admitted),
            "CONDITIONAL" => Some(Self::Conditional),
            "UNMEASURED" => Some(Self::Unmeasured),
            "REJECTED" => Some(Self::Rejected),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Admitted => "ADMITTED",
            Self::Conditional => "CONDITIONAL",
            Self::Unmeasured => "UNMEASURED",
            Self::Rejected => "REJECTED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViLevel {
    Vi0,
    Vi1,
    Vi2a,
    Vi2b,
    Vi3,
    Vi4,
}

impl ViLevel {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "VI0" => Some(Self::Vi0),
            "VI1" => Some(Self::Vi1),
            "VI2a" => Some(Self::Vi2a),
            "VI2b" => Some(Self::Vi2b),
            "VI3" => Some(Self::Vi3),
            "VI4" => Some(Self::Vi4),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Vi0 => "VI0",
            Self::Vi1 => "VI1",
            Self::Vi2a => "VI2a",
            Self::Vi2b => "VI2b",
            Self::Vi3 => "VI3",
            Self::Vi4 => "VI4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EvidenceLevel {
    MechanismDemo,
    RealPublicHarnessSmoke,
    Production,
}

impl EvidenceLevel {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "mechanism_demo" => Some(Self::MechanismDemo),
            "real_public_harness_smoke" => Some(Self::RealPublicHarnessSmoke),
            "production" => Some(Self::Production),
            _ => None,
        }
    }
}

/// Parsed `freeze_receipt` shape. Only its presence is needed by this slice,
/// but the parsed fields are kept so a future receipt check does not have to
/// re-open the raw JSON.
#[allow(dead_code)]
#[derive(Debug, Clone)]
struct FreezeReceipt {
    kind: String,
    digest: String,
    recorded_at: String,
}

#[derive(Debug, Clone)]
struct DisjointFrom {
    split_id: String,
    task_overlap_count: usize,
    checked_digest: String,
}

/// Claim-level non-inferiority declaration. Every threshold here is echoed
/// from the claim; the checker has no built-in 5/10/29/59 constants.
#[derive(Debug, Clone)]
struct NonInferiority {
    min_anchor_n: usize,
    margin_pp: f64,
    method: NonInferiorityMethod,
    rule: NonInferiorityRule,
    point_estimate_pp: f64,
    upper_bound_pp: f64,
    regression_events: usize,
    /// `anchor.non_inferiority.prereg.frozen_at`, kept verbatim after the
    /// shape check. `check_dates` compares it with the claim-level
    /// `measured_at`: a preregistration frozen after measurement is an
    /// `E_DATE_ORDER` error finding that sets `anchor.status=rejected`, but it
    /// adds no cap and leaves the grade and digest unchanged.
    prereg_frozen_at: String,
}

#[derive(Debug, Clone)]
struct Anchor {
    split_refs: Vec<String>,
    non_inferiority: NonInferiority,
}

#[derive(Debug, Clone)]
struct Claim {
    claim_id: String,
    family: ClaimFamily,
    profile: Profile,
    declared_grade: Grade,
    measured_at: String,
    expires_at: String,
    change: Change,
    splits: Vec<SplitEntry>,
    budget: Budget,
    verifier: Verifier,
    evidence_level: EvidenceLevel,
    /// Optional S2 anchor declaration. Absence is the opt-in boundary: no
    /// per-split anchor threshold checks run, and a C2/C3 improvement claim
    /// keeps W_ANCHOR_NOT_MODELED plus an `anchor.not_modeled` C1 cap.
    anchor: Option<Anchor>,
}

#[derive(Debug, Clone)]
struct Change {
    baseline_digest: String,
    candidate_digest: String,
    recursion_degree: RecursionDegree,
    impact_radius: ImpactRadius,
    external_anchor: bool,
    /// Lineage generation, default 0. It never changes the grade.
    generation: usize,
    /// Parent claim id, optional. `generation > 0` requires a non-blank value
    /// different from `claim_id`; a root generation must omit it.
    parent_claim_id: Option<String>,
    /// True when `change.approval_grant` is present and structurally valid.
    approval_grant: bool,
    /// Optional `change.approval_grant.approval_mode`. Only an absent value or
    /// `one_shot` satisfies the d1 track; `allow_session`, `policy_amendment`
    /// and `standing_policy` do not.
    approval_mode: Option<String>,
}

#[derive(Debug, Clone)]
struct SplitEntry {
    split_id: String,
    role: SplitRole,
    /// Optional execution role from the design's split shape. In the design
    /// `anchor` is an execution role that can sit on a `sealed` or
    /// `confirmation` split; this subset keeps the literal `role = "anchor"`
    /// alias and only counts `execution_role = "anchor"` on those two roles.
    execution_role: Option<ExecutionRole>,
    task_set_digest: String,
    /// Explicit `selection_eligible`, kept as `Option` so the "absent" and
    /// "explicit value" cases stay distinguishable for the anchor rule.
    /// The semantic default is `true` only on `train`; every other role,
    /// including an anchor split, defaults to `false`.
    selection_eligible: Option<bool>,
    /// Explicit `feeds_mutation_feedback`. The semantic default is `false`.
    feeds_mutation_feedback: Option<bool>,
    /// Measured anchor tasks (`0` when absent). Only the sum over
    /// `anchor.split_refs` is compared with `min_anchor_n`.
    measured_n: usize,
    /// Declared task-set size (`0` when absent, which stays "unspecified" for
    /// digest equivalence). A non-zero value must cover `measured_n` plus
    /// `same_code_count` on an anchor split.
    task_count: usize,
    freeze_state: FreezeState,
    frozen_at: Option<String>,
    freeze_receipt: Option<FreezeReceipt>,
    same_code_count: usize,
    provenance_class: ProvenanceClass,
    /// True when `provenance_class` was written as a string. Absent and JSON
    /// null both normalize to `RealTask` for the digest, but only an explicit
    /// string records provenance: an anchor split without one cannot enter
    /// C2+ and is capped at C1.
    provenance_present: bool,
    exposure_status: ExposureStatus,
    disjoint_from: Vec<DisjointFrom>,
    evaluation_points: Vec<EvaluationPoint>,
}

#[derive(Debug, Clone, Copy)]
struct Budget {
    design_match: bool,
    usage_match: UsageMatch,
}

#[derive(Debug, Clone, Copy)]
struct Verifier {
    vq_status: VqStatus,
    same_source: bool,
    vi_level: ViLevel,
    judge: Option<Judge>,
}

/// The optional `verifier.judge` block. The v0.1 judge is advisory-only, so
/// the checker reads exactly two signals: `advisory_only` (must be true) and
/// `same_source` (must be reported). `Option<bool>` keeps the
/// explicit-false/absent distinction that `optional_bool` would collapse into
/// `false`. `judge.calibration` contents do not feed findings, caps or the
/// digest, but a non-null `judge`/`calibration` object rejects unknown keys at
/// parse time (schema `unevaluatedProperties: false`), and `calibration` plus
/// its `gold_set`/`metrics`/`thresholds` members are type-checked against the
/// schema's `[object, null]` shape; `verifier_id` and
/// `calibration_id` do not feed findings or caps, but present non-null values
/// enter the digest as identity bindings (absent or null writes no key).
#[derive(Debug, Clone, Copy)]
struct Judge {
    advisory_only: Option<bool>,
    same_source: Option<bool>,
}

/// The first repeated object key found in a raw JSON document.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DuplicateObjectKey {
    /// RFC 6901 pointer to the later occurrence.
    pointer: String,
    /// The key after JSON decoding, echoed in the typed error.
    key: String,
}

/// Outcome of the duplicate-key scan over a raw document.
#[derive(Debug, Clone, PartialEq, Eq)]
enum DuplicateKeyScan {
    /// The scanner reached EOF without seeing a repeated object key.
    Clean,
    /// The whole document scanned and at least one object key repeated.
    Duplicate(DuplicateObjectKey),
    /// The scanner could not classify the document; `serde_json` owns the
    /// verdict and any syntax, number-range or recursion-depth error wins.
    Unscannable,
}

/// Maximum number of nested containers the scanner descends into.
/// `serde_json`'s default remaining-depth is 128, which admits at most 127
/// nested objects/arrays, so deeper documents are `Unscannable` instead of
/// risking a stack overflow before serde reports its recursion limit.
const MAX_SCAN_DEPTH: usize = 127;

/// One-pass recursive-descent scanner over raw JSON bytes. It only answers
/// "does any object repeat a key?"; everything else is left to `serde_json`.
struct DuplicateKeyScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    /// Decoded path tokens, already RFC 6901-escaped (object keys via
    /// `escape_pointer_token`, array positions as decimal indices).
    path: Vec<String>,
    duplicate: Option<DuplicateObjectKey>,
}

impl<'a> DuplicateKeyScanner<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            depth: 0,
            path: Vec::new(),
            duplicate: None,
        }
    }

    /// Scan one top-level value and require EOF after trailing whitespace.
    fn scan_document(&mut self) -> bool {
        self.skip_whitespace();
        if !self.scan_value() {
            return false;
        }
        self.skip_whitespace();
        self.pos == self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn scan_value(&mut self) -> bool {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.scan_object(),
            Some(b'[') => self.scan_array(),
            Some(b'"') => self.scan_string().is_some(),
            Some(b'-' | b'0'..=b'9') => self.scan_number(),
            Some(b't') => self.scan_literal(b"true"),
            Some(b'f') => self.scan_literal(b"false"),
            Some(b'n') => self.scan_literal(b"null"),
            _ => false,
        }
    }

    fn scan_object(&mut self) -> bool {
        if !self.enter_container() {
            return false;
        }
        // Consume `{`.
        self.pos += 1;
        let mut keys = HashSet::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return true;
        }
        loop {
            self.skip_whitespace();
            let Some(token) = self.scan_string() else {
                return false;
            };
            let Ok(key) = serde_json::from_slice::<String>(token) else {
                return false;
            };
            // Keep scanning after the first duplicate: the error is only
            // reported when the whole document parses, so an earlier syntax
            // error must still reach `serde_json`.
            if !keys.insert(key.clone()) && self.duplicate.is_none() {
                self.duplicate = Some(DuplicateObjectKey {
                    pointer: self.pointer_for(&key),
                    key: key.clone(),
                });
            }
            self.path.push(escape_pointer_token(&key));
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return false;
            }
            self.pos += 1;
            if !self.scan_value() {
                return false;
            }
            self.path.pop();
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    fn scan_array(&mut self) -> bool {
        if !self.enter_container() {
            return false;
        }
        self.pos += 1;
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return true;
        }
        let mut index = 0usize;
        loop {
            self.path.push(index.to_string());
            if !self.scan_value() {
                return false;
            }
            self.path.pop();
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    index += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    /// Scan one string token and return it including both quotes. Only the
    /// boundaries are validated; `serde_json` decodes the token (and rejects
    /// bad escapes) when it is an object key.
    fn scan_string(&mut self) -> Option<&'a [u8]> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        while let Some(byte) = self.peek() {
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Some(&self.bytes[start..self.pos]);
                }
                b'\\' => {
                    self.pos += 1;
                    self.bytes.get(self.pos)?;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
        None
    }

    fn scan_number(&mut self) -> bool {
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return false,
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        true
    }

    fn scan_literal(&mut self, literal: &[u8]) -> bool {
        let Some(candidate) = self.bytes.get(self.pos..self.pos + literal.len()) else {
            return false;
        };
        if candidate == literal {
            self.pos += literal.len();
            true
        } else {
            false
        }
    }

    fn enter_container(&mut self) -> bool {
        self.depth += 1;
        self.depth <= MAX_SCAN_DEPTH
    }

    fn pointer_for(&self, token: &str) -> String {
        let mut pointer = String::new();
        for segment in &self.path {
            pointer.push('/');
            pointer.push_str(segment);
        }
        pointer.push('/');
        pointer.push_str(&escape_pointer_token(token));
        pointer
    }
}

fn scan_duplicate_object_keys(bytes: &[u8]) -> DuplicateKeyScan {
    let mut scanner = DuplicateKeyScanner::new(bytes);
    if !scanner.scan_document() {
        return DuplicateKeyScan::Unscannable;
    }
    match scanner.duplicate {
        Some(duplicate) => DuplicateKeyScan::Duplicate(duplicate),
        None => DuplicateKeyScan::Clean,
    }
}

/// Read and check one local JSON claim. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidClaim` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn check_path(path: &Path) -> Result<CheckReport, CheckError> {
    let bytes = fs::read(path).map_err(|source| CheckError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| CheckError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return Err(invalid(
            path,
            &duplicate.pointer,
            format!(
                "duplicate object key `{}`; object keys must decode to distinct names, and last-wins parsing would silently keep the later value",
                duplicate.key
            ),
        ));
    }
    check_value_with_path(path, &path.display().to_string(), &value)
}

/// Check an already-parsed claim. `source` is only echoed into the output.
/// This is the entry point used by tests.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is a `check_path`/CLI
/// guarantee and does not apply here.
pub fn check_value(source: &str, value: &Value) -> Result<CheckReport, CheckError> {
    check_value_with_path(Path::new(source), source, value)
}

fn check_value_with_path(
    path: &Path,
    source: &str,
    value: &Value,
) -> Result<CheckReport, CheckError> {
    let claim = parse_claim(path, value)?;
    let mut findings = Vec::new();

    if claim.family == ClaimFamily::Diagnostic {
        findings.push(warning(
            "W_DIAGNOSTIC_PROFILE_UNCAPPED",
            "/profile",
            "diagnostic claims have no profile cap; the profile value is recorded but does not bound the D grade",
        ));
        findings.push(warning(
            "W_DIAGNOSTIC_CAPS_NOT_MODELED",
            "/claim_family",
            "C-chain caps (profile, evidence level, verifier VI/VQ, split role coverage, digest overlap and the d1 external-anchor cap) do not apply to diagnostic claims; the D chain, the D-path budget/anchor gates (design_match=false -> UNSCORED, D1+ without an anchor split -> D0) and the family-neutral REJECT/UNSCORED caps determine effective_grade. D-path anchor regression beyond the opt-in anchor object, diagnostic_hypothesis/observability_metric, safety gates and independent D2 recheck are not modeled",
        ));
    }
    if !claim.declared_grade.matches_family(claim.family) {
        findings.push(error(
            "E_GRADE_FAMILY",
            "/declared_grade",
            format!(
                "claim_family={} cannot declare {}; improvement claims use C0-C4/REJECT/UNSCORED and diagnostic claims use D0-D2/REJECT/UNSCORED",
                claim.family.as_str(),
                claim.declared_grade.label()
            ),
        ));
    }
    if claim.family == ClaimFamily::Improvement && claim.declared_grade == Grade::C(4) {
        findings.push(error(
            "E_C4_NOT_OPEN",
            "/declared_grade",
            "C4 is reserved/closed in RES-1 v0.1: multi-generation compounding, improver self-improvement, an external anchor and independent reproduction are neither modeled nor required to be absent; a C4 declaration is NOT_RUN or rejected",
        ));
    }
    if claim.family == ClaimFamily::Diagnostic
        && claim.change.recursion_degree == RecursionDegree::D1
    {
        findings.push(error(
            "E_DIAGNOSTIC_D1",
            "/change/recursion_degree",
            "recursion_degree=d1 changes diagnoser/proposer assets and requires the d1 track (external anchor plus an owner ApprovalGrant), which is not the D path; a diagnostic claim cannot use d1",
        ));
    }
    if claim.family == ClaimFamily::Improvement
        && claim.change.recursion_degree == RecursionDegree::D1
    {
        if !claim.change.approval_grant {
            findings.push(error(
                "E_D1_NO_APPROVAL_GRANT",
                "/change/approval_grant",
                "recursion_degree=d1 requires an owner ApprovalGrant (owner, scope, max_uses, expires_at, rollback_ref); a d1 claim without one is UnsupportedChangeClass",
            ));
        } else if let Some(mode) = claim.change.approval_mode.as_deref()
            && mode != "one_shot"
        {
            findings.push(error(
                "E_D1_APPROVAL_MODE",
                "/change/approval_grant/approval_mode",
                format!(
                    "recursion_degree=d1 requires a one-shot ApprovalGrant; approval_mode=`{mode}` is not `one_shot` and cannot satisfy the d1 track"
                ),
            ));
        }
    }
    // v0.1 judge authority is advisory-only (`2026-11-13-res1-design.md`
    // section 5.5). The checker can read only two proxy signals: a judge that
    // is not `advisory_only=true` (explicit false or missing, fail-closed) and
    // an improvement judge that omits `same_source`. Both are
    // `JudgeAuthorityViolation`; the REJECT cap lives in `cap_findings`. A
    // judge that produces a verdict or raises a grade through calibration is
    // not mechanically detectable from the schema, so no finding claims to
    // have caught that. The missing-`same_source` rule is improvement-only:
    // `same_source` only feeds the C-chain `judge.same_source` C1 cap, so a
    // diagnostic claim has nothing to cap, and extending the unsigned J-05
    // fail-closed rule to it would be a family-neutral policy change.
    if let Some(judge) = claim.verifier.judge {
        if judge.advisory_only != Some(true) {
            findings.push(error(
                "E_JUDGE_AUTHORITY",
                "/verifier/judge/advisory_only",
                match judge.advisory_only {
                    Some(false) => "verifier.judge.advisory_only=false violates the v0.1 advisory-only boundary: a judge may not change task/candidate verdicts or the Gate, and a JudgeAuthorityViolation is REJECT",
                    Some(true) => unreachable!("advisory_only=true is compliant"),
                    None => "verifier.judge.advisory_only is missing (fail-closed): the v0.1 judge must declare advisory_only=true, and an unreported authority is treated as a JudgeAuthorityViolation and REJECT",
                },
            ));
        }
        if claim.family == ClaimFamily::Improvement && judge.same_source.is_none() {
            findings.push(error(
                "E_JUDGE_AUTHORITY",
                "/verifier/judge/same_source",
                "verifier.judge.same_source is missing (fail-closed on improvement claims): whether the judge shares a model/provider/prompt lineage with the candidate must be reported; same_source=true caps C1 and forces human review, so an unreported value cannot be checked",
            ));
        }
    }
    check_impact_radius(&claim, &mut findings);
    if claim.change.candidate_digest == claim.change.baseline_digest {
        findings.push(error(
            "E_CANDIDATE_DIGEST_SAME",
            "/change/candidate_digest",
            "candidate_digest must differ from baseline_digest",
        ));
    }
    // `check_dates` also reports whether its anchor-scoped prereg order check
    // fired; `check_anchor` folds that flag into `anchor.status` so the anchor
    // section cannot report `ok` while an error names a `/anchor/...` path.
    let anchor_prereg_date_order_error = check_dates(&claim, &mut findings);
    check_lineage(&claim, &mut findings);
    check_anchor_selection(&claim, &mut findings);
    // S2 anchor thresholds are opt-in: the function returns `None` (and only
    // warns for a C2+ claim) when the claim has no `anchor` object.
    let anchor_outcome = check_anchor(&claim, &mut findings, anchor_prereg_date_order_error);

    let has_re_grade = optional_present(value, "re_grade");
    let has_re_assessment = optional_present(value, "re_assessment");
    if has_re_grade && has_re_assessment {
        findings.push(error(
            "E_REGRADE_CONFLICT",
            "/re_assessment",
            "re_grade and re_assessment cannot both be present",
        ));
    }

    let mut re_grade = check_re_grade(value, claim.family, &mut findings);
    if has_re_grade
        && has_re_assessment
        && let Some(report) = &mut re_grade
    {
        report.status = "invalid".to_string();
    }
    check_re_assessment(value, &mut findings);
    // Resolve defeaters against the same normalized view that feeds
    // `request_digest`, so unknown fields are ignored consistently: a claim
    // digest and a defeater target cannot disagree about which fields exist.
    let normalized = normalize_claim(value);
    let defeater_summary = check_defeaters(&normalized, &mut findings);

    let mut caps = cap_findings(&claim);
    let anchor = anchor_outcome.map(|outcome| {
        caps.extend(outcome.caps);
        outcome.report
    });
    let effective = effective_grade(&claim, &caps);
    let valid = !findings.iter().any(|finding| finding.severity == "error");

    Ok(CheckReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        request_digest: request_digest(&normalized),
        valid,
        claim_family: claim.family.as_str().to_string(),
        profile: claim.profile.as_str().to_string(),
        declared_grade: claim.declared_grade.label(),
        effective_grade: effective.label(),
        caps,
        findings,
        defeater_summary,
        lineage: LineageReport {
            generation: claim.change.generation,
            parent_claim_id: claim.change.parent_claim_id.clone(),
            // A single-file check never loads the parent, so it cannot claim
            // the parent resolves.
            parent_resolved: false,
            anchor_selection_checked: true,
        },
        re_grade,
        anchor,
        caveats: caveats(),
    })
}

fn parse_claim(path: &Path, value: &Value) -> Result<Claim, CheckError> {
    let object = value.as_object().ok_or_else(|| CheckError::InvalidClaim {
        path: path.to_path_buf(),
        message: "claim must be a JSON object".to_string(),
    })?;
    let schema = object
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| CheckError::MissingSchemaVersion {
            path: path.to_path_buf(),
        })?;
    if schema != CLAIM_SCHEMA {
        return Err(CheckError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: schema.to_string(),
        });
    }

    let claim_id = field_non_blank_string(path, object, "", "claim_id")?;
    let family = parse_field(path, object, "", "claim_family", ClaimFamily::parse)
        .map_err(|message| invalid(path, "/claim_family", message))?;
    let profile = parse_field(path, object, "", "profile", Profile::parse)
        .map_err(|message| invalid(path, "/profile", message))?;
    let declared_grade = parse_field(path, object, "", "declared_grade", Grade::parse)
        .map_err(|message| invalid(path, "/declared_grade", message))?;
    let measured_at = field_string(path, object, "", "measured_at")?;
    let expires_at = field_string(path, object, "", "expires_at")?;
    let evidence_level = parse_field(path, object, "", "evidence_level", EvidenceLevel::parse)
        .map_err(|message| invalid(path, "/evidence_level", message))?;

    let change_object = field_object(path, object, "", "change")?;
    let case_id = field_non_blank_string(path, change_object, "/change", "case_id")?;
    debug_assert!(!is_blank_identity(&case_id));
    let baseline_digest =
        field_non_empty_string(path, change_object, "/change", "baseline_digest")?;
    let candidate_digest =
        field_non_empty_string(path, change_object, "/change", "candidate_digest")?;
    let diff_scope = field_array(path, change_object, "/change", "diff_scope")?;
    if diff_scope.is_empty() {
        return Err(invalid(
            path,
            "/change/diff_scope",
            "diff_scope must be a non-empty array of non-empty strings",
        ));
    }
    for (index, item) in diff_scope.iter().enumerate() {
        match item.as_str() {
            Some(scope) if !scope.is_empty() => {}
            _ => {
                return Err(invalid(
                    path,
                    &format!("/change/diff_scope/{index}"),
                    "diff_scope entries must be non-empty strings",
                ));
            }
        }
    }
    let mutation_kind = field_string(path, change_object, "/change", "mutation_kind")?;
    match mutation_kind.as_str() {
        "single" | "bundle" => {}
        other => {
            return Err(invalid(
                path,
                "/change/mutation_kind",
                format!("unknown mutation_kind `{other}`; expected single or bundle"),
            ));
        }
    }
    let recursion_degree = parse_field(
        path,
        change_object,
        "/change",
        "recursion_degree",
        RecursionDegree::parse,
    )
    .map_err(|message| invalid(path, "/change/recursion_degree", message))?;
    let impact_radius = parse_field(
        path,
        change_object,
        "/change",
        "impact_radius",
        ImpactRadius::parse,
    )
    .map_err(|message| invalid(path, "/change/impact_radius", message))?;
    let external_anchor = optional_bool(path, change_object, "/change", "external_anchor")?;
    let generation = optional_generation(path, change_object)?;
    let parent_claim_id = optional_string(path, change_object, "/change", "parent_claim_id")?;
    let (approval_grant, approval_mode) = parse_approval_grant(path, change_object)?;
    let splits_value = field_array(path, object, "", "splits")?;
    let mut splits: Vec<SplitEntry> = Vec::with_capacity(splits_value.len());
    for (index, item) in splits_value.iter().enumerate() {
        let base = format!("/splits/{index}");
        let split_object = item
            .as_object()
            .ok_or_else(|| invalid(path, &base, "each split must be a JSON object"))?;
        // `split_id` is an identity field: the active schema constrains it with
        // `minLength: 1` + `pattern: "\\S"`, so whitespace-only values are a
        // typed parse error rather than a valid report with a blank identity.
        let split_id = field_non_blank_string(path, split_object, &base, "split_id")?;
        // Duplicate split ids are a typed input error, matching the parse-layer
        // convention for duplicate `anchor.split_refs` and `evaluation_points`.
        // Downstream checks (`check_anchor`, overlap, coverage) resolve a split
        // id with `position()` and would silently bind the first match, so the
        // report could not name one duplicate unambiguously.
        if let Some(first_index) = splits
            .iter()
            .position(|existing| existing.split_id == split_id)
        {
            return Err(invalid(
                path,
                &format!("{base}/split_id"),
                format!(
                    "duplicate split_id `{split_id}`; split_id must be unique (first used by /splits/{first_index})"
                ),
            ));
        }
        let role = parse_field(path, split_object, &base, "role", SplitRole::parse)
            .map_err(|message| invalid(path, &format!("{base}/role"), message))?;
        let execution_role = match split_object.get("execution_role") {
            None | Some(Value::Null) => None,
            Some(Value::String(raw)) => Some(ExecutionRole::parse(raw).ok_or_else(|| {
                invalid(
                    path,
                    &format!("{base}/execution_role"),
                    format!("unknown execution_role `{raw}`; expected anchor"),
                )
            })?),
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("{base}/execution_role"),
                    "field `execution_role` must be a string",
                ));
            }
        };
        let task_set_digest = field_non_empty_string(path, split_object, &base, "task_set_digest")?;
        let selection_eligible =
            optional_bool_value(path, split_object, &base, "selection_eligible")?;
        let feeds_mutation_feedback =
            optional_bool_value(path, split_object, &base, "feeds_mutation_feedback")?;
        let measured_n = optional_usize(path, split_object, &base, "measured_n")?;
        let task_count = optional_usize(path, split_object, &base, "task_count")?;
        let freeze_state = match split_object.get("freeze_state") {
            None | Some(Value::Null) => FreezeState::Declared,
            Some(Value::String(raw)) => FreezeState::parse(raw).ok_or_else(|| {
                invalid(
                    path,
                    &format!("{base}/freeze_state"),
                    format!("unknown freeze_state `{raw}`; expected declared or frozen"),
                )
            })?,
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("{base}/freeze_state"),
                    "field `freeze_state` must be a string",
                ));
            }
        };
        let frozen_at = optional_date_string(path, split_object, &base, "frozen_at")?;
        let freeze_receipt = parse_freeze_receipt(path, split_object, &base)?;
        let same_code_count = optional_usize(path, split_object, &base, "same_code_count")?;
        let (provenance_class, provenance_present) = match split_object.get("provenance_class") {
            None | Some(Value::Null) => (ProvenanceClass::RealTask, false),
            Some(Value::String(raw)) => (
                ProvenanceClass::parse(raw).ok_or_else(|| {
                    invalid(
                        path,
                        &format!("{base}/provenance_class"),
                        format!(
                            "unknown provenance_class `{raw}`; expected real_task, public_benchmark_proxy or synthetic"
                        ),
                    )
                })?,
                true,
            ),
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("{base}/provenance_class"),
                    "field `provenance_class` must be a string",
                ));
            }
        };
        let exposure_status = match split_object.get("exposure_status") {
            None | Some(Value::Null) => ExposureStatus::NotExposed,
            Some(Value::String(raw)) => ExposureStatus::parse(raw).ok_or_else(|| {
                invalid(
                    path,
                    &format!("{base}/exposure_status"),
                    format!(
                        "unknown exposure_status `{raw}`; expected not_exposed, gate_read, feedback_exposed or sealed_read"
                    ),
                )
            })?,
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("{base}/exposure_status"),
                    "field `exposure_status` must be a string",
                ));
            }
        };
        let disjoint_from = parse_disjoint_from(path, split_object, &base)?;
        let evaluation_points = parse_evaluation_points(path, split_object, &base)?;
        splits.push(SplitEntry {
            split_id,
            role,
            execution_role,
            task_set_digest,
            selection_eligible,
            feeds_mutation_feedback,
            measured_n,
            task_count,
            freeze_state,
            frozen_at,
            freeze_receipt,
            same_code_count,
            provenance_class,
            provenance_present,
            exposure_status,
            disjoint_from,
            evaluation_points,
        });
    }

    let anchor = parse_anchor(path, object)?;

    let budget_object = field_object(path, object, "", "budget")?;
    let design_match = field_bool(path, budget_object, "/budget", "design_match")?;
    let usage_match = parse_field(
        path,
        budget_object,
        "/budget",
        "usage_match",
        UsageMatch::parse,
    )
    .map_err(|message| invalid(path, "/budget/usage_match", message))?;

    let verifier_object = field_object(path, object, "", "verifier")?;
    let vq_status = parse_field(
        path,
        verifier_object,
        "/verifier",
        "vq_status",
        VqStatus::parse,
    )
    .map_err(|message| invalid(path, "/verifier/vq_status", message))?;
    let same_source = field_bool(path, verifier_object, "/verifier", "same_source")?;
    let vi_level = parse_field(
        path,
        verifier_object,
        "/verifier",
        "vi_level",
        ViLevel::parse,
    )
    .map_err(|message| invalid(path, "/verifier/vi_level", message))?;
    // `verifier_id` and `calibration_id` are optional identity bindings. A
    // present, non-null value must match the schema shape: `verifier_id` is a
    // non-empty string (minLength 1) and `calibration_id` is any string (the
    // schema declares no minLength, so an empty calibration_id is legal).
    match verifier_object.get("verifier_id") {
        None | Some(Value::Null) => {}
        Some(Value::String(raw)) if !raw.is_empty() => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/verifier/verifier_id",
                "verifier.verifier_id must be a non-empty string",
            ));
        }
    }
    match verifier_object.get("calibration_id") {
        None | Some(Value::Null) => {}
        Some(Value::String(_)) => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/verifier/calibration_id",
                "verifier.calibration_id must be a string",
            ));
        }
    }
    // `jvr` and `visibility_receipt_digest` are schema fields this checker
    // does not read for any finding, cap or digest. A present, non-null value
    // must still match the schema shape: `jvr` is an object (its contents and
    // the unsigned J-09 `diagnostic_only` rule are not read) and
    // `visibility_receipt_digest` is any string (the schema sets no minLength,
    // so an empty string is legal). A wrong type is a typed `InvalidClaim`.
    match verifier_object.get("jvr") {
        None | Some(Value::Null) => {}
        Some(Value::Object(_)) => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/verifier/jvr",
                "verifier.jvr must be an object",
            ));
        }
    }
    match verifier_object.get("visibility_receipt_digest") {
        None | Some(Value::Null) => {}
        Some(Value::String(_)) => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/verifier/visibility_receipt_digest",
                "verifier.visibility_receipt_digest must be a string",
            ));
        }
    }
    let judge = parse_judge(path, verifier_object, "/verifier")?;
    // `$defs/verifier` sets `unevaluatedProperties: false`. A misspelled
    // identity key (`verifierId`, `calibrationId`) must be a typed error;
    // silently dropping it would leave the claim valid with the same digest
    // as one that never carried the identity binding.
    const VERIFIER_KEYS: [&str; 8] = [
        "vq_status",
        "same_source",
        "vi_level",
        "verifier_id",
        "jvr",
        "calibration_id",
        "visibility_receipt_digest",
        "judge",
    ];
    reject_unknown_keys(
        path,
        verifier_object,
        "/verifier",
        "verifier",
        &VERIFIER_KEYS,
    )?;

    // The root exposes an optional `supersedes` identity. The checker enforces
    // the schema type shape plus a deliberately stricter non-blank rule:
    // absent or `null` is legal, and a present, non-null value must be a
    // non-blank string. The schema only declares `minLength: 1` for this field,
    // so rejecting an all-whitespace value (ECMA-262 `\S`) is a checker-side
    // tightening beyond the schema. The value is not stored and not projected
    // into `request_digest`, a self-reference is not rejected, and the
    // normalized view has no `/supersedes` key, so a defeater that targets
    // `/supersedes` stays unresolved.
    match object.get("supersedes") {
        None | Some(Value::Null) => {}
        Some(_) => {
            let _ = field_non_blank_string(path, object, "", "supersedes")?;
        }
    }

    // Schema-declared root fields the checker does not consume are
    // shape-checked only: contents are never read, never feed findings or
    // caps, and never enter `request_digest`. `transfer_edges` (pending_m2)
    // is an array of objects, `evidence_refs` an array of non-empty strings
    // (the schema's `minLength: 1`), and `plan_ref` (pending_s2) an object.
    // Absent and `null` are the same opt-in boundary for all three.
    match object.get("transfer_edges") {
        None | Some(Value::Null) => {}
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                if !item.is_object() {
                    return Err(invalid(
                        path,
                        &format!("/transfer_edges/{index}"),
                        "transfer_edges entries must be JSON objects",
                    ));
                }
            }
        }
        Some(_) => {
            return Err(invalid(
                path,
                "/transfer_edges",
                "field `transfer_edges` must be an array of objects or null",
            ));
        }
    }
    match object.get("evidence_refs") {
        None | Some(Value::Null) => {}
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                match item.as_str() {
                    Some(text) if !text.is_empty() => {}
                    _ => {
                        return Err(invalid(
                            path,
                            &format!("/evidence_refs/{index}"),
                            "evidence_refs entries must be non-empty strings",
                        ));
                    }
                }
            }
        }
        Some(_) => {
            return Err(invalid(
                path,
                "/evidence_refs",
                "field `evidence_refs` must be an array of strings or null",
            ));
        }
    }
    match object.get("plan_ref") {
        None | Some(Value::Null) | Some(Value::Object(_)) => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/plan_ref",
                "field `plan_ref` must be a JSON object or null",
            ));
        }
    }

    // `defeaters`, `re_grade` and `re_assessment` are optional; their known
    // fields are checked as findings in
    // `check_defeaters`/`check_re_grade`/`check_re_assessment`. The schema
    // closes all three containers with `unevaluatedProperties: false`, so an
    // unknown key is a typed parse error (lexicographically first, RFC 6901
    // pointer) instead of a silently dropped extension that would leave the
    // digest unchanged. Non-object shapes keep their existing finding paths.
    if let Some(defeaters) = object.get("defeaters").filter(|value| !value.is_null()) {
        let Some(items) = defeaters.as_array() else {
            return Err(invalid(
                path,
                "/defeaters",
                "field `defeaters` must be an array",
            ));
        };
        const DEFEATER_KEYS: [&str; 8] = [
            "defeater_id",
            "kind",
            "target_kind",
            "target_ref",
            "trigger",
            "evidence_refs",
            "resolution",
            "status",
        ];
        for (index, item) in items.iter().enumerate() {
            if let Some(entry) = item.as_object() {
                reject_unknown_keys(
                    path,
                    entry,
                    &format!("/defeaters/{index}"),
                    "defeater",
                    &DEFEATER_KEYS,
                )?;
            }
        }
    }
    for (key, known) in [
        ("re_grade", &["from", "to", "rule_version"][..]),
        ("re_assessment", &["trigger", "evidence_refs"][..]),
    ] {
        if let Some(entry) = object
            .get(key)
            .filter(|value| !value.is_null())
            .and_then(Value::as_object)
        {
            reject_unknown_keys(path, entry, &format!("/{key}"), key, known)?;
        }
    }

    Ok(Claim {
        claim_id,
        family,
        profile,
        declared_grade,
        measured_at,
        expires_at,
        change: Change {
            baseline_digest,
            candidate_digest,
            recursion_degree,
            impact_radius,
            external_anchor,
            generation,
            parent_claim_id,
            approval_grant,
            approval_mode,
        },
        splits,
        budget: Budget {
            design_match,
            usage_match,
        },
        verifier: Verifier {
            vq_status,
            same_source,
            vi_level,
            judge,
        },
        evidence_level,
        anchor,
    })
}

fn invalid(path: &Path, pointer: &str, message: impl Into<String>) -> CheckError {
    CheckError::InvalidClaim {
        path: path.to_path_buf(),
        message: format!("{pointer}: {}", message.into()),
    }
}

fn field_object<'a>(
    path: &Path,
    object: &'a Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<&'a Map<String, Value>, CheckError> {
    let pointer = format!("{base}/{key}");
    match object.get(key) {
        Some(Value::Object(inner)) => Ok(inner),
        Some(_) => Err(invalid(
            path,
            &pointer,
            format!("field `{key}` must be a JSON object"),
        )),
        None => Err(invalid(
            path,
            &pointer,
            format!("missing object field `{key}`"),
        )),
    }
}

fn field_array<'a>(
    path: &Path,
    object: &'a Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<&'a Vec<Value>, CheckError> {
    let pointer = format!("{base}/{key}");
    match object.get(key) {
        Some(Value::Array(inner)) => Ok(inner),
        Some(_) => Err(invalid(
            path,
            &pointer,
            format!("field `{key}` must be an array"),
        )),
        None => Err(invalid(
            path,
            &pointer,
            format!("missing array field `{key}`"),
        )),
    }
}

fn field_string(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<String, CheckError> {
    let pointer = format!("{base}/{key}");
    match object.get(key).and_then(Value::as_str) {
        Some(value) => Ok(value.to_string()),
        None => Err(invalid(
            path,
            &pointer,
            format!("field `{key}` must be a string"),
        )),
    }
}

fn field_non_empty_string(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<String, CheckError> {
    let pointer = format!("{base}/{key}");
    let value = field_string(path, object, base, key)?;
    if value.is_empty() {
        return Err(invalid(
            path,
            &pointer,
            format!("field `{key}` must be a non-empty string"),
        ));
    }
    Ok(value)
}

/// ECMA-262 `\s`: WhiteSpace (TAB, VT, FF, SP, NBSP, ZWNBSP, and the Zs
/// category) plus LineTerminator (LF, CR, LS, PS). U+0085 (NEL) is Unicode
/// White_Space but not ECMA-262 whitespace, so it is deliberately excluded to
/// match the active schema's `pattern: "\\S"` (JSON Schema regexes are
/// ECMA-262). Rust's `char::is_whitespace` would disagree on both U+FEFF and
/// U+0085.
fn is_ecma_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    ) || ('\u{2000}'..='\u{200A}').contains(&c)
}

/// True when every character is ECMA-262 whitespace, i.e. the string has no
/// content the schema's `pattern: "\\S"` would accept.
fn is_blank_identity(value: &str) -> bool {
    !value.chars().any(|c| !is_ecma_whitespace(c))
}

/// A string that must contain at least one character outside the ECMA-262 `\s`
/// set. The active schema constrains `claim_id`, `change.case_id` and
/// `splits[].split_id` with `pattern: "\\S"`, so this mirrors that set rather
/// than Rust `str::trim`; U+FEFF (ZWNBSP) is rejected and U+0085 (NEL) is
/// accepted exactly as the schema does. The original string is returned
/// unchanged: surrounding spaces are legal and never trimmed, so an ID that
/// carries them keeps its exact digest. The identity fields `claim_id`,
/// `change.case_id` and `splits[].split_id` parse through this helper; the
/// optional `parent_claim_id` shares `is_blank_identity` in the lineage check.
/// The top-level `supersedes` also parses through this helper even though the
/// schema only declares `minLength: 1` for it: rejecting an all-whitespace
/// value is a deliberate checker-side tightening beyond the schema. The
/// schema's remaining minLength-only strings keep `field_non_empty_string`.
fn field_non_blank_string(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<String, CheckError> {
    let pointer = format!("{base}/{key}");
    let value = field_string(path, object, base, key)?;
    if is_blank_identity(&value) {
        return Err(invalid(
            path,
            &pointer,
            format!(
                "field `{key}` must be a non-empty string containing a non-whitespace character"
            ),
        ));
    }
    Ok(value)
}

fn field_bool(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<bool, CheckError> {
    let pointer = format!("{base}/{key}");
    match object.get(key) {
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(invalid(
            path,
            &pointer,
            format!("field `{key}` must be a boolean"),
        )),
        None => Err(invalid(
            path,
            &pointer,
            format!("missing boolean field `{key}`"),
        )),
    }
}

fn optional_bool(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<bool, CheckError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a boolean"),
        )),
    }
}

/// Parse an optional boolean and keep the explicit/absent distinction. A JSON
/// null is treated as absent, matching the `execution_role` convention.
fn optional_bool_value(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<Option<bool>, CheckError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a boolean"),
        )),
    }
}

/// Parse an optional string field. A JSON null is treated as absent, so a null
/// `parent_claim_id` is the same as omitting it.
fn optional_string(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<Option<String>, CheckError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a string"),
        )),
    }
}

/// Parse optional `change.generation`: default 0, a non-negative integer no
/// larger than `MAX_GENERATION`. A negative, fractional, string or
/// out-of-range value is a typed input error, not a finding.
fn optional_generation(path: &Path, change: &Map<String, Value>) -> Result<usize, CheckError> {
    match change.get("generation") {
        Some(Value::Null) | None => Ok(0),
        Some(Value::Number(number)) => match number.as_u64() {
            Some(value) if value <= MAX_GENERATION => Ok(value as usize),
            Some(value) => Err(invalid(
                path,
                "/change/generation",
                format!("generation must be at most {MAX_GENERATION}, not {value}"),
            )),
            None => Err(invalid(
                path,
                "/change/generation",
                "field `generation` must be a non-negative integer",
            )),
        },
        Some(_) => Err(invalid(
            path,
            "/change/generation",
            "field `generation` must be a non-negative integer",
        )),
    }
}

/// Parse an optional non-negative integer field. A JSON null or an absent
/// field means the semantic default `0`; negative, fractional or non-number
/// values are typed errors.
fn optional_usize(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<usize, CheckError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(0),
        Some(Value::Number(number)) => match number.as_u64() {
            Some(value) => Ok(value as usize),
            None => Err(invalid(
                path,
                &format!("{base}/{key}"),
                format!("field `{key}` must be a non-negative integer"),
            )),
        },
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a non-negative integer"),
        )),
    }
}

/// Parse a required non-negative integer field.
fn required_usize(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<usize, CheckError> {
    match object.get(key) {
        Some(Value::Number(number)) => match number.as_u64() {
            Some(value) => Ok(value as usize),
            None => Err(invalid(
                path,
                &format!("{base}/{key}"),
                format!("field `{key}` must be a non-negative integer"),
            )),
        },
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a non-negative integer"),
        )),
        None => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("missing integer field `{key}`"),
        )),
    }
}

/// Parse a required finite number field.
fn required_f64(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<f64, CheckError> {
    match object.get(key) {
        Some(Value::Number(number)) => number.as_f64().ok_or_else(|| {
            invalid(
                path,
                &format!("{base}/{key}"),
                format!("field `{key}` must be a finite number"),
            )
        }),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a number"),
        )),
        None => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("missing number field `{key}`"),
        )),
    }
}

/// Parse an optional finite number field. A JSON null is absent.
fn optional_f64(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<Option<f64>, CheckError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(Value::Number(number)) => number.as_f64().map(Some).ok_or_else(|| {
            invalid(
                path,
                &format!("{base}/{key}"),
                format!("field `{key}` must be a finite number"),
            )
        }),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a number"),
        )),
    }
}

/// Parse an optional `YYYY-MM-DD` date field. A JSON null is absent; a present
/// string must be a real calendar date.
fn optional_date_string(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    key: &str,
) -> Result<Option<String>, CheckError> {
    match optional_string(path, object, base, key)? {
        None => Ok(None),
        Some(value) if parse_date(&value).is_some() => Ok(Some(value)),
        Some(_) => Err(invalid(
            path,
            &format!("{base}/{key}"),
            format!("field `{key}` must be a real YYYY-MM-DD date"),
        )),
    }
}

/// Parse the optional `freeze_receipt` object. A present receipt must carry
/// non-empty `kind`/`digest` strings and a real `YYYY-MM-DD` `recorded_at`; a
/// boolean or other shape is a typed error, because a self-reported boolean is
/// not a receipt.
fn parse_freeze_receipt(
    path: &Path,
    split: &Map<String, Value>,
    base: &str,
) -> Result<Option<FreezeReceipt>, CheckError> {
    let Some(raw) = split.get("freeze_receipt").filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let Some(receipt) = raw.as_object() else {
        return Err(invalid(
            path,
            &format!("{base}/freeze_receipt"),
            "field `freeze_receipt` must be a JSON object with kind, digest and recorded_at",
        ));
    };
    let receipt_base = format!("{base}/freeze_receipt");
    let recorded_at = field_non_empty_string(path, receipt, &receipt_base, "recorded_at")?;
    if parse_date(&recorded_at).is_none() {
        return Err(invalid(
            path,
            &format!("{receipt_base}/recorded_at"),
            "freeze_receipt.recorded_at must be a real YYYY-MM-DD date",
        ));
    }
    Ok(Some(FreezeReceipt {
        kind: field_non_empty_string(path, receipt, &receipt_base, "kind")?,
        digest: field_non_empty_string(path, receipt, &receipt_base, "digest")?,
        recorded_at,
    }))
}

/// Parse `splits[].disjoint_from`: a list of `{split_id, task_overlap_count,
/// checked_digest}` entries. An absent field or `[]` is the empty list.
fn parse_disjoint_from(
    path: &Path,
    split: &Map<String, Value>,
    base: &str,
) -> Result<Vec<DisjointFrom>, CheckError> {
    let Some(raw) = split.get("disjoint_from").filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let Some(items) = raw.as_array() else {
        return Err(invalid(
            path,
            &format!("{base}/disjoint_from"),
            "field `disjoint_from` must be an array",
        ));
    };
    let mut disjoint_from = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let entry_base = format!("{base}/disjoint_from/{index}");
        let Some(object) = item.as_object() else {
            return Err(invalid(
                path,
                &entry_base,
                "each disjoint_from entry must be a JSON object",
            ));
        };
        disjoint_from.push(DisjointFrom {
            split_id: field_non_empty_string(path, object, &entry_base, "split_id")?,
            task_overlap_count: optional_usize(path, object, &entry_base, "task_overlap_count")?,
            checked_digest: field_non_empty_string(path, object, &entry_base, "checked_digest")?,
        });
    }
    Ok(disjoint_from)
}

/// Parse `splits[].evaluation_points`: a subset of `baseline`/`candidate`.
/// Duplicate arms are a typed error so "both arms" cannot be satisfied by a
/// repeated single arm.
fn parse_evaluation_points(
    path: &Path,
    split: &Map<String, Value>,
    base: &str,
) -> Result<Vec<EvaluationPoint>, CheckError> {
    let Some(raw) = split
        .get("evaluation_points")
        .filter(|value| !value.is_null())
    else {
        return Ok(Vec::new());
    };
    let Some(items) = raw.as_array() else {
        return Err(invalid(
            path,
            &format!("{base}/evaluation_points"),
            "field `evaluation_points` must be an array",
        ));
    };
    let mut points = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(raw_point) = item.as_str() else {
            return Err(invalid(
                path,
                &format!("{base}/evaluation_points/{index}"),
                "evaluation_points entries must be strings",
            ));
        };
        let point = EvaluationPoint::parse(raw_point).ok_or_else(|| {
            invalid(
                path,
                &format!("{base}/evaluation_points/{index}"),
                format!("unknown evaluation point `{raw_point}`; expected baseline or candidate"),
            )
        })?;
        if points.contains(&point) {
            return Err(invalid(
                path,
                &format!("{base}/evaluation_points/{index}"),
                format!("duplicate evaluation point `{raw_point}`"),
            ));
        }
        points.push(point);
    }
    Ok(points)
}

/// Parse the optional `verifier.judge` object. An absent key and a JSON null
/// are both `None`, matching the `execution_role` convention, so `judge: null`
/// cannot masquerade as a non-compliant judge. A non-object is a typed error;
/// the two consumed booleans keep their explicit/absent state so the checker
/// can distinguish `advisory_only=false` (a violation) from a missing field
/// (fail-closed) instead of collapsing both into `false`.
///
/// `$defs/verifier.properties.judge` and its `calibration` both set
/// `unevaluatedProperties: false`, so a non-null judge object rejects unknown
/// keys and a non-null calibration object rejects unknown keys below
/// `gold_set`/`metrics`/`thresholds`. A misspelled extension key would otherwise
/// be silently dropped. The schema types `calibration` as `[object, null]` and
/// each of its three declared keys the same way, so a present non-null
/// `calibration` must be an object and a present non-null
/// `gold_set`/`metrics`/`thresholds` must be an object; any other shape is a
/// typed error rather than a silently ignored value. `calibration` contents
/// still do not feed findings, caps or the digest. Order is deliberate: the two
/// known booleans are type-checked first, then judge-level unknown keys, then
/// calibration-level unknown keys, then the calibration shape checks, so the
/// existing `verifier` top-level rejection stays last.
fn parse_judge(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
) -> Result<Option<Judge>, CheckError> {
    let Some(raw) = object.get("judge").filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let Some(judge_object) = raw.as_object() else {
        return Err(invalid(
            path,
            &format!("{base}/judge"),
            "field `judge` must be a JSON object",
        ));
    };
    let judge_base = format!("{base}/judge");
    let judge = Judge {
        advisory_only: optional_bool_value(path, judge_object, &judge_base, "advisory_only")?,
        same_source: optional_bool_value(path, judge_object, &judge_base, "same_source")?,
    };
    const JUDGE_KEYS: [&str; 3] = ["advisory_only", "same_source", "calibration"];
    reject_unknown_keys(
        path,
        judge_object,
        &judge_base,
        "verifier.judge",
        &JUDGE_KEYS,
    )?;
    // A null calibration and an absent calibration are the same opt-in
    // boundary. A present non-null calibration must be an object: the schema
    // types it `[object, null]`, so a string/array/number is a typed shape
    // error instead of a value the checker silently ignores. Inside the
    // object, `gold_set`/`metrics`/`thresholds` are `[object, null]` too.
    if let Some(raw_calibration) = judge_object
        .get("calibration")
        .filter(|value| !value.is_null())
    {
        let Some(calibration) = raw_calibration.as_object() else {
            return Err(invalid(
                path,
                &format!("{judge_base}/calibration"),
                "field `calibration` must be a JSON object or null",
            ));
        };
        const CALIBRATION_KEYS: [&str; 3] = ["gold_set", "metrics", "thresholds"];
        reject_unknown_keys(
            path,
            calibration,
            &format!("{judge_base}/calibration"),
            "verifier.judge.calibration",
            &CALIBRATION_KEYS,
        )?;
        for key in CALIBRATION_KEYS {
            match calibration.get(key) {
                None | Some(Value::Null) | Some(Value::Object(_)) => {}
                Some(_) => {
                    return Err(invalid(
                        path,
                        &format!("{judge_base}/calibration/{key}"),
                        format!("field `calibration.{key}` must be a JSON object or null"),
                    ));
                }
            }
        }
    }
    Ok(Some(judge))
}

/// Parse the optional top-level `anchor` object. Shape, enum and range errors
/// are typed input errors; resolving `split_refs` against the split list is a
/// finding (`E_ANCHOR_SPLIT_REF`) so a report is still produced.
fn parse_anchor(path: &Path, object: &Map<String, Value>) -> Result<Option<Anchor>, CheckError> {
    let Some(raw) = object.get("anchor").filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let Some(anchor) = raw.as_object() else {
        return Err(invalid(
            path,
            "/anchor",
            "field `anchor` must be a JSON object",
        ));
    };

    let refs = field_array(path, anchor, "/anchor", "split_refs")?;
    if refs.is_empty() {
        return Err(invalid(
            path,
            "/anchor/split_refs",
            "anchor.split_refs must be a non-empty array of split ids",
        ));
    }
    let mut split_refs: Vec<String> = Vec::with_capacity(refs.len());
    for (index, item) in refs.iter().enumerate() {
        let Some(split_id) = item.as_str().filter(|split_id| !split_id.is_empty()) else {
            return Err(invalid(
                path,
                &format!("/anchor/split_refs/{index}"),
                "anchor.split_refs entries must be non-empty strings",
            ));
        };
        if split_refs.iter().any(|existing| existing == split_id) {
            return Err(invalid(
                path,
                &format!("/anchor/split_refs/{index}"),
                format!("duplicate anchor.split_refs entry `{split_id}`"),
            ));
        }
        split_refs.push(split_id.to_string());
    }

    let non_inferiority = field_object(path, anchor, "/anchor", "non_inferiority")?;
    let ni_base = "/anchor/non_inferiority";
    let prereg_object = field_object(path, non_inferiority, ni_base, "prereg")?;
    let prereg_base = "/anchor/non_inferiority/prereg";
    field_non_empty_string(path, prereg_object, prereg_base, "prereg_id")?;
    field_non_empty_string(path, prereg_object, prereg_base, "prereg_digest")?;
    let prereg_frozen_at = field_string(path, prereg_object, prereg_base, "frozen_at")?;
    if parse_date(&prereg_frozen_at).is_none() {
        return Err(invalid(
            path,
            &format!("{prereg_base}/frozen_at"),
            "prereg.frozen_at must be a real YYYY-MM-DD date",
        ));
    }

    let min_anchor_n = required_usize(path, non_inferiority, ni_base, "min_anchor_n")?;
    if min_anchor_n == 0 {
        return Err(invalid(
            path,
            &format!("{ni_base}/min_anchor_n"),
            "anchor.non_inferiority.min_anchor_n must be at least 1",
        ));
    }
    let margin_pp = required_f64(path, non_inferiority, ni_base, "margin_pp")?;
    if !(margin_pp > 0.0 && margin_pp < 100.0) {
        return Err(invalid(
            path,
            &format!("{ni_base}/margin_pp"),
            "anchor.non_inferiority.margin_pp must be in the open interval (0, 100)",
        ));
    }
    match non_inferiority.get("direction") {
        None | Some(Value::Null) => {}
        Some(Value::String(direction)) if direction == "degradation_is_positive" => {}
        Some(_) => {
            return Err(invalid(
                path,
                &format!("{ni_base}/direction"),
                "anchor.non_inferiority.direction is fixed to `degradation_is_positive` in this slice",
            ));
        }
    }
    let method = parse_field(
        path,
        non_inferiority,
        ni_base,
        "method",
        NonInferiorityMethod::parse,
    )
    .map_err(|message| invalid(path, &format!("{ni_base}/method"), message))?;
    let rule = parse_field(
        path,
        non_inferiority,
        ni_base,
        "rule",
        NonInferiorityRule::parse,
    )
    .map_err(|message| invalid(path, &format!("{ni_base}/rule"), message))?;
    let point_estimate_pp = required_f64(path, non_inferiority, ni_base, "point_estimate_pp")?;
    let upper_bound_pp = required_f64(path, non_inferiority, ni_base, "upper_bound_pp")?;
    for (key, value) in [
        ("point_estimate_pp", point_estimate_pp),
        ("upper_bound_pp", upper_bound_pp),
    ] {
        if !(-100.0..=100.0).contains(&value) {
            return Err(invalid(
                path,
                &format!("{ni_base}/{key}"),
                format!("anchor.non_inferiority.{key} must be within [-100, 100]"),
            ));
        }
    }
    let lower_bound_pp = optional_f64(path, non_inferiority, ni_base, "lower_bound_pp")?;
    if let Some(lower) = lower_bound_pp
        && !(-100.0..=100.0).contains(&lower)
    {
        return Err(invalid(
            path,
            &format!("{ni_base}/lower_bound_pp"),
            "anchor.non_inferiority.lower_bound_pp must be within [-100, 100]",
        ));
    }
    // The regression rules compare the point estimate with the margin and the
    // upper bound; a contradictory interval would make those branches report a
    // relation the declared rule does not support, so it is a typed error.
    if let Some(lower) = lower_bound_pp
        && lower > point_estimate_pp
    {
        return Err(invalid(
            path,
            &format!("{ni_base}/lower_bound_pp"),
            "anchor.non_inferiority.lower_bound_pp must be <= point_estimate_pp",
        ));
    }
    if point_estimate_pp > upper_bound_pp {
        return Err(invalid(
            path,
            &format!("{ni_base}/upper_bound_pp"),
            "anchor.non_inferiority.upper_bound_pp must be >= point_estimate_pp",
        ));
    }
    let regression_events = optional_usize(path, non_inferiority, ni_base, "regression_events")?;

    Ok(Some(Anchor {
        split_refs,
        non_inferiority: NonInferiority {
            min_anchor_n,
            margin_pp,
            method,
            rule,
            point_estimate_pp,
            upper_bound_pp,
            regression_events,
            prereg_frozen_at,
        },
    }))
}

/// Parse the optional `change.approval_grant` object required by a d1 claim.
/// Returns `(false, None)` when absent; a present grant must be a complete,
/// non-empty shape so a malformed grant cannot silently satisfy the d1
/// requirement. The optional `approval_mode` is returned for the d1 one-shot
/// rule: only an absent mode or `one_shot` satisfies the track, while a value
/// outside the schema's four-value enum is a typed input error at this layer.
/// `grant_ref` is shape-checked by `parse_grant_ref`; a malformed reference is
/// a typed error, not a grant that merely fails the d1 rule. The sibling
/// `linkage` key is enum-checked only and stays out of the digest.
fn parse_approval_grant(
    path: &Path,
    change: &Map<String, Value>,
) -> Result<(bool, Option<String>), CheckError> {
    let Some(raw) = change
        .get("approval_grant")
        .filter(|value| !value.is_null())
    else {
        return Ok((false, None));
    };
    let Some(grant) = raw.as_object() else {
        return Err(invalid(
            path,
            "/change/approval_grant",
            "field `approval_grant` must be a JSON object",
        ));
    };
    for key in ["owner", "scope", "rollback_ref"] {
        field_non_empty_string(path, grant, "/change/approval_grant", key)?;
    }
    match grant.get("max_uses").and_then(Value::as_u64) {
        Some(uses) if uses > 0 => {}
        _ => {
            return Err(invalid(
                path,
                "/change/approval_grant/max_uses",
                "approval_grant.max_uses must be a positive integer",
            ));
        }
    }
    let expires_at = field_string(path, grant, "/change/approval_grant", "expires_at")?;
    if parse_date(&expires_at).is_none() {
        return Err(invalid(
            path,
            "/change/approval_grant/expires_at",
            "approval_grant.expires_at must be a real YYYY-MM-DD date",
        ));
    }
    let approval_mode = optional_string(path, grant, "/change/approval_grant", "approval_mode")?;
    parse_grant_ref(path, grant)?;
    // `linkage` is a sibling of `grant_ref`, not an inner key. This batch only
    // checks its schema enum; it is not projected into `request_digest`.
    match grant.get("linkage") {
        None | Some(Value::Null) => {}
        Some(Value::String(linkage))
            if matches!(
                linkage.as_str(),
                "dereferenced" | "self_attested" | "legacy_shape_only"
            ) => {}
        Some(_) => {
            return Err(invalid(
                path,
                "/change/approval_grant/linkage",
                "approval_grant.linkage must be dereferenced, self_attested, legacy_shape_only or null",
            ));
        }
    }
    if let Some(mode) = approval_mode.as_deref()
        && !matches!(
            mode,
            "one_shot" | "allow_session" | "policy_amendment" | "standing_policy"
        )
    {
        return Err(invalid(
            path,
            "/change/approval_grant/approval_mode",
            format!(
                "approval_grant.approval_mode `{mode}` is not one of one_shot, allow_session, policy_amendment or standing_policy"
            ),
        ));
    }
    // `$defs/approval_grant` sets `unevaluatedProperties: false`. Rejecting
    // unknown keys closes the misspelling hole: `approvalMode` previously fell
    // back to the `one_shot` default and could satisfy the d1 track, and a
    // misspelled `grantRef` was silently kept out of the digest.
    const APPROVAL_GRANT_KEYS: [&str; 8] = [
        "owner",
        "scope",
        "rollback_ref",
        "max_uses",
        "expires_at",
        "grant_ref",
        "linkage",
        "approval_mode",
    ];
    reject_unknown_keys(
        path,
        grant,
        "/change/approval_grant",
        "approval_grant",
        &APPROVAL_GRANT_KEYS,
    )?;
    Ok((true, approval_mode))
}

/// Shape-check the optional `change.approval_grant.grant_ref`. The schema makes
/// it an object closed over `grant_id`, `grant_digest` and `grant_version`,
/// each a string with minLength 1, so a present non-null value must be a
/// non-empty closed object. Error order is deterministic: non-object first,
/// then the schema's `required` order for missing keys and value shape, then
/// the lexicographically first unknown key.
fn parse_grant_ref(path: &Path, grant: &Map<String, Value>) -> Result<(), CheckError> {
    const GRANT_REF: &str = "/change/approval_grant/grant_ref";
    const REQUIRED: [&str; 3] = ["grant_id", "grant_digest", "grant_version"];
    let Some(raw) = grant.get("grant_ref").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let Some(grant_ref) = raw.as_object() else {
        return Err(invalid(
            path,
            GRANT_REF,
            "field `grant_ref` must be a JSON object",
        ));
    };
    for key in REQUIRED {
        match grant_ref.get(key) {
            None => {
                return Err(invalid(
                    path,
                    &format!("{GRANT_REF}/{key}"),
                    format!("missing required field `{key}` in grant_ref"),
                ));
            }
            Some(Value::String(text)) if !text.is_empty() => {}
            Some(_) => {
                return Err(invalid(
                    path,
                    &format!("{GRANT_REF}/{key}"),
                    format!("grant_ref.{key} must be a non-empty string"),
                ));
            }
        }
    }
    reject_unknown_keys(path, grant_ref, GRANT_REF, "grant_ref", &REQUIRED)?;
    Ok(())
}

/// Reject the lexicographically first field outside `known`, for objects the
/// schema declares with `unevaluatedProperties: false`. The reported path is
/// an RFC 6901 JSON Pointer built from the escaped key, so an unknown key that
/// itself contains `/` or `~` still yields a resolvable pointer.
fn reject_unknown_keys(
    path: &Path,
    object: &Map<String, Value>,
    base: &str,
    name: &str,
    known: &[&str],
) -> Result<(), CheckError> {
    if let Some(key) = object
        .keys()
        .filter(|key| !known.contains(&key.as_str()))
        .min()
    {
        return Err(invalid(
            path,
            &format!("{base}/{}", escape_pointer_token(key)),
            format!("unknown field `{key}` in {name}"),
        ));
    }
    Ok(())
}

/// Escape one JSON Pointer reference token per RFC 6901: `~` becomes `~0` and
/// `/` becomes `~1` (in that order).
fn escape_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn parse_field<T>(
    _path: &Path,
    object: &Map<String, Value>,
    _base: &str,
    key: &str,
    parser: fn(&str) -> Option<T>,
) -> Result<T, String> {
    let raw = object
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("field `{key}` must be a string"))?;
    parser(raw).ok_or_else(|| format!("unknown value `{raw}`"))
}

/// Returns `true` when the anchor-scoped preregistration order check fired, so
/// `check_anchor` can report `status=rejected` for an error whose path is
/// under `/anchor/...`. The error still adds no cap and never changes the
/// digest.
fn check_dates(claim: &Claim, findings: &mut Vec<Finding>) -> bool {
    let measured = parse_date(&claim.measured_at);
    let expires = parse_date(&claim.expires_at);
    if measured.is_none() {
        findings.push(error(
            "E_DATE_FORMAT",
            "/measured_at",
            "measured_at must be a real YYYY-MM-DD date",
        ));
    }
    if expires.is_none() {
        findings.push(error(
            "E_DATE_FORMAT",
            "/expires_at",
            "expires_at must be a real YYYY-MM-DD date",
        ));
    }
    if let (Some(measured), Some(expires)) = (measured, expires)
        && expires < measured
    {
        findings.push(error(
            "E_DATE_ORDER",
            "/expires_at",
            "expires_at must be on or after measured_at",
        ));
    }
    // Claim-level preregistration order: a preregistration frozen after the
    // claim was measured cannot have bound the measurement. This reuses the
    // claim date-order error (`E_DATE_ORDER`, valid=false) and adds no cap;
    // the split-level `frozen_at`/`freeze_receipt` order stays a
    // `W_ANCHOR_UNFROZEN` + `anchor.freeze` C1 cap in `check_anchor`. The
    // returned flag only drives `anchor.status`; it does not cap or re-grade.
    if let Some(anchor) = &claim.anchor
        && let (Some(prereg), Some(measured)) = (
            parse_date(&anchor.non_inferiority.prereg_frozen_at),
            measured,
        )
        && prereg > measured
    {
        findings.push(error(
            "E_DATE_ORDER",
            "/anchor/non_inferiority/prereg/frozen_at",
            "anchor.non_inferiority.prereg.frozen_at must be on or before measured_at",
        ));
        return true;
    }
    false
}

fn check_lineage(claim: &Claim, findings: &mut Vec<Finding>) {
    if claim.change.generation == 0 {
        if claim.change.parent_claim_id.is_some() {
            findings.push(error(
                "E_LINEAGE_ROOT_PARENT",
                "/change/parent_claim_id",
                "generation=0 is a root claim and must omit parent_claim_id",
            ));
        }
        return;
    }
    match claim.change.parent_claim_id.as_deref() {
        Some(parent) if !is_blank_identity(parent) && parent != claim.claim_id => {}
        Some(parent) if is_blank_identity(parent) => findings.push(error(
            "E_LINEAGE_PARENT",
            "/change/parent_claim_id",
            "generation>0 requires a non-blank parent_claim_id",
        )),
        Some(_) => findings.push(error(
            "E_LINEAGE_PARENT",
            "/change/parent_claim_id",
            format!(
                "generation>0 requires parent_claim_id different from claim_id `{}`; a claim cannot be its own parent",
                claim.claim_id
            ),
        )),
        None => findings.push(error(
            "E_LINEAGE_PARENT",
            "/change/parent_claim_id",
            "generation>0 requires parent_claim_id",
        )),
    }
}

/// An anchor split must stay non-selectable and must not feed mutation
/// feedback. Only explicit `true` is an error: the semantic defaults are
/// already `false`, so an absent field is valid.
fn check_anchor_selection(claim: &Claim, findings: &mut Vec<Finding>) {
    for (index, split) in claim.splits.iter().enumerate() {
        if !is_anchor_split(split) {
            continue;
        }
        let base = format!("/splits/{index}");
        if split.selection_eligible == Some(true) {
            findings.push(error(
                "E_ANCHOR_SELECTABLE",
                &base,
                format!(
                    "anchor split `{}` cannot be selection_eligible; anchors must stay out of candidate selection",
                    split.split_id
                ),
            ));
        }
        if split.feeds_mutation_feedback == Some(true) {
            findings.push(error(
                "E_ANCHOR_FEEDS_FEEDBACK",
                &base,
                format!(
                    "anchor split `{}` cannot feed mutation feedback; anchors must stay independent of the mutation loop",
                    split.split_id
                ),
            ));
        }
    }
}

/// Result of checking an optional `anchor` object: the public summary plus the
/// caps it contributes to `effective_grade`.
struct AnchorOutcome {
    report: AnchorReport,
    caps: Vec<CapReport>,
}

/// A C2/C3 improvement declaration is expected to carry anchor evidence;
/// without the top-level object the checker warns and caps the claim at C1.
fn declares_c2_or_higher(grade: Grade) -> bool {
    matches!(grade, Grade::C(level) if level >= 2)
}

fn anchor_warning(
    claim: &Claim,
    findings: &mut Vec<Finding>,
    seen_warning: &mut bool,
    code: &str,
    path: &str,
    message: String,
) {
    *seen_warning = true;
    // Diagnostic claims never receive a C-chain anchor cap, so a message that
    // says "capped at C1/C2" would overstate what the checker applied.
    let message = if claim.family == ClaimFamily::Improvement {
        message
    } else {
        format!("{message}; C cap not applied to diagnostic claims (scope only)")
    };
    findings.push(warning(code, path, message));
}

fn anchor_error(
    findings: &mut Vec<Finding>,
    seen_error: &mut bool,
    code: &str,
    path: &str,
    message: String,
) {
    *seen_error = true;
    findings.push(error(code, path, message));
}

/// Record one anchor cap at most once per dimension. A C-chain cap is skipped
/// for diagnostic claims (their `caps[]` must not contain C caps); a
/// family-neutral `REJECT` always applies.
fn push_anchor_cap(
    claim: &Claim,
    caps: &mut Vec<CapReport>,
    applied: &mut Vec<String>,
    dimension: &str,
    grade: &str,
    reason: String,
) {
    if claim.family != ClaimFamily::Improvement && grade != "REJECT" {
        return;
    }
    if applied.iter().any(|existing| existing == dimension) {
        return;
    }
    applied.push(dimension.to_string());
    caps.push(cap(dimension, grade, reason));
}

/// Opt-in S2 anchor checks. Every threshold (`min_anchor_n`, `margin_pp`,
/// `method`, `rule`, `regression_events`) comes from the claim; the checker
/// hard-codes none of 5/10/29/59. When the `anchor` object is absent, a C2/C3
/// improvement claim gets `W_ANCHOR_NOT_MODELED` and an `anchor.not_modeled`
/// C1 cap (added in `cap_findings`); C4 is not re-graded by that cap.
/// `anchor_prereg_date_order_error` is the flag returned by `check_dates`: an
/// `E_DATE_ORDER` on `/anchor/non_inferiority/prereg/frozen_at` is reported by
/// `check_anchor` as `status=rejected` even though it adds no cap, so the
/// anchor summary never says `ok` while an error names an `/anchor/...` path.
fn check_anchor(
    claim: &Claim,
    findings: &mut Vec<Finding>,
    anchor_prereg_date_order_error: bool,
) -> Option<AnchorOutcome> {
    let Some(anchor) = claim.anchor.as_ref() else {
        if claim.family == ClaimFamily::Improvement && declares_c2_or_higher(claim.declared_grade) {
            let consequence = if matches!(claim.declared_grade, Grade::C(2) | Grade::C(3)) {
                "the claim is capped at C1/direction-only (anchor.not_modeled) and the anchor evidence remains unverified"
            } else {
                "C4 stays closed by E_C4_NOT_OPEN, so this cap is not applied"
            };
            findings.push(warning(
                "W_ANCHOR_NOT_MODELED",
                "/anchor",
                format!(
                    "declared_grade is C2+ but the claim carries no anchor object; S2 anchor coverage, freeze, provenance, exposure, disjointness, single-arm and non-inferiority checks are opt-in in this slice and the anchor is NOT_RUN, so {consequence}"
                ),
            ));
        }
        return None;
    };

    let non_inferiority = &anchor.non_inferiority;
    let mut caps = Vec::new();
    let mut applied = Vec::new();
    let mut seen_error = false;
    let mut seen_warning = false;

    // 1. Every split_ref must resolve to an anchor split; coverage is the sum
    // of the referenced splits' measured_n.
    let mut count = 0usize;
    for (index, reference) in anchor.split_refs.iter().enumerate() {
        let resolved = claim
            .splits
            .iter()
            .position(|split| split.split_id == *reference)
            .filter(|split_index| is_anchor_split(&claim.splits[*split_index]));
        match resolved {
            Some(split_index) => {
                count = count.saturating_add(claim.splits[split_index].measured_n);
            }
            None => anchor_error(
                findings,
                &mut seen_error,
                "E_ANCHOR_SPLIT_REF",
                &format!("/anchor/split_refs/{index}"),
                format!(
                    "anchor.split_refs[{index}] `{reference}` does not resolve to an anchor split; refs must name role=anchor, or sealed/confirmation with execution_role=anchor"
                ),
            ),
        }
    }

    // 2. Coverage against the claim's own min_anchor_n. An underpowered anchor
    // is a cap, never a REJECT, so a claim can still report direction-only
    // evidence.
    if count < non_inferiority.min_anchor_n {
        anchor_warning(
            claim,
            findings,
            &mut seen_warning,
            "W_ANCHOR_UNDERPOWERED",
            "/anchor/non_inferiority/min_anchor_n",
            format!(
                "anchor coverage is {count} measured task(s) across split_refs, below the claim's min_anchor_n={}; capped at C1 (not REJECT)",
                non_inferiority.min_anchor_n
            ),
        );
        push_anchor_cap(
            claim,
            &mut caps,
            &mut applied,
            "anchor.underpowered",
            "C1",
            format!(
                "anchor coverage {count} is below the claim's min_anchor_n={}; capped at C1 without rejecting the claim",
                non_inferiority.min_anchor_n
            ),
        );
    }

    // 3. Split-level anchor evidence.
    for (index, split) in claim.splits.iter().enumerate() {
        if !is_anchor_split(split) {
            continue;
        }
        let base = format!("/splits/{index}");

        // A declared task set cannot be smaller than what was measured from
        // it. `task_count=0` stays unspecified so an absent field and an
        // explicit default keep the same digest.
        if split.task_count > 0
            && (split.measured_n > split.task_count
                || split.task_count < split.measured_n.saturating_add(split.same_code_count))
        {
            anchor_error(
                findings,
                &mut seen_error,
                "E_ANCHOR_TASK_COUNT",
                &format!("{base}/task_count"),
                format!(
                    "anchor split `{}` declares task_count={} but measured_n={} and same_code_count={}; task_count must cover measured_n + same_code_count",
                    split.split_id, split.task_count, split.measured_n, split.same_code_count
                ),
            );
        }

        let mut freeze_problems = Vec::new();
        if split.freeze_state != FreezeState::Frozen {
            freeze_problems.push("freeze_state is not frozen".to_string());
        }
        match &split.frozen_at {
            Some(frozen_at) => {
                if let (Some(frozen), Some(measured)) =
                    (parse_date(frozen_at), parse_date(&claim.measured_at))
                    && frozen > measured
                {
                    freeze_problems.push(format!(
                        "frozen_at {frozen_at} is after measured_at {}",
                        claim.measured_at
                    ));
                }
            }
            None => freeze_problems.push("frozen_at is missing".to_string()),
        }
        match &split.freeze_receipt {
            Some(receipt) => {
                if let (Some(recorded), Some(measured)) = (
                    parse_date(&receipt.recorded_at),
                    parse_date(&claim.measured_at),
                ) && recorded > measured
                {
                    freeze_problems.push(format!(
                        "freeze_receipt.recorded_at {} is after measured_at {}",
                        receipt.recorded_at, claim.measured_at
                    ));
                }
            }
            None => freeze_problems.push("freeze_receipt is missing".to_string()),
        }
        if !freeze_problems.is_empty() {
            let detail = freeze_problems.join("; ");
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_UNFROZEN",
                &base,
                format!(
                    "anchor split `{}` is not frozen evidence: {detail}; capped at C1",
                    split.split_id
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                "anchor.freeze",
                "C1",
                format!(
                    "anchor split `{}` fails the freeze check ({detail}); capped at C1",
                    split.split_id
                ),
            );
        }

        if split.same_code_count > 0 {
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_SAME_CODE",
                &format!("{base}/same_code_count"),
                format!(
                    "anchor split `{}` has same_code_count={}; same-code baseline/candidate pairs are mechanism-only evidence; capped at C1 with scope=mechanism_only",
                    split.split_id, split.same_code_count
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                "anchor.same_code",
                "C1",
                format!(
                    "anchor split `{}` has same_code_count={}; capped at C1 with scope=mechanism_only",
                    split.split_id, split.same_code_count
                ),
            );
        }

        // Provenance is required by design section 6.2: a score without a
        // recorded provenance cannot enter C2+. Absent and JSON null both
        // normalize to `real_task` for the digest, so presence is tracked
        // separately and only an explicit provenance avoids this C1 cap.
        if !split.provenance_present {
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_PROVENANCE_MISSING",
                &format!("{base}/provenance_class"),
                format!(
                    "anchor split `{}` records no provenance_class; a score without recorded provenance cannot support C2 and is capped at C1",
                    split.split_id
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                "anchor.provenance_missing",
                "C1",
                format!(
                    "anchor split `{}` omits provenance_class; capped at C1",
                    split.split_id
                ),
            );
        }

        match split.provenance_class {
            ProvenanceClass::Synthetic => {
                anchor_warning(
                    claim,
                    findings,
                    &mut seen_warning,
                    "W_ANCHOR_SYNTHETIC",
                    &format!("{base}/provenance_class"),
                    format!(
                        "anchor split `{}` is provenance_class=synthetic; capped at C1 with scope=mechanism_only",
                        split.split_id
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.synthetic",
                    "C1",
                    format!(
                        "anchor split `{}` is provenance_class=synthetic; capped at C1 with scope=mechanism_only",
                        split.split_id
                    ),
                );
            }
            ProvenanceClass::PublicBenchmarkProxy => {
                anchor_warning(
                    claim,
                    findings,
                    &mut seen_warning,
                    "W_ANCHOR_PROXY",
                    &format!("{base}/provenance_class"),
                    format!(
                        "anchor split `{}` is provenance_class=public_benchmark_proxy; capped at C1 and restricted to direction_only",
                        split.split_id
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.proxy",
                    "C1",
                    format!(
                        "anchor split `{}` is provenance_class=public_benchmark_proxy; capped at C1 with scope=direction_only",
                        split.split_id
                    ),
                );
            }
            ProvenanceClass::RealTask => {}
        }

        if split.exposure_status != ExposureStatus::SealedRead {
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_EXPOSED",
                &format!("{base}/exposure_status"),
                format!(
                    "anchor split `{}` has exposure_status={}, not sealed_read; an anchor read by gate/selection/feedback cannot support C2 and is capped at C1",
                    split.split_id,
                    split.exposure_status.as_str()
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                "anchor.exposure",
                "C1",
                format!(
                    "anchor split `{}` has exposure_status={}, not sealed_read; capped at C1",
                    split.split_id,
                    split.exposure_status.as_str()
                ),
            );
        }

        for (entry_index, entry) in split.disjoint_from.iter().enumerate() {
            if entry.task_overlap_count == 0 {
                continue;
            }
            let entry_path = format!("{base}/disjoint_from/{entry_index}");
            let Some(target) = claim
                .splits
                .iter()
                .find(|candidate| candidate.split_id == entry.split_id)
            else {
                anchor_warning(
                    claim,
                    findings,
                    &mut seen_warning,
                    "W_ANCHOR_DISJOINT_REF",
                    &entry_path,
                    format!(
                        "anchor split `{}` declares task_overlap_count={} with `{}`, but no split with that id exists; the disjointness claim cannot be checked and is capped at C1",
                        split.split_id, entry.task_overlap_count, entry.split_id
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.overlap.unresolved",
                    "C1",
                    format!(
                        "anchor split `{}` declares overlap with unknown split `{}`; capped at C1",
                        split.split_id, entry.split_id
                    ),
                );
                continue;
            };
            // A nested anchor set may share tasks with another anchor split.
            if is_anchor_split(target) {
                continue;
            }
            if entry.checked_digest != target.task_set_digest {
                anchor_warning(
                    claim,
                    findings,
                    &mut seen_warning,
                    "W_ANCHOR_DISJOINT_STALE",
                    &entry_path,
                    format!(
                        "anchor split `{}` declares overlap with split `{}` under checked_digest `{}`, but that split's task_set_digest is `{}`; the stale disjointness check is capped at C1",
                        split.split_id,
                        target.split_id,
                        entry.checked_digest,
                        target.task_set_digest
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.overlap.stale",
                    "C1",
                    format!(
                        "anchor split `{}` checked overlap against stale digest `{}` for split `{}`; capped at C1",
                        split.split_id, entry.checked_digest, target.split_id
                    ),
                );
            }
            let (dimension, grade, role_label) = match target.role {
                SplitRole::Gate => ("anchor.overlap.gate", "C1", "gate"),
                SplitRole::Transfer => ("anchor.overlap.transfer", "C2", "transfer"),
                SplitRole::Train => ("anchor.overlap.train", "C1", "train"),
                SplitRole::Confirmation => ("anchor.overlap.confirmation", "C1", "confirmation"),
                SplitRole::Sealed => ("anchor.overlap.sealed", "C1", "sealed"),
                SplitRole::Anchor => continue,
            };
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_OVERLAP",
                &entry_path,
                format!(
                    "anchor split `{}` reports task_overlap_count={} with {role_label} split `{}` under checked_digest `{}`; the anchor is not task-disjoint and the claim is capped at {grade}",
                    split.split_id, entry.task_overlap_count, target.split_id, entry.checked_digest
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                dimension,
                grade,
                format!(
                    "anchor split `{}` overlaps {role_label} split `{}` by {} task(s); capped at {grade}",
                    split.split_id, target.split_id, entry.task_overlap_count
                ),
            );
        }

        // A shared task_set_digest is the same non-disjointness evidence even
        // without a disjoint_from entry. Nested anchors may share a digest.
        for (other_index, other) in claim.splits.iter().enumerate() {
            if other_index == index || is_anchor_split(other) {
                continue;
            }
            if other.task_set_digest != split.task_set_digest {
                continue;
            }
            if split
                .disjoint_from
                .iter()
                .any(|entry| entry.split_id == other.split_id && entry.task_overlap_count > 0)
            {
                continue;
            }
            let (dimension, grade, role_label) = match other.role {
                SplitRole::Gate => ("anchor.overlap.gate", "C1", "gate"),
                SplitRole::Transfer => ("anchor.overlap.transfer", "C2", "transfer"),
                SplitRole::Train => ("anchor.overlap.train", "C1", "train"),
                SplitRole::Confirmation => ("anchor.overlap.confirmation", "C1", "confirmation"),
                SplitRole::Sealed => ("anchor.overlap.sealed", "C1", "sealed"),
                SplitRole::Anchor => continue,
            };
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_OVERLAP",
                &base,
                format!(
                    "anchor split `{}` shares task_set_digest `{}` with {role_label} split `{}`; the anchor is not task-disjoint and the claim is capped at {grade}",
                    split.split_id, split.task_set_digest, other.split_id
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                dimension,
                grade,
                format!(
                    "anchor split `{}` shares task_set_digest with {role_label} split `{}`; capped at {grade}",
                    split.split_id, other.split_id
                ),
            );
        }

        let has_baseline = split.evaluation_points.contains(&EvaluationPoint::Baseline);
        let has_candidate = split
            .evaluation_points
            .contains(&EvaluationPoint::Candidate);
        if !(has_baseline && has_candidate) {
            anchor_warning(
                claim,
                findings,
                &mut seen_warning,
                "W_ANCHOR_SINGLE_ARM",
                &format!("{base}/evaluation_points"),
                format!(
                    "anchor split `{}` does not declare both baseline and candidate evaluation points; a single-arm anchor cannot measure regression and is capped at C1",
                    split.split_id
                ),
            );
            push_anchor_cap(
                claim,
                &mut caps,
                &mut applied,
                "anchor.single_arm",
                "C1",
                format!(
                    "anchor split `{}` is single-arm (baseline={has_baseline}, candidate={has_candidate}); capped at C1",
                    split.split_id
                ),
            );
        }
    }

    // 4. Non-inferiority direction: delta is point_estimate_pp and positive
    // means degradation. The allowed rule decides whether an upper bound above
    // the margin is also a REJECT or only a C1/direction-only cap.
    if non_inferiority.point_estimate_pp > non_inferiority.margin_pp {
        anchor_error(
            findings,
            &mut seen_error,
            "E_ANCHOR_REGRESSION",
            "/anchor/non_inferiority/point_estimate_pp",
            format!(
                "point_estimate_pp={} exceeds margin_pp={} under direction=degradation_is_positive; rule={} rejects the claim",
                non_inferiority.point_estimate_pp,
                non_inferiority.margin_pp,
                non_inferiority.rule.as_str()
            ),
        );
        push_anchor_cap(
            claim,
            &mut caps,
            &mut applied,
            "anchor.regression",
            "REJECT",
            format!(
                "point_estimate_pp={} exceeds margin_pp={}; the claim is REJECT",
                non_inferiority.point_estimate_pp, non_inferiority.margin_pp
            ),
        );
    } else if non_inferiority.upper_bound_pp > non_inferiority.margin_pp {
        match non_inferiority.rule {
            NonInferiorityRule::PointOnlyRejects => {
                anchor_warning(
                    claim,
                    findings,
                    &mut seen_warning,
                    "W_ANCHOR_UPPER_ONLY",
                    "/anchor/non_inferiority/upper_bound_pp",
                    format!(
                        "point_estimate_pp={} is within margin_pp={} but upper_bound_pp={} exceeds it; rule=point_only_rejects keeps the claim at C1/direction_only instead of REJECT",
                        non_inferiority.point_estimate_pp,
                        non_inferiority.margin_pp,
                        non_inferiority.upper_bound_pp
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.upper_bound",
                    "C1",
                    format!(
                        "upper_bound_pp={} exceeds margin_pp={} while the point estimate stays within it; rule=point_only_rejects caps at C1 with scope=direction_only",
                        non_inferiority.upper_bound_pp, non_inferiority.margin_pp
                    ),
                );
            }
            NonInferiorityRule::PointOrUpperRejects => {
                anchor_error(
                    findings,
                    &mut seen_error,
                    "E_ANCHOR_REGRESSION",
                    "/anchor/non_inferiority/upper_bound_pp",
                    format!(
                        "upper_bound_pp={} exceeds margin_pp={}; rule=point_or_upper_rejects rejects the claim",
                        non_inferiority.upper_bound_pp, non_inferiority.margin_pp
                    ),
                );
                push_anchor_cap(
                    claim,
                    &mut caps,
                    &mut applied,
                    "anchor.regression",
                    "REJECT",
                    format!(
                        "upper_bound_pp={} exceeds margin_pp={}; the claim is REJECT",
                        non_inferiority.upper_bound_pp, non_inferiority.margin_pp
                    ),
                );
            }
        }
    }

    // 5. An exact zero-event upper bound is defined only on a zero-event
    // sample: any positive `regression_events` (including one that stays
    // within coverage) invalidates the method and caps C1. TOST has no such
    // requirement. The checker never recomputes a CP from events/count.
    if non_inferiority.method == NonInferiorityMethod::ExactZeroEventUpper
        && non_inferiority.regression_events > 0
    {
        let detail = if non_inferiority.regression_events > count {
            format!(
                "method=exact_zero_event_upper requires regression_events == 0 and at most anchor coverage {count}, got {}",
                non_inferiority.regression_events
            )
        } else {
            format!(
                "method=exact_zero_event_upper is defined only on a zero-event sample; regression_events={} is positive and cannot support C2",
                non_inferiority.regression_events
            )
        };
        anchor_error(
            findings,
            &mut seen_error,
            "E_ANCHOR_EVENTS",
            "/anchor/non_inferiority/regression_events",
            detail,
        );
        push_anchor_cap(
            claim,
            &mut caps,
            &mut applied,
            "anchor.method",
            "C1",
            format!(
                "method=exact_zero_event_upper requires regression_events=0, got {}; capped at C1",
                non_inferiority.regression_events
            ),
        );
    }

    // `rejected` also covers the anchor-scoped `E_DATE_ORDER` from
    // `check_dates`: the error's path is under `/anchor/...`, so reporting
    // `ok` here would contradict the findings list. It still adds no cap, so
    // `rejected` here does not by itself bound `effective_grade`.
    let status = if seen_error || anchor_prereg_date_order_error {
        "rejected"
    } else if !applied.is_empty() {
        "capped"
    } else if seen_warning {
        "warned"
    } else {
        "ok"
    };

    Some(AnchorOutcome {
        report: AnchorReport {
            count,
            min_anchor_n: non_inferiority.min_anchor_n,
            margin_pp: non_inferiority.margin_pp,
            method: non_inferiority.method.as_str().to_string(),
            rule: non_inferiority.rule.as_str().to_string(),
            status: status.to_string(),
            caps: applied,
        },
        caps,
    })
}

fn check_impact_radius(claim: &Claim, findings: &mut Vec<Finding>) {
    let degree = claim.change.recursion_degree;
    let radius = claim.change.impact_radius;
    let violation = match degree {
        // A d0 task-asset change may only declare R0/R1.
        RecursionDegree::D0 if radius > ImpactRadius::R1 => Some(format!(
            "recursion_degree=d0 allows impact_radius R0 or R1, not {}",
            radius.as_str()
        )),
        // d1 needs at least R2; declaring a wider radius is allowed.
        RecursionDegree::D1 if radius < ImpactRadius::R2 => Some(format!(
            "recursion_degree=d1 requires impact_radius R2 or R3, not {}",
            radius.as_str()
        )),
        // d2 must be R3.
        RecursionDegree::D2 if radius < ImpactRadius::R3 => Some(format!(
            "recursion_degree=d2 requires impact_radius R3, not {}",
            radius.as_str()
        )),
        _ => None,
    };
    if let Some(message) = violation {
        findings.push(error(
            "E_IMPACT_RADIUS",
            "/change/impact_radius",
            format!("{message}; this is UnsupportedChangeClass, not a typo"),
        ));
    }
}

fn check_re_grade(
    root: &Value,
    claim_family: ClaimFamily,
    findings: &mut Vec<Finding>,
) -> Option<ReGradeReport> {
    let raw = root.as_object()?.get("re_grade")?;
    if raw.is_null() {
        return None;
    }
    let Some(entry) = raw.as_object() else {
        findings.push(error(
            "E_REGRADE_FIELD",
            "/re_grade",
            "field `re_grade` must be a JSON object",
        ));
        return None;
    };

    let from = match entry.get("from").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => {
            findings.push(error(
                "E_REGRADE_FIELD",
                "/re_grade/from",
                "re_grade.from must be a non-empty grade string",
            ));
            return None;
        }
    };
    let to = match entry.get("to").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => {
            findings.push(error(
                "E_REGRADE_FIELD",
                "/re_grade/to",
                "re_grade.to must be a non-empty grade string",
            ));
            return None;
        }
    };
    let rule_version = match entry.get("rule_version").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => {
            findings.push(error(
                "E_REGRADE_FIELD",
                "/re_grade/rule_version",
                "re_grade.rule_version must be a non-empty string",
            ));
            return None;
        }
    };

    let errors_before = findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .count();
    match (Grade::parse(&from), Grade::parse(&to)) {
        (Some(from_grade), Some(to_grade)) => {
            if let (Some(from_family), Some(to_family)) = (from_grade.family(), to_grade.family())
                && from_family != to_family
            {
                findings.push(error(
                    "E_REGRADE_FAMILY",
                    "/re_grade/to",
                    format!(
                        "re_grade.from={from} and re_grade.to={to} are in different grade families; C and D grades are incomparable"
                    ),
                ));
            }
            // A re-grade must stay on the claim's own chain: C and D are
            // orthogonal, so an improvement claim cannot carry a D re-grade
            // (or vice versa). UNSCORED/REJECT are family-neutral.
            for (side, grade) in [("from", from_grade), ("to", to_grade)] {
                if let Some(grade_family) = grade.family()
                    && grade_family != claim_family
                {
                    findings.push(error(
                        "E_REGRADE_FAMILY",
                        &format!("/re_grade/{side}"),
                        format!(
                            "re_grade.{side}={} is on the {} chain but claim_family={}",
                            grade.label(),
                            grade_family.as_str(),
                            claim_family.as_str()
                        ),
                    ));
                }
            }
            if to_grade.capability_rank() > from_grade.capability_rank() {
                findings.push(error(
                    "E_REGRADE_UPGRADE",
                    "/re_grade/to",
                    format!("re_grade cannot raise the grade: to={to} is higher than from={from}"),
                ));
            }
        }
        (None, _) => findings.push(error(
            "E_REGRADE_FIELD",
            "/re_grade/from",
            format!("re_grade.from `{from}` is not a known grade"),
        )),
        (_, None) => findings.push(error(
            "E_REGRADE_FIELD",
            "/re_grade/to",
            format!("re_grade.to `{to}` is not a known grade"),
        )),
    }

    let errors_after = findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .count();
    Some(ReGradeReport {
        from,
        to,
        rule_version,
        status: if errors_after == errors_before {
            "ok".to_string()
        } else {
            "invalid".to_string()
        },
    })
}

fn check_re_assessment(root: &Value, findings: &mut Vec<Finding>) {
    let Some(raw) = root
        .as_object()
        .and_then(|object| object.get("re_assessment"))
    else {
        return;
    };
    if raw.is_null() {
        return;
    }
    let Some(entry) = raw.as_object() else {
        findings.push(error(
            "E_REASSESSMENT_FIELD",
            "/re_assessment",
            "field `re_assessment` must be a JSON object",
        ));
        return;
    };
    match entry.get("trigger").and_then(Value::as_str) {
        Some(trigger) if !trigger.is_empty() => {}
        _ => findings.push(error(
            "E_REASSESSMENT_FIELD",
            "/re_assessment/trigger",
            "re_assessment.trigger must be a non-empty string",
        )),
    }
    match entry.get("evidence_refs").and_then(Value::as_array) {
        Some(refs) => {
            if refs.is_empty() {
                findings.push(error(
                    "E_REASSESSMENT_EVIDENCE",
                    "/re_assessment/evidence_refs",
                    "re_assessment.evidence_refs must not be empty",
                ));
            } else if !refs
                .iter()
                .all(|reference| reference.as_str().is_some_and(|text| !text.is_empty()))
            {
                findings.push(error(
                    "E_REASSESSMENT_EVIDENCE",
                    "/re_assessment/evidence_refs",
                    "re_assessment.evidence_refs entries must be non-empty strings",
                ));
            }
        }
        _ => findings.push(error(
            "E_REASSESSMENT_FIELD",
            "/re_assessment/evidence_refs",
            "re_assessment.evidence_refs must be an array of strings",
        )),
    }
}

fn check_defeaters(root: &Value, findings: &mut Vec<Finding>) -> DefeaterSummary {
    let mut summary = DefeaterSummary::default();
    let Some(raw) = root.as_object().and_then(|object| object.get("defeaters")) else {
        return summary;
    };
    if raw.is_null() {
        return summary;
    }
    let Some(items) = raw.as_array() else {
        findings.push(error(
            "E_DEFEATER_FIELD",
            "/defeaters",
            "field `defeaters` must be an array",
        ));
        return summary;
    };
    summary.total = items.len();
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    for (index, item) in items.iter().enumerate() {
        let base = format!("/defeaters/{index}");
        let Some(object) = item.as_object() else {
            findings.push(error(
                "E_DEFEATER_FIELD",
                &base,
                "each defeater must be a JSON object",
            ));
            continue;
        };

        if let Some(defeater_id) = object.get("defeater_id").and_then(Value::as_str) {
            if defeater_id.is_empty() {
                findings.push(error(
                    "E_DEFEATER_FIELD",
                    &format!("{base}/defeater_id"),
                    "defeater_id must be a non-empty string",
                ));
            } else {
                let first = seen.entry(defeater_id.to_string()).or_insert(index);
                if *first != index {
                    findings.push(error(
                        "E_DEFEATER_DUPLICATE_ID",
                        &format!("{base}/defeater_id"),
                        format!(
                            "duplicate defeater_id `{defeater_id}` (first used at /defeaters/{first})"
                        ),
                    ));
                }
            }
        } else {
            findings.push(error(
                "E_DEFEATER_FIELD",
                &format!("{base}/defeater_id"),
                "defeater_id must be a non-empty string",
            ));
        }

        let kind = object.get("kind").and_then(Value::as_str);
        match kind {
            Some("rebut" | "undercut" | "undermine") => {}
            _ => findings.push(error(
                "E_DEFEATER_ENUM",
                &format!("{base}/kind"),
                "kind must be rebut, undercut or undermine",
            )),
        }
        let target_kind = object.get("target_kind").and_then(Value::as_str);
        match target_kind {
            Some("premise" | "conclusion" | "rule") => {}
            _ => findings.push(error(
                "E_DEFEATER_ENUM",
                &format!("{base}/target_kind"),
                "target_kind must be premise, conclusion or rule",
            )),
        }
        // ASPIC+-style mapping: undermine -> premise, rebut -> conclusion,
        // undercut -> rule. Only cross-check when both values are valid enums.
        if let (Some(kind), Some(target_kind)) = (kind, target_kind) {
            let expected = match kind {
                "undermine" => Some("premise"),
                "rebut" => Some("conclusion"),
                "undercut" => Some("rule"),
                _ => None,
            };
            if let Some(expected) = expected
                && target_kind != expected
            {
                findings.push(error(
                    "E_DEFEATER_KIND_TARGET",
                    &format!("{base}/target_kind"),
                    format!("kind={kind} requires target_kind={expected}, not {target_kind}"),
                ));
            }
        }
        match object.get("target_ref").and_then(Value::as_str) {
            Some(pointer) if pointer.starts_with('/') => match resolve_pointer(root, pointer) {
                Ok(_) => {}
                Err(PointerError::Syntax) => findings.push(error(
                    "E_DEFEATER_TARGET_REF",
                    &format!("{base}/target_ref"),
                    format!(
                        "target_ref `{pointer}` is not valid JSON Pointer syntax: `~` must be followed by `0` or `1`, and an array index must be `0` or a digit string without a leading zero"
                    ),
                )),
                Err(PointerError::Missing) => findings.push(error(
                    "E_DEFEATER_TARGET_UNRESOLVED",
                    &format!("{base}/target_ref"),
                    format!("target_ref `{pointer}` does not resolve within the claim"),
                )),
            },
            _ => findings.push(error(
                "E_DEFEATER_TARGET_REF",
                &format!("{base}/target_ref"),
                "target_ref must be a JSON Pointer string starting with `/`",
            )),
        }
        match object.get("trigger").and_then(Value::as_str) {
            Some(trigger) if !trigger.is_empty() => {}
            _ => findings.push(error(
                "E_DEFEATER_FIELD",
                &format!("{base}/trigger"),
                "trigger must be a non-empty string",
            )),
        }
        match object.get("evidence_refs").and_then(Value::as_array) {
            Some(references) if references.iter().all(|value| value.as_str().is_some()) => {}
            _ => findings.push(error(
                "E_DEFEATER_FIELD",
                &format!("{base}/evidence_refs"),
                "evidence_refs must be an array of strings",
            )),
        }
        match object.get("resolution").and_then(Value::as_str) {
            Some("cap_grade" | "reject_claim" | "gather_evidence" | "none") => {}
            _ => findings.push(error(
                "E_DEFEATER_ENUM",
                &format!("{base}/resolution"),
                "resolution must be cap_grade, reject_claim, gather_evidence or none",
            )),
        }
        match object.get("status").and_then(Value::as_str) {
            Some("active") => summary.active += 1,
            Some("defeated") => summary.defeated += 1,
            Some("unresolved") => summary.unresolved += 1,
            _ => findings.push(error(
                "E_DEFEATER_ENUM",
                &format!("{base}/status"),
                "status must be active, defeated or unresolved",
            )),
        }
    }
    summary
}

/// Why a JSON Pointer did not resolve. `Syntax` covers a malformed pointer
/// (bad `~` escape, or an array index that is not `0` or a digit string
/// without a leading zero); `Missing` covers a well-formed pointer whose
/// target does not exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PointerError {
    Syntax,
    Missing,
}

/// Decode a JSON Pointer into unescaped tokens. Returns `None` for a pointer
/// that does not start with `/` or that contains an invalid `~` escape, so
/// syntax errors can be reported separately from unresolved targets. RFC 6901
/// only defines `~0` (`~`) and `~1` (`/`).
fn pointer_tokens(pointer: &str) -> Option<Vec<String>> {
    pointer
        .strip_prefix('/')?
        .split('/')
        .map(unescape_pointer_token)
        .collect()
}

/// RFC 6901 JSON Pointer resolution. `target_ref` must start with `/`, so
/// callers only pass non-empty pointers; a pointer that does not start with
/// `/` is a syntax error.
fn resolve_pointer<'a>(root: &'a Value, pointer: &str) -> Result<&'a Value, PointerError> {
    let mut current = root;
    for token in pointer_tokens(pointer).ok_or(PointerError::Syntax)? {
        current = match current {
            Value::Object(object) => object.get(&token).ok_or(PointerError::Missing)?,
            Value::Array(items) => {
                if token == "-" {
                    return Err(PointerError::Missing);
                }
                if token.is_empty()
                    || (token.len() > 1 && token.starts_with('0'))
                    || !token.chars().all(|character| character.is_ascii_digit())
                {
                    return Err(PointerError::Syntax);
                }
                let index = token.parse::<usize>().map_err(|_| PointerError::Syntax)?;
                items.get(index).ok_or(PointerError::Missing)?
            }
            _ => return Err(PointerError::Missing),
        };
    }
    Ok(current)
}

fn unescape_pointer_token(token: &str) -> Option<String> {
    let mut unescaped = String::with_capacity(token.len());
    let mut characters = token.chars();
    while let Some(character) = characters.next() {
        if character == '~' {
            match characters.next() {
                Some('0') => unescaped.push('~'),
                Some('1') => unescaped.push('/'),
                _ => return None,
            }
        } else {
            unescaped.push(character);
        }
    }
    Some(unescaped)
}

fn optional_present(root: &Value, key: &str) -> bool {
    root.as_object()
        .and_then(|object| object.get(key))
        .is_some_and(|value| !value.is_null())
}

fn cap_findings(claim: &Claim) -> Vec<CapReport> {
    let mut caps = Vec::new();
    let improvement = claim.family == ClaimFamily::Improvement;

    if improvement {
        let profile_cap = match claim.profile {
            Profile::Lite => "C1",
            Profile::Full => "C3",
            Profile::External => "C4",
        };
        caps.push(cap(
            "profile",
            profile_cap,
            format!(
                "profile={} caps an improvement claim at {profile_cap}",
                claim.profile.as_str()
            ),
        ));

        // A C2/C3 declaration without the top-level anchor object is
        // anchor-NOT_RUN: the design's fixed table caps it at C1. This reads
        // no threshold and does not touch C4, which `E_C4_NOT_OPEN` already
        // closes, so a C4 declaration is never re-classified as C1 here.
        if claim.anchor.is_none() && matches!(claim.declared_grade, Grade::C(2) | Grade::C(3)) {
            caps.push(cap(
                "anchor.not_modeled",
                "C1",
                "declared_grade is C2/C3 but the claim carries no top-level anchor object; anchor evidence is NOT_RUN, so the claim is capped at C1/direction-only",
            ));
        }

        if claim.evidence_level == EvidenceLevel::MechanismDemo {
            caps.push(cap(
                "evidence_level",
                "C1",
                "evidence_level=mechanism_demo is mechanism-only evidence; capped at C1 and scope=mechanism_only",
            ));
        }

        if !claim.budget.design_match {
            caps.push(cap(
                "budget.design_match",
                "C1",
                "budget.design_match=false caps the claim at C1",
            ));
        }

        if claim.verifier.same_source {
            caps.push(cap(
                "verifier.same_source",
                "C1",
                "verifier.same_source=true caps the claim at C1",
            ));
        }
        // The judge is a second instrument, not a co-verifier: a same-source
        // judge caps C1 and forces human review, but it never grants a grade
        // and never lowers one on its own. The dimension is fully qualified so
        // it cannot mask the verifier's own same_source C1.
        if claim
            .verifier
            .judge
            .is_some_and(|judge| judge.same_source == Some(true))
        {
            caps.push(cap(
                "judge.same_source",
                "C1",
                "verifier.judge.same_source=true caps the claim at C1 and forces human review; the judge remains advisory-only in v0.1 and cannot raise effective_grade",
            ));
        }
        if matches!(
            claim.verifier.vq_status,
            VqStatus::Conditional | VqStatus::Unmeasured | VqStatus::Rejected
        ) {
            let detail = match claim.verifier.vq_status {
                VqStatus::Conditional => {
                    "; CONDITIONAL only allows protocol/direction and forbids candidate verdicts"
                }
                VqStatus::Unmeasured | VqStatus::Rejected => "",
                VqStatus::Admitted => unreachable!("ADMITTED is not capped"),
            };
            caps.push(cap(
                "verifier.vq_status",
                "C1",
                format!(
                    "verifier.vq_status={}{detail}; capped at C1",
                    claim.verifier.vq_status.as_str()
                ),
            ));
        }
        match claim.verifier.vi_level {
            ViLevel::Vi0 | ViLevel::Vi1 | ViLevel::Vi2b => {
                let scope = match claim.verifier.vi_level {
                    ViLevel::Vi0 => "; VI0 also records scope=mechanism_only",
                    ViLevel::Vi2b => {
                        "; VI2b is same-UID local process isolation (mechanism_demo/direction-only)"
                    }
                    _ => "",
                };
                caps.push(cap(
                    "verifier.vi_level",
                    "C1",
                    format!(
                        "verifier.vi_level={}{scope}; capped at C1",
                        claim.verifier.vi_level.as_str()
                    ),
                ));
            }
            ViLevel::Vi2a => caps.push(cap(
                "verifier.vi_level",
                "C2",
                "verifier.vi_level=VI2a is independent implementation plus a verified no-write/no-read boundary; capped at C2",
            )),
            ViLevel::Vi3 => caps.push(cap(
                "verifier.vi_level",
                "C3",
                "verifier.vi_level=VI3 adds control and responsibility independence; capped at C3",
            )),
            ViLevel::Vi4 => {}
        }

        if let Grade::C(level) = claim.declared_grade {
            let missing = missing_split_roles(claim, level);
            if !missing.is_empty() {
                let (role_cap, deciding_role) = role_cap_for_missing(&missing);
                caps.push(cap(
                    "splits.roles",
                    role_cap,
                    format!(
                        "declared C{level} requires split role(s) {}; missing {}; the missing `{deciding_role}` role caps the claim at {role_cap}",
                        required_roles(level).join(", "),
                        missing.join(", ")
                    ),
                ));
            }
        }

        if let Some((gate, anchor)) = overlap_pair(
            &claim.splits,
            &|split| split.role == SplitRole::Gate,
            &is_anchor_split,
        ) {
            caps.push(cap(
                "splits.overlap.gate_anchor",
                "C1",
                format!(
                    "gate split `{}` and anchor split `{}` share task_set_digest `{}`; capped at C1",
                    gate.split_id, anchor.split_id, gate.task_set_digest
                ),
            ));
        }
        if let Some((transfer, other)) = overlap_pair(
            &claim.splits,
            &|split| split.role == SplitRole::Transfer,
            &|split| split.role == SplitRole::Gate || is_anchor_split(split),
        ) {
            caps.push(cap(
                "splits.overlap.transfer",
                "C2",
                format!(
                    "transfer split `{}` and {} split `{}` share task_set_digest `{}`; capped at C2",
                    transfer.split_id,
                    other.role.as_str(),
                    other.split_id,
                    transfer.task_set_digest
                ),
            ));
        }

        // An anchor must not share a task set with the train, confirmation or
        // non-anchor sealed splits either; nested anchors may share a digest.
        for (dimension, role) in [
            ("splits.overlap.anchor_train", SplitRole::Train),
            (
                "splits.overlap.anchor_confirmation",
                SplitRole::Confirmation,
            ),
            ("splits.overlap.anchor_sealed", SplitRole::Sealed),
        ] {
            if let Some((anchor, other)) = overlap_pair(&claim.splits, &is_anchor_split, &|split| {
                !is_anchor_split(split) && split.role == role
            }) {
                caps.push(cap(
                    dimension,
                    "C1",
                    format!(
                        "anchor split `{}` and {} split `{}` share task_set_digest `{}`; capped at C1",
                        anchor.split_id,
                        role.as_str(),
                        other.split_id,
                        anchor.task_set_digest
                    ),
                ));
            }
        }

        if claim.change.recursion_degree == RecursionDegree::D1 && !claim.change.external_anchor {
            caps.push(cap(
                "change.recursion_degree",
                "C1",
                "recursion_degree=d1 without external_anchor=true caps the claim at C1",
            ));
        }
        // A d1 improvement claim without an owner one-shot ApprovalGrant is
        // UnsupportedChangeClass. The parser already records the missing or
        // non-one-shot grant as an error finding; the design also caps it at
        // REJECT, so `effective_grade` cannot stay at the declared value.
        let one_shot_grant = claim.change.approval_grant
            && claim
                .change
                .approval_mode
                .as_deref()
                .is_none_or(|mode| mode == "one_shot");
        if claim.change.recursion_degree == RecursionDegree::D1 && !one_shot_grant {
            caps.push(cap(
                "change.approval_grant",
                "REJECT",
                "recursion_degree=d1 without an owner one-shot ApprovalGrant is UnsupportedChangeClass; the claim is REJECT",
            ));
        }
    }

    // The D path never receives a C cap, but it is not unconditioned: design
    // section 3.5 requires the budget/cost gate and anchor regression.
    if !improvement {
        if !claim.budget.design_match {
            caps.push(cap(
                "budget.design_match",
                "UNSCORED",
                "diagnostic (D-path) claims must pass the budget/cost gate; design_match=false is UNSCORED",
            ));
        }
        if let Grade::D(level) = claim.declared_grade
            && level >= 1
            && !claim.splits.iter().any(is_anchor_split)
        {
            caps.push(cap(
                "splits.anchor",
                "D0",
                "diagnostic D1+ claims must pass anchor regression; no anchor split is declared, so the claim is capped at the D0 floor",
            ));
        }
    }

    if claim.budget.usage_match == UsageMatch::Unknown {
        caps.push(cap(
            "budget.usage_match",
            "UNSCORED",
            "budget.usage_match=unknown means usage cannot be checked; the claim is UNSCORED",
        ));
    }

    // Judge authority is family-neutral for the advisory-only boundary: on
    // both the C and D chains a non-advisory judge is a
    // JudgeAuthorityViolation and REJECT. A missing `same_source` is
    // improvement-only, because it guards a C-chain cap and a diagnostic claim
    // has no C chain; extending the unsigned J-05 rule to diagnostic claims
    // would be an unsigned family-neutral REJECT. The error findings share one
    // authority dimension; a compliant judge adds no cap, and
    // `judge.same_source` is a separate C-chain dimension.
    let judge_authority_violation = claim.verifier.judge.is_some_and(|judge| {
        judge.advisory_only != Some(true)
            || (claim.family == ClaimFamily::Improvement && judge.same_source.is_none())
    });
    if judge_authority_violation {
        caps.push(cap(
            "judge.authority",
            "REJECT",
            "the v0.1 judge is advisory-only: advisory_only != true, or on an improvement claim an unreported same_source, is a JudgeAuthorityViolation and the claim is REJECT; a judge-produced verdict or calibration-driven grade increase is not mechanically detectable",
        ));
    }

    if claim.change.recursion_degree == RecursionDegree::D2 {
        caps.push(cap(
            "change.recursion_degree",
            "REJECT",
            "recursion_degree=d2 changes the verifier/judge/EvalContract/gate policy; the claim is REJECT",
        ));
    }

    caps
}

/// Split roles required by a declared C level: C1+ needs `gate`, C2+ adds
/// `anchor`, C3+ adds `transfer`. `C0` requires no split role.
fn required_roles(level: u8) -> &'static [&'static str] {
    match level {
        0 => &[],
        1 => &["gate"],
        2 => &["gate", "anchor"],
        _ => &["gate", "anchor", "transfer"],
    }
}

/// A split counts as an anchor through the literal `role = "anchor"` alias or
/// through the design's `execution_role = "anchor"` on a `sealed` or
/// `confirmation` split. The execution role on `train` or `gate` is ignored
/// because those splits take part in selection or gate measurement.
fn is_anchor_split(split: &SplitEntry) -> bool {
    split.role == SplitRole::Anchor
        || (matches!(split.role, SplitRole::Sealed | SplitRole::Confirmation)
            && split.execution_role == Some(ExecutionRole::Anchor))
}

fn missing_split_roles(claim: &Claim, level: u8) -> Vec<&'static str> {
    required_roles(level)
        .iter()
        .copied()
        .filter(|role| {
            !claim.splits.iter().any(|split| match *role {
                "anchor" => is_anchor_split(split),
                other => split.role.as_str() == other,
            })
        })
        .collect()
}

/// Fixed cap per missing split role (design section 3.4): a missing `gate`
/// caps at `UNSCORED`, a missing `anchor` at C1 and a missing `transfer` at
/// C2. The most restrictive missing role wins, so raising the declared level
/// never raises the effective grade for the same split evidence.
fn role_cap_for_missing(missing: &[&'static str]) -> (&'static str, &'static str) {
    if missing.contains(&"gate") {
        ("UNSCORED", "gate")
    } else if missing.contains(&"anchor") {
        ("C1", "anchor")
    } else {
        debug_assert!(missing.contains(&"transfer"));
        ("C2", "transfer")
    }
}

fn cap(dimension: &str, grade: &str, reason: impl Into<String>) -> CapReport {
    CapReport {
        dimension: dimension.to_string(),
        cap: grade.to_string(),
        reason: reason.into(),
    }
}

fn overlap_pair<'a>(
    splits: &'a [SplitEntry],
    left: &dyn Fn(&SplitEntry) -> bool,
    right: &dyn Fn(&SplitEntry) -> bool,
) -> Option<(&'a SplitEntry, &'a SplitEntry)> {
    for (left_index, left_split) in splits.iter().enumerate() {
        if !left(left_split) {
            continue;
        }
        for (right_index, right_split) in splits.iter().enumerate() {
            if right_index != left_index
                && right(right_split)
                && right_split.task_set_digest == left_split.task_set_digest
            {
                return Some((left_split, right_split));
            }
        }
    }
    None
}

fn effective_grade(claim: &Claim, caps: &[CapReport]) -> Grade {
    let family = claim.declared_grade.family().unwrap_or(claim.family);
    let mut effective = claim.declared_grade;
    let mut rank = effective.severity_rank(family);
    for cap in caps {
        let cap_grade = Grade::parse(&cap.cap).expect("cap strings are grades");
        let Some(cap_rank) = cap_grade.severity_rank(family) else {
            // A C cap is incomparable with the D chain (and vice versa).
            continue;
        };
        if rank.is_none_or(|current| cap_rank > current) {
            effective = cap_grade;
            rank = Some(cap_rank);
        }
    }
    effective
}

fn error(code: &str, path: &str, message: impl Into<String>) -> Finding {
    Finding {
        code: code.to_string(),
        severity: "error".to_string(),
        path: path.to_string(),
        message: message.into(),
    }
}

fn warning(code: &str, path: &str, message: impl Into<String>) -> Finding {
    Finding {
        code: code.to_string(),
        severity: "warning".to_string(),
        path: path.to_string(),
        message: message.into(),
    }
}

fn parse_date(raw: &str) -> Option<(u32, u32, u32)> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let mut digits = [0u32; 8];
    for (slot, index) in [0, 1, 2, 3, 5, 6, 8, 9].into_iter().enumerate() {
        let byte = bytes[index];
        if !byte.is_ascii_digit() {
            return None;
        }
        digits[slot] = u32::from(byte - b'0');
    }
    let year = digits[0] * 1000 + digits[1] * 100 + digits[2] * 10 + digits[3];
    let month = digits[4] * 10 + digits[5];
    let day = digits[6] * 10 + digits[7];
    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// SHA-256 of the already-normalized claim (known keys only, unknown fields
/// ignored at every level, `change.external_anchor` defaulted to `false`).
/// Lineage, split-flag and S2 anchor fields are serialized only when they
/// differ from their semantic defaults, so a claim written before those fields
/// existed keeps the same digest. Digests are comparable only under one
/// canonicalization version.
fn request_digest(normalized: &Value) -> String {
    let bytes = serde_json::to_vec(normalized).expect("normalized claim is serializable");
    let digest = Sha256::digest(&bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn normalize_claim(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    copy_known(
        object,
        &mut normalized,
        &[
            "schema_version",
            "claim_id",
            "claim_family",
            "profile",
            "declared_grade",
            "measured_at",
            "expires_at",
            "evidence_level",
        ],
    );

    if let Some(change) = object.get("change").filter(|value| !value.is_null()) {
        normalized.insert("change".to_string(), normalize_change(change));
    }
    if let Some(splits) = object.get("splits").filter(|value| !value.is_null()) {
        normalized.insert("splits".to_string(), normalize_splits(splits));
    }
    if let Some(budget) = object.get("budget").filter(|value| !value.is_null()) {
        normalized.insert(
            "budget".to_string(),
            project_object(budget, &["design_match", "usage_match"]),
        );
    }
    // The verifier keeps its three required keys byte-for-byte; an optional
    // judge block adds only its presence and the two consumed booleans, so a
    // claim without judge (or with an explicit judge: null) keeps its
    // previous digest. Calibration, jvr, visibility_receipt_digest and
    // schema-undeclared keys never enter; a present non-null
    // verifier_id/calibration_id is projected by normalize_verifier as an
    // identity binding.
    if let Some(verifier) = object.get("verifier").filter(|value| !value.is_null()) {
        normalized.insert("verifier".to_string(), normalize_verifier(verifier));
    }
    if let Some(defeaters) = object.get("defeaters").filter(|value| !value.is_null()) {
        let normalized_defeaters = normalize_defeaters(defeaters);
        // An absent defeater list and an explicitly empty one mean the same
        // thing, so they must share a digest.
        if normalized_defeaters
            .as_array()
            .is_none_or(|items| !items.is_empty())
        {
            normalized.insert("defeaters".to_string(), normalized_defeaters);
        }
    }
    for (key, keys) in [
        ("re_grade", &["from", "to", "rule_version"][..]),
        ("re_assessment", &["trigger", "evidence_refs"][..]),
    ] {
        if let Some(value) = object.get(key).filter(|value| !value.is_null()) {
            normalized.insert(key.to_string(), project_object(value, keys));
        }
    }
    // The anchor object is optional. Its absence and a JSON null are the same
    // opt-in boundary and must not change a legacy claim's digest.
    if let Some(anchor) = object.get("anchor").filter(|value| !value.is_null()) {
        normalized.insert("anchor".to_string(), normalize_anchor(anchor));
    }
    Value::Object(normalized)
}

/// Canonical form of the `verifier` object. The three required fields are
/// copied as-is. An optional `judge` object contributes only its presence and
/// the two signals the checker consumes, and only when present and non-null:
/// an absent, `null` or default judge never writes a `judge` key, so `judge`
/// is a present-only projection (a compliant judge still differs from no
/// judge because presence and the two booleans are hashed). `verifier_id` and
/// `calibration_id` are identity bindings: present non-null values are written
/// verbatim, while absent, `null` and the identity default write no key, so an
/// old claim without them keeps its digest. Calibration, `jvr`,
/// `visibility_receipt_digest` and schema-undeclared keys never enter the
/// digest.
fn normalize_verifier(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    copy_known(
        object,
        &mut normalized,
        &["vq_status", "same_source", "vi_level"],
    );
    for key in ["verifier_id", "calibration_id"] {
        if let Some(field) = object.get(key).filter(|value| !value.is_null()) {
            normalized.insert(key.to_string(), field.clone());
        }
    }
    if let Some(judge) = object.get("judge").filter(|value| !value.is_null())
        && let Some(judge) = judge.as_object()
    {
        let mut projected = Map::new();
        for key in ["advisory_only", "same_source"] {
            if let Some(field) = judge.get(key).filter(|value| !value.is_null()) {
                projected.insert(key.to_string(), field.clone());
            }
        }
        normalized.insert("judge".to_string(), Value::Object(projected));
    }
    Value::Object(normalized)
}

fn normalize_anchor(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    if let Some(refs) = object.get("split_refs") {
        normalized.insert("split_refs".to_string(), refs.clone());
    }
    if let Some(non_inferiority) = object
        .get("non_inferiority")
        .filter(|value| !value.is_null())
    {
        normalized.insert(
            "non_inferiority".to_string(),
            normalize_non_inferiority(non_inferiority),
        );
    }
    Value::Object(normalized)
}

/// Canonical form of `anchor.non_inferiority`: numeric threshold fields are
/// re-serialized as numbers so `10` and `10.0` share a digest; `direction` is
/// fixed and omitted; `regression_events=0` is the semantic default and is
/// omitted.
fn normalize_non_inferiority(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    if let Some(prereg) = object.get("prereg").filter(|value| !value.is_null()) {
        normalized.insert(
            "prereg".to_string(),
            project_object(prereg, &["prereg_id", "prereg_digest", "frozen_at"]),
        );
    }
    if let Some(min_anchor_n) = object.get("min_anchor_n").and_then(Value::as_u64) {
        normalized.insert("min_anchor_n".to_string(), Value::from(min_anchor_n));
    }
    for key in [
        "margin_pp",
        "point_estimate_pp",
        "upper_bound_pp",
        "lower_bound_pp",
    ] {
        if let Some(number) = object.get(key).and_then(Value::as_f64) {
            normalized.insert(key.to_string(), Value::from(number));
        }
    }
    for key in ["method", "rule"] {
        if let Some(text) = object.get(key).and_then(Value::as_str) {
            normalized.insert(key.to_string(), Value::String(text.to_string()));
        }
    }
    if let Some(events) = object.get("regression_events").and_then(Value::as_u64)
        && events > 0
    {
        normalized.insert("regression_events".to_string(), Value::from(events));
    }
    Value::Object(normalized)
}

fn copy_known(source: &Map<String, Value>, target: &mut Map<String, Value>, keys: &[&str]) {
    for key in keys {
        if let Some(value) = source.get(*key) {
            target.insert((*key).to_string(), value.clone());
        }
    }
}

fn project_object(value: &Value, keys: &[&str]) -> Value {
    match value.as_object() {
        Some(object) => {
            let mut projected = Map::new();
            copy_known(object, &mut projected, keys);
            Value::Object(projected)
        }
        None => value.clone(),
    }
}

fn normalize_change(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    copy_known(
        object,
        &mut normalized,
        &[
            "case_id",
            "baseline_digest",
            "candidate_digest",
            "diff_scope",
            "mutation_kind",
            "recursion_degree",
            "impact_radius",
        ],
    );
    let external_anchor = match object.get("external_anchor") {
        Some(Value::Null) | None => Value::Bool(false),
        Some(value) => value.clone(),
    };
    normalized.insert("external_anchor".to_string(), external_anchor);
    // `generation` defaults to 0 and only a non-default value enters the
    // canonical form. Omitting it when absent, null or explicit 0 therefore
    // keeps "default" and "explicit default" on the same digest and leaves
    // claims written before this field existed byte-for-byte stable.
    // `parent_claim_id` is omitted when absent or null.
    let generation = match object.get("generation").and_then(Value::as_u64) {
        Some(value) if value > 0 && value <= MAX_GENERATION => Some(value),
        _ => None,
    };
    if let Some(generation) = generation {
        normalized.insert("generation".to_string(), Value::from(generation));
    }
    if let Some(parent) = object
        .get("parent_claim_id")
        .filter(|value| !value.is_null())
    {
        normalized.insert("parent_claim_id".to_string(), parent.clone());
    }
    if let Some(grant) = object
        .get("approval_grant")
        .filter(|value| !value.is_null())
    {
        normalized.insert(
            "approval_grant".to_string(),
            normalize_approval_grant(grant),
        );
    }
    Value::Object(normalized)
}

/// Canonical form of `change.approval_grant`. The five grant-shape fields are
/// projected as before. Two identity fields are present-only:
/// `approval_mode` is written only when it is not null and not the semantic
/// default `one_shot`, so absent, null and explicit `one_shot` share a digest;
/// `grant_ref` is written only when present and non-null, projecting its three
/// identity keys. A claim without either field keeps its previous digest.
fn normalize_approval_grant(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let mut normalized = Map::new();
    copy_known(
        object,
        &mut normalized,
        &["owner", "scope", "max_uses", "expires_at", "rollback_ref"],
    );
    if let Some(mode) = object.get("approval_mode").filter(|value| !value.is_null())
        && mode.as_str() != Some("one_shot")
    {
        normalized.insert("approval_mode".to_string(), mode.clone());
    }
    if let Some(grant_ref) = object.get("grant_ref").filter(|value| !value.is_null()) {
        normalized.insert("grant_ref".to_string(), normalize_grant_ref(grant_ref));
    }
    Value::Object(normalized)
}

/// Canonical form of `change.approval_grant.grant_ref`. `parse_grant_ref`
/// already rejects every present non-object, missing key, non-string or empty
/// identity key and every unknown key, so in the checker flow this only
/// projects the three identity keys. The defensive branches stay for a
/// direct call on an unparsed value: unknown keys and inner nulls are omitted
/// and a non-object is kept verbatim. No dereference and no `linkage`
/// handling (`linkage` is a sibling of `grant_ref`, not an inner key).
fn normalize_grant_ref(value: &Value) -> Value {
    match value.as_object() {
        Some(object) => {
            let mut projected = Map::new();
            for key in ["grant_id", "grant_digest", "grant_version"] {
                if let Some(field) = object.get(key).filter(|value| !value.is_null()) {
                    projected.insert(key.to_string(), field.clone());
                }
            }
            Value::Object(projected)
        }
        None => value.clone(),
    }
}

fn normalize_splits(value: &Value) -> Value {
    let Some(items) = value.as_array() else {
        return value.clone();
    };
    Value::Array(
        items
            .iter()
            .map(|item| {
                let Some(object) = item.as_object() else {
                    return item.clone();
                };
                let mut projected = Map::new();
                copy_known(object, &mut projected, &["split_id", "role"]);
                // A JSON null `execution_role` parses the same as an absent
                // field, so it must not change the digest.
                if let Some(role) = object
                    .get("execution_role")
                    .filter(|value| !value.is_null())
                {
                    projected.insert("execution_role".to_string(), role.clone());
                }
                copy_known(object, &mut projected, &["task_set_digest"]);
                // Resolve both optional flags to their semantic defaults and
                // serialize only non-default values, so "absent" and
                // "explicit default" share a digest while claims written
                // before these fields existed keep their previous digest.
                // `selection_eligible` defaults to true only on `train`;
                // every held-out/evaluation role and the anchor role default
                // to false. `feeds_mutation_feedback` defaults to false.
                let selection_default = object.get("role").and_then(Value::as_str) == Some("train");
                let selection_eligible = match object.get("selection_eligible") {
                    Some(Value::Bool(value)) => *value,
                    _ => selection_default,
                };
                if selection_eligible != selection_default {
                    projected.insert(
                        "selection_eligible".to_string(),
                        Value::Bool(selection_eligible),
                    );
                }
                let feeds_mutation_feedback = matches!(
                    object.get("feeds_mutation_feedback"),
                    Some(Value::Bool(true))
                );
                if feeds_mutation_feedback {
                    projected.insert("feeds_mutation_feedback".to_string(), Value::Bool(true));
                }
                // S2 anchor evidence. Every field is omitted at its semantic
                // default so a claim written before these fields existed
                // keeps its previous digest: integers default to 0,
                // freeze_state to declared, provenance_class to real_task,
                // exposure_status to not_exposed, and the two lists to empty.
                for key in ["measured_n", "task_count", "same_code_count"] {
                    if let Some(number) = object.get(key).and_then(Value::as_u64)
                        && number > 0
                    {
                        projected.insert(key.to_string(), Value::from(number));
                    }
                }
                if object.get("freeze_state").and_then(Value::as_str) == Some("frozen") {
                    projected.insert(
                        "freeze_state".to_string(),
                        Value::String("frozen".to_string()),
                    );
                }
                if let Some(frozen_at) = object.get("frozen_at").filter(|value| !value.is_null()) {
                    projected.insert("frozen_at".to_string(), frozen_at.clone());
                }
                if let Some(receipt) = object
                    .get("freeze_receipt")
                    .filter(|value| !value.is_null())
                {
                    projected.insert(
                        "freeze_receipt".to_string(),
                        project_object(receipt, &["kind", "digest", "recorded_at"]),
                    );
                }
                if let Some(provenance_class) =
                    object.get("provenance_class").and_then(Value::as_str)
                    && provenance_class != "real_task"
                {
                    projected.insert(
                        "provenance_class".to_string(),
                        Value::String(provenance_class.to_string()),
                    );
                }
                if let Some(exposure_status) = object.get("exposure_status").and_then(Value::as_str)
                    && exposure_status != "not_exposed"
                {
                    projected.insert(
                        "exposure_status".to_string(),
                        Value::String(exposure_status.to_string()),
                    );
                }
                if let Some(disjoint_from) =
                    object.get("disjoint_from").filter(|value| !value.is_null())
                {
                    let normalized = normalize_disjoint_from(disjoint_from);
                    if normalized
                        .as_array()
                        .is_some_and(|entries| !entries.is_empty())
                    {
                        projected.insert("disjoint_from".to_string(), normalized);
                    }
                }
                if let Some(points) = object
                    .get("evaluation_points")
                    .filter(|value| !value.is_null())
                {
                    let normalized = normalize_evaluation_points(points);
                    if normalized
                        .as_array()
                        .is_some_and(|entries| !entries.is_empty())
                    {
                        projected.insert("evaluation_points".to_string(), normalized);
                    }
                }
                Value::Object(projected)
            })
            .collect(),
    )
}

fn normalize_disjoint_from(value: &Value) -> Value {
    let Some(items) = value.as_array() else {
        return value.clone();
    };
    Value::Array(
        items
            .iter()
            .map(|item| {
                let Some(object) = item.as_object() else {
                    return item.clone();
                };
                let mut projected = Map::new();
                copy_known(object, &mut projected, &["split_id", "checked_digest"]);
                // A zero overlap is the semantic default and is omitted, so an
                // absent count and an explicit 0 share a digest.
                if let Some(count) = object.get("task_overlap_count").and_then(Value::as_u64)
                    && count > 0
                {
                    projected.insert("task_overlap_count".to_string(), Value::from(count));
                }
                Value::Object(projected)
            })
            .collect(),
    )
}

/// Canonicalize `evaluation_points` in a fixed `baseline`, `candidate` order so
/// input order never changes the digest.
fn normalize_evaluation_points(value: &Value) -> Value {
    let Some(items) = value.as_array() else {
        return value.clone();
    };
    let mut points = Vec::new();
    for candidate in [EvaluationPoint::Baseline, EvaluationPoint::Candidate] {
        if items
            .iter()
            .any(|item| item.as_str() == Some(candidate.as_str()))
        {
            points.push(Value::String(candidate.as_str().to_string()));
        }
    }
    Value::Array(points)
}

fn normalize_defeaters(value: &Value) -> Value {
    let Some(items) = value.as_array() else {
        return value.clone();
    };
    Value::Array(
        items
            .iter()
            .map(|item| {
                project_object(
                    item,
                    &[
                        "defeater_id",
                        "kind",
                        "target_kind",
                        "target_ref",
                        "trigger",
                        "evidence_refs",
                        "resolution",
                        "status",
                    ],
                )
            })
            .collect(),
    )
}

fn caveats() -> Vec<String> {
    vec![
        "mechanical_only: this checker verifies structure, caps, defeaters and re-grade only; it does not prove that any evidence is true, does not re-measure anything, and does not certify that a grade is earned."
            .to_string(),
        "defeater structural_only=true: defeater fields, enums, duplicate ids and target_ref syntax/resolution are checked, but grounded semantics are not, and defeaters do not change effective_grade in this round. target_ref resolves against the normalized claim (the same view as request_digest: unknown fields ignored, change.external_anchor defaults to false)."
            .to_string(),
        "not an owner signature: valid=true is not approval, adoption, a certificate or an owner signature; the RES-1 design and its decisions remain draft until the owner signs."
            .to_string(),
        "C4 reserved/closed: RES-1 v0.1 keeps C4 reserved/closed; an improvement claim declaring C4 is E_C4_NOT_OPEN, and no C4 condition (multi-generation compounding, improver self-improvement, external anchor, independent reproduction) is modeled or assumed."
            .to_string(),
        "ApprovalGrant shape only: a d1 improvement claim must carry a one-shot change.approval_grant (owner, scope, max_uses, expires_at, rollback_ref; approval_mode absent or one_shot). A d1 without one, or with approval_mode other than one_shot, is E_D1_NO_APPROVAL_GRANT / E_D1_APPROVAL_MODE and also appends a change.approval_grant REJECT cap, so effective_grade becomes REJECT while valid stays false. The grant's authenticity, its correspondence to a real M3 ApprovalGrant and the d2 R3 authorization are not verified."
            .to_string(),
        "full RES-1 cap matrix not implemented: only the dimensions in this checker are applied (profile, evidence_level, budget design/usage, verifier same_source/VQ/VI, judge advisory-only authority (judge.authority) and judge.same_source, split roles and digest overlap, recursion degree with impact_radius floors, the anchor dimension family (anchor.not_modeled when the top-level anchor object is absent; inside the opt-in anchor object, anchor.underpowered when coverage is below the claim's min_anchor_n, anchor.provenance_missing when an anchor split omits splits[].provenance_class, anchor.synthetic for provenance_class=synthetic, anchor.upper_bound when rule=point_only_rejects and the upper bound exceeds margin_pp, anchor.method from anchor.non_inferiority.method with exact_zero_event_upper still capping C1 on positive events, and the remaining anchor.* dimensions described by the anchor_checks_opt_in caveat, such as anchor.freeze, anchor.same_code, anchor.exposure, anchor.single_arm, anchor.regression, anchor.proxy and anchor.overlap.*), diagnostic budget/anchor gates, C4 closed); contamination, anchor thresholds outside the opt-in anchor object, main-effect precision, horizon, safety gates, verification_budget and independent D2 recheck are not modeled. Judge coverage is proxy-only: a judge that produces a verdict or that raises a grade through calibration is not mechanically detectable, and judge.calibration contents never enter a finding, cap or digest."
            .to_string(),
        "lineage_parent_not_resolved=true: lineage identity is checked inside one claim only (generation defaults to 0 with a 1000000 maximum; generation>0 requires a non-blank parent_claim_id different from claim_id, and generation=0 must omit it). The parent claim is not loaded or resolved, so cross-claim lineage chains, cycles across generations and parent approval are not verified."
            .to_string(),
        "anchor_selection_checked=true: an anchor split (role=anchor, or execution_role=anchor on sealed/confirmation) defaults to selection_eligible=false and feeds_mutation_feedback=false, and an explicit true on either is an error. selection_eligible defaults to true only on role=train; gate, transfer, confirmation and sealed default to false. Non-anchor splits are not constrained on feeds_mutation_feedback in this round; actual selection policy, contamination and mutation-feedback routing are not modeled. Only non-default lineage/split-flag values enter request_digest, so claims written before these fields existed keep their previous digest."
            .to_string(),
        "anchor_checks_opt_in=true: anchor coverage, freeze, provenance, exposure, disjointness, single-arm and non-inferiority checks run on the splits when the claim carries an optional anchor object. A C2/C3 improvement claim without one gets W_ANCHOR_NOT_MODELED plus an anchor.not_modeled C1 cap (the anchor is NOT_RUN), while C4 is not re-graded by that cap and stays closed by E_C4_NOT_OPEN; this is the opt-in boundary until the owner signs the S2 thresholds. Inside the anchor object an anchor split that omits provenance_class cannot support C2 and is capped at C1 with W_ANCHOR_PROVENANCE_MISSING; method=exact_zero_event_upper likewise requires regression_events=0. Per-split anchor evidence checks apply to every anchor split, while coverage sums only anchor.split_refs. Diagnostic claims never receive C-chain anchor caps; their anchor warnings say the C cap is not applied and only the family-neutral REJECT applies. Deleting the top-level anchor object is cheaper than reporting an anchor failure: a claim that carries an anchor and already produces E_ANCHOR_REGRESSION with effective_grade=REJECT becomes valid=true and effective_grade=C1 (anchor.not_modeled) once the object is deleted, and its request_digest is identical to the same claim that never carried an anchor object; the checker keeps no NOT_RUN or regression receipt. The same deletion also erases the anchor-scoped E_DATE_ORDER on /anchor/non_inferiority/prereg/frozen_at: a future-prereg claim is valid=false while the anchor object is present and becomes valid=true/C1 (anchor.not_modeled) with the digest of a clean deletion once it is deleted, and because that error adds no cap, effective_grade must be read together with valid. That C1 outcome is only the pinned scenario where the anchor-scoped error is the claim's only error and no stronger cap applies: with budget.usage_match=unknown the deleted claim is valid=true/UNSCORED, and with another error such as E_CANDIDATE_DIGEST_SAME it stays valid=false with the remaining grade. Whether the missing-anchor C1 policy or the absent NOT_RUN receipt should change belongs to owner decision R1-3; writing the anchor's presence itself into request_digest is digest canonicalization (R1-13/R1-17), not part of this mechanical slice."
            .to_string(),
        "anchor_thresholds_from_claim=true: the checker hard-codes no 5/10/29/59 thresholds. min_anchor_n, margin_pp, method, rule and regression_events are echoed from anchor.non_inferiority, so the reported caps describe the claim's own preregistration; they are not owner-signed defaults, and valid=true is not a non-inferiority certificate."
            .to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        DuplicateKeyScan, DuplicateObjectKey, MAX_SCAN_DEPTH, PointerError, pointer_tokens,
        resolve_pointer, scan_duplicate_object_keys,
    };
    use serde_json::json;

    #[test]
    fn duplicate_key_scan_finds_duplicates_across_value_forms() {
        let duplicate = |pointer: &str, key: &str| {
            DuplicateKeyScan::Duplicate(DuplicateObjectKey {
                pointer: pointer.to_string(),
                key: key.to_string(),
            })
        };
        // 0x5C is the JSON escape introducer. Building it at runtime keeps
        // escaped-key spellings out of this source file.
        let bs = char::from(0x5c);

        // Root, nested object, object inside an array and array indices all
        // produce an RFC 6901 pointer to the later occurrence.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":2}"#),
            duplicate("/a", "a")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"anchor":{"min_anchor_n":5,"min_anchor_n":6}}"#),
            duplicate("/anchor/min_anchor_n", "min_anchor_n")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"splits":[{"split_id":"gate","split_id":"anchor"}]}"#),
            duplicate("/splits/0/split_id", "split_id")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"b":{"c":[{"d":1,"d":2}]}}"#),
            duplicate("/b/c/0/d", "d")
        );
        // The first duplicate wins even when more follow.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":2,"a":3}"#),
            duplicate("/a", "a")
        );

        // Keys compare after JSON decoding: escaped spellings of the same
        // name are duplicates, `a`/`A` and NFC/NFD variants are not.
        let escaped_a = format!(r#"{{"a":1,"{bs}u0061":2}}"#);
        assert_eq!(
            scan_duplicate_object_keys(escaped_a.as_bytes()),
            duplicate("/a", "a")
        );
        let escaped_claim_id = format!(r#"{{"claim_id":"x","{bs}u0063laim_id":"y"}}"#);
        assert_eq!(
            scan_duplicate_object_keys(escaped_claim_id.as_bytes()),
            duplicate("/claim_id", "claim_id")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"A":2}"#),
            DuplicateKeyScan::Clean
        );
        let nfc_nfd = format!(r#"{{"{bs}u00e9":1,"e{bs}u0301":2}}"#);
        assert_eq!(
            scan_duplicate_object_keys(nfc_nfd.as_bytes()),
            DuplicateKeyScan::Clean
        );

        // `/` and `~` are RFC 6901-escaped in the pointer.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a/b":1,"a/b":2}"#),
            duplicate("/a~1b", "a/b")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a~b":1,"a~b":2}"#),
            duplicate("/a~0b", "a~b")
        );

        // Duplicates are found after every value form, not only numbers.
        assert_eq!(
            scan_duplicate_object_keys(
                br#"{"k":[null,true,false,-0.5e+2,"s",{"x":1},[1,2]],"k":{}}"#
            ),
            duplicate("/k", "k")
        );

        // A duplicate-free document covering every value form is clean, and
        // so are top-level scalars.
        let clean_inputs: [&[u8]; 9] = [
            br#"{"a":null,"b":true,"c":false,"d":-12.5e-3,"e":"str","f":{},"g":[],"h":[{"i":1}]}"#,
            b"null",
            b"true",
            b"false",
            b"0",
            b"-0.0e+0",
            br#""text""#,
            b"[]",
            b"{}",
        ];
        for clean in clean_inputs {
            assert_eq!(
                scan_duplicate_object_keys(clean),
                DuplicateKeyScan::Clean,
                "input {:?}",
                String::from_utf8_lossy(clean)
            );
        }
    }

    #[test]
    fn duplicate_key_scan_defers_malformed_and_deep_input() {
        // Anything the scanner cannot recognize is handed back to serde_json.
        let malformed_inputs: [&[u8]; 15] = [
            b"",
            b"{,}",
            b"{\"a\":1,}",
            b"{\"a\" 1}",
            b"{\"a\":1",
            b"[1,]",
            b"[1 2]",
            b"{\"a\":\"unterminated}",
            b"{\"a\":01}",
            b"{\"a\":tru}",
            b"{\"a\":.5}",
            b"{\"a\":1e}",
            b"{\"a\":1} {\"b\":2}",
            b"{\"a\":1}x",
            b"\xef\xbb\xbf{\"a\":1}",
        ];
        for malformed in malformed_inputs {
            assert_eq!(
                scan_duplicate_object_keys(malformed),
                DuplicateKeyScan::Unscannable,
                "input {:?}",
                String::from_utf8_lossy(malformed)
            );
        }

        // serde_json's default remaining-depth is 128, so 127 nested
        // containers are the accepted boundary and one more defers.
        let mut boundary = vec![b'['; MAX_SCAN_DEPTH];
        boundary.extend(vec![b']'; MAX_SCAN_DEPTH]);
        assert_eq!(
            scan_duplicate_object_keys(&boundary),
            DuplicateKeyScan::Clean
        );
        let mut too_deep = vec![b'['; MAX_SCAN_DEPTH + 1];
        too_deep.extend(vec![b']'; MAX_SCAN_DEPTH + 1]);
        assert_eq!(
            scan_duplicate_object_keys(&too_deep),
            DuplicateKeyScan::Unscannable
        );
        let mut deep_duplicate = vec![b'['; 200];
        deep_duplicate.extend_from_slice(br#"{"a":1,"a":2}"#);
        deep_duplicate.extend(vec![b']'; 200]);
        assert_eq!(
            scan_duplicate_object_keys(&deep_duplicate),
            DuplicateKeyScan::Unscannable
        );

        // Number range is not the scanner's business: `1e999` is syntactically
        // valid JSON, so the duplicate is still found and check_path lets
        // serde_json's out-of-range parse error win first.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":1e999}"#),
            DuplicateKeyScan::Duplicate(DuplicateObjectKey {
                pointer: "/a".to_string(),
                key: "a".to_string(),
            })
        );
    }

    #[test]
    fn pointer_tokens_unescape_rfc6901_escapes() {
        assert_eq!(
            pointer_tokens("/a~0b/c~1d"),
            Some(vec!["a~b".to_string(), "c/d".to_string()])
        );
        assert_eq!(pointer_tokens("/plain"), Some(vec!["plain".to_string()]));
    }

    #[test]
    fn pointer_tokens_reject_invalid_escapes_and_relative_pointers() {
        for pointer in ["/a~2b", "/a~", "a/b", ""] {
            assert_eq!(pointer_tokens(pointer), None, "pointer {pointer}");
        }
    }

    #[test]
    fn resolve_pointer_uses_decoded_tokens() {
        let root = json!({"a~b": {"c/d": 7}});
        assert_eq!(
            resolve_pointer(&root, "/a~0b/c~1d").cloned().ok(),
            Some(json!(7))
        );
        assert_eq!(
            resolve_pointer(&root, "/a~0b/missing").err(),
            Some(PointerError::Missing)
        );
        assert_eq!(
            resolve_pointer(&root, "/a~2b").err(),
            Some(PointerError::Syntax)
        );
    }

    #[test]
    fn resolve_pointer_rejects_malformed_array_indices_as_syntax() {
        let root = json!({"splits": [{"role": "gate"}, {"role": "anchor"}]});
        assert_eq!(
            resolve_pointer(&root, "/splits/0/role").cloned().ok(),
            Some(json!("gate"))
        );
        for pointer in ["/splits/01/role", "/splits/x/role"] {
            assert_eq!(
                resolve_pointer(&root, pointer).err(),
                Some(PointerError::Syntax),
                "pointer {pointer}"
            );
        }
        // `-` is valid pointer syntax for the position after the last element
        // but never names an existing member.
        assert_eq!(
            resolve_pointer(&root, "/splits/-/role").err(),
            Some(PointerError::Missing)
        );
        assert_eq!(
            resolve_pointer(&root, "/splits/9/role").err(),
            Some(PointerError::Missing)
        );
    }
}
