//! `--list-datasets` and `--fetch-dataset` tests.
//!
//! Fetch tests use a synthetic catalog and a local source directory; no test
//! reaches the network. CLI tests exercise usage errors and the bundled
//! catalog, which is embedded at build time.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use orsi_eval_demo::dataset_catalog::{
    self, Catalog, CatalogEntry, DatasetManifest, FetchError, FetchSource,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");
const MANIFEST: &str = "MANIFEST.json";

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run orsi-eval-demo")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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

fn pinned_file(path: &str, content: &str) -> Value {
    json!({
        "url": format!("https://example.invalid/{path}"),
        "path": path,
        "sha256": sha256_hex(content.as_bytes()),
        "bytes": content.len(),
    })
}

fn unpinned_file(path: &str, content: &str) -> Value {
    json!({
        "url": format!("https://example.invalid/{path}"),
        "path": path,
        "sha256": "",
        "bytes": content.len(),
    })
}

fn wrong_hash_file(path: &str, content: &str) -> Value {
    json!({
        "url": format!("https://example.invalid/{path}"),
        "path": path,
        "sha256": "0".repeat(64),
        "bytes": content.len(),
    })
}

fn synthetic_catalog(files: Vec<Value>) -> Catalog {
    let size_bytes: u64 = files
        .iter()
        .map(|file| file["bytes"].as_u64().expect("file bytes"))
        .sum();
    let text = json!({
        "schema_version": "res0-dataset-catalog-1",
        "generated_at": "2026-11-11",
        "core_ids": ["synthetic"],
        "core_bytes": size_bytes,
        "entries": [{
            "id": "synthetic",
            "name": "Synthetic fetch fixture",
            "category": "coding",
            "source": "https://example.invalid/synthetic",
            "license": "MIT",
            "revision": "synthetic-revision",
            "gated": false,
            "offline": true,
            "acquisition": "direct",
            "size_bytes": size_bytes,
            "files": files,
        }],
    })
    .to_string();
    Catalog::from_json_str(&text).expect("synthetic catalog")
}

struct Fixture {
    _temp: TempDir,
    source: PathBuf,
    dataset_dir: PathBuf,
    catalog: Catalog,
}

impl Fixture {
    fn entry(&self) -> &CatalogEntry {
        self.catalog.entry("synthetic").expect("synthetic entry")
    }

    fn target(&self) -> PathBuf {
        self.dataset_dir.join("synthetic")
    }

    fn fetch(&self, force: bool) -> Result<dataset_catalog::DatasetFetchReport, FetchError> {
        dataset_catalog::fetch_dataset(
            self.entry(),
            &self.dataset_dir,
            FetchSource::Local(self.source.clone()),
            force,
        )
    }
}

fn fixture(files: Vec<Value>, local_files: &[(&str, &str)]) -> Fixture {
    let temp = TempDir::new().expect("tempdir");
    let source = temp.path().join("source");
    for (path, content) in local_files {
        let destination = source.join(path);
        fs::create_dir_all(destination.parent().expect("source parent")).expect("create source");
        fs::write(destination, content).expect("write source file");
    }
    let catalog = synthetic_catalog(files);
    let dataset_dir = temp.path().join("datasets");
    Fixture {
        _temp: temp,
        source,
        dataset_dir,
        catalog,
    }
}

#[test]
fn catalog_parses_and_ids_are_unique() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    assert_eq!(catalog.schema_version, "res0-dataset-catalog-1");
    assert_eq!(catalog.generated_at, "2026-11-11");
    assert_eq!(catalog.entries.len(), 56);

    let ids: BTreeSet<&str> = catalog
        .entries
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids.len(), 56, "dataset ids must be unique");
    assert!(catalog.entries.iter().all(|entry| !entry.id.is_empty()));

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for entry in &catalog.entries {
        *counts.entry(entry.acquisition.as_str()).or_default() += 1;
    }
    assert_eq!(counts.get("direct"), Some(&23));
    assert_eq!(counts.get("builtin"), Some(&1));
    assert_eq!(counts.get("git"), Some(&7));
    assert_eq!(counts.get("docker"), Some(&8));
    assert_eq!(counts.get("gated"), Some(&6));
    assert_eq!(counts.get("blocked"), Some(&11));

    assert_eq!(catalog.core_ids.len(), 11);
    let core_bytes: u64 = catalog
        .core_ids
        .iter()
        .map(|id| catalog.entry(id).expect("core id exists").total_bytes())
        .sum();
    assert_eq!(core_bytes, catalog.core_bytes);
    assert_eq!(catalog.core_bytes, 14_817_211);
}

