//! RES-0 demo: a deterministic toy evaluator for self-improvement claims.
//!
//! The demo does not call a model. It applies a candidate skill patch to a small
//! rule engine, runs the same tasks with baseline and candidate, and reports
//! gain, retention, transfer, cost, and a claim grade.

pub mod bfcl_fetch;
pub mod bfcl_pins;
pub mod claim_audit;
pub mod compare;
pub mod dataset_catalog;
pub mod evaluator;
pub mod fixtures;
pub mod isolated_suite;
pub mod json_dup_keys;
pub mod ledger;
pub mod model;
pub mod provenance;
pub mod real_smoke;
pub mod repo_guard;
pub mod report_io;
pub mod res1_anchor_manifest;
pub mod res1_anchor_sim;
pub mod res1_check;
pub mod res1_plan;
pub mod selection_suite;
pub mod shared_suite;
pub mod stats;
pub mod summary;
pub mod tool_suite;
