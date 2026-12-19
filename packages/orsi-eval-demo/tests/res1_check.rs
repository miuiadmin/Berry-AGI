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

/// Write raw JSON text directly, so tests can inject duplicate object keys
/// that `serde_json::to_vec_pretty` would never emit.
fn write_raw(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, text).expect("write raw claim");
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

/// Message of a typed `CheckError::InvalidClaim`. Asserting the variant keeps
/// a missing parse check from passing as a different typed error.
fn invalid_claim_message(value: &Value) -> String {
    match res1_check::check_value("<test>", value) {
        Err(res1_check::CheckError::InvalidClaim { message, .. }) => message,
        other => panic!("expected CheckError::InvalidClaim, got {other:?}"),
    }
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

/// Every `(dimension, cap)` pair in the report, sorted by dimension.
/// Combination tests compare this complete set instead of `cap()`'s first
/// match, so a missing or an extra dimension cannot pass unnoticed.
fn cap_pairs(report: &CheckReport) -> Vec<(&str, &str)> {
    let mut pairs = report
        .caps
        .iter()
        .map(|cap| (cap.dimension.as_str(), cap.cap.as_str()))
        .collect::<Vec<_>>();
    pairs.sort_unstable();
    pairs
}

/// Every `(severity, code, path)` triple in report order. Combination tests
/// pin the exact finding sequence so neither an extra nor a reordered finding
/// passes.
fn finding_triples(report: &CheckReport) -> Vec<(&str, &str, &str)> {
    report
        .findings
        .iter()
        .map(|finding| {
            (
                finding.severity.as_str(),
                finding.code.as_str(),
                finding.path.as_str(),
            )
        })
        .collect()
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
    let report = check(&anchor_claim());
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "profile"), Some("C3"));
    assert_eq!(cap(&report, "splits.roles"), None);
    assert_eq!(cap(&report, "splits.overlap.gate_anchor"), None);
    assert_eq!(cap(&report, "splits.overlap.transfer"), None);
    assert_eq!(cap(&report, "anchor.not_modeled"), None);
}

#[test]
fn valid_c3_claim_with_gate_anchor_and_transfer() {
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    // C3 needs VI3-level independence; VI2a caps at C2.
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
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
    let mut value = anchor_claim();
    value["profile"] = json!("external");
    value["declared_grade"] = json!("C3");
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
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
    assert_eq!(
        cap(&report, "anchor.not_modeled"),
        None,
        "C4 is closed by E_C4_NOT_OPEN and must not receive the not-modeled cap"
    );
    let warning = report
        .findings
        .iter()
        .find(|finding| finding.code == "W_ANCHOR_NOT_MODELED")
        .expect("C4 still records the not-modeled warning");
    assert!(
        warning.message.contains("C4 stays closed"),
        "the C4 warning must name the closed grade: {}",
        warning.message
    );
    assert!(
        warning.message.contains("this cap is not applied"),
        "the C4 warning must say the not-modeled cap is not applied: {}",
        warning.message
    );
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
fn lite_declared_c2_caps_profile_and_anchor_not_modeled() {
    // The lite profile and the missing top-level anchor are independent C1
    // caps: neither may mask the other. VI4 isolates the two dimensions from
    // the unrelated VI2a C2 cap.
    let mut value = claim();
    value["profile"] = json!("lite");
    value["verifier"]["vi_level"] = json!("VI4");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.declared_grade, "C2");
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(
        cap_pairs(&report),
        vec![("anchor.not_modeled", "C1"), ("profile", "C1")]
    );
    assert_eq!(
        finding_triples(&report),
        vec![("warning", "W_ANCHOR_NOT_MODELED", "/anchor")]
    );
    assert!(report.anchor.is_none(), "no anchor object is modeled");

    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "lite-c2.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    assert_eq!(json_stdout(&output)["effective_grade"], "C1");
}

#[test]
fn full_c3_missing_transfer_is_capped_c2() {
    let mut value = anchor_claim();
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
    let mut value = anchor_claim();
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
    // literal split role. The modeled anchor split keeps the S2 evidence
    // complete so the grade stays C2.
    for role in ["sealed", "confirmation"] {
        let mut value = anchor_claim();
        let mut anchor = modeled_anchor_split();
        anchor["role"] = json!(role);
        anchor["execution_role"] = json!("anchor");
        value["splits"] = json!([split("gate", "digest-gate"), anchor]);
        let report = check(&value);
        assert!(
            report.valid,
            "role={role}: unexpected findings: {:?}",
            report.findings
        );
        assert_eq!(report.effective_grade, "C2", "role={role}");
        assert_eq!(cap(&report, "splits.roles"), None, "role={role}");
    }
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
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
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
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
        split("transfer", "digest-transfer"),
    ]);
    value["verifier"]["vi_level"] = json!("VI2a");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C2"));

    // VI3 supports C3.
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
        split("transfer", "digest-transfer"),
    ]);
    value["verifier"]["vi_level"] = json!("VI3");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C3");
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C3"));

    // VI4 imposes no lower cap.
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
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
    let mut value = anchor_claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    value["change"]["approval_grant"] = approval_grant();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "change.recursion_degree"), None);
    assert_eq!(
        cap(&report, "change.approval_grant"),
        None,
        "a complete grant must not add a REJECT cap"
    );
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
    assert_eq!(cap(&report, "change.approval_grant"), Some("REJECT"));
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(report.declared_grade, "C2");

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
fn d1_approval_mode_must_be_one_shot() {
    // A structurally complete grant that is not one-shot cannot satisfy d1.
    for mode in ["allow_session", "policy_amendment", "standing_policy"] {
        let mut grant = approval_grant();
        grant["approval_mode"] = json!(mode);
        let mut value = claim();
        value["change"]["recursion_degree"] = json!("d1");
        value["change"]["impact_radius"] = json!("R2");
        value["change"]["external_anchor"] = json!(true);
        value["change"]["approval_grant"] = grant;
        let report = check(&value);
        assert!(!report.valid, "approval_mode={mode} must not satisfy d1");
        assert!(
            has_error(&report, "E_D1_APPROVAL_MODE"),
            "findings: {:?}",
            report.findings
        );
        assert_eq!(cap(&report, "change.approval_grant"), Some("REJECT"));
        assert_eq!(report.effective_grade, "REJECT");
    }

    // An absent mode and an explicit one_shot both satisfy the d1 track.
    for mode in [None, Some("one_shot")] {
        let mut grant = approval_grant();
        if let Some(mode) = mode {
            grant["approval_mode"] = json!(mode);
        }
        let mut value = anchor_claim();
        value["change"]["recursion_degree"] = json!("d1");
        value["change"]["impact_radius"] = json!("R2");
        value["change"]["external_anchor"] = json!(true);
        value["change"]["approval_grant"] = grant;
        let report = check(&value);
        assert!(
            report.valid,
            "mode={mode:?} must satisfy d1: {:?}",
            report.findings
        );
        assert_eq!(report.effective_grade, "C2");
        assert_eq!(cap(&report, "change.approval_grant"), None);
    }

    // A non-string approval_mode is a typed input error.
    let mut grant = approval_grant();
    grant["approval_mode"] = json!(true);
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    value["change"]["approval_grant"] = grant;
    let error = check_error(&value);
    assert!(
        error.contains("/change/approval_grant/approval_mode"),
        "unexpected error: {error}"
    );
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
    let mut value = anchor_claim();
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
fn blank_claim_id_is_a_typed_error() {
    // Whitespace-only is a typed input error, not an empty-string finding:
    // the identity cannot enter a report. The pointer names the field and the
    // message says why whitespace does not count.
    let mut value = claim();
    value["claim_id"] = json!("   ");
    let message = invalid_claim_message(&value);
    assert!(
        message.contains("/claim_id"),
        "unexpected message: {message}"
    );
    assert!(
        message.contains("non-whitespace character"),
        "unexpected message: {message}"
    );

    // U+FEFF (ZWNBSP) is ECMA-262 `\s`, so the schema's `\S` rejects it even
    // though Rust `str::trim` treats it as content; the checker mirrors the
    // schema set.
    let mut zwnbsp = claim();
    zwnbsp["claim_id"] = json!("\u{feff}");
    let message = invalid_claim_message(&zwnbsp);
    assert!(
        message.contains("/claim_id"),
        "unexpected message: {message}"
    );
    assert!(
        message.contains("non-whitespace character"),
        "unexpected message: {message}"
    );

    // U+0085 (NEL) is Unicode White_Space but not ECMA-262 `\s`; the schema
    // accepts it, so the checker accepts it too.
    let mut nel = claim();
    nel["claim_id"] = json!("\u{0085}");
    let report = check(&nel);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn blank_case_id_is_a_typed_error() {
    let mut value = claim();
    value["change"]["case_id"] = json!("\t ");
    let message = invalid_claim_message(&value);
    assert!(
        message.contains("/change/case_id"),
        "unexpected message: {message}"
    );
    assert!(
        message.contains("non-whitespace character"),
        "unexpected message: {message}"
    );

    let mut zwnbsp = claim();
    zwnbsp["change"]["case_id"] = json!("\u{feff}");
    let message = invalid_claim_message(&zwnbsp);
    assert!(
        message.contains("/change/case_id"),
        "unexpected message: {message}"
    );
    assert!(
        message.contains("non-whitespace character"),
        "unexpected message: {message}"
    );
}

#[test]
fn blank_split_id_is_a_typed_error() {
    // `split_id` is an identity field in the active schema (`minLength: 1` +
    // `pattern: "\\S"`), so a whitespace-only value is a typed parse error: it
    // cannot enter a report or a digest. The 16 rejected characters are the
    // ECMA-262 `\s` representatives used by the post-implementation audit; the
    // list is written out by hand because Rust `char::is_whitespace`
    // disagrees with the schema on U+FEFF and U+0085.
    let rejected = [
        ("TAB", '\u{0009}'),
        ("LF", '\u{000A}'),
        ("VT", '\u{000B}'),
        ("FF", '\u{000C}'),
        ("CR", '\u{000D}'),
        ("SP", '\u{0020}'),
        ("NBSP", '\u{00A0}'),
        ("OGHAM SPACE MARK", '\u{1680}'),
        ("EN QUAD", '\u{2000}'),
        ("HAIR SPACE", '\u{200A}'),
        ("LS", '\u{2028}'),
        ("PS", '\u{2029}'),
        ("NNBSP", '\u{202F}'),
        ("MMSP", '\u{205F}'),
        ("IDEOGRAPHIC SPACE", '\u{3000}'),
        ("ZWNBSP", '\u{FEFF}'),
    ];
    for (name, whitespace) in rejected {
        let mut value = claim();
        value["splits"][0]["split_id"] = json!(whitespace.to_string());
        let message = invalid_claim_message(&value);
        assert!(
            message.contains("/splits/0/split_id"),
            "{name}: unexpected message: {message}"
        );
        assert!(
            message.contains("non-whitespace character"),
            "{name}: unexpected message: {message}"
        );
    }

    // Non-ECMA whitespace is content for the schema's `\S`, so these single
    // characters are legal IDs and the claim stays valid.
    let accepted = [
        ("NEL", '\u{0085}'),
        ("ZWSP", '\u{200B}'),
        ("WJ", '\u{2060}'),
        ("ZWNJ", '\u{200C}'),
        ("ZWJ", '\u{200D}'),
        ("LRI", '\u{2066}'),
    ];
    for (name, non_whitespace) in accepted {
        let mut value = claim();
        value["splits"][0]["split_id"] = json!(non_whitespace.to_string());
        let report = check(&value);
        assert!(
            report.valid,
            "{name}: unexpected findings: {:?}",
            report.findings
        );
    }

    // Two visually blank anchor splits used to coexist; now the first blank ID
    // already fails the assertion, so the duplicate check never runs.
    let mut pair = claim();
    pair["splits"][0]["split_id"] = json!(" ");
    pair["splits"][1]["split_id"] = json!("\t");
    let message = invalid_claim_message(&pair);
    assert!(
        message.contains("/splits/0/split_id"),
        "unexpected message: {message}"
    );

    // Surrounding spaces are legal and never trimmed: the spaced split_id
    // keeps its own digest.
    let mut spaced = claim();
    spaced["splits"][0]["split_id"] = json!(" gate-1 ");
    let spaced_report = check(&spaced);
    assert!(
        spaced_report.valid,
        "unexpected findings: {:?}",
        spaced_report.findings
    );

    let mut trimmed = spaced.clone();
    trimmed["splits"][0]["split_id"] = json!("gate-1");
    let trimmed_report = check(&trimmed);
    assert_ne!(
        spaced_report.request_digest, trimmed_report.request_digest,
        "surrounding whitespace must not be trimmed out of the digest"
    );

    // A typed error happens before a report exists: the CLI exits 1, stdout
    // stays empty, and stderr carries the pointer.
    let dir = TempDir::new().expect("temp dir");
    let mut blank = claim();
    blank["splits"][0]["split_id"] = json!(" ");
    let path = write_claim(&dir, "blank-split-id.json", &blank);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert!(
        output.stdout.is_empty(),
        "a typed pre-report error must not write a report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("/splits/0/split_id"),
        "stderr must carry the JSON Pointer: {stderr}"
    );
}

#[test]
fn ids_with_surrounding_whitespace_are_valid() {
    // Surrounding spaces are legal: the value contains a non-whitespace
    // character and is stored verbatim. The spaced and trimmed claims must
    // therefore keep different digests, proving no trimming on parse.
    let mut spaced = claim();
    spaced["claim_id"] = json!(" claim-001 ");
    spaced["change"]["case_id"] = json!(" case-001 ");
    let spaced_report = check(&spaced);
    assert!(
        spaced_report.valid,
        "unexpected findings: {:?}",
        spaced_report.findings
    );
    assert!(
        spaced_report
            .findings
            .iter()
            .all(|finding| finding.severity != "error"),
        "only warnings are allowed: {:?}",
        spaced_report.findings
    );
    assert_eq!(cap(&spaced_report, "anchor.not_modeled"), Some("C1"));

    let mut trimmed = spaced.clone();
    trimmed["claim_id"] = json!("claim-001");
    trimmed["change"]["case_id"] = json!("case-001");
    let trimmed_report = check(&trimmed);
    assert_ne!(
        spaced_report.request_digest, trimmed_report.request_digest,
        "surrounding whitespace must not be trimmed out of the digest"
    );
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
    // The d1 ApprovalGrant rule lives in the improvement branch only, so a
    // diagnostic d1 claim gets the structural error and no REJECT cap.
    assert_eq!(report.effective_grade, "D1");
    assert_eq!(cap(&report, "change.approval_grant"), None);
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
            "lineage",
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
    assert_eq!(value["effective_grade"], "C1");
    assert!(value["re_grade"].is_null(), "absent re_grade is omitted");
    assert!(
        value["anchor"].is_null(),
        "absent anchor is omitted from the JSON report"
    );
    let findings = value["findings"].as_array().expect("findings");
    assert_eq!(
        findings.len(),
        1,
        "a C2 claim without an anchor object has exactly the opt-in warning: {findings:?}"
    );
    assert_eq!(findings[0]["code"], "W_ANCHOR_NOT_MODELED");
    assert_eq!(findings[0]["severity"], "warning");
    let caps = value["caps"].as_array().expect("caps");
    assert!(
        caps.iter()
            .any(|cap| cap["dimension"] == "anchor.not_modeled" && cap["cap"] == "C1"),
        "a C2 claim without an anchor object must carry the anchor.not_modeled C1 cap: {caps:?}"
    );
    assert_eq!(value["defeater_summary"]["total"], 0);

    // A modeled anchor claim keeps reaching C2 through the CLI and reports the
    // anchor section.
    let anchor_path = write_claim(&dir, "anchor.json", &anchor_claim());
    let anchor_output = run(&[
        "--res1-check",
        anchor_path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&anchor_output), 0);
    let anchor_value = json_stdout(&anchor_output);
    assert_eq!(anchor_value["effective_grade"], "C2");
    assert_eq!(anchor_value["anchor"]["count"], 10);
    assert!(
        !anchor_value["caps"]
            .as_array()
            .expect("caps")
            .iter()
            .any(|cap| cap["dimension"] == "anchor.not_modeled"),
        "a modeled anchor claim must not carry anchor.not_modeled: {anchor_value}"
    );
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
fn identity_typed_errors_exit_1_without_a_report() {
    let dir = TempDir::new().expect("temp dir");

    let mut bad_verifier_id = claim();
    bad_verifier_id["verifier"]["verifier_id"] = json!({});

    let mut bad_approval_mode_key = claim();
    let mut grant = approval_grant();
    grant["approvalMode"] = json!("allow_session");
    bad_approval_mode_key["change"]["approval_grant"] = grant;
    // On d1 the typo previously fell back to the one_shot default and made
    // the claim valid; the closed approval_grant object must reject it before
    // the d1 rule runs.
    bad_approval_mode_key["change"]["recursion_degree"] = json!("d1");
    bad_approval_mode_key["change"]["impact_radius"] = json!("R2");
    bad_approval_mode_key["change"]["external_anchor"] = json!(true);

    for (name, value, pointer) in [
        ("verifier-id.json", bad_verifier_id, "/verifier/verifier_id"),
        (
            "approval-mode-key.json",
            bad_approval_mode_key,
            "/change/approval_grant/approvalMode",
        ),
    ] {
        let path = write_claim(&dir, name, &value);
        let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a typed pre-report error must not write a res1-check-1 report: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(pointer),
            "stderr must carry the JSON Pointer {pointer}: {stderr}"
        );
    }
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

fn with_generation(value: &mut Value, generation: i64, parent: Option<&str>) {
    value["change"]["generation"] = json!(generation);
    if let Some(parent) = parent {
        value["change"]["parent_claim_id"] = json!(parent);
    }
}

#[test]
fn generation_zero_without_parent_is_valid() {
    // A root claim omits both lineage fields; the report still carries a
    // lineage object with generation 0.
    let base = check(&claim());
    assert!(base.valid, "unexpected findings: {:?}", base.findings);
    assert_eq!(base.lineage.generation, 0);
    assert_eq!(base.lineage.parent_claim_id, None);
    assert!(!base.lineage.parent_resolved);
    assert!(base.lineage.anchor_selection_checked);

    // An explicit generation=0 is the same as the default, including the
    // digest.
    let mut value = claim();
    value["change"]["generation"] = json!(0);
    let explicit_zero = check(&value);
    assert!(
        explicit_zero.valid,
        "unexpected findings: {:?}",
        explicit_zero.findings
    );
    assert_eq!(explicit_zero.lineage.generation, 0);
    assert_eq!(base.request_digest, explicit_zero.request_digest);

    // Null generation and null parent are also the same as absent.
    let mut nulls = claim();
    nulls["change"]["generation"] = Value::Null;
    nulls["change"]["parent_claim_id"] = Value::Null;
    let nulls = check(&nulls);
    assert!(nulls.valid, "unexpected findings: {:?}", nulls.findings);
    assert_eq!(base.request_digest, nulls.request_digest);
}

#[test]
fn generation_one_with_parent_is_valid() {
    let mut value = anchor_claim();
    with_generation(&mut value, 1, Some("claim-000"));
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.lineage.generation, 1);
    assert_eq!(report.lineage.parent_claim_id.as_deref(), Some("claim-000"));
    assert!(!report.lineage.parent_resolved);
    assert!(report.lineage.anchor_selection_checked);
    // Lineage does not change the grade.
    assert_eq!(report.declared_grade, "C2");
    assert_eq!(report.effective_grade, "C2");

    // U+0085 (NEL) is Unicode White_Space but not ECMA-262 `\s`, so it is a
    // legal parent_claim_id: the lineage check accepts it and the report
    // echoes it verbatim.
    let mut nel = anchor_claim();
    with_generation(&mut nel, 1, Some("\u{0085}"));
    let report = check(&nel);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_error(&report, "E_LINEAGE_PARENT"));
    assert_eq!(report.lineage.parent_claim_id.as_deref(), Some("\u{0085}"));
    assert!(!report.lineage.parent_resolved);
}

#[test]
fn generation_positive_missing_parent_is_error() {
    let mut value = claim();
    value["change"]["generation"] = json!(1);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_PARENT"));
    assert_eq!(
        report
            .findings
            .iter()
            .find(|finding| finding.code == "E_LINEAGE_PARENT")
            .expect("lineage finding")
            .path,
        "/change/parent_claim_id"
    );
    assert_eq!(report.lineage.generation, 1);
    assert_eq!(report.lineage.parent_claim_id, None);
}

#[test]
fn generation_positive_empty_parent_is_error() {
    let mut value = claim();
    with_generation(&mut value, 2, Some(""));
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_PARENT"));
}

#[test]
fn generation_positive_blank_parent_is_error() {
    let mut value = claim();
    with_generation(&mut value, 2, Some("   "));
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_PARENT"));

    // The same ECMA-262 `\S` reading applies to parent_claim_id: U+FEFF is
    // whitespace for the schema even though Rust `str::trim` treats it as
    // content.
    let mut zwnbsp = claim();
    with_generation(&mut zwnbsp, 2, Some("\u{feff}"));
    let report = check(&zwnbsp);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_PARENT"));
}

#[test]
fn parent_claim_id_whitespace_matrix() {
    // The lineage check shares the ECMA-262 `\s` reading with the schema's
    // `\S` pattern (via `is_blank_identity`), but `parent_claim_id` is not
    // rejected at parse time: a blank value yields an `E_LINEAGE_PARENT`
    // finding. This matrix walks the same 16 ECMA-262 representatives as
    // `blank_split_id_is_a_typed_error`, one character at a time, so a drift
    // in either list is visible per character.
    let rejected = [
        ("TAB", '\u{0009}'),
        ("LF", '\u{000A}'),
        ("VT", '\u{000B}'),
        ("FF", '\u{000C}'),
        ("CR", '\u{000D}'),
        ("SP", '\u{0020}'),
        ("NBSP", '\u{00A0}'),
        ("OGHAM SPACE MARK", '\u{1680}'),
        ("EN QUAD", '\u{2000}'),
        ("HAIR SPACE", '\u{200A}'),
        ("LS", '\u{2028}'),
        ("PS", '\u{2029}'),
        ("NNBSP", '\u{202F}'),
        ("MMSP", '\u{205F}'),
        ("IDEOGRAPHIC SPACE", '\u{3000}'),
        ("ZWNBSP", '\u{FEFF}'),
    ];
    for (name, whitespace) in rejected {
        let parent = whitespace.to_string();
        let mut value = claim();
        with_generation(&mut value, 1, Some(&parent));
        let report = check(&value);
        assert!(
            !report.valid,
            "{name}: a whitespace-only parent_claim_id must be invalid"
        );
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.code == "E_LINEAGE_PARENT")
            .unwrap_or_else(|| panic!("{name}: missing E_LINEAGE_PARENT: {:?}", report.findings));
        assert_eq!(
            finding.path, "/change/parent_claim_id",
            "{name}: unexpected finding path"
        );
        assert_eq!(
            report.lineage.parent_claim_id.as_deref(),
            Some(parent.as_str()),
            "{name}: the rejected parent must still be echoed verbatim"
        );
    }

    // Non-ECMA whitespace is content for the schema's `\S`, so a single such
    // character is a legal parent_claim_id: the claim stays valid and the
    // lineage report echoes it unchanged.
    let accepted = [
        ("NEL", '\u{0085}'),
        ("ZWSP", '\u{200B}'),
        ("WJ", '\u{2060}'),
        ("ZWNJ", '\u{200C}'),
        ("ZWJ", '\u{200D}'),
        ("LRI", '\u{2066}'),
    ];
    for (name, non_whitespace) in accepted {
        let parent = non_whitespace.to_string();
        let mut value = claim();
        with_generation(&mut value, 1, Some(&parent));
        let report = check(&value);
        assert!(
            report.valid,
            "{name}: a non-ECMA-whitespace parent is legal: {:?}",
            report.findings
        );
        assert!(
            !has_error(&report, "E_LINEAGE_PARENT"),
            "{name}: no lineage error expected: {:?}",
            report.findings
        );
        assert_eq!(
            report.lineage.parent_claim_id.as_deref(),
            Some(parent.as_str()),
            "{name}: the accepted parent must be echoed verbatim"
        );
        assert!(!report.lineage.parent_resolved, "{name}");
    }

    // A U+200B-only parent on the anchor claim is explicitly accepted, keeps
    // the C2 grade and never resolves the parent.
    let mut zwsp_only = anchor_claim();
    with_generation(&mut zwsp_only, 1, Some("\u{200B}"));
    let report = check(&zwsp_only);
    assert!(
        report.valid,
        "U+200B-only parent on an anchor claim: {:?}",
        report.findings
    );
    assert!(!has_error(&report, "E_LINEAGE_PARENT"));
    assert_eq!(report.lineage.parent_claim_id.as_deref(), Some("\u{200B}"));
    assert!(!report.lineage.parent_resolved);
    assert_eq!(report.declared_grade, "C2");
    assert_eq!(report.effective_grade, "C2");
}

