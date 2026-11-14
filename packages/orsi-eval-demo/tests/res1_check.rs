//! `--res1-check` claim-envelope tests.
//!
//! Most tests call `res1_check::check_value` on synthetic claims. CLI tests
//! write one claim into a temp directory and run the binary, so exit codes,
//! conflicts, the read-only guarantee and the JSON shape are covered end to
//! end.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use orsi_eval_demo::res1_check::{self, CheckReport, Finding};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("orsi-eval-demo binary runs")
}

fn write_claim(dir: &TempDir, name: &str, value: &Value) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(value).expect("serialize claim"),
    )
    .expect("write claim");
    path
}

fn split(role: &str, digest: &str) -> Value {
    json!({
        "split_id": format!("{role}-1"),
        "role": role,
        "task_set_digest": digest,
    })
}

fn defeater(id: &str, target_ref: &str, status: &str) -> Value {
    json!({
        "defeater_id": id,
        "kind": "rebut",
        "target_kind": "conclusion",
        "target_ref": target_ref,
        "trigger": "anchor regression beyond the preregistered margin",
        "evidence_refs": ["evidence-anchor-regression"],
        "resolution": "cap_grade",
        "status": status,
    })
}

fn approval_grant() -> Value {
    json!({
        "owner": "owner-1",
        "scope": "d1 diagnoser/proposer policy",
        "max_uses": 1,
        "expires_at": "2027-11-01",
        "rollback_ref": "rollback-1",
    })
}

/// A mechanically valid C2 improvement claim: full profile (cap C3), gate and
/// anchor splits with distinct digests, a matched budget, an independent
/// verifier and production evidence.
fn claim() -> Value {
    json!({
        "schema_version": "res1-claim-1",
        "claim_id": "claim-001",
        "claim_family": "improvement",
        "profile": "full",
        "declared_grade": "C2",
        "measured_at": "2026-11-01",
        "expires_at": "2027-11-01",
        "change": {
            "case_id": "case-001",
            "baseline_digest": "sha256:baseline",
            "candidate_digest": "sha256:candidate",
            "diff_scope": ["skills/foo/SKILL.md"],
            "mutation_kind": "single",
            "recursion_degree": "d0",
            "impact_radius": "R1",
            "external_anchor": false,
        },
        "splits": [
            split("gate", "digest-gate"),
            split("anchor", "digest-anchor"),
        ],
        "budget": {"design_match": true, "usage_match": "known"},
        "verifier": {"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI2a"},
        "evidence_level": "production",
    })
}

fn check(value: &Value) -> CheckReport {
    res1_check::check_value("<test>", value).expect("claim is checked")
}

fn check_error(value: &Value) -> String {
    res1_check::check_value("<test>", value)
        .expect_err("claim must be rejected before a report")
        .to_string()
}

fn has_error(report: &CheckReport, code: &str) -> bool {
    report
        .findings
        .iter()
        .any(|finding| finding.severity == "error" && finding.code == code)
}

fn has_warning(report: &CheckReport, code: &str) -> bool {
    report
        .findings
        .iter()
        .any(|finding| finding.severity == "warning" && finding.code == code)
}

fn cap<'a>(report: &'a CheckReport, dimension: &str) -> Option<&'a str> {
    report
        .caps
        .iter()
        .find(|cap| cap.dimension == dimension)
        .map(|cap| cap.cap.as_str())
}

fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("process exits with a code")
}

fn json_stdout(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

#[test]
fn valid_c1_claim_with_gate_only() {
    let mut value = claim();
    value["declared_grade"] = json!("C1");
    value["splits"] = json!([split("gate", "digest-gate")]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.claim_family, "improvement");
    assert_eq!(report.profile, "full");
    assert_eq!(report.declared_grade, "C1");
    assert_eq!(report.effective_grade, "C1");
    assert!(
        report
            .findings
            .iter()
            .all(|finding| finding.severity != "error")
    );
}

#[test]
fn valid_c2_claim_with_gate_and_anchor() {
    let report = check(&claim());
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "profile"), Some("C3"));
    assert_eq!(cap(&report, "splits.roles"), None);
    assert_eq!(cap(&report, "splits.overlap.gate_anchor"), None);
    assert_eq!(cap(&report, "splits.overlap.transfer"), None);
}

#[test]
fn valid_c3_claim_with_gate_anchor_and_transfer() {
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    // C3 needs VI3-level independence; VI2a caps at C2.
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C3");
}

