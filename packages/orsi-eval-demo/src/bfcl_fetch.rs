//! Pinned BFCL v3 simple data fetcher.
//!
//! Fetches `BFCL_v3_simple.json` and `possible_answer/BFCL_v3_simple.json`
//! from a fixed Hugging Face revision (or copies them from a local directory in
//! tests), verifies each file against a pinned SHA-256, and writes
//! `SHA256SUMS` and `REVISION` sidecars so `--tool-suite` can reproduce the
//! same dataset identity.
//!
//! The target directory must resolve outside every repository checkout: the
//! build checkout and any checkout discovered by walking the target's
//! ancestors for `.git` or a workspace `Cargo.toml`. A target that resolves
//! inside one of them (including through `..` or a symlink) is a typed error
//! and no file is created. `possible_answer` must be a real directory: an
//! existing symlink, or one that resolves outside the target, is rejected
//! before any download. The two sidecar destinations are preflighted as
//! non-directories, and both sidecars are fully staged in unique temporary
//! files before the data files are renamed, so a staging error cannot leave
//! new data without sidecars.
//!
//! Files are fetched to unique same-directory `.part` files first (pid,
//! counter and nanosecond suffix, so concurrent fetches do not share a
//! temporary path and pre-existing `.part` files are not deleted); a hash
//! mismatch removes only this invocation's temporary files. After each rename
//! the published destination is read back and re-hashed; a mismatch removes
//! that destination and is a typed error. An existing target file whose bytes
//! do not match the pin is refused unless the caller passes `force`; a forced
//! fetch still writes only the two dataset files and the two sidecars and
//! never deletes other files. Sidecars are command-owned and are rewritten on
//! every successful fetch; `force` only decides whether the two data files may
//! be replaced.
//!
//! Publication is not directory-level atomic. A crash between the data renames
//! can leave one new and one old data file; a crash after the data renames but
//! before the sidecar commits can leave new data without matching sidecars. A
//! rerun repairs both. Local same-UID processes can still race the hashing and
//! rename window; the report is not an integrity boundary against such a
//! writer.
//!
//! Hugging Face downloads use `curl -q --fail --location --silent
//! --show-error --proto =https --proto-redir =https --max-redirs 5
//! --max-time 300 --max-filesize 10485760`, and hashes are computed by
//! streaming from disk rather than loading the response into memory. The
//! SHA-256 pin, not the host, is the content integrity boundary.
//!
//! The data is third-party: the Hugging Face dataset card says
//! `license=apache-2.0`, but redistribution still needs legal confirmation.
//! Fetching and hash-pinning is a local acquisition step, not an attestation.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};

pub use crate::bfcl_pins::{
    ANSWERS_FILE, FILES, HF_DATASET_URL, PINNED_POSSIBLE_ANSWER_SHA256, PINNED_QUESTIONS_SHA256,
    PINNED_REVISION, QUESTIONS_FILE, REVISION_FILE, SHA256SUMS_FILE,
};

/// Report schema for a completed fetch.
pub const SCHEMA_VERSION: &str = "res0-bfcl-fetch-2";

/// License wording recorded in the machine-readable report.
pub const LICENSE_NOTE: &str =
    "apache-2.0 (Hugging Face dataset card; redistribution requires legal confirmation)";

/// The fetch is a local acquisition record, not a provenance attestation.
pub const ATTESTATION: &str = "local_acquisition_not_attestation";

/// Pinned dataset identity. Tests inject synthetic pins; production uses
/// [`Pins::pinned`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pins {
    pub revision: String,
    pub questions_sha256: String,
    pub possible_answer_sha256: String,
}

impl Pins {
    pub fn pinned() -> Self {
        Self {
            revision: PINNED_REVISION.to_string(),
            questions_sha256: PINNED_QUESTIONS_SHA256.to_string(),
            possible_answer_sha256: PINNED_POSSIBLE_ANSWER_SHA256.to_string(),
        }
    }

    pub fn sha256_for(&self, name: &str) -> Option<&str> {
        match name {
            QUESTIONS_FILE => Some(&self.questions_sha256),
            ANSWERS_FILE => Some(&self.possible_answer_sha256),
            _ => None,
        }
    }
}

