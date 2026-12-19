//! `--list-datasets`, `--fetch-dataset`, `--fetch-all-datasets` and
//! `--verify-datasets` tests.
//!
//! Fetch and verify tests use a synthetic catalog and a local source
//! directory; no test reaches the network. CLI success paths use the
//! `ORSI_EVAL_DATASET_CATALOG_PATH` test override so a synthetic catalog can be
//! exercised end to end; usage-error and bundled-catalog tests call [`run`],
//! which removes that variable so they stay hermetic.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use orsi_eval_demo::bfcl_pins::BfclCategory;
use orsi_eval_demo::dataset_catalog::{
    self, Catalog, CatalogEntry, DatasetFetchAllReport, DatasetManifest, DatasetVerifyReport,
    FetchError, FetchSource, MAX_MANIFEST_BYTES, VerifyError,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");
const MANIFEST: &str = "MANIFEST.json";
const CATALOG_ENV: &str = "ORSI_EVAL_DATASET_CATALOG_PATH";

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .env_remove(CATALOG_ENV)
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

fn entry_json(id: &str, files: Vec<Value>) -> Value {
    let size_bytes: u64 = files
        .iter()
        .map(|file| file["bytes"].as_u64().expect("file bytes"))
        .sum();
    json!({
        "id": id,
        "name": format!("Synthetic {id}"),
        "category": "coding",
        "source": format!("https://example.invalid/{id}"),
        "license": "MIT",
        "revision": format!("{id}-revision"),
        "gated": false,
        "offline": true,
        "acquisition": "direct",
        "size_bytes": size_bytes,
        "files": files,
    })
}

fn catalog_with(entries: Vec<Value>) -> Catalog {
    let text = json!({
        "schema_version": "res0-dataset-catalog-1",
        "generated_at": "2026-11-11",
        "core_ids": [],
        "core_bytes": 0,
        "entries": entries,
    })
    .to_string();
    Catalog::from_json_str(&text).expect("synthetic catalog")
}

struct MultiFixture {
    temp: TempDir,
    source: PathBuf,
    dataset_dir: PathBuf,
    catalog: Catalog,
    catalog_path: PathBuf,
}

impl MultiFixture {
    fn root(&self) -> &Path {
        self.temp.path()
    }

    fn fetch_all(&self, force: bool, fail_fast: bool) -> Result<DatasetFetchAllReport, FetchError> {
        dataset_catalog::fetch_all_datasets(
            &self.catalog,
            &self.dataset_dir,
            FetchSource::Local(self.source.clone()),
            force,
            fail_fast,
        )
    }

    fn verify(&self) -> Result<DatasetVerifyReport, VerifyError> {
        dataset_catalog::verify_datasets(&self.catalog, &self.dataset_dir)
    }

    fn run_cli(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .env(CATALOG_ENV, &self.catalog_path)
            .args(args)
            .output()
            .expect("run orsi-eval-demo")
    }

    fn run_cli_with_path(&self, args: &[&str], path: &Path) -> Output {
        Command::new(BIN)
            .env(CATALOG_ENV, &self.catalog_path)
            .env("PATH", path)
            .args(args)
            .output()
            .expect("run orsi-eval-demo")
    }

    fn dataset_dir_str(&self) -> String {
        self.dataset_dir
            .to_str()
            .expect("utf-8 dataset directory")
            .to_string()
    }
}

fn multi_fixture(entries: Vec<Value>, local_files: &[(&str, &str)]) -> MultiFixture {
    let temp = TempDir::new().expect("tempdir");
    let source = temp.path().join("source");
    for (path, content) in local_files {
        let destination = source.join(path);
        fs::create_dir_all(destination.parent().expect("source parent")).expect("create source");
        fs::write(destination, content).expect("write source file");
    }
    let catalog = catalog_with(entries);
    let catalog_path = temp.path().join("catalog.json");
    fs::write(
        &catalog_path,
        serde_json::to_string(&catalog).expect("serialize catalog"),
    )
    .expect("write catalog");
    let dataset_dir = temp.path().join("datasets");
    MultiFixture {
        temp,
        source,
        dataset_dir,
        catalog,
        catalog_path,
    }
}

fn value_keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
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
fn catalog_bfcl_entries_match_bfcl_pins() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    for category in [
        BfclCategory::Simple,
        BfclCategory::Multiple,
        BfclCategory::LiveSimple,
        BfclCategory::Parallel,
    ] {
        let entry = catalog
            .entry(category.catalog_id())
            .unwrap_or_else(|| panic!("{} must exist in the catalog", category.catalog_id()));
        let pin = category.pin();
        assert_eq!(
            entry.revision, pin.revision,
            "{} revision must equal the bfcl_pins revision",
            entry.id
        );
        if category == BfclCategory::Simple {
            // The builtin simple acquirer writes the files and sidecars; the
            // catalog entry intentionally has no file list.
            assert_eq!(entry.acquisition, "builtin");
            assert!(entry.files.is_empty(), "builtin files are empty by design");
            continue;
        }
        assert_eq!(entry.acquisition, "direct");
        let expected = [
            (pin.questions_file, pin.questions_sha256),
            (pin.answers_file, pin.answers_sha256),
        ];
        assert_eq!(
            entry.files.len(),
            2,
            "{} must list exactly the questions and answers files",
            entry.id
        );
        for (path, sha256) in expected {
            let file = entry
                .files
                .iter()
                .find(|file| file.path == path)
                .unwrap_or_else(|| panic!("{} must list {path}", entry.id));
            assert_eq!(
                file.sha256, sha256,
                "{} {path} sha256 must equal the bfcl_pins value",
                entry.id
            );
        }
        let paths: BTreeSet<&str> = entry.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            expected
                .iter()
                .map(|(path, _)| *path)
                .collect::<BTreeSet<_>>(),
            "{} must not list extra files",
            entry.id
        );
    }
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
    assert!(
        !fixture.target().join("SHA256SUMS").exists()
            && !fixture.target().join("REVISION").exists(),
        "non-BFCL entries do not publish tool-suite sidecars"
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
fn bfcl_category_fetch_writes_tool_suite_sidecars() {
    let questions = "{\"id\":\"q0\"}\n";
    let answers = "{\"id\":\"q0\",\"ground_truth\":[]}\n";
    let fixture = multi_fixture(
        vec![entry_json(
            "bfcl-v3-multiple",
            vec![
                pinned_file("BFCL_v3_multiple.json", questions),
                pinned_file("possible_answer/BFCL_v3_multiple.json", answers),
            ],
        )],
        &[
            ("BFCL_v3_multiple.json", questions),
            ("possible_answer/BFCL_v3_multiple.json", answers),
        ],
    );
    let entry = fixture
        .catalog
        .entry("bfcl-v3-multiple")
        .expect("synthetic BFCL entry");
    let report = dataset_catalog::fetch_dataset(
        entry,
        &fixture.dataset_dir,
        FetchSource::Local(fixture.source.clone()),
        false,
    )
    .expect("BFCL category fetch");
    let target = fixture.dataset_dir.join("bfcl-v3-multiple");
    assert_eq!(report.revision, "bfcl-v3-multiple-revision");
    assert_eq!(
        fs::read_to_string(target.join("SHA256SUMS")).expect("SHA256SUMS sidecar"),
        format!(
            "{}  BFCL_v3_multiple.json\n{}  possible_answer/BFCL_v3_multiple.json\n",
            sha256_hex(questions.as_bytes()),
            sha256_hex(answers.as_bytes())
        )
    );
    assert_eq!(
        fs::read_to_string(target.join("REVISION")).expect("REVISION sidecar"),
        "bfcl-v3-multiple-revision\n"
    );
    assert!(target.join(MANIFEST).is_file(), "manifest remains last");
}

#[test]
fn parallel_category_fetch_writes_tool_suite_sidecars() {
    let questions = "{\"id\":\"q0\"}\n";
    let answers = "{\"id\":\"q0\",\"ground_truth\":[]}\n";
    let fixture = multi_fixture(
        vec![entry_json(
            "bfcl-v3-parallel",
            vec![
                pinned_file("BFCL_v3_parallel.json", questions),
                pinned_file("possible_answer/BFCL_v3_parallel.json", answers),
            ],
        )],
        &[
            ("BFCL_v3_parallel.json", questions),
            ("possible_answer/BFCL_v3_parallel.json", answers),
        ],
    );
    let entry = fixture
        .catalog
        .entry("bfcl-v3-parallel")
        .expect("synthetic BFCL parallel entry");
    let report = dataset_catalog::fetch_dataset(
        entry,
        &fixture.dataset_dir,
        FetchSource::Local(fixture.source.clone()),
        false,
    )
    .expect("BFCL parallel category fetch");
    let target = fixture.dataset_dir.join("bfcl-v3-parallel");
    assert_eq!(report.revision, "bfcl-v3-parallel-revision");
    assert_eq!(
        fs::read_to_string(target.join("SHA256SUMS")).expect("SHA256SUMS sidecar"),
        format!(
            "{}  BFCL_v3_parallel.json\n{}  possible_answer/BFCL_v3_parallel.json\n",
            sha256_hex(questions.as_bytes()),
            sha256_hex(answers.as_bytes())
        )
    );
    assert_eq!(
        fs::read_to_string(target.join("REVISION")).expect("REVISION sidecar"),
        "bfcl-v3-parallel-revision\n"
    );
    assert!(target.join(MANIFEST).is_file(), "manifest remains last");
}

#[test]
fn bfcl_fetch_preflights_sidecar_destinations_before_publishing_data() {
    let questions = "{\"id\":\"q0\"}\n";
    let answers = "{\"id\":\"q0\",\"ground_truth\":[]}\n";
    let fixture = multi_fixture(
        vec![entry_json(
            "bfcl-v3-parallel",
            vec![
                pinned_file("BFCL_v3_parallel.json", questions),
                pinned_file("possible_answer/BFCL_v3_parallel.json", answers),
            ],
        )],
        &[
            ("BFCL_v3_parallel.json", questions),
            ("possible_answer/BFCL_v3_parallel.json", answers),
        ],
    );
    let target = fixture.dataset_dir.join("bfcl-v3-parallel");
    fs::create_dir_all(target.join("SHA256SUMS")).expect("sidecar directory");

    let entry = fixture
        .catalog
        .entry("bfcl-v3-parallel")
        .expect("synthetic BFCL parallel entry");
    let error = dataset_catalog::fetch_dataset(
        entry,
        &fixture.dataset_dir,
        FetchSource::Local(fixture.source.clone()),
        false,
    )
    .expect_err("a directory at the sidecar path must fail before any download");
    assert!(
        matches!(&error, FetchError::DestinationNotFile(path) if path == &target.join("SHA256SUMS")),
        "unexpected error: {error}"
    );
    assert!(
        !target.join("BFCL_v3_parallel.json").exists(),
        "the preflight must run before data files are published"
    );
    assert!(
        !target
            .join("possible_answer/BFCL_v3_parallel.json")
            .exists(),
        "the preflight must run before data files are published"
    );
    assert!(
        !target.join("REVISION").exists(),
        "a failed fetch writes neither sidecar"
    );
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
            "last_verified_at",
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

// ---------------------------------------------------------------------------
// --fetch-all-datasets
// ---------------------------------------------------------------------------

#[test]
fn fetch_all_succeeds_for_two_entries() {
    let fixture = multi_fixture(
        vec![
            entry_json("alpha", vec![pinned_file("alpha/data.json", "alpha\n")]),
            entry_json("beta", vec![pinned_file("beta/data.json", "beta\n")]),
        ],
        &[("alpha/data.json", "alpha\n"), ("beta/data.json", "beta\n")],
    );
    let report = fixture.fetch_all(false, false).expect("batch fetch");

    assert_eq!(report.schema_version, "res0-dataset-fetch-all-1");
    assert_eq!(
        report.dataset_dir,
        fixture.dataset_dir.display().to_string()
    );
    assert_eq!(report.requested, 2);
    assert_eq!(report.attempted, 2);
    assert_eq!(report.fetched, 2);
    assert_eq!(report.kept_entries, 0);
    assert_eq!(report.downloaded_entries, 2);
    assert_eq!(report.failed, 0);
    assert!(!report.stopped);
    assert_eq!(report.total_bytes, 11);
    assert_eq!(report.downloaded_bytes, 11);
    assert_eq!(report.catalog.source, "embedded");
    assert_eq!(report.entries.len(), 2);
    assert_eq!(report.entries[0].id, "alpha");
    assert_eq!(report.entries[0].status, "fetched");
    assert_eq!(report.entries[0].files, 1);
    assert_eq!(report.entries[0].bytes, 6);
    assert_eq!(report.entries[0].downloaded_bytes, 6);
    assert!(report.entries[0].error.is_none());
    assert_eq!(report.entries[1].id, "beta");
    assert_eq!(report.entries[1].status, "fetched");
    assert_eq!(report.entries[1].bytes, 5);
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
            .any(|caveat| caveat.contains("outside the repository"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("gated, docker, git and blocked"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("not directory-level atomic"))
    );

    for (id, content) in [("alpha", "alpha\n"), ("beta", "beta\n")] {
        assert_eq!(
            fs::read_to_string(fixture.dataset_dir.join(id).join(id).join("data.json"))
                .expect("fetched file"),
            content
        );
        assert!(
            fixture.dataset_dir.join(id).join(MANIFEST).is_file(),
            "{id} must write its own manifest"
        );
    }
}

#[test]
fn fetch_all_continues_after_failure_by_default() {
    let fixture = multi_fixture(
        vec![
            entry_json("bad", vec![wrong_hash_file("bad/data.json", "bad\n")]),
            entry_json("good", vec![pinned_file("good/data.json", "good\n")]),
        ],
        &[("bad/data.json", "bad\n"), ("good/data.json", "good\n")],
    );
    let report = fixture.fetch_all(false, false).expect("batch fetch");

    assert_eq!(report.requested, 2);
    assert_eq!(report.attempted, 2);
    assert_eq!(report.fetched, 1);
    assert_eq!(report.failed, 1);
    assert!(!report.stopped);
    assert_eq!(report.entries.len(), 2);
    assert_eq!(report.entries[0].status, "failed");
    assert_eq!(report.entries[0].files, 0);
    assert_eq!(report.entries[0].bytes, 0);
    assert!(
        report.entries[0]
            .error
            .as_deref()
            .expect("failed entry records an error")
            .contains("SHA-256 mismatch")
    );
    assert_eq!(report.entries[1].status, "fetched");
    assert!(
        !fixture
            .dataset_dir
            .join("bad")
            .join("bad")
            .join("data.json")
            .exists(),
        "the failed entry must not publish data"
    );
    assert!(
        fixture
            .dataset_dir
            .join("good")
            .join("good")
            .join("data.json")
            .is_file(),
        "the later entry still runs by default"
    );
    assert!(
        !report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("--fail-fast")),
        "no fail-fast caveat without --fail-fast"
    );
}

#[test]
fn fetch_all_fail_fast_stops_after_first_failure() {
    let fixture = multi_fixture(
        vec![
            entry_json("bad", vec![wrong_hash_file("bad/data.json", "bad\n")]),
            entry_json("later", vec![pinned_file("later/data.json", "later\n")]),
        ],
        &[("bad/data.json", "bad\n"), ("later/data.json", "later\n")],
    );
    let report = fixture.fetch_all(false, true).expect("batch fetch");

    assert_eq!(report.requested, 2);
    assert_eq!(report.attempted, 1);
    assert_eq!(report.fetched, 0);
    assert_eq!(report.failed, 1);
    assert!(report.stopped);
    assert_eq!(
        report.entries.len(),
        1,
        "fail-fast does not report later entries"
    );
    assert_eq!(report.entries[0].id, "bad");
    assert!(!fixture.dataset_dir.join("later").exists());
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("--fail-fast stopped"))
    );
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("this run attempted 1")),
        "caveats must describe the attempted subset, not claim all entries were attempted: {:?}",
        report.caveats
    );
    assert!(
        !report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("were requested")),
        "caveats must not contradict the truncated entry list: {:?}",
        report.caveats
    );
}

