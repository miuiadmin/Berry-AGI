//! Cross-run comparison for ledger records (`--compare`).
//!
//! The comparison is an item-by-item diff of two ledger records from the same
//! suite: case count, suite-level claim grade and decision, and per-candidate
//! grade/decision rows. It deliberately does not compute a total score, a
//! ranking, a weighted aggregate, or an automatic best pick.
//!
//! A diff is only classified as improved/regressed when the two records have
//! the same `measurement_id`. `measurement_id` names the measurement inputs
//! (suite/case set/fixture version for demo suites; dataset file bytes,
//! predictions bytes, selected ids and executor labels for the tool suite) and
//! excludes grade and decision, so a result change on identical inputs is
//! comparable. For the tool suite, a different dataset revision, questions
//! digest, possible-answer digest, predictions digest or selected-id set marks
//! the pair `not_comparable`: the raw values are still shown, but no direction
//! is claimed and a C1 -> C0 change across different input bytes is not
//! reported as a regression. For the demo suites that execute Python (`real`,
//! `shared`, `isolated`, `selection`), a different target or a different known
//! Python interpreter also marks the pair `not_comparable`; a missing Python
//! probe stays a warning. `UNSCORED` means "not measured" and is never
//! ranked below `C0`; any axis with an `UNSCORED` side is reported as
//! `not_measured` and also makes the comparison not comparable. `NOT_RUN`
//! records are not written to the ledger; a hand-edited ledger carrying one is
//! rejected as an unknown grade or decision instead of being ranked as `C0`.
//!
//! Grade ordering is `C0 < C1 < C2 < C3 < C4`, with `REJECT` treated as the
//! special worst outcome rather than a rank: any grade -> `REJECT` is a
//! regression and `REJECT` -> any grade is an improvement. A suite- or
//! candidate-level claim-grade drop is a regression; a decision change
//! `ACCEPT` -> `REJECT` is a regression and `REJECT` -> `ACCEPT` is an
//! improvement. These classifications only apply when both values were
//! measured and the records are comparable.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ledger::{self, LedgerCandidate, LedgerRecord};

/// Schema label for the `--compare --json` payload.
pub const SCHEMA_VERSION: &str = "res0-ledger-compare-1";

/// Minimum number of characters required for a `--from`/`--to` run-id prefix.
pub const MIN_PREFIX_LEN: usize = 4;

/// Linear rank for the graded C-levels. `REJECT` is intentionally absent: it
/// is handled as the special worst outcome, not as a rank. `UNSCORED` is also
/// absent: it means "not measured" and must not be treated as a low grade.
pub fn grade_rank(value: &str) -> Option<u8> {
    match value {
        "C0" => Some(1),
        "C1" => Some(2),
        "C2" => Some(3),
        "C3" => Some(4),
        "C4" => Some(5),
        _ => None,
    }
}

/// Direction of a single-field comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaDirection {
    Improved,
    Unchanged,
    Regressed,
    /// Different values that the comparison does not classify as an
    /// improvement or a regression (for example a decision change from
    /// `ACCEPT` to an unknown non-UNSCORED value).
    Changed,
    /// One side is `UNSCORED`: the run was not measured, so no direction can
    /// be claimed. `UNSCORED` is not a grade below `C0`.
    NotMeasured,
    /// The records are not comparable on this axis (different case set,
    /// candidate set, fixture digest, tool version, or a candidate set change
    /// that makes the suite-level strongest grade non-comparable).
    NotComparable,
}

impl DeltaDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Improved => "improved",
            Self::Unchanged => "unchanged",
            Self::Regressed => "regressed",
            Self::Changed => "changed",
            Self::NotMeasured => "not_measured",
            Self::NotComparable => "not_comparable",
        }
    }
}

/// Claim-grade delta between the same suite field in two records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeDelta {
    pub from: String,
    pub to: String,
    pub direction: DeltaDirection,
}

impl GradeDelta {
    /// Human-readable `FROM -> TO (direction)` cell.
    pub fn label(&self) -> String {
        format!("{} -> {} ({})", self.from, self.to, self.direction.as_str())
    }
}

/// Decision delta between the same suite field in two records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionDelta {
    pub from: String,
    pub to: String,
    pub direction: DeltaDirection,
}

impl DecisionDelta {
    /// Human-readable `FROM -> TO (direction)` cell.
    pub fn label(&self) -> String {
        format!("{} -> {} ({})", self.from, self.to, self.direction.as_str())
    }
}

/// Case-count delta; a count change alone is reported but is not a regression.
/// A different case count also makes the two records not comparable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseCountDelta {
    pub from: usize,
    pub to: usize,
    pub delta: i64,
}

/// Whether a candidate id exists in one or both records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateStatus {
    Added,
    Removed,
    Retained,
}

/// Per-candidate diff. Added/removed candidates carry `None` on the missing
/// side and no grade/decision delta; retained candidates carry both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateDelta {
    pub id: String,
    pub status: CandidateStatus,
    pub from_grade: Option<String>,
    pub from_decision: Option<String>,
    pub to_grade: Option<String>,
    pub to_decision: Option<String>,
    pub grade: Option<GradeDelta>,
    pub decision: Option<DecisionDelta>,
}

