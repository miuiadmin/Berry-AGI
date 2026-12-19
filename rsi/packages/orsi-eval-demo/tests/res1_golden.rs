//! Golden vectors for `--res1-check` (pre-S1 mechanical baseline).
//!
//! Every vector is generated from one minimal valid C1 claim plus a targeted
//! `json!` patch instead of large literals. Each case asserts `valid` and
//! `effective_grade`; negative cases also assert the stable error code and
//! path, and cases with an expected cap assert that dimension's exact value.
//! A regression names the exact vector. The vectors only exercise the
//! mechanical checker; they do not claim that any evidence is true, and the
//! S1 canonical-schema vectors from the decision package remain pending.

use orsi_eval_demo::res1_check::{self, CheckReport};
use serde_json::{Value, json};

fn split(role: &str, digest: &str) -> Value {
    json!({
        "split_id": format!("{role}-1"),
        "role": role,
        "task_set_digest": digest,
    })
}

fn split_with_flags(
    role: &str,
    digest: &str,
    selection_eligible: Option<bool>,
    feeds_mutation_feedback: Option<bool>,
) -> Value {
    let mut value = split(role, digest);
    if let Some(flag) = selection_eligible {
        value["selection_eligible"] = json!(flag);
    }
    if let Some(flag) = feeds_mutation_feedback {
        value["feeds_mutation_feedback"] = json!(flag);
    }
    value
}

fn c2_splits() -> Value {
    json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
    ])
}

fn full_splits() -> Value {
    json!([
        split("gate", "digest-gate"),
        split("anchor", "digest-anchor"),
        split("transfer", "digest-transfer"),
    ])
}

fn legal_defeater(id: &str, target_ref: &str, status: &str) -> Value {
    json!({
        "defeater_id": id,
        "kind": "rebut",
        "target_kind": "conclusion",
        "target_ref": target_ref,
        "trigger": "anchor regression beyond the preregistered margin",
        "evidence_refs": ["evidence-anchor-regression"],
        "resolution": "none",
        "status": status,
    })
}

/// Minimal mechanically valid C1 improvement claim: full profile (cap C3), one
/// gate split, matched budget, independent VI4 verifier, production evidence.
fn claim() -> Value {
    json!({
        "schema_version": "res1-claim-1",
        "claim_id": "golden-claim-001",
        "claim_family": "improvement",
        "profile": "full",
        "declared_grade": "C1",
        "measured_at": "2026-11-01",
        "expires_at": "2027-11-01",
        "change": {
            "case_id": "case-golden-001",
            "baseline_digest": "sha256:baseline",
            "candidate_digest": "sha256:candidate",
            "diff_scope": ["skills/foo/SKILL.md"],
            "mutation_kind": "single",
            "recursion_degree": "d0",
            "impact_radius": "R1",
            "external_anchor": false
        },
        "splits": [split("gate", "digest-gate")],
        "budget": {"design_match": true, "usage_match": "known"},
        "verifier": {"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI4"},
        "evidence_level": "production"
    })
}

fn diagnostic_claim() -> Value {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D0");
    value["splits"] = json!([]);
    value["change"]["impact_radius"] = json!("R0");
    value
}

fn check(id: &str, value: &Value) -> CheckReport {
    match res1_check::check_value(id, value) {
        Ok(report) => report,
        Err(error) => panic!("[{id}] expected a report, got a typed error: {error}"),
    }
}