#[test]
fn valid_c0_claim_needs_no_split_role() {
    let mut value = claim();
    value["declared_grade"] = json!("C0");
    value["splits"] = json!([]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.declared_grade, "C0");
    assert_eq!(report.effective_grade, "C0");
    assert_eq!(cap(&report, "splits.roles"), None);
}

#[test]
fn external_profile_c3_is_capped_by_profile_only_at_c4() {
    let mut value = claim();
    value["profile"] = json!("external");
    value["declared_grade"] = json!("C3");
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C3");
    assert_eq!(cap(&report, "profile"), Some("C4"));
}

#[test]
fn c4_declaration_is_not_open() {
    let mut value = claim();
    value["profile"] = json!("external");
    value["declared_grade"] = json!("C4");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    let report = check(&value);
    assert!(!report.valid, "a C4 declaration must not be valid");
    assert!(has_error(&report, "E_C4_NOT_OPEN"));
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("C4") && caveat.contains("reserved/closed")),
        "C4 must be named in the caveats: {:?}",
        report.caveats
    );
}

#[test]
fn lite_declared_c2_is_capped_c1() {
    let mut value = claim();
    value["profile"] = json!("lite");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "profile"), Some("C1"));
}

#[test]
fn full_c3_missing_transfer_is_capped_c2() {
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "splits.roles"), Some("C2"));
    assert!(
        report
            .caps
            .iter()
            .any(|cap| cap.dimension == "splits.roles" && cap.reason.contains("transfer")),
        "missing transfer must be named in the cap reason: {:?}",
        report.caps
    );
}

#[test]
fn missing_split_roles_use_fixed_caps() {
    // Missing gate -> UNSCORED, independent of the declared level.
    for declared in ["C1", "C2", "C3"] {
        let mut value = claim();
        value["declared_grade"] = json!(declared);
        value["splits"] = json!([split("anchor", "digest-anchor")]);
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.effective_grade, "UNSCORED",
            "declared {declared} without gate"
        );
        assert_eq!(cap(&report, "splits.roles"), Some("UNSCORED"));
    }

    // Missing anchor -> C1 (C2/C3), not declared-1.
    for declared in ["C2", "C3"] {
        let mut value = claim();
        value["declared_grade"] = json!(declared);
        value["splits"] = json!([
            split("gate", "digest-gate"),
            split("transfer", "digest-transfer"),
        ]);
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.effective_grade, "C1",
            "declared {declared} without anchor"
        );
        assert_eq!(cap(&report, "splits.roles"), Some("C1"));
        assert!(
            report
                .caps
                .iter()
                .any(|cap| cap.dimension == "splits.roles" && cap.reason.contains("anchor")),
            "missing anchor must be named in the cap reason: {:?}",
            report.caps
        );
    }

    // Missing transfer -> C2 (C3).
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "splits.roles"), Some("C2"));

    // C4 is reserved/closed, so a C4 declaration is an error regardless of
    // its splits; the role cap is still computed from the missing roles.
    let cases = [
        (json!([split("anchor", "digest-anchor")]), "UNSCORED"),
        (
            json!([
                split("gate", "digest-gate"),
                split("transfer", "digest-transfer"),
            ]),
            "C1",
        ),
        (
            json!([
                split("gate", "digest-gate"),
                split("anchor", "digest-anchor"),
            ]),
            "C2",
        ),
    ];
    for (splits, expected) in cases {
        let mut value = claim();
        value["declared_grade"] = json!("C4");
        value["splits"] = splits;
        let report = check(&value);
        assert!(!report.valid);
        assert!(has_error(&report, "E_C4_NOT_OPEN"));
        assert_eq!(report.effective_grade, expected);
    }

    // Several missing roles at once: the most restrictive fixed cap wins.
    let mut value = claim();
    value["declared_grade"] = json!("C4");
    value["splits"] = json!([split("gate", "digest-gate")]);
    let report = check(&value);
    assert_eq!(report.effective_grade, "C1");

    let mut value = claim();
    value["declared_grade"] = json!("C4");
    value["splits"] = json!([split("transfer", "digest-transfer")]);
    let report = check(&value);
    assert_eq!(report.effective_grade, "UNSCORED");

    // The same missing evidence never improves when the declaration rises:
    // C2/C3 with gate only both stay at C1.
    for declared in ["C2", "C3"] {
        let mut value = claim();
        value["declared_grade"] = json!(declared);
        value["splits"] = json!([split("gate", "digest-gate")]);
        let report = check(&value);
        assert_eq!(report.effective_grade, "C1", "declared {declared}");
    }
}

