//! Bundled dataset catalog and `--fetch-dataset` acquisition.
//!
//! The catalog (`datasets/catalog.json`) records metadata only: dataset ids,
//! categories, licenses, pinned Hugging Face revisions and, for `direct`
//! entries, the individual file URLs. It never contains third-party question
//! or gold content. `Catalog::bundled()` parses the `include_str!` copy;
//! `Catalog::from_json_str` exists so tests can validate and fetch synthetic
//! entries without the network.
//!
//! `direct` entries are fetched one file at a time into
//! `<dataset-dir>/<id>/<path>`. The target directory must resolve outside every
//! repository checkout (the build checkout plus any checkout discovered by
//! walking the target's ancestors for `.git` or a workspace `Cargo.toml`).
//! Files are first written to unique same-directory `.part` files; each part is
//! hashed and byte-counted by streaming from disk. A pinned `sha256` must
//! match; a file with an empty `sha256` is unpinned by schema and is accepted
//! after the byte count matches, with the observed SHA-256 recorded in the
//! manifest (it is not verified against an upstream pin). Only after every
//! staged part passes are the files renamed into place. A failure removes this
//! invocation's `.part` files.
//!
//! Existing destinations are never clobbered silently: a file whose bytes do
//! not match the pin (or any file for an unpinned entry) is refused unless
//! `force` is set. `force` only replaces files listed by this entry; unrelated
//! files and pre-existing `.part` files are left alone. A command-owned
//! `MANIFEST.json` is written last with the actual observed SHA-256 and byte
//! count of every file.
//!
//! Hugging Face downloads use `curl -q --fail --location --silent
//! --show-error --proto =https --proto-redir =https --max-redirs 5
//! --max-time 300 --max-filesize 209715200` and add no Rust dependency. The
//! SHA-256 pin, not the host, is the content integrity boundary.
//!
//! The data is third-party. A successful fetch is a local acquisition record,
//! not a provenance attestation, not a license conclusion, and not evidence
//! that the upstream verifier is reproducible. Gated, Docker, git and blocked
//! entries are catalogued but never fetched by this command.

use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Schema of the bundled catalog document.
pub const CATALOG_SCHEMA_VERSION: &str = "res0-dataset-catalog-1";
/// Schema of the `--list-datasets --json` report.
pub const LIST_SCHEMA_VERSION: &str = "res0-dataset-list-1";
/// Schema of a completed `--fetch-dataset` report.
pub const FETCH_SCHEMA_VERSION: &str = "res0-dataset-fetch-1";
/// Schema of the per-dataset manifest written into the target directory.
pub const MANIFEST_SCHEMA_VERSION: &str = "res0-dataset-manifest-1";
/// Command-owned manifest file name inside `<dataset-dir>/<id>/`.
pub const MANIFEST_FILE: &str = "MANIFEST.json";
/// Per-file cap enforced by `curl --max-filesize` and by validation.
pub const MAX_FILE_BYTES: u64 = 209_715_200;

/// The catalog is embedded so `--list-datasets` and `--fetch-dataset` never
/// read a mutable working-tree file at run time.
pub const CATALOG_JSON: &str = include_str!("../datasets/catalog.json");

/// Acquisition classes recorded by the survey. `direct` is the only class
/// this binary can fetch; everything else is metadata for later stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acquisition {
    Direct,
    Builtin,
    Git,
    Docker,
    Gated,
    Blocked,
}

impl Acquisition {
    pub const ALL: [Self; 6] = [
        Self::Direct,
        Self::Builtin,
        Self::Git,
        Self::Docker,
        Self::Gated,
        Self::Blocked,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "direct" => Some(Self::Direct),
            "builtin" => Some(Self::Builtin),
            "git" => Some(Self::Git),
            "docker" => Some(Self::Docker),
            "gated" => Some(Self::Gated),
            "blocked" => Some(Self::Blocked),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Builtin => "builtin",
            Self::Git => "git",
            Self::Docker => "docker",
            Self::Gated => "gated",
            Self::Blocked => "blocked",
        }
    }
}

/// Top-level catalog document. Unknown JSON fields are ignored so adding
/// survey-only metadata does not break older binaries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema_version: String,
    pub generated_at: String,
    pub core_ids: Vec<String>,
    pub core_bytes: u64,
    pub entries: Vec<CatalogEntry>,
}

/// One catalogued dataset. `acquisition` stays a string in the struct so an
/// unknown value becomes a typed validation error instead of a serde message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub license: String,
    pub revision: String,
    pub gated: bool,
    pub offline: bool,
    pub acquisition: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub requirements: Vec<String>,
    #[serde(default)]
    pub verifier: String,
    #[serde(default)]
    pub adoption: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub files: Vec<CatalogFile>,
}

/// One directly fetchable file. An empty `sha256` means the survey could not
/// derive an upstream SHA-256 (non-LFS JSON/CSV); it is valid catalog state and
/// the first acquisition records the observed hash in the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFile {
    pub url: String,
    pub path: String,
    #[serde(default)]
    pub sha256: String,
    pub bytes: u64,
}

impl Catalog {
    /// Parse and validate the catalog embedded at build time.
    pub fn bundled() -> Result<Self, CatalogError> {
        Self::from_json_str(CATALOG_JSON)
    }

    /// Parse and validate a catalog document. Used by the bundled loader and
    /// by tests that inject synthetic entries.
    pub fn from_json_str(text: &str) -> Result<Self, CatalogError> {
        let catalog: Self = serde_json::from_str(text).map_err(CatalogError::Json)?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn entry(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.schema_version != CATALOG_SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchema {
                found: self.schema_version.clone(),
                expected: CATALOG_SCHEMA_VERSION,
            });
        }

