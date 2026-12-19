//! `--res1-plan` decision-calculator tests.
//!
//! Most tests call `res1_plan::plan_value` on synthetic plan requests. CLI
//! tests write one request into a temp directory and run the binary, so exit
//! codes, conflicts, the read-only guarantee and the JSON shape are covered
//! end to end.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::res1_plan::{self, PlanReport};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("orsi-eval-demo binary runs")
}

fn write_plan(dir: &TempDir, name: &str, value: &Value) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(value).expect("serialize plan"),
    )
    .expect("write plan");
    path
}

/// Write raw JSON text directly, so tests can inject duplicate object keys
/// that `serde_json::to_vec_pretty` would never emit.
fn write_raw(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, text).expect("write raw plan");
    path
}

fn binary_request() -> Value {
    json!({
        "schema_version": "res1-plan-request-1",
        "endpoint": "binary",
        "alpha": 0.05,
        "power": 0.8,
        "margin_pp": 10.0,
        "discordance": 0.5,
        "delta_pp": 20.0,
        "transfer_edges": 3,
        "gate_n": 40,
        "anchor_n": 29,
        "sealed_enforcement": "partial",
        "platform": "m2x",
    })
}

fn continuous_request() -> Value {
    json!({
        "schema_version": "res1-plan-request-1",
        "endpoint": "continuous",
        "alpha": 0.05,
        "power": 0.8,
        "margin_pp": 10.0,
        "discordance": 0.2,
        "delta_pp": 10.0,
        "sigma_d": 0.5,
        "transfer_edges": 1,
        "gate_n": 30,
        "anchor_n": 29,
        "sealed_enforcement": "convention",
        "platform": "m2x",
    })
}

fn plan(value: &Value) -> PlanReport {
    res1_plan::plan_value("<test>", value).expect("valid plan request")
}

fn plan_error(value: &Value) -> String {
    res1_plan::plan_value("<test>", value)
        .expect_err("invalid plan request")
        .to_string()
}

fn approx(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "expected {expected}, got {actual}"
    );
}

fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("process exits with a code")
}

fn one_sided(report: &PlanReport, n: usize) -> f64 {
    report
        .results
        .zero_event
        .one_sided_upper_bounds
        .iter()
        .find(|bound| bound.n == n)
        .expect("n is in the zero-event table")
        .upper
}

fn two_sided(report: &PlanReport, n: usize) -> f64 {
    report
        .results
        .zero_event
        .two_sided_upper_bounds
        .iter()
        .find(|bound| bound.n == n)
        .expect("n is in the zero-event table")
        .upper
}

#[test]
fn zero_event_upper_bounds_match_evidence() {
    let report = plan(&binary_request());
    approx(one_sided(&report, 5), 0.4507, 5e-4);
    approx(one_sided(&report, 6), 0.3930, 5e-4);
    approx(one_sided(&report, 10), 0.2589, 5e-4);
    approx(two_sided(&report, 5), 0.5218, 5e-4);
    approx(two_sided(&report, 10), 0.3085, 5e-4);
}

#[test]
fn zero_event_n1_boundary_is_alpha() {
    // The table starts at n=5; check the n=1 boundary through the anchor
    // fields, where 0/1 is 1 - alpha and 1 - alpha/2 respectively.
    let mut request = binary_request();
    request["anchor_n"] = json!(1);
    let report = plan(&request);
    approx(
        report
            .results
            .zero_event
            .anchor_one_sided_upper
            .expect("n=1 bound"),
        0.95,
        1e-12,
    );
    approx(
        report
            .results
            .zero_event
            .anchor_two_sided_upper
            .expect("n=1 bound"),
        0.975,
        1e-12,
    );
}

#[test]
fn zero_event_required_n_for_margin() {
    let mut request = binary_request();
    for (margin, one, two) in [(10.0, 29, 36), (5.0, 59, 72), (20.0, 14, 17)] {
        request["margin_pp"] = json!(margin);
        let report = plan(&request);
        assert_eq!(
            report.results.zero_event.required_n_for_margin.one_sided,
            one
        );
        assert_eq!(
            report.results.zero_event.required_n_for_margin.two_sided,
            two
        );
    }
}

#[test]
fn zero_event_bounds_narrow_with_n() {
    let report = plan(&binary_request());
    assert!(one_sided(&report, 5) > one_sided(&report, 100));
    approx(one_sided(&report, 100), 0.0295, 5e-4);
    approx(two_sided(&report, 100), 0.0362, 5e-4);
}

#[test]
fn mcnemar_min_discordant_alpha_05() {
    let report = plan(&binary_request());
    assert_eq!(report.results.mcnemar.min_discordant, Some(6));
    approx(
        report
            .results
            .mcnemar
            .min_discordant_p
            .expect("binary min p"),
        0.03125,
        1e-12,
    );
    approx(res1_plan::mcnemar_exact_two_sided(5, 0), 0.0625, 1e-12);
}

#[test]
fn mcnemar_min_discordant_alpha_01() {
    let (m, p) = res1_plan::mcnemar_min_discordant(0.01);
    assert_eq!(m, 8);
    approx(p, 0.0078125, 1e-12);
    approx(res1_plan::mcnemar_exact_two_sided(7, 0), 0.015625, 1e-12);
}

#[test]
fn mcnemar_exact_b_c_golden_values() {
    approx(res1_plan::mcnemar_exact_two_sided(6, 0), 0.03125, 1e-12);
    approx(res1_plan::mcnemar_exact_two_sided(6, 1), 0.125, 1e-12);
    approx(res1_plan::mcnemar_exact_two_sided(3, 3), 1.0, 1e-12);
    approx(res1_plan::mcnemar_exact_two_sided(3, 5), 0.7265625, 1e-12);
    approx(res1_plan::mcnemar_exact_two_sided(0, 0), 1.0, 1e-12);
}

