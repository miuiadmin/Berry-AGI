//! Content-addressed storage. Paths are sharded by digest prefix; writes are
//! temp-file + fsync + rename and reads verify the digest.
//!
//! The store root and each shard are re-checked with `symlink_metadata` on
//! entry and again immediately before every operation that creates a temp
//! file, renames it into place, or reads an object. A symlinked root or shard
//! is reported as `CorruptContent`, so a statically swapped directory cannot
//! redirect reads or writes outside the store root.
//!
//! # Trust boundary
//!
//! Re-checking narrows but cannot close the window: `std::fs` works on paths,
//! so a process that can concurrently write the CAS root can still replace a
//! component between the check and the syscall (TOCTOU). The CAS root must
//! live in a directory writable only by the ORSI process and trusted
//! operators; do not point a store at a directory shared with untrusted
//! writers. The `symlink_*` tests in this module and in `tests/cas.rs` pin the
//! static-symlink guarantees, not a defence against a concurrent attacker.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::canonical::sha256_hex;
use crate::error::{OrsiError, Result};

pub struct ContentStore {
    root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CasEntry {
    pub digest: String,
    pub size: u64,
}

impl ContentStore {
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        match fs::symlink_metadata(&root) {
            Ok(_) => ensure_safe_dir(&root, "root")?,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(OrsiError::Io(error)),
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn put(&self, bytes: &[u8]) -> Result<String> {
        self.ensure_root(true)?;
        let digest = sha256_hex(bytes);
        let (shard, path) = self.paths_for(&digest)?;
        self.ensure_shard(&shard)?;

        match fs::symlink_metadata(&path) {
            Ok(_) => {
                // Re-check before touching an object that already exists: the
                // shard may have been swapped for a symlink since entry.
                self.ensure_shard(&shard)?;
                self.verify_object(&shard, &path, &digest, Some(bytes.len() as u64))?;
                return Ok(digest);
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(OrsiError::Io(error)),
        }

        let tmp_path = shard.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
        // Re-validate the shard immediately before creating the temp file so
        // a shard swapped for a symlink since entry cannot redirect the write
        // outside the CAS root. A concurrent swap between this check and
        // `open` remains possible; see the module trust-boundary note.
        self.ensure_shard(&shard)?;
        let written = (|| -> Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        })();
        if let Err(error) = written {
            let _ = fs::remove_file(&tmp_path);
            return Err(error);
        }

        // Re-validate again immediately before the rename that publishes the
        // object, for the same reason.
        self.ensure_shard(&shard)?;
        match fs::rename(&tmp_path, &path) {
            Ok(()) => {
                sync_dir(&shard)?;
                Ok(digest)
            }
            Err(rename_error) => {
                let _ = fs::remove_file(&tmp_path);
                self.ensure_shard(&shard)?;
                if fs::symlink_metadata(&path).is_ok() {
                    self.verify_object(&shard, &path, &digest, Some(bytes.len() as u64))?;
                    sync_dir(&shard)?;
                    Ok(digest)
                } else {
                    Err(OrsiError::Io(rename_error))
                }
            }
        }
    }

    pub fn get(&self, digest: &str) -> Result<Vec<u8>> {
        validate_digest(digest)?;
        self.ensure_root(false)?;
        let (shard, path) = self.paths_for(digest)?;
        // `check_shard` does not create the shard: a missing shard is a
        // missing object, and reads must not mutate the store.
        self.check_shard(&shard)?;
        self.read_verified(&shard, &path, digest, None)
    }

    pub fn verify(&self, digest: &str) -> Result<()> {
        self.get(digest).map(|_| ())
    }

    pub fn scan(&self) -> Result<Vec<CasEntry>> {
        self.ensure_root(false)?;
        let mut entries = Vec::new();
        for shard in fs::read_dir(&self.root)? {
            let shard = shard?;
            let shard_path = shard.path();
            let shard_metadata = fs::symlink_metadata(&shard_path)?;
            if shard_metadata.file_type().is_symlink() {
                return Err(OrsiError::CorruptContent(format!(
                    "cas shard is a symlink: {}",
                    shard_path.display()
                )));
            }
            if !shard_metadata.is_dir() {
                continue;
            }
            let shard_name = shard.file_name().to_string_lossy().into_owned();
            if !is_shard_name(&shard_name) {
                continue;
            }
            for file in fs::read_dir(&shard_path)? {
                let file = file?;
                let file_path = file.path();
                let name = file.file_name().to_string_lossy().into_owned();
                if name.starts_with(".tmp-") {
                    continue;
                }
                // Filesystem and editor noise such as `.DS_Store` is not a
                // CAS object; doctor must skip it rather than report the
                // whole store as corrupt.
                if validate_digest(&name).is_err() {
                    continue;
                }
                if name.get(..2) != Some(shard_name.as_str()) {
                    return Err(OrsiError::CorruptContent(format!(
                        "cas object in the wrong shard: {}",
                        file_path.display()
                    )));
                }
                let metadata = fs::symlink_metadata(&file_path)?;
                if metadata.file_type().is_symlink() {
                    return Err(OrsiError::CorruptContent(format!(
                        "cas object is a symlink: {}",
                        file_path.display()
                    )));
                }
                if !metadata.is_file() {
                    return Err(OrsiError::CorruptContent(format!(
                        "cas object is not a regular file: {}",
                        file_path.display()
                    )));
                }
                entries.push(CasEntry {
                    digest: name,
                    size: metadata.len(),
                });
            }
        }
        entries.sort_by(|left, right| left.digest.cmp(&right.digest));
        Ok(entries)
    }

    /// Remove `.tmp-*` leftovers older than `older_than` from every shard.
    ///
    /// Temp files are normally removed by `put` itself; this exists for
    /// crashes or power loss that leave them behind. It returns the number of
    /// files removed and is a no-op when the store root does not exist.
    pub fn cleanup_stale_tmp(&self, older_than: Duration) -> Result<usize> {
        match fs::symlink_metadata(&self.root) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(OrsiError::Io(error)),
        }
        self.ensure_root(false)?;
        let now = SystemTime::now();
        let mut removed = 0usize;
        for shard in fs::read_dir(&self.root)? {
            let shard = shard?;
            let shard_path = shard.path();
            let metadata = fs::symlink_metadata(&shard_path)?;
            if metadata.file_type().is_symlink() {
                return Err(OrsiError::CorruptContent(format!(
                    "cas shard is a symlink: {}",
                    shard_path.display()
                )));
            }
            if !metadata.is_dir() {
                continue;
            }
            for file in fs::read_dir(&shard_path)? {
                let file = file?;
                let file_name = file.file_name();
                let Some(file_name) = file_name.to_str() else {
                    continue;
                };
                if !file_name.starts_with(".tmp-") {
                    continue;
                }
                let path = file.path();
                let metadata = fs::symlink_metadata(&path)?;
                let Ok(modified) = metadata.modified() else {
                    continue;
                };
                let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
                if age < older_than {
                    continue;
                }
                match fs::remove_file(&path) {
                    Ok(()) => removed += 1,
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(OrsiError::Io(error)),
                }
            }
        }
        Ok(removed)
    }

