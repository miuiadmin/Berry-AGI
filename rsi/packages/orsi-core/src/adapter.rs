//! Adapter manifest and JSON-RPC 2.0 over stdio. Adapters are separate
//! processes; the kernel never imports adapter code.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::doctor::CheckResult;
use crate::error::{OrsiError, Result};

pub const PROTOCOL_VERSION: &str = "0.1";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const WAIT_POLL: Duration = Duration::from_millis(20);
/// Hard cap on a single adapter stdout line. Anything larger is a protocol
/// violation; the reader reports it and stops instead of buffering without
/// bound.
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;
/// Bounded channel between the stdout reader and request waiters. A full
/// channel blocks the reader (backpressure) instead of growing memory. Slots
/// are deliberately few because each one may hold a `MAX_LINE_BYTES` line.
const READER_CHANNEL_CAPACITY: usize = 4;
/// Conservative multiplier applied to every raw line before it is charged
/// against [`MAX_QUEUED_BYTES`]. Parsing compact JSON such as `[0,0,...]`
/// expands it into a `serde_json::Value` tree that costs many times the
/// encoded bytes, so charging raw bytes alone would let a modest stdout flood
/// turn into hundreds of MiB of parsed values. A raw line must fit both the
/// 8 MiB line cap and this amplified budget.
const PARSED_AMPLIFICATION_FACTOR: usize = 8;
/// Total reserved bytes handed to the queue that the consumer has not received
/// yet. Each queued line reserves `raw bytes * PARSED_AMPLIFICATION_FACTOR`
/// before parsing, so the budget bounds both the raw lines and the parsed
/// `Value` they can expand into. Exceeding it is a protocol violation: the
/// reader reports an error and stops, so an adapter that floods stdout while
/// the kernel is not waiting on a response cannot grow kernel memory without
/// bound (the channel capacity alone only bounds the number of lines, not
/// their total size).
const MAX_QUEUED_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterManifest {
    pub id: String,
    pub kind: String,
    pub protocol: String,
    pub version: String,
    #[serde(default)]
    pub capabilities: BTreeMap<String, Value>,
    #[serde(default)]
    pub limits: Value,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub artifacts: Vec<String>,
}

impl AdapterManifest {
    pub fn load(path: &Path) -> Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        serde_json::from_str(&contents)
            .map_err(|err| OrsiError::InvalidManifest(format!("{}: {err}", path.display())))
    }

    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(OrsiError::InvalidManifest(
                "id must not be empty".to_string(),
            ));
        }
        if !matches!(
            self.kind.as_str(),
            "host" | "model" | "tool" | "storage" | "telemetry" | "eval" | "distribution"
        ) {
            return Err(OrsiError::InvalidManifest(format!(
                "unsupported kind: {}",
                self.kind
            )));
        }
        if self.protocol != PROTOCOL_VERSION {
            return Err(OrsiError::InvalidManifest(format!(
                "protocol must be {PROTOCOL_VERSION}, got {}",
                self.protocol
            )));
        }
        if self.version.trim().is_empty() {
            return Err(OrsiError::InvalidManifest(
                "version must not be empty".to_string(),
            ));
        }
        // `capabilities` is deserialized as a `BTreeMap`, so serde already
        // rejects non-object JSON. Validate the one thing the type cannot:
        // capability names must be usable keys.
        if let Some(name) = self.capabilities.keys().find(|name| name.trim().is_empty()) {
            return Err(OrsiError::InvalidManifest(format!(
                "capability name must not be empty: {name:?}"
            )));
        }
        Ok(())
    }
}

type Incoming = std::result::Result<Value, String>;

/// One queued stdout line. `reserved` is charged in the client's outstanding
/// byte counter before the line enters the channel and released when the
/// consumer receives it, so the reader can enforce `MAX_QUEUED_BYTES`.
struct Queued {
    /// `raw line bytes * PARSED_AMPLIFICATION_FACTOR`, covering the parsed
    /// `Value` that the raw line can expand into.
    reserved: usize,
    message: Incoming,
}

impl Queued {
    fn failure(detail: String) -> Self {
        Self {
            reserved: 0,
            message: Err(detail),
        }
    }
}

pub struct AdapterClient {
    child: Child,
    stdin: Option<ChildStdin>,
    receiver: Receiver<Queued>,
    /// Reserved bytes currently queued (including a line blocked in `send`)
    /// that the request waiters have not received yet. Each line reserves its
    /// raw bytes times `PARSED_AMPLIFICATION_FACTOR`.
    outstanding: Arc<AtomicUsize>,
    next_id: u64,
}

