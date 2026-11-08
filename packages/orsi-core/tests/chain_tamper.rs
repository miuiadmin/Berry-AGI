//! Hash-tamper matrix: every persisted envelope field participates in the
//! event hash, and seq gaps / reordering break chain verification.

use orsi_core::error::OrsiError;
use orsi_core::kernel::Kernel;
use orsi_core::types::{Command, StepStatus};

/// Four events covering task_id/run_id/step_id fields:
/// 1 task/created (task), 2 run/created (run + task), 3 step/created
/// (step + run), 4 step/transitioned (step).
fn seeded_kernel() -> Result<Kernel, OrsiError> {
    let mut kernel = Kernel::open_in_memory()?;
    kernel.execute(Command::CreateTask {
        task_id: "t1".to_string(),
        goal: "ship M0".to_string(),
        parent_id: None,
    })?;
    kernel.execute(Command::CreateRun {
        run_id: "r1".to_string(),
        task_id: "t1".to_string(),
    })?;
    kernel.execute(Command::CreateStep {
        step_id: "s1".to_string(),
        run_id: "r1".to_string(),
        kind: "tool".to_string(),
    })?;
    kernel.execute(Command::TransitionStep {
        step_id: "s1".to_string(),
        to: StepStatus::Ready,
        reason: None,
    })?;
    assert_eq!(kernel.store().event_count()?, 4);
    Ok(kernel)
}

fn assert_breaks(tamper_sql: &str, expected_seq: u64) -> Result<(), OrsiError> {
    let kernel = seeded_kernel()?;
    kernel.store().verify_chain()?;
    kernel.store().conn().execute_batch(tamper_sql)?;

    match kernel.store().verify_chain() {
        Err(OrsiError::ChainBroken { seq, .. }) => {
            assert_eq!(
                seq, expected_seq,
                "tamper broke the chain at the wrong seq: {tamper_sql}"
            );
            Ok(())
        }
        Err(other) => panic!("tamper {tamper_sql} produced the wrong error: {other:?}"),
        Ok(report) => panic!(
            "tamper {tamper_sql} was not detected ({} events verified)",
            report.events
        ),
    }
}

#[test]
fn every_envelope_field_is_hash_covered() -> Result<(), OrsiError> {
    let prev_hash_all_f = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
    let reorder = "
        BEGIN;
        UPDATE events SET seq = -seq WHERE seq IN (2, 3);
        UPDATE events SET seq = CASE seq WHEN -2 THEN 3 WHEN -3 THEN 2 END
         WHERE seq IN (-2, -3);
        COMMIT;
    ";
    let cases = [
        (
            "UPDATE events SET actor_kind = 'adapter' WHERE seq = 1".to_string(),
            1,
        ),
        (
            "UPDATE events SET actor_id = 'mallory' WHERE seq = 3".to_string(),
            3,
        ),
        (
            "UPDATE events SET task_id = 't2' WHERE seq = 1".to_string(),
            1,
        ),
        (
            "UPDATE events SET run_id = 'r2' WHERE seq = 2".to_string(),
            2,
        ),
        (
            "UPDATE events SET step_id = 's2' WHERE seq = 3".to_string(),
            3,
        ),
        (
            "UPDATE events SET recorded_at = 'tampered' WHERE seq = 4".to_string(),
            4,
        ),
        (
            format!("UPDATE events SET prev_hash = '{prev_hash_all_f}' WHERE seq = 2"),
            2,
        ),
        (
            r#"UPDATE events SET payload_json = '{"run_id":"r1","kind":"eval"}' WHERE seq = 3"#
                .to_string(),
            3,
        ),
        ("DELETE FROM events WHERE seq = 2".to_string(), 3),
        ("DELETE FROM events WHERE seq = 4".to_string(), 3),
        (reorder.to_string(), 2),
    ];

    for (sql, expected_seq) in &cases {
        assert_breaks(sql, *expected_seq)?;
    }
    Ok(())
}

#[test]
fn a_healthy_seed_verifies_before_tampering() -> Result<(), OrsiError> {
    let kernel = seeded_kernel()?;
    let report = kernel.store().verify_chain()?;
    assert_eq!(report.events, 4);
    assert_eq!(
        report.head_hash,
        kernel.store().head()?.expect("head event").hash
    );
    Ok(())
}