    fn paths_for(&self, digest: &str) -> Result<(PathBuf, PathBuf)> {
        let shard_name = digest
            .get(..2)
            .ok_or_else(|| OrsiError::InvalidId(format!("cas digest too short: {digest}")))?;
        let shard = self.root.join(shard_name);
        let path = shard.join(digest);
        Ok((shard, path))
    }

    fn ensure_root(&self, create: bool) -> Result<()> {
        match fs::symlink_metadata(&self.root) {
            Ok(_) => ensure_safe_dir(&self.root, "root"),
            Err(error) if error.kind() == ErrorKind::NotFound && create => {
                fs::create_dir_all(&self.root)?;
                ensure_safe_dir(&self.root, "root")
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Err(OrsiError::NotFound(format!(
                "cas root: {}",
                self.root.display()
            ))),
            Err(error) => Err(OrsiError::Io(error)),
        }
    }

    fn ensure_shard(&self, shard: &Path) -> Result<()> {
        match fs::symlink_metadata(shard) {
            Ok(_) => ensure_safe_dir(shard, "shard"),
            Err(error) if error.kind() == ErrorKind::NotFound => match fs::create_dir(shard) {
                Ok(()) => ensure_safe_dir(shard, "shard"),
                Err(create_error) if create_error.kind() == ErrorKind::AlreadyExists => {
                    ensure_safe_dir(shard, "shard")
                }
                Err(create_error) => Err(OrsiError::Io(create_error)),
            },
            Err(error) => Err(OrsiError::Io(error)),
        }
    }

    /// Validate the root and shard without creating either. Called right
    /// before path-based reads and writes; the root check matters because a
    /// swapped root symlink would otherwise be resolved implicitly when the
    /// shard path is inspected.
    fn check_shard(&self, shard: &Path) -> Result<()> {
        self.ensure_root(false)?;
        ensure_safe_dir(shard, "shard")
    }

    fn verify_object(
        &self,
        shard: &Path,
        path: &Path,
        digest: &str,
        expected_size: Option<u64>,
    ) -> Result<()> {
        self.read_verified(shard, path, digest, expected_size)
            .map(|_| ())
    }

    /// Re-validate the shard, open the object, and hash the bytes read from
    /// the open handle.
    ///
    /// The shard is checked immediately before the read. Reading through one
    /// open handle (rather than `fs::read(path)`) also means a swap of the
    /// path after the metadata check cannot change which bytes are hashed:
    /// either the digest matches or the read is reported as corrupt.
    fn read_verified(
        &self,
        shard: &Path,
        path: &Path,
        digest: &str,
        expected_size: Option<u64>,
    ) -> Result<Vec<u8>> {
        // Re-check immediately before resolving the object path, as required
        // for every read: a shard swapped for a symlink since entry must not
        // be followed.
        self.check_shard(shard)?;
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() {
            return Err(OrsiError::CorruptContent(format!(
                "cas object is a symlink: {}",
                path.display()
            )));
        }
        if !metadata.is_file() {
            return Err(OrsiError::CorruptContent(format!(
                "cas object is not a regular file: {}",
                path.display()
            )));
        }

        let mut file = fs::File::open(path)?;
        let opened = file.metadata()?;
        if !opened.is_file() {
            return Err(OrsiError::CorruptContent(format!(
                "cas object is not a regular file: {}",
                path.display()
            )));
        }
        if let Some(size) = expected_size {
            if opened.len() != size {
                return Err(OrsiError::CorruptContent(format!(
                    "cas object size mismatch for {digest}: expected {size}, found {}",
                    opened.len()
                )));
            }
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let actual = sha256_hex(&bytes);
        if actual != digest {
            return Err(OrsiError::CorruptContent(format!(
                "cas digest mismatch for {digest}: content hashes to {actual}"
            )));
        }
        Ok(bytes)
    }
}

fn ensure_safe_dir(path: &Path, level: &str) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(OrsiError::CorruptContent(format!(
            "cas {level} is a symlink: {}",
            path.display()
        )));
    }
    if !metadata.is_dir() {
        return Err(OrsiError::Message(format!(
            "cas {level} is not a directory: {}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_digest(digest: &str) -> Result<()> {
    let valid = digest.len() == 64
        && digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if valid {
        Ok(())
    } else {
        Err(OrsiError::InvalidId(format!(
            "cas digest must be 64 lowercase hex characters: {digest}"
        )))
    }
}

fn is_shard_name(name: &str) -> bool {
    name.len() == 2
        && name
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<()> {
    let handle = fs::File::open(dir)?;
    handle.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shard_path<'a>(dir: &'a Path, digest: &'a str) -> PathBuf {
        dir.join(&digest[..2])
    }

    #[test]
    fn put_get_scan_roundtrip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;

        let first = store.put(b"hello")?;
        let second = store.put(b"hello")?;
        assert_eq!(first, second);
        assert_eq!(store.get(&first)?, b"hello");
        store.verify(&first)?;

        let entries = store.scan()?;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].digest, first);
        assert_eq!(entries[0].size, 5);
        Ok(())
    }

    #[test]
    fn rejects_bad_digest() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        assert!(matches!(
            store.get("not-a-digest"),
            Err(OrsiError::InvalidId(_))
        ));
        assert!(matches!(
            store.get(&"A".repeat(64)),
            Err(OrsiError::InvalidId(_))
        ));
        Ok(())
    }