/// Provenance fields shown next to a comparison. `fixture_digest` and
/// `orsi_version` feed demo-suite measurement ids, and `orsi_version` also
/// feeds the tool measurement id. For the Python-executing demo suites,
/// target and a known differing `python_version` are comparability keys; for
/// the pure-Rust toy suite they are warnings. `build_commit` is always a
/// warning because it may be `unknown`, and a missing Python probe stays a
/// warning instead of making the pair not comparable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceDelta {
    pub from_fixture_digest: String,
    pub to_fixture_digest: String,
    pub from_orsi_version: String,
    pub to_orsi_version: String,
    pub from_build_commit: String,
    pub to_build_commit: String,
    pub from_target: String,
    pub to_target: String,
    pub from_python_version: Option<String>,
    pub to_python_version: Option<String>,
    /// Non-fatal provenance differences. These do not change comparability.
    pub warnings: Vec<String>,
}

impl ProvenanceDelta {
    /// Whether any provenance field differs.
    pub fn changed(&self) -> bool {
        self.from_fixture_digest != self.to_fixture_digest
            || self.from_orsi_version != self.to_orsi_version
            || self.from_build_commit != self.to_build_commit
            || self.from_target != self.to_target
            || self.from_python_version != self.to_python_version
    }

    /// Human-readable provenance diff line.
    pub fn label(&self) -> String {
        format!(
            "fixture sha256 {} -> {}; orsi {} -> {}; build {} -> {}; target {} -> {}; python {} -> {}",
            short_digest(&self.from_fixture_digest),
            short_digest(&self.to_fixture_digest),
            self.from_orsi_version,
            self.to_orsi_version,
            self.from_build_commit,
            self.to_build_commit,
            self.from_target,
            self.to_target,
            self.from_python_version.as_deref().unwrap_or("unavailable"),
            self.to_python_version.as_deref().unwrap_or("unavailable"),
        )
    }
}

/// Comparison of two ledger records from the same suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub suite: String,
    pub from_run_id: String,
    pub to_run_id: String,
    pub from_measurement_id: String,
    pub to_measurement_id: String,
    /// Evidence tier stored on each ledger record. Mechanism tiers are
    /// synthetic/local demonstrations, not production retention/transfer
    /// evidence; a different spelling of the same tier is not a grade change.
    pub from_evidence_level: String,
    pub to_evidence_level: String,
    pub from_created_at_unix: u64,
    pub to_created_at_unix: u64,
    pub case_count: CaseCountDelta,
    pub claim_grade: GradeDelta,
    pub decision: DecisionDelta,
    pub candidates: Vec<CandidateDelta>,
    pub provenance: ProvenanceDelta,
    /// True when both records carry the same `measurement_id`, no `UNSCORED`
    /// side exists, and every axis could be compared.
    pub comparable: bool,
    /// Reasons the records are not comparable; empty exactly when `comparable`
    /// is true.
    pub not_comparable: Vec<String>,
    /// True when any suite-level or candidate-level grade dropped, or any
    /// suite-level or candidate-level decision changed `ACCEPT` -> `REJECT`,
    /// among axes that are comparable.
    pub regression: bool,
    /// Human-readable regression reasons; empty exactly when `regression` is
    /// false.
    pub regressions: Vec<String>,
}

/// Serialized `--compare --json` payload.
#[derive(Debug, Clone, Serialize)]
pub struct CompareReport {
    pub schema_version: &'static str,
    pub comparisons: Vec<Comparison>,
}

impl CompareReport {
    pub fn new(comparisons: Vec<Comparison>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            comparisons,
        }
    }

    pub fn has_regression(&self) -> bool {
        self.comparisons
            .iter()
            .any(|comparison| comparison.regression)
    }

    /// True when at least one comparison cannot support an
    /// improved/regressed claim. `--fail-on-regression` fails closed on this
    /// as well as on an actual regression.
    pub fn has_not_comparable(&self) -> bool {
        self.comparisons
            .iter()
            .any(|comparison| !comparison.comparable)
    }

    /// Whether the `--fail-on-regression` gate should exit non-zero.
    pub fn fail_closed(&self) -> bool {
        self.has_regression() || self.has_not_comparable()
    }
}

/// Typed `--compare` failures. Usage errors exit 2; ledger/data errors exit 1.
#[derive(Debug)]
pub enum CompareError {
    Ledger(ledger::LedgerError),
    /// `--from` was given without `--to`.
    FromWithoutTo,
    /// `--to` was given without `--from`.
    ToWithoutFrom,
    PrefixTooShort {
        flag: &'static str,
        value: String,
        min: usize,
    },
    RecordNotFound {
        flag: &'static str,
        prefix: String,
    },
    AmbiguousPrefix {
        flag: &'static str,
        prefix: String,
        matches: Vec<String>,
    },
    /// More than one ledger record carries the same exact `run_id`.
    DuplicateRunId {
        run_id: String,
        count: usize,
    },
    DifferentSuite {
        from_suite: String,
        to_suite: String,
    },
    /// `--suite` contradicts the suite of the `--from` or `--to` record.
    SuiteFilterMismatch {
        suite: String,
        record_suite: String,
    },
    SuiteNotFound {
        suite: String,
    },
    NotEnoughRecords {
        suite: String,
        found: usize,
    },
    /// `--from` and `--to` resolved to the same ledger record.
    SameRecord {
        run_id: String,
    },
    /// The `--from` record appears after the `--to` record in the ledger.
    FromAfterTo {
        from_run_id: String,
        to_run_id: String,
    },
    /// The `--from` record has a later `created_at_unix` than `--to`.
    TimestampOrderReversed {
        from_run_id: String,
        to_run_id: String,
        from_created_at_unix: u64,
        to_created_at_unix: u64,
    },
    /// A suite's ledger records are not in non-decreasing `created_at_unix`
    /// order, so "last two records" cannot be treated as "latest two".
    NonMonotonicSuiteTime {
        suite: String,
        previous_run_id: String,
        previous_created_at_unix: u64,
        run_id: String,
        created_at_unix: u64,
    },
    NoComparableSuite,
    UnknownGrade {
        run_id: String,
        value: String,
    },
    UnknownDecision {
        run_id: String,
        value: String,
    },
}