#[test]
fn direct_entries_pinned() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let direct: Vec<&CatalogEntry> = catalog
        .entries
        .iter()
        .filter(|entry| entry.is_direct())
        .collect();
    assert_eq!(direct.len(), 23);
    for entry in &direct {
        assert!(!entry.files.is_empty(), "{} must list files", entry.id);
        for file in &entry.files {
            assert!(file.bytes > 0, "{} {} has zero bytes", entry.id, file.path);
            assert!(
                file.sha256.is_empty()
                    || (file.sha256.len() == 64
                        && file.sha256.chars().all(|c| c.is_ascii_hexdigit())),
                "{} {} has a malformed sha256",
                entry.id,
                file.path
            );
        }
    }
    let pinned = direct
        .iter()
        .filter(|entry| entry.is_fully_pinned())
        .count();
    assert_eq!(
        pinned, 23,
        "all 23 direct entries are pinned after the 2026-11-11 acquisition"
    );
    assert_eq!(direct.len() - pinned, 0);
    for id in &catalog.core_ids {
        let entry = catalog.entry(id).expect("core id exists");
        assert!(entry.is_direct(), "core id {id} must be direct");
        assert!(entry.is_fully_pinned(), "core id {id} must be pinned");
    }
}

#[test]
fn builtin_bfcl_present_and_points_to_fetch_bfcl() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let entry = catalog.entry("bfcl-v3-simple").expect("BFCL builtin entry");
    assert_eq!(entry.acquisition, "builtin");
    assert!(entry.files.is_empty(), "builtin files are empty by design");
    assert!(entry.offline);
    assert_eq!(entry.revision, orsi_eval_demo::bfcl_pins::PINNED_REVISION);
    assert_eq!(entry.size_bytes, 341_283);
}

#[test]
fn list_report_json_shape() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let report = catalog.list_report();
    let value = serde_json::to_value(&report).expect("list report JSON");
    assert_eq!(value["schema_version"], "res0-dataset-list-1");
    assert_eq!(value["catalog_schema_version"], "res0-dataset-catalog-1");
    assert_eq!(value["catalog_generated_at"], "2026-11-11");
    assert_eq!(value["entry_count"], 56);
    assert_eq!(value["direct_entry_count"], 23);
    assert_eq!(value["pinned_direct_entry_count"], 23);
    let entries = value["entries"].as_array().expect("entries array");
    assert_eq!(entries.len(), 56);
    let humaneval = entries
        .iter()
        .find(|entry| entry["id"] == "humaneval")
        .expect("humaneval row");
    assert_eq!(humaneval["category"], "coding");
    assert_eq!(humaneval["acquisition"], "direct");
    assert_eq!(humaneval["size_bytes"], 83_920);
    assert_eq!(humaneval["file_count"], 1);
    assert_eq!(humaneval["pinned_files"], 1);
    assert_eq!(humaneval["unpinned_files"], 0);
    assert_eq!(humaneval["license"], "MIT");
    assert_eq!(humaneval["gated"], false);
    assert_eq!(humaneval["core"], true);
    assert_eq!(humaneval["fetchable"], true);
    let builtin = entries
        .iter()
        .find(|entry| entry["id"] == "bfcl-v3-simple")
        .expect("builtin row");
    assert_eq!(builtin["fetchable"], false);
    assert_eq!(builtin["file_count"], 0);
}