        let mut ids = BTreeSet::new();
        for entry in &self.entries {
            if !is_safe_segment(&entry.id) {
                return Err(CatalogError::InvalidId(entry.id.clone()));
            }
            if !ids.insert(entry.id.as_str()) {
                return Err(CatalogError::DuplicateId(entry.id.clone()));
            }
            let acquisition = Acquisition::parse(&entry.acquisition).ok_or_else(|| {
                CatalogError::UnknownAcquisition {
                    id: entry.id.clone(),
                    acquisition: entry.acquisition.clone(),
                }
            })?;
            if acquisition == Acquisition::Direct && entry.files.is_empty() {
                return Err(CatalogError::DirectWithoutFiles(entry.id.clone()));
            }
            if acquisition == Acquisition::Direct && entry.gated {
                return Err(CatalogError::InvalidEntry {
                    id: entry.id.clone(),
                    message: "a direct dataset cannot be gated".to_string(),
                });
            }
            if acquisition != Acquisition::Direct && !entry.files.is_empty() {
                return Err(CatalogError::InvalidEntry {
                    id: entry.id.clone(),
                    message: format!(
                        "only direct entries may list files, found {}",
                        entry.files.len()
                    ),
                });
            }

            let mut paths = BTreeSet::new();
            for file in &entry.files {
                if !is_safe_relative_path(&file.path) {
                    return Err(CatalogError::InvalidFilePath {
                        id: entry.id.clone(),
                        path: file.path.clone(),
                    });
                }
                if file.path.eq_ignore_ascii_case(MANIFEST_FILE) {
                    return Err(CatalogError::InvalidEntry {
                        id: entry.id.clone(),
                        message: format!(
                            "file path `{}` collides with the command-owned {MANIFEST_FILE}",
                            file.path
                        ),
                    });
                }
                if !file.url.starts_with("https://") {
                    return Err(CatalogError::InvalidUrl {
                        id: entry.id.clone(),
                        path: file.path.clone(),
                        url: file.url.clone(),
                    });
                }
                if file.bytes == 0 || file.bytes > MAX_FILE_BYTES {
                    return Err(CatalogError::InvalidFileBytes {
                        id: entry.id.clone(),
                        path: file.path.clone(),
                        bytes: file.bytes,
                    });
                }
                if !file.sha256.is_empty() && !is_sha256_hex(&file.sha256) {
                    return Err(CatalogError::InvalidSha256 {
                        id: entry.id.clone(),
                        path: file.path.clone(),
                        sha256: file.sha256.clone(),
                    });
                }
                if !paths.insert(file.path.as_str()) {
                    return Err(CatalogError::DuplicatePath {
                        id: entry.id.clone(),
                        path: file.path.clone(),
                    });
                }
            }
            if acquisition == Acquisition::Direct {
                let files_bytes = entry.total_bytes();
                if entry.size_bytes != files_bytes {
                    return Err(CatalogError::InvalidEntry {
                        id: entry.id.clone(),
                        message: format!(
                            "size_bytes {} does not equal the sum of file bytes {files_bytes}",
                            entry.size_bytes
                        ),
                    });
                }
            }
        }

        let mut core = BTreeSet::new();
        let mut core_bytes = 0u64;
        for id in &self.core_ids {
            if !core.insert(id.as_str()) {
                return Err(CatalogError::DuplicateCoreId(id.clone()));
            }
            let Some(entry) = self.entry(id) else {
                return Err(CatalogError::UnknownCoreId(id.clone()));
            };
            core_bytes = core_bytes.saturating_add(entry.size_bytes);
        }
        if core_bytes != self.core_bytes {
            return Err(CatalogError::InvalidEntry {
                id: "core_ids".to_string(),
                message: format!(
                    "core_bytes {} does not equal the sum of core entry sizes {core_bytes}",
                    self.core_bytes
                ),
            });
        }
        Ok(())
    }

    /// Build the deterministic `--list-datasets --json` view. It exposes the
    /// same metadata plus computed pin/fetchable flags, so callers do not have
    /// to re-derive them.
    pub fn list_report(&self) -> CatalogListReport {
        let entries: Vec<CatalogListEntry> = self
            .entries
            .iter()
            .map(|entry| {
                let pinned_files = entry
                    .files
                    .iter()
                    .filter(|file| !file.sha256.is_empty())
                    .count();
                let unpinned_files = entry.files.len() - pinned_files;
                CatalogListEntry {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    category: entry.category.clone(),
                    source: entry.source.clone(),
                    license: entry.license.clone(),
                    revision: entry.revision.clone(),
                    gated: entry.gated,
                    offline: entry.offline,
                    acquisition: entry.acquisition.clone(),
                    size_bytes: entry.size_bytes,
                    file_count: entry.files.len(),
                    pinned_files,
                    unpinned_files,
                    core: self.core_ids.iter().any(|id| id == &entry.id),
                    fetchable: entry.is_direct(),
                }
            })
            .collect();
        let direct_entry_count = entries.iter().filter(|entry| entry.fetchable).count();
        let pinned_direct_entry_count = entries
            .iter()
            .filter(|entry| entry.fetchable && entry.unpinned_files == 0)
            .count();
        CatalogListReport {
            schema_version: LIST_SCHEMA_VERSION.to_string(),
            catalog_schema_version: self.schema_version.clone(),
            catalog_generated_at: self.generated_at.clone(),
            entry_count: entries.len(),
            direct_entry_count,
            pinned_direct_entry_count,
            core_ids: self.core_ids.clone(),
            entries,
        }
    }
}

impl CatalogEntry {
    pub fn acquisition_kind(&self) -> Option<Acquisition> {
        Acquisition::parse(&self.acquisition)
    }

    pub fn is_direct(&self) -> bool {
        self.acquisition == Acquisition::Direct.as_str()
    }

