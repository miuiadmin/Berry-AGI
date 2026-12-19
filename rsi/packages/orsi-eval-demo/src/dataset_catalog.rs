//! Bundled dataset catalog, acquisition and local verification.
//!
//! The catalog (`datasets/catalog.json`) records metadata only: dataset ids,
//! categories, licenses, pinned Hugging Face revisions and, for `direct`
//! entries, the individual file URLs. It never contains third-party question
//! or gold content. `Catalog::bundled()` parses the `include_str!` copy;
//! `Catalog::from_json_str` exists so tests can validate and fetch synthetic
//! entries without the network. Every dataset CLI command loads its catalog
//! through [`Catalog::cli`]: the embedded copy by default, or the
//! test/development `ORSI_EVAL_DATASET_CATALOG_PATH` override when set. The
//! override replaces the embedded catalog for `--list-datasets`,
//! `--fetch-dataset`, `--fetch-all-datasets` and `--verify-datasets`, and the
//! new reports record the catalog identity so a run is traceable to it.
//!
//! Duplicate object keys in the catalog document are a parse-layer typed error
//! for [`Catalog::from_json_str`] (and therefore every dataset command via
//! [`Catalog::cli`], the bundled copy and test-injected catalogs alike): the raw
//! bytes are scanned once before `serde_json` parses them, and a duplicate at
//! any depth is a `DuplicateKey` whose RFC 6901 pointer names the later
//! occurrence. serde still owns syntax errors and duplicate *known* fields
//! (its "duplicate field" message is unchanged); the scan adds rejection of
//! duplicate *unknown* keys serde would silently skip. A duplicate is reported
//! only after the whole document parses. Unknown fields are otherwise ignored.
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
//!
//! `fetch_all_datasets` runs [`fetch_dataset`] for every `direct` entry,
//! continuing after a failure unless `fail_fast` is set. It reports one row
//! per attempted entry, so `--fail-fast` truncates the row list. An entry can
//! complete with files downloaded, with every file kept because its bytes
//! already matched the pin, or with a mix; `fetched` counts completed entries,
//! while per-entry `status` and `downloaded_bytes`, plus the summary
//! `kept_entries`/`downloaded_entries`, distinguish kept from downloaded. The
//! row's `files` and `bytes` count the entry's catalog files present at their
//! final paths and matching the pins, including kept files. A failed entry
//! reports the subset left on disk, so a partial publication is not hidden as
//! zero. The batch is not directory-level atomic: each entry is published
//! independently, so a crash or failure can leave earlier entries complete and
//! later entries absent; rerunning the command repairs the directory.
//!
//! `verify_datasets` is read-only and offline. For every `direct` entry it
//! checks that each catalog file exists as a regular file, streams its bytes to
//! recompute the byte count and SHA-256, and compares them with the catalog
//! pins. Path components are matched by exact name, so on a case-insensitive
//! filesystem a differently-cased path is reported missing. A symlink in the
//! entry directory or any intermediate component is refused instead of being
//! followed, and a final symlink is not a regular file. A file with an empty
//! catalog `sha256` is reported as `unpinned` (byte count only). Extra files
//! and `.part` files are ignored. A per-dataset `MANIFEST.json` is read when it
//! is a regular file within [`MAX_MANIFEST_BYTES`] and compared against the
//! catalog and the observed bytes, but it is never authoritative: a corrupt,
//! oversized or inconsistent manifest produces `manifest_warning` problems
//! without changing the byte status. Duplicate object keys in a manifest
//! degrade the same way (exit 0): a duplicate known field keeps serde's
//! "cannot parse" warning, and a duplicate unknown key adds a same-prefix
//! `manifest_warning` instead of being silently ignored; the byte-derived
//! status never changes, and `previous_fetched_at` falls back to `None` on a
//! duplicate exactly like a parse failure. Verification only proves the local
//! bytes match the catalog pins; it is not an upstream attestation and does not
//! prove the dataset verifier or license.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::bfcl_pins::{REVISION_FILE, SHA256SUMS_FILE};
use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, scan_duplicate_object_keys};

/// Schema of the bundled catalog document.
pub const CATALOG_SCHEMA_VERSION: &str = "res0-dataset-catalog-1";
/// Schema of the `--list-datasets --json` report.
pub const LIST_SCHEMA_VERSION: &str = "res0-dataset-list-1";
/// Schema of a completed `--fetch-dataset` report.
pub const FETCH_SCHEMA_VERSION: &str = "res0-dataset-fetch-1";
/// Schema of a completed `--fetch-all-datasets` report.
pub const FETCH_ALL_SCHEMA_VERSION: &str = "res0-dataset-fetch-all-1";
/// Schema of a completed `--verify-datasets` report.
pub const VERIFY_SCHEMA_VERSION: &str = "res0-dataset-verify-1";
/// Schema of the per-dataset manifest written into the target directory.
pub const MANIFEST_SCHEMA_VERSION: &str = "res0-dataset-manifest-1";
/// Command-owned manifest file name inside `<dataset-dir>/<id>/`.
pub const MANIFEST_FILE: &str = "MANIFEST.json";
/// Per-file cap enforced by `curl --max-filesize` and by validation.
pub const MAX_FILE_BYTES: u64 = 209_715_200;
/// Cap on a per-dataset `MANIFEST.json` read by `--verify-datasets`. Manifests
/// are small command-owned records; anything larger is reported as a
/// `manifest_warning` instead of being loaded into memory.
pub const MAX_MANIFEST_BYTES: u64 = 1_048_576;

/// Test/development override for the catalog read by every dataset CLI
/// command. Unset in normal runs, where the embedded catalog is authoritative.
pub const CATALOG_PATH_ENV: &str = "ORSI_EVAL_DATASET_CATALOG_PATH";

