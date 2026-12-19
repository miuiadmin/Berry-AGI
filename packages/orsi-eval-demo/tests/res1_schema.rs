//! Structural checks for the published `res1-claim-1` JSON Schema and the C1
//! fixture that must pass `--res1-check`.
//!
//! No JSON Schema validator crate is used: `serde_json` walks the schema and
//! asserts the invariants this repository depends on, and the fixture is run
//! through `res1_check::check_value`. The schema's active root is asserted to
//! match the checker's hard requirements, so the two cannot drift apart
//! silently: every root `required` key must also be a typed failure when the
//! checker sees it missing, and every enum pinned here is the one the parser
//! accepts.

use orsi_eval_demo::res1_check::{self, CheckError, CheckReport, DefeaterSummary};
use serde_json::{Map, Value, json};

const SCHEMA_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/schemas/res1-claim-1.schema.json"
));
const FIXTURE_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/res1_claim_v0.json"
));
const SYSTEM_FIXTURE_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/res1_claim_system_v0.json"
));
const CANONICAL_FIXTURE_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/res1_claim_canonical_loop_v1.json"
));
const C2_ANCHOR_FIXTURE_TEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/res1_claim_c2_anchor_v0.json"
));
const SCHEMA_ID: &str = "https://raw.githubusercontent.com/miuiadmin/ORSI/main/packages/orsi-eval-demo/schemas/res1-claim-1.schema.json";
const ROOT_EXTENSION_PATTERN: &str = "^x-orsi-[a-z0-9-]+$";
/// Digest of `res1_claim_v0.json` before the system schema-only slice. It is
/// pinned so a fixture edit cannot silently change the legacy digest while the
/// shape and relative-equality tests still pass.
const LEGACY_FIXTURE_REQUEST_DIGEST: &str =
    "a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80";
/// Machine-readable field status values. `pending_s2` is the value used by the
/// `res1-claim-1` contract for S2-owned fields; `pending_m2` is used by the M2
/// dispatch/BudgetContract-owned fields and by the system-level loop fields
/// until the M3 ADR is signed. The vocabulary stays at six values: the survey
/// proposed a seventh `pending_m3` value (RD-04), but that extension is not
/// signed, so these fields stay `pending_m2` and the profile section 3
/// disposition table records the M2/M3 ADR attribution in prose. `opt_in_s2`
/// is kept as the synonym the earlier decision package used, so an owner rename
/// does not break this assertion.
const X_ORSI_STATUS_VALUES: [&str; 6] = [
    "active_required",
    "opt_in_s2",
    "pending_s2",
    "pending_m2",
    "pending_owner_signature",
    "deprecated_alias",
];

fn schema() -> Value {
    serde_json::from_str(SCHEMA_TEXT).expect("schema file is valid JSON")
}

fn fixture() -> Value {
    serde_json::from_str(FIXTURE_TEXT).expect("fixture is valid JSON")
}

fn system_fixture() -> Value {
    serde_json::from_str(SYSTEM_FIXTURE_TEXT).expect("system fixture is valid JSON")
}

fn canonical_fixture() -> Value {
    serde_json::from_str(CANONICAL_FIXTURE_TEXT).expect("canonical fixture is valid JSON")
}

fn c2_anchor_fixture() -> Value {
    serde_json::from_str(C2_ANCHOR_FIXTURE_TEXT).expect("C2 anchor fixture is valid JSON")
}

fn def<'a>(schema: &'a Value, name: &str) -> &'a Value {
    schema
        .get("$defs")
        .and_then(|defs| defs.get(name))
        .unwrap_or_else(|| panic!("schema has $defs/{name}"))
}

fn required_of(node: &Value) -> Vec<String> {
    node.get("required")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    item.as_str()
                        .expect("required entries are strings")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default()
}

fn enum_of(node: &Value) -> Vec<String> {
    node.get("enum")
        .and_then(Value::as_array)
        .expect("enum is an array")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// Whether a schema node accepts an explicit JSON null. Optional properties in
/// this schema use null as "absent", so every one of them must answer true.
fn accepts_null<'a>(schema: &'a Value, node: &'a Value) -> bool {
    if let Some(branches) = node.get("anyOf").and_then(Value::as_array)
        && branches.iter().any(|branch| accepts_null(schema, branch))
    {
        return true;
    }
    if let Some(branches) = node.get("oneOf").and_then(Value::as_array)
        && branches.iter().any(|branch| accepts_null(schema, branch))
    {
        return true;
    }
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        return resolve_ref(schema, reference).is_some_and(|target| accepts_null(schema, target));
    }
    if let Some(enumeration) = node.get("enum").and_then(Value::as_array) {
        return enumeration.iter().any(Value::is_null);
    }
    if node.get("const").is_some_and(Value::is_null) {
        return true;
    }
    match node.get("type") {
        Some(Value::String(kind)) => kind == "null",
        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind.as_str() == Some("null")),
        _ => false,
    }
}

/// Optional properties (those absent from the object's `required`) may be an
/// explicit null. Required properties must stay typed, so `null` there cannot
/// turn a missing field into a valid claim.
fn assert_optional_properties_accept_null(schema: &Value, node: &Value, name: &str) {
    let is_object = match node.get("type") {
        Some(Value::String(kind)) => kind == "object",
        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind.as_str() == Some("object")),
        _ => false,
    };
    if is_object && let Some(properties) = node.get("properties").and_then(Value::as_object) {
        let required = required_of(node);
        for (key, property) in properties {
            if !required.iter().any(|required_key| required_key == key) {
                assert!(
                    accepts_null(schema, property),
                    "{name}.{key} is optional but does not accept JSON null"
                );
            }
        }
    }
}

/// Allowed string values of a node, whether written as `enum` or as an
/// equal-weight `oneOf` of `const` entries (used where one value carries a
/// deprecation annotation).
fn allowed_values(node: &Value) -> Vec<String> {
    let mut values = Vec::new();
    if let Some(items) = node.get("enum").and_then(Value::as_array) {
        values.extend(
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string)),
        );
    }
    if let Some(items) = node.get("oneOf").and_then(Value::as_array) {
        for item in items {
            if let Some(value) = item.get("const").and_then(Value::as_str) {
                values.push(value.to_string());
            }
        }
    }
    values
}

fn check_fixture(value: &Value) -> CheckReport {
    res1_check::check_value("<fixture>", value).expect("fixture passes the checker")
}

fn reject(value: &Value) -> CheckError {
    res1_check::check_value("<fixture>", value).expect_err("claim must fail before a report")
}

fn collect_refs<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                out.push(reference);
            }
            for nested in map.values() {
                collect_refs(nested, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_refs(item, out);
            }
        }
        _ => {}
    }
}

fn resolve_ref<'a>(schema: &'a Value, reference: &str) -> Option<&'a Value> {
    let pointer = reference.strip_prefix('#')?;
    if pointer.is_empty() {
        return Some(schema);
    }
    if !pointer.starts_with('/') {
        return None;
    }
    schema.pointer(pointer)
}

/// Status of an optional schema node: the annotation may sit on the property
/// itself or on a `$ref` target, including an `anyOf` object-or-null branch.
fn pending_status<'a>(schema: &'a Value, node: &'a Value) -> Option<&'a str> {
    if let Some(status) = node.get("x-orsi-status").and_then(Value::as_str) {
        return Some(status);
    }
    let mut candidates = Vec::new();
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        candidates.push(reference);
    }
    if let Some(branches) = node.get("anyOf").and_then(Value::as_array) {
        candidates.extend(
            branches
                .iter()
                .filter_map(|branch| branch.get("$ref").and_then(Value::as_str)),
        );
    }
    for reference in candidates {
        if let Some(status) = resolve_ref(schema, reference)
            .and_then(|target| target.get("x-orsi-status"))
            .and_then(Value::as_str)
        {
            return Some(status);
        }
    }
    None
}

fn collect_statuses(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(status) = map.get("x-orsi-status").and_then(Value::as_str) {
                out.push(status.to_string());
            }
            for nested in map.values() {
                collect_statuses(nested, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_statuses(item, out);
            }
        }
        _ => {}
    }
}