#[test]
fn anchor_execution_role_on_sealed_or_confirmation_satisfies_anchor() {
    // Design shape: `anchor` is an execution role on a sealed split, not a
    // literal split role.
    let mut value = claim();
    value["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-sealed-1",
            "role": "sealed",
            "execution_role": "anchor",
            "task_set_digest": "digest-anchor"
        },
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "splits.roles"), None);

    let mut value = claim();
    value["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-confirmation-1",
            "role": "confirmation",
            "execution_role": "anchor",
            "task_set_digest": "digest-anchor"
        },
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
}

#[test]
fn execution_role_anchor_on_train_or_gate_does_not_satisfy_anchor() {
    // `anchor` as an execution role is only valid on sealed/confirmation; on a
    // selection or gate split it must not count as anchor coverage.
    for role in ["train", "gate"] {
        let mut value = claim();
        value["splits"] = json!([
            split("gate", "digest-gate"),
            {
                "split_id": format!("{role}-extra-1"),
                "role": role,
                "execution_role": "anchor",
                "task_set_digest": "digest-anchor"
            },
        ]);
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.effective_grade, "C1",
            "role={role} execution_role=anchor must not satisfy the anchor requirement"
        );
        assert_eq!(cap(&report, "splits.roles"), Some("C1"));
    }
}

#[test]
fn unknown_execution_role_is_a_typed_error() {
    let mut value = claim();
    value["splits"][1]["execution_role"] = json!("judge");
    let error = check_error(&value);
    assert!(
        error.contains("/splits/1/execution_role"),
        "unexpected error: {error}"
    );
}

#[test]
fn gate_and_execution_role_anchor_digest_overlap_caps_c1() {
    let mut value = claim();
    value["splits"] = json!([
        split("gate", "same-digest"),
        {
            "split_id": "anchor-1",
            "role": "sealed",
            "execution_role": "anchor",
            "task_set_digest": "same-digest"
        },
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "splits.overlap.gate_anchor"), Some("C1"));
}

#[test]
fn gate_and_anchor_digest_overlap_caps_c1() {
    let mut value = claim();
    value["splits"] = json!([split("gate", "same-digest"), split("anchor", "same-digest"),]);
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "splits.overlap.gate_anchor"), Some("C1"));
}

#[test]
fn transfer_digest_overlap_caps_c2() {
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-gate"),
    ]);
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "splits.overlap.transfer"), Some("C2"));
}

#[test]
fn budget_design_mismatch_caps_c1() {
    let mut value = claim();
    value["budget"] = json!({"design_match": false, "usage_match": "known"});
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "budget.design_match"), Some("C1"));
}

#[test]
fn budget_usage_unknown_caps_unscored() {
    let mut value = claim();
    value["budget"] = json!({"design_match": true, "usage_match": "unknown"});
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "UNSCORED");
    assert_eq!(cap(&report, "budget.usage_match"), Some("UNSCORED"));
}

#[test]
fn same_source_caps_c1() {
    let mut value = claim();
    value["verifier"]["same_source"] = json!(true);
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.same_source"), Some("C1"));
}

#[test]
fn vq_unmeasured_caps_c1() {
    let mut value = claim();
    value["verifier"]["vq_status"] = json!("UNMEASURED");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vq_status"), Some("C1"));
}

#[test]
fn vq_rejected_caps_c1() {
    let mut value = claim();
    value["verifier"]["vq_status"] = json!("REJECTED");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vq_status"), Some("C1"));
}

#[test]
fn vq_conditional_cannot_support_c2() {
    let mut value = claim();
    value["verifier"]["vq_status"] = json!("CONDITIONAL");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vq_status"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "verifier.vq_status"
                && cap.reason.contains("CONDITIONAL")
                && cap.reason.contains("direction")
        }),
        "CONDITIONAL must record the direction-only restriction: {:?}",
        report.caps
    );
}

#[test]
fn vi1_caps_c1() {
    let mut value = claim();
    value["verifier"]["vi_level"] = json!("VI1");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C1"));
}

#[test]
fn vi2b_caps_c1_as_same_uid_process_isolation() {
    let mut value = claim();
    value["declared_grade"] = json!("C2");
    value["verifier"]["vi_level"] = json!("VI2b");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "verifier.vi_level"
                && cap.reason.contains("same-UID")
                && cap.reason.contains("mechanism_demo")
        }),
        "VI2b must record same-UID process isolation: {:?}",
        report.caps
    );
}

