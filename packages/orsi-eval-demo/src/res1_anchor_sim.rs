//! `--res1-anchor-sim`: deterministic Monte Carlo calibration for RES-1 anchor
//! thresholds.
//!
//! It reads one local `res1-anchor-sim-request-1` JSON request and emits
//! `res1-anchor-sim-1`: for every `(n, delta_pp, rule, model)` cell it
//! simulates `replicates` anchor measurements, applies the requested decision
//! rule with a one-sided exact binomial upper bound at `alpha`, and reports
//! reject / C1 / C2-eligible rates with Wilson 95% intervals plus the mean
//! point estimate and mean upper bound. It does not call a model, run a
//! suite, write a file or use the network.
//!
//! Determinism: each replicate's PRNG seed for the legacy `independent` and
//! `fixed_k` kinds is derived only from
//! `sha256(seed + "\n" + n + "\n" + replicate_index)`. The generator is
//! splitmix64 seeded with the first eight digest bytes (big-endian); no system
//! randomness, clock or process entropy participates. `q=0` and `q=1` are
//! therefore exactly "never degraded" and "always degraded" for any seed, and
//! a `fixed_k` model is deterministic by construction (it draws no uniforms).
//!
//! The new kinds use five independent, n-invariant purpose streams derived
//! from `sha256(purpose + "\n" + seed + "\n" + coordinates...)`: `universe-task`
//! (`replicate, universe_index`), `family` (`replicate, family_index`),
//! `disaster` (`replicate`), `run` (`replicate, run_index`) and `trial`
//! (`replicate, universe_index, run_index`). `family_clustered` draws from
//! `universe-task` and `family`; `single_disaster` draws from `universe-task`
//! and `disaster`; `run_noise` draws only from `run` and `trial` and never
//! reads `universe-task`. Anchor selection uses an `anchor-selection` stream
//! keyed on `selection_seed` and `n`. The universe, family, disaster and run
//! draws therefore do not depend on `n`; only the anchor set depends on
//! `selection_seed` and `n`, so round-robin and fixed_ids anchors nest across
//! `n` and SRS anchors do not.
//!
//! Common random numbers: because the legacy stream for replicate `r` at
//! sample size `n` does not depend on `delta_pp`, `rule` or the model, every
//! legacy cell at the same `n` classifies the same simulated measurements.
//! Rules and thresholds are therefore paired comparisons, and independent
//! models at the same `n` see identical uniforms (a smaller `q` degrades a
//! subset of the tasks a larger `q` degrades). `family_clustered` and
//! `single_disaster` both draw from the universe-task stream, so when
//! `family_q_low == base_q`, `family_clustered` with
//! `affected_family_prob=0` and `single_disaster` with `disaster_prob=0`
//! degrade exactly the same universe tasks per replicate; with different
//! thresholds their degraded sets differ and the comparison is not paired.
//! The following comparisons are not common-random-number paired: legacy
//! (`independent`/`fixed_k`) against any new kind, `family_clustered` against
//! `single_disaster` in general (only the `family_q_low == base_q` zero-effect
//! corner shares a degraded set), any new kind against `run_noise` (M5 uses
//! only the run/trial streams), SRS anchors across `n` or `selection_seed`,
//! and legacy cells across `n`. A mixed request is therefore not a cross-model
//! paired comparison, and no cross-model variance reduction is claimed.
//!
//! Simulation: one replicate draws `n` anchor tasks from a universe of
//! `universe_n` tasks partitioned into `family_count` families by
//! `family(i) = i mod family_count` (the first `universe_n mod family_count`
//! families hold `ceil(universe_n / family_count)` tasks, the rest
//! `floor`). An `independent` model makes each task degraded with probability
//! `q` in `[0, 1]` (Bernoulli, one 53-bit uniform per task; `q=0` never
//! degrades and `q=1` always does); a `fixed_k` model always degrades exactly
//! `k` tasks. The new kinds define a degraded set `R` on the universe:
//!
//! - `family_clustered`: per replicate every family `f` independently draws
//!   `Z_f ~ Bern(affected_family_prob)`, and a task degrades when its uniform
//!   falls below `family_q_high` (`Z=1`) or `family_q_low` (`Z=0`).
//! - `single_disaster`: every task first degrades as `Bern(base_q)`; then one
//!   disaster happens with probability `disaster_prob` and a uniform site
//!   (`task` over the universe or `family` over the families) has all of its
//!   tasks degraded (severity 1). The degraded set is the union
//!   `base ∪ disaster unit`, so a task inside the unit that is already
//!   base-degraded is counted once.
//! - `run_noise`: per replicate `run_count` nested runs each share a regime
//!   `W ~ Bern(run_shift_prob)`; a task is degraded by `aggregation` over the
//!   `run_count` trials drawn at `run_q_high` (`W=1`) or `run_q_low` (`W=0`).
//!   `majority_fail` means strictly more than `run_count / 2` failures, so an
//!   even `run_count` tie is not a failure.
//!
//! A new-kind replicate counts `k = |A ∩ R|` for the frozen anchor set `A`
//! (M5 defines the per-task outcome directly from its trials). The point
//! estimate is `100 * degraded / n` percentage points for every kind. The
//! estimand is always the degradation rate of the frozen anchor set, never
//! `|R| / universe_n`.
//!
//! Exact upper bound: with `k` degraded tasks out of `n` at one-sided level
//! `alpha` in `(0, 0.5]`, the bound is the largest `p` with
//! `P(X <= k; n, p) >= alpha`. The level is restricted to `(0, 0.5]` because
//! above 0.5 the exact limit can fall below the point estimate and is then not
//! an upper bound at all. `k=0` uses the closed form `1 - alpha^(1/n)`; `k=n`
//! returns 1. In between the binomial CDF is summed in log space (log-sum-exp
//! over the exact binomial terms) and inverted by bisection. No normal
//! approximation is used anywhere in the bound.
//!
//! Decision rules, applied per replicate with the bound in percentage points:
//!
//! - `point_only_rejects`: `point > delta_pp` -> REJECT; otherwise
//!   `upper > delta_pp` -> C1; otherwise C2-eligible.
//! - `point_or_upper_rejects`: `upper > delta_pp` -> REJECT; otherwise
//!   C2-eligible. This is the literal S2 T-03 rule row ("REJECT iff
//!   upper > δ") and has no C1 branch, so `c1_rate` is always 0 under this
//!   rule and `c2_rate` is not the provisional T-03 C2 assignment, which puts
//!   `point <= delta_pp < upper` in C1. Neither reading is owner-signed; see
//!   the `point_or_upper_is_literal_t03_row` caveat.
//!
//! Output cells keep the request order: `n_values`, then `delta_pp`, then
//! `rules`, then `models`, each in input order. Rates are `count / replicates`.
//! Wilson intervals use `z = 1.959963984540054` and treat the replicates of
//! one sampled cell as independent trials of that cell's injected model. The
//! new kinds are sampled too, including their deterministic corners
//! (`affected_family_prob=0`, `family_q_low=family_q_high`,
//! `disaster_prob=0`, `run_q_low=run_q_high=0`): those replicates are not
//! independent draws of a fixed count, but the reported interval is still a
//! replicate-level Monte Carlo summary and overstates precision at the
//! corners; see the `new_kind_intervals_are_replicate_level` caveat.
//! `fixed_k` replicates are deterministic and identical, so `fixed_k` cells
//! report the degenerate interval `[rate, rate]` instead; a Wilson interval
//! there would be pseudoreplication.
//!
//! `min_anchor_n` is display-only: when present, a cell whose `n` is below it
//! reports `status=below_min_anchor_n`; it changes no simulated event, no
//! rate and no decision. The status is a labeling hint, not a threshold
//! verdict.
//!
//! This is a simulation of injected assumptions, not a measurement. Rates
//! describe the assumed models only; they are not evidence about any real
//! model or task set, not a power proof, and the thresholds remain unsigned
//! request inputs rather than owner-signed RES-1 values.
//!
//! Duplicate object keys are a parse-layer typed error for `sim_path` and the
//! CLI: the raw bytes are scanned once before `serde_json` parses them, and the
//! first repeated key at any depth (objects inside arrays and unknown fields
//! included) is an `InvalidRequest` whose RFC 6901 pointer names the later
//! occurrence. Keys compare after JSON decoding; the scan never preempts
//! `serde_json`, so syntax, number-range and recursion-depth errors still win
//! and a duplicate is reported only after the whole document parses. Unknown
//! fields are otherwise ignored. `sim_value` receives an already-parsed
//! `Value`, where last-wins has already collapsed any duplicate, so this
//! guarantee is `sim_path`/CLI-only.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};

pub const SCHEMA_VERSION: &str = "res1-anchor-sim-1";
pub const REQUEST_SCHEMA: &str = "res1-anchor-sim-request-1";

/// Upper bound on `replicates` per cell, on each `n_values` entry and on
/// `universe_n`.
pub const MAX_COUNT: usize = 100_000;

/// Upper bound on `run_noise`'s `run_count`.
pub const MAX_RUN_COUNT: usize = 64;

/// Two-sided z for the 95% Wilson interval, as used by `--stats`.
pub const WILSON_Z: f64 = 1.959_963_984_540_054;

/// The decision rule applied to each simulated anchor measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// `point > delta_pp` rejects; a point estimate within `delta_pp` whose
    /// upper bound exceeds it is C1.
    PointOnlyRejects,
    /// The literal S2 T-03 rule row: `upper > delta_pp` rejects; otherwise
    /// C2-eligible. There is no C1 branch, so `c1_rate` is always 0 and
    /// `c2_rate` is not the provisional T-03 C2 assignment.
    PointOrUpperRejects,
}

impl Rule {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PointOnlyRejects => "point_only_rejects",
            Self::PointOrUpperRejects => "point_or_upper_rejects",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    Independent,
    FixedK,
    FamilyClustered,
    SingleDisaster,
    RunNoise,
}

impl ModelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Independent => "independent",
            Self::FixedK => "fixed_k",
            Self::FamilyClustered => "family_clustered",
            Self::SingleDisaster => "single_disaster",
            Self::RunNoise => "run_noise",
        }
    }

    /// `true` for the M3/M4/M5 kinds that need universe and anchor selection.
    pub fn is_new(self) -> bool {
        matches!(
            self,
            Self::FamilyClustered | Self::SingleDisaster | Self::RunNoise
        )
    }
}

/// How the anchor set `A(n)` is chosen from the universe. Request-level,
/// because the anchor set belongs to one evaluation, not to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorSelection {
    /// `A(n) = {0, .., n-1}`; nested across `n`. Not a probability sample.
    RoundRobin,
    /// Simple random sample without replacement keyed on `selection_seed`;
    /// not nested across `n`.
    Srs,
    /// First `n` entries of the request-level `anchor_order`; nested.
    FixedIds,
}

