//! `--res1-anchor-manifest` tests.
//!
//! Most tests call `res1_anchor_manifest::manifest_value` on synthetic frames.
//! CLI tests write one frame into a temp directory and run the binary, so exit
//! codes, conflicts, human output, the read-only guarantee and the JSON shape
//! are covered end to end. The end-to-end tests also feed the manifest output
//! into a `res1-claim-1` envelope and run `res1_check::check_value`, so the
//! manifest → claim → `--res1-check` digest contract is covered.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::res1_anchor_manifest::{self, ManifestReport};
use orsi_eval_demo::res1_check;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("orsi-eval-demo binary runs")
}

fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("process exits with a code")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn task(id: &str, family: &str) -> Value {
    json!({
        "task_id": id,
        "family": family,
        "provenance_class": "real_task",
        "source": "local-fixture",
        "content_sha256": format!("sha256:{}", sha256_hex(id.as_bytes())),
        "exposure_status": "not_exposed",
    })
}

fn pool() -> Vec<Value> {
    let mut tasks = Vec::new();
    for family in ["alpha", "beta", "gamma"] {
        for index in 0..4 {
            tasks.push(task(&format!("{family}-{index}"), family));
        }
    }
    tasks
}

fn frame(target_sizes: &[usize], min_per_family: usize, tasks: Vec<Value>) -> Value {
    json!({
        "schema_version": "res1-anchor-frame-1",
        "frame_id": "frame-2026-11-14",
        "recorded_at": "2026-11-14",
        "seed": "anchor-seed-1",
        "target_sizes": target_sizes,
        "min_per_family": min_per_family,
        "tasks": tasks,
    })
}

/// Split digest strings are opaque to the anchor manifest: it only echoes the
/// frame's declared value into `checked_digest`.
fn split_other(split_id: &str, task_ids: Vec<String>) -> Value {
    json!({
        "split_id": split_id,
        "task_set_digest": format!("sha256:{split_id}-digest"),
        "task_ids": task_ids,
    })
}

fn manifest(value: &Value) -> ManifestReport {
    res1_anchor_manifest::manifest_value("<test>", value).expect("valid anchor frame")
}

fn manifest_error(value: &Value) -> String {
    res1_anchor_manifest::manifest_value("<test>", value)
        .expect_err("invalid anchor frame")
        .to_string()
}

fn write_frame(dir: &TempDir, name: &str, value: &Value) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(value).expect("serialize frame"),
    )
    .expect("write frame");
    path
}

/// Write raw JSON text directly, so tests can inject duplicate object keys
/// that `serde_json::to_vec_pretty` would never emit.
fn write_raw(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, text).expect("write raw frame");
    path
}

fn report_value(report: &ManifestReport) -> Value {
    serde_json::to_value(report).expect("serialize report")
}

fn has_finding(report: &res1_check::CheckReport, code: &str) -> bool {
    report.findings.iter().any(|finding| finding.code == code)
}

fn has_cap(report: &res1_check::CheckReport, dimension: &str) -> bool {
    report.caps.iter().any(|entry| entry.dimension == dimension)
}

/// A C2-declared improvement claim with a gate and an anchor split, used to
/// test the manifest -> claim contract. It intentionally omits
/// `provenance_class`/`exposure_status`/`evaluation_points` and usually carries
/// an overlap, so its effective grade is C1; it is not a C2 evidence fixture.
/// `checked_digest` and `overlap` are copied from an anchor manifest entry; the
/// anchor split's freeze evidence is copied from the same manifest's
/// `freeze_receipt`, so a manifest round trip never trips `W_ANCHOR_UNFROZEN`.
/// `measured_at` is later than the frame's `recorded_at` for the same reason.
fn anchor_claim(
    anchor_digest: &str,
    gate_digest: &str,
    checked_digest: &str,
    overlap: usize,
    freeze_receipt: &res1_anchor_manifest::FreezeReceipt,
) -> Value {
    json!({
        "schema_version": "res1-claim-1",
        "claim_id": "claim-anchor-e2e",
        "claim_family": "improvement",
        "profile": "full",
        "declared_grade": "C2",
        "measured_at": "2026-11-20",
        "expires_at": "2027-11-01",
        "change": {
            "case_id": "case-anchor-e2e",
            "baseline_digest": "sha256:baseline",
            "candidate_digest": "sha256:candidate",
            "diff_scope": ["skills/foo/SKILL.md"],
            "mutation_kind": "single",
            "recursion_degree": "d0",
            "impact_radius": "R1",
            "external_anchor": false,
        },
        "splits": [
            {
                "split_id": "gate-1",
                "role": "gate",
                "task_set_digest": gate_digest,
            },
            {
                "split_id": "anchor-1",
                "role": "anchor",
                "task_set_digest": anchor_digest,
                "measured_n": 4,
                "freeze_state": "frozen",
                "frozen_at": freeze_receipt.recorded_at,
                "freeze_receipt": {
                    "kind": freeze_receipt.kind,
                    "digest": freeze_receipt.digest,
                    "recorded_at": freeze_receipt.recorded_at,
                },
                "disjoint_from": [
                    {
                        "split_id": "gate-1",
                        "task_overlap_count": overlap,
                        "checked_digest": checked_digest,
                    }
                ],
            },
        ],
        "anchor": {
            "split_refs": ["anchor-1"],
            "non_inferiority": {
                "prereg": {
                    "prereg_id": "prereg-anchor-e2e",
                    "prereg_digest": "sha256:prereg",
                    "frozen_at": "2026-09-01",
                },
                "min_anchor_n": 4,
                "margin_pp": 10,
                "method": "tost",
                "rule": "point_only_rejects",
                "point_estimate_pp": 0,
                "upper_bound_pp": 5,
            },
        },
        "budget": {"design_match": true, "usage_match": "known"},
        "verifier": {"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI2a"},
        "evidence_level": "production",
    })
}

// ---------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------