impl AdapterClient {
    pub fn spawn(command: &[String]) -> Result<Self> {
        let program = command
            .first()
            .filter(|part| !part.trim().is_empty())
            .ok_or_else(|| OrsiError::Message("adapter command must not be empty".to_string()))?;

        let mut process = Command::new(program);
        process
            .args(&command[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = process.spawn()?;

        let stdin = match child.stdin.take() {
            Some(stdin) => stdin,
            None => {
                terminate(&mut child);
                return Err(OrsiError::Message("adapter stdin is not piped".to_string()));
            }
        };
        let stdout = match child.stdout.take() {
            Some(stdout) => stdout,
            None => {
                terminate(&mut child);
                return Err(OrsiError::Message(
                    "adapter stdout is not piped".to_string(),
                ));
            }
        };

        let (sender, receiver) = mpsc::sync_channel(READER_CHANNEL_CAPACITY);
        let outstanding = Arc::new(AtomicUsize::new(0));
        let reader_outstanding = Arc::clone(&outstanding);
        let reader = std::thread::Builder::new()
            .name("orsi-adapter-reader".to_string())
            .spawn(move || read_stdout(stdout, sender, reader_outstanding));
        if let Err(err) = reader {
            terminate(&mut child);
            return Err(OrsiError::Io(err));
        }

        Ok(Self {
            child,
            stdin: Some(stdin),
            receiver,
            outstanding,
            next_id: 1,
        })
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.send_request(method, params)?;
        self.wait_response(method, id)
    }

    fn send_request(&mut self, method: &str, params: Value) -> Result<u64> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| OrsiError::AdapterProtocol("request id overflow".to_string()))?;

        let payload = serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let encoded = serde_json::to_string(&payload)?;

        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| OrsiError::AdapterProtocol(format!("stdin closed before {method}")))?;
        writeln!(stdin, "{encoded}")
            .and_then(|()| stdin.flush())
            .map_err(|err| OrsiError::AdapterProtocol(format!("write {method} request: {err}")))?;
        Ok(id)
    }

    fn wait_response(&mut self, method: &str, id: u64) -> Result<Value> {
        let id_value = Value::from(id);
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(request_timeout(method));
            }
            match self.receiver.recv_timeout(remaining) {
                Ok(queued) => {
                    let released = self
                        .outstanding
                        .fetch_sub(queued.reserved, Ordering::AcqRel);
                    debug_assert!(
                        released >= queued.reserved,
                        "adapter queue byte accounting underflow"
                    );
                    let message = match queued.message {
                        Ok(message) => message,
                        Err(detail) => return Err(OrsiError::AdapterProtocol(detail)),
                    };
                    if message.get("id") != Some(&id_value) {
                        continue;
                    }
                    if let Some(error) = message.get("error").filter(|error| !error.is_null()) {
                        return Err(protocol_error(method, error));
                    }
                    return match message.get("result") {
                        Some(result) => Ok(result.clone()),
                        None => Err(OrsiError::AdapterProtocol(format!(
                            "{method} response has neither result nor error"
                        ))),
                    };
                }
                Err(RecvTimeoutError::Timeout) => return Err(request_timeout(method)),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(OrsiError::AdapterProtocol(format!(
                        "adapter stdout closed during {method}"
                    )));
                }
            }
        }
    }

    pub fn initialize(&mut self) -> Result<Value> {
        let params = serde_json::json!({
            "protocol_version": PROTOCOL_VERSION,
            "client": {
                "name": "orsi",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "capabilities": {},
        });
        let result = self.request("initialize", params)?;
        match result.get("protocol_version").and_then(Value::as_str) {
            Some(version) if version == PROTOCOL_VERSION => Ok(result),
            Some(version) => Err(OrsiError::AdapterProtocol(format!(
                "initialize protocol mismatch: expected {PROTOCOL_VERSION}, got {version}"
            ))),
            None => Err(OrsiError::AdapterProtocol(format!(
                "initialize result missing protocol_version (expected {PROTOCOL_VERSION})"
            ))),
        }
    }

    pub fn describe(&mut self) -> Result<Value> {
        self.request("describe", serde_json::json!({}))
    }

    pub fn detect(&mut self) -> Result<Value> {
        self.request("detect", serde_json::json!({}))
    }

    pub fn health(&mut self) -> Result<Value> {
        self.request("health", serde_json::json!({}))
    }

    pub fn shutdown(&mut self) -> Result<()> {
        let send_result = if self.stdin.is_some() {
            self.send_request("shutdown", serde_json::json!({}))
                .map(|_| ())
        } else {
            Ok(())
        };
        self.stdin = None;

        if !self.wait_for_exit(SHUTDOWN_TIMEOUT)? {
            terminate(&mut self.child);
            return Err(OrsiError::AdapterTimeout(format!(
                "adapter did not exit within {}s after shutdown",
                SHUTDOWN_TIMEOUT.as_secs()
            )));
        }
        send_result
    }

    fn wait_for_exit(&mut self, timeout: Duration) -> Result<bool> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.child.try_wait()?.is_some() {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(WAIT_POLL);
        }
    }
}