impl AnchorSelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RoundRobin => "round_robin",
            Self::Srs => "srs",
            Self::FixedIds => "fixed_ids",
        }
    }
}

/// The unit a `single_disaster` site covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisasterUnit {
    Task,
    Family,
}

impl DisasterUnit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Family => "family",
        }
    }
}

/// How `run_noise` folds `run_count` trials into one per-task outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregation {
    AnyFail,
    MajorityFail,
    AllFail,
}

impl Aggregation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnyFail => "any_fail",
            Self::MajorityFail => "majority_fail",
            Self::AllFail => "all_fail",
        }
    }
}

/// One injected degradation model. Legacy `q`/`k` keep their old cross-kind
/// ignore rule; every new field is kind-specific and a mismatch is a typed
/// error. No new field has a default.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub id: String,
    pub kind: ModelKind,
    pub q: Option<f64>,
    pub k: Option<usize>,
    pub affected_family_prob: Option<f64>,
    pub family_q_low: Option<f64>,
    pub family_q_high: Option<f64>,
    pub base_q: Option<f64>,
    pub disaster_unit: Option<DisasterUnit>,
    pub disaster_prob: Option<f64>,
    pub run_count: Option<usize>,
    pub aggregation: Option<Aggregation>,
    pub run_shift_prob: Option<f64>,
    pub run_q_low: Option<f64>,
    pub run_q_high: Option<f64>,
}

/// The normalized `res1-anchor-sim-request-1` input. Unknown fields are
/// ignored. The new request-level fields are all optional in JSON but are
/// required together with a new kind; when absent they are never serialized
/// into the digest.
#[derive(Debug, Clone, PartialEq)]
pub struct SimRequest {
    pub schema_version: String,
    pub seed: String,
    pub replicates: usize,
    pub alpha: f64,
    pub n_values: Vec<usize>,
    pub delta_pp: Vec<f64>,
    pub rules: Vec<Rule>,
    pub models: Vec<Model>,
    pub min_anchor_n: Option<usize>,
    pub universe_n: Option<usize>,
    pub family_count: Option<usize>,
    pub anchor_selection: Option<AnchorSelection>,
    pub selection_seed: Option<String>,
    pub anchor_order: Option<Vec<usize>>,
}

/// A Wilson 95% interval for one simulated rate.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RateInterval {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimReport {
    pub schema_version: String,
    /// Path of the request, as given on the command line.
    pub source: String,
    /// SHA-256 of the canonical normalized request. Unknown fields, JSON
    /// formatting and object key order do not change it.
    pub request_digest: String,
    pub cells: Vec<SimCell>,
    pub caveats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimCell {
    pub n: usize,
    pub delta_pp: f64,
    pub rule: String,
    pub model_id: String,
    pub replicates: usize,
    /// `reject_count / replicates`.
    pub reject_rate: f64,
    /// `c1_count / replicates`. Always 0 under `point_or_upper_rejects`.
    pub c1_rate: f64,
    /// `c2_count / replicates`. Under `point_or_upper_rejects` this is only
    /// C2-eligible by that literal rule, not the provisional T-03 C2.
    pub c2_rate: f64,
    /// Wilson 95% interval for `reject_rate`; `[rate, rate]` for `fixed_k`.
    pub reject_ci: RateInterval,
    /// Wilson 95% interval for `c1_rate`; `[rate, rate]` for `fixed_k`.
    pub c1_ci: RateInterval,
    /// Wilson 95% interval for `c2_rate`; `[rate, rate]` for `fixed_k`.
    pub c2_ci: RateInterval,
    pub mean_point_pp: f64,
    pub mean_upper_pp: f64,
    /// `ok`, or `below_min_anchor_n` when `min_anchor_n` is set and `n` is
    /// below it. Display hint only; it changes no rate.
    pub status: String,
}

/// Typed `--res1-anchor-sim` failures. Every one maps to exit code 1: the
/// request could not be read or understood, so no simulation is produced.
#[derive(Debug)]
pub enum SimError {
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

impl fmt::Display for SimError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Parse { path, source } => {
                write!(
                    formatter,
                    "{}: invalid JSON anchor simulation request: {source}",
                    path.display()
                )
            }
            Self::MissingSchemaVersion { path } => write!(
                formatter,
                "{}: anchor simulation request has no string schema_version",
                path.display()
            ),
            Self::UnsupportedSchema { path, found } => write!(
                formatter,
                "{}: unsupported anchor simulation request schema {found}; expected {REQUEST_SCHEMA}",
                path.display()
            ),
            Self::InvalidRequest { path, message } => {
                write!(
                    formatter,
                    "{}: invalid anchor simulation request: {message}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for SimError {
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

/// Read and simulate one local JSON request. No file is written.
///
/// The raw bytes are scanned once for duplicate object keys before
/// `serde_json` parses them. A duplicate at any object depth is a typed
/// `InvalidRequest` pointing at the later occurrence; the whole document must
/// still parse for that error to be reported, so syntax, number-range and
/// recursion-depth errors from `serde_json` keep precedence.
pub fn sim_path(path: &Path) -> Result<SimReport, SimError> {
    let bytes = fs::read(path).map_err(|source| SimError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Cached until parsing succeeds; a duplicate only matters when the bytes
    // are a well-formed JSON document.
    let duplicate_keys = scan_duplicate_object_keys(&bytes);
    let value: Value = serde_json::from_slice(&bytes).map_err(|source| SimError::Parse {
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
    sim_value_with_path(path, &path.display().to_string(), &value)
}

/// Simulate an already-parsed request. `source` is only echoed into the
/// output. This is the entry point used by tests.
///
/// `serde_json::Value` cannot retain duplicate object keys (last-wins has
/// already collapsed them), so duplicate-key rejection is a `sim_path`/CLI
/// guarantee and does not apply here.
pub fn sim_value(source: &str, value: &Value) -> Result<SimReport, SimError> {
    sim_value_with_path(Path::new(source), source, value)
}

fn sim_value_with_path(path: &Path, source: &str, value: &Value) -> Result<SimReport, SimError> {
    let request = parse_request(path, value)?;
    let cells = simulate(&request);
    Ok(SimReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.to_string(),
        request_digest: request_digest(&request),
        cells,
        caveats: caveats(&request),
    })
}

fn parse_request(path: &Path, value: &Value) -> Result<SimRequest, SimError> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(path, "request must be a JSON object"))?;
    let schema = object
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| SimError::MissingSchemaVersion {
            path: path.to_path_buf(),
        })?;
    if schema != REQUEST_SCHEMA {
        return Err(SimError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: schema.to_string(),
        });
    }

    let seed = required_non_empty_string(path, object, "seed")?;
    let replicates = required_usize(path, object, "replicates")?;
    let alpha = required_f64(path, object, "alpha")?;
    let n_values = parse_n_values(path, object)?;
    let delta_pp = parse_delta_pp(path, object)?;
    let rules = parse_rules(path, object)?;
    let models = parse_models(path, object)?;
    let min_anchor_n = optional_usize(path, object, "min_anchor_n")?;
    let universe_n = optional_usize(path, object, "universe_n")?;
    let family_count = optional_usize(path, object, "family_count")?;
    let anchor_selection = optional_anchor_selection(path, object)?;
    let selection_seed = optional_string(path, object, "selection_seed")?;
    let anchor_order = optional_usize_array(path, object, "anchor_order")?;

    if replicates == 0 || replicates > MAX_COUNT {
        return Err(invalid(
            path,
            format!("replicates must be in [1, {MAX_COUNT}], got {replicates}"),
        ));
    }
    if !(alpha > 0.0 && alpha <= 0.5) {
        return Err(invalid(
            path,
            format!("alpha must be in (0, 0.5], got {alpha}"),
        ));
    }
    if let Some(min_anchor_n) = min_anchor_n
        && min_anchor_n < 1
    {
        return Err(invalid(
            path,
            format!("min_anchor_n must be at least 1, got {min_anchor_n}"),
        ));
    }
    // A fixed_k model applies to every n in the matrix, so k <= n must hold
    // for the smallest requested n, not just for one cell.
    let smallest_n = n_values
        .first()
        .copied()
        .expect("n_values is non-empty after parsing");
    for model in &models {
        if let Some(k) = model.k
            && k > smallest_n
        {
            return Err(invalid(
                path,
                format!(
                    "model `{}`: fixed_k requires k <= every n_values entry; got k={k} but the smallest n is {smallest_n}",
                    model.id
                ),
            ));
        }
    }

    let request = SimRequest {
        schema_version: schema.to_string(),
        seed,
        replicates,
        alpha,
        n_values,
        delta_pp,
        rules,
        models,
        min_anchor_n,
        universe_n,
        family_count,
        anchor_selection,
        selection_seed,
        anchor_order,
    };
    validate_request(path, &request)?;
    Ok(request)
}

/// Cross-field validation for the new (M3/M4/M5) surface. The order is fixed
/// and fail-closed; every failure is a typed error that exits 1 before any
/// simulation is produced. Legacy-only requests pass through unchanged: every
/// check below is gated on a new field or a new kind.
fn validate_request(path: &Path, request: &SimRequest) -> Result<(), SimError> {
    let has_new_kind = request.models.iter().any(|model| model.kind.is_new());

    // One: a request-level new field without any new kind is a mismatch.
    if !has_new_kind {
        let mut present = Vec::new();
        if request.universe_n.is_some() {
            present.push("universe_n");
        }
        if request.family_count.is_some() {
            present.push("family_count");
        }
        if request.anchor_selection.is_some() {
            present.push("anchor_selection");
        }
        if request.selection_seed.is_some() {
            present.push("selection_seed");
        }
        if request.anchor_order.is_some() {
            present.push("anchor_order");
        }
        if !present.is_empty() {
            return Err(invalid(
                path,
                format!(
                    "request field(s) {} are only valid together with a new kind; expected at least one of family_clustered, single_disaster or run_noise",
                    present.join(", ")
                ),
            ));
        }
    }

    // Two: a new kind needs the shared universe/selection skeleton.
    if has_new_kind {
        let mut missing = Vec::new();
        if request.universe_n.is_none() {
            missing.push("universe_n");
        }
        if request.anchor_selection.is_none() {
            missing.push("anchor_selection");
        }
        if !missing.is_empty() {
            return Err(invalid(
                path,
                format!(
                    "a new kind requires request field(s) {}",
                    missing.join(" and ")
                ),
            ));
        }
    }

    // Three: the universe must cover every requested n.
    if let Some(universe_n) = request.universe_n {
        if universe_n == 0 || universe_n > MAX_COUNT {
            return Err(invalid(
                path,
                format!("universe_n must be in [1, {MAX_COUNT}], got {universe_n}"),
            ));
        }
        let max_n = *request
            .n_values
            .last()
            .expect("n_values is non-empty after parsing");
        if universe_n < max_n {
            return Err(invalid(
                path,
                format!("universe_n must be at least max(n_values) = {max_n}, got {universe_n}"),
            ));
        }
    }

    // Four and five: family_count is required exactly for family-based kinds.
    let family_based = request.models.iter().any(|model| match model.kind {
        ModelKind::FamilyClustered => true,
        ModelKind::SingleDisaster => model.disaster_unit == Some(DisasterUnit::Family),
        _ => false,
    });
    if family_based && request.family_count.is_none() {
        return Err(invalid(
            path,
            "family_clustered and single_disaster with disaster_unit=family require request field `family_count`",
        ));
    }
    if !family_based && request.family_count.is_some() {
        return Err(invalid(
            path,
            "request field `family_count` is only valid when a family-based kind is present (family_clustered or single_disaster with disaster_unit=family)",
        ));
    }
    if let (Some(family_count), Some(universe_n)) = (request.family_count, request.universe_n)
        && (family_count == 0 || family_count > universe_n)
    {
        return Err(invalid(
            path,
            format!("family_count must be in [1, universe_n = {universe_n}], got {family_count}"),
        ));
    }

    // Six and seven: the selection mode and its fields must agree, and a
    // fixed_ids anchor_order must cover every n with distinct universe ids.
    let max_n = *request
        .n_values
        .last()
        .expect("n_values is non-empty after parsing");
    match request.anchor_selection {
        None => {
            if request.selection_seed.is_some() || request.anchor_order.is_some() {
                return Err(invalid(
                    path,
                    "selection_seed and anchor_order require request field `anchor_selection`",
                ));
            }
        }
        Some(AnchorSelection::RoundRobin) => {
            if request.selection_seed.is_some() {
                return Err(invalid(
                    path,
                    "anchor_selection=round_robin does not take `selection_seed`",
                ));
            }
            if request.anchor_order.is_some() {
                return Err(invalid(
                    path,
                    "anchor_selection=round_robin does not take `anchor_order`",
                ));
            }
        }
        Some(AnchorSelection::Srs) => {
            match request.selection_seed.as_deref() {
                None => {
                    return Err(invalid(
                        path,
                        "anchor_selection=srs requires a non-empty string field `selection_seed`",
                    ));
                }
                Some("") => {
                    return Err(invalid(
                        path,
                        "field `selection_seed` must be non-empty for anchor_selection=srs",
                    ));
                }
                Some(_) => {}
            }
            if request.anchor_order.is_some() {
                return Err(invalid(
                    path,
                    "anchor_selection=srs does not take `anchor_order`",
                ));
            }
        }
        Some(AnchorSelection::FixedIds) => {
            if request.selection_seed.is_some() {
                return Err(invalid(
                    path,
                    "anchor_selection=fixed_ids does not take `selection_seed`",
                ));
            }
            let Some(order) = request.anchor_order.as_ref() else {
                return Err(invalid(
                    path,
                    "anchor_selection=fixed_ids requires an integer array field `anchor_order`",
                ));
            };
            if order.len() < max_n {
                return Err(invalid(
                    path,
                    format!(
                        "anchor_order must have at least max(n_values) = {max_n} entries for anchor_selection=fixed_ids, got {}",
                        order.len()
                    ),
                ));
            }
            let universe_n = request
                .universe_n
                .expect("a new kind validated earlier requires universe_n");
            let mut seen = BTreeSet::new();
            for (index, &task) in order.iter().enumerate() {
                if !seen.insert(task) {
                    return Err(invalid(
                        path,
                        format!("anchor_order[{index}] duplicates universe index {task}"),
                    ));
                }
                if task >= universe_n {
                    return Err(invalid(
                        path,
                        format!(
                            "anchor_order[{index}] = {task} must be < universe_n = {universe_n}"
                        ),
                    ));
                }
            }
        }
    }

    // The mixed-kind caveat is decided in `caveats`; mixing itself is legal.
    Ok(())
}

fn parse_n_values(path: &Path, object: &Map<String, Value>) -> Result<Vec<usize>, SimError> {
    let items = required_array(path, object, "n_values")?;
    if items.is_empty() {
        return Err(invalid(path, "n_values must be a non-empty array"));
    }
    let mut values = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let raw = item.as_u64().ok_or_else(|| {
            invalid(
                path,
                format!("n_values[{index}] must be a non-negative integer"),
            )
        })?;
        let n = usize::try_from(raw)
            .map_err(|_| invalid(path, format!("n_values[{index}] is too large: {raw}")))?;
        if n == 0 || n > MAX_COUNT {
            return Err(invalid(
                path,
                format!("n_values[{index}] must be in [1, {MAX_COUNT}], got {n}"),
            ));
        }
        values.push(n);
    }
    if !values.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(invalid(
            path,
            "n_values must be strictly ascending (sorted and deduplicated)",
        ));
    }
    Ok(values)
}

