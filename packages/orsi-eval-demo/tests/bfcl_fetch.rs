//! `--fetch-bfcl` tests: pinned local fetches, sidecars, repository rejection,
//! overwrite policy and CLI usage errors.
//!
//! Every source is synthesized in a tempdir; no test reaches the network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use orsi_eval_demo::bfcl_fetch::{
    self, ANSWERS_FILE, FetchError, FetchSource, Pins, QUESTIONS_FILE, REVISION_FILE,
    SHA256SUMS_FILE,
};
use orsi_eval_demo::tool_suite;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");
const SYNTHETIC_REVISION: &str = "synthetic-fetch-revision";

struct Fixture {
    _temp: TempDir,
    source: PathBuf,
    target: PathBuf,
    pins: Pins,
    questions: String,
    answers: String,
}

fn question_line() -> String {
    let question = json!({
        "id": "bfcl_fetch_0",
        "question": [[{"role": "user", "content": "synthesized fetch fixture"}]],
        "function": [{
            "name": "fetch_fixture",
            "description": "synthesized fetch fixture",
            "parameters": {
                "type": "dict",
                "properties": {"value": {"type": "string"}},
                "required": ["value"]
            }
        }]
    });
    format!(
        "{}\n",
        serde_json::to_string(&question).expect("question JSON")
    )
}

fn answer_line() -> String {
    let answer = json!({
        "id": "bfcl_fetch_0",
        "ground_truth": [{"fetch_fixture": {"value": ["ok"]}}]
    });
    format!("{}\n", serde_json::to_string(&answer).expect("answer JSON"))
}

fn fixture() -> Fixture {
    let temp = TempDir::new().expect("tempdir");
    let source = temp.path().join("source");
    fs::create_dir_all(source.join("possible_answer")).expect("create source dirs");
    let questions = question_line();
    let answers = answer_line();
    fs::write(source.join(QUESTIONS_FILE), &questions).expect("write questions");
    fs::write(source.join(ANSWERS_FILE), &answers).expect("write answers");
    let pins = Pins {
        revision: SYNTHETIC_REVISION.to_string(),
        questions_sha256: sha256_hex(questions.as_bytes()),
        possible_answer_sha256: sha256_hex(answers.as_bytes()),
    };
    let target = temp.path().join("target");
    Fixture {
        _temp: temp,
        source,
        target,
        pins,
        questions,
        answers,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn expected_sums(fixture: &Fixture) -> String {
    format!(
        "{}  {}\n{}  {}\n",
        fixture.pins.questions_sha256,
        QUESTIONS_FILE,
        fixture.pins.possible_answer_sha256,
        ANSWERS_FILE
    )
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return files;
    };
    for entry in entries {
        let entry = entry.expect("directory entry");
        let path = entry.path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run orsi-eval-demo")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn local_source_fetches_and_writes_sidecars() {
    let fixture = fixture();
    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("local fetch");

    assert_eq!(report.schema_version, "res0-bfcl-fetch-2");
    assert_eq!(report.source, fixture.source.display().to_string());
    assert_eq!(report.target, fixture.target.display().to_string());
    assert_eq!(report.revision, SYNTHETIC_REVISION);
    assert!(!report.forced);
    assert!(report.sha256sums_written);
    assert!(report.revision_written);
    assert_eq!(report.files.len(), 2);
    assert_eq!(report.files[0].name, QUESTIONS_FILE);
    assert_eq!(report.files[0].bytes, fixture.questions.len() as u64);
    assert_eq!(report.files[0].sha256, fixture.pins.questions_sha256);
    assert_eq!(report.files[1].name, ANSWERS_FILE);
    assert_eq!(report.files[1].bytes, fixture.answers.len() as u64);
    assert_eq!(report.files[1].sha256, fixture.pins.possible_answer_sha256);

    assert_eq!(
        fs::read_to_string(fixture.target.join(QUESTIONS_FILE)).expect("questions"),
        fixture.questions
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(ANSWERS_FILE)).expect("answers"),
        fixture.answers
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(SHA256SUMS_FILE)).expect("SHA256SUMS"),
        expected_sums(&fixture)
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(REVISION_FILE)).expect("REVISION"),
        format!("{SYNTHETIC_REVISION}\n")
    );
    assert!(
        files_under(&fixture.target)
            .iter()
            .all(|path| !path.to_string_lossy().ends_with(".part")
                && !path.to_string_lossy().ends_with(".tmp")),
        "a successful fetch leaves no .part or sidecar temporary files"
    );

    let dataset = tool_suite::load_dataset(&fixture.target).expect("tool suite reads fetched data");
    assert_eq!(dataset.sha256sums_verified, Some(true));
    assert_eq!(dataset.revision.as_deref(), Some(SYNTHETIC_REVISION));
    assert_eq!(dataset.questions_sha256, fixture.pins.questions_sha256);
    assert_eq!(
        dataset.possible_answer_sha256,
        fixture.pins.possible_answer_sha256
    );
    assert_eq!(dataset.cases.len(), 1);
}

