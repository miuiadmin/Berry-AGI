//! Shared duplicate-object-key scanner for the local JSON readers.
//!
//! Every path/CLI entry point that reads a local JSON document (or JSONL
//! line) scans the raw bytes once with [`scan_duplicate_object_keys`] before
//! `serde_json` parses them, and reports the first repeated object key at any
//! depth as that entry's typed parse-layer error. The scan never preempts
//! `serde_json`: syntax, number-range and recursion-depth errors still win,
//! and a duplicate is reported only after the whole document (or line)
//! parses. Keys compare after JSON decoding, so `a` and `\u0061` are
//! duplicates while `a` and `A` are not; no Unicode normalization is applied.
//!
//! The guarantee is path/CLI-only. The `*_value` entry points
//! (`res1_check::check_value`, `res1_plan::plan_value`,
//! `res1_anchor_manifest::manifest_value`, `res1_anchor_sim::sim_value`,
//! `claim_audit::audit_value`, `stats::stats_value`) receive an already-parsed
//! `serde_json::Value`, where last-wins has already collapsed any duplicate,
//! so they cannot offer it.
//!
//! Documented exceptions keep their own policy: `--verify-datasets` degrades
//! a duplicate-key `MANIFEST.json` to a `manifest_warning` (exit 0) exactly
//! like any other manifest parse failure, and the `orsi-adapter-fixture`
//! JSON-RPC loop answers parse errors with `-32700` and continues; neither
//! rejects duplicates as a typed error.

use std::collections::HashSet;

/// The first repeated object key found in a raw JSON document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateObjectKey {
    /// RFC 6901 pointer to the later occurrence.
    pub pointer: String,
    /// The key after JSON decoding, echoed in the typed error.
    pub key: String,
}

/// Outcome of the duplicate-key scan over a raw document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DuplicateKeyScan {
    /// The scanner reached EOF without seeing a repeated object key.
    Clean,
    /// The whole document scanned and at least one object key repeated.
    Duplicate(DuplicateObjectKey),
    /// The scanner could not classify the document; `serde_json` owns the
    /// verdict and any syntax, number-range or recursion-depth error wins.
    Unscannable,
}

/// Maximum number of nested containers the scanner descends into.
/// `serde_json`'s default remaining-depth is 128, which admits at most 127
/// nested objects/arrays, so deeper documents are `Unscannable` instead of
/// risking a stack overflow before serde reports its recursion limit.
pub const MAX_SCAN_DEPTH: usize = 127;

/// One-pass recursive-descent scanner over raw JSON bytes. It only answers
/// "does any object repeat a key?"; everything else is left to `serde_json`.
struct DuplicateKeyScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    /// Decoded path tokens, already RFC 6901-escaped (object keys via
    /// `escape_pointer_token`, array positions as decimal indices).
    path: Vec<String>,
    duplicate: Option<DuplicateObjectKey>,
}

impl<'a> DuplicateKeyScanner<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            depth: 0,
            path: Vec::new(),
            duplicate: None,
        }
    }

    /// Scan one top-level value and require EOF after trailing whitespace.
    fn scan_document(&mut self) -> bool {
        self.skip_whitespace();
        if !self.scan_value() {
            return false;
        }
        self.skip_whitespace();
        self.pos == self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn scan_value(&mut self) -> bool {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.scan_object(),
            Some(b'[') => self.scan_array(),
            Some(b'"') => self.scan_string().is_some(),
            Some(b'-' | b'0'..=b'9') => self.scan_number(),
            Some(b't') => self.scan_literal(b"true"),
            Some(b'f') => self.scan_literal(b"false"),
            Some(b'n') => self.scan_literal(b"null"),
            _ => false,
        }
    }

    fn scan_object(&mut self) -> bool {
        if !self.enter_container() {
            return false;
        }
        // Consume `{`.
        self.pos += 1;
        let mut keys = HashSet::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return true;
        }
        loop {
            self.skip_whitespace();
            let Some(token) = self.scan_string() else {
                return false;
            };
            let Ok(key) = serde_json::from_slice::<String>(token) else {
                return false;
            };
            // Keep scanning after the first duplicate: the error is only
            // reported when the whole document parses, so an earlier syntax
            // error must still reach `serde_json`.
            if !keys.insert(key.clone()) && self.duplicate.is_none() {
                self.duplicate = Some(DuplicateObjectKey {
                    pointer: self.pointer_for(&key),
                    key: key.clone(),
                });
            }
            self.path.push(escape_pointer_token(&key));
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return false;
            }
            self.pos += 1;
            if !self.scan_value() {
                return false;
            }
            self.path.pop();
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    fn scan_array(&mut self) -> bool {
        if !self.enter_container() {
            return false;
        }
        self.pos += 1;
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return true;
        }
        let mut index = 0usize;
        loop {
            self.path.push(index.to_string());
            if !self.scan_value() {
                return false;
            }
            self.path.pop();
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    index += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    /// Scan one string token and return it including both quotes. Only the
    /// boundaries are validated; `serde_json` decodes the token (and rejects
    /// bad escapes) when it is an object key.
    fn scan_string(&mut self) -> Option<&'a [u8]> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        while let Some(byte) = self.peek() {
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Some(&self.bytes[start..self.pos]);
                }
                b'\\' => {
                    self.pos += 1;
                    self.bytes.get(self.pos)?;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
        None
    }

    fn scan_number(&mut self) -> bool {
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return false,
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        true
    }

    fn scan_literal(&mut self, literal: &[u8]) -> bool {
        let Some(candidate) = self.bytes.get(self.pos..self.pos + literal.len()) else {
            return false;
        };
        if candidate == literal {
            self.pos += literal.len();
            true
        } else {
            false
        }
    }

    fn enter_container(&mut self) -> bool {
        self.depth += 1;
        self.depth <= MAX_SCAN_DEPTH
    }

    fn pointer_for(&self, token: &str) -> String {
        let mut pointer = String::new();
        for segment in &self.path {
            pointer.push('/');
            pointer.push_str(segment);
        }
        pointer.push('/');
        pointer.push_str(&escape_pointer_token(token));
        pointer
    }
}