#[test]
fn mcnemar_power_increases_with_delta() {
    let mut request = binary_request();
    request["gate_n"] = json!(40);
    request["discordance"] = json!(0.5);
    let mut powers = Vec::new();
    for delta in [10.0, 20.0, 30.0] {
        request["delta_pp"] = json!(delta);
        let report = plan(&request);
        assert_eq!(report.results.mcnemar.assumed_discordant, 20);
        powers.push(
            report
                .results
                .mcnemar
                .conditional_power
                .expect("binary power"),
        );
    }
    assert!(powers[0] < powers[1]);
    assert!(powers[1] < powers[2]);
}

#[test]
fn mcnemar_gate_five_is_structurally_underpowered() {
    let mut request = binary_request();
    request["gate_n"] = json!(5);
    request["discordance"] = json!(1.0);
    request["delta_pp"] = json!(100.0);
    let report = plan(&request);
    assert_eq!(report.results.mcnemar.assumed_discordant, 5);
    assert_eq!(report.results.mcnemar.reject_threshold, None);
    assert_eq!(report.results.mcnemar.underpowered, Some(true));
    approx(
        report.results.mcnemar.conditional_power.expect("power"),
        0.0,
        1e-12,
    );
    assert_eq!(report.results.mcnemar.min_detectable_delta_pp, None);
}

#[test]
fn mcnemar_delta_zero_boundary() {
    let mut request = binary_request();
    request["gate_n"] = json!(20);
    request["discordance"] = json!(0.5);
    request["delta_pp"] = json!(0.0);
    let report = plan(&request);
    assert_eq!(report.results.mcnemar.assumed_discordant, 10);
    assert_eq!(report.results.mcnemar.reject_threshold, Some(9));
    approx(
        report.results.mcnemar.conditional_power.expect("power"),
        2.0 * (10.0 + 1.0) / 1024.0,
        1e-12,
    );
    assert_eq!(report.results.mcnemar.underpowered, Some(true));
    assert!(report.results.mcnemar.min_detectable_delta_pp.expect("MDE") > 0.0);
}

#[test]
fn tost_known_sample_sizes() {
    let report = plan(&continuous_request());
    assert_eq!(report.results.tost.status, "calculated");
    assert_eq!(report.results.tost.tost_sample_size, Some(215));
    assert_eq!(report.results.tost.non_inferiority_sample_size, Some(155));
}

#[test]
fn tost_margin_and_sigma_variants() {
    let mut request = continuous_request();
    request["margin_pp"] = json!(15.0);
    let report = plan(&request);
    assert_eq!(report.results.tost.tost_sample_size, Some(96));
    assert_eq!(report.results.tost.non_inferiority_sample_size, Some(69));

    request["margin_pp"] = json!(10.0);
    request["sigma_d"] = json!(0.35);
    let report = plan(&request);
    assert_eq!(report.results.tost.tost_sample_size, Some(105));
    assert_eq!(report.results.tost.non_inferiority_sample_size, Some(76));
}

#[test]
fn tost_sigma_missing_is_insufficient() {
    let mut request = continuous_request();
    request.as_object_mut().expect("object").remove("sigma_d");
    let report = plan(&request);
    assert_eq!(report.results.tost.status, "insufficient");
    assert_eq!(report.results.tost.tost_sample_size, None);
    assert_eq!(report.results.tost.non_inferiority_sample_size, None);
    assert_eq!(
        report.results.tost.missing_fields,
        vec!["sigma_d".to_string()]
    );
}

#[test]
fn tost_binary_is_not_applicable() {
    let report = plan(&binary_request());
    assert_eq!(report.results.tost.status, "not_applicable_binary");
    assert_eq!(report.results.tost.tost_sample_size, None);
}

#[test]
fn invalid_margin_is_typed_error() {
    for margin in [0.0, -5.0, 100.0] {
        let mut request = binary_request();
        request["margin_pp"] = json!(margin);
        let error = plan_error(&request);
        assert!(error.contains("margin_pp"), "unexpected error: {error}");
    }
}

#[test]
fn invalid_alpha_power_sigma_and_counts_are_typed_errors() {
    let mut request = binary_request();
    request["alpha"] = json!(1.5);
    assert!(plan_error(&request).contains("alpha"));

    let mut request = binary_request();
    request["power"] = json!(0.0);
    assert!(plan_error(&request).contains("power"));

    let mut request = continuous_request();
    request["sigma_d"] = json!(0.0);
    assert!(plan_error(&request).contains("sigma_d"));

    let mut request = continuous_request();
    request["sigma_d"] = json!(1.5);
    assert!(plan_error(&request).contains("sigma_d"));

    let mut request = binary_request();
    request["gate_n"] = json!(0);
    assert!(plan_error(&request).contains("gate_n"));
}

#[test]
fn binary_delta_beyond_discordance_is_invalid() {
    let mut request = binary_request();
    request["discordance"] = json!(0.2);
    request["delta_pp"] = json!(30.0);
    let error = plan_error(&request);
    assert!(error.contains("delta_pp"), "unexpected error: {error}");
    assert!(error.contains("discordance"), "unexpected error: {error}");
}

#[test]
fn holm_family_alpha_and_min_discordant() {
    let mut request = binary_request();
    for (k, alpha, m) in [
        (1, 0.05, 6),
        (3, 0.016_666_666_666_666_668, 7),
        (5, 0.01, 8),
    ] {
        request["transfer_edges"] = json!(k);
        let report = plan(&request);
        assert_eq!(report.results.holm.status, "calculated");
        approx(
            report.results.holm.alpha_per_test.expect("alpha"),
            alpha,
            1e-12,
        );
        assert_eq!(report.results.holm.min_discordant, Some(m));
    }
}