fn parse_delta_pp(path: &Path, object: &Map<String, Value>) -> Result<Vec<f64>, SimError> {
    let items = required_array(path, object, "delta_pp")?;
    if items.is_empty() {
        return Err(invalid(path, "delta_pp must be a non-empty array"));
    }
    let mut values = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let delta = item.as_f64().ok_or_else(|| {
            invalid(
                path,
                format!("delta_pp[{index}] must be a number of percentage points"),
            )
        })?;
        if !(delta > 0.0 && delta < 100.0) {
            return Err(invalid(
                path,
                format!("delta_pp[{index}] must be in (0, 100), got {delta}"),
            ));
        }
        values.push(delta);
    }
    if !values.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(invalid(
            path,
            "delta_pp must be strictly ascending (sorted and deduplicated)",
        ));
    }
    Ok(values)
}

fn parse_rules(path: &Path, object: &Map<String, Value>) -> Result<Vec<Rule>, SimError> {
    let items = required_array(path, object, "rules")?;
    if items.is_empty() {
        return Err(invalid(path, "rules must be a non-empty array"));
    }
    let mut rules = Vec::with_capacity(items.len());
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let raw = item
            .as_str()
            .ok_or_else(|| invalid(path, format!("rules[{index}] must be a string")))?;
        if !seen.insert(raw) {
            return Err(invalid(path, format!("duplicate rule `{raw}`")));
        }
        let rule = match raw {
            "point_only_rejects" => Rule::PointOnlyRejects,
            "point_or_upper_rejects" => Rule::PointOrUpperRejects,
            other => {
                return Err(invalid(
                    path,
                    format!(
                        "unknown rule `{other}`; expected point_only_rejects or point_or_upper_rejects"
                    ),
                ));
            }
        };
        rules.push(rule);
    }
    Ok(rules)
}

fn parse_models(path: &Path, object: &Map<String, Value>) -> Result<Vec<Model>, SimError> {
    let items = required_array(path, object, "models")?;
    if items.is_empty() {
        return Err(invalid(path, "models must be a non-empty array"));
    }
    let mut models = Vec::with_capacity(items.len());
    let mut ids: BTreeSet<String> = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let model = parse_model(path, index, item)?;
        if !ids.insert(model.id.clone()) {
            return Err(invalid(path, format!("duplicate model id `{}`", model.id)));
        }
        models.push(model);
    }
    Ok(models)
}

fn parse_model(path: &Path, index: usize, value: &Value) -> Result<Model, SimError> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(path, format!("models[{index}] must be a JSON object")))?;
    let id = required_non_empty_string(path, object, "id").map_err(|_| {
        invalid(
            path,
            format!("models[{index}]: missing or empty string field `id`"),
        )
    })?;
    let kind_raw = object.get("kind").and_then(Value::as_str).ok_or_else(|| {
        invalid(
            path,
            format!("models[{index}]: missing string field `kind`"),
        )
    })?;
    match kind_raw {
        "independent" => {
            reject_foreign_model_fields(path, index, kind_raw, object, &[], true)?;
            let q = object.get("q").and_then(Value::as_f64).ok_or_else(|| {
                invalid(
                    path,
                    format!("models[{index}]: kind=independent requires a numeric field `q`"),
                )
            })?;
            if !(0.0..=1.0).contains(&q) {
                return Err(invalid(
                    path,
                    format!("models[{index}]: q must be in [0, 1], got {q}"),
                ));
            }
            Ok(empty_model(id, ModelKind::Independent, Some(q), None))
        }
        "fixed_k" => {
            reject_foreign_model_fields(path, index, kind_raw, object, &[], true)?;
            let raw = object.get("k").and_then(Value::as_u64).ok_or_else(|| {
                invalid(
                    path,
                    format!(
                        "models[{index}]: kind=fixed_k requires a non-negative integer field `k`"
                    ),
                )
            })?;
            let k = usize::try_from(raw)
                .map_err(|_| invalid(path, format!("models[{index}]: k is too large: {raw}")))?;
            Ok(empty_model(id, ModelKind::FixedK, None, Some(k)))
        }
        "family_clustered" => {
            reject_foreign_model_fields(
                path,
                index,
                kind_raw,
                object,
                &["affected_family_prob", "family_q_low", "family_q_high"],
                false,
            )?;
            let affected_family_prob =
                model_probability(path, index, kind_raw, object, "affected_family_prob")?;
            let family_q_low = model_probability(path, index, kind_raw, object, "family_q_low")?;
            let family_q_high = model_probability(path, index, kind_raw, object, "family_q_high")?;
            if family_q_low > family_q_high {
                return Err(invalid(
                    path,
                    format!(
                        "models[{index}]: family_q_low must be <= family_q_high, got {family_q_low} > {family_q_high}"
                    ),
                ));
            }
            let mut model = empty_model(id, ModelKind::FamilyClustered, None, None);
            model.affected_family_prob = Some(affected_family_prob);
            model.family_q_low = Some(family_q_low);
            model.family_q_high = Some(family_q_high);
            Ok(model)
        }
        "single_disaster" => {
            reject_foreign_model_fields(
                path,
                index,
                kind_raw,
                object,
                &["base_q", "disaster_unit", "disaster_prob"],
                false,
            )?;
            let base_q = model_probability(path, index, kind_raw, object, "base_q")?;
            let disaster_unit =
                model_disaster_unit(path, index, kind_raw, object, "disaster_unit")?;
            let disaster_prob = model_probability(path, index, kind_raw, object, "disaster_prob")?;
            let mut model = empty_model(id, ModelKind::SingleDisaster, None, None);
            model.base_q = Some(base_q);
            model.disaster_unit = Some(disaster_unit);
            model.disaster_prob = Some(disaster_prob);
            Ok(model)
        }
        "run_noise" => {
            reject_foreign_model_fields(
                path,
                index,
                kind_raw,
                object,
                &[
                    "run_count",
                    "aggregation",
                    "run_shift_prob",
                    "run_q_low",
                    "run_q_high",
                ],
                false,
            )?;
            let run_count = model_run_count(path, index, kind_raw, object, "run_count")?;
            let aggregation = model_aggregation(path, index, kind_raw, object, "aggregation")?;
            let run_shift_prob =
                model_probability(path, index, kind_raw, object, "run_shift_prob")?;
            let run_q_low = model_probability(path, index, kind_raw, object, "run_q_low")?;
            let run_q_high = model_probability(path, index, kind_raw, object, "run_q_high")?;
            if run_q_low > run_q_high {
                return Err(invalid(
                    path,
                    format!(
                        "models[{index}]: run_q_low must be <= run_q_high, got {run_q_low} > {run_q_high}"
                    ),
                ));
            }
            let mut model = empty_model(id, ModelKind::RunNoise, None, None);
            model.run_count = Some(run_count);
            model.aggregation = Some(aggregation);
            model.run_shift_prob = Some(run_shift_prob);
            model.run_q_low = Some(run_q_low);
            model.run_q_high = Some(run_q_high);
            Ok(model)
        }
        other => Err(invalid(
            path,
            format!(
                "models[{index}]: unknown kind `{other}`; expected independent, fixed_k, family_clustered, single_disaster or run_noise"
            ),
        )),
    }
}

