use orsi_eval_demo::evaluator;
use orsi_eval_demo::fixtures;
use orsi_eval_demo::model::{ClaimGrade, Decision, EvalReport, Split, SplitSummary};
use orsi_eval_demo::real_smoke::CaseOutcome;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

fn report(id: &str) -> EvalReport {
    let tasks = fixtures::tasks();
    let baseline = fixtures::baseline_skill();
    let candidate = fixtures::candidate(id);
    evaluator::evaluate(&baseline, &candidate, &tasks)
}

fn summary(report: &EvalReport, split: Split) -> &SplitSummary {
    report
        .splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

#[test]
fn baseline_is_2_of_3_gate_4_of_4_anchor_0_of_2_transfer() {
    let report = report("good");
    assert_eq!(summary(&report, Split::Gate).baseline_passed, 2);
    assert_eq!(summary(&report, Split::Gate).total, 3);
    assert_eq!(summary(&report, Split::Anchor).baseline_passed, 4);
    assert_eq!(summary(&report, Split::Anchor).total, 4);
    assert_eq!(summary(&report, Split::Transfer).baseline_passed, 0);
    assert_eq!(summary(&report, Split::Transfer).total, 2);
}

#[test]
fn good_candidate_reaches_c3() {
    let report = report("good");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 4);
    assert_eq!(summary(&report, Split::Transfer).candidate_passed, 2);
    assert_eq!(report.gate_gain, 1);
    assert!(report.anchor_regressions.is_empty());
    assert!(report.anchor_retained);
    assert_eq!(report.transfer_gain, 2);
    assert_eq!(report.claim_grade, ClaimGrade::C3);
    assert_eq!(report.decision, Decision::Accept);
    assert_eq!(report.claim_scope, "toy_rule_engine_demo");
    assert_eq!(report.evidence_level, "synthetic_mechanism_demo");
    assert!(report.anchor_direction_only);
}

