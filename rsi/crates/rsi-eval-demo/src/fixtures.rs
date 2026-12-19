//! Demo fixtures are JSON so the standard and the test data are inspectable without Rust.

use crate::isolated_suite::{IsolatedSuite, IsolatedSuitePins};
use crate::model::{Candidate, Skill, Task};
use crate::real_smoke::{RealCase, RealSuite};
use crate::selection_suite::SelectionCandidate;
use crate::shared_suite::{SharedSuite, SharedSuitePins};

/// Define every embedded fixture once: constant name, stable provenance label
/// and source path. `FIXTURE_SOURCES` is generated from the same list, so
/// adding a fixture through this list updates `include_str!` and the provenance
/// digest together.
macro_rules! embedded_fixtures {
    ($(($constant:ident, $label:literal, $path:literal)),+ $(,)?) => {
        $(
            pub const $constant: &str = include_str!($path);
        )+

        /// Embedded fixtures covered by `fixture_digest`, in fixed order. The
        /// label is hashed together with the content so reordering or swapping
        /// files changes the digest even when the concatenated bytes would be
        /// identical.
        pub(crate) const FIXTURE_SOURCES: &[(&str, &str)] = &[
            $(($label, $constant)),+
        ];
    };
}

embedded_fixtures! {
    (TASKS_JSON, "tasks", "../fixtures/tasks.json"),
    (BASELINE_SKILL_JSON, "baseline_skill", "../fixtures/baseline_skill.json"),
    (CANDIDATES_JSON, "candidates", "../fixtures/candidates.json"),
    (REAL_CASE_JSON, "real_case", "../fixtures/real/bigcodebench_0.json"),
    (REAL_SUITE_JSON, "real_suite", "../fixtures/real/bigcodebench_suite.json"),
    (AIDER_TRANSFER_JSON, "aider_transfer", "../fixtures/real/aider_polyglot_transfer.json"),
    (SHARED_SUITE_JSON, "shared_suite", "../fixtures/shared/shared_suite.json"),
    (SHARED_SUITE_LOCK_JSON, "shared_suite_lock", "../fixtures/shared/shared_suite.lock.json"),
    (ISOLATED_SUITE_JSON, "isolated_suite", "../fixtures/shared/isolated_suite.json"),
    (ISOLATED_SUITE_LOCK_JSON, "isolated_suite_lock", "../fixtures/shared/isolated_suite.lock.json"),
    (ISOLATED_CANDIDATES_JSON, "isolated_candidates", "../fixtures/shared/isolated_candidates.json"),
}

pub fn tasks() -> Vec<Task> {
    serde_json::from_str(TASKS_JSON).expect("tasks fixture must be valid JSON")
}

pub fn baseline_skill() -> Skill {
    serde_json::from_str(BASELINE_SKILL_JSON).expect("baseline skill fixture must be valid JSON")
}

pub fn candidates() -> Vec<Candidate> {
    serde_json::from_str(CANDIDATES_JSON).expect("candidates fixture must be valid JSON")
}

pub fn candidate(id: &str) -> Candidate {
    candidates()
        .into_iter()
        .find(|candidate| candidate.id == id)
        .unwrap_or_else(|| panic!("candidate fixture {id} not found"))
}

pub fn real_case() -> RealCase {
    serde_json::from_str(REAL_CASE_JSON).expect("real case fixture must be valid JSON")
}

pub fn real_suite() -> RealSuite {
    serde_json::from_str(REAL_SUITE_JSON).expect("real suite fixture must be valid JSON")
}

pub fn aider_transfer() -> RealSuite {
    serde_json::from_str(AIDER_TRANSFER_JSON).expect("aider transfer fixture must be valid JSON")
}

pub fn shared_suite() -> SharedSuite {
    let mut suite: SharedSuite =
        serde_json::from_str(SHARED_SUITE_JSON).expect("shared suite fixture must be valid JSON");
    let pins: SharedSuitePins = serde_json::from_str(SHARED_SUITE_LOCK_JSON)
        .expect("shared suite lock file must be valid JSON");
    suite.pins = Some(pins);
    suite
}

pub fn isolated_suite() -> IsolatedSuite {
    let mut suite: IsolatedSuite = serde_json::from_str(ISOLATED_SUITE_JSON)
        .expect("isolated suite fixture must be valid JSON");
    let pins: IsolatedSuitePins = serde_json::from_str(ISOLATED_SUITE_LOCK_JSON)
        .expect("isolated suite lock file must be valid JSON");
    suite.pins = Some(pins);
    suite
}

pub fn isolated_candidates() -> Vec<SelectionCandidate> {
    serde_json::from_str(ISOLATED_CANDIDATES_JSON)
        .expect("isolated candidate fixture must be valid JSON")
}

pub fn combined_suite() -> RealSuite {
    let mut suite = real_suite();
    suite.cases.extend(aider_transfer().cases);
    suite.source =
        "BigCodeBench v0.1.4 + Exercism Python track (Aider Polyglot copy): split/verifier harness smoke"
            .to_string();
    suite.license = "Mixed: BigCodeBench Apache-2.0 + Exercism Python track MIT".to_string();
    suite.url = "https://huggingface.co/datasets/bigcode/bigcodebench + https://github.com/Aider-AI/polyglot-benchmark/tree/7e0611e77b54e2dea774cdc0aa00cf9f7ed6144f/python/exercises/practice".to_string();
    suite.notes = "12 gate + 6 anchor from BigCodeBench (gate baseline is the stub; anchor baseline equals the candidate canonical code, so retention is NOT_RUN); 4 Exercism Python cases from the Aider Polyglot copy are a runner smoke (stub baseline; complete_prompt is the code stub, per-case instructions are retained). Candidate is the per-case canonical solution, not a shared change.".to_string();
    suite.verifier =
        "benchmark-supplied unittest (BigCodeBench + Exercism snapshots; not candidate-owned)"
            .to_string();
    suite.independent_verifier = true;
    suite.same_source = true;
    suite.shared_change = false;
    suite
}
