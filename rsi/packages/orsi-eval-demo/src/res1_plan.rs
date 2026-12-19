//! `--res1-plan`: a read-only RES-1 decision calculator.
//!
//! It reads one local JSON plan request (`res1-plan-request-2`; the legacy
//! `res1-plan-request-1` is still accepted), computes the planning numbers
//! behind the RES-1 owner decisions R1-3 (anchor margin), R1-6 (statistical
//! defaults) and R1-9 (transfer / Holm family), and prints `res1-plan-2`.
//! Three optional request sections extend the calculator: `audit` (exact
//! hypergeometric zero-defect audit bounds), `nmb` (net-monetary-benefit
//! sample size) and `mcnemar_table` (exact McNemar power table). It does not
//! run a suite, call a model, write a file, or read any report; it is a
//! feasibility check, not a measurement.
//!
//! Every number is computed with the Rust standard library only. The formulas
//! and their assumptions are:
//!
//! - Exact zero-defect audit bound (hypergeometric, sampling without
//!   replacement): with population `N`, sample `n`, `D` defects in the
//!   population and `0` observed defects, `P(X = 0) = C(N-D, n) / C(N, n)`;
//!   the one-sided upper bound `upper_defects` is the largest `D` with
//!   `P(X = 0) >= alpha`, and it is `0` once the sample covers the whole
//!   population. `P` is evaluated in log space with `ln_choose` (summed over
//!   `min(b, a-b)` terms), never as a product of f64 factorials; `D > N - n`
//!   has probability `0`. The `P >= alpha` comparison uses a tolerance
//!   proportional to the magnitude of the summed log terms, so an exact tie
//!   (`P == alpha`, for example `C(14,12)/C(16,12) = 1/20` at alpha=0.05)
//!   passes instead of being decided by rounding noise. The discovery sample
//!   size is the smallest `n` whose upper rate is strictly below the tolerable
//!   rate, so a tie (for example 3/30 = 10.0% at a 10pp tolerance) is not yet
//!   a discovery sample.
//! - Net monetary benefit (normal approximation): `delta_nmb = lambda *
//!   delta_effect - delta_cost`, and `n = ceil((z(1-alpha/2) +
//!   z(power))^2 * variance / delta_nmb^2)`. The variance is the covariance
//!   identity `sigma_cost^2 + lambda^2 * sigma_effect^2 - 2 * lambda * rho *
//!   sigma_cost * sigma_effect`, evaluated as the algebraically equal,
//!   non-negative form `(sigma_cost - rho * lambda * sigma_effect)^2 +
//!   (1 - rho^2) * (lambda * sigma_effect)^2`; the textbook form loses digits
//!   to cancellation when the variance is near zero and can round negative for
//!   valid inputs. A non-positive `delta_nmb` is `not_positive`; non-finite
//!   inputs are typed errors rather than a clamped or saturated plan.
//!
//! - Zero-event exact upper bound (Clopper-Pearson inversion): with `0`
//!   events in `n` trials, the one-sided upper bound at level `alpha` is
//!   `1 - alpha^(1/n)`, and the two-sided bound at level `alpha` is
//!   `1 - (alpha/2)^(1/n)`. A one-sided 95% bound equals a two-sided 90%
//!   bound; it is not the same as a two-sided 95% bound. The required `n`
//!   for a margin `d` (a proportion) is `ceil(ln(alpha)/ln(1-d))` for the
//!   one-sided bound and `ceil(ln(alpha/2)/ln(1-d))` for the two-sided bound.
//! - Exact McNemar: with `m = b + c` discordant pairs and `B = max(b, c)`,
//!   the two-sided p-value is `min(1, 2 * P(Bin(m, 1/2) >= B))`; the cap at
//!   1 matters because `2 * P` exceeds 1 near the centre. The smallest `m`
//!   with `p < alpha` is only reachable when all discordant pairs point the
//!   same way; `b = 6, c = 1` has `m = 7` and `p = 0.125`, not 0.03125.
//! - Conditional power: conditional on a fixed `m`, the exact two-sided
//!   rejection region is `max(b, c) >= k`, where `k` is the smallest integer
//!   with `2 * P(Bin(m, 1/2) >= k) < alpha`. Power at a true same-direction
//!   probability `pi` is the sum of both tails beyond `k`. For paired binary
//!   outcomes the pass-rate difference and the discordant rate are linked by
//!   `delta = psi * (2 * pi - 1)`, so this calculator uses
//!   `pi = 0.5 + delta_pp / (200 * psi)`; a requested `|delta_pp|` larger than
//!   `100 * psi` is rejected as impossible rather than quietly clamped.
//!   Planning uses `m = round(gate_n * psi)`, the expected discordant count;
//!   this is conditional power, not unconditional power (which needs the
//!   distribution of `m`, not only its expectation), and discrete exact power
//!   is not monotone in `m`.
//! - McNemar power table: for `m = 1..=max_discordant`, the all-same-direction
//!   exact p-value is `2^(1-m)` capped at `1`, the rejection threshold is the
//!   smallest `B = max(b, c)` with `2 * P(Bin(m, 1/2) >= B) < alpha`, and the
//!   conditional power at direction probability `pi` is the sum of both tails
//!   beyond that threshold. `required_discordant_for_power` is the smallest
//!   `m` whose power reaches `power`; it is null when the table ends first.
//! - TOST and one-sided non-inferiority (normal approximation, true paired
//!   difference 0 for TOST): `n = (z(1-alpha) + z(1-beta/2))^2 * sigma_d^2 /
//!   margin^2` for TOST, and `n = (z(1-alpha) + z(1-beta))^2 * sigma_d^2 /
//!   margin^2` for one-sided non-inferiority, where `beta = 1 - power`.
//!   TOST excludes both directions; one-sided non-inferiority excludes one.
//!   A binary endpoint has no closed-form normal-approx TOST here, so it is
//!   reported `not_applicable_binary`; a continuous endpoint without
//!   `sigma_d` is `insufficient`, never guessed. The approximation does not
//!   use t quantiles, so `n < 30` needs a t correction or explicit
//!   acknowledgement in the plan.
//! - Holm: with `k` transfer edges in one preregistered family, the per-test
//!   alpha is `alpha/k`; the reported minimum all-same-direction discordant
//!   count is the smallest `m` with `2 * 0.5^m < alpha/k` for exact McNemar
//!   p-values. Exact McNemar is a paired binary test, so this count is only
//!   reported for `endpoint = binary`; a continuous transfer edge must supply
//!   its p-value from the preregistered randomization/bootstrap, and the plan
//!   reports only `alpha/k` (`holm.status = alpha_only`). `k = 0` is `n/a`.
//!   Every tested edge, including negative and no-gain edges, belongs to the
//!   family; shared tasks correlate edges and bootstrap confidence intervals do
//!   not by themselves supply a Holm p-value.
//!
//! The calculator never certifies a claim. `platform = m2a` caps the local
//! plan at C1/`mechanism_only`; `platform = m2x` still requires VQ `ADMITTED`
//! with verified G5/G6, VI2a, `same_source=false`, an independent verifier
//! receipt, a frozen measured anchor without a margin breach, a matched
//! budget and `verification_budget` coverage before C2. `sealed_enforcement =
//! convention` or `partial` blocks C3; `verified` is necessary but not
//! sufficient. An m2x plan whose `anchor_n` cannot put the zero-event
//! one-sided upper bound inside the preregistered margin is capped at
//! C1/direction-only (design §5.2 / evidence S-5); the 5–9 anchor + 10pp
//! margin case is an open owner decision A/B/C and this calculator does not
//! choose it. `max_claim_grade` is an upper bound, not an effective grade.
//! No output is an accept/reject decision or an owner signature.
//!
//! Units: `margin_pp`, `delta_pp`, `tolerable_rate_pp` and the zero-event
//! bounds are percentage points; `discordance`, `sigma_d`, `delta_effect` and
//! `sigma_effect` are proportions in `[0, 1]`; `lambda_usd_per_success`,
//! `delta_cost_usd` and `sigma_cost_usd` are USD. In particular `sigma_d` is
//! the paired-difference SD on the proportion scale, not in percentage points:
//! `sigma_d = 0.5` means an SD of 50pp. The audit's `population_n` and
//! `sample_n` are counts, and `coverage = sample_n / population_n` is a
//! proportion.
//!
//! Duplicate object keys are a parse-layer typed error for `plan_path` and the
//! CLI: the raw bytes are scanned once before `serde_json` parses them, and the
//! first repeated key at any depth (objects inside arrays and unknown fields
//! included) is an `InvalidRequest` whose RFC 6901 pointer names the later
//! occurrence. Keys compare after JSON decoding; the scan never preempts
//! `serde_json`, so syntax, number-range and recursion-depth errors still win
//! and a duplicate is reported only after the whole document parses. Unknown
//! fields are otherwise ignored. `plan_value` receives an already-parsed
//! `Value`, where last-wins has already collapsed any duplicate, so this
//! guarantee is `plan_path`/CLI-only.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};

pub const SCHEMA_VERSION: &str = "res1-plan-2";
pub const REQUEST_SCHEMA: &str = "res1-plan-request-2";
/// Legacy request schema, still accepted; its output is `res1-plan-2`.
pub const LEGACY_REQUEST_SCHEMA: &str = "res1-plan-request-1";