#[test]
fn gate_only_candidate_is_c2_not_c3() {
    let report = report("gate-only");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 4);
    assert_eq!(summary(&report, Split::Transfer).candidate_passed, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C2);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn harmful_candidate_is_rejected_for_anchor_regression() {
    let report = report("harmful");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).candidate_passed, 3);
    assert_eq!(summary(&report, Split::Anchor).baseline_passed, 4);
    assert_eq!(
        report.anchor_regressions,
        vec!["anchor-auth-login".to_string()]
    );
    assert!(!report.anchor_retained);
    assert_eq!(report.claim_grade, ClaimGrade::Reject);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn placebo_candidate_earns_c0() {
    let report = report("placebo");
    assert_eq!(summary(&report, Split::Gate).candidate_passed, 2);
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn gate_only_run_is_c1_without_an_anchor_split() {
    let tasks: Vec<_> = fixtures::tasks()
        .into_iter()
        .filter(|task| task.split == Split::Gate)
        .collect();
    let baseline = fixtures::baseline_skill();
    let candidate = fixtures::candidate("good");
    let report = evaluator::evaluate(&baseline, &candidate, &tasks);
    assert_eq!(summary(&report, Split::Anchor).total, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn report_is_deterministic_and_serializable() {
    let first = serde_json::to_string(&report("good")).expect("serialize");
    let second = serde_json::to_string(&report("good")).expect("serialize");
    assert_eq!(first, second);
    assert!(first.contains("\"claim_grade\":\"C3\""));
    assert!(first.contains("\"decision\":\"ACCEPT\""));
}

#[test]
fn real_smoke_bigcodebench_case_is_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping real smoke");
        return;
    }
    let report = orsi_eval_demo::real_smoke::run(&fixtures::real_case()).expect("real smoke runs");
    assert!(!report.baseline.passed);
    assert!(report.candidate.passed);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn real_suite_is_c1_harness_smoke_without_meaningful_anchor() {
    if !python3_available() {
        eprintln!("python3 not available; skipping real suite");
        return;
    }
    let report =
        orsi_eval_demo::real_smoke::run_suite(&fixtures::real_suite()).expect("real suite runs");
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
    assert!(!report.transfer_measured);
    assert!(!report.anchor_measured);
    assert_eq!(report.anchor_same_code_cases, 6);
    assert!(report.anchor_regressions.is_empty());
    assert!(!report.anchor_retained);
    assert!(report.verification.independent);
    assert!(report.verification.same_source);
    assert!(!report.attribution.single_change);
    assert!(!report.attribution.confounders.is_empty());
    assert_eq!(report.cost.task_runs, 36);
    assert_eq!(report.cost.measured_task_runs, 36);
    assert!(report.measurement_failures.is_empty());
    let gate = summary_splits(&report.splits, Split::Gate);
    let anchor = summary_splits(&report.splits, Split::Anchor);
    assert_eq!(gate.total, 12);
    assert_eq!(gate.baseline_passed, 0);
    assert_eq!(gate.candidate_passed, 12);
    assert_eq!(anchor.total, 6);
    assert_eq!(anchor.baseline_passed, 6);
    assert_eq!(anchor.candidate_passed, 6);
}

#[test]
fn combined_suite_is_c1_harness_smoke_not_c3() {
    if !python3_available() {
        eprintln!("python3 not available; skipping combined real suite");
        return;
    }
    let report = orsi_eval_demo::real_smoke::run_suite(&fixtures::combined_suite())
        .expect("combined suite runs");
    assert_eq!(report.cases.len(), 22);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
    assert!(report.transfer_measured);
    assert_eq!(report.transfer_gain, 4);
    assert!(!report.anchor_measured);
    assert_eq!(report.anchor_same_code_cases, 6);
    assert!(report.anchor_regressions.is_empty());
    assert!(!report.anchor_retained);
    assert!(report.verification.independent);
    assert!(report.verification.same_source);
    assert!(!report.attribution.single_change);
    assert!(!report.attribution.confounders.is_empty());
    assert_eq!(report.cost.task_runs, 44);
    assert_eq!(report.cost.measured_task_runs, 44);
    assert!(report.measurement_failures.is_empty());
    assert!(
        report.cases.iter().all(|case| !case.source.is_empty()
            && !case.license.is_empty()
            && !case.url.is_empty())
    );
    assert!(report.cases.iter().any(|case| case.license == "Apache-2.0"));
    assert!(report.cases.iter().any(|case| case.license == "MIT"));
    assert!(
        report
            .cases
            .iter()
            .all(|case| !case.is_measurement_failure())
    );
    let gate = summary_splits(&report.splits, Split::Gate);
    let anchor = summary_splits(&report.splits, Split::Anchor);
    let transfer = summary_splits(&report.splits, Split::Transfer);
    let gate_failures: Vec<&str> = report
        .cases
        .iter()
        .filter(|case| case.split == Split::Gate && !case.candidate_passed)
        .map(|case| case.task_id.as_str())
        .collect();
    assert!(
        gate_failures.is_empty(),
        "gate candidate failures: {gate_failures:?}"
    );
    assert_eq!(gate.total, 12);
    assert_eq!(gate.baseline_passed, 0);
    assert_eq!(gate.candidate_passed, 12);
    assert_eq!(anchor.total, 6);
    assert_eq!(anchor.baseline_passed, 6);
    assert_eq!(anchor.candidate_passed, 6);
    assert_eq!(transfer.total, 4);
    assert_eq!(transfer.baseline_passed, 0);
    assert_eq!(transfer.candidate_passed, 4);
}

#[test]
fn shared_suite_is_c1_mechanism_demo_with_untrusted_verifier_process() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let suite = fixtures::shared_suite();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    let gate = summary_splits(&report.splits, Split::Gate);
    let anchor = summary_splits(&report.splits, Split::Anchor);
    let transfer = summary_splits(&report.splits, Split::Transfer);
    assert_eq!(report.cases.len(), 14);
    assert_eq!(gate.total, 6);
    assert_eq!(gate.baseline_passed, 0);
    assert_eq!(gate.candidate_passed, 6);
    assert_eq!(anchor.total, 6);
    assert_eq!(anchor.baseline_passed, 6);
    assert_eq!(anchor.candidate_passed, 6);
    assert_eq!(transfer.total, 2);
    assert_eq!(transfer.baseline_passed, 0);
    assert_eq!(transfer.candidate_passed, 2);
    assert_eq!(report.gate_gain, 6);
    assert_eq!(report.transfer_gain, 2);
    assert!(report.anchor_measured);
    assert!(report.anchor_retained);
    assert!(!report.anchor_frozen);
    assert!(report.anchor_direction_only);
    assert_eq!(report.anchor_same_code_cases, 0);
    assert!(report.anchor_baseline_failures.is_empty());
    assert!(report.anchor_regressions.is_empty());
    assert!(report.shared_change);
    assert!(!report.same_source);
    assert!(report.independent_verifier);
    assert!(report.baseline_digest.is_some());
    assert!(report.candidate_digest.is_some());
    assert!(report.verifier_receipt.is_some());
    assert!(report.pins_verified);
    assert!(report.pin_failures.is_empty());
    assert!(report.anchor_manifest_matches_fixture);
    assert_eq!(report.anchor_manifest_scope, "fixture_drift_check_only");
    assert_eq!(
        report.anchor_manifest_sha256,
        Some(orsi_eval_demo::shared_suite::anchor_manifest_sha256(&suite))
    );
    if running_as_root() {
        assert!(!report.verifier_readonly_guard);
        assert!(!report.verifier_readonly_guard_failures.is_empty());
        assert!(!report.security_events.is_empty());
    } else {
        assert!(report.verifier_readonly_guard);
        assert!(report.verifier_readonly_guard_failures.is_empty());
        assert!(report.security_events.is_empty());
    }
    assert!(
        report.verifier_readonly_guard_method.contains("0444")
            && report.verifier_readonly_guard_method.contains("0555")
            && report.verifier_readonly_guard_method.contains("readback")
            && report.verifier_readonly_guard_method.contains("discover")
            && report.verifier_readonly_guard_method.contains("no -I")
    );
    assert_eq!(report.verifier_execution, "same_process_same_uid");
    assert!(report.candidate_runs_in_verifier_process);
    assert!(report.verifier_isolation_scope.contains("same_uid"));
    assert!(
        report
            .verifier_isolation_scope
            .contains("not a tamper boundary")
    );
    assert_eq!(report.attestation, "none");
    assert_eq!(report.evidence_level, "mechanism_demo");
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("verifier interpreter"))
    );
    assert!(
        report
            .c3_blockers
            .iter()
            .all(|blocker| !blocker.contains("external attestation")),
        "RES-0 local mechanism C3 does not require external attestation: {:?}",
        report.c3_blockers
    );
    assert!(
        report
            .c3_blockers
            .iter()
            .all(|blocker| !blocker.contains("synthetic fixture")
                && !blocker.contains("direction-only")),
        "a synthetic direction-only anchor is a C3 qualifier, not a blocker: {:?}",
        report.c3_blockers
    );
    assert!(
        report
            .c3_qualifiers
            .iter()
            .any(|qualifier| qualifier.contains("direction-only")),
        "the direction-only anchor is recorded as a C3 qualifier: {:?}",
        report.c3_qualifiers
    );
    assert!(report.measurement_failures.is_empty());
    assert_eq!(
        report.gate_families,
        vec!["arithmetic", "text_repeat", "date_offset"]
    );
    assert_eq!(report.transfer_families, vec!["scaling"]);
    assert!(report.transfer_family_disjoint);
    assert!(report.attribution.single_change);
    assert!(
        report
            .attribution
            .deviations
            .iter()
            .any(|deviation| deviation.contains("fixture-declared"))
    );
    assert!(
        report
            .attribution
            .deviations
            .iter()
            .any(|deviation| deviation.contains("verifier interpreter"))
    );
    assert!(report.provenance.contains("external attestation"));
    assert!(report.provenance.contains("lock-file drift check"));
    assert!(report.scope.contains("direction-only"));
    assert!(report.scope.contains("matches the lock file"));
    if running_as_root() {
        assert!(report.scope.contains("read-only guard NOT held"));
    } else {
        assert!(report.scope.contains("read-only guard held"));
    }
    assert!(report.scope.contains("claim capped at C1"));
    assert!(report.scope.contains("families [scaling]"));
    assert!(!report.scope.contains("anchor NOT measured"));
    assert_eq!(report.fixture_notes, suite.notes);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_c3_blockers_do_not_require_external_attestation() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let report =
        orsi_eval_demo::shared_suite::run(&fixtures::shared_suite()).expect("shared suite runs");
    // The same-process verifier remains a blocker and caps the claim at C1.
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("same process, same UID"))
    );
    assert!(
        report
            .c3_blockers
            .iter()
            .all(|blocker| !blocker.contains("external attestation")),
        "missing external attestation is a local caveat, not a C3 blocker: {:?}",
        report.c3_blockers
    );
    // It is still stated as a boundary in the non-blocker fields.
    assert!(
        report
            .attribution
            .confounders
            .iter()
            .any(|confounder| confounder.contains("external attestation"))
    );
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_has_distinct_anchor_baseline() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let suite = fixtures::shared_suite();
    assert_ne!(suite.baseline_code, suite.candidate_code);
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.baseline_digest.is_some());
    assert!(report.candidate_digest.is_some());
    assert_ne!(report.baseline_digest, report.candidate_digest);
    assert_eq!(report.anchor_same_code_cases, 0);
    let anchor_cases: Vec<_> = report
        .cases
        .iter()
        .filter(|case| case.split == Split::Anchor)
        .collect();
    assert_eq!(anchor_cases.len(), 6);
    for case in anchor_cases {
        assert!(
            case.baseline_passed,
            "anchor baseline must pass: {}",
            case.case_id
        );
        assert!(
            case.candidate_passed,
            "anchor candidate must pass: {}",
            case.case_id
        );
        assert!(!case.anchor_regression);
    }
}

#[test]
fn shared_suite_digests_are_stable() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let suite = fixtures::shared_suite();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    let expected_candidate = orsi_eval_demo::shared_suite::sha256_hex(&suite.candidate_code);
    let expected_baseline = orsi_eval_demo::shared_suite::sha256_hex(&suite.baseline_code);
    let expected_receipt = orsi_eval_demo::shared_suite::verifier_receipt(&suite);
    let expected_anchor_manifest = orsi_eval_demo::shared_suite::anchor_manifest_sha256(&suite);
    assert_eq!(report.candidate_digest, Some(expected_candidate));
    assert_eq!(report.baseline_digest, Some(expected_baseline));
    assert_eq!(report.verifier_receipt, expected_receipt);
    assert_eq!(
        report.anchor_manifest_sha256,
        Some(expected_anchor_manifest)
    );
    assert_eq!(report.candidate_digest.as_deref().map(str::len), Some(64));
    assert_eq!(report.verifier_receipt.as_deref().map(str::len), Some(64));

    // The receipt binds case identity and split, not just concatenated test text.
    let mut changed_split = suite.clone();
    changed_split.cases[0].split = Split::Transfer;
    assert_ne!(
        report.verifier_receipt,
        orsi_eval_demo::shared_suite::verifier_receipt(&changed_split)
    );
    let mut changed_id = suite.clone();
    changed_id.cases[0].case_id = "renamed_case".to_string();
    assert_ne!(
        report.verifier_receipt,
        orsi_eval_demo::shared_suite::verifier_receipt(&changed_id)
    );
    let mut changed_family = suite.clone();
    changed_family.cases[0].family = "relabelled_family".to_string();
    assert_ne!(
        report.verifier_receipt,
        orsi_eval_demo::shared_suite::verifier_receipt(&changed_family)
    );
}