impl CompareError {
    /// 2 for command-line usage errors, 1 for ledger/data errors.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::FromWithoutTo
            | Self::ToWithoutFrom
            | Self::PrefixTooShort { .. }
            | Self::SuiteFilterMismatch { .. }
            | Self::SameRecord { .. }
            | Self::FromAfterTo { .. }
            | Self::TimestampOrderReversed { .. } => 2,
            Self::Ledger(_)
            | Self::RecordNotFound { .. }
            | Self::AmbiguousPrefix { .. }
            | Self::DuplicateRunId { .. }
            | Self::DifferentSuite { .. }
            | Self::SuiteNotFound { .. }
            | Self::NotEnoughRecords { .. }
            | Self::NonMonotonicSuiteTime { .. }
            | Self::NoComparableSuite
            | Self::UnknownGrade { .. }
            | Self::UnknownDecision { .. } => 1,
        }
    }
}

impl fmt::Display for CompareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ledger(error) => write!(formatter, "{error}"),
            Self::FromWithoutTo => write!(
                formatter,
                "--from requires --to; give both record prefixes or neither"
            ),
            Self::ToWithoutFrom => write!(
                formatter,
                "--to requires --from; give both record prefixes or neither"
            ),
            Self::PrefixTooShort { flag, value, min } => write!(
                formatter,
                "{flag} prefix {value:?} is too short; use at least {min} characters"
            ),
            Self::RecordNotFound { flag, prefix } => {
                write!(
                    formatter,
                    "{flag} prefix {prefix:?} matched no ledger record"
                )
            }
            Self::AmbiguousPrefix {
                flag,
                prefix,
                matches,
            } => write!(
                formatter,
                "{flag} prefix {prefix:?} is ambiguous; matches: {} (use a longer prefix)",
                matches.join(", ")
            ),
            Self::DuplicateRunId { run_id, count } => write!(
                formatter,
                "run_id {run_id:?} appears {count} times in the ledger; it must be a per-record identifier (an older ledger written before the run_nonce change, or a hand-edited ledger, can contain duplicates)"
            ),
            Self::DifferentSuite {
                from_suite,
                to_suite,
            } => write!(
                formatter,
                "--from and --to records belong to different suites ({from_suite} vs {to_suite}); records from different suites are not comparable"
            ),
            Self::SuiteFilterMismatch {
                suite,
                record_suite,
            } => write!(
                formatter,
                "--suite {suite:?} does not match the --from/--to record suite {record_suite:?}"
            ),
            Self::SuiteNotFound { suite } => {
                write!(formatter, "--suite {suite:?} matched no ledger record")
            }
            Self::NotEnoughRecords { suite, found } => write!(
                formatter,
                "suite {suite:?} has {found} record(s); a comparison needs at least two"
            ),
            Self::SameRecord { run_id } => write!(
                formatter,
                "--from and --to resolve to the same record {run_id}; a comparison needs two different runs (from must be the earlier record)"
            ),
            Self::FromAfterTo {
                from_run_id,
                to_run_id,
            } => write!(
                formatter,
                "--from record {from_run_id} appears after --to record {to_run_id} in the ledger; --from must be the earlier record"
            ),
            Self::TimestampOrderReversed {
                from_run_id,
                to_run_id,
                from_created_at_unix,
                to_created_at_unix,
            } => write!(
                formatter,
                "--from record {from_run_id} (created_at {from_created_at_unix}) is newer than --to record {to_run_id} (created_at {to_created_at_unix}); --from must be the earlier record"
            ),
            Self::NonMonotonicSuiteTime {
                suite,
                previous_run_id,
                previous_created_at_unix,
                run_id,
                created_at_unix,
            } => write!(
                formatter,
                "suite {suite:?} ledger order is not time order: {previous_run_id} (created_at {previous_created_at_unix}) precedes {run_id} (created_at {created_at_unix}); reorder or repair the timestamps before comparing by default, or select records with --from/--to"
            ),
            Self::NoComparableSuite => write!(
                formatter,
                "ledger has no suite with at least two records; nothing to compare"
            ),
            Self::UnknownGrade { run_id, value } => write!(
                formatter,
                "record {run_id} has unknown claim_grade {value:?}; known grades: UNSCORED, C0, C1, C2, C3, C4, REJECT"
            ),
            Self::UnknownDecision { run_id, value } => write!(
                formatter,
                "record {run_id} has unknown decision {value:?}; known decisions: ACCEPT, REJECT, UNSCORED (NOT_RUN is a summary status, never a ledger measurement)"
            ),
        }
    }
}

impl std::error::Error for CompareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ledger(error) => Some(error),
            _ => None,
        }
    }
}