#[test]
fn schema_declares_draft_2020_12_and_a_stable_id() {
    let schema = schema();
    assert_eq!(
        schema["$schema"],
        json!("https://json-schema.org/draft/2020-12/schema")
    );
    assert_eq!(schema["type"], json!("object"));
    let id = schema["$id"].as_str().expect("$id is a string");
    assert_eq!(id, SCHEMA_ID);
    assert!(
        id.starts_with("https://"),
        "$id must be an absolute HTTPS URI: {id}"
    );
    assert!(!id.contains('#'), "$id must not carry a URI fragment: {id}");
    assert_eq!(
        schema["title"],
        json!("ORSI RES-1 claim envelope (res1-claim-1)")
    );
    let description = schema["description"]
        .as_str()
        .expect("description is a string");
    for needle in [
        "Structural validation only",
        "not evidence authentication",
        "not an owner signature",
        "--res1-check",
    ] {
        assert!(
            description.contains(needle),
            "description must mention `{needle}`: {description}"
        );
    }
}

#[test]
fn root_required_is_exactly_the_twelve_checker_fields() {
    let schema = schema();
    let mut required = required_of(&schema);
    required.sort();
    assert_eq!(
        required,
        vec![
            "budget",
            "change",
            "claim_family",
            "claim_id",
            "declared_grade",
            "evidence_level",
            "expires_at",
            "measured_at",
            "profile",
            "schema_version",
            "splits",
            "verifier",
        ]
    );
    let properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    for key in &required {
        assert!(
            properties.contains_key(key),
            "root required `{key}` is missing from root properties"
        );
    }
}

#[test]
fn profile_enum_is_three_values_and_never_draft() {
    let schema = schema();
    let values = enum_of(&schema["properties"]["profile"]);
    assert_eq!(values, vec!["lite", "full", "external"]);
    assert!(
        !values.iter().any(|value| value == "res1-draft"),
        "res1-draft is a standard/status posture, never a profile value"
    );
    // The draft posture is expressed by standard=res1-draft, and status is a
    // separate lifecycle enum.
    assert!(
        enum_of(&schema["properties"]["standard"])
            .iter()
            .any(|value| value == "res1-draft")
    );
    assert!(
        enum_of(&schema["properties"]["status"])
            .iter()
            .any(|value| value == "proposed")
    );
}

#[test]
fn grade_family_and_evidence_enums_match_the_parser() {
    let schema = schema();
    assert_eq!(
        enum_of(&schema["properties"]["declared_grade"]),
        vec![
            "REJECT", "UNSCORED", "C0", "C1", "C2", "C3", "C4", "D0", "D1", "D2"
        ]
    );
    assert_eq!(
        enum_of(&schema["properties"]["claim_family"]),
        vec!["improvement", "diagnostic"]
    );
    assert_eq!(
        enum_of(&schema["properties"]["evidence_level"]),
        vec!["mechanism_demo", "real_public_harness_smoke", "production"]
    );
    assert_eq!(
        enum_of(&def(&schema, "verifier")["properties"]["vq_status"]),
        vec!["ADMITTED", "CONDITIONAL", "UNMEASURED", "REJECTED"]
    );
    assert_eq!(
        enum_of(&def(&schema, "verifier")["properties"]["vi_level"]),
        vec!["VI0", "VI1", "VI2a", "VI2b", "VI3", "VI4"]
    );
}

#[test]
fn nested_required_sets_match_the_checker() {
    let schema = schema();
    assert_eq!(
        required_of(def(&schema, "change")),
        vec![
            "case_id",
            "baseline_digest",
            "candidate_digest",
            "diff_scope",
            "mutation_kind",
            "recursion_degree",
            "impact_radius",
        ]
    );
    assert_eq!(
        required_of(def(&schema, "split")),
        vec!["split_id", "role", "task_set_digest"]
    );
    assert_eq!(
        required_of(def(&schema, "budget_active")),
        vec!["design_match", "usage_match"]
    );
    assert_eq!(
        required_of(def(&schema, "verifier")),
        vec!["vq_status", "same_source", "vi_level"]
    );
    assert_eq!(
        required_of(def(&schema, "approval_grant")),
        vec!["owner", "scope", "rollback_ref", "max_uses", "expires_at"]
    );
    assert_eq!(
        required_of(def(&schema, "anchor")),
        vec!["split_refs", "non_inferiority"]
    );
    assert_eq!(
        required_of(def(&schema, "non_inferiority")),
        vec![
            "prereg",
            "min_anchor_n",
            "margin_pp",
            "method",
            "rule",
            "point_estimate_pp",
            "upper_bound_pp",
        ]
    );
    assert_eq!(
        required_of(def(&schema, "re_grade")),
        vec!["from", "to", "rule_version"]
    );
    assert_eq!(
        required_of(def(&schema, "re_assessment")),
        vec!["trigger", "evidence_refs"]
    );
    // The canonical target keeps the decisions the owner still has to sign.
    assert_eq!(
        required_of(def(&schema, "canonical_budget")),
        vec!["design_match", "usage_match"]
    );
    assert_eq!(
        required_of(def(&schema, "canonical_defeater")),
        vec!["defeater_id", "kind", "target_ref"]
    );
    // The canonical defeater accepts either the canonical `declared_status`
    // name or the legacy `status` alias, so switching the root does not reject
    // a claim the active root accepts.
    assert_eq!(
        def(&schema, "canonical_defeater")["anyOf"],
        json!([
            {
                "required": ["declared_status"],
                "properties": {"declared_status": {"not": {"type": "null"}}}
            },
            {
                "required": ["status"],
                "properties": {"status": {"not": {"type": "null"}}}
            }
        ])
    );
    assert!(
        def(&schema, "canonical_claim").get("required").is_some(),
        "$defs/canonical_claim must declare its own required set"
    );
}

#[test]
fn identity_fields_parity_with_the_parser() {
    let schema = schema();
    let approval_grant = def(&schema, "approval_grant");
    let verifier = def(&schema, "verifier");

    // approval_mode: four string values plus null, default one_shot.
    let approval_mode = &approval_grant["properties"]["approval_mode"];
    assert_eq!(
        approval_mode["enum"],
        json!([
            "one_shot",
            "allow_session",
            "policy_amendment",
            "standing_policy",
            null
        ])
    );
    assert_eq!(approval_mode["type"], json!(["string", "null"]));
    assert_eq!(approval_mode["default"], json!("one_shot"));

    // grant_ref: object-or-null, exactly the three identity keys required,
    // each non-empty, and the object closed.
    let grant_ref = &approval_grant["properties"]["grant_ref"];
    assert_eq!(grant_ref["type"], json!(["object", "null"]));
    assert_eq!(
        required_of(grant_ref),
        vec!["grant_id", "grant_digest", "grant_version"]
    );
    assert_eq!(grant_ref["unevaluatedProperties"], json!(false));
    for key in ["grant_id", "grant_digest", "grant_version"] {
        assert_eq!(
            grant_ref["properties"][key]["minLength"],
            json!(1),
            "grant_ref.{key} must stay non-empty"
        );
    }

    // verifier_id: optional, string-or-null, minLength 1.
    let verifier_id = &verifier["properties"]["verifier_id"];
    assert_eq!(verifier_id["type"], json!(["string", "null"]));
    assert_eq!(verifier_id["minLength"], json!(1));
    assert!(!required_of(verifier).contains(&"verifier_id".to_string()));

    // calibration_id: optional and string-or-null, but the schema sets no
    // minLength; the checker must not tighten it to non-empty on its own.
    let calibration_id = &verifier["properties"]["calibration_id"];
    assert_eq!(calibration_id["type"], json!(["string", "null"]));
    assert!(calibration_id.get("minLength").is_none());
    assert!(!required_of(verifier).contains(&"calibration_id".to_string()));

    // split_id is an identity field: the schema's `minLength: 1` plus
    // `pattern: "\\S"` is exactly what `field_non_blank_string` enforces at
    // parse time, so the checker and the schema cannot drift apart silently.
    let split_id = &def(&schema, "split")["properties"]["split_id"];
    assert_eq!(split_id["minLength"], json!(1));
    assert_eq!(split_id["pattern"], json!("\\S"));

    // linkage is a sibling of grant_ref, not an inner key, and carries the
    // four-value enum with null.
    let linkage = &approval_grant["properties"]["linkage"];
    assert_eq!(
        linkage["enum"],
        json!(["dereferenced", "self_attested", "legacy_shape_only", null])
    );
    assert!(
        grant_ref["properties"].get("linkage").is_none(),
        "linkage is a sibling of grant_ref, not an inner key"
    );
}