#[test]
fn nested_supersets_cover_families_and_are_ok() {
    // min_per_family=1: a manifest is ok only when every family is covered
    // with at least one selected task, so n=3/5/8/12 are all ok and nested.
    let report = manifest(&frame(&[3, 5, 8, 12], 1, pool()));
    assert_eq!(report.manifests.len(), 4);
    for (index, expected_n) in [3, 5, 8, 12].into_iter().enumerate() {
        let manifest = &report.manifests[index];
        assert_eq!(manifest.n, expected_n);
        assert_eq!(manifest.required_n, expected_n);
        assert_eq!(manifest.available_n, 12);
        assert_eq!(manifest.task_ids.len(), expected_n);
        assert_eq!(manifest.status, "ok");
        assert!(manifest.insufficient_reasons.is_empty());
        assert_eq!(manifest.freeze_receipt.kind, "anchor-frame-v1");
        assert_eq!(manifest.freeze_receipt.recorded_at, "2026-11-14");
        assert_eq!(manifest.families, vec!["alpha", "beta", "gamma"]);
    }
    for pair in report.manifests.windows(2) {
        let smaller = &pair[0].task_ids;
        let larger = &pair[1];
        assert!(
            larger.task_ids.starts_with(smaller),
            "n={} selection must be a prefix of n={}",
            pair[0].n,
            larger.n
        );
    }
    assert_eq!(
        report.manifests[0].family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 1),
            ("beta".to_string(), 1),
            ("gamma".to_string(), 1),
        ])
    );
    assert_eq!(
        report.manifests[1].family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 2),
            ("beta".to_string(), 2),
            ("gamma".to_string(), 1),
        ])
    );
    assert_eq!(
        report.manifests[3].family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 4),
            ("beta".to_string(), 4),
            ("gamma".to_string(), 4),
        ])
    );
}

#[test]
fn round_robin_balances_families() {
    // Three families of four: n=3 takes one per family, n=6 two per family.
    let report = manifest(&frame(&[3, 6], 1, pool()));
    assert_eq!(report.manifests[0].families, vec!["alpha", "beta", "gamma"]);
    let ids = &report.manifests[1].task_ids;
    for family in ["alpha", "beta", "gamma"] {
        assert_eq!(
            ids.iter().filter(|id| id.starts_with(family)).count(),
            2,
            "n=6 must take two tasks from {family}: {ids:?}"
        );
    }
    assert_eq!(report.manifests[1].status, "ok");
}

#[test]
fn min_per_family_is_a_selection_floor_not_a_pool_gate() {
    // Every pool has 4 tasks, so the old frame-wide "pool >= min" gate passed.
    // The n=5 selection covers alpha twice, beta twice and gamma only once, so
    // it violates the declared floor of 2 and must be insufficient.
    let report = manifest(&frame(&[5, 12], 2, pool()));
    let short = &report.manifests[0];
    assert_eq!(short.status, "insufficient");
    assert_eq!(
        short.insufficient_reasons,
        vec!["family_below_min_per_family"]
    );
    assert_eq!(short.task_ids.len(), 5);
    assert_eq!(
        short.family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 2),
            ("beta".to_string(), 2),
            ("gamma".to_string(), 1),
        ])
    );
    let full = &report.manifests[1];
    assert_eq!(full.status, "ok");
    assert_eq!(
        full.family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 4),
            ("beta".to_string(), 4),
            ("gamma".to_string(), 4),
        ])
    );
}

#[test]
fn fewer_tasks_than_n_is_insufficient() {
    let tasks = vec![
        task("alpha-0", "alpha"),
        task("beta-0", "beta"),
        task("gamma-0", "gamma"),
    ];
    let report = manifest(&frame(&[10], 1, tasks));
    let manifest = &report.manifests[0];
    assert_eq!(manifest.status, "insufficient");
    assert_eq!(manifest.insufficient_reasons, vec!["n_exceeds_available"]);
    assert_eq!(manifest.required_n, 10);
    assert_eq!(manifest.available_n, 3);
    assert_eq!(manifest.task_ids.len(), 3);
}

#[test]
fn family_below_min_per_family_is_insufficient() {
    let tasks = vec![
        task("alpha-0", "alpha"),
        task("alpha-1", "alpha"),
        task("beta-0", "beta"),
        task("gamma-0", "gamma"),
        task("gamma-1", "gamma"),
    ];
    let report = manifest(&frame(&[3], 2, tasks));
    let manifest = &report.manifests[0];
    assert_eq!(manifest.status, "insufficient");
    assert_eq!(
        manifest.insufficient_reasons,
        vec!["family_below_min_per_family"]
    );
    assert_eq!(manifest.task_ids.len(), 3);
    assert_eq!(manifest.available_n, 5);
    assert_eq!(
        manifest.family_selected_counts,
        BTreeMap::from([
            ("alpha".to_string(), 1),
            ("beta".to_string(), 1),
            ("gamma".to_string(), 1),
        ])
    );
    assert_eq!(
        report.family_pool_counts,
        BTreeMap::from([
            ("alpha".to_string(), 2),
            ("beta".to_string(), 1),
            ("gamma".to_string(), 2),
        ])
    );
}

#[test]
fn both_insufficient_reasons_can_apply() {
    // Three one-task families, n=10 and a floor of 2: the selection is short
    // of n and every family is below the floor.
    let tasks = vec![
        task("alpha-0", "alpha"),
        task("beta-0", "beta"),
        task("gamma-0", "gamma"),
    ];
    let report = manifest(&frame(&[10], 2, tasks));
    assert_eq!(
        report.manifests[0].insufficient_reasons,
        vec!["n_exceeds_available", "family_below_min_per_family"]
    );
}

