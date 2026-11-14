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
//! - `splits`: a declared C1+ needs a `gate`; C2+ needs `gate` + `anchor`;
//!   C3+ needs `gate` + `anchor` + `transfer`. A missing `gate` caps at
//!   `UNSCORED`, a missing `anchor` at C1 and a missing `transfer` at C2,
//!   independent of the declared level, so raising the declaration never
//!   raises the effective grade. `anchor` is accepted both as a literal
//!   `role` alias and as `execution_role = "anchor"` on a `sealed` or
//!   `confirmation` split (the design's execution-role shape); on `train` or
//!   `gate` it does not satisfy the anchor requirement. A `gate` and
//!   `anchor` sharing a `task_set_digest` caps at C1; a `transfer` sharing a
//!   digest with `gate` or `anchor` caps at C2.
//! - Diagnostic D1+ claims need an `anchor` split (the D path must pass anchor
//!   regression); without one they are capped at the `D0` floor.
//! - `change.recursion_degree = d1` without `external_anchor = true`: cap C1
//!   (improvement only). A `d1` improvement claim must also carry
//!   `change.approval_grant` (`owner`, `scope`, `max_uses`, `expires_at`,
//!   `rollback_ref`); without one it is `E_D1_NO_APPROVAL_GRANT`
//!   (`UnsupportedChangeClass`). `d2`: `REJECT` (both families).
//!   `impact_radius` must
//!   stay within the degree's range: `d0` allows R0/R1, `d1` needs at least
//!   R2 and `d2` needs R3; a violation is `UnsupportedChangeClass`. `d1` on
//!   a diagnostic claim is an error because d1 is not the D path.
//! - `declared_grade = C4`: `E_C4_NOT_OPEN` on improvement claims. C4 is
//!   reserved/closed in RES-1 v0.1 and none of its preconditions are modeled.
//!
//! Defeater semantics are structural only: fields, enums, duplicate ids,
//! JSON Pointer syntax and resolution are checked, but defeaters never change
//! `effective_grade` in this round.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub const SCHEMA_VERSION: &str = "res1-check-1";
pub const CLAIM_SCHEMA: &str = "res1-claim-1";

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re_grade: Option<ReGradeReport>,
    pub caveats: Vec<String>,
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

#[derive(Debug, Clone)]
struct Claim {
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
}

#[derive(Debug, Clone)]
struct Change {
    baseline_digest: String,
    candidate_digest: String,
    recursion_degree: RecursionDegree,
    impact_radius: ImpactRadius,
    external_anchor: bool,
    /// True when `change.approval_grant` is present and structurally valid.
    approval_grant: bool,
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
}

