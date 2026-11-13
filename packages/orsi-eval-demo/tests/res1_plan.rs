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
    assert_eq!(value["schema_version"], "res1-plan-1");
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