#[test]
fn fetch_all_force_overwrites_only_entry_files() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "new\n")],
        )],
        &[("data/file.json", "new\n")],
    );
    let target = fixture.dataset_dir.join("alpha");
    fs::create_dir_all(target.join("data")).expect("create target");
    fs::write(target.join("data/file.json"), "old\n").expect("write old file");
    fs::write(target.join("keep.txt"), "unrelated\n").expect("write marker");
    let stale_part = target.join("data/file.json.part");
    fs::write(&stale_part, "stale\n").expect("write stale part");

    let refused = fixture.fetch_all(false, false).expect("batch fetch");
    assert_eq!(refused.failed, 1);
    assert!(
        refused.entries[0]
            .error
            .as_deref()
            .expect("error")
            .contains("refusing to overwrite")
    );
    assert_eq!(
        fs::read_to_string(target.join("data/file.json")).expect("old file"),
        "old\n"
    );

    let forced = fixture.fetch_all(true, false).expect("forced batch fetch");
    assert_eq!(forced.fetched, 1);
    assert_eq!(
        fs::read_to_string(target.join("data/file.json")).expect("new file"),
        "new\n"
    );
    assert_eq!(
        fs::read_to_string(target.join("keep.txt")).expect("marker"),
        "unrelated\n",
        "--force only replaces files listed by the entry"
    );
    assert_eq!(
        fs::read_to_string(&stale_part).expect("stale part"),
        "stale\n",
        "the command does not delete pre-existing .part files"
    );
    assert!(target.join(MANIFEST).is_file());
}