#[test]
fn vi2a_caps_c2_and_vi3_caps_c3() {
    // VI2a supports C2 but not C3.
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    value["verifier"]["vi_level"] = json!("VI2a");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C2"));

    // VI3 supports C3.
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    value["verifier"]["vi_level"] = json!("VI3");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C3");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C3"));

    // VI4 imposes no lower cap.
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    value["verifier"]["vi_level"] = json!("VI4");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C3");
    assert_eq!(cap(&report, "verifier.vi_level"), None);
}

#[test]
fn vi0_caps_c1_and_records_mechanism_only() {
    let mut value = claim();
    value["verifier"]["vi_level"] = json!("VI0");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "verifier.vi_level" && cap.reason.contains("mechanism_only")
        }),
        "VI0 must record mechanism_only: {:?}",
        report.caps
    );
}

#[test]
fn mechanism_demo_caps_c1_and_records_mechanism_only() {
    let mut value = claim();
    value["evidence_level"] = json!("mechanism_demo");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "evidence_level"), Some("C1"));
    assert!(
        report
            .caps
            .iter()
            .any(|cap| cap.dimension == "evidence_level" && cap.reason.contains("mechanism_only")),
        "mechanism_demo must record mechanism_only: {:?}",
        report.caps
    );
}

#[test]
fn d1_without_external_anchor_caps_c1() {
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(false);
    value["change"]["approval_grant"] = approval_grant();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "change.recursion_degree"), Some("C1"));

    // d1 with an external anchor is not capped by the recursion rule.
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    value["change"]["approval_grant"] = approval_grant();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "change.recursion_degree"), None);
}

#[test]
fn d1_without_approval_grant_is_rejected() {
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_D1_NO_APPROVAL_GRANT"));

    // A malformed grant is a typed input error, not a silent pass.
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    value["change"]["approval_grant"] = json!({"owner": "owner-1"});
    let error = check_error(&value);
    assert!(
        error.contains("/change/approval_grant/scope"),
        "unexpected error: {error}"
    );

    // A d0 claim does not need a grant.
    let mut value = claim();
    value["change"]["approval_grant"] = Value::Null;
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn d2_is_rejected() {
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d2");
    value["change"]["impact_radius"] = json!("R3");
    let report = check(&value);
    // d2 is a cap, not a structural error: the envelope is still valid.
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "change.recursion_degree"), Some("REJECT"));
}

#[test]
fn recursion_degree_impact_radius_floors_are_errors() {
    // d1 needs at least R2.
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R1");
    value["change"]["approval_grant"] = approval_grant();
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_IMPACT_RADIUS"));

    // d2 needs R3.
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d2");
    value["change"]["impact_radius"] = json!("R2");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_IMPACT_RADIUS"));

    // d0 may only declare R0/R1.
    let mut value = claim();
    value["change"]["impact_radius"] = json!("R2");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_IMPACT_RADIUS"));
}

#[test]
fn mixed_family_grades_are_errors() {
    let mut value = claim();
    value["declared_grade"] = json!("D1");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_GRADE_FAMILY"));
    assert_eq!(report.declared_grade, "D1");

    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("C1");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_GRADE_FAMILY"));
}

#[test]
fn dates_must_be_real_and_ordered() {
    for date in ["2026-13-01", "2025-02-29", "2026-2-01", "2026-11-32"] {
        let mut value = claim();
        value["measured_at"] = json!(date);
        let report = check(&value);
        assert!(!report.valid, "date {date} must be rejected");
        assert!(has_error(&report, "E_DATE_FORMAT"), "date {date}");
    }

    let mut value = claim();
    value["measured_at"] = json!("2027-01-01");
    value["expires_at"] = json!("2026-01-01");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DATE_ORDER"));

    let mut value = claim();
    value["measured_at"] = json!("2024-02-29");
    value["expires_at"] = json!("2024-02-29");
    let report = check(&value);
    assert!(
        report.valid,
        "leap day must be a real date: {:?}",
        report.findings
    );
}

