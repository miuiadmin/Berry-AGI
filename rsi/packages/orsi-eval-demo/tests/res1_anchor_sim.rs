//! `--res1-anchor-sim` tests.
//!
//! Most tests call `res1_anchor_sim::sim_value` on synthetic requests. CLI
//! tests write one request into a temp directory and run the binary, so exit
//! codes, conflicts, human output, the read-only guarantee and the JSON shape
//! are covered end to end. The golden digest test recomputes the canonical
//! request hash independently.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::res1_anchor_sim::{self, SimCell, SimReport};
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

fn write_request(dir: &TempDir, name: &str, value: &Value) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(value).expect("serialize request"),
    )
    .expect("write request");
    path
}

/// Write raw JSON text directly, so tests can inject duplicate object keys
/// that `serde_json::to_vec_pretty` would never emit.
fn write_raw(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, text).expect("write raw request");
    path
}

fn base_request() -> Value {
    json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "sim-seed-1",
        "replicates": 200,
        "alpha": 0.05,
        "n_values": [5],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "models": [{"id": "m", "kind": "independent", "q": 0.0}],
    })
}

fn sim(value: &Value) -> SimReport {
    res1_anchor_sim::sim_value("<test>", value).expect("valid simulation request")
}

fn sim_error(value: &Value) -> String {
    res1_anchor_sim::sim_value("<test>", value)
        .expect_err("invalid simulation request")
        .to_string()
}

fn approx(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "expected {expected}, got {actual}"
    );
}

fn count(rate: f64, replicates: usize) -> usize {
    (rate * replicates as f64).round() as usize
}

fn find_cell<'a>(
    report: &'a SimReport,
    n: usize,
    delta_pp: f64,
    rule: &str,
    model_id: &str,
) -> &'a SimCell {
    report
        .cells
        .iter()
        .find(|cell| {
            cell.n == n
                && (cell.delta_pp - delta_pp).abs() < 1e-12
                && cell.rule == rule
                && cell.model_id == model_id
        })
        .expect("cell is in the report")
}

fn report_value(report: &SimReport) -> Value {
    serde_json::to_value(report).expect("serialize report")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Simulated decisions and rates
// ---------------------------------------------------------------------------

#[test]
fn zero_events_point_only_is_c1() {
    let report = sim(&base_request());
    assert_eq!(report.schema_version, "res1-anchor-sim-1");
    assert_eq!(report.cells.len(), 1);
    let cell = &report.cells[0];
    assert_eq!(cell.replicates, 200);
    assert_eq!(cell.reject_rate, 0.0);
    assert_eq!(cell.c1_rate, 1.0);
    assert_eq!(cell.c2_rate, 0.0);
    assert_eq!(cell.mean_point_pp, 0.0);
    // 1 - 0.05^(1/5) = 45.07197... percentage points.
    approx(cell.mean_upper_pp, 45.07, 5e-3);
    assert_eq!(cell.status, "ok");
}

#[test]
fn zero_events_point_or_upper_rejects() {
    let mut request = base_request();
    request["rules"] = json!(["point_or_upper_rejects"]);
    let report = sim(&request);
    let cell = &report.cells[0];
    assert_eq!(cell.reject_rate, 1.0);
    assert_eq!(cell.c1_rate, 0.0);
    assert_eq!(cell.c2_rate, 0.0);
    approx(cell.mean_upper_pp, 45.07, 5e-3);
}

#[test]
fn n29_zero_events_is_c2_eligible() {
    let mut request = base_request();
    request["n_values"] = json!([29]);
    let report = sim(&request);
    let cell = &report.cells[0];
    assert_eq!(cell.reject_rate, 0.0);
    assert_eq!(cell.c1_rate, 0.0);
    assert_eq!(cell.c2_rate, 1.0);
    // 1 - 0.05^(1/29) = 9.81446... percentage points, below delta=10.
    approx(cell.mean_upper_pp, 9.81, 5e-3);
}

#[test]
fn q_one_degrades_every_task_and_rejects() {
    let mut request = base_request();
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    request["models"] = json!([{"id": "all-bad", "kind": "independent", "q": 1.0}]);
    let report = sim(&request);
    assert_eq!(report.cells.len(), 2);
    for cell in &report.cells {
        assert_eq!(cell.reject_rate, 1.0);
        assert_eq!(cell.c1_rate, 0.0);
        assert_eq!(cell.c2_rate, 0.0);
        assert_eq!(cell.mean_point_pp, 100.0);
        assert_eq!(cell.mean_upper_pp, 100.0);
    }
}

#[test]
fn fixed_k_zero_matches_zero_events() {
    let mut request = base_request();
    request["models"] = json!([{"id": "k0", "kind": "fixed_k", "k": 0}]);
    let cell = &sim(&request).cells[0];
    assert_eq!(cell.reject_rate, 0.0);
    assert_eq!(cell.c1_rate, 1.0);
    assert_eq!(cell.c2_rate, 0.0);
    approx(cell.mean_upper_pp, 45.07, 5e-3);
}

#[test]
fn fixed_k_full_is_all_degraded() {
    let mut request = base_request();
    request["models"] = json!([{"id": "k5", "kind": "fixed_k", "k": 5}]);
    let cell = &sim(&request).cells[0];
    assert_eq!(cell.reject_rate, 1.0);
    assert_eq!(cell.mean_point_pp, 100.0);
    assert_eq!(cell.mean_upper_pp, 100.0);
}

#[test]
fn fixed_k_one_matches_exact_upper_bound() {
    let mut request = base_request();
    request["n_values"] = json!([5, 10, 29]);
    request["alpha"] = json!(0.05);
    request["replicates"] = json!(5);
    request["models"] = json!([{"id": "k1", "kind": "fixed_k", "k": 1}]);
    let report = sim(&request);
    // Independent Clopper-Pearson one-sided 95% upper bounds for 1/n.
    approx(
        find_cell(&report, 5, 10.0, "point_only_rejects", "k1").mean_upper_pp,
        65.7408,
        5e-4,
    );
    approx(
        find_cell(&report, 10, 10.0, "point_only_rejects", "k1").mean_upper_pp,
        39.4163,
        5e-4,
    );
    approx(
        find_cell(&report, 29, 10.0, "point_only_rejects", "k1").mean_upper_pp,
        15.3392,
        5e-4,
    );
}

#[test]
fn alpha_and_delta_change_the_exact_classification() {
    // alpha=0.01, n=5, k=0: 1 - 0.01^(1/5) = 60.18928...pp, above delta=10.
    let mut strict = base_request();
    strict["replicates"] = json!(1);
    strict["alpha"] = json!(0.01);
    strict["models"] = json!([{"id": "zero", "kind": "independent", "q": 0.0}]);
    let report = sim(&strict);
    let cell = &report.cells[0];
    assert_eq!(cell.c1_rate, 1.0);
    approx(cell.mean_upper_pp, 60.189_282_944_650_266, 1e-9);

    // alpha=0.05, n=29, k=0: upper = 9.81446...pp. delta=9 is C1, delta=11
    // is C2; both sides of the same bound.
    let mut boundary = base_request();
    boundary["replicates"] = json!(1);
    boundary["n_values"] = json!([29]);
    boundary["delta_pp"] = json!([9, 11]);
    boundary["models"] = json!([{"id": "zero", "kind": "independent", "q": 0.0}]);
    let report = sim(&boundary);
    let c1 = find_cell(&report, 29, 9.0, "point_only_rejects", "zero");
    let c2 = find_cell(&report, 29, 11.0, "point_only_rejects", "zero");
    approx(c1.mean_upper_pp, 9.814_462_767_729_57, 1e-9);
    approx(c2.mean_upper_pp, 9.814_462_767_729_57, 1e-9);
    assert_eq!(c1.c1_rate, 1.0);
    assert_eq!(c1.c2_rate, 0.0);
    assert_eq!(c2.c1_rate, 0.0);
    assert_eq!(c2.c2_rate, 1.0);
}

#[test]
fn prng_golden_counts_and_means_are_pinned() {
    // Independent Python reimplementation of sha256 -> splitmix64 ->
    // next_f64 -> Bernoulli with the same seed; these counts and means are
    // exact for this PRNG derivation.
    let mut request = base_request();
    request["seed"] = json!("prng-golden-seed");
    request["replicates"] = json!(200);
    request["n_values"] = json!([5, 10]);
    request["delta_pp"] = json!([30]);
    request["models"] = json!([{"id": "q04", "kind": "independent", "q": 0.4}]);
    let report = sim(&request);

    let five = find_cell(&report, 5, 30.0, "point_only_rejects", "q04");
    assert_eq!(count(five.reject_rate, 200), 136);
    assert_eq!(count(five.c1_rate, 200), 64);
    assert_eq!(count(five.c2_rate, 200), 0);
    approx(five.mean_point_pp, 40.3, 1e-12);
    approx(five.mean_upper_pp, 79.174_503_251_068_7, 1e-9);

    let ten = find_cell(&report, 10, 30.0, "point_only_rejects", "q04");
    assert_eq!(count(ten.reject_rate, 200), 129);
    assert_eq!(count(ten.c1_rate, 200), 71);
    assert_eq!(count(ten.c2_rate, 200), 0);
    approx(ten.mean_point_pp, 40.35, 1e-12);
    approx(ten.mean_upper_pp, 68.755_513_958_467_99, 1e-9);
}

#[test]
fn mean_point_is_within_three_standard_errors_of_q() {
    let mut request = base_request();
    request["replicates"] = json!(2000);
    request["delta_pp"] = json!([50]);
    request["models"] = json!([{"id": "q03", "kind": "independent", "q": 0.3}]);
    let report = sim(&request);
    let cell = &report.cells[0];
    let standard_error = 100.0 * (0.3f64 * 0.7 / (5.0 * 2000.0)).sqrt();
    assert!(
        (cell.mean_point_pp - 30.0).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of 30",
        cell.mean_point_pp
    );
}

#[test]
fn same_n_cells_share_common_random_numbers() {
    let mut request = base_request();
    request["replicates"] = json!(300);
    request["n_values"] = json!([10]);
    request["delta_pp"] = json!([20, 30]);
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    request["models"] = json!([
        {"id": "noisy-a", "kind": "independent", "q": 0.4},
        {"id": "noisy-b", "kind": "independent", "q": 0.4},
    ]);
    let report = sim(&request);
    assert_eq!(report.cells.len(), 8);
    // Every cell at the same n classifies the same measurements, so the
    // per-cell means are bit-identical rather than independent draws.
    let first = &report.cells[0];
    for cell in &report.cells {
        assert_eq!(cell.mean_point_pp, first.mean_point_pp);
        assert_eq!(cell.mean_upper_pp, first.mean_upper_pp);
        if cell.rule == "point_or_upper_rejects" {
            assert_eq!(cell.c1_rate, 0.0);
        }
    }
    // Same q and different model id: identical draws and counts.
    for delta in [20.0, 30.0] {
        for rule in ["point_only_rejects", "point_or_upper_rejects"] {
            let a = find_cell(&report, 10, delta, rule, "noisy-a");
            let b = find_cell(&report, 10, delta, rule, "noisy-b");
            assert_eq!(a.reject_rate, b.reject_rate);
            assert_eq!(a.c1_rate, b.c1_rate);
            assert_eq!(a.c2_rate, b.c2_rate);
        }
    }
}

#[test]
fn fixed_k_intervals_are_degenerate_not_wilson() {
    let mut request = base_request();
    request["replicates"] = json!(50);
    request["models"] = json!([{"id": "k0", "kind": "fixed_k", "k": 0}]);
    let report = sim(&request);
    let cell = &report.cells[0];
    assert_eq!(cell.reject_rate, 0.0);
    assert_eq!(cell.c1_rate, 1.0);
    assert_eq!(cell.c2_rate, 0.0);
    for (rate, interval) in [
        (cell.reject_rate, cell.reject_ci),
        (cell.c1_rate, cell.c1_ci),
        (cell.c2_rate, cell.c2_ci),
    ] {
        assert_eq!(interval.low, rate);
        assert_eq!(interval.high, rate);
    }
}

#[test]
fn same_seed_replays_identically() {
    let mut request = base_request();
    request["replicates"] = json!(300);
    request["n_values"] = json!([10]);
    request["delta_pp"] = json!([30]);
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    request["models"] = json!([{"id": "noisy", "kind": "independent", "q": 0.4}]);
    let first = sim(&request);
    let second = sim(&request);
    assert_eq!(report_value(&first), report_value(&second));
}

#[test]
fn different_seed_changes_counts_but_not_much() {
    let mut request = base_request();
    request["seed"] = json!("sim-seed-A");
    request["replicates"] = json!(500);
    request["n_values"] = json!([5, 10]);
    request["delta_pp"] = json!([30]);
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    request["models"] = json!([{"id": "noisy", "kind": "independent", "q": 0.3}]);
    let first = sim(&request);
    request["seed"] = json!("sim-seed-B");
    let second = sim(&request);
    assert_ne!(
        report_value(&first)["cells"],
        report_value(&second)["cells"]
    );
    for (left, right) in first.cells.iter().zip(&second.cells) {
        assert!((left.reject_rate - right.reject_rate).abs() < 0.15);
        assert!((left.c1_rate - right.c1_rate).abs() < 0.15);
        assert!((left.mean_point_pp - right.mean_point_pp).abs() < 5.0);
        assert!((left.mean_upper_pp - right.mean_upper_pp).abs() < 10.0);
    }
}

#[test]
fn output_order_follows_input_order() {
    let mut request = base_request();
    request["n_values"] = json!([5, 10]);
    request["delta_pp"] = json!([10, 20]);
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    request["models"] = json!([
        {"id": "m1", "kind": "independent", "q": 0.1},
        {"id": "m2", "kind": "fixed_k", "k": 1},
    ]);
    let report = sim(&request);
    assert_eq!(report.cells.len(), 16);
    let expected: Vec<(usize, f64, &str, &str)> = [5usize, 10]
        .into_iter()
        .flat_map(|n| {
            [10.0f64, 20.0].into_iter().flat_map(move |delta| {
                ["point_only_rejects", "point_or_upper_rejects"]
                    .into_iter()
                    .flat_map(move |rule| ["m1", "m2"].map(move |model| (n, delta, rule, model)))
            })
        })
        .collect();
    for (cell, (n, delta, rule, model_id)) in report.cells.iter().zip(expected) {
        assert_eq!(cell.n, n);
        assert_eq!(cell.delta_pp, delta);
        assert_eq!(cell.rule, rule);
        assert_eq!(cell.model_id, model_id);
    }
}

#[test]
fn rates_sum_to_one_and_intervals_contain_rates() {
    let mut request = base_request();
    request["replicates"] = json!(400);
    request["n_values"] = json!([10]);
    request["delta_pp"] = json!([30]);
    request["rules"] = json!(["point_only_rejects"]);
    request["models"] = json!([{"id": "noisy", "kind": "independent", "q": 0.4}]);
    let report = sim(&request);
    for cell in &report.cells {
        approx(cell.reject_rate + cell.c1_rate + cell.c2_rate, 1.0, 1e-12);
        for (rate, interval) in [
            (cell.reject_rate, cell.reject_ci),
            (cell.c1_rate, cell.c1_ci),
            (cell.c2_rate, cell.c2_ci),
        ] {
            assert!((0.0..=1.0).contains(&interval.low));
            assert!((0.0..=1.0).contains(&interval.high));
            assert!(interval.low <= rate && rate <= interval.high);
        }
    }
}

// ---------------------------------------------------------------------------
// min_anchor_n, digest and normalization
// ---------------------------------------------------------------------------

#[test]
fn min_anchor_n_is_display_only() {
    let mut plain = base_request();
    plain["n_values"] = json!([5, 10]);
    plain["replicates"] = json!(50);
    plain["models"] = json!([{"id": "noisy", "kind": "independent", "q": 0.2}]);
    let mut hinted = plain.clone();
    hinted["min_anchor_n"] = json!(10);
    let plain_report = sim(&plain);
    let hinted_report = sim(&hinted);
    let below = find_cell(&hinted_report, 5, 10.0, "point_only_rejects", "noisy");
    let at_floor = find_cell(&hinted_report, 10, 10.0, "point_only_rejects", "noisy");
    assert_eq!(below.status, "below_min_anchor_n");
    assert_eq!(at_floor.status, "ok");
    // Minus status and the digest (min_anchor_n is a known field), the
    // simulated numbers are identical.
    for (left, right) in plain_report.cells.iter().zip(&hinted_report.cells) {
        assert_eq!(left.reject_rate, right.reject_rate);
        assert_eq!(left.c1_rate, right.c1_rate);
        assert_eq!(left.c2_rate, right.c2_rate);
        assert_eq!(left.mean_point_pp, right.mean_point_pp);
        assert_eq!(left.mean_upper_pp, right.mean_upper_pp);
    }
    assert_ne!(plain_report.request_digest, hinted_report.request_digest);
}

#[test]
fn unknown_fields_do_not_change_digest() {
    let plain = sim(&base_request());
    let mut decorated = base_request();
    decorated["comment"] = json!("ignored");
    decorated["min_anchor_n_note"] = json!({"nested": true});
    decorated["models"][0]["note"] = json!("ignored too");
    let decorated = sim(&decorated);
    assert_eq!(plain.request_digest, decorated.request_digest);
}

#[test]
fn field_order_does_not_change_digest() {
    let dir = TempDir::new().expect("tempdir");
    let first = r#"{
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "sim-seed-1",
        "replicates": 20,
        "alpha": 0.05,
        "n_values": [5],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "models": [{"id": "m", "kind": "independent", "q": 0.1}]
    }"#;
    let second = r#"{
        "models": [{"q": 0.1, "kind": "independent", "id": "m"}],
        "rules": ["point_only_rejects"],
        "delta_pp": [10],
        "n_values": [5],
        "alpha": 0.05,
        "replicates": 20,
        "seed": "sim-seed-1",
        "schema_version": "res1-anchor-sim-request-1"
    }"#;
    let first_path = dir.path().join("first.json");
    let second_path = dir.path().join("second.json");
    fs::write(&first_path, first).expect("write first");
    fs::write(&second_path, second).expect("write second");
    let first_report = res1_anchor_sim::sim_path(&first_path).expect("first request");
    let second_report = res1_anchor_sim::sim_path(&second_path).expect("second request");
    assert_eq!(first_report.request_digest, second_report.request_digest);
    assert_eq!(
        report_value(&first_report)["cells"],
        report_value(&second_report)["cells"]
    );
}