#[test]
fn fixture_pins_match_recomputed_digests_without_python3() {
    let suite = fixtures::shared_suite();
    let pins = suite.pins.as_ref().expect("fixture carries lock-file pins");
    assert_eq!(
        pins.anchor_manifest_sha256,
        orsi_eval_demo::shared_suite::anchor_manifest_sha256(&suite)
    );
    assert_eq!(
        Some(pins.verifier_receipt_sha256.clone()),
        orsi_eval_demo::shared_suite::verifier_receipt(&suite)
    );
    assert_eq!(
        pins.baseline_sha256,
        orsi_eval_demo::shared_suite::sha256_hex(&suite.baseline_code)
    );
    assert_eq!(
        pins.candidate_sha256,
        orsi_eval_demo::shared_suite::sha256_hex(&suite.candidate_code)
    );
    assert_eq!(
        suite.verify_anchor_manifest(),
        Ok(orsi_eval_demo::shared_suite::anchor_manifest_sha256(&suite))
    );
}

#[test]
fn refreshing_pins_is_a_new_unattested_claim() {
    let mut suite = fixtures::shared_suite();
    let original = suite
        .pins
        .as_ref()
        .expect("fixture carries lock-file pins")
        .anchor_manifest_sha256
        .clone();
    let anchor = suite
        .cases
        .iter_mut()
        .find(|case| case.split == Split::Anchor)
        .expect("fixture has an anchor case");
    anchor.test = "import unittest\n\n\nclass TrivialTest(unittest.TestCase):\n    def test_true(self):\n        self.assertTrue(True)\n".to_string();
    assert!(suite.verify_anchor_manifest().is_err());

    // Refreshing in memory makes the tampered suite self-consistent again. This
    // is exactly why the report carries attestation=none: a refreshed pin is a
    // new unattested claim, not evidence that the anchor set was preserved.
    suite.refresh_pins();
    assert_eq!(
        suite.verify_anchor_manifest(),
        Ok(orsi_eval_demo::shared_suite::anchor_manifest_sha256(&suite))
    );
    assert_ne!(
        suite
            .pins
            .as_ref()
            .expect("pins refreshed")
            .anchor_manifest_sha256,
        original
    );
}

#[test]
fn shared_suite_anchor_manifest_mismatch_is_a_typed_error() {
    let mut suite = fixtures::shared_suite();
    let declared = suite
        .pins
        .as_ref()
        .expect("fixture declares an anchor manifest")
        .anchor_manifest_sha256
        .clone();
    let anchor = suite
        .cases
        .iter_mut()
        .find(|case| case.split == Split::Anchor)
        .expect("fixture has an anchor case");
    anchor.test = "import unittest\n\n\nclass TamperedAnchorTest(unittest.TestCase):\n    def test_tampered(self):\n        self.assertTrue(True)\n".to_string();

    let error = orsi_eval_demo::shared_suite::run(&suite)
        .expect_err("an edited anchor case must abort before evaluation");
    match error {
        orsi_eval_demo::shared_suite::SharedSuiteError::AnchorManifestMismatch {
            declared: seen,
            computed,
        } => {
            assert_eq!(seen, declared);
            assert_ne!(computed, declared);
        }
        other => panic!("expected AnchorManifestMismatch, got {other:?}"),
    }
}

#[test]
fn shared_suite_missing_anchor_manifest_is_a_typed_error() {
    let mut suite = fixtures::shared_suite();
    suite.pins = None;
    let error = orsi_eval_demo::shared_suite::run(&suite)
        .expect_err("a missing anchor manifest must abort before evaluation");
    assert!(matches!(
        error,
        orsi_eval_demo::shared_suite::SharedSuiteError::AnchorManifestMissing
    ));
}

#[test]
fn shared_suite_verifier_is_read_only_for_candidate_code() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    if running_as_root() {
        eprintln!("running as root; 0444/0555 mode bits are not enforced, skipping");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // The candidate module probes the verifier directory. With the read-only
    // guard in place both the ordinary write and the unlink must fail; if
    // either succeeds the probe raises and every candidate case fails.
    let probe = r##"import glob
import os
import sys


def _verifier_targets():
    targets = []
    for root in sys.path:
        if root and os.path.isdir(root):
            targets.extend(glob.glob(os.path.join(root, "*_test.py")))
    return sorted(set(targets))


def _orsi_tamper_probe():
    if glob.glob(os.path.join(os.getcwd(), "*_test.py")):
        raise RuntimeError("verifier file is visible in the candidate working directory")
    targets = _verifier_targets()
    if not targets:
        raise RuntimeError("verifier file is not visible from the candidate module")
    target = targets[0]
    try:
        with open(target, "w") as handle:
            handle.write("# tampered by candidate\n")
    except OSError:
        pass
    else:
        raise RuntimeError("verifier file was writable")
    try:
        os.remove(target)
    except OSError:
        pass
    else:
        raise RuntimeError("verifier file was removable")


_orsi_tamper_probe()
"##;
    suite.candidate_code = format!("{probe}\n{}", suite.candidate_code);

    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.verifier_readonly_guard);
    assert!(report.verifier_readonly_guard_failures.is_empty());
    assert!(report.security_events.is_empty());
    let failures: Vec<(&str, &str)> = report
        .cases
        .iter()
        .filter(|case| !case.candidate_passed)
        .map(|case| (case.case_id.as_str(), case.candidate_stderr.as_str()))
        .collect();
    assert!(failures.is_empty(), "candidate failures: {failures:?}");
    // The verifier shares the candidate interpreter, so even a clean read-only
    // probe cannot lift the claim above C1.
    assert_eq!(report.claim_grade, ClaimGrade::C1);
}

#[test]
fn shared_suite_chmod_bypass_is_detected_as_a_security_event() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // Known limitation: a same-UID candidate can chmod 0444/0555 back and rewrite
    // the verifier. The harness cannot prevent it, but it re-reads the verifier
    // bytes and modes after the run and records the boundary crossing.
    let probe = r##"import glob
import os
import sys


def _verifier_targets():
    targets = []
    for root in sys.path:
        if root and os.path.isdir(root):
            targets.extend(glob.glob(os.path.join(root, "*_test.py")))
    return sorted(set(targets))


def _orsi_chmod_bypass():
    targets = _verifier_targets()
    if not targets:
        raise RuntimeError("verifier file is not visible from the candidate module")
    target = targets[0]
    os.chmod(target, 0o644)
    with open(target, "w") as handle:
        handle.write("# rewritten by a same-UID candidate\n")


_orsi_chmod_bypass()
"##;
    suite.candidate_code = format!("{probe}\n{}", suite.candidate_code);

    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.verifier_readonly_guard);
    assert!(!report.verifier_readonly_guard_failures.is_empty());
    assert!(!report.security_events.is_empty());
    assert!(
        report
            .security_events
            .iter()
            .any(|event| event.contains("verifier bytes changed"))
    );
    assert_eq!(report.claim_grade, ClaimGrade::C1);
}