/// Compare two ledger records from the same suite.
pub fn compare_records(from: &LedgerRecord, to: &LedgerRecord) -> Result<Comparison, CompareError> {
    if from.suite != to.suite {
        return Err(CompareError::DifferentSuite {
            from_suite: from.suite.clone(),
            to_suite: to.suite.clone(),
        });
    }
    if from.run_id == to.run_id {
        return Err(CompareError::SameRecord {
            run_id: from.run_id.clone(),
        });
    }

    let from_ids = candidate_id_set(from);
    let to_ids = candidate_id_set(to);
    let candidate_set_same = from_ids == to_ids;
    // `measurement_id` is the comparability key: it covers the demo suite's
    // case count, candidate-id set, fixture digest and tool version, and the
    // tool suite's BFCL category, dataset file digests, predictions digest,
    // selected ids, verifier/schema/scope/evidence labels and crate version.
    // Grade and decision are deliberately excluded so a result change on the
    // same measurement can be classified.
    let same_measurement = from.measurement_id == to.measurement_id;
    let environment_comparable = environment_comparable(from, to);
    let suite_comparable = same_measurement && environment_comparable;
    let is_tool = from.suite == "tool";

    let mut not_comparable = Vec::new();
    if !same_measurement {
        not_comparable.push(format!(
            "measurement_id differs ({} -> {}); the records measured different inputs",
            short_digest(&from.measurement_id),
            short_digest(&to.measurement_id)
        ));
        if is_tool {
            if from.tool_category() != to.tool_category() {
                not_comparable.push(format!(
                    "bfcl category differs ({} -> {}); the matcher semantics changed",
                    from.tool_category(),
                    to.tool_category()
                ));
            }
            if from.dataset_revision != to.dataset_revision {
                not_comparable.push(format!(
                    "dataset revision differs ({} -> {})",
                    from.dataset_revision.as_deref().unwrap_or("not supplied"),
                    to.dataset_revision.as_deref().unwrap_or("not supplied")
                ));
            }
            if from.questions_sha256 != to.questions_sha256 {
                not_comparable.push(format!(
                    "questions_sha256 differs ({} -> {}); the question bytes changed",
                    short_optional_digest(from.questions_sha256.as_deref()),
                    short_optional_digest(to.questions_sha256.as_deref())
                ));
            }
            if from.possible_answer_sha256 != to.possible_answer_sha256 {
                not_comparable.push(format!(
                    "possible_answer_sha256 differs ({} -> {}); the gold-answer bytes changed",
                    short_optional_digest(from.possible_answer_sha256.as_deref()),
                    short_optional_digest(to.possible_answer_sha256.as_deref())
                ));
            }
            if from.provenance.orsi_version != to.provenance.orsi_version {
                not_comparable.push(format!(
                    "tool executor orsi_version differs ({} -> {}); the evaluator build changed",
                    from.provenance.orsi_version, to.provenance.orsi_version
                ));
            }
            if from.predictions_sha256 != to.predictions_sha256 {
                not_comparable.push(format!(
                    "predictions_sha256 differs ({} -> {}); the scored predictions bytes changed",
                    short_optional_digest(from.predictions_sha256.as_deref()),
                    short_optional_digest(to.predictions_sha256.as_deref())
                ));
            }
            let from_selected = selected_id_set(from);
            let to_selected = selected_id_set(to);
            if from_selected != to_selected {
                not_comparable.push(format!(
                    "selected ids differ (from: [{}], to: [{}]); the sampled case set changed",
                    join_ids(&from_selected),
                    join_ids(&to_selected)
                ));
            }
        } else {
            if from.case_count != to.case_count {
                not_comparable.push(format!(
                    "case_count differs ({} -> {}); the case set changed",
                    from.case_count, to.case_count
                ));
            }
            if !candidate_set_same {
                not_comparable.push(format!(
                    "candidate set differs (from: [{}], to: [{}]); the suite-level strongest grade is not comparable",
                    join_ids(&from_ids),
                    join_ids(&to_ids)
                ));
            }
            if from.provenance.fixture_digest != to.provenance.fixture_digest {
                not_comparable.push(format!(
                    "provenance.fixture_digest differs ({} -> {}); the embedded fixture set changed",
                    short_digest(&from.provenance.fixture_digest),
                    short_digest(&to.provenance.fixture_digest)
                ));
            }
            if from.provenance.orsi_version != to.provenance.orsi_version {
                not_comparable.push(format!(
                    "provenance.orsi_version differs ({} -> {}); the evaluator build changed",
                    from.provenance.orsi_version, to.provenance.orsi_version
                ));
            }
        }
    }
    if !environment_comparable {
        let from_target = target_label(from);
        let to_target = target_label(to);
        if from_target != to_target {
            not_comparable.push(format!(
                "target differs ({from_target} -> {to_target}); the Python execution environment changed"
            ));
        }
        if python_versions_differ(from, to) {
            not_comparable.push(format!(
                "python_version differs ({} -> {}); the Python execution environment changed",
                from.provenance
                    .python_version
                    .as_deref()
                    .unwrap_or("unavailable"),
                to.provenance
                    .python_version
                    .as_deref()
                    .unwrap_or("unavailable")
            ));
        }
    }

    let claim_grade = grade_delta(
        &from.run_id,
        &to.run_id,
        &from.claim_grade,
        &to.claim_grade,
        suite_comparable,
    )?;
    let decision = decision_delta(
        &from.run_id,
        &to.run_id,
        &from.decision,
        &to.decision,
        suite_comparable,
    )?;
    let candidates = candidate_deltas(from, to, suite_comparable)?;

    if claim_grade.direction == DeltaDirection::NotMeasured {
        not_comparable.push(format!(
            "suite claim_grade is UNSCORED ({} -> {}); not measured, so no direction is claimed",
            claim_grade.from, claim_grade.to
        ));
    }
    if decision.direction == DeltaDirection::NotMeasured {
        not_comparable.push(format!(
            "suite decision is UNSCORED ({} -> {}); not measured, so no direction is claimed",
            decision.from, decision.to
        ));
    }
    for candidate in &candidates {
        if let Some(grade) = &candidate.grade
            && grade.direction == DeltaDirection::NotMeasured
        {
            not_comparable.push(format!(
                "candidate {} claim_grade is UNSCORED ({} -> {}); not measured",
                candidate.id, grade.from, grade.to
            ));
        }
        if let Some(candidate_decision) = &candidate.decision
            && candidate_decision.direction == DeltaDirection::NotMeasured
        {
            not_comparable.push(format!(
                "candidate {} decision is UNSCORED ({} -> {}); not measured",
                candidate.id, candidate_decision.from, candidate_decision.to
            ));
        }
    }

    let mut regressions = Vec::new();
    if claim_grade.direction == DeltaDirection::Regressed {
        regressions.push(format!(
            "suite claim_grade {} -> {}",
            claim_grade.from, claim_grade.to
        ));
    }
    if decision.direction == DeltaDirection::Regressed {
        regressions.push(format!(
            "suite decision {} -> {}",
            decision.from, decision.to
        ));
    }
    for candidate in &candidates {
        if let Some(grade) = &candidate.grade
            && grade.direction == DeltaDirection::Regressed
        {
            regressions.push(format!(
                "candidate {} claim_grade {} -> {}",
                candidate.id, grade.from, grade.to
            ));
        }
        if let Some(candidate_decision) = &candidate.decision
            && candidate_decision.direction == DeltaDirection::Regressed
        {
            regressions.push(format!(
                "candidate {} decision {} -> {}",
                candidate.id, candidate_decision.from, candidate_decision.to
            ));
        }
    }
    let regression = !regressions.is_empty();
    let comparable = not_comparable.is_empty();

    Ok(Comparison {
        suite: from.suite.clone(),
        from_run_id: from.run_id.clone(),
        to_run_id: to.run_id.clone(),
        from_measurement_id: from.measurement_id.clone(),
        to_measurement_id: to.measurement_id.clone(),
        from_evidence_level: from.evidence_level.clone(),
        to_evidence_level: to.evidence_level.clone(),
        from_created_at_unix: from.created_at_unix,
        to_created_at_unix: to.created_at_unix,
        case_count: CaseCountDelta {
            from: from.case_count,
            to: to.case_count,
            delta: to.case_count as i64 - from.case_count as i64,
        },
        claim_grade,
        decision,
        candidates,
        provenance: provenance_delta(from, to),
        comparable,
        not_comparable,
        regression,
        regressions,
    })
}