#[test]
fn re_grade_that_stays_or_drops_is_ok() {
    let mut value = claim();
    value["re_grade"] = json!({"from": "C2", "to": "C1", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    let re_grade = report.re_grade.expect("re_grade section");
    assert_eq!(re_grade.from, "C2");
    assert_eq!(re_grade.to, "C1");
    assert_eq!(re_grade.rule_version, "res1-rules-1");
    assert_eq!(re_grade.status, "ok");
}

#[test]
fn re_grade_upgrade_and_cross_chain_are_errors() {
    let mut value = claim();
    value["re_grade"] = json!({"from": "C1", "to": "C2", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_UPGRADE"));
    assert_eq!(report.re_grade.expect("re_grade section").status, "invalid");

    let mut value = claim();
    value["re_grade"] = json!({"from": "C2", "to": "D1", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_FAMILY"));

    // REJECT and UNSCORED are family-neutral; moving from REJECT to a C grade
    // would still be an upgrade in grade terms.
    let mut value = claim();
    value["re_grade"] = json!({"from": "REJECT", "to": "C2", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_UPGRADE"));
}

#[test]
fn re_grade_must_stay_on_the_claim_chain() {
    // A diagnostic claim cannot carry a C-chain re-grade.
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["re_grade"] = json!({"from": "C2", "to": "C1", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_FAMILY"));

    // An improvement claim cannot carry a D-chain re-grade either.
    let mut value = claim();
    value["re_grade"] = json!({"from": "D2", "to": "D1", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_FAMILY"));

    // A D-chain re-grade on a diagnostic claim is fine and still monotone.
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D2");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["re_grade"] = json!({"from": "D2", "to": "D1", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.re_grade.expect("re_grade section").status, "ok");

    // D-chain upgrades are rejected like C-chain upgrades.
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["re_grade"] = json!({"from": "D1", "to": "D2", "rule_version": "res1-rules-1"});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_UPGRADE"));
}

#[test]
fn re_assessment_requires_evidence() {
    let mut value = claim();
    value["re_assessment"] = json!({"trigger": "artifact changed", "evidence_refs": []});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REASSESSMENT_EVIDENCE"));

    let mut value = claim();
    value["re_assessment"] = json!({"trigger": "artifact changed", "evidence_refs": [""]});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REASSESSMENT_EVIDENCE"));

    let mut value = claim();
    value["re_assessment"] = json!({"trigger": "artifact changed", "evidence_refs": ["ev-1"]});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn re_grade_and_re_assessment_conflict() {
    let mut value = claim();
    value["re_grade"] = json!({"from": "C2", "to": "C1", "rule_version": "res1-rules-1"});
    value["re_assessment"] = json!({"trigger": "artifact changed", "evidence_refs": ["ev-1"]});
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_REGRADE_CONFLICT"));
    assert_eq!(report.re_grade.expect("re_grade section").status, "invalid");
}

#[test]
fn defeaters_are_summarized_without_changing_the_grade() {
    let mut value = claim();
    value["defeaters"] = json!([
        defeater("d-active", "/change/case_id", "active"),
        defeater("d-defeated", "/verifier/vq_status", "defeated"),
        defeater("d-unresolved", "/budget/usage_match", "unresolved"),
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(report.defeater_summary.total, 3);
    assert_eq!(report.defeater_summary.active, 1);
    assert_eq!(report.defeater_summary.defeated, 1);
    assert_eq!(report.defeater_summary.unresolved, 1);
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("structural_only=true")
                && caveat.contains("do not change effective_grade")),
        "defeater caveat must state structural-only and no grade effect: {:?}",
        report.caveats
    );
}

#[test]
fn defeater_bad_target_ref_is_an_error() {
    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "/change/missing", "active")]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));

    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "change/case_id", "active")]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_TARGET_REF"));

    // Array indices resolve against the normalized claim.
    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "/splits/0/role", "active")]);
    let report = check(&value);
    assert!(
        report.valid,
        "pointer into an array must resolve: {:?}",
        report.findings
    );

    // An unknown field is ignored by normalization, so it is not a target.
    let mut value = claim();
    value["future_field"] = json!("present in the raw JSON only");
    value["defeaters"] = json!([defeater("d-1", "/future_field", "active")]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));
}

#[test]
fn defeater_target_ref_pointer_syntax_is_separate_from_resolution() {
    // Invalid `~` escapes are syntax errors, not unresolved targets.
    for pointer in ["/change/~2case_id", "/change/case~", "/change/~"] {
        let mut value = claim();
        value["defeaters"] = json!([defeater("d-1", pointer, "active")]);
        let report = check(&value);
        assert!(!report.valid, "pointer {pointer}");
        assert!(
            has_error(&report, "E_DEFEATER_TARGET_REF"),
            "pointer {pointer}"
        );
        assert!(
            !has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"),
            "pointer {pointer} is a syntax error, not an unresolved target"
        );
    }

    // A valid escape produces a well-formed token that simply does not exist
    // here, so it is UNRESOLVED rather than a syntax error.
    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "/change/role~1x", "active")]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));
    assert!(!has_error(&report, "E_DEFEATER_TARGET_REF"));

    // A malformed array index is a syntax error, not an unresolved target.
    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "/splits/01/role", "active")]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_TARGET_REF"));
    assert!(!has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));
}