/// Scan one raw JSON document for repeated object keys. Callers cache the
/// result, let `serde_json` parse first, and only report a `Duplicate` after
/// the parse succeeds, so serde's syntax/number-range/depth errors win.
pub fn scan_duplicate_object_keys(bytes: &[u8]) -> DuplicateKeyScan {
    let mut scanner = DuplicateKeyScanner::new(bytes);
    if !scanner.scan_document() {
        return DuplicateKeyScan::Unscannable;
    }
    match scanner.duplicate {
        Some(duplicate) => DuplicateKeyScan::Duplicate(duplicate),
        None => DuplicateKeyScan::Clean,
    }
}

/// The shared duplicate-key error tail. Every entry point formats its typed
/// message as `{pointer}: {duplicate_key_message(key)}` (the ledger prefixes
/// the 1-based line number), so the wording is uniform across the CLI.
pub fn duplicate_key_message(key: &str) -> String {
    format!(
        "duplicate object key `{key}`; object keys must decode to distinct names, and last-wins parsing would silently keep the later value"
    )
}

/// Escape one JSON Pointer reference token per RFC 6901: `~` becomes `~0` and
/// `/` becomes `~1` (in that order).
pub fn escape_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use super::{
        DuplicateKeyScan, DuplicateObjectKey, MAX_SCAN_DEPTH, duplicate_key_message,
        scan_duplicate_object_keys,
    };

    #[test]
    fn duplicate_key_scan_finds_duplicates_across_value_forms() {
        let duplicate = |pointer: &str, key: &str| {
            DuplicateKeyScan::Duplicate(DuplicateObjectKey {
                pointer: pointer.to_string(),
                key: key.to_string(),
            })
        };
        // 0x5C is the JSON escape introducer. Building it at runtime keeps
        // escaped-key spellings out of this source file.
        let bs = char::from(0x5c);

        // Root, nested object, object inside an array and array indices all
        // produce an RFC 6901 pointer to the later occurrence.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":2}"#),
            duplicate("/a", "a")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"anchor":{"min_anchor_n":5,"min_anchor_n":6}}"#),
            duplicate("/anchor/min_anchor_n", "min_anchor_n")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"splits":[{"split_id":"gate","split_id":"anchor"}]}"#),
            duplicate("/splits/0/split_id", "split_id")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"b":{"c":[{"d":1,"d":2}]}}"#),
            duplicate("/b/c/0/d", "d")
        );
        // The first duplicate wins even when more follow.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":2,"a":3}"#),
            duplicate("/a", "a")
        );

        // Keys compare after JSON decoding: escaped spellings of the same
        // name are duplicates, `a`/`A` and NFC/NFD variants are not.
        let escaped_a = format!(r#"{{"a":1,"{bs}u0061":2}}"#);
        assert_eq!(
            scan_duplicate_object_keys(escaped_a.as_bytes()),
            duplicate("/a", "a")
        );
        let escaped_claim_id = format!(r#"{{"claim_id":"x","{bs}u0063laim_id":"y"}}"#);
        assert_eq!(
            scan_duplicate_object_keys(escaped_claim_id.as_bytes()),
            duplicate("/claim_id", "claim_id")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"A":2}"#),
            DuplicateKeyScan::Clean
        );
        let nfc_nfd = format!(r#"{{"{bs}u00e9":1,"e{bs}u0301":2}}"#);
        assert_eq!(
            scan_duplicate_object_keys(nfc_nfd.as_bytes()),
            DuplicateKeyScan::Clean
        );

        // `/` and `~` are RFC 6901-escaped in the pointer.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a/b":1,"a/b":2}"#),
            duplicate("/a~1b", "a/b")
        );
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a~b":1,"a~b":2}"#),
            duplicate("/a~0b", "a~b")
        );

        // Duplicates are found after every value form, not only numbers.
        assert_eq!(
            scan_duplicate_object_keys(
                br#"{"k":[null,true,false,-0.5e+2,"s",{"x":1},[1,2]],"k":{}}"#
            ),
            duplicate("/k", "k")
        );

        // A duplicate-free document covering every value form is clean, and
        // so are top-level scalars.
        let clean_inputs: [&[u8]; 9] = [
            br#"{"a":null,"b":true,"c":false,"d":-12.5e-3,"e":"str","f":{},"g":[],"h":[{"i":1}]}"#,
            b"null",
            b"true",
            b"false",
            b"0",
            b"-0.0e+0",
            br#""text""#,
            b"[]",
            b"{}",
        ];
        for clean in clean_inputs {
            assert_eq!(
                scan_duplicate_object_keys(clean),
                DuplicateKeyScan::Clean,
                "input {:?}",
                String::from_utf8_lossy(clean)
            );
        }
    }

    #[test]
    fn duplicate_key_scan_defers_malformed_and_deep_input() {
        // Anything the scanner cannot recognize is handed back to serde_json.
        let malformed_inputs: [&[u8]; 15] = [
            b"",
            b"{,}",
            b"{\"a\":1,}",
            b"{\"a\" 1}",
            b"{\"a\":1",
            b"[1,]",
            b"[1 2]",
            b"{\"a\":\"unterminated}",
            b"{\"a\":01}",
            b"{\"a\":tru}",
            b"{\"a\":.5}",
            b"{\"a\":1e}",
            b"{\"a\":1} {\"b\":2}",
            b"{\"a\":1}x",
            b"\xef\xbb\xbf{\"a\":1}",
        ];
        for malformed in malformed_inputs {
            assert_eq!(
                scan_duplicate_object_keys(malformed),
                DuplicateKeyScan::Unscannable,
                "input {:?}",
                String::from_utf8_lossy(malformed)
            );
        }

        // serde_json's default remaining-depth is 128, so 127 nested
        // containers are the accepted boundary and one more defers.
        let mut boundary = vec![b'['; MAX_SCAN_DEPTH];
        boundary.extend(vec![b']'; MAX_SCAN_DEPTH]);
        assert_eq!(
            scan_duplicate_object_keys(&boundary),
            DuplicateKeyScan::Clean
        );
        let mut too_deep = vec![b'['; MAX_SCAN_DEPTH + 1];
        too_deep.extend(vec![b']'; MAX_SCAN_DEPTH + 1]);
        assert_eq!(
            scan_duplicate_object_keys(&too_deep),
            DuplicateKeyScan::Unscannable
        );
        let mut deep_duplicate = vec![b'['; 200];
        deep_duplicate.extend_from_slice(br#"{"a":1,"a":2}"#);
        deep_duplicate.extend(vec![b']'; 200]);
        assert_eq!(
            scan_duplicate_object_keys(&deep_duplicate),
            DuplicateKeyScan::Unscannable
        );

        // Number range is not the scanner's business: `1e999` is syntactically
        // valid JSON, so the duplicate is still found and check_path lets
        // serde_json's out-of-range parse error win first.
        assert_eq!(
            scan_duplicate_object_keys(br#"{"a":1,"a":1e999}"#),
            DuplicateKeyScan::Duplicate(DuplicateObjectKey {
                pointer: "/a".to_string(),
                key: "a".to_string(),
            })
        );
    }

    #[test]
    fn serde_default_depth_boundary_matches_max_scan_depth() {
        // Pin serde_json's own acceptance boundary to MAX_SCAN_DEPTH in both
        // directions: serde's default remaining-depth is 128, so it accepts
        // at most MAX_SCAN_DEPTH nested containers and rejects one more with
        // a syntax-category recursion error. If a serde upgrade moves that
        // limit, or someone bumps MAX_SCAN_DEPTH alone, this test turns red
        // instead of silently opening a last-wins gap between what serde
        // accepts and what the scanner can scan. Every document is built
        // from the constant, never from a hardcoded depth.
        let nested = |open: &str, close: &str, depth: usize| -> String {
            format!("{}0{}", open.repeat(depth), close.repeat(depth))
        };
        let parses = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).is_ok();
        let recursion_error = |bytes: &[u8]| {
            let err = serde_json::from_slice::<serde_json::Value>(bytes)
                .expect_err("document beyond the recursion limit must not parse");
            assert_eq!(err.classify(), serde_json::error::Category::Syntax);
            assert!(
                err.to_string().contains("recursion limit exceeded"),
                "unexpected error: {err}"
            );
        };

        // Arrays: MAX_SCAN_DEPTH containers parse and scan clean, one more
        // defers to serde's recursion error on both sides.
        let arrays = nested("[", "]", MAX_SCAN_DEPTH);
        assert!(parses(arrays.as_bytes()));
        assert_eq!(
            scan_duplicate_object_keys(arrays.as_bytes()),
            DuplicateKeyScan::Clean
        );
        let arrays_over = nested("[", "]", MAX_SCAN_DEPTH + 1);
        recursion_error(arrays_over.as_bytes());
        assert_eq!(
            scan_duplicate_object_keys(arrays_over.as_bytes()),
            DuplicateKeyScan::Unscannable
        );

        // Objects spend depth exactly like arrays.
        let objects = nested(r#"{"k":"#, "}", MAX_SCAN_DEPTH);
        assert!(parses(objects.as_bytes()));
        assert_eq!(
            scan_duplicate_object_keys(objects.as_bytes()),
            DuplicateKeyScan::Clean
        );
        let objects_over = nested(r#"{"k":"#, "}", MAX_SCAN_DEPTH + 1);
        recursion_error(objects_over.as_bytes());
        assert_eq!(
            scan_duplicate_object_keys(objects_over.as_bytes()),
            DuplicateKeyScan::Unscannable
        );

        // Mixed nesting spends the same shared budget.
        let array_levels = MAX_SCAN_DEPTH / 2;
        let object_levels = MAX_SCAN_DEPTH - array_levels;
        let mixed = format!(
            "{}{}0{}{}",
            "[".repeat(array_levels),
            r#"{"k":"#.repeat(object_levels),
            "}".repeat(object_levels),
            "]".repeat(array_levels)
        );
        assert!(parses(mixed.as_bytes()));
        assert_eq!(
            scan_duplicate_object_keys(mixed.as_bytes()),
            DuplicateKeyScan::Clean
        );
        let mixed_over = format!("[{mixed}]");
        recursion_error(mixed_over.as_bytes());
        assert_eq!(
            scan_duplicate_object_keys(mixed_over.as_bytes()),
            DuplicateKeyScan::Unscannable
        );

        // No silent gap at the boundary: with exactly MAX_SCAN_DEPTH
        // containers serde still parses and the scanner reports the
        // duplicate; one container deeper serde's recursion error wins and
        // the scan defers.
        let mut at_limit = vec![b'['; MAX_SCAN_DEPTH - 1];
        at_limit.extend_from_slice(br#"{"a":1,"a":2}"#);
        at_limit.extend(vec![b']'; MAX_SCAN_DEPTH - 1]);
        assert!(parses(&at_limit));
        assert_eq!(
            scan_duplicate_object_keys(&at_limit),
            DuplicateKeyScan::Duplicate(DuplicateObjectKey {
                pointer: format!("{}/a", "/0".repeat(MAX_SCAN_DEPTH - 1)),
                key: "a".to_string(),
            })
        );
        let mut over_limit = vec![b'['; MAX_SCAN_DEPTH];
        over_limit.extend_from_slice(br#"{"a":1,"a":2}"#);
        over_limit.extend(vec![b']'; MAX_SCAN_DEPTH]);
        recursion_error(&over_limit);
        assert_eq!(
            scan_duplicate_object_keys(&over_limit),
            DuplicateKeyScan::Unscannable
        );
    }

    #[test]
    fn duplicate_key_message_is_the_shared_error_tail() {
        // Pin the exact wording every entry point echoes after its pointer
        // (and, for the ledger, its line number). A drift here would silently
        // change every duplicate-key stderr message at once.
        assert_eq!(
            duplicate_key_message("claim_id"),
            "duplicate object key `claim_id`; object keys must decode to distinct names, and last-wins parsing would silently keep the later value"
        );
        assert_eq!(
            duplicate_key_message("a/b"),
            "duplicate object key `a/b`; object keys must decode to distinct names, and last-wins parsing would silently keep the later value"
        );
    }
}