#[test]
fn cli_list_datasets_human() {
    let output = run(&["--list-datasets"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    for column in [
        "id",
        "category",
        "acquisition",
        "size",
        "files",
        "license",
        "gated",
    ] {
        assert!(text.contains(column), "missing column {column}");
    }
    assert!(text.contains("56 entries"));
    assert!(text.contains("humaneval"));
    assert!(text.contains("assistantbench-dev"));
    assert!(text.contains("bfcl-v3-simple"));
    assert!(text.contains("direct"));
    assert!(text.contains("builtin"));
}

#[test]
fn cli_list_datasets_json() {
    let output = run(&["--list-datasets", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).expect("list JSON");
    assert_eq!(value["schema_version"], "res0-dataset-catalog-1");
    assert_eq!(value["generated_at"], "2026-11-11");
    assert_eq!(value["core_ids"].as_array().expect("core ids").len(), 11);
    assert_eq!(value["core_bytes"], 14_817_211);
    let entries = value["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 56);
    let humaneval = entries
        .iter()
        .find(|entry| entry["id"] == "humaneval")
        .expect("humaneval entry");
    assert_eq!(humaneval["acquisition"], "direct");
    assert_eq!(humaneval["files"].as_array().expect("files").len(), 1);
    assert!(humaneval["requirements"].is_array());
    assert!(humaneval["notes"].is_string());
}

#[test]
fn fetch_synthetic_local_source_succeeds() {
    let fixture = fixture(
        vec![
            pinned_file("data/file.json", "{\"task\":1}\n"),
            pinned_file("gold/answers.json", "{\"answer\":1}\n"),
        ],
        &[
            ("data/file.json", "{\"task\":1}\n"),
            ("gold/answers.json", "{\"answer\":1}\n"),
        ],
    );
    let report = fixture.fetch(false).expect("local fetch");

    assert_eq!(report.schema_version, "res0-dataset-fetch-1");
    assert_eq!(report.id, "synthetic");
    assert_eq!(report.name, "Synthetic fetch fixture");
    assert_eq!(report.source, "https://example.invalid/synthetic");
    assert_eq!(report.license, "MIT");
    assert_eq!(report.revision, "synthetic-revision");
    assert_eq!(report.target, fixture.target().display().to_string());
    assert_eq!(report.bytes, 24);
    assert!(!report.gated);
    assert!(report.offline);
    assert_eq!(report.files.len(), 2);
    assert_eq!(report.files[0].path, "data/file.json");
    assert_eq!(report.files[1].path, "gold/answers.json");
    assert_eq!(report.files[0].sha256, sha256_hex(b"{\"task\":1}\n"));
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("third-party"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("not a provenance attestation"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("license"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("outside the repository"))
    );

    assert_eq!(
        fs::read_to_string(fixture.target().join("data/file.json")).expect("file"),
        "{\"task\":1}\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.target().join("gold/answers.json")).expect("answers"),
        "{\"answer\":1}\n"
    );
    assert!(
        files_under(&fixture.target())
            .iter()
            .all(|path| !path.to_string_lossy().ends_with(".part")),
        "a successful fetch leaves no .part files"
    );

    let manifest: DatasetManifest = serde_json::from_str(
        &fs::read_to_string(fixture.target().join(MANIFEST)).expect("manifest"),
    )
    .expect("manifest JSON");
    assert_eq!(manifest.schema_version, "res0-dataset-manifest-1");
    assert_eq!(manifest.catalog_schema_version, "res0-dataset-catalog-1");
    assert_eq!(manifest.id, "synthetic");
    assert_eq!(manifest.source, "https://example.invalid/synthetic");
    assert_eq!(manifest.license, "MIT");
    assert_eq!(manifest.revision, "synthetic-revision");
    assert_eq!(manifest.files.len(), 2);
    assert_eq!(manifest.files[0].path, "data/file.json");
    assert_eq!(
        manifest.files[0].url,
        "https://example.invalid/data/file.json"
    );
    assert_eq!(manifest.files[0].sha256, report.files[0].sha256);
    assert_eq!(manifest.files[0].bytes, report.files[0].bytes);
    assert_eq!(manifest.fetched_at.len(), 20);
    assert!(manifest.fetched_at.contains('T'));
    assert!(manifest.fetched_at.ends_with('Z'));
}

#[test]
fn manifest_shape() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "payload\n")],
        &[("data/file.json", "payload\n")],
    );
    let report = fixture.fetch(false).expect("local fetch");
    let value: Value = serde_json::from_str(
        &fs::read_to_string(fixture.target().join(MANIFEST)).expect("manifest"),
    )
    .expect("manifest JSON");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("manifest object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "catalog_schema_version",
            "fetched_at",
            "files",
            "id",
            "license",
            "revision",
            "schema_version",
            "source",
        ]
    );
    assert_eq!(value["schema_version"], "res0-dataset-manifest-1");
    assert_eq!(value["catalog_schema_version"], "res0-dataset-catalog-1");
    assert_eq!(value["id"], "synthetic");
    assert_eq!(value["source"], "https://example.invalid/synthetic");
    assert_eq!(value["license"], "MIT");
    assert_eq!(value["revision"], "synthetic-revision");
    assert_eq!(value["files"][0]["path"], "data/file.json");
    assert_eq!(value["files"][0]["bytes"], 8);
    assert_eq!(value["files"][0]["sha256"], report.files[0].sha256);
    assert_eq!(
        value["files"][0]["url"],
        "https://example.invalid/data/file.json"
    );
    let mut file_keys: Vec<&str> = value["files"][0]
        .as_object()
        .expect("manifest file object")
        .keys()
        .map(String::as_str)
        .collect();
    file_keys.sort_unstable();
    assert_eq!(file_keys, ["bytes", "path", "sha256", "url"]);
}