/// Read a ledger and build comparisons.
///
/// With `from` and `to`, exactly those two records are compared (prefix match,
/// at least [`MIN_PREFIX_LEN`] characters, both flags required). `--from` must
/// resolve to an earlier ledger record than `--to` and the two run ids must
/// differ; a same-pair or reversed pair is a usage error. `suite` must agree
/// with both records when combined with `--from`/`--to`.
///
/// Without `from`/`to`, each suite's latest comparable pair is compared. The
/// latest record is paired with the latest earlier record that has the same
/// `measurement_id`; if no such record exists, the last two records are
/// reported as not comparable rather than misclassified. Suites with fewer
/// than two records are skipped. Suite records must be in non-decreasing
/// `created_at_unix` order, otherwise the ledger is rejected as a data error.
pub fn load_and_compare(
    path: &Path,
    suite: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Vec<Comparison>, CompareError> {
    // Usage errors must be stable even when the ledger itself is unreadable.
    match (from, to) {
        (Some(from), Some(to)) => {
            for (flag, value) in [("--from", from), ("--to", to)] {
                if value.chars().count() < MIN_PREFIX_LEN {
                    return Err(CompareError::PrefixTooShort {
                        flag,
                        value: value.to_string(),
                        min: MIN_PREFIX_LEN,
                    });
                }
            }
        }
        (Some(_), None) => return Err(CompareError::FromWithoutTo),
        (None, Some(_)) => return Err(CompareError::ToWithoutFrom),
        (None, None) => {}
    }

    let records = ledger::read_records(path).map_err(CompareError::Ledger)?;
    check_duplicate_run_ids(&records)?;
    match (from, to) {
        (Some(from), Some(to)) => {
            let from_index = resolve_record(&records, "--from", from)?;
            let to_index = resolve_record(&records, "--to", to)?;
            let from_record = &records[from_index];
            let to_record = &records[to_index];

            if let Some(suite) = suite {
                if suite != from_record.suite {
                    return Err(CompareError::SuiteFilterMismatch {
                        suite: suite.to_string(),
                        record_suite: from_record.suite.clone(),
                    });
                }
                if suite != to_record.suite {
                    return Err(CompareError::SuiteFilterMismatch {
                        suite: suite.to_string(),
                        record_suite: to_record.suite.clone(),
                    });
                }
            }
            if from_record.suite != to_record.suite {
                return Err(CompareError::DifferentSuite {
                    from_suite: from_record.suite.clone(),
                    to_suite: to_record.suite.clone(),
                });
            }
            if from_index == to_index || from_record.run_id == to_record.run_id {
                return Err(CompareError::SameRecord {
                    run_id: from_record.run_id.clone(),
                });
            }
            if from_index > to_index {
                return Err(CompareError::FromAfterTo {
                    from_run_id: from_record.run_id.clone(),
                    to_run_id: to_record.run_id.clone(),
                });
            }
            if from_record.created_at_unix > to_record.created_at_unix {
                return Err(CompareError::TimestampOrderReversed {
                    from_run_id: from_record.run_id.clone(),
                    to_run_id: to_record.run_id.clone(),
                    from_created_at_unix: from_record.created_at_unix,
                    to_created_at_unix: to_record.created_at_unix,
                });
            }
            Ok(vec![compare_records(from_record, to_record)?])
        }
        (None, None) => compare_latest_pairs(&records, suite),
        (Some(_), None) => Err(CompareError::FromWithoutTo),
        (None, Some(_)) => Err(CompareError::ToWithoutFrom),
    }
}

fn compare_latest_pairs(
    records: &[LedgerRecord],
    suite: Option<&str>,
) -> Result<Vec<Comparison>, CompareError> {
    check_suite_time_order(records)?;
    if let Some(suite) = suite {
        let matching: Vec<&LedgerRecord> = records
            .iter()
            .filter(|record| record.suite == suite)
            .collect();
        return match matching.len() {
            0 => Err(CompareError::SuiteNotFound {
                suite: suite.to_string(),
            }),
            1 => Err(CompareError::NotEnoughRecords {
                suite: suite.to_string(),
                found: 1,
            }),
            _ => {
                let (from, to) = latest_comparable_pair(&matching);
                Ok(vec![compare_records(from, to)?])
            }
        };
    }

    // Group in order of first appearance.
    let mut groups: Vec<(&str, Vec<&LedgerRecord>)> = Vec::new();
    for record in records {
        match groups
            .iter_mut()
            .find(|(name, _)| *name == record.suite.as_str())
        {
            Some((_, group)) => group.push(record),
            None => groups.push((record.suite.as_str(), vec![record])),
        }
    }

    let mut comparisons = Vec::new();
    for (_, group) in groups {
        if group.len() >= 2 {
            let (from, to) = latest_comparable_pair(&group);
            comparisons.push(compare_records(from, to)?);
        }
    }
    if comparisons.is_empty() {
        return Err(CompareError::NoComparableSuite);
    }
    Ok(comparisons)
}

/// Pair the latest record with the latest earlier record that shares its
/// `measurement_id` and execution environment. If none exists, fall back to the
/// last two records; the resulting comparison is marked not comparable by
/// `compare_records`.
fn latest_comparable_pair<'a>(group: &[&'a LedgerRecord]) -> (&'a LedgerRecord, &'a LedgerRecord) {
    let last = group[group.len() - 1];
    for earlier in group[..group.len() - 1].iter().rev() {
        if same_comparability_key(earlier, last) {
            return (earlier, last);
        }
    }
    (group[group.len() - 2], last)
}