fn empty_model(id: String, kind: ModelKind, q: Option<f64>, k: Option<usize>) -> Model {
    Model {
        id,
        kind,
        q,
        k,
        affected_family_prob: None,
        family_q_low: None,
        family_q_high: None,
        base_q: None,
        disaster_unit: None,
        disaster_prob: None,
        run_count: None,
        aggregation: None,
        run_shift_prob: None,
        run_q_low: None,
        run_q_high: None,
    }
}

/// Every new model field name. A field outside `allowed` is a typed error:
/// legacy kinds accept none of them, and a new kind only accepts its own.
const NEW_MODEL_FIELDS: [&str; 11] = [
    "affected_family_prob",
    "family_q_low",
    "family_q_high",
    "base_q",
    "disaster_unit",
    "disaster_prob",
    "run_count",
    "aggregation",
    "run_shift_prob",
    "run_q_low",
    "run_q_high",
];

fn reject_foreign_model_fields(
    path: &Path,
    index: usize,
    kind: &str,
    object: &Map<String, Value>,
    allowed: &[&str],
    allow_legacy_qk: bool,
) -> Result<(), SimError> {
    for field in NEW_MODEL_FIELDS {
        if !allowed.contains(&field) && object.contains_key(field) {
            return Err(invalid(
                path,
                format!(
                    "models[{index}]: field `{field}` does not belong to kind={kind}; new kind fields are not ignored across kinds"
                ),
            ));
        }
    }
    if !allow_legacy_qk {
        for field in ["q", "k"] {
            if object.contains_key(field) {
                return Err(invalid(
                    path,
                    format!(
                        "models[{index}]: field `{field}` is only valid on the legacy kinds independent and fixed_k, not on kind={kind}"
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn model_probability(
    path: &Path,
    index: usize,
    kind: &str,
    object: &Map<String, Value>,
    key: &str,
) -> Result<f64, SimError> {
    let value = object.get(key).and_then(Value::as_f64).ok_or_else(|| {
        invalid(
            path,
            format!("models[{index}]: kind={kind} requires a numeric field `{key}`"),
        )
    })?;
    if !(0.0..=1.0).contains(&value) {
        return Err(invalid(
            path,
            format!("models[{index}]: `{key}` must be in [0, 1], got {value}"),
        ));
    }
    Ok(value)
}

fn model_run_count(
    path: &Path,
    index: usize,
    kind: &str,
    object: &Map<String, Value>,
    key: &str,
) -> Result<usize, SimError> {
    let raw = object.get(key).and_then(Value::as_u64).ok_or_else(|| {
        invalid(
            path,
            format!("models[{index}]: kind={kind} requires a non-negative integer field `{key}`"),
        )
    })?;
    let value = usize::try_from(raw).map_err(|_| {
        invalid(
            path,
            format!("models[{index}]: `{key}` is too large: {raw}"),
        )
    })?;
    if !(1..=MAX_RUN_COUNT).contains(&value) {
        return Err(invalid(
            path,
            format!("models[{index}]: `{key}` must be in [1, {MAX_RUN_COUNT}], got {value}"),
        ));
    }
    Ok(value)
}

fn model_disaster_unit(
    path: &Path,
    index: usize,
    kind: &str,
    object: &Map<String, Value>,
    key: &str,
) -> Result<DisasterUnit, SimError> {
    let raw = object.get(key).and_then(Value::as_str).ok_or_else(|| {
        invalid(
            path,
            format!("models[{index}]: kind={kind} requires a string field `{key}`"),
        )
    })?;
    match raw {
        "task" => Ok(DisasterUnit::Task),
        "family" => Ok(DisasterUnit::Family),
        other => Err(invalid(
            path,
            format!("models[{index}]: unknown {key} `{other}`; expected task or family"),
        )),
    }
}

fn model_aggregation(
    path: &Path,
    index: usize,
    kind: &str,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Aggregation, SimError> {
    let raw = object.get(key).and_then(Value::as_str).ok_or_else(|| {
        invalid(
            path,
            format!("models[{index}]: kind={kind} requires a string field `{key}`"),
        )
    })?;
    match raw {
        "any_fail" => Ok(Aggregation::AnyFail),
        "majority_fail" => Ok(Aggregation::MajorityFail),
        "all_fail" => Ok(Aggregation::AllFail),
        other => Err(invalid(
            path,
            format!(
                "models[{index}]: unknown {key} `{other}`; expected any_fail, majority_fail or all_fail"
            ),
        )),
    }
}

fn required_string(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<String, SimError> {
    match object.get(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(invalid(path, format!("field `{key}` must be a string"))),
        None => Err(invalid(path, format!("missing string field `{key}`"))),
    }
}

fn required_non_empty_string(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<String, SimError> {
    let value = required_string(path, object, key)?;
    if value.is_empty() {
        Err(invalid(path, format!("field `{key}` must be non-empty")))
    } else {
        Ok(value)
    }
}

fn required_usize(path: &Path, object: &Map<String, Value>, key: &str) -> Result<usize, SimError> {
    let raw = object
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid(path, format!("missing non-negative integer field `{key}`")))?;
    usize::try_from(raw).map_err(|_| invalid(path, format!("field `{key}` is too large: {raw}")))
}

fn required_f64(path: &Path, object: &Map<String, Value>, key: &str) -> Result<f64, SimError> {
    let value = object
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| invalid(path, format!("missing numeric field `{key}`")))?;
    if !value.is_finite() {
        return Err(invalid(
            path,
            format!("field `{key}` must be finite, got {value}"),
        ));
    }
    Ok(value)
}

fn optional_usize(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<usize>, SimError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => {
            let raw = number.as_u64().ok_or_else(|| {
                invalid(
                    path,
                    format!("field `{key}` must be a non-negative integer"),
                )
            })?;
            let value = usize::try_from(raw)
                .map_err(|_| invalid(path, format!("field `{key}` is too large: {raw}")))?;
            Ok(Some(value))
        }
        Some(_) => Err(invalid(
            path,
            format!("field `{key}` must be a non-negative integer"),
        )),
    }
}

fn required_array<'a>(
    path: &Path,
    object: &'a Map<String, Value>,
    key: &str,
) -> Result<&'a Vec<Value>, SimError> {
    match object.get(key) {
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(invalid(path, format!("field `{key}` must be an array"))),
        None => Err(invalid(path, format!("missing array field `{key}`"))),
    }
}

fn optional_string(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, SimError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(invalid(path, format!("field `{key}` must be a string"))),
    }
}

fn optional_usize_array(
    path: &Path,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<Vec<usize>>, SimError> {
    let items = match object.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(invalid(
                path,
                format!("field `{key}` must be an array of non-negative integers"),
            ));
        }
    };
    let mut values = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let raw = item.as_u64().ok_or_else(|| {
            invalid(
                path,
                format!("field `{key}`[{index}] must be a non-negative integer"),
            )
        })?;
        let value = usize::try_from(raw)
            .map_err(|_| invalid(path, format!("field `{key}`[{index}] is too large: {raw}")))?;
        values.push(value);
    }
    Ok(Some(values))
}

fn optional_anchor_selection(
    path: &Path,
    object: &Map<String, Value>,
) -> Result<Option<AnchorSelection>, SimError> {
    match object.get("anchor_selection") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => match value.as_str() {
            "round_robin" => Ok(Some(AnchorSelection::RoundRobin)),
            "srs" => Ok(Some(AnchorSelection::Srs)),
            "fixed_ids" => Ok(Some(AnchorSelection::FixedIds)),
            other => Err(invalid(
                path,
                format!(
                    "unknown anchor_selection `{other}`; expected round_robin, srs or fixed_ids"
                ),
            )),
        },
        Some(_) => Err(invalid(path, "field `anchor_selection` must be a string")),
    }
}

fn invalid(path: &Path, message: impl Into<String>) -> SimError {
    SimError::InvalidRequest {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

// ---------------------------------------------------------------------------
// Simulation
// ---------------------------------------------------------------------------

fn simulate(request: &SimRequest) -> Vec<SimCell> {
    let mut cells = Vec::with_capacity(
        request.n_values.len()
            * request.delta_pp.len()
            * request.rules.len()
            * request.models.len(),
    );
    // The anchor set is a property of `(selection, n)`, not of a model or a
    // replicate: `anchor_selection` is request-level, so one anchor per `n`
    // serves every cell. Legacy-only requests never build one.
    let anchors: BTreeMap<usize, Vec<usize>> =
        if request.models.iter().any(|model| model.kind.is_new()) {
            request
                .n_values
                .iter()
                .map(|&n| (n, anchor_indices(request, n)))
                .collect()
        } else {
            BTreeMap::new()
        };
    // The exact upper bound is a pure function of `(n, degraded, alpha)`; the
    // same pair recurs across delta/rules/models and, for fixed_k, across every
    // replicate. Caching it keeps the bisection cost off the inner loop.
    let mut upper_cache: std::collections::BTreeMap<(usize, usize), f64> =
        std::collections::BTreeMap::new();
    for &n in &request.n_values {
        for &delta_pp in &request.delta_pp {
            for &rule in &request.rules {
                for model in &request.models {
                    let mut reject_count = 0usize;
                    let mut c1_count = 0usize;
                    let mut c2_count = 0usize;
                    let mut point_sum = 0.0f64;
                    let mut upper_sum = 0.0f64;
                    for replicate in 0..request.replicates {
                        let degraded = match model.kind {
                            ModelKind::FixedK => {
                                // Fixed_k is deterministic; no PRNG is drawn.
                                model.k.expect("fixed_k model has k")
                            }
                            ModelKind::Independent => {
                                // The stream is keyed on (seed, n, replicate)
                                // only, so every cell at this n reuses the
                                // same uniforms (common random numbers).
                                let mut rng =
                                    SplitMix64::new(replicate_seed(&request.seed, n, replicate));
                                let q = model.q.expect("independent model has q");
                                let mut degraded = 0usize;
                                for _ in 0..n {
                                    if rng.next_f64() < q {
                                        degraded += 1;
                                    }
                                }
                                degraded
                            }
                            ModelKind::FamilyClustered
                            | ModelKind::SingleDisaster
                            | ModelKind::RunNoise => {
                                new_kind_degraded(request, model, &anchors[&n], replicate)
                            }
                        };
                        let point_pp = 100.0 * degraded as f64 / n as f64;
                        let upper = *upper_cache
                            .entry((n, degraded))
                            .or_insert_with(|| exact_upper_bound(degraded, n, request.alpha));
                        let upper_pp = 100.0 * upper;
                        match rule {
                            Rule::PointOnlyRejects => {
                                if point_pp > delta_pp {
                                    reject_count += 1;
                                } else if upper_pp > delta_pp {
                                    c1_count += 1;
                                } else {
                                    c2_count += 1;
                                }
                            }
                            Rule::PointOrUpperRejects => {
                                // Literal S2 T-03 rule row: no C1 branch. See
                                // the point_or_upper_is_literal_t03_row caveat.
                                if upper_pp > delta_pp {
                                    reject_count += 1;
                                } else {
                                    c2_count += 1;
                                }
                            }
                        }
                        point_sum += point_pp;
                        upper_sum += upper_pp;
                    }
                    let replicates = request.replicates;
                    let deterministic = model.kind == ModelKind::FixedK;
                    cells.push(SimCell {
                        n,
                        delta_pp,
                        rule: rule.as_str().to_string(),
                        model_id: model.id.clone(),
                        replicates,
                        reject_rate: ratio(reject_count, replicates),
                        c1_rate: ratio(c1_count, replicates),
                        c2_rate: ratio(c2_count, replicates),
                        reject_ci: rate_interval(reject_count, replicates, deterministic),
                        c1_ci: rate_interval(c1_count, replicates, deterministic),
                        c2_ci: rate_interval(c2_count, replicates, deterministic),
                        mean_point_pp: point_sum / replicates as f64,
                        mean_upper_pp: upper_sum / replicates as f64,
                        status: cell_status(n, request.min_anchor_n),
                    });
                }
            }
        }
    }
    cells
}

fn cell_status(n: usize, min_anchor_n: Option<usize>) -> String {
    match min_anchor_n {
        Some(min) if n < min => "below_min_anchor_n".to_string(),
        _ => "ok".to_string(),
    }
}

fn ratio(count: usize, total: usize) -> f64 {
    debug_assert!(total > 0);
    count as f64 / total as f64
}

/// `sha256(seed + "\n" + n + "\n" + replicate_index)`, first eight bytes
/// big-endian as the splitmix64 state. No clock or system entropy. Keying only
/// on `(seed, n, replicate_index)` gives every rule, threshold and model at
/// the same `n` the same uniforms (common random numbers).
fn replicate_seed(seed: &str, n: usize, replicate: usize) -> u64 {
    let material = format!("{seed}\n{n}\n{replicate}");
    let digest = Sha256::digest(material.as_bytes());
    let mut head = [0u8; 8];
    head.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(head)
}

/// Splitmix64: a tiny std-only deterministic PRNG. It is used for simulation
/// only; its stream is not a cryptographic randomness source.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Uniform in `[0, 1)` with 53 random bits. `q=0` never draws a degraded
    /// task and `q=1` always does, for any seed.
    fn next_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1u64 << 53) as f64;
        (self.next_u64() >> 11) as f64 * SCALE
    }
}