/// Read and check one local JSON claim. No file is written.
pub fn check_path(path: &Path) -> Result<CheckReport, CheckError> {
    let bytes = fs::read(path).map_err(|source| CheckError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| CheckError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    check_value_with_path(path, &path.display().to_string(), &value)
}

/// Check an already-parsed claim. `source` is only echoed into the output.
/// This is the entry point used by tests.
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
            "C-chain caps (profile, evidence level, verifier VI/VQ, split role coverage, digest overlap and the d1 external-anchor cap) do not apply to diagnostic claims; the D chain, the D-path budget/anchor gates (design_match=false -> UNSCORED, D1+ without an anchor split -> D0) and the family-neutral REJECT/UNSCORED caps determine effective_grade. Anchor regression detail, diagnostic_hypothesis/observability_metric, safety gates and independent D2 recheck are not modeled",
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
        && !claim.change.approval_grant
    {
        findings.push(error(
            "E_D1_NO_APPROVAL_GRANT",
            "/change/approval_grant",
            "recursion_degree=d1 requires an owner ApprovalGrant (owner, scope, max_uses, expires_at, rollback_ref); a d1 claim without one is UnsupportedChangeClass",
        ));
    }
    check_impact_radius(&claim, &mut findings);
    if claim.change.candidate_digest == claim.change.baseline_digest {
        findings.push(error(
            "E_CANDIDATE_DIGEST_SAME",
            "/change/candidate_digest",
            "candidate_digest must differ from baseline_digest",
        ));
    }
    check_dates(&claim, &mut findings);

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

    let caps = cap_findings(&claim);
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
        re_grade,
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

    field_non_empty_string(path, object, "", "claim_id")?;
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
    let case_id = field_non_empty_string(path, change_object, "/change", "case_id")?;
    debug_assert!(!case_id.is_empty());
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
    let approval_grant = parse_approval_grant(path, change_object)?;

    let splits_value = field_array(path, object, "", "splits")?;
    let mut splits = Vec::with_capacity(splits_value.len());
    for (index, item) in splits_value.iter().enumerate() {
        let base = format!("/splits/{index}");
        let split_object = item
            .as_object()
            .ok_or_else(|| invalid(path, &base, "each split must be a JSON object"))?;
        let split_id = field_non_empty_string(path, split_object, &base, "split_id")?;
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
        splits.push(SplitEntry {
            split_id,
            role,
            execution_role,
            task_set_digest,
        });
    }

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

    // `defeaters`, `re_grade` and `re_assessment` are optional and are checked
    // as findings in `check_defeaters`/`check_re_grade`/`check_re_assessment`.
    if let Some(defeaters) = object.get("defeaters")
        && !defeaters.is_null()
        && !defeaters.is_array()
    {
        return Err(invalid(
            path,
            "/defeaters",
            "field `defeaters` must be an array",
        ));
    }

    Ok(Claim {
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
            approval_grant,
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
        },
        evidence_level,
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

/// Parse the optional `change.approval_grant` object required by a d1 claim.
/// Returns `false` when absent; a present grant must be a complete, non-empty
/// shape so a malformed grant cannot silently satisfy the d1 requirement.
fn parse_approval_grant(path: &Path, change: &Map<String, Value>) -> Result<bool, CheckError> {
    let Some(raw) = change
        .get("approval_grant")
        .filter(|value| !value.is_null())
    else {
        return Ok(false);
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
    Ok(true)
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

fn check_dates(claim: &Claim, findings: &mut Vec<Finding>) {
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

        if claim.change.recursion_degree == RecursionDegree::D1 && !claim.change.external_anchor {
            caps.push(cap(
                "change.recursion_degree",
                "C1",
                "recursion_degree=d1 without external_anchor=true caps the claim at C1",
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
    for (key, keys) in [
        ("budget", &["design_match", "usage_match"][..]),
        ("verifier", &["vq_status", "same_source", "vi_level"][..]),
    ] {
        if let Some(value) = object.get(key).filter(|value| !value.is_null()) {
            normalized.insert(key.to_string(), project_object(value, keys));
        }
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
    if let Some(grant) = object
        .get("approval_grant")
        .filter(|value| !value.is_null())
    {
        normalized.insert(
            "approval_grant".to_string(),
            project_object(
                grant,
                &["owner", "scope", "max_uses", "expires_at", "rollback_ref"],
            ),
        );
    }
    Value::Object(normalized)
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
                Value::Object(projected)
            })
            .collect(),
    )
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
        "ApprovalGrant shape only: a d1 improvement claim must carry change.approval_grant (owner, scope, max_uses, expires_at, rollback_ref) and a d1 without one is E_D1_NO_APPROVAL_GRANT; the grant's authenticity, its correspondence to a real M3 ApprovalGrant and the d2 R3 authorization are not verified."
            .to_string(),
        "full RES-1 cap matrix not implemented: only the dimensions in this checker are applied (profile, evidence_level, budget design/usage, verifier same_source/VQ/VI, split roles and digest overlap, recursion degree with impact_radius floors, diagnostic budget/anchor gates, C4 closed); judge authority, contamination, anchor regression thresholds, main-effect precision, horizon, safety gates, verification_budget and independent D2 recheck are not modeled."
            .to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{PointerError, pointer_tokens, resolve_pointer};
    use serde_json::json;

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