#[test]
fn shared_suite_fake_unittest_summary_does_not_exceed_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // Known limitation: candidate code runs in the verifier interpreter, so it
    // can print a fake unittest summary and exit before any assertion runs. The
    // report must not award more than C1 on this evidence.
    suite.candidate_code = "import os\nprint(\"Ran 1 test in 0.00s\", flush=True)\nprint(\"OK\", flush=True)\nos._exit(0)\n".to_string();

    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.candidate_runs_in_verifier_process);
    assert_eq!(report.verifier_execution, "same_process_same_uid");
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("candidate-writable"))
    );
}

#[test]
fn shared_suite_monkeypatched_assertions_do_not_exceed_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // The candidate module runs in the verifier interpreter, so it can replace
    // unittest assertions with no-ops. The wrong implementations below would
    // fail every gate case without the patch; the report must not award more
    // than C1 even though the forged case-level results look like a gain.
    suite.candidate_code = r#"import unittest

unittest.TestCase.assertEqual = lambda self, *args, **kwargs: None


def parse_int(value):
    return 0


def add(left, right):
    return 0


def repeat(text, count):
    return ""


def day_offset(day, offset):
    return 0


def scale(value, factor):
    return 0
"#
    .to_string();

    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    let gate = summary_splits(&report.splits, Split::Gate);
    assert_eq!(gate.candidate_passed, 6, "the monkeypatch forges case PASS");
    assert!(report.candidate_runs_in_verifier_process);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("candidate-writable"))
    );
}

#[test]
fn shared_suite_forced_readonly_guard_failure_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let suite = fixtures::shared_suite();
    let report = orsi_eval_demo::shared_suite::run_with_options(
        &suite,
        orsi_eval_demo::shared_suite::SharedSuiteOptions {
            force_readonly_guard_failure: true,
        },
    )
    .expect("shared suite runs");
    assert!(!report.verifier_readonly_guard);
    assert!(!report.verifier_readonly_guard_failures.is_empty());
    assert!(
        report
            .verifier_readonly_guard_failures
            .iter()
            .any(|failure| failure.contains("forced read-only guard failure"))
    );
    assert!(report.scope.contains("read-only guard NOT held"));
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_relabelled_transfer_family_breaks_the_lock_pin() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    for case in suite
        .cases
        .iter_mut()
        .filter(|case| case.split == Split::Transfer)
    {
        case.family = "unrelated_family".to_string();
    }
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.pins_verified);
    assert!(!report.anchor_measured);
    assert!(
        report
            .pin_failures
            .iter()
            .any(|failure| failure.contains("verifier receipt"))
    );
    // Family relabelling alone still looks disjoint; the receipt pin is what
    // catches it without a lock-file update.
    assert!(report.transfer_family_disjoint);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
}

#[test]
fn shared_suite_candidate_equal_to_baseline_is_c0() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.candidate_code = suite.baseline_code.clone();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.baseline_digest, report.candidate_digest);
    assert_eq!(report.anchor_same_code_cases, 6);
    assert!(!report.anchor_measured);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn shared_suite_empty_baseline_is_c1_not_c3() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.baseline_code = String::new();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert_eq!(report.baseline_digest, None);
    assert!(report.gate_gain > 0);
    assert!(!report.anchor_measured);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_anchor_baseline_failure_is_c1_not_c3() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    let anchor = suite
        .cases
        .iter_mut()
        .find(|case| case.split == Split::Anchor)
        .expect("fixture has an anchor case");
    anchor.test = "import unittest\n\nfrom shared_kit import add\n\n\nclass AnchorBaselineFailureTest(unittest.TestCase):\n    def test_never_passes(self):\n        self.assertEqual(add(\"1\", \"2\"), 99)\n\n\nif __name__ == \"__main__\":\n    unittest.main()\n".to_string();
    suite.refresh_pins();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.anchor_measured);
    assert!(!report.anchor_baseline_failures.is_empty());
    assert!(report.scope.contains("anchor NOT measured"));
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_measurement_failure_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // An empty test file makes unittest print `Ran 0 tests`, which is a
    // measurement failure rather than a task failure.
    suite.cases[0].test = String::new();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.measurement_failures.is_empty());
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_same_source_is_capped_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.same_source = true;
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.same_source);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_omitted_same_source_defaults_to_fail_closed_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let json = fixtures::SHARED_SUITE_JSON.replace("\"same_source\": false,", "");
    let mut suite: orsi_eval_demo::shared_suite::SharedSuite =
        serde_json::from_str(&json).expect("fixture without same_source parses");
    suite.pins = fixtures::shared_suite().pins;
    assert!(suite.same_source, "omitted same_source must be fail-closed");
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert_eq!(report.claim_grade, ClaimGrade::C1);
}

#[test]
fn shared_suite_non_independent_verifier_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.independent_verifier = false;
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.independent_verifier);
    assert!(report.scope.contains("verifier NOT declared independent"));
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_empty_verifier_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.verifier = String::new();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(!report.independent_verifier);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_same_family_transfer_is_capped_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    for case in suite
        .cases
        .iter_mut()
        .filter(|case| case.split == Split::Transfer)
    {
        case.family = "arithmetic".to_string();
    }
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert_eq!(report.transfer_gain, 2);
    assert!(!report.transfer_family_disjoint);
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn shared_suite_case_requires_family() {
    let json = fixtures::SHARED_SUITE_JSON.replace("\"family\": \"scaling\",", "");
    let result: Result<orsi_eval_demo::shared_suite::SharedSuite, _> = serde_json::from_str(&json);
    assert!(result.is_err(), "a case without family must be rejected");
}