impl Default for Pins {
    fn default() -> Self {
        Self::pinned()
    }
}

/// Where the two dataset files come from. `Local` exists so tests can exercise
/// the fetch path without network access; the CLI always uses `HuggingFace`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchSource {
    HuggingFace,
    Local(PathBuf),
}

impl FetchSource {
    fn label(&self, pins: &Pins) -> String {
        match self {
            Self::HuggingFace => format!("{HF_DATASET_URL}/resolve/{}", pins.revision),
            Self::Local(root) => root.display().to_string(),
        }
    }

    fn url(&self, pins: &Pins, name: &str) -> String {
        format!("{HF_DATASET_URL}/resolve/{}/{}", pins.revision, name)
    }
}

/// One fetched file as recorded in the report.
#[derive(Debug, Clone, Serialize)]
pub struct FetchedFile {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

/// `res0-bfcl-fetch-2` report. It describes what was written, not who fetched
/// it; it is not an attestation. The license and caveat fields travel with the
/// machine-readable report so an archived copy keeps the third-party-data
/// boundary.
#[derive(Debug, Clone, Serialize)]
pub struct FetchReport {
    pub schema_version: String,
    pub source: String,
    pub target: String,
    pub revision: String,
    pub files: Vec<FetchedFile>,
    pub sha256sums_written: bool,
    pub revision_written: bool,
    pub forced: bool,
    pub license: String,
    pub attestation: String,
    pub caveats: Vec<String>,
}

/// Typed fetch failures. None of these may panic or produce a report.
#[derive(Debug)]
pub enum FetchError {
    TargetInsideRepository {
        target: PathBuf,
        repo_root: PathBuf,
    },
    TargetNotDirectory(PathBuf),
    PossibleAnswerSymlink(PathBuf),
    PossibleAnswerNotDirectory(PathBuf),
    PossibleAnswerEscapes {
        path: PathBuf,
        target: PathBuf,
    },
    SourceNotDirectory(PathBuf),
    SourceFileMissing(PathBuf),
    SourceFileNotFile(PathBuf),
    DestinationNotFile(PathBuf),
    ExistingFileDiffers {
        path: PathBuf,
    },
    CreateDirectory {
        path: PathBuf,
        source: io::Error,
    },
    InvalidRevision(String),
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
        file: String,
        expected: String,
        actual: String,
    },
    PublishedHashMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    Io {
        path: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for FetchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetInsideRepository { target, repo_root } => write!(
                formatter,
                "BFCL fetch path resolves inside the repository ({} is under {}); keep fetched data outside the repo",
                target.display(),
                repo_root.display()
            ),
            Self::TargetNotDirectory(path) => write!(
                formatter,
                "BFCL fetch target exists but is not a directory: {}",
                path.display()
            ),
            Self::PossibleAnswerSymlink(path) => write!(
                formatter,
                "BFCL fetch refuses `possible_answer` because it is a symlink ({}); remove the link or choose another target",
                path.display()
            ),
            Self::PossibleAnswerNotDirectory(path) => write!(
                formatter,
                "BFCL fetch `possible_answer` exists but is not a directory: {}",
                path.display()
            ),
            Self::PossibleAnswerEscapes { path, target } => write!(
                formatter,
                "BFCL fetch `possible_answer` resolves outside the target directory ({} is not under {})",
                path.display(),
                target.display()
            ),
            Self::SourceNotDirectory(path) => write!(
                formatter,
                "BFCL fetch source is not a directory: {}",
                path.display()
            ),
            Self::SourceFileMissing(path) => write!(
                formatter,
                "BFCL fetch source file does not exist: {}",
                path.display()
            ),
            Self::SourceFileNotFile(path) => write!(
                formatter,
                "BFCL fetch source path is not a file: {}",
                path.display()
            ),
            Self::DestinationNotFile(path) => write!(
                formatter,
                "BFCL fetch destination exists but is not a file: {}",
                path.display()
            ),
            Self::ExistingFileDiffers { path } => write!(
                formatter,
                "refusing to overwrite {}: existing bytes do not match the pinned SHA-256 (pass --force to replace the dataset files)",
                path.display()
            ),
            Self::CreateDirectory { path, source } => {
                write!(
                    formatter,
                    "failed to create directory {}: {source}",
                    path.display()
                )
            }
            Self::InvalidRevision(revision) => write!(
                formatter,
                "BFCL fetch revision `{revision}` is not a 40-character hexadecimal Hugging Face revision"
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
                file,
                expected,
                actual,
            } => write!(
                formatter,
                "SHA-256 mismatch for `{file}`: expected {expected}, computed {actual}; temporary file removed"
            ),
            Self::PublishedHashMismatch {
                file,
                expected,
                actual,
            } => write!(
                formatter,
                "SHA-256 mismatch for `{file}` after publishing: expected {expected}, computed {actual}; published file removed"
            ),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for FetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CreateDirectory { source, .. } | Self::Io { source, .. } => Some(source),
            Self::CurlSpawn { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Fetch both pinned files into `target` using the documented pins.
pub fn fetch_bfcl(target: &Path, source: FetchSource) -> Result<FetchReport, FetchError> {
    fetch_bfcl_with_pins(target, source, &Pins::pinned(), false)
}

/// Fetch with explicit pins and overwrite policy. Tests use synthetic pins and
/// a `Local` source; the CLI calls this with `Pins::pinned()` and the user's
/// `--force` choice.
pub fn fetch_bfcl_with_pins(
    target: &Path,
    source: FetchSource,
    pins: &Pins,
    force: bool,
) -> Result<FetchReport, FetchError> {
    reject_repo_target(target)?;
    check_target_type(target)?;
    if matches!(source, FetchSource::HuggingFace) {
        validate_hugging_face_revision(&pins.revision)?;
    }
    if let FetchSource::Local(root) = &source {
        validate_local_source(root)?;
    }
    check_possible_answer_path(target)?;
    check_sidecar_destinations(target)?;
    let forced = check_existing_files(target, pins, force)?;

    create_directory(target)?;
    reject_repo_target(target)?;
    check_possible_answer_path(target)?;
    create_directory(&target.join("possible_answer"))?;
    verify_possible_answer_directory(target)?;
    check_sidecar_destinations(target)?;

    let mut parts = PartGuard::default();
    let mut staged: Vec<StagedFile> = Vec::with_capacity(FILES.len());
    for name in FILES {
        let destination = target.join(name);
        let part = fresh_part_path(&destination)?;
        parts.track(part.clone());
        fetch_one(&source, pins, name, &part)?;
        let (actual, bytes) = hash_file(&part)?;
        let expected = pins
            .sha256_for(name)
            .expect("FILES contains only pinned files");
        if actual != expected {
            return Err(FetchError::HashMismatch {
                file: name.to_string(),
                expected: expected.to_string(),
                actual,
            });
        }
        staged.push(StagedFile {
            name: name.to_string(),
            part,
            bytes,
            sha256: actual,
        });
    }

    let questions = &staged[0];
    let answers = &staged[1];
    let sums = format!(
        "{}  {}\n{}  {}\n",
        questions.sha256, QUESTIONS_FILE, answers.sha256, ANSWERS_FILE
    );
    let revision_text = format!("{}\n", pins.revision);
    let mut sidecars = PreparedSidecars::default();
    sidecars.stage(&target.join(SHA256SUMS_FILE), sums.as_bytes())?;
    sidecars.stage(&target.join(REVISION_FILE), revision_text.as_bytes())?;

    for staged_file in &staged {
        let destination = target.join(&staged_file.name);
        fs::rename(&staged_file.part, &destination).map_err(|source| FetchError::Io {
            path: destination.clone(),
            source,
        })?;
        sync_file_best_effort(&destination);
        if staged_file.name == ANSWERS_FILE {
            sync_directory_best_effort(&target.join("possible_answer"));
        }
        let expected = pins
            .sha256_for(&staged_file.name)
            .expect("staged files are pinned files");
        let (actual, _) = hash_file(&destination)?;
        if actual != expected {
            let _ = fs::remove_file(&destination);
            return Err(FetchError::PublishedHashMismatch {
                file: staged_file.name.clone(),
                expected: expected.to_string(),
                actual,
            });
        }
    }

    sidecars.commit()?;
    sync_directory_best_effort(target);

    Ok(FetchReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source: source.label(pins),
        target: target.display().to_string(),
        revision: pins.revision.clone(),
        files: staged
            .into_iter()
            .map(|file| FetchedFile {
                name: file.name,
                bytes: file.bytes,
                sha256: file.sha256,
            })
            .collect(),
        sha256sums_written: true,
        revision_written: true,
        forced,
        license: LICENSE_NOTE.to_string(),
        attestation: ATTESTATION.to_string(),
        caveats: report_caveats(),
    })
}

fn report_caveats() -> Vec<String> {
    vec![
        "third-party BFCL data: the Hugging Face dataset card says license=apache-2.0, but redistribution still requires legal confirmation".to_string(),
        "the SHA-256 pins are a local hash check, not a provenance attestation and not a license conclusion".to_string(),
        "publication is not directory-level atomic: a crash between data renames or before sidecar commits can leave a partial dataset; a rerun repairs it".to_string(),
        "the command does not delete pre-existing .part files or unrelated files; each invocation uses a unique temporary name".to_string(),
    ]
}

struct StagedFile {
    name: String,
    part: PathBuf,
    bytes: u64,
    sha256: String,
}

/// Reject a target that resolves inside any repository checkout. The target
/// may not exist yet, so resolve the longest existing ancestor and re-append
/// the rest; this also catches `..` traversal and symlinked parents. The roots
/// come from the target's ancestors plus the build checkout, so a moved
/// binary still protects the checkout it is actually writing into.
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

fn check_target_type(target: &Path) -> Result<(), FetchError> {
    match fs::metadata(target) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(FetchError::TargetNotDirectory(target.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(FetchError::Io {
            path: target.to_path_buf(),
            source,
        }),
    }
}

fn validate_hugging_face_revision(revision: &str) -> Result<(), FetchError> {
    if crate::bfcl_pins::is_pinned_revision(revision) {
        Ok(())
    } else {
        Err(FetchError::InvalidRevision(revision.to_string()))
    }
}

fn validate_local_source(root: &Path) -> Result<(), FetchError> {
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
    for name in FILES {
        let path = root.join(name);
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

/// `possible_answer` must be absent or a real directory. Rejecting every
/// symlink (even one that resolves outside the repository) keeps the write
/// path from silently escaping the target.
fn check_possible_answer_path(target: &Path) -> Result<(), FetchError> {
    let possible = target.join("possible_answer");
    match fs::symlink_metadata(&possible) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(FetchError::PossibleAnswerSymlink(possible))
        }
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(FetchError::PossibleAnswerNotDirectory(possible)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(FetchError::Io {
            path: possible,
            source,
        }),
    }
}

/// After the directory exists, resolve both paths and require the answers
/// directory to stay under the target and outside every repository. This
/// catches a symlink swapped in after the earlier type check.
fn verify_possible_answer_directory(target: &Path) -> Result<(), FetchError> {
    let possible = target.join("possible_answer");
    let metadata = fs::symlink_metadata(&possible).map_err(|source| FetchError::Io {
        path: possible.clone(),
        source,
    })?;
    if metadata.file_type().is_symlink() {
        return Err(FetchError::PossibleAnswerSymlink(possible));
    }
    let resolved_target = fs::canonicalize(target).map_err(|source| FetchError::Io {
        path: target.to_path_buf(),
        source,
    })?;
    let resolved_possible = fs::canonicalize(&possible).map_err(|source| FetchError::Io {
        path: possible.clone(),
        source,
    })?;
    if !resolved_possible.starts_with(&resolved_target) {
        return Err(FetchError::PossibleAnswerEscapes {
            path: resolved_possible,
            target: resolved_target,
        });
    }
    if let Some(repo_root) = crate::repo_guard::containing_repository(&resolved_possible) {
        return Err(FetchError::TargetInsideRepository {
            target: resolved_possible,
            repo_root,
        });
    }
    Ok(())
}

/// Sidecars are command-owned outputs but must still be regular-file
/// destinations: a pre-created directory would otherwise fail only after the
/// data files were already published.
fn check_sidecar_destinations(target: &Path) -> Result<(), FetchError> {
    for name in [SHA256SUMS_FILE, REVISION_FILE] {
        let path = target.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {
                return Err(FetchError::DestinationNotFile(path));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(FetchError::Io { path, source }),
        }
    }
    Ok(())
}

/// Refuse to overwrite an existing file whose bytes do not match the pin.
/// Returns whether `force` was needed (and used) for any destination.
fn check_existing_files(target: &Path, pins: &Pins, force: bool) -> Result<bool, FetchError> {
    let mut forced = false;
    for name in FILES {
        let destination = target.join(name);
        match fs::metadata(&destination) {
            Ok(metadata) if metadata.is_file() => {
                let (actual, _) = hash_file(&destination)?;
                let expected = pins
                    .sha256_for(name)
                    .expect("FILES contains only pinned files");
                if actual != expected {
                    if !force {
                        return Err(FetchError::ExistingFileDiffers { path: destination });
                    }
                    forced = true;
                }
            }
            Ok(_) => return Err(FetchError::DestinationNotFile(destination)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(FetchError::Io {
                    path: destination,
                    source,
                });
            }
        }
    }
    Ok(forced)
}

fn create_directory(path: &Path) -> Result<(), FetchError> {
    fs::create_dir_all(path).map_err(|source| FetchError::CreateDirectory {
        path: path.to_path_buf(),
        source,
    })
}

static PART_SEQ: AtomicU64 = AtomicU64::new(0);

/// Unique same-directory temporary file for a final destination. The pid,
/// process-local counter and nanosecond clock make concurrent invocations and
/// stale files from a killed run distinct.
fn fresh_part_path(destination: &Path) -> Result<PathBuf, FetchError> {
    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bfcl".to_string());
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

fn fetch_one(source: &FetchSource, pins: &Pins, name: &str, part: &Path) -> Result<(), FetchError> {
    match source {
        FetchSource::Local(root) => {
            let from = root.join(name);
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
            let url = source.url(pins, name);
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
                    "10485760",
                    "--output",
                ])
                .arg(part)
                .arg(&url)
                .output()
                .map_err(|source| FetchError::CurlSpawn {
                    url: url.clone(),
                    source,
                })?;
            if !output.status.success() {
                return Err(FetchError::CurlFailed {
                    url,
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

/// Sidecars fully written to unique temporary files before any data file is
/// renamed. Dropping the collection removes every staged temporary.
#[derive(Default)]
struct PreparedSidecars {
    files: Vec<crate::report_io::PreparedBytes>,
}

impl PreparedSidecars {
    fn stage(&mut self, path: &Path, bytes: &[u8]) -> Result<(), FetchError> {
        let prepared = crate::report_io::prepare_bytes_atomic(path, bytes).map_err(|error| {
            FetchError::Io {
                path: path.to_path_buf(),
                source: io::Error::other(error.to_string()),
            }
        })?;
        self.files.push(prepared);
        Ok(())
    }

    fn commit(mut self) -> Result<(), FetchError> {
        for prepared in std::mem::take(&mut self.files) {
            let path = prepared.target().to_path_buf();
            prepared.commit().map_err(|error| FetchError::Io {
                path,
                source: io::Error::other(error.to_string()),
            })?;
        }
        Ok(())
    }
}

/// Removes every `.part` file it tracks when dropped, so an early return after
/// a partial fetch leaves no temporary files behind.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_resolve_only_the_two_dataset_files() {
        let pins = Pins::pinned();
        assert_eq!(
            pins.sha256_for(QUESTIONS_FILE),
            Some(PINNED_QUESTIONS_SHA256)
        );
        assert_eq!(
            pins.sha256_for(ANSWERS_FILE),
            Some(PINNED_POSSIBLE_ANSWER_SHA256)
        );
        assert_eq!(pins.sha256_for("other.json"), None);
    }
}
