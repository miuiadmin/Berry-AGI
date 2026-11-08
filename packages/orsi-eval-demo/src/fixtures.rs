//! Demo fixtures are JSON so the standard and the test data are inspectable without Rust.

use crate::model::{Candidate, Skill, Task};
use crate::real_smoke::RealCase;

pub const TASKS_JSON: &str = include_str!("../fixtures/tasks.json");
pub const BASELINE_SKILL_JSON: &str = include_str!("../fixtures/baseline_skill.json");
pub const CANDIDATES_JSON: &str = include_str!("../fixtures/candidates.json");
pub const REAL_CASE_JSON: &str = include_str!("../fixtures/real/bigcodebench_0.json");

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