    /// Every file has an upstream SHA-256 pin.
    pub fn is_fully_pinned(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|file| !file.sha256.is_empty())
    }

    pub fn unpinned_files(&self) -> usize {
        self.files
            .iter()
            .filter(|file| file.sha256.is_empty())
            .count()
    }

    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
}

/// `--list-datasets --json` report.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogListReport {
    pub schema_version: String,
    pub catalog_schema_version: String,
    pub catalog_generated_at: String,
    pub entry_count: usize,
    pub direct_entry_count: usize,
    pub pinned_direct_entry_count: usize,
    pub core_ids: Vec<String>,
    pub entries: Vec<CatalogListEntry>,
}

/// One row of the catalog list report.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogListEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub license: String,
    pub revision: String,
    pub gated: bool,
    pub offline: bool,
    pub acquisition: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub pinned_files: usize,
    pub unpinned_files: usize,
    pub core: bool,
    pub fetchable: bool,
}

/// One fetched file as recorded in the report and manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchedFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

/// `res0-dataset-fetch-1` report. It records what was written, not who fetched
/// it, and it is not an attestation.
#[derive(Debug, Clone, Serialize)]
pub struct DatasetFetchReport {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    pub source: String,
    pub license: String,
    pub revision: String,
    pub target: String,
    pub files: Vec<FetchedFile>,
    pub bytes: u64,
    pub gated: bool,
    pub offline: bool,
    pub caveats: Vec<String>,
}

/// `res0-dataset-manifest-1`, written last into `<dataset-dir>/<id>/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub schema_version: String,
    pub catalog_schema_version: String,
    pub id: String,
    pub source: String,
    pub license: String,
    pub revision: String,
    pub files: Vec<ManifestFile>,
    pub fetched_at: String,
}

/// One file entry in the manifest. `url` preserves the catalog provenance;
/// `sha256` and `bytes` are the observed values from this acquisition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Where the bytes come from. `Local` exists for tests; the CLI always uses
/// `HuggingFace`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchSource {
    HuggingFace,
    Local(PathBuf),
}

/// Typed catalog validation failures. A malformed bundled catalog is a data
/// error (exit 1), never a panic.
#[derive(Debug)]
pub enum CatalogError {
    Json(serde_json::Error),
    UnsupportedSchema {
        found: String,
        expected: &'static str,
    },
    InvalidId(String),
    DuplicateId(String),
    UnknownAcquisition {
        id: String,
        acquisition: String,
    },
    DirectWithoutFiles(String),
    InvalidEntry {
        id: String,
        message: String,
    },
    InvalidFilePath {
        id: String,
        path: String,
    },
    InvalidUrl {
        id: String,
        path: String,
        url: String,
    },
    InvalidFileBytes {
        id: String,
        path: String,
        bytes: u64,
    },
    InvalidSha256 {
        id: String,
        path: String,
        sha256: String,
    },
    DuplicatePath {
        id: String,
        path: String,
    },
    DuplicateCoreId(String),
    UnknownCoreId(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "parse dataset catalog JSON: {error}"),
            Self::UnsupportedSchema { found, expected } => write!(
                formatter,
                "unsupported dataset catalog schema `{found}` (expected `{expected}`)"
            ),
            Self::InvalidId(id) => write!(
                formatter,
                "dataset id `{id}` is not a safe single path segment"
            ),
            Self::DuplicateId(id) => write!(formatter, "duplicate dataset id `{id}`"),
            Self::UnknownAcquisition { id, acquisition } => write!(
                formatter,
                "dataset `{id}` has unknown acquisition `{acquisition}`; known values: direct, builtin, git, docker, gated, blocked"
            ),
            Self::DirectWithoutFiles(id) => {
                write!(formatter, "direct dataset `{id}` has no files")
            }
            Self::InvalidEntry { id, message } => {
                write!(formatter, "dataset `{id}` is invalid: {message}")
            }
            Self::InvalidFilePath { id, path } => write!(
                formatter,
                "dataset `{id}` file path `{path}` is not a safe relative path"
            ),
            Self::InvalidUrl { id, path, url } => write!(
                formatter,
                "dataset `{id}` file `{path}` has a non-HTTPS URL `{url}`"
            ),
            Self::InvalidFileBytes { id, path, bytes } => write!(
                formatter,
                "dataset `{id}` file `{path}` has invalid byte count {bytes} (expected 1..={MAX_FILE_BYTES})"
            ),
            Self::InvalidSha256 { id, path, sha256 } => write!(
                formatter,
                "dataset `{id}` file `{path}` has an invalid sha256 `{sha256}`; expected 64 hexadecimal characters or an empty string for an unpinned file"
            ),
            Self::DuplicatePath { id, path } => write!(
                formatter,
                "dataset `{id}` lists file path `{path}` more than once"
            ),
            Self::DuplicateCoreId(id) => write!(formatter, "duplicate core dataset id `{id}`"),
            Self::UnknownCoreId(id) => {
                write!(formatter, "core dataset id `{id}` is not in entries")
            }
        }
    }
}

impl std::error::Error for CatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