fn same_comparability_key(left: &LedgerRecord, right: &LedgerRecord) -> bool {
    left.suite == right.suite
        && left.measurement_id == right.measurement_id
        && environment_comparable(left, right)
}

/// Whether the execution environment is comparable. The pure-Rust toy suite
/// has no Python dependency, so target/interpreter differences are warnings.
/// The Python-executing demo suites require the same target and, when both
/// probes produced a value, the same interpreter. A missing probe stays
/// comparable and is reported as a warning instead of a hard failure.
fn environment_comparable(from: &LedgerRecord, to: &LedgerRecord) -> bool {
    if !crate::ledger::suite_executes_python(&from.suite) {
        return true;
    }
    target_label(from) == target_label(to) && !python_versions_differ(from, to)
}

fn target_label(record: &LedgerRecord) -> String {
    format!(
        "{}/{}",
        record.provenance.target_os, record.provenance.target_arch
    )
}

/// True only when both probes succeeded and disagree. One or two missing
/// probes are not a hard difference; they remain a provenance warning.
fn python_versions_differ(left: &LedgerRecord, right: &LedgerRecord) -> bool {
    match (
        &left.provenance.python_version,
        &right.provenance.python_version,
    ) {
        (Some(left), Some(right)) => left != right,
        _ => false,
    }
}

fn candidate_id_set(record: &LedgerRecord) -> BTreeSet<&str> {
    record
        .candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect()
}

fn selected_id_set(record: &LedgerRecord) -> BTreeSet<&str> {
    record.selected_ids.iter().map(String::as_str).collect()
}

fn join_ids(ids: &BTreeSet<&str>) -> String {
    if ids.is_empty() {
        return "-".to_string();
    }
    ids.iter().copied().collect::<Vec<_>>().join(", ")
}

fn check_duplicate_run_ids(records: &[LedgerRecord]) -> Result<(), CompareError> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for record in records {
        *counts.entry(record.run_id.as_str()).or_insert(0) += 1;
    }
    if let Some(record) = records
        .iter()
        .find(|record| counts.get(record.run_id.as_str()).copied().unwrap_or(0) > 1)
    {
        return Err(CompareError::DuplicateRunId {
            run_id: record.run_id.clone(),
            count: counts[record.run_id.as_str()],
        });
    }
    Ok(())
}

