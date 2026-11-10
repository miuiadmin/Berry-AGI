//! RES-0 demo: a deterministic toy evaluator for self-improvement claims.
//!
//! The demo does not call a model. It applies a candidate skill patch to a small
//! rule engine, runs the same tasks with baseline and candidate, and reports
//! gain, retention, transfer, cost, and a claim grade.

pub mod compare;
pub mod evaluator;
pub mod fixtures;
pub mod isolated_suite;
pub mod ledger;
pub mod model;
pub mod provenance;
pub mod real_smoke;
pub mod report_io;
pub mod selection_suite;
pub mod shared_suite;
pub mod summary;
pub mod tool_suite;