#[test]
fn defeater_kind_and_target_kind_must_agree() {
    for (kind, target_kind) in [
        ("rebut", "premise"),
        ("undercut", "conclusion"),
        ("undermine", "rule"),
    ] {
        let mut entry = defeater("d-1", "/change/case_id", "active");
        entry["kind"] = json!(kind);
        entry["target_kind"] = json!(target_kind);
        let mut value = claim();
        value["defeaters"] = json!([entry]);
        let report = check(&value);
        assert!(!report.valid, "kind={kind} target_kind={target_kind}");
        assert!(has_error(&report, "E_DEFEATER_KIND_TARGET"));
    }

    for (kind, target_kind) in [
        ("rebut", "conclusion"),
        ("undercut", "rule"),
        ("undermine", "premise"),
    ] {
        let mut entry = defeater("d-1", "/change/case_id", "active");
        entry["kind"] = json!(kind);
        entry["target_kind"] = json!(target_kind);
        let mut value = claim();
        value["defeaters"] = json!([entry]);
        let report = check(&value);
        assert!(
            report.valid,
            "kind={kind} target_kind={target_kind}: {:?}",
            report.findings
        );
    }
}

#[test]
fn duplicate_defeater_id_is_an_error() {
    let mut value = claim();
    value["defeaters"] = json!([
        defeater("d-same", "/change/case_id", "active"),
        defeater("d-same", "/verifier/vq_status", "defeated"),
    ]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DEFEATER_DUPLICATE_ID"));
}

#[test]
fn repeated_defeater_id_reports_the_first_occurrence() {
    let mut value = claim();
    value["defeaters"] = json!([
        defeater("d-same", "/change/case_id", "active"),
        defeater("d-same", "/verifier/vq_status", "defeated"),
        defeater("d-same", "/budget/usage_match", "unresolved"),
    ]);
    let report = check(&value);
    let duplicates: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|finding| finding.code == "E_DEFEATER_DUPLICATE_ID")
        .collect();
    assert_eq!(duplicates.len(), 2, "two repeated ids");
    assert_eq!(duplicates[0].path, "/defeaters/1/defeater_id");
    assert_eq!(duplicates[1].path, "/defeaters/2/defeater_id");
    for finding in duplicates {
        assert!(
            finding.message.contains("/defeaters/0"),
            "must point back to the first occurrence: {}",
            finding.message
        );
    }
}