#[test]
fn fetch_hash_mismatch_removes_part() {
    let fixture = fixture(
        vec![wrong_hash_file("data/file.json", "payload\n")],
        &[("data/file.json", "payload\n")],
    );
    let error = fixture.fetch(false).expect_err("hash mismatch must fail");
    assert!(
        matches!(&error, FetchError::HashMismatch { path, .. } if path == "data/file.json"),
        "expected HashMismatch, got {error}"
    );
    assert!(
        files_under(&fixture.target()).is_empty(),
        "a hash mismatch leaves no file or .part behind: {:?}",
        files_under(&fixture.target())
    );
    assert!(!fixture.target().join("data/file.json").exists());
    assert!(!fixture.target().join(MANIFEST).exists());
}

#[test]
fn fetch_size_mismatch_removes_part() {
    let content = "payload\n";
    let mut file = pinned_file("data/file.json", content);
    file["bytes"] = json!(content.len() as u64 + 1);
    let fixture = fixture(vec![file], &[("data/file.json", content)]);
    let error = fixture
        .fetch(false)
        .expect_err("byte-count mismatch must fail");
    assert!(
        matches!(&error, FetchError::SizeMismatch { path, .. } if path == "data/file.json"),
        "expected SizeMismatch, got {error}"
    );
    assert!(
        files_under(&fixture.target()).is_empty(),
        "a byte-count mismatch leaves no file or .part behind"
    );
}

#[test]
fn fetch_existing_differs_without_force() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "new\n")],
        &[("data/file.json", "new\n")],
    );
    fs::create_dir_all(fixture.target().join("data")).expect("create target");
    fs::write(fixture.target().join("data/file.json"), "old\n").expect("write old file");
    fs::write(fixture.target().join("keep.txt"), "unrelated\n").expect("write marker");

    let error = fixture
        .fetch(false)
        .expect_err("differing file must be refused");
    assert!(
        matches!(error, FetchError::ExistingFileDiffers { .. }),
        "expected ExistingFileDiffers, got {error}"
    );
    assert_eq!(
        fs::read_to_string(fixture.target().join("data/file.json")).expect("old file"),
        "old\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.target().join("keep.txt")).expect("marker"),
        "unrelated\n"
    );
    assert!(!fixture.target().join(MANIFEST).exists());
}