#[test]
fn fetch_all_repo_target_is_rejected() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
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
    let target = repo_root.join(format!("dataset-fetch-all-repo-reject-{nanos}"));
    assert!(!target.exists());

    let error = dataset_catalog::fetch_all_datasets(
        &fixture.catalog,
        &target,
        FetchSource::Local(fixture.source.clone()),
        false,
        false,
    )
    .expect_err("repository target must be rejected");
    assert!(
        matches!(error, FetchError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
    assert!(!target.exists(), "rejection must not create the target");
}

#[test]
fn fetch_all_report_json_shape() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[("data/file.json", "payload\n")],
    );
    let report = fixture.fetch_all(false, false).expect("batch fetch");
    let value = serde_json::to_value(&report).expect("fetch-all JSON");

    assert_eq!(
        value_keys(&value),
        [
            "attempted",
            "catalog",
            "caveats",
            "dataset_dir",
            "downloaded_bytes",
            "downloaded_entries",
            "entries",
            "failed",
            "fetched",
            "kept_entries",
            "requested",
            "schema_version",
            "stopped",
            "total_bytes",
        ]
    );
    assert_eq!(value["schema_version"], "res0-dataset-fetch-all-1");
    assert_eq!(value["requested"], 1);
    assert_eq!(value["attempted"], 1);
    assert_eq!(value["fetched"], 1);
    assert_eq!(value["kept_entries"], 0);
    assert_eq!(value["downloaded_entries"], 1);
    assert_eq!(value["failed"], 0);
    assert_eq!(value["stopped"], false);
    assert_eq!(value["total_bytes"], 8);
    assert_eq!(value["downloaded_bytes"], 8);
    assert_eq!(value["catalog"]["source"], "embedded");
    assert_eq!(value["catalog"]["schema_version"], "res0-dataset-catalog-1");
    assert_eq!(
        value["catalog"]["sha256"]
            .as_str()
            .expect("catalog sha256")
            .len(),
        64
    );
    assert!(value["catalog"].get("path").is_none());
    let entry = &value["entries"][0];
    assert_eq!(
        value_keys(entry),
        ["bytes", "downloaded_bytes", "files", "id", "status"]
    );
    assert_eq!(entry["id"], "alpha");
    assert_eq!(entry["status"], "fetched");
    assert_eq!(entry["files"], 1);
    assert_eq!(entry["bytes"], 8);
    assert_eq!(entry["downloaded_bytes"], 8);
}