#[test]
fn holm_zero_edges_is_na() {
    let mut request = binary_request();
    request["transfer_edges"] = json!(0);
    let report = plan(&request);
    assert_eq!(report.results.holm.status, "n/a");
    assert_eq!(report.results.holm.alpha_per_test, None);
    assert_eq!(report.results.holm.min_discordant, None);
    assert_eq!(report.results.holm.min_discordant_p, None);
    assert_eq!(report.results.holm.p_value_method, None);
}

#[test]
fn continuous_endpoint_reports_no_exact_mcnemar_numbers() {
    let report = plan(&continuous_request());
    assert_eq!(report.results.mcnemar.status, "not_applicable");
    assert_eq!(report.results.mcnemar.min_discordant, None);
    assert_eq!(report.results.mcnemar.min_discordant_p, None);
    // alpha/k still applies to the family, but the McNemar minimum does not.
    assert_eq!(report.results.holm.status, "alpha_only");
    assert_eq!(
        report.results.holm.p_value_method.as_deref(),
        Some("preregistered_test")
    );
    assert_eq!(report.results.holm.alpha_per_test, Some(0.05));
    assert_eq!(report.results.holm.min_discordant, None);
    assert_eq!(report.results.holm.min_discordant_p, None);
}

#[test]
fn binary_holm_reports_exact_mcnemar_method() {
    let report = plan(&binary_request());
    assert_eq!(report.results.holm.status, "calculated");
    assert_eq!(
        report.results.holm.p_value_method.as_deref(),
        Some("exact_mcnemar")
    );
}

#[test]
fn boundary_delta_warns_about_degenerate_power() {
    let mut request = binary_request();
    request["gate_n"] = json!(30);
    request["discordance"] = json!(0.2);
    request["delta_pp"] = json!(20.0);
    let report = plan(&request);
    assert_eq!(
        report
            .results
            .mcnemar
            .assumed_direction_probability
            .expect("pi"),
        1.0
    );
    assert_eq!(report.results.mcnemar.underpowered, Some(false));
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("boundary") && warning.contains("degenerate")),
        "boundary pi=1 power must be flagged"
    );
}

#[test]
fn two_sided_anchor_warning_is_emitted() {
    // anchor_n=29 passes the one-sided 95% requirement for a 10pp margin but
    // not the two-sided 95% requirement (36).
    let mut request = binary_request();
    request["anchor_n"] = json!(29);
    request["margin_pp"] = json!(10.0);
    let report = plan(&request);
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("two-sided 95% zero-event requirement 36")),
        "two-sided anchor warning must be present"
    );
}

#[test]
fn non_default_alpha_updates_confidence_labels_and_required_n() {
    let mut request = binary_request();
    request["alpha"] = json!(0.01);
    request["anchor_n"] = json!(29);
    request["margin_pp"] = json!(10.0);
    let report = plan(&request);
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("one-sided 99% zero-event requirement 44")),
        "confidence label and required n follow alpha: {:?}",
        report.results.warnings
    );
    assert!(
        report
            .results
            .ceiling
            .required_before_c2
            .iter()
            .any(|requirement| requirement.contains("44 one-sided, 51 two-sided")),
        "C2 requirement text follows alpha: {:?}",
        report.results.ceiling.required_before_c2
    );
}

#[test]
fn alpha_too_small_for_normal_quantile_is_a_typed_error() {
    let mut request = continuous_request();
    request["alpha"] = json!(1e-20);
    let error = plan_error(&request);
    assert!(error.contains("alpha"), "unexpected error: {error}");
    assert!(error.contains("too small"), "unexpected error: {error}");
}

#[test]
fn cli_alpha_too_small_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut request = continuous_request();
    request["alpha"] = json!(1e-20);
    let path = write_plan(&dir, "plan.json", &request);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("alpha"), "unexpected stderr: {stderr}");
}

#[test]
fn cli_extra_positional_argument_exits_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_plan(&dir, "plan.json", &binary_request());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["--res1-plan", path, "extra.json"]);
    assert_eq!(exit_code(&output), 2);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unexpected positional argument"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn ceiling_m2a_caps_c1_mechanism_only() {
    let mut request = binary_request();
    request["platform"] = json!("m2a");
    let report = plan(&request);
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C1")
    );
    assert_eq!(
        report.results.ceiling.claim_scope.as_deref(),
        Some("mechanism_only")
    );
    assert!(!report.results.ceiling.calculator_certifies);
    assert!(report.results.ceiling.sealed_blocks_c3);
}

#[test]
fn ceiling_convention_blocks_c3() {
    let mut request = binary_request();
    request["sealed_enforcement"] = json!("convention");
    let report = plan(&request);
    assert!(report.results.ceiling.sealed_blocks_c3);
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C2")
    );
    assert!(!report.results.ceiling.calculator_certifies);
}

#[test]
fn ceiling_m2x_verified_is_an_upper_bound_not_a_certification() {
    let mut request = binary_request();
    request["sealed_enforcement"] = json!("verified");
    let report = plan(&request);
    assert!(!report.results.ceiling.sealed_blocks_c3);
    // Enough anchors for the margin, sealed verified and at least one transfer
    // edge: C3 is the platform/sealed upper bound, not an effective grade.
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C3")
    );
    assert_eq!(report.results.ceiling.claim_scope, None);
    assert!(!report.results.ceiling.calculator_certifies);
    assert!(!report.results.ceiling.required_before_c2.is_empty());
    assert!(!report.results.ceiling.required_before_c3.is_empty());
    assert!(
        report
            .results
            .ceiling
            .required_before_c2
            .iter()
            .any(|item| item.contains("MID"))
    );
    assert!(
        report
            .results
            .ceiling
            .required_before_c3
            .iter()
            .any(|item| item.contains("disjoint"))
    );

    // Without a planned transfer edge the upper bound is C2 even when sealed
    // enforcement is verified: C3 requires a transfer measurement.
    request["transfer_edges"] = json!(0);
    let report = plan(&request);
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C2")
    );
}

