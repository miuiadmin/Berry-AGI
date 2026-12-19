//! Resolve repository roots at runtime instead of trusting the build checkout.
//!
//! The BFCL fetch target and the tool-suite data directory must stay outside
//! any checkout, because third-party data must not enter the repository. The
//! one sanctioned exception is a top-level `datasets/` directory that is local
//! and git-ignored. A
//! compile-time `CARGO_MANIFEST_DIR` only protects the checkout the binary was
//! built in: copying the binary to another checkout, or moving the repository,
//! would otherwise leave the new checkout unprotected. This module combines
//! the build checkout with roots discovered by walking the target's ancestors
//! for `.git` or a workspace `Cargo.toml`.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Resolve `path` even when its trailing components do not exist: canonicalize
/// the longest existing ancestor, then re-append the missing components and
/// normalize `.`/`..` lexically. Symlinked existing ancestors are resolved.
pub fn resolve_with_missing(path: &Path) -> io::Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = absolute;
    let mut tail = Vec::new();
    loop {
        match fs::canonicalize(&current) {
            Ok(mut resolved) => {
                for component in tail.iter().rev() {
                    resolved.push(component);
                }
                return Ok(normalize_lexically(&resolved));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let Some(name) = current.file_name() else {
                    return Err(error);
                };
                tail.push(name.to_os_string());
                let Some(parent) = current.parent() else {
                    return Err(error);
                };
                current = parent.to_path_buf();
            }
            Err(error) => return Err(error),
        }
    }
}

pub fn normalize_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// Return the nearest repository root whose path contains `resolved`, if any.
/// The build checkout is always considered as well, so a repository without
/// `.git` (for example an exported source tree) still protects itself.
pub fn containing_repository(resolved: &Path) -> Option<PathBuf> {
    // Normalize the candidate the same way roots are normalized so macOS
    // `/var` -> `/private/var` aliases and symlinked parents still compare.
    let resolved = resolve_with_missing(resolved).unwrap_or_else(|_| resolved.to_path_buf());
    let mut roots = enclosing_roots(&resolved);
    if let Some(build_root) = build_checkout_root() {
        let build_root = fs::canonicalize(&build_root).unwrap_or(build_root);
        if !roots.iter().any(|root| root == &build_root) {
            roots.push(build_root);
        }
    }
    if roots
        .iter()
        .any(|root| resolved.starts_with(root.join("datasets")))
    {
        return None;
    }
    roots.into_iter().find(|root| resolved.starts_with(root))
}

/// Walk `resolved`'s ancestors from nearest to furthest and collect every
/// directory that looks like a repository root. Nested checkouts yield both
/// the inner and outer roots.
fn enclosing_roots(resolved: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for ancestor in resolved.ancestors() {
        if is_repository_root(ancestor) {
            roots.push(fs::canonicalize(ancestor).unwrap_or_else(|_| ancestor.to_path_buf()));
        }
    }
    roots
}

fn is_repository_root(directory: &Path) -> bool {
    if fs::symlink_metadata(directory.join(".git")).is_ok() {
        return true;
    }
    match fs::read_to_string(directory.join("Cargo.toml")) {
        Ok(text) => text.lines().any(|line| line.trim() == "[workspace]"),
        Err(_) => false,
    }
}

/// `<repo>/packages/orsi-eval-demo` is the crate manifest directory, so two
/// ancestors up is the workspace root at build time.
fn build_checkout_root() -> Option<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    #[test]
    fn resolves_missing_tail_and_lexical_parent_dir() {
        let dir = tempdir();
        let existing = dir.path().join("existing");
        fs::create_dir(&existing).expect("create existing");
        let resolved = resolve_with_missing(&existing.join("..").join("target")).expect("resolve");
        let expected = fs::canonicalize(dir.path()).expect("canonical tempdir");
        assert_eq!(resolved, expected.join("target"));
    }

    #[test]
    fn finds_git_root_above_target() {
        let dir = tempdir();
        let repo = dir.path().join("repo");
        fs::create_dir_all(repo.join(".git")).expect("create .git");
        let target = repo.join("nested").join("target");
        let expected = fs::canonicalize(&repo).expect("canonical repo");
        assert_eq!(containing_repository(&target), Some(expected));
    }

    #[test]
    fn finds_workspace_cargo_root_above_target() {
        let dir = tempdir();
        let repo = dir.path().join("repo");
        fs::create_dir_all(repo.join("nested")).expect("create nested");
        fs::write(repo.join("Cargo.toml"), "[workspace]\nmembers = []\n")
            .expect("write workspace manifest");
        let target = repo.join("nested").join("target");
        let expected = fs::canonicalize(&repo).expect("canonical repo");
        assert_eq!(containing_repository(&target), Some(expected));
    }

    #[test]
    fn unrelated_temp_path_has_no_enclosing_root() {
        let dir = tempdir();
        let target = dir.path().join("plain").join("target");
        assert_eq!(containing_repository(&target), None);
    }

    #[test]
    fn local_datasets_directory_is_not_a_repository_target() {
        let dir = tempdir();
        let repo = dir.path().join("repo");
        fs::create_dir_all(repo.join("datasets").join("bfcl")).expect("create datasets");
        fs::create_dir_all(repo.join("packages")).expect("create packages");
        fs::create_dir(repo.join(".git")).expect("create .git");
        let datasets = repo.join("datasets").join("bfcl");
        assert_eq!(containing_repository(&datasets), None);
        let packages = repo.join("packages");
        assert_eq!(
            containing_repository(&packages),
            Some(fs::canonicalize(&repo).expect("canonical repo"))
        );
    }
}