#[test]
fn fetch_all_kept_entry_reports_kept_and_preserves_fetched_at() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[("data/file.json", "payload\n")],
    );
    let first = fixture.fetch_all(false, false).expect("seed fetch");
    assert_eq!(first.downloaded_entries, 1);

    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let mut manifest: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).expect("manifest"))
            .expect("manifest JSON");
    manifest["fetched_at"] = json!("2020-01-02T03:04:05Z");
    manifest
        .as_object_mut()
        .expect("object")
        .remove("last_verified_at");
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("rewrite manifest");

    let kept = fixture.fetch_all(false, false).expect("kept fetch");
    assert_eq!(kept.requested, 1);
    assert_eq!(kept.attempted, 1);
    assert_eq!(kept.fetched, 1);
    assert_eq!(kept.kept_entries, 1);
    assert_eq!(kept.downloaded_entries, 0);
    assert_eq!(kept.failed, 0);
    assert_eq!(kept.total_bytes, 8, "kept bytes stay in the total");
    assert_eq!(
        kept.downloaded_bytes, 0,
        "a kept run must not report transferred bytes"
    );
    assert_eq!(kept.entries[0].status, "kept");
    assert_eq!(kept.entries[0].files, 1);
    assert_eq!(kept.entries[0].bytes, 8);
    assert_eq!(kept.entries[0].downloaded_bytes, 0);
    assert!(
        kept.caveats
            .iter()
            .any(|caveat| caveat.contains("fetched counts completed entries")),
        "caveats: {:?}",
        kept.caveats
    );

    let rewritten: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).expect("rewritten manifest"))
            .expect("rewritten manifest JSON");
    assert_eq!(
        rewritten["fetched_at"], "2020-01-02T03:04:05Z",
        "a kept run must preserve the first-acquisition timestamp"
    );
    assert!(
        rewritten["last_verified_at"]
            .as_str()
            .is_some_and(|value| !value.is_empty()),
        "a kept run still records that it verified the bytes"
    );
}

#[cfg(unix)]
#[test]
fn fetch_all_failure_reports_files_left_on_disk() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[("data/file.json", "payload\n")],
    );
    fixture.fetch_all(false, false).expect("seed fetch");
    let target = fixture.dataset_dir.join("alpha");
    let original = fs::metadata(&target)
        .expect("target metadata")
        .permissions();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o555))
        .expect("make the entry directory read-only");
    let probe = target.join(".write-probe");
    if fs::write(&probe, b"").is_ok() {
        let _ = fs::remove_file(&probe);
        fs::set_permissions(&target, original).expect("restore permissions");
        return;
    }

    let report = fixture.fetch_all(false, false).expect("batch fetch report");
    fs::set_permissions(&target, original).expect("restore permissions");

    assert_eq!(report.fetched, 0);
    assert_eq!(report.failed, 1);
    let entry = &report.entries[0];
    assert_eq!(entry.status, "failed");
    assert!(
        entry
            .error
            .as_deref()
            .expect("error")
            .contains("failed to write manifest"),
        "error: {:?}",
        entry.error
    );
    assert_eq!(
        entry.files, 1,
        "the manifest write failed after the data files were already on disk"
    );
    assert_eq!(entry.bytes, 8);
    assert_eq!(entry.downloaded_bytes, 0);
    assert_eq!(report.total_bytes, 8);
    assert_eq!(report.downloaded_bytes, 0);

    let verify = fixture.verify().expect("verify");
    assert_eq!(verify.verified, 1);
    assert_eq!(verify.missing, 0);
    assert_eq!(verify.mismatch, 0);
}

#[test]
fn cli_fetch_all_missing_dataset_dir_exits_2() {
    let output = run(&["--fetch-all-datasets"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--fetch-all-datasets requires --dataset-dir"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_fetch_all_conflict_flags_exit_2() {
    for extra in [
        vec!["--list-datasets"],
        vec!["--fetch-dataset", "humaneval"],
        vec!["--fetch-bfcl", "/tmp/orsi-fetch-all-bfcl-conflict"],
        vec!["--run-all"],
        vec!["--tool-suite"],
        vec!["--ledger", "/tmp/orsi-fetch-all-ledger.jsonl"],
        vec!["--compare", "/tmp/orsi-fetch-all-ledger.jsonl"],
        vec!["--history", "/tmp/orsi-fetch-all-ledger.jsonl"],
        vec!["--out", "/tmp/orsi-fetch-all-out.json"],
        vec!["--candidate", "good"],
    ] {
        let mut args = vec![
            "--fetch-all-datasets",
            "--dataset-dir",
            "/tmp/orsi-dataset-fetch-all-conflict",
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
            stderr(&output).contains("--fetch-all-datasets cannot be combined with"),
            "stderr for {args:?}: {}",
            stderr(&output)
        );
    }

    let exclusive = run(&[
        "--fetch-all-datasets",
        "--verify-datasets",
        "--dataset-dir",
        "/tmp/orsi-dataset-fetch-all-exclusive",
    ]);
    assert_eq!(exclusive.status.code(), Some(2));
    assert!(
        stderr(&exclusive).contains("mutually exclusive"),
        "stderr: {}",
        stderr(&exclusive)
    );
}

#[test]
fn cli_fetch_all_entry_failure_exits_1() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[],
    );
    let empty_bin = fixture.root().join("empty-bin");
    fs::create_dir(&empty_bin).expect("create empty PATH directory");
    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli_with_path(
        &["--fetch-all-datasets", "--dataset-dir", &dir, "--json"],
        &empty_bin,
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).expect("fetch-all JSON");
    assert_eq!(value["schema_version"], "res0-dataset-fetch-all-1");
    assert_eq!(value["requested"], 1);
    assert_eq!(value["attempted"], 1);
    assert_eq!(value["fetched"], 0);
    assert_eq!(value["failed"], 1);
    assert_eq!(value["stopped"], false);
    assert_eq!(value["catalog"]["source"], "override");
    assert_eq!(
        value["catalog"]["path"],
        fixture.catalog_path.display().to_string()
    );
    assert_eq!(value["entries"][0]["status"], "failed");
    assert!(
        value["entries"][0]["error"]
            .as_str()
            .expect("error string")
            .contains("curl"),
        "entry: {}",
        value["entries"][0]
    );
}

#[test]
fn cli_fetch_all_repo_target_exits_1() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let repo = repo_root.to_str().expect("utf-8 workspace root");
    let output = run(&["--fetch-all-datasets", "--dataset-dir", repo, "--force"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "--force must be accepted with --fetch-all-datasets and fail on the repo target; stderr: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("inside the repository"),
        "stderr: {}",
        stderr(&output)
    );
}