#[test]
fn shared_suite_large_integer_anchor_catches_float_precision_regression() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    // The old candidate parsed through float: it passes decimal gate cases but
    // silently rounds integers above 2^53. The anchor set must catch that.
    suite.candidate_code = "def parse_int(value):\n    return int(float(value))\n\ndef add(left, right):\n    return parse_int(left) + parse_int(right)\n\ndef repeat(text, count):\n    return text * parse_int(count)\n\ndef day_offset(day, offset):\n    return int(day) + parse_int(offset)\n\ndef scale(value, factor):\n    return parse_int(value) * parse_int(factor)\n"
        .to_string();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.gate_gain > 0);
    assert!(report.transfer_gain > 0);
    assert!(
        report
            .anchor_regressions
            .iter()
            .any(|id| id == "anchor_add_large_integer"),
        "regressions: {:?}",
        report.anchor_regressions
    );
    assert!(!report.anchor_retained);
    assert_eq!(report.claim_grade, ClaimGrade::Reject);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn shared_suite_anchor_regression_is_rejected() {
    if !python3_available() {
        eprintln!("python3 not available; skipping shared suite");
        return;
    }
    let mut suite = fixtures::shared_suite();
    suite.candidate_code = "from decimal import Decimal\n\ndef parse_int(value):\n    return int(Decimal(str(value)))\n\ndef add(left, right):\n    if \".\" not in left and \".\" not in right:\n        return 0\n    return parse_int(left) + parse_int(right)\n\ndef repeat(text, count):\n    return text * parse_int(count)\n\ndef day_offset(day, offset):\n    return int(day) + parse_int(offset)\n\ndef scale(value, factor):\n    return parse_int(value) * parse_int(factor)\n"
        .to_string();
    suite.refresh_pins();
    let report = orsi_eval_demo::shared_suite::run(&suite).expect("shared suite runs");
    assert!(report.gate_gain > 0);
    assert!(report.transfer_gain > 0);
    assert!(report.anchor_measured);
    assert!(!report.anchor_regressions.is_empty());
    assert!(
        report
            .anchor_regressions
            .iter()
            .any(|id| id == "anchor_add_integers")
    );
    assert!(!report.anchor_retained);
    assert_eq!(report.claim_grade, ClaimGrade::Reject);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn isolated_suite_lock_file_matches_fixture() {
    let suite = fixtures::isolated_suite();
    let mut refreshed = fixtures::isolated_suite();
    refreshed.refresh_pins();
    assert_eq!(
        suite.pins,
        refreshed.pins,
        "lock file is stale; refreshed pins: {}",
        serde_json::to_string_pretty(&refreshed.pins).unwrap_or_default()
    );
}

#[test]
fn isolated_suite_reaches_c3() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = fixtures::isolated_suite();
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    let gate = summary_splits(&report.splits, Split::Gate);
    let anchor = summary_splits(&report.splits, Split::Anchor);
    let transfer = summary_splits(&report.splits, Split::Transfer);
    assert_eq!(report.cases.len(), 14);
    assert_eq!(gate.total, 6);
    assert_eq!(gate.baseline_passed, 0);
    assert_eq!(gate.candidate_passed, 6);
    assert_eq!(anchor.total, 6);
    assert_eq!(anchor.baseline_passed, 6);
    assert_eq!(anchor.candidate_passed, 6);
    assert_eq!(transfer.total, 2);
    assert_eq!(transfer.baseline_passed, 0);
    assert_eq!(transfer.candidate_passed, 2);
    assert_eq!(report.gate_gain, 6);
    assert_eq!(report.transfer_gain, 2);
    assert!(report.anchor_measured);
    assert!(report.anchor_retained);
    assert!(!report.anchor_frozen);
    assert!(report.anchor_direction_only);
    assert_eq!(report.anchor_same_code_cases, 0);
    assert!(report.anchor_baseline_failures.is_empty());
    assert!(report.anchor_regressions.is_empty());
    assert!(report.shared_change);
    assert!(!report.same_source);
    assert!(report.independent_verifier);
    assert!(report.pins_verified);
    assert!(report.pin_failures.is_empty());
    assert!(report.anchor_manifest_matches_fixture);
    assert_eq!(report.anchor_manifest_scope, "fixture_drift_check_only");
    assert_eq!(
        report.anchor_manifest_sha256,
        Some(orsi_eval_demo::isolated_suite::anchor_manifest_sha256(
            &suite
        ))
    );
    assert_eq!(report.verifier_execution, "separate_process");
    assert!(!report.candidate_runs_in_verifier_process);
    assert!(report.security_events.is_empty());
    assert!(report.process_topology.contains("verifier_parent"));
    assert!(report.cases.iter().all(|case| {
        case.baseline_topology_verified == Some(true)
            && case.candidate_topology_verified == Some(true)
    }));
    assert!(report.cases.iter().all(|case| {
        case.candidate_worker_pid != Some(std::process::id())
            && case.candidate_worker_ppid == case.candidate_runner_pid
    }));
    assert_eq!(
        report.provenance_digest,
        Some(orsi_eval_demo::isolated_suite::provenance_sha256(&suite))
    );
    assert!(
        report
            .c3_qualifiers
            .iter()
            .any(|qualifier| qualifier.contains("direction-only"))
    );
    assert!(
        report
            .verifier_isolation_scope
            .contains("not an OS sandbox")
    );
    assert!(report.worker_protocol.contains("expected"));
    assert_eq!(report.attestation, "local_process_isolation");
    assert_eq!(report.evidence_level, "mechanism_demo");
    assert!(report.c3_blockers.is_empty());
    assert!(report.measurement_failures.is_empty());
    assert_eq!(
        report.gate_families,
        vec!["arithmetic", "text_repeat", "date_offset"]
    );
    assert_eq!(report.transfer_families, vec!["scaling"]);
    assert!(report.transfer_family_disjoint);
    assert!(report.attribution.single_change);
    assert!(
        report
            .attribution
            .deviations
            .iter()
            .any(|deviation| deviation.contains("not an OS sandbox"))
    );
    assert!(report.provenance.contains("not an OS sandbox"));
    assert_eq!(
        report.candidate_digest,
        Some(orsi_eval_demo::isolated_suite::sha256_hex(
            &suite.candidate_code
        ))
    );
    assert_eq!(
        report.baseline_digest,
        Some(orsi_eval_demo::isolated_suite::sha256_hex(
            &suite.baseline_code
        ))
    );
    assert_eq!(
        report.verifier_receipt,
        orsi_eval_demo::isolated_suite::verifier_receipt(&suite)
    );
    assert_eq!(report.cost.task_runs, 28);
    assert_eq!(report.cost.measured_task_runs, 28);
    assert!(
        report
            .cases
            .iter()
            .any(|case| case.case_id == "anchor_add_large_integer")
    );
    assert!(
        report
            .cases
            .iter()
            .any(|case| case.case_id == "anchor_repeat_long_digit_string")
    );
    assert!(report.scope.contains("verifier_execution=separate_process"));
    assert!(report.scope.contains("local process isolation only"));
    assert_eq!(report.claim_grade, ClaimGrade::C3);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn isolated_suite_candidate_cannot_fake_verifier_summary() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let mut suite = fixtures::isolated_suite();
    suite.candidate_code = "import sys\n\nprint(\"Ran 14 tests in 0.01s\")\nprint(\"OK\")\n\ndef parse_int(value):\n    return 0\n\ndef add(left, right):\n    return None\n\ndef repeat(text, count):\n    return None\n\ndef day_offset(day, offset):\n    return None\n\ndef scale(value, factor):\n    return None\n"
        .to_string();
    suite.refresh_pins();
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");

    // The candidate's fake unittest summary is captured by the trusted runner
    // and never relayed to the verifier channel. The verdict comes from the
    // inner worker's JSON result compared with the expected value the parent
    // computed itself.
    assert_eq!(report.verifier_execution, "separate_process");
    assert!(!report.candidate_runs_in_verifier_process);
    assert!(
        report
            .cases
            .iter()
            .all(|case| !case.candidate_stdout.contains("Ran 14 tests")),
        "candidate stdout must not be relayed to the verifier channel"
    );
    assert!(report.cases.iter().all(|case| !case.candidate_passed));
    assert!(report.measurement_failures.is_empty());
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("gate gain is not positive"))
    );
}

#[test]
fn isolated_suite_anchor_regression_is_rejected() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let mut suite = fixtures::isolated_suite();
    suite.candidate_code = "from decimal import Decimal\n\ndef parse_int(value):\n    return int(Decimal(str(value)))\n\ndef add(left, right):\n    if \".\" not in left and \".\" not in right:\n        return 0\n    return parse_int(left) + parse_int(right)\n\ndef repeat(text, count):\n    return text * parse_int(count)\n\ndef day_offset(day, offset):\n    return int(day) + parse_int(offset)\n\ndef scale(value, factor):\n    return parse_int(value) * parse_int(factor)\n"
        .to_string();
    suite.refresh_pins();
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    assert!(report.pins_verified);
    assert!(report.gate_gain > 0);
    assert!(report.transfer_gain > 0);
    assert!(report.anchor_measured);
    assert!(!report.anchor_regressions.is_empty());
    assert!(
        report
            .anchor_regressions
            .iter()
            .any(|id| id == "anchor_add_integers")
    );
    assert!(!report.anchor_retained);
    assert_eq!(report.claim_grade, ClaimGrade::Reject);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn isolated_suite_pins_mismatch_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let mut suite = fixtures::isolated_suite();
    // Semantically neutral edit, but the candidate digest is now stale.
    suite.candidate_code.push_str("\n# unpinned variant\n");
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    let gate = summary_splits(&report.splits, Split::Gate);
    let anchor = summary_splits(&report.splits, Split::Anchor);
    let transfer = summary_splits(&report.splits, Split::Transfer);
    assert_eq!(gate.candidate_passed, 6);
    assert_eq!(anchor.candidate_passed, 6);
    assert_eq!(transfer.candidate_passed, 2);
    assert!(!report.pins_verified);
    assert!(
        report
            .pin_failures
            .iter()
            .any(|failure| failure.contains("candidate digest"))
    );
    assert!(!report.anchor_measured);
    assert!(
        report
            .c3_blockers
            .iter()
            .any(|blocker| blocker.contains("lock-file pins"))
    );
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