impl Drop for AdapterClient {
    fn drop(&mut self) {
        self.stdin = None;
        terminate(&mut self.child);
    }
}

fn terminate(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn read_stdout(
    stdout: std::process::ChildStdout,
    sender: SyncSender<Queued>,
    outstanding: Arc<AtomicUsize>,
) {
    read_stdout_lines(stdout, sender, outstanding);
}

fn read_stdout_lines<R: Read>(
    stdout: R,
    sender: SyncSender<Queued>,
    outstanding: Arc<AtomicUsize>,
) {
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    loop {
        line.clear();
        // `take` caps how many bytes `read_until` may pull out of the reader
        // for one line; the extra byte distinguishes "exactly at the limit"
        // from "over the limit".
        let limit = (MAX_LINE_BYTES as u64).saturating_add(1);
        match reader.by_ref().take(limit).read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {
                if !line_within_cap(&line) {
                    let _ = sender.send(Queued::failure(format!(
                        "adapter stdout line exceeded {MAX_LINE_BYTES} bytes; reader stopped"
                    )));
                    break;
                }
                let trimmed = trim_ascii(&line);
                if trimmed.is_empty() {
                    continue;
                }
                // Reserve the line against the amplified byte budget before
                // parsing or queueing it, so a compact line that would expand
                // into a large `Value` tree is refused before it is parsed.
                // `send` blocks while the channel is full, so the reservation
                // also covers the line currently blocked in `send`; the
                // consumer releases it on `recv`.
                let reserved = line.len().saturating_mul(PARSED_AMPLIFICATION_FACTOR);
                let already_queued = outstanding.fetch_add(reserved, Ordering::AcqRel);
                if already_queued.saturating_add(reserved) > MAX_QUEUED_BYTES {
                    outstanding.fetch_sub(reserved, Ordering::AcqRel);
                    let _ = sender.send(Queued::failure(format!(
                        "adapter stdout exceeded {MAX_QUEUED_BYTES} unconsumed bytes \
                         (raw x{PARSED_AMPLIFICATION_FACTOR}); reader stopped"
                    )));
                    break;
                }
                let message = serde_json::from_slice::<Value>(trimmed)
                    .map_err(|err| format!("invalid JSON from adapter: {err}"));
                if sender.send(Queued { reserved, message }).is_err() {
                    outstanding.fetch_sub(reserved, Ordering::AcqRel);
                    break;
                }
            }
            Err(err) => {
                let _ = sender.send(Queued::failure(format!("read adapter stdout: {err}")));
                break;
            }
        }
    }
}

/// The cap measures line content, not its terminator: a line of exactly
/// `MAX_LINE_BYTES` bytes is accepted whether or not it ends in LF or CRLF.
fn line_within_cap(line: &[u8]) -> bool {
    let content = line.strip_suffix(b"\n").unwrap_or(line);
    let content = content.strip_suffix(b"\r").unwrap_or(content);
    content.len() <= MAX_LINE_BYTES
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(start, |index| index + 1);
    &bytes[start..end]
}

fn request_timeout(method: &str) -> OrsiError {
    OrsiError::AdapterTimeout(format!(
        "adapter {method} timed out after {}s",
        REQUEST_TIMEOUT.as_secs()
    ))
}