#[test]
fn objects_are_closed_and_root_uses_unevaluated_properties() {
    let schema = schema();
    // The root has `allOf`, so it cannot use `additionalProperties: false`.
    assert_eq!(schema["unevaluatedProperties"], json!(false));
    assert!(
        schema.get("additionalProperties").is_none(),
        "the root must not declare additionalProperties alongside allOf"
    );
    assert_eq!(
        schema["patternProperties"][ROOT_EXTENSION_PATTERN],
        json!(true)
    );
    assert_eq!(
        schema["patternProperties"]
            .as_object()
            .expect("patternProperties is an object")
            .len(),
        1,
        "x-orsi-* is the only legal extension prefix"
    );
    // Every object definition carrying properties must close itself.
    for (name, node) in schema["$defs"]
        .as_object()
        .expect("$defs is an object")
        .iter()
    {
        if node.get("properties").is_some() {
            let closed = node.get("additionalProperties") == Some(&json!(false))
                || node.get("unevaluatedProperties") == Some(&json!(false));
            assert!(closed, "$defs/{name} must close its object");
        }
    }
    // The fixture's composite objects are closed too: an undeclared field
    // would be a schema violation, not a silently ignored key.
    for (name, node) in [
        ("change", def(&schema, "change")),
        ("split", def(&schema, "split")),
        ("budget_active", def(&schema, "budget_active")),
        ("verifier", def(&schema, "verifier")),
    ] {
        assert_eq!(node["unevaluatedProperties"], json!(false), "{name}");
    }
}

#[test]
fn pending_fields_carry_x_orsi_status_and_stay_out_of_root_required() {
    let schema = schema();
    let root_required = required_of(&schema);
    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    let mut statuses = Vec::new();
    collect_statuses(&schema, &mut statuses);
    assert!(
        !statuses.is_empty(),
        "at least one x-orsi-status annotation is expected"
    );
    for status in &statuses {
        assert!(
            X_ORSI_STATUS_VALUES.contains(&status.as_str()),
            "unknown x-orsi-status `{status}`"
        );
    }
    for expected in [
        "pending_m2",
        "pending_s2",
        "pending_owner_signature",
        "deprecated_alias",
    ] {
        assert!(
            statuses.iter().any(|status| status == expected),
            "expected at least one `{expected}` annotation"
        );
    }
    let mut pending_roots = 0;
    for (key, node) in root_properties {
        let Some(status) = node.get("x-orsi-status").and_then(Value::as_str) else {
            continue;
        };
        if status.starts_with("pending") {
            pending_roots += 1;
            assert!(
                !root_required.contains(key),
                "pending root field `{key}` must not be required"
            );
        }
    }
    assert!(
        pending_roots >= 9,
        "expected the pending root fields to be annotated, found {pending_roots}"
    );
}

#[test]
fn ref_closure_resolves_and_canonical_claim_stays_unreferenced() {
    let schema = schema();
    let mut refs = Vec::new();
    collect_refs(&schema, &mut refs);
    assert!(!refs.is_empty(), "the schema should use at least one $ref");
    for reference in &refs {
        assert!(
            resolve_ref(&schema, reference).is_some(),
            "$ref `{reference}` does not resolve"
        );
    }
    // The canonical target must not enter the active root's validation.
    let mut root_refs = Vec::new();
    for (key, node) in schema.as_object().expect("root is an object") {
        if key == "$defs" {
            continue;
        }
        collect_refs(node, &mut root_refs);
    }
    assert!(
        !root_refs.contains(&"#/$defs/canonical_claim"),
        "the active root must not reference $defs/canonical_claim"
    );
    assert!(
        def(&schema, "canonical_claim").get("properties").is_some(),
        "$defs/canonical_claim must exist with a canonical shape"
    );
}

#[test]
fn conditional_rules_are_declared() {
    let schema = schema();
    let all_of = schema["allOf"].as_array().expect("root allOf is an array");
    assert_eq!(all_of.len(), 4, "root allOf holds four conditionals");
    assert_eq!(
        all_of[0]["not"]["required"],
        json!(["re_grade", "re_assessment"])
    );
    assert_eq!(
        all_of[0]["not"]["properties"]["re_grade"]["not"]["type"],
        json!("null"),
        "the exclusion must ignore an explicit null like the checker does"
    );
    assert_eq!(
        all_of[0]["not"]["properties"]["re_assessment"]["not"]["type"],
        json!("null")
    );
    assert_eq!(
        all_of[1]["if"]["properties"]["claim_family"]["const"],
        json!("improvement")
    );
    assert_eq!(
        all_of[1]["then"]["properties"]["declared_grade"]["not"]["enum"],
        json!(["D0", "D1", "D2"])
    );
    assert_eq!(
        all_of[2]["if"]["properties"]["claim_family"]["const"],
        json!("diagnostic")
    );
    assert_eq!(
        all_of[2]["then"]["properties"]["declared_grade"]["not"]["enum"],
        json!(["C0", "C1", "C2", "C3", "C4"])
    );
    let d1 = &all_of[3];
    assert_eq!(
        d1["if"]["properties"]["claim_family"]["const"],
        json!("improvement")
    );
    assert_eq!(
        d1["if"]["properties"]["change"]["properties"]["recursion_degree"]["const"],
        json!("d1")
    );
    assert_eq!(
        d1["then"]["properties"]["change"]["required"],
        json!(["approval_grant"])
    );

    let change_all_of = def(&schema, "change")["allOf"]
        .as_array()
        .expect("change allOf is an array");
    assert_eq!(change_all_of.len(), 1);
    assert_eq!(
        change_all_of[0]["then"]["required"],
        json!(["parent_claim_id"])
    );
    assert_eq!(
        change_all_of[0]["else"]["properties"]["parent_claim_id"]["type"],
        json!("null")
    );
}

#[test]
fn fixture_matches_the_minimal_c1_shape() {
    let schema = schema();
    let fixture = fixture();
    let root = fixture.as_object().expect("fixture is an object");
    let mut keys: Vec<&str> = root.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "budget",
            "change",
            "claim_family",
            "claim_id",
            "declared_grade",
            "evidence_level",
            "expires_at",
            "measured_at",
            "profile",
            "schema_version",
            "splits",
            "verifier",
        ]
    );
    assert_eq!(fixture["schema_version"], json!("res1-claim-1"));
    assert_eq!(fixture["claim_id"], json!("res1-c1-fixture-001"));
    assert_eq!(fixture["claim_family"], json!("improvement"));
    assert_eq!(fixture["profile"], json!("full"));
    assert_eq!(fixture["declared_grade"], json!("C1"));
    assert_eq!(fixture["evidence_level"], json!("production"));
    assert_eq!(fixture["measured_at"], json!("2026-11-01"));
    assert_eq!(fixture["expires_at"], json!("2027-11-01"));

    let change = fixture["change"].as_object().expect("change is an object");
    let mut change_keys: Vec<&str> = change.keys().map(String::as_str).collect();
    change_keys.sort();
    assert_eq!(
        change_keys,
        vec![
            "baseline_digest",
            "candidate_digest",
            "case_id",
            "diff_scope",
            "external_anchor",
            "impact_radius",
            "mutation_kind",
            "recursion_degree",
        ]
    );
    assert_eq!(change["recursion_degree"], json!("d0"));
    assert_eq!(change["external_anchor"], json!(false));
    assert_ne!(change["baseline_digest"], change["candidate_digest"]);

    let splits = fixture["splits"].as_array().expect("splits is an array");
    assert_eq!(splits.len(), 1);
    assert_eq!(splits[0]["split_id"], json!("gate-1"));
    assert_eq!(splits[0]["role"], json!("gate"));
    assert_eq!(splits[0]["task_set_digest"], json!("sha256:gate-digest"));
    assert_eq!(splits[0].as_object().expect("split is an object").len(), 3);

    let budget = fixture["budget"].as_object().expect("budget is an object");
    assert_eq!(budget.len(), 2);
    assert_eq!(fixture["budget"]["design_match"], json!(true));
    assert_eq!(fixture["budget"]["usage_match"], json!("known"));

    let verifier = fixture["verifier"]
        .as_object()
        .expect("verifier is an object");
    assert_eq!(verifier.len(), 3);
    assert_eq!(fixture["verifier"]["vq_status"], json!("ADMITTED"));
    assert_eq!(fixture["verifier"]["same_source"], json!(false));
    assert_eq!(fixture["verifier"]["vi_level"], json!("VI4"));

    // Every fixture field is declared by the active root or its sub-defs.
    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    for key in root.keys() {
        assert!(
            root_properties.contains_key(key) || key.starts_with("x-orsi-"),
            "fixture root field `{key}` is not declared by the schema"
        );
    }
    for (name, node) in [
        ("change", def(&schema, "change")),
        ("split", def(&schema, "split")),
        ("budget_active", def(&schema, "budget_active")),
        ("verifier", def(&schema, "verifier")),
    ] {
        assert_fixture_fields_declared(name, node, &fixture);
    }
}

