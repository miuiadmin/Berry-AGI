//! Integration coverage for the content-addressed store.
//!
//! # Trust boundary
//!
//! `ContentStore` re-checks the root and shard before creating, renaming, and
//! reading objects, which rejects statically symlinked layouts. Path-based
//! `std::fs` cannot close the TOCTOU window against a concurrent writer, so
//! the CAS root must be writable only by the ORSI process and trusted
//! operators. These tests pin the static guarantees, not resistance to a
//! concurrent attacker.

use std::fs;
use std::path::{Path, PathBuf};

use orsi_core::cas::ContentStore;
use orsi_core::error::OrsiError;

fn object_path(root: &Path, digest: &str) -> PathBuf {
    let shard = digest.get(..2).expect("digest shard");
    root.join(shard).join(digest)
}

#[test]
fn put_get_roundtrip_and_dedup() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let store = ContentStore::new(dir.path())?;

    let payload = b"artifact bytes";
    let first = store.put(payload)?;
    let second = store.put(payload)?;

    assert_eq!(first, second);
    assert_eq!(first.len(), 64);
    assert_eq!(store.get(&first)?, payload);
    store.verify(&first)?;
    assert_eq!(store.scan()?.len(), 1);
    Ok(())
}

#[test]
fn tampered_object_is_reported_as_corrupt() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let store = ContentStore::new(dir.path())?;

    let digest = store.put(b"original")?;
    fs::write(object_path(dir.path(), &digest), b"tampered")?;

    assert!(matches!(
        store.get(&digest),
        Err(OrsiError::CorruptContent(_))
    ));
    assert!(matches!(
        store.verify(&digest),
        Err(OrsiError::CorruptContent(_))
    ));
    Ok(())
}

#[test]
fn invalid_digests_are_rejected() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let store = ContentStore::new(dir.path())?;

    for digest in [
        "".to_string(),
        "not-a-digest".to_string(),
        "abc".to_string(),
        "A".repeat(64),
        "g".repeat(64),
        format!("{}z", "0".repeat(63)),
    ] {
        assert!(
            matches!(store.get(&digest), Err(OrsiError::InvalidId(_))),
            "digest {digest:?} must be rejected as InvalidId"
        );
    }
    Ok(())
}

#[test]
fn scan_lists_entries_with_sizes() -> Result<(), OrsiError> {
    let dir = tempfile::tempdir()?;
    let store = ContentStore::new(dir.path())?;

    let alpha = store.put(b"alpha")?;
    let beta = store.put(b"beta data")?;
    store.put(b"alpha")?;

    let entries = store.scan()?;
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .any(|entry| entry.digest == alpha && entry.size == 5)
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry.digest == beta && entry.size == 9)
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinked_shard_is_rejected_and_never_written_through() -> Result<(), OrsiError> {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir()?;
    let root = dir.path().join("cas");
    let outside = dir.path().join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(&outside)?;

    let payload = b"escaped artifact bytes";
    let digest = orsi_core::canonical::sha256_hex(payload);
    let shard_name = digest.get(..2).expect("digest shard");
    // Replace the shard directory with a symlink to a directory outside the
    // CAS root. Both reads and writes must refuse to follow it.
    symlink(&outside, root.join(shard_name))?;

    let store = ContentStore::new(&root)?;
    assert!(
        matches!(store.put(payload), Err(OrsiError::CorruptContent(_))),
        "put through a symlinked shard must be CorruptContent"
    );
    assert!(
        matches!(store.get(&digest), Err(OrsiError::CorruptContent(_))),
        "get through a symlinked shard must be CorruptContent"
    );
    assert_eq!(
        fs::read_dir(&outside)?.count(),
        0,
        "nothing may be written outside the CAS root"
    );
    assert!(
        !outside.join(&digest).exists(),
        "the object must not exist in the external directory"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn shard_swapped_after_a_successful_write_is_rejected() -> Result<(), OrsiError> {
    use std::os::unix::fs::symlink;

    // The shard is a real directory when the object is written and becomes a
    // symlink afterwards. put/get must re-validate the shard on every call
    // rather than trusting state captured at construction or first write.
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("cas");
    let outside = dir.path().join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(&outside)?;
    let store = ContentStore::new(&root)?;

    let payload = b"artifact written before the swap";
    let digest = store.put(payload)?;
    let shard_name = digest.get(..2).expect("digest shard");
    fs::remove_dir_all(root.join(shard_name))?;
    symlink(&outside, root.join(shard_name))?;

    assert!(
        matches!(store.get(&digest), Err(OrsiError::CorruptContent(_))),
        "get must re-check the shard"
    );
    assert!(
        matches!(store.put(payload), Err(OrsiError::CorruptContent(_))),
        "put must re-check the shard before writing"
    );
    assert_eq!(
        fs::read_dir(&outside)?.count(),
        0,
        "nothing may be written outside the CAS root"
    );
    Ok(())
}
