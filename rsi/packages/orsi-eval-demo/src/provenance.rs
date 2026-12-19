//! Local, self-reported provenance for archived summary and ledger runs.
//!
//! Every field is produced locally at build or run time. Provenance is not a
//! signature, not external attestation, and not proof that the recorded binary
//! produced the recorded result: anyone who can rebuild or edit the source can
//! change all of it. `build_commit` is an unverified build-time declaration:
//! it stays `unknown` unless the build set `ORSI_BUILD_COMMIT`, it is never
//! checked against a repository, and it may be arbitrary, stale, or unrelated
//! to a dirty working tree. `fixture_digest` only detects drift in the embedded
//! fixture bytes; it does not prevent someone from changing fixtures and code
//! together. A missing Python interpreter is a legal value
//! (`python_version = null`).

use std::io::Read;
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fixtures::FIXTURE_SOURCES;

/// Upper bound for a `python3` probe, including interpreter resolution.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Per-stream cap so a wrapper that floods stdout/stderr cannot grow memory
/// without bound.
const PROBE_OUTPUT_LIMIT: usize = 64 * 1024;
/// After the child exits, wait this long for the reader threads to deliver the
/// captured bytes. A lingering grandchild can hold the pipe open; the wait is
/// bounded and the unread remainder is dropped.
const PROBE_DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// Provenance attached to every summary and ledger record.
///
/// The fields are self-reported local metadata, not a signature or external
/// attestation. `build_commit = "unknown"` is valid and must not be read as a
/// verified revision; `python_version = None` is valid and means the local
/// `python3 --version` probe did not succeed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub orsi_version: String,
    /// `ORSI_BUILD_COMMIT` captured at compile time, or `"unknown"`. This is an
    /// unverified declaration: it is never obtained by running git, is not
    /// checked for hex or repository membership, and does not record a dirty
    /// worktree.
    pub build_commit: String,
    pub target_os: String,
    pub target_arch: String,
    /// SHA-256 over the embedded fixtures in the fixed `FIXTURE_SOURCES` order.
    /// It hashes the fixture bytes as checked out (the repository pins LF line
    /// endings) and detects fixture-content drift only; it is not a
    /// supply-chain pin.
    pub fixture_digest: String,
    /// Trimmed stdout+stderr of `python3 --version`, or `None` when the probe
    /// fails or the interpreter is absent. The probe never panics.
    pub python_version: Option<String>,
}

impl Provenance {
    /// Collect provenance once for a run. Deterministic within one build and
    /// machine apart from the Python interpreter's own version output and the
    /// environment the interpreter was resolved from.
    pub fn collect() -> Self {
        Self {
            orsi_version: env!("CARGO_PKG_VERSION").to_string(),
            build_commit: option_env!("ORSI_BUILD_COMMIT")
                .unwrap_or("unknown")
                .to_string(),
            target_os: std::env::consts::OS.to_string(),
            target_arch: std::env::consts::ARCH.to_string(),
            fixture_digest: fixture_digest(),
            python_version: python_version(),
        }
    }

    /// One-line human summary for the summary/history tables. The JSON output
    /// keeps the full digest and the raw Python text; the table line shortens
    /// the digest and collapses internal whitespace so it stays on one line.
    pub fn summary_line(&self) -> String {
        let digest = self
            .fixture_digest
            .get(..16)
            .unwrap_or(self.fixture_digest.as_str());
        let python = self.python_version.as_deref().unwrap_or("unavailable");
        single_line(&format!(
            "orsi {} (build commit {}), {}/{}, fixture sha256 {}, python {}",
            self.orsi_version, self.build_commit, self.target_os, self.target_arch, digest, python
        ))
    }
}

/// Collapse control characters and every run of whitespace (including newlines
/// and tabs) into single spaces. Environment-derived values such as
/// `python_version` or `build_commit` must never break a single-line table.
fn single_line(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// SHA-256 over every embedded fixture, in fixed order, with a length-prefixed
/// label and content per entry.
fn fixture_digest() -> String {
    let mut hasher = Sha256::new();
    for &(label, contents) in FIXTURE_SOURCES {
        hasher.update((label.len() as u64).to_le_bytes());
        hasher.update(label.as_bytes());
        hasher.update((contents.len() as u64).to_le_bytes());
        hasher.update(contents.as_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Absolute interpreter path shared by the suite runners and the version
/// probe. Resolved once from `python3` on `PATH`; falls back to the bare name
/// when resolution fails so suite errors stay unchanged.
pub fn python3_executable() -> &'static str {
    PYTHON3_EXECUTABLE.get_or_init(resolve_python3)
}

static PYTHON3_EXECUTABLE: OnceLock<String> = OnceLock::new();

fn resolve_python3() -> String {
    let mut command = Command::new("python3");
    command.args(["-I", "-c", "import sys; print(sys.executable)"]);
    let Some(output) = probe(&mut command) else {
        return "python3".to_string();
    };
    if !output.status.success() {
        return "python3".to_string();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let path = stdout.lines().next().unwrap_or("").trim();
    if path.is_empty() || !std::path::Path::new(path).is_absolute() {
        "python3".to_string()
    } else {
        path.to_string()
    }
}

fn python_version() -> Option<String> {
    let mut command = Command::new(python3_executable());
    command.arg("--version");
    let output = probe(&mut command)?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut text = stdout.trim().to_string();
    let stderr = stderr.trim();
    if text.is_empty() {
        text.push_str(stderr);
    } else if !stderr.is_empty() {
        text.push('\n');
        text.push_str(stderr);
    }
    if text.is_empty() { None } else { Some(text) }
}

/// Run an external probe with a hard deadline and per-stream output caps.
///
/// Reader threads drain the pipes so a chatty wrapper cannot block the child on
/// a full pipe. The child is killed when the deadline passes or the wait fails.
/// A reader that never sees EOF (for example because a grandchild inherited the
/// pipe) is detached after a short drain window; the captured bytes are what
/// arrived before then.
fn probe(command: &mut Command) -> Option<Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let stderr = child.stderr.take()?;

    let (stdout_sender, stdout_receiver) = mpsc::channel();
    let (stderr_sender, stderr_receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = stdout_sender.send(read_capped(stdout));
    });
    thread::spawn(move || {
        let _ = stderr_sender.send(read_capped(stderr));
    });

    let deadline = Instant::now() + PROBE_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };

    let stdout = stdout_receiver
        .recv_timeout(PROBE_DRAIN_TIMEOUT)
        .unwrap_or_default();
    let stderr = stderr_receiver
        .recv_timeout(PROBE_DRAIN_TIMEOUT)
        .unwrap_or_default();
    Some(Output {
        status,
        stdout,
        stderr,
    })
}

fn read_capped(stream: impl Read) -> Vec<u8> {
    let mut bytes = Vec::new();
    let _ = stream
        .take(PROBE_OUTPUT_LIMIT as u64)
        .read_to_end(&mut bytes);
    bytes
}

#[cfg(test)]
mod tests {
    use super::fixture_digest;

    #[test]
    fn fixture_digest_is_golden_and_covers_every_embedded_fixture() {
        assert_eq!(
            fixture_digest(),
            "2c2c3a0253e1c412f04ee9e5fe812e74ca3e342b0f23df32ccf00d7db0ad3422",
            "update the golden value only when the embedded fixtures intentionally change"
        );
        assert_eq!(crate::fixtures::FIXTURE_SOURCES.len(), 11);
    }
}