/// The catalog is embedded so the documented commands do not read a mutable
/// working-tree file by default. [`Catalog::cli`] may replace it with the
/// explicit test/development override.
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

/// Where the CLI catalog came from. Only the CLI sets `Override`; the bundled
/// loader and synthetic test catalogs stay `Embedded`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CatalogOrigin {
    #[default]
    Embedded,
    Override(PathBuf),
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
    /// Not part of the catalog document: records whether [`Catalog::cli`]
    /// loaded the embedded copy or the environment override.
    #[serde(skip)]
    pub origin: CatalogOrigin,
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

    /// Load the catalog used by every dataset CLI command. Normal runs read
    /// the embedded copy via [`Catalog::bundled`]. `ORSI_EVAL_DATASET_CATALOG_PATH`
    /// is a test/development override that lets integration tests exercise the
    /// CLI end to end with a synthetic catalog and no network; when set it
    /// replaces the embedded catalog for every dataset command and is recorded
    /// in report identity fields and caveats.
    pub fn cli() -> Result<Self, CatalogError> {
        match std::env::var_os(CATALOG_PATH_ENV) {
            Some(path) => {
                let path = PathBuf::from(path);
                let text = fs::read_to_string(&path).map_err(|source| CatalogError::Read {
                    path: path.clone(),
                    source,
                })?;
                let mut catalog = Self::from_json_str(&text)?;
                catalog.origin = CatalogOrigin::Override(path);
                Ok(catalog)
            }
            None => Self::bundled(),
        }
    }

    /// Parse and validate a catalog document. Used by the bundled loader and
    /// by tests that inject synthetic entries. SHA-256 pins are normalized to
    /// lowercase before validation, so an uppercase pin compares equal to the
    /// lowercase digest this binary computes.
    ///
    /// The raw bytes are scanned once for duplicate object keys before
    /// `serde_json` parses them. serde still owns syntax errors and duplicate
    /// *known* fields (its "duplicate field" message is unchanged); the scan
    /// adds rejection of duplicate *unknown* keys that serde would silently
    /// skip, reported as `DuplicateKey` with an RFC 6901 pointer to the later
    /// occurrence. A duplicate is reported only after the whole document
    /// parses.
    pub fn from_json_str(text: &str) -> Result<Self, CatalogError> {
        // Cached until parsing succeeds; a duplicate only matters when the
        // bytes are a well-formed JSON document.
        let duplicate_keys = scan_duplicate_object_keys(text.as_bytes());
        let mut catalog: Self = serde_json::from_str(text).map_err(CatalogError::Json)?;
        if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
            return Err(CatalogError::DuplicateKey {
                pointer: duplicate.pointer,
                key: duplicate.key,
            });
        }
        catalog.normalize();
        catalog.validate()?;
        Ok(catalog)
    }

    fn normalize(&mut self) {
        for entry in &mut self.entries {
            for file in &mut entry.files {
                file.sha256.make_ascii_lowercase();
            }
        }
    }

    /// Stable identity of the pins a report was produced against. The digest
    /// covers the canonical serialization of the catalog document (excluding
    /// the non-serialized origin), so identical embedded and override content
    /// has the same digest.
    pub fn identity(&self) -> CatalogIdentity {
        let bytes = serde_json::to_vec(self).expect("catalog serialization cannot fail");
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let (source, path) = match &self.origin {
            CatalogOrigin::Embedded => ("embedded", None),
            CatalogOrigin::Override(path) => ("override", Some(path.display().to_string())),
        };
        CatalogIdentity {
            schema_version: self.schema_version.clone(),
            generated_at: self.generated_at.clone(),
            sha256: hex_digest(&hasher.finalize()),
            source: source.to_string(),
            path,
        }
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
                if !paths.insert(file.path.to_ascii_lowercase()) {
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

/// Identity of the catalog a report was produced against. `sha256` is the
/// digest of the canonical catalog serialization; `source` is `embedded` or
/// `override`, and `path` is present only for the test/development override.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogIdentity {
    pub schema_version: String,
    pub generated_at: String,
    pub sha256: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// `res0-dataset-fetch-all-1` report. One row per attempted direct entry.
#[derive(Debug, Clone, Serialize)]
pub struct DatasetFetchAllReport {
    pub schema_version: String,
    pub dataset_dir: String,
    pub catalog: CatalogIdentity,
    pub requested: usize,
    pub attempted: usize,
    pub fetched: usize,
    pub kept_entries: usize,
    pub downloaded_entries: usize,
    pub failed: usize,
    pub stopped: bool,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub entries: Vec<DatasetFetchAllEntry>,
    pub caveats: Vec<String>,
}

/// One `--fetch-all-datasets` row. `status` is `fetched` when at least one
/// catalog file was downloaded, `kept` when every file already matched its
/// pin, and `failed` otherwise. `files` and `bytes` count the entry's catalog
/// files present at their final paths and matching the pins; for a failed
/// entry they report the subset left on disk (including pre-existing kept
/// files), not just what this invocation wrote. `downloaded_bytes` is the
/// byte count transferred by this invocation for a completed entry and zero on
/// failure.
#[derive(Debug, Clone, Serialize)]
pub struct DatasetFetchAllEntry {
    pub id: String,
    pub status: String,
    pub files: usize,
    pub bytes: u64,
    pub downloaded_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `res0-dataset-verify-1` report. Read-only; it never writes or downloads.
#[derive(Debug, Clone, Serialize)]
pub struct DatasetVerifyReport {
    pub schema_version: String,
    pub dataset_dir: String,
    pub catalog: CatalogIdentity,
    pub verified: usize,
    pub missing: usize,
    pub mismatch: usize,
    pub unpinned: usize,
    pub manifest_warnings: usize,
    pub total_bytes: u64,
    pub entries: Vec<DatasetVerifyEntry>,
    pub caveats: Vec<String>,
}

/// One `--verify-datasets` row. `files` and `bytes` are the catalog files that
/// exist as regular files and their observed byte counts. `problems` lists
/// byte-pin failures first and `manifest_warning:` items after them.
#[derive(Debug, Clone, Serialize)]
pub struct DatasetVerifyEntry {
    pub id: String,
    pub status: String,
    pub files: usize,
    pub bytes: u64,
    pub problems: Vec<String>,
}

/// `res0-dataset-manifest-1`, written last into `<dataset-dir>/<id>/`.
/// `fetched_at` is the first acquisition recorded for these bytes; a run that
/// keeps every existing file preserves it. `last_verified_at` is the time the
/// manifest was last written, whether bytes were downloaded or only verified
/// against the pins.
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_at: Option<String>,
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
    /// A duplicate object key at any depth that `serde_json` would silently
    /// collapse (last-wins). Duplicate *known* fields are still rejected by
    /// serde itself as `Json` ("duplicate field"); this variant covers the
    /// duplicate *unknown* keys serde skips, so every duplicate is refused.
    DuplicateKey {
        pointer: String,
        key: String,
    },
    Read {
        path: PathBuf,
        source: io::Error,
    },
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
            Self::DuplicateKey { pointer, key } => {
                write!(formatter, "{pointer}: {}", duplicate_key_message(key))
            }
            Self::Read { path, source } => write!(
                formatter,
                "failed to read dataset catalog {}: {source}",
                path.display()
            ),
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
                "dataset `{id}` file `{path}` has an invalid sha256 `{sha256}`; expected 64 lowercase hexadecimal characters or an empty string for an unpinned file"
            ),
            Self::DuplicatePath { id, path } => write!(
                formatter,
                "dataset `{id}` lists file path `{path}` more than once (paths are compared case-insensitively)"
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
            Self::Read { source, .. } => Some(source),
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

/// Typed `--verify-datasets` failures. These are directory-level errors; a
/// per-file missing or mismatching byte is an entry status in the report, not
/// an error return.
#[derive(Debug)]
pub enum VerifyError {
    TargetInsideRepository { target: PathBuf, repo_root: PathBuf },
    Missing(PathBuf),
    NotDirectory(PathBuf),
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetInsideRepository { target, repo_root } => write!(
                formatter,
                "dataset directory resolves inside the repository ({} is under {}); keep dataset copies outside the repo",
                target.display(),
                repo_root.display()
            ),
            Self::Missing(path) => write!(
                formatter,
                "dataset directory does not exist: {}",
                path.display()
            ),
            Self::NotDirectory(path) => write!(
                formatter,
                "dataset directory is not a directory: {}",
                path.display()
            ),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for VerifyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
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
    fetch_dataset_internal(entry, dataset_dir, source, force).map(|(report, _)| report)
}

/// Counts downloaded files for one entry. Used by the batch command to
/// distinguish an entry that transferred bytes from one that only verified
/// existing files.
#[derive(Debug, Clone, Copy, Default)]
struct FetchTotals {
    downloaded_files: usize,
    downloaded_bytes: u64,
}

fn fetch_dataset_internal(
    entry: &CatalogEntry,
    dataset_dir: &Path,
    source: FetchSource,
    force: bool,
) -> Result<(DatasetFetchReport, FetchTotals), FetchError> {
    validate_fetch_entry(entry)?;
    preflight_target_directory(dataset_dir)?;
    let target = dataset_dir.join(&entry.id);
    reject_repo_target(&target)?;
    reject_dangling_symlink_ancestors(&target)?;
    check_target_path(dataset_dir, &target)?;
    let manifest_path = target.join(MANIFEST_FILE);
    check_manifest_destination(&manifest_path)?;
    preflight_bfcl_sidecar_destinations(&target, entry)?;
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
    let mut totals = FetchTotals::default();
    for plan in plans {
        match plan {
            Plan::Keep(file) => {
                fetched.push(file);
            }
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
                totals.downloaded_files += 1;
                totals.downloaded_bytes = totals.downloaded_bytes.saturating_add(staged.bytes);
                fetched.push(FetchedFile {
                    path: entry.files[staged.index].path.clone(),
                    bytes: staged.bytes,
                    sha256: staged.sha256,
                });
            }
        }
    }

    let fetched_at = if totals.downloaded_files == 0 {
        previous_fetched_at(&manifest_path, &entry.id).unwrap_or_else(now_utc)
    } else {
        now_utc()
    };
    if let Some(category) = crate::bfcl_pins::BfclCategory::from_catalog_id(&entry.id) {
        write_bfcl_sidecars(&target, category, &fetched, &entry.revision)?;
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
        fetched_at,
        last_verified_at: Some(now_utc()),
    };
    crate::report_io::write_json_atomic(&manifest_path, &manifest).map_err(|error| {
        FetchError::ManifestWrite {
            path: manifest_path.clone(),
            message: error.to_string(),
        }
    })?;

    let bytes = fetched.iter().map(|file| file.bytes).sum();
    Ok((
        DatasetFetchReport {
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
        },
        totals,
    ))
}

/// BFCL category entries additionally publish the `SHA256SUMS` and `REVISION`
/// sidecars that `--tool-suite` reads, so a clean `--fetch-dataset` reproduces
/// the `sha256sums_verified=true` and pinned-revision outcome instead of
/// requiring hand-written sidecars. Sidecars are command-owned outputs and are
/// rebuilt on every successful acquisition.
///
/// Preflight the sidecar requirements and destinations before any download or
/// rename: a pre-existing directory or symlink at `SHA256SUMS`/`REVISION`, a
/// missing pinned data file, or an empty revision must fail while the target
/// still holds its previous state, not after new data files were published.
fn preflight_bfcl_sidecar_destinations(
    target: &Path,
    entry: &CatalogEntry,
) -> Result<(), FetchError> {
    let Some(category) = crate::bfcl_pins::BfclCategory::from_catalog_id(&entry.id) else {
        return Ok(());
    };
    let pin = category.pin();
    for expected in [pin.questions_file, pin.answers_file] {
        if !entry.files.iter().any(|file| file.path == expected) {
            return Err(FetchError::InvalidEntry(format!(
                "BFCL category `{}` requires catalog file `{expected}`",
                category.as_str()
            )));
        }
    }
    if entry.revision.is_empty() {
        return Err(FetchError::InvalidEntry(format!(
            "BFCL category `{}` requires a catalog revision for its REVISION sidecar",
            category.as_str()
        )));
    }
    for name in [SHA256SUMS_FILE, REVISION_FILE] {
        check_sidecar_destination(&target.join(name))?;
    }
    Ok(())
}

fn write_bfcl_sidecars(
    target: &Path,
    category: crate::bfcl_pins::BfclCategory,
    fetched: &[FetchedFile],
    revision: &str,
) -> Result<(), FetchError> {
    let pin = category.pin();
    let mut sums = String::new();
    for expected in [pin.questions_file, pin.answers_file] {
        let file = fetched
            .iter()
            .find(|file| file.path == expected)
            .ok_or_else(|| {
                FetchError::InvalidEntry(format!(
                    "BFCL category `{}` requires catalog file `{expected}`",
                    category.as_str()
                ))
            })?;
        sums.push_str(&format!("{}  {}\n", file.sha256, file.path));
    }
    if revision.is_empty() {
        return Err(FetchError::InvalidEntry(format!(
            "BFCL category `{}` requires a catalog revision for its REVISION sidecar",
            category.as_str()
        )));
    }
    write_sidecar(&target.join(SHA256SUMS_FILE), &sums)?;
    write_sidecar(&target.join(REVISION_FILE), &format!("{revision}\n"))
}

fn write_sidecar(path: &Path, contents: &str) -> Result<(), FetchError> {
    check_sidecar_destination(path)?;
    fs::write(path, contents).map_err(|source| FetchError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    sync_file_best_effort(path);
    Ok(())
}

/// Sidecars are command-owned outputs but must remain regular-file
/// destinations: writing through a symlink or replacing a directory would
/// either escape the target or fail midway. `symlink_metadata` keeps a symlink
/// visible instead of resolving it.
fn check_sidecar_destination(path: &Path) -> Result<(), FetchError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(FetchError::DestinationSymlink(path.to_path_buf()))
        }
        Ok(metadata) if !metadata.is_file() => {
            Err(FetchError::DestinationNotFile(path.to_path_buf()))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(FetchError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Preserve the first-acquisition timestamp when a successful run keeps every
/// existing file. A missing or unparsable manifest falls back to the current
/// time.
fn previous_fetched_at(manifest_path: &Path, id: &str) -> Option<String> {
    let metadata = fs::symlink_metadata(manifest_path).ok()?;
    if !metadata.file_type().is_file() || metadata.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    let bytes = fs::read(manifest_path).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    // A duplicate-key manifest degrades to None exactly like a parse failure,
    // so the fetch resets fetched_at to now instead of trusting a last-wins
    // value. serde errors (including duplicate known fields) already fall back
    // through `.ok()?`.
    let duplicate_keys = scan_duplicate_object_keys(text.as_bytes());
    let manifest: DatasetManifest = serde_json::from_str(&text).ok()?;
    if matches!(duplicate_keys, DuplicateKeyScan::Duplicate(_)) {
        return None;
    }
    if manifest.id != id || manifest.fetched_at.is_empty() {
        return None;
    }
    Some(manifest.fetched_at)
}

/// Count the entry's catalog files that currently exist at their exact final
/// paths and match the catalog pins. Used to report a failed batch entry's
/// on-disk state instead of claiming nothing was published.
fn entry_files_at_final_paths(entry: &CatalogEntry, dataset_dir: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    for file in &entry.files {
        let PathCheck::File(destination) = exact_catalog_path(dataset_dir, &entry.id, &file.path)
        else {
            continue;
        };
        let Ok((actual, length)) = hash_file(&destination) else {
            continue;
        };
        if length != file.bytes {
            continue;
        }
        if !file.sha256.is_empty() && !actual.eq_ignore_ascii_case(&file.sha256) {
            continue;
        }
        files += 1;
        bytes = bytes.saturating_add(length);
    }
    (files, bytes)
}

/// Fetch every `direct` entry in `catalog` into `<dataset_dir>/<id>/` by
/// calling [`fetch_dataset`] once per entry. Failures are collected per entry
/// and the batch continues unless `fail_fast` is set. The report is returned
/// even when entries fail; only a directory-level preflight failure (for
/// example a repository target or a non-directory target) is an error.
pub fn fetch_all_datasets(
    catalog: &Catalog,
    dataset_dir: &Path,
    source: FetchSource,
    force: bool,
    fail_fast: bool,
) -> Result<DatasetFetchAllReport, FetchError> {
    preflight_target_directory(dataset_dir)?;
    let direct: Vec<&CatalogEntry> = catalog
        .entries
        .iter()
        .filter(|entry| entry.is_direct())
        .collect();
    let requested = direct.len();
    let mut entries = Vec::with_capacity(requested);
    let mut attempted = 0usize;
    let mut completed = 0usize;
    let mut kept_entries = 0usize;
    let mut downloaded_entries = 0usize;
    let mut failed = 0usize;
    let mut total_bytes = 0u64;
    let mut downloaded_bytes = 0u64;
    let mut stopped = false;
    for entry in direct {
        attempted += 1;
        match fetch_dataset_internal(entry, dataset_dir, source.clone(), force) {
            Ok((report, totals)) => {
                completed += 1;
                total_bytes = total_bytes.saturating_add(report.bytes);
                downloaded_bytes = downloaded_bytes.saturating_add(totals.downloaded_bytes);
                let (status, is_downloaded) = if totals.downloaded_files > 0 {
                    downloaded_entries += 1;
                    ("fetched", true)
                } else {
                    kept_entries += 1;
                    ("kept", false)
                };
                entries.push(DatasetFetchAllEntry {
                    id: entry.id.clone(),
                    status: status.to_string(),
                    files: report.files.len(),
                    bytes: report.bytes,
                    downloaded_bytes: if is_downloaded {
                        totals.downloaded_bytes
                    } else {
                        0
                    },
                    error: None,
                });
            }
            Err(error) => {
                failed += 1;
                let (files, bytes) = entry_files_at_final_paths(entry, dataset_dir);
                total_bytes = total_bytes.saturating_add(bytes);
                entries.push(DatasetFetchAllEntry {
                    id: entry.id.clone(),
                    status: "failed".to_string(),
                    files,
                    bytes,
                    downloaded_bytes: 0,
                    error: Some(error.to_string()),
                });
                if fail_fast {
                    stopped = true;
                    break;
                }
            }
        }
    }
    Ok(DatasetFetchAllReport {
        schema_version: FETCH_ALL_SCHEMA_VERSION.to_string(),
        dataset_dir: dataset_dir.display().to_string(),
        catalog: catalog.identity(),
        requested,
        attempted,
        fetched: completed,
        kept_entries,
        downloaded_entries,
        failed,
        stopped,
        total_bytes,
        downloaded_bytes,
        entries,
        caveats: fetch_all_caveats(catalog, dataset_dir, stopped, attempted),
    })
}

/// Verify every `direct` entry's local files against the catalog pins.
/// Read-only and offline: nothing is written, downloaded or deleted, and every
/// data file is hashed by streaming it in fixed-size chunks.
pub fn verify_datasets(
    catalog: &Catalog,
    dataset_dir: &Path,
) -> Result<DatasetVerifyReport, VerifyError> {
    preflight_verify_directory(dataset_dir)?;
    let mut entries = Vec::new();
    let mut verified = 0usize;
    let mut missing = 0usize;
    let mut mismatch = 0usize;
    let mut unpinned = 0usize;
    let mut manifest_warnings = 0usize;
    let mut total_bytes = 0u64;
    for entry in catalog.entries.iter().filter(|entry| entry.is_direct()) {
        let row = verify_entry(entry, dataset_dir);
        match row.status.as_str() {
            "ok" => verified += 1,
            "missing" => missing += 1,
            "mismatch" => mismatch += 1,
            "unpinned" => unpinned += 1,
            _ => unreachable!("verify_entry returns a known status"),
        }
        if row
            .problems
            .iter()
            .any(|problem| problem.starts_with("manifest_warning:"))
        {
            manifest_warnings += 1;
        }
        total_bytes = total_bytes.saturating_add(row.bytes);
        entries.push(row);
    }
    Ok(DatasetVerifyReport {
        schema_version: VERIFY_SCHEMA_VERSION.to_string(),
        dataset_dir: dataset_dir.display().to_string(),
        catalog: catalog.identity(),
        verified,
        missing,
        mismatch,
        unpinned,
        manifest_warnings,
        total_bytes,
        entries,
        caveats: verify_caveats(catalog, dataset_dir),
    })
}

fn fetch_all_caveats(
    catalog: &Catalog,
    dataset_dir: &Path,
    stopped: bool,
    attempted: usize,
) -> Vec<String> {
    let direct = catalog
        .entries
        .iter()
        .filter(|entry| entry.is_direct())
        .count();
    let unpinned: usize = catalog
        .entries
        .iter()
        .filter(|entry| entry.is_direct())
        .map(CatalogEntry::unpinned_files)
        .sum();
    let catalog_caveat = match &catalog.origin {
        CatalogOrigin::Embedded => "catalog pins come from the embedded catalog".to_string(),
        CatalogOrigin::Override(path) => format!(
            "catalog pins come from the test/development override {} ({}), not the embedded catalog",
            path.display(),
            CATALOG_PATH_ENV
        ),
    };
    let mut caveats = vec![
        "third-party datasets: fetched bytes are a local acquisition record, not a provenance attestation and not evidence that any upstream verifier is reproducible".to_string(),
        catalog_caveat,
        format!(
            "{direct} acquisition=direct entries are in the catalog; this run attempted {attempted} into {} outside the repository; do not copy the data into a checkout",
            dataset_dir.display()
        ),
        "gated, docker, git and blocked entries were not requested; builtin BFCL stays on --fetch-bfcl and is not part of this batch".to_string(),
        "batch acquisition is not directory-level atomic: entries are published one at a time, so a crash or failure can leave earlier entries complete and later entries absent; rerunning the command repairs the directory".to_string(),
        "fetched counts completed entries (kept or downloaded), not transferred bytes; total_bytes includes files kept because they already matched the catalog pins, and downloaded_bytes is the byte count transferred by this invocation".to_string(),
        "each successful entry writes its own MANIFEST.json; this command writes no directory-level manifest and does not refresh a legacy top-level MANIFEST.json".to_string(),
        "a failed entry may leave catalog files on disk from a partial publication; its files/bytes report the subset that matches the pins, while downloaded_bytes is only tracked for completed entries".to_string(),
    ];
    if unpinned > 0 {
        caveats.push(format!(
            "{unpinned} file(s) across the attempted entries are unpinned in the catalog; each per-dataset MANIFEST.json records the observed SHA-256, which is not verified against an upstream pin"
        ));
    }
    if stopped {
        caveats.push(
            "--fail-fast stopped the batch at the first failed entry; entries after it were not attempted"
                .to_string(),
        );
    }
    caveats
}

fn verify_caveats(catalog: &Catalog, dataset_dir: &Path) -> Vec<String> {
    let unpinned: usize = catalog
        .entries
        .iter()
        .filter(|entry| entry.is_direct())
        .map(CatalogEntry::unpinned_files)
        .sum();
    let catalog_caveat = match &catalog.origin {
        CatalogOrigin::Embedded => {
            "verification compares local bytes with the embedded catalog pins only; it is not an upstream attestation and does not prove the dataset verifier or license".to_string()
        }
        CatalogOrigin::Override(path) => format!(
            "verification compares local bytes with catalog pins from the test/development override {} ({}), not the embedded catalog; it is not an upstream attestation and does not prove the dataset verifier or license",
            path.display(),
            CATALOG_PATH_ENV
        ),
    };
    let mut caveats = vec![
        catalog_caveat,
        "path components are matched by exact name, so a differently-cased path on a case-insensitive filesystem is reported missing; a symlink in the entry directory or an intermediate component is refused and reported as a mismatch".to_string(),
        "extra files, .part files and a missing per-dataset MANIFEST.json are ignored; a corrupt, oversized or inconsistent MANIFEST.json is reported as a manifest_warning without changing the byte status".to_string(),
        "verification reads files from disk by streaming SHA-256 and byte counts; it performs no network access".to_string(),
    ];
    if dataset_dir.join(MANIFEST_FILE).symlink_metadata().is_ok() {
        caveats.push(
            "a directory-level MANIFEST.json is present; it is a legacy aggregate record and is not checked or refreshed by this command, which only reads per-dataset manifests"
                .to_string(),
        );
    }
    if unpinned > 0 {
        caveats.push(format!(
            "{unpinned} file(s) across the direct entries have no catalog SHA-256; for those only the byte count is verified and the entry status is `unpinned`"
        ));
    }
    caveats
}

fn verify_entry(entry: &CatalogEntry, dataset_dir: &Path) -> DatasetVerifyEntry {
    let target = dataset_dir.join(&entry.id);
    let mut problems = Vec::new();
    let mut observed: BTreeMap<String, (u64, String)> = BTreeMap::new();
    let mut has_missing = false;
    let mut has_mismatch = false;
    let mut has_unpinned = false;
    let mut files = 0usize;
    let mut bytes = 0u64;
    for file in &entry.files {
        match exact_catalog_path(dataset_dir, &entry.id, &file.path) {
            PathCheck::Missing(problem) => {
                has_missing = true;
                problems.push(problem);
            }
            PathCheck::Problem(problem) => {
                has_mismatch = true;
                problems.push(problem);
            }
            PathCheck::File(destination) => match hash_file(&destination) {
                Ok((actual, length)) => {
                    files += 1;
                    bytes = bytes.saturating_add(length);
                    observed.insert(file.path.clone(), (length, actual.clone()));
                    if length != file.bytes {
                        has_mismatch = true;
                        problems.push(format!(
                            "byte-count mismatch for `{}`: expected {}, got {length}",
                            file.path, file.bytes
                        ));
                    }
                    if file.sha256.is_empty() {
                        has_unpinned = true;
                        problems.push(format!(
                            "unpinned: `{}` has no catalog SHA-256; only its byte count was verified",
                            file.path
                        ));
                    } else if !actual.eq_ignore_ascii_case(&file.sha256) {
                        has_mismatch = true;
                        problems.push(format!(
                            "SHA-256 mismatch for `{}`: expected {}, computed {actual}",
                            file.path, file.sha256
                        ));
                    }
                }
                Err(error) => {
                    has_mismatch = true;
                    problems.push(format!("failed to read `{}`: {error}", file.path));
                }
            },
        }
    }
    problems.extend(manifest_warnings(entry, &target, &observed));
    let status = if has_missing {
        "missing"
    } else if has_mismatch {
        "mismatch"
    } else if has_unpinned {
        "unpinned"
    } else {
        "ok"
    };
    DatasetVerifyEntry {
        id: entry.id.clone(),
        status: status.to_string(),
        files,
        bytes,
        problems,
    }
}

/// Result of resolving one catalog file below `dataset_dir` without
/// following symlinks and with exact-case names.
enum PathCheck {
    File(PathBuf),
    Missing(String),
    Problem(String),
}

/// Walk `<dataset_dir>/<entry_id>/<relative>` one component at a time.
///
/// Each directory is listed and the component must match an entry name
/// exactly; on a case-insensitive filesystem a differently-cased name is
/// therefore reported missing rather than silently resolved. A symlink in any
/// component is refused, as is a non-directory intermediate or non-file leaf.
fn exact_catalog_path(dataset_dir: &Path, entry_id: &str, relative: &str) -> PathCheck {
    let mut names = Vec::with_capacity(2);
    names.push(std::ffi::OsString::from(entry_id));
    for component in Path::new(relative).components() {
        if let Component::Normal(name) = component {
            names.push(name.to_os_string());
        }
    }
    let mut current = dataset_dir.to_path_buf();
    for (index, name) in names.iter().enumerate() {
        let entries = match fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return PathCheck::Missing(format!("missing: {relative}"));
            }
            Err(error) => {
                return PathCheck::Problem(format!(
                    "cannot read directory for `{relative}`: {error}"
                ));
            }
        };
        let mut found = None;
        let mut case_variant = None;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    return PathCheck::Problem(format!(
                        "cannot read directory for `{relative}`: {error}"
                    ));
                }
            };
            let file_name = entry.file_name();
            if file_name.as_os_str() == name.as_os_str() {
                found = Some(entry);
                break;
            }
            if case_variant.is_none()
                && file_name
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&name.to_string_lossy())
            {
                case_variant = Some(file_name.to_string_lossy().into_owned());
            }
        }
        let Some(entry) = found else {
            let message = match case_variant {
                Some(variant) => {
                    format!("missing: {relative} (disk has a differently-cased `{variant}`)")
                }
                None => format!("missing: {relative}"),
            };
            return PathCheck::Missing(message);
        };
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return PathCheck::Missing(format!("missing: {relative}"));
            }
            Err(error) => {
                return PathCheck::Problem(format!(
                    "unreadable metadata for `{relative}`: {error}"
                ));
            }
        };
        if metadata.file_type().is_symlink() {
            return PathCheck::Problem(format!(
                "symlinked path component (refusing to follow): {relative}"
            ));
        }
        if index + 1 == names.len() {
            if metadata.is_file() {
                return PathCheck::File(path);
            }
            return PathCheck::Problem(format!("not a regular file: {relative}"));
        }
        if !metadata.is_dir() {
            return PathCheck::Problem(format!("not a directory component for `{relative}`"));
        }
        current = path;
    }
    PathCheck::Missing(format!("missing: {relative}"))
}