#[test]
fn request_digest_matches_canonical_reconstruction() {
    let report = sim(&base_request());
    // Sorted keys, no whitespace, only known fields; floats in serde_json's
    // shortest round-trip form.
    let canonical = concat!(
        r#"{"alpha":0.05,"delta_pp":[10.0],"models":[{"id":"m","kind":"independent","q":0.0}],"#,
        r#""n_values":[5],"replicates":200,"rules":["point_only_rejects"],"#,
        r#""schema_version":"res1-anchor-sim-request-1","seed":"sim-seed-1"}"#
    );
    assert_eq!(report.request_digest, sha256_hex(canonical.as_bytes()));
    assert_eq!(report.request_digest.len(), 64);
    assert!(
        report
            .request_digest
            .chars()
            .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase())
    );
}

#[test]
fn digest_covers_seed_and_thresholds() {
    let plain = sim(&base_request());
    for (key, value) in [
        ("seed", json!("another-seed")),
        ("replicates", json!(201)),
        ("alpha", json!(0.01)),
        ("delta_pp", json!([11])),
    ] {
        let mut changed = base_request();
        changed[key] = value;
        assert_ne!(
            plain.request_digest,
            sim(&changed).request_digest,
            "changing {key} must change the digest"
        );
    }
}

// ---------------------------------------------------------------------------
// Typed errors
// ---------------------------------------------------------------------------

#[test]
fn q_range_and_type_are_enforced() {
    for q in [json!(-0.1), json!(1.1), json!("0.1")] {
        let mut request = base_request();
        request["models"][0]["q"] = q.clone();
        assert!(sim_error(&request).contains("q"));
    }
    let mut missing = base_request();
    missing["models"][0] = json!({"id": "m", "kind": "independent"});
    assert!(sim_error(&missing).contains("q"));
}

#[test]
fn k_errors_are_enforced() {
    let mut missing = base_request();
    missing["models"][0] = json!({"id": "m", "kind": "fixed_k"});
    assert!(sim_error(&missing).contains("k"));
    let mut negative = base_request();
    negative["models"][0] = json!({"id": "m", "kind": "fixed_k", "k": -1});
    assert!(sim_error(&negative).contains("k"));
    let mut fractional = base_request();
    fractional["models"][0] = json!({"id": "m", "kind": "fixed_k", "k": 1.5});
    assert!(sim_error(&fractional).contains("k"));
    let mut too_big = base_request();
    too_big["n_values"] = json!([5, 29]);
    too_big["models"] = json!([{"id": "m", "kind": "fixed_k", "k": 10}]);
    assert!(sim_error(&too_big).contains("smallest n"));
}

#[test]
fn replicates_alpha_and_enums_are_enforced() {
    for replicates in [json!(0), json!(100_001), json!(-1), json!(1.5)] {
        let mut request = base_request();
        request["replicates"] = replicates;
        assert!(sim_error(&request).contains("replicates"));
    }
    for alpha in [
        json!(0.0),
        json!(0.51),
        json!(0.6),
        json!(1.0),
        json!(-0.1),
        json!("0.05"),
    ] {
        let mut request = base_request();
        request["alpha"] = alpha;
        assert!(sim_error(&request).contains("alpha"));
    }
    // A one-sided level above 0.5 is not a meaningful upper confidence level;
    // the boundary 0.5 itself is accepted.
    let mut boundary = base_request();
    boundary["alpha"] = json!(0.5);
    assert_eq!(sim(&boundary).cells.len(), 1);
    let mut bad_kind = base_request();
    bad_kind["models"] = json!([{"id": "m", "kind": "poisson", "q": 0.1}]);
    assert!(sim_error(&bad_kind).contains("unknown kind"));
    let mut bad_rule = base_request();
    bad_rule["rules"] = json!(["point_only"]);
    assert!(sim_error(&bad_rule).contains("unknown rule"));
}

#[test]
fn model_ids_and_rules_are_unique_and_non_empty() {
    let mut duplicate = base_request();
    duplicate["models"] = json!([
        {"id": "same", "kind": "independent", "q": 0.1},
        {"id": "same", "kind": "fixed_k", "k": 0},
    ]);
    assert!(sim_error(&duplicate).contains("duplicate model id"));
    let mut empty = base_request();
    empty["models"] = json!([{"id": "", "kind": "independent", "q": 0.1}]);
    assert!(sim_error(&empty).contains("id"));
    let mut duplicate_rule = base_request();
    duplicate_rule["rules"] = json!(["point_only_rejects", "point_only_rejects"]);
    assert!(sim_error(&duplicate_rule).contains("duplicate rule"));
}

#[test]
fn arrays_must_be_non_empty_sorted_and_deduplicated() {
    for n_values in [
        json!([]),
        json!([10, 5]),
        json!([5, 5]),
        json!([0]),
        json!([100_001]),
    ] {
        let mut request = base_request();
        request["n_values"] = n_values;
        assert!(sim_error(&request).contains("n_values"));
    }
    for delta_pp in [
        json!([]),
        json!([10, 5]),
        json!([10, 10]),
        json!([0]),
        json!([100]),
    ] {
        let mut request = base_request();
        request["delta_pp"] = delta_pp;
        assert!(sim_error(&request).contains("delta_pp"));
    }
    let mut no_rules = base_request();
    no_rules["rules"] = json!([]);
    assert!(sim_error(&no_rules).contains("rules"));
    let mut no_models = base_request();
    no_models["models"] = json!([]);
    assert!(sim_error(&no_models).contains("models"));
}