// ---------------------------------------------------------------------------
// New-kind streams, anchor selection and degradation generators
// ---------------------------------------------------------------------------

const STREAM_UNIVERSE_TASK: &str = "universe-task";
const STREAM_FAMILY: &str = "family";
const STREAM_DISASTER: &str = "disaster";
const STREAM_RUN: &str = "run";
const STREAM_TRIAL: &str = "trial";
const STREAM_SELECTION: &str = "anchor-selection";

/// First eight digest bytes as a big-endian splitmix64 seed.
fn hashed_seed(material: &str) -> u64 {
    let digest = Sha256::digest(material.as_bytes());
    let mut head = [0u8; 8];
    head.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(head)
}

/// `sha256(purpose + "\n" + seed + "\n" + part0 + "\n" + ...)` as a splitmix64
/// seed. Distinct purposes give independent streams; the coordinates are
/// explicit, so a stream value never depends on `n` or on which anchor is in
/// scope.
fn stream_seed(purpose: &str, seed: &str, parts: &[usize]) -> u64 {
    let mut material = String::new();
    material.push_str(purpose);
    material.push('\n');
    material.push_str(seed);
    for part in parts {
        material.push('\n');
        material.push_str(&part.to_string());
    }
    hashed_seed(&material)
}

/// `family(i) = i mod family_count`, the structural stand-in for a real task
/// pool.
fn family_of(universe_index: usize, family_count: usize) -> usize {
    universe_index % family_count
}

/// Size of `family` out of `family_count`: the first `universe_n mod
/// family_count` families hold `ceil(universe_n / family_count)` tasks, the
/// rest `floor`. Used by the module tests and by the family composition
/// contract.
#[cfg(test)]
fn family_size(universe_n: usize, family_count: usize, family: usize) -> usize {
    let base = universe_n / family_count;
    if family < universe_n % family_count {
        base + 1
    } else {
        base
    }
}

/// Uniform for one universe task, keyed only on `(seed, replicate, index)`.
fn universe_uniform(seed: &str, replicate: usize, universe_index: usize) -> f64 {
    let mut rng = SplitMix64::new(stream_seed(
        STREAM_UNIVERSE_TASK,
        seed,
        &[replicate, universe_index],
    ));
    rng.next_f64()
}

/// Uniform for one family effect, keyed only on `(seed, replicate, family)`.
fn family_uniform(seed: &str, replicate: usize, family: usize) -> f64 {
    let mut rng = SplitMix64::new(stream_seed(STREAM_FAMILY, seed, &[replicate, family]));
    rng.next_f64()
}

/// Uniform for one nested run's regime, keyed only on `(seed, replicate, run)`.
fn run_uniform(seed: &str, replicate: usize, run: usize) -> f64 {
    let mut rng = SplitMix64::new(stream_seed(STREAM_RUN, seed, &[replicate, run]));
    rng.next_f64()
}

/// Uniform for one `(task, run)` trial, keyed on
/// `(seed, replicate, universe_index, run)`.
fn trial_uniform(seed: &str, replicate: usize, universe_index: usize, run: usize) -> f64 {
    let mut rng = SplitMix64::new(stream_seed(
        STREAM_TRIAL,
        seed,
        &[replicate, universe_index, run],
    ));
    rng.next_f64()
}

/// The disaster stream for one replicate: draw `disaster_prob` first, then the
/// site. Both draws come from the same `(seed, replicate)` stream, and the
/// site is independent of the anchor set.
fn disaster_rng(seed: &str, replicate: usize) -> SplitMix64 {
    SplitMix64::new(stream_seed(STREAM_DISASTER, seed, &[replicate]))
}

fn family_effects(
    seed: &str,
    family_count: usize,
    affected_family_prob: f64,
    replicate: usize,
) -> Vec<bool> {
    (0..family_count)
        .map(|family| family_uniform(seed, replicate, family) < affected_family_prob)
        .collect()
}

fn task_degraded_m3(
    seed: &str,
    replicate: usize,
    universe_index: usize,
    family_count: usize,
    affected: &[bool],
    q_low: f64,
    q_high: f64,
) -> bool {
    let threshold = if affected[family_of(universe_index, family_count)] {
        q_high
    } else {
        q_low
    };
    universe_uniform(seed, replicate, universe_index) < threshold
}

/// `true` when `failures` out of `run_count` trials count as a degraded task
/// under `aggregation`. `majority_fail` is strictly more than `run_count / 2`,
/// so an even-`run_count` tie is not a failure.
fn aggregate_failure(failures: usize, run_count: usize, aggregation: Aggregation) -> bool {
    match aggregation {
        Aggregation::AnyFail => failures > 0,
        Aggregation::MajorityFail => failures * 2 > run_count,
        Aggregation::AllFail => failures == run_count,
    }
}

/// The frozen anchor set `A(n)` for the request's selection mode, sorted
/// ascending so membership tests are cheap. `round_robin` and `fixed_ids` are
/// nested across `n`; `srs` is not.
fn anchor_indices(request: &SimRequest, n: usize) -> Vec<usize> {
    let selection = request
        .anchor_selection
        .expect("a new kind requires anchor_selection");
    let universe_n = request.universe_n.expect("a new kind requires universe_n");
    let mut anchor = match selection {
        AnchorSelection::RoundRobin => (0..n).collect(),
        AnchorSelection::FixedIds => request
            .anchor_order
            .as_ref()
            .expect("fixed_ids requires anchor_order")[..n]
            .to_vec(),
        AnchorSelection::Srs => {
            // Partial Fisher-Yates without replacement. The stream is keyed
            // on `(selection_seed, n)`, so the anchor does not depend on the
            // seed or on any model. A different n redraws the whole sample,
            // which is why SRS anchors do not nest.
            let selection_seed = request
                .selection_seed
                .as_deref()
                .expect("srs requires selection_seed");
            let mut indices: Vec<usize> = (0..universe_n).collect();
            let mut rng = SplitMix64::new(stream_seed(STREAM_SELECTION, selection_seed, &[n]));
            for position in 0..n {
                let remaining = universe_n - position;
                let pick = position + (rng.next_u64() % remaining as u64) as usize;
                indices.swap(position, pick);
            }
            indices.truncate(n);
            indices
        }
    };
    anchor.sort_unstable();
    anchor
}

fn new_kind_degraded(
    request: &SimRequest,
    model: &Model,
    anchor: &[usize],
    replicate: usize,
) -> usize {
    match model.kind {
        ModelKind::FamilyClustered => family_clustered_degraded(request, model, anchor, replicate),
        ModelKind::SingleDisaster => single_disaster_degraded(request, model, anchor, replicate),
        ModelKind::RunNoise => run_noise_degraded(request, model, anchor, replicate),
        ModelKind::Independent | ModelKind::FixedK => {
            unreachable!("legacy kinds are simulated inline")
        }
    }
}