fn assert_fixture_fields_declared(name: &str, node: &Value, fixture: &Value) {
    let declared = node["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("{name} declares properties"));
    let instances: Vec<&Map<String, Value>> = match name {
        "change" => vec![fixture["change"].as_object().expect("change")],
        "budget_active" => vec![fixture["budget"].as_object().expect("budget")],
        "verifier" => vec![fixture["verifier"].as_object().expect("verifier")],
        "split" => fixture["splits"]
            .as_array()
            .expect("splits")
            .iter()
            .map(|item| item.as_object().expect("split"))
            .collect(),
        other => panic!("unknown fixture object {other}"),
    };
    for instance in instances {
        for key in instance.keys() {
            assert!(
                declared.contains_key(key),
                "{name}: fixture field `{key}` is not declared by the schema"
            );
        }
    }
}

#[test]
fn fixture_passes_the_checker_as_a_c1_claim() {
    let report = check_fixture(&fixture());
    assert!(
        report.valid,
        "expected valid=true; findings: {:?}",
        report.findings
    );
    assert_eq!(report.claim_family, "improvement");
    assert_eq!(report.profile, "full");
    assert_eq!(report.declared_grade, "C1");
    assert_eq!(report.effective_grade, "C1");
    assert!(
        report.findings.is_empty(),
        "expected no findings: {:?}",
        report.findings
    );
    assert_eq!(report.caps.len(), 1, "caps: {:?}", report.caps);
    assert_eq!(report.caps[0].dimension, "profile");
    assert_eq!(report.caps[0].cap, "C3");
    assert_eq!(report.defeater_summary, DefeaterSummary::default());
    assert!(!report.lineage.parent_resolved);
    assert_eq!(report.lineage.generation, 0);
    assert_eq!(report.lineage.parent_claim_id, None);
}

#[test]
fn fixture_digest_is_lowercase_hex_and_ignores_schema_only_fields() {
    let schema = schema();
    let base = fixture();
    let report = check_fixture(&base);
    let digest = report.request_digest.clone();
    assert_eq!(digest.len(), 64, "request_digest: {digest}");
    assert_eq!(
        digest, LEGACY_FIXTURE_REQUEST_DIGEST,
        "res1_claim_v0.json request_digest is pinned; changing the fixture must be a deliberate digest bump"
    );
    assert!(
        digest
            .chars()
            .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase()),
        "request_digest must be lowercase hex: {digest}"
    );

    // Schema-only fields are declared by the schema and ignored by the
    // checker, so they must not change the digest.
    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    let mut extended = base.clone();
    extended["standard"] = json!("res1-0.1");
    extended["status"] = json!("proposed");
    extended["population"] = json!({
        "population_id": "pop-fixture",
        "task_families": ["repo_patch"],
        "time_window": "2026-11-01/2026-11-13"
    });
    extended["contamination"] = json!({
        "status": "unknown",
        "status_scope": "claim",
        "provenance_classes": ["real_task"],
        "probes": []
    });
    extended["plan_ref"] = json!({
        "schema_version": "res1-plan-2",
        "request_schema": "res1-plan-request-2",
        "request": {"endpoint": "binary"},
        "request_digest": "digest-plan",
        "canon_version": "res1-plan-canon-1",
        "ceiling": {
            "max_claim_grade": "C2",
            "claim_scope": "direction_only",
            "sealed_blocks_c3": true
        },
        "anchor_split_refs": ["gate-1"],
        "prereg_ref": {"prereg_id": "prereg-1"}
    });
    extended["evidence_refs"] = json!(["evidence-1"]);
    extended["caveats"] = json!(["schema-only field"]);
    extended["x-orsi-note"] = json!("extension");
    for key in [
        "standard",
        "status",
        "population",
        "contamination",
        "plan_ref",
        "evidence_refs",
        "caveats",
    ] {
        assert!(
            root_properties.contains_key(key),
            "schema-only field `{key}` must be declared in root properties"
        );
    }
    let extended_report = check_fixture(&extended);
    assert!(extended_report.valid);
    assert_eq!(extended_report.effective_grade, "C1");
    assert_eq!(extended_report.request_digest, digest);

    // An explicit default (external_anchor=false) equals omitting it.
    let mut without_flag = base.clone();
    without_flag["change"]
        .as_object_mut()
        .expect("change is an object")
        .remove("external_anchor");
    let omitted = check_fixture(&without_flag);
    assert_eq!(omitted.request_digest, digest);
}

#[test]
fn root_required_drift_gate_rejects_each_removed_required_field() {
    let schema = schema();
    for key in required_of(&schema) {
        let mut value = fixture();
        value
            .as_object_mut()
            .expect("fixture is an object")
            .remove(&key);
        let error = match res1_check::check_value("<drift>", &value) {
            Ok(report) => panic!("removing root required `{key}` produced a report: {report:?}"),
            Err(error) => error,
        };
        assert!(
            matches!(
                &error,
                CheckError::InvalidClaim { .. } | CheckError::MissingSchemaVersion { .. }
            ),
            "removing root required `{key}` produced {error:?}"
        );
    }
}

#[test]
fn profile_res1_draft_is_rejected_before_a_report() {
    let mut value = fixture();
    value["profile"] = json!("res1-draft");
    let error = reject(&value);
    assert!(matches!(&error, CheckError::InvalidClaim { .. }));
    let text = error.to_string();
    assert!(
        text.contains("/profile: unknown value"),
        "unexpected error: {text}"
    );
    // The schema agrees: the value is not a profile enum member.
    assert!(
        !enum_of(&schema()["properties"]["profile"])
            .iter()
            .any(|profile| profile == "res1-draft")
    );
}

#[test]
fn nested_evidence_grade_without_top_level_grade_is_rejected() {
    let mut value = fixture();
    value
        .as_object_mut()
        .expect("fixture is an object")
        .remove("declared_grade");
    value["evidence_grade"] = json!({
        "claim_grade": "C1",
        "evidence_level": "production"
    });
    let error = reject(&value);
    assert!(matches!(&error, CheckError::InvalidClaim { .. }));
    assert!(
        error.to_string().contains("/declared_grade"),
        "unexpected error: {error}"
    );
}

#[test]
fn d1_without_approval_grant_is_rejected_and_capped_at_reject() {
    let mut value = fixture();
    value["change"]["recursion_degree"] = json!("d1");
    value["change"]["impact_radius"] = json!("R2");
    let report = res1_check::check_value("<fixture>", &value)
        .expect("a d1 claim without a grant still yields a report");
    assert!(!report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.severity == "error" && finding.code == "E_D1_NO_APPROVAL_GRANT"),
        "findings: {:?}",
        report.findings
    );
    assert_eq!(report.effective_grade, "REJECT");
    let grant_cap = report
        .caps
        .iter()
        .find(|cap| cap.dimension == "change.approval_grant")
        .unwrap_or_else(|| panic!("missing change.approval_grant cap: {:?}", report.caps));
    assert_eq!(grant_cap.cap, "REJECT");
}