/// Typed fetch failures. None of these produce a success report.
#[derive(Debug)]
pub enum FetchError {
    NotDirect {
        id: String,
        acquisition: String,
    },
    InvalidEntry(String),
    TargetInsideRepository {
        target: PathBuf,
        repo_root: PathBuf,
    },
    TargetNotDirectory(PathBuf),
    TargetSymlink(PathBuf),
    TargetEscapes {
        path: PathBuf,
        root: PathBuf,
    },
    DestinationNotFile(PathBuf),
    DestinationSymlink(PathBuf),
    ExistingFileDiffers {
        path: PathBuf,
    },
    SourceNotDirectory(PathBuf),
    SourceFileMissing(PathBuf),
    SourceFileNotFile(PathBuf),
    CreateDirectory {
        path: PathBuf,
        source: io::Error,
    },
    CurlSpawn {
        url: String,
        source: io::Error,
    },
    CurlFailed {
        url: String,
        status: Option<i32>,
        stderr: String,
    },
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    SizeMismatch {
        path: String,
        expected: u64,
        actual: u64,
    },
    PublishedHashMismatch {
        path: PathBuf,
        expected: String,
        actual: String,
    },
    ManifestDestinationNotFile(PathBuf),
    ManifestWrite {
        path: PathBuf,
        message: String,
    },
    Io {
        path: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for FetchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDirect { id, acquisition } => write!(
                formatter,
                "dataset `{id}` has acquisition `{acquisition}`; --fetch-dataset only accepts acquisition=direct"
            ),
            Self::InvalidEntry(message) => write!(formatter, "invalid dataset entry: {message}"),
            Self::TargetInsideRepository { target, repo_root } => write!(
                formatter,
                "dataset target resolves inside the repository ({} is under {}); keep fetched data outside the repo",
                target.display(),
                repo_root.display()
            ),
            Self::TargetNotDirectory(path) => write!(
                formatter,
                "dataset target exists but is not a directory: {}",
                path.display()
            ),
            Self::TargetSymlink(path) => write!(
                formatter,
                "dataset target is a symlink ({}); choose a real directory outside the repository",
                path.display()
            ),
            Self::TargetEscapes { path, root } => write!(
                formatter,
                "dataset target resolves outside the requested dataset directory ({} is not under {})",
                path.display(),
                root.display()
            ),
            Self::DestinationNotFile(path) => write!(
                formatter,
                "dataset destination exists but is not a regular file: {}",
                path.display()
            ),
            Self::DestinationSymlink(path) => write!(
                formatter,
                "dataset destination is a symlink ({}); refusing to write through it",
                path.display()
            ),
            Self::ExistingFileDiffers { path } => write!(
                formatter,
                "refusing to overwrite {}: existing bytes do not match the catalog pin (or the file is unpinned; pass --force to replace this entry's files)",
                path.display()
            ),
            Self::SourceNotDirectory(path) => write!(
                formatter,
                "dataset local source is not a directory: {}",
                path.display()
            ),
            Self::SourceFileMissing(path) => write!(
                formatter,
                "dataset local source file does not exist: {}",
                path.display()
            ),
            Self::SourceFileNotFile(path) => write!(
                formatter,
                "dataset local source path is not a file: {}",
                path.display()
            ),
            Self::CreateDirectory { path, source } => write!(
                formatter,
                "failed to create directory {}: {source}",
                path.display()
            ),
            Self::CurlSpawn { url, source } => {
                write!(formatter, "failed to start curl for {url}: {source}")
            }
            Self::CurlFailed {
                url,
                status,
                stderr,
            } => {
                let status = status
                    .map(|code| code.to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                if stderr.is_empty() {
                    write!(formatter, "curl failed for {url} (exit {status})")
                } else {
                    write!(formatter, "curl failed for {url} (exit {status}): {stderr}")
                }
            }
            Self::HashMismatch {
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "SHA-256 mismatch for `{path}`: expected {expected}, computed {actual}; temporary file removed"
            ),
            Self::SizeMismatch {
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "byte-count mismatch for `{path}`: expected {expected}, got {actual}; temporary file removed"
            ),
            Self::PublishedHashMismatch {
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "SHA-256 mismatch for `{}` after publishing: expected {expected}, computed {actual}; published file removed",
                path.display()
            ),
            Self::ManifestDestinationNotFile(path) => write!(
                formatter,
                "manifest destination exists but is not a regular file: {}",
                path.display()
            ),
            Self::ManifestWrite { path, message } => {
                write!(
                    formatter,
                    "failed to write manifest {}: {message}",
                    path.display()
                )
            }
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for FetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CreateDirectory { source, .. }
            | Self::CurlSpawn { source, .. }
            | Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Fetch one `direct` catalog entry into `<dataset_dir>/<entry.id>/`.
pub fn fetch_dataset(
    entry: &CatalogEntry,
    dataset_dir: &Path,
    source: FetchSource,
    force: bool,
) -> Result<DatasetFetchReport, FetchError> {
    validate_fetch_entry(entry)?;
    reject_repo_target(dataset_dir)?;
    reject_dangling_symlink_ancestors(dataset_dir)?;
    check_directory_type(dataset_dir)?;
    let target = dataset_dir.join(&entry.id);
    reject_repo_target(&target)?;
    reject_dangling_symlink_ancestors(&target)?;
    check_target_path(dataset_dir, &target)?;
    let manifest_path = target.join(MANIFEST_FILE);
    check_manifest_destination(&manifest_path)?;
    if let FetchSource::Local(root) = &source {
        validate_local_source(root, &entry.files)?;
    }
    let plans = plan_existing(entry, &target, force)?;

    create_directory(dataset_dir)?;
    reject_repo_target(dataset_dir)?;
    create_directory(&target)?;
    reject_repo_target(&target)?;
    verify_target_containment(dataset_dir, &target)?;
    for file in &entry.files {
        let destination = target.join(&file.path);
        let parent = destination
            .parent()
            .expect("validated file path has a parent");
        check_parent_components(&target, parent)?;
        create_directory(parent)?;
        verify_parent_containment(&target, parent)?;
    }
    check_manifest_destination(&manifest_path)?;

    let mut parts = PartGuard::default();
    let mut plans: Vec<Plan> = plans;
    for plan in &mut plans {
        let Plan::Stage(staged) = plan else {
            continue;
        };
        let part = fresh_part_path(&staged.destination)?;
        parts.track(part.clone());
        fetch_one(&source, &entry.files[staged.index], &part)?;
        let (actual, bytes) = hash_file(&part)?;
        let file = &entry.files[staged.index];
        if !file.sha256.is_empty() && actual != file.sha256 {
            return Err(FetchError::HashMismatch {
                path: file.path.clone(),
                expected: file.sha256.clone(),
                actual,
            });
        }
        if bytes != file.bytes {
            return Err(FetchError::SizeMismatch {
                path: file.path.clone(),
                expected: file.bytes,
                actual: bytes,
            });
        }
        staged.part = Some(part);
        staged.sha256 = actual;
        staged.bytes = bytes;
    }

    let mut fetched: Vec<FetchedFile> = Vec::with_capacity(entry.files.len());
    for plan in plans {
        match plan {
            Plan::Keep(file) => fetched.push(file),
            Plan::Stage(staged) => {
                let part = staged.part.expect("staged file was fetched");
                fs::rename(&part, &staged.destination).map_err(|source| FetchError::Io {
                    path: staged.destination.clone(),
                    source,
                })?;
                sync_file_best_effort(&staged.destination);
                if let Some(parent) = staged.destination.parent() {
                    sync_directory_best_effort(parent);
                }
                let (published, published_bytes) = hash_file(&staged.destination)?;
                if published != staged.sha256 || published_bytes != staged.bytes {
                    let _ = fs::remove_file(&staged.destination);
                    return Err(FetchError::PublishedHashMismatch {
                        path: staged.destination,
                        expected: staged.sha256,
                        actual: published,
                    });
                }
                fetched.push(FetchedFile {
                    path: entry.files[staged.index].path.clone(),
                    bytes: staged.bytes,
                    sha256: staged.sha256,
                });
            }
        }
    }

    let manifest = DatasetManifest {
        schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
        catalog_schema_version: CATALOG_SCHEMA_VERSION.to_string(),
        id: entry.id.clone(),
        source: entry.source.clone(),
        license: entry.license.clone(),
        revision: entry.revision.clone(),
        files: fetched
            .iter()
            .map(|file| ManifestFile {
                path: file.path.clone(),
                url: entry
                    .files
                    .iter()
                    .find(|catalog_file| catalog_file.path == file.path)
                    .map(|catalog_file| catalog_file.url.clone())
                    .unwrap_or_default(),
                bytes: file.bytes,
                sha256: file.sha256.clone(),
            })
            .collect(),
        fetched_at: now_utc(),
    };
    crate::report_io::write_json_atomic(&manifest_path, &manifest).map_err(|error| {
        FetchError::ManifestWrite {
            path: manifest_path.clone(),
            message: error.to_string(),
        }
    })?;

    let bytes = fetched.iter().map(|file| file.bytes).sum();
    Ok(DatasetFetchReport {
        schema_version: FETCH_SCHEMA_VERSION.to_string(),
        id: entry.id.clone(),
        name: entry.name.clone(),
        source: entry.source.clone(),
        license: entry.license.clone(),
        revision: entry.revision.clone(),
        target: target.display().to_string(),
        files: fetched,
        bytes,
        gated: entry.gated,
        offline: entry.offline,
        caveats: report_caveats(entry, &target),
    })
}

enum Plan {
    Keep(FetchedFile),
    Stage(StagedFile),
}

struct StagedFile {
    index: usize,
    destination: PathBuf,
    part: Option<PathBuf>,
    bytes: u64,
    sha256: String,
}

fn validate_fetch_entry(entry: &CatalogEntry) -> Result<(), FetchError> {
    if !entry.is_direct() {
        return Err(FetchError::NotDirect {
            id: entry.id.clone(),
            acquisition: entry.acquisition.clone(),
        });
    }
    if !is_safe_segment(&entry.id) {
        return Err(FetchError::InvalidEntry(format!(
            "unsafe dataset id `{}`",
            entry.id
        )));
    }
    if entry.files.is_empty() {
        return Err(FetchError::InvalidEntry(format!(
            "direct dataset `{}` has no files",
            entry.id
        )));
    }
    for file in &entry.files {
        if !is_safe_relative_path(&file.path) {
            return Err(FetchError::InvalidEntry(format!(
                "unsafe relative path `{}`",
                file.path
            )));
        }
        if file.path.eq_ignore_ascii_case(MANIFEST_FILE) {
            return Err(FetchError::InvalidEntry(format!(
                "file path `{}` collides with the command-owned {MANIFEST_FILE}",
                file.path
            )));
        }
        if !file.url.starts_with("https://") {
            return Err(FetchError::InvalidEntry(format!(
                "non-HTTPS URL `{}`",
                file.url
            )));
        }
        if file.bytes == 0 || file.bytes > MAX_FILE_BYTES {
            return Err(FetchError::InvalidEntry(format!(
                "invalid byte count {} for `{}`",
                file.bytes, file.path
            )));
        }
        if !file.sha256.is_empty() && !is_sha256_hex(&file.sha256) {
            return Err(FetchError::InvalidEntry(format!(
                "invalid sha256 `{}` for `{}`",
                file.sha256, file.path
            )));
        }
    }
    Ok(())
}

/// Preflight every file against the pin. Identical bytes are kept (no
/// download); differing bytes are refused without `force`; unpinned files are
/// always treated as differing because there is no pin to compare.
fn plan_existing(
    entry: &CatalogEntry,
    target: &Path,
    force: bool,
) -> Result<Vec<Plan>, FetchError> {
    let mut plans = Vec::with_capacity(entry.files.len());
    for (index, file) in entry.files.iter().enumerate() {
        let destination = target.join(&file.path);
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(FetchError::DestinationSymlink(destination));
            }
            Ok(metadata) if metadata.is_file() => {
                let (actual, bytes) = hash_file(&destination)?;
                let identical =
                    !file.sha256.is_empty() && actual == file.sha256 && bytes == file.bytes;
                if identical {
                    plans.push(Plan::Keep(FetchedFile {
                        path: file.path.clone(),
                        bytes,
                        sha256: actual,
                    }));
                } else if force {
                    plans.push(Plan::Stage(StagedFile {
                        index,
                        destination,
                        part: None,
                        bytes: 0,
                        sha256: String::new(),
                    }));
                } else {
                    return Err(FetchError::ExistingFileDiffers { path: destination });
                }
            }
            Ok(_) => return Err(FetchError::DestinationNotFile(destination)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                plans.push(Plan::Stage(StagedFile {
                    index,
                    destination,
                    part: None,
                    bytes: 0,
                    sha256: String::new(),
                }));
            }
            Err(source) => {
                return Err(FetchError::Io {
                    path: destination,
                    source,
                });
            }
        }
    }
    Ok(plans)
}

fn report_caveats(entry: &CatalogEntry, target: &Path) -> Vec<String> {
    let mut caveats = vec![
        "third-party dataset: fetched bytes are not a provenance attestation and not evidence that the upstream verifier is reproducible".to_string(),
        format!(
            "license is recorded as `{}` from the catalog; local use and redistribution terms still require confirmation",
            entry.license
        ),
        format!(
            "data was written outside the repository at {}; do not copy it into a checkout",
            target.display()
        ),
        "only acquisition=direct entries can be fetched; builtin BFCL stays on --fetch-bfcl and git/docker/gated/blocked entries are metadata only".to_string(),
    ];
    if entry.unpinned_files() > 0 {
        caveats.push(format!(
            "{} file(s) are unpinned in the catalog; MANIFEST.json records the observed SHA-256, which was not verified against an upstream pin",
            entry.unpinned_files()
        ));
    }
    caveats
}

fn reject_repo_target(target: &Path) -> Result<(), FetchError> {
    if target.as_os_str().is_empty() {
        return Err(FetchError::TargetNotDirectory(target.to_path_buf()));
    }
    let resolved =
        crate::repo_guard::resolve_with_missing(target).map_err(|source| FetchError::Io {
            path: target.to_path_buf(),
            source,
        })?;
    if let Some(repo_root) = crate::repo_guard::containing_repository(&resolved) {
        return Err(FetchError::TargetInsideRepository {
            target: resolved,
            repo_root,
        });
    }
    Ok(())
}

/// A dangling symlink in the target path cannot be resolved by
/// `repo_guard::resolve_with_missing`, and `create_dir_all` would follow it and
/// create directories at its destination. Reject a symlink ancestor only when
/// its target is missing; existing symlinks (for example macOS `/tmp` ->
/// `/private/tmp`) are left to canonicalization and the repository check.
fn reject_dangling_symlink_ancestors(path: &Path) -> Result<(), FetchError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|source| FetchError::Io {
                path: path.to_path_buf(),
                source,
            })?
            .join(path)
    };
    let mut current = PathBuf::new();
    for component in absolute.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => match fs::metadata(&current) {
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Err(FetchError::TargetSymlink(current));
                }
                Err(source) => {
                    return Err(FetchError::Io {
                        path: current,
                        source,
                    });
                }
            },
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(source) => {
                return Err(FetchError::Io {
                    path: current,
                    source,
                });
            }
        }
    }
    Ok(())
}