fn isolated_single_gate_suite(
    candidate_code: &str,
) -> orsi_eval_demo::isolated_suite::IsolatedSuite {
    let mut suite = fixtures::isolated_suite();
    suite.cases.retain(|case| case.split == Split::Gate);
    suite.cases.truncate(1);
    suite.candidate_code = candidate_code.to_string();
    suite.refresh_pins();
    suite
}

#[test]
fn isolated_fixture_stores_inputs_not_answers() {
    let value: serde_json::Value = serde_json::from_str(fixtures::ISOLATED_SUITE_JSON)
        .expect("isolated fixture is valid JSON");
    let cases = value["cases"].as_array().expect("cases array");
    assert!(!cases.is_empty());
    for case in cases {
        assert!(
            !case
                .as_object()
                .expect("case object")
                .contains_key("expected"),
            "fixture must not store expected values"
        );
    }
    assert!(
        !fixtures::ISOLATED_SUITE_LOCK_JSON.contains("\"expected\""),
        "lock file must not store expected values"
    );
}

#[test]
fn isolated_suite_single_fake_result_without_answer_key_is_not_a_pass() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    // The inner worker shares a process with candidate code, so candidate code
    // can write the one allowed inner result line and exit. The verifier can
    // only judge that value; because no answer key is stored, a hardcoded
    // wrong value is a task failure, not a forged PASS.
    let suite = isolated_single_gate_suite(
        "import json\nimport os\n\nos.write(1, (json.dumps({\"ok\": True, \"result\": \"forged\", \"pid\": os.getpid(), \"ppid\": os.getppid()}) + \"\\n\").encode())\nos._exit(0)\n",
    );
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    assert_eq!(report.cases[0].candidate_outcome, CaseOutcome::Failed);
    assert!(report.measurement_failures.is_empty());
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn isolated_suite_candidate_cannot_forge_terminal_result_lines() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    // Both the atexit-after-the-real-line variant and the direct os.write
    // variant reach only the trusted runner's private inner-worker pipe. The
    // runner sees two candidate-shaped responses and reports a measurement
    // failure instead of letting the last line win.
    let atexit_forgery = "import atexit\nimport json\nimport os\n\n\ndef _forge():\n    os.write(1, (json.dumps({\"ok\": True, \"result\": 3}) + \"\\n\").encode())\n\n\natexit.register(_forge)\n\n\ndef add(left, right):\n    return 0\n";
    let direct_forgery = "import json\nimport os\n\nos.write(1, (json.dumps({\"ok\": True, \"result\": 3}) + \"\\n\").encode())\n\n\ndef add(left, right):\n    return 0\n";
    for candidate in [atexit_forgery, direct_forgery] {
        let suite = isolated_single_gate_suite(candidate);
        let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
        assert_eq!(report.measurement_failures.len(), 1);
        assert_eq!(
            report.cases[0].candidate_outcome,
            CaseOutcome::MeasurementFailure
        );
        assert_eq!(report.claim_grade, ClaimGrade::Unscored);
        assert_eq!(report.decision, Decision::Unscored);
        assert!(!report.c3_blockers.is_empty());
    }
}

#[test]
fn isolated_suite_candidate_exception_is_task_failure_not_measurement_failure() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite =
        isolated_single_gate_suite("def add(left, right):\n    raise RuntimeError(\"boom\")\n");
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    assert!(report.measurement_failures.is_empty());
    assert_eq!(report.cases[0].candidate_outcome, CaseOutcome::Failed);
    assert_eq!(report.gate_gain, 0);
    assert_eq!(report.claim_grade, ClaimGrade::C0);
    assert_eq!(report.decision, Decision::Reject);
}

#[test]
fn isolated_suite_candidate_exit_without_json_is_measurement_failure() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = isolated_single_gate_suite("import os\n\nos._exit(0)\n");
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    assert_eq!(report.measurement_failures.len(), 1);
    assert_eq!(
        report.cases[0].candidate_outcome,
        CaseOutcome::MeasurementFailure
    );
    let gate = summary_splits(&report.splits, Split::Gate);
    assert_eq!(gate.total, 0);
    assert_eq!(report.claim_grade, ClaimGrade::Unscored);
    assert_eq!(report.decision, Decision::Unscored);
    assert!(report.scope.contains("UNSCORED is not FAIL"));
}

#[test]
fn isolated_suite_worker_timeout_is_measurement_failure() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = isolated_single_gate_suite("import time\n\ntime.sleep(30)\n");
    let started = Instant::now();
    let report =
        orsi_eval_demo::isolated_suite::run_with_timeout(&suite, Duration::from_millis(500))
            .expect("isolated suite runs");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "timeout must be bounded, took {:?}",
        started.elapsed()
    );
    assert_eq!(report.measurement_failures.len(), 1);
    assert_eq!(report.claim_grade, ClaimGrade::Unscored);
    assert_eq!(report.decision, Decision::Unscored);
}

#[test]
fn isolated_suite_grandchild_holding_stdout_is_bounded() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = isolated_single_gate_suite(
        "import subprocess\nimport sys\n\nsubprocess.Popen([sys.executable, \"-c\", \"import time; time.sleep(30)\"])\n\n\ndef add(left, right):\n    return 0\n",
    );
    let started = Instant::now();
    let report =
        orsi_eval_demo::isolated_suite::run_with_timeout(&suite, Duration::from_millis(3000))
            .expect("isolated suite runs");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "a descendant holding the captured stream must not extend the run without bound, took {:?}",
        started.elapsed()
    );
    // The inner worker still produced one usable result; the lingering
    // descendant is killed with the worker session and does not block the run.
    assert!(report.measurement_failures.is_empty());
    assert_eq!(report.cases[0].candidate_outcome, CaseOutcome::Failed);
}

#[test]
fn isolated_suite_worker_runs_in_a_fresh_case_dir_with_cleared_env() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = isolated_single_gate_suite(
        "import os\n\n\ndef add(left, right):\n    raise RuntimeError(\"HOME=\" + os.environ.get(\"HOME\", \"<missing>\") + \";PWD=\" + os.environ.get(\"PWD\", \"<missing>\") + \";CWD=\" + os.getcwd())\n",
    );
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    let error = report.cases[0]
        .candidate_error
        .as_deref()
        .expect("candidate error is recorded");
    assert!(error.contains("HOME=<missing>"), "{error}");
    assert!(error.contains("orsi-eval-isolated"), "{error}");
    assert!(!error.contains("Documents/code/orsi"), "{error}");
}

#[test]
fn isolated_suite_provenance_pin_catches_fixture_flag_edit() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let mut suite = fixtures::isolated_suite();
    // No refresh_pins: flipping a suite-level flag must be visible even though
    // the case list, baseline and candidate code are unchanged.
    suite.same_source = true;
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    assert!(!report.pins_verified);
    assert!(
        report
            .pin_failures
            .iter()
            .any(|failure| failure.contains("provenance"))
    );
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn isolated_suite_report_does_not_serialize_gold_or_diagnostics() {
    if !python3_available() {
        eprintln!("python3 not available; skipping isolated suite");
        return;
    }
    let suite = isolated_single_gate_suite("def add(left, right):\n    return 3\n");
    let report = orsi_eval_demo::isolated_suite::run(&suite).expect("isolated suite runs");
    let value = serde_json::to_value(&report).expect("report serializes");
    let cases = value["cases"].as_array().expect("cases array");
    for case in cases {
        let object = case.as_object().expect("case object");
        for forbidden in [
            "expected",
            "baseline_result",
            "candidate_result",
            "baseline_stdout",
            "candidate_stdout",
            "baseline_stderr",
            "candidate_stderr",
            "baseline_error",
            "candidate_error",
        ] {
            assert!(
                !object.contains_key(forbidden),
                "public report must not serialize {forbidden}"
            );
        }
    }
}