fn findings(report: &CheckReport) -> String {
    if report.findings.is_empty() {
        return "<no findings>".to_string();
    }
    report
        .findings
        .iter()
        .map(|finding| {
            format!(
                "{} {} {} ({})",
                finding.severity, finding.code, finding.path, finding.message
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn caps_text(report: &CheckReport) -> String {
    if report.caps.is_empty() {
        return "<no caps>".to_string();
    }
    report
        .caps
        .iter()
        .map(|cap| format!("{}={}", cap.dimension, cap.cap))
        .collect::<Vec<_>>()
        .join(", ")
}

fn has_error(report: &CheckReport, code: &str, path: &str) -> bool {
    report
        .findings
        .iter()
        .any(|finding| finding.severity == "error" && finding.code == code && finding.path == path)
}

fn has_error_code(report: &CheckReport, code: &str) -> bool {
    report
        .findings
        .iter()
        .any(|finding| finding.severity == "error" && finding.code == code)
}

fn cap<'a>(report: &'a CheckReport, dimension: &str) -> Option<&'a str> {
    report
        .caps
        .iter()
        .find(|cap| cap.dimension == dimension)
        .map(|cap| cap.cap.as_str())
}

/// One golden vector: the claim, the expected verdict, the exact effective
/// grade, the cap dimensions that must fire, and the stable error code/path
/// that must be reported.
struct ExpectCase {
    id: &'static str,
    value: Value,
    valid: bool,
    effective: &'static str,
    caps: &'static [(&'static str, &'static str)],
    expect_error: Option<(&'static str, &'static str)>,
}

fn assert_case(case: &ExpectCase) -> CheckReport {
    let report = check(case.id, &case.value);
    assert_eq!(
        report.valid,
        case.valid,
        "[{}] valid mismatch; findings: {}",
        case.id,
        findings(&report)
    );
    assert_eq!(
        report.effective_grade,
        case.effective,
        "[{}] effective_grade mismatch; caps: {}; findings: {}",
        case.id,
        caps_text(&report),
        findings(&report)
    );
    for (dimension, grade) in case.caps {
        assert_eq!(
            cap(&report, dimension),
            Some(*grade),
            "[{}] cap `{dimension}` mismatch; caps: {}; findings: {}",
            case.id,
            caps_text(&report),
            findings(&report)
        );
    }
    if let Some((code, path)) = case.expect_error {
        assert!(
            has_error(&report, code, path),
            "[{}] missing error {code} at {path}; findings: {}",
            case.id,
            findings(&report)
        );
    }
    report
}

#[test]
fn golden_negative_vectors() {
    // 1. A lite profile cannot reach C4, and C4 itself is reserved/closed.
    let mut profile_lite_c4 = claim();
    profile_lite_c4["profile"] = json!("lite");
    profile_lite_c4["declared_grade"] = json!("C4");
    profile_lite_c4["splits"] = full_splits();

    // 2. An improvement claim cannot declare a D grade.
    let mut grade_family_mixed = claim();
    grade_family_mixed["declared_grade"] = json!("D1");
    grade_family_mixed["splits"] = json!([]);

    // 3. Gate/anchor digest overlap caps at C1; an anchor that feeds mutation
    //    feedback is an error.
    let mut overlap_and_anchor_feedback = claim();
    overlap_and_anchor_feedback["declared_grade"] = json!("C2");
    overlap_and_anchor_feedback["splits"] = json!([
        split("gate", "digest-shared"),
        split_with_flags("anchor", "digest-shared", None, Some(true)),
    ]);

    // 4. All cap dimensions at once still leave a structural error.
    let mut cap_dimensions_with_digest_error = claim();
    cap_dimensions_with_digest_error["change"]["candidate_digest"] = json!("sha256:baseline");
    cap_dimensions_with_digest_error["budget"]["design_match"] = json!(false);
    cap_dimensions_with_digest_error["evidence_level"] = json!("mechanism_demo");
    cap_dimensions_with_digest_error["verifier"]["same_source"] = json!(true);
    cap_dimensions_with_digest_error["verifier"]["vq_status"] = json!("UNMEASURED");
    cap_dimensions_with_digest_error["verifier"]["vi_level"] = json!("VI1");

    // 5. d1 without an owner ApprovalGrant is UnsupportedChangeClass: an
    //    error plus a change.approval_grant REJECT cap.
    let mut recursion_d1_no_approval = claim();
    recursion_d1_no_approval["change"]["recursion_degree"] = json!("d1");
    recursion_d1_no_approval["change"]["impact_radius"] = json!("R2");

    // 6. d2 changes the verifier and requires R3; R2 is a radius violation.
    let mut recursion_d2_radius = claim();
    recursion_d2_radius["change"]["recursion_degree"] = json!("d2");
    recursion_d2_radius["change"]["impact_radius"] = json!("R2");

    // 7. d1 is not the diagnostic (D) path.
    let mut diagnostic_d1 = diagnostic_claim();
    diagnostic_d1["change"]["recursion_degree"] = json!("d1");
    diagnostic_d1["change"]["impact_radius"] = json!("R2");

    // 8. A non-existent calendar date.
    let mut date_not_real = claim();
    date_not_real["measured_at"] = json!("2026-02-30");

    // 9. expires_at before measured_at.
    let mut date_order = claim();
    date_order["expires_at"] = json!("2026-10-01");

    // 10. generation defaults to 0, so a parent is illegal.
    let mut lineage_root_parent = claim();
    lineage_root_parent["change"]["parent_claim_id"] = json!("claim-parent");

    // 11. generation>0 requires a parent.
    let mut lineage_later_without_parent = claim();
    lineage_later_without_parent["change"]["generation"] = json!(2);

    // 12. A re-grade cannot raise C1 to C2.
    let mut regrade_upgrade = claim();
    regrade_upgrade["re_grade"] = json!({
        "from": "C1",
        "to": "C2",
        "rule_version": "res1-rules-1"
    });

    // 13. A re-grade must stay on the claim family's chain.
    let mut regrade_cross_family = claim();
    regrade_cross_family["re_grade"] = json!({
        "from": "D2",
        "to": "D1",
        "rule_version": "res1-rules-1"
    });

    // 14. Duplicate defeater ids are an error.
    let mut defeater_duplicate = claim();
    defeater_duplicate["defeaters"] = json!([
        legal_defeater("d-1", "/claim_id", "active"),
        legal_defeater("d-1", "/claim_id", "active"),
    ]);

    // 15. re_grade and re_assessment cannot both be present.
    let mut regrade_reassessment_conflict = claim();
    regrade_reassessment_conflict["re_grade"] = json!({
        "from": "C1",
        "to": "C0",
        "rule_version": "res1-rules-1"
    });
    regrade_reassessment_conflict["re_assessment"] = json!({
        "trigger": "drift",
        "evidence_refs": ["evidence-1"]
    });

    // 16. An anchor split must remain non-selectable even when its digest is
    //     unique; this pins the second anchor invariant independently of
    //     feeds_mutation_feedback.
    let mut anchor_selectable = claim();
    anchor_selectable["declared_grade"] = json!("C2");
    anchor_selectable["splits"] = json!([
        split("gate", "digest-gate"),
        split_with_flags("anchor", "digest-anchor", Some(true), None),
    ]);

    // 17. A re-assessment must cite at least one evidence ref.
    let mut reassessment_empty_evidence = claim();
    reassessment_empty_evidence["re_assessment"] = json!({
        "trigger": "drift",
        "evidence_refs": []
    });

    let cases = [
        ExpectCase {
            id: "negative_profile_lite_c4_closed",
            value: profile_lite_c4,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C1")],
            expect_error: Some(("E_C4_NOT_OPEN", "/declared_grade")),
        },
        ExpectCase {
            id: "negative_grade_family_mixed",
            value: grade_family_mixed,
            valid: false,
            effective: "D1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_GRADE_FAMILY", "/declared_grade")),
        },
        ExpectCase {
            id: "negative_split_overlap_and_anchor_feedback",
            value: overlap_and_anchor_feedback,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3"), ("splits.overlap.gate_anchor", "C1")],
            expect_error: Some(("E_ANCHOR_FEEDS_FEEDBACK", "/splits/1")),
        },
        ExpectCase {
            id: "negative_cap_dimensions_with_digest_error",
            value: cap_dimensions_with_digest_error,
            valid: false,
            effective: "C1",
            caps: &[
                ("profile", "C3"),
                ("evidence_level", "C1"),
                ("budget.design_match", "C1"),
                ("verifier.same_source", "C1"),
                ("verifier.vq_status", "C1"),
                ("verifier.vi_level", "C1"),
            ],
            expect_error: Some(("E_CANDIDATE_DIGEST_SAME", "/change/candidate_digest")),
        },
        ExpectCase {
            id: "negative_recursion_d1_no_approval",
            value: recursion_d1_no_approval,
            valid: false,
            effective: "REJECT",
            caps: &[
                ("change.recursion_degree", "C1"),
                ("change.approval_grant", "REJECT"),
            ],
            expect_error: Some(("E_D1_NO_APPROVAL_GRANT", "/change/approval_grant")),
        },
        ExpectCase {
            id: "negative_recursion_d2_radius",
            value: recursion_d2_radius,
            valid: false,
            effective: "REJECT",
            caps: &[("change.recursion_degree", "REJECT")],
            expect_error: Some(("E_IMPACT_RADIUS", "/change/impact_radius")),
        },
        ExpectCase {
            id: "negative_diagnostic_d1",
            value: diagnostic_d1,
            valid: false,
            effective: "D0",
            caps: &[],
            expect_error: Some(("E_DIAGNOSTIC_D1", "/change/recursion_degree")),
        },
        ExpectCase {
            id: "negative_date_not_real",
            value: date_not_real,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_DATE_FORMAT", "/measured_at")),
        },
        ExpectCase {
            id: "negative_date_order",
            value: date_order,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_DATE_ORDER", "/expires_at")),
        },
        ExpectCase {
            id: "negative_lineage_root_parent",
            value: lineage_root_parent,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_LINEAGE_ROOT_PARENT", "/change/parent_claim_id")),
        },
        ExpectCase {
            id: "negative_lineage_later_without_parent",
            value: lineage_later_without_parent,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_LINEAGE_PARENT", "/change/parent_claim_id")),
        },
        ExpectCase {
            id: "negative_regrade_upgrade",
            value: regrade_upgrade,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_REGRADE_UPGRADE", "/re_grade/to")),
        },
        ExpectCase {
            id: "negative_regrade_cross_family",
            value: regrade_cross_family,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_REGRADE_FAMILY", "/re_grade/from")),
        },
        ExpectCase {
            id: "negative_defeater_duplicate_id",
            value: defeater_duplicate,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_DEFEATER_DUPLICATE_ID", "/defeaters/1/defeater_id")),
        },
        ExpectCase {
            id: "negative_regrade_reassessment_conflict",
            value: regrade_reassessment_conflict,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_REGRADE_CONFLICT", "/re_assessment")),
        },
        ExpectCase {
            id: "negative_anchor_selectable",
            value: anchor_selectable,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: Some(("E_ANCHOR_SELECTABLE", "/splits/1")),
        },
        ExpectCase {
            id: "negative_reassessment_empty_evidence",
            value: reassessment_empty_evidence,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: Some(("E_REASSESSMENT_EVIDENCE", "/re_assessment/evidence_refs")),
        },
    ];

    assert_eq!(
        cases.len(),
        17,
        "negative vector table must hold 17 vectors"
    );

    for case in &cases {
        let report = assert_case(case);
        if case.id == "negative_regrade_reassessment_conflict" {
            let re_grade = report
                .re_grade
                .as_ref()
                .expect("conflicting claim still reports re_grade");
            assert_eq!(
                re_grade.status, "invalid",
                "[{}] re_grade must be invalid when re_assessment also exists",
                case.id
            );
        }
        if case.id == "negative_cap_dimensions_with_digest_error" {
            let errors = report
                .findings
                .iter()
                .filter(|finding| finding.severity == "error")
                .collect::<Vec<_>>();
            assert_eq!(
                errors.len(),
                1,
                "[{}] only the digest defect may be an error; findings: {}",
                case.id,
                findings(&report)
            );
            assert_eq!(errors[0].code, "E_CANDIDATE_DIGEST_SAME", "[{}]", case.id);
            assert_eq!(errors[0].path, "/change/candidate_digest", "[{}]", case.id);
            let mut dimensions = report
                .caps
                .iter()
                .map(|cap| cap.dimension.as_str())
                .collect::<Vec<_>>();
            dimensions.sort_unstable();
            assert_eq!(
                dimensions,
                vec![
                    "budget.design_match",
                    "evidence_level",
                    "profile",
                    "verifier.same_source",
                    "verifier.vi_level",
                    "verifier.vq_status",
                ],
                "[{}] cap dimensions must be exactly the six expected caps; caps: {}",
                case.id,
                caps_text(&report)
            );
        }
    }
}