    #[test]
    fn detects_corrupt_content() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        let digest = store.put(b"original")?;
        let shard = digest
            .get(..2)
            .ok_or_else(|| OrsiError::InvalidId(digest.clone()))?;
        fs::write(dir.path().join(shard).join(&digest), b"tampered")?;
        assert!(matches!(
            store.get(&digest),
            Err(OrsiError::CorruptContent(_))
        ));
        Ok(())
    }

    #[test]
    fn scan_skips_noise_and_tmp_leftovers() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        let digest = store.put(b"payload")?;
        let shard = shard_path(dir.path(), &digest);
        fs::write(shard.join(".DS_Store"), b"noise")?;
        fs::write(shard.join(".tmp-dead"), b"partial")?;
        fs::write(shard.join("A".repeat(64)), b"uppercase")?;
        fs::write(shard.join("0".repeat(63)), b"too short")?;
        fs::write(shard.join("hosts"), b"editor noise")?;
        fs::write(dir.path().join(".DS_Store"), b"noise")?;
        fs::create_dir(dir.path().join(".junk-shard"))?;
        fs::write(
            dir.path().join(".junk-shard").join(&digest),
            b"not an object",
        )?;

        let entries = store.scan()?;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].digest, digest);
        Ok(())
    }

    #[test]
    fn scan_rejects_a_digest_stored_in_the_wrong_shard() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        let digest = sha256_hex(b"wrong shard");
        let wrong_shard = if &digest[..2] == "00" { "01" } else { "00" };
        fs::create_dir(dir.path().join(wrong_shard))?;
        fs::write(dir.path().join(wrong_shard).join(&digest), b"bytes")?;

        assert!(matches!(store.scan(), Err(OrsiError::CorruptContent(_))));
        Ok(())
    }

    #[test]
    fn cleanup_stale_tmp_respects_age() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        let digest = store.put(b"payload")?;
        let shard = shard_path(dir.path(), &digest);
        let stale = shard.join(".tmp-stale");
        let fresh = shard.join(".tmp-fresh");
        fs::write(&stale, b"x")?;
        fs::write(&fresh, b"x")?;

        assert_eq!(store.cleanup_stale_tmp(Duration::from_secs(3600))?, 0);
        assert!(stale.exists() && fresh.exists());
        assert_eq!(store.cleanup_stale_tmp(Duration::ZERO)?, 2);
        assert!(!stale.exists() && !fresh.exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_object() -> Result<()> {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir()?;
        let store = ContentStore::new(dir.path())?;
        let digest = store.put(b"target")?;
        let object_path = shard_path(dir.path(), &digest).join(&digest);
        fs::remove_file(&object_path)?;
        let target = dir.path().join("elsewhere");
        fs::write(&target, b"target")?;
        symlink(&target, &object_path)?;
        assert!(matches!(
            store.get(&digest),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(
            store.put(b"target"),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(store.scan(), Err(OrsiError::CorruptContent(_))));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_shard_swapped_for_symlink_after_a_write() -> Result<()> {
        use std::os::unix::fs::symlink;

        // The store was constructed while the shard was a real directory and
        // one object was written through it. Swapping the shard afterwards
        // must still be caught by the re-checks in put/get/scan; this is the
        // static case. A concurrent attacker swapping mid-operation is
        // outside the documented trust boundary.
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("cas");
        let outside = dir.path().join("outside");
        fs::create_dir(&root)?;
        fs::create_dir(&outside)?;
        let store = ContentStore::new(&root)?;

        let digest = store.put(b"before swap")?;
        let shard = shard_path(&root, &digest);
        fs::remove_dir_all(&shard)?;
        symlink(&outside, &shard)?;

        assert!(matches!(
            store.get(&digest),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(
            store.put(b"before swap"),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(store.scan(), Err(OrsiError::CorruptContent(_))));
        assert_eq!(fs::read_dir(&outside)?.count(), 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_shard_without_writing_outside_root() -> Result<()> {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir()?;
        let root = dir.path().join("cas");
        let outside = dir.path().join("outside");
        fs::create_dir(&root)?;
        fs::create_dir(&outside)?;

        let digest = sha256_hex(b"escaped");
        let shard_name = &digest[..2];
        symlink(&outside, root.join(shard_name))?;
        let store = ContentStore::new(&root)?;

        assert!(matches!(
            store.put(b"escaped"),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(
            store.get(&digest),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(store.scan(), Err(OrsiError::CorruptContent(_))));
        assert_eq!(fs::read_dir(&outside)?.count(), 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_root_after_construction() -> Result<()> {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir()?;
        let root = dir.path().join("cas");
        let moved = dir.path().join("moved");
        let outside = dir.path().join("outside");
        fs::create_dir(&root)?;
        fs::create_dir(&outside)?;
        let store = ContentStore::new(&root)?;

        fs::rename(&root, &moved)?;
        symlink(&outside, &root)?;

        assert!(matches!(
            store.put(b"payload"),
            Err(OrsiError::CorruptContent(_))
        ));
        assert!(matches!(
            store.get(&sha256_hex(b"payload")),
            Err(OrsiError::CorruptContent(_))
        ));
        assert_eq!(fs::read_dir(&outside)?.count(), 0);
        Ok(())
    }
}