// ---------------------------------------------------------------------------
// --verify-datasets
// ---------------------------------------------------------------------------

fn verify_fixture() -> MultiFixture {
    let fixture = multi_fixture(
        vec![
            entry_json("alpha", vec![pinned_file("alpha/data.json", "alpha\n")]),
            entry_json("beta", vec![pinned_file("beta/data.json", "beta\n")]),
        ],
        &[("alpha/data.json", "alpha\n"), ("beta/data.json", "beta\n")],
    );
    fixture.fetch_all(false, false).expect("seed batch fetch");
    fixture
}

#[test]
fn verify_all_ok_writes_nothing() {
    let fixture = verify_fixture();
    let before: BTreeSet<PathBuf> = files_under(&fixture.dataset_dir).into_iter().collect();
    let report = fixture.verify().expect("verify");

    assert_eq!(report.schema_version, "res0-dataset-verify-1");
    assert_eq!(
        report.dataset_dir,
        fixture.dataset_dir.display().to_string()
    );
    assert_eq!(report.verified, 2);
    assert_eq!(report.missing, 0);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.unpinned, 0);
    assert_eq!(report.manifest_warnings, 0);
    assert_eq!(report.total_bytes, 11);
    assert_eq!(report.entries.len(), 2);
    for entry in &report.entries {
        assert_eq!(entry.status, "ok");
        assert_eq!(entry.files, 1);
        assert!(entry.problems.is_empty());
    }
    assert_eq!(report.entries[0].id, "alpha");
    assert_eq!(report.entries[0].bytes, 6);
    assert_eq!(report.entries[1].bytes, 5);
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("not an upstream attestation"))
    );

    let after: BTreeSet<PathBuf> = files_under(&fixture.dataset_dir).into_iter().collect();
    assert_eq!(before, after, "verification must not write any file");
}

#[test]
fn verify_detects_missing() {
    let fixture = verify_fixture();
    fs::remove_file(fixture.dataset_dir.join("beta/beta/data.json")).expect("remove file");
    let report = fixture.verify().expect("verify");

    assert_eq!(report.verified, 1);
    assert_eq!(report.missing, 1);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.unpinned, 0);
    assert_eq!(report.total_bytes, 6);
    let beta = report
        .entries
        .iter()
        .find(|entry| entry.id == "beta")
        .expect("beta row");
    assert_eq!(beta.status, "missing");
    assert_eq!(beta.files, 0);
    assert_eq!(beta.bytes, 0);
    assert!(
        beta.problems[0].starts_with("missing:"),
        "problems: {:?}",
        beta.problems
    );
}

#[test]
fn verify_detects_mismatch() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[("data/file.json", "payload\n")],
    );
    fixture.fetch_all(false, false).expect("seed fetch");
    let file = fixture.dataset_dir.join("alpha/data/file.json");
    fs::write(&file, "tampered payload\n").expect("tamper file");
    let report = fixture.verify().expect("verify");

    assert_eq!(report.verified, 0);
    assert_eq!(report.mismatch, 1);
    let entry = &report.entries[0];
    assert_eq!(entry.status, "mismatch");
    assert_eq!(entry.files, 1);
    assert!(
        entry
            .problems
            .iter()
            .any(|problem| problem.contains("byte-count mismatch"))
    );
    assert!(
        entry
            .problems
            .iter()
            .any(|problem| problem.contains("SHA-256 mismatch"))
    );
    assert!(
        entry
            .problems
            .iter()
            .any(|problem| problem.starts_with("manifest_warning:")),
        "the stale manifest disagrees with the tampered file but stays a warning: {:?}",
        entry.problems
    );
}

#[test]
fn verify_marks_unpinned() {
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![unpinned_file("data/file.json", "unpinned\n")],
        )],
        &[("data/file.json", "unpinned\n")],
    );
    fixture.fetch_all(false, false).expect("seed fetch");
    let report = fixture.verify().expect("verify");

    assert_eq!(report.verified, 0);
    assert_eq!(report.unpinned, 1);
    assert_eq!(report.missing, 0);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.manifest_warnings, 0);
    let entry = &report.entries[0];
    assert_eq!(entry.status, "unpinned");
    assert_eq!(entry.files, 1);
    assert_eq!(entry.bytes, 9);
    assert!(
        entry
            .problems
            .iter()
            .any(|problem| problem.starts_with("unpinned:")),
        "problems: {:?}",
        entry.problems
    );
}

#[test]
fn verify_ignores_extra_files_and_parts() {
    let fixture = verify_fixture();
    fs::write(fixture.dataset_dir.join("extra.txt"), "extra\n").expect("extra file");
    fs::write(
        fixture.dataset_dir.join("alpha/alpha/data.json.part"),
        "partial\n",
    )
    .expect("part file");
    fs::create_dir_all(fixture.dataset_dir.join("unlisted-dir")).expect("extra directory");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.missing, 0);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.unpinned, 0);
    assert_eq!(report.manifest_warnings, 0);
    assert!(report.entries.iter().all(|entry| entry.problems.is_empty()));
}

#[cfg(unix)]
#[test]
fn verify_rejects_symlinked_entry_directory() {
    let fixture = verify_fixture();
    let target = fixture.dataset_dir.join("alpha");
    let external = fixture.root().join("external-alpha");
    fs::rename(&target, &external).expect("move entry directory");
    std::os::unix::fs::symlink(&external, &target).expect("symlink entry directory");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 1, "beta stays ok");
    assert_eq!(report.mismatch, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "mismatch");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("symlinked path component")),
        "problems: {:?}",
        alpha.problems
    );
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("entry directory is a symlink")),
        "the manifest must not be read through the symlink: {:?}",
        alpha.problems
    );

    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli(&["--verify-datasets", "--dataset-dir", &dir]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "symlinked entry dirs must fail verification; stderr: {}",
        stderr(&output)
    );
}

#[cfg(unix)]
#[test]
fn verify_rejects_symlinked_intermediate_directory() {
    let fixture = verify_fixture();
    let target = fixture.dataset_dir.join("alpha/alpha");
    let external = fixture.root().join("external-data");
    fs::rename(&target, &external).expect("move intermediate directory");
    std::os::unix::fs::symlink(&external, &target).expect("symlink intermediate directory");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 1);
    assert_eq!(report.mismatch, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "mismatch");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("symlinked path component")),
        "problems: {:?}",
        alpha.problems
    );
}

