//! Atomic JSON output for `--out`.
//!
//! A report is written to a temporary file in the target directory, fsynced,
//! and renamed over the target, so the target is never half-written. A write
//! that returns an error removes the temporary file (best effort); a process
//! killed between temp-file creation and rename can still leave a hidden
//! `.{name}.*.tmp` behind. The parent directory must already exist: `--out`
//! never creates directories, and a missing or non-directory parent is a typed
//! error. Replacing an existing file preserves its permissions.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Typed `--out` failures. A missing parent is reported before anything is
/// written; a directory target is rejected instead of being replaced.
#[derive(Debug)]
pub enum ReportIoError {
    ParentMissing(PathBuf),
    ParentNotDirectory(PathBuf),
    NotAFile(PathBuf),
    Serialize(serde_json::Error),
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for ReportIoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ParentMissing(path) => write!(
                formatter,
                "output directory does not exist: {} (--out does not create directories)",
                path.display()
            ),
            Self::ParentNotDirectory(path) => write!(
                formatter,
                "output parent is not a directory: {}",
                path.display()
            ),
            Self::NotAFile(path) => write!(
                formatter,
                "output path is a directory, expected a file: {}",
                path.display()
            ),
            Self::Serialize(error) => write!(formatter, "serialize report: {error}"),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for ReportIoError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Serialize(error) => Some(error),
            Self::Io { source, .. } => Some(source),
            Self::ParentMissing(_) | Self::ParentNotDirectory(_) | Self::NotAFile(_) => None,
        }
    }
}

/// Serialize `value` as pretty JSON followed by a newline, and write it
/// atomically to `path`. The trailing newline matches `--json` stdout, so the
/// two outputs are byte-identical.
pub fn write_json_atomic<T>(path: &Path, value: &T) -> Result<(), ReportIoError>
where
    T: Serialize + ?Sized,
{
    let mut bytes = serde_json::to_vec_pretty(value).map_err(ReportIoError::Serialize)?;
    bytes.push(b'\n');
    write_bytes_atomic(path, &bytes)
}

/// Write `bytes` to `path` through a same-directory temporary file, fsync the
/// file, then rename it over the target. The parent directory must exist.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), ReportIoError> {
    prepare_bytes_atomic(path, bytes)?.commit()
}

/// A fully written and fsynced temporary file waiting for its rename. Callers
/// that publish several files can stage every temporary first, then commit
/// them, so a staging failure happens before any target is replaced.
pub(crate) struct PreparedBytes {
    temporary: Option<PathBuf>,
    target: PathBuf,
    parent: PathBuf,
}

impl PreparedBytes {
    /// Final destination this temporary file will replace.
    pub(crate) fn target(&self) -> &Path {
        &self.target
    }

    /// Rename the prepared temporary file over its target and fsync the parent
    /// directory. A failed rename removes the temporary file.
    pub(crate) fn commit(mut self) -> Result<(), ReportIoError> {
        let Some(temporary) = self.temporary.take() else {
            return Ok(());
        };
        match fs::rename(&temporary, &self.target) {
            Ok(()) => {
                sync_directory(&self.parent);
                Ok(())
            }
            Err(source) => {
                let _ = fs::remove_file(&temporary);
                Err(ReportIoError::Io {
                    path: self.target.clone(),
                    source,
                })
            }
        }
    }
}

impl Drop for PreparedBytes {
    fn drop(&mut self) {
        let Some(temporary) = &self.temporary else {
            return;
        };
        if let Err(error) = fs::remove_file(temporary)
            && error.kind() != io::ErrorKind::NotFound
        {
            eprintln!(
                "warning: failed to remove temporary file {}: {error}",
                temporary.display()
            );
        }
    }
}

/// Validate the destination and write `bytes` to a unique same-directory
/// temporary file. The target itself is untouched until [`PreparedBytes::commit`].
pub(crate) fn prepare_bytes_atomic(
    path: &Path,
    bytes: &[u8],
) -> Result<PreparedBytes, ReportIoError> {
    if path.as_os_str().is_empty() {
        return Err(ReportIoError::NotAFile(path.to_path_buf()));
    }

    // Check the parent first: when a path component is a regular file, the
    // target lookup fails with ENOTDIR, which would otherwise mask the more
    // specific ParentNotDirectory diagnosis.
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    match fs::metadata(parent) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(ReportIoError::ParentNotDirectory(parent.to_path_buf())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(ReportIoError::ParentMissing(parent.to_path_buf()));
        }
        Err(source) => {
            return Err(ReportIoError::Io {
                path: parent.to_path_buf(),
                source,
            });
        }
    }

    let existing_permissions = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            return Err(ReportIoError::NotAFile(path.to_path_buf()));
        }
        Ok(metadata) if metadata.file_type().is_file() => Some(metadata.permissions()),
        Ok(_) => None,
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(source) => {
            return Err(ReportIoError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "report".to_string());
    let mut last_collision = None;
    for _ in 0..16 {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let temporary = parent.join(format!(
            ".{file_name}.{}.{seq}.{nanos}.tmp",
            std::process::id()
        ));
        let file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                last_collision = Some(error);
                continue;
            }
            Err(source) => {
                return Err(ReportIoError::Io {
                    path: temporary,
                    source,
                });
            }
        };
        return match write_sync(file, existing_permissions, bytes) {
            Ok(()) => Ok(PreparedBytes {
                temporary: Some(temporary),
                target: path.to_path_buf(),
                parent: parent.to_path_buf(),
            }),
            Err(source) => {
                if let Err(cleanup_error) = fs::remove_file(&temporary) {
                    eprintln!(
                        "warning: failed to remove temporary file {}: {cleanup_error}",
                        temporary.display()
                    );
                }
                Err(ReportIoError::Io {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
    }

    Err(ReportIoError::Io {
        path: path.to_path_buf(),
        source: last_collision.unwrap_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not create a unique temporary file",
            )
        }),
    })
}

fn write_sync(
    mut file: File,
    permissions: Option<fs::Permissions>,
    bytes: &[u8],
) -> io::Result<()> {
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    Ok(())
}

/// Best-effort directory fsync so the rename is durable. Platforms that do not
/// support opening a directory simply skip it.
pub(crate) fn sync_directory(path: &Path) {
    if let Ok(directory) = File::open(path) {
        let _ = directory.sync_all();
    }
}