#[test]
fn generation_positive_parent_equal_to_claim_id_is_error() {
    let mut value = claim();
    let claim_id = value["claim_id"].as_str().expect("claim id").to_string();
    with_generation(&mut value, 1, Some(&claim_id));
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_PARENT"));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.code == "E_LINEAGE_PARENT"
                && finding.message.contains("cannot be its own parent")),
        "self-parent must be named: {:?}",
        report.findings
    );
}

#[test]
fn generation_zero_with_parent_is_error() {
    let mut value = claim();
    value["change"]["parent_claim_id"] = json!("claim-000");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_LINEAGE_ROOT_PARENT"));
    assert!(!has_error(&report, "E_LINEAGE_PARENT"));
    assert_eq!(report.lineage.generation, 0);
    assert_eq!(report.lineage.parent_claim_id.as_deref(), Some("claim-000"));
}

#[test]
fn anchor_selection_eligible_true_is_error() {
    let mut value = anchor_claim();
    // splits[1] is the literal role=anchor split.
    value["splits"][1]["selection_eligible"] = json!(true);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_SELECTABLE"));
    assert_eq!(
        report
            .findings
            .iter()
            .find(|finding| finding.code == "E_ANCHOR_SELECTABLE")
            .expect("anchor finding")
            .path,
        "/splits/1"
    );
    // Lineage/anchor rules never change the grade.
    assert_eq!(report.effective_grade, "C2");

    // A sealed split with execution_role=anchor is the same anchor shape.
    let mut value = anchor_claim();
    let mut anchor = modeled_anchor_split();
    anchor["role"] = json!("sealed");
    anchor["execution_role"] = json!("anchor");
    anchor["selection_eligible"] = json!(true);
    value["splits"] = json!([split("gate", "digest-gate"), anchor]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_SELECTABLE"));
    assert_eq!(report.effective_grade, "C2");
}

#[test]
fn anchor_feeds_mutation_feedback_true_is_error() {
    let mut value = anchor_claim();
    value["splits"][1]["feeds_mutation_feedback"] = json!(true);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_FEEDS_FEEDBACK"));
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(
        report
            .findings
            .iter()
            .find(|finding| finding.code == "E_ANCHOR_FEEDS_FEEDBACK")
            .expect("anchor finding")
            .path,
        "/splits/1"
    );

    // The execution-role anchor shape is checked the same way.
    let mut value = claim();
    value["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-sealed-1",
            "role": "sealed",
            "execution_role": "anchor",
            "task_set_digest": "digest-anchor",
            "feeds_mutation_feedback": true
        },
    ]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_FEEDS_FEEDBACK"));
}

#[test]
fn anchor_default_flags_are_valid_and_match_explicit_false_digest() {
    let base = check(&claim());

    let mut explicit = claim();
    explicit["splits"][1]["selection_eligible"] = json!(false);
    explicit["splits"][1]["feeds_mutation_feedback"] = json!(false);
    let explicit = check(&explicit);
    assert!(
        explicit.valid,
        "unexpected findings: {:?}",
        explicit.findings
    );
    assert_eq!(
        base.request_digest, explicit.request_digest,
        "an anchor's default flags must hash the same as explicit false"
    );

    // Null behaves like absent for both flags.
    let mut nulls = claim();
    nulls["splits"][1]["selection_eligible"] = Value::Null;
    nulls["splits"][1]["feeds_mutation_feedback"] = Value::Null;
    let nulls = check(&nulls);
    assert!(nulls.valid, "unexpected findings: {:?}", nulls.findings);
    assert_eq!(base.request_digest, nulls.request_digest);
}

#[test]
fn selection_eligible_defaults_to_true_only_on_train() {
    let base = check(&claim());

    // Gate is a held-out measurement split: absent and explicit false share
    // the digest and are valid.
    let mut false_gate = claim();
    false_gate["splits"][0]["selection_eligible"] = json!(false);
    let false_gate = check(&false_gate);
    assert!(
        false_gate.valid,
        "unexpected findings: {:?}",
        false_gate.findings
    );
    assert_eq!(base.request_digest, false_gate.request_digest);

    // An explicit true is not an error on a non-anchor split, but it is a
    // non-default value and therefore changes the digest.
    let mut true_gate = claim();
    true_gate["splits"][0]["selection_eligible"] = json!(true);
    let true_gate = check(&true_gate);
    assert!(
        true_gate.valid,
        "unexpected findings: {:?}",
        true_gate.findings
    );
    assert_ne!(base.request_digest, true_gate.request_digest);

    // Transfer, confirmation and sealed also default to non-selectable.
    let mut transfer = claim();
    transfer["declared_grade"] = json!("C3");
    transfer["verifier"]["vi_level"] = json!("VI3");
    transfer["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    let transfer_default = check(&transfer);
    assert!(
        transfer_default.valid,
        "unexpected findings: {:?}",
        transfer_default.findings
    );
    transfer["splits"][2]["selection_eligible"] = json!(false);
    let transfer_false = check(&transfer);
    assert_eq!(
        transfer_default.request_digest,
        transfer_false.request_digest
    );
    transfer["splits"][2]["selection_eligible"] = json!(true);
    let transfer_true = check(&transfer);
    assert!(
        transfer_true.valid,
        "explicit true on a non-anchor transfer is not an error: {:?}",
        transfer_true.findings
    );
    assert_ne!(
        transfer_default.request_digest,
        transfer_true.request_digest
    );

    let mut sealed = claim();
    sealed["splits"][1]["role"] = json!("sealed");
    let sealed_default = check(&sealed);
    sealed["splits"][1]["selection_eligible"] = json!(true);
    let sealed_true = check(&sealed);
    assert!(
        sealed_true.valid,
        "explicit true on a non-anchor sealed split is not an error: {:?}",
        sealed_true.findings
    );
    assert_ne!(sealed_default.request_digest, sealed_true.request_digest);

    // Only train defaults to selectable: absent and explicit true share a
    // digest, explicit false changes it.
    let mut train = claim();
    train["splits"]
        .as_array_mut()
        .expect("splits array")
        .push(split("train", "digest-train"));
    let train_default = check(&train);
    assert!(
        train_default.valid,
        "unexpected findings: {:?}",
        train_default.findings
    );
    train["splits"][2]["selection_eligible"] = json!(true);
    let train_true = check(&train);
    assert_eq!(train_default.request_digest, train_true.request_digest);
    train["splits"][2]["selection_eligible"] = json!(false);
    let train_false = check(&train);
    assert_ne!(train_default.request_digest, train_false.request_digest);

    // Non-anchor splits are not constrained on mutation feedback this round;
    // explicit true is a non-default value for the digest.
    let mut feedback = claim();
    feedback["splits"][0]["feeds_mutation_feedback"] = json!(true);
    let feedback = check(&feedback);
    assert!(
        feedback.valid,
        "non-anchor mutation feedback is not an error: {:?}",
        feedback.findings
    );
    assert_ne!(base.request_digest, feedback.request_digest);
}

#[test]
fn lineage_fields_change_the_request_digest_and_unknown_fields_do_not() {
    let base = check(&claim());

    let mut generation = claim();
    with_generation(&mut generation, 1, Some("claim-000"));
    assert_ne!(base.request_digest, check(&generation).request_digest);

    let mut other_parent = claim();
    with_generation(&mut other_parent, 1, Some("claim-999"));
    assert_ne!(
        check(&generation).request_digest,
        check(&other_parent).request_digest
    );

    let mut selection = claim();
    selection["splits"][0]["selection_eligible"] = json!(true);
    assert_ne!(base.request_digest, check(&selection).request_digest);

    let mut unknown = claim();
    unknown["future_field"] = json!("ignored");
    unknown["change"]["future_change_field"] = json!(true);
    unknown["splits"][1]["future_split_flag"] = json!(true);
    assert_eq!(base.request_digest, check(&unknown).request_digest);
}

#[test]
fn legacy_fixture_request_digest_is_stable() {
    // The base fixture uses none of the S5 fields. Its canonical form must
    // stay byte-for-byte identical to the pre-S5 normalization, so digests
    // recorded before lineage/anchor support remain comparable.
    assert_eq!(
        check(&claim()).request_digest,
        "0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8"
    );
}

#[test]
fn legacy_res1_check_1_report_deserializes_without_lineage() {
    let report = check(&claim());
    let mut value = serde_json::to_value(&report).expect("serialize report");
    value
        .as_object_mut()
        .expect("report object")
        .remove("lineage");
    let decoded: CheckReport = serde_json::from_value(value).expect("legacy report deserializes");
    assert_eq!(decoded.lineage.generation, 0);
    assert_eq!(decoded.lineage.parent_claim_id, None);
    assert!(!decoded.lineage.parent_resolved);
    assert!(!decoded.lineage.anchor_selection_checked);
}

#[test]
fn lineage_caveats_are_appended_after_the_existing_ones() {
    let report = check(&claim());
    assert_eq!(report.caveats.len(), 10);
    assert!(report.caveats[0].starts_with("mechanical_only"));
    assert!(report.caveats[6].starts_with("lineage_parent_not_resolved=true"));
    assert!(report.caveats[7].starts_with("anchor_selection_checked=true"));
    assert!(report.caveats[8].starts_with("anchor_checks_opt_in=true"));
    assert!(report.caveats[9].starts_with("anchor_thresholds_from_claim=true"));
    // The main cap-matrix caveat names the anchor dimensions by source and
    // ends with the judge.calibration boundary. The ten-caveat shape and the
    // index/order above are pinned so downstream caveat consumers cannot drift.
    let cap_caveat = &report.caveats[5];
    assert!(
        cap_caveat.starts_with("full RES-1 cap matrix not implemented"),
        "unexpected caveat: {cap_caveat}"
    );
    for needle in [
        "splits[].provenance_class",
        "anchor.underpowered",
        "anchor.synthetic",
        "anchor.upper_bound",
        "anchor.method",
        "contamination",
        "verification_budget",
        "contents never enter a finding, cap or digest",
    ] {
        assert!(
            cap_caveat.contains(needle),
            "caveats[5] must mention {needle}, got: {cap_caveat}"
        );
    }
    assert!(
        !cap_caveat.contains("contents are never read"),
        "the old judge.calibration wording must be gone: {cap_caveat}"
    );
    // N1 disclosure: deleting the top-level anchor object can wash a measured
    // E_ANCHOR_REGRESSION/REJECT claim to valid=true at C1 with the same
    // digest as a clean deletion, and the policy change is owner R1-3.
    let anchor_caveat = &report.caveats[8];
    assert!(anchor_caveat.contains("top-level anchor object"));
    assert!(anchor_caveat.contains("E_ANCHOR_REGRESSION"));
    assert!(anchor_caveat.contains("valid=true"));
    assert!(anchor_caveat.contains("effective_grade=C1"));
    assert!(anchor_caveat.contains("request_digest"));
    assert!(anchor_caveat.contains("R1-3"));
    // The same caveat also discloses the anchor-scoped date-order deletion
    // path and splits the owner attribution: the missing-anchor C1 policy and
    // the NOT_RUN receipt remain R1-3, while writing anchor presence into the
    // digest is canonicalization (R1-13/R1-17).
    assert!(
        anchor_caveat.contains("E_DATE_ORDER"),
        "unexpected caveat: {anchor_caveat}"
    );
    assert!(
        anchor_caveat.contains("/anchor/non_inferiority/prereg/frozen_at"),
        "unexpected caveat: {anchor_caveat}"
    );
    assert!(
        anchor_caveat.contains("R1-13/R1-17"),
        "unexpected caveat: {anchor_caveat}"
    );
}

#[test]
fn c4_with_generation_is_still_not_open() {
    let mut value = claim();
    value["profile"] = json!("external");
    value["declared_grade"] = json!("C4");
    with_generation(&mut value, 1, Some("claim-000"));
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_C4_NOT_OPEN"));
    assert_eq!(report.lineage.generation, 1);
}

#[test]
fn lineage_and_split_flag_type_errors_are_typed_errors() {
    for generation in [json!(-1), json!(1.5), json!("1")] {
        let mut value = claim();
        value["change"]["generation"] = generation;
        let error = check_error(&value);
        assert!(
            error.contains("/change/generation"),
            "unexpected error: {error}"
        );
    }

    let mut value = claim();
    value["change"]["generation"] = json!(orsi_eval_demo::res1_check::MAX_GENERATION + 1);
    let error = check_error(&value);
    assert!(
        error.contains("/change/generation"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["change"]["parent_claim_id"] = json!(7);
    let error = check_error(&value);
    assert!(
        error.contains("/change/parent_claim_id"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["splits"][0]["selection_eligible"] = json!("yes");
    let error = check_error(&value);
    assert!(
        error.contains("/splits/0/selection_eligible"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["splits"][1]["feeds_mutation_feedback"] = json!(1);
    let error = check_error(&value);
    assert!(
        error.contains("/splits/1/feeds_mutation_feedback"),
        "unexpected error: {error}"
    );
}

#[test]
fn duplicate_split_id_is_a_typed_error() {
    // Duplicate split ids are rejected at parse time: downstream checks
    // resolve a split id to its first match, so a duplicate cannot be named
    // unambiguously in a report. The pointer names the later split and the
    // message points back at the first use.
    let mut value = claim();
    value["splits"][1]["split_id"] = json!("gate-1");
    let message = invalid_claim_message(&value);
    assert!(
        message.contains("/splits/1/split_id"),
        "unexpected message: {message}"
    );
    assert!(message.contains("gate-1"), "unexpected message: {message}");
    assert!(
        message.contains("/splits/0"),
        "unexpected message: {message}"
    );

    // The rule fires only on a duplicate: the unchanged claim is still valid
    // (its only anchor finding is the missing-anchor warning and C1 cap).
    let report = check(&claim());
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn cli_reports_lineage_and_invalid_lineage_or_anchor_exits_1() {
    let dir = TempDir::new().expect("temp dir");

    let mut valid = claim();
    with_generation(&mut valid, 1, Some("claim-000"));
    let path = write_claim(&dir, "valid.json", &valid);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value = json_stdout(&output);
    assert_eq!(value["lineage"]["generation"], 1);
    assert_eq!(value["lineage"]["parent_claim_id"], "claim-000");
    assert_eq!(value["lineage"]["parent_resolved"], false);
    assert_eq!(value["lineage"]["anchor_selection_checked"], true);

    let mut invalid = claim();
    invalid["change"]["generation"] = json!(1);
    let path = write_claim(&dir, "invalid.json", &invalid);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], false);
    assert!(
        value["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_LINEAGE_PARENT"),
        "JSON findings must name E_LINEAGE_PARENT"
    );

    let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
    assert_eq!(exit_code(&output), 1);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("E_LINEAGE_PARENT"),
        "human output must name E_LINEAGE_PARENT:\n{stdout}"
    );

    let mut anchor_invalid = claim();
    anchor_invalid["splits"][1]["selection_eligible"] = json!(true);
    let path = write_claim(&dir, "anchor-invalid.json", &anchor_invalid);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], false);
    assert!(
        value["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_ANCHOR_SELECTABLE"),
        "JSON findings must name E_ANCHOR_SELECTABLE"
    );
}

// ---------------------------------------------------------------------------
// S2 anchor slice: opt-in anchor thresholds carried by the claim.
// ---------------------------------------------------------------------------

/// A fully specified anchor split: frozen with a receipt, sealed_read,
/// real_task, both evaluation arms and zero overlap against the gate split.
fn modeled_anchor_split() -> Value {
    json!({
        "split_id": "anchor-1",
        "role": "anchor",
        "task_set_digest": "digest-anchor",
        "measured_n": 10,
        "task_count": 12,
        "freeze_state": "frozen",
        "frozen_at": "2026-10-01",
        "freeze_receipt": {
            "kind": "sha256-manifest",
            "digest": "sha256:freeze-receipt",
            "recorded_at": "2026-10-01"
        },
        "same_code_count": 0,
        "provenance_class": "real_task",
        "exposure_status": "sealed_read",
        "disjoint_from": [
            {
                "split_id": "gate-1",
                "task_overlap_count": 0,
                "checked_digest": "sha256:disjoint-gate"
            }
        ],
        "evaluation_points": ["baseline", "candidate"]
    })
}

fn anchor_object() -> Value {
    json!({
        "split_refs": ["anchor-1"],
        "non_inferiority": {
            "prereg": {
                "prereg_id": "prereg-001",
                "prereg_digest": "sha256:prereg",
                "frozen_at": "2026-09-01"
            },
            "min_anchor_n": 5,
            "margin_pp": 10,
            "direction": "degradation_is_positive",
            "method": "tost",
            "rule": "point_only_rejects",
            "point_estimate_pp": 0,
            "upper_bound_pp": 5,
            "regression_events": 0
        }
    })
}

/// The C2 base claim with a fully modeled anchor object.
fn anchor_claim() -> Value {
    let mut value = claim();
    value["splits"] = json!([split("gate", "digest-gate"), modeled_anchor_split()]);
    value["anchor"] = anchor_object();
    value
}

/// A minimal anchor claim with every optional field at its semantic default;
/// only `measured_n` (coverage) and the required numeric thresholds are set.
/// The resulting evidence is heavily capped, but the digest is well defined.
fn minimal_anchor_claim() -> Value {
    let mut value = claim();
    value["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-1",
            "role": "anchor",
            "task_set_digest": "digest-anchor",
            "measured_n": 5
        },
    ]);
    value["anchor"] = json!({
        "split_refs": ["anchor-1"],
        "non_inferiority": {
            "prereg": {
                "prereg_id": "prereg-001",
                "prereg_digest": "sha256:prereg",
                "frozen_at": "2026-09-01"
            },
            "min_anchor_n": 5,
            "margin_pp": 10,
            "method": "tost",
            "rule": "point_only_rejects",
            "point_estimate_pp": 0,
            "upper_bound_pp": 5
        }
    });
    value
}

fn anchor_section(report: &CheckReport) -> &orsi_eval_demo::res1_check::AnchorReport {
    report.anchor.as_ref().expect("anchor section is present")
}

#[test]
fn anchor_modeled_claim_is_valid_and_keeps_c2() {
    let report = check(&anchor_claim());
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    let anchor = anchor_section(&report);
    assert_eq!(anchor.count, 10);
    assert_eq!(anchor.min_anchor_n, 5);
    assert_eq!(anchor.margin_pp, 10.0);
    assert_eq!(anchor.method, "tost");
    assert_eq!(anchor.rule, "point_only_rejects");
    assert_eq!(anchor.status, "ok");
    assert!(anchor.caps.is_empty(), "caps: {:?}", anchor.caps);
    assert_eq!(cap(&report, "anchor.underpowered"), None);
    assert_eq!(cap(&report, "anchor.freeze"), None);
}

#[test]
fn anchor_underpowered_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["measured_n"] = json!(4);
    let report = check(&value);
    assert!(report.valid, "underpowered is a cap, not an error");
    assert!(has_warning(&report, "W_ANCHOR_UNDERPOWERED"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.underpowered"), Some("C1"));
    assert_eq!(anchor_section(&report).count, 4);
    assert_eq!(anchor_section(&report).status, "capped");
}

#[test]
fn anchor_coverage_meets_min_is_ok() {
    let mut value = anchor_claim();
    value["splits"][1]["measured_n"] = json!(5);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_warning(&report, "W_ANCHOR_UNDERPOWERED"));
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(anchor_section(&report).count, 5);
    assert_eq!(anchor_section(&report).status, "ok");
}

#[test]
fn anchor_freeze_declared_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["freeze_state"] = json!("declared");
    let report = check(&value);
    assert!(report.valid, "an unfrozen anchor is a cap, not an error");
    assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.freeze"), Some("C1"));
    assert_eq!(anchor_section(&report).status, "capped");
}