/// Compare an optional `MANIFEST.json` with the catalog and the observed
/// bytes. The manifest is command-owned output, not an authority: every
/// disagreement is a warning; none changes the byte-derived status.
fn manifest_warnings(
    entry: &CatalogEntry,
    target: &Path,
    observed: &BTreeMap<String, (u64, String)>,
) -> Vec<String> {
    let path = target.join(MANIFEST_FILE);
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return vec![format!(
                "manifest_warning: entry directory is a symlink; {MANIFEST_FILE} was not read"
            )];
        }
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => {
            return vec![format!(
                "manifest_warning: entry path is not a directory; {MANIFEST_FILE} was not read"
            )];
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            return vec![format!(
                "manifest_warning: cannot inspect the entry directory: {error}"
            )];
        }
    }
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            return vec![format!(
                "manifest_warning: cannot inspect {MANIFEST_FILE}: {error}"
            )];
        }
    };
    if !metadata.file_type().is_file() {
        return vec![format!(
            "manifest_warning: {MANIFEST_FILE} is not a regular file; it was not read"
        )];
    }
    if metadata.len() > MAX_MANIFEST_BYTES {
        return vec![format!(
            "manifest_warning: {MANIFEST_FILE} is {} bytes, above the {MAX_MANIFEST_BYTES}-byte cap; it was not read",
            metadata.len()
        )];
    }
    let text = match fs::read(&path).and_then(|bytes| {
        String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }) {
        Ok(text) => text,
        Err(error) => {
            return vec![format!(
                "manifest_warning: cannot read {MANIFEST_FILE}: {error}"
            )];
        }
    };
    // Degrade, do not reject: a duplicate-key manifest is a warning exactly
    // like any other parse failure, and never changes the byte-derived status.
    // serde still owns syntax errors and duplicate known fields (their warning
    // text is unchanged); the scan adds the duplicate unknown keys serde skips.
    let duplicate_keys = scan_duplicate_object_keys(text.as_bytes());
    let manifest: DatasetManifest = match serde_json::from_str(&text) {
        Ok(manifest) => manifest,
        Err(error) => {
            return vec![format!(
                "manifest_warning: cannot parse {MANIFEST_FILE}: {error}"
            )];
        }
    };
    if let DuplicateKeyScan::Duplicate(duplicate) = duplicate_keys {
        return vec![format!(
            "manifest_warning: cannot parse {MANIFEST_FILE}: {}: {}",
            duplicate.pointer,
            duplicate_key_message(&duplicate.key)
        )];
    };
    let mut warnings = Vec::new();
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} schema_version is `{}`, expected `{MANIFEST_SCHEMA_VERSION}`",
            manifest.schema_version
        ));
    }
    if manifest.catalog_schema_version != CATALOG_SCHEMA_VERSION {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} catalog_schema_version is `{}`, expected `{CATALOG_SCHEMA_VERSION}`",
            manifest.catalog_schema_version
        ));
    }
    if manifest.id != entry.id {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} id is `{}`, expected `{}`",
            manifest.id, entry.id
        ));
    }
    if manifest.source != entry.source {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} source is `{}`, catalog source is `{}`",
            manifest.source, entry.source
        ));
    }
    if manifest.license != entry.license {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} license is `{}`, catalog license is `{}`",
            manifest.license, entry.license
        ));
    }
    if manifest.revision != entry.revision {
        warnings.push(format!(
            "manifest_warning: {MANIFEST_FILE} revision is `{}`, catalog revision is `{}`",
            manifest.revision, entry.revision
        ));
    }
    let mut listed = BTreeSet::new();
    for file in &manifest.files {
        if !listed.insert(file.path.as_str()) {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} lists `{}` more than once",
                file.path
            ));
            continue;
        }
        let Some(catalog_file) = entry
            .files
            .iter()
            .find(|candidate| candidate.path == file.path)
        else {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} lists `{}`, which is not in the catalog",
                file.path
            ));
            continue;
        };
        if file.bytes != catalog_file.bytes {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} records {} bytes for `{}`, catalog records {}",
                file.bytes, file.path, catalog_file.bytes
            ));
        }
        if file.url != catalog_file.url {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} records url {} for `{}`, catalog records {}",
                file.url, file.path, catalog_file.url
            ));
        }
        if !file.sha256.is_empty()
            && !catalog_file.sha256.is_empty()
            && !file.sha256.eq_ignore_ascii_case(&catalog_file.sha256)
        {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} records SHA-256 {} for `{}`, catalog records {}",
                file.sha256, file.path, catalog_file.sha256
            ));
        }
        if let Some((bytes, sha256)) = observed.get(&file.path) {
            if file.bytes != *bytes {
                warnings.push(format!(
                    "manifest_warning: {MANIFEST_FILE} records {} bytes for `{}`, the local file has {bytes}",
                    file.bytes, file.path
                ));
            }
            if !file.sha256.eq_ignore_ascii_case(sha256) {
                warnings.push(format!(
                    "manifest_warning: {MANIFEST_FILE} records SHA-256 {} for `{}`, the local file has {sha256}",
                    file.sha256, file.path
                ));
            }
        }
    }
    for catalog_file in &entry.files {
        if !listed.contains(catalog_file.path.as_str()) {
            warnings.push(format!(
                "manifest_warning: {MANIFEST_FILE} does not list `{}`",
                catalog_file.path
            ));
        }
    }
    warnings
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