#[test]
fn usage_match_within_tolerance_is_not_accepted_on_the_active_root() {
    let mut value = fixture();
    value["budget"]["usage_match"] = json!("within_tolerance");
    let error = reject(&value);
    assert!(matches!(&error, CheckError::InvalidClaim { .. }));
    assert!(
        error.to_string().contains("/budget/usage_match"),
        "unexpected error: {error}"
    );
    // The canonical target does allow the value; the active root does not.
    let schema = schema();
    assert!(
        allowed_values(&def(&schema, "canonical_budget")["properties"]["usage_match"])
            .iter()
            .any(|usage| usage == "within_tolerance")
    );
    assert!(
        !allowed_values(&def(&schema, "budget_active")["properties"]["usage_match"])
            .iter()
            .any(|usage| usage == "within_tolerance")
    );
}

#[test]
fn optional_properties_accept_json_null_like_the_checker() {
    let schema = schema();
    assert_optional_properties_accept_null(&schema, &schema, "root");
    for (name, node) in schema["$defs"]
        .as_object()
        .expect("$defs is an object")
        .iter()
    {
        assert_optional_properties_accept_null(&schema, node, name);
    }

    // The checker normalizes an explicit null on these optional fields to
    // "absent"; the schema must not reject a claim the checker accepts.
    let mut value = fixture();
    value["change"]["approval_grant"] = Value::Null;
    value["change"]["generation"] = Value::Null;
    value["splits"][0]["selection_eligible"] = Value::Null;
    value["splits"][0]["feeds_mutation_feedback"] = Value::Null;
    value["splits"][0]["frozen_at"] = Value::Null;
    value["splits"][0]["freeze_receipt"] = Value::Null;
    value["anchor"] = Value::Null;
    value["defeaters"] = Value::Null;
    value["re_grade"] = Value::Null;
    value["re_assessment"] = Value::Null;
    let report = check_fixture(&value);
    assert!(
        report.valid,
        "null optional fields must stay valid: {:?}",
        report.findings
    );
    assert_eq!(report.effective_grade, "C1");

    // A null re_grade does not collide with a real re_assessment: the
    // exclusion only fires when both keys carry non-null objects.
    let mut value = fixture();
    value["re_grade"] = Value::Null;
    value["re_assessment"] = json!({
        "trigger": "new evidence",
        "evidence_refs": ["evidence-1"],
    });
    let report = check_fixture(&value);
    assert!(
        report.valid,
        "null re_grade plus re_assessment must stay valid: {:?}",
        report.findings
    );

    // A null lower_bound_pp is also absent for the checker.
    let mut value = fixture();
    value["splits"]
        .as_array_mut()
        .expect("splits is an array")
        .push(json!({
            "split_id": "anchor-1",
            "role": "anchor",
            "task_set_digest": "sha256:anchor-digest",
            "measured_n": 1,
        }));
    value["anchor"] = json!({
        "split_refs": ["anchor-1"],
        "non_inferiority": {
            "prereg": {
                "prereg_id": "prereg-1",
                "prereg_digest": "sha256:prereg",
                "frozen_at": "2026-10-01",
            },
            "min_anchor_n": 1,
            "margin_pp": 10.0,
            "method": "tost",
            "rule": "point_only_rejects",
            "point_estimate_pp": 0.0,
            "upper_bound_pp": 5.0,
            "lower_bound_pp": Value::Null,
        },
    });
    let report = check_fixture(&value);
    assert!(
        report.valid,
        "null lower_bound_pp must stay valid: {:?}",
        report.findings
    );
}

#[test]
fn canonical_claim_is_switch_ready_and_covers_the_design_envelope() {
    let schema = schema();
    let canonical = def(&schema, "canonical_claim");
    let canonical_properties = canonical["properties"]
        .as_object()
        .expect("canonical properties is an object");
    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");

    // Switching the root must not reject a claim the active root accepts.
    for key in root_properties.keys() {
        assert!(
            canonical_properties.contains_key(key),
            "canonical target is missing active root field `{key}`"
        );
    }
    // Design sections 3.1/3.2 envelope fields are part of the canonical target.
    for key in [
        "population",
        "context",
        "metric",
        "horizon",
        "scope",
        "contamination",
        "plan_ref",
        "supersedes",
        "prereg_id",
        "evidence_refs",
        "caveats",
        "evidence_grade",
        "re_grade",
        "re_assessment",
        "standard",
        "status",
        "transfer_edges",
    ] {
        assert!(
            canonical_properties.contains_key(key),
            "canonical target is missing design field `{key}`"
        );
    }
    assert_eq!(required_of(canonical), required_of(&schema));
    assert_eq!(
        canonical["properties"]["change"], schema["properties"]["change"],
        "both roots must use the same change definition"
    );
    assert_eq!(
        canonical["properties"]["verifier"], schema["properties"]["verifier"],
        "both roots must use the same verifier definition"
    );
    assert_eq!(canonical["patternProperties"], schema["patternProperties"]);
    assert_eq!(canonical["unevaluatedProperties"], json!(false));

    // The canonical target carries the active conditional rules plus the
    // unsigned C2+ numeric-truth-source gate.
    let all_of = canonical["allOf"]
        .as_array()
        .expect("canonical allOf is an array");
    assert_eq!(all_of.len(), 5, "canonical allOf holds five conditionals");
    assert_eq!(
        all_of[0]["not"]["required"],
        json!(["re_grade", "re_assessment"]),
        "canonical target keeps the re_grade/re_assessment exclusion"
    );
    assert_eq!(
        all_of[3]["then"]["properties"]["change"]["required"],
        json!(["approval_grant"]),
        "canonical target keeps the d1 grant requirement"
    );
    assert_eq!(
        all_of[4]["if"]["properties"]["declared_grade"]["enum"],
        json!(["C2", "C3", "C4"])
    );
    assert_eq!(
        all_of[4]["then"]["properties"]["budget"]["required"],
        json!(["design", "actual_usage"]),
        "C2+ canonical claims need design and actual_usage"
    );
    assert_eq!(
        all_of[4]["then"]["properties"]["budget"]["properties"]["design"]["not"]["type"],
        json!("null")
    );
    assert_eq!(
        all_of[4]["then"]["properties"]["budget"]["properties"]["actual_usage"]["not"]["type"],
        json!("null")
    );

    // A claim carrying the design envelope plus re_assessment only names
    // fields the canonical target declares.
    let mut extended = fixture();
    extended["population"] = json!({"population_id": "pop-1", "task_families": ["repo_patch"]});
    extended["context"] = json!({"harness_version": "harness-1"});
    extended["metric"] = json!({"endpoint_id": "endpoint-1"});
    extended["horizon"] = json!({"generations": 1});
    extended["scope"] = json!({"claim_scope": "direction_only"});
    extended["contamination"] = json!({
        "status": "unknown",
        "status_scope": "claim",
        "provenance_classes": ["real_task"],
        "probes": [],
    });
    extended["plan_ref"] = json!({
        "schema_version": "res1-plan-2",
        "request_schema": "res1-plan-request-2",
        "request": {"endpoint": "binary"},
        "request_digest": "digest-plan",
        "canon_version": "res1-plan-canon-1",
        "ceiling": {
            "max_claim_grade": "C1",
            "claim_scope": "direction_only",
            "sealed_blocks_c3": true
        },
        "anchor_split_refs": ["gate-1"],
        "prereg_ref": {"prereg_id": "prereg-1"}
    });
    extended["supersedes"] = json!("claim-000");
    extended["prereg_id"] = json!("prereg-1");
    extended["evidence_refs"] = json!(["evidence-1"]);
    extended["caveats"] = json!(["caveat-1"]);
    extended["re_assessment"] = json!({"trigger": "new evidence", "evidence_refs": ["evidence-1"]});
    for key in extended
        .as_object()
        .expect("extended claim is an object")
        .keys()
    {
        assert!(
            canonical_properties.contains_key(key),
            "canonical target does not declare `{key}`"
        );
    }
    assert_eq!(
        def(&schema, "re_assessment")["required"],
        json!(["trigger", "evidence_refs"])
    );

    // A claim declaring re_grade or re_assessment has declared fields in the
    // canonical target, and both are mutually exclusive.
    for key in ["re_grade", "re_assessment"] {
        let node = &canonical_properties[key];
        assert!(
            node.get("anyOf").is_some(),
            "canonical `{key}` must declare its object-or-null shape"
        );
        assert!(
            node["anyOf"]
                .as_array()
                .expect("anyOf is an array")
                .iter()
                .any(|branch| branch.get("$ref").is_some()),
            "canonical `{key}` must reference its $defs shape"
        );
    }
}