fn family_clustered_degraded(
    request: &SimRequest,
    model: &Model,
    anchor: &[usize],
    replicate: usize,
) -> usize {
    let family_count = request
        .family_count
        .expect("family_clustered requires family_count");
    let affected_family_prob = model
        .affected_family_prob
        .expect("family_clustered has affected_family_prob");
    let q_low = model
        .family_q_low
        .expect("family_clustered has family_q_low");
    let q_high = model
        .family_q_high
        .expect("family_clustered has family_q_high");
    let affected = family_effects(&request.seed, family_count, affected_family_prob, replicate);
    anchor
        .iter()
        .filter(|&&task| {
            task_degraded_m3(
                &request.seed,
                replicate,
                task,
                family_count,
                &affected,
                q_low,
                q_high,
            )
        })
        .count()
}

fn single_disaster_degraded(
    request: &SimRequest,
    model: &Model,
    anchor: &[usize],
    replicate: usize,
) -> usize {
    let universe_n = request
        .universe_n
        .expect("single_disaster requires universe_n");
    let base_q = model.base_q.expect("single_disaster has base_q");
    let disaster_unit = model
        .disaster_unit
        .expect("single_disaster has disaster_unit");
    let disaster_prob = model
        .disaster_prob
        .expect("single_disaster has disaster_prob");
    // The degraded set is `base ∪ disaster unit`, so each anchor task is
    // counted once even when it is already base-degraded and also inside the
    // disaster unit. `base_degraded` is aligned with `anchor`.
    let base_degraded: Vec<bool> = anchor
        .iter()
        .map(|&task| universe_uniform(&request.seed, replicate, task) < base_q)
        .collect();
    let mut degraded = base_degraded.iter().filter(|&&flag| flag).count();
    let mut rng = disaster_rng(&request.seed, replicate);
    if rng.next_f64() < disaster_prob {
        let site = rng.next_f64();
        match disaster_unit {
            DisasterUnit::Task => {
                let location = ((site * universe_n as f64) as usize).min(universe_n - 1);
                if let Ok(index) = anchor.binary_search(&location)
                    && !base_degraded[index]
                {
                    degraded += 1;
                }
            }
            DisasterUnit::Family => {
                let family_count = request
                    .family_count
                    .expect("disaster_unit=family requires family_count");
                let location = ((site * family_count as f64) as usize).min(family_count - 1);
                degraded += anchor
                    .iter()
                    .zip(&base_degraded)
                    .filter(|&(&task, &base)| family_of(task, family_count) == location && !base)
                    .count();
            }
        }
    }
    debug_assert!(degraded <= anchor.len());
    degraded
}

fn run_noise_degraded(
    request: &SimRequest,
    model: &Model,
    anchor: &[usize],
    replicate: usize,
) -> usize {
    let run_count = model.run_count.expect("run_noise has run_count");
    let aggregation = model.aggregation.expect("run_noise has aggregation");
    let run_shift_prob = model.run_shift_prob.expect("run_noise has run_shift_prob");
    let q_low = model.run_q_low.expect("run_noise has run_q_low");
    let q_high = model.run_q_high.expect("run_noise has run_q_high");
    let regimes: Vec<bool> = (0..run_count)
        .map(|run| run_uniform(&request.seed, replicate, run) < run_shift_prob)
        .collect();
    anchor
        .iter()
        .filter(|&&task| {
            let mut failures = 0usize;
            for (run, shifted) in regimes.iter().enumerate() {
                let q = if *shifted { q_high } else { q_low };
                if trial_uniform(&request.seed, replicate, task, run) < q {
                    failures += 1;
                }
            }
            aggregate_failure(failures, run_count, aggregation)
        })
        .count()
}

// ---------------------------------------------------------------------------
// Exact one-sided binomial upper bound
// ---------------------------------------------------------------------------