#[test]
fn other_split_overlap_marks_status_overlap() {
    let mut value = frame(&[5], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([
        split_other("gate", all_ids),
        split_other("unrelated", vec!["not-in-frame".to_string()]),
    ]);
    let report = manifest(&value);
    let manifest = &report.manifests[0];
    assert_eq!(manifest.status, "overlap");
    assert!(manifest.insufficient_reasons.is_empty());
    assert_eq!(manifest.task_ids.len(), 5);
    assert_eq!(manifest.disjointness.len(), 2);
    // Sorted by split_id.
    assert_eq!(manifest.disjointness[0].split_id, "gate");
    assert_eq!(manifest.disjointness[0].task_overlap_count, 5);
    assert_eq!(
        manifest.disjointness[0].checked_digest,
        "sha256:gate-digest"
    );
    assert_eq!(manifest.disjointness[1].split_id, "unrelated");
    assert_eq!(manifest.disjointness[1].task_overlap_count, 0);
    assert_eq!(
        manifest.disjointness[1].checked_digest,
        "sha256:unrelated-digest"
    );
}

#[test]
fn no_overlap_is_ok_and_zero_counts() {
    let mut value = frame(&[5], 1, pool());
    value["other_splits"] = json!([
        split_other(
            "gate",
            vec!["not-in-frame".to_string(), "also-not".to_string()]
        ),
        split_other("transfer", Vec::new()),
    ]);
    let report = manifest(&value);
    let manifest = &report.manifests[0];
    assert_eq!(manifest.status, "ok");
    assert_eq!(manifest.disjointness.len(), 2);
    for entry in &manifest.disjointness {
        assert_eq!(entry.task_overlap_count, 0);
    }
}

#[test]
fn insufficient_status_takes_precedence_over_overlap() {
    // One task in one family, n=5 and an overlapping split: the short
    // selection is the primary status, while the overlap is still reported.
    let mut value = frame(&[5], 1, vec![task("alpha-0", "alpha")]);
    value["other_splits"] = json!([split_other("gate", vec!["alpha-0".to_string()])]);
    let report = manifest(&value);
    let manifest = &report.manifests[0];
    assert_eq!(manifest.status, "insufficient");
    assert_eq!(manifest.insufficient_reasons, vec!["n_exceeds_available"]);
    assert_eq!(manifest.disjointness[0].task_overlap_count, 1);
}

#[test]
fn duplicate_task_ids_in_a_split_count_once() {
    // n=12 selects every task, so alpha-0 and alpha-1 are both in the
    // selection; the duplicate alpha-0 must count once.
    let mut value = frame(&[12], 1, pool());
    value["other_splits"] = json!([split_other(
        "gate",
        vec![
            "alpha-0".to_string(),
            "alpha-0".to_string(),
            "alpha-1".to_string(),
            "not-in-frame".to_string(),
        ]
    )]);
    let manifest = &manifest(&value).manifests[0];
    assert_eq!(manifest.disjointness[0].task_overlap_count, 2);
}

// ---------------------------------------------------------------------------
// Input validation
// ---------------------------------------------------------------------------

#[test]
fn duplicate_task_id_is_a_typed_error() {
    let mut tasks = pool();
    tasks[1] = task("alpha-0", "beta");
    let error = manifest_error(&frame(&[2], 1, tasks));
    assert!(
        error.contains("duplicate task_id") && error.contains("alpha-0"),
        "unexpected error: {error}"
    );
}

#[test]
fn invalid_content_sha256_is_a_typed_error() {
    for bad in [
        "sha256:xyz".to_string(),
        "abc".to_string(),
        format!("sha256:{}", "g".repeat(64)),
        format!("md5:{}", "0".repeat(64)),
    ] {
        let mut tasks = pool();
        tasks[0]["content_sha256"] = json!(bad);
        let error = manifest_error(&frame(&[2], 1, tasks));
        assert!(
            error.contains("content_sha256"),
            "unexpected error: {error}"
        );
    }
}

#[test]
fn unknown_enums_are_typed_errors() {
    let mut tasks = pool();
    tasks[0]["provenance_class"] = json!("human_task");
    let error = manifest_error(&frame(&[2], 1, tasks));
    assert!(
        error.contains("unknown provenance_class"),
        "unexpected error: {error}"
    );

    let mut tasks = pool();
    tasks[0]["exposure_status"] = json!("sealed");
    let error = manifest_error(&frame(&[2], 1, tasks));
    assert!(
        error.contains("unknown exposure_status"),
        "unexpected error: {error}"
    );
}

#[test]
fn bad_schema_version_is_a_typed_error() {
    let mut value = frame(&[2], 1, pool());
    value["schema_version"] = json!("res1-anchor-frame-2");
    let error = manifest_error(&value);
    assert!(
        error.contains("unsupported anchor frame schema") && error.contains("res1-anchor-frame-1"),
        "unexpected error: {error}"
    );

    let mut value = frame(&[2], 1, pool());
    value
        .as_object_mut()
        .expect("frame object")
        .remove("schema_version");
    let error = manifest_error(&value);
    assert!(
        error.contains("no string schema_version"),
        "unexpected error: {error}"
    );
}

#[test]
fn required_fields_and_ranges_are_typed_errors() {
    let mut value = frame(&[2], 1, pool());
    value
        .as_object_mut()
        .expect("frame object")
        .remove("frame_id");
    assert!(manifest_error(&value).contains("frame_id"));

    for (value, needle) in [
        (frame(&[], 1, pool()), "target_sizes"),
        (frame(&[5, 2], 1, pool()), "strictly ascending"),
        (frame(&[2, 2], 1, pool()), "strictly ascending"),
        (frame(&[0], 1, pool()), "at least 1"),
        (frame(&[2], 0, pool()), "min_per_family"),
        (frame(&[2], 1, Vec::new()), "tasks"),
    ] {
        let error = manifest_error(&value);
        assert!(
            error.contains(needle),
            "expected {needle:?} in error: {error}"
        );
    }

    let mut value = frame(&[2], 1, pool());
    value["seed"] = json!("");
    assert!(manifest_error(&value).contains("seed"));

    let mut value = frame(&[2], 1, pool());
    value["recorded_at"] = json!("2026-02-30");
    assert!(manifest_error(&value).contains("recorded_at"));

    let mut value = frame(&[2], 1, pool());
    value["tasks"][0]["task_id"] = json!("");
    assert!(manifest_error(&value).contains("task_id"));
}

#[test]
fn recorded_at_calendar_dates_are_validated() {
    // Valid Gregorian dates, including the leap-day branches of
    // days_in_month/is_leap_year.
    for valid in [
        "2026-01-31",
        "2024-02-29",
        "2000-02-29",
        "2026-04-30",
        "2026-12-31",
    ] {
        let mut value = frame(&[2], 1, pool());
        value["recorded_at"] = json!(valid);
        assert!(
            res1_anchor_manifest::manifest_value("<test>", &value).is_ok(),
            "expected {valid} to be a valid date"
        );
    }

    // Invalid dates: non-leap leap days, Gregorian century rules, out-of-range
    // month/day, wrong length, trailing bytes and non-ASCII digits.
    for invalid in [
        "2025-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-00-01",
        "2026-04-31",
        "2026-1-01",
        "2026-01-01x",
        "0000-01-01",
        "２０２６-01-01",
    ] {
        let mut value = frame(&[2], 1, pool());
        value["recorded_at"] = json!(invalid);
        let error = manifest_error(&value);
        assert!(
            error.contains("recorded_at"),
            "expected {invalid:?} to be rejected with a recorded_at error, got: {error}"
        );
    }
}

#[test]
fn invalid_other_splits_are_typed_errors() {
    let mut value = frame(&[2], 1, pool());
    value["other_splits"] = json!({"split_id": "gate"});
    assert!(manifest_error(&value).contains("other_splits"));

    let mut value = frame(&[2], 1, pool());
    value["other_splits"] = json!([{"task_set_digest": "sha256:d", "task_ids": []}]);
    assert!(manifest_error(&value).contains("split_id"));

    let mut value = frame(&[2], 1, pool());
    value["other_splits"] = json!([{"split_id": "gate", "task_ids": []}]);
    let error = manifest_error(&value);
    assert!(
        error.contains("task_set_digest"),
        "unexpected error: {error}"
    );

    let mut value = frame(&[2], 1, pool());
    value["other_splits"] = json!([{"split_id": "gate", "task_set_digest": "", "task_ids": []}]);
    assert!(manifest_error(&value).contains("task_set_digest"));

    let mut value = frame(&[2], 1, pool());
    value["other_splits"] =
        json!([{"split_id": "gate", "task_set_digest": "sha256:d", "task_ids": [1]}]);
    assert!(manifest_error(&value).contains("must be a string"));

    let mut value = frame(&[2], 1, pool());
    value["other_splits"] = json!([
        {"split_id": "gate", "task_set_digest": "sha256:a", "task_ids": []},
        {"split_id": "gate", "task_set_digest": "sha256:b", "task_ids": []}
    ]);
    assert!(manifest_error(&value).contains("duplicate split_id"));
}

// ---------------------------------------------------------------------------
// Digests
// ---------------------------------------------------------------------------

/// A fixed six-task, two-family frame with one other split. The expected
/// values below were computed independently from the documented formulas, so
/// a change to selection order, canonical JSON or a digest input fails here.
fn golden_frame() -> Value {
    let mut tasks = Vec::new();
    for family in ["alpha", "beta"] {
        for index in 0..3 {
            tasks.push(task(&format!("{family}-{index}"), family));
        }
    }
    let mut value = frame(&[2, 4], 1, tasks);
    value["frame_id"] = json!("frame-golden-1");
    value["other_splits"] = json!([split_other("gate", vec!["alpha-0".to_string()])]);
    value
}

#[test]
fn golden_vectors_pin_selection_and_canonicalization() {
    let report = manifest(&golden_frame());
    assert_eq!(
        report.frame_digest,
        "4e1041c2603454ff0bf1f19b39513ae66c5277de435159183df77d8abdeae0d1"
    );
    assert_eq!(
        report.family_pool_counts,
        BTreeMap::from([("alpha".to_string(), 3), ("beta".to_string(), 3)])
    );

    let n2 = &report.manifests[0];
    assert_eq!(n2.n, 2);
    assert_eq!(n2.task_ids, vec!["alpha-0", "beta-1"]);
    assert_eq!(n2.families, vec!["alpha", "beta"]);
    // The golden split declares alpha-0, which n=2 selects, so the status is
    // overlap; the digest assertions below are independent of status.
    assert_eq!(n2.status, "overlap");
    assert_eq!(
        n2.family_selected_counts,
        BTreeMap::from([("alpha".to_string(), 1), ("beta".to_string(), 1)])
    );
    assert_eq!(
        n2.task_set_digest,
        "793bc9a6838cf7eac4d4c241d250972b2610c7fa57e3195ab3bcf63e97b42b51"
    );
    assert_eq!(
        n2.selection_digest,
        "f1c0b8647a91f92711e3ad613f911f74684aee983d1b065e58cd18028e99a7a2"
    );
    assert_eq!(
        n2.freeze_receipt.digest,
        "0edfa983a2c4ea2f330c717364a248d0b0607dcffcb0199d6883f10621d2abe1"
    );
    assert_eq!(n2.disjointness[0].checked_digest, "sha256:gate-digest");
    assert_eq!(
        n2.disjointness[0].selected_ids_digest,
        "7d80a4388b1666bba085e947428b146ff5f647b8d3ad446a0380ef2749697d57"
    );

    let n4 = &report.manifests[1];
    assert_eq!(n4.task_ids, vec!["alpha-0", "beta-1", "alpha-1", "beta-2"]);
    assert_eq!(
        n4.task_set_digest,
        "f66df917939083e07389bce2557008418f4fec72ed30925e41b2579e6cd6c9dd"
    );
    assert_eq!(
        n4.selection_digest,
        "d3cf7716a82d05dea70ad13dbd58a8bfdd5da00ed99374ee2759c684b66e9e55"
    );
    assert_eq!(
        n4.freeze_receipt.digest,
        "135f68cbc1962838a844bf6dca4790fc76c794958c27c74d38a2e14a3f66f71d"
    );
    assert_eq!(
        n4.family_selected_counts,
        BTreeMap::from([("alpha".to_string(), 2), ("beta".to_string(), 2)])
    );
}

#[test]
fn frame_digest_pins_the_canonical_form() {
    let value = json!({
        "schema_version": "res1-anchor-frame-1",
        "frame_id": "frame-canonical",
        "recorded_at": "2026-11-14",
        "seed": "seed-x",
        "target_sizes": [1, 2],
        "min_per_family": 1,
        "tasks": [task("beta-0", "beta"), task("alpha-0", "alpha")],
        "unknown_field": "ignored",
    });
    let report = manifest(&value);
    assert_eq!(
        report.frame_digest,
        "877a60047617e82301d5cc446093aba72abcb80fed3e0f31a0e42809a6f9f016"
    );
}

#[test]
fn frame_digest_binds_other_split_declared_digests() {
    // `other_splits[].task_set_digest` is a known frame field, so changing it
    // alone must change frame_digest, and through it selection_digest and the
    // freeze receipt. `checked_digest` echoes the new value verbatim.
    let base_value = golden_frame();
    let mut changed = base_value.clone();
    changed["other_splits"][0]["task_set_digest"] = json!("sha256:gate-digest-v2");

    let base = manifest(&base_value);
    let changed = manifest(&changed);
    assert_ne!(
        base.frame_digest, changed.frame_digest,
        "frame_digest must bind other_splits[].task_set_digest"
    );
    for (left, right) in base.manifests.iter().zip(&changed.manifests) {
        assert_eq!(
            left.task_ids, right.task_ids,
            "the selection itself does not depend on a split digest"
        );
        assert_eq!(
            left.task_set_digest, right.task_set_digest,
            "task_set_digest is pure task-set identity"
        );
        assert_ne!(
            left.selection_digest, right.selection_digest,
            "selection_digest must bind the changed frame_digest"
        );
        assert_ne!(
            left.freeze_receipt.digest, right.freeze_receipt.digest,
            "freeze_receipt.digest must bind the changed frame_digest"
        );
        assert_eq!(
            right.disjointness[0].checked_digest, "sha256:gate-digest-v2",
            "checked_digest echoes the changed declared digest"
        );
    }
}

#[test]
fn digests_are_recomputable() {
    let mut value = frame(&[5, 8, 12], 2, pool());
    value["other_splits"] = json!([split_other("gate", vec!["not-in-frame".to_string()])]);
    let report = manifest(&value);
    let frame_tasks = value["tasks"].as_array().expect("tasks");
    for manifest in &report.manifests {
        let content = |id: &str| {
            frame_tasks
                .iter()
                .find(|task| task["task_id"] == id)
                .expect("selected task exists")["content_sha256"]
                .as_str()
                .expect("sha is a string")
                .to_string()
        };

        let mut pairs: Vec<(&str, String)> = manifest
            .task_ids
            .iter()
            .map(|id| (id.as_str(), content(id)))
            .collect();
        pairs.sort_unstable();
        let entries: Vec<String> = pairs
            .iter()
            .map(|(id, sha)| {
                format!(
                    r#"{{"content_sha256":{},"task_id":{}}}"#,
                    serde_json::to_string(sha).expect("sha serializes"),
                    serde_json::to_string(id).expect("id serializes")
                )
            })
            .collect();
        let expected_task_set = format!("[{}]", entries.join(","));
        assert_eq!(
            manifest.task_set_digest,
            sha256_hex(expected_task_set.as_bytes()),
            "task_set_digest must hash the sorted [{{task_id, content_sha256}}] pairs"
        );

        let in_order: Vec<String> = manifest
            .task_ids
            .iter()
            .map(|id| {
                format!(
                    r#"{{"content_sha256":{},"task_id":{}}}"#,
                    serde_json::to_string(&content(id)).expect("sha serializes"),
                    serde_json::to_string(id).expect("id serializes")
                )
            })
            .collect();
        let expected_selection = format!(
            r#"{{"frame_digest":"{}","n":{},"selected":[{}]}}"#,
            report.frame_digest,
            manifest.n,
            in_order.join(",")
        );
        assert_eq!(
            manifest.selection_digest,
            sha256_hex(expected_selection.as_bytes()),
            "selection_digest must hash {{frame_digest, n, selected}} in selection order"
        );

        let expected_freeze = format!(
            r#"{{"frame_digest":"{}","n":{},"recorded_at":"{}","selection_digest":"{}","task_set_digest":"{}"}}"#,
            report.frame_digest,
            manifest.n,
            "2026-11-14",
            manifest.selection_digest,
            manifest.task_set_digest
        );
        assert_eq!(
            manifest.freeze_receipt.digest,
            sha256_hex(expected_freeze.as_bytes()),
            "freeze receipt digest must be recomputable"
        );
    }
}

#[test]
fn task_set_digest_is_pure_task_set_identity() {
    // Four single-family tasks: n=4 and n=10 both select all four.
    let small = pool()[..4].to_vec();
    let base = manifest(&frame(&[4, 10], 1, small.clone()));
    assert_eq!(base.manifests[0].task_ids, base.manifests[1].task_ids);
    assert_eq!(
        base.manifests[0].task_set_digest, base.manifests[1].task_set_digest,
        "a short selection has the same task set identity for both requested n"
    );
    assert_ne!(
        base.manifests[0].selection_digest, base.manifests[1].selection_digest,
        "selection_digest binds the requested n"
    );

    // Changing frame-only fields changes frame_digest but not the task-set
    // identity of the same selected tasks.
    let mut exposure = frame(&[4], 1, small.clone());
    exposure["tasks"][0]["exposure_status"] = json!("gate_read");
    let exposure_report = manifest(&exposure);
    assert_ne!(exposure_report.frame_digest, base.frame_digest);
    assert_eq!(
        exposure_report.manifests[0].task_set_digest,
        base.manifests[0].task_set_digest
    );

    let mut renamed = frame(&[4], 1, small.clone());
    renamed["frame_id"] = json!("frame-renamed");
    let renamed_report = manifest(&renamed);
    assert_ne!(renamed_report.frame_digest, base.frame_digest);
    assert_eq!(
        renamed_report.manifests[0].task_set_digest,
        base.manifests[0].task_set_digest
    );

    let mut split = frame(&[4], 1, small.clone());
    split["other_splits"] = json!([split_other("gate", vec!["not-in-frame".to_string()])]);
    let split_report = manifest(&split);
    assert_ne!(split_report.frame_digest, base.frame_digest);
    assert_eq!(
        split_report.manifests[0].task_set_digest,
        base.manifests[0].task_set_digest
    );

    // Changing the content of a selected task changes the task-set identity.
    let mut content = frame(&[4], 1, small);
    content["tasks"][0]["content_sha256"] = json!(format!("sha256:{}", "0".repeat(64)));
    let content_report = manifest(&content);
    assert_ne!(
        content_report.manifests[0].task_set_digest,
        base.manifests[0].task_set_digest
    );
}

#[test]
fn task_set_digest_changes_with_n_while_frame_digest_is_stable() {
    let report = manifest(&frame(&[3, 5, 8, 12], 1, pool()));
    let digests: std::collections::BTreeSet<&str> = report
        .manifests
        .iter()
        .map(|manifest| manifest.task_set_digest.as_str())
        .collect();
    assert_eq!(digests.len(), 4);
    assert_eq!(report.frame_digest.len(), 64);
    assert!(
        report
            .frame_digest
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    );
}

#[test]
fn selected_ids_digest_hashes_sorted_selected_ids() {
    let mut value = frame(&[5], 1, pool());
    value["other_splits"] = json!([split_other("gate", vec!["not-in-frame".to_string()])]);
    let report = manifest(&value);
    let manifest = &report.manifests[0];
    let mut sorted = manifest.task_ids.clone();
    sorted.sort();
    let expected = serde_json::to_string(&sorted).expect("ids serialize");
    assert_eq!(
        manifest.disjointness[0].selected_ids_digest,
        sha256_hex(expected.as_bytes())
    );
    assert_eq!(
        manifest.disjointness[0].checked_digest,
        "sha256:gate-digest"
    );
}

#[test]
fn bare_hex_content_sha_is_normalized() {
    let prefixed = frame(&[3, 5], 1, pool());
    let mut bare = prefixed.clone();
    for task in bare["tasks"].as_array_mut().expect("tasks") {
        let raw = task["content_sha256"].as_str().expect("sha");
        task["content_sha256"] = json!(raw.strip_prefix("sha256:").expect("prefixed"));
    }
    let left = manifest(&prefixed);
    let right = manifest(&bare);
    assert_eq!(left.frame_digest, right.frame_digest);
    for pair in left.manifests.iter().zip(&right.manifests) {
        assert_eq!(pair.0.task_ids, pair.1.task_ids);
        assert_eq!(pair.0.task_set_digest, pair.1.task_set_digest);
        assert_eq!(pair.0.selection_digest, pair.1.selection_digest);
    }
}

#[test]
fn uppercase_hex_content_sha_is_normalized() {
    let lower = frame(&[3, 5], 1, pool());
    let mut upper = lower.clone();
    for task in upper["tasks"].as_array_mut().expect("tasks") {
        let raw = task["content_sha256"].as_str().expect("sha");
        let hex = raw.strip_prefix("sha256:").expect("prefixed");
        task["content_sha256"] = json!(format!("sha256:{}", hex.to_ascii_uppercase()));
    }
    let left = manifest(&lower);
    let right = manifest(&upper);
    assert_eq!(report_value(&left), report_value(&right));

    let mut bare_upper = lower.clone();
    for task in bare_upper["tasks"].as_array_mut().expect("tasks") {
        let raw = task["content_sha256"].as_str().expect("sha");
        let hex = raw.strip_prefix("sha256:").expect("prefixed");
        task["content_sha256"] = json!(hex.to_ascii_uppercase());
    }
    assert_eq!(report_value(&left), report_value(&manifest(&bare_upper)));
}

#[test]
fn input_order_does_not_change_the_report() {
    let mut value = frame(&[3, 5, 8], 1, pool());
    value["other_splits"] = json!([
        split_other("gate", vec!["alpha-0".to_string(), "beta-0".to_string()]),
        split_other("transfer", vec!["gamma-0".to_string()]),
    ]);
    let mut reversed = value.clone();
    reversed["tasks"].as_array_mut().expect("tasks").reverse();
    reversed["other_splits"]
        .as_array_mut()
        .expect("other_splits")
        .reverse();
    assert_eq!(
        report_value(&manifest(&value)),
        report_value(&manifest(&reversed))
    );
}

#[test]
fn absent_null_and_empty_other_splits_are_equivalent() {
    let base = frame(&[3, 5], 1, pool());
    let mut null_splits = base.clone();
    null_splits["other_splits"] = Value::Null;
    let mut empty_splits = base.clone();
    empty_splits["other_splits"] = json!([]);
    let left = report_value(&manifest(&base));
    assert_eq!(left, report_value(&manifest(&null_splits)));
    assert_eq!(left, report_value(&manifest(&empty_splits)));
}

#[test]
fn unknown_fields_are_ignored_and_do_not_change_digests() {
    let base = frame(&[3, 5], 1, pool());
    let mut extended = base.clone();
    extended["unknown_top_level"] = json!({"note": "ignored"});
    for task in extended["tasks"].as_array_mut().expect("tasks") {
        task["unknown_task_field"] = json!([1, 2, 3]);
    }
    let left = manifest(&base);
    let right = manifest(&extended);
    assert_eq!(report_value(&left), report_value(&right));

    let mut with_split = frame(&[3], 1, pool());
    with_split["other_splits"] = json!([split_other("gate", Vec::new())]);
    let mut split_extended = with_split.clone();
    split_extended["other_splits"][0]["unknown_split_field"] = json!(true);
    assert_eq!(
        report_value(&manifest(&with_split)),
        report_value(&manifest(&split_extended))
    );
}

// ---------------------------------------------------------------------------
// Manifest -> claim -> --res1-check contract
// ---------------------------------------------------------------------------

#[test]
fn manifest_output_fills_claim_without_stale_warning() {
    let mut value = frame(&[4], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([split_other("gate-1", all_ids)]);
    let manifest = &manifest(&value).manifests[0];
    assert_eq!(manifest.status, "overlap");

    let claim = anchor_claim(
        &manifest.task_set_digest,
        "sha256:gate-1-digest",
        &manifest.disjointness[0].checked_digest,
        manifest.disjointness[0].task_overlap_count,
        &manifest.freeze_receipt,
    );
    let report = res1_check::check_value("<claim>", &claim).expect("claim is checked");
    assert!(
        report.valid,
        "filled claim must stay structurally valid: {:?}",
        report.findings
    );
    assert!(
        !has_finding(&report, "W_ANCHOR_DISJOINT_STALE"),
        "filled checked_digest must not be stale: {:?}",
        report.findings
    );
    assert!(
        !has_finding(&report, "W_ANCHOR_UNFROZEN"),
        "copied freeze receipt must not be reported unfrozen: {:?}",
        report.findings
    );
    assert!(!has_cap(&report, "anchor.overlap.stale"));
    assert!(has_finding(&report, "W_ANCHOR_OVERLAP"));
}

#[test]
fn stale_checked_digest_warns_and_caps() {
    let mut value = frame(&[4], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([split_other("gate-1", all_ids)]);
    let manifest = &manifest(&value).manifests[0];

    // The claim declares a different task_set_digest for gate-1 than the
    // digest the manifest checked against.
    let claim = anchor_claim(
        &manifest.task_set_digest,
        "sha256:gate-1-digest-v2",
        &manifest.disjointness[0].checked_digest,
        manifest.disjointness[0].task_overlap_count,
        &manifest.freeze_receipt,
    );
    let report = res1_check::check_value("<claim>", &claim).expect("claim is checked");
    assert!(
        has_finding(&report, "W_ANCHOR_DISJOINT_STALE"),
        "expected stale warning: {:?}",
        report.findings
    );
    assert!(has_cap(&report, "anchor.overlap.stale"));
}

#[test]
fn anchor_checks_are_opt_in_and_do_not_run_without_anchor_object() {
    // The manifest -> claim stale contract only applies to an opt-in anchor
    // claim. Without a top-level `anchor` object, even a stale checked_digest
    // only yields `W_ANCHOR_NOT_MODELED`; `--res1-check` never reports stale.
    let mut value = frame(&[4], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([split_other("gate-1", all_ids)]);
    let manifest = &manifest(&value).manifests[0];

    let mut claim = anchor_claim(
        &manifest.task_set_digest,
        "sha256:gate-1-digest-v2",
        &manifest.disjointness[0].checked_digest,
        manifest.disjointness[0].task_overlap_count,
        &manifest.freeze_receipt,
    );
    claim
        .as_object_mut()
        .expect("claim object")
        .remove("anchor");

    let report = res1_check::check_value("<claim>", &claim).expect("claim is checked");
    assert!(
        has_finding(&report, "W_ANCHOR_NOT_MODELED"),
        "expected W_ANCHOR_NOT_MODELED: {:?}",
        report.findings
    );
    assert!(
        !has_finding(&report, "W_ANCHOR_DISJOINT_STALE"),
        "anchor checks must not run without an anchor object: {:?}",
        report.findings
    );
    // The per-split checks still do not run, but a C2/C3 declaration without
    // the top-level anchor object is anchor-NOT_RUN and is capped at C1.
    assert_eq!(
        report.effective_grade, "C1",
        "a C2 anchor claim without an anchor object must be capped at C1"
    );
    assert!(
        has_cap(&report, "anchor.not_modeled"),
        "opt-in anchor absence must record the anchor.not_modeled C1 cap"
    );
}

#[test]
fn cli_manifest_output_round_trips_into_res1_check() {
    let dir = TempDir::new().expect("temp dir");
    let mut value = frame(&[4], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([split_other("gate-1", all_ids)]);
    let frame_path = write_frame(&dir, "frame.json", &value);

    // The manifest exits 1 because the selection overlaps, but still prints
    // the full JSON report.
    let manifest_output = run(&[
        "--res1-anchor-manifest",
        frame_path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&manifest_output), 1);
    let manifest: Value =
        serde_json::from_slice(&manifest_output.stdout).expect("manifest stdout is JSON");
    let anchor = &manifest["manifests"][0];

    let claim = anchor_claim(
        anchor["task_set_digest"].as_str().expect("digest"),
        "sha256:gate-1-digest",
        anchor["disjointness"][0]["checked_digest"]
            .as_str()
            .expect("checked digest"),
        anchor["disjointness"][0]["task_overlap_count"]
            .as_u64()
            .expect("overlap count") as usize,
        &res1_anchor_manifest::FreezeReceipt {
            kind: anchor["freeze_receipt"]["kind"]
                .as_str()
                .expect("freeze kind")
                .to_string(),
            digest: anchor["freeze_receipt"]["digest"]
                .as_str()
                .expect("freeze digest")
                .to_string(),
            recorded_at: anchor["freeze_receipt"]["recorded_at"]
                .as_str()
                .expect("freeze recorded_at")
                .to_string(),
        },
    );
    let claim_path = write_frame(&dir, "claim.json", &claim);
    let checked = run(&[
        "--res1-check",
        claim_path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&checked), 0);
    let report: Value = serde_json::from_slice(&checked.stdout).expect("check stdout is JSON");
    let codes: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| finding["code"].as_str().expect("code"))
        .collect();
    assert!(
        !codes.contains(&"W_ANCHOR_DISJOINT_STALE"),
        "unexpected stale warning: {codes:?}"
    );
    assert!(
        !codes.contains(&"W_ANCHOR_UNFROZEN"),
        "copied freeze receipt must not be reported unfrozen: {codes:?}"
    );
    assert!(codes.contains(&"W_ANCHOR_OVERLAP"), "codes: {codes:?}");
}

// ---------------------------------------------------------------------------
// JSON shape and caveats
// ---------------------------------------------------------------------------

#[test]
fn json_shape_matches_schema() {
    let mut value = frame(&[3], 1, pool());
    value["other_splits"] = json!([split_other("gate", vec!["not-in-frame".to_string()])]);
    let json_value = report_value(&manifest(&value));

    let mut keys: Vec<&str> = json_value
        .as_object()
        .expect("report object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "caveats",
            "family_pool_counts",
            "frame_digest",
            "frame_id",
            "manifests",
            "schema_version",
            "source"
        ]
    );
    assert_eq!(json_value["schema_version"], "res1-anchor-manifest-1");

    let manifest = &json_value["manifests"][0];
    let mut keys: Vec<&str> = manifest
        .as_object()
        .expect("manifest object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "available_n",
            "disjointness",
            "families",
            "family_selected_counts",
            "freeze_receipt",
            "insufficient_reasons",
            "n",
            "required_n",
            "selection_digest",
            "status",
            "task_ids",
            "task_set_digest"
        ]
    );

    let receipt = &manifest["freeze_receipt"];
    let mut keys: Vec<&str> = receipt
        .as_object()
        .expect("receipt object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["digest", "kind", "recorded_at"]);
    assert_eq!(receipt["kind"], "anchor-frame-v1");

    let entry = &manifest["disjointness"][0];
    let mut keys: Vec<&str> = entry
        .as_object()
        .expect("disjointness object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "checked_digest",
            "selected_ids_digest",
            "split_id",
            "task_overlap_count"
        ]
    );
}

#[test]
fn caveats_cover_required_limits() {
    let report = manifest(&frame(&[3], 1, pool()));
    let joined = report.caveats.join(" ");
    for needle in [
        "self_attested",
        "not a statistical proof",
        "deterministic not random",
        "task-ID level only",
        "echoed from the frame and not recomputed",
    ] {
        assert!(
            joined.contains(needle),
            "missing caveat {needle:?}: {joined}"
        );
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[test]
fn cli_missing_value_exits_2() {
    assert_eq!(exit_code(&run(&["--res1-anchor-manifest"])), 2);
    assert_eq!(exit_code(&run(&["--res1-anchor-manifest", "--json"])), 2);
}

#[test]
fn cli_conflicts_exit_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_frame(&dir, "frame.json", &frame(&[3], 1, pool()));
    let path = path.to_str().expect("utf-8 path");
    for args in [
        vec![
            "--res1-anchor-manifest",
            path,
            "--out",
            "/tmp/orsi-anchor.json",
        ],
        vec![
            "--res1-anchor-manifest",
            path,
            "--ledger",
            "/tmp/orsi-anchor.jsonl",
        ],
        vec!["--res1-anchor-manifest", path, "--stats", path],
        vec!["--res1-anchor-manifest", path, "--run-all"],
        vec!["--res1-anchor-manifest", path, "--res1-plan", path],
    ] {
        let output = run(&args);
        assert_eq!(exit_code(&output), 2, "args: {args:?}");
    }
}

#[test]
fn cli_extra_positional_exits_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_frame(&dir, "frame.json", &frame(&[3], 1, pool()));
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["--res1-anchor-manifest", path, "extra.json"]);
    assert_eq!(exit_code(&output), 2);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unexpected positional argument `extra.json`"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn cli_file_errors_exit_1() {
    let dir = TempDir::new().expect("temp dir");
    let missing = dir.path().join("missing.json");
    assert_eq!(
        exit_code(&run(&[
            "--res1-anchor-manifest",
            missing.to_str().expect("utf-8 path")
        ])),
        1
    );

    let bad = dir.path().join("bad.json");
    fs::write(&bad, b"{not json").expect("write bad json");
    assert_eq!(
        exit_code(&run(&[
            "--res1-anchor-manifest",
            bad.to_str().expect("utf-8 path")
        ])),
        1
    );

    let mut value = frame(&[3], 1, pool());
    value["schema_version"] = json!("res1-anchor-frame-9");
    let path = write_frame(&dir, "schema.json", &value);
    let output = run(&["--res1-anchor-manifest", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported anchor frame schema"));
}

#[test]
fn cli_non_ok_status_prints_json_and_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let tasks = vec![
        task("alpha-0", "alpha"),
        task("beta-0", "beta"),
        task("gamma-0", "gamma"),
    ];
    let value = frame(&[10], 1, tasks);
    let path = write_frame(&dir, "frame.json", &value);
    let output = run(&[
        "--res1-anchor-manifest",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 1);
    let reported: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(reported["schema_version"], "res1-anchor-manifest-1");
    assert_eq!(reported["manifests"][0]["status"], "insufficient");
    assert_eq!(
        reported["manifests"][0]["insufficient_reasons"],
        json!(["n_exceeds_available"])
    );
    assert_eq!(reported["manifests"][0]["required_n"], 10);
    assert_eq!(reported["manifests"][0]["available_n"], 3);
}

#[test]
fn cli_overlap_prints_json_and_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut value = frame(&[5], 1, pool());
    let all_ids: Vec<String> = pool()
        .iter()
        .map(|task| task["task_id"].as_str().expect("task id").to_string())
        .collect();
    value["other_splits"] = json!([split_other("gate", all_ids)]);
    let path = write_frame(&dir, "frame.json", &value);
    let output = run(&[
        "--res1-anchor-manifest",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 1);
    let reported: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(reported["manifests"][0]["status"], "overlap");
    assert_eq!(
        reported["manifests"][0]["disjointness"][0]["task_overlap_count"],
        5
    );
    assert_eq!(
        reported["manifests"][0]["disjointness"][0]["checked_digest"],
        "sha256:gate-digest"
    );
}

#[test]
fn cli_human_output_has_one_line_per_n() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_frame(&dir, "frame.json", &frame(&[3, 5, 8, 12], 1, pool()));
    let output = run(&["--res1-anchor-manifest", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("RES-1 anchor manifest:") && stdout.contains("res1-anchor-manifest-1"),
        "missing header: {stdout}"
    );
    for n in [3, 5, 8, 12] {
        let line = stdout
            .lines()
            .find(|line| line.starts_with(&format!("n={n} ")))
            .unwrap_or_else(|| panic!("missing n={n} line in:\n{stdout}"));
        assert!(line.contains("status=ok"), "line: {line}");
        assert!(line.contains("available=12"), "line: {line}");
        assert!(line.contains("families="), "line: {line}");
        assert!(line.contains("overlap="), "line: {line}");
    }
    assert!(stdout.contains("deterministic selection only"));
}

#[test]
fn cli_json_is_deterministic() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_frame(&dir, "frame.json", &frame(&[3, 5, 8, 12], 1, pool()));
    let path = path.to_str().expect("utf-8 path");
    let first = run(&["--res1-anchor-manifest", path, "--json"]);
    let second = run(&["--res1-anchor-manifest", path, "--json"]);
    assert_eq!(exit_code(&first), 0);
    assert_eq!(first.stdout, second.stdout);
    let value: Value = serde_json::from_slice(&first.stdout).expect("stdout is JSON");
    assert_eq!(value["manifests"].as_array().expect("manifests").len(), 4);
}

#[test]
fn cli_does_not_write_files() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_frame(&dir, "frame.json", &frame(&[3], 1, pool()));
    let before: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    let output = run(&[
        "--res1-anchor-manifest",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);
    let after: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    assert_eq!(before, after);
    assert_eq!(after, vec![std::ffi::OsString::from("frame.json")]);
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan (manifest_path/CLI).
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    let clean = frame(&[4], 1, pool());
    let pretty = serde_json::to_string_pretty(&clean).expect("serialize frame");

    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };
    let bs = char::from(0x5c);
    let escaped_frame_id =
        format!("\"frame_id\": \"frame-other\", \"{bs}u0066rame_id\": \"frame-2026-11-14\"");

    let cases = [
        (
            "root-frame-id.json",
            inject(
                &pretty,
                "\"frame_id\": \"frame-2026-11-14\"",
                "\"frame_id\": \"frame-other\", \"frame_id\": \"frame-2026-11-14\"",
            ),
            "/frame_id",
        ),
        (
            "array-task-id.json",
            inject(
                &pretty,
                "\"task_id\": \"alpha-0\"",
                "\"task_id\": \"alpha-x\", \"task_id\": \"alpha-0\"",
            ),
            "/tasks/0/task_id",
        ),
        (
            "escaped-frame-id.json",
            inject(
                &pretty,
                "\"frame_id\": \"frame-2026-11-14\"",
                &escaped_frame_id,
            ),
            "/frame_id",
        ),
        (
            "unknown-slash.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-anchor-frame-1\"",
                "\"schema_version\": \"res1-anchor-frame-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-anchor-frame-1\"",
                "\"schema_version\": \"res1-anchor-frame-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--res1-anchor-manifest", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write a manifest: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{pointer}: duplicate object key")),
            "case {name} stderr must carry the exact pointer {pointer} before the duplicate-key message: {stderr}"
        );
        assert!(
            stderr.contains("invalid anchor frame"),
            "case {name} must be the typed InvalidFrame surface: {stderr}"
        );
    }

    // A duplicate-free pretty frame keeps the accepted surface and frame_digest.
    let path = write_raw(&dir, "clean.json", &pretty);
    let output = run(&[
        "--res1-anchor-manifest",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(value["frame_digest"], json!(manifest(&clean).frame_digest));
}

#[test]
fn duplicate_key_scan_does_not_preempt_serde_errors() {
    let dir = TempDir::new().expect("temp dir");
    let mut deep = vec![b'['; 200];
    deep.extend_from_slice(br#"{"a":1,"a":2}"#);
    deep.extend(vec![b']'; 200]);
    let deep = String::from_utf8(deep).expect("ascii nesting");

    let cases = [
        ("trailing-comma.json", r#"{"a":1,"a":2,}"#.to_string()),
        ("number-range.json", r#"{"a":1,"a":1e999}"#.to_string()),
        ("bom.json", "\u{feff}{\"a\":1,\"a\":2}".to_string()),
        ("deep.json", deep),
    ];

    for (name, text) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--res1-anchor-manifest", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce a manifest"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid JSON anchor frame"),
            "case {name} must remain a serde parse error: {stderr}"
        );
        assert!(
            !stderr.contains("duplicate object key"),
            "case {name} must not be reported as a duplicate key: {stderr}"
        );
    }
}