/// Shared directory-level preflight for fetch commands: reject a target that
/// resolves inside a repository, a dangling symlink in its parent chain, and
/// an existing non-directory. A missing directory is allowed (it is created).
fn preflight_target_directory(dataset_dir: &Path) -> Result<(), FetchError> {
    reject_repo_target(dataset_dir)?;
    reject_dangling_symlink_ancestors(dataset_dir)?;
    check_directory_type(dataset_dir)?;
    Ok(())
}

fn preflight_verify_directory(dataset_dir: &Path) -> Result<(), VerifyError> {
    if dataset_dir.as_os_str().is_empty() {
        return Err(VerifyError::Missing(dataset_dir.to_path_buf()));
    }
    let resolved =
        crate::repo_guard::resolve_with_missing(dataset_dir).map_err(|source| VerifyError::Io {
            path: dataset_dir.to_path_buf(),
            source,
        })?;
    if let Some(repo_root) = crate::repo_guard::containing_repository(&resolved) {
        return Err(VerifyError::TargetInsideRepository {
            target: resolved,
            repo_root,
        });
    }
    match fs::metadata(dataset_dir) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(VerifyError::NotDirectory(dataset_dir.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(VerifyError::Missing(dataset_dir.to_path_buf()))
        }
        Err(source) => Err(VerifyError::Io {
            path: dataset_dir.to_path_buf(),
            source,
        }),
    }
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
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(FetchError::ManifestDestinationNotFile(path.to_path_buf())),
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
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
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

    #[test]
    fn catalog_rejects_case_insensitive_duplicate_paths() {
        let files = serde_json::json!([
            {
                "url": "https://example.invalid/a",
                "path": "data/file.json",
                "sha256": "0".repeat(64),
                "bytes": 1
            },
            {
                "url": "https://example.invalid/b",
                "path": "DATA/FILE.JSON",
                "sha256": "0".repeat(64),
                "bytes": 1
            }
        ]);
        let mut ambiguous = entry("direct", files);
        ambiguous["size_bytes"] = serde_json::json!(2);
        let parsed = Catalog::from_json_str(&catalog_json(ambiguous));
        assert!(
            matches!(parsed, Err(CatalogError::DuplicatePath { .. })),
            "paths must be deduplicated case-insensitively, got {}",
            parsed
                .map(|_| "ok".to_string())
                .unwrap_or_else(|error| error.to_string())
        );
    }

    #[test]
    fn catalog_normalizes_uppercase_sha256() {
        let files = serde_json::json!([{
            "url": "https://example.invalid/data.json",
            "path": "data/file.json",
            "sha256": "A".repeat(64),
            "bytes": 1
        }]);
        let parsed = Catalog::from_json_str(&catalog_json(entry("direct", files)))
            .expect("an uppercase pin is normalized before validation");
        assert_eq!(parsed.entries[0].files[0].sha256, "a".repeat(64));
    }

    #[test]
    fn entry_files_at_final_paths_reports_partial_state() {
        use tempfile::TempDir;

        let one = b"one\n";
        let two = b"two\n";
        let one_sha256 = hex_digest(&Sha256::digest(one));
        let two_sha256 = hex_digest(&Sha256::digest(two));
        let files = serde_json::json!([
            {
                "url": "https://example.invalid/one",
                "path": "a/one.json",
                "sha256": one_sha256,
                "bytes": one.len()
            },
            {
                "url": "https://example.invalid/two",
                "path": "b/two.json",
                "sha256": two_sha256,
                "bytes": two.len()
            }
        ]);
        let mut with_two = entry("direct", files);
        with_two["size_bytes"] = serde_json::json!(one.len() + two.len());
        let catalog = Catalog::from_json_str(&catalog_json(with_two)).expect("catalog");
        let entry = &catalog.entries[0];
        let temp = TempDir::new().expect("tempdir");
        let root = temp.path();
        let target = root.join("synthetic");

        fs::create_dir_all(target.join("a")).expect("create a");
        fs::create_dir_all(target.join("b")).expect("create b");
        fs::write(target.join("a/one.json"), one).expect("write one");
        assert_eq!(
            entry_files_at_final_paths(entry, root),
            (1, one.len() as u64),
            "only the matching file is reported"
        );
        fs::write(target.join("b/two.json"), b"wrong").expect("write wrong two");
        assert_eq!(
            entry_files_at_final_paths(entry, root),
            (1, one.len() as u64),
            "a size mismatch is not counted"
        );
        fs::write(target.join("b/two.json"), two).expect("write two");
        assert_eq!(
            entry_files_at_final_paths(entry, root),
            (2, (one.len() + two.len()) as u64),
            "both matching files are counted"
        );
    }
}