#[test]
fn schema_and_required_fields_are_enforced() {
    let mut missing_schema = base_request();
    missing_schema
        .as_object_mut()
        .expect("object request")
        .remove("schema_version");
    assert!(sim_error(&missing_schema).contains("schema_version"));
    let mut wrong_schema = base_request();
    wrong_schema["schema_version"] = json!("res1-anchor-sim-request-2");
    assert!(sim_error(&wrong_schema).contains("unsupported"));
    let mut missing_seed = base_request();
    missing_seed.as_object_mut().expect("object").remove("seed");
    assert!(sim_error(&missing_seed).contains("seed"));
    let mut empty_seed = base_request();
    empty_seed["seed"] = json!("");
    assert!(sim_error(&empty_seed).contains("seed"));
    let mut bad_min = base_request();
    bad_min["min_anchor_n"] = json!(0);
    assert!(sim_error(&bad_min).contains("min_anchor_n"));
    let not_object = json!([1, 2, 3]);
    assert!(sim_error(&not_object).contains("JSON object"));
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[test]
fn cli_json_shape_and_exit_zero() {
    let dir = TempDir::new().expect("tempdir");
    let mut request = base_request();
    request["replicates"] = json!(50);
    request["min_anchor_n"] = json!(5);
    let path = write_request(&dir, "request.json", &request);
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(
        exit_code(&output),
        0,
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    assert_eq!(report["schema_version"], "res1-anchor-sim-1");
    assert_eq!(report["source"], path.display().to_string());
    let digest = report["request_digest"].as_str().expect("digest string");
    assert_eq!(digest.len(), 64);
    let cells = report["cells"].as_array().expect("cells array");
    assert_eq!(cells.len(), 1);
    let cell = &cells[0];
    for key in [
        "n",
        "delta_pp",
        "rule",
        "model_id",
        "replicates",
        "reject_rate",
        "c1_rate",
        "c2_rate",
        "reject_ci",
        "c1_ci",
        "c2_ci",
        "mean_point_pp",
        "mean_upper_pp",
        "status",
    ] {
        assert!(cell.get(key).is_some(), "cell is missing `{key}`");
    }
    assert_eq!(cell["n"], 5);
    assert_eq!(cell["rule"], "point_only_rejects");
    assert_eq!(cell["model_id"], "m");
    assert_eq!(cell["status"], "ok");
    for ci_key in ["reject_ci", "c1_ci", "c2_ci"] {
        let interval = &cell[ci_key];
        for bound in ["low", "high"] {
            let value = interval[bound].as_f64().expect("numeric bound");
            assert!((0.0..=1.0).contains(&value));
        }
    }
    let caveats = report["caveats"].as_array().expect("caveats array");
    assert!(caveats.len() >= 6);
    let joined = caveats
        .iter()
        .map(|caveat| caveat.as_str().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ");
    for token in [
        "simulation_not_measurement",
        "models_are_injected_assumptions",
        "thresholds_are_inputs_not_signed",
        "not_a_power_proof",
        "point_or_upper_is_literal_t03_row",
        "min_anchor_n_is_display_only",
    ] {
        assert!(joined.contains(token), "missing caveat `{token}`");
    }
}

#[test]
fn cli_human_output_has_one_line_per_cell() {
    let dir = TempDir::new().expect("tempdir");
    let mut request = base_request();
    request["n_values"] = json!([5, 10]);
    request["rules"] = json!(["point_only_rejects", "point_or_upper_rejects"]);
    let path = write_request(&dir, "request.json", &request);
    let output = run(&["--res1-anchor-sim", path.to_str().expect("utf8 path")]);
    assert_eq!(exit_code(&output), 0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let cell_lines = stdout
        .lines()
        .filter(|line| line.starts_with("n="))
        .collect::<Vec<_>>();
    assert_eq!(cell_lines.len(), 4);
    for line in cell_lines {
        for token in [
            "delta=",
            "rule=",
            "model=",
            "reject=",
            "c1=",
            "c2=",
            "mean_point=",
            "mean_upper=",
            "status=",
        ] {
            assert!(
                line.contains(token),
                "cell line is missing `{token}`: {line}"
            );
        }
        assert!(line.contains("status=ok"));
    }
    assert!(stdout.contains("request_digest:"));
    assert!(stdout.contains("caveat: simulation_not_measurement"));
    assert!(stdout.contains("simulation of injected models only"));
}

#[test]
fn cli_below_min_anchor_n_exits_zero_and_labels_status() {
    let dir = TempDir::new().expect("tempdir");
    let mut request = base_request();
    request["replicates"] = json!(20);
    request["min_anchor_n"] = json!(10);
    let path = write_request(&dir, "request.json", &request);
    let path = path.to_str().expect("utf8 path").to_string();

    let json_output = run(&["--res1-anchor-sim", &path, "--json"]);
    assert_eq!(
        exit_code(&json_output),
        0,
        "below_min_anchor_n must not affect the exit code"
    );
    let report: Value = serde_json::from_slice(&json_output.stdout).expect("JSON report");
    assert_eq!(report["cells"][0]["status"], "below_min_anchor_n");
    let joined = report["caveats"]
        .as_array()
        .expect("caveats array")
        .iter()
        .map(|caveat| caveat.as_str().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("min_anchor_n_is_display_only"));
    assert!(joined.contains("point_or_upper_is_literal_t03_row"));

    let human_output = run(&["--res1-anchor-sim", &path]);
    assert_eq!(exit_code(&human_output), 0);
    let stdout = String::from_utf8_lossy(&human_output.stdout);
    assert!(stdout.contains("status=below_min_anchor_n"));
    assert!(stdout.contains("caveat: min_anchor_n_is_display_only"));
    assert!(stdout.contains("caveat: point_or_upper_is_literal_t03_row"));
}

#[test]
fn cli_usage_errors_exit_two() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_request(&dir, "request.json", &base_request());
    let path = path.to_str().expect("utf8 path").to_string();

    let missing_value = run(&["--res1-anchor-sim"]);
    assert_eq!(exit_code(&missing_value), 2);

    let extra = run(&["--res1-anchor-sim", &path, "extra.json"]);
    assert_eq!(exit_code(&extra), 2);
    assert!(String::from_utf8_lossy(&extra.stderr).contains("unexpected positional"));

    let conflict = run(&["--res1-anchor-sim", &path, "--out", "/tmp/x.json"]);
    assert_eq!(exit_code(&conflict), 2);
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("cannot be combined"));

    let other_res1 = run(&["--res1-anchor-sim", &path, "--res1-plan", "/tmp/plan.json"]);
    assert_eq!(exit_code(&other_res1), 2);
}

#[test]
fn cli_input_errors_exit_one() {
    let dir = TempDir::new().expect("tempdir");
    let missing = dir.path().join("missing.json");
    let output = run(&["--res1-anchor-sim", missing.to_str().expect("utf8 path")]);
    assert_eq!(exit_code(&output), 1);

    let broken = dir.path().join("broken.json");
    fs::write(&broken, "{not json").expect("write broken");
    let output = run(&["--res1-anchor-sim", broken.to_str().expect("utf8 path")]);
    assert_eq!(exit_code(&output), 1);

    let mut wrong_schema = base_request();
    wrong_schema["schema_version"] = json!("res1-anchor-sim-request-9");
    let wrong_schema = write_request(&dir, "wrong-schema.json", &wrong_schema);
    let output = run(&[
        "--res1-anchor-sim",
        wrong_schema.to_str().expect("utf8 path"),
    ]);
    assert_eq!(exit_code(&output), 1);

    let mut bad_q = base_request();
    bad_q["models"][0]["q"] = json!(1.5);
    let bad_q = write_request(&dir, "bad-q.json", &bad_q);
    let output = run(&[
        "--res1-anchor-sim",
        bad_q.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("RES-1 anchor simulation failed"));
    assert!(output.stdout.is_empty());
}

#[test]
fn cli_is_read_only() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_request(&dir, "request.json", &base_request());
    let before: Vec<PathBuf> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .collect();
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);
    let mut after: Vec<PathBuf> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .collect();
    let mut before_sorted = before;
    before_sorted.sort();
    after.sort();
    assert_eq!(before_sorted, after);
    // No temporary report files leaked into the request directory.
    assert!(after.iter().all(|entry| {
        !entry
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .contains(".tmp")
    }));
}

#[test]
fn cli_rejects_double_dash_flag_syntax() {
    let output = run(&["--res1-anchor-sim=/tmp/request.json"]);
    assert_eq!(exit_code(&output), 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported flag syntax"));
}

// ---------------------------------------------------------------------------
// M3/M4/M5: new kinds, request fields and streams
// ---------------------------------------------------------------------------

fn m3_request() -> Value {
    json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m3-test-seed",
        "replicates": 50,
        "alpha": 0.05,
        "n_values": [5],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "family_count": 4,
        "anchor_selection": "round_robin",
        "models": [{
            "id": "m3",
            "kind": "family_clustered",
            "affected_family_prob": 0.3,
            "family_q_low": 0.1,
            "family_q_high": 0.5,
        }],
    })
}

fn m4_request(unit: &str) -> Value {
    let mut request = json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m4-test-seed",
        "replicates": 50,
        "alpha": 0.05,
        "n_values": [5],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "anchor_selection": "round_robin",
        "models": [{
            "id": "m4",
            "kind": "single_disaster",
            "base_q": 0.1,
            "disaster_unit": unit,
            "disaster_prob": 0.5,
        }],
    });
    if unit == "family" {
        request["family_count"] = json!(4);
    }
    request
}

fn m5_request() -> Value {
    json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m5-test-seed",
        "replicates": 50,
        "alpha": 0.05,
        "n_values": [5],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "anchor_selection": "round_robin",
        "models": [{
            "id": "m5",
            "kind": "run_noise",
            "run_count": 3,
            "aggregation": "any_fail",
            "run_shift_prob": 0.2,
            "run_q_low": 0.1,
            "run_q_high": 0.5,
        }],
    })
}

fn remove_model_field(mut request: Value, field: &str) -> Value {
    request["models"][0]
        .as_object_mut()
        .expect("model object")
        .remove(field);
    request
}

fn readme_request() -> Value {
    json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "s2-pilot-seed-1",
        "replicates": 200,
        "alpha": 0.05,
        "n_values": [5, 29],
        "delta_pp": [10],
        "rules": ["point_only_rejects", "point_or_upper_rejects"],
        "models": [
            {"id": "never-degrades", "kind": "independent", "q": 0},
            {"id": "always-degrades", "kind": "independent", "q": 1}
        ],
        "min_anchor_n": 29,
    })
}

/// The mixed legacy + M3/M4/M5 example frozen in the package README.
fn readme_m3_m5_request() -> Value {
    json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m3-m5-example-seed",
        "replicates": 200,
        "alpha": 0.05,
        "n_values": [5, 10],
        "delta_pp": [10],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "family_count": 4,
        "anchor_selection": "round_robin",
        "models": [
            {"id": "never-degrades", "kind": "independent", "q": 0},
            {"id": "family-effect", "kind": "family_clustered", "affected_family_prob": 0.5, "family_q_low": 0.05, "family_q_high": 0.8},
            {"id": "one-disaster", "kind": "single_disaster", "base_q": 0.05, "disaster_unit": "family", "disaster_prob": 1.0},
            {"id": "run-regime", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.05, "run_q_high": 0.5}
        ],
    })
}