fn ref_target(node: &Value) -> Option<&str> {
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        return Some(reference);
    }
    node.get("anyOf")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|branch| branch.get("$ref").and_then(Value::as_str))
}

#[test]
fn active_and_canonical_budgets_share_the_same_sub_definitions() {
    let schema = schema();
    for key in [
        "normalization_basis",
        "normalization_reference",
        "verification_coverage",
        "design_match_exception",
        "price_basis",
    ] {
        let active = ref_target(&def(&schema, "budget_active")["properties"][key])
            .unwrap_or_else(|| panic!("budget_active.{key} lacks a $ref"));
        let canonical = ref_target(&def(&schema, "canonical_budget")["properties"][key])
            .unwrap_or_else(|| panic!("canonical_budget.{key} lacks a $ref"));
        assert_eq!(active, canonical, "budget shapes must share `{key}`");
        assert_eq!(
            active,
            format!("#/$defs/{key}"),
            "budget `{key}` must point at the shared definition"
        );
        assert!(
            resolve_ref(&schema, active).is_some(),
            "shared definition `{active}` does not resolve"
        );
    }
    // The shared price-basis definition keeps the owner-signature annotation
    // the active copy used to carry alone.
    assert_eq!(
        def(&schema, "price_basis")["x-orsi-status"],
        json!("pending_owner_signature")
    );
}

#[test]
fn documented_pending_fields_are_declared_and_checker_neutral() {
    let schema = schema();
    assert_eq!(
        def(&schema, "contamination")["properties"]["provenance_digest"]["x-orsi-status"],
        json!("pending_s2")
    );
    let sealed_minutes =
        &def(&schema, "verification_budget")["properties"]["sealed_access_minutes"];
    assert_eq!(sealed_minutes["deprecated"], json!(true));
    assert_eq!(sealed_minutes["x-orsi-status"], json!("deprecated_alias"));
    assert_eq!(
        schema["properties"]["transfer_edges"]["x-orsi-status"],
        json!("pending_m2")
    );
    assert_eq!(
        def(&schema, "budget_active")["properties"]["budget_contract"]["x-orsi-status"],
        json!("pending_m2")
    );
    assert_eq!(
        def(&schema, "canonical_budget")["properties"]["budget_contract"]["x-orsi-status"],
        json!("pending_m2")
    );

    // The checker does not consume these documented fields (`transfer_edges`
    // is shape-checked only), so legal values change neither validity nor the
    // digest.
    let base = fixture();
    let base_digest = check_fixture(&base).request_digest;
    let mut extended = base;
    extended["contamination"] = json!({
        "status": "unknown",
        "status_scope": "claim",
        "provenance_classes": ["real_task"],
        "provenance_digest": "sha256:provenance",
        "probes": [],
    });
    extended["budget"]["verification_budget"] = json!({
        "verification_budget_id": "vb-1",
        "status": "unresolved",
        "sealed_access_minutes": {
            "value": 60,
            "unit": "hours",
            "status": "unknown",
        },
    });
    extended["budget"]["budget_contract"] = json!({"budget_id": "budget-1"});
    extended["transfer_edges"] = json!([{"from": "gate-1", "to": "anchor-1"}]);
    let report = check_fixture(&extended);
    assert!(
        report.valid,
        "documented pending fields must stay valid: {:?}",
        report.findings
    );
    assert_eq!(report.request_digest, base_digest);
}

#[test]
fn canonical_loop_fields_are_declared_and_optional() {
    let schema = schema();
    let canonical = def(&schema, "canonical_claim");
    let canonical_properties = canonical["properties"]
        .as_object()
        .expect("canonical properties is an object");
    let canonical_required = required_of(canonical);
    let canonical_budget = def(&schema, "canonical_budget");
    let canonical_budget_properties = canonical_budget["properties"]
        .as_object()
        .expect("canonical budget properties is an object");
    let canonical_budget_required = required_of(canonical_budget);

    for key in [
        "loop_id",
        "intervention_id",
        "loop_context_digest",
        "feedback_from_claim_ids",
        "iteration_outcome",
        "condition_binding",
    ] {
        let node = canonical_properties
            .get(key)
            .unwrap_or_else(|| panic!("canonical_claim.properties is missing `{key}`"));
        assert!(
            !canonical_required.iter().any(|required| required == key),
            "canonical loop field `{key}` must stay optional"
        );
        let status = pending_status(&schema, node)
            .unwrap_or_else(|| panic!("canonical loop field `{key}` lacks x-orsi-status"));
        assert_eq!(
            status, "pending_m2",
            "canonical loop field `{key}` must stay pending_m2 until RD-02/RD-04 are signed"
        );
    }
    for key in ["run_count", "seeds", "seed_namespace"] {
        let node = canonical_budget_properties
            .get(key)
            .unwrap_or_else(|| panic!("canonical_budget.properties is missing `{key}`"));
        assert!(
            !canonical_budget_required
                .iter()
                .any(|required| required == key),
            "canonical budget field `{key}` must stay optional"
        );
        let status = pending_status(&schema, node)
            .unwrap_or_else(|| panic!("canonical budget field `{key}` lacks x-orsi-status"));
        assert_eq!(
            status, "pending_m2",
            "canonical budget field `{key}` must stay pending_m2"
        );
    }

    let iteration = def(&schema, "iteration_outcome");
    assert_eq!(iteration["x-orsi-status"], json!("pending_m2"));
    assert_eq!(required_of(iteration), vec!["outcome"]);
    assert_eq!(
        enum_of(&iteration["properties"]["outcome"]),
        vec![
            "accepted",
            "rejected",
            "invalid",
            "eval_error",
            "retryable",
            "not_run"
        ]
    );
    assert_eq!(iteration["unevaluatedProperties"], json!(false));
    let condition = def(&schema, "condition_binding");
    assert_eq!(required_of(condition), vec!["condition_digest"]);
    let mut condition_keys: Vec<&str> = condition["properties"]
        .as_object()
        .expect("condition_binding properties is an object")
        .keys()
        .map(String::as_str)
        .collect();
    condition_keys.sort();
    assert_eq!(
        condition_keys,
        vec!["base_model", "condition_digest", "post_training_condition"],
        "condition_binding is a digest view plus post-training condition, not a second home for model identity"
    );
    assert_eq!(condition["unevaluatedProperties"], json!(false));

    let all_of = canonical["allOf"]
        .as_array()
        .expect("canonical allOf is an array");
    assert_eq!(
        all_of.len(),
        5,
        "the canonical loop fields must not add a conditional rule"
    );
    assert_eq!(
        required_of(canonical),
        required_of(&schema),
        "the canonical required set must still equal the active root"
    );
}

#[test]
fn canonical_loop_fields_stay_out_of_the_active_root() {
    let schema = schema();
    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    for key in [
        "loop_id",
        "intervention_id",
        "loop_context_digest",
        "feedback_from_claim_ids",
        "iteration_outcome",
        "condition_binding",
    ] {
        assert!(
            !root_properties.contains_key(key),
            "active root must not declare `{key}`"
        );
    }
    let active_budget_properties = def(&schema, "budget_active")["properties"]
        .as_object()
        .expect("budget_active properties is an object");
    for key in ["run_count", "seeds", "seed_namespace"] {
        assert!(
            !active_budget_properties.contains_key(key),
            "budget_active must not declare `{key}`"
        );
    }

    let change_properties = def(&schema, "change")["properties"]
        .as_object()
        .expect("change properties is an object");
    let mut change_keys: Vec<&str> = change_properties.keys().map(String::as_str).collect();
    change_keys.sort();
    assert_eq!(
        change_keys,
        vec![
            "approval_grant",
            "baseline_digest",
            "bundle_members",
            "candidate_digest",
            "case_id",
            "diff_scope",
            "external_anchor",
            "generation",
            "impact_radius",
            "mutation_kind",
            "parent_claim_id",
            "recursion_degree",
        ],
        "the shared change definition must keep its known key set"
    );
    assert!(
        !def(&schema, "context")["properties"]
            .as_object()
            .expect("context properties is an object")
            .contains_key("condition_binding"),
        "condition_binding must stay out of the shared context definition"
    );
}