#[test]
fn fetch_force_overwrites_only_entry_files() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "new\n")],
        &[("data/file.json", "new\n")],
    );
    fs::create_dir_all(fixture.target().join("data")).expect("create target");
    fs::write(fixture.target().join("data/file.json"), "old\n").expect("write old file");
    fs::write(fixture.target().join("keep.txt"), "unrelated\n").expect("write marker");
    let stale_part = fixture.target().join("data/file.json.part");
    fs::write(&stale_part, "stale\n").expect("write stale part");

    let report = fixture.fetch(true).expect("forced fetch");
    assert_eq!(report.bytes, 4);
    assert_eq!(
        fs::read_to_string(fixture.target().join("data/file.json")).expect("new file"),
        "new\n"
    );
    assert_eq!(
        fs::read_to_string(fixture.target().join("keep.txt")).expect("marker"),
        "unrelated\n",
        "--force only replaces files listed by this entry"
    );
    assert_eq!(
        fs::read_to_string(&stale_part).expect("stale part"),
        "stale\n",
        "the command does not delete pre-existing .part files"
    );
    assert!(fixture.target().join(MANIFEST).exists());
}

#[test]
fn fetch_existing_identical_file_is_kept_without_force() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "same\n")],
        &[("data/file.json", "different source bytes\n")],
    );
    fs::create_dir_all(fixture.target().join("data")).expect("create target");
    fs::write(fixture.target().join("data/file.json"), "same\n").expect("write identical file");

    let report = fixture
        .fetch(false)
        .expect("identical file is not a conflict");
    assert_eq!(report.files[0].sha256, sha256_hex(b"same\n"));
    assert_eq!(
        fs::read_to_string(fixture.target().join("data/file.json")).expect("kept file"),
        "same\n",
        "an identical existing file is kept, not re-downloaded"
    );
    assert!(fixture.target().join(MANIFEST).exists());
}

#[test]
fn fetch_unpinned_entry_records_actual_hash() {
    let fixture = fixture(
        vec![unpinned_file("data/file.json", "unpinned\n")],
        &[("data/file.json", "unpinned\n")],
    );
    let report = fixture.fetch(false).expect("unpinned local fetch");
    assert_eq!(report.files[0].sha256, sha256_hex(b"unpinned\n"));
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("unpinned"))
    );
    let manifest: DatasetManifest = serde_json::from_str(
        &fs::read_to_string(fixture.target().join(MANIFEST)).expect("manifest"),
    )
    .expect("manifest JSON");
    assert_eq!(manifest.files[0].sha256, sha256_hex(b"unpinned\n"));

    let second = fixture
        .fetch(false)
        .expect_err("an unpinned existing file needs force");
    assert!(
        matches!(second, FetchError::ExistingFileDiffers { .. }),
        "expected ExistingFileDiffers, got {second}"
    );
}

