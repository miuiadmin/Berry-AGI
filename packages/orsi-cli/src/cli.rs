//! CLI surface for the ORSI kernel.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use orsi_core::adapter::{AdapterManifest, conformance};
use orsi_core::doctor;
use orsi_core::home::OrsiHome;
use orsi_core::kernel::Kernel;
use orsi_core::schema;
use orsi_core::store::EventStore;
use orsi_core::types::{
    Actor, Command, EntityStatus, Event, EventDraft, ProposalStatus, RunStatus, StepStatus,
    TaskStatus,
};

#[derive(Debug, Parser)]
#[command(name = "orsi", version, about = "ORSI kernel CLI")]
struct Cli {
    /// ORSI home directory; defaults to $ORSI_HOME, then $HOME/.orsi.
    #[arg(long, global = true, value_name = "PATH")]
    home: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Create or open an ORSI home and initialize its database.
    Init,
    /// Print the ORSI and schema versions.
    Version,
    /// Run diagnostic checks.
    Doctor {
        /// Emit the report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Create or transition a task.
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// Create or transition a run.
    Run {
        #[command(subcommand)]
        command: RunCommand,
    },
    /// Create or transition a step.
    Step {
        #[command(subcommand)]
        command: StepCommand,
    },
    /// Create or transition a proposal.
    Proposal {
        #[command(subcommand)]
        command: ProposalCommand,
    },
    /// Show the status of an entity.
    Status {
        /// Entity id.
        id: String,
        /// Emit the status as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List events in seq order.
    Events {
        /// Maximum number of events to print.
        #[arg(long, value_name = "N")]
        limit: Option<u64>,
        /// Emit events as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Replay the event log and verify the projection.
    Replay {
        #[command(subcommand)]
        command: ReplayCommand,
    },
    /// Inspect adapter manifests and conformance.
    Adapter {
        #[command(subcommand)]
        command: AdapterCommand,
    },
}

#[derive(Debug, Subcommand)]
enum TaskCommand {
    /// Create a task.
    Create {
        /// Task goal.
        #[arg(long)]
        goal: String,
        /// Explicit task id; a generated id is used when omitted.
        #[arg(long)]
        id: Option<String>,
        /// Parent task id.
        #[arg(long, value_name = "ID")]
        parent: Option<String>,
    },
    /// Transition a task to another status.
    Transition {
        #[arg(long)]
        id: String,
        #[arg(long, value_name = "STATUS")]
        to: String,
        #[arg(long)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum RunCommand {
    /// Create a run for a task.
    Create {
        /// Task id.
        #[arg(long, value_name = "ID")]
        task: String,
        /// Explicit run id; a generated id is used when omitted.
        #[arg(long)]
        id: Option<String>,
    },
    /// Transition a run to another status.
    Transition {
        #[arg(long)]
        id: String,
        #[arg(long, value_name = "STATUS")]
        to: String,
        #[arg(long)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum StepCommand {
    /// Create a step for a run.
    Create {
        /// Run id.
        #[arg(long, value_name = "ID")]
        run: String,
        /// Step kind.
        #[arg(long)]
        kind: String,
        /// Explicit step id; a generated id is used when omitted.
        #[arg(long)]
        id: Option<String>,
    },
    /// Transition a step to another status.
    Transition {
        #[arg(long)]
        id: String,
        #[arg(long, value_name = "STATUS")]
        to: String,
        #[arg(long)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum ProposalCommand {
    /// Create a proposal.
    Create {
        /// Explicit proposal id; a generated id is used when omitted.
        #[arg(long)]
        id: Option<String>,
    },
    /// Transition a proposal to another status.
    Transition {
        #[arg(long)]
        id: String,
        #[arg(long, value_name = "STATUS")]
        to: String,
        #[arg(long)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum ReplayCommand {
    /// Verify the chain, then compare the stored projection with a fresh replay.
    /// Read-only: never repairs or rewrites the on-disk projection.
    Verify,
    /// Rebuild the on-disk projection from the event log (explicit write).
    Rebuild,
}

#[derive(Debug, Subcommand)]
enum AdapterCommand {
    /// Run adapter conformance against a manifest and command.
    Check {
        /// Path to orsi-adapter.json.
        #[arg(long, value_name = "PATH")]
        manifest: PathBuf,
        /// Adapter command, after `--`.
        #[arg(last = true, required = true, num_args = 1.., value_name = "COMMAND")]
        command: Vec<String>,
    },
    /// List validated adapter manifests under the home adapters directory.
    List {
        /// Emit the list as JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(serde::Serialize)]
struct StatusView<'a> {
    id: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    status: &'a str,
}

#[derive(serde::Serialize)]
struct AdapterSummary {
    id: String,
    kind: String,
    version: String,
}

const TASK_STATUSES: &[&str] = &[
    "created",
    "planning",
    "running",
    "waiting",
    "succeeded",
    "failed",
    "cancelled",
];
const RUN_STATUSES: &[&str] = &[
    "started",
    "running",
    "waiting",
    "succeeded",
    "failed",
    "cancelled",
];
const STEP_STATUSES: &[&str] = &[
    "pending",
    "ready",
    "running",
    "succeeded",
    "failed",
    "skipped",
    "cancelled",
];
const PROPOSAL_STATUSES: &[&str] = &[
    "draft",
    "evaluating",
    "approved",
    "rejected",
    "applied",
    "rolled_back",
];

pub fn main() -> i32 {
    match execute(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error:#}");
            1
        }
    }
}

fn execute(cli: Cli) -> Result<i32> {
    let Cli { home, command } = cli;
    let home = home.as_deref();
    match command {
        Commands::Init => init(home),
        Commands::Version => {
            print_version();
            Ok(0)
        }
        Commands::Doctor { json } => doctor_report(home, json),
        Commands::Task { command } => task(command, home),
        Commands::Run { command } => run(command, home),
        Commands::Step { command } => step(command, home),
        Commands::Proposal { command } => proposal(command, home),
        Commands::Status { id, json } => status(&id, json, home),
        Commands::Events { limit, json } => events(limit, json, home),
        Commands::Replay { command } => replay(command, home),
        Commands::Adapter { command } => adapter(command, home),
    }
}

fn init(home: Option<&Path>) -> Result<i32> {
    let root = init_root(home)?;
    let home = OrsiHome::init(&root)?;
    println!("{}", home.root().display());
    Ok(0)
}

fn init_root(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(root) = explicit {
        return Ok(root.to_path_buf());
    }
    if let Some(root) = std::env::var_os("ORSI_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(root));
    }
    let user_home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("HOME is not set; pass --home or ORSI_HOME"))?;
    Ok(PathBuf::from(user_home).join(".orsi"))
}

fn print_version() {
    println!("orsi {}", env!("CARGO_PKG_VERSION"));
    println!("schema {}", schema::SCHEMA_VERSION);
}

fn doctor_report(home: Option<&Path>, json: bool) -> Result<i32> {
    if json {
        let outcome =
            OrsiHome::discover(home.map(Path::to_path_buf)).and_then(|home| doctor::run(&home));
        return Ok(match outcome {
            Ok(report) => {
                println!("{}", serde_json::to_string_pretty(&report)?);
                if report.ok { 0 } else { 1 }
            }
            Err(error) => {
                let failure = serde_json::json!({
                    "ok": false,
                    "error": format!("{error:#}"),
                });
                println!("{}", serde_json::to_string_pretty(&failure)?);
                1
            }
        });
    }

    let home = OrsiHome::discover(home.map(Path::to_path_buf))?;
    let report = doctor::run(&home)?;
    for check in &report.checks {
        println!("[{}] {}: {}", verdict(check.ok), check.name, check.detail);
    }
    println!("doctor: {}", verdict(report.ok));
    Ok(if report.ok { 0 } else { 1 })
}

fn task(command: TaskCommand, home: Option<&Path>) -> Result<i32> {
    let mut kernel = open_kernel(home)?;
    match command {
        TaskCommand::Create { goal, id, parent } => {
            let task_id = id.unwrap_or_else(new_entity_id);
            kernel.execute(Command::CreateTask {
                task_id: task_id.clone(),
                goal,
                parent_id: parent,
            })?;
            println!("{task_id}");
        }
        TaskCommand::Transition { id, to, reason } => {
            let to = parse_task_status(&to)?;
            kernel.execute(Command::TransitionTask {
                task_id: id,
                to,
                reason,
            })?;
        }
    }
    Ok(0)
}

fn run(command: RunCommand, home: Option<&Path>) -> Result<i32> {
    let mut kernel = open_kernel(home)?;
    match command {
        RunCommand::Create { task, id } => {
            let run_id = id.unwrap_or_else(new_entity_id);
            kernel.execute(Command::CreateRun {
                run_id: run_id.clone(),
                task_id: task,
            })?;
            println!("{run_id}");
        }
        RunCommand::Transition { id, to, reason } => {
            let to = parse_run_status(&to)?;
            kernel.execute(Command::TransitionRun {
                run_id: id,
                to,
                reason,
            })?;
        }
    }
    Ok(0)
}

fn step(command: StepCommand, home: Option<&Path>) -> Result<i32> {
    let mut kernel = open_kernel(home)?;
    match command {
        StepCommand::Create { run, kind, id } => {
            let step_id = id.unwrap_or_else(new_entity_id);
            kernel.execute(Command::CreateStep {
                step_id: step_id.clone(),
                run_id: run,
                kind,
            })?;
            println!("{step_id}");
        }
        StepCommand::Transition { id, to, reason } => {
            let to = parse_step_status(&to)?;
            kernel.execute(Command::TransitionStep {
                step_id: id,
                to,
                reason,
            })?;
        }
    }
    Ok(0)
}

fn proposal(command: ProposalCommand, home: Option<&Path>) -> Result<i32> {
    let mut kernel = open_kernel(home)?;
    match command {
        ProposalCommand::Create { id } => {
            let proposal_id = id.unwrap_or_else(new_entity_id);
            kernel.execute(Command::CreateProposal {
                proposal_id: proposal_id.clone(),
            })?;
            println!("{proposal_id}");
        }
        ProposalCommand::Transition { id, to, reason } => {
            let to = parse_proposal_status(&to)?;
            kernel.execute(Command::TransitionProposal {
                proposal_id: id,
                to,
                reason,
            })?;
        }
    }
    Ok(0)
}

fn status(id: &str, json: bool, home: Option<&Path>) -> Result<i32> {
    let kernel = open_kernel_read_only(home)?;
    match kernel.status(id)? {
        None => {
            if json {
                let missing = serde_json::json!({"id": id, "found": false});
                println!("{}", serde_json::to_string_pretty(&missing)?);
            } else {
                println!("not found");
            }
            Ok(1)
        }
        Some(entity) => {
            let (kind, name) = entity_kind_and_status(&entity);
            if json {
                let view = StatusView {
                    id,
                    kind,
                    status: name,
                };
                println!("{}", serde_json::to_string_pretty(&view)?);
            } else {
                println!("{kind} {name}");
            }
            Ok(0)
        }
    }
}

fn events(limit: Option<u64>, json: bool, home: Option<&Path>) -> Result<i32> {
    let kernel = open_kernel_read_only(home)?;
    let events = kernel.store().events()?;
    let selected = limited(&events, limit);
    if json {
        println!("{}", serde_json::to_string_pretty(selected)?);
    } else {
        for event in selected {
            print_event(event);
        }
    }
    Ok(0)
}

fn limited<'a>(events: &'a [Event], limit: Option<u64>) -> &'a [Event] {
    let count = limit
        .map(|limit| usize::try_from(limit).unwrap_or(usize::MAX))
        .unwrap_or(events.len())
        .min(events.len());
    &events[..count]
}

fn print_event(event: &Event) {
    println!(
        "{}\t{}\t{}\t{}",
        event.seq, event.event_type, event.event_id, event.recorded_at
    );
}

fn replay(command: ReplayCommand, home: Option<&Path>) -> Result<i32> {
    let home = OrsiHome::discover(home.map(Path::to_path_buf))?;
    match command {
        ReplayCommand::Verify => verify_replay(&home),
        ReplayCommand::Rebuild => rebuild_replay(&home),
    }
}

/// Read-only verification. A broken chain is reported before any projection
/// work; a healthy chain is replayed into an in-memory store and compared by
/// digest and head. Meta, events, head, and the stored digest all come from one
/// snapshot transaction, so they cannot be observed at different moments. The
/// online projection is never touched.
fn verify_replay(home: &OrsiHome) -> Result<i32> {
    let store = EventStore::open_read_only(home.db_path())?;
    let snapshot = store.snapshot()?;
    let report = match snapshot.verify_chain() {
        Ok(report) => report,
        Err(error) => {
            eprintln!("event chain broken: {error}");
            return Ok(1);
        }
    };

    let mut replay = EventStore::open_in_memory()?;
    for event in &snapshot.events {
        replay.append(event.draft())?;
    }
    let replayed_digest = replay.state_digest()?;
    let replayed_head = replay.head()?;
    let replayed_head_hash = replayed_head.as_ref().map(|event| event.hash.as_str());
    let stored_head_hash = snapshot.head.as_ref().map(|event| event.hash.as_str());

    if replayed_digest != snapshot.state_digest {
        println!(
            "projection digest mismatch: stored {} replayed {replayed_digest}",
            snapshot.state_digest
        );
        return Ok(1);
    }
    if replayed_head_hash != stored_head_hash {
        println!(
            "projection head mismatch: stored {} replayed {}",
            stored_head_hash.unwrap_or("none"),
            replayed_head_hash.unwrap_or("none")
        );
        return Ok(1);
    }

    println!(
        "projection digest verified: {} ({} events, head {})",
        snapshot.state_digest, report.events, report.head_hash
    );
    Ok(0)
}

/// Explicit projection rebuild. Refuses to write when the chain is broken.
fn rebuild_replay(home: &OrsiHome) -> Result<i32> {
    let mut store = EventStore::open(home.db_path())?;
    store.verify_chain()?;
    store.rebuild_projection()?;
    println!("projection rebuilt: {}", store.state_digest()?);
    Ok(0)
}

fn adapter(command: AdapterCommand, home: Option<&Path>) -> Result<i32> {
    match command {
        AdapterCommand::Check { manifest, command } => {
            let report = conformance(&manifest, &command)?;
            for check in &report.checks {
                println!("[{}] {}: {}", verdict(check.ok), check.name, check.detail);
            }
            println!("adapter {}: {}", report.manifest.id, verdict(report.ok));
            Ok(if report.ok { 0 } else { 1 })
        }
        AdapterCommand::List { json } => {
            let home = OrsiHome::discover(home.map(Path::to_path_buf))?;
            let adapters = collect_adapters(&home)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&adapters)?);
            } else {
                for adapter in &adapters {
                    println!("{}\t{}\t{}", adapter.id, adapter.kind, adapter.version);
                }
            }
            Ok(0)
        }
    }
}

fn collect_adapters(home: &OrsiHome) -> Result<Vec<AdapterSummary>> {
    let adapters_dir = home.adapters_path();
    let entries = match std::fs::read_dir(&adapters_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("reading {}", adapters_dir.display()));
        }
    };

    let mut manifest_paths = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| format!("reading {}", adapters_dir.display()))?;
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("orsi-adapter.json");
        if manifest_path.is_file() {
            manifest_paths.push(manifest_path);
        }
    }
    manifest_paths.sort();

    let mut adapters = Vec::with_capacity(manifest_paths.len());
    for path in manifest_paths {
        let manifest = AdapterManifest::load(&path)
            .with_context(|| format!("loading adapter manifest {}", path.display()))?;
        manifest
            .validate()
            .with_context(|| format!("validating adapter manifest {}", path.display()))?;
        adapters.push(AdapterSummary {
            id: manifest.id,
            kind: manifest.kind,
            version: manifest.version,
        });
    }
    adapters.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(adapters)
}