#[test]
fn unknown_fields_are_ignored_in_the_digest() {
    let base = check(&claim());
    assert_eq!(base.request_digest.len(), 64);
    assert!(
        base.request_digest
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
    );

    let mut decorated = claim();
    decorated["future_field"] = json!({"nested": [1, 2, 3]});
    decorated["change"]["future_change_field"] = json!(true);
    decorated["budget"]["future_budget_field"] = json!("ignored");
    decorated["splits"][0]["future_split_field"] = json!(42);
    let decorated = check(&decorated);
    assert_eq!(base.request_digest, decorated.request_digest);

    // Two inputs that differ only in unknown fields share a digest and also
    // agree on validity: a target_ref into an unknown field is unresolved in
    // both, because pointers resolve against the same normalized view.
    let mut left = claim();
    left["future_field"] = json!("left");
    left["defeaters"] = json!([defeater("d-1", "/future_field", "active")]);
    let mut right = claim();
    right["future_field"] = json!("right");
    right["defeaters"] = json!([defeater("d-1", "/future_field", "active")]);
    let left = check(&left);
    let right = check(&right);
    assert_eq!(left.request_digest, right.request_digest);
    assert_eq!(left.valid, right.valid);
    assert!(has_error(&left, "E_DEFEATER_TARGET_UNRESOLVED"));

    let mut semantic = claim();
    semantic["declared_grade"] = json!("C3");
    semantic["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    assert_ne!(base.request_digest, check(&semantic).request_digest);
}

#[test]
fn null_execution_role_matches_absent_for_the_digest() {
    let base = check(&claim());
    let mut with_null = claim();
    with_null["splits"][1]["execution_role"] = Value::Null;
    assert_eq!(
        base.request_digest,
        check(&with_null).request_digest,
        "a null execution_role must hash the same as an absent one"
    );

    let mut with_role = claim();
    with_role["splits"][1]["execution_role"] = json!("anchor");
    assert_ne!(base.request_digest, check(&with_role).request_digest);

    // An absent defeater list and an empty one are semantically equal.
    let mut empty_defeaters = claim();
    empty_defeaters["defeaters"] = json!([]);
    assert_eq!(base.request_digest, check(&empty_defeaters).request_digest);
}

#[test]
fn type_enum_and_empty_field_errors_are_typed_errors() {
    // Missing required fields and wrong types/enums are typed errors (exit 1),
    // not findings: the claim cannot be normalized into a report.
    let mut value = claim();
    value["profile"] = json!("huge");
    let error = check_error(&value);
    assert!(error.contains("/profile"), "unexpected error: {error}");

    let mut value = claim();
    value["budget"]["design_match"] = json!("yes");
    let error = check_error(&value);
    assert!(
        error.contains("/budget/design_match"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["change"]["diff_scope"] = json!([]);
    let error = check_error(&value);
    assert!(
        error.contains("/change/diff_scope"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["change"]["impact_radius"] = json!("R4");
    let error = check_error(&value);
    assert!(
        error.contains("/change/impact_radius"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value
        .as_object_mut()
        .expect("claim object")
        .remove("verifier");
    let error = check_error(&value);
    assert!(error.contains("/verifier"), "unexpected error: {error}");

    // A declared candidate digest equal to the baseline is a finding because
    // the envelope is complete but mechanically inconsistent.
    let mut value = claim();
    let baseline = value["change"]["baseline_digest"].clone();
    value["change"]["candidate_digest"] = baseline;
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_CANDIDATE_DIGEST_SAME"));
}

#[test]
fn diagnostic_ignores_c_chain_caps() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["profile"] = json!("lite");
    value["evidence_level"] = json!("mechanism_demo");
    value["budget"] = json!({"design_match": true, "usage_match": "known"});
    value["verifier"] = json!({"vq_status": "UNMEASURED", "same_source": true, "vi_level": "VI0"});
    // The D path needs anchor regression evidence; the C split-role and
    // digest-overlap checks still do not apply.
    value["splits"] = json!([
        split("anchor", "digest-anchor"),
        split("gate", "digest-anchor"),
    ]);
    value["change"]["recursion_degree"] = json!("d0");
    value["change"]["external_anchor"] = json!(false);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "D1");
    assert!(
        report.caps.is_empty(),
        "no C-chain cap may be applied to a diagnostic claim: {:?}",
        report.caps
    );
    assert!(has_warning(&report, "W_DIAGNOSTIC_PROFILE_UNCAPPED"));
    assert!(has_warning(&report, "W_DIAGNOSTIC_CAPS_NOT_MODELED"));
    assert!(
        report.findings.iter().any(|finding| {
            finding.code == "W_DIAGNOSTIC_CAPS_NOT_MODELED"
                && finding.message.contains("budget/anchor gates")
        }),
        "the warning must name the modeled D-path gates: {:?}",
        report.findings
    );
}

#[test]
fn diagnostic_missing_anchor_caps_d0_floor() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "D0");
    assert_eq!(cap(&report, "splits.anchor"), Some("D0"));

    // D0 itself needs no anchor.
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D0");
    value["splits"] = json!([]);
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "D0");
    assert_eq!(cap(&report, "splits.anchor"), None);
}

#[test]
fn diagnostic_design_mismatch_caps_unscored() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["budget"] = json!({"design_match": false, "usage_match": "known"});
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "UNSCORED");
    assert_eq!(cap(&report, "budget.design_match"), Some("UNSCORED"));
}

#[test]
fn diagnostic_d1_is_not_the_d_path() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DIAGNOSTIC_D1"));
}

#[test]
fn diagnostic_family_neutral_caps_still_apply() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["profile"] = json!("lite");
    value["budget"] = json!({"design_match": false, "usage_match": "unknown"});
    value["verifier"] = json!({"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI2a"});
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "UNSCORED");
    assert_eq!(cap(&report, "budget.usage_match"), Some("UNSCORED"));
    assert_eq!(cap(&report, "budget.design_match"), Some("UNSCORED"));

    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D2");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["change"]["recursion_degree"] = json!("d2");
    value["change"]["impact_radius"] = json!("R3");
    let report = check(&value);
    assert!(report.valid);
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "change.recursion_degree"), Some("REJECT"));
}