/// Sample sizes reported in the zero-event table.
pub const ZERO_EVENT_SIZES: [usize; 8] = [5, 6, 10, 14, 20, 29, 59, 100];

/// Sample sizes reported in the audit zero-defect table.
pub const AUDIT_TABLE_SIZES: [usize; 7] = [5, 10, 15, 20, 23, 29, 30];

/// Upper bound on any count field, so a malformed plan cannot force an
/// unbounded binomial loop.
pub const MAX_COUNT: usize = 100_000;

/// Upper bound on `mcnemar_table.max_discordant`, so a malformed plan cannot
/// force an unbounded quadratically nested power loop.
pub const MAX_DISCORDANT_TABLE: usize = 1_000;

const DEFAULT_ALPHA: f64 = 0.05;
const DEFAULT_POWER: f64 = 0.8;
const DEFAULT_MAX_DISCORDANT: usize = 30;
const DEFAULT_DIRECTION_PROBABILITY: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Endpoint {
    Binary,
    Continuous,
}

impl Endpoint {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Continuous => "continuous",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SealedEnforcement {
    Convention,
    Partial,
    Verified,
}

impl SealedEnforcement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Convention => "convention",
            Self::Partial => "partial",
            Self::Verified => "verified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    M2a,
    M2x,
}

impl Platform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::M2a => "m2a",
            Self::M2x => "m2x",
        }
    }
}

/// The normalized plan request. Unknown JSON fields are ignored. Defaults are
/// applied before the request digest is computed, so reformatting a request or
/// adding an ignored field does not change its digest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanRequest {
    pub schema_version: String,
    pub endpoint: Endpoint,
    pub alpha: f64,
    pub power: f64,
    pub margin_pp: f64,
    pub discordance: f64,
    pub delta_pp: f64,
    /// Paired-difference SD on the proportion scale (`0..1`), not percentage
    /// points: `0.5` is an SD of 50pp. `margin_pp` is converted with `/100`
    /// before it meets `sigma_d`, so the two must be on the same scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sigma_d: Option<f64>,
    pub transfer_edges: usize,
    pub gate_n: usize,
    pub anchor_n: usize,
    pub sealed_enforcement: SealedEnforcement,
    pub platform: Platform,
    /// Optional exact-hypergeometric zero-defect audit section. Absent (or
    /// `null`) leaves `results.audit` out of the output and out of the digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<AuditRequest>,
    /// Optional net-monetary-benefit sample-size section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nmb: Option<NmbRequest>,
    /// Optional exact McNemar power-table section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcnemar_table: Option<McnemarTableRequest>,
}

/// Audit inputs: a finite population of `population_n` items, a sample of
/// `sample_n` items and a tolerable population defect rate in percentage
/// points. The audit assumes zero observed defects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRequest {
    pub population_n: usize,
    pub sample_n: usize,
    pub tolerable_rate_pp: f64,
}

/// Net-monetary-benefit inputs. `delta_effect` and `sigma_effect` are
/// proportions; `lambda_usd_per_success`, `delta_cost_usd` and
/// `sigma_cost_usd` are USD; `rho` is the correlation between the cost and
/// effect estimates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NmbRequest {
    pub lambda_usd_per_success: f64,
    pub delta_effect: f64,
    pub delta_cost_usd: f64,
    pub sigma_effect: f64,
    pub sigma_cost_usd: f64,
    pub rho: f64,
}

/// Exact McNemar power-table inputs. Both fields have defaults and are
/// normalized before the request digest is computed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McnemarTableRequest {
    #[serde(default = "default_max_discordant")]
    pub max_discordant: usize,
    #[serde(default = "default_direction_probability")]
    pub direction_probability: f64,
}

fn default_max_discordant() -> usize {
    DEFAULT_MAX_DISCORDANT
}