const LEGACY_SERIALIZED: &str = r#"{"schema_version":"res1-anchor-sim-1","source":"<test>","request_digest":"969df6c73d1927d2fa0b0d4cd3fa4282b11833c846916df744dd8450de1097f6","cells":[{"n":5,"delta_pp":10.0,"rule":"point_only_rejects","model_id":"never-degrades","replicates":200,"reject_rate":0.0,"c1_rate":1.0,"c2_rate":0.0,"reject_ci":{"low":0.0,"high":0.018845326377266575},"c1_ci":{"low":0.9811546736227335,"high":1.0},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":0.0,"mean_upper_pp":45.071972834693995,"status":"below_min_anchor_n"},{"n":5,"delta_pp":10.0,"rule":"point_only_rejects","model_id":"always-degrades","replicates":200,"reject_rate":1.0,"c1_rate":0.0,"c2_rate":0.0,"reject_ci":{"low":0.9811546736227335,"high":1.0},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":100.0,"mean_upper_pp":100.0,"status":"below_min_anchor_n"},{"n":5,"delta_pp":10.0,"rule":"point_or_upper_rejects","model_id":"never-degrades","replicates":200,"reject_rate":1.0,"c1_rate":0.0,"c2_rate":0.0,"reject_ci":{"low":0.9811546736227335,"high":1.0},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":0.0,"mean_upper_pp":45.071972834693995,"status":"below_min_anchor_n"},{"n":5,"delta_pp":10.0,"rule":"point_or_upper_rejects","model_id":"always-degrades","replicates":200,"reject_rate":1.0,"c1_rate":0.0,"c2_rate":0.0,"reject_ci":{"low":0.9811546736227335,"high":1.0},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":100.0,"mean_upper_pp":100.0,"status":"below_min_anchor_n"},{"n":29,"delta_pp":10.0,"rule":"point_only_rejects","model_id":"never-degrades","replicates":200,"reject_rate":0.0,"c1_rate":0.0,"c2_rate":1.0,"reject_ci":{"low":0.0,"high":0.018845326377266575},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.9811546736227335,"high":1.0},"mean_point_pp":0.0,"mean_upper_pp":9.814462767729548,"status":"ok"},{"n":29,"delta_pp":10.0,"rule":"point_only_rejects","model_id":"always-degrades","replicates":200,"reject_rate":1.0,"c1_rate":0.0,"c2_rate":0.0,"reject_ci":{"low":0.9811546736227335,"high":1.0},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":100.0,"mean_upper_pp":100.0,"status":"ok"},{"n":29,"delta_pp":10.0,"rule":"point_or_upper_rejects","model_id":"never-degrades","replicates":200,"reject_rate":0.0,"c1_rate":0.0,"c2_rate":1.0,"reject_ci":{"low":0.0,"high":0.018845326377266575},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.9811546736227335,"high":1.0},"mean_point_pp":0.0,"mean_upper_pp":9.814462767729548,"status":"ok"},{"n":29,"delta_pp":10.0,"rule":"point_or_upper_rejects","model_id":"always-degrades","replicates":200,"reject_rate":1.0,"c1_rate":0.0,"c2_rate":0.0,"reject_ci":{"low":0.9811546736227335,"high":1.0},"c1_ci":{"low":0.0,"high":0.018845326377266575},"c2_ci":{"low":0.0,"high":0.018845326377266575},"mean_point_pp":100.0,"mean_upper_pp":100.0,"status":"ok"}],"caveats":["simulation_not_measurement: every count comes from a deterministic pseudo-random simulation of injected models. It is not a measurement of any real model or task set and must not be cited as an observed pass, degradation or rejection rate.","models_are_injected_assumptions: independent q and fixed_k are assumed degradation mechanisms, not fitted or estimated parameters. The reported rates are exactly as good as those assumptions and inherit their bias.","thresholds_are_inputs_not_signed: alpha, delta_pp, n_values and rules are request inputs, not owner-signed RES-1 thresholds. This command cannot sign, ratify or change a threshold; the output only shows what the supplied thresholds would do under the supplied models.","not_a_power_proof: Monte Carlo rates with Wilson intervals describe this simulated ensemble only. They are not a power calculation, not a guarantee that a real effect would be detected, and not evidence for any claim grade.","point_or_upper_is_literal_t03_row: `point_or_upper_rejects` encodes the literal S2 T-03 rule row (REJECT iff upper > delta_pp) and has no C1 branch, so its c1_rate is always 0 and its c2_rate is only C2-eligible by that row. It is not the provisional T-03 assignment that puts point <= delta_pp < upper in C1, and no owner-signed rule variant exists yet.","min_anchor_n_is_display_only: when present, min_anchor_n only marks cells whose n is below it as below_min_anchor_n. It changes no simulated event, rate or decision, and it is not a threshold verdict."]}"#;

const LEGACY_CAVEAT_TOKENS: [&str; 6] = [
    "simulation_not_measurement",
    "models_are_injected_assumptions",
    "thresholds_are_inputs_not_signed",
    "not_a_power_proof",
    "point_or_upper_is_literal_t03_row",
    "min_anchor_n_is_display_only",
];

const NEW_CAVEAT_TOKENS: [&str; 6] = [
    "family_clustered_icc_is_declared_not_estimated",
    "single_disaster_is_uniform_single_site",
    "run_noise_k_reduces_measurement_variance_only",
    "cp_upper_is_iid_rule_under_overdispersion",
    "new_kind_intervals_are_replicate_level",
    "universe_parameters_are_unsigned_inputs",
];

#[test]
fn legacy_report_matches_readme_golden() {
    let report = sim(&readme_request());
    assert_eq!(
        report.request_digest,
        "969df6c73d1927d2fa0b0d4cd3fa4282b11833c846916df744dd8450de1097f6"
    );
    let cases = [
        (
            5usize,
            "point_only_rejects",
            "never-degrades",
            0.0,
            1.0,
            0.0,
            0.0,
            45.071_972_834_693_995,
            "below_min_anchor_n",
        ),
        (
            5,
            "point_only_rejects",
            "always-degrades",
            1.0,
            0.0,
            0.0,
            100.0,
            100.0,
            "below_min_anchor_n",
        ),
        (
            5,
            "point_or_upper_rejects",
            "never-degrades",
            1.0,
            0.0,
            0.0,
            0.0,
            45.071_972_834_693_995,
            "below_min_anchor_n",
        ),
        (
            5,
            "point_or_upper_rejects",
            "always-degrades",
            1.0,
            0.0,
            0.0,
            100.0,
            100.0,
            "below_min_anchor_n",
        ),
        (
            29,
            "point_only_rejects",
            "never-degrades",
            0.0,
            0.0,
            1.0,
            0.0,
            9.814_462_767_729_548,
            "ok",
        ),
        (
            29,
            "point_only_rejects",
            "always-degrades",
            1.0,
            0.0,
            0.0,
            100.0,
            100.0,
            "ok",
        ),
        (
            29,
            "point_or_upper_rejects",
            "never-degrades",
            0.0,
            0.0,
            1.0,
            0.0,
            9.814_462_767_729_548,
            "ok",
        ),
        (
            29,
            "point_or_upper_rejects",
            "always-degrades",
            1.0,
            0.0,
            0.0,
            100.0,
            100.0,
            "ok",
        ),
    ];
    for (n, rule, model_id, reject, c1, c2, mean_point, mean_upper, status) in cases {
        let cell = find_cell(&report, n, 10.0, rule, model_id);
        assert_eq!(cell.reject_rate, reject);
        assert_eq!(cell.c1_rate, c1);
        assert_eq!(cell.c2_rate, c2);
        approx(cell.mean_point_pp, mean_point, 1e-12);
        approx(cell.mean_upper_pp, mean_upper, 1e-9);
        assert_eq!(cell.status, status);
    }
}

#[test]
fn mixed_example_matches_readme_golden() {
    // Pins the README's mixed legacy + M3/M4/M5 request: the digest and all
    // eight cell numbers are the frozen output of this exact request. The M4
    // rows exercise `R = base ∪ disaster unit` with base_q=0.05 and
    // disaster_prob=1.0 (mean 29.00pp at n=5 and 29.30pp at n=10).
    let report = sim(&readme_m3_m5_request());
    assert_eq!(
        report.request_digest,
        "b019d57008606d2b69242b020f007da83fdaf6c080c63c74083437bcc2f9d865"
    );
    let cases = [
        (
            5usize,
            "never-degrades",
            0.0,
            1.0,
            0.0,
            0.0,
            45.071_972_834_693_995,
        ),
        (
            5,
            "family-effect",
            0.89,
            0.11,
            0.0,
            43.6,
            79.517_472_874_171_65,
        ),
        (
            5,
            "one-disaster",
            1.0,
            0.0,
            0.0,
            29.0,
            72.374_547_187_710_85,
        ),
        (
            5,
            "run-regime",
            0.795,
            0.205,
            0.0,
            35.3,
            73.727_603_180_824_2,
        ),
        (
            10,
            "never-degrades",
            0.0,
            1.0,
            0.0,
            0.0,
            25.886_555_089_305_165,
        ),
        (
            10,
            "family-effect",
            0.865,
            0.135,
            0.0,
            43.65,
            69.925_693_083_495_12,
        ),
        (
            10,
            "one-disaster",
            1.0,
            0.0,
            0.0,
            29.3,
            59.703_222_948_947_57,
        ),
        (
            10,
            "run-regime",
            0.73,
            0.27,
            0.0,
            35.55,
            62.364_963_712_658_99,
        ),
    ];
    assert_eq!(report.cells.len(), cases.len());
    for (n, model_id, reject, c1, c2, point, upper) in cases {
        let cell = find_cell(&report, n, 10.0, "point_only_rejects", model_id);
        assert_eq!(cell.replicates, 200, "n={n} model={model_id}");
        assert_eq!(cell.status, "ok", "n={n} model={model_id}");
        approx(cell.reject_rate, reject, 1e-12);
        approx(cell.c1_rate, c1, 1e-12);
        approx(cell.c2_rate, c2, 1e-12);
        approx(cell.mean_point_pp, point, 1e-12);
        approx(cell.mean_upper_pp, upper, 1e-12);
        assert!(cell.mean_point_pp <= 100.0, "n={n} model={model_id}");
    }
}