#[test]
fn canonical_loop_fixture_matches_declared_shape() {
    let schema = schema();
    let fixture = system_fixture();
    let root = fixture.as_object().expect("system fixture is an object");
    let mut keys: Vec<&str> = root.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "budget",
            "change",
            "claim_family",
            "claim_id",
            "condition_binding",
            "declared_grade",
            "evidence_level",
            "expires_at",
            "feedback_from_claim_ids",
            "intervention_id",
            "iteration_outcome",
            "loop_context_digest",
            "loop_id",
            "measured_at",
            "profile",
            "schema_version",
            "splits",
            "verifier",
        ]
    );

    let canonical_properties = def(&schema, "canonical_claim")["properties"]
        .as_object()
        .expect("canonical properties is an object");
    for key in root.keys() {
        assert!(
            canonical_properties.contains_key(key),
            "system fixture field `{key}` is not declared by $defs/canonical_claim"
        );
    }

    let budget = fixture["budget"]
        .as_object()
        .expect("system fixture budget is an object");
    let mut budget_keys: Vec<&str> = budget.keys().map(String::as_str).collect();
    budget_keys.sort();
    assert_eq!(
        budget_keys,
        vec![
            "design_match",
            "run_count",
            "seed_namespace",
            "seeds",
            "usage_match",
        ]
    );
    let canonical_budget_properties = def(&schema, "canonical_budget")["properties"]
        .as_object()
        .expect("canonical budget properties is an object");
    for key in budget.keys() {
        assert!(
            canonical_budget_properties.contains_key(key),
            "system fixture budget field `{key}` is not declared by $defs/canonical_budget"
        );
    }

    for key in ["loop_id", "intervention_id", "loop_context_digest"] {
        let value = fixture[key]
            .as_str()
            .unwrap_or_else(|| panic!("`{key}` is a string"));
        assert!(!value.trim().is_empty(), "`{key}` must be non-empty");
    }
    let feedback = fixture["feedback_from_claim_ids"]
        .as_array()
        .expect("feedback_from_claim_ids is an array");
    assert!(
        !feedback.is_empty(),
        "feedback_from_claim_ids must be non-empty"
    );
    let mut feedback_ids = std::collections::BTreeSet::new();
    for entry in feedback {
        let id = entry.as_str().expect("feedback id is a string");
        assert!(!id.trim().is_empty(), "feedback id must be non-empty");
        assert!(feedback_ids.insert(id), "feedback id `{id}` is duplicated");
    }
    let seeds = fixture["budget"]["seeds"]
        .as_array()
        .expect("seeds is an array");
    assert!(!seeds.is_empty(), "seeds must be non-empty");
    let mut seed_values = std::collections::BTreeSet::new();
    for entry in seeds {
        let seed = entry.as_i64().expect("seed is an integer");
        assert!(seed >= 0, "seed {seed} must be non-negative");
        assert!(seed_values.insert(seed), "seed {seed} is duplicated");
    }
    assert!(
        [
            "accepted",
            "rejected",
            "invalid",
            "eval_error",
            "retryable",
            "not_run"
        ]
        .contains(
            &fixture["iteration_outcome"]["outcome"]
                .as_str()
                .expect("outcome")
        ),
        "iteration_outcome.outcome is outside the declared enum"
    );
    let condition_digest = fixture["condition_binding"]["condition_digest"]
        .as_str()
        .expect("condition_digest is a string");
    assert!(
        !condition_digest.trim().is_empty(),
        "condition_digest must be non-empty"
    );
}

#[test]
fn canonical_fixture_uses_canonical_budget_enums_and_declared_shape() {
    let schema = schema();
    let fixture = canonical_fixture();
    let root = fixture.as_object().expect("canonical fixture is an object");
    let mut keys: Vec<&str> = root.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "budget",
            "change",
            "claim_family",
            "claim_id",
            "condition_binding",
            "declared_grade",
            "evidence_level",
            "expires_at",
            "feedback_from_claim_ids",
            "intervention_id",
            "iteration_outcome",
            "loop_context_digest",
            "loop_id",
            "measured_at",
            "profile",
            "schema_version",
            "splits",
            "verifier",
        ]
    );

    let canonical_properties = def(&schema, "canonical_claim")["properties"]
        .as_object()
        .expect("canonical properties is an object");
    for key in root.keys() {
        assert!(
            canonical_properties.contains_key(key),
            "canonical fixture field `{key}` is not declared by $defs/canonical_claim"
        );
    }

    let budget = fixture["budget"]
        .as_object()
        .expect("canonical fixture budget is an object");
    let mut budget_keys: Vec<&str> = budget.keys().map(String::as_str).collect();
    budget_keys.sort();
    assert_eq!(
        budget_keys,
        vec![
            "design_match",
            "run_count",
            "seed_namespace",
            "seeds",
            "usage_match",
        ]
    );
    let canonical_budget = def(&schema, "canonical_budget");
    let canonical_budget_properties = canonical_budget["properties"]
        .as_object()
        .expect("canonical budget properties is an object");
    for key in budget.keys() {
        assert!(
            canonical_budget_properties.contains_key(key),
            "canonical fixture budget field `{key}` is not declared by $defs/canonical_budget"
        );
    }

    // `design_match` is a string enum in the canonical target and a boolean on
    // the active root; `usage_match` also gains canonical values. The fixture
    // must use the canonical values, so this is the schema-level assertion the
    // checker-neutral fixture cannot make.
    let design_match = budget["design_match"]
        .as_str()
        .expect("canonical design_match is a string");
    let canonical_design = allowed_values(&canonical_budget_properties["design_match"]);
    assert!(
        canonical_design
            .iter()
            .any(|value| value.as_str() == design_match),
        "design_match `{design_match}` is outside the canonical enum {canonical_design:?}"
    );
    assert_eq!(
        canonical_budget_properties["design_match"]["type"],
        json!("string")
    );
    assert_eq!(
        def(&schema, "budget_active")["properties"]["design_match"]["type"],
        json!("boolean")
    );

    let usage_match = budget["usage_match"]
        .as_str()
        .expect("canonical usage_match is a string");
    let canonical_usage = allowed_values(&canonical_budget_properties["usage_match"]);
    assert!(
        canonical_usage
            .iter()
            .any(|value| value.as_str() == usage_match),
        "usage_match `{usage_match}` is outside the canonical enum {canonical_usage:?}"
    );
    let active_usage = allowed_values(&def(&schema, "budget_active")["properties"]["usage_match"]);
    assert!(
        !active_usage
            .iter()
            .any(|value| value.as_str() == usage_match),
        "usage_match `{usage_match}` must not be an active-root value"
    );

    // The canonical fixture is canonical-only: the checker still enforces the
    // active root, which rejects the canonical budget values.
    let error = res1_check::check_value("<canonical>", &fixture)
        .expect_err("the active-root checker must reject canonical budget enums");
    assert!(
        error.to_string().contains("/budget/"),
        "unexpected canonical fixture error: {error}"
    );
}

#[test]
fn canonical_loop_fixture_is_checker_neutral() {
    // The active root does not declare the loop fields and the checker ignores
    // the ones it does not read, so this asserts checker neutrality: it must
    // not be read as "the active root schema validates the system fixture".
    // The system fixture deliberately keeps the active-root budget form, which
    // is why the separate canonical fixture exists for canonical-schema shape.
    let neutral_budget = system_fixture()["budget"].clone();
    assert!(
        neutral_budget["design_match"].is_boolean(),
        "the checker-neutral fixture keeps the active boolean design_match"
    );
    assert!(
        matches!(
            neutral_budget["usage_match"].as_str(),
            Some("known" | "unknown")
        ),
        "the checker-neutral fixture keeps the active usage_match values"
    );
    let base_report = check_fixture(&fixture());
    assert!(
        base_report.valid,
        "the base C1 fixture must stay valid: {:?}",
        base_report.findings
    );
    let report = check_fixture(&system_fixture());
    assert!(
        report.valid,
        "expected valid=true for the system fixture; findings: {:?}",
        report.findings
    );
    assert_eq!(report.claim_family, "improvement");
    assert_eq!(report.profile, "full");
    assert_eq!(report.declared_grade, "C1");
    assert_eq!(report.effective_grade, "C1");
    assert!(
        report.findings.is_empty(),
        "expected no findings: {:?}",
        report.findings
    );
    assert_eq!(report.caps.len(), 1, "caps: {:?}", report.caps);
    assert_eq!(report.caps[0].dimension, "profile");
    assert_eq!(report.caps[0].cap, "C3");
    assert_eq!(
        report.request_digest, base_report.request_digest,
        "schema-only loop fields must not change request_digest"
    );
    assert_eq!(report.defeater_summary, DefeaterSummary::default());
    assert_eq!(report.lineage.generation, 0);
    assert!(!report.lineage.parent_resolved);
    assert_eq!(report.lineage.parent_claim_id, None);
}