fn check_directory_type(path: &Path) -> Result<(), FetchError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(FetchError::TargetNotDirectory(path.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(FetchError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn check_target_path(dataset_dir: &Path, target: &Path) -> Result<(), FetchError> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(FetchError::TargetSymlink(target.to_path_buf()));
        }
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(FetchError::TargetNotDirectory(target.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(FetchError::Io {
                path: target.to_path_buf(),
                source,
            });
        }
    }
    let resolved_root =
        crate::repo_guard::resolve_with_missing(dataset_dir).map_err(|source| FetchError::Io {
            path: dataset_dir.to_path_buf(),
            source,
        })?;
    let resolved_target =
        crate::repo_guard::resolve_with_missing(target).map_err(|source| FetchError::Io {
            path: target.to_path_buf(),
            source,
        })?;
    if !resolved_target.starts_with(&resolved_root) {
        return Err(FetchError::TargetEscapes {
            path: resolved_target,
            root: resolved_root,
        });
    }
    Ok(())
}

fn verify_target_containment(dataset_dir: &Path, target: &Path) -> Result<(), FetchError> {
    let resolved_root = fs::canonicalize(dataset_dir).map_err(|source| FetchError::Io {
        path: dataset_dir.to_path_buf(),
        source,
    })?;
    let resolved_target = fs::canonicalize(target).map_err(|source| FetchError::Io {
        path: target.to_path_buf(),
        source,
    })?;
    if !resolved_target.starts_with(&resolved_root) {
        return Err(FetchError::TargetEscapes {
            path: resolved_target,
            root: resolved_root,
        });
    }
    Ok(())
}

fn verify_parent_containment(target: &Path, parent: &Path) -> Result<(), FetchError> {
    let resolved_target = fs::canonicalize(target).map_err(|source| FetchError::Io {
        path: target.to_path_buf(),
        source,
    })?;
    let resolved_parent = fs::canonicalize(parent).map_err(|source| FetchError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    if !resolved_parent.starts_with(&resolved_target) {
        return Err(FetchError::TargetEscapes {
            path: resolved_parent,
            root: resolved_target,
        });
    }
    Ok(())
}

/// Reject an existing symlink or non-directory in the parent chain before
/// `create_dir_all` follows it. Missing components are left for creation and
/// are re-checked by [`verify_parent_containment`] afterwards.
fn check_parent_components(target: &Path, parent: &Path) -> Result<(), FetchError> {
    let relative = parent
        .strip_prefix(target)
        .map_err(|_| FetchError::TargetEscapes {
            path: parent.to_path_buf(),
            root: target.to_path_buf(),
        })?;
    let mut current = target.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(FetchError::TargetSymlink(current));
            }
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(FetchError::TargetNotDirectory(current)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(source) => {
                return Err(FetchError::Io {
                    path: current,
                    source,
                });
            }
        }
    }
    Ok(())
}