#[test]
fn ceiling_m2x_anchor_below_margin_caps_c1_direction_only() {
    // 5 anchors at a 10pp margin: the one-sided upper bound is 45.07%, far
    // above 10pp, so design §5.2 / S-5 make C2 unavailable.
    let mut request = binary_request();
    request["gate_n"] = json!(5);
    request["anchor_n"] = json!(5);
    request["margin_pp"] = json!(10.0);
    request["sealed_enforcement"] = json!("partial");
    let report = plan(&request);
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C1")
    );
    assert_eq!(
        report.results.ceiling.claim_scope.as_deref(),
        Some("direction_only")
    );
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("owner must sign A")),
        "5-9 anchor case must surface the owner A/B/C decision"
    );
}

#[test]
fn ceiling_m2x_anchor_zero_caps_c1() {
    let mut request = binary_request();
    request["anchor_n"] = json!(0);
    request["sealed_enforcement"] = json!("partial");
    let report = plan(&request);
    assert_eq!(
        report.results.ceiling.max_claim_grade.as_deref(),
        Some("C1")
    );
    assert_eq!(
        report.results.ceiling.claim_scope.as_deref(),
        Some("direction_only")
    );
}

#[test]
fn unknown_fields_are_ignored_and_digest_is_stable() {
    let request = binary_request();
    let mut with_unknown = request.clone();
    with_unknown["future_field"] = json!({"nested": [1, 2, 3]});
    let left = plan(&request);
    let right = plan(&with_unknown);
    assert_eq!(left.request_digest, right.request_digest);
    assert_eq!(left.request_digest.len(), 64);
    assert!(
        left.request_digest
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
    );
}

#[test]
fn digest_changes_with_semantic_input() {
    let left = plan(&binary_request());
    let mut request = binary_request();
    request["alpha"] = json!(0.01);
    let right = plan(&request);
    assert_ne!(left.request_digest, right.request_digest);
}

#[test]
fn cli_missing_value_exits_2() {
    let output = run(&["--res1-plan"]);
    assert_eq!(exit_code(&output), 2);
}

#[test]
fn cli_conflicts_exit_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_plan(&dir, "plan.json", &binary_request());
    let path = path.to_str().expect("utf-8 path");
    for args in [
        vec!["--res1-plan", path, "--stats", path],
        vec!["--res1-plan", path, "--out", "/tmp/orsi-plan-out.json"],
        vec![
            "--res1-plan",
            path,
            "--ledger",
            "/tmp/orsi-plan-ledger.jsonl",
        ],
        vec!["--res1-plan", path, "--json", "--run-all"],
    ] {
        let output = run(&args);
        assert_eq!(exit_code(&output), 2, "args: {args:?}");
    }
}

#[test]
fn cli_missing_file_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("missing.json");
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
}

#[test]
fn cli_bad_json_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("bad.json");
    fs::write(&path, b"{not json").expect("write bad json");
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
}

#[test]
fn cli_unknown_schema_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut request = binary_request();
    request["schema_version"] = json!("res1-plan-request-9");
    let path = write_plan(&dir, "plan.json", &request);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unsupported plan request schema"));
}

#[test]
fn cli_unknown_endpoint_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut request = binary_request();
    request["endpoint"] = json!("ordinal");
    let path = write_plan(&dir, "plan.json", &request);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown endpoint"));
}

#[test]
fn cli_invalid_range_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut request = binary_request();
    request["margin_pp"] = json!(0.0);
    let path = write_plan(&dir, "plan.json", &request);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("margin_pp"));
}

#[test]
fn cli_json_shape_and_determinism() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_plan(&dir, "plan.json", &binary_request());
    let path = path.to_str().expect("utf-8 path");
    let first = run(&["--res1-plan", path, "--json"]);
    let second = run(&["--res1-plan", path, "--json"]);
    assert_eq!(exit_code(&first), 0);
    assert_eq!(first.stdout, second.stdout);
    let value: Value = serde_json::from_slice(&first.stdout).expect("stdout is JSON");
    let object = value.as_object().expect("top-level object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "caveats",
            "request_digest",
            "results",
            "schema_version",
            "source"
        ]
    );
    assert_eq!(value["schema_version"], "res1-plan-2");
    let results = value["results"].as_object().expect("results object");
    let mut result_keys: Vec<&str> = results.keys().map(String::as_str).collect();
    result_keys.sort_unstable();
    assert_eq!(
        result_keys,
        vec![
            "alpha",
            "ceiling",
            "endpoint",
            "holm",
            "margin_pp",
            "mcnemar",
            "power",
            "tost",
            "warnings",
            "zero_event"
        ]
    );
    assert_eq!(results["endpoint"], "binary");
    assert_eq!(results["zero_event"]["table_sizes"][0], 5);
    assert_eq!(results["tost"]["tost_sample_size"], Value::Null);
}

#[test]
fn cli_human_output_mentions_planning_sections() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_plan(&dir, "plan.json", &continuous_request());
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    for needle in [
        "RES-1 plan:",
        "zero-event",
        "McNemar",
        "TOST",
        "Holm",
        "ceiling",
        "planning only",
    ] {
        assert!(stdout.contains(needle), "missing {needle:?} in:\n{stdout}");
    }
}

#[test]
fn cli_does_not_write_files() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_plan(&dir, "plan.json", &binary_request());
    let before: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let after: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    assert_eq!(before, after);
    assert_eq!(after, vec![std::ffi::OsString::from("plan.json")]);
}

// ---------------------------------------------------------------------------
// Optional `audit`, `nmb` and `mcnemar_table` sections
// ---------------------------------------------------------------------------

fn audit_request(population_n: usize, sample_n: usize, tolerable_rate_pp: f64) -> Value {
    let mut request = binary_request();
    request["audit"] = json!({
        "population_n": population_n,
        "sample_n": sample_n,
        "tolerable_rate_pp": tolerable_rate_pp,
    });
    request
}