#[test]
fn canonical_loop_pending_status_is_registered() {
    assert_eq!(
        X_ORSI_STATUS_VALUES.len(),
        6,
        "the status vocabulary stays at six values; pending_m3 (RD-04) is not signed"
    );
    for expected in [
        "active_required",
        "opt_in_s2",
        "pending_s2",
        "pending_m2",
        "pending_owner_signature",
        "deprecated_alias",
    ] {
        assert!(
            X_ORSI_STATUS_VALUES.contains(&expected),
            "status list is missing `{expected}`"
        );
    }

    let schema = schema();
    let mut statuses = Vec::new();
    collect_statuses(&schema, &mut statuses);
    for status in &statuses {
        assert!(
            X_ORSI_STATUS_VALUES.contains(&status.as_str()),
            "unknown x-orsi-status `{status}`"
        );
    }
    assert!(
        !statuses.iter().any(|status| status == "pending_m3"),
        "pending_m3 must not appear until RD-04 is signed"
    );
    for name in ["iteration_outcome", "condition_binding"] {
        assert_eq!(def(&schema, name)["x-orsi-status"], json!("pending_m2"));
    }
}

fn assert_keys_declared(label: &str, node: &Value, object: &Map<String, Value>) {
    let declared = node["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("{label} declares properties"));
    for key in object.keys() {
        assert!(
            declared.contains_key(key),
            "{label}: fixture field `{key}` is not declared by the active schema"
        );
    }
}

#[test]
fn c2_anchor_fixture_matches_active_root_and_checker() {
    let schema = schema();
    let fixture = c2_anchor_fixture();
    let root = fixture.as_object().expect("fixture is an object");
    let mut keys: Vec<&str> = root.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "anchor",
            "budget",
            "change",
            "claim_family",
            "claim_id",
            "declared_grade",
            "evidence_level",
            "expires_at",
            "measured_at",
            "profile",
            "schema_version",
            "splits",
            "verifier",
        ]
    );
    assert_eq!(keys.len(), 13);
    assert_eq!(fixture["schema_version"], json!("res1-claim-1"));
    assert_eq!(fixture["claim_id"], json!("res1-c2-anchor-fixture-001"));
    assert!(
        fixture["claim_id"]
            .as_str()
            .expect("claim id")
            .contains("fixture"),
        "the C2 claim must stay labeled as a synthetic fixture"
    );
    assert_eq!(fixture["claim_family"], json!("improvement"));
    assert_eq!(fixture["profile"], json!("full"));
    assert_eq!(fixture["declared_grade"], json!("C2"));
    // Synthetic fixture, not production C2 evidence: `production` only avoids
    // the mechanism_demo C1 cap. C2 here pins the mechanical positive path
    // only, and the gate split carries no measured_n/task_count (no gate
    // measurement).
    assert_eq!(fixture["evidence_level"], json!("production"));
    assert_eq!(
        fixture["splits"][0]["provenance_class"],
        json!("real_task"),
        "the gate split declares provenance explicitly even though no non-anchor provenance cap exists yet"
    );
    assert!(
        fixture["splits"][0].get("measured_n").is_none(),
        "the gate split must not claim a gate measurement"
    );
    assert!(
        fixture["splits"][0].get("task_count").is_none(),
        "the gate split must not claim a gate task count"
    );
    assert_eq!(fixture["measured_at"], json!("2026-11-16"));
    assert_eq!(fixture["expires_at"], json!("2027-05-16"));
    assert_eq!(fixture["change"]["generation"], json!(0));
    assert_eq!(fixture["change"]["external_anchor"], json!(false));

    let root_properties = schema["properties"]
        .as_object()
        .expect("root properties is an object");
    for key in root.keys() {
        assert!(
            root_properties.contains_key(key),
            "fixture root field `{key}` is not declared by the schema"
        );
    }
    for (name, node) in [
        ("change", def(&schema, "change")),
        ("split", def(&schema, "split")),
        ("budget_active", def(&schema, "budget_active")),
        ("verifier", def(&schema, "verifier")),
    ] {
        assert_fixture_fields_declared(name, node, &fixture);
    }

    let anchor = fixture["anchor"].as_object().expect("anchor is an object");
    let anchor_def = def(&schema, "anchor");
    assert_keys_declared("anchor", anchor_def, anchor);
    let non_inferiority = fixture["anchor"]["non_inferiority"]
        .as_object()
        .expect("non_inferiority is an object");
    let non_inferiority_def = def(&schema, "non_inferiority");
    assert_keys_declared(
        "anchor.non_inferiority",
        non_inferiority_def,
        non_inferiority,
    );
    let prereg = fixture["anchor"]["non_inferiority"]["prereg"]
        .as_object()
        .expect("prereg is an object");
    assert_keys_declared(
        "anchor.non_inferiority.prereg",
        &non_inferiority_def["properties"]["prereg"],
        prereg,
    );

    let split_def = def(&schema, "split");
    for split in fixture["splits"].as_array().expect("splits is an array") {
        let split = split.as_object().expect("split is an object");
        if let Some(receipt) = split.get("freeze_receipt").and_then(Value::as_object) {
            assert_keys_declared(
                "split.freeze_receipt",
                &split_def["properties"]["freeze_receipt"],
                receipt,
            );
        }
        if let Some(entries) = split.get("disjoint_from").and_then(Value::as_array) {
            for entry in entries {
                assert_keys_declared(
                    "split.disjoint_from[]",
                    &split_def["properties"]["disjoint_from"]["items"],
                    entry.as_object().expect("disjoint entry is an object"),
                );
            }
        }
    }

    let report = check_fixture(&fixture);
    assert!(
        report.valid,
        "expected valid=true; findings: {:?}",
        report.findings
    );
    assert_eq!(report.claim_family, "improvement");
    assert_eq!(report.profile, "full");
    assert_eq!(report.declared_grade, "C2");
    assert_eq!(report.effective_grade, "C2");
    assert!(
        report.findings.is_empty(),
        "expected no findings: {:?}",
        report.findings
    );
    let mut caps = report
        .caps
        .iter()
        .map(|cap| (cap.dimension.as_str(), cap.cap.as_str()))
        .collect::<Vec<_>>();
    caps.sort_unstable();
    assert_eq!(caps, vec![("profile", "C3"), ("verifier.vi_level", "C2")]);
    let anchor = report.anchor.as_ref().expect("anchor section is present");
    // These values are echoed from the fixture's self-reported prereg, not
    // owner-signed defaults: the checker hard-codes no 5/10/29/59 thresholds.
    assert_eq!(anchor.count, 29);
    assert_eq!(anchor.min_anchor_n, 29);
    assert_eq!(anchor.margin_pp, 10.0);
    assert_eq!(anchor.method, "exact_zero_event_upper");
    assert_eq!(anchor.rule, "point_or_upper_rejects");
    assert_eq!(anchor.status, "ok");
    assert!(anchor.caps.is_empty(), "anchor caps: {:?}", anchor.caps);
    assert_eq!(report.lineage.generation, 0);
    assert_eq!(report.lineage.parent_claim_id, None);
    assert!(!report.lineage.parent_resolved);
    assert!(report.lineage.anchor_selection_checked);
    assert_eq!(report.caveats.len(), 10);
    assert_eq!(
        report.request_digest, "92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137",
        "the C2 anchor fixture digest is pinned; editing the fixture must be a deliberate digest bump"
    );
}
