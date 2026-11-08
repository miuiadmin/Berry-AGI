//! RES-0 demo: a deterministic toy evaluator for self-improvement claims.
//!
//! The demo does not call a model. It applies a candidate skill patch to a small
//! rule engine, runs the same tasks with baseline and candidate, and reports
//! gain, retention, transfer, cost, and a claim grade.

pub mod evaluator;
pub mod fixtures;
pub mod model;
pub mod real_smoke;