fn nmb_request() -> Value {
    let mut request = binary_request();
    request["nmb"] = json!({
        "lambda_usd_per_success": 100.0,
        "delta_effect": 0.05,
        "delta_cost_usd": 1.0,
        "sigma_effect": 0.2,
        "sigma_cost_usd": 2.0,
        "rho": 0.0,
    });
    request
}

fn mcnemar_table_request(max_discordant: usize, direction_probability: f64) -> Value {
    let mut request = binary_request();
    request["mcnemar_table"] = json!({
        "max_discordant": max_discordant,
        "direction_probability": direction_probability,
    });
    request
}

#[test]
fn audit_upper_defects_match_n30_golden_values() {
    for (sample_n, defects, rate) in [
        (15usize, 3usize, 10.0),
        (20, 2, 6.666_666_666_666_667),
        (23, 1, 3.333_333_333_333_333_5),
        (30, 0, 0.0),
    ] {
        let report = plan(&audit_request(30, sample_n, 10.0));
        let audit = report.results.audit.expect("audit section");
        assert_eq!(audit.status, "calculated");
        assert_eq!(audit.population_n, 30);
        assert_eq!(audit.sample_n, sample_n);
        assert_eq!(audit.observed_defects, 0);
        assert_eq!(audit.upper_defects, defects);
        approx(audit.upper_rate_pp, rate, 1e-12);
        approx(audit.coverage, sample_n as f64 / 30.0, 1e-15);
        assert_eq!(audit.zero_upper_reached, defects == 0);
        assert_eq!(audit.full_coverage_required, sample_n < 30);
        assert!(audit.meets_tolerable);
    }
}

#[test]
fn audit_discovery_sample_size_golden_values() {
    for (tolerable, discovery) in [(10.0, 19usize), (20.0, 11), (30.0, 8)] {
        let report = plan(&audit_request(30, 15, tolerable));
        let audit = report.results.audit.expect("audit section");
        assert_eq!(audit.discovery_sample_n, Some(discovery));
    }
    // A positive tolerance is always reachable at full coverage.
    let report = plan(&audit_request(30, 30, 5.0));
    assert_eq!(
        report.results.audit.expect("audit").discovery_sample_n,
        Some(23)
    );
}

#[test]
fn audit_small_population_bounds() {
    for (population, sample, defects, rate) in [(10usize, 9usize, 1usize, 10.0), (5, 4, 1, 20.0)] {
        let report = plan(&audit_request(population, sample, 5.0));
        let audit = report.results.audit.expect("audit section");
        assert_eq!(audit.upper_defects, defects);
        approx(audit.upper_rate_pp, rate, 1e-12);
        assert!(audit.full_coverage_required);
        assert!(!audit.meets_tolerable);
    }
}

#[test]
fn audit_exact_alpha_ties_are_inclusive() {
    // N=6, n=3: C(3,3)/C(6,3) = 1/20 = alpha, so D=3 passes and the bound is
    // the whole population.
    let audit = plan(&audit_request(6, 3, 10.0))
        .results
        .audit
        .expect("audit section");
    assert_eq!(audit.upper_defects, 3);
    approx(audit.upper_rate_pp, 50.0, 1e-12);

    // N=16, n=12: C(14,12)/C(16,12) = 1/20 = alpha, so D=2 passes and the
    // bound is 12.5%. Log-space rounding used to report D=1 (6.25%), which
    // incorrectly certified a 10pp tolerance and shortened discovery by one.
    let report = plan(&audit_request(16, 12, 10.0));
    let audit = report.results.audit.expect("audit section");
    assert_eq!(audit.upper_defects, 2);
    approx(audit.upper_rate_pp, 12.5, 1e-12);
    assert!(!audit.meets_tolerable);
    assert_eq!(audit.discovery_sample_n, Some(13));

    // N=40, n=38: C(39,38)/C(40,38) = 1/20 = alpha, so D=1 passes and the
    // bound is 2.5% at a 1pp tolerance; full coverage is still one item away.
    let report = plan(&audit_request(40, 38, 1.0));
    let audit = report.results.audit.expect("audit section");
    assert_eq!(audit.upper_defects, 1);
    approx(audit.upper_rate_pp, 2.5, 1e-12);
    assert!(!audit.meets_tolerable);
    assert_eq!(audit.discovery_sample_n, Some(39));
}

#[test]
fn audit_meets_tolerable_is_inclusive_at_the_boundary() {
    // 3/30 = 10.0% exactly at a 10pp tolerance: the inclusive bound predicate
    // says the bound does not exceed the tolerable rate, while discovery still
    // needs a strictly lower bound (n=19).
    let audit = plan(&audit_request(30, 15, 10.0))
        .results
        .audit
        .expect("audit section");
    approx(audit.upper_rate_pp, 10.0, 1e-12);
    assert!(audit.meets_tolerable);
    assert_eq!(audit.discovery_sample_n, Some(19));
}

#[test]
fn audit_table_filters_sizes_and_appends_population() {
    let report = plan(&audit_request(10, 9, 10.0));
    let audit = report.results.audit.expect("audit section");
    let sizes: Vec<usize> = audit.table.iter().map(|row| row.sample_n).collect();
    assert_eq!(sizes, vec![5, 10]);
    assert_eq!(audit.table[0].upper_defects, 3);
    approx(audit.table[0].upper_rate_pp, 30.0, 1e-12);
    // The appended full-population row certifies a zero upper bound.
    assert_eq!(audit.table[1].upper_defects, 0);
    approx(audit.table[1].upper_rate_pp, 0.0, 1e-12);

    // N is appended once even though 30 is also a fixed table size.
    let report = plan(&audit_request(30, 15, 10.0));
    let audit = report.results.audit.expect("audit section");
    let sizes: Vec<usize> = audit.table.iter().map(|row| row.sample_n).collect();
    assert_eq!(sizes, vec![5, 10, 15, 20, 23, 29, 30]);
}