fn protocol_error(method: &str, error: &Value) -> OrsiError {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("unknown adapter error");
    match error.get("code").and_then(Value::as_i64) {
        Some(code) => {
            OrsiError::AdapterProtocol(format!("{method} failed (code {code}): {message}"))
        }
        None => OrsiError::AdapterProtocol(format!("{method} failed: {message}")),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConformanceReport {
    pub ok: bool,
    pub manifest: AdapterManifest,
    pub checks: Vec<CheckResult>,
}

pub fn conformance(manifest_path: &Path, command: &[String]) -> Result<ConformanceReport> {
    let manifest = AdapterManifest::load(manifest_path)?;
    manifest.validate()?;

    let mut client = AdapterClient::spawn(command)?;

    let initialize = match client.initialize() {
        Ok(result) => {
            let mut problems = Vec::new();
            if result.get("protocol_version").and_then(Value::as_str) != Some(PROTOCOL_VERSION) {
                problems.push(format!("protocol_version is not {PROTOCOL_VERSION}"));
            }
            if result.pointer("/adapter/id").and_then(Value::as_str) != Some(manifest.id.as_str()) {
                problems.push(format!(
                    "adapter.id does not match manifest id `{}`",
                    manifest.id
                ));
            }
            if result.pointer("/adapter/kind").and_then(Value::as_str)
                != Some(manifest.kind.as_str())
            {
                problems.push(format!(
                    "adapter.kind does not match manifest kind `{}`",
                    manifest.kind
                ));
            }
            make_check("initialize", problems)
        }
        Err(error) => failed_check("initialize", error),
    };

    let describe = match client.describe() {
        Ok(result) => {
            let mut problems = Vec::new();
            if result.get("id").and_then(Value::as_str) != Some(manifest.id.as_str()) {
                problems.push(format!("id does not match manifest id `{}`", manifest.id));
            }
            if result.get("kind").and_then(Value::as_str) != Some(manifest.kind.as_str()) {
                problems.push(format!(
                    "kind does not match manifest kind `{}`",
                    manifest.kind
                ));
            }
            if result.get("protocol").and_then(Value::as_str) != Some(manifest.protocol.as_str()) {
                problems.push(format!(
                    "protocol does not match manifest protocol `{}`",
                    manifest.protocol
                ));
            }
            match result.get("capabilities").and_then(Value::as_object) {
                Some(actual_map) => {
                    let expected: std::collections::BTreeSet<String> =
                        manifest.capabilities.keys().cloned().collect();
                    let actual: std::collections::BTreeSet<String> =
                        actual_map.keys().cloned().collect();
                    if actual != expected {
                        problems.push(format!(
                            "capabilities keys differ: expected [{}], got [{}]",
                            expected.into_iter().collect::<Vec<_>>().join(", "),
                            actual.into_iter().collect::<Vec<_>>().join(", ")
                        ));
                    }
                }
                None => problems.push("capabilities is missing or not an object".to_string()),
            }
            make_check("describe", problems)
        }
        Err(error) => failed_check("describe", error),
    };

    let detect = match client.detect() {
        Ok(result) if result.is_object() => make_check("detect", Vec::new()),
        Ok(_) => make_check(
            "detect",
            vec!["detect result is not a JSON object".to_string()],
        ),
        Err(error) => failed_check("detect", error),
    };

    let health = match client.health() {
        Ok(result) => match result.get("status").and_then(Value::as_str) {
            Some("ok" | "healthy") => make_check("health", Vec::new()),
            Some(status) => make_check("health", vec![format!("unexpected status `{status}`")]),
            None => make_check("health", vec!["status is missing".to_string()]),
        },
        Err(error) => failed_check("health", error),
    };

    let shutdown = match client.shutdown() {
        Ok(()) => make_check("shutdown", Vec::new()),
        Err(error) => failed_check("shutdown", error),
    };

    let checks = vec![initialize, describe, detect, health, shutdown];
    let ok = checks.iter().all(|entry| entry.ok);
    Ok(ConformanceReport {
        ok,
        manifest,
        checks,
    })
}

fn make_check(name: &str, problems: Vec<String>) -> CheckResult {
    if problems.is_empty() {
        CheckResult {
            name: name.to_string(),
            ok: true,
            detail: "ok".to_string(),
        }
    } else {
        CheckResult {
            name: name.to_string(),
            ok: false,
            detail: problems.join("; "),
        }
    }
}

fn failed_check(name: &str, error: OrsiError) -> CheckResult {
    CheckResult {
        name: name.to_string(),
        ok: false,
        detail: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(capabilities: BTreeMap<String, Value>) -> AdapterManifest {
        AdapterManifest {
            id: "fixture".to_string(),
            kind: "host".to_string(),
            protocol: PROTOCOL_VERSION.to_string(),
            version: "0.1.0".to_string(),
            capabilities,
            limits: serde_json::json!({}),
            permissions: Vec::new(),
            artifacts: Vec::new(),
        }
    }

    #[test]
    fn valid_manifest_passes() {
        let capabilities = BTreeMap::from([("skill".to_string(), Value::Bool(true))]);
        assert!(manifest(capabilities).validate().is_ok());
    }

    #[test]
    fn empty_capability_name_is_rejected() {
        let capabilities = BTreeMap::from([(String::new(), Value::Bool(true))]);
        assert!(matches!(
            manifest(capabilities).validate(),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn line_cap_measures_content_not_the_terminator() {
        let at_cap = vec![b'x'; MAX_LINE_BYTES];

        let mut with_lf = at_cap.clone();
        with_lf.push(b'\n');
        let mut with_crlf = at_cap.clone();
        with_crlf.extend_from_slice(b"\r\n");
        assert!(line_within_cap(&at_cap));
        assert!(line_within_cap(&with_lf));
        assert!(line_within_cap(&with_crlf));

        let over_cap = vec![b'x'; MAX_LINE_BYTES + 1];
        let mut over_cap_lf = over_cap.clone();
        over_cap_lf.push(b'\n');
        assert!(!line_within_cap(&over_cap));
        assert!(!line_within_cap(&over_cap_lf));
    }

    #[cfg(unix)]
    #[test]
    fn oversized_stdout_line_is_rejected() {
        // Emit a single stdout line larger than the 8 MiB cap after consuming
        // one request, then exit.
        let command = vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            "read line; printf '%*s\\n' 8500000 ''".to_string(),
        ];
        let mut client = AdapterClient::spawn(&command).expect("spawn adapter");
        match client.initialize() {
            Err(OrsiError::AdapterProtocol(detail)) => {
                assert!(
                    detail.contains("exceeded"),
                    "unexpected protocol error: {detail}"
                );
            }
            other => panic!("expected AdapterProtocol, got {other:?}"),
        }
    }

    #[test]
    fn reader_stops_at_the_queued_byte_budget() {
        // Every raw line is charged `PARSED_AMPLIFICATION_FACTOR` times its
        // encoded size. Pick a line just over 1 MiB so each one reserves just
        // over 8 MiB; four would exceed the 32 MiB budget, so three full lines
        // plus the failure item fit the four-slot channel.
        const LINE_CONTENT_BYTES: usize = 1024 * 1024;
        let line_len = LINE_CONTENT_BYTES + 1;
        let line_reservation = line_len * PARSED_AMPLIFICATION_FACTOR;
        assert!(line_reservation > MAX_QUEUED_BYTES / 4);
        let line_count = MAX_QUEUED_BYTES / line_reservation + 2;
        let mut payload = Vec::with_capacity(line_count * line_len);
        for _ in 0..line_count {
            payload.push(b'"');
            payload.resize(payload.len() + LINE_CONTENT_BYTES - 2, b'x');
            payload.extend_from_slice(b"\"\n");
        }

        let (sender, receiver) = mpsc::sync_channel(READER_CHANNEL_CAPACITY);
        let outstanding = Arc::new(AtomicUsize::new(0));
        let reader_outstanding = Arc::clone(&outstanding);
        let reader = std::thread::spawn(move || {
            read_stdout_lines(std::io::Cursor::new(payload), sender, reader_outstanding)
        });

        let deadline = Instant::now() + Duration::from_secs(30);
        while !reader.is_finished() {
            assert!(
                Instant::now() < deadline,
                "reader did not stop at the byte budget"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        reader.join().expect("reader thread must stop");

        let queued_bytes = outstanding.load(Ordering::Acquire);
        assert!(
            queued_bytes <= MAX_QUEUED_BYTES,
            "reader queued {queued_bytes} reserved bytes, over the budget"
        );

        let mut accepted = 0usize;
        let failure = loop {
            let queued = receiver
                .recv_timeout(Duration::from_secs(30))
                .expect("reader must report a byte-budget failure");
            outstanding.fetch_sub(queued.reserved, Ordering::AcqRel);
            match queued.message {
                Ok(_) => accepted += 1,
                Err(detail) => break detail,
            }
        };

        assert_eq!(
            accepted,
            MAX_QUEUED_BYTES / line_reservation,
            "unexpected number of lines accepted before the byte budget"
        );
        assert!(
            failure.contains("unconsumed"),
            "unexpected failure: {failure}"
        );
    }

    #[test]
    fn compact_array_flood_is_refused_before_parsing() {
        // Parsing `[0,0,...]` turns each two-byte element into a full
        // `serde_json::Value`, so the raw line is charged eightfold. The first
        // line reserves 20 MiB and is parsed; the second would push the
        // reservation past 32 MiB. The second line is deliberately truncated
        // JSON: if the reader parsed before checking the budget, the failure
        // would be "invalid JSON", so a budget failure proves the reservation
        // check runs first.
        const TARGET_CONTENT_BYTES: usize = 5 * 512 * 1024;
        let mut valid = Vec::with_capacity(TARGET_CONTENT_BYTES + 1);
        valid.push(b'[');
        while valid.len() + 3 < TARGET_CONTENT_BYTES {
            valid.extend_from_slice(b"0,");
        }
        valid.extend_from_slice(b"0]\n");

        let mut truncated = valid[..valid.len() - 2].to_vec();
        truncated.push(b'\n');
        assert!(!serde_json::from_slice::<Value>(&truncated[..truncated.len() - 1]).is_ok());

        let line_reservation = valid.len() * PARSED_AMPLIFICATION_FACTOR;
        assert!(
            line_reservation <= MAX_QUEUED_BYTES,
            "the first compact line must fit the amplified budget"
        );
        assert!(
            2 * line_reservation > MAX_QUEUED_BYTES,
            "the second compact line must exceed the amplified budget"
        );

        let mut payload = valid;
        payload.extend_from_slice(&truncated);

        let (sender, receiver) = mpsc::sync_channel(READER_CHANNEL_CAPACITY);
        let outstanding = Arc::new(AtomicUsize::new(0));
        let reader_outstanding = Arc::clone(&outstanding);
        let reader = std::thread::spawn(move || {
            read_stdout_lines(std::io::Cursor::new(payload), sender, reader_outstanding)
        });
        reader.join().expect("reader thread must stop");

        let first = receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("the first compact line must be queued");
        outstanding.fetch_sub(first.reserved, Ordering::AcqRel);
        match first.message {
            Ok(value) => {
                let array = value.as_array().expect("compact line is a JSON array");
                assert!(array.iter().all(Value::is_number), "array is all zeros");
            }
            Err(detail) => panic!("the first compact line must parse, got: {detail}"),
        }

        let second = receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("the flood must report a budget failure");
        outstanding.fetch_sub(second.reserved, Ordering::AcqRel);
        let detail = second
            .message
            .expect_err("the second compact line must not be accepted");
        assert!(
            detail.contains("unconsumed")
                && detail.contains(&format!("raw x{PARSED_AMPLIFICATION_FACTOR}")),
            "expected the amplified byte budget to fire before parsing, got: {detail}"
        );
        assert!(
            !detail.contains("invalid JSON"),
            "the budget must fire before the truncated line is parsed: {detail}"
        );
        assert_eq!(
            outstanding.load(Ordering::Acquire),
            0,
            "draining the queue must release every reservation"
        );
    }

    #[test]
    fn empty_id_is_rejected() {
        let mut value = manifest(BTreeMap::new());
        value.id = "  ".to_string();
        assert!(matches!(
            value.validate(),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let mut value = manifest(BTreeMap::new());
        value.kind = "plugin".to_string();
        assert!(matches!(
            value.validate(),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn wrong_protocol_is_rejected() {
        let mut value = manifest(BTreeMap::new());
        value.protocol = "1.0".to_string();
        assert!(matches!(
            value.validate(),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn empty_version_is_rejected() {
        let mut value = manifest(BTreeMap::new());
        value.version = String::new();
        assert!(matches!(
            value.validate(),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn load_rejects_non_object_capabilities() {
        let json = r#"{"id":"fixture","kind":"host","protocol":"0.1","version":"0.1.0","capabilities":[]}"#;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("orsi-adapter.json");
        std::fs::write(&path, json).expect("write manifest");
        assert!(matches!(
            AdapterManifest::load(&path),
            Err(OrsiError::InvalidManifest(_))
        ));
    }

    #[test]
    fn load_reads_valid_manifest() {
        let json = r#"{"id":"fixture","kind":"host","protocol":"0.1","version":"0.1.0","capabilities":{"skill":true}}"#;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("orsi-adapter.json");
        std::fs::write(&path, json).expect("write manifest");
        let manifest = AdapterManifest::load(&path).expect("valid manifest");
        assert_eq!(manifest.id, "fixture");
        assert!(manifest.validate().is_ok());
    }
}