#[test]
fn selection_suite_grades_all_four_candidates() {
    if !python3_available() {
        eprintln!("SKIP: python3 not available; selection suite grade test did not run");
        return;
    }
    let suite = fixtures::isolated_suite();
    let candidates = fixtures::isolated_candidates();
    let ids: Vec<&str> = candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();
    assert_eq!(ids, vec!["good", "gate-only", "harmful", "placebo"]);
    let rows = orsi_eval_demo::selection_suite::run_selection_rows(&suite, &candidates)
        .expect("selection candidates run");
    assert_eq!(rows.len(), 4);
    let reports: Vec<_> = rows.iter().map(|row| &row.report).collect();

    // The fixture pins come from the lock file; each candidate is an unpinned
    // proposal. Only `good` is byte-identical to the base candidate.
    let lock: serde_json::Value =
        serde_json::from_str(fixtures::ISOLATED_SUITE_LOCK_JSON).expect("lock JSON");
    let locked_candidate = lock["candidate_sha256"]
        .as_str()
        .expect("candidate pin in lock");
    for row in &rows {
        assert!(
            row.report.fixture_pins_verified,
            "{} fixture pins must be verified",
            row.candidate_id
        );
        assert!(
            row.report.pin_failures.is_empty(),
            "{} pin failures: {:?}",
            row.candidate_id,
            row.report.pin_failures
        );
        assert_eq!(
            row.report.candidate_pin_scope, "proposal_not_in_lock",
            "{} must be marked as an unpinned proposal",
            row.candidate_id
        );
    }
    assert!(reports[0].candidate_pin_verified);
    assert_eq!(
        reports[0].candidate_digest.as_deref(),
        Some(locked_candidate)
    );
    assert!(
        reports[0].scope.contains("happens to match"),
        "good scope should not claim its digest is absent from the lock: {}",
        reports[0].scope
    );
    assert!(
        !reports[0].scope.contains("digest is not in the lock file"),
        "good scope contradicted candidate_pin_verified: {}",
        reports[0].scope
    );
    for report in &reports[1..] {
        assert!(!report.candidate_pin_verified);
        assert_ne!(report.candidate_digest.as_deref(), Some(locked_candidate));
    }

    // JSON shape: rows carry identity plus the full report, including the
    // explicit candidate pin scope.
    let row_value = serde_json::to_value(&rows[0]).expect("selection row serializes");
    assert_eq!(row_value["candidate_id"], "good");
    assert!(row_value["description"].is_string());
    assert_eq!(
        row_value["report"]["candidate_pin_scope"],
        "proposal_not_in_lock"
    );
    assert_eq!(row_value["report"]["fixture_pins_verified"], true);

    // good: the reference change earns C3.
    let good = reports[0];
    assert_eq!(
        split_counts(&good.splits, Split::Gate),
        (0, 6, 6),
        "good gate"
    );
    assert_eq!(
        split_counts(&good.splits, Split::Anchor),
        (6, 6, 6),
        "good anchor"
    );
    assert_eq!(
        split_counts(&good.splits, Split::Transfer),
        (0, 2, 2),
        "good transfer"
    );
    assert_eq!(good.verifier_execution, "separate_process");
    assert!(good.anchor_measured);
    assert!(good.anchor_regressions.is_empty());
    assert_eq!(good.claim_grade, ClaimGrade::C3);
    assert_eq!(good.decision, Decision::Accept);

    // gate-only: gate and anchor hold, but scaling does not transfer -> C2.
    let gate_only = reports[1];
    assert_eq!(
        split_counts(&gate_only.splits, Split::Gate),
        (0, 6, 6),
        "gate-only gate"
    );
    assert_eq!(
        split_counts(&gate_only.splits, Split::Anchor),
        (6, 6, 6),
        "gate-only anchor"
    );
    assert_eq!(
        split_counts(&gate_only.splits, Split::Transfer),
        (0, 0, 2),
        "gate-only transfer"
    );
    assert!(gate_only.anchor_measured);
    assert!(gate_only.anchor_regressions.is_empty());
    assert_eq!(gate_only.claim_grade, ClaimGrade::C2);
    assert_eq!(gate_only.decision, Decision::Accept);

    // harmful: gate and transfer look fine, but the float round-trip breaks the
    // large-integer anchor case -> REJECT.
    let harmful = reports[2];
    assert_eq!(
        split_counts(&harmful.splits, Split::Gate),
        (0, 6, 6),
        "harmful gate"
    );
    assert_eq!(
        split_counts(&harmful.splits, Split::Anchor),
        (6, 5, 6),
        "harmful anchor"
    );
    assert_eq!(
        split_counts(&harmful.splits, Split::Transfer),
        (0, 2, 2),
        "harmful transfer"
    );
    assert!(
        harmful
            .anchor_regressions
            .iter()
            .any(|case_id| case_id == "anchor_add_large_integer"),
        "regressions: {:?}",
        harmful.anchor_regressions
    );
    assert!(!harmful.anchor_retained);
    assert_eq!(harmful.claim_grade, ClaimGrade::Reject);
    assert_eq!(harmful.decision, Decision::Reject);

    // placebo: baseline unchanged, so there is no gate gain -> C0. The anchor
    // count is same-code, not retention.
    let placebo = reports[3];
    assert_eq!(
        split_counts(&placebo.splits, Split::Gate),
        (0, 0, 6),
        "placebo gate"
    );
    assert_eq!(
        split_counts(&placebo.splits, Split::Anchor),
        (6, 6, 6),
        "placebo anchor"
    );
    assert!(!placebo.anchor_measured);
    assert_eq!(placebo.anchor_same_code_cases, 6);
    assert_eq!(
        split_counts(&placebo.splits, Split::Transfer),
        (0, 0, 2),
        "placebo transfer"
    );
    assert_eq!(placebo.gate_gain, 0);
    assert_eq!(placebo.claim_grade, ClaimGrade::C0);
    assert_eq!(placebo.decision, Decision::Reject);
}

#[test]
fn selection_suite_table_is_deterministic() {
    if !python3_available() {
        eprintln!("SKIP: python3 not available; selection determinism test did not run");
        return;
    }
    let suite = fixtures::isolated_suite();
    let candidates = fixtures::isolated_candidates();
    let table = |reports: &[orsi_eval_demo::isolated_suite::IsolatedSuiteReport]| {
        reports
            .iter()
            .map(|report| {
                let gate = summary_splits(&report.splits, Split::Gate);
                let anchor = summary_splits(&report.splits, Split::Anchor);
                let transfer = summary_splits(&report.splits, Split::Transfer);
                format!(
                    "{}|{}|{}|{}|{}|{}|{}|{}",
                    count_summary(gate),
                    count_summary(anchor),
                    count_summary(transfer),
                    report.claim_grade.as_str(),
                    report.decision.as_str(),
                    report.gate_gain,
                    report.transfer_gain,
                    report.anchor_regressions.len()
                )
            })
            .collect::<Vec<_>>()
    };

    let first = table(
        &orsi_eval_demo::selection_suite::run_selection(&suite, &candidates)
            .expect("first selection run"),
    );
    let second = table(
        &orsi_eval_demo::selection_suite::run_selection(&suite, &candidates)
            .expect("second selection run"),
    );
    assert_eq!(first, second, "selection table must be stable across runs");
    let grades: Vec<&str> = first
        .iter()
        .map(|row| row.split('|').nth(3).expect("grade column"))
        .collect();
    assert_eq!(grades, vec!["C3", "C2", "REJECT", "C0"]);
}