#[test]
fn anchor_frozen_at_after_measured_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["frozen_at"] = json!("2026-11-02");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.code == "W_ANCHOR_UNFROZEN"
                && finding.message.contains("after measured_at")),
        "the freeze finding must name the date order: {:?}",
        report.findings
    );
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.freeze"), Some("C1"));
}

#[test]
fn anchor_prereg_frozen_at_after_measured_at_is_an_error() {
    // A preregistration frozen after the claim was measured cannot have bound
    // the measurement. This is the claim-level date-order error
    // (`E_DATE_ORDER`, valid=false) with no cap and no grade change; the
    // split-level frozen_at order stays a W_ANCHOR_UNFROZEN + anchor.freeze
    // C1 cap.
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["prereg"]["frozen_at"] = json!("2026-11-02");
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DATE_ORDER"));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.code == "E_DATE_ORDER"
                && finding.path == "/anchor/non_inferiority/prereg/frozen_at"),
        "the finding must point at prereg.frozen_at: {:?}",
        report.findings
    );
    assert_eq!(cap(&report, "anchor.prereg"), None);
    assert_eq!(report.effective_grade, "C2");
    // The anchor summary must not say `ok` while the only error names a path
    // under /anchor/...; the date-order error still adds no cap.
    assert_eq!(anchor_section(&report).status, "rejected");
    assert!(anchor_section(&report).caps.is_empty());

    // On the same day and earlier both satisfy the order.
    for frozen_at in ["2026-09-01", "2026-11-01"] {
        let mut boundary = anchor_claim();
        boundary["anchor"]["non_inferiority"]["prereg"]["frozen_at"] = json!(frozen_at);
        let report = check(&boundary);
        assert!(
            report.valid,
            "frozen_at={frozen_at} must satisfy the order: {:?}",
            report.findings
        );
        assert!(!has_error(&report, "E_DATE_ORDER"));
        assert_eq!(anchor_section(&report).status, "ok");
    }

    // The date-order error and an independent anchor cap coexist: the status
    // priority is rejected, and the grade comes from the remaining cap (an
    // underpowered anchor at C1), not from the date-order error.
    let mut both = anchor_claim();
    both["anchor"]["non_inferiority"]["prereg"]["frozen_at"] = json!("2026-11-02");
    both["splits"][1]["measured_n"] = json!(4);
    let report = check(&both);
    assert!(!report.valid);
    assert!(has_error(&report, "E_DATE_ORDER"));
    assert_eq!(anchor_section(&report).status, "rejected");
    assert_eq!(cap(&report, "anchor.underpowered"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
}

#[test]
fn anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest() {
    // Second disclosed fail-open path: a preregistration frozen after
    // measured_at is an anchor-scoped E_DATE_ORDER (valid=false, no cap), and
    // deleting the top-level anchor object erases the error, washing the claim
    // to valid=true/C1 (anchor.not_modeled) with the same digest as a clean
    // deletion. Only the pinned scenario is fixed here: the date-order error
    // is the claim's only error and no stronger cap applies. Changing the
    // missing-anchor C1 policy or turning the date order into a typed error is
    // owner decision R1-3.
    let mut future = anchor_claim();
    future["anchor"]["non_inferiority"]["prereg"]["frozen_at"] = json!("2026-11-02");

    let report = check(&future);
    assert!(!report.valid);
    let errors = report
        .findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .collect::<Vec<&Finding>>();
    assert_eq!(
        errors.len(),
        1,
        "the date order must be the only error: {errors:?}"
    );
    assert_eq!(errors[0].code, "E_DATE_ORDER");
    assert_eq!(errors[0].path, "/anchor/non_inferiority/prereg/frozen_at");
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(anchor_section(&report).status, "rejected");
    assert!(anchor_section(&report).caps.is_empty());

    // CLI: an error finding still produces a JSON report, but the exit code is
    // 1. The typed-error path (blank split_id) is the one with empty stdout.
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "future-prereg.json", &future);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    let cli = json_stdout(&output);
    assert_eq!(cli["valid"], false);
    assert!(
        cli["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_DATE_ORDER"),
        "CLI JSON must name E_DATE_ORDER"
    );
    assert_eq!(cli["anchor"]["status"], "rejected");

    let mut washed = future.clone();
    washed
        .as_object_mut()
        .expect("claim object")
        .remove("anchor");
    let washed_report = check(&washed);
    assert!(
        washed_report.valid,
        "deleting the anchor is the disclosed fail-open: {:?}",
        washed_report.findings
    );
    assert_eq!(washed_report.effective_grade, "C1");
    assert!(has_warning(&washed_report, "W_ANCHOR_NOT_MODELED"));
    assert_eq!(cap(&washed_report, "anchor.not_modeled"), Some("C1"));
    assert!(!has_error(&washed_report, "E_DATE_ORDER"));
    assert!(washed_report.anchor.is_none());

    let washed_path = write_claim(&dir, "washed.json", &washed);
    let output = run(&[
        "--res1-check",
        washed_path.to_str().expect("utf-8 path"),
        "--json",
    ]);
    assert_eq!(exit_code(&output), 0);

    let mut clean_deleted = anchor_claim();
    clean_deleted
        .as_object_mut()
        .expect("claim object")
        .remove("anchor");
    let clean_report = check(&clean_deleted);
    assert_eq!(
        washed_report.request_digest, clean_report.request_digest,
        "deleting the anchor must leave the same digest as never carrying one"
    );
    assert_ne!(
        washed_report.request_digest, report.request_digest,
        "the future-prereg claim must keep its own digest"
    );
}

#[test]
fn anchor_missing_freeze_receipt_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["freeze_receipt"] = Value::Null;
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.freeze"), Some("C1"));
}

#[test]
fn anchor_same_code_caps_c1_mechanism_only() {
    let mut value = anchor_claim();
    value["splits"][1]["same_code_count"] = json!(2);
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_SAME_CODE"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.same_code"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "anchor.same_code" && cap.reason.contains("mechanism_only")
        }),
        "same-code must record mechanism_only: {:?}",
        report.caps
    );
}

#[test]
fn anchor_synthetic_caps_c1_mechanism_only() {
    let mut value = anchor_claim();
    value["splits"][1]["provenance_class"] = json!("synthetic");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_SYNTHETIC"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.synthetic"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "anchor.synthetic" && cap.reason.contains("mechanism_only")
        }),
        "synthetic anchors must record mechanism_only: {:?}",
        report.caps
    );
}

#[test]
fn anchor_public_benchmark_proxy_caps_c1_direction_only() {
    let mut value = anchor_claim();
    value["splits"][1]["provenance_class"] = json!("public_benchmark_proxy");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_PROXY"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.proxy"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "anchor.proxy" && cap.reason.contains("direction_only")
        }),
        "benchmark-proxy anchors must record direction_only: {:?}",
        report.caps
    );
}

#[test]
fn anchor_exposure_not_sealed_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["exposure_status"] = json!("gate_read");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_EXPOSED"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.exposure"), Some("C1"));
}

#[test]
fn anchor_gate_overlap_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["disjoint_from"][0]["task_overlap_count"] = json!(2);
    value["splits"][1]["disjoint_from"][0]["checked_digest"] = json!("digest-gate");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_OVERLAP"));
    assert!(!has_warning(&report, "W_ANCHOR_DISJOINT_STALE"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.overlap.gate"), Some("C1"));
}

#[test]
fn anchor_transfer_overlap_caps_c2() {
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C3");
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        modeled_anchor_split(),
        split("transfer", "digest-transfer"),
    ]);
    value["splits"][1]["disjoint_from"] = json!([
        {
            "split_id": "gate-1",
            "task_overlap_count": 0,
            "checked_digest": "digest-gate"
        },
        {
            "split_id": "transfer-1",
            "task_overlap_count": 2,
            "checked_digest": "digest-transfer"
        },
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(has_warning(&report, "W_ANCHOR_OVERLAP"));
    assert!(!has_warning(&report, "W_ANCHOR_DISJOINT_STALE"));
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(cap(&report, "anchor.overlap.transfer"), Some("C2"));
}

#[test]
fn anchor_single_arm_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["evaluation_points"] = json!(["baseline"]);
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_SINGLE_ARM"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.single_arm"), Some("C1"));
}

#[test]
fn anchor_point_regression_point_only_rejects() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_REGRESSION"));
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "anchor.regression"), Some("REJECT"));
    assert_eq!(anchor_section(&report).status, "rejected");
}

#[test]
fn anchor_upper_only_point_rule_caps_c1() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(9);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    let report = check(&value);
    assert!(
        report.valid,
        "point_only_rejects does not reject on the upper bound"
    );
    assert!(has_warning(&report, "W_ANCHOR_UPPER_ONLY"));
    assert!(!has_error(&report, "E_ANCHOR_REGRESSION"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.upper_bound"), Some("C1"));
    assert!(
        report.caps.iter().any(|cap| {
            cap.dimension == "anchor.upper_bound" && cap.reason.contains("direction_only")
        }),
        "upper-only must record direction_only: {:?}",
        report.caps
    );
}

#[test]
fn anchor_point_regression_point_or_upper_rejects() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["rule"] = json!("point_or_upper_rejects");
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_REGRESSION"));
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "anchor.regression"), Some("REJECT"));
}

#[test]
fn anchor_upper_only_point_or_upper_rejects() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["rule"] = json!("point_or_upper_rejects");
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(9);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_REGRESSION"));
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "anchor.regression"), Some("REJECT"));
}

#[test]
fn anchor_within_margin_keeps_declared() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(9);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(10);
    let report = check(&value);
    assert!(report.valid);
    assert!(!has_error(&report, "E_ANCHOR_REGRESSION"));
    assert!(!has_warning(&report, "W_ANCHOR_UPPER_ONLY"));
    assert_eq!(report.effective_grade, "C2");
}