#[test]
fn fetch_repo_target_is_rejected() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "payload\n")],
        &[("data/file.json", "payload\n")],
    );
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let target = repo_root.join(format!("dataset-fetch-repo-reject-{nanos}"));
    assert!(!target.exists());

    let error = dataset_catalog::fetch_dataset(
        fixture.entry(),
        &target,
        FetchSource::Local(fixture.source.clone()),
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
        .join(format!("dataset-fetch-repo-reject-{nanos}"));
    let error = dataset_catalog::fetch_dataset(
        fixture.entry(),
        &traversal,
        FetchSource::Local(fixture.source.clone()),
        false,
    )
    .expect_err("`..` traversal into the repository must be rejected");
    assert!(
        matches!(error, FetchError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
    assert!(!target.exists());
}

#[test]
fn cli_fetch_unknown_id_exits_1() {
    let output = run(&[
        "--fetch-dataset",
        "does-not-exist",
        "--dataset-dir",
        "/tmp/orsi-dataset-fetch-unknown",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("unknown dataset id `does-not-exist`"),
        "stderr: {}",
        stderr(&output)
    );
    assert!(!stderr(&output).contains("fetch failed"));
}

#[test]
fn cli_fetch_non_direct_id_exits_1() {
    let output = run(&[
        "--fetch-dataset",
        "bfcl-v3-simple",
        "--dataset-dir",
        "/tmp/orsi-dataset-fetch-builtin",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("only accepts acquisition=direct"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_fetch_missing_dataset_dir_exits_2() {
    let output = run(&["--fetch-dataset", "humaneval"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--fetch-dataset requires --dataset-dir"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_dataset_dir_without_fetch_exits_2() {
    let output = run(&["--dataset-dir", "/tmp/orsi-dataset-dir-only"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--dataset-dir requires --fetch-dataset"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_fetch_dataset_conflict_flags_exit_2() {
    for extra in [
        vec!["--run-all"],
        vec!["--tool-suite"],
        vec!["--ledger", "/tmp/orsi-dataset-ledger.jsonl"],
        vec!["--compare", "/tmp/orsi-dataset-ledger.jsonl"],
        vec!["--history", "/tmp/orsi-dataset-ledger.jsonl"],
        vec!["--out", "/tmp/orsi-dataset-report.json"],
        vec!["--fetch-bfcl", "/tmp/orsi-dataset-bfcl"],
    ] {
        let mut args = vec![
            "--fetch-dataset",
            "humaneval",
            "--dataset-dir",
            "/tmp/orsi-dataset-fetch-conflict",
        ];
        args.extend(extra.iter().copied());
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should be a usage error; stderr: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("--fetch-dataset cannot be combined with"),
            "stderr for {args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn cli_list_datasets_conflict_flags_exit_2() {
    for extra in [
        vec!["--run-all"],
        vec!["--tool-suite"],
        vec!["--fetch-bfcl", "/tmp/orsi-dataset-bfcl-list-conflict"],
        vec!["--ledger", "/tmp/orsi-dataset-list-ledger.jsonl"],
        vec!["--compare", "/tmp/orsi-dataset-list-ledger.jsonl"],
        vec!["--history", "/tmp/orsi-dataset-list-ledger.jsonl"],
        vec!["--out", "/tmp/orsi-dataset-list-report.json"],
        vec!["--fetch-dataset", "humaneval"],
    ] {
        let mut args = vec!["--list-datasets"];
        args.extend(extra.iter().copied());
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should be a usage error; stderr: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("--list-datasets cannot be combined with"),
            "stderr for {args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn cli_list_datasets_with_force_exits_2() {
    let output = run(&["--list-datasets", "--force"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--force requires --fetch-bfcl or --fetch-dataset"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_unknown_and_equals_flags_exit_2() {
    let unknown = run(&["--bogus-flag"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr(&unknown).contains("unknown flag `--bogus-flag`"));

    let temp = TempDir::new().expect("tempdir");
    let target = temp.path().join("equals");
    let equals = run(&[
        "--fetch-dataset=assistantbench-dev",
        "--dataset-dir",
        target.to_str().expect("utf-8 temp path"),
    ]);
    assert_eq!(equals.status.code(), Some(2));
    assert!(stderr(&equals).contains("unsupported flag syntax"));
    assert!(!target.exists());
}

#[test]
fn cli_fetch_dataset_missing_value_exits_2() {
    let output = run(&["--fetch-dataset", "--dataset-dir", "/tmp/orsi-dataset"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--fetch-dataset requires a value"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn report_serializes_files_as_hex_and_manifest_is_rerunnable() {
    let fixture = fixture(
        vec![pinned_file("data/file.json", "payload\n")],
        &[("data/file.json", "payload\n")],
    );
    let report = fixture.fetch(false).expect("first fetch");
    let value: Value =
        serde_json::from_str(&serde_json::to_string(&report).expect("serialize report"))
            .expect("parse report");
    assert_eq!(value["schema_version"], "res0-dataset-fetch-1");
    assert_eq!(value["bytes"], 8);
    for file in value["files"].as_array().expect("files") {
        let hash = file["sha256"].as_str().expect("sha256");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|character| character.is_ascii_hexdigit()));
        assert_eq!(hash.to_ascii_lowercase(), hash);
    }

    let second = fixture.fetch(false).expect("rerun keeps identical files");
    assert_eq!(second.files[0].sha256, report.files[0].sha256);
    let manifest: DatasetManifest = serde_json::from_str(
        &fs::read_to_string(fixture.target().join(MANIFEST)).expect("manifest"),
    )
    .expect("manifest JSON");
    assert_eq!(
        manifest.files,
        vec![dataset_catalog::ManifestFile {
            path: "data/file.json".to_string(),
            url: "https://example.invalid/data/file.json".to_string(),
            bytes: 8,
            sha256: sha256_hex(b"payload\n"),
        }]
    );
    assert_eq!(manifest.files[0].sha256, report.files[0].sha256);
}