fn default_direction_probability() -> f64 {
    DEFAULT_DIRECTION_PROBABILITY
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanReport {
    pub schema_version: String,
    /// Path of the request, as given on the command line.
    pub source: String,
    /// SHA-256 of the normalized request JSON (unknown fields excluded,
    /// defaults applied).
    pub request_digest: String,
    pub results: PlanResults,
    pub caveats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanResults {
    pub endpoint: String,
    pub alpha: f64,
    pub power: f64,
    pub margin_pp: f64,
    pub zero_event: ZeroEventPlan,
    pub mcnemar: McnemarPlan,
    pub tost: TostPlan,
    pub holm: HolmPlan,
    pub ceiling: CeilingPlan,
    pub warnings: Vec<String>,
    /// Present only when the request carried an `audit` section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<AuditPlan>,
    /// Present only when the request carried an `nmb` section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nmb: Option<NmbPlan>,
    /// Present only when the request carried a `mcnemar_table` section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcnemar_table: Option<McnemarTablePlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditPlan {
    /// Always `calculated` when the section is present.
    pub status: String,
    pub population_n: usize,
    pub sample_n: usize,
    /// `sample_n / population_n`.
    pub coverage: f64,
    /// Always `0`: the bound is a zero-defect bound.
    pub observed_defects: usize,
    /// Largest population defect count with `P(X = 0) >= alpha`.
    pub upper_defects: usize,
    pub upper_rate_pp: f64,
    pub tolerable_rate_pp: f64,
    /// `upper_rate_pp <= tolerable_rate_pp`: the exact upper bound does not
    /// exceed the tolerable rate. This inclusive bound predicate is distinct
    /// from `discovery_sample_n`, which uses a strict comparison.
    pub meets_tolerable: bool,
    /// Smallest `sample_n` whose zero-defect upper rate is strictly below
    /// `tolerable_rate_pp`. Always `Some` because full coverage has upper
    /// rate `0` and `tolerable_rate_pp > 0`.
    pub discovery_sample_n: Option<usize>,
    /// True when `sample_n < population_n`: only full coverage certifies a
    /// zero-defect population.
    pub full_coverage_required: bool,
    /// True when `upper_defects == 0`.
    pub zero_upper_reached: bool,
    pub table: Vec<AuditTableRow>,
    pub assumptions: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AuditTableRow {
    pub sample_n: usize,
    pub upper_defects: usize,
    pub upper_rate_pp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NmbPlan {
    /// `calculated`, `not_positive` or `insufficient`.
    pub status: String,
    pub lambda_usd_per_success: f64,
    pub delta_effect: f64,
    pub delta_cost_usd: f64,
    pub delta_nmb_usd: f64,
    pub variance: f64,
    pub sd: f64,
    pub z_alpha: f64,
    pub z_power: f64,
    /// Normal-approximation sample size; null when `delta_nmb_usd <= 0` or
    /// when it exceeds `MAX_COUNT`.
    pub sample_size: Option<usize>,
    pub assumptions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McnemarTablePlan {
    /// `calculated` for a binary endpoint, `not_applicable` for a continuous
    /// endpoint (exact McNemar is a paired binary test).
    pub status: String,
    pub max_discordant: usize,
    pub direction_probability: f64,
    pub rows: Vec<McnemarTableRow>,
    /// Smallest `m` whose conditional power reaches `power`; null when the
    /// table ends first or the endpoint is not binary.
    pub required_discordant_for_power: Option<usize>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct McnemarTableRow {
    /// Discordant pair count `m = b + c`.
    pub m: usize,
    /// `2^(1-m)` capped at `1`: exact two-sided p-value when all discordant
    /// pairs point the same way.
    pub exact_p_all_same: f64,
    /// Smallest `B = max(b, c)` that rejects at this `m`; null when the exact
    /// test cannot reach `p < alpha`.
    pub reject_threshold: Option<usize>,
    /// Conditional power at `direction_probability`; null when there is no
    /// rejection threshold.
    pub conditional_power: Option<f64>,
    /// Minimal pass-rate difference (percentage points) that reaches the
    /// request's `power` at this `m`; null at `discordance = 0` or when no
    /// effect can reach it.
    pub min_detectable_delta_pp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZeroEventPlan {
    pub table_sizes: Vec<usize>,
    pub one_sided_upper_bounds: Vec<ZeroEventBound>,
    pub two_sided_upper_bounds: Vec<ZeroEventBound>,
    pub anchor_n: usize,
    /// Bound at the plan's `anchor_n`; null when `anchor_n = 0`.
    pub anchor_one_sided_upper: Option<f64>,
    pub anchor_two_sided_upper: Option<f64>,
    pub required_n_for_margin: RequiredSampleSize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ZeroEventBound {
    pub n: usize,
    pub upper: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RequiredSampleSize {
    pub margin_pp: f64,
    pub one_sided: usize,
    pub two_sided: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McnemarPlan {
    /// `calculated` for a binary endpoint, `not_applicable` otherwise.
    pub status: String,
    /// Smallest all-same-direction discordant `m` with exact two-sided
    /// `p < alpha`; null when the endpoint is not binary, because exact
    /// McNemar is a paired binary test.
    pub min_discordant: Option<usize>,
    pub min_discordant_p: Option<f64>,
    pub gate_n: usize,
    pub discordance: f64,
    pub delta_pp: f64,
    pub expected_discordant: f64,
    pub assumed_discordant: usize,
    pub assumed_direction_probability: Option<f64>,
    /// Smallest `B = max(b, c)` that rejects at this `m`; null when the exact
    /// two-sided test cannot reach `p < alpha` at this `m`.
    pub reject_threshold: Option<usize>,
    /// Conditional power at `assumed_discordant`; null when not applicable.
    pub conditional_power: Option<f64>,
    pub target_power: f64,
    pub underpowered: Option<bool>,
    /// Minimal pass-rate difference (percentage points) that reaches
    /// `target_power` at this `m`; null when no effect can reach it.
    pub min_detectable_delta_pp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TostPlan {
    /// `calculated`, `insufficient` or `not_applicable_binary`.
    pub status: String,
    pub method: String,
    pub margin_pp: f64,
    pub sigma_d: Option<f64>,
    pub z_alpha: f64,
    pub z_power_tost: f64,
    pub z_power_non_inferiority: f64,
    pub tost_sample_size: Option<usize>,
    pub non_inferiority_sample_size: Option<usize>,
    pub missing_fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolmPlan {
    /// `calculated` for binary edges with exact McNemar, `alpha_only` when the
    /// endpoint is continuous (only `alpha/k` is reported), `n/a` when there
    /// are no transfer edges.
    pub status: String,
    pub transfer_edges: usize,
    /// `exact_mcnemar` for binary edges, `preregistered_test` for continuous
    /// edges where the p-value source must be preregistered; null when `n/a`.
    pub p_value_method: Option<String>,
    pub alpha: f64,
    pub alpha_per_test: Option<f64>,
    /// Exact McNemar all-same-direction `m`; null for continuous endpoints.
    pub min_discordant: Option<usize>,
    pub min_discordant_p: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CeilingPlan {
    pub platform: String,
    pub sealed_enforcement: String,
    /// Upper bound on the claim grade from `platform`, `sealed_enforcement`,
    /// whether any transfer edge is planned, and whether `anchor_n` can put the
    /// zero-event one-sided upper bound inside `margin_pp`. It is not an
    /// effective grade and not a certification: every condition in
    /// `required_before_c2`/`required_before_c3` still applies.
    /// `C1` + `mechanism_only` on m2a; `C1` + `direction_only` on m2x when the
    /// anchor sample cannot support the margin; `C2`/`C3` otherwise.
    pub max_claim_grade: Option<String>,
    /// `mechanism_only` on m2a; `direction_only` on m2x when the anchor sample
    /// cannot support the margin; otherwise null.
    pub claim_scope: Option<String>,
    pub sealed_blocks_c3: bool,
    /// Always false: this command never certifies a grade.
    pub calculator_certifies: bool,
    pub required_before_c2: Vec<String>,
    pub required_before_c3: Vec<String>,
}

/// Typed `--res1-plan` failures. Every one maps to exit code 1: the request
/// could not be read or understood, so the command makes no planning claim.
#[derive(Debug)]
pub enum PlanError {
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
    InvalidRequest {
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse { path, source } => {
                write!(
                    formatter,
                    "{}: invalid JSON plan request: {source}",
                    path.display()
                )
            }
            Self::MissingSchemaVersion { path } => write!(
                formatter,
                "{}: plan request has no string schema_version",
                path.display()
            ),
            Self::UnsupportedSchema { path, found } => write!(
                formatter,
                "{}: unsupported plan request schema {found}; expected {REQUEST_SCHEMA} (or legacy {LEGACY_REQUEST_SCHEMA})",
                path.display()
            ),
            Self::InvalidRequest { path, message } => {
                write!(
                    formatter,
                    "{}: invalid plan request: {message}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for PlanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::MissingSchemaVersion { .. }
            | Self::UnsupportedSchema { .. }
            | Self::InvalidRequest { .. } => None,
        }
    }
}

/// Read and evaluate one local JSON plan request. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidRequest` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn plan_path(path: &Path) -> Result<PlanReport, PlanError> {
    let bytes = fs::read(path).map_err(|source| PlanError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| PlanError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return Err(invalid(
            path,
            format!(
                "{}: {}",
                duplicate.pointer,
                duplicate_key_message(&duplicate.key)
            ),
        ));
    }
    plan_value_with_path(path, &path.display().to_string(), &value)
}

/// Evaluate an already-parsed plan request. `source` is only echoed into the
/// output. This is the entry point used by tests.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is a `plan_path`/CLI
/// guarantee and does not apply here.
pub fn plan_value(source: &str, value: &Value) -> Result<PlanReport, PlanError> {
    plan_value_with_path(Path::new(source), source, value)
}

fn plan_value_with_path(path: &Path, source: &str, value: &Value) -> Result<PlanReport, PlanError> {
    let request = parse_request(path, value)?;
    let results = compute_results(&request);
    Ok(PlanReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        request_digest: request_digest(&request),
        results,
        caveats: caveats(),
    })
}

fn parse_request(path: &Path, value: &Value) -> Result<PlanRequest, PlanError> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(path, "request must be a JSON object"))?;
    let schema = object
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| PlanError::MissingSchemaVersion {
            path: path.to_path_buf(),
        })?;
    if schema != REQUEST_SCHEMA && schema != LEGACY_REQUEST_SCHEMA {
        return Err(PlanError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: schema.to_string(),
        });
    }

    let endpoint = parse_endpoint(path, required_str(path, object, "endpoint")?)?;
    let alpha = optional_f64(path, object, "alpha")?.unwrap_or(DEFAULT_ALPHA);
    let power = optional_f64(path, object, "power")?.unwrap_or(DEFAULT_POWER);
    let margin_pp = required_f64(path, object, "margin_pp")?;
    let discordance = required_f64(path, object, "discordance")?;
    let delta_pp = required_f64(path, object, "delta_pp")?;
    let sigma_d = optional_f64(path, object, "sigma_d")?;
    let transfer_edges = required_usize(path, object, "transfer_edges")?;
    let gate_n = required_usize(path, object, "gate_n")?;
    let anchor_n = required_usize(path, object, "anchor_n")?;
    let sealed_enforcement = parse_sealed(path, required_str(path, object, "sealed_enforcement")?)?;
    let platform = parse_platform(path, required_str(path, object, "platform")?)?;

    if !(alpha > 0.0 && alpha < 1.0) {
        return Err(invalid(
            path,
            format!("alpha must be in (0, 1), got {alpha}"),
        ));
    }
    if !(power > 0.0 && power < 1.0) {
        return Err(invalid(
            path,
            format!("power must be in (0, 1), got {power}"),
        ));
    }
    // `normal_quantile` needs its argument strictly inside (0, 1). Very small
    // alpha or very large power makes `1 - alpha` or `1 - (1-power)/2` round
    // to exactly 1.0 in f64, which would otherwise reach a non-finite branch.
    // Reject those inputs as typed errors instead of panicking or emitting NaN.
    if 1.0 - alpha >= 1.0 {
        return Err(invalid(
            path,
            format!(
                "alpha={alpha} is too small for f64 normal quantiles: 1 - alpha rounds to 1.0; use alpha >= 1e-15"
            ),
        ));
    }
    if 1.0 - (1.0 - power) / 2.0 >= 1.0 {
        return Err(invalid(
            path,
            format!(
                "power={power} is too close to 1 for f64 normal quantiles: 1 - (1 - power)/2 rounds to 1.0; use power <= 1 - 1e-15"
            ),
        ));
    }
    if !(margin_pp > 0.0 && margin_pp < 100.0) {
        return Err(invalid(
            path,
            format!("margin_pp must be in (0, 100) percentage points, got {margin_pp}"),
        ));
    }
    if !(0.0..=1.0).contains(&discordance) {
        return Err(invalid(
            path,
            format!("discordance must be in [0, 1], got {discordance}"),
        ));
    }
    if !(-100.0..=100.0).contains(&delta_pp) {
        return Err(invalid(
            path,
            format!("delta_pp must be in [-100, 100] percentage points, got {delta_pp}"),
        ));
    }
    if let Some(sigma_d) = sigma_d
        && !(sigma_d > 0.0 && sigma_d <= 1.0 && sigma_d.is_finite())
    {
        return Err(invalid(
            path,
            format!("sigma_d must be a finite proportion in (0, 1], got {sigma_d}"),
        ));
    }
    if transfer_edges > MAX_COUNT {
        return Err(invalid(
            path,
            format!("transfer_edges must be at most {MAX_COUNT}, got {transfer_edges}"),
        ));
    }
    if gate_n == 0 || gate_n > MAX_COUNT {
        return Err(invalid(
            path,
            format!("gate_n must be in [1, {MAX_COUNT}], got {gate_n}"),
        ));
    }
    if anchor_n > MAX_COUNT {
        return Err(invalid(
            path,
            format!("anchor_n must be at most {MAX_COUNT}, got {anchor_n}"),
        ));
    }
    if endpoint == Endpoint::Binary && delta_pp.abs() > discordance * 100.0 + 1e-9 {
        return Err(invalid(
            path,
            format!(
                "binary endpoint requires |delta_pp| <= 100 * discordance; got delta_pp={delta_pp} and discordance={discordance}, which is impossible for paired binary outcomes"
            ),
        ));
    }

    let audit = parse_audit(path, object)?;
    let nmb = parse_nmb(path, object)?;
    let mcnemar_table = parse_mcnemar_table(path, object)?;

    Ok(PlanRequest {
        schema_version: schema.to_string(),
        endpoint,
        alpha,
        power,
        margin_pp,
        discordance,
        delta_pp,
        sigma_d,
        transfer_edges,
        gate_n,
        anchor_n,
        sealed_enforcement,
        platform,
        audit,
        nmb,
        mcnemar_table,
    })
}

fn parse_endpoint(path: &Path, raw: String) -> Result<Endpoint, PlanError> {
    match raw.as_str() {
        "binary" => Ok(Endpoint::Binary),
        "continuous" => Ok(Endpoint::Continuous),
        other => Err(invalid(
            path,
            format!("unknown endpoint `{other}`; expected binary or continuous"),
        )),
    }
}

fn parse_sealed(path: &Path, raw: String) -> Result<SealedEnforcement, PlanError> {
    match raw.as_str() {
        "convention" => Ok(SealedEnforcement::Convention),
        "partial" => Ok(SealedEnforcement::Partial),
        "verified" => Ok(SealedEnforcement::Verified),
        other => Err(invalid(
            path,
            format!(
                "unknown sealed_enforcement `{other}`; expected convention, partial or verified"
            ),
        )),
    }
}

fn parse_platform(path: &Path, raw: String) -> Result<Platform, PlanError> {
    match raw.as_str() {
        "m2a" => Ok(Platform::M2a),
        "m2x" => Ok(Platform::M2x),
        other => Err(invalid(
            path,
            format!("unknown platform `{other}`; expected m2a or m2x"),
        )),
    }
}

/// Optional nested object. `null` and an absent field both mean "section not
/// provided"; any other non-object value is a typed error.
fn optional_object<'a>(
    path: &Path,
    object: &'a Map<String, Value>,
    key: &str,
) -> Result<Option<&'a Map<String, Value>>, PlanError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(Value::Object(inner)) => Ok(Some(inner)),
        Some(_) => Err(invalid(
            path,
            format!("field `{key}` must be a JSON object"),
        )),
    }
}

fn optional_usize(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<usize>, PlanError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(value) => {
            let raw = value.as_u64().ok_or_else(|| {
                invalid(
                    path,
                    format!("field `{key}` must be a non-negative integer"),
                )
            })?;
            usize::try_from(raw)
                .map(Some)
                .map_err(|_| invalid(path, format!("field `{key}` is too large: {raw}")))
        }
    }
}

/// Prefix a section-level parse error with its section name, so nested fields
/// read as `audit.sample_n` rather than an unqualified top-level field.
fn section_error(error: PlanError, section: &str) -> PlanError {
    match error {
        PlanError::InvalidRequest { path, message } => PlanError::InvalidRequest {
            path,
            message: format!("{section}: {message}"),
        },
        other => other,
    }
}

fn parse_audit(
    path: &Path,
    object: &Map<String, Value>,
) -> Result<Option<AuditRequest>, PlanError> {
    let Some(audit) = optional_object(path, object, "audit")? else {
        return Ok(None);
    };
    let population_n = required_usize(path, audit, "population_n")
        .map_err(|error| section_error(error, "audit"))?;
    let sample_n =
        required_usize(path, audit, "sample_n").map_err(|error| section_error(error, "audit"))?;
    let tolerable_rate_pp = required_f64(path, audit, "tolerable_rate_pp")
        .map_err(|error| section_error(error, "audit"))?;

    if population_n == 0 || population_n > MAX_COUNT {
        return Err(invalid(
            path,
            format!("audit: population_n must be in [1, {MAX_COUNT}], got {population_n}"),
        ));
    }
    if sample_n == 0 || sample_n > population_n {
        return Err(invalid(
            path,
            format!("audit: sample_n must be in [1, population_n={population_n}], got {sample_n}"),
        ));
    }
    if !(tolerable_rate_pp > 0.0 && tolerable_rate_pp < 100.0 && tolerable_rate_pp.is_finite()) {
        return Err(invalid(
            path,
            format!(
                "audit: tolerable_rate_pp must be a finite percentage in (0, 100), got {tolerable_rate_pp}"
            ),
        ));
    }
    Ok(Some(AuditRequest {
        population_n,
        sample_n,
        tolerable_rate_pp,
    }))
}

fn parse_nmb(path: &Path, object: &Map<String, Value>) -> Result<Option<NmbRequest>, PlanError> {
    let Some(nmb) = optional_object(path, object, "nmb")? else {
        return Ok(None);
    };
    let lambda_usd_per_success = required_f64(path, nmb, "lambda_usd_per_success")
        .map_err(|error| section_error(error, "nmb"))?;
    let delta_effect =
        required_f64(path, nmb, "delta_effect").map_err(|error| section_error(error, "nmb"))?;
    let delta_cost_usd =
        required_f64(path, nmb, "delta_cost_usd").map_err(|error| section_error(error, "nmb"))?;
    let sigma_effect =
        required_f64(path, nmb, "sigma_effect").map_err(|error| section_error(error, "nmb"))?;
    let sigma_cost_usd =
        required_f64(path, nmb, "sigma_cost_usd").map_err(|error| section_error(error, "nmb"))?;
    let rho = required_f64(path, nmb, "rho").map_err(|error| section_error(error, "nmb"))?;

    if !(lambda_usd_per_success.is_finite() && lambda_usd_per_success > 0.0) {
        return Err(invalid(
            path,
            format!(
                "nmb: lambda_usd_per_success must be a finite number > 0, got {lambda_usd_per_success}"
            ),
        ));
    }
    if !(delta_effect.is_finite() && (-1.0..=1.0).contains(&delta_effect)) {
        return Err(invalid(
            path,
            format!("nmb: delta_effect must be a finite proportion in [-1, 1], got {delta_effect}"),
        ));
    }
    if !(sigma_effect.is_finite() && (0.0..=1.0).contains(&sigma_effect)) {
        return Err(invalid(
            path,
            format!("nmb: sigma_effect must be a finite proportion in [0, 1], got {sigma_effect}"),
        ));
    }
    if !(sigma_cost_usd.is_finite() && sigma_cost_usd >= 0.0) {
        return Err(invalid(
            path,
            format!("nmb: sigma_cost_usd must be a finite number >= 0, got {sigma_cost_usd}"),
        ));
    }
    if !(rho.is_finite() && (-1.0..=1.0).contains(&rho)) {
        return Err(invalid(
            path,
            format!("nmb: rho must be a finite correlation in [-1, 1], got {rho}"),
        ));
    }

    let request = NmbRequest {
        lambda_usd_per_success,
        delta_effect,
        delta_cost_usd,
        sigma_effect,
        sigma_cost_usd,
        rho,
    };
    let variance = nmb_variance(&request);
    // The factored variance form is non-negative for `|rho| <= 1`; only
    // overflow (including `0 * infinity`) can make it non-finite.
    if !variance.is_finite() {
        return Err(invalid(
            path,
            format!("nmb: variance is not finite ({variance}); the inputs are too large"),
        ));
    }
    Ok(Some(request))
}

fn parse_mcnemar_table(
    path: &Path,
    object: &Map<String, Value>,
) -> Result<Option<McnemarTableRequest>, PlanError> {
    let Some(table) = optional_object(path, object, "mcnemar_table")? else {
        return Ok(None);
    };
    let max_discordant = optional_usize(path, table, "max_discordant")
        .map_err(|error| section_error(error, "mcnemar_table"))?
        .unwrap_or(DEFAULT_MAX_DISCORDANT);
    let direction_probability = optional_f64(path, table, "direction_probability")
        .map_err(|error| section_error(error, "mcnemar_table"))?
        .unwrap_or(DEFAULT_DIRECTION_PROBABILITY);

    if max_discordant == 0 || max_discordant > MAX_DISCORDANT_TABLE {
        return Err(invalid(
            path,
            format!(
                "mcnemar_table: max_discordant must be in [1, {MAX_DISCORDANT_TABLE}], got {max_discordant}"
            ),
        ));
    }
    if !(direction_probability > 0.5
        && direction_probability <= 1.0
        && direction_probability.is_finite())
    {
        return Err(invalid(
            path,
            format!(
                "mcnemar_table: direction_probability must be a finite value in (0.5, 1], got {direction_probability}"
            ),
        ));
    }
    Ok(Some(McnemarTableRequest {
        max_discordant,
        direction_probability,
    }))
}

/// Variance of `delta_nmb = lambda * delta_effect - delta_cost_usd` under the
/// given effect/cost SDs and their correlation.
///
/// This is the covariance identity in its non-negative factored form
/// `(sigma_cost - rho * lambda * sigma_effect)^2 + (1 - rho^2) *
/// (lambda * sigma_effect)^2`. The algebraically equal textbook form
/// `sigma_cost^2 + lambda^2 * sigma_effect^2 - 2 * rho * lambda * sigma_cost *
/// sigma_effect` subtracts
/// terms of order `lambda^2 * sigma_effect^2`, which cancels catastrophically
/// when the true variance is near zero (for example `rho = 1` with
/// `sigma_cost = lambda * sigma_effect`) and can round negative for valid
/// inputs. Both factors of the factored form are non-negative for
/// `|rho| <= 1`, so the result is non-negative up to overflow.
fn nmb_variance(nmb: &NmbRequest) -> f64 {
    let scaled_effect_sd = nmb.lambda_usd_per_success * nmb.sigma_effect;
    let residual = nmb.sigma_cost_usd - nmb.rho * scaled_effect_sd;
    residual.powi(2) + (1.0 - nmb.rho.powi(2)) * scaled_effect_sd.powi(2)
}

fn invalid(path: &Path, message: impl Into<String>) -> PlanError {
    PlanError::InvalidRequest {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

fn required_str(path: &Path, object: &Map<String, Value>, key: &str) -> Result<String, PlanError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| invalid(path, format!("missing string field `{key}`")))
}

fn required_f64(path: &Path, object: &Map<String, Value>, key: &str) -> Result<f64, PlanError> {
    match object.get(key) {
        Some(value) => value
            .as_f64()
            .ok_or_else(|| invalid(path, format!("field `{key}` must be a number"))),
        None => Err(invalid(path, format!("missing number field `{key}`"))),
    }
}

fn optional_f64(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<f64>, PlanError> {
    match object.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(value) => value
            .as_f64()
            .map(Some)
            .ok_or_else(|| invalid(path, format!("field `{key}` must be a number"))),
    }
}

fn required_usize(path: &Path, object: &Map<String, Value>, key: &str) -> Result<usize, PlanError> {
    let raw = object
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid(path, format!("missing non-negative integer field `{key}`")))?;
    usize::try_from(raw).map_err(|_| invalid(path, format!("field `{key}` is too large: {raw}")))
}

fn request_digest(request: &PlanRequest) -> String {
    let bytes = serde_json::to_vec(request).expect("plan request is serializable");
    let digest = Sha256::digest(&bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn compute_results(request: &PlanRequest) -> PlanResults {
    let zero_event = zero_event_plan(request);
    let mcnemar = mcnemar_plan(request);
    let tost = tost_plan(request);
    let holm = holm_plan(request);
    let ceiling = ceiling_plan(request);
    let audit = audit_plan(request);
    let nmb = nmb_plan(request);
    let mcnemar_table = mcnemar_table_plan(request);
    let mut warnings = Vec::new();
    let confidence = 100.0 * (1.0 - request.alpha);

    if request.anchor_n == 0 {
        warnings.push(
            "anchor_n=0: no anchor measurement is planned; C2 cannot use an anchor and only direction-only evidence is possible."
                .to_string(),
        );
    } else {
        if request.anchor_n < 5 {
            warnings.push(format!(
                "anchor_n={} is below 5: the anchor set is a tripwire/direction-only, not retention or non-inferiority evidence.",
                request.anchor_n
            ));
        }
        if request.anchor_n < zero_event.required_n_for_margin.one_sided {
            warnings.push(format!(
                "anchor_n={} is below the one-sided {:.0}% zero-event requirement {} for margin {}pp; the one-sided upper bound at this n is {:.2}%, so a non-inferiority wording is not supported and design §5.2 caps this plan at C1/direction-only (C2 is not established).",
                request.anchor_n,
                confidence,
                zero_event.required_n_for_margin.one_sided,
                request.margin_pp,
                zero_event.anchor_one_sided_upper.unwrap_or(1.0) * 100.0
            ));
            if (5..=9).contains(&request.anchor_n) {
                warnings.push(format!(
                    "anchor_n={} with margin {}pp is the 5–9 anchor case where RES-0 decision 2 (allows 5–9 anchors for C2) and RES-1 design §5.2 (requires the zero-event upper bound inside the margin) conflict. The owner must sign A (expand C2 anchors to {} one-sided / {} two-sided), B (C2 point-estimate tripwire with non-inferiority wording forbidden), or C (a new C2-underpowered grade with forbidden wording); this calculator does not choose.",
                    request.anchor_n,
                    request.margin_pp,
                    zero_event.required_n_for_margin.one_sided,
                    zero_event.required_n_for_margin.two_sided
                ));
            }
        }
        if request.anchor_n < zero_event.required_n_for_margin.two_sided {
            warnings.push(format!(
                "anchor_n={} is below the two-sided {:.0}% zero-event requirement {} for margin {}pp; the two-sided upper bound at this n is {:.2}%, so a two-sided {:.0}% non-inferiority wording is not supported even when the one-sided {:.0}% bound passes.",
                request.anchor_n,
                confidence,
                zero_event.required_n_for_margin.two_sided,
                request.margin_pp,
                zero_event.anchor_two_sided_upper.unwrap_or(1.0) * 100.0,
                confidence,
                confidence
            ));
        }
    }

    if request.endpoint == Endpoint::Binary {
        if request.discordance > 0.0
            && (request.delta_pp.abs() - 100.0 * request.discordance).abs() <= 1e-9
        {
            warnings.push(format!(
                "delta_pp={:+.2}pp equals the boundary 100 * discordance = {:.2}pp: it requires every discordant pair to point the same way (pi={:.1}), so conditional power 1.0 is a degenerate best case, not a feasibility claim. Preregister a realistic discordance/pi or read this as an upper bound.",
                request.delta_pp,
                100.0 * request.discordance,
                mcnemar.assumed_direction_probability.unwrap_or(0.5)
            ));
        }
        if mcnemar.underpowered == Some(true) {
            warnings.push(format!(
                "exact McNemar is underpowered at the expected discordant count m={} (conditional power {:.4} < target {:.2}); treat the result as direction-only and preregister more discordant pairs.",
                mcnemar.assumed_discordant,
                mcnemar.conditional_power.unwrap_or(0.0),
                request.power
            ));
        }
        if mcnemar.reject_threshold.is_none() {
            warnings.push(format!(
                "with m={} discordant pairs the exact two-sided McNemar test cannot reach p < alpha={}; a p-value cannot establish the effect at this size.",
                mcnemar.assumed_discordant, request.alpha
            ));
        }
    } else if tost.status == "insufficient" {
        if tost.missing_fields.iter().any(|field| field == "sigma_d") {
            warnings.push(
                "endpoint=continuous without sigma_d: TOST and one-sided non-inferiority sample sizes are insufficient, not guessed; supply a pilot paired SD."
                    .to_string(),
            );
        } else {
            warnings.push(
                "TOST/non-inferiority sample size exceeds the planning cap (MAX_COUNT); the margin is too small or sigma_d too large for this calculator. Treat the plan as insufficient rather than using a saturated sample size."
                    .to_string(),
            );
        }
    } else {
        warnings.push(
            "normal-approx TOST/non-inferiority ignores the t correction; for n < 30 use t quantiles or acknowledge the approximation, and treat these n as planning values."
                .to_string(),
        );
    }

    if request.sealed_enforcement != SealedEnforcement::Verified {
        warnings.push(format!(
            "sealed_enforcement={} blocks C3: convention is a leak check only and partial cannot support C3; verified is necessary but not sufficient. A C2 claim that relies on a sealed anchor also needs an owner-signed exposure exception (partial), and convention cannot certify a sealed anchor; this calculator does not certify it.",
            request.sealed_enforcement.as_str()
        ));
    }
    match request.platform {
        Platform::M2a => warnings.push(
            "platform=m2a: the local default ceiling is C1/mechanism_only; C2 requires M2x verified VQ-G5/G6, VI2a and research-scale n."
                .to_string(),
        ),
        Platform::M2x => warnings.push(
            "platform=m2x still requires VQ ADMITTED (verified G5/G6), VI2a, same_source=false, an independent verifier receipt, a frozen measured anchor without a margin breach, a matched budget and verification_budget coverage; this calculator does not certify them."
                .to_string(),
        ),
    }

    // Optional-section warnings are appended after the existing ones so the
    // base plan keeps its established warning text and order.
    if let Some(audit) = &audit {
        if let Some(discovery) = audit.discovery_sample_n
            && audit.sample_n < discovery
        {
            warnings.push(format!(
                "audit sample_n={} is below discovery_sample_n={} for tolerable_rate_pp={}pp at alpha={}: the zero-defect upper rate at this sample is {:.2}%, which is not strictly below the tolerable rate, so the planned sample cannot yet establish a bound strictly below it.",
                audit.sample_n,
                discovery,
                audit.tolerable_rate_pp,
                request.alpha,
                audit.upper_rate_pp
            ));
        }
        if !audit.meets_tolerable {
            warnings.push(format!(
                "audit sample_n={} does not meet tolerable_rate_pp={}pp: the exact zero-defect upper rate is {:.2}% (upper_defects={} of population_n={}). Expand the sample or relax the tolerable rate; a zero-defect result does not certify the tolerable rate at this size.",
                audit.sample_n,
                audit.tolerable_rate_pp,
                audit.upper_rate_pp,
                audit.upper_defects,
                audit.population_n
            ));
        }
    }
    if let Some(nmb) = &nmb {
        if nmb.delta_nmb_usd <= 0.0 {
            warnings.push(format!(
                "nmb delta_nmb_usd={:.2} <= 0: the expected net monetary benefit is not positive, so no sample size can make it positive; revisit lambda_usd_per_success, delta_effect or delta_cost_usd instead of powering the study.",
                nmb.delta_nmb_usd
            ));
        }
        if nmb.status == "insufficient" {
            warnings.push(
                "nmb sample size exceeds the planning cap (MAX_COUNT): the delta is too small or the variance too large for this calculator. Treat the plan as insufficient rather than using a saturated sample size."
                    .to_string(),
            );
        }
    }
    if let Some(table) = &mcnemar_table {
        if table.status == "not_applicable" {
            warnings.push(
                "mcnemar_table is not applicable to a continuous endpoint: exact McNemar is a paired binary test, so no power rows are computed."
                    .to_string(),
            );
        } else if table.required_discordant_for_power.is_none() {
            warnings.push(format!(
                "mcnemar_table reaches the target power {} at no discordant count up to max_discordant={} with direction_probability={}; the table ends before the planned power is reachable.",
                request.power, table.max_discordant, table.direction_probability
            ));
        }
    }

    PlanResults {
        endpoint: request.endpoint.as_str().to_string(),
        alpha: request.alpha,
        power: request.power,
        margin_pp: request.margin_pp,
        zero_event,
        mcnemar,
        tost,
        holm,
        ceiling,
        warnings,
        audit,
        nmb,
        mcnemar_table,
    }
}

fn zero_event_plan(request: &PlanRequest) -> ZeroEventPlan {
    let one_sided_upper_bounds = ZERO_EVENT_SIZES
        .iter()
        .map(|&n| ZeroEventBound {
            n,
            upper: zero_event_upper_bound(n, request.alpha),
        })
        .collect();
    let two_sided_upper_bounds = ZERO_EVENT_SIZES
        .iter()
        .map(|&n| ZeroEventBound {
            n,
            upper: zero_event_upper_bound(n, request.alpha / 2.0),
        })
        .collect();
    let margin = request.margin_pp / 100.0;
    ZeroEventPlan {
        table_sizes: ZERO_EVENT_SIZES.to_vec(),
        one_sided_upper_bounds,
        two_sided_upper_bounds,
        anchor_n: request.anchor_n,
        anchor_one_sided_upper: (request.anchor_n > 0)
            .then(|| zero_event_upper_bound(request.anchor_n, request.alpha)),
        anchor_two_sided_upper: (request.anchor_n > 0)
            .then(|| zero_event_upper_bound(request.anchor_n, request.alpha / 2.0)),
        required_n_for_margin: RequiredSampleSize {
            margin_pp: request.margin_pp,
            one_sided: required_n_for_zero_event(margin, request.alpha),
            two_sided: required_n_for_zero_event(margin, request.alpha / 2.0),
        },
    }
}

fn mcnemar_plan(request: &PlanRequest) -> McnemarPlan {
    let mut plan = McnemarPlan {
        status: "not_applicable".to_string(),
        min_discordant: None,
        min_discordant_p: None,
        gate_n: request.gate_n,
        discordance: request.discordance,
        delta_pp: request.delta_pp,
        expected_discordant: 0.0,
        assumed_discordant: 0,
        assumed_direction_probability: None,
        reject_threshold: None,
        conditional_power: None,
        target_power: request.power,
        underpowered: None,
        min_detectable_delta_pp: None,
    };
    if request.endpoint != Endpoint::Binary {
        return plan;
    }
    plan.status = "calculated".to_string();
    let (min_discordant, min_discordant_p) = mcnemar_min_discordant(request.alpha);
    plan.min_discordant = Some(min_discordant);
    plan.min_discordant_p = Some(min_discordant_p);
    let expected_discordant = request.gate_n as f64 * request.discordance;
    let assumed_discordant = expected_discordant.round() as usize;
    let direction_probability = if request.discordance > 0.0 {
        (0.5 + request.delta_pp / (200.0 * request.discordance)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let threshold = mcnemar_reject_threshold(assumed_discordant, request.alpha);
    let conditional_power = threshold
        .map(|threshold| {
            mcnemar_power_at_threshold(assumed_discordant, direction_probability, threshold)
        })
        .unwrap_or(0.0);
    plan.expected_discordant = expected_discordant;
    plan.assumed_discordant = assumed_discordant;
    plan.assumed_direction_probability = Some(direction_probability);
    plan.reject_threshold = threshold;
    plan.conditional_power = Some(conditional_power);
    plan.underpowered = Some(conditional_power < request.power);
    plan.min_detectable_delta_pp = binary_mde_pp(
        assumed_discordant,
        request.alpha,
        request.power,
        request.discordance,
    );
    plan
}

fn audit_plan(request: &PlanRequest) -> Option<AuditPlan> {
    let input = request.audit.as_ref()?;
    let upper_defects = audit_upper_defects(input.population_n, input.sample_n, request.alpha);
    let upper_rate_pp = 100.0 * upper_defects as f64 / input.population_n as f64;
    let discovery_sample_n =
        audit_discovery_sample_n(input.population_n, request.alpha, input.tolerable_rate_pp);
    Some(AuditPlan {
        status: "calculated".to_string(),
        population_n: input.population_n,
        sample_n: input.sample_n,
        coverage: input.sample_n as f64 / input.population_n as f64,
        observed_defects: 0,
        upper_defects,
        upper_rate_pp,
        tolerable_rate_pp: input.tolerable_rate_pp,
        meets_tolerable: upper_rate_pp <= input.tolerable_rate_pp,
        discovery_sample_n,
        full_coverage_required: input.sample_n < input.population_n,
        zero_upper_reached: upper_defects == 0,
        table: audit_table_rows(input.population_n, request.alpha),
        assumptions: audit_assumptions(request.alpha),
    })
}

fn nmb_plan(request: &PlanRequest) -> Option<NmbPlan> {
    let input = request.nmb.as_ref()?;
    let delta_nmb_usd = input.lambda_usd_per_success * input.delta_effect - input.delta_cost_usd;
    // `nmb_variance` is non-negative for the validated inputs and
    // `parse_nmb` rejects non-finite values, so no clamp is needed here.
    let variance = nmb_variance(input);
    let z_alpha = normal_quantile(1.0 - request.alpha / 2.0);
    let z_power = normal_quantile(request.power);
    let mut plan = NmbPlan {
        status: "not_positive".to_string(),
        lambda_usd_per_success: input.lambda_usd_per_success,
        delta_effect: input.delta_effect,
        delta_cost_usd: input.delta_cost_usd,
        delta_nmb_usd,
        variance,
        sd: variance.sqrt(),
        z_alpha,
        z_power,
        sample_size: None,
        assumptions: nmb_assumptions(),
    };
    if delta_nmb_usd <= 0.0 {
        return Some(plan);
    }
    let sample_size =
        planning_sample_size((z_alpha + z_power).powi(2) * variance / delta_nmb_usd.powi(2));
    plan.status = if sample_size.is_some() {
        "calculated".to_string()
    } else {
        "insufficient".to_string()
    };
    plan.sample_size = sample_size;
    Some(plan)
}

fn mcnemar_table_plan(request: &PlanRequest) -> Option<McnemarTablePlan> {
    let input = request.mcnemar_table.as_ref()?;
    if request.endpoint != Endpoint::Binary {
        return Some(McnemarTablePlan {
            status: "not_applicable".to_string(),
            max_discordant: input.max_discordant,
            direction_probability: input.direction_probability,
            rows: Vec::new(),
            required_discordant_for_power: None,
        });
    }
    let mut rows = Vec::with_capacity(input.max_discordant);
    let mut required_discordant_for_power = None;
    for m in 1..=input.max_discordant {
        let exact_p_all_same = 2.0f64.powf(1.0 - m as f64).min(1.0);
        let reject_threshold = mcnemar_reject_threshold(m, request.alpha);
        let conditional_power = reject_threshold
            .map(|threshold| mcnemar_power_at_threshold(m, input.direction_probability, threshold));
        if required_discordant_for_power.is_none()
            && conditional_power.is_some_and(|power| power >= request.power)
        {
            required_discordant_for_power = Some(m);
        }
        rows.push(McnemarTableRow {
            m,
            exact_p_all_same,
            reject_threshold,
            conditional_power,
            min_detectable_delta_pp: binary_mde_pp(
                m,
                request.alpha,
                request.power,
                request.discordance,
            ),
        });
    }
    Some(McnemarTablePlan {
        status: "calculated".to_string(),
        max_discordant: input.max_discordant,
        direction_probability: input.direction_probability,
        rows,
        required_discordant_for_power,
    })
}

fn audit_table_rows(population_n: usize, alpha: f64) -> Vec<AuditTableRow> {
    let mut sizes: Vec<usize> = AUDIT_TABLE_SIZES
        .iter()
        .copied()
        .filter(|&sample_n| sample_n <= population_n)
        .collect();
    if sizes.last() != Some(&population_n) {
        sizes.push(population_n);
    }
    sizes
        .into_iter()
        .map(|sample_n| {
            let upper_defects = audit_upper_defects(population_n, sample_n, alpha);
            AuditTableRow {
                sample_n,
                upper_defects,
                upper_rate_pp: 100.0 * upper_defects as f64 / population_n as f64,
            }
        })
        .collect()
}

fn audit_assumptions(alpha: f64) -> Vec<String> {
    vec![
        "simple random sampling without replacement from the finite population".to_string(),
        "binary defects: each population item is defective or not defective".to_string(),
        "no stratification: the population is homogeneous for the defect rate".to_string(),
        "zero observed defects in the sample (k = 0)".to_string(),
        format!(
            "one-sided alpha={alpha} from the request; upper_defects is the largest D with P(X = 0) >= alpha"
        ),
    ]
}

fn nmb_assumptions() -> Vec<String> {
    vec![
        "net monetary benefit per successful outcome: delta_nmb = lambda * delta_effect - delta_cost_usd"
            .to_string(),
        "sigma_cost_usd and sigma_effect are SDs and rho is their correlation; effect inputs are proportions, cost inputs are USD"
            .to_string(),
        "normal-approximation sample size with z(1 - alpha/2) and z(power); no t correction"
            .to_string(),
        "planning only: the effect and cost estimates are assumed inputs, not measurements".to_string(),
    ]
}

fn tost_plan(request: &PlanRequest) -> TostPlan {
    let z_alpha = normal_quantile(1.0 - request.alpha);
    let z_power_tost = normal_quantile(1.0 - (1.0 - request.power) / 2.0);
    let z_power_non_inferiority = normal_quantile(request.power);
    let mut plan = TostPlan {
        status: "not_applicable_binary".to_string(),
        method: "normal_approximation".to_string(),
        margin_pp: request.margin_pp,
        sigma_d: request.sigma_d,
        z_alpha,
        z_power_tost,
        z_power_non_inferiority,
        tost_sample_size: None,
        non_inferiority_sample_size: None,
        missing_fields: Vec::new(),
    };
    if request.endpoint != Endpoint::Continuous {
        return plan;
    }
    let Some(sigma_d) = request.sigma_d else {
        plan.status = "insufficient".to_string();
        plan.missing_fields = vec!["sigma_d".to_string()];
        return plan;
    };
    plan.status = "calculated".to_string();
    let margin = request.margin_pp / 100.0;
    let scale = sigma_d * sigma_d / (margin * margin);
    let tost = (z_alpha + z_power_tost).powi(2) * scale;
    let non_inferiority = (z_alpha + z_power_non_inferiority).powi(2) * scale;
    plan.tost_sample_size = planning_sample_size(tost);
    plan.non_inferiority_sample_size = planning_sample_size(non_inferiority);
    if plan.tost_sample_size.is_none() || plan.non_inferiority_sample_size.is_none() {
        plan.status = "insufficient".to_string();
        plan.missing_fields
            .push("sample_size_exceeds_planning_cap".to_string());
    }
    plan
}

/// Convert a normal-approximation sample size to a planning count. Values that
/// are non-finite or exceed `MAX_COUNT` are not silently saturated; callers
/// report them as insufficient planning inputs.
fn planning_sample_size(value: f64) -> Option<usize> {
    if !value.is_finite() || value > MAX_COUNT as f64 {
        return None;
    }
    Some((value.ceil() as usize).max(1))
}

fn holm_plan(request: &PlanRequest) -> HolmPlan {
    if request.transfer_edges == 0 {
        return HolmPlan {
            status: "n/a".to_string(),
            transfer_edges: 0,
            p_value_method: None,
            alpha: request.alpha,
            alpha_per_test: None,
            min_discordant: None,
            min_discordant_p: None,
        };
    }
    let alpha_per_test = request.alpha / request.transfer_edges as f64;
    if request.endpoint != Endpoint::Binary {
        // Exact McNemar is a paired binary test. A continuous transfer edge
        // must take its p-value from the preregistered randomization/bootstrap,
        // so only the family threshold is computable here.
        return HolmPlan {
            status: "alpha_only".to_string(),
            transfer_edges: request.transfer_edges,
            p_value_method: Some("preregistered_test".to_string()),
            alpha: request.alpha,
            alpha_per_test: Some(alpha_per_test),
            min_discordant: None,
            min_discordant_p: None,
        };
    }
    let (min_discordant, min_discordant_p) = mcnemar_min_discordant(alpha_per_test);
    HolmPlan {
        status: "calculated".to_string(),
        transfer_edges: request.transfer_edges,
        p_value_method: Some("exact_mcnemar".to_string()),
        alpha: request.alpha,
        alpha_per_test: Some(alpha_per_test),
        min_discordant: Some(min_discordant),
        min_discordant_p: Some(min_discordant_p),
    }
}

fn ceiling_plan(request: &PlanRequest) -> CeilingPlan {
    let margin = request.margin_pp / 100.0;
    let required_anchor = required_n_for_zero_event(margin, request.alpha);
    let required_anchor_two_sided = required_n_for_zero_event(margin, request.alpha / 2.0);
    let confidence = 100.0 * (1.0 - request.alpha);
    let required_before_c2 = vec![
        "C1 base: gate gain > 0 with the confirmatory main-effect CI excluding 0 and reaching the preregistered MID"
            .to_string(),
        "VQ status ADMITTED with M2x verified G5/G6".to_string(),
        "VI2a independent verification".to_string(),
        "same_source=false".to_string(),
        "independent verifier receipt".to_string(),
        "anchor measured, frozen and at least 5 task-level, non-overlapping, non-same-code cases"
            .to_string(),
        format!(
            "enough anchor cases that the zero-event one-sided {confidence:.0}% upper bound is within the preregistered margin (margin {}pp: {required_anchor} one-sided, {required_anchor_two_sided} two-sided)",
            request.margin_pp
        ),
        "anchor has no regression beyond the preregistered non-inferiority margin".to_string(),
        "budget design match".to_string(),
        "verification_budget covers impact_radius".to_string(),
    ];
    let required_before_c3 = vec![
        "all C2 requirements".to_string(),
        "VI3+ and independent review".to_string(),
        "transfer positive gain reaches the preregistered MDE and its CI excludes 0".to_string(),
        "transfer task families are disjoint from the gate and anchor families".to_string(),
        "sealed_enforcement=verified with access log, allowlist, canary negative and independent attestation"
            .to_string(),
        "every preregistered transfer edge meets its n/MDE and enters the same Holm family".to_string(),
        "shared_change=true and pins verified".to_string(),
        "no security event and worst-case missing within the preregistered missing budget".to_string(),
    ];
    let anchor_supports_margin = request.anchor_n >= 5 && request.anchor_n >= required_anchor;
    let (max_claim_grade, claim_scope) = match request.platform {
        Platform::M2a => (Some("C1".to_string()), Some("mechanism_only".to_string())),
        Platform::M2x if !anchor_supports_margin => {
            // Design §5.2 / evidence S-5: if the anchor sample cannot put the
            // zero-event upper bound inside the margin, C2 does not hold.
            (Some("C1".to_string()), Some("direction_only".to_string()))
        }
        Platform::M2x => match request.sealed_enforcement {
            SealedEnforcement::Verified if request.transfer_edges > 0 => {
                (Some("C3".to_string()), None)
            }
            SealedEnforcement::Verified
            | SealedEnforcement::Convention
            | SealedEnforcement::Partial => (Some("C2".to_string()), None),
        },
    };
    CeilingPlan {
        platform: request.platform.as_str().to_string(),
        sealed_enforcement: request.sealed_enforcement.as_str().to_string(),
        max_claim_grade,
        claim_scope,
        sealed_blocks_c3: request.sealed_enforcement != SealedEnforcement::Verified,
        calculator_certifies: false,
        required_before_c2,
        required_before_c3,
    }
}

fn caveats() -> Vec<String> {
    vec![
        "This calculator only plans. Its output is not a measurement, not a claim, not evidence for a grade, and not an owner signature or approval. It performs no accept/reject decision and must not be cited as RES-1 authority before the owner signs the underlying decisions."
            .to_string(),
        "Formulas: zero-event bounds use the Clopper-Pearson inversion 1 - alpha^(1/n) (one-sided) and 1 - (alpha/2)^(1/n) (two-sided); McNemar is exact conditional binomial; TOST and one-sided non-inferiority use normal approximations; Holm uses alpha/k. Different tests, endpoints or designs invalidate these numbers."
            .to_string(),
        "Zero-event bounds are per-test and are not multiplicity-adjusted. Small n gives wide bounds; a one-sided (1-alpha) bound equals a two-sided (1-2*alpha) bound, not a two-sided (1-alpha) bound. A zero-event result supports only the stated margin, never equivalence beyond it."
            .to_string(),
        "McNemar planning uses conditional power at m = round(gate_n * discordance), not unconditional power. It is a paired binary test: a continuous endpoint reports no exact McNemar m and no Holm McNemar threshold, only alpha/k, because its p-value must come from the preregistered randomization/bootstrap. Unconditional power needs a prior for the discordant rate; exact discrete power is not monotone in m, so each m must be computed separately. For paired binary outcomes delta = psi * (2*pi - 1); |delta_pp| > 100*psi is impossible and rejected, and |delta_pp| = 100*psi is the degenerate all-same-direction boundary (pi = 1 or 0) that must not be read as routine feasibility."
            .to_string(),
        "TOST assumes a true paired difference of 0 and excludes both directions; one-sided non-inferiority excludes one direction and is a different test. Do not use the TOST n for a non-inferiority claim or vice versa. sigma_d must come from a pilot, not from the observed post-hoc SD, and is a proportion-scale SD (0..1), not percentage points: sigma_d=0.5 is an SD of 50pp. The normal approximation does not include a t correction; n < 30 needs t quantiles or explicit acknowledgement."
            .to_string(),
        "Holm: every tested transfer edge, including negative and no-gain edges, belongs to one preregistered family; shared tasks correlate edges and reduce the effective information. For a binary endpoint the reported minimum discordant count uses two-sided exact McNemar p-values; preregistered one-sided directional edges may need one fewer pair. For a continuous endpoint no McNemar minimum is reported; the edge p-value source (pairwise randomization or bootstrap-t) must be preregistered, and a CI excluding 0 is not by itself a Holm p-value."
            .to_string(),
        "Ceiling: m2a is capped at C1/mechanism_only. m2x still requires VQ ADMITTED (verified G5/G6), VI2a, same_source=false, an independent verifier receipt, a frozen measured anchor without a margin breach, a matched budget and verification_budget coverage. If anchor_n cannot put the zero-event one-sided upper bound inside the margin, m2x is capped at C1/direction-only (design §5.2 / S-5); 5–9 anchors at 10pp margin is an open owner A/B/C decision. sealed_enforcement=convention or partial blocks C3, and verified is necessary but not sufficient; a sealed-anchor C2 needs a signed exposure exception (partial), and convention cannot certify it. max_claim_grade is an upper bound, not an effective grade. The calculator never certifies a grade."
            .to_string(),
        "Read this output together with the RES-1 design and the decision-evidence report. It computes the formulas from that report; it does not replace their assumptions, external evidence or owner sign-off."
            .to_string(),
        "Optional sections: audit bounds are exact hypergeometric zero-defect bounds under simple random sampling, binary defects and no stratification; they bound the population defect rate only at the stated alpha and tolerable rate, and only full coverage certifies a defect-free population. nmb is a normal-approximation planning sample size from assumed effect/cost inputs and their correlation; a non-positive delta NMB has no sample size that fixes it. mcnemar_table power is conditional on the requested direction probability, and exact discrete power is not monotone in m; neither table is a measurement or a claim."
            .to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

/// One-sided upper bound for `0` events in `n` trials at level `alpha`.
pub fn zero_event_upper_bound(n: usize, alpha: f64) -> f64 {
    debug_assert!(n > 0);
    debug_assert!(alpha > 0.0 && alpha < 1.0);
    1.0 - alpha.powf(1.0 / n as f64)
}

/// Smallest `n` whose zero-event upper bound is at most `margin`.
pub fn required_n_for_zero_event(margin: f64, alpha: f64) -> usize {
    debug_assert!(margin > 0.0 && margin < 1.0);
    ((alpha.ln()) / ((1.0 - margin).ln())).ceil() as usize
}

/// Natural logarithm of the binomial coefficient `C(a, b)`, summed over
/// `min(b, a - b)` terms with Kahan compensation. `b > a` is log-zero, not a
/// panic.
fn ln_choose(a: usize, b: usize) -> f64 {
    if b > a {
        return f64::NEG_INFINITY;
    }
    let terms = b.min(a - b);
    let mut total = 0.0;
    let mut compensation = 0.0;
    for term in 1..=terms {
        let addend = ((a - terms + term) as f64).ln() - (term as f64).ln();
        let adjusted = addend - compensation;
        let next = total + adjusted;
        compensation = (next - total) - adjusted;
        total = next;
    }
    total
}

/// Exact zero-defect hypergeometric upper bound: the largest population defect
/// count `D` with `P(X = 0) = C(N-D, n) / C(N, n) >= alpha`. `P` is monotone
/// non-increasing in `D`, so a binary search over `0..=N-n` is exact; `D` above
/// `N-n` has probability 0. `D = 0` always passes because `alpha < 1`.
///
/// The comparison happens in log space, where `ln_choose` rounding can land a
/// true tie (`P == alpha`) on either side. The tolerance is proportional to
/// the magnitude of the summed log terms so `P == alpha` always passes, as the
/// documented `>=` contract requires; a probability that misses `alpha` by
/// more than that relative tolerance still fails.
fn audit_upper_defects(population_n: usize, sample_n: usize, alpha: f64) -> usize {
    debug_assert!(population_n > 0);
    debug_assert!(sample_n > 0 && sample_n <= population_n);
    debug_assert!(alpha > 0.0 && alpha < 1.0);
    let ln_alpha = alpha.ln();
    let ln_denominator = ln_choose(population_n, sample_n);
    let tolerance = 1e-12 * ln_denominator.abs().max(1.0);
    let passes = |defects: usize| {
        ln_choose(population_n - defects, sample_n) - ln_denominator - ln_alpha >= -tolerance
    };
    let mut low = 0usize;
    let mut high = population_n - sample_n;
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if passes(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// Smallest sample size whose zero-defect upper rate is strictly below
/// `tolerable_rate_pp`. The rate is non-increasing in the sample size, so a
/// binary search over `1..=population_n` is exact. An exact tie (for example
/// `3/30 = 10.0%` at a 10pp tolerance) is not yet a discovery sample, and the
/// full population always reaches rate 0 for a positive tolerance.
fn audit_discovery_sample_n(
    population_n: usize,
    alpha: f64,
    tolerable_rate_pp: f64,
) -> Option<usize> {
    let meets = |sample_n: usize| {
        let upper_rate_pp =
            100.0 * audit_upper_defects(population_n, sample_n, alpha) as f64 / population_n as f64;
        upper_rate_pp < tolerable_rate_pp
    };
    if !meets(population_n) {
        return None;
    }
    let mut low = 1usize;
    let mut high = population_n;
    while low < high {
        let middle = low + (high - low) / 2;
        if meets(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Some(low)
}

/// Exact two-sided McNemar p-value for `b` and `c` discordant pairs.
pub fn mcnemar_exact_two_sided(b: usize, c: usize) -> f64 {
    let m = b + c;
    if m == 0 {
        return 1.0;
    }
    (2.0 * binomial_upper_tail(m, 0.5, b.max(c))).min(1.0)
}

/// Smallest `m` (all discordant pairs in the same direction) with exact
/// two-sided `p < alpha`, plus that p-value.
pub fn mcnemar_min_discordant(alpha: f64) -> (usize, f64) {
    debug_assert!(alpha > 0.0 && alpha < 1.0);
    let mut m = 1usize;
    loop {
        let p = 2.0f64.powf(1.0 - m as f64);
        if p < alpha {
            return (m, p);
        }
        m += 1;
        if m > MAX_COUNT {
            return (m, p);
        }
    }
}

/// Smallest `B = max(b, c)` that rejects the exact two-sided test at `m`, or
/// `None` when this `m` cannot reach `p < alpha`.
pub fn mcnemar_reject_threshold(m: usize, alpha: f64) -> Option<usize> {
    if m == 0 {
        return None;
    }
    let first = m / 2 + 1;
    (first..=m).find(|&k| 2.0 * binomial_upper_tail(m, 0.5, k) < alpha)
}

/// Exact two-sided conditional power at a fixed `m` and same-direction
/// probability `pi`, given the rejection threshold.
fn mcnemar_power_at_threshold(m: usize, pi: f64, threshold: usize) -> f64 {
    let upper = binomial_upper_tail(m, pi, threshold);
    let lower = binomial_upper_tail(m, 1.0 - pi, threshold);
    (upper + lower).min(1.0)
}

/// Minimal positive pass-rate difference (percentage points) that reaches
/// `target_power` at a fixed `m`; `None` when the exact test cannot reject.
fn binary_mde_pp(m: usize, alpha: f64, target_power: f64, discordance: f64) -> Option<f64> {
    let threshold = mcnemar_reject_threshold(m, alpha)?;
    if discordance <= 0.0 {
        return None;
    }
    if mcnemar_power_at_threshold(m, 1.0, threshold) < target_power {
        return None;
    }
    let mut low = 0.5f64;
    let mut high = 1.0f64;
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        if mcnemar_power_at_threshold(m, middle, threshold) >= target_power {
            high = middle;
        } else {
            low = middle;
        }
    }
    Some(200.0 * discordance * (high - 0.5))
}

/// `P(Bin(m, p) >= start)`, summed in log space.
fn binomial_upper_tail(m: usize, p: f64, start: usize) -> f64 {
    if start == 0 {
        return 1.0;
    }
    if start > m || p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let ln_p = p.ln();
    let ln_q = (1.0 - p).ln();
    let mut ln_combination = 0.0;
    let mut tail = 0.0;
    for k in 0..=m {
        if k > 0 {
            ln_combination += ((m - k + 1) as f64).ln() - (k as f64).ln();
        }
        if k >= start {
            tail += (ln_combination + (k as f64) * ln_p + ((m - k) as f64) * ln_q).exp();
        }
    }
    tail.min(1.0)
}

/// Inverse of the standard normal CDF (Acklam's rational approximation).
/// The caller rejects `alpha`/`power` values whose transformed probabilities
/// round outside `(0, 1)`; the clamp here is a non-panicking defence so a
/// future caller cannot turn a bad input into a debug-build panic or an
/// out-of-range probability.
fn normal_quantile(probability: f64) -> f64 {
    let probability = probability.clamp(f64::MIN_POSITIVE, 1.0 - f64::EPSILON);
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    const P_LOW: f64 = 0.024_25;
    const P_HIGH: f64 = 1.0 - P_LOW;

    if probability < P_LOW {
        let q = (-2.0 * probability.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if probability <= P_HIGH {
        let q = probability - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - probability).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    }
}