fn open_kernel(home: Option<&Path>) -> Result<Kernel> {
    let home = OrsiHome::discover(home.map(Path::to_path_buf))?;
    Ok(Kernel::open(home.db_path())?)
}

fn open_kernel_read_only(home: Option<&Path>) -> Result<Kernel> {
    let home = OrsiHome::discover(home.map(Path::to_path_buf))?;
    Ok(Kernel::open_read_only(home.db_path())?)
}

fn new_entity_id() -> String {
    // EventDraft is the core's only public UUIDv7 source; reuse it instead of
    // adding a uuid dependency to the CLI.
    EventDraft::new("entity", Actor::kernel(), serde_json::Value::Null).event_id
}

fn entity_kind_and_status(entity: &EntityStatus) -> (&'static str, &'static str) {
    match entity {
        EntityStatus::Task(status) => ("task", status.as_str()),
        EntityStatus::Run(status) => ("run", status.as_str()),
        EntityStatus::Step(status) => ("step", status.as_str()),
        EntityStatus::Proposal(status) => ("proposal", status.as_str()),
    }
}

fn parse_task_status(raw: &str) -> Result<TaskStatus> {
    TaskStatus::parse(raw).ok_or_else(|| invalid_status("task", raw, TASK_STATUSES))
}

fn parse_run_status(raw: &str) -> Result<RunStatus> {
    RunStatus::parse(raw).ok_or_else(|| invalid_status("run", raw, RUN_STATUSES))
}