#[test]
fn anchor_regression_deleted_anchor_is_valid_c1_with_clean_digest() {
    // N1 fail-open pin: a measured anchor regression is reported as
    // E_ANCHOR_REGRESSION + REJECT, but deleting the top-level anchor object
    // washes the same claim to valid=true / C1 (anchor.not_modeled), and the
    // resulting request_digest equals a claim that never carried an anchor
    // object. The checker keeps no NOT_RUN or regression receipt, so this
    // test documents the disclosed path; changing the C1 policy is owner
    // decision R1-3.
    let mut regressed = anchor_claim();
    regressed["anchor"]["non_inferiority"]["rule"] = json!("point_or_upper_rejects");
    regressed["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(15);
    let regressed_report = check(&regressed);
    assert!(!regressed_report.valid);
    assert_eq!(regressed_report.effective_grade, "REJECT");
    assert!(has_error(&regressed_report, "E_ANCHOR_REGRESSION"));
    assert_eq!(cap(&regressed_report, "anchor.regression"), Some("REJECT"));
    assert_eq!(anchor_section(&regressed_report).status, "rejected");

    let mut washed = regressed.clone();
    washed
        .as_object_mut()
        .expect("claim object")
        .remove("anchor");
    let washed_report = check(&washed);
    assert!(
        washed_report.valid,
        "deleting the anchor is the disclosed fail-open: {:?}",
        washed_report.findings
    );
    assert_eq!(washed_report.effective_grade, "C1");
    assert!(has_warning(&washed_report, "W_ANCHOR_NOT_MODELED"));
    assert_eq!(cap(&washed_report, "anchor.not_modeled"), Some("C1"));
    assert!(!has_error(&washed_report, "E_ANCHOR_REGRESSION"));

    let mut clean_deleted = anchor_claim();
    clean_deleted
        .as_object_mut()
        .expect("claim object")
        .remove("anchor");
    let clean_report = check(&clean_deleted);
    assert_eq!(
        washed_report.request_digest, clean_report.request_digest,
        "deleting the anchor must leave the same digest as never carrying one"
    );
    assert_ne!(
        washed_report.request_digest, regressed_report.request_digest,
        "the regressed anchor claim must keep its own digest"
    );
}

#[test]
fn anchor_exact_events_above_coverage_is_error() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    value["anchor"]["non_inferiority"]["regression_events"] = json!(11);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_EVENTS"));
    assert_eq!(cap(&report, "anchor.method"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(anchor_section(&report).status, "rejected");

    // Exactly at coverage is no longer allowed: the exact zero-event upper
    // bound is defined only on a zero-event sample.
    let mut boundary = anchor_claim();
    boundary["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    boundary["anchor"]["non_inferiority"]["regression_events"] = json!(10);
    let report = check(&boundary);
    assert!(!report.valid, "unexpected findings: {:?}", report.findings);
    assert!(has_error(&report, "E_ANCHOR_EVENTS"));
    assert_eq!(cap(&report, "anchor.method"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");

    // One event is enough to invalidate the method.
    let mut one = anchor_claim();
    one["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    one["anchor"]["non_inferiority"]["regression_events"] = json!(1);
    let report = check(&one);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_EVENTS"));
    assert_eq!(cap(&report, "anchor.method"), Some("C1"));
}

#[test]
fn anchor_exact_events_with_point_regression_rejects_and_caps_method() {
    // A point regression and a positive exact-method event count are two
    // independent defects: the REJECT cap and the C1 method cap must coexist.
    let mut value = anchor_claim();
    value["verifier"]["vi_level"] = json!("VI4");
    value["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    value["anchor"]["non_inferiority"]["rule"] = json!("point_or_upper_rejects");
    value["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    value["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    value["anchor"]["non_inferiority"]["margin_pp"] = json!(10);
    value["anchor"]["non_inferiority"]["regression_events"] = json!(1);
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(
        cap_pairs(&report),
        vec![
            ("anchor.method", "C1"),
            ("anchor.regression", "REJECT"),
            ("profile", "C3"),
        ]
    );
    assert_eq!(
        finding_triples(&report),
        vec![
            (
                "error",
                "E_ANCHOR_REGRESSION",
                "/anchor/non_inferiority/point_estimate_pp"
            ),
            (
                "error",
                "E_ANCHOR_EVENTS",
                "/anchor/non_inferiority/regression_events"
            ),
        ]
    );
    let anchor = anchor_section(&report);
    assert_eq!(anchor.status, "rejected");
    assert_eq!(anchor.caps, vec!["anchor.regression", "anchor.method"]);

    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "exact-with-regression.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert_eq!(json_stdout(&output)["valid"], false);
}

#[test]
fn anchor_exact_zero_events_is_valid() {
    // Absent and explicit 0 both satisfy the exact zero-event method.
    for events in [None, Some(0)] {
        let mut value = anchor_claim();
        value["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
        if let Some(events) = events {
            value["anchor"]["non_inferiority"]["regression_events"] = json!(events);
        } else {
            value["anchor"]["non_inferiority"]
                .as_object_mut()
                .expect("non_inferiority object")
                .remove("regression_events");
        }
        let report = check(&value);
        assert!(
            report.valid,
            "events={events:?}: unexpected findings: {:?}",
            report.findings
        );
        assert_eq!(report.effective_grade, "C2", "events={events:?}");
        assert_eq!(cap(&report, "anchor.method"), None, "events={events:?}");
    }
}

#[test]
fn anchor_tost_does_not_require_events() {
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]
        .as_object_mut()
        .expect("non_inferiority object")
        .remove("regression_events");
    let report = check(&value);
    assert!(report.valid, "tost has no regression_events requirement");
    assert_eq!(report.effective_grade, "C2");

    // Even an events value above the coverage is irrelevant under tost.
    let mut value = anchor_claim();
    value["anchor"]["non_inferiority"]["regression_events"] = json!(99);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn anchor_missing_frozen_at_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["frozen_at"] = Value::Null;
    let report = check(&value);
    assert!(report.valid, "a missing freeze date is a cap, not an error");
    assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"));
    assert!(
        report.findings.iter().any(|finding| {
            finding.code == "W_ANCHOR_UNFROZEN" && finding.message.contains("frozen_at is missing")
        }),
        "the freeze finding must name the missing date: {:?}",
        report.findings
    );
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.freeze"), Some("C1"));
}

#[test]
fn anchor_freeze_receipt_recorded_at_after_measured_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["freeze_receipt"]["recorded_at"] = json!("2026-11-02");
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"));
    assert!(
        report.findings.iter().any(|finding| {
            finding.code == "W_ANCHOR_UNFROZEN"
                && finding.message.contains("freeze_receipt.recorded_at")
        }),
        "the freeze finding must name the receipt timestamp: {:?}",
        report.findings
    );
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.freeze"), Some("C1"));
}

#[test]
fn anchor_freeze_receipt_recorded_at_must_be_a_date() {
    let mut value = anchor_claim();
    value["splits"][1]["freeze_receipt"]["recorded_at"] = json!("not-a-date");
    let error = check_error(&value);
    assert!(
        error.contains("/splits/1/freeze_receipt/recorded_at"),
        "unexpected error: {error}"
    );
}

#[test]
fn anchor_task_count_boundaries() {
    // Equal counts are allowed: every measured task is declared.
    let mut equal = anchor_claim();
    equal["splits"][1]["measured_n"] = json!(10);
    equal["splits"][1]["task_count"] = json!(10);
    let report = check(&equal);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_error(&report, "E_ANCHOR_TASK_COUNT"));

    // measured_n > task_count is impossible coverage.
    let mut measured_over = anchor_claim();
    measured_over["splits"][1]["task_count"] = json!(9);
    let report = check(&measured_over);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_TASK_COUNT"));
    assert!(
        report.findings.iter().any(|finding| {
            finding.code == "E_ANCHOR_TASK_COUNT" && finding.path == "/splits/1/task_count"
        }),
        "unexpected findings: {:?}",
        report.findings
    );

    // task_count must also cover measured_n + same_code_count.
    let mut same_code_over = anchor_claim();
    same_code_over["splits"][1]["same_code_count"] = json!(2);
    same_code_over["splits"][1]["task_count"] = json!(11);
    let report = check(&same_code_over);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_TASK_COUNT"));

    // task_count=0 stays unspecified, so an explicit default is not a rule.
    let mut unspecified = minimal_anchor_claim();
    unspecified["splits"][1]["task_count"] = json!(0);
    unspecified["splits"][1]["measured_n"] = json!(100);
    let report = check(&unspecified);
    assert!(!has_error(&report, "E_ANCHOR_TASK_COUNT"));
}

#[test]
fn anchor_disjoint_from_train_confirmation_and_sealed_caps_c1() {
    for role in ["train", "confirmation", "sealed"] {
        let mut value = anchor_claim();
        value["splits"] = json!([
            split("gate", "digest-gate"),
            split(role, "digest-other"),
            modeled_anchor_split(),
        ]);
        value["splits"][2]["disjoint_from"] = json!([
            {
                "split_id": "gate-1",
                "task_overlap_count": 0,
                "checked_digest": "digest-gate"
            },
            {
                "split_id": format!("{role}-1"),
                "task_overlap_count": 3,
                "checked_digest": "digest-other"
            },
        ]);
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert!(has_warning(&report, "W_ANCHOR_OVERLAP"), "role {role}");
        assert_eq!(report.effective_grade, "C1", "role {role}");
        assert_eq!(
            cap(&report, &format!("anchor.overlap.{role}")),
            Some("C1"),
            "role {role}"
        );
    }
}

#[test]
fn anchor_unresolved_disjoint_ref_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["disjoint_from"] = json!([
        {
            "split_id": "missing-1",
            "task_overlap_count": 2,
            "checked_digest": "digest-missing"
        }
    ]);
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_DISJOINT_REF"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.overlap.unresolved"), Some("C1"));
}

/// PIN, NOT A FIX. `check_anchor` skips a `disjoint_from` entry with
/// `task_overlap_count == 0` before it resolves the target `split_id`, so a
/// zero-overlap entry that names an unknown or visually blank split is silent:
/// no `W_ANCHOR_DISJOINT_REF`, no `anchor.overlap.unresolved` cap, and the
/// claim keeps C2. This test freezes that current report face so the known gap
/// cannot change by accident; changing it (resolve first, then skip) is an
/// owner/schema decision and must replace this pin rather than keep it.
#[test]
fn disjoint_from_zero_overlap_unresolved_target_is_silent_c2() {
    // Zero overlap: the entry is skipped before target resolution, so both a
    // ghost id and a whitespace-only id are silent.
    for split_id in ["ghost-1", " "] {
        let mut value = anchor_claim();
        value["splits"][1]["disjoint_from"] = json!([{
            "split_id": split_id,
            "task_overlap_count": 0,
            "checked_digest": "sha256:ghost"
        }]);
        let report = check(&value);
        assert!(
            report.valid,
            "zero overlap must stay a silent no-op: {:?}",
            report.findings
        );
        assert_eq!(report.effective_grade, "C2", "split_id {split_id:?}");
        assert!(
            !has_warning(&report, "W_ANCHOR_DISJOINT_REF"),
            "split_id {split_id:?}: zero overlap is skipped before resolution: {:?}",
            report.findings
        );
        assert_eq!(cap(&report, "anchor.overlap.unresolved"), None);
        assert_eq!(anchor_section(&report).status, "ok");
    }

    // Positive overlap: the same unresolved target is warned and capped, which
    // is the branch the checker does model.
    for split_id in ["ghost-1", " "] {
        let mut value = anchor_claim();
        value["splits"][1]["disjoint_from"] = json!([{
            "split_id": split_id,
            "task_overlap_count": 1,
            "checked_digest": "sha256:ghost"
        }]);
        let report = check(&value);
        assert!(
            report.valid,
            "an unresolved overlap is a warning + cap, not an error: {:?}",
            report.findings
        );
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.code == "W_ANCHOR_DISJOINT_REF")
            .unwrap_or_else(|| panic!("split_id {split_id:?}: missing W_ANCHOR_DISJOINT_REF"));
        assert_eq!(finding.path, "/splits/1/disjoint_from/0");
        assert_eq!(cap(&report, "anchor.overlap.unresolved"), Some("C1"));
        assert_eq!(report.effective_grade, "C1", "split_id {split_id:?}");
        assert_eq!(anchor_section(&report).status, "capped");
    }
}

#[test]
fn anchor_stale_checked_digest_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]["disjoint_from"][0]["task_overlap_count"] = json!(2);
    // The fixture's checked_digest is `sha256:disjoint-gate`, while the gate
    // split's task_set_digest is `digest-gate`.
    let report = check(&value);
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_DISJOINT_STALE"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.overlap.stale"), Some("C1"));
    assert_eq!(cap(&report, "anchor.overlap.gate"), Some("C1"));
}

#[test]
fn anchor_digest_overlap_with_other_roles_caps_c1_without_disjoint_from() {
    for role in ["train", "confirmation", "sealed"] {
        let mut value = anchor_claim();
        value["splits"] = json!([
            split("gate", "digest-gate"),
            modeled_anchor_split(),
            split(role, "digest-anchor"),
        ]);
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert!(has_warning(&report, "W_ANCHOR_OVERLAP"), "role {role}");
        assert_eq!(report.effective_grade, "C1", "role {role}");
        assert_eq!(
            cap(&report, &format!("anchor.overlap.{role}")),
            Some("C1"),
            "role {role}"
        );
        assert_eq!(
            cap(&report, &format!("splits.overlap.anchor_{role}")),
            Some("C1"),
            "role {role}"
        );
    }
}

#[test]
fn anchor_interval_must_be_ordered() {
    let mut point_above_upper = anchor_claim();
    point_above_upper["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    point_above_upper["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(8);
    let error = check_error(&point_above_upper);
    assert!(
        error.contains("/anchor/non_inferiority/upper_bound_pp"),
        "unexpected error: {error}"
    );

    let mut lower_above_point = anchor_claim();
    lower_above_point["anchor"]["non_inferiority"]["lower_bound_pp"] = json!(1);
    let error = check_error(&lower_above_point);
    assert!(
        error.contains("/anchor/non_inferiority/lower_bound_pp"),
        "unexpected error: {error}"
    );

    // A degenerate but ordered interval is allowed; equality at the margin is
    // not "above the margin".
    let mut boundary = anchor_claim();
    boundary["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(10);
    boundary["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(10);
    boundary["anchor"]["non_inferiority"]["lower_bound_pp"] = json!(10);
    let report = check(&boundary);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_error(&report, "E_ANCHOR_REGRESSION"));
    assert!(!has_warning(&report, "W_ANCHOR_UPPER_ONLY"));
    assert_eq!(report.effective_grade, "C2");
}

#[test]
fn anchor_shape_and_range_errors_are_typed_errors() {
    let mut non_object = anchor_claim();
    non_object["anchor"] = json!("not-an-object");

    let mut empty_refs = anchor_claim();
    empty_refs["anchor"]["split_refs"] = json!([]);

    let mut duplicate_refs = anchor_claim();
    duplicate_refs["anchor"]["split_refs"] = json!(["anchor-1", "anchor-1"]);

    let mut zero_min = anchor_claim();
    zero_min["anchor"]["non_inferiority"]["min_anchor_n"] = json!(0);

    let mut margin_out_of_range = anchor_claim();
    margin_out_of_range["anchor"]["non_inferiority"]["margin_pp"] = json!(100);

    let mut unknown_method = anchor_claim();
    unknown_method["anchor"]["non_inferiority"]["method"] = json!("bogus");

    let mut unknown_rule = anchor_claim();
    unknown_rule["anchor"]["non_inferiority"]["rule"] = json!("bogus");

    let mut wrong_direction = anchor_claim();
    wrong_direction["anchor"]["non_inferiority"]["direction"] = json!("degradation_is_negative");

    let mut point_out_of_range = anchor_claim();
    point_out_of_range["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(101);

    let mut upper_out_of_range = anchor_claim();
    upper_out_of_range["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(-101);

    let mut lower_out_of_range = anchor_claim();
    lower_out_of_range["anchor"]["non_inferiority"]["lower_bound_pp"] = json!(101);

    let mut missing_prereg = anchor_claim();
    missing_prereg["anchor"]["non_inferiority"]
        .as_object_mut()
        .expect("non_inferiority object")
        .remove("prereg");

    let mut missing_split_refs = anchor_claim();
    missing_split_refs["anchor"]
        .as_object_mut()
        .expect("anchor object")
        .remove("split_refs");

    let mut missing_min_anchor_n = anchor_claim();
    missing_min_anchor_n["anchor"]["non_inferiority"]
        .as_object_mut()
        .expect("non_inferiority object")
        .remove("min_anchor_n");

    let mut missing_point = anchor_claim();
    missing_point["anchor"]["non_inferiority"]
        .as_object_mut()
        .expect("non_inferiority object")
        .remove("point_estimate_pp");

    let mut non_numeric_margin = anchor_claim();
    non_numeric_margin["anchor"]["non_inferiority"]["margin_pp"] = json!("ten");

    let cases = [
        (non_object, "/anchor"),
        (empty_refs, "/anchor/split_refs"),
        (duplicate_refs, "/anchor/split_refs/1"),
        (missing_split_refs, "/anchor/split_refs"),
        (zero_min, "/anchor/non_inferiority/min_anchor_n"),
        (missing_min_anchor_n, "/anchor/non_inferiority/min_anchor_n"),
        (margin_out_of_range, "/anchor/non_inferiority/margin_pp"),
        (non_numeric_margin, "/anchor/non_inferiority/margin_pp"),
        (unknown_method, "/anchor/non_inferiority/method"),
        (unknown_rule, "/anchor/non_inferiority/rule"),
        (wrong_direction, "/anchor/non_inferiority/direction"),
        (
            point_out_of_range,
            "/anchor/non_inferiority/point_estimate_pp",
        ),
        (missing_point, "/anchor/non_inferiority/point_estimate_pp"),
        (upper_out_of_range, "/anchor/non_inferiority/upper_bound_pp"),
        (lower_out_of_range, "/anchor/non_inferiority/lower_bound_pp"),
        (missing_prereg, "/anchor/non_inferiority/prereg"),
    ];
    for (value, path) in cases {
        let error = check_error(&value);
        assert!(error.contains(path), "expected {path} in: {error}");
    }
}

#[test]
fn diagnostic_anchor_warning_does_not_claim_a_c_cap() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("gate", "digest-gate"), modeled_anchor_split()]);
    value["splits"][1]["measured_n"] = json!(4);
    value["anchor"] = anchor_object();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "D1");
    assert!(has_warning(&report, "W_ANCHOR_UNDERPOWERED"));
    let warning = report
        .findings
        .iter()
        .find(|finding| finding.code == "W_ANCHOR_UNDERPOWERED")
        .expect("underpowered warning");
    assert!(
        warning
            .message
            .contains("C cap not applied to diagnostic claims"),
        "diagnostic warning must not claim a C cap: {}",
        warning.message
    );
    assert!(
        anchor_section(&report).caps.is_empty(),
        "diagnostic anchor caps: {:?}",
        anchor_section(&report).caps
    );
    assert_eq!(cap(&report, "anchor.underpowered"), None);
    assert_eq!(anchor_section(&report).status, "warned");
}

#[test]
fn diagnostic_exact_positive_events_invalidates_without_c_cap() {
    // Pin current behavior: an exact-method positive event count invalidates
    // the diagnostic claim, but `anchor.method` is a C-chain cap and is not
    // applied to a diagnostic family. Whether this asymmetry should become a
    // family-neutral cap or a different D-path verdict is an owner decision;
    // update this test if that decision changes the checker.
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("gate", "digest-gate"), modeled_anchor_split()]);
    value["anchor"] = anchor_object();
    value["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    value["anchor"]["non_inferiority"]["regression_events"] = json!(1);
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(report.effective_grade, "D1");
    assert!(report.caps.is_empty(), "caps: {:?}", report.caps);
    assert_eq!(
        finding_triples(&report),
        vec![
            ("warning", "W_DIAGNOSTIC_PROFILE_UNCAPPED", "/profile"),
            ("warning", "W_DIAGNOSTIC_CAPS_NOT_MODELED", "/claim_family"),
            (
                "error",
                "E_ANCHOR_EVENTS",
                "/anchor/non_inferiority/regression_events"
            ),
        ]
    );
    let anchor = anchor_section(&report);
    assert_eq!(anchor.status, "rejected");
    assert!(anchor.caps.is_empty(), "anchor caps: {:?}", anchor.caps);

    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "diagnostic-exact-events.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert_eq!(json_stdout(&output)["caps"], json!([]));
}

#[test]
fn anchor_missing_c2_caps_c1() {
    let report = check(&claim());
    assert!(report.valid);
    assert!(has_warning(&report, "W_ANCHOR_NOT_MODELED"));
    assert!(!has_error(&report, "W_ANCHOR_NOT_MODELED"));
    assert_eq!(report.declared_grade, "C2");
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.not_modeled"), Some("C1"));
    assert!(report.anchor.is_none());
    assert_eq!(cap(&report, "anchor.underpowered"), None);
}