#[test]
fn wrong_hash_removes_part_and_keeps_target_empty() {
    let mut fixture = fixture();
    fixture.pins.questions_sha256 = "0".repeat(64);
    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("hash mismatch must fail");
    match error {
        FetchError::HashMismatch { file, .. } => assert_eq!(file, QUESTIONS_FILE),
        other => panic!("expected a hash mismatch, got {other}"),
    }
    assert!(
        files_under(&fixture.target).is_empty(),
        "target must contain no files after a hash mismatch: {:?}",
        files_under(&fixture.target)
    );
    assert!(!fixture.target.join(QUESTIONS_FILE).exists());
    assert!(!fixture.target.join(ANSWERS_FILE).exists());
}

#[test]
fn repo_target_is_rejected() {
    let fixture = fixture();
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let target = repo_root.join(format!("bfcl-fetch-repo-reject-{nanos}"));
    assert!(!target.exists());
    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("repository target must be rejected");
    assert!(
        matches!(error, FetchError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
    assert!(!target.exists(), "rejection must not create the target");

    let traversal = repo_root
        .join("packages")
        .join("..")
        .join(format!("bfcl-fetch-repo-reject-{nanos}"));
    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &traversal,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("`..` traversal into the repository must be rejected");
    assert!(
        matches!(error, FetchError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
    assert!(!target.exists());
}

fn prepare_conflicting_target(fixture: &Fixture) -> PathBuf {
    fs::create_dir_all(fixture.target.join("possible_answer")).expect("create target dirs");
    let marker = fixture.target.join("keep-me.txt");
    fs::write(&marker, "unrelated\n").expect("write marker");
    fs::write(fixture.target.join(QUESTIONS_FILE), "old questions\n").expect("write old file");
    marker
}

#[test]
fn existing_file_without_force_fails() {
    let fixture = fixture();
    let marker = prepare_conflicting_target(&fixture);
    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("differing existing file must be refused");
    assert!(
        matches!(error, FetchError::ExistingFileDiffers { .. }),
        "expected ExistingFileDiffers, got {error}"
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(QUESTIONS_FILE)).expect("old file"),
        "old questions\n"
    );
    assert!(!fixture.target.join(ANSWERS_FILE).exists());
    assert!(!fixture.target.join(SHA256SUMS_FILE).exists());
    assert!(!fixture.target.join(REVISION_FILE).exists());
    assert_eq!(
        fs::read_to_string(&marker).expect("marker"),
        "unrelated\n",
        "a refused fetch does not touch unrelated files"
    );
}

#[test]
fn existing_file_with_force_succeeds() {
    let fixture = fixture();
    let marker = prepare_conflicting_target(&fixture);
    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        true,
    )
    .expect("forced fetch");
    assert!(report.forced);
    assert_eq!(
        fs::read_to_string(fixture.target.join(QUESTIONS_FILE)).expect("questions"),
        fixture.questions
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(ANSWERS_FILE)).expect("answers"),
        fixture.answers
    );
    assert_eq!(
        fs::read_to_string(&marker).expect("marker"),
        "unrelated\n",
        "--force only replaces the two dataset files and the sidecars"
    );
    assert!(fixture.target.join(SHA256SUMS_FILE).exists());
    assert!(fixture.target.join(REVISION_FILE).exists());
}

#[test]
fn existing_identical_file_does_not_require_force() {
    let fixture = fixture();
    fs::create_dir_all(fixture.target.join("possible_answer")).expect("create target dirs");
    fs::write(fixture.target.join(QUESTIONS_FILE), &fixture.questions).expect("write identical");
    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("identical existing file is not a conflict");
    assert!(!report.forced);
}

#[test]
fn missing_source_file_fails() {
    let fixture = fixture();
    fs::remove_file(fixture.source.join(ANSWERS_FILE)).expect("remove source answer");
    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("missing source must fail");
    assert!(
        matches!(&error, FetchError::SourceFileMissing(path) if path.ends_with(ANSWERS_FILE)),
        "expected SourceFileMissing for the answers file, got {error}"
    );
    assert!(
        !fixture.target.exists(),
        "source validation happens before the target is created"
    );
}

#[test]
fn report_json_shape() {
    let fixture = fixture();
    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("local fetch");
    let value = serde_json::to_value(&report).expect("report JSON");
    assert_eq!(value["schema_version"], "res0-bfcl-fetch-2");
    assert_eq!(value["source"], fixture.source.display().to_string());
    assert_eq!(value["target"], fixture.target.display().to_string());
    assert_eq!(value["revision"], SYNTHETIC_REVISION);
    assert_eq!(value["sha256sums_written"], true);
    assert_eq!(value["revision_written"], true);
    assert_eq!(value["forced"], false);
    assert_eq!(value["attestation"], "local_acquisition_not_attestation");
    assert!(
        value["license"]
            .as_str()
            .expect("license string")
            .contains("apache-2.0")
    );
    assert!(value["caveats"].as_array().expect("caveats array").len() >= 3);
    let files = value["files"].as_array().expect("files array");
    assert_eq!(files.len(), 2);
    for file in files {
        assert!(file["name"].is_string());
        assert!(file["bytes"].as_u64().is_some());
        assert_eq!(file["sha256"].as_str().expect("sha256").len(), 64);
    }
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("report object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "attestation",
            "caveats",
            "files",
            "forced",
            "license",
            "revision",
            "revision_written",
            "schema_version",
            "sha256sums_written",
            "source",
            "target",
        ]
    );
}