#[cfg(unix)]
#[test]
fn verify_rejects_symlinked_leaf_file() {
    let fixture = verify_fixture();
    let file = fixture.dataset_dir.join("alpha/alpha/data.json");
    let external = fixture.root().join("external-file.json");
    fs::rename(&file, &external).expect("move data file");
    std::os::unix::fs::symlink(&external, &file).expect("symlink data file");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 1);
    assert_eq!(report.mismatch, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "mismatch");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("symlinked path component")),
        "problems: {:?}",
        alpha.problems
    );
}

#[test]
fn verify_reports_case_variant_path_as_missing() {
    let fixture = verify_fixture();
    let file = fixture.dataset_dir.join("alpha/alpha/data.json");
    let upper = fixture.dataset_dir.join("alpha/alpha/DATA.JSON");
    fs::remove_file(&file).expect("remove original file");
    fs::write(&upper, "alpha\n").expect("write differently-cased file");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 1);
    assert_eq!(report.missing, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "missing");
    assert!(
        alpha.problems[0].contains("differently-cased"),
        "problems: {:?}",
        alpha.problems
    );
}

#[test]
fn cli_verify_normalizes_uppercase_catalog_pin() {
    let fixture = verify_fixture();
    let mut catalog: Value =
        serde_json::from_str(&fs::read_to_string(&fixture.catalog_path).expect("catalog file"))
            .expect("catalog JSON");
    let sha256 = catalog["entries"][0]["files"][0]["sha256"]
        .as_str()
        .expect("sha256")
        .to_ascii_uppercase();
    catalog["entries"][0]["files"][0]["sha256"] = json!(sha256);
    fs::write(
        &fixture.catalog_path,
        serde_json::to_string_pretty(&catalog).expect("serialize catalog"),
    )
    .expect("write uppercase catalog");

    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli(&["--verify-datasets", "--dataset-dir", &dir, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "an uppercase pin must normalize instead of producing a false mismatch; stderr: {}",
        stderr(&output)
    );
    let value: Value = serde_json::from_str(&stdout(&output)).expect("verify JSON");
    assert_eq!(value["verified"], 2);
    assert_eq!(value["mismatch"], 0);
}

#[test]
fn verify_manifest_field_drift_is_warned() {
    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let mut manifest: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).expect("manifest"))
            .expect("manifest JSON");
    manifest["source"] = json!("https://evil.invalid/other");
    manifest["license"] = json!("proprietary");
    manifest["catalog_schema_version"] = json!("res0-dataset-catalog-0");
    manifest["files"][0]["url"] = json!("https://evil.invalid/other");
    manifest["files"][0]["sha256"] = json!(
        manifest["files"][0]["sha256"]
            .as_str()
            .expect("sha256")
            .to_ascii_uppercase()
    );
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("rewrite manifest");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "ok");
    for needle in [
        "catalog_schema_version is",
        "source is",
        "license is",
        "records url",
    ] {
        assert!(
            alpha
                .problems
                .iter()
                .any(|problem| problem.contains(needle)),
            "missing `{needle}` warning: {:?}",
            alpha.problems
        );
    }
    assert!(
        !alpha
            .problems
            .iter()
            .any(|problem| problem.contains("records SHA-256")),
        "an uppercase manifest pin compares case-insensitively: {:?}",
        alpha.problems
    );
}

#[test]
fn verify_manifest_non_regular_and_oversized_are_warnings() {
    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    fs::remove_file(&manifest_path).expect("remove manifest");
    fs::create_dir(&manifest_path).expect("replace manifest with a directory");
    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("is not a regular file")),
        "problems: {:?}",
        alpha.problems
    );

    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    fs::write(&manifest_path, vec![b' '; MAX_MANIFEST_BYTES as usize + 1])
        .expect("write oversized manifest");
    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("above the") && problem.contains("cap")),
        "problems: {:?}",
        alpha.problems
    );
}

#[test]
fn verify_reports_legacy_directory_manifest_caveat() {
    let fixture = verify_fixture();
    fs::write(
        fixture.dataset_dir.join(MANIFEST),
        "{\"schema_version\":\"res0-dataset-acquisition-1\"}\n",
    )
    .expect("write legacy top-level manifest");
    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert!(
        report
            .caveats
            .iter()
            .any(|caveat| caveat.contains("legacy aggregate record")),
        "caveats: {:?}",
        report.caveats
    );
}

#[test]
fn verify_manifest_corrupt_is_a_warning_not_a_failure() {
    let fixture = verify_fixture();
    fs::write(
        fixture.dataset_dir.join("alpha").join(MANIFEST),
        "{not json\n",
    )
    .expect("corrupt manifest");
    let report = fixture.verify().expect("verify");

    assert_eq!(
        report.verified, 2,
        "a corrupt manifest does not change the byte status"
    );
    assert_eq!(report.missing, 0);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "ok");
    assert_eq!(alpha.problems.len(), 1);
    assert!(
        alpha.problems[0].starts_with("manifest_warning: cannot parse"),
        "problems: {:?}",
        alpha.problems
    );
}

#[test]
fn verify_manifest_mismatch_is_a_warning() {
    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let mut manifest: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).expect("manifest"))
            .expect("manifest JSON");
    manifest["files"][0]["sha256"] = json!("0".repeat(64));
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("rewrite manifest");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "ok");
    assert!(
        alpha
            .problems
            .iter()
            .any(|problem| problem.contains("the local file has")),
        "problems: {:?}",
        alpha.problems
    );
}

#[test]
fn verify_repo_target_is_rejected() {
    let fixture = verify_fixture();
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let error = dataset_catalog::verify_datasets(&fixture.catalog, repo_root)
        .expect_err("repository target must be rejected");
    assert!(
        matches!(error, VerifyError::TargetInsideRepository { .. }),
        "expected TargetInsideRepository, got {error}"
    );
}

#[test]
fn verify_missing_directory_is_an_error() {
    let fixture = verify_fixture();
    let missing = fixture.root().join("does-not-exist");
    let error = dataset_catalog::verify_datasets(&fixture.catalog, &missing)
        .expect_err("a missing dataset directory is a directory-level error");
    assert!(
        matches!(&error, VerifyError::Missing(path) if path == &missing),
        "expected Missing, got {error}"
    );
}