#[test]
fn anchor_missing_c1_has_no_not_modeled_cap() {
    // A C1 claim is below the C2/C3 rule and gets neither warning nor cap.
    let mut c1 = claim();
    c1["declared_grade"] = json!("C1");
    c1["splits"] = json!([split("gate", "digest-gate")]);
    let report = check(&c1);
    assert!(report.valid);
    assert!(!has_warning(&report, "W_ANCHOR_NOT_MODELED"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.not_modeled"), None);
}

#[test]
fn anchor_null_matches_absent_but_empty_object_is_a_typed_error() {
    let absent = check(&claim());
    let mut null_anchor = claim();
    null_anchor["anchor"] = Value::Null;
    let null_anchor = check(&null_anchor);
    assert_eq!(
        absent.request_digest, null_anchor.request_digest,
        "a null anchor must hash like an absent one"
    );
    assert_eq!(null_anchor.effective_grade, "C1");
    assert_eq!(absent.effective_grade, null_anchor.effective_grade);
    assert!(has_warning(&absent, "W_ANCHOR_NOT_MODELED"));
    assert!(has_warning(&null_anchor, "W_ANCHOR_NOT_MODELED"));
    assert_eq!(cap(&absent, "anchor.not_modeled"), Some("C1"));
    assert_eq!(
        cap(&null_anchor, "anchor.not_modeled"),
        Some("C1"),
        "a null anchor is still anchor-NOT_RUN and gets the C1 cap"
    );

    let mut empty = claim();
    empty["anchor"] = json!({});
    let message = invalid_claim_message(&empty);
    assert!(
        message.starts_with("/anchor/split_refs: "),
        "an empty anchor object is a typed error at the missing split_refs: {message}"
    );
}

#[test]
fn anchor_missing_c3_caps_c1() {
    // A C3 declaration with gate+anchor splits but no top-level anchor object
    // is still anchor-NOT_RUN: the missing transfer role caps at C2 and
    // anchor.not_modeled caps at C1, so the two dimensions coexist and C1 wins.
    let mut value = claim();
    value["declared_grade"] = json!("C3");
    value["verifier"]["vi_level"] = json!("VI3");
    value["splits"] = json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
    ]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.not_modeled"), Some("C1"));
    assert_eq!(cap(&report, "splits.roles"), Some("C2"));
}

#[test]
fn anchor_missing_provenance_caps_c1() {
    let mut value = anchor_claim();
    value["splits"][1]
        .as_object_mut()
        .expect("anchor split object")
        .remove("provenance_class");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(has_warning(&report, "W_ANCHOR_PROVENANCE_MISSING"));
    assert_eq!(cap(&report, "anchor.provenance_missing"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
}

#[test]
fn anchor_missing_provenance_and_same_code_caps_both_c1() {
    // Same-code and missing-provenance are independent C1 caps on the same
    // anchor split; the single-dimension tests cannot prove both survive.
    let mut value = anchor_claim();
    value["verifier"]["vi_level"] = json!("VI4");
    value["splits"][1]["same_code_count"] = json!(1);
    value["splits"][1]
        .as_object_mut()
        .expect("anchor split object")
        .remove("provenance_class");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(
        cap_pairs(&report),
        vec![
            ("anchor.provenance_missing", "C1"),
            ("anchor.same_code", "C1"),
            ("profile", "C3"),
        ]
    );
    assert_eq!(
        finding_triples(&report),
        vec![
            ("warning", "W_ANCHOR_SAME_CODE", "/splits/1/same_code_count"),
            (
                "warning",
                "W_ANCHOR_PROVENANCE_MISSING",
                "/splits/1/provenance_class"
            ),
        ]
    );
    let anchor = anchor_section(&report);
    assert_eq!(anchor.status, "capped");
    assert_eq!(
        anchor.caps,
        vec!["anchor.same_code", "anchor.provenance_missing"]
    );

    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "provenance-same-code.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    assert_eq!(json_stdout(&output)["effective_grade"], "C1");
}

#[test]
fn anchor_explicit_real_task_is_not_missing() {
    let explicit = anchor_claim();
    let report = check(&explicit);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_warning(&report, "W_ANCHOR_PROVENANCE_MISSING"));
    assert_eq!(cap(&report, "anchor.provenance_missing"), None);

    // An explicit `real_task` and an absent provenance share the digest; only
    // the C1 cap distinguishes them.
    let mut absent = explicit.clone();
    absent["splits"][1]
        .as_object_mut()
        .expect("anchor split object")
        .remove("provenance_class");
    assert_eq!(
        report.request_digest,
        check(&absent).request_digest,
        "explicit real_task and absent provenance must share the digest"
    );
}

#[test]
fn anchor_missing_provenance_diagnostic_has_no_c_cap() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    let mut anchor = modeled_anchor_split();
    anchor
        .as_object_mut()
        .expect("anchor split object")
        .remove("provenance_class");
    value["splits"] = json!([split("gate", "digest-gate"), anchor]);
    value["anchor"] = anchor_object();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(has_warning(&report, "W_ANCHOR_PROVENANCE_MISSING"));
    assert_eq!(cap(&report, "anchor.provenance_missing"), None);
    assert!(anchor_section(&report).caps.is_empty());
    assert_eq!(report.effective_grade, "D1");
}

#[test]
fn anchor_provenance_null_matches_absent_for_the_check() {
    let base = anchor_claim();
    let mut null = anchor_claim();
    null["splits"][1]["provenance_class"] = Value::Null;
    let report = check(&null);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(has_warning(&report, "W_ANCHOR_PROVENANCE_MISSING"));
    assert_eq!(cap(&report, "anchor.provenance_missing"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(
        check(&base).request_digest,
        report.request_digest,
        "a null provenance class must hash like an absent one"
    );
}

#[test]
fn anchor_present_c1_does_not_upgrade() {
    let mut value = anchor_claim();
    value["declared_grade"] = json!("C1");
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.declared_grade, "C1");
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(anchor_section(&report).status, "ok");
}

#[test]
fn anchor_split_ref_accepts_sealed_execution_role() {
    let mut value = anchor_claim();
    let mut sealed_anchor = modeled_anchor_split();
    sealed_anchor["role"] = json!("sealed");
    sealed_anchor["execution_role"] = json!("anchor");
    value["splits"] = json!([split("gate", "digest-gate"), sealed_anchor]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, "C2");
    assert_eq!(anchor_section(&report).count, 10);
    assert_eq!(anchor_section(&report).status, "ok");
}

#[test]
fn anchor_split_ref_must_resolve_to_anchor() {
    let mut value = anchor_claim();
    value["anchor"]["split_refs"] = json!(["gate-1"]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_SPLIT_REF"));
    assert!(
        report.findings.iter().any(|finding| {
            finding.code == "E_ANCHOR_SPLIT_REF" && finding.path == "/anchor/split_refs/0"
        }),
        "unexpected findings: {:?}",
        report.findings
    );

    let mut value = anchor_claim();
    value["anchor"]["split_refs"] = json!(["missing-1"]);
    let report = check(&value);
    assert!(!report.valid);
    assert!(has_error(&report, "E_ANCHOR_SPLIT_REF"));
    assert_eq!(anchor_section(&report).count, 0);
}

#[test]
fn anchor_defaults_match_absent_digest_and_non_defaults_change_it() {
    // A claim without an anchor object keeps the legacy digest.
    let base = check(&claim());
    assert_ne!(base.request_digest, check(&anchor_claim()).request_digest);

    // Every optional field written at its semantic default must hash the same
    // as omitting it.
    let minimal = check(&minimal_anchor_claim());
    let mut explicit = minimal_anchor_claim();
    explicit["anchor"]["non_inferiority"]["direction"] = json!("degradation_is_positive");
    explicit["anchor"]["non_inferiority"]["regression_events"] = json!(0);
    explicit["anchor"]["non_inferiority"]["lower_bound_pp"] = Value::Null;
    explicit["splits"][1]["task_count"] = json!(0);
    explicit["splits"][1]["freeze_state"] = json!("declared");
    explicit["splits"][1]["frozen_at"] = Value::Null;
    explicit["splits"][1]["freeze_receipt"] = Value::Null;
    explicit["splits"][1]["same_code_count"] = json!(0);
    explicit["splits"][1]["provenance_class"] = json!("real_task");
    explicit["splits"][1]["exposure_status"] = json!("not_exposed");
    explicit["splits"][1]["disjoint_from"] = json!([]);
    explicit["splits"][1]["evaluation_points"] = json!([]);
    assert_eq!(
        minimal.request_digest,
        check(&explicit).request_digest,
        "semantic defaults must not change the digest"
    );

    // Non-default anchor fields do change it.
    let mut margin = minimal_anchor_claim();
    margin["anchor"]["non_inferiority"]["margin_pp"] = json!(11);
    assert_ne!(minimal.request_digest, check(&margin).request_digest);

    let mut measured = minimal_anchor_claim();
    measured["splits"][1]["measured_n"] = json!(6);
    assert_ne!(minimal.request_digest, check(&measured).request_digest);

    let mut point = minimal_anchor_claim();
    point["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(1);
    assert_ne!(minimal.request_digest, check(&point).request_digest);

    let mut provenance = minimal_anchor_claim();
    provenance["splits"][1]["provenance_class"] = json!("synthetic");
    assert_ne!(minimal.request_digest, check(&provenance).request_digest);

    // Numeric spelling and evaluation-point order are canonicalized.
    let mut float_margin = minimal_anchor_claim();
    float_margin["anchor"]["non_inferiority"]["margin_pp"] = json!(10.0);
    assert_eq!(minimal.request_digest, check(&float_margin).request_digest);

    let mut ordered_points = minimal_anchor_claim();
    ordered_points["splits"][1]["evaluation_points"] = json!(["baseline", "candidate"]);
    let mut reversed_points = minimal_anchor_claim();
    reversed_points["splits"][1]["evaluation_points"] = json!(["candidate", "baseline"]);
    assert_eq!(
        check(&ordered_points).request_digest,
        check(&reversed_points).request_digest,
        "evaluation-point order must not change the digest"
    );
}

#[test]
fn cli_reports_anchor_section_and_anchor_error_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "anchor.json", &anchor_claim());
    let path = path.to_str().expect("utf-8 path");
    let output = run(&["--res1-check", path, "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value = json_stdout(&output);
    assert_eq!(value["anchor"]["count"], 10);
    assert_eq!(value["anchor"]["min_anchor_n"], 5);
    assert_eq!(value["anchor"]["margin_pp"], 10.0);
    assert_eq!(value["anchor"]["method"], "tost");
    assert_eq!(value["anchor"]["rule"], "point_only_rejects");
    assert_eq!(value["anchor"]["status"], "ok");
    assert!(
        value["anchor"]["caps"]
            .as_array()
            .expect("anchor caps")
            .is_empty()
    );

    let mut regression = anchor_claim();
    regression["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    regression["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);
    let regression_path = write_claim(&dir, "regression.json", &regression);
    let regression_path = regression_path.to_str().expect("utf-8 path");
    let output = run(&["--res1-check", regression_path, "--json"]);
    assert_eq!(exit_code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], false);
    assert_eq!(value["effective_grade"], "REJECT");
    assert_eq!(value["anchor"]["status"], "rejected");
    assert!(
        value["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_ANCHOR_REGRESSION"),
        "JSON findings must name E_ANCHOR_REGRESSION"
    );

    let output = run(&["--res1-check", regression_path]);
    assert_eq!(exit_code(&output), 1);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("E_ANCHOR_REGRESSION"),
        "human output must name E_ANCHOR_REGRESSION:\n{stdout}"
    );
}

// ---------------------------------------------------------------------------
// Judge authority slice: optional `verifier.judge` in the v0.1 advisory role.
// ---------------------------------------------------------------------------

/// A compliant v0.1 judge block: advisory-only and an explicit independent
/// same-source status.
fn compliant_judge() -> Value {
    json!({"advisory_only": true, "same_source": false})
}

fn finding_codes(report: &CheckReport) -> Vec<&str> {
    report
        .findings
        .iter()
        .map(|finding| finding.code.as_str())
        .collect()
}

#[test]
fn judge_absent_regression() {
    let report = check(&claim());
    assert_eq!(
        report.request_digest, "0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8",
        "a claim without judge must keep the pinned legacy digest"
    );
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    // The digest pin is kept because `claim()` carries no anchor object; the
    // C2 declaration is now capped at C1 by the fail-closed anchor rule.
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(cap(&report, "anchor.not_modeled"), Some("C1"));
    assert_eq!(cap(&report, "profile"), Some("C3"));
    assert_eq!(cap(&report, "verifier.vi_level"), Some("C2"));
    assert_eq!(finding_codes(&report), vec!["W_ANCHOR_NOT_MODELED"]);
    assert!(
        !report
            .caps
            .iter()
            .any(|cap| cap.dimension.starts_with("judge.")),
        "no judge.* cap without judge: {:?}",
        report.caps
    );
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.code.starts_with("E_JUDGE_")),
        "no E_JUDGE_* finding without judge: {:?}",
        report.findings
    );
}

#[test]
fn judge_null_matches_absent() {
    let base = check(&claim());
    let mut with_null = claim();
    with_null["verifier"]["judge"] = Value::Null;
    let with_null = check(&with_null);
    assert_eq!(
        base.request_digest, with_null.request_digest,
        "judge: null must hash the same as an absent judge"
    );
    assert_eq!(base.valid, with_null.valid);
    assert_eq!(base.effective_grade, with_null.effective_grade);
    assert_eq!(base.caps.len(), with_null.caps.len());
    assert_eq!(finding_codes(&base), finding_codes(&with_null));
}

#[test]
fn judge_advisory_only_false_is_authority_violation() {
    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": false, "same_source": false});
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(
        report
            .findings
            .iter()
            .find(|finding| finding.code == "E_JUDGE_AUTHORITY")
            .map(|finding| finding.path.as_str()),
        Some("/verifier/judge/advisory_only")
    );
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(
        cap(&report, "judge.same_source"),
        None,
        "same_source=false is compliant, so no C cap"
    );
}

/// J-03 fail-closed encoding: `advisory_only` is required by the schema and
/// the checker does not load the schema, so a missing field is treated as a
/// JudgeAuthorityViolation rather than silently defaulting to true. The
/// fail-closed wording itself still awaits the owner signature on R1-7; this
/// test pins the implemented mechanical behavior.
#[test]
fn judge_advisory_only_absent_fails_closed() {
    let mut value = claim();
    value["verifier"]["judge"] = json!({"same_source": false});
    let report = check(&value);
    assert!(!report.valid);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.code == "E_JUDGE_AUTHORITY")
        .expect("missing advisory_only is E_JUDGE_AUTHORITY");
    assert_eq!(finding.path, "/verifier/judge/advisory_only");
    assert!(
        finding.message.contains("missing"),
        "message must distinguish missing from false: {}",
        finding.message
    );
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
    assert_eq!(report.effective_grade, "REJECT");
}

/// J-05 fail-closed encoding on improvement claims: `same_source` only feeds
/// the C-chain `judge.same_source` C1 cap, so an unreported value cannot be
/// checked there and is treated as a JudgeAuthorityViolation. The rule wording
/// still awaits the owner signature on R1-7; this test pins the implemented
/// mechanical behavior.
#[test]
fn judge_same_source_absent_fails_closed() {
    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": true});
    let report = check(&value);
    assert!(!report.valid);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.code == "E_JUDGE_AUTHORITY")
        .expect("missing same_source is E_JUDGE_AUTHORITY on an improvement claim");
    assert_eq!(finding.path, "/verifier/judge/same_source");
    assert!(
        finding.message.contains("missing"),
        "message must say the field is missing: {}",
        finding.message
    );
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
    assert_eq!(cap(&report, "judge.same_source"), None);
    assert_eq!(report.effective_grade, "REJECT");
}

/// The missing-`same_source` fail-closed rule is improvement-only: a
/// diagnostic claim has no C chain, so there is no `judge.same_source` cap to
/// protect, and J-05 is unsigned. A diagnostic claim with a compliant
/// advisory-only judge but no `same_source` stays valid and keeps its D grade.
#[test]
fn judge_same_source_absent_on_diagnostic_is_lenient() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["verifier"] = json!({
        "vq_status": "ADMITTED",
        "same_source": false,
        "vi_level": "VI2a",
        "judge": {"advisory_only": true},
    });
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_error(&report, "E_JUDGE_AUTHORITY"));
    assert_eq!(cap(&report, "judge.authority"), None);
    assert_eq!(cap(&report, "judge.same_source"), None);
    assert_eq!(report.effective_grade, "D1");
}

/// The authority REJECT and the `judge.same_source` C1 cap are independent:
/// `advisory_only=false` + `same_source=true` reports the authority error and
/// still records the C1 dimension, but `effective_grade` is REJECT.
#[test]
fn judge_authority_and_same_source_cap_coexist() {
    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": false, "same_source": true});
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
    assert_eq!(cap(&report, "judge.same_source"), Some("C1"));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.code == "E_JUDGE_AUTHORITY")
        .expect("advisory_only=false is E_JUDGE_AUTHORITY");
    assert_eq!(finding.path, "/verifier/judge/advisory_only");
}