#[test]
fn legacy_report_serialization_is_byte_identical() {
    let report = sim(&readme_request());
    let serialized = serde_json::to_string(&report).expect("serialize report");
    assert_eq!(serialized, LEGACY_SERIALIZED);
    assert!(serialized.starts_with(
        r#"{"schema_version":"res1-anchor-sim-1","source":"<test>","request_digest":"#
    ));
    assert!(serialized.contains(r#""cells":["#));
    let cells_index = serialized.find(r#""cells""#).expect("cells key");
    let caveats_index = serialized.find(r#""caveats""#).expect("caveats key");
    assert!(cells_index < caveats_index);
}

#[test]
fn legacy_cell_keys_are_exactly_documented() {
    let report = sim(&readme_request());
    let value = report_value(&report);
    for cell in value["cells"].as_array().expect("cells array") {
        let object = cell.as_object().expect("cell object");
        let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        let expected: BTreeSet<&str> = [
            "n",
            "delta_pp",
            "rule",
            "model_id",
            "replicates",
            "reject_rate",
            "c1_rate",
            "c2_rate",
            "reject_ci",
            "c1_ci",
            "c2_ci",
            "mean_point_pp",
            "mean_upper_pp",
            "status",
        ]
        .into_iter()
        .collect();
        assert_eq!(keys, expected);
    }
}

#[test]
fn legacy_omits_new_digest_keys_when_absent() {
    let report = sim(&readme_request());
    let canonical = concat!(
        r#"{"alpha":0.05,"delta_pp":[10.0],"min_anchor_n":29,"models":[{"id":"never-degrades","kind":"independent","q":0.0},"#,
        r#"{"id":"always-degrades","kind":"independent","q":1.0}],"n_values":[5,29],"replicates":200,"#,
        r#""rules":["point_only_rejects","point_or_upper_rejects"],"schema_version":"res1-anchor-sim-request-1","seed":"s2-pilot-seed-1"}"#
    );
    assert_eq!(report.request_digest, sha256_hex(canonical.as_bytes()));
    for key in [
        "universe_n",
        "family_count",
        "anchor_selection",
        "selection_seed",
        "anchor_order",
        "affected_family_prob",
        "run_count",
        "disaster_unit",
    ] {
        assert!(!canonical.contains(key), "canonical JSON leaks `{key}`");
    }
}

#[test]
fn mixed_kinds_keep_legacy_cell_numbers() {
    let mut legacy = base_request();
    legacy["replicates"] = json!(300);
    legacy["n_values"] = json!([5, 10]);
    legacy["delta_pp"] = json!([20]);
    legacy["models"] = json!([
        {"id": "ind", "kind": "independent", "q": 0.3},
        {"id": "fk", "kind": "fixed_k", "k": 1},
    ]);
    let pure = sim(&legacy);
    let mut mixed = legacy.clone();
    mixed["universe_n"] = json!(12);
    mixed["anchor_selection"] = json!("round_robin");
    mixed["models"] = json!([
        {"id": "ind", "kind": "independent", "q": 0.3},
        {"id": "fk", "kind": "fixed_k", "k": 1},
        {
            "id": "rn",
            "kind": "run_noise",
            "run_count": 3,
            "aggregation": "any_fail",
            "run_shift_prob": 0.2,
            "run_q_low": 0.1,
            "run_q_high": 0.5,
        },
    ]);
    let mixed_report = sim(&mixed);
    for model_id in ["ind", "fk"] {
        for n in [5usize, 10] {
            let before = find_cell(&pure, n, 20.0, "point_only_rejects", model_id);
            let after = find_cell(&mixed_report, n, 20.0, "point_only_rejects", model_id);
            assert_eq!(before.reject_rate, after.reject_rate);
            assert_eq!(before.c1_rate, after.c1_rate);
            assert_eq!(before.c2_rate, after.c2_rate);
            assert_eq!(before.mean_point_pp, after.mean_point_pp);
            assert_eq!(before.mean_upper_pp, after.mean_upper_pp);
        }
    }
    assert_ne!(pure.request_digest, mixed_report.request_digest);
    assert_eq!(pure.caveats.len(), 6);
    assert_eq!(mixed_report.caveats.len(), 13);
}

#[test]
fn new_kind_requires_universe_and_selection() {
    let mut no_universe = m3_request();
    no_universe
        .as_object_mut()
        .expect("request object")
        .remove("universe_n");
    assert!(sim_error(&no_universe).contains("universe_n"));
    let mut no_selection = m3_request();
    no_selection
        .as_object_mut()
        .expect("request object")
        .remove("anchor_selection");
    assert!(sim_error(&no_selection).contains("anchor_selection"));
}

#[test]
fn new_kind_requires_own_parameters() {
    let cases = [
        (m3_request(), "affected_family_prob"),
        (m3_request(), "family_q_low"),
        (m3_request(), "family_q_high"),
        (m4_request("task"), "base_q"),
        (m4_request("task"), "disaster_unit"),
        (m4_request("task"), "disaster_prob"),
        (m5_request(), "run_count"),
        (m5_request(), "aggregation"),
        (m5_request(), "run_shift_prob"),
        (m5_request(), "run_q_low"),
        (m5_request(), "run_q_high"),
    ];
    for (request, field) in cases {
        let error = sim_error(&remove_model_field(request, field));
        assert!(error.contains(field), "error for `{field}`: {error}");
    }
}

#[test]
fn new_fields_on_legacy_and_other_kinds_are_rejected() {
    let mut independent_with_universe = base_request();
    independent_with_universe["universe_n"] = json!(5);
    assert!(sim_error(&independent_with_universe).contains("universe_n"));

    let mut fixed_with_family = base_request();
    fixed_with_family["models"] = json!([{
        "id": "m",
        "kind": "fixed_k",
        "k": 0,
        "affected_family_prob": 0.5,
    }]);
    assert!(sim_error(&fixed_with_family).contains("affected_family_prob"));

    let mut family_with_base = m3_request();
    family_with_base["models"][0]["base_q"] = json!(0.1);
    assert!(sim_error(&family_with_base).contains("base_q"));

    let mut disaster_with_runs = m4_request("task");
    disaster_with_runs["models"][0]["run_count"] = json!(3);
    assert!(sim_error(&disaster_with_runs).contains("run_count"));

    let mut run_with_q = m5_request();
    run_with_q["models"][0]["q"] = json!(0.1);
    assert!(sim_error(&run_with_q).contains("field `q`"));

    let mut run_with_k = m5_request();
    run_with_k["models"][0]["k"] = json!(1);
    assert!(sim_error(&run_with_k).contains("field `k`"));
}

#[test]
fn universe_must_cover_largest_n() {
    let mut request = m3_request();
    request["n_values"] = json!([5, 29]);
    request["universe_n"] = json!(10);
    assert!(sim_error(&request).contains("universe_n"));
    request["universe_n"] = json!(29);
    assert_eq!(sim(&request).cells.len(), 2);
    request["universe_n"] = json!(100_001);
    assert!(sim_error(&request).contains("universe_n"));
    request["universe_n"] = json!(0);
    assert!(sim_error(&request).contains("universe_n"));
}

#[test]
fn family_count_bounds_and_requirement() {
    let mut missing = m3_request();
    missing
        .as_object_mut()
        .expect("request object")
        .remove("family_count");
    assert!(sim_error(&missing).contains("family_count"));

    let mut too_big = m3_request();
    too_big["family_count"] = json!(13);
    assert!(sim_error(&too_big).contains("family_count"));

    let mut zero = m3_request();
    zero["family_count"] = json!(0);
    assert!(sim_error(&zero).contains("family_count"));

    let mut m5_with_family = m5_request();
    m5_with_family["family_count"] = json!(4);
    assert!(sim_error(&m5_with_family).contains("family_count"));

    let mut m4_task_with_family = m4_request("task");
    m4_task_with_family["family_count"] = json!(4);
    assert!(sim_error(&m4_task_with_family).contains("family_count"));

    let mut m4_family = m4_request("family");
    m4_family
        .as_object_mut()
        .expect("request object")
        .remove("family_count");
    assert!(sim_error(&m4_family).contains("family_count"));
}

#[test]
fn selection_mode_fields_are_consistent() {
    let mut srs_missing = m3_request();
    srs_missing["anchor_selection"] = json!("srs");
    assert!(sim_error(&srs_missing).contains("selection_seed"));

    let mut srs_empty = m3_request();
    srs_empty["anchor_selection"] = json!("srs");
    srs_empty["selection_seed"] = json!("");
    assert!(sim_error(&srs_empty).contains("selection_seed"));

    let mut srs_with_order = m3_request();
    srs_with_order["anchor_selection"] = json!("srs");
    srs_with_order["selection_seed"] = json!("seed-a");
    srs_with_order["anchor_order"] = json!([0, 1, 2, 3, 4]);
    assert!(sim_error(&srs_with_order).contains("anchor_order"));

    let mut fixed_missing = m3_request();
    fixed_missing["anchor_selection"] = json!("fixed_ids");
    assert!(sim_error(&fixed_missing).contains("anchor_order"));

    let mut fixed_short = m3_request();
    fixed_short["anchor_selection"] = json!("fixed_ids");
    fixed_short["anchor_order"] = json!([0, 1, 2]);
    assert!(sim_error(&fixed_short).contains("anchor_order"));

    let mut fixed_duplicate = m3_request();
    fixed_duplicate["anchor_selection"] = json!("fixed_ids");
    fixed_duplicate["anchor_order"] = json!([0, 1, 2, 3, 3]);
    assert!(sim_error(&fixed_duplicate).contains("duplicate"));

    let mut fixed_out_of_range = m3_request();
    fixed_out_of_range["anchor_selection"] = json!("fixed_ids");
    fixed_out_of_range["anchor_order"] = json!([0, 1, 2, 3, 12]);
    assert!(sim_error(&fixed_out_of_range).contains("anchor_order"));

    let mut fixed_with_seed = m3_request();
    fixed_with_seed["anchor_selection"] = json!("fixed_ids");
    fixed_with_seed["anchor_order"] = json!([0, 1, 2, 3, 4]);
    fixed_with_seed["selection_seed"] = json!("seed-a");
    assert!(sim_error(&fixed_with_seed).contains("selection_seed"));

    let mut round_robin_with_seed = m3_request();
    round_robin_with_seed["selection_seed"] = json!("seed-a");
    assert!(sim_error(&round_robin_with_seed).contains("selection_seed"));

    let mut round_robin_with_order = m3_request();
    round_robin_with_order["anchor_order"] = json!([0, 1, 2, 3, 4]);
    assert!(sim_error(&round_robin_with_order).contains("anchor_order"));

    let mut srs = m3_request();
    srs["anchor_selection"] = json!("srs");
    srs["selection_seed"] = json!("seed-a");
    assert_eq!(sim(&srs).cells.len(), 1);

    let mut fixed = m3_request();
    fixed["anchor_selection"] = json!("fixed_ids");
    fixed["anchor_order"] = json!([2, 0, 4, 1, 3]);
    assert_eq!(sim(&fixed).cells.len(), 1);
}

#[test]
fn new_kind_ranges_are_enforced() {
    for (field, value) in [
        ("affected_family_prob", json!(-0.1)),
        ("affected_family_prob", json!(1.1)),
        ("family_q_low", json!(0.6)),
        ("family_q_high", json!(-0.1)),
    ] {
        let mut request = m3_request();
        request["models"][0][field] = value;
        assert!(sim_error(&request).contains(field));
    }
    for (field, value) in [
        ("base_q", json!(-0.1)),
        ("base_q", json!(1.1)),
        ("disaster_prob", json!(1.5)),
        ("disaster_unit", json!("universe")),
    ] {
        let mut request = m4_request("task");
        request["models"][0][field] = value;
        assert!(sim_error(&request).contains(field));
    }
    for (field, value) in [
        ("run_count", json!(0)),
        ("run_count", json!(65)),
        ("run_count", json!(1.5)),
        ("aggregation", json!("some_fail")),
        ("run_shift_prob", json!(-0.1)),
        ("run_q_low", json!(0.7)),
        ("run_q_high", json!(1.1)),
    ] {
        let mut request = m5_request();
        request["models"][0][field] = value;
        assert!(sim_error(&request).contains(field));
    }
}

#[test]
fn m3_mean_point_matches_mixture_mean() {
    let mut request = m3_request();
    request["replicates"] = json!(4000);
    request["n_values"] = json!([6]);
    request["delta_pp"] = json!([50]);
    request["universe_n"] = json!(12);
    request["family_count"] = json!(4);
    request["models"][0]["affected_family_prob"] = json!(0.3);
    request["models"][0]["family_q_low"] = json!(0.1);
    request["models"][0]["family_q_high"] = json!(0.6);
    let report = sim(&request);
    let cell = &report.cells[0];
    // mu = 0.25; the cluster-robust variance is 1.335 over n=6.
    let standard_error = 100.0 * (1.335f64 / (36.0 * 4000.0)).sqrt();
    assert!(
        (cell.mean_point_pp - 25.0).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of 25",
        cell.mean_point_pp
    );
}

#[test]
fn m3_balanced_point_matches_family_fraction() {
    let mut request = m3_request();
    request["replicates"] = json!(4000);
    request["n_values"] = json!([12]);
    request["delta_pp"] = json!([50]);
    request["universe_n"] = json!(12);
    request["family_count"] = json!(4);
    request["models"][0]["affected_family_prob"] = json!(0.4);
    request["models"][0]["family_q_low"] = json!(0.0);
    request["models"][0]["family_q_high"] = json!(1.0);
    let report = sim(&request);
    let cell = &report.cells[0];
    // Each of the 4 families contributes 3 tasks, so point = 100 * mean(Z).
    let standard_error = 100.0 * (0.4f64 * 0.6 / (4.0 * 4000.0)).sqrt();
    assert!(
        (cell.mean_point_pp - 40.0).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of 40",
        cell.mean_point_pp
    );
}

#[test]
fn m4_task_unit_mean_point_is_100_over_universe() {
    let mut request = m4_request("task");
    request["replicates"] = json!(4000);
    request["n_values"] = json!([5, 10]);
    request["universe_n"] = json!(29);
    request["models"][0]["base_q"] = json!(0.0);
    request["models"][0]["disaster_prob"] = json!(1.0);
    let report = sim(&request);
    // base_q=0 and a task disaster hits with probability n/N, so the expected
    // point is 100/N for every n.
    for n in [5usize, 10] {
        let cell = find_cell(&report, n, 10.0, "point_only_rejects", "m4");
        let hit = n as f64 / 29.0;
        let point_sd = 100.0 / n as f64 * (hit * (1.0 - hit)).sqrt();
        let standard_error = point_sd / (4000.0f64).sqrt();
        assert!(
            (cell.mean_point_pp - 100.0 / 29.0).abs() <= 3.0 * standard_error,
            "n={n}: mean_point_pp={} outside 3 SE of 100/29",
            cell.mean_point_pp
        );
    }
}

#[test]
fn m4_task_unit_reject_rate_is_n_over_universe() {
    let mut request = m4_request("task");
    request["replicates"] = json!(4000);
    request["n_values"] = json!([5, 10]);
    request["delta_pp"] = json!([5]);
    request["universe_n"] = json!(29);
    request["models"][0]["base_q"] = json!(0.0);
    request["models"][0]["disaster_prob"] = json!(1.0);
    let report = sim(&request);
    // Point 100/n exceeds delta=5 on a hit; a miss is C1 (upper > 5), so the
    // reject rate is exactly the hit probability n/N.
    for n in [5usize, 10] {
        let cell = find_cell(&report, n, 5.0, "point_only_rejects", "m4");
        let hit = n as f64 / 29.0;
        let standard_error = (hit * (1.0 - hit) / 4000.0).sqrt();
        assert!(
            (cell.reject_rate - hit).abs() <= 3.0 * standard_error,
            "n={n}: reject_rate={} outside 3 SE of {hit}",
            cell.reject_rate
        );
        assert_eq!(cell.c1_rate + cell.reject_rate, 1.0);
    }
}

#[test]
fn m4_family_hit_matches_hypergeometric() {
    // `anchor_selection` is request-level and frozen by `selection_seed`, so a
    // single SRS run has a fixed anchor and a conditional hit probability of
    // (families covered) / F. The unconditional 1 - C(9,5)/C(12,5) = 0.8409
    // is the average over SRS anchors: average many frozen anchors to observe
    // it. First pin one seed whose anchor covers exactly three of the four
    // families, then average over 400 seeds.
    let mut single = m4_request("family");
    single["replicates"] = json!(2000);
    single["anchor_selection"] = json!("srs");
    single["selection_seed"] = json!("m4-hyper-2");
    single["models"][0]["base_q"] = json!(0.0);
    single["models"][0]["disaster_prob"] = json!(1.0);
    let cell = &sim(&single).cells[0];
    let conditional: f64 = 0.75;
    let conditional_se = (conditional * (1.0 - conditional) / 2000.0).sqrt();
    assert!(
        (cell.reject_rate - conditional).abs() <= 3.0 * conditional_se,
        "conditioned anchor: reject_rate={} outside 3 SE of {conditional}",
        cell.reject_rate
    );

    // N=12, F=4 (three tasks each), n=5: E[hit] = 1 - C(9,5)/C(12,5).
    let expected: f64 = 1.0 - 126.0 / 792.0;
    let mut rates = Vec::new();
    for seed_index in 0..400 {
        let mut request = m4_request("family");
        request["replicates"] = json!(100);
        request["anchor_selection"] = json!("srs");
        request["selection_seed"] = json!(format!("m4-hyper-{seed_index}"));
        request["models"][0]["base_q"] = json!(0.0);
        request["models"][0]["disaster_prob"] = json!(1.0);
        rates.push(sim(&request).cells[0].reject_rate);
    }
    let mean = rates.iter().sum::<f64>() / rates.len() as f64;
    let sample_variance =
        rates.iter().map(|rate| (rate - mean).powi(2)).sum::<f64>() / (rates.len() - 1) as f64;
    let standard_error = (sample_variance / rates.len() as f64).sqrt();
    assert!(
        (mean - expected).abs() <= 3.0 * standard_error,
        "mean reject_rate over anchors={mean} outside 3 SE of {expected}"
    );
}

#[test]
fn m4_round_robin_family_saturates() {
    let mut request = m4_request("family");
    request["replicates"] = json!(1000);
    request["n_values"] = json!([3, 4]);
    request["models"][0]["base_q"] = json!(0.0);
    request["models"][0]["disaster_prob"] = json!(1.0);
    let report = sim(&request);
    let three = find_cell(&report, 3, 10.0, "point_only_rejects", "m4");
    let expected: f64 = 0.75;
    let standard_error = (expected * (1.0 - expected) / 1000.0).sqrt();
    assert!(
        (three.reject_rate - expected).abs() <= 3.0 * standard_error,
        "n=3 reject_rate={} outside 3 SE of 0.75",
        three.reject_rate
    );
    // n >= F covers every family, so every replicate hits exactly one anchor.
    let four = find_cell(&report, 4, 10.0, "point_only_rejects", "m4");
    assert_eq!(four.reject_rate, 1.0);
    assert_eq!(four.mean_point_pp, 25.0);
    assert!(four.mean_upper_pp >= four.mean_point_pp);
}

#[test]
fn m4_full_universe_matches_fixed_k() {
    let mut task = m4_request("task");
    task["replicates"] = json!(100);
    task["n_values"] = json!([5]);
    task["universe_n"] = json!(5);
    task["models"][0]["base_q"] = json!(0.0);
    task["models"][0]["disaster_prob"] = json!(1.0);

    let mut family = m4_request("family");
    family["replicates"] = json!(100);
    family["n_values"] = json!([5]);
    family["universe_n"] = json!(5);
    family["family_count"] = json!(5);
    family["models"][0]["base_q"] = json!(0.0);
    family["models"][0]["disaster_prob"] = json!(1.0);

    let mut fixed = base_request();
    fixed["replicates"] = json!(100);
    fixed["n_values"] = json!([5]);
    fixed["models"] = json!([{"id": "fk", "kind": "fixed_k", "k": 1}]);

    let task_cell = &sim(&task).cells[0];
    let family_cell = &sim(&family).cells[0];
    let fixed_cell = &sim(&fixed).cells[0];
    for cell in [task_cell, family_cell] {
        assert_eq!(cell.reject_rate, fixed_cell.reject_rate);
        assert_eq!(cell.c1_rate, fixed_cell.c1_rate);
        assert_eq!(cell.c2_rate, fixed_cell.c2_rate);
        assert_eq!(cell.mean_point_pp, fixed_cell.mean_point_pp);
        assert_eq!(cell.mean_upper_pp, fixed_cell.mean_upper_pp);
    }
    // M4 reports Wilson intervals, fixed_k stays degenerate.
    assert!(task_cell.c1_ci.low <= task_cell.c1_ci.high);
    assert_eq!(fixed_cell.c1_ci.low, fixed_cell.c1_ci.high);
}

#[test]
fn m4_zero_disaster_matches_base_q() {
    let mut request = m4_request("task");
    request["replicates"] = json!(4000);
    request["n_values"] = json!([6]);
    request["delta_pp"] = json!([50]);
    request["models"][0]["base_q"] = json!(0.2);
    request["models"][0]["disaster_prob"] = json!(0.0);
    let report = sim(&request);
    let cell = &report.cells[0];
    let standard_error = 100.0 * (0.2f64 * 0.8 / (6.0 * 4000.0)).sqrt();
    assert!(
        (cell.mean_point_pp - 20.0).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of 20",
        cell.mean_point_pp
    );
}

#[test]
fn m4_task_union_does_not_double_count_base_degraded() {
    // base_q and disaster_prob are both positive, so the degraded set must be
    // the union: a disaster site that is already base-degraded adds nothing.
    // Round-robin n=5 over N=12: P(site in anchor) = 5/12, and a hit adds
    // (1 - base_q) expected tasks, so E[point] = 100*(base_q + (1-base_q)*
    // (n/N)/n). Addition would instead give 100*(base_q + n/N/n) = 58.33pp.
    let mut request = m4_request("task");
    request["replicates"] = json!(4000);
    request["n_values"] = json!([5]);
    request["delta_pp"] = json!([50]);
    request["models"][0]["base_q"] = json!(0.5);
    request["models"][0]["disaster_prob"] = json!(1.0);
    let report = sim(&request);
    let cell = &report.cells[0];
    let expected = 100.0 * (0.5 + (1.0 - 0.5) * (5.0 / 12.0) / 5.0);
    let standard_error = 50.0 / (4000.0f64).sqrt();
    assert!(
        (cell.mean_point_pp - expected).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of {expected}",
        cell.mean_point_pp
    );
    assert!(cell.mean_point_pp <= 100.0);
}

#[test]
fn m4_family_union_does_not_double_count_base_degraded() {
    // Family unit, base_q>0 and disaster_prob>0: the hit family is set
    // degraded, so E[point] = 100*(base_q + (1-base_q)/family_count), not the
    // additive 100*(base_q + 1/family_count). Round-robin n=5 covers all four
    // families, so the site always hits the anchor.
    let mut request = m4_request("family");
    request["replicates"] = json!(8000);
    request["n_values"] = json!([5]);
    request["delta_pp"] = json!([50]);
    request["models"][0]["base_q"] = json!(0.5);
    request["models"][0]["disaster_prob"] = json!(1.0);
    let report = sim(&request);
    let cell = &report.cells[0];
    let expected = 100.0 * (0.5 + (1.0 - 0.5) / 4.0);
    let standard_error = 50.0 / (8000.0f64).sqrt();
    assert!(
        (cell.mean_point_pp - expected).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of {expected}",
        cell.mean_point_pp
    );
    assert!(cell.mean_point_pp <= 100.0);
}

#[test]
fn m4_base_q_one_with_disaster_degrades_exactly_n() {
    // Regression for the k = n + 1 panic: a fully base-degraded anchor plus a
    // disaster must still count n tasks, never n plus the unit.
    for unit in ["task", "family"] {
        let mut request = m4_request(unit);
        request["replicates"] = json!(200);
        request["n_values"] = json!([5]);
        request["delta_pp"] = json!([10]);
        request["models"][0]["base_q"] = json!(1.0);
        request["models"][0]["disaster_prob"] = json!(1.0);
        let report = sim(&request);
        let cell = &report.cells[0];
        assert_eq!(cell.mean_point_pp, 100.0, "unit={unit}");
        assert_eq!(cell.mean_upper_pp, 100.0, "unit={unit}");
        assert_eq!(cell.reject_rate, 1.0, "unit={unit}");
        assert_eq!(cell.c1_rate, 0.0, "unit={unit}");
        assert_eq!(cell.c2_rate, 0.0, "unit={unit}");
    }
}

#[test]
fn m4_zero_base_and_zero_disaster_has_zero_cells() {
    for unit in ["task", "family"] {
        let mut request = m4_request(unit);
        request["replicates"] = json!(100);
        request["n_values"] = json!([5]);
        request["delta_pp"] = json!([10]);
        request["models"][0]["base_q"] = json!(0.0);
        request["models"][0]["disaster_prob"] = json!(0.0);
        let report = sim(&request);
        let cell = &report.cells[0];
        assert_eq!(cell.mean_point_pp, 0.0, "unit={unit}");
        assert_eq!(cell.reject_rate, 0.0, "unit={unit}");
        assert_eq!(cell.c1_rate, 1.0, "unit={unit}");
        assert_eq!(cell.c2_rate, 0.0, "unit={unit}");
        approx(cell.mean_upper_pp, 45.071_972_834_693_995, 1e-12);
        assert!(cell.mean_point_pp <= 100.0, "unit={unit}");
    }
}

#[test]
fn m4_unequal_family_sizes_use_each_family_size() {
    // N=13, F=4: family 0 holds 4 tasks and families 1..3 hold 3 each.
    // Round-robin n=5 is {0,1,2,3,4}, so family 0 contributes 2 anchor tasks
    // and the others 1. A family disaster always hits the anchor and the mean
    // point is 100*(1/F)*sum_f m_f/n = 25pp.
    let mut round_robin = m4_request("family");
    round_robin["replicates"] = json!(4000);
    round_robin["n_values"] = json!([5]);
    round_robin["universe_n"] = json!(13);
    round_robin["family_count"] = json!(4);
    round_robin["models"][0]["base_q"] = json!(0.0);
    round_robin["models"][0]["disaster_prob"] = json!(1.0);
    let cell = &sim(&round_robin).cells[0];
    // k is 2 for family 0 (p=1/4) and 1 otherwise, so SD(point) = 100/5 *
    // sqrt(0.1875); the SE of the mean over 4000 replicates is below 0.14pp.
    let standard_error = 100.0 / 5.0 * 0.1875f64.sqrt() / (4000.0f64).sqrt();
    assert!(
        (cell.mean_point_pp - 25.0).abs() <= 3.0 * standard_error,
        "round-robin mean_point_pp={} outside 3 SE of 25",
        cell.mean_point_pp
    );

    // SRS: for a frozen anchor, the disaster hits iff it covers the site's
    // family, so reject_rate = covered_families/F under delta=5. Averaged over
    // SRS anchors the hit probability is (1/F)*sum_f [1 - C(N-m_f, n)/C(N, n)].
    let expected: f64 = (1.0 - 126.0 / 1287.0 + 3.0 * (1.0 - 252.0 / 1287.0)) / 4.0;
    let mut rates = Vec::new();
    for seed_index in 0..300 {
        let mut request = m4_request("family");
        request["replicates"] = json!(100);
        request["n_values"] = json!([5]);
        request["delta_pp"] = json!([5]);
        request["universe_n"] = json!(13);
        request["family_count"] = json!(4);
        request["anchor_selection"] = json!("srs");
        request["selection_seed"] = json!(format!("m4-unequal-{seed_index}"));
        request["models"][0]["base_q"] = json!(0.0);
        request["models"][0]["disaster_prob"] = json!(1.0);
        rates.push(sim(&request).cells[0].reject_rate);
    }
    let mean = rates.iter().sum::<f64>() / rates.len() as f64;
    let sample_variance =
        rates.iter().map(|rate| (rate - mean).powi(2)).sum::<f64>() / (rates.len() - 1) as f64;
    let standard_error = (sample_variance / rates.len() as f64).sqrt();
    assert!(
        (mean - expected).abs() <= 3.0 * standard_error,
        "SRS mean reject_rate={mean} outside 3 SE of {expected}"
    );
}

#[test]
fn m5_zero_shift_matches_transformed_independent() {
    let request = json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m5-zero-shift",
        "replicates": 8000,
        "alpha": 0.05,
        "n_values": [10],
        "delta_pp": [50],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "anchor_selection": "round_robin",
        "models": [
            {"id": "any", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.0, "run_q_low": 0.1, "run_q_high": 0.1},
            {"id": "majority", "kind": "run_noise", "run_count": 3, "aggregation": "majority_fail", "run_shift_prob": 0.0, "run_q_low": 0.1, "run_q_high": 0.1},
            {"id": "all", "kind": "run_noise", "run_count": 3, "aggregation": "all_fail", "run_shift_prob": 0.0, "run_q_low": 0.1, "run_q_high": 0.1}
        ],
    });
    let report = sim(&request);
    let cases = [("any", 27.1f64), ("majority", 2.8), ("all", 0.1)];
    for (model_id, expected) in cases {
        let cell = find_cell(&report, 10, 50.0, "point_only_rejects", model_id);
        let p = expected / 100.0;
        let standard_error = 100.0 * (p * (1.0 - p) / (10.0 * 8000.0)).sqrt();
        assert!(
            (cell.mean_point_pp - expected).abs() <= 3.0 * standard_error,
            "{model_id}: mean_point_pp={} outside 3 SE of {expected}",
            cell.mean_point_pp
        );
    }
}

#[test]
fn m5_one_run_matches_single_family() {
    let mut request = m5_request();
    request["replicates"] = json!(4000);
    request["n_values"] = json!([10]);
    request["delta_pp"] = json!([50]);
    request["models"][0]["run_count"] = json!(1);
    request["models"][0]["aggregation"] = json!("any_fail");
    request["models"][0]["run_shift_prob"] = json!(0.3);
    request["models"][0]["run_q_low"] = json!(0.1);
    request["models"][0]["run_q_high"] = json!(0.8);
    let report = sim(&request);
    let cell = &report.cells[0];
    // K=1 shares one regime across the whole anchor, so P(x_i=1) = q_bar and
    // the count variance carries the regime term:
    // n*q_bar*(1-q_bar) + n*(n-1)*rho*(1-rho)*(q_high-q_low)^2.
    let q_bar: f64 = 0.1 + 0.3 * 0.7;
    let variance = 10.0 * q_bar * (1.0 - q_bar) + 90.0 * 0.3 * 0.7 * (0.8f64 - 0.1) * (0.8 - 0.1);
    let standard_error = 100.0 / 10.0 * (variance / 4000.0).sqrt();
    assert!(
        (cell.mean_point_pp - 100.0 * q_bar).abs() <= 3.0 * standard_error,
        "mean_point_pp={} outside 3 SE of {}",
        cell.mean_point_pp,
        100.0 * q_bar
    );
}

#[test]
fn m5_aggregation_ordering() {
    let request = json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m5-ordering",
        "replicates": 1000,
        "alpha": 0.05,
        "n_values": [10],
        "delta_pp": [50],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "anchor_selection": "round_robin",
        "models": [
            {"id": "any3", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "maj3", "kind": "run_noise", "run_count": 3, "aggregation": "majority_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "all3", "kind": "run_noise", "run_count": 3, "aggregation": "all_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "any4", "kind": "run_noise", "run_count": 4, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "all4", "kind": "run_noise", "run_count": 4, "aggregation": "all_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5}
        ],
    });
    let report = sim(&request);
    let any3 = find_cell(&report, 10, 50.0, "point_only_rejects", "any3").mean_point_pp;
    let maj3 = find_cell(&report, 10, 50.0, "point_only_rejects", "maj3").mean_point_pp;
    let all3 = find_cell(&report, 10, 50.0, "point_only_rejects", "all3").mean_point_pp;
    let any4 = find_cell(&report, 10, 50.0, "point_only_rejects", "any4").mean_point_pp;
    let all4 = find_cell(&report, 10, 50.0, "point_only_rejects", "all4").mean_point_pp;
    assert!(any3 >= maj3 && maj3 >= all3);
    assert!(any4 >= any3);
    assert!(all4 <= all3);
}

#[test]
fn m5_aggregation_means_match_regime_mixture_closed_form() {
    // rho>0 and K>1: each run draws its own regime, so the per-task failure
    // probability averaged over regimes is q_bar = (1-rho)*q_low + rho*q_high
    // and the aggregation means are 1-(1-q_bar)^K, P(Bin(K,q_bar) > K/2) and
    // q_bar^K. Sharing one regime per replicate instead of per run would move
    // any_fail to ~18pp and majority/all far away from these values.
    let request = json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "m5-closed-form",
        "replicates": 8000,
        "alpha": 0.05,
        "n_values": [10],
        "delta_pp": [50],
        "rules": ["point_only_rejects"],
        "universe_n": 12,
        "anchor_selection": "round_robin",
        "models": [
            {"id": "any", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "majority", "kind": "run_noise", "run_count": 3, "aggregation": "majority_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
            {"id": "all", "kind": "run_noise", "run_count": 3, "aggregation": "all_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5}
        ],
    });
    let report = sim(&request);
    let q_bar: f64 = 0.8 * 0.1 + 0.2 * 0.5;
    let expected = [
        ("any", 100.0 * (1.0 - (1.0 - q_bar).powi(3))),
        (
            "majority",
            100.0 * (3.0 * q_bar * q_bar * (1.0 - q_bar) + q_bar.powi(3)),
        ),
        ("all", 100.0 * q_bar.powi(3)),
    ];
    // No closed-form variance is needed: point is bounded in [0, 100], so the
    // mean over 8000 replicates has SE <= 50/sqrt(8000).
    let standard_error = 50.0 / (8000.0f64).sqrt();
    for (model_id, expected) in expected {
        let cell = find_cell(&report, 10, 50.0, "point_only_rejects", model_id);
        assert!(
            (cell.mean_point_pp - expected).abs() <= 3.0 * standard_error,
            "{model_id}: mean_point_pp={} outside 3 SE of {expected}",
            cell.mean_point_pp
        );
    }
}

#[test]
fn m5_zero_failure_is_c1() {
    let mut request = m5_request();
    request["replicates"] = json!(100);
    request["models"][0]["run_q_low"] = json!(0.0);
    request["models"][0]["run_q_high"] = json!(0.0);
    let report = sim(&request);
    let cell = &report.cells[0];
    assert_eq!(cell.reject_rate, 0.0);
    assert_eq!(cell.c1_rate, 1.0);
    assert_eq!(cell.c2_rate, 0.0);
    assert_eq!(cell.mean_point_pp, 0.0);
    approx(cell.mean_upper_pp, 45.07, 5e-3);
}

#[test]
fn new_kinds_replay_identically() {
    let request = json!({
        "schema_version": "res1-anchor-sim-request-1",
        "seed": "replay-seed",
        "replicates": 100,
        "alpha": 0.05,
        "n_values": [3, 5],
        "delta_pp": [10, 20],
        "rules": ["point_only_rejects", "point_or_upper_rejects"],
        "universe_n": 12,
        "family_count": 4,
        "anchor_selection": "srs",
        "selection_seed": "replay-selection",
        "models": [
            {"id": "m3", "kind": "family_clustered", "affected_family_prob": 0.4, "family_q_low": 0.1, "family_q_high": 0.7},
            {"id": "m4", "kind": "single_disaster", "base_q": 0.05, "disaster_unit": "family", "disaster_prob": 0.6},
            {"id": "m5", "kind": "run_noise", "run_count": 3, "aggregation": "majority_fail", "run_shift_prob": 0.3, "run_q_low": 0.1, "run_q_high": 0.6}
        ],
    });
    let first = sim(&request);
    let second = sim(&request);
    assert_eq!(report_value(&first), report_value(&second));
}

#[test]
fn new_kind_digest_matches_canonical_reconstruction() {
    let mut request = m3_request();
    request["n_values"] = json!([3]);
    request["universe_n"] = json!(9);
    request["family_count"] = json!(3);
    request["anchor_selection"] = json!("fixed_ids");
    request["anchor_order"] = json!([2, 0, 1, 5]);
    request["seed"] = json!("new-kind-digest");
    request["replicates"] = json!(10);
    request["models"][0]["id"] = json!("fc");
    request["models"][0]["affected_family_prob"] = json!(0.25);
    request["models"][0]["family_q_low"] = json!(0.1);
    request["models"][0]["family_q_high"] = json!(0.4);
    let report = sim(&request);
    // Canonical JSON sorts object keys and keeps anchor_order as given.
    let canonical = concat!(
        r#"{"alpha":0.05,"anchor_order":[2,0,1,5],"anchor_selection":"fixed_ids","delta_pp":[10.0],"family_count":3,"#,
        r#""models":[{"affected_family_prob":0.25,"family_q_high":0.4,"family_q_low":0.1,"id":"fc","kind":"family_clustered"}],"#,
        r#""n_values":[3],"replicates":10,"rules":["point_only_rejects"],"schema_version":"res1-anchor-sim-request-1","#,
        r#""seed":"new-kind-digest","universe_n":9}"#
    );
    assert_eq!(report.request_digest, sha256_hex(canonical.as_bytes()));
}

#[test]
fn new_kind_fields_change_digest() {
    let mut base = m3_request();
    base["n_values"] = json!([3]);
    base["universe_n"] = json!(9);
    base["family_count"] = json!(3);
    base["anchor_selection"] = json!("fixed_ids");
    base["anchor_order"] = json!([2, 0, 1, 5]);
    let baseline = sim(&base).request_digest;
    let mutations: [(&str, Value); 5] = [
        ("universe_n", json!(10)),
        ("family_count", json!(4)),
        ("anchor_order", json!([2, 0, 1, 6])),
        ("seed", json!("other-seed")),
        ("alpha", json!(0.01)),
    ];
    for (field, value) in mutations {
        let mut changed = base.clone();
        changed[field] = value;
        assert_ne!(
            baseline,
            sim(&changed).request_digest,
            "changing {field} must change the digest"
        );
    }
    let mut unknown = base.clone();
    unknown["note"] = json!("ignored");
    unknown["models"][0]["note"] = json!("ignored");
    assert_eq!(baseline, sim(&unknown).request_digest);
    // Anchor order is an ordered array: permuting the first n entries changes
    // the digest even though the set is the same.
    let mut permuted = base.clone();
    permuted["anchor_order"] = json!([0, 2, 1, 5]);
    assert_ne!(baseline, sim(&permuted).request_digest);
}

#[test]
fn new_kind_digest_covers_every_parameter() {
    let baseline_m3 = sim(&m3_request()).request_digest;
    for (field, value) in [
        ("affected_family_prob", json!(0.35)),
        ("family_q_low", json!(0.15)),
        ("family_q_high", json!(0.55)),
    ] {
        let mut changed = m3_request();
        changed["models"][0][field] = value.clone();
        assert_ne!(
            baseline_m3,
            sim(&changed).request_digest,
            "m3 {field} must change the digest"
        );
    }
    let mut m3_selection = m3_request();
    m3_selection["anchor_selection"] = json!("srs");
    m3_selection["selection_seed"] = json!("seed-a");
    let srs_baseline = sim(&m3_selection).request_digest;
    let mut m3_selection_changed = m3_selection.clone();
    m3_selection_changed["selection_seed"] = json!("seed-b");
    assert_ne!(
        srs_baseline,
        sim(&m3_selection_changed).request_digest,
        "selection_seed must change the digest"
    );
    let mut m3_fixed = m3_request();
    m3_fixed["anchor_selection"] = json!("fixed_ids");
    m3_fixed["anchor_order"] = json!([0, 1, 2, 3, 4]);
    assert_ne!(
        baseline_m3,
        sim(&m3_fixed).request_digest,
        "anchor_selection must change the digest"
    );

    let baseline_m4 = sim(&m4_request("task")).request_digest;
    for (field, value) in [
        ("base_q", json!(0.2)),
        ("disaster_unit", json!("family")),
        ("disaster_prob", json!(0.6)),
    ] {
        let mut changed = m4_request("task");
        changed["models"][0][field] = value.clone();
        if field == "disaster_unit" {
            changed["family_count"] = json!(4);
        }
        assert_ne!(
            baseline_m4,
            sim(&changed).request_digest,
            "m4 {field} must change the digest"
        );
    }

    let baseline_m5 = sim(&m5_request()).request_digest;
    for (field, value) in [
        ("run_count", json!(4)),
        ("aggregation", json!("all_fail")),
        ("run_shift_prob", json!(0.3)),
        ("run_q_low", json!(0.15)),
        ("run_q_high", json!(0.55)),
    ] {
        let mut changed = m5_request();
        changed["models"][0][field] = value.clone();
        assert_ne!(
            baseline_m5,
            sim(&changed).request_digest,
            "m5 {field} must change the digest"
        );
    }
}

#[test]
fn new_caveats_are_conditional() {
    let legacy = sim(&base_request());
    assert_eq!(legacy.caveats.len(), 6);
    for (caveat, token) in legacy.caveats.iter().zip(LEGACY_CAVEAT_TOKENS) {
        assert!(
            caveat.starts_with(token),
            "unexpected legacy caveat: {caveat}"
        );
    }

    let new_only = sim(&m5_request());
    assert_eq!(new_only.caveats.len(), 12);
    for (index, token) in NEW_CAVEAT_TOKENS.iter().enumerate() {
        assert!(
            new_only.caveats[6 + index].starts_with(token),
            "missing new caveat `{token}` at index {}",
            6 + index
        );
    }

    let mut mixed = m5_request();
    mixed["models"] = json!([
        {"id": "legacy", "kind": "independent", "q": 0.1},
        {"id": "m5", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
    ]);
    let mixed = sim(&mixed);
    assert_eq!(mixed.caveats.len(), 13);
    assert!(
        mixed.caveats[12].starts_with("mixed_kinds_are_not_cross_model_paired"),
        "missing mixed caveat: {}",
        mixed.caveats[12]
    );
}

#[test]
fn schema_versions_stay_pinned() {
    let report = sim(&m3_request());
    assert_eq!(report.schema_version, "res1-anchor-sim-1");
    let legacy = sim(&base_request());
    assert_eq!(legacy.schema_version, "res1-anchor-sim-1");
    let mut wrong = m3_request();
    wrong["schema_version"] = json!("res1-anchor-sim-request-2");
    assert!(sim_error(&wrong).contains("unsupported"));
}

#[test]
fn cli_new_kind_json_shape_and_exit_zero() {
    let dir = TempDir::new().expect("tempdir");
    let mut request = m3_request();
    request["replicates"] = json!(20);
    request["n_values"] = json!([5, 10]);
    let path = write_request(&dir, "request.json", &request);
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(
        exit_code(&output),
        0,
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    let object = report.as_object().expect("report object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "caveats",
            "cells",
            "request_digest",
            "schema_version",
            "source"
        ]
    );
    assert_eq!(report["schema_version"], "res1-anchor-sim-1");
    assert_eq!(report["cells"].as_array().expect("cells").len(), 2);
    for cell in report["cells"].as_array().expect("cells") {
        let cell_object = cell.as_object().expect("cell object");
        let cell_keys: BTreeSet<&str> = cell_object.keys().map(String::as_str).collect();
        let expected: BTreeSet<&str> = [
            "n",
            "delta_pp",
            "rule",
            "model_id",
            "replicates",
            "reject_rate",
            "c1_rate",
            "c2_rate",
            "reject_ci",
            "c1_ci",
            "c2_ci",
            "mean_point_pp",
            "mean_upper_pp",
            "status",
        ]
        .into_iter()
        .collect();
        assert_eq!(cell_keys, expected);
    }
    let joined = report["caveats"]
        .as_array()
        .expect("caveats")
        .iter()
        .map(|caveat| caveat.as_str().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ");
    for token in NEW_CAVEAT_TOKENS {
        assert!(joined.contains(token), "missing caveat `{token}`");
    }
}

#[test]
fn cli_single_disaster_json_and_exit_zero() {
    // A legal single_disaster request with both base_q and disaster_prob
    // positive must pass the CLI end to end: JSON shape, exit 0 and one human
    // line per cell, with no degenerate bound above 100.
    let dir = TempDir::new().expect("tempdir");
    let mut request = m4_request("task");
    request["replicates"] = json!(50);
    request["n_values"] = json!([5, 10]);
    request["models"][0]["base_q"] = json!(0.05);
    request["models"][0]["disaster_prob"] = json!(0.6);
    let path = write_request(&dir, "request.json", &request);
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(
        exit_code(&output),
        0,
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    let cells = report["cells"].as_array().expect("cells");
    assert_eq!(cells.len(), 2);
    for cell in cells {
        assert_eq!(cell["model_id"], "m4");
        assert_eq!(cell["rule"], "point_only_rejects");
        assert!(cell["mean_point_pp"].as_f64().expect("number") <= 100.0);
        assert!(cell["mean_upper_pp"].as_f64().expect("number") <= 100.0);
    }

    let human = run(&["--res1-anchor-sim", path.to_str().expect("utf8 path")]);
    assert_eq!(exit_code(&human), 0);
    let cell_lines = String::from_utf8_lossy(&human.stdout)
        .lines()
        .filter(|line| line.starts_with("n="))
        .count();
    assert_eq!(cell_lines, 2);
}

#[test]
fn cli_new_kind_invalid_exit_one() {
    let dir = TempDir::new().expect("tempdir");
    let cases = [
        {
            let mut request = m3_request();
            request
                .as_object_mut()
                .expect("request object")
                .remove("universe_n");
            request
        },
        {
            let mut request = m3_request();
            request["n_values"] = json!([5, 29]);
            request["universe_n"] = json!(10);
            request
        },
        {
            let mut request = m3_request();
            request["anchor_selection"] = json!("srs");
            request
        },
    ];
    for (index, request) in cases.into_iter().enumerate() {
        let path = write_request(&dir, &format!("invalid-{index}.json"), &request);
        let output = run(&[
            "--res1-anchor-sim",
            path.to_str().expect("utf8 path"),
            "--json",
        ]);
        assert_eq!(exit_code(&output), 1);
        assert!(String::from_utf8_lossy(&output.stderr).contains("RES-1 anchor simulation failed"));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn cli_new_kind_human_one_line_per_cell() {
    let dir = TempDir::new().expect("tempdir");
    let mut request = m3_request();
    request["n_values"] = json!([5, 10]);
    request["models"] = json!([
        {"id": "m3", "kind": "family_clustered", "affected_family_prob": 0.4, "family_q_low": 0.1, "family_q_high": 0.7},
        {"id": "m5", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.1, "run_q_high": 0.5},
    ]);
    let path = write_request(&dir, "request.json", &request);
    let output = run(&["--res1-anchor-sim", path.to_str().expect("utf8 path")]);
    assert_eq!(exit_code(&output), 0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let cell_lines: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("n="))
        .collect();
    assert_eq!(cell_lines.len(), 4);
    let tokens = [
        "n=",
        "delta=",
        "rule=",
        "model=",
        "reject=",
        "c1=",
        "c2=",
        "mean_point=",
        "mean_upper=",
        "status=",
    ];
    for line in cell_lines {
        let positions: Vec<usize> = tokens
            .iter()
            .map(|token| {
                line.find(token)
                    .unwrap_or_else(|| panic!("missing `{token}`: {line}"))
            })
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "field order differs from legacy: {line}"
        );
    }
    assert!(stdout.contains("request_digest:"));
    assert!(stdout.contains("caveat: family_clustered_icc_is_declared_not_estimated"));
    assert!(stdout.contains("simulation of injected models only"));
}

#[test]
fn cli_new_kind_is_read_only() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_request(&dir, "request.json", &m3_request());
    let before: Vec<PathBuf> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .collect();
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);
    let mut after: Vec<PathBuf> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .collect();
    let mut before_sorted = before;
    before_sorted.sort();
    after.sort();
    assert_eq!(before_sorted, after);
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan (sim_path/CLI).
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    let pretty = serde_json::to_string_pretty(&base_request()).expect("serialize request");

    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };
    let bs = char::from(0x5c);
    let escaped_seed = format!("\"seed\": \"other\", \"{bs}u0073eed\": \"sim-seed-1\"");

    let cases = [
        (
            "root-seed.json",
            inject(
                &pretty,
                "\"seed\": \"sim-seed-1\"",
                "\"seed\": \"other\", \"seed\": \"sim-seed-1\"",
            ),
            "/seed",
        ),
        (
            "array-model-id.json",
            inject(&pretty, "\"id\": \"m\"", "\"id\": \"other\", \"id\": \"m\""),
            "/models/0/id",
        ),
        (
            "escaped-seed.json",
            inject(&pretty, "\"seed\": \"sim-seed-1\"", &escaped_seed),
            "/seed",
        ),
        (
            "unknown-slash.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-anchor-sim-request-1\"",
                "\"schema_version\": \"res1-anchor-sim-request-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-anchor-sim-request-1\"",
                "\"schema_version\": \"res1-anchor-sim-request-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--res1-anchor-sim", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write a simulation: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{pointer}: duplicate object key")),
            "case {name} stderr must carry the exact pointer {pointer} before the duplicate-key message: {stderr}"
        );
        assert!(
            stderr.contains("invalid anchor simulation request"),
            "case {name} must be the typed InvalidRequest surface: {stderr}"
        );
    }

    // A duplicate-free pretty request keeps the accepted surface and digest.
    let path = write_raw(&dir, "clean.json", &pretty);
    let output = run(&[
        "--res1-anchor-sim",
        path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(
        value["request_digest"],
        json!(sim(&base_request()).request_digest)
    );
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
        let output = run(&["--res1-anchor-sim", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce a simulation"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid JSON anchor simulation request"),
            "case {name} must remain a serde parse error: {stderr}"
        );
        assert!(
            !stderr.contains("duplicate object key"),
            "case {name} must not be reported as a duplicate key: {stderr}"
        );
    }
}