#[test]
fn audit_assumptions_state_the_modelling_conditions() {
    let report = plan(&audit_request(30, 15, 10.0));
    let assumptions = report.results.audit.expect("audit section").assumptions;
    for needle in [
        "simple random sampling",
        "binary defects",
        "stratification",
        "zero observed defects",
        "one-sided alpha",
    ] {
        assert!(
            assumptions.iter().any(|line| line.contains(needle)),
            "missing {needle:?} in {assumptions:?}"
        );
    }
}

#[test]
fn audit_invalid_inputs_are_typed_errors() {
    for (field, value, needle) in [
        ("population_n", json!(0), "population_n"),
        ("population_n", json!(100_001), "population_n"),
        ("sample_n", json!(0), "sample_n"),
        ("sample_n", json!(31), "sample_n"),
        ("tolerable_rate_pp", json!(0.0), "tolerable_rate_pp"),
        ("tolerable_rate_pp", json!(100.0), "tolerable_rate_pp"),
    ] {
        let mut request = binary_request();
        let mut audit = json!({
            "population_n": 30,
            "sample_n": 15,
            "tolerable_rate_pp": 10.0,
        });
        audit[field] = value;
        request["audit"] = audit;
        let error = plan_error(&request);
        assert!(error.contains("audit"), "unexpected error: {error}");
        assert!(error.contains(needle), "unexpected error: {error}");
    }

    let mut request = binary_request();
    request["audit"] = json!(5);
    let error = plan_error(&request);
    assert!(error.contains("audit"), "unexpected error: {error}");
}

#[test]
fn nmb_sample_size_matches_golden_value() {
    let report = plan(&nmb_request());
    let nmb = report.results.nmb.expect("nmb section");
    assert_eq!(nmb.status, "calculated");
    approx(nmb.delta_nmb_usd, 4.0, 1e-12);
    approx(nmb.variance, 404.0, 1e-12);
    approx(nmb.sd, 404.0f64.sqrt(), 1e-12);
    approx(nmb.z_alpha, 1.959_963_984_540_054, 1e-8);
    approx(nmb.z_power, 0.841_621_233_572_914_3, 1e-8);
    assert_eq!(nmb.sample_size, Some(199));
    assert!(!nmb.assumptions.is_empty());
}

#[test]
fn nmb_non_positive_delta_is_not_positive() {
    for delta_effect in [0.01, -0.05] {
        let mut request = nmb_request();
        request["nmb"]["delta_effect"] = json!(delta_effect);
        let report = plan(&request);
        let nmb = report.results.nmb.expect("nmb section");
        assert_eq!(nmb.status, "not_positive");
        assert_eq!(nmb.sample_size, None);
        assert!(nmb.delta_nmb_usd <= 0.0);
        assert!(
            report
                .results
                .warnings
                .iter()
                .any(|warning| warning.contains("nmb") && warning.contains("<= 0")),
            "non-positive nmb must warn: {:?}",
            report.results.warnings
        );
    }
}

#[test]
fn nmb_zero_variance_gives_sample_size_one() {
    let mut request = nmb_request();
    request["nmb"]["sigma_effect"] = json!(0.0);
    request["nmb"]["sigma_cost_usd"] = json!(0.0);
    let report = plan(&request);
    let nmb = report.results.nmb.expect("nmb section");
    approx(nmb.variance, 0.0, 1e-12);
    approx(nmb.sd, 0.0, 1e-12);
    assert_eq!(nmb.status, "calculated");
    assert_eq!(nmb.sample_size, Some(1));
}

#[test]
fn nmb_zero_variance_with_perfect_correlation_is_calculated() {
    // sigma_cost = lambda * sigma_effect with rho = 1 makes the true variance
    // exactly zero. The textbook covariance identity cancels terms of order
    // 2.6e7 here and used to round to -7.45e-9, which the parser rejected as
    // an inconsistent covariance matrix. The factored form is exactly zero.
    let mut request = nmb_request();
    request["nmb"] = json!({
        "lambda_usd_per_success": 10000.0,
        "delta_effect": 0.05,
        "delta_cost_usd": 1.0,
        "sigma_effect": 0.5123613758575261,
        "sigma_cost_usd": 5123.61375857526,
        "rho": 1.0,
    });
    let report = plan(&request);
    let nmb = report.results.nmb.expect("nmb section");
    assert_eq!(nmb.status, "calculated");
    approx(nmb.variance, 0.0, 1e-12);
    approx(nmb.sd, 0.0, 1e-12);
    assert_eq!(nmb.sample_size, Some(1));
}

#[test]
fn nmb_invalid_inputs_are_typed_errors() {
    for (field, value, needle) in [
        (
            "lambda_usd_per_success",
            json!(0.0),
            "lambda_usd_per_success",
        ),
        ("delta_effect", json!(1.5), "delta_effect"),
        ("sigma_effect", json!(-0.1), "sigma_effect"),
        ("sigma_cost_usd", json!(-1.0), "sigma_cost_usd"),
        ("rho", json!(1.5), "rho"),
        ("rho", json!(-1.5), "rho"),
    ] {
        let mut request = nmb_request();
        request["nmb"][field] = value;
        let error = plan_error(&request);
        assert!(error.contains("nmb"), "unexpected error: {error}");
        assert!(error.contains(needle), "unexpected error: {error}");
    }
}