fn check_manifest_destination(path: &Path) -> Result<(), FetchError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(FetchError::ManifestDestinationNotFile(path.to_path_buf()))
        }
        Ok(metadata) if metadata.is_dir() => {
            Err(FetchError::ManifestDestinationNotFile(path.to_path_buf()))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(FetchError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn validate_local_source(root: &Path, files: &[CatalogFile]) -> Result<(), FetchError> {
    match fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(FetchError::SourceNotDirectory(root.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(FetchError::SourceNotDirectory(root.to_path_buf()));
        }
        Err(source) => {
            return Err(FetchError::Io {
                path: root.to_path_buf(),
                source,
            });
        }
    }
    for file in files {
        let path = root.join(&file.path);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Err(FetchError::SourceFileNotFile(path)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(FetchError::SourceFileMissing(path));
            }
            Err(source) => return Err(FetchError::Io { path, source }),
        }
    }
    Ok(())
}

fn create_directory(path: &Path) -> Result<(), FetchError> {
    fs::create_dir_all(path).map_err(|source| FetchError::CreateDirectory {
        path: path.to_path_buf(),
        source,
    })
}

fn fetch_one(source: &FetchSource, file: &CatalogFile, part: &Path) -> Result<(), FetchError> {
    match source {
        FetchSource::Local(root) => {
            let from = root.join(&file.path);
            let mut from_file = File::open(&from).map_err(|source| {
                if source.kind() == io::ErrorKind::NotFound {
                    FetchError::SourceFileMissing(from.clone())
                } else {
                    FetchError::Io {
                        path: from.clone(),
                        source,
                    }
                }
            })?;
            let mut part_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(part)
                .map_err(|source| FetchError::Io {
                    path: part.to_path_buf(),
                    source,
                })?;
            io::copy(&mut from_file, &mut part_file).map_err(|source| FetchError::Io {
                path: part.to_path_buf(),
                source,
            })?;
            part_file.sync_all().map_err(|source| FetchError::Io {
                path: part.to_path_buf(),
                source,
            })?;
        }
        FetchSource::HuggingFace => {
            // Reserve the path so a permission or type error fails before curl.
            drop(
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(part)
                    .map_err(|source| FetchError::Io {
                        path: part.to_path_buf(),
                        source,
                    })?,
            );
            let output = Command::new("curl")
                .args([
                    "-q",
                    "--fail",
                    "--location",
                    "--silent",
                    "--show-error",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-redirs",
                    "5",
                    "--max-time",
                    "300",
                    "--max-filesize",
                    "209715200",
                    "--output",
                ])
                .arg(part)
                .arg(&file.url)
                .output()
                .map_err(|source| FetchError::CurlSpawn {
                    url: file.url.clone(),
                    source,
                })?;
            if !output.status.success() {
                return Err(FetchError::CurlFailed {
                    url: file.url.clone(),
                    status: output.status.code(),
                    stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
                });
            }
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<(String, u64), FetchError> {
    let mut file = File::open(path).map_err(|source| FetchError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut bytes = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|source| FetchError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        bytes += read as u64;
    }
    Ok((hex_digest(&hasher.finalize()), bytes))
}

fn sync_file_best_effort(path: &Path) {
    if let Ok(file) = File::open(path) {
        let _ = file.sync_all();
    }
}

fn sync_directory_best_effort(path: &Path) {
    crate::report_io::sync_directory(path);
}

fn hex_digest(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

static PART_SEQ: AtomicU64 = AtomicU64::new(0);

/// Unique same-directory temporary file. The pid, counter and nanosecond clock
/// keep concurrent fetches and stale files from a killed run distinct.
fn fresh_part_path(destination: &Path) -> Result<PathBuf, FetchError> {
    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dataset".to_string());
    for _ in 0..16 {
        let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let candidate = destination.with_file_name(format!(
            ".{file_name}.{}.{seq}.{nanos}.part",
            std::process::id()
        ));
        match fs::symlink_metadata(&candidate) {
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(candidate),
            Err(source) => {
                return Err(FetchError::Io {
                    path: candidate,
                    source,
                });
            }
        }
    }
    Err(FetchError::Io {
        path: destination.to_path_buf(),
        source: io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create a unique .part path",
        ),
    })
}

/// Removes every `.part` it tracks when dropped, so an early return leaves no
/// temporary file from this invocation behind.
#[derive(Default)]
struct PartGuard {
    paths: Vec<PathBuf>,
}

impl PartGuard {
    fn track(&mut self, path: PathBuf) {
        self.paths.push(path);
    }
}

impl Drop for PartGuard {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
    }
}

fn is_safe_segment(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'.'
        })
}

fn is_safe_relative_path(value: &str) -> bool {
    if value.is_empty()
        || value.starts_with('/')
        || value.ends_with('/')
        || value.contains('\\')
        || value.contains('\0')
    {
        return false;
    }
    let mut saw_normal = false;
    for component in Path::new(value).components() {
        match component {
            Component::Normal(name) => {
                if name.is_empty() {
                    return false;
                }
                saw_normal = true;
            }
            Component::CurDir => return false,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    saw_normal
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn now_utc() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format_unix_utc(seconds)
}

/// Format UNIX seconds as `YYYY-MM-DDTHH:MM:SSZ` using the proleptic Gregorian
/// civil-from-days algorithm, so the manifest does not need a date crate.
pub fn format_unix_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let seconds_of_day = seconds % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog_json(entry: serde_json::Value) -> String {
        serde_json::json!({
            "schema_version": CATALOG_SCHEMA_VERSION,
            "generated_at": "2026-11-11",
            "core_ids": [],
            "core_bytes": 0,
            "entries": [entry]
        })
        .to_string()
    }

    fn entry(acquisition: &str, files: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "id": "synthetic",
            "name": "Synthetic",
            "category": "coding",
            "source": "https://example.invalid/synthetic",
            "license": "MIT",
            "revision": "synthetic-revision",
            "gated": false,
            "offline": true,
            "acquisition": acquisition,
            "size_bytes": 1,
            "files": files
        })
    }

    #[test]
    fn catalog_rejects_unknown_acquisition() {
        let parsed = Catalog::from_json_str(&catalog_json(entry("ftp", serde_json::json!([]))));
        assert!(
            matches!(&parsed, Err(CatalogError::UnknownAcquisition { acquisition, .. }) if acquisition == "ftp"),
            "expected UnknownAcquisition, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_duplicate_ids() {
        let first = entry("builtin", serde_json::json!([]));
        let second = entry("builtin", serde_json::json!([]));
        let text = serde_json::json!({
            "schema_version": CATALOG_SCHEMA_VERSION,
            "generated_at": "2026-11-11",
            "core_ids": [],
            "core_bytes": 0,
            "entries": [first, second]
        })
        .to_string();
        let parsed = Catalog::from_json_str(&text);
        assert!(
            matches!(&parsed, Err(CatalogError::DuplicateId(id)) if id == "synthetic"),
            "expected DuplicateId, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_direct_without_files() {
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", serde_json::json!([]))));
        assert!(
            matches!(&parsed, Err(CatalogError::DirectWithoutFiles(id)) if id == "synthetic"),
            "expected DirectWithoutFiles, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_bad_sha256_zero_bytes_and_unsafe_paths() {
        let bad_sha = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "abcd",
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", bad_sha)));
        assert!(
            matches!(parsed, Err(CatalogError::InvalidSha256 { .. })),
            "expected InvalidSha256"
        );

        let zero = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "0".repeat(64),
            "bytes": 0
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", zero)));
        assert!(
            matches!(parsed, Err(CatalogError::InvalidFileBytes { .. })),
            "expected InvalidFileBytes"
        );

        let traversal = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "../escape.json",
            "sha256": "0".repeat(64),
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", traversal)));
        assert!(
            matches!(parsed, Err(CatalogError::InvalidFilePath { .. })),
            "expected InvalidFilePath"
        );

        let dot = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "./data/file.json",
            "sha256": "0".repeat(64),
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", dot)));
        assert!(
            matches!(parsed, Err(CatalogError::InvalidFilePath { .. })),
            "expected InvalidFilePath for a `.` component"
        );
    }

    #[test]
    fn catalog_rejects_manifest_collision_and_direct_size_mismatch() {
        let manifest = serde_json::json!([{
            "url": "https://example.invalid/MANIFEST.json",
            "path": "MANIFEST.json",
            "sha256": "0".repeat(64),
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", manifest)));
        assert!(
            matches!(&parsed, Err(CatalogError::InvalidEntry { message, .. }) if message.contains(MANIFEST_FILE)),
            "expected InvalidEntry for the manifest collision, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );

        let two_bytes = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "0".repeat(64),
            "bytes": 2
        }]);
        let mut mismatched = entry("direct", two_bytes);
        mismatched["size_bytes"] = serde_json::json!(1);
        let parsed = Catalog::from_json_str(&catalog_json(mismatched));
        assert!(
            matches!(&parsed, Err(CatalogError::InvalidEntry { message, .. }) if message.contains("size_bytes")),
            "expected InvalidEntry for a direct size mismatch, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_non_direct_files_and_core_bytes_mismatch() {
        let file = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "0".repeat(64),
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("builtin", file)));
        assert!(
            matches!(&parsed, Err(CatalogError::InvalidEntry { message, .. }) if message.contains("only direct")),
            "expected InvalidEntry for non-direct files, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );

        let mut value: serde_json::Value =
            serde_json::from_str(&catalog_json(entry("builtin", serde_json::json!([]))))
                .expect("catalog JSON");
        value["core_ids"] = serde_json::json!(["synthetic"]);
        value["core_bytes"] = serde_json::json!(0);
        let parsed = Catalog::from_json_str(&value.to_string());
        assert!(
            matches!(&parsed, Err(CatalogError::InvalidEntry { message, .. }) if message.contains("core_bytes")),
            "expected InvalidEntry for a core byte mismatch, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_direct_gated_entry() {
        let file = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "0".repeat(64),
            "bytes": 1
        }]);
        let mut gated = entry("direct", file);
        gated["gated"] = serde_json::json!(true);
        let parsed = Catalog::from_json_str(&catalog_json(gated));
        assert!(
            matches!(&parsed, Err(CatalogError::InvalidEntry { message, .. }) if message.contains("gated")),
            "expected InvalidEntry for a gated direct entry, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_rejects_unsupported_schema_and_unknown_core_id() {
        let mut value: serde_json::Value =
            serde_json::from_str(&catalog_json(entry("builtin", serde_json::json!([]))))
                .expect("catalog JSON");
        value["schema_version"] = serde_json::json!("res0-dataset-catalog-0");
        let parsed = Catalog::from_json_str(&value.to_string());
        assert!(
            matches!(parsed, Err(CatalogError::UnsupportedSchema { .. })),
            "expected UnsupportedSchema"
        );

        let mut value: serde_json::Value =
            serde_json::from_str(&catalog_json(entry("builtin", serde_json::json!([]))))
                .expect("catalog JSON");
        value["core_ids"] = serde_json::json!(["missing"]);
        let parsed = Catalog::from_json_str(&value.to_string());
        assert!(
            matches!(parsed, Err(CatalogError::UnknownCoreId(id)) if id == "missing"),
            "expected UnknownCoreId"
        );
    }

    #[test]
    fn utc_formatter_matches_known_times() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(format_unix_utc(1_700_000_001), "2023-11-14T22:13:21Z");
    }
}