fn check_suite_time_order(records: &[LedgerRecord]) -> Result<(), CompareError> {
    let mut last: HashMap<&str, &LedgerRecord> = HashMap::new();
    for record in records {
        if let Some(previous) = last.get(record.suite.as_str())
            && record.created_at_unix < previous.created_at_unix
        {
            return Err(CompareError::NonMonotonicSuiteTime {
                suite: record.suite.clone(),
                previous_run_id: previous.run_id.clone(),
                previous_created_at_unix: previous.created_at_unix,
                run_id: record.run_id.clone(),
                created_at_unix: record.created_at_unix,
            });
        }
        last.insert(record.suite.as_str(), record);
    }
    Ok(())
}

fn resolve_record(
    records: &[LedgerRecord],
    flag: &'static str,
    prefix: &str,
) -> Result<usize, CompareError> {
    if prefix.chars().count() < MIN_PREFIX_LEN {
        return Err(CompareError::PrefixTooShort {
            flag,
            value: prefix.to_string(),
            min: MIN_PREFIX_LEN,
        });
    }
    let matches: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.run_id.starts_with(prefix))
        .map(|(index, _)| index)
        .collect();
    match matches.len() {
        0 => Err(CompareError::RecordNotFound {
            flag,
            prefix: prefix.to_string(),
        }),
        1 => Ok(matches[0]),
        _ => Err(CompareError::AmbiguousPrefix {
            flag,
            prefix: prefix.to_string(),
            matches: matches
                .iter()
                .map(|index| records[*index].run_id.clone())
                .collect(),
        }),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GradeClass {
    Unscored,
    Ranked(u8),
    Reject,
}

fn classify_grade(value: &str) -> Option<GradeClass> {
    match value {
        "UNSCORED" => Some(GradeClass::Unscored),
        "REJECT" => Some(GradeClass::Reject),
        _ => grade_rank(value).map(GradeClass::Ranked),
    }
}

/// Grade delta with `REJECT` as the special worst outcome. Any grade ->
/// `REJECT` regresses, `REJECT` -> any grade improves, and `REJECT` ->
/// `REJECT` is unchanged. The graded levels use the linear rank.
///
/// `UNSCORED` on either side is `not_measured` and never improved/regressed.
/// When `comparable` is false, differing values are `not_comparable` instead of
/// an improvement/regression claim.
fn grade_delta(
    from_run_id: &str,
    to_run_id: &str,
    from: &str,
    to: &str,
    comparable: bool,
) -> Result<GradeDelta, CompareError> {
    let from_class = classify_grade(from).ok_or_else(|| CompareError::UnknownGrade {
        run_id: from_run_id.to_string(),
        value: from.to_string(),
    })?;
    let to_class = classify_grade(to).ok_or_else(|| CompareError::UnknownGrade {
        run_id: to_run_id.to_string(),
        value: to.to_string(),
    })?;

    let direction = if from_class == GradeClass::Unscored || to_class == GradeClass::Unscored {
        DeltaDirection::NotMeasured
    } else if !comparable {
        if from == to {
            DeltaDirection::Unchanged
        } else {
            DeltaDirection::NotComparable
        }
    } else {
        match (from_class, to_class) {
            (GradeClass::Reject, GradeClass::Reject) => DeltaDirection::Unchanged,
            (GradeClass::Reject, GradeClass::Ranked(_)) => DeltaDirection::Improved,
            (GradeClass::Ranked(_), GradeClass::Reject) => DeltaDirection::Regressed,
            (GradeClass::Ranked(from_rank), GradeClass::Ranked(to_rank)) => {
                if to_rank > from_rank {
                    DeltaDirection::Improved
                } else if to_rank < from_rank {
                    DeltaDirection::Regressed
                } else {
                    DeltaDirection::Unchanged
                }
            }
            (GradeClass::Unscored, _) | (_, GradeClass::Unscored) => unreachable!(),
        }
    };

    Ok(GradeDelta {
        from: from.to_string(),
        to: to.to_string(),
        direction,
    })
}

/// Decision delta. `UNSCORED` on either side is `not_measured`. Only
/// `ACCEPT` <-> `REJECT` transitions are classified as a
/// regression/improvement; any other different pair is reported as `changed`
/// and does not by itself mark the comparison as a regression. When
/// `comparable` is false, differing values are `not_comparable`.
///
/// The decision axis is validated like the grade axis: only `ACCEPT`, `REJECT`
/// and `UNSCORED` are known. `NOT_RUN` is a summary status, not a ledger
/// measurement, so a hand-edited record carrying it is rejected instead of
/// being treated as a measured `C0` pair.
fn decision_delta(
    from_run_id: &str,
    to_run_id: &str,
    from: &str,
    to: &str,
    comparable: bool,
) -> Result<DecisionDelta, CompareError> {
    for (run_id, value) in [(from_run_id, from), (to_run_id, to)] {
        if !matches!(value, "ACCEPT" | "REJECT" | "UNSCORED") {
            return Err(CompareError::UnknownDecision {
                run_id: run_id.to_string(),
                value: value.to_string(),
            });
        }
    }
    let direction = if from == "UNSCORED" || to == "UNSCORED" {
        DeltaDirection::NotMeasured
    } else if from == to {
        DeltaDirection::Unchanged
    } else if !comparable {
        DeltaDirection::NotComparable
    } else if from == "REJECT" && to == "ACCEPT" {
        DeltaDirection::Improved
    } else if from == "ACCEPT" && to == "REJECT" {
        DeltaDirection::Regressed
    } else {
        DeltaDirection::Changed
    };
    Ok(DecisionDelta {
        from: from.to_string(),
        to: to.to_string(),
        direction,
    })
}

fn candidate_deltas(
    from: &LedgerRecord,
    to: &LedgerRecord,
    comparable: bool,
) -> Result<Vec<CandidateDelta>, CompareError> {
    let mut from_by_id: HashMap<&str, &LedgerCandidate> = HashMap::new();
    for candidate in &from.candidates {
        from_by_id.entry(candidate.id.as_str()).or_insert(candidate);
    }
    let mut to_by_id: HashMap<&str, &LedgerCandidate> = HashMap::new();
    for candidate in &to.candidates {
        to_by_id.entry(candidate.id.as_str()).or_insert(candidate);
    }

    let mut deltas = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for candidate in &from.candidates {
        let id = candidate.id.as_str();
        if !seen.insert(id) {
            continue;
        }
        match to_by_id.get(id) {
            Some(counterpart) => {
                let grade = grade_delta(
                    &from.run_id,
                    &to.run_id,
                    &candidate.grade,
                    &counterpart.grade,
                    comparable,
                )?;
                let decision = decision_delta(
                    &from.run_id,
                    &to.run_id,
                    &candidate.decision,
                    &counterpart.decision,
                    comparable,
                )?;
                deltas.push(CandidateDelta {
                    id: candidate.id.clone(),
                    status: CandidateStatus::Retained,
                    from_grade: Some(candidate.grade.clone()),
                    from_decision: Some(candidate.decision.clone()),
                    to_grade: Some(counterpart.grade.clone()),
                    to_decision: Some(counterpart.decision.clone()),
                    grade: Some(grade),
                    decision: Some(decision),
                });
            }
            None => {
                validate_candidate(from, candidate)?;
                deltas.push(CandidateDelta {
                    id: candidate.id.clone(),
                    status: CandidateStatus::Removed,
                    from_grade: Some(candidate.grade.clone()),
                    from_decision: Some(candidate.decision.clone()),
                    to_grade: None,
                    to_decision: None,
                    grade: None,
                    decision: None,
                });
            }
        }
    }
    for candidate in &to.candidates {
        let id = candidate.id.as_str();
        if !seen.insert(id) {
            continue;
        }
        validate_candidate(to, candidate)?;
        deltas.push(CandidateDelta {
            id: candidate.id.clone(),
            status: CandidateStatus::Added,
            from_grade: None,
            from_decision: None,
            to_grade: Some(candidate.grade.clone()),
            to_decision: Some(candidate.decision.clone()),
            grade: None,
            decision: None,
        });
    }
    Ok(deltas)
}

fn validate_candidate(
    record: &LedgerRecord,
    candidate: &LedgerCandidate,
) -> Result<(), CompareError> {
    classify_grade(&candidate.grade).ok_or_else(|| CompareError::UnknownGrade {
        run_id: record.run_id.clone(),
        value: candidate.grade.clone(),
    })?;
    if !matches!(
        candidate.decision.as_str(),
        "ACCEPT" | "REJECT" | "UNSCORED"
    ) {
        return Err(CompareError::UnknownDecision {
            run_id: record.run_id.clone(),
            value: candidate.decision.clone(),
        });
    }
    Ok(())
}

fn provenance_delta(from: &LedgerRecord, to: &LedgerRecord) -> ProvenanceDelta {
    let from_target = target_label(from);
    let to_target = target_label(to);
    let python_suite = crate::ledger::suite_executes_python(&from.suite);
    let mut warnings = Vec::new();
    if from.provenance.build_commit != to.provenance.build_commit {
        warnings.push(format!(
            "build_commit differs ({} -> {}); it is an unverified build-time declaration",
            from.provenance.build_commit, to.provenance.build_commit
        ));
    }
    if from_target != to_target && !python_suite {
        warnings.push(format!("target differs ({from_target} -> {to_target})"));
    }
    if from.provenance.python_version != to.provenance.python_version
        && !(python_suite && python_versions_differ(from, to))
    {
        warnings.push(format!(
            "python_version differs ({} -> {}); the probe may be unavailable on either side",
            from.provenance
                .python_version
                .as_deref()
                .unwrap_or("unavailable"),
            to.provenance
                .python_version
                .as_deref()
                .unwrap_or("unavailable")
        ));
    }
    ProvenanceDelta {
        from_fixture_digest: from.provenance.fixture_digest.clone(),
        to_fixture_digest: to.provenance.fixture_digest.clone(),
        from_orsi_version: from.provenance.orsi_version.clone(),
        to_orsi_version: to.provenance.orsi_version.clone(),
        from_build_commit: from.provenance.build_commit.clone(),
        to_build_commit: to.provenance.build_commit.clone(),
        from_target,
        to_target,
        from_python_version: from.provenance.python_version.clone(),
        to_python_version: to.provenance.python_version.clone(),
        warnings,
    }
}

fn short_digest(value: &str) -> &str {
    value.get(..16).unwrap_or(value)
}

fn short_optional_digest(value: Option<&str>) -> &str {
    value.map(short_digest).unwrap_or("not supplied")
}
