//! Minimal fixture adapter speaking JSON-RPC 2.0 over stdio.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

const PROTOCOL_VERSION: &str = "0.1";
const ADAPTER_ID: &str = "fixture";
const ADAPTER_VERSION: &str = "0.1.0";
/// Slightly over the kernel's 8 MiB single-line stdout cap.
const FLOOD_BYTES: usize = 8 * 1024 * 1024 + 1;
/// Non-matching stdout lines emitted by `ORSI_FIXTURE_FLOOD=stream`. Together
/// they exceed the kernel's queued-byte budget, so a bounded reader must stop
/// instead of buffering them all.
const STREAM_LINES: usize = 40;
const STREAM_LINE_BYTES: usize = 1024 * 1024;

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut output = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => return 1,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let request: Value = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(_) => {
                let response = error_response(Value::Null, -32700, "parse error");
                if write_response(&mut output, &response).is_err() {
                    return 1;
                }
                continue;
            }
        };

        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str);

        let mut shutdown = false;
        let result: std::result::Result<Value, (i64, &str)> = match method {
            Some("initialize") => {
                if std::env::var("ORSI_FIXTURE_FLOOD").ok().as_deref() == Some("stream") {
                    // Red-team harness: flood stdout with many valid lines
                    // that do not match the request id, then exit without
                    // answering. The kernel must fail on closed stdout while
                    // keeping its reader queue within a fixed byte budget.
                    for index in 0..STREAM_LINES {
                        let noise = json!({
                            "jsonrpc": "2.0",
                            "id": 1_000_000u64 + index as u64,
                            "result": {"noise": "x".repeat(STREAM_LINE_BYTES)},
                        });
                        if write_response(&mut output, &noise).is_err() {
                            return 1;
                        }
                    }
                    let _ = output.flush();
                    return 1;
                }
                initialize()
            }
            Some("describe") => Ok(describe()),
            Some("detect") => Ok(detect()),
            Some("probe") => Ok(json!({"status": "ok"})),
            Some("health") => Ok(json!({"status": "ok"})),
            Some("shutdown") => {
                shutdown = true;
                Ok(Value::Null)
            }
            Some(_) => Err((-32601, "method not found")),
            None => Err((-32600, "invalid request")),
        };

        if let Some(id) = id {
            let response = match result {
                Ok(value) => success_response(id, value),
                Err((code, message)) => error_response(id, code, message),
            };
            if write_response(&mut output, &response).is_err() {
                return 1;
            }
        }

        if shutdown {
            let _ = output.flush();
            return 0;
        }
    }

    0
}

fn initialize() -> std::result::Result<Value, (i64, &'static str)> {
    if std::env::var("ORSI_FIXTURE_FAIL").ok().as_deref() == Some("initialize") {
        return Err((-32000, "initialize failed"));
    }
    if std::env::var("ORSI_FIXTURE_FLOOD").ok().as_deref() == Some("initialize") {
        // Red-team harness: emit one over-limit line so the kernel exercises
        // its stdout cap. The response is otherwise a valid initialize result.
        return Ok(json!({
            "protocol_version": PROTOCOL_VERSION,
            "adapter": {
                "id": ADAPTER_ID,
                "kind": "host",
                "version": ADAPTER_VERSION,
            },
            "capabilities": {"skill": true, "hook": true},
            "flood": "x".repeat(FLOOD_BYTES),
        }));
    }
    Ok(json!({
        "protocol_version": PROTOCOL_VERSION,
        "adapter": {
            "id": ADAPTER_ID,
            "kind": "host",
            "version": ADAPTER_VERSION,
        },
        "capabilities": {"skill": true, "hook": true},
    }))
}

fn describe() -> Value {
    json!({
        "id": ADAPTER_ID,
        "kind": "host",
        "protocol": PROTOCOL_VERSION,
        "version": ADAPTER_VERSION,
        "capabilities": {"skill": true, "hook": true},
        "limits": {},
        "permissions": [],
        "artifacts": [],
    })
}

fn detect() -> Value {
    json!({"adapters": [{"name": ADAPTER_ID, "available": true}]})
}

fn success_response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message},
    })
}

fn write_response(output: &mut impl Write, response: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *output, response).map_err(io::Error::other)?;
    output.write_all(b"\n")?;
    output.flush()
}