#[test]
fn golden_boundary_vectors() {
    // expires_at == measured_at is allowed (the order rule is `>=`).
    let mut expires_equals_measured = claim();
    expires_equals_measured["expires_at"] = json!("2026-11-01");

    // An explicit root generation with a null parent matches the default.
    let mut generation_zero_null_parent = claim();
    generation_zero_null_parent["change"]["generation"] = json!(0);
    generation_zero_null_parent["change"]["parent_claim_id"] = Value::Null;

    // An explicitly empty defeater list is valid and counts zero.
    let mut defeaters_empty = claim();
    defeaters_empty["defeaters"] = json!([]);

    // Explicit `false` anchor flags are the semantic default; `design_match`
    // stays true while `usage_match=unknown` is the more restrictive gate.
    let mut anchor_flags_explicit_false = claim();
    anchor_flags_explicit_false["declared_grade"] = json!("C2");
    anchor_flags_explicit_false["splits"] = json!([
        split("gate", "digest-gate"),
        split_with_flags("anchor", "digest-anchor", Some(false), Some(false)),
    ]);

    let mut usage_unknown = claim();
    usage_unknown["declared_grade"] = json!("C2");
    usage_unknown["splits"] = c2_splits();
    usage_unknown["budget"]["usage_match"] = json!("unknown");

    // `execution_role=anchor` on a sealed split satisfies the anchor slot.
    let mut sealed_anchor = claim();
    sealed_anchor["declared_grade"] = json!("C2");
    sealed_anchor["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-sealed-1",
            "role": "sealed",
            "execution_role": "anchor",
            "task_set_digest": "digest-anchor"
        },
    ]);

    // One non-empty evidence ref is the minimal valid re_assessment.
    let mut reassessment_single_evidence = claim();
    reassessment_single_evidence["re_assessment"] = json!({
        "trigger": "retest after drift",
        "evidence_refs": ["evidence-1"]
    });

    // A gate/anchor digest overlap is a cap, not an error.
    let mut duplicate_digest = claim();
    duplicate_digest["declared_grade"] = json!("C2");
    duplicate_digest["splits"] = json!([
        split("gate", "digest-shared"),
        split("anchor", "digest-shared"),
    ]);

    // Lite is capped at C1, exactly at the declared level here.
    let mut lite_c1 = claim();
    lite_c1["profile"] = json!("lite");

    // A C2 declaration with only a gate is capped at C1 (missing anchor).
    let mut c2_missing_anchor = claim();
    c2_missing_anchor["declared_grade"] = json!("C2");

    // `execution_role=anchor` on gate/train is ignored: only `role=anchor` or
    // `execution_role=anchor` on sealed/confirmation occupies the anchor slot.
    let mut gate_execution_role_anchor = claim();
    gate_execution_role_anchor["declared_grade"] = json!("C2");
    gate_execution_role_anchor["splits"] = json!([
        {
            "split_id": "gate-1",
            "role": "gate",
            "execution_role": "anchor",
            "task_set_digest": "digest-gate"
        },
    ]);

    // Lite and a missing top-level anchor are two independent C1 caps. The
    // anchor split keeps the declaration structurally satisfied so the vector
    // isolates `profile` and `anchor.not_modeled` from `splits.roles`.
    let mut profile_lite_c2_missing_anchor = claim();
    profile_lite_c2_missing_anchor["profile"] = json!("lite");
    profile_lite_c2_missing_anchor["declared_grade"] = json!("C2");
    profile_lite_c2_missing_anchor["splits"] = c2_splits();

    let cases = [
        ExpectCase {
            id: "boundary_expires_equals_measured",
            value: expires_equals_measured,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_generation_zero_null_parent",
            value: generation_zero_null_parent,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_defeaters_empty",
            value: defeaters_empty,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_anchor_flags_explicit_false",
            value: anchor_flags_explicit_false,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_usage_unknown",
            value: usage_unknown,
            valid: true,
            effective: "UNSCORED",
            caps: &[("profile", "C3"), ("budget.usage_match", "UNSCORED")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_sealed_anchor_execution_role",
            value: sealed_anchor,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_reassessment_single_evidence",
            value: reassessment_single_evidence,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_duplicate_digest_gate_anchor",
            value: duplicate_digest,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("splits.overlap.gate_anchor", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_profile_lite_c1",
            value: lite_c1,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_c2_missing_anchor",
            value: c2_missing_anchor,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("splits.roles", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_gate_execution_role_anchor_ignored",
            value: gate_execution_role_anchor,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("splits.roles", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_profile_lite_c2_missing_anchor",
            value: profile_lite_c2_missing_anchor,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C1"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
    ];

    assert_eq!(
        cases.len(),
        12,
        "boundary vector table must hold 12 vectors"
    );

    for case in &cases {
        let report = assert_case(case);
        match case.id {
            "boundary_generation_zero_null_parent" => {
                assert_eq!(report.lineage.generation, 0, "[{}]", case.id);
                assert!(
                    report.lineage.parent_claim_id.is_none(),
                    "[{}] null parent must read as absent",
                    case.id
                );
            }
            "boundary_defeaters_empty" => {
                assert_eq!(
                    report.defeater_summary.total, 0,
                    "[{}] empty defeater list must count zero",
                    case.id
                );
            }
            "boundary_profile_lite_c2_missing_anchor" => {
                // This single vector pins the exact cap set: lite caps at C1
                // and the missing top-level anchor adds exactly one C1. The
                // other boundary vectors keep the existence-only contract
                // above; only this vector is the regression gate for an extra
                // or missing cap.
                assert_eq!(report.caps.len(), 2, "[{}]", case.id);
                let mut caps = report
                    .caps
                    .iter()
                    .map(|cap| (cap.dimension.as_str(), cap.cap.as_str()))
                    .collect::<Vec<_>>();
                caps.sort_unstable();
                assert_eq!(
                    caps,
                    vec![("anchor.not_modeled", "C1"), ("profile", "C1")],
                    "[{}]",
                    case.id
                );
            }
            _ => {}
        }
    }

    // Explicit `false` flags and absent flags are the same normalized claim.
    let mut absent = claim();
    absent["declared_grade"] = json!("C2");
    absent["splits"] = c2_splits();
    let explicit_false = {
        let mut value = claim();
        value["declared_grade"] = json!("C2");
        value["splits"] = json!([
            split("gate", "digest-gate"),
            split_with_flags("anchor", "digest-anchor", Some(false), Some(false)),
        ]);
        value
    };
    assert_eq!(
        check("boundary_anchor_flags_absent", &absent).request_digest,
        check("boundary_anchor_flags_explicit_false", &explicit_false).request_digest,
        "boundary_anchor_flags_absent and boundary_anchor_flags_explicit_false must share the same digest"
    );

    // Explicit default lineage and an empty defeater list must not change the
    // normalized digest, so claims written before these fields existed stay
    // byte-for-byte stable.
    let mut generation_explicit_default = claim();
    generation_explicit_default["change"]["generation"] = json!(0);
    generation_explicit_default["change"]["parent_claim_id"] = Value::Null;
    let mut empty_defeaters = claim();
    empty_defeaters["defeaters"] = json!([]);
    let default_digest = check("boundary_default_claim_for_digest", &claim()).request_digest;
    assert_eq!(
        check(
            "boundary_generation_zero_null_parent",
            &generation_explicit_default
        )
        .request_digest,
        default_digest,
        "boundary_generation_zero_null_parent must share the default claim digest"
    );
    assert_eq!(
        check("boundary_defeaters_empty", &empty_defeaters).request_digest,
        default_digest,
        "boundary_defeaters_empty must share the default claim digest"
    );
}

#[test]
fn golden_positive_vectors() {
    // 1. Lite at C1.
    let mut lite_c1 = claim();
    lite_c1["profile"] = json!("lite");

    // 2. Full at C2 without a top-level anchor object: capped at C1.
    let mut full_c2 = claim();
    full_c2["declared_grade"] = json!("C2");
    full_c2["splits"] = c2_splits();

    // 3. External at C3 with control/responsibility independence, but no
    //    anchor object, so the fail-closed anchor rule caps it at C1.
    let mut external_c3 = claim();
    external_c3["profile"] = json!("external");
    external_c3["declared_grade"] = json!("C3");
    external_c3["splits"] = full_splits();
    external_c3["verifier"]["vi_level"] = json!("VI3");

    // 4. Diagnostic D0.
    let diagnostic_d0 = diagnostic_claim();

    // 5. Diagnostic D1 with the required anchor regression slot.
    let diagnostic_d1 = {
        let mut value = diagnostic_claim();
        value["declared_grade"] = json!("D1");
        value["splits"] = json!([split("anchor", "digest-anchor")]);
        value
    };

    // 6. Canonical v1 root claim: explicit default generation and null parent.
    let mut canonical_v1 = claim();
    canonical_v1["declared_grade"] = json!("C2");
    canonical_v1["splits"] = c2_splits();
    canonical_v1["change"]["generation"] = json!(0);
    canonical_v1["change"]["parent_claim_id"] = Value::Null;

    // 7. S5 lineage: a later generation names a different parent.
    let mut lineage_s5 = claim();
    lineage_s5["change"]["generation"] = json!(5);
    lineage_s5["change"]["parent_claim_id"] = json!("golden-claim-parent");

    // 8. An anchor split that is explicitly non-selectable.
    let mut anchor_non_selectable = claim();
    anchor_non_selectable["declared_grade"] = json!("C2");
    anchor_non_selectable["splits"] = json!([
        split("gate", "digest-gate"),
        split_with_flags("anchor", "digest-anchor", Some(false), Some(false)),
    ]);

    // 9. A legal re-grade that lowers C3 to C2.
    let mut regrade_c3_to_c2 = claim();
    regrade_c3_to_c2["declared_grade"] = json!("C3");
    regrade_c3_to_c2["splits"] = full_splits();
    regrade_c3_to_c2["verifier"]["vi_level"] = json!("VI3");
    regrade_c3_to_c2["re_grade"] = json!({
        "from": "C3",
        "to": "C2",
        "rule_version": "res1-rules-1"
    });

    // 10. A structurally legal defeater that resolves inside the claim.
    let mut legal_defeater_claim = claim();
    legal_defeater_claim["defeaters"] = json!([legal_defeater("d-1", "/claim_id", "active"),]);

    // 11. Unknown fields are ignored at every level (also compared against a
    //     clean digest after the table loop).
    let unknown_fields = {
        let mut value = claim();
        value["declared_grade"] = json!("C2");
        value["splits"] = c2_splits();
        value["unknown_top"] = json!({"x": 1});
        value["change"]["unknown_change"] = json!("ignored");
        value["splits"][0]["unknown_split"] = json!(true);
        value
    };

    // 12. C0 needs no split role.
    let mut c0_minimal = claim();
    c0_minimal["declared_grade"] = json!("C0");
    c0_minimal["splits"] = json!([]);

    // 13. Full at C3.
    let mut full_c3 = claim();
    full_c3["declared_grade"] = json!("C3");
    full_c3["splits"] = full_splits();
    full_c3["verifier"]["vi_level"] = json!("VI3");

    // 14. mechanism_demo can still carry C1.
    let mut mechanism_demo_c1 = claim();
    mechanism_demo_c1["evidence_level"] = json!("mechanism_demo");

    // 15. `execution_role=anchor` on a confirmation split satisfies the slot.
    let mut confirmation_anchor = claim();
    confirmation_anchor["declared_grade"] = json!("C2");
    confirmation_anchor["splits"] = json!([
        split("gate", "digest-gate"),
        {
            "split_id": "anchor-confirmation-1",
            "role": "confirmation",
            "execution_role": "anchor",
            "task_set_digest": "digest-anchor"
        },
    ]);

    let cases = [
        ExpectCase {
            id: "positive_lite_c1",
            value: lite_c1,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_full_c2",
            value: full_c2,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_external_c3",
            value: external_c3,
            valid: true,
            effective: "C1",
            caps: &[
                ("profile", "C4"),
                ("verifier.vi_level", "C3"),
                ("anchor.not_modeled", "C1"),
            ],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_diagnostic_d0",
            value: diagnostic_d0,
            valid: true,
            effective: "D0",
            caps: &[],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_diagnostic_d1",
            value: diagnostic_d1,
            valid: true,
            effective: "D1",
            caps: &[],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_canonical_v1_root",
            value: canonical_v1,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_lineage_s5",
            value: lineage_s5,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_anchor_non_selectable",
            value: anchor_non_selectable,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_regrade_c3_to_c2",
            value: regrade_c3_to_c2,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_legal_defeater",
            value: legal_defeater_claim,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_unknown_fields_ignored",
            value: unknown_fields.clone(),
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_c0_minimal",
            value: c0_minimal,
            valid: true,
            effective: "C0",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_full_c3",
            value: full_c3,
            valid: true,
            effective: "C1",
            caps: &[
                ("profile", "C3"),
                ("verifier.vi_level", "C3"),
                ("anchor.not_modeled", "C1"),
            ],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_mechanism_demo_c1",
            value: mechanism_demo_c1,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("evidence_level", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_confirmation_anchor",
            value: confirmation_anchor,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
    ];

    assert_eq!(
        cases.len(),
        15,
        "positive vector table must hold 15 vectors"
    );

    for case in &cases {
        let report = assert_case(case);
        match case.id {
            "positive_canonical_v1_root" => {
                assert_eq!(report.lineage.generation, 0, "[{}]", case.id);
                assert!(report.lineage.parent_claim_id.is_none(), "[{}]", case.id);
                assert_eq!(report.defeater_summary.total, 0, "[{}]", case.id);
            }
            "positive_lineage_s5" => {
                assert_eq!(report.lineage.generation, 5, "[{}]", case.id);
                assert_eq!(
                    report.lineage.parent_claim_id.as_deref(),
                    Some("golden-claim-parent"),
                    "[{}]",
                    case.id
                );
                assert!(!report.lineage.parent_resolved, "[{}]", case.id);
            }
            "positive_regrade_c3_to_c2" => {
                let re_grade = report.re_grade.as_ref().expect("re_grade present");
                assert_eq!(re_grade.status, "ok", "[{}]", case.id);
                // `re_grade` records migration intent; the current claim still
                // declares C3 without a top-level anchor object, so the
                // fail-closed anchor rule caps it at C1 and the target C2 is
                // not applied to this claim.
                assert_eq!(report.effective_grade, "C1", "[{}]", case.id);
            }
            "positive_legal_defeater" => {
                assert_eq!(report.defeater_summary.total, 1, "[{}]", case.id);
                assert_eq!(report.defeater_summary.active, 1, "[{}]", case.id);
            }
            _ => {}
        }
    }

    // Unknown fields at every level are ignored by the normalized digest.
    let clean = {
        let mut value = claim();
        value["declared_grade"] = json!("C2");
        value["splits"] = c2_splits();
        value
    };
    let clean_report = check("positive_unknown_fields_clean", &clean);
    let patched_report = check("positive_unknown_fields_ignored", &unknown_fields);
    assert!(
        patched_report.valid,
        "[positive_unknown_fields_ignored] unknown fields must not reject; findings: {}",
        findings(&patched_report)
    );
    assert_eq!(
        clean_report.request_digest, patched_report.request_digest,
        "positive_unknown_fields_clean and positive_unknown_fields_ignored must share the normalized digest"
    );
}

/// Profile matrix vector: one (profile, declared_grade) pair and the exact
/// verdict the checker must produce.
struct ProfileCase {
    profile: &'static str,
    declared: &'static str,
    valid: bool,
    effective: &'static str,
    expect_error: Option<&'static str>,
    regrade: Option<(&'static str, &'static str)>,
}

fn expected_profile_cap(profile: &str) -> &'static str {
    match profile {
        "lite" => "C1",
        "full" => "C3",
        "external" => "C4",
        other => panic!("unknown profile `{other}`"),
    }
}

fn profile_claim(profile: &str, declared: &str) -> Value {
    let mut value = claim();
    value["profile"] = json!(profile);
    value["declared_grade"] = json!(declared);
    match declared {
        "C0" | "REJECT" | "UNSCORED" => value["splits"] = json!([]),
        "C1" => value["splits"] = json!([split("gate", "digest-gate")]),
        "C2" => {
            value["splits"] = json!([split("gate", "digest-gate"), golden_anchor_split()]);
            value["anchor"] = golden_anchor_object(5);
            value["verifier"]["vi_level"] = json!("VI2a");
        }
        "C3" => {
            value["splits"] = json!([
                split("gate", "digest-gate"),
                golden_anchor_split(),
                split("transfer", "digest-transfer"),
            ]);
            value["anchor"] = golden_anchor_object(5);
            value["verifier"]["vi_level"] = json!("VI3");
        }
        "C4" => {
            value["splits"] = full_splits();
            value["verifier"]["vi_level"] = json!("VI4");
        }
        "D0" | "D1" => value["splits"] = json!([]),
        _ => {}
    }
    value
}

#[test]
fn profile_vectors() {
    let cases = [
        // 12 negatives: declared above the profile cap, C/D mix, or a
        // cross-chain re-grade.
        ProfileCase {
            profile: "lite",
            declared: "C2",
            valid: true,
            effective: "C1",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "C3",
            valid: true,
            effective: "C1",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "C4",
            valid: false,
            effective: "C1",
            expect_error: Some("E_C4_NOT_OPEN"),
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "D0",
            valid: false,
            effective: "D0",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "D1",
            valid: false,
            effective: "D1",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "C4",
            valid: false,
            effective: "C3",
            expect_error: Some("E_C4_NOT_OPEN"),
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "D0",
            valid: false,
            effective: "D0",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "D1",
            valid: false,
            effective: "D1",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "C4",
            valid: false,
            effective: "C4",
            expect_error: Some("E_C4_NOT_OPEN"),
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "D0",
            valid: false,
            effective: "D0",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "D1",
            valid: false,
            effective: "D1",
            expect_error: Some("E_GRADE_FAMILY"),
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "REJECT",
            valid: false,
            effective: "REJECT",
            expect_error: Some("E_REGRADE_FAMILY"),
            regrade: Some(("C2", "D1")),
        },
        // 12 positives: declared within the profile cap.
        ProfileCase {
            profile: "lite",
            declared: "C0",
            valid: true,
            effective: "C0",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "C1",
            valid: true,
            effective: "C1",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "REJECT",
            valid: true,
            effective: "REJECT",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "lite",
            declared: "UNSCORED",
            valid: true,
            effective: "UNSCORED",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "C0",
            valid: true,
            effective: "C0",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "C1",
            valid: true,
            effective: "C1",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "C2",
            valid: true,
            effective: "C2",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "full",
            declared: "C3",
            valid: true,
            effective: "C3",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "C0",
            valid: true,
            effective: "C0",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "C1",
            valid: true,
            effective: "C1",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "REJECT",
            valid: true,
            effective: "REJECT",
            expect_error: None,
            regrade: None,
        },
        ProfileCase {
            profile: "external",
            declared: "UNSCORED",
            valid: true,
            effective: "UNSCORED",
            expect_error: None,
            regrade: None,
        },
    ];

    let mut negatives = 0;
    let mut positives = 0;
    for case in &cases {
        let id = format!("profile_{}_declared_{}", case.profile, case.declared);
        let mut value = profile_claim(case.profile, case.declared);
        if let Some((from, to)) = case.regrade {
            value["re_grade"] = json!({
                "from": from,
                "to": to,
                "rule_version": "res1-rules-1"
            });
        }
        let report = check(&id, &value);
        assert_eq!(
            report.valid,
            case.valid,
            "[{id}] valid mismatch; effective={}; caps: {}; findings: {}",
            report.effective_grade,
            caps_text(&report),
            findings(&report)
        );
        assert_eq!(
            report.effective_grade,
            case.effective,
            "[{id}] effective_grade mismatch; caps: {}; findings: {}",
            caps_text(&report),
            findings(&report)
        );
        assert_eq!(
            cap(&report, "profile"),
            Some(expected_profile_cap(case.profile)),
            "[{id}] profile cap mismatch; caps: {}; findings: {}",
            caps_text(&report),
            findings(&report)
        );
        if let Some(code) = case.expect_error {
            assert!(
                has_error_code(&report, code),
                "[{id}] missing error {code}; findings: {}",
                findings(&report)
            );
        }
        // A profile vector is negative when the profile restriction fired:
        // either an error was raised (C/D mix, C4 closed, cross-chain
        // re-grade) or the cap lowered the declared grade. Exceeding the
        // profile cap is a cap, not an error, so `valid` alone cannot
        // classify it.
        let negative = case.expect_error.is_some() || case.effective != case.declared;
        if negative {
            negatives += 1;
        } else {
            positives += 1;
        }
    }
    assert_eq!(negatives, 12, "profile matrix must hold 12 negatives");
    assert_eq!(positives, 12, "profile matrix must hold 12 positives");
}

fn c_regrade_base() -> Value {
    let mut value = claim();
    value["declared_grade"] = json!("C0");
    value["splits"] = json!([]);
    value
}

fn d_regrade_base() -> Value {
    let mut value = diagnostic_claim();
    value["declared_grade"] = json!("D2");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value
}

/// Re-grade direction expectation comes from the fixed ascending `states`
/// table declared by each test, not from the checker's internal
/// `capability_rank`, so a change in grade ordering fails the golden instead
/// of being silently mirrored.
fn assert_regrade(family: &str, from: &str, to: &str, expect_ok: bool) {
    let rule_version = "res1-rules-1";
    let mut value = if family == "improvement" {
        c_regrade_base()
    } else {
        d_regrade_base()
    };
    value["re_grade"] = json!({
        "from": from,
        "to": to,
        "rule_version": rule_version
    });
    let id = format!("regrade_{family}_{from}_to_{to}");
    let report = check(&id, &value);
    let re_grade = report
        .re_grade
        .as_ref()
        .unwrap_or_else(|| panic!("[{id}] report has no re_grade section"));
    assert_eq!(
        re_grade.from, from,
        "[{id}] re_grade.from must echo the input"
    );
    assert_eq!(re_grade.to, to, "[{id}] re_grade.to must echo the input");
    assert_eq!(
        re_grade.rule_version, rule_version,
        "[{id}] re_grade.rule_version must echo the input"
    );
    if expect_ok {
        assert!(
            report.valid,
            "[{id}] same-family non-upgrade must keep the claim valid; findings: {}",
            findings(&report)
        );
        assert_eq!(
            re_grade.status,
            "ok",
            "[{id}] same-family non-upgrade must be ok; findings: {}",
            findings(&report)
        );
    } else {
        assert!(
            !report.valid,
            "[{id}] capability upgrade must invalidate the claim; findings: {}",
            findings(&report)
        );
        assert_eq!(
            re_grade.status,
            "invalid",
            "[{id}] capability upgrade must be invalid; findings: {}",
            findings(&report)
        );
        assert!(
            has_error(&report, "E_REGRADE_UPGRADE", "/re_grade/to"),
            "[{id}] a same-chain upgrade must be exactly E_REGRADE_UPGRADE at /re_grade/to; findings: {}",
            findings(&report)
        );
        assert!(
            !has_error_code(&report, "E_REGRADE_FAMILY"),
            "[{id}] a same-chain transition must not raise E_REGRADE_FAMILY; findings: {}",
            findings(&report)
        );
    }
}

// The 74 transitions below pin abstract same-chain direction only. They do
// not model evidence remapping or the four concrete design §10.6 migrations
// (old C3 local process to C1, old C2 same-code anchor to C1, old clean to
// unknown, old C0 to reject); those semantic migrations remain an acceptance
// item outside this mechanical golden set.

#[test]
fn regrade_c_chain_transitions() {
    let states = ["REJECT", "UNSCORED", "C0", "C1", "C2", "C3", "C4"];
    let mut transitions = 0;
    for (from_index, &from) in states.iter().enumerate() {
        for (to_index, &to) in states.iter().enumerate() {
            assert_regrade("improvement", from, to, to_index <= from_index);
            transitions += 1;
        }
    }
    assert_eq!(
        transitions, 49,
        "C chain must cover 7x7 ordered transitions"
    );
}

#[test]
fn regrade_d_chain_transitions() {
    let states = ["REJECT", "UNSCORED", "D0", "D1", "D2"];
    let mut transitions = 0;
    for (from_index, &from) in states.iter().enumerate() {
        for (to_index, &to) in states.iter().enumerate() {
            assert_regrade("diagnostic", from, to, to_index <= from_index);
            transitions += 1;
        }
    }
    assert_eq!(
        transitions, 25,
        "D chain must cover 5x5 ordered transitions"
    );
}

// ---------------------------------------------------------------------------
// S2 anchor golden vectors: opt-in anchor thresholds carried by the claim.
// ---------------------------------------------------------------------------

fn has_warning(report: &CheckReport, code: &str) -> bool {
    report
        .findings
        .iter()
        .any(|finding| finding.severity == "warning" && finding.code == code)
}

/// A complete anchor split for the golden vectors: frozen with a receipt,
/// sealed_read, real_task, both evaluation arms and no gate overlap.
fn golden_anchor_split() -> Value {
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

fn golden_anchor_object(min_anchor_n: u64) -> Value {
    json!({
        "split_refs": ["anchor-1"],
        "non_inferiority": {
            "prereg": {
                "prereg_id": "prereg-golden-001",
                "prereg_digest": "sha256:prereg",
                "frozen_at": "2026-09-01"
            },
            "min_anchor_n": min_anchor_n,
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

fn golden_anchor_claim() -> Value {
    let mut value = claim();
    value["declared_grade"] = json!("C2");
    value["verifier"]["vi_level"] = json!("VI2a");
    value["splits"] = json!([split("gate", "digest-gate"), golden_anchor_split()]);
    value["anchor"] = golden_anchor_object(5);
    value
}

#[test]
fn golden_s2_anchor_vectors() {
    // 1. Fully modeled anchor at C2.
    let anchor_modeled = golden_anchor_claim();

    // 2. Coverage below the claim's own min_anchor_n caps at C1, not REJECT.
    let mut anchor_underpowered = golden_anchor_claim();
    anchor_underpowered["anchor"] = golden_anchor_object(11);

    // 3. Point estimate above the margin rejects under point_only_rejects.
    let mut anchor_point_regression = golden_anchor_claim();
    anchor_point_regression["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(12);
    anchor_point_regression["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);

    // 4. Point within margin but upper above it caps at C1/direction_only
    //    under point_only_rejects.
    let mut anchor_upper_only = golden_anchor_claim();
    anchor_upper_only["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(9);
    anchor_upper_only["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(12);

    // 5. Exact zero-event bound: events == coverage is already an error under
    //    the zero-event definition; only regression_events=0 is allowed.
    let mut anchor_exact_at_coverage = golden_anchor_claim();
    anchor_exact_at_coverage["anchor"]["non_inferiority"]["method"] =
        json!("exact_zero_event_upper");
    anchor_exact_at_coverage["anchor"]["non_inferiority"]["regression_events"] = json!(10);

    // 6. Exact zero-event bound with events > coverage is an error.
    let mut anchor_exact_over = golden_anchor_claim();
    anchor_exact_over["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    anchor_exact_over["anchor"]["non_inferiority"]["regression_events"] = json!(11);

    // 7. A ref that resolves to the gate split is not an anchor ref.
    let mut anchor_split_ref_gate = golden_anchor_claim();
    anchor_split_ref_gate["anchor"]["split_refs"] = json!(["gate-1"]);

    // 8. An anchor whose freeze is still declared caps at C1.
    let mut anchor_unfrozen = golden_anchor_claim();
    anchor_unfrozen["splits"][1]["freeze_state"] = json!("declared");

    // 9. A synthetic anchor is mechanism-only and caps at C1.
    let mut anchor_synthetic = golden_anchor_claim();
    anchor_synthetic["splits"][1]["provenance_class"] = json!("synthetic");

    // 10. A C2 claim without an anchor object is NOT_RUN: the warning is kept
    //     but the declaration is capped at C1.
    let mut anchor_not_modeled = claim();
    anchor_not_modeled["declared_grade"] = json!("C2");
    anchor_not_modeled["splits"] = c2_splits();
    anchor_not_modeled["verifier"]["vi_level"] = json!("VI2a");

    // 10b. An anchor split without provenance_class cannot support C2.
    let mut anchor_provenance_missing = golden_anchor_claim();
    anchor_provenance_missing["splits"][1]
        .as_object_mut()
        .expect("anchor split object")
        .remove("provenance_class");

    // 10c. A single regression event invalidates exact_zero_event_upper.
    let mut anchor_exact_one = golden_anchor_claim();
    anchor_exact_one["anchor"]["non_inferiority"]["method"] = json!("exact_zero_event_upper");
    anchor_exact_one["anchor"]["non_inferiority"]["regression_events"] = json!(1);

    // 11. A declared positive overlap with the train split caps at C1.
    let mut anchor_train_overlap = golden_anchor_claim();
    anchor_train_overlap["splits"] = json!([
        split("gate", "digest-gate"),
        split("train", "digest-train"),
        golden_anchor_split(),
    ]);
    anchor_train_overlap["splits"][2]["disjoint_from"] = json!([
        {
            "split_id": "gate-1",
            "task_overlap_count": 0,
            "checked_digest": "digest-gate"
        },
        {
            "split_id": "train-1",
            "task_overlap_count": 3,
            "checked_digest": "digest-train"
        },
    ]);

    // 12. A declared positive overlap with the confirmation split caps at C1.
    let mut anchor_confirmation_overlap = golden_anchor_claim();
    anchor_confirmation_overlap["splits"] = json!([
        split("gate", "digest-gate"),
        split("confirmation", "digest-confirmation"),
        golden_anchor_split(),
    ]);
    anchor_confirmation_overlap["splits"][2]["disjoint_from"] = json!([
        {
            "split_id": "gate-1",
            "task_overlap_count": 0,
            "checked_digest": "digest-gate"
        },
        {
            "split_id": "confirmation-1",
            "task_overlap_count": 2,
            "checked_digest": "digest-confirmation"
        },
    ]);

    // 13. A positive overlap checked against a stale digest caps at C1.
    let mut anchor_stale_checked_digest = golden_anchor_claim();
    anchor_stale_checked_digest["splits"][1]["disjoint_from"][0]["task_overlap_count"] = json!(2);

    // 14. Sharing a task_set_digest with train caps at C1 even without a
    //     disjoint_from entry.
    let mut anchor_train_digest_overlap = golden_anchor_claim();
    anchor_train_digest_overlap["splits"] = json!([
        split("gate", "digest-gate"),
        golden_anchor_split(),
        split("train", "digest-anchor"),
    ]);

    // 15. point == upper == margin is ordered and not above the margin.
    let mut anchor_point_equals_upper = golden_anchor_claim();
    anchor_point_equals_upper["anchor"]["non_inferiority"]["point_estimate_pp"] = json!(10);
    anchor_point_equals_upper["anchor"]["non_inferiority"]["upper_bound_pp"] = json!(10);

    let cases = [
        ExpectCase {
            id: "positive_anchor_modeled_c2",
            value: anchor_modeled,
            valid: true,
            effective: "C2",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_underpowered",
            value: anchor_underpowered,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.underpowered", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_point_regression",
            value: anchor_point_regression,
            valid: false,
            effective: "REJECT",
            caps: &[("profile", "C3"), ("anchor.regression", "REJECT")],
            expect_error: Some((
                "E_ANCHOR_REGRESSION",
                "/anchor/non_inferiority/point_estimate_pp",
            )),
        },
        ExpectCase {
            id: "boundary_anchor_upper_only_point_rule",
            value: anchor_upper_only,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.upper_bound", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_anchor_exact_events_at_coverage",
            value: anchor_exact_at_coverage,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.method", "C1")],
            expect_error: Some((
                "E_ANCHOR_EVENTS",
                "/anchor/non_inferiority/regression_events",
            )),
        },
        ExpectCase {
            id: "negative_anchor_exact_events_over",
            value: anchor_exact_over,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.method", "C1")],
            expect_error: Some((
                "E_ANCHOR_EVENTS",
                "/anchor/non_inferiority/regression_events",
            )),
        },
        ExpectCase {
            id: "negative_anchor_exact_events_one",
            value: anchor_exact_one,
            valid: false,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.method", "C1")],
            expect_error: Some((
                "E_ANCHOR_EVENTS",
                "/anchor/non_inferiority/regression_events",
            )),
        },
        ExpectCase {
            id: "negative_anchor_provenance_missing",
            value: anchor_provenance_missing,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.provenance_missing", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_split_ref_gate",
            value: anchor_split_ref_gate,
            valid: false,
            // An unresolved ref contributes no coverage, so the underpowered
            // cap also fires; the structural error keeps valid=false.
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.underpowered", "C1")],
            expect_error: Some(("E_ANCHOR_SPLIT_REF", "/anchor/split_refs/0")),
        },
        ExpectCase {
            id: "negative_anchor_unfrozen",
            value: anchor_unfrozen,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.freeze", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_synthetic",
            value: anchor_synthetic,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.synthetic", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_anchor_not_modeled_caps_c1",
            value: anchor_not_modeled,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.not_modeled", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_train_overlap",
            value: anchor_train_overlap,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.overlap.train", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_confirmation_overlap",
            value: anchor_confirmation_overlap,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("anchor.overlap.confirmation", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_stale_checked_digest",
            value: anchor_stale_checked_digest,
            valid: true,
            effective: "C1",
            caps: &[
                ("profile", "C3"),
                ("anchor.overlap.stale", "C1"),
                ("anchor.overlap.gate", "C1"),
            ],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_anchor_train_digest_overlap",
            value: anchor_train_digest_overlap,
            valid: true,
            effective: "C1",
            caps: &[
                ("profile", "C3"),
                ("splits.overlap.anchor_train", "C1"),
                ("anchor.overlap.train", "C1"),
            ],
            expect_error: None,
        },
        ExpectCase {
            id: "boundary_anchor_point_equals_upper_equals_margin",
            value: anchor_point_equals_upper,
            valid: true,
            effective: "C2",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
    ];

    assert_eq!(
        cases.len(),
        17,
        "S2 anchor vector table must hold 17 vectors"
    );

    for case in &cases {
        let report = assert_case(case);
        match case.id {
            "positive_anchor_modeled_c2" => {
                let anchor = report.anchor.as_ref().expect("anchor section");
                assert_eq!(anchor.count, 10, "[{}]", case.id);
                assert_eq!(anchor.min_anchor_n, 5, "[{}]", case.id);
                assert_eq!(anchor.margin_pp, 10.0, "[{}]", case.id);
                assert_eq!(anchor.method, "tost", "[{}]", case.id);
                assert_eq!(anchor.rule, "point_only_rejects", "[{}]", case.id);
                assert_eq!(anchor.status, "ok", "[{}]", case.id);
                assert!(
                    anchor.caps.is_empty(),
                    "[{}] caps: {:?}",
                    case.id,
                    anchor.caps
                );
            }
            "negative_anchor_underpowered" => {
                assert!(
                    has_warning(&report, "W_ANCHOR_UNDERPOWERED"),
                    "[{}]",
                    case.id
                );
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "capped",
                    "[{}]",
                    case.id
                );
            }
            "negative_anchor_point_regression" => {
                assert!(
                    has_error_code(&report, "E_ANCHOR_REGRESSION"),
                    "[{}]",
                    case.id
                );
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "rejected",
                    "[{}]",
                    case.id
                );
            }
            "boundary_anchor_upper_only_point_rule" => {
                assert!(has_warning(&report, "W_ANCHOR_UPPER_ONLY"), "[{}]", case.id);
                assert!(
                    !has_error_code(&report, "E_ANCHOR_REGRESSION"),
                    "[{}]",
                    case.id
                );
            }
            "negative_anchor_unfrozen" => {
                assert!(has_warning(&report, "W_ANCHOR_UNFROZEN"), "[{}]", case.id);
            }
            "negative_anchor_synthetic" => {
                assert!(has_warning(&report, "W_ANCHOR_SYNTHETIC"), "[{}]", case.id);
            }
            "positive_anchor_not_modeled_caps_c1" => {
                assert!(
                    has_warning(&report, "W_ANCHOR_NOT_MODELED"),
                    "[{}]",
                    case.id
                );
                assert!(report.anchor.is_none(), "[{}]", case.id);
            }
            "negative_anchor_provenance_missing" => {
                assert!(
                    has_warning(&report, "W_ANCHOR_PROVENANCE_MISSING"),
                    "[{}]",
                    case.id
                );
            }
            "boundary_anchor_exact_events_at_coverage" | "negative_anchor_exact_events_one" => {
                assert!(has_error_code(&report, "E_ANCHOR_EVENTS"), "[{}]", case.id);
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "rejected",
                    "[{}]",
                    case.id
                );
            }
            "negative_anchor_train_overlap" | "negative_anchor_train_digest_overlap" => {
                assert!(has_warning(&report, "W_ANCHOR_OVERLAP"), "[{}]", case.id);
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "capped",
                    "[{}]",
                    case.id
                );
            }
            "negative_anchor_confirmation_overlap" => {
                assert!(has_warning(&report, "W_ANCHOR_OVERLAP"), "[{}]", case.id);
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "capped",
                    "[{}]",
                    case.id
                );
            }
            "negative_anchor_stale_checked_digest" => {
                assert!(
                    has_warning(&report, "W_ANCHOR_DISJOINT_STALE"),
                    "[{}]",
                    case.id
                );
                assert_eq!(
                    report.anchor.as_ref().expect("anchor section").status,
                    "capped",
                    "[{}]",
                    case.id
                );
            }
            "boundary_anchor_point_equals_upper_equals_margin" => {
                assert!(
                    !has_error_code(&report, "E_ANCHOR_REGRESSION"),
                    "[{}]",
                    case.id
                );
                assert!(
                    !has_warning(&report, "W_ANCHOR_UPPER_ONLY"),
                    "[{}]",
                    case.id
                );
            }
            _ => {}
        }
    }
}

/// A C2 claim for the judge vectors: the judge sits above an otherwise
/// mechanically valid C2 envelope (gate+anchor splits with an opt-in anchor
/// object and explicit real_task provenance), so a compliant judge changes
/// nothing and a judge cap is visible in `effective_grade`.
fn judge_claim() -> Value {
    golden_anchor_claim()
}

/// Minimal diagnostic D1 claim with one anchor split. Used to pin that the
/// missing-`same_source` fail-closed rule does not extend to diagnostic claims:
/// `same_source` only feeds the C-chain `judge.same_source` C1 cap.
fn judge_diagnostic_claim() -> Value {
    let mut value = claim();
    value["claim_family"] = json!("diagnostic");
    value["declared_grade"] = json!("D1");
    value["splits"] = json!([split("anchor", "digest-anchor")]);
    value["verifier"] = json!({
        "vq_status": "ADMITTED",
        "same_source": false,
        "vi_level": "VI2a",
    });
    value
}

#[test]
fn golden_judge_vectors() {
    // 1. Compliant judge: advisory-only and an explicit independent status.
    let mut judge_compliant = judge_claim();
    judge_compliant["verifier"]["judge"] = json!({"advisory_only": true, "same_source": false});

    // 2. A same-source judge caps C1 without invalidating the claim.
    let mut judge_same_source = judge_claim();
    judge_same_source["verifier"]["judge"] = json!({"advisory_only": true, "same_source": true});

    // 3. A non-advisory judge is a JudgeAuthorityViolation and REJECT.
    let mut judge_non_advisory = judge_claim();
    judge_non_advisory["verifier"]["judge"] = json!({"advisory_only": false, "same_source": false});

    // 4. A judge without advisory_only fails closed.
    let mut judge_missing_advisory = judge_claim();
    judge_missing_advisory["verifier"]["judge"] = json!({"same_source": false});

    // 5. An improvement judge without same_source fails closed.
    let mut judge_missing_same_source = judge_claim();
    judge_missing_same_source["verifier"]["judge"] = json!({"advisory_only": true});

    // 6. Verifier and judge same-source caps are independent dimensions.
    let mut judge_and_verifier_same_source = judge_claim();
    judge_and_verifier_same_source["verifier"]["same_source"] = json!(true);
    judge_and_verifier_same_source["verifier"]["judge"] =
        json!({"advisory_only": true, "same_source": true});

    // 7. A diagnostic judge without same_source stays valid: the fail-closed
    //    rule is improvement-only because same_source only feeds a C-chain cap.
    let mut judge_diagnostic_missing_same_source = judge_diagnostic_claim();
    judge_diagnostic_missing_same_source["verifier"]["judge"] = json!({"advisory_only": true});

    let cases = [
        ExpectCase {
            id: "positive_judge_compliant_c2",
            value: judge_compliant,
            valid: true,
            effective: "C2",
            caps: &[("profile", "C3")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_judge_same_source_c1",
            value: judge_same_source,
            valid: true,
            effective: "C1",
            caps: &[("profile", "C3"), ("judge.same_source", "C1")],
            expect_error: None,
        },
        ExpectCase {
            id: "negative_judge_advisory_only_false_reject",
            value: judge_non_advisory,
            valid: false,
            effective: "REJECT",
            caps: &[("profile", "C3"), ("judge.authority", "REJECT")],
            expect_error: Some(("E_JUDGE_AUTHORITY", "/verifier/judge/advisory_only")),
        },
        ExpectCase {
            id: "negative_judge_advisory_only_absent_reject",
            value: judge_missing_advisory,
            valid: false,
            effective: "REJECT",
            caps: &[("profile", "C3"), ("judge.authority", "REJECT")],
            expect_error: Some(("E_JUDGE_AUTHORITY", "/verifier/judge/advisory_only")),
        },
        ExpectCase {
            id: "negative_judge_same_source_absent_reject",
            value: judge_missing_same_source,
            valid: false,
            effective: "REJECT",
            caps: &[("profile", "C3"), ("judge.authority", "REJECT")],
            expect_error: Some(("E_JUDGE_AUTHORITY", "/verifier/judge/same_source")),
        },
        ExpectCase {
            id: "boundary_judge_and_verifier_same_source",
            value: judge_and_verifier_same_source,
            valid: true,
            effective: "C1",
            caps: &[
                ("profile", "C3"),
                ("verifier.same_source", "C1"),
                ("judge.same_source", "C1"),
            ],
            expect_error: None,
        },
        ExpectCase {
            id: "positive_judge_diagnostic_missing_same_source",
            value: judge_diagnostic_missing_same_source,
            valid: true,
            effective: "D1",
            caps: &[],
            expect_error: None,
        },
    ];

    assert_eq!(cases.len(), 7, "judge vector table must hold 7 vectors");

    for case in &cases {
        let report = assert_case(case);
        match case.id {
            "positive_judge_compliant_c2" => {
                assert!(
                    !report
                        .caps
                        .iter()
                        .any(|cap| cap.dimension.starts_with("judge.")),
                    "[{}] a compliant judge adds no cap: {}",
                    case.id,
                    caps_text(&report)
                );
                assert!(
                    !report
                        .findings
                        .iter()
                        .any(|finding| finding.code.starts_with("E_JUDGE_")),
                    "[{}] a compliant judge adds no error finding: {}",
                    case.id,
                    findings(&report)
                );
            }
            "negative_judge_advisory_only_absent_reject" => {
                assert!(
                    report
                        .findings
                        .iter()
                        .any(|finding| finding.code == "E_JUDGE_AUTHORITY"
                            && finding.message.contains("missing")),
                    "[{}] a missing field must be distinguished from false: {}",
                    case.id,
                    findings(&report)
                );
            }
            "negative_judge_same_source_absent_reject" => {
                assert!(
                    report
                        .findings
                        .iter()
                        .any(|finding| finding.code == "E_JUDGE_AUTHORITY"
                            && finding.message.contains("missing")),
                    "[{}] a missing field must be said to be missing: {}",
                    case.id,
                    findings(&report)
                );
                assert_eq!(
                    cap(&report, "judge.same_source"),
                    None,
                    "[{}] an unreported same_source must not become a C cap: {}",
                    case.id,
                    caps_text(&report)
                );
            }
            "boundary_judge_and_verifier_same_source" => {
                assert_eq!(
                    report
                        .caps
                        .iter()
                        .filter(|cap| cap.dimension.ends_with("same_source"))
                        .count(),
                    2,
                    "[{}] two independent same-source dimensions: {}",
                    case.id,
                    caps_text(&report)
                );
            }
            "positive_judge_diagnostic_missing_same_source" => {
                assert!(
                    !report
                        .caps
                        .iter()
                        .any(|cap| cap.dimension.starts_with("judge.")),
                    "[{}] a diagnostic claim has no C chain to cap: {}",
                    case.id,
                    caps_text(&report)
                );
                assert!(
                    !report
                        .findings
                        .iter()
                        .any(|finding| finding.code.starts_with("E_JUDGE_")),
                    "[{}] missing same_source is improvement-only: {}",
                    case.id,
                    findings(&report)
                );
            }
            _ => {}
        }
    }
}