#[test]
fn cli_fetch_missing_value_exits_2() {
    let output = run(&["--fetch-bfcl"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--fetch-bfcl requires a directory path"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_fetch_with_tool_suite_exits_2() {
    let output = run(&[
        "--fetch-bfcl",
        "/tmp/orsi-bfcl-fetch-cli-test",
        "--tool-suite",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--fetch-bfcl cannot be combined with --tool-suite"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_fetch_with_ledger_run_all_or_out_exits_2() {
    for extra in [
        vec!["--ledger", "/tmp/orsi-bfcl-fetch-cli-ledger.jsonl"],
        vec!["--run-all"],
        vec!["--out", "/tmp/orsi-bfcl-fetch-cli-out.json"],
        vec!["--compare", "/tmp/orsi-bfcl-fetch-cli-ledger.jsonl"],
        vec!["--history", "/tmp/orsi-bfcl-fetch-cli-ledger.jsonl"],
    ] {
        let mut args = vec!["--fetch-bfcl", "/tmp/orsi-bfcl-fetch-cli-test"];
        args.extend(extra.iter().copied());
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should be a usage error; stderr: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("--fetch-bfcl cannot be combined with"),
            "stderr for {args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn cli_force_without_fetch_exits_2() {
    let output = run(&["--force"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--force requires --fetch-bfcl"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn report_serializes_bytes_as_numbers_and_hashes_as_hex() {
    let fixture = fixture();
    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("local fetch");
    let value: Value =
        serde_json::from_str(&serde_json::to_string(&report).expect("serialize report"))
            .expect("parse report");
    for file in value["files"].as_array().expect("files") {
        let hash = file["sha256"].as_str().expect("sha256");
        assert!(hash.chars().all(|character| character.is_ascii_hexdigit()));
        assert_eq!(hash.to_ascii_lowercase(), hash);
    }
}

#[test]
fn sidecar_directory_is_rejected_before_data_files() {
    let fixture = fixture();
    fs::create_dir_all(&fixture.target).expect("create target");
    fs::create_dir(fixture.target.join(SHA256SUMS_FILE)).expect("create sidecar directory");
    let marker = fixture.target.join("keep-me.txt");
    fs::write(&marker, "unrelated\n").expect("write marker");

    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("a directory sidecar destination must fail before publishing");

    assert!(
        matches!(&error, FetchError::DestinationNotFile(path) if path.ends_with(SHA256SUMS_FILE)),
        "expected DestinationNotFile for the sidecar, got {error}"
    );
    assert!(!fixture.target.join(QUESTIONS_FILE).exists());
    assert!(!fixture.target.join(ANSWERS_FILE).exists());
    assert_eq!(fs::read_to_string(&marker).expect("marker"), "unrelated\n");
}

#[test]
fn sidecars_are_rebuilt_without_force() {
    let fixture = fixture();
    fs::create_dir_all(&fixture.target).expect("create target");
    fs::write(fixture.target.join(SHA256SUMS_FILE), "custom sums\n").expect("write custom sums");
    fs::write(fixture.target.join(REVISION_FILE), "old revision\n").expect("write old revision");

    let report = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("sidecars are command-owned outputs and do not require force");

    assert!(!report.forced);
    assert_eq!(
        fs::read_to_string(fixture.target.join(SHA256SUMS_FILE)).expect("SHA256SUMS"),
        expected_sums(&fixture)
    );
    assert_eq!(
        fs::read_to_string(fixture.target.join(REVISION_FILE)).expect("REVISION"),
        format!("{SYNTHETIC_REVISION}\n")
    );
}

#[test]
fn preexisting_part_file_is_not_deleted() {
    let fixture = fixture();
    fs::create_dir_all(&fixture.target).expect("create target");
    let stale = fixture.target.join("BFCL_v3_simple.json.part");
    fs::write(&stale, "stale temporary file\n").expect("write stale part");

    bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect("local fetch");

    assert_eq!(
        fs::read_to_string(&stale).expect("stale part remains"),
        "stale temporary file\n",
        "each fetch uses a unique .part name and must not delete unrelated files"
    );
}

#[test]
fn target_inside_runtime_discovered_repository_is_rejected() {
    let fixture = fixture();
    let repo = fixture._temp.path().join("fake-repo");
    fs::create_dir_all(repo.join(".git")).expect("create fake repository marker");
    let target = repo.join("nested").join("data");
    assert!(!target.exists());

    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("a target inside a discovered checkout must be rejected");

    assert!(
        matches!(error, FetchError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
    assert!(
        !target.exists(),
        "rejection must not create the target or its parents"
    );
}

#[test]
fn hugging_face_revision_must_be_a_commit_hex() {
    let fixture = fixture();
    let mut pins = fixture.pins.clone();
    pins.revision = "../../escape".to_string();
    let error =
        bfcl_fetch::fetch_bfcl_with_pins(&fixture.target, FetchSource::HuggingFace, &pins, false)
            .expect_err("a non-hex revision must not reach curl");
    assert!(
        matches!(&error, FetchError::InvalidRevision(revision) if revision == "../../escape"),
        "expected InvalidRevision, got {error}"
    );
    assert!(!fixture.target.exists());
    assert!(!fixture.source.join("../../escape").exists());
}

#[test]
fn possible_answer_regular_file_is_rejected() {
    let fixture = fixture();
    fs::create_dir_all(&fixture.target).expect("create target");
    fs::write(fixture.target.join("possible_answer"), "not a directory\n")
        .expect("write regular file");

    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("a regular file at possible_answer must be rejected");

    assert!(
        matches!(&error, FetchError::PossibleAnswerNotDirectory(path) if path.ends_with("possible_answer")),
        "expected PossibleAnswerNotDirectory, got {error}"
    );
    assert!(!fixture.target.join(QUESTIONS_FILE).exists());
}

#[cfg(unix)]
struct RemoveDir(PathBuf);

#[cfg(unix)]
impl Drop for RemoveDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn possible_answer_symlink_is_rejected() {
    use std::os::unix::fs::symlink;

    let fixture = fixture();
    fs::create_dir_all(&fixture.target).expect("create target");
    let outside = fixture._temp.path().join("outside");
    fs::create_dir_all(&outside).expect("create outside directory");
    symlink(&outside, fixture.target.join("possible_answer")).expect("create symlink");

    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("a symlinked possible_answer must be rejected");

    assert!(
        matches!(&error, FetchError::PossibleAnswerSymlink(path) if path.ends_with("possible_answer")),
        "expected PossibleAnswerSymlink, got {error}"
    );
    assert!(
        files_under(&outside).is_empty(),
        "nothing may be written through the symlink"
    );
    assert!(!fixture.target.join(QUESTIONS_FILE).exists());
}

#[cfg(unix)]
#[test]
fn possible_answer_symlink_into_repository_is_rejected() {
    use std::os::unix::fs::symlink;

    let fixture = fixture();
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let sentinel = repo_root.join(format!("bfcl-fetch-symlink-sentinel-{nanos}"));
    fs::create_dir_all(&sentinel).expect("create repository sentinel");
    let _cleanup = RemoveDir(sentinel.clone());
    fs::create_dir_all(&fixture.target).expect("create target");
    symlink(&sentinel, fixture.target.join("possible_answer")).expect("create symlink");

    let error = bfcl_fetch::fetch_bfcl_with_pins(
        &fixture.target,
        FetchSource::Local(fixture.source.clone()),
        &fixture.pins,
        false,
    )
    .expect_err("a symlink into the repository must be rejected");

    assert!(
        matches!(&error, FetchError::PossibleAnswerSymlink(path) if path.ends_with("possible_answer")),
        "expected PossibleAnswerSymlink, got {error}"
    );
    assert!(
        files_under(&sentinel).is_empty(),
        "nothing may be written into the repository sentinel"
    );
    assert!(!fixture.target.join(QUESTIONS_FILE).exists());
}