#[test]
fn cli_valid_claim_exits_0_with_json_shape() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "claim.json", &claim());
    let path = path.to_str().expect("utf-8 path");
    let first = run(&["--res1-check", path, "--json"]);
    let second = run(&["--res1-check", path, "--json"]);
    assert_eq!(exit_code(&first), 0);
    assert_eq!(first.stdout, second.stdout, "output must be deterministic");

    let value = json_stdout(&first);
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("top-level object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "caps",
            "caveats",
            "claim_family",
            "declared_grade",
            "defeater_summary",
            "effective_grade",
            "findings",
            "profile",
            "request_digest",
            "schema_version",
            "source",
            "valid",
        ]
    );
    assert_eq!(value["schema_version"], "res1-check-1");
    assert_eq!(value["valid"], true);
    assert_eq!(value["claim_family"], "improvement");
    assert_eq!(value["profile"], "full");
    assert_eq!(value["declared_grade"], "C2");
    assert_eq!(value["effective_grade"], "C2");
    assert!(value["re_grade"].is_null(), "absent re_grade is omitted");
    assert!(value["findings"].as_array().expect("findings").is_empty());
    assert_eq!(value["defeater_summary"]["total"], 0);
}

#[test]
fn cli_invalid_claim_exits_1_and_reports_valid_false() {
    let dir = TempDir::new().expect("temp dir");
    let mut value = claim();
    value["measured_at"] = json!("2026-02-30");
    let path = write_claim(&dir, "claim.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], false);
    assert!(
        value["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_DATE_FORMAT")
    );

    let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
}

#[test]
fn cli_missing_file_bad_json_and_unknown_schema_exit_1() {
    let dir = TempDir::new().expect("temp dir");
    let missing = dir.path().join("missing.json");
    let output = run(&["--res1-check", missing.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);

    let bad = dir.path().join("bad.json");
    fs::write(&bad, b"{not json").expect("write bad json");
    let output = run(&["--res1-check", bad.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);

    let mut value = claim();
    value["schema_version"] = json!("res1-claim-9");
    let path = write_claim(&dir, "claim.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unsupported claim schema"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn cli_missing_value_exits_2() {
    let output = run(&["--res1-check"]);
    assert_eq!(exit_code(&output), 2);
}

#[test]
fn cli_conflicts_exit_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "claim.json", &claim());
    let path = path.to_str().expect("utf-8 path");
    for args in [
        vec!["--res1-check", path, "--stats", path],
        vec!["--res1-check", path, "--out", "/tmp/orsi-check-out.json"],
        vec![
            "--res1-check",
            path,
            "--ledger",
            "/tmp/orsi-check-ledger.jsonl",
        ],
        vec!["--res1-check", path, "--res1-plan", path],
        vec!["--res1-check", path, "--json", "--run-all"],
    ] {
        let output = run(&args);
        assert_eq!(exit_code(&output), 2, "args: {args:?}");
    }
}

#[test]
fn cli_extra_positional_argument_exits_2() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "claim.json", &claim());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["--res1-check", path, "extra.json"]);
    assert_eq!(exit_code(&output), 2);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unexpected positional argument"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn cli_human_output_mentions_check_summary() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "claim.json", &claim());
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    for needle in [
        "RES-1 check:",
        "valid:",
        "declared_grade:",
        "effective_grade:",
        "caps:",
        "findings:",
        "mechanical check only",
    ] {
        assert!(stdout.contains(needle), "missing {needle:?} in:\n{stdout}");
    }
}

#[test]
fn cli_does_not_write_files() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "claim.json", &claim());
    let before: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let after: Vec<_> = fs::read_dir(dir.path())
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    assert_eq!(before, after);
}

#[test]
fn findings_carry_stable_codes_and_paths() {
    let mut bad_defeater = defeater("d-1", "/nope", "active");
    bad_defeater["kind"] = json!("maybe");
    let mut value = claim();
    value["defeaters"] = json!([bad_defeater]);
    let report = check(&value);
    let Finding {
        code,
        severity,
        path,
        ..
    } = report
        .findings
        .iter()
        .find(|finding| finding.code == "E_DEFEATER_ENUM")
        .expect("enum finding");
    assert_eq!(code, "E_DEFEATER_ENUM");
    assert_eq!(severity, "error");
    assert_eq!(path, "/defeaters/0/kind");
    assert!(report.findings.iter().any(|finding| {
        finding.code == "E_DEFEATER_TARGET_UNRESOLVED" && finding.path == "/defeaters/0/target_ref"
    }));
    for finding in &report.findings {
        let prefix = if finding.severity == "error" {
            "E_"
        } else {
            "W_"
        };
        assert!(
            finding.code.starts_with(prefix),
            "{} finding has code {}",
            finding.severity,
            finding.code
        );
    }
}