#[test]
fn cli_verify_exit_0_json_shape() {
    let fixture = verify_fixture();
    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli(&["--verify-datasets", "--dataset-dir", &dir, "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).expect("verify JSON");

    assert_eq!(
        value_keys(&value),
        [
            "catalog",
            "caveats",
            "dataset_dir",
            "entries",
            "manifest_warnings",
            "mismatch",
            "missing",
            "schema_version",
            "total_bytes",
            "unpinned",
            "verified",
        ]
    );
    assert_eq!(value["schema_version"], "res0-dataset-verify-1");
    assert_eq!(value["dataset_dir"], dir);
    assert_eq!(value["catalog"]["source"], "override");
    assert_eq!(
        value["catalog"]["path"],
        fixture.catalog_path.display().to_string()
    );
    assert_eq!(value["catalog"]["schema_version"], "res0-dataset-catalog-1");
    assert_eq!(
        value["catalog"]["sha256"]
            .as_str()
            .expect("catalog sha256")
            .len(),
        64
    );
    assert_eq!(value["verified"], 2);
    assert_eq!(value["missing"], 0);
    assert_eq!(value["mismatch"], 0);
    assert_eq!(value["unpinned"], 0);
    assert_eq!(value["manifest_warnings"], 0);
    assert_eq!(value["total_bytes"], 11);
    let entries = value["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 2);
    assert_eq!(
        value_keys(&entries[0]),
        ["bytes", "files", "id", "problems", "status"]
    );
    assert_eq!(entries[0]["id"], "alpha");
    assert_eq!(entries[0]["status"], "ok");
    assert_eq!(entries[0]["files"], 1);
    assert_eq!(entries[0]["problems"], json!([]));
}

#[test]
fn cli_verify_human_output() {
    let fixture = verify_fixture();
    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli(&["--verify-datasets", "--dataset-dir", &dir]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    for column in ["id", "status", "files", "bytes", "first problem"] {
        assert!(text.contains(column), "missing column {column}: {text}");
    }
    assert!(text.contains("verified: 2"));
    assert!(text.contains("alpha"));
    assert!(text.contains("beta"));
    assert!(text.contains("manifest warnings: 0"));
}

#[test]
fn cli_verify_missing_exits_1() {
    let fixture = verify_fixture();
    fs::remove_dir_all(&fixture.dataset_dir).expect("reset");
    fs::create_dir_all(&fixture.dataset_dir).expect("empty dataset dir");
    let dir = fixture.dataset_dir_str();
    let output = fixture.run_cli(&["--verify-datasets", "--dataset-dir", &dir, "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).expect("verify JSON");
    assert_eq!(value["verified"], 0);
    assert_eq!(value["missing"], 2);
    assert_eq!(value["entries"][0]["status"], "missing");
}

#[test]
fn cli_verify_conflict_flags_exit_2() {
    let base = [
        "--verify-datasets",
        "--dataset-dir",
        "/tmp/orsi-dataset-verify-conflict",
    ];
    for (extra, expected) in [
        (vec!["--force"], "--force cannot be used"),
        (vec!["--fail-fast"], "--fail-fast requires"),
        (
            vec!["--fetch-dataset", "humaneval"],
            "cannot be combined with",
        ),
        (vec!["--fetch-all-datasets"], "mutually exclusive"),
        (vec!["--list-datasets"], "cannot be combined with"),
        (vec!["--run-all"], "cannot be combined with"),
        (
            vec!["--ledger", "/tmp/orsi-verify-ledger.jsonl"],
            "cannot be combined with",
        ),
        (
            vec!["--out", "/tmp/orsi-verify-out.json"],
            "cannot be combined with",
        ),
    ] {
        let mut args = base.to_vec();
        args.extend(extra.iter().copied());
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should be a usage error; stderr: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains(expected),
            "stderr for {args:?}: {}",
            stderr(&output)
        );
    }

    let missing = run(&["--verify-datasets"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("--verify-datasets requires --dataset-dir"),
        "stderr: {}",
        stderr(&missing)
    );
}

#[test]
fn cli_verify_repo_target_exits_1() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let repo = repo_root.to_str().expect("utf-8 workspace root");
    let output = run(&["--verify-datasets", "--dataset-dir", repo]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("inside the repository"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_dataset_dir_missing_value_exits_2() {
    let output = run(&["--fetch-all-datasets", "--dataset-dir", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--dataset-dir requires a directory path"),
        "stderr: {}",
        stderr(&output)
    );

    let equals = run(&[
        "--verify-datasets=/tmp/orsi-verify-equals",
        "--dataset-dir",
        "/tmp/orsi-verify-equals-dir",
    ]);
    assert_eq!(equals.status.code(), Some(2));
    assert!(stderr(&equals).contains("unsupported flag syntax"));
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: catalog rejects (typed), MANIFEST degrades.
// ---------------------------------------------------------------------------

fn inject_text(source: &str, needle: &str, replacement: &str) -> String {
    let injected = source.replacen(needle, replacement, 1);
    assert_ne!(source, injected, "injection needle must exist: {needle}");
    injected
}

fn clean_catalog_text() -> String {
    let catalog = catalog_with(vec![entry_json(
        "alpha",
        vec![pinned_file("data/file.json", "payload\n")],
    )]);
    serde_json::to_string_pretty(&catalog).expect("serialize catalog")
}

#[test]
fn catalog_duplicate_unknown_keys_are_typed() {
    let text = clean_catalog_text();
    let bs = char::from(0x5c);
    let escaped_note = format!("\"survey_note\": 1, \"{bs}u0073urvey_note\": 2");

    let cases = [
        (
            inject_text(
                &text,
                "\"schema_version\": \"res0-dataset-catalog-1\"",
                "\"schema_version\": \"res0-dataset-catalog-1\", \"survey_note\": 1, \"survey_note\": 2",
            ),
            "/survey_note",
            "survey_note",
        ),
        (
            inject_text(
                &text,
                "\"id\": \"alpha\"",
                "\"id\": \"alpha\", \"survey_note\": 1, \"survey_note\": 2",
            ),
            "/entries/0/survey_note",
            "survey_note",
        ),
        (
            inject_text(
                &text,
                "\"id\": \"alpha\"",
                &format!("\"id\": \"alpha\", {escaped_note}"),
            ),
            "/entries/0/survey_note",
            "survey_note",
        ),
        (
            inject_text(
                &text,
                "\"schema_version\": \"res0-dataset-catalog-1\"",
                "\"schema_version\": \"res0-dataset-catalog-1\", \"a/b\": 1, \"a/b\": 2",
            ),
            "/a~1b",
            "a/b",
        ),
        (
            inject_text(
                &text,
                "\"schema_version\": \"res0-dataset-catalog-1\"",
                "\"schema_version\": \"res0-dataset-catalog-1\", \"a~b\": 1, \"a~b\": 2",
            ),
            "/a~0b",
            "a~b",
        ),
    ];

    for (injected, pointer, key) in cases {
        match Catalog::from_json_str(&injected) {
            Err(dataset_catalog::CatalogError::DuplicateKey {
                pointer: got_pointer,
                key: got_key,
            }) => {
                assert_eq!(got_pointer, pointer);
                assert_eq!(got_key, key);
            }
            other => panic!("expected DuplicateKey at {pointer}, got {other:?}"),
        }
    }

    // A duplicate KNOWN field is still serde's "duplicate field" Json error,
    // message unchanged (parity of rejection, not of message).
    let known = inject_text(
        &text,
        "\"generated_at\": \"2026-11-11\"",
        "\"generated_at\": \"other\", \"generated_at\": \"2026-11-11\"",
    );
    match Catalog::from_json_str(&known) {
        Err(dataset_catalog::CatalogError::Json(error)) => {
            assert!(
                error.to_string().contains("duplicate field `generated_at`"),
                "serde duplicate-field message must be unchanged: {error}"
            );
        }
        other => panic!("expected Json duplicate field, got {other:?}"),
    }

    // The bundled catalog is a clean pinned document and still loads.
    Catalog::bundled().expect("bundled catalog loads");

    // A clean catalog keeps its identity digest: the scan changes nothing for
    // duplicate-free input.
    let clean = Catalog::from_json_str(&text).expect("clean catalog parses");
    let reference = catalog_with(vec![entry_json(
        "alpha",
        vec![pinned_file("data/file.json", "payload\n")],
    )]);
    assert_eq!(clean.identity().sha256, reference.identity().sha256);
}

#[test]
fn catalog_duplicate_unknown_key_cli_override_exits_1() {
    let dir = TempDir::new().expect("temp dir");
    let text = clean_catalog_text();
    let injected = inject_text(
        &text,
        "\"schema_version\": \"res0-dataset-catalog-1\"",
        "\"schema_version\": \"res0-dataset-catalog-1\", \"survey_note\": 1, \"survey_note\": 2",
    );
    let catalog_path = dir.path().join("catalog.json");
    fs::write(&catalog_path, injected).expect("write injected catalog");

    let output = Command::new(BIN)
        .env(CATALOG_ENV, &catalog_path)
        .args(["--list-datasets"])
        .output()
        .expect("run orsi-eval-demo");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stdout.is_empty(),
        "a duplicate-key catalog must not list datasets: {}",
        stdout(&output)
    );
    let stderr = stderr(&output);
    assert!(
        stderr.contains("dataset catalog failed to load"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("/survey_note: duplicate object key"),
        "stderr must carry the pointer: {stderr}"
    );
}

#[test]
fn verify_manifest_duplicate_unknown_key_degrades_to_warning() {
    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let text = fs::read_to_string(&manifest_path).expect("manifest text");
    let injected = inject_text(
        &text,
        "\"schema_version\": \"res0-dataset-manifest-1\"",
        "\"schema_version\": \"res0-dataset-manifest-1\", \"survey_note\": 1, \"survey_note\": 2",
    );
    fs::write(&manifest_path, injected).expect("write duplicate manifest");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2, "byte status never changes");
    assert_eq!(report.missing, 0);
    assert_eq!(report.mismatch, 0);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "ok");
    assert_eq!(alpha.problems.len(), 1);
    assert!(
        alpha.problems[0].starts_with(
            "manifest_warning: cannot parse MANIFEST.json: /survey_note: duplicate object key"
        ),
        "problems: {:?}",
        alpha.problems
    );

    // The CLI keeps exit 0 for a duplicate-key manifest (degrade, not reject).
    let output = fixture.run_cli(&[
        "--verify-datasets",
        "--dataset-dir",
        &fixture.dataset_dir_str(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_slice(&output.stdout).expect("verify stdout is JSON");
    assert_eq!(value["verified"], 2);
    assert_eq!(value["manifest_warnings"], 1);
}

#[test]
fn verify_manifest_duplicate_known_field_warning_unchanged() {
    let fixture = verify_fixture();
    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let text = fs::read_to_string(&manifest_path).expect("manifest text");
    let injected = inject_text(
        &text,
        "\"id\": \"alpha\"",
        "\"id\": \"other\", \"id\": \"alpha\"",
    );
    fs::write(&manifest_path, injected).expect("write duplicate manifest");

    let report = fixture.verify().expect("verify");
    assert_eq!(report.verified, 2);
    assert_eq!(report.manifest_warnings, 1);
    let alpha = report
        .entries
        .iter()
        .find(|entry| entry.id == "alpha")
        .expect("alpha row");
    assert_eq!(alpha.status, "ok");
    assert_eq!(alpha.problems.len(), 1);
    // serde owns duplicate known fields: the warning keeps the existing
    // "cannot parse ... duplicate field" text, not the scanner's pointer message.
    assert!(
        alpha.problems[0].starts_with("manifest_warning: cannot parse MANIFEST.json:"),
        "problems: {:?}",
        alpha.problems
    );
    assert!(
        alpha.problems[0].contains("duplicate field `id`"),
        "problems: {:?}",
        alpha.problems
    );
    assert!(
        !alpha.problems[0].contains("duplicate object key"),
        "known-field duplicate must keep the serde message: {:?}",
        alpha.problems
    );
}

#[test]
fn fetch_duplicate_manifest_resets_fetched_at() {
    // previous_fetched_at degrades a duplicate-key manifest to None exactly
    // like a parse failure, so a kept run resets fetched_at to now instead of
    // trusting a last-wins value.
    let fixture = multi_fixture(
        vec![entry_json(
            "alpha",
            vec![pinned_file("data/file.json", "payload\n")],
        )],
        &[("data/file.json", "payload\n")],
    );
    fixture.fetch_all(false, false).expect("seed fetch");

    let manifest_path = fixture.dataset_dir.join("alpha").join(MANIFEST);
    let text = fs::read_to_string(&manifest_path).expect("manifest text");
    let original: Value = serde_json::from_str(&text).expect("manifest JSON");
    let orig_fetched = original["fetched_at"].as_str().expect("fetched_at");
    // Pin a recognizable fetched_at and add a duplicate unknown key, both via
    // raw-text injection so the duplicate survives (re-serializing would drop
    // it).
    let stamped = inject_text(
        &text,
        &format!("\"fetched_at\": \"{orig_fetched}\""),
        "\"fetched_at\": \"2020-01-02T03:04:05Z\"",
    );
    let stamped = inject_text(
        &stamped,
        "\"schema_version\": \"res0-dataset-manifest-1\"",
        "\"schema_version\": \"res0-dataset-manifest-1\", \"survey_note\": 1, \"survey_note\": 2",
    );
    fs::write(&manifest_path, stamped).expect("write duplicate manifest");

    let kept = fixture.fetch_all(false, false).expect("kept fetch");
    assert_eq!(kept.kept_entries, 1);
    assert_eq!(kept.downloaded_entries, 0);

    let rewritten: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).expect("rewritten manifest"))
            .expect("rewritten manifest JSON");
    assert_ne!(
        rewritten["fetched_at"], "2020-01-02T03:04:05Z",
        "a duplicate-key manifest must not preserve the last-wins fetched_at"
    );
}
