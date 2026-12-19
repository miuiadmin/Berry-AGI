//! Concurrency regressions: duplicate creation and duplicate terminal
//! transitions must serialize into exactly one winner, and losing writers must
//! get a typed OrsiError rather than a raw sqlite constraint error.

use std::path::Path;
use std::sync::{Arc, Barrier};

use orsi_core::error::OrsiError;
use orsi_core::kernel::Kernel;
use orsi_core::store::EventStore;
use orsi_core::types::{Command, EntityStatus, Event, TaskStatus};

fn create_task(task_id: &str) -> Command {
    Command::CreateTask {
        task_id: task_id.to_string(),
        goal: "ship M0".to_string(),
        parent_id: None,
    }
}

fn transition_task(task_id: &str, to: TaskStatus) -> Command {
    Command::TransitionTask {
        task_id: task_id.to_string(),
        to,
        reason: None,
    }
}

fn race(
    db: &Path,
    command: impl Fn() -> Command + Send + Sync + 'static,
) -> Vec<Result<Vec<Event>, OrsiError>> {
    let barrier = Arc::new(Barrier::new(2));
    let command = Arc::new(command);
    let mut handles = Vec::with_capacity(2);
    for _ in 0..2 {
        let db = db.to_path_buf();
        let barrier = Arc::clone(&barrier);
        let command = Arc::clone(&command);
        handles.push(std::thread::spawn(move || {
            let mut kernel = Kernel::open(&db)?;
            barrier.wait();
            kernel.execute((command)())
        }));
    }
    handles
        .into_iter()
        .map(|handle| handle.join().expect("worker thread panicked"))
        .collect()
}

fn assert_no_raw_sqlite(error: &OrsiError) {
    assert!(
        !matches!(error, OrsiError::Sqlite(_)),
        "raw sqlite error leaked through the kernel: {error:?}"
    );
    let text = error.to_string().to_lowercase();
    assert!(
        !text.contains("unique constraint") && !text.contains("sqlite"),
        "raw sqlite constraint text leaked through the kernel: {text}"
    );
}

#[test]
fn concurrent_create_task_allows_exactly_one_winner() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("orsi.db");
    EventStore::create(&db)?;

    let results = race(&db, || create_task("t1"));

    let successes = results.iter().filter(|result| result.is_ok()).count();
    assert_eq!(
        successes, 1,
        "exactly one CreateTask must win, got {results:?}"
    );

    let failure = results
        .iter()
        .find_map(|result| result.as_ref().err())
        .expect("one thread must fail");
    assert_no_raw_sqlite(failure);
    match failure {
        OrsiError::AlreadyExists(id) => assert_eq!(id, "t1"),
        other => panic!("expected AlreadyExists for the losing writer, got {other:?}"),
    }

    let kernel = Kernel::open(&db)?;
    assert_eq!(kernel.store().event_count()?, 1);
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Created))
    );
    assert_eq!(kernel.store().verify_chain()?.events, 1);
    Ok(())
}

#[test]
fn concurrent_same_transition_allows_exactly_one_winner() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("orsi.db");
    EventStore::create(&db)?;
    {
        let mut kernel = Kernel::open(&db)?;
        kernel.execute(create_task("t1"))?;
        kernel.execute(transition_task("t1", TaskStatus::Planning))?;
        kernel.execute(transition_task("t1", TaskStatus::Running))?;
        assert_eq!(kernel.store().event_count()?, 3);
    }

    let results = race(&db, || transition_task("t1", TaskStatus::Succeeded));

    let successes = results.iter().filter(|result| result.is_ok()).count();
    assert_eq!(
        successes, 1,
        "exactly one Running -> Succeeded must win, got {results:?}"
    );

    let failure = results
        .iter()
        .find_map(|result| result.as_ref().err())
        .expect("one thread must fail");
    assert_no_raw_sqlite(failure);
    match failure {
        OrsiError::InvalidTransition { from, to } => {
            assert_eq!(from, "succeeded");
            assert_eq!(to, "succeeded");
        }
        other => panic!("expected InvalidTransition for the losing writer, got {other:?}"),
    }

    let kernel = Kernel::open(&db)?;
    assert_eq!(
        kernel.store().event_count()?,
        4,
        "the losing transition must not append an event"
    );
    assert_eq!(
        kernel.status("t1")?,
        Some(EntityStatus::Task(TaskStatus::Succeeded))
    );
    assert_eq!(kernel.store().verify_chain()?.events, 4);
    Ok(())
}