/// Largest `p` in `[0, 1]` with `P(X <= degraded; n, p) >= alpha`, the exact
/// one-sided Clopper-Pearson upper limit. `degraded = 0` uses the closed form
/// `1 - alpha^(1/n)`; `degraded = n` returns 1; in between the CDF is summed
/// in log space and inverted by bisection. No normal approximation.
fn exact_upper_bound(degraded: usize, n: usize, alpha: f64) -> f64 {
    debug_assert!(n > 0);
    debug_assert!(degraded <= n);
    debug_assert!(alpha > 0.0 && alpha <= 0.5);
    if degraded == 0 {
        return 1.0 - alpha.powf(1.0 / n as f64);
    }
    if degraded == n {
        return 1.0;
    }
    let ln_alpha = alpha.ln();
    // Rounding in the log-sum-exp can land a true tie (`P == alpha`) on either
    // side of the comparison. The relative tolerance makes a tie pass, which
    // is what the documented `>=` contract requires.
    let tolerance = 1e-12 * ln_alpha.abs().max(1.0);
    let mut low = 0.0f64; // CDF >= alpha here
    let mut high = 1.0f64; // CDF < alpha here
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        if middle == low || middle == high {
            break;
        }
        if binomial_cdf_log(n, degraded, middle) >= ln_alpha - tolerance {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// `ln(P(X <= k; n, p))` for a binomial distribution, accumulated in log space
/// with a running scaled sum, so small probabilities do not underflow and no
/// probability is computed through a normal approximation.
fn binomial_cdf_log(n: usize, k: usize, p: f64) -> f64 {
    debug_assert!(n > 0);
    debug_assert!(k <= n);
    if p <= 0.0 {
        return 0.0; // P(X = 0) = 1
    }
    if p >= 1.0 {
        return if k == n { 0.0 } else { f64::NEG_INFINITY };
    }
    let ln_q = (1.0 - p).ln();
    let log_ratio = p.ln() - ln_q;
    // ln P(X = 0) = n ln(1 - p)
    let mut log_term = (n as f64) * ln_q;
    let mut max_log = log_term;
    let mut scaled_sum = 1.0f64;
    for i in 0..k {
        // P(X = i+1) / P(X = i) = (n - i) / (i + 1) * p / (1 - p)
        log_term += ((n - i) as f64).ln() - ((i + 1) as f64).ln() + log_ratio;
        if log_term > max_log {
            scaled_sum = scaled_sum * (max_log - log_term).exp() + 1.0;
            max_log = log_term;
        } else {
            scaled_sum += (log_term - max_log).exp();
        }
    }
    max_log + scaled_sum.ln()
}

/// Interval for one rate. `fixed_k` replicates are deterministic, so a Wilson
/// interval would be pseudoreplication; report the degenerate `[rate, rate]`.
fn rate_interval(count: usize, total: usize, deterministic: bool) -> RateInterval {
    if deterministic {
        let rate = ratio(count, total);
        RateInterval {
            low: rate,
            high: rate,
        }
    } else {
        wilson_interval(count, total)
    }
}

/// Wilson score interval for `count / total`, clamped to `[0, 1]`. Bounds
/// within `1e-12` of 0 or 1 are snapped exactly, so float noise does not
/// serialize as values like `5.55e-17`.
fn wilson_interval(count: usize, total: usize) -> RateInterval {
    debug_assert!(total > 0);
    let total = total as f64;
    let p = count as f64 / total;
    let z2 = WILSON_Z * WILSON_Z;
    let denominator = 1.0 + z2 / total;
    let center = (p + z2 / (2.0 * total)) / denominator;
    let half = WILSON_Z * (p * (1.0 - p) / total + z2 / (4.0 * total * total)).sqrt() / denominator;
    RateInterval {
        low: snap_probability((center - half).clamp(0.0, 1.0)),
        high: snap_probability((center + half).clamp(0.0, 1.0)),
    }
}

fn snap_probability(value: f64) -> f64 {
    if value.abs() < 1e-12 {
        0.0
    } else if (value - 1.0).abs() < 1e-12 {
        1.0
    } else {
        value
    }
}

// ---------------------------------------------------------------------------
// Digest, canonical JSON and caveats
// ---------------------------------------------------------------------------

fn request_digest(request: &SimRequest) -> String {
    let models: Vec<Value> = request
        .models
        .iter()
        .map(|model| match model.kind {
            ModelKind::Independent => json!({
                "id": model.id,
                "kind": model.kind.as_str(),
                "q": model.q,
            }),
            ModelKind::FixedK => json!({
                "id": model.id,
                "kind": model.kind.as_str(),
                "k": model.k,
            }),
            ModelKind::FamilyClustered => json!({
                "id": model.id,
                "kind": model.kind.as_str(),
                "affected_family_prob": model.affected_family_prob,
                "family_q_low": model.family_q_low,
                "family_q_high": model.family_q_high,
            }),
            ModelKind::SingleDisaster => json!({
                "id": model.id,
                "kind": model.kind.as_str(),
                "base_q": model.base_q,
                "disaster_unit": model.disaster_unit.map(DisasterUnit::as_str),
                "disaster_prob": model.disaster_prob,
            }),
            ModelKind::RunNoise => json!({
                "id": model.id,
                "kind": model.kind.as_str(),
                "run_count": model.run_count,
                "aggregation": model.aggregation.map(Aggregation::as_str),
                "run_shift_prob": model.run_shift_prob,
                "run_q_low": model.run_q_low,
                "run_q_high": model.run_q_high,
            }),
        })
        .collect();
    let mut value = json!({
        "schema_version": request.schema_version,
        "seed": request.seed,
        "replicates": request.replicates,
        "alpha": request.alpha,
        "n_values": request.n_values,
        "delta_pp": request.delta_pp,
        "rules": request.rules.iter().map(|rule| rule.as_str()).collect::<Vec<_>>(),
        "models": models,
    });
    // New request-level fields follow the same conditional-insertion rule as
    // `min_anchor_n`: absent means no key, never a null. `anchor_order` is an
    // ordered array; canonical JSON sorts object keys only, so the order is
    // part of the digest.
    if let Some(min_anchor_n) = request.min_anchor_n {
        value["min_anchor_n"] = json!(min_anchor_n);
    }
    if let Some(universe_n) = request.universe_n {
        value["universe_n"] = json!(universe_n);
    }
    if let Some(family_count) = request.family_count {
        value["family_count"] = json!(family_count);
    }
    if let Some(anchor_selection) = request.anchor_selection {
        value["anchor_selection"] = json!(anchor_selection.as_str());
    }
    if let Some(selection_seed) = &request.selection_seed {
        value["selection_seed"] = json!(selection_seed);
    }
    if let Some(anchor_order) = &request.anchor_order {
        value["anchor_order"] = json!(anchor_order);
    }
    sha256_hex(canonical_json(&value).as_bytes())
}

fn caveats(request: &SimRequest) -> Vec<String> {
    let mut caveats = legacy_caveats();
    let has_new_kind = request.models.iter().any(|model| model.kind.is_new());
    let has_legacy_kind = request.models.iter().any(|model| !model.kind.is_new());
    if has_new_kind {
        caveats.extend(new_kind_caveats());
        if has_legacy_kind {
            caveats.push(
                "mixed_kinds_are_not_cross_model_paired: this request mixes legacy (independent/fixed_k) and new-kind models. Legacy streams are keyed on (seed, n, replicate) while new kinds use n-invariant purpose streams, so legacy and new-kind cells are not common-random-number paired. Only cells drawing from the same stream share randomness, and CRN is not a variance guarantee across structurally different models."
                    .to_string(),
            );
        }
    }
    caveats
}

fn legacy_caveats() -> Vec<String> {
    vec![
        "simulation_not_measurement: every count comes from a deterministic pseudo-random simulation of injected models. It is not a measurement of any real model or task set and must not be cited as an observed pass, degradation or rejection rate.".to_string(),
        "models_are_injected_assumptions: independent q and fixed_k are assumed degradation mechanisms, not fitted or estimated parameters. The reported rates are exactly as good as those assumptions and inherit their bias.".to_string(),
        "thresholds_are_inputs_not_signed: alpha, delta_pp, n_values and rules are request inputs, not owner-signed RES-1 thresholds. This command cannot sign, ratify or change a threshold; the output only shows what the supplied thresholds would do under the supplied models.".to_string(),
        "not_a_power_proof: Monte Carlo rates with Wilson intervals describe this simulated ensemble only. They are not a power calculation, not a guarantee that a real effect would be detected, and not evidence for any claim grade.".to_string(),
        "point_or_upper_is_literal_t03_row: `point_or_upper_rejects` encodes the literal S2 T-03 rule row (REJECT iff upper > delta_pp) and has no C1 branch, so its c1_rate is always 0 and its c2_rate is only C2-eligible by that row. It is not the provisional T-03 assignment that puts point <= delta_pp < upper in C1, and no owner-signed rule variant exists yet.".to_string(),
        "min_anchor_n_is_display_only: when present, min_anchor_n only marks cells whose n is below it as below_min_anchor_n. It changes no simulated event, rate or decision, and it is not a threshold verdict.".to_string(),
    ]
}

fn new_kind_caveats() -> Vec<String> {
    vec![
        "family_clustered_icc_is_declared_not_estimated: family_clustered injects a declared two-point family effect (affected_family_prob, family_q_low, family_q_high). The implied ICC and design effect are arithmetic consequences of those declared inputs, not estimates of any real family structure; with n <= family_count the count distribution is indistinguishable from independent(q = mixture mean). The family partition family(i) = i mod family_count is a structural stand-in, not a measured task pool.".to_string(),
        "single_disaster_is_uniform_single_site: single_disaster injects at most one disaster site per replicate, uniform over the selected unit (task or family), with severity fixed at 1. Real disasters may be multi-site, partial or non-uniform, and the reported hit rate is coverage of that injected site, not detection capability.".to_string(),
        "run_noise_k_reduces_measurement_variance_only: run_noise draws one shared regime per nested run and aggregates run_count trials per task. Raising run_count reduces measurement variance only; it does not enlarge the anchor sample, and run_count < 3 cannot identify an ICC.".to_string(),
        "cp_upper_is_iid_rule_under_overdispersion: the exact one-sided binomial upper bound assumes independent tasks. Under family_clustered or run_noise overdispersion it is anti-conservative for the anchor degradation rate; no corrected bound and no effective-n adjustment is implemented.".to_string(),
        "new_kind_intervals_are_replicate_level: every new kind reports Wilson intervals computed over replicates of the injected model, including the deterministic corners (affected_family_prob = 0, family_q_low = family_q_high, disaster_prob = 0, run_q_low = run_q_high = 0); fixed_k alone stays degenerate. These intervals summarise this simulated ensemble and are not confidence statements about a real task set.".to_string(),
        "universe_parameters_are_unsigned_inputs: universe_n, family_count, anchor_selection, selection_seed and anchor_order are request inputs, not owner-signed RES-1 values. SRS is not a probability sample of any real task universe, round_robin is not a probability sample at all, and fixed_ids only replays an externally recorded mapping. Family and anchor selection are not measured here, and no Monte Carlo rate in this report is a power proof.".to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Canonical JSON and hashing
// ---------------------------------------------------------------------------

fn canonical_json(value: &Value) -> String {
    let mut output = String::new();
    write_canonical(value, &mut output);
    output
}

fn write_canonical(value: &Value, output: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            output.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(
                    &serde_json::to_string(key).expect("JSON object key is serializable"),
                );
                output.push(':');
                let item = map
                    .get(key.as_str())
                    .expect("key came from the same object");
                write_canonical(item, output);
            }
            output.push('}');
        }
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_canonical(item, output);
            }
            output.push(']');
        }
        scalar => {
            output.push_str(&serde_json::to_string(scalar).expect("JSON scalar is serializable"))
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn exact_upper_bound_matches_independent_reference() {
        // Exact one-sided 95% Clopper-Pearson limits, reproduced from a direct
        // lgamma binomial CDF rather than this module's log-space recurrence.
        // The k>=2 and large-n rows pin the recurrence and its rescaling.
        for (n, k, expected) in [
            (5usize, 0usize, 0.450_719_728_346_941_2),
            (29, 0, 0.098_144_627_677_295_7),
            (5, 1, 0.657_408_318_001_138_7),
            (10, 1, 0.394_163_302_436_504_8),
            (29, 1, 0.153_392_024_526_182_3),
            (5, 2, 0.810_744_622_562_229_2),
            (10, 2, 0.506_901_301_063_202_3),
            (29, 10, 0.514_270_197_735_246_4),
            (1000, 999, 0.999_948_708_021_090_9),
        ] {
            approx(exact_upper_bound(k, n, 0.05), expected, 1e-9);
        }
        // alpha is a real input, not a hardcoded 0.05.
        approx(exact_upper_bound(0, 5, 0.01), 0.601_892_829_446_502_7, 1e-9);
    }

    #[test]
    fn binomial_cdf_log_survives_underflowing_terms() {
        // P(X <= 1; 1000, 0.5) = 1001 * 2^-1000, which underflows to 0 in
        // direct probability space; the log-space accumulator keeps it.
        approx(
            binomial_cdf_log(1000, 1, 0.5),
            1000.0 * 0.5f64.ln() + 1001f64.ln(),
            1e-9,
        );
    }

    #[test]
    fn wilson_interval_matches_reference_values() {
        let zero = wilson_interval(0, 200);
        assert_eq!(zero.low, 0.0);
        approx(zero.high, 0.018_845_326_377_266_575, 1e-12);
        let mid = wilson_interval(150, 200);
        approx(mid.low, 0.685_659_016_879_541_7, 1e-12);
        approx(mid.high, 0.804_918_319_931_824_9, 1e-12);
    }

    #[test]
    fn fixed_k_rate_interval_is_degenerate() {
        let deterministic = rate_interval(7, 10, true);
        assert_eq!(deterministic.low, 0.7);
        assert_eq!(deterministic.high, 0.7);
        let sampled = rate_interval(7, 10, false);
        assert!(sampled.low < 0.7 && sampled.high > 0.7);
    }

    #[test]
    fn alpha_at_most_half_keeps_upper_above_point() {
        for n in [1usize, 2, 5, 10, 29] {
            for k in 0..=n {
                let point = k as f64 / n as f64;
                for alpha in [0.5, 0.25, 0.05, 0.01] {
                    let upper = exact_upper_bound(k, n, alpha);
                    assert!(
                        upper >= point - 1e-12,
                        "n={n} k={k} alpha={alpha}: upper {upper} < point {point}"
                    );
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // New-kind streams, anchors and degradation generators
    // -----------------------------------------------------------------------

    fn model_stub(id: &str, kind: ModelKind) -> Model {
        Model {
            id: id.to_string(),
            kind,
            q: None,
            k: None,
            affected_family_prob: None,
            family_q_low: None,
            family_q_high: None,
            base_q: None,
            disaster_unit: None,
            disaster_prob: None,
            run_count: None,
            aggregation: None,
            run_shift_prob: None,
            run_q_low: None,
            run_q_high: None,
        }
    }

    fn family_clustered_model(id: &str, pi: f64, q_low: f64, q_high: f64) -> Model {
        let mut model = model_stub(id, ModelKind::FamilyClustered);
        model.affected_family_prob = Some(pi);
        model.family_q_low = Some(q_low);
        model.family_q_high = Some(q_high);
        model
    }

    fn single_disaster_model(id: &str, base_q: f64, prob: f64) -> Model {
        let mut model = model_stub(id, ModelKind::SingleDisaster);
        model.base_q = Some(base_q);
        model.disaster_unit = Some(DisasterUnit::Task);
        model.disaster_prob = Some(prob);
        model
    }

    fn run_noise_model(
        id: &str,
        run_count: usize,
        aggregation: Aggregation,
        shift: f64,
        q_low: f64,
        q_high: f64,
    ) -> Model {
        let mut model = model_stub(id, ModelKind::RunNoise);
        model.run_count = Some(run_count);
        model.aggregation = Some(aggregation);
        model.run_shift_prob = Some(shift);
        model.run_q_low = Some(q_low);
        model.run_q_high = Some(q_high);
        model
    }

    fn request_with(models: Vec<Model>, n_values: Vec<usize>, universe_n: usize) -> SimRequest {
        SimRequest {
            schema_version: REQUEST_SCHEMA.to_string(),
            seed: "stream-test-seed".to_string(),
            replicates: 1,
            alpha: 0.05,
            n_values,
            delta_pp: vec![10.0],
            rules: vec![Rule::PointOnlyRejects],
            models,
            min_anchor_n: None,
            universe_n: Some(universe_n),
            family_count: Some(4),
            anchor_selection: Some(AnchorSelection::RoundRobin),
            selection_seed: None,
            anchor_order: None,
        }
    }

    fn sample_variance(values: &[f64]) -> f64 {
        let len = values.len();
        assert!(len > 1, "need at least two samples");
        let mean = values.iter().sum::<f64>() / len as f64;
        values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (len - 1) as f64
    }

    #[test]
    fn m3_family_composition_is_ceil_floor() {
        // Round-robin anchor {0, .., n-1}: family j holds ceil((n - j) / F)
        // of those indices.
        let mut request = request_with(
            vec![family_clustered_model("m3", 0.5, 0.0, 1.0)],
            vec![5, 2],
            12,
        );
        request.family_count = Some(3);
        for (n, expected) in [(5usize, vec![2usize, 2, 1]), (2, vec![1, 1, 0])] {
            let anchor = anchor_indices(&request, n);
            let composition: Vec<usize> = (0..3)
                .map(|family| {
                    anchor
                        .iter()
                        .filter(|&&task| family_of(task, 3) == family)
                        .count()
                })
                .collect();
            assert_eq!(composition, expected, "F=3 n={n}");
        }
        request.family_count = Some(4);
        for (n, expected) in [
            (4usize, vec![1usize, 1, 1, 1]),
            (2, vec![1, 1, 0, 0]),
            (1, vec![1, 0, 0, 0]),
            (0, vec![0, 0, 0, 0]),
        ] {
            let anchor = anchor_indices(&request, n);
            let composition: Vec<usize> = (0..4)
                .map(|family| {
                    anchor
                        .iter()
                        .filter(|&&task| family_of(task, 4) == family)
                        .count()
                })
                .collect();
            assert_eq!(composition, expected, "F=4 n={n}");
        }
        // Family sizes follow the ceil/floor rule on the universe too.
        assert_eq!(family_size(12, 4, 0), 3);
        assert_eq!(family_size(12, 4, 3), 3);
        assert_eq!(family_size(13, 4, 0), 4);
        assert_eq!(family_size(13, 4, 1), 3);
        assert_eq!(family_size(13, 4, 3), 3);
        // represented_families = min(n, F) under round-robin.
        for n in [1usize, 2, 3, 4, 5] {
            let anchor = anchor_indices(&request, n);
            let represented = (0..4)
                .filter(|&family| anchor.iter().any(|&task| family_of(task, 4) == family))
                .count();
            assert_eq!(represented, n.min(4));
        }
    }

    #[test]
    fn m5_majority_tie_rule() {
        // K=2: only two failures out of two are a failure; 1 is a tie.
        for failures in 0..=2 {
            assert_eq!(
                aggregate_failure(failures, 2, Aggregation::MajorityFail),
                failures == 2
            );
            assert_eq!(
                aggregate_failure(failures, 2, Aggregation::MajorityFail),
                aggregate_failure(failures, 2, Aggregation::AllFail)
            );
        }
        // K=3: strictly more than 1.5 failures.
        for failures in 0..=3 {
            assert_eq!(
                aggregate_failure(failures, 3, Aggregation::MajorityFail),
                failures >= 2
            );
        }
        // K=1: every aggregation coincides with the single trial.
        for failures in 0..=1 {
            let any = aggregate_failure(failures, 1, Aggregation::AnyFail);
            assert_eq!(any, failures == 1);
            assert_eq!(
                any,
                aggregate_failure(failures, 1, Aggregation::MajorityFail)
            );
            assert_eq!(any, aggregate_failure(failures, 1, Aggregation::AllFail));
        }
    }

    #[test]
    fn universe_uniforms_are_n_invariant() {
        // The universe stream has no n coordinate: the same (seed, replicate,
        // index) yields the same uniform whatever n or anchor is in scope.
        let models = vec![family_clustered_model("m3", 0.4, 0.2, 0.8)];
        let small = request_with(models.clone(), vec![5], 29);
        let large = request_with(models, vec![29], 29);
        let anchor_small = anchor_indices(&small, 5);
        let anchor_large = anchor_indices(&large, 29);
        for replicate in 0..50 {
            for index in 0..5 {
                assert_eq!(
                    universe_uniform(&small.seed, replicate, index),
                    universe_uniform(&large.seed, replicate, index)
                );
            }
            let k_small =
                family_clustered_degraded(&small, &small.models[0], &anchor_small, replicate);
            // Recompute the small-n count from the large request's streams.
            let family_count = 4;
            let affected = family_effects(&large.seed, family_count, 0.4, replicate);
            let recomputed = anchor_small
                .iter()
                .filter(|&&task| {
                    task_degraded_m3(
                        &large.seed,
                        replicate,
                        task,
                        family_count,
                        &affected,
                        0.2,
                        0.8,
                    )
                })
                .count();
            assert_eq!(k_small, recomputed);
            let k_large =
                family_clustered_degraded(&large, &large.models[0], &anchor_large, replicate);
            assert!(k_small <= k_large);
        }
    }

    #[test]
    fn nested_anchor_counts_are_monotone_in_n() {
        let request = request_with(
            vec![family_clustered_model("m3", 0.5, 0.1, 0.9)],
            vec![5, 10, 29],
            29,
        );
        let model = &request.models[0];
        let small = anchor_indices(&request, 5);
        let middle = anchor_indices(&request, 10);
        let large = anchor_indices(&request, 29);
        for replicate in 0..100 {
            let k_small = family_clustered_degraded(&request, model, &small, replicate);
            let k_middle = family_clustered_degraded(&request, model, &middle, replicate);
            let k_large = family_clustered_degraded(&request, model, &large, replicate);
            assert!(
                k_small <= k_middle && k_middle <= k_large,
                "replicate {replicate}: {k_small} <= {k_middle} <= {k_large}"
            );
        }
    }

    #[test]
    fn selection_seed_changes_anchor_not_degradation_set() {
        let models = vec![family_clustered_model("m3", 0.3, 0.1, 0.9)];
        let mut first = request_with(models.clone(), vec![5], 29);
        first.anchor_selection = Some(AnchorSelection::Srs);
        first.selection_seed = Some("selection-alpha".to_string());
        let mut second = request_with(models, vec![5], 29);
        second.anchor_selection = Some(AnchorSelection::Srs);
        second.selection_seed = Some("selection-beta".to_string());
        let first_anchor = anchor_indices(&first, 5);
        let second_anchor = anchor_indices(&second, 5);
        assert_ne!(first_anchor, second_anchor);
        let family_count = 4;
        for replicate in 0..50 {
            let affected = family_effects(&first.seed, family_count, 0.3, replicate);
            let degraded_first: Vec<usize> = (0..29)
                .filter(|&task| {
                    task_degraded_m3(
                        &first.seed,
                        replicate,
                        task,
                        family_count,
                        &affected,
                        0.1,
                        0.9,
                    )
                })
                .collect();
            let degraded_second: Vec<usize> = (0..29)
                .filter(|&task| {
                    task_degraded_m3(
                        &second.seed,
                        replicate,
                        task,
                        family_count,
                        &affected,
                        0.1,
                        0.9,
                    )
                })
                .collect();
            assert_eq!(degraded_first, degraded_second);
        }
    }

    #[test]
    fn zero_effect_models_share_degradation_stream() {
        let request = request_with(
            vec![
                family_clustered_model("m3", 0.0, 0.35, 0.35),
                single_disaster_model("m4", 0.35, 0.0),
            ],
            vec![6],
            12,
        );
        let anchor = anchor_indices(&request, 6);
        for replicate in 0..100 {
            let m3 = family_clustered_degraded(&request, &request.models[0], &anchor, replicate);
            let m4 = single_disaster_degraded(&request, &request.models[1], &anchor, replicate);
            assert_eq!(m3, m4, "replicate {replicate}");
        }
    }

    #[test]
    fn m3_count_variance_matches_design_effect() {
        // N=12, F=4, n=6: families 0 and 1 hold two anchors each. With
        // mu = 0.25 and rho = 0.28 the count variance is
        // n*mu*(1-mu) + sum_j k_j*(k_j-1)*rho*mu*(1-mu) = 1.335, above the
        // independent 1.125.
        let request = request_with(
            vec![family_clustered_model("m3", 0.3, 0.1, 0.6)],
            vec![6],
            12,
        );
        let model = &request.models[0];
        let anchor = anchor_indices(&request, 6);
        let counts: Vec<f64> = (0..10_000)
            .map(|replicate| family_clustered_degraded(&request, model, &anchor, replicate) as f64)
            .collect();
        let sampled = sample_variance(&counts);
        let mean = 0.25;
        let rho = 0.3 * 0.7 * (0.6 - 0.1) * (0.6 - 0.1) / (mean * (1.0 - mean));
        let expected =
            6.0 * mean * (1.0 - mean) + (2.0 * 1.0 + 2.0 * 1.0) * rho * mean * (1.0 - mean);
        approx(expected, 1.335, 1e-12);
        assert!(
            (sampled - expected).abs() <= 0.08 * expected,
            "sampled variance {sampled} is not within 8% of {expected}"
        );
        // The overdispersion is a real distinction from independent(mu).
        assert!(sampled > 6.0 * mean * (1.0 - mean) * 1.05);
    }

    #[test]
    fn m3_pi_one_and_equal_thresholds_reduce_to_independent() {
        // pi=1 makes every family affected, so every task degrades at
        // q_high and the count is Bin(n, q_high). q_low=q_high makes the
        // family effect irrelevant at q_low, so the count is Bin(n, q_low).
        // Both reduce to independent(q) in mean and count variance.
        for (pi, q_low, q_high, q_reduced) in [(1.0, 0.1, 0.4, 0.4), (0.5, 0.3, 0.3, 0.3)] {
            let request = request_with(
                vec![family_clustered_model("m3", pi, q_low, q_high)],
                vec![10],
                12,
            );
            let model = &request.models[0];
            let anchor = anchor_indices(&request, 10);
            let counts: Vec<f64> = (0..10_000)
                .map(|replicate| {
                    family_clustered_degraded(&request, model, &anchor, replicate) as f64
                })
                .collect();
            let sampled_mean = counts.iter().sum::<f64>() / counts.len() as f64;
            let expected_mean = 10.0 * q_reduced;
            let mean_se = (10.0 * q_reduced * (1.0 - q_reduced) / counts.len() as f64).sqrt();
            assert!(
                (sampled_mean - expected_mean).abs() <= 4.0 * mean_se,
                "pi={pi}: mean {sampled_mean} outside 4 SE of {expected_mean}"
            );
            let sampled = sample_variance(&counts);
            let expected = 10.0 * q_reduced * (1.0 - q_reduced);
            assert!(
                (sampled - expected).abs() <= 0.08 * expected,
                "pi={pi}: sampled variance {sampled} is not within 8% of {expected}"
            );
        }
    }

    #[test]
    fn m5_count_variance_matches_regime_mixture() {
        // K=1, n=10, q_low=0.1, q_high=0.7, rho=0.3: q_bar=0.28 and
        // Var(k) = n*q_bar*(1-q_bar) + n*(n-1)*rho*(1-rho)*(q_high-q_low)^2.
        let request = request_with(
            vec![run_noise_model(
                "m5",
                1,
                Aggregation::AnyFail,
                0.3,
                0.1,
                0.7,
            )],
            vec![10],
            12,
        );
        let model = &request.models[0];
        let anchor = anchor_indices(&request, 10);
        let counts: Vec<f64> = (0..10_000)
            .map(|replicate| run_noise_degraded(&request, model, &anchor, replicate) as f64)
            .collect();
        let sampled = sample_variance(&counts);
        let q_bar = 0.28;
        let expected = 10.0 * q_bar * (1.0 - q_bar) + 90.0 * 0.3 * 0.7 * (0.7 - 0.1) * (0.7 - 0.1);
        approx(expected, 8.82, 1e-12);
        assert!(
            (sampled - expected).abs() <= 0.08 * expected,
            "sampled variance {sampled} is not within 8% of {expected}"
        );
    }
}
