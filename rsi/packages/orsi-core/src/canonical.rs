//! Deterministic JSON canonicalization and SHA-256 helpers.
//!
//! M0 payloads use integers, strings, booleans, null, arrays, and objects.
//! Non-integer numbers are rejected so an event hash cannot depend on float
//! formatting.

use crate::error::{OrsiError, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

pub fn canonical_json(value: &Value) -> Result<String> {
    let mut out = String::new();
    write_value(value, &mut out)?;
    Ok(out)
}

fn write_value(value: &Value, out: &mut String) -> Result<()> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => {
            if number.is_f64() {
                return Err(OrsiError::Message(
                    "canonical JSON rejects non-integer numbers".to_string(),
                ));
            }
            out.push_str(&number.to_string());
        }
        Value::String(text) => {
            out.push_str(&serde_json::to_string(text)?);
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key)?);
                out.push(':');
                write_value(&map[*key], out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub fn sha256_json(value: &Value) -> Result<String> {
    Ok(sha256_hex(canonical_json(value)?.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_object_keys_and_rejects_floats() {
        let value = serde_json::json!({"b": 2, "a": 1});
        assert_eq!(canonical_json(&value).unwrap(), "{\"a\":1,\"b\":2}");
        assert!(canonical_json(&serde_json::json!({"n": 1.5})).is_err());
    }
}