#[test]
fn mcnemar_table_rows_match_golden_values() {
    let report = plan(&mcnemar_table_request(30, 0.8));
    let table = report.results.mcnemar_table.expect("mcnemar_table section");
    assert_eq!(table.status, "calculated");
    assert_eq!(table.max_discordant, 30);
    approx(table.direction_probability, 0.8, 1e-12);
    assert_eq!(table.rows.len(), 30);
    approx(table.rows[0].exact_p_all_same, 1.0, 1e-12);

    let m5 = table.rows[4];
    assert_eq!(m5.m, 5);
    approx(m5.exact_p_all_same, 0.0625, 1e-12);
    assert_eq!(m5.reject_threshold, None);
    assert_eq!(m5.conditional_power, None);
    assert_eq!(m5.min_detectable_delta_pp, None);

    let m6 = table.rows[5];
    assert_eq!(m6.m, 6);
    approx(m6.exact_p_all_same, 0.03125, 1e-12);
    assert_eq!(m6.reject_threshold, Some(6));
    assert!(m6.conditional_power.expect("power at m=6") > 0.0);
}

#[test]
fn mcnemar_table_required_discordant_for_power_is_20() {
    let report = plan(&mcnemar_table_request(30, 0.8));
    let table = report.results.mcnemar_table.expect("mcnemar_table section");
    assert_eq!(table.required_discordant_for_power, Some(20));
    let below = table.rows[18];
    assert_eq!(below.m, 19);
    assert!(below.conditional_power.expect("m=19 power") < 0.8);
    let at = table.rows[19];
    assert_eq!(at.m, 20);
    assert!(at.conditional_power.expect("m=20 power") >= 0.8);
    assert!(at.min_detectable_delta_pp.expect("m=20 MDE") > 0.0);
}

#[test]
fn mcnemar_table_defaults_and_request_validation() {
    let mut request = binary_request();
    request["mcnemar_table"] = json!({});
    let table = plan(&request)
        .results
        .mcnemar_table
        .expect("mcnemar_table section");
    assert_eq!(table.max_discordant, 30);
    approx(table.direction_probability, 0.8, 1e-12);
    assert_eq!(table.rows.len(), 30);

    for (field, value, needle) in [
        ("max_discordant", json!(0), "max_discordant"),
        ("max_discordant", json!(1001), "max_discordant"),
        ("direction_probability", json!(0.5), "direction_probability"),
        (
            "direction_probability",
            json!(1.01),
            "direction_probability",
        ),
    ] {
        let mut request = binary_request();
        let mut table = json!({"max_discordant": 30, "direction_probability": 0.8});
        table[field] = value;
        request["mcnemar_table"] = table;
        let error = plan_error(&request);
        assert!(error.contains("mcnemar_table"), "unexpected error: {error}");
        assert!(error.contains(needle), "unexpected error: {error}");
    }
}

#[test]
fn mcnemar_table_continuous_is_not_applicable() {
    let mut request = continuous_request();
    request["mcnemar_table"] = json!({"max_discordant": 10});
    let report = plan(&request);
    let table = report.results.mcnemar_table.expect("mcnemar_table section");
    assert_eq!(table.status, "not_applicable");
    assert!(table.rows.is_empty());
    assert_eq!(table.required_discordant_for_power, None);
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("mcnemar_table") && warning.contains("not applicable")),
        "continuous mcnemar_table must warn once: {:?}",
        report.results.warnings
    );
}

#[test]
fn mcnemar_table_missing_target_power_is_warned() {
    let report = plan(&mcnemar_table_request(10, 0.8));
    let table = report.results.mcnemar_table.expect("mcnemar_table section");
    assert_eq!(table.required_discordant_for_power, None);
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("max_discordant=10")),
        "unreachable target power must warn: {:?}",
        report.results.warnings
    );
}

#[test]
fn audit_warnings_flag_small_sample_and_missed_tolerable() {
    // N=30, n=15 at 10pp meets the rate boundary but is below the discovery
    // sample 19.
    let report = plan(&audit_request(30, 15, 10.0));
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("audit") && warning.contains("discovery_sample_n=19")),
        "sample below discovery must warn: {:?}",
        report.results.warnings
    );

    // N=30, n=5 has a 40% upper rate, above a 5pp tolerance.
    let report = plan(&audit_request(30, 5, 5.0));
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("audit") && warning.contains("does not meet")),
        "missed tolerance must warn: {:?}",
        report.results.warnings
    );
    assert!(
        report
            .results
            .warnings
            .iter()
            .any(|warning| warning.contains("audit") && warning.contains("discovery_sample_n=")),
        "sample below discovery must also warn: {:?}",
        report.results.warnings
    );
}

#[test]
fn cli_json_includes_optional_sections() {
    let dir = TempDir::new().expect("temp dir");
    let mut request = binary_request();
    request["audit"] = json!({"population_n": 30, "sample_n": 15, "tolerable_rate_pp": 10.0});
    request["nmb"] = json!({
        "lambda_usd_per_success": 100.0,
        "delta_effect": 0.05,
        "delta_cost_usd": 1.0,
        "sigma_effect": 0.2,
        "sigma_cost_usd": 2.0,
        "rho": 0.0,
    });
    request["mcnemar_table"] = json!({"max_discordant": 10, "direction_probability": 0.8});
    let path = write_plan(&dir, "plan.json", &request);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(value["schema_version"], "res1-plan-2");
    assert_eq!(value["results"]["audit"]["upper_defects"], 3);
    assert_eq!(value["results"]["audit"]["discovery_sample_n"], 19);
    assert_eq!(value["results"]["nmb"]["sample_size"], 199);
    assert_eq!(
        value["results"]["mcnemar_table"]["rows"]
            .as_array()
            .expect("rows")
            .len(),
        10
    );
    assert_eq!(
        value["results"]["mcnemar_table"]["required_discordant_for_power"],
        Value::Null
    );
}