#[test]
fn judge_shape_errors_are_typed() {
    let mut value = claim();
    value["verifier"]["judge"] = json!("advisory");
    let error = check_error(&value);
    assert!(
        error.contains("/verifier/judge"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": "true", "same_source": false});
    let error = check_error(&value);
    assert!(
        error.contains("/verifier/judge/advisory_only"),
        "unexpected error: {error}"
    );

    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": true, "same_source": 0});
    let error = check_error(&value);
    assert!(
        error.contains("/verifier/judge/same_source"),
        "unexpected error: {error}"
    );

    // A typed input error exits 1 and produces no report.
    let dir = TempDir::new().expect("temp dir");
    let path = write_claim(&dir, "judge-shape.json", &value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert!(
        output.stdout.is_empty(),
        "typed input errors must not print a report"
    );
}

#[test]
fn judge_same_source_true_caps_c1_without_invalidating() {
    let mut value = claim();
    value["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(cap(&report, "judge.same_source"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
    assert!(!has_error(&report, "E_JUDGE_AUTHORITY"));
}

#[test]
fn judge_compliant_adds_no_cap_or_finding() {
    let base = check(&claim());
    let mut value = claim();
    value["verifier"]["judge"] = compliant_judge();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(report.effective_grade, base.effective_grade);
    assert_eq!(finding_codes(&report), finding_codes(&base));
    assert_eq!(report.caps.len(), base.caps.len());
    assert!(
        !report
            .caps
            .iter()
            .any(|cap| cap.dimension.starts_with("judge.")),
        "a compliant judge adds no judge.* cap: {:?}",
        report.caps
    );
    assert_ne!(
        report.request_digest, base.request_digest,
        "judge presence and its two signals enter the digest"
    );
}

#[test]
fn judge_and_anchor_combination() {
    let mut value = anchor_claim();
    value["verifier"]["judge"] = compliant_judge();
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(
        report.effective_grade, "C2",
        "the anchor decides the grade; a compliant judge neither grants nor lowers it"
    );
    assert_eq!(anchor_section(&report).status, "ok");
    assert!(
        !report
            .caps
            .iter()
            .any(|cap| cap.dimension.starts_with("judge."))
    );

    // The same claim with a non-advisory judge is REJECT, overriding the
    // anchor outcome.
    value["verifier"]["judge"] = json!({"advisory_only": false, "same_source": false});
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(report.effective_grade, "REJECT");
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
}

#[test]
fn judge_and_verifier_same_source_caps_coexist() {
    let mut value = claim();
    value["verifier"]["same_source"] = json!(true);
    value["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(cap(&report, "verifier.same_source"), Some("C1"));
    assert_eq!(cap(&report, "judge.same_source"), Some("C1"));
    assert_eq!(report.effective_grade, "C1");
    assert_eq!(
        report
            .caps
            .iter()
            .filter(|cap| cap.dimension.ends_with("same_source"))
            .count(),
        2,
        "two independent same-source dimensions must coexist: {:?}",
        report.caps
    );
}

/// The advisory-only authority REJECT is family-neutral: `advisory_only=false`
/// is a JudgeAuthorityViolation on a diagnostic claim too. The missing
/// `same_source` rule is improvement-only (see
/// `judge_same_source_absent_on_diagnostic_is_lenient`), and
/// `judge.same_source=true` is a C-chain cap that diagnostic claims never
/// receive.
#[test]
fn judge_authority_is_family_neutral() {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["verifier"] = json!({
        "vq_status": "ADMITTED",
        "same_source": false,
        "vi_level": "VI2a",
        "judge": {"advisory_only": false, "same_source": false},
    });
    let report = check(&value);
    assert!(!report.valid);
    assert_eq!(cap(&report, "judge.authority"), Some("REJECT"));
    assert_eq!(report.effective_grade, "REJECT");

    // A same-source judge is a C-chain cap only, so diagnostic claims stay
    // valid and keep their D grade.
    value["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(cap(&report, "judge.same_source"), None);
    assert_eq!(report.effective_grade, "D1");
}

#[test]
fn judge_false_exits_1_and_caps_only_exits_0() {
    let dir = TempDir::new().expect("temp dir");

    let mut violation = claim();
    violation["verifier"]["judge"] = json!({"advisory_only": false, "same_source": false});
    let path = write_claim(&dir, "judge-violation.json", &violation);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], false);
    assert_eq!(value["effective_grade"], "REJECT");
    assert!(
        value["caps"]
            .as_array()
            .expect("caps")
            .iter()
            .any(|cap| cap["dimension"] == "judge.authority" && cap["cap"] == "REJECT"),
        "JSON caps must name judge.authority=REJECT"
    );
    assert!(
        value["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .any(|finding| finding["code"] == "E_JUDGE_AUTHORITY"),
        "JSON findings must name E_JUDGE_AUTHORITY"
    );

    let mut caps_only = claim();
    caps_only["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});
    let path = write_claim(&dir, "judge-caps-only.json", &caps_only);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], true);
    assert_eq!(value["effective_grade"], "C1");
    assert!(
        value["caps"]
            .as_array()
            .expect("caps")
            .iter()
            .any(|cap| cap["dimension"] == "judge.same_source" && cap["cap"] == "C1"),
        "JSON caps must name judge.same_source=C1"
    );
}

#[test]
fn judge_fields_change_request_digest() {
    let base = check(&claim());

    let mut compliant = claim();
    compliant["verifier"]["judge"] = compliant_judge();
    let compliant = check(&compliant);

    let mut non_advisory = claim();
    non_advisory["verifier"]["judge"] = json!({"advisory_only": false, "same_source": false});
    let non_advisory = check(&non_advisory);
    assert_ne!(
        compliant.request_digest, non_advisory.request_digest,
        "advisory_only is a digested signal"
    );

    let mut same_source = claim();
    same_source["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});
    assert_ne!(
        compliant.request_digest,
        check(&same_source).request_digest,
        "judge.same_source is a digested signal"
    );

    // Calibration contents and jvr never enter the digest; the identity
    // bindings below are asserted separately.
    let mut decorated = claim();
    decorated["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": {
            "gold_set": {"pairs": 50},
            "metrics": {"far": 0.03, "frr": 0.05},
            "thresholds": {"frozen_at": "2026-09-01"}
        }
    });
    assert_eq!(
        compliant.request_digest,
        check(&decorated).request_digest,
        "judge.calibration must not enter the digest"
    );

    // `verifier_id` and `calibration_id` are identity bindings and now enter
    // the digest; `visibility_receipt_digest` still does not.
    let mut verifier_id = claim();
    verifier_id["verifier"]["verifier_id"] = json!("verifier-1");
    assert_ne!(
        base.request_digest,
        check(&verifier_id).request_digest,
        "verifier_id is an identity binding and must enter the digest"
    );

    let mut calibration_id = claim();
    calibration_id["verifier"]["calibration_id"] = json!("calibration-1");
    assert_ne!(
        base.request_digest,
        check(&calibration_id).request_digest,
        "calibration_id is an identity binding and must enter the digest"
    );

    let mut visibility = claim();
    visibility["verifier"]["visibility_receipt_digest"] = json!("sha256:visibility");
    assert_eq!(
        base.request_digest,
        check(&visibility).request_digest,
        "visibility_receipt_digest is still not digested"
    );

    // Explicit null fields inside the judge object are absent by convention,
    // so they hash like the same field being omitted.
    let mut absent_same_source = claim();
    absent_same_source["verifier"]["judge"] = json!({"advisory_only": true});
    let mut null_same_source = claim();
    null_same_source["verifier"]["judge"] = json!({"advisory_only": true, "same_source": null});
    assert_eq!(
        check(&absent_same_source).request_digest,
        check(&null_same_source).request_digest,
        "a null judge field hashes like an absent one (both fail closed)"
    );
}

fn with_approval_grant(grant: Value) -> Value {
    let mut value = claim();
    value["change"]["approval_grant"] = grant;
    value
}

#[test]
fn approval_mode_default_parity() {
    // Absent, null and explicit `one_shot` are the same default.
    let base = check(&with_approval_grant(approval_grant()));
    let mut null_mode = approval_grant();
    null_mode["approval_mode"] = Value::Null;
    assert_eq!(
        base.request_digest,
        check(&with_approval_grant(null_mode)).request_digest,
        "a null approval_mode must hash like an absent one"
    );
    let mut one_shot = approval_grant();
    one_shot["approval_mode"] = json!("one_shot");
    assert_eq!(
        base.request_digest,
        check(&with_approval_grant(one_shot)).request_digest,
        "an explicit one_shot approval_mode must hash like the default"
    );

    // Every non-default mode changes the digest.
    for mode in ["allow_session", "policy_amendment", "standing_policy"] {
        let mut grant = approval_grant();
        grant["approval_mode"] = json!(mode);
        assert_ne!(
            base.request_digest,
            check(&with_approval_grant(grant)).request_digest,
            "approval_mode={mode} must enter the digest"
        );
    }
}

#[test]
fn verifier_identity_changes_digest() {
    let base = check(&claim());

    let mut verifier_id = claim();
    verifier_id["verifier"]["verifier_id"] = json!("verifier-1");
    assert_ne!(
        base.request_digest,
        check(&verifier_id).request_digest,
        "a present verifier_id must enter the digest"
    );

    let mut calibration_id = claim();
    calibration_id["verifier"]["calibration_id"] = json!("calibration-1");
    assert_ne!(
        base.request_digest,
        check(&calibration_id).request_digest,
        "a present calibration_id must enter the digest"
    );

    // Absent and null are the same identity default; the other verifier fields
    // are unchanged by this projection.
    let mut null_ids = claim();
    null_ids["verifier"]["verifier_id"] = Value::Null;
    null_ids["verifier"]["calibration_id"] = Value::Null;
    assert_eq!(
        base.request_digest,
        check(&null_ids).request_digest,
        "null verifier_id/calibration_id must hash like absent fields"
    );
}

#[test]
fn verifier_identity_shape_errors_are_typed() {
    let cases = [
        ("verifier_id", json!(""), "/verifier/verifier_id"),
        ("verifier_id", json!({}), "/verifier/verifier_id"),
        ("verifier_id", json!(0), "/verifier/verifier_id"),
        ("calibration_id", json!({}), "/verifier/calibration_id"),
        ("calibration_id", json!(0), "/verifier/calibration_id"),
    ];
    for (field, bad, pointer) in cases {
        let mut value = claim();
        value["verifier"][field] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "expected pointer {pointer}, got: {message}"
        );
    }

    // A non-empty verifier_id and any calibration_id string stay legal.
    let mut valid = claim();
    valid["verifier"]["verifier_id"] = json!("verifier-1");
    valid["verifier"]["calibration_id"] = json!("calibration-1");
    let report = check(&valid);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn calibration_id_has_no_min_length() {
    let base = check(&claim());
    let mut empty = claim();
    empty["verifier"]["calibration_id"] = json!("");
    let report = check(&empty);
    assert!(
        report.valid,
        "an empty calibration_id is schema-valid: {:?}",
        report.findings
    );
    assert_ne!(
        base.request_digest, report.request_digest,
        "a present empty calibration_id is still an identity binding and must enter the digest"
    );
}

#[test]
fn approval_mode_enum_errors_are_typed() {
    for bad in [json!("bogus"), json!("")] {
        let mut grant = approval_grant();
        grant["approval_mode"] = bad.clone();
        let message = invalid_claim_message(&with_approval_grant(grant));
        assert!(
            message.starts_with("/change/approval_grant/approval_mode: "),
            "approval_mode={bad} must fail at the mode pointer, got: {message}"
        );
    }

    // All four schema enum values, null and absent stay legal on d0.
    for mode in [
        "one_shot",
        "allow_session",
        "policy_amendment",
        "standing_policy",
    ] {
        let mut grant = approval_grant();
        grant["approval_mode"] = json!(mode);
        let report = check(&with_approval_grant(grant));
        assert!(
            report.valid,
            "approval_mode={mode} must stay schema-valid: {:?}",
            report.findings
        );
    }
    let mut null_mode = approval_grant();
    null_mode["approval_mode"] = Value::Null;
    assert!(check(&with_approval_grant(null_mode)).valid);
    assert!(check(&with_approval_grant(approval_grant())).valid);

    // On d1 the three non-one-shot values remain a finding, but a value
    // outside the enum is a typed parse error and never reaches that layer.
    let mut grant = approval_grant();
    grant["approval_mode"] = json!("bogus");
    let mut value = claim();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    value["change"]["external_anchor"] = json!(true);
    value["change"]["approval_grant"] = grant;
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/change/approval_grant/approval_mode: "),
        "unexpected error: {message}"
    );
    assert!(
        !message.contains("E_D1_APPROVAL_MODE"),
        "a typed parse error carries no finding code: {message}"
    );
}

#[test]
fn grant_ref_shape_errors_are_typed() {
    const BASE: &str = "/change/approval_grant/grant_ref";
    let cases = [
        (json!({}), format!("{BASE}/grant_id")),
        (
            json!({"grant_id": "grant-1"}),
            format!("{BASE}/grant_digest"),
        ),
        (
            json!({"grant_id": "grant-1", "grant_digest": "sha256:grant"}),
            format!("{BASE}/grant_version"),
        ),
        (json!({"grant_version": "v1"}), format!("{BASE}/grant_id")),
        (
            json!({"grant_id": null, "grant_digest": null, "grant_version": null}),
            format!("{BASE}/grant_id"),
        ),
        (
            json!({"grant_id": "", "grant_digest": "sha256:grant", "grant_version": "v1"}),
            format!("{BASE}/grant_id"),
        ),
        (
            json!({"grant_id": "grant-1", "grant_digest": "", "grant_version": "v1"}),
            format!("{BASE}/grant_digest"),
        ),
        (
            json!({"grant_id": "grant-1", "grant_digest": "sha256:grant", "grant_version": null}),
            format!("{BASE}/grant_version"),
        ),
        (
            json!({"grant_id": 1, "grant_digest": "sha256:grant", "grant_version": "v1"}),
            format!("{BASE}/grant_id"),
        ),
        (json!("raw-grant-ref"), BASE.to_string()),
        (json!(7), BASE.to_string()),
        (json!([]), BASE.to_string()),
    ];
    for (grant_ref, pointer) in cases {
        let mut grant = approval_grant();
        grant["grant_ref"] = grant_ref.clone();
        let message = invalid_claim_message(&with_approval_grant(grant));
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "grant_ref={grant_ref} must fail at {pointer}, got: {message}"
        );
    }
}

#[test]
fn grant_ref_unknown_keys_are_typed() {
    // `linkage` is a sibling of grant_ref; inside grant_ref it is unknown.
    let mut linkage_inside = approval_grant();
    linkage_inside["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
        "linkage": "dereferenced",
    });
    let message = invalid_claim_message(&with_approval_grant(linkage_inside));
    assert!(
        message.starts_with("/change/approval_grant/grant_ref/linkage: "),
        "unexpected error: {message}"
    );

    // The lexicographically first unknown key is the one reported.
    let mut two_unknown = approval_grant();
    two_unknown["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
        "zeta": true,
        "alpha": true,
    });
    let message = invalid_claim_message(&with_approval_grant(two_unknown));
    assert!(
        message.starts_with("/change/approval_grant/grant_ref/alpha: "),
        "unexpected error: {message}"
    );

    // The sibling `linkage` is enum-checked but not projected, so a legal
    // value hashes like the grant without it.
    let mut granted = approval_grant();
    granted["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
    });
    let granted = check(&with_approval_grant(granted));
    let mut sibling = approval_grant();
    sibling["linkage"] = json!("dereferenced");
    sibling["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
    });
    assert_eq!(
        granted.request_digest,
        check(&with_approval_grant(sibling)).request_digest,
        "approval_grant.linkage is enum-checked only and must not enter the digest"
    );

    let mut bad_linkage = approval_grant();
    bad_linkage["linkage"] = json!("bogus");
    let message = invalid_claim_message(&with_approval_grant(bad_linkage));
    assert!(
        message.starts_with("/change/approval_grant/linkage: "),
        "unexpected error: {message}"
    );
}

#[test]
fn approval_grant_unknown_keys_are_typed() {
    // `$defs/approval_grant` closes the object. A misspelled identity key must
    // not fall back to the `one_shot` default or slip past the digest: both
    // typos are typed errors at the escaped pointer.
    for key in ["approvalMode", "grantRef"] {
        let mut grant = approval_grant();
        grant[key] = json!("allow_session");
        let message = invalid_claim_message(&with_approval_grant(grant));
        let pointer = format!("/change/approval_grant/{key}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown approval_grant key {key} must fail at {pointer}, got: {message}"
        );
    }

    // The lexicographically first unknown key is the one reported.
    let mut two_unknown = approval_grant();
    two_unknown["zeta"] = json!(true);
    two_unknown["alpha"] = json!(true);
    let message = invalid_claim_message(&with_approval_grant(two_unknown));
    assert!(
        message.starts_with("/change/approval_grant/alpha: "),
        "unexpected error: {message}"
    );

    // Unknown-key pointers are RFC 6901-escaped so they stay resolvable.
    for (key, escaped) in [("a/b", "a~1b"), ("a~b", "a~0b")] {
        let mut grant = approval_grant();
        grant[key] = json!(true);
        let message = invalid_claim_message(&with_approval_grant(grant));
        let pointer = format!("/change/approval_grant/{escaped}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown key {key} must be reported at {pointer}, got: {message}"
        );
    }

    // Every schema property remains accepted on a d0 claim.
    let mut complete = approval_grant();
    complete["approval_mode"] = json!("one_shot");
    complete["linkage"] = json!("dereferenced");
    complete["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
    });
    let report = check(&with_approval_grant(complete));
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn verifier_unknown_keys_are_typed() {
    // `$defs/verifier` closes the object. A misspelled identity key would
    // otherwise be dropped and the claim would keep the digest of one without
    // the binding.
    for key in ["verifierId", "calibrationId"] {
        let mut value = claim();
        value["verifier"][key] = json!("identity-typo");
        let message = invalid_claim_message(&value);
        let pointer = format!("/verifier/{key}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown verifier key {key} must fail at {pointer}, got: {message}"
        );
    }

    // The lexicographically first unknown key is the one reported, and the
    // pointer escapes RFC 6901 metacharacters.
    let mut two_unknown = claim();
    two_unknown["verifier"]["zeta"] = json!(true);
    two_unknown["verifier"]["a/b"] = json!(true);
    let message = invalid_claim_message(&two_unknown);
    assert!(
        message.starts_with("/verifier/a~1b: "),
        "unexpected error: {message}"
    );

    // Every schema-declared verifier property is still accepted.
    let mut complete = claim();
    complete["verifier"]["verifier_id"] = json!("verifier-1");
    complete["verifier"]["calibration_id"] = json!("calibration-1");
    complete["verifier"]["jvr"] = json!({"diagnostic_only": true});
    complete["verifier"]["visibility_receipt_digest"] = Value::Null;
    let report = check(&complete);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
}