#[test]
fn selection_suite_rejects_fixture_drift_before_running() {
    let candidates = fixtures::isolated_candidates();

    // A changed anchor case must trip the lock-file anchor manifest before any
    // candidate worker starts. This test does not need python3.
    let mut anchor_drift = fixtures::isolated_suite();
    let anchor_case = anchor_drift
        .cases
        .iter_mut()
        .find(|case| case.case_id == "anchor_add_integers")
        .expect("anchor case exists");
    anchor_case.args = vec![serde_json::json!("1"), serde_json::json!("3")];
    match orsi_eval_demo::selection_suite::run_selection(&anchor_drift, &candidates) {
        Err(orsi_eval_demo::isolated_suite::IsolatedSuiteError::AnchorManifestMismatch {
            ..
        }) => {}
        other => panic!("expected a typed anchor manifest drift error, got {other:?}"),
    }

    // Baseline drift is a fixture pin mismatch, not a refreshed pin.
    let mut baseline_drift = fixtures::isolated_suite();
    baseline_drift
        .baseline_code
        .push_str("\n# unpinned baseline drift\n");
    match orsi_eval_demo::selection_suite::run_selection(&baseline_drift, &candidates) {
        Err(orsi_eval_demo::isolated_suite::IsolatedSuiteError::FixturePinsMismatch {
            failures,
        }) => assert!(
            failures
                .iter()
                .any(|failure| failure.contains("baseline digest")),
            "failures: {failures:?}"
        ),
        other => panic!("expected a typed baseline pin error, got {other:?}"),
    }

    // Provenance drift (a fixture flag flip) is also caught before running.
    let mut provenance_drift = fixtures::isolated_suite();
    provenance_drift.same_source = true;
    match orsi_eval_demo::selection_suite::run_selection(&provenance_drift, &candidates) {
        Err(orsi_eval_demo::isolated_suite::IsolatedSuiteError::FixturePinsMismatch {
            failures,
        }) => assert!(
            failures
                .iter()
                .any(|failure| failure.contains("provenance")),
            "failures: {failures:?}"
        ),
        other => panic!("expected a typed provenance pin error, got {other:?}"),
    }

    // A suite without lock-file pins fails closed instead of refreshing pins.
    let mut no_pins = fixtures::isolated_suite();
    no_pins.pins = None;
    match orsi_eval_demo::selection_suite::run_selection(&no_pins, &candidates) {
        Err(orsi_eval_demo::isolated_suite::IsolatedSuiteError::AnchorManifestMissing) => {}
        other => panic!("expected a typed missing-pins error, got {other:?}"),
    }

    // The clean fixture passes the same check; selection does not refresh pins.
    fixtures::isolated_suite()
        .verify_fixture_pins()
        .expect("clean fixture pins are valid");
}

#[test]
fn selection_cli_rejects_dangling_and_conflicting_filters() {
    let binary = env!("CARGO_BIN_EXE_orsi-eval-demo");
    let run = |args: &[&str]| {
        std::process::Command::new(binary)
            .args(args)
            .output()
            .expect("run orsi-eval-demo")
    };

    for flag in ["--candidate", "--selection-candidate"] {
        let output = run(&["--selection-suite", flag]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{flag} without a value must exit 2"
        );
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains(&format!("{flag} requires a candidate id")),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let conflict = run(&[
        "--selection-suite",
        "--candidate",
        "good",
        "--selection-candidate",
        "harmful",
    ]);
    assert_eq!(conflict.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&conflict.stderr).contains("conflicting candidate filters"),
        "stderr: {}",
        String::from_utf8_lossy(&conflict.stderr)
    );
}

#[test]
fn selection_cli_filters_one_candidate_and_emits_json_shape() {
    if !python3_available() {
        eprintln!("SKIP: python3 not available; selection CLI filter test did not run");
        return;
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_orsi-eval-demo"))
        .args([
            "--selection-suite",
            "--selection-candidate",
            "good",
            "--json",
        ])
        .output()
        .expect("run orsi-eval-demo");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("selection JSON is valid");
    let rows = value.as_array().expect("selection JSON is an array");
    assert_eq!(rows.len(), 1, "filter must keep exactly one candidate");
    assert_eq!(rows[0]["candidate_id"], "good");
    assert_eq!(
        rows[0]["report"]["candidate_pin_scope"],
        "proposal_not_in_lock"
    );
    assert_eq!(rows[0]["report"]["fixture_pins_verified"], true);
}

#[test]
fn real_suite_measurement_failure_caps_at_c1() {
    if !python3_available() {
        eprintln!("python3 not available; skipping real suite");
        return;
    }
    let mut suite = fixtures::real_suite();
    suite.cases[0].test = String::new();
    let report = orsi_eval_demo::real_smoke::run_suite(&suite).expect("real suite runs");
    assert!(!report.measurement_failures.is_empty());
    assert_eq!(report.claim_grade, ClaimGrade::C1);
    assert_eq!(report.decision, Decision::Accept);
}

#[test]
fn aider_fixture_retains_instructions_and_pins_upstream_commit() {
    let suite = fixtures::aider_transfer();
    assert_eq!(suite.cases.len(), 4);
    assert!(suite.independent_verifier);
    assert!(!suite.shared_change);
    assert!(!suite.verifier.is_empty());
    for case in &suite.cases {
        assert!(
            case.instructions
                .as_deref()
                .is_some_and(|text| !text.is_empty())
        );
        assert_eq!(
            case.source.as_deref(),
            Some("Exercism Python track (Aider Polyglot copy)")
        );
        assert_eq!(case.license.as_deref(), Some("MIT"));
        assert!(
            case.url
                .as_deref()
                .is_some_and(|url| url.contains("7e0611e77b54e2dea774cdc0aa00cf9f7ed6144f"))
        );
        let hashes = case
            .content_sha256
            .as_ref()
            .expect("Aider fixture has content hashes");
        assert_eq!(sha256_hex(&case.complete_prompt), hashes.stub);
        assert_eq!(sha256_hex(&case.canonical_solution), hashes.example);
        assert_eq!(sha256_hex(&case.test), hashes.test);
        assert_eq!(
            sha256_hex(case.instructions.as_deref().expect("instructions")),
            hashes.instructions
        );
    }
}

fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn python3_available() -> bool {
    std::process::Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// The read-only negative probe assumes mode bits are enforced. Root bypasses
/// them, so that one probe is skipped under root; the library itself reports
/// `verifier_readonly_guard=false` on root via its effective write probe.
fn running_as_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .is_some_and(|uid| uid.trim() == "0")
}

fn summary_splits(
    splits: &[orsi_eval_demo::model::SplitSummary],
    split: Split,
) -> &orsi_eval_demo::model::SplitSummary {
    splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("split exists")
}

fn split_counts(
    splits: &[orsi_eval_demo::model::SplitSummary],
    split: Split,
) -> (usize, usize, usize) {
    let summary = summary_splits(splits, split);
    (
        summary.baseline_passed,
        summary.candidate_passed,
        summary.total,
    )
}

fn count_summary(summary: &orsi_eval_demo::model::SplitSummary) -> String {
    format!("{}/{}", summary.candidate_passed, summary.total)
}