#[test]
fn legacy_request_schema_is_still_accepted() {
    let report = plan(&binary_request());
    assert_eq!(report.schema_version, "res1-plan-2");
    assert!(report.results.audit.is_none());
    assert!(report.results.nmb.is_none());
    assert!(report.results.mcnemar_table.is_none());
    let value = serde_json::to_value(&report).expect("serialize report");
    let results = value["results"].as_object().expect("results object");
    for key in ["audit", "nmb", "mcnemar_table"] {
        assert!(
            !results.contains_key(key),
            "absent optional section must be omitted: {key}"
        );
    }

    let mut modern = binary_request();
    modern["schema_version"] = json!("res1-plan-request-2");
    let modern = plan(&modern);
    assert_eq!(modern.schema_version, "res1-plan-2");
}

#[test]
fn legacy_request_digest_is_stable() {
    // A v1 request must keep its canonical digest byte for byte: appending
    // optional sections at the end of the struct with skip_serializing_if must
    // not reorder or change the existing keys. This pinned value also guards
    // against silent serialization changes (field order, defaults, number
    // formatting) that would invalidate previously recorded digests.
    assert_eq!(
        plan(&binary_request()).request_digest,
        "cf20231d70ac50fbc831b4db4d68a7d084b431423e44404d5b03efcc43550ae2"
    );
}

#[test]
fn legacy_res1_plan_1_report_deserializes_with_absent_optional_sections() {
    let report = plan(&binary_request());
    let mut value = serde_json::to_value(&report).expect("serialize report");
    value["schema_version"] = json!("res1-plan-1");
    let decoded: PlanReport =
        serde_json::from_value(value).expect("res1-plan-1 report deserializes");
    assert!(decoded.results.audit.is_none());
    assert!(decoded.results.nmb.is_none());
    assert!(decoded.results.mcnemar_table.is_none());
    assert_eq!(decoded.request_digest, report.request_digest);
    assert_eq!(decoded.schema_version, "res1-plan-1");
}

#[test]
fn request_digest_changes_when_optional_sections_appear() {
    let base = plan(&binary_request());
    assert_ne!(
        base.request_digest,
        plan(&audit_request(30, 15, 10.0)).request_digest
    );
    assert_ne!(base.request_digest, plan(&nmb_request()).request_digest);
    assert_ne!(
        base.request_digest,
        plan(&mcnemar_table_request(30, 0.8)).request_digest
    );

    // Defaults are normalized before hashing: `{}` and the explicit defaults
    // are the same request.
    let mut explicit = binary_request();
    explicit["mcnemar_table"] = json!({"max_discordant": 30, "direction_probability": 0.8});
    let mut empty = binary_request();
    empty["mcnemar_table"] = json!({});
    assert_eq!(plan(&explicit).request_digest, plan(&empty).request_digest);
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan (plan_path/CLI).
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    let pretty = serde_json::to_string_pretty(&binary_request()).expect("serialize plan");
    let audit_pretty =
        serde_json::to_string_pretty(&audit_request(30, 15, 10.0)).expect("serialize audit plan");

    // Inject each duplicate by replacing one unique pretty-printed member, so
    // every case is still syntactically valid JSON and the only defect is the
    // repeated key.
    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };
    // 0x5C is the JSON escape introducer; building it at runtime keeps the
    // escaped-key spelling out of this source file as a literal.
    let bs = char::from(0x5c);
    let escaped_anchor = format!("\"anchor_n\": 5, \"{bs}u0061nchor_n\": 29");

    let cases = [
        (
            "root-anchor-n.json",
            inject(
                &pretty,
                "\"anchor_n\": 29",
                "\"anchor_n\": 5, \"anchor_n\": 29",
            ),
            "/anchor_n",
        ),
        (
            "root-endpoint.json",
            inject(
                &pretty,
                "\"endpoint\": \"binary\"",
                "\"endpoint\": \"continuous\", \"endpoint\": \"binary\"",
            ),
            "/endpoint",
        ),
        (
            "nested-audit-sample-n.json",
            inject(
                &audit_pretty,
                "\"sample_n\": 15",
                "\"sample_n\": 10, \"sample_n\": 15",
            ),
            "/audit/sample_n",
        ),
        (
            "array-object.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-plan-request-1\"",
                "\"schema_version\": \"res1-plan-request-1\", \"probe_arr\": [{\"k\":1,\"k\":2}]",
            ),
            "/probe_arr/0/k",
        ),
        (
            "escaped-anchor-n.json",
            inject(&pretty, "\"anchor_n\": 29", &escaped_anchor),
            "/anchor_n",
        ),
        (
            "unknown-slash.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-plan-request-1\"",
                "\"schema_version\": \"res1-plan-request-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-plan-request-1\"",
                "\"schema_version\": \"res1-plan-request-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write a plan: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{pointer}: duplicate object key")),
            "case {name} stderr must carry the exact pointer {pointer} before the duplicate-key message: {stderr}"
        );
        assert!(
            stderr.contains("invalid plan request"),
            "case {name} must be the typed InvalidRequest surface: {stderr}"
        );
    }

    // A duplicate-free pretty document keeps the accepted surface and digest.
    let path = write_raw(&dir, "clean.json", &pretty);
    let output = run(&["--res1-plan", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(
        value["request_digest"],
        json!(plan(&binary_request()).request_digest)
    );
    assert_eq!(
        value["request_digest"],
        json!("cf20231d70ac50fbc831b4db4d68a7d084b431423e44404d5b03efcc43550ae2")
    );
}

#[test]
fn duplicate_key_scan_does_not_preempt_serde_errors() {
    let dir = TempDir::new().expect("temp dir");
    // Every document also carries a duplicate key, but serde_json must own
    // the verdict: syntax, number-range and recursion-depth errors win.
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
        let output = run(&["--res1-plan", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce a plan"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid JSON plan request"),
            "case {name} must remain a serde parse error: {stderr}"
        );
        assert!(
            !stderr.contains("duplicate object key"),
            "case {name} must not be reported as a duplicate key: {stderr}"
        );
    }
}