#[test]
fn judge_unknown_keys_are_typed() {
    // `$defs/verifier.properties.judge` closes the judge object, and its
    // `calibration` closes the calibration object. A misspelled key at either
    // level must be a typed parse error: silently dropping it would leave a
    // report and a digest behind for a claim that carries an unintended field.
    let compliant_judge = json!({"advisory_only": true, "same_source": false});

    for key in ["bogus", "verifierId"] {
        let mut value = claim();
        value["verifier"]["judge"] = compliant_judge.clone();
        value["verifier"]["judge"][key] = json!(true);
        let message = invalid_claim_message(&value);
        let pointer = format!("/verifier/judge/{key}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown judge key {key} must fail at {pointer}, got: {message}"
        );
        assert!(
            message.contains(&format!("unknown field `{key}` in verifier.judge")),
            "the message must name verifier.judge, got: {message}"
        );
    }

    // The lexicographically first unknown judge key is the one reported, and
    // the pointer escapes RFC 6901 metacharacters.
    let mut two_unknown = claim();
    two_unknown["verifier"]["judge"] = compliant_judge.clone();
    two_unknown["verifier"]["judge"]["zeta"] = json!(true);
    two_unknown["verifier"]["judge"]["a/b"] = json!(true);
    let message = invalid_claim_message(&two_unknown);
    assert!(
        message.starts_with("/verifier/judge/a~1b: "),
        "unexpected error: {message}"
    );
    assert!(
        message.contains("in verifier.judge"),
        "unexpected error: {message}"
    );

    // A calibration-level unknown key is reported below the calibration
    // object, not as a judge key.
    let mut calibration_unknown = claim();
    calibration_unknown["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": {
            "gold_set": {},
            "metrics": {},
            "thresholds": {},
            "bogus": 1
        }
    });
    let message = invalid_claim_message(&calibration_unknown);
    assert!(
        message.starts_with("/verifier/judge/calibration/bogus: "),
        "unexpected error: {message}"
    );
    assert!(
        message.contains("unknown field `bogus` in verifier.judge.calibration"),
        "the message must name verifier.judge.calibration, got: {message}"
    );

    // Calibration pointers are RFC 6901-escaped too.
    for (key, escaped) in [("a/b", "a~1b"), ("a~b", "a~0b")] {
        let mut value = claim();
        value["verifier"]["judge"] = compliant_judge.clone();
        value["verifier"]["judge"]["calibration"] = json!({"gold_set": {}});
        value["verifier"]["judge"]["calibration"][key] = json!(true);
        let message = invalid_claim_message(&value);
        let pointer = format!("/verifier/judge/calibration/{escaped}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown calibration key {key} must be reported at {pointer}, got: {message}"
        );
    }

    // `calibration: null`, an absent calibration and an empty calibration
    // object are all the same opt-in boundary: valid and digest-identical to a
    // compliant judge that never carried a calibration key.
    let mut bare = claim();
    bare["verifier"]["judge"] = compliant_judge.clone();
    let bare = check(&bare);
    assert!(bare.valid, "unexpected findings: {:?}", bare.findings);

    let mut with_null = claim();
    with_null["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": null
    });
    let with_null = check(&with_null);
    assert!(
        with_null.valid,
        "unexpected findings: {:?}",
        with_null.findings
    );
    assert_eq!(
        bare.request_digest, with_null.request_digest,
        "calibration: null must hash like an absent calibration"
    );

    let mut with_empty = claim();
    with_empty["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": {}
    });
    let with_empty = check(&with_empty);
    assert!(
        with_empty.valid,
        "unexpected findings: {:?}",
        with_empty.findings
    );
    assert_eq!(
        bare.request_digest, with_empty.request_digest,
        "an empty calibration must hash like an absent calibration"
    );

    // Every schema-declared calibration key is accepted and still never enters
    // the digest.
    let mut declared = claim();
    declared["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": {
            "gold_set": {"pairs": 50},
            "metrics": {"far": 0.03, "frr": 0.05},
            "thresholds": {"frozen_at": "2026-09-01"}
        }
    });
    let declared = check(&declared);
    assert!(
        declared.valid,
        "unexpected findings: {:?}",
        declared.findings
    );
    assert_eq!(
        bare.request_digest, declared.request_digest,
        "judge.calibration contents must not enter the digest"
    );

    // CLI: a judge-level unknown key is a pre-report typed error (exit 1,
    // empty stdout, pointer on stderr).
    let dir = TempDir::new().expect("temp dir");
    let mut cli_value = claim();
    cli_value["verifier"]["judge"] = compliant_judge;
    cli_value["verifier"]["judge"]["bogus"] = json!(true);
    let path = write_claim(&dir, "judge-unknown.json", &cli_value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert!(
        output.stdout.is_empty(),
        "a typed pre-report error must not write a res1-check-1 report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("/verifier/judge/bogus"),
        "stderr must carry the judge pointer: {stderr}"
    );
}

#[test]
fn judge_calibration_shape_is_typed() {
    // The schema types `calibration` as `[object, null]`, so a present non-null
    // scalar/array must be a typed error instead of a value the checker
    // silently ignores. This pins the shape check against a future regression
    // back to `and_then(Value::as_object)`.
    for value in [json!("x"), json!([{"bogus": 1}]), json!(1), json!(true)] {
        let mut claim_value = claim();
        claim_value["verifier"]["judge"] = json!({
            "advisory_only": true,
            "same_source": false,
            "calibration": value,
        });
        let message = invalid_claim_message(&claim_value);
        assert!(
            message.starts_with("/verifier/judge/calibration: "),
            "non-object calibration must fail at /verifier/judge/calibration, got: {message}"
        );
        assert!(
            message.contains("must be a JSON object or null"),
            "unexpected error: {message}"
        );
    }

    // The three declared members are `[object, null]` too: a present non-null
    // non-object is a typed error below the calibration object.
    for key in ["gold_set", "metrics", "thresholds"] {
        for value in [json!("x"), json!([]), json!(0), json!(false)] {
            let mut calibration = serde_json::Map::new();
            calibration.insert(key.to_string(), value);
            let mut claim_value = claim();
            claim_value["verifier"]["judge"] = json!({
                "advisory_only": true,
                "same_source": false,
                "calibration": Value::Object(calibration),
            });
            let message = invalid_claim_message(&claim_value);
            let pointer = format!("/verifier/judge/calibration/{key}");
            assert!(
                message.starts_with(&format!("{pointer}: ")),
                "non-object calibration.{key} must fail at {pointer}, got: {message}"
            );
            assert!(
                message.contains(&format!(
                    "`calibration.{key}` must be a JSON object or null"
                )),
                "unexpected error: {message}"
            );
        }
    }

    // Explicit null members are schema-valid and stay digest-neutral.
    let mut bare = claim();
    bare["verifier"]["judge"] = json!({"advisory_only": true, "same_source": false});
    let bare = check(&bare);
    let mut null_members = claim();
    null_members["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": {"gold_set": null, "metrics": null, "thresholds": null},
    });
    let null_members = check(&null_members);
    assert!(
        null_members.valid,
        "unexpected findings: {:?}",
        null_members.findings
    );
    assert_eq!(
        bare.request_digest, null_members.request_digest,
        "null calibration members must hash like an absent calibration"
    );

    // CLI: a non-object calibration is a pre-report typed error (exit 1,
    // empty stdout, pointer on stderr).
    let dir = TempDir::new().expect("temp dir");
    let mut cli_value = claim();
    cli_value["verifier"]["judge"] = json!({
        "advisory_only": true,
        "same_source": false,
        "calibration": "x",
    });
    let path = write_claim(&dir, "judge-calibration-shape.json", &cli_value);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 1);
    assert!(
        output.stdout.is_empty(),
        "a typed pre-report error must not write a res1-check-1 report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("/verifier/judge/calibration"),
        "stderr must carry the calibration pointer: {stderr}"
    );
}

#[test]
fn grant_ref_unknown_key_pointers_are_escaped() {
    // RFC 6901: `~` -> `~0`, `/` -> `~1`. An unescaped key would produce a
    // pointer that points at a nested location instead of the offending key.
    for (key, escaped) in [("a/b", "a~1b"), ("a~b", "a~0b"), ("~1/x", "~01~1x")] {
        let mut inner = serde_json::Map::new();
        inner.insert("grant_id".to_string(), json!("grant-1"));
        inner.insert("grant_digest".to_string(), json!("sha256:grant"));
        inner.insert("grant_version".to_string(), json!("v1"));
        inner.insert(key.to_string(), json!(true));
        let mut grant = approval_grant();
        grant["grant_ref"] = Value::Object(inner);
        let message = invalid_claim_message(&with_approval_grant(grant));
        let pointer = format!("/change/approval_grant/grant_ref/{escaped}");
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unknown grant_ref key {key} must be reported at {pointer}, got: {message}"
        );
    }
}

#[test]
fn grant_ref_projection() {
    let base = check(&with_approval_grant(approval_grant()));

    // A complete grant_ref object is an identity binding and changes the digest.
    let mut granted = approval_grant();
    granted["grant_ref"] = json!({
        "grant_id": "grant-1",
        "grant_digest": "sha256:grant",
        "grant_version": "v1",
    });
    let granted = check(&with_approval_grant(granted));
    assert_ne!(base.request_digest, granted.request_digest);

    // An absent and a null outer grant_ref are the same default.
    let mut null_ref = approval_grant();
    null_ref["grant_ref"] = Value::Null;
    assert_eq!(
        base.request_digest,
        check(&with_approval_grant(null_ref)).request_digest,
        "a null grant_ref must hash like an absent one"
    );

    // Malformed references are typed errors, not silently projected values.
    for grant_ref in [
        json!({"grant_id": "grant-1", "grant_digest": "sha256:grant"}),
        json!({"grant_id": "grant-1", "grant_digest": "sha256:grant", "grant_version": null}),
        json!({"grant_id": "grant-1", "grant_digest": "sha256:grant", "grant_version": "v1", "unknown": true}),
        json!("raw-grant-ref"),
    ] {
        let mut grant = approval_grant();
        grant["grant_ref"] = grant_ref;
        let message = invalid_claim_message(&with_approval_grant(grant));
        assert!(
            message.starts_with("/change/approval_grant/grant_ref"),
            "malformed grant_ref must be a typed error under grant_ref: {message}"
        );
    }
}

#[test]
fn legacy_pins_unchanged() {
    assert_eq!(
        check(&claim()).request_digest,
        "0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8",
        "the base claim without the four identity fields must keep its pinned digest"
    );
    for text in [
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/res1_claim_v0.json"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/res1_claim_system_v0.json"
        )),
    ] {
        let fixture: Value = serde_json::from_str(text).expect("fixture parses");
        assert_eq!(
            check(&fixture).request_digest,
            "a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80",
            "a fixture without the four identity fields must keep its pinned digest"
        );
    }

    // All four identity fields present and schema-valid. The pin was captured
    // from the pre-validation parser, so the parse checks must not move a
    // legal claim's digest.
    let mut identity = claim();
    identity["change"]["approval_grant"] = json!({
        "owner": "owner-1",
        "scope": "d1 diagnoser/proposer policy",
        "max_uses": 1,
        "expires_at": "2027-11-01",
        "rollback_ref": "rollback-1",
        "approval_mode": "allow_session",
        "grant_ref": {
            "grant_id": "grant-1",
            "grant_digest": "sha256:grant",
            "grant_version": "v1",
        },
    });
    identity["verifier"]["verifier_id"] = json!("verifier-1");
    identity["verifier"]["calibration_id"] = json!("calibration-1");
    assert_eq!(
        check(&identity).request_digest,
        "53327f12156ee913f9ff39e113b3b535b08dfc7486e1ceab830fce5ac2d2c24c",
        "four present schema-valid identity fields must keep their pinned digest"
    );
}

/// `jvr` is explicitly deferred in this batch: J-09 (the error code and cap
/// level for a non-diagnostic JVR) is unsigned, and implementing it requires
/// a same-batch schema change that adds `diagnostic_only` and rewrites the
/// `--res1-check does not read it` description. The schema still says the
/// checker does not read `jvr`, so this test records the agreed no-op, not an
/// enforcement of design §5.8. When the owner signs J-09 this test flips to
/// the `E_JVR_NOT_DIAGNOSTIC` + `jvr.diagnostic_only` REJECT negative, and the
/// schema changes in that same batch.
#[test]
fn jvr_is_still_not_read() {
    let base = check(&claim());
    let mut with_jvr = claim();
    with_jvr["verifier"]["jvr"] = json!({"diagnostic_only": false});
    let report = check(&with_jvr);
    assert_eq!(
        base.request_digest, report.request_digest,
        "jvr must not enter the digest in this batch"
    );
    assert_eq!(base.valid, report.valid);
    assert_eq!(base.effective_grade, report.effective_grade);
    assert_eq!(base.caps.len(), report.caps.len());
    assert_eq!(finding_codes(&base), finding_codes(&report));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.code.starts_with("E_JVR_"))
    );
    assert!(
        !report
            .caps
            .iter()
            .any(|cap| cap.dimension.starts_with("jvr."))
    );
}

#[test]
fn defeater_target_ref_can_address_the_judge_block() {
    // Defeaters resolve against the same normalized view that feeds
    // request_digest, so a new claim can point at the projected judge field.
    let mut value = claim();
    value["verifier"]["judge"] = compliant_judge();
    value["defeaters"] = json!([defeater(
        "d-judge",
        "/verifier/judge/advisory_only",
        "active"
    )]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert!(!has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));

    // A claim without judge keeps its previous behavior: the pointer does not
    // resolve because nothing is projected into the normalized verifier.
    let mut absent = claim();
    absent["defeaters"] = json!([defeater(
        "d-judge",
        "/verifier/judge/advisory_only",
        "active"
    )]);
    let report = check(&absent);
    assert!(has_error(&report, "E_DEFEATER_TARGET_UNRESOLVED"));
}

#[test]
fn jvr_shape_is_typed() {
    // `jvr` is shape-checked only in this batch: absent, null and any object
    // are legal; every other JSON type is a typed parse error.
    for bad in [
        json!("diagnostic_only"),
        json!([{"diagnostic_only": true}]),
        json!(7),
        json!(false),
    ] {
        let mut value = claim();
        value["verifier"]["jvr"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/verifier/jvr: "),
            "jvr must fail at /verifier/jvr, got: {message}"
        );
        assert!(
            message.contains("verifier.jvr must be an object"),
            "unexpected message: {message}"
        );
    }

    let base = check(&claim());

    // The object contents are not read: an arbitrary object is legal, adds no
    // finding or cap, and never enters the digest.
    let mut object_jvr = claim();
    object_jvr["verifier"]["jvr"] = json!({
        "diagnostic_only": false,
        "nested": {"any": ["content", null, 3]},
    });
    let report = check(&object_jvr);
    assert_eq!(
        report.request_digest, base.request_digest,
        "jvr objects must not enter the digest"
    );
    assert_eq!(cap_pairs(&report), cap_pairs(&base));
    assert_eq!(finding_triples(&report), finding_triples(&base));

    // An explicit null and an absent jvr share the digest.
    let mut null_jvr = claim();
    null_jvr["verifier"]["jvr"] = Value::Null;
    assert_eq!(check(&null_jvr).request_digest, base.request_digest);
}

#[test]
fn visibility_receipt_digest_shape_is_typed() {
    for bad in [
        json!(0),
        json!({"digest": "sha256:receipt"}),
        json!(["sha256:receipt"]),
        json!(true),
    ] {
        let mut value = claim();
        value["verifier"]["visibility_receipt_digest"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/verifier/visibility_receipt_digest: "),
            "visibility_receipt_digest must fail at its pointer, got: {message}"
        );
        assert!(
            message.contains("verifier.visibility_receipt_digest must be a string"),
            "unexpected message: {message}"
        );
    }

    let base = check(&claim());

    // The schema sets no minLength: an empty string is legal, and no string
    // value enters the digest.
    for good in ["", "sha256:receipt"] {
        let mut value = claim();
        value["verifier"]["visibility_receipt_digest"] = json!(good);
        assert_eq!(
            check(&value).request_digest,
            base.request_digest,
            "visibility_receipt_digest must not enter the digest"
        );
    }

    let mut null_receipt = claim();
    null_receipt["verifier"]["visibility_receipt_digest"] = Value::Null;
    assert_eq!(check(&null_receipt).request_digest, base.request_digest);
}

#[test]
fn supersedes_shape_is_typed() {
    for bad in [
        json!(7),
        json!(["claim-000"]),
        json!({"claim_id": "claim-000"}),
        json!(true),
    ] {
        let mut value = claim();
        value["supersedes"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/supersedes: "),
            "supersedes must fail at /supersedes, got: {message}"
        );
        assert!(
            message.contains("field `supersedes` must be a string"),
            "unexpected message: {message}"
        );
    }

    // The schema only declares minLength 1; the checker is deliberately
    // stricter and rejects every ECMA-262 whitespace-only string.
    for blank in ["", " ", "\t\n", "\u{00A0}", "\u{2005}", "\u{FEFF}"] {
        let mut value = claim();
        value["supersedes"] = json!(blank);
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/supersedes: "),
            "blank supersedes must fail at /supersedes, got: {message}"
        );
        assert!(
            message.contains("non-whitespace"),
            "unexpected message: {message}"
        );
    }

    let base = check(&claim());

    let mut with_supersedes = claim();
    with_supersedes["supersedes"] = json!("claim-000");
    let report = check(&with_supersedes);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_eq!(
        report.request_digest, base.request_digest,
        "supersedes must not enter the digest"
    );

    // A self-reference stays legal in this batch.
    let mut self_supersedes = claim();
    self_supersedes["supersedes"] = json!("claim-001");
    let self_report = check(&self_supersedes);
    assert!(
        self_report.valid,
        "unexpected findings: {:?}",
        self_report.findings
    );
    assert_eq!(self_report.request_digest, base.request_digest);

    // An explicit null and an absent supersedes share the digest.
    let mut null_supersedes = claim();
    null_supersedes["supersedes"] = Value::Null;
    assert_eq!(check(&null_supersedes).request_digest, base.request_digest);

    // `supersedes` is not part of the normalized view, so a defeater that
    // targets `/supersedes` stays unresolved.
    let mut targeted = claim();
    targeted["supersedes"] = json!("claim-000");
    targeted["defeaters"] = json!([defeater("d-supersedes", "/supersedes", "active")]);
    assert!(has_error(&check(&targeted), "E_DEFEATER_TARGET_UNRESOLVED"));
}

// ---------------------------------------------------------------------------
// Schema closure and root shape gates (2026-12-19 batch): defeaters/re_grade/
// re_assessment unknown keys are typed; transfer_edges/evidence_refs/plan_ref
// are shape-checked only and never enter the digest.
// ---------------------------------------------------------------------------

#[test]
fn defeater_unknown_keys_are_typed() {
    // The schema closes `defeater_active` with `unevaluatedProperties: false`.
    let mut value = claim();
    let mut entry = defeater("d-1", "/declared_grade", "active");
    entry["resolution_note"] = json!("misspelled extension");
    value["defeaters"] = json!([entry]);
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/defeaters/0/resolution_note: "),
        "unexpected pointer: {message}"
    );
    assert!(
        message.contains("unknown field `resolution_note` in defeater"),
        "unexpected message: {message}"
    );

    // The lexicographically first unknown key wins and the pointer escapes
    // `/` and `~` per RFC 6901.
    let mut value = claim();
    let mut entry = defeater("d-1", "/declared_grade", "active");
    entry["zeta"] = json!(1);
    entry["a/b~c"] = json!(2);
    value["defeaters"] = json!([entry]);
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/defeaters/0/a~1b~0c: "),
        "unexpected pointer: {message}"
    );

    // The pointer names the offending array index.
    let mut value = claim();
    let mut second = defeater("d-2", "/declared_grade", "active");
    second["extra"] = json!(true);
    value["defeaters"] = json!([defeater("d-1", "/declared_grade", "active"), second]);
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/defeaters/1/extra: "),
        "unexpected pointer: {message}"
    );

    // All eight declared keys are accepted, including the deprecated `status`
    // alias; the canonical target's `declared_status` is not a declared key of
    // the active schema and stays unknown.
    let mut value = claim();
    value["defeaters"] = json!([defeater("d-1", "/declared_grade", "active")]);
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    let mut value = claim();
    let mut entry = defeater("d-1", "/declared_grade", "active");
    entry["declared_status"] = json!("active");
    value["defeaters"] = json!([entry]);
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/defeaters/0/declared_status: "),
        "unexpected pointer: {message}"
    );

    // Non-object items keep their existing finding path: a report is still
    // produced instead of a typed parse error.
    let mut value = claim();
    value["defeaters"] = json!([5]);
    assert!(has_error(&check(&value), "E_DEFEATER_FIELD"));
}

