use rsi_eval_demo::res1_check::{self, CheckError};
use serde_json::{Value, json};
use std::path::PathBuf;

fn fixture(name: &str) -> (String, Value) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    let source = std::fs::read_to_string(&path).expect("read fixture");
    let value = serde_json::from_str(&source).expect("parse fixture");
    (source, value)
}

fn check_fixture(name: &str) -> res1_check::CheckReport {
    let (source, value) = fixture(name);
    res1_check::check_value(&source, &value).expect("fixture must produce a report")
}

fn mutate_and_check(base: &Value, label: &str, mutate: impl FnOnce(&mut Value)) -> Value {
    let mut mutated = base.clone();
    mutate(&mut mutated);
    match res1_check::check_value(label, &mutated) {
        Ok(report) => json!({
            "status": "ok",
            "valid": report.valid,
            "effective_grade": report.effective_grade,
            "request_digest": report.request_digest,
        }),
        Err(error) => json!({
            "status": "error",
            "error": error.to_string(),
        }),
    }
}

#[test]
fn old_domain_fixture_digests_stay_pinned() {
    let v0 = check_fixture("res1_claim_v0.json");
    assert_eq!(
        v0.request_digest,
        "a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80"
    );
    assert!(v0.valid);
    assert_eq!(v0.effective_grade, "C1");
    assert_eq!(v0.caps.len(), 1);
    assert_eq!(v0.caps[0].dimension, "profile");
    assert_eq!(v0.caps[0].cap, "C3");
    assert!(v0.findings.is_empty());

    let system = check_fixture("res1_claim_system_v0.json");
    assert_eq!(
        system.request_digest, v0.request_digest,
        "schema-only system fields must not change the old-domain digest"
    );
    assert_eq!(system.effective_grade, v0.effective_grade);
    assert_eq!(system.caps.len(), v0.caps.len());

    let c2 = check_fixture("res1_claim_c2_anchor_v0.json");
    assert_eq!(
        c2.request_digest,
        "92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137"
    );
    assert!(c2.valid);
    assert_eq!(c2.effective_grade, "C2");
    assert_eq!(
        c2.caps
            .iter()
            .map(|cap| (cap.dimension.as_str(), cap.cap.as_str()))
            .collect::<Vec<_>>(),
        vec![("profile", "C3"), ("verifier.vi_level", "C2")]
    );

    let (source, value) = fixture("res1_claim_canonical_loop_v1.json");
    let error = res1_check::check_value(&source, &value)
        .expect_err("canonical-only budget must remain rejected by the active checker");
    assert!(
        matches!(&error, CheckError::InvalidClaim { message, .. } if message.contains("/budget/design_match")),
        "unexpected canonical-loop error: {error}"
    );
}

#[test]
fn root_required_field_removal_sweep_is_fail_closed() {
    const ROOT_REQUIRED: [&str; 12] = [
        "schema_version",
        "claim_id",
        "claim_family",
        "profile",
        "declared_grade",
        "measured_at",
        "expires_at",
        "change",
        "splits",
        "budget",
        "verifier",
        "evidence_level",
    ];
    let (_, base) = fixture("res1_claim_v0.json");
    for field in ROOT_REQUIRED {
        let mut mutated = base.clone();
        mutated
            .as_object_mut()
            .expect("fixture root object")
            .remove(field);
        let result = res1_check::check_value("mutation", &mutated);
        assert!(
            result.is_err(),
            "removing required root field `{field}` must fail closed"
        );
    }
}

#[test]
fn canonical_field_mutation_sweep_changes_digest_or_fails() {
    let (_, base) = fixture("res1_claim_v0.json");
    let base_digest = check_fixture("res1_claim_v0.json").request_digest;

    let mutations: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        (
            "claim_id",
            Box::new(|v| {
                v["claim_id"] = json!("res1-c1-fixture-001-mutated");
            }),
        ),
        (
            "measured_at",
            Box::new(|v| {
                v["measured_at"] = json!("2026-11-02");
            }),
        ),
        (
            "expires_at",
            Box::new(|v| {
                v["expires_at"] = json!("2027-11-02");
            }),
        ),
        (
            "change.case_id",
            Box::new(|v| {
                v["change"]["case_id"] = json!("case-c1-fixture-001-mutated");
            }),
        ),
        (
            "change.baseline_digest",
            Box::new(|v| {
                v["change"]["baseline_digest"] = json!("sha256:baseline-mutated");
            }),
        ),
        (
            "change.candidate_digest",
            Box::new(|v| {
                v["change"]["candidate_digest"] = json!("sha256:candidate-mutated");
            }),
        ),
        (
            "change.diff_scope",
            Box::new(|v| {
                v["change"]["diff_scope"]
                    .as_array_mut()
                    .expect("diff_scope array")
                    .push(json!("skills/bar/SKILL.md"));
            }),
        ),
        (
            "change.external_anchor",
            Box::new(|v| {
                v["change"]["external_anchor"] = json!(true);
            }),
        ),
        (
            "splits[0].split_id",
            Box::new(|v| {
                v["splits"][0]["split_id"] = json!("gate-1-mutated");
            }),
        ),
        (
            "splits[0].task_set_digest",
            Box::new(|v| {
                v["splits"][0]["task_set_digest"] = json!("sha256:gate-digest-mutated");
            }),
        ),
        (
            "budget.design_match",
            Box::new(|v| {
                v["budget"]["design_match"] = json!(false);
            }),
        ),
        (
            "verifier.same_source",
            Box::new(|v| {
                v["verifier"]["same_source"] = json!(true);
            }),
        ),
        (
            "verifier.verifier_id",
            Box::new(|v| {
                v["verifier"]["verifier_id"] = json!("verifier-mutated");
            }),
        ),
        (
            "verifier.calibration_id",
            Box::new(|v| {
                v["verifier"]["calibration_id"] = json!("calibration-mutated");
            }),
        ),
        (
            "evidence_level",
            Box::new(|v| {
                v["evidence_level"] = json!("mechanism_demo");
            }),
        ),
    ];

    for (label, mutate) in mutations {
        let report = mutate_and_check(&base, label, mutate);
        assert_ne!(
            report["status"], "error",
            "unexpected error for mutation `{label}`: {report}"
        );
        assert_ne!(
            report["request_digest"], base_digest,
            "mutation `{label}` must change request_digest or fail"
        );
    }

    let non_projected: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        (
            "unknown root field",
            Box::new(|v| {
                v["future_unknown_field"] = json!({"x": 1});
            }),
        ),
        (
            "verifier.jvr",
            Box::new(|v| {
                v["verifier"]["jvr"] = json!({});
            }),
        ),
        (
            "verifier.visibility_receipt_digest",
            Box::new(|v| {
                v["verifier"]["visibility_receipt_digest"] = json!("receipt-not-projected");
            }),
        ),
    ];
    for (label, mutate) in non_projected {
        let report = mutate_and_check(&base, label, mutate);
        assert_ne!(
            report["status"], "error",
            "unexpected error for non-projected mutation `{label}`: {report}"
        );
        assert_eq!(
            report["request_digest"], base_digest,
            "non-projected mutation `{label}` must not change request_digest"
        );
    }
}