fn parse_step_status(raw: &str) -> Result<StepStatus> {
    StepStatus::parse(raw).ok_or_else(|| invalid_status("step", raw, STEP_STATUSES))
}

fn parse_proposal_status(raw: &str) -> Result<ProposalStatus> {
    ProposalStatus::parse(raw).ok_or_else(|| invalid_status("proposal", raw, PROPOSAL_STATUSES))
}

fn invalid_status(kind: &str, raw: &str, valid: &[&str]) -> anyhow::Error {
    anyhow!(
        "invalid {kind} status `{raw}`; valid values: {}",
        valid.join(", ")
    )
}

fn verdict(ok: bool) -> &'static str {
    if ok { "ok" } else { "fail" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn cli(home: &Path, command: Commands) -> Cli {
        Cli {
            home: Some(home.to_path_buf()),
            command,
        }
    }

    fn init_home(home: &Path) -> Result<()> {
        assert_eq!(execute(cli(home, Commands::Init))?, 0);
        Ok(())
    }

    #[test]
    fn init_is_idempotent_and_preserves_data() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("home");
        init_home(&home)?;

        let marker = home.join("keep.txt");
        fs::write(&marker, b"keep")?;
        init_home(&home)?;

        assert_eq!(fs::read(&marker)?, b"keep");
        assert!(home.join("orsi.db").is_file());
        assert!(home.join("config.json").is_file());
        Ok(())
    }

    #[test]
    fn lifecycle_commands_update_status_and_replay() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("home");
        init_home(&home)?;

        let steps = [
            Commands::Task {
                command: TaskCommand::Create {
                    goal: "ship".to_string(),
                    id: Some("t1".to_string()),
                    parent: None,
                },
            },
            Commands::Task {
                command: TaskCommand::Transition {
                    id: "t1".to_string(),
                    to: "planning".to_string(),
                    reason: None,
                },
            },
            Commands::Task {
                command: TaskCommand::Transition {
                    id: "t1".to_string(),
                    to: "running".to_string(),
                    reason: Some("go".to_string()),
                },
            },
            Commands::Run {
                command: RunCommand::Create {
                    task: "t1".to_string(),
                    id: Some("r1".to_string()),
                },
            },
            Commands::Run {
                command: RunCommand::Transition {
                    id: "r1".to_string(),
                    to: "running".to_string(),
                    reason: None,
                },
            },
            Commands::Step {
                command: StepCommand::Create {
                    run: "r1".to_string(),
                    kind: "tool".to_string(),
                    id: Some("s1".to_string()),
                },
            },
            Commands::Step {
                command: StepCommand::Transition {
                    id: "s1".to_string(),
                    to: "ready".to_string(),
                    reason: None,
                },
            },
            Commands::Proposal {
                command: ProposalCommand::Create {
                    id: Some("p1".to_string()),
                },
            },
            Commands::Proposal {
                command: ProposalCommand::Transition {
                    id: "p1".to_string(),
                    to: "evaluating".to_string(),
                    reason: None,
                },
            },
        ];
        for command in steps {
            assert_eq!(execute(cli(&home, command))?, 0);
        }

        {
            let kernel = Kernel::open(home.join("orsi.db"))?;
            assert_eq!(
                kernel.status("t1")?,
                Some(EntityStatus::Task(TaskStatus::Running))
            );
            assert_eq!(
                kernel.status("r1")?,
                Some(EntityStatus::Run(RunStatus::Running))
            );
            assert_eq!(
                kernel.status("s1")?,
                Some(EntityStatus::Step(StepStatus::Ready))
            );
            assert_eq!(
                kernel.status("p1")?,
                Some(EntityStatus::Proposal(ProposalStatus::Evaluating))
            );
            assert_eq!(kernel.store().event_count()?, 9);
        }

        assert_eq!(
            execute(cli(
                &home,
                Commands::Status {
                    id: "t1".to_string(),
                    json: true,
                },
            ))?,
            0
        );
        assert_eq!(
            execute(cli(
                &home,
                Commands::Status {
                    id: "missing".to_string(),
                    json: false,
                },
            ))?,
            1
        );
        assert_eq!(
            execute(cli(
                &home,
                Commands::Events {
                    limit: Some(3),
                    json: true,
                },
            ))?,
            0
        );
        assert_eq!(
            execute(cli(
                &home,
                Commands::Replay {
                    command: ReplayCommand::Verify,
                },
            ))?,
            0
        );
        assert_eq!(execute(cli(&home, Commands::Doctor { json: true }))?, 0);
        Ok(())
    }

    #[test]
    fn illegal_transition_is_an_error() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("home");
        init_home(&home)?;
        execute(cli(
            &home,
            Commands::Task {
                command: TaskCommand::Create {
                    goal: "ship".to_string(),
                    id: Some("t1".to_string()),
                    parent: None,
                },
            },
        ))?;

        let error = execute(cli(
            &home,
            Commands::Task {
                command: TaskCommand::Transition {
                    id: "t1".to_string(),
                    to: "succeeded".to_string(),
                    reason: None,
                },
            },
        ))
        .unwrap_err();
        assert!(error.to_string().contains("invalid transition"));
        Ok(())
    }

    #[test]
    fn replay_verify_detects_drift_without_writing_and_rebuild_repairs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("home");
        init_home(&home)?;
        execute(cli(
            &home,
            Commands::Task {
                command: TaskCommand::Create {
                    goal: "ship".to_string(),
                    id: Some("t1".to_string()),
                    parent: None,
                },
            },
        ))?;

        {
            let store = EventStore::open(home.join("orsi.db"))?;
            store.conn().execute(
                "UPDATE tasks SET status = 'failed' WHERE task_id = 't1'",
                [],
            )?;
        }

        let verify = || {
            execute(cli(
                &home,
                Commands::Replay {
                    command: ReplayCommand::Verify,
                },
            ))
        };
        // Verify reports drift and leaves the online projection untouched.
        assert_eq!(verify()?, 1);
        assert_eq!(verify()?, 1);
        {
            let store = EventStore::open(home.join("orsi.db"))?;
            assert_eq!(
                store.entity_status("t1")?,
                Some(EntityStatus::Task(TaskStatus::Failed))
            );
        }

        // Repair only happens through the explicit rebuild command.
        assert_eq!(
            execute(cli(
                &home,
                Commands::Replay {
                    command: ReplayCommand::Rebuild,
                },
            ))?,
            0
        );
        assert_eq!(verify()?, 0);
        {
            let store = EventStore::open(home.join("orsi.db"))?;
            assert_eq!(
                store.entity_status("t1")?,
                Some(EntityStatus::Task(TaskStatus::Created))
            );
        }
        Ok(())
    }

    #[test]
    fn doctor_exits_one_on_failure() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("home");
        init_home(&home)?;
        execute(cli(
            &home,
            Commands::Task {
                command: TaskCommand::Create {
                    goal: "ship".to_string(),
                    id: Some("t1".to_string()),
                    parent: None,
                },
            },
        ))?;

        {
            let store = EventStore::open(home.join("orsi.db"))?;
            store.conn().execute(
                "UPDATE events SET event_type = 'task/tampered' WHERE seq = 1",
                [],
            )?;
        }

        assert_eq!(execute(cli(&home, Commands::Doctor { json: false }))?, 1);
        assert_eq!(execute(cli(&home, Commands::Doctor { json: true }))?, 1);
        Ok(())
    }

    #[test]
    fn invalid_status_lists_valid_values() {
        let task = parse_task_status("done").unwrap_err().to_string();
        assert!(task.contains("invalid task status `done`"));
        assert!(task.contains("created"));
        assert!(task.contains("cancelled"));

        let proposal = parse_proposal_status("done").unwrap_err().to_string();
        assert!(proposal.contains("rolled_back"));
    }

    #[test]
    fn adapter_list_loads_and_sorts_manifests() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home_path = dir.path().join("home");
        init_home(&home_path)?;
        fs::create_dir_all(home_path.join("adapters").join("empty"))?;

        for (dir_name, id, kind) in [("b", "zeta", "tool"), ("a", "alpha", "host")] {
            let adapter_dir = home_path.join("adapters").join(dir_name);
            fs::create_dir_all(&adapter_dir)?;
            let manifest = serde_json::json!({
                "id": id,
                "kind": kind,
                "protocol": "0.1",
                "version": "0.1.0",
                "capabilities": {},
                "limits": {},
                "permissions": [],
                "artifacts": [],
            });
            fs::write(
                adapter_dir.join("orsi-adapter.json"),
                serde_json::to_vec(&manifest)?,
            )?;
        }

        let home = OrsiHome::open(&home_path)?;
        let adapters = collect_adapters(&home)?;
        assert_eq!(adapters.len(), 2);
        assert_eq!(adapters[0].id, "alpha");
        assert_eq!(adapters[0].kind, "host");
        assert_eq!(adapters[1].id, "zeta");

        assert_eq!(
            execute(cli(
                &home_path,
                Commands::Adapter {
                    command: AdapterCommand::List { json: true },
                }
            ))?,
            0
        );
        Ok(())
    }

    #[test]
    fn adapter_list_rejects_invalid_manifest() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let home_path = dir.path().join("home");
        init_home(&home_path)?;
        let adapter_dir = home_path.join("adapters").join("broken");
        fs::create_dir_all(&adapter_dir)?;
        fs::write(
            adapter_dir.join("orsi-adapter.json"),
            br#"{"id": "", "kind": "host", "protocol": "0.1", "version": "0.1.0"}"#,
        )?;

        let home = OrsiHome::open(&home_path)?;
        assert!(collect_adapters(&home).is_err());
        Ok(())
    }

    #[test]
    fn limited_returns_prefix_in_seq_order() -> Result<()> {
        let events = vec![
            Event {
                seq: 1,
                event_id: "e1".to_string(),
                event_type: "task/created".to_string(),
                actor: Actor::kernel(),
                task_id: Some("t1".to_string()),
                run_id: None,
                attempt_id: None,
                step_id: None,
                payload: serde_json::Value::Null,
                prev_hash: "0".to_string(),
                hash: "1".to_string(),
                recorded_at: "2026-11-02T00:00:00+00:00".to_string(),
            },
            Event {
                seq: 2,
                event_id: "e2".to_string(),
                event_type: "run/created".to_string(),
                actor: Actor::kernel(),
                task_id: Some("t1".to_string()),
                run_id: Some("r1".to_string()),
                attempt_id: None,
                step_id: None,
                payload: serde_json::Value::Null,
                prev_hash: "1".to_string(),
                hash: "2".to_string(),
                recorded_at: "2026-11-02T00:00:01+00:00".to_string(),
            },
        ];

        assert_eq!(limited(&events, None).len(), 2);
        assert_eq!(limited(&events, Some(1))[0].seq, 1);
        assert_eq!(limited(&events, Some(0)).len(), 0);
        assert_eq!(limited(&events, Some(99)).len(), 2);
        Ok(())
    }
}