#[test]
fn re_grade_unknown_keys_are_typed() {
    let mut value = claim();
    value["re_grade"] = json!({
        "from": "C2",
        "to": "C1",
        "rule_version": "rules-1",
        "reason": "misspelled extension",
    });
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/re_grade/reason: "),
        "unexpected pointer: {message}"
    );
    assert!(
        message.contains("unknown field `reason` in re_grade"),
        "unexpected message: {message}"
    );

    // A legal re_grade keeps its findings-based semantics and its digest
    // projection (the three known keys are hashed).
    let mut value = claim();
    value["re_grade"] = json!({"from": "C2", "to": "C1", "rule_version": "rules-1"});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    assert_ne!(report.request_digest, check(&claim()).request_digest);

    // Non-object shapes keep their existing finding path; null stays legal
    // and shares the absent digest.
    let mut value = claim();
    value["re_grade"] = json!(5);
    assert!(has_error(&check(&value), "E_REGRADE_FIELD"));
    let mut value = claim();
    value["re_grade"] = Value::Null;
    assert_eq!(check(&value).request_digest, check(&claim()).request_digest);
}

#[test]
fn re_assessment_unknown_keys_are_typed() {
    let mut value = claim();
    value["re_assessment"] = json!({
        "trigger": "new evidence",
        "evidence_refs": ["evidence-1"],
        "extra": true,
    });
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/re_assessment/extra: "),
        "unexpected pointer: {message}"
    );
    assert!(
        message.contains("unknown field `extra` in re_assessment"),
        "unexpected message: {message}"
    );

    // A legal re_assessment stays valid; the mutual exclusion with re_grade
    // is unchanged.
    let mut value = claim();
    value["re_assessment"] = json!({"trigger": "new evidence", "evidence_refs": ["evidence-1"]});
    let report = check(&value);
    assert!(report.valid, "unexpected findings: {:?}", report.findings);
    let mut value = claim();
    value["re_grade"] = json!({"from": "C2", "to": "C1", "rule_version": "rules-1"});
    value["re_assessment"] = json!({"trigger": "new evidence", "evidence_refs": ["evidence-1"]});
    assert!(has_error(&check(&value), "E_REGRADE_CONFLICT"));

    // Non-object shapes keep their existing finding path; null stays legal.
    let mut value = claim();
    value["re_assessment"] = json!([]);
    assert!(has_error(&check(&value), "E_REASSESSMENT_FIELD"));
    let mut value = claim();
    value["re_assessment"] = Value::Null;
    assert_eq!(check(&value).request_digest, check(&claim()).request_digest);
}

#[test]
fn transfer_edges_shape_is_typed() {
    for bad in [json!(5), json!("edge"), json!({}), json!(true)] {
        let mut value = claim();
        value["transfer_edges"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/transfer_edges: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `transfer_edges` must be an array of objects or null"),
            "unexpected message: {message}"
        );
    }
    for (bad, pointer) in [
        (json!([1]), "/transfer_edges/0"),
        (json!([null]), "/transfer_edges/0"),
        (json!(["edge"]), "/transfer_edges/0"),
        (json!([{}, {"from": "gate-1"}, 3]), "/transfer_edges/2"),
    ] {
        let mut value = claim();
        value["transfer_edges"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("transfer_edges entries must be JSON objects"),
            "unexpected message: {message}"
        );
    }

    // Contents are not read: any object entries are legal, add no finding or
    // cap, and never enter the digest. Absent and null share the digest.
    let base = check(&claim());
    for good in [
        json!([]),
        json!([{"from": "gate-1", "to": "anchor-1"}]),
        json!([{"any": ["content", 3, null]}, {}]),
    ] {
        let mut value = claim();
        value["transfer_edges"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "transfer_edges must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["transfer_edges"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn evidence_refs_shape_is_typed() {
    for bad in [json!(5), json!("evidence-1"), json!({}), json!(true)] {
        let mut value = claim();
        value["evidence_refs"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/evidence_refs: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `evidence_refs` must be an array of strings or null"),
            "unexpected message: {message}"
        );
    }
    for (bad, pointer) in [
        (json!([1]), "/evidence_refs/0"),
        (json!([null]), "/evidence_refs/0"),
        (json!([""]), "/evidence_refs/0"),
        (json!(["evidence-1", ""]), "/evidence_refs/1"),
        (json!(["evidence-1", {}]), "/evidence_refs/1"),
    ] {
        let mut value = claim();
        value["evidence_refs"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("evidence_refs entries must be non-empty strings"),
            "unexpected message: {message}"
        );
    }

    // The gate is schema-faithful `minLength: 1`, not the stricter ECMA-262
    // `\S` rule used for identity fields: a whitespace-only entry is legal.
    // Values are never read and never enter the digest.
    let base = check(&claim());
    for good in [
        json!([]),
        json!(["evidence-1"]),
        json!([" "]),
        json!(["a", "b"]),
    ] {
        let mut value = claim();
        value["evidence_refs"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "evidence_refs must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["evidence_refs"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn plan_ref_shape_is_typed() {
    for bad in [json!(5), json!("plan-1"), json!([]), json!(true)] {
        let mut value = claim();
        value["plan_ref"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/plan_ref: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `plan_ref` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_s2 contents are not read: any object is legal, adds no
    // finding or cap, and never enters the digest. Absent and null share the
    // digest.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"schema_version": "res1-plan-2", "request": {"endpoint": "binary"}}),
        json!({"bogus": [1, null, "content"]}),
    ] {
        let mut value = claim();
        value["plan_ref"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "plan_ref must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["plan_ref"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn evidence_grade_shape_is_typed() {
    for bad in [json!(5), json!("C1"), json!([]), json!(true)] {
        let mut value = claim();
        value["evidence_grade"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/evidence_grade: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `evidence_grade` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The deprecated alias declares no properties: any object is legal, is
    // never read as a grade/evidence source, and never enters the digest.
    // Absent and null share the digest.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"claim_grade": "C1", "evidence_level": "production"}),
        json!({"bogus": [1, null, "content"]}),
    ] {
        let mut value = claim();
        value["evidence_grade"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "evidence_grade must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["evidence_grade"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);

    // A nested evidence_grade still cannot replace the flat required fields:
    // the rejection comes from the missing /declared_grade, not the gate.
    let mut value = claim();
    value
        .as_object_mut()
        .expect("claim is an object")
        .remove("declared_grade");
    value["evidence_grade"] = json!({"claim_grade": "C2", "evidence_level": "production"});
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/declared_grade: "),
        "unexpected pointer: {message}"
    );

    // The older gates keep their priority: a claim violating both an old and
    // a new gate reports the old pointer first.
    let mut value = claim();
    value["transfer_edges"] = json!(5);
    value["evidence_grade"] = json!(5);
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/transfer_edges: "),
        "unexpected pointer: {message}"
    );
}

#[test]
fn standard_shape_is_typed() {
    for bad in [json!(5), json!({}), json!([]), json!(true)] {
        let mut value = claim();
        value["standard"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/standard: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `standard` must be a string or null"),
            "unexpected message: {message}"
        );
    }

    // The enum and default are pending_owner_signature: any string is legal,
    // including empty and non-enum values; no default is applied, no
    // draft-posture semantics run, and the value never enters the digest.
    // Absent and null share the digest.
    let base = check(&claim());
    for good in [
        json!("res0"),
        json!("res1-draft"),
        json!("res1-0.1"),
        json!(""),
        json!("not_an_enum_value"),
    ] {
        let mut value = claim();
        value["standard"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "standard must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["standard"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn status_shape_is_typed() {
    for bad in [json!(5), json!({}), json!([]), json!(true)] {
        let mut value = claim();
        value["status"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/status: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `status` must be a string or null"),
            "unexpected message: {message}"
        );
    }

    // The enum, default and lifecycle semantics are pending_owner_signature:
    // any string is legal, including empty, non-enum and `revoked` values.
    // The gate acts on the root key only; `defeaters[].status` keeps its
    // consumed enum path. The value never enters the digest; absent and null
    // share the digest.
    let base = check(&claim());
    for good in [
        json!("proposed"),
        json!("measured"),
        json!("revoked"),
        json!(""),
        json!("not_an_enum_value"),
    ] {
        let mut value = claim();
        value["status"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "status must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["status"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn prereg_id_shape_is_typed() {
    for bad in [json!(5), json!({}), json!([]), json!(true)] {
        let mut value = claim();
        value["prereg_id"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/prereg_id: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `prereg_id` must be a string"),
            "unexpected message: {message}"
        );
    }
    // The schema's minLength: 1 makes an empty string a typed error.
    let mut value = claim();
    value["prereg_id"] = json!("");
    let message = invalid_claim_message(&value);
    assert!(
        message.starts_with("/prereg_id: "),
        "unexpected pointer: {message}"
    );
    assert!(
        message.contains("field `prereg_id` must be a non-empty string"),
        "unexpected message: {message}"
    );

    // No ECMA-262 `\S` tightening (the evidence_refs precedent): a
    // whitespace-only value is legal. The gate acts on the root key only;
    // `anchor.non_inferiority.prereg.prereg_id` keeps its consumed path. The
    // value never enters the digest; absent and null share the digest.
    let base = check(&claim());
    for good in [json!("prereg-1"), json!(" ")] {
        let mut value = claim();
        value["prereg_id"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "prereg_id must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["prereg_id"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn caveats_shape_is_typed() {
    for bad in [json!(5), json!("caveat"), json!({}), json!(true)] {
        let mut value = claim();
        value["caveats"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/caveats: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `caveats` must be an array of strings or null"),
            "unexpected message: {message}"
        );
    }
    for (bad, pointer) in [
        (json!([1]), "/caveats/0"),
        (json!([null]), "/caveats/0"),
        (json!([{}]), "/caveats/0"),
        (json!([[]]), "/caveats/0"),
        (json!([true]), "/caveats/0"),
        (json!(["ok", 1]), "/caveats/1"),
        (json!(["ok", null]), "/caveats/1"),
        (json!(["ok", {}]), "/caveats/1"),
    ] {
        let mut value = claim();
        value["caveats"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with(&format!("{pointer}: ")),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("caveats entries must be strings"),
            "unexpected message: {message}"
        );
    }

    // Items have no minLength: an empty string entry is legal. This root
    // field is unrelated to the report's static ten caveats, which stay
    // unchanged. Contents never enter the digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!([]),
        json!([""]),
        json!(["schema-only field"]),
        json!(["a", ""]),
    ] {
        let mut value = claim();
        value["caveats"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(report.caveats.len(), 10, "report caveats must stay static");
        assert_eq!(
            report.request_digest, base.request_digest,
            "caveats must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["caveats"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn population_shape_is_typed() {
    for bad in [json!(5), json!("pop-1"), json!([]), json!(true)] {
        let mut value = claim();
        value["population"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/population: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `population` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_m2 contents are not read: any object is legal, including
    // wrong inner key types and unknown keys (no closure, no inner
    // validation). Contents never enter the digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({
            "population_id": "pop-1",
            "task_families": ["repo_patch"],
            "time_window": "2026-11-01/2026-11-13"
        }),
        json!({"task_families": 5, "bogus": [1, null]}),
    ] {
        let mut value = claim();
        value["population"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "population must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["population"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn context_shape_is_typed() {
    for bad in [json!(5), json!("harness-1"), json!([]), json!(true)] {
        let mut value = claim();
        value["context"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/context: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `context` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_m2 contents are not read: any object is legal, including
    // wrong inner key types and unknown keys. Contents never enter the
    // digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"harness_version": "harness-1", "os": "macos"}),
        json!({"harness_version": 5, "bogus": true}),
    ] {
        let mut value = claim();
        value["context"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "context must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["context"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn metric_shape_is_typed() {
    for bad in [json!(5), json!("endpoint-1"), json!([]), json!(true)] {
        let mut value = claim();
        value["metric"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/metric: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `metric` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_m2 contents are not read: any object is legal, including
    // wrong inner key types and unknown keys. Contents never enter the
    // digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"endpoint_id": "endpoint-1", "unit": "pp"}),
        json!({"endpoint_id": 5, "bogus": null}),
    ] {
        let mut value = claim();
        value["metric"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "metric must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["metric"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn horizon_shape_is_typed() {
    for bad in [json!(5), json!("P30D"), json!([]), json!(true)] {
        let mut value = claim();
        value["horizon"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/horizon: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `horizon` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_m2 contents are not read: any object is legal. The
    // `generations` minimum and `g_min`'s unsigned R1-10 threshold are not
    // enforced (negative generations and g_min=0 stay legal). Contents never
    // enter the digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"generations": 3, "evaluation_window": "P30D"}),
        json!({"generations": -1, "g_min": 0, "bogus": "content"}),
    ] {
        let mut value = claim();
        value["horizon"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "horizon must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["horizon"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn scope_shape_is_typed() {
    for bad in [json!(5), json!("direction_only"), json!([]), json!(true)] {
        let mut value = claim();
        value["scope"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/scope: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `scope` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // The pending_m2 contents are not read: any object is legal, including
    // the deprecated inner `expires_at` alias with a non-date value and the
    // wording lists. The gate acts on the root key only;
    // `change.approval_grant.scope` keeps its consumed path (the four-identity
    // pin test exercises it through the same parser). Contents never enter
    // the digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({"claim_scope": "direction_only", "allowed_wording": ["may improve"]}),
        json!({"expires_at": "not-a-date", "prohibited_wording": 5, "bogus": 1}),
    ] {
        let mut value = claim();
        value["scope"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "scope must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["scope"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);
}

#[test]
fn contamination_shape_is_typed() {
    for bad in [json!(5), json!("unknown"), json!([]), json!(true)] {
        let mut value = claim();
        value["contamination"] = bad;
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with("/contamination: "),
            "unexpected pointer: {message}"
        );
        assert!(
            message.contains("field `contamination` must be a JSON object or null"),
            "unexpected message: {message}"
        );
    }

    // Top-level object gate only (the plan_ref precedent): the pending_s2
    // required keys, status enum, probes shape and provenance_digest
    // minLength are not enforced, so `{}` and arbitrary contents stay legal.
    // Contents never enter the digest; absent and null share it.
    let base = check(&claim());
    for good in [
        json!({}),
        json!({
            "status": "unknown",
            "status_scope": "claim",
            "provenance_classes": ["real_task"],
            "probes": []
        }),
        json!({"status": "not_an_enum_value", "probes": [1, null], "provenance_digest": ""}),
    ] {
        let mut value = claim();
        value["contamination"] = good;
        let report = check(&value);
        assert!(report.valid, "unexpected findings: {:?}", report.findings);
        assert_eq!(
            report.request_digest, base.request_digest,
            "contamination must not enter the digest"
        );
        assert_eq!(cap_pairs(&report), cap_pairs(&base));
        assert_eq!(finding_triples(&report), finding_triples(&base));
    }
    let mut value = claim();
    value["contamination"] = Value::Null;
    assert_eq!(check(&value).request_digest, base.request_digest);

    // The new gates fire in schema declaration order: with every new field
    // violated, removing the first offender advances the pointer to the next
    // field in the fixed order.
    let order = [
        "evidence_grade",
        "standard",
        "status",
        "prereg_id",
        "caveats",
        "population",
        "context",
        "metric",
        "horizon",
        "scope",
        "contamination",
    ];
    let mut value = claim();
    for field in order {
        value[field] = json!(5);
    }
    for field in order {
        let message = invalid_claim_message(&value);
        assert!(
            message.starts_with(&format!("/{field}: ")),
            "unexpected pointer: {message}"
        );
        value
            .as_object_mut()
            .expect("claim is an object")
            .remove(field);
    }
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected by a pre-parse byte scan.
// ---------------------------------------------------------------------------

#[test]
fn duplicate_object_keys_are_typed() {
    let dir = TempDir::new().expect("temp dir");
    let pretty = serde_json::to_string_pretty(&claim()).expect("serialize claim");
    let anchor_pretty =
        serde_json::to_string_pretty(&anchor_claim()).expect("serialize anchor claim");

    // Inject each duplicate by replacing one unique pretty-printed member, so
    // every case is still syntactically valid JSON and the only defect is the
    // repeated key.
    let inject = |source: &str, needle: &str, replacement: &str| {
        let injected = source.replacen(needle, replacement, 1);
        assert_ne!(source, injected, "injection needle must exist: {needle}");
        injected
    };

    let cases = [
        (
            "root-claim-id.json",
            inject(
                &pretty,
                "\"claim_id\": \"claim-001\"",
                "\"claim_id\": \"claim-000\", \"claim_id\": \"claim-001\"",
            ),
            "/claim_id",
        ),
        (
            "root-declared-grade.json",
            inject(
                &pretty,
                "\"declared_grade\": \"C2\"",
                "\"declared_grade\": \"C1\", \"declared_grade\": \"C2\"",
            ),
            "/declared_grade",
        ),
        (
            "nested-anchor.json",
            inject(
                &anchor_pretty,
                "\"min_anchor_n\": 5",
                "\"min_anchor_n\": 4, \"min_anchor_n\": 5",
            ),
            "/anchor/non_inferiority/min_anchor_n",
        ),
        (
            "array-split.json",
            inject(
                &pretty,
                "\"split_id\": \"gate-1\"",
                "\"split_id\": \"gate-0\", \"split_id\": \"gate-1\"",
            ),
            "/splits/0/split_id",
        ),
        (
            "escaped-claim-id.json",
            inject(
                &pretty,
                "\"claim_id\": \"claim-001\"",
                "\"claim_id\": \"claim-000\", \"\\u0063laim_id\": \"claim-001\"",
            ),
            "/claim_id",
        ),
        (
            "unknown-slash.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-claim-1\"",
                "\"schema_version\": \"res1-claim-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
        ),
        (
            "unknown-tilde.json",
            inject(
                &pretty,
                "\"schema_version\": \"res1-claim-1\"",
                "\"schema_version\": \"res1-claim-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
        ),
    ];

    for (name, text, pointer) in cases {
        let path = write_raw(&dir, name, &text);
        let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "a duplicate-key typed error must not write a report: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{pointer}: duplicate object key")),
            "case {name} stderr must carry the exact pointer {pointer} before the duplicate-key message: {stderr}"
        );
        assert!(
            stderr.contains("duplicate object key"),
            "case {name} stderr must name the duplicate key error: {stderr}"
        );
    }

    // A duplicate-free pretty document keeps the accepted surface and digest:
    // the CLI result matches the in-process check and the pinned digest.
    let path = write_raw(&dir, "clean.json", &pretty);
    let output = run(&["--res1-check", path.to_str().expect("utf-8 path"), "--json"]);
    assert_eq!(exit_code(&output), 0);
    let value = json_stdout(&output);
    assert_eq!(value["valid"], true);
    let expected = check(&claim()).request_digest;
    assert_eq!(value["request_digest"], json!(expected));
    assert_eq!(
        value["request_digest"],
        json!("0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8")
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
        let output = run(&["--res1-check", path.to_str().expect("utf-8 path")]);
        assert_eq!(exit_code(&output), 1, "case {name}");
        assert!(
            output.stdout.is_empty(),
            "case {name} must not produce a report"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid JSON claim"),
            "case {name} must remain a serde parse error: {stderr}"
        );
        assert!(
            !stderr.contains("duplicate object key"),
            "case {name} must not be reported as a duplicate key: {stderr}"
        );
    }
}
