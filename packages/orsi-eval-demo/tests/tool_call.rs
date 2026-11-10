//! BFCL v3 simple tool-call suite tests: matcher semantics, deterministic
//! hash sampling, typed data errors, report shape and CLI behavior.
//!
//! All BFCL-format fixtures are synthesized in a tempdir; these tests never
//! depend on `/tmp/orsi-bfcl-v3-simple` or any checked-in gold.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use orsi_eval_demo::ledger;
use orsi_eval_demo::tool_suite::{
    self, ParameterSpec, Predictions, SchemaType, ToolCall, ToolCase, ToolSuiteOptions, match_case,
    select_ids,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_orsi-eval-demo");

struct CaseDef {
    id: &'static str,
    function: &'static str,
    properties: Value,
    required: Vec<&'static str>,
    expected: Value,
}

fn fixture_cases() -> Vec<CaseDef> {
    vec![
        CaseDef {
            id: "demo_0",
            function: "demo_triangle_area",
            properties: json!({
                "base": {"type": "integer"},
                "height": {"type": "integer"},
                "unit": {"type": "string"}
            }),
            required: vec!["base", "height"],
            expected: json!({"base": [6], "height": [4], "unit": ["m", ""]}),
        },
        CaseDef {
            id: "demo_1",
            function: "demo.math.factorial",
            properties: json!({"number": {"type": "integer"}}),
            required: vec!["number"],
            expected: json!({"number": [4]}),
        },
        CaseDef {
            id: "demo_2",
            function: "demo.math.hypot",
            properties: json!({
                "x": {"type": "integer"},
                "y": {"type": "integer"}
            }),
            required: vec!["x", "y"],
            expected: json!({"x": [3], "y": [4]}),
        },
        CaseDef {
            id: "demo_3",
            function: "demo_echo",
            properties: json!({
                "text": {"type": "string"},
                "mode": {"type": "string"}
            }),
            required: vec!["text"],
            expected: json!({"text": ["ping"], "mode": ["", "loud"]}),
        },
        CaseDef {
            id: "demo_4",
            function: "demo_is_even",
            properties: json!({"value": {"type": "boolean"}}),
            required: vec!["value"],
            expected: json!({"value": [true]}),
        },
    ]
}

fn write_dataset(dir: &Path, cases: &[CaseDef]) {
    fs::create_dir_all(dir.join("possible_answer")).expect("create dataset dirs");
    let mut questions = String::new();
    let mut answers = String::new();
    for case in cases {
        let question = json!({
            "id": case.id,
            "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
            "function": [{
                "name": case.function,
                "description": "synthesized BFCL fixture",
                "parameters": {
                    "type": "dict",
                    "properties": case.properties,
                    "required": case.required
                }
            }]
        });
        questions.push_str(&serde_json::to_string(&question).expect("question JSON"));
        questions.push('\n');

        let mut ground_truth = serde_json::Map::new();
        ground_truth.insert(case.function.to_string(), case.expected.clone());
        let answer = json!({
            "id": case.id,
            "ground_truth": [Value::Object(ground_truth)]
        });
        answers.push_str(&serde_json::to_string(&answer).expect("answer JSON"));
        answers.push('\n');
    }
    fs::write(dir.join("BFCL_v3_simple.json"), questions).expect("write questions");
    fs::write(dir.join("possible_answer/BFCL_v3_simple.json"), answers).expect("write answers");
}

fn write_predictions(path: &Path, lines: &[Value]) {
    let mut text = String::new();
    for line in lines {
        text.push_str(&serde_json::to_string(line).expect("prediction JSON"));
        text.push('\n');
    }
    fs::write(path, text).expect("write predictions");
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn write_sha256sums(dir: &Path) {
    let questions = fs::read(dir.join(tool_suite::QUESTIONS_FILE)).expect("read questions");
    let answers = fs::read(dir.join(tool_suite::ANSWERS_FILE)).expect("read answers");
    let text = format!(
        "{}  {}\n{}  {}\n",
        sha256_hex(&questions),
        tool_suite::QUESTIONS_FILE,
        sha256_hex(&answers),
        tool_suite::ANSWERS_FILE
    );
    fs::write(dir.join(tool_suite::SHA256SUMS_FILE), text).expect("write checksums");
}

fn correct_demo_0() -> Value {
    json!({
        "id": "demo_0",
        "calls": [{
            "name": "demo_triangle_area",
            "arguments": {"base": 6, "height": 4}
        }]
    })
}

fn run_tool(dataset: &Path, predictions: &Path, extra: &[&str]) -> Output {
    let mut args = vec![
        "--tool-suite".to_string(),
        "--bfcl-data".to_string(),
        dataset.display().to_string(),
        "--predictions".to_string(),
        predictions.display().to_string(),
    ];
    args.extend(extra.iter().map(|value| value.to_string()));
    Command::new(BIN)
        .args(&args)
        .output()
        .expect("run orsi-eval-demo")
}

fn parse_stdout(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON: {error}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn matcher_case(function: &str, required: &[&str], expected: &[(&str, Vec<Value>)]) -> ToolCase {
    matcher_case_with_schema(function, &[], required, expected)
}

fn spec(kind: SchemaType) -> ParameterSpec {
    ParameterSpec {
        kind,
        item_kind: None,
    }
}

fn spec_items(kind: SchemaType, item: SchemaType) -> ParameterSpec {
    ParameterSpec {
        kind,
        item_kind: Some(item),
    }
}

fn matcher_case_with_schema(
    function: &str,
    schema: &[(&str, ParameterSpec)],
    required: &[&str],
    expected: &[(&str, Vec<Value>)],
) -> ToolCase {
    ToolCase {
        id: "case".to_string(),
        function_name: function.to_string(),
        answer_function_name: function.to_string(),
        schema: schema
            .iter()
            .map(|(parameter, spec)| (parameter.to_string(), *spec))
            .collect(),
        required: required.iter().map(|value| value.to_string()).collect(),
        expected: expected
            .iter()
            .map(|(parameter, alternatives)| (parameter.to_string(), alternatives.clone()))
            .collect(),
    }
}

fn call(function: &str, arguments: &[(&str, Value)]) -> ToolCall {
    ToolCall {
        name: function.to_string(),
        arguments: arguments
            .iter()
            .map(|(parameter, value)| (parameter.to_string(), value.clone()))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn matcher_accepts_alternatives() {
    let case = matcher_case(
        "demo_triangle_area",
        &["base", "height"],
        &[
            ("base", vec![json!(6)]),
            ("height", vec![json!(4)]),
            ("unit", vec![json!("m"), json!("")]),
        ],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_triangle_area",
            &[
                ("base", json!(6)),
                ("height", json!(4)),
                ("unit", json!("m")),
            ],
        )],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(outcome.deviations.is_empty());
}

#[test]
fn matcher_rejects_numeric_string_for_integer_schema() {
    let case = matcher_case_with_schema(
        "demo.math.factorial",
        &[("number", spec(SchemaType::Integer))],
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo.math.factorial", &[("number", json!("4"))])],
    );
    assert!(!outcome.passed, "numeric strings are not integers");
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("did not match an alternative")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_unknown_schema_keeps_numeric_string_fallback() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo.math.factorial", &[("number", json!("4"))])],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("numeric string")),
        "deviations: {:?}",
        outcome.deviations
    );
}

#[test]
fn matcher_rejects_wrong_value() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo.math.factorial", &[("number", json!(6))])],
    );
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("number")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_allows_missing_optional_with_empty_alternative() {
    let case = matcher_case(
        "demo_triangle_area",
        &["base", "height"],
        &[
            ("base", vec![json!(6)]),
            ("height", vec![json!(4)]),
            ("unit", vec![json!("m"), json!("")]),
        ],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_triangle_area",
            &[("base", json!(6)), ("height", json!(4))],
        )],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);

    let strict = matcher_case(
        "demo_echo",
        &["text"],
        &[("text", vec![json!("ping")]), ("mode", vec![json!("loud")])],
    );
    let outcome = match_case(&strict, &[call("demo_echo", &[("text", json!("ping"))])]);
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("missing optional")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_missing_required() {
    let case = matcher_case(
        "demo_triangle_area",
        &["base", "height"],
        &[("base", vec![json!(6)]), ("height", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo_triangle_area", &[("height", json!(4))])],
    );
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("missing required argument: `base`")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_extra_arguments() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo.math.factorial",
            &[("number", json!(4)), ("base", json!(2))],
        )],
    );
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("unexpected argument: `base`")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_wrong_function() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(&case, &[call("demo.math.hypot", &[("number", json!(4))])]);
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("function name mismatch")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_multiple_calls() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[
            call("demo.math.factorial", &[("number", json!(4))]),
            call("demo.math.factorial", &[("number", json!(4))]),
        ],
    );
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("found 2")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_zero_calls() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(&case, &[]);
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("found 0")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_array_against_scalar_alternative() {
    let case = matcher_case(
        "demo.math.factorial",
        &["number"],
        &[("number", vec![json!(4)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo.math.factorial", &[("number", json!([5]))])],
    );
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("did not match an alternative")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_accepts_array_alternative() {
    let case = matcher_case_with_schema(
        "demo_sum",
        &[("values", spec(SchemaType::Array))],
        &["values"],
        &[("values", vec![json!([1, 2, 3])])],
    );
    let outcome = match_case(&case, &[call("demo_sum", &[("values", json!([1, 2, 3]))])]);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(outcome.deviations.is_empty());
}

#[test]
fn matcher_rejects_array_with_different_order() {
    let case = matcher_case_with_schema(
        "demo_sum",
        &[("values", spec(SchemaType::Array))],
        &["values"],
        &[("values", vec![json!([1, 2, 3])])],
    );
    let outcome = match_case(&case, &[call("demo_sum", &[("values", json!([3, 2, 1]))])]);
    assert!(!outcome.passed);
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("did not match an alternative")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn matcher_rejects_array_with_different_length() {
    let case = matcher_case_with_schema(
        "demo_sum",
        &[("values", spec(SchemaType::Array))],
        &["values"],
        &[("values", vec![json!([1, 2])])],
    );
    let outcome = match_case(&case, &[call("demo_sum", &[("values", json!([1, 2, 3]))])]);
    assert!(!outcome.passed);
}

#[test]
fn matcher_accepts_dict_per_key_alternative() {
    let case = matcher_case_with_schema(
        "demo_lookup",
        &[("options", spec(SchemaType::Dict))],
        &["options"],
        &[("options", vec![json!({"limit": [5], "filter": ["open"]})])],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_lookup",
            &[("options", json!({"filter": "open", "limit": 5}))],
        )],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("dict per-key")),
        "deviations: {:?}",
        outcome.deviations
    );
}

#[test]
fn matcher_rejects_dict_literal_per_key_lists() {
    // The literal possible_answer shape is a dict of key to allowed-value list;
    // feeding it back as a candidate is not a schema-valid dict value.
    let case = matcher_case_with_schema(
        "demo_lookup",
        &[("options", spec(SchemaType::Dict))],
        &["options"],
        &[("options", vec![json!({"limit": [5], "filter": ["open"]})])],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_lookup",
            &[("options", json!({"limit": [5], "filter": ["open"]}))],
        )],
    );
    assert!(!outcome.passed);
}

#[test]
fn matcher_rejects_dict_key_difference() {
    let case = matcher_case_with_schema(
        "demo_lookup",
        &[("options", spec(SchemaType::Dict))],
        &["options"],
        &[("options", vec![json!({"limit": [5], "filter": ["open"]})])],
    );
    let extra = match_case(
        &case,
        &[call(
            "demo_lookup",
            &[(
                "options",
                json!({"limit": 5, "filter": "open", "extra": true}),
            )],
        )],
    );
    assert!(!extra.passed);
    let renamed = match_case(
        &case,
        &[call(
            "demo_lookup",
            &[("options", json!({"limit": 5, "mode": "open"}))],
        )],
    );
    assert!(!renamed.passed);
    let missing = match_case(
        &case,
        &[call("demo_lookup", &[("options", json!({"limit": 5}))])],
    );
    assert!(!missing.passed, "missing non-optional dict key must fail");
}

#[test]
fn matcher_allows_missing_dict_key_with_empty_alternative() {
    let case = matcher_case_with_schema(
        "demo_lookup",
        &[("options", spec(SchemaType::Dict))],
        &["options"],
        &[(
            "options",
            vec![json!({"limit": [5], "filter": ["open", ""]})],
        )],
    );
    let outcome = match_case(
        &case,
        &[call("demo_lookup", &[("options", json!({"limit": 5}))])],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
}

#[test]
fn matcher_rejects_dict_value_difference() {
    let case = matcher_case_with_schema(
        "demo_lookup",
        &[("options", spec(SchemaType::Dict))],
        &["options"],
        &[("options", vec![json!({"limit": [5], "filter": ["open"]})])],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_lookup",
            &[("options", json!({"limit": 5, "filter": "closed"}))],
        )],
    );
    assert!(!outcome.passed);
}

#[test]
fn matcher_accepts_list_of_dicts_per_key_alternative() {
    let expected =
        json!([{"field": ["age"], "value": ["25"]}, {"field": ["job"], "value": ["engineer"]}]);
    let case = matcher_case_with_schema(
        "demo_query",
        &[(
            "conditions",
            spec_items(SchemaType::Array, SchemaType::Dict),
        )],
        &["conditions"],
        &[("conditions", vec![expected])],
    );
    let outcome = match_case(
        &case,
        &[call(
            "demo_query",
            &[(
                "conditions",
                json!([
                    {"field": "age", "value": "25"},
                    {"field": "job", "value": "engineer"}
                ]),
            )],
        )],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("list-of-dicts per-key")),
        "deviations: {:?}",
        outcome.deviations
    );
}

#[test]
fn matcher_rejects_list_of_dicts_literal_per_key_lists() {
    let expected = json!([{"field": ["age"], "value": ["25"]}]);
    let case = matcher_case_with_schema(
        "demo_query",
        &[(
            "conditions",
            spec_items(SchemaType::Array, SchemaType::Dict),
        )],
        &["conditions"],
        &[("conditions", vec![expected])],
    );
    let literal = match_case(
        &case,
        &[call(
            "demo_query",
            &[("conditions", json!([{"field": ["age"], "value": ["25"]}]))],
        )],
    );
    assert!(!literal.passed);
    let wrong_length = match_case(
        &case,
        &[call(
            "demo_query",
            &[(
                "conditions",
                json!([{"field": "age", "value": "25"}, {"field": "job", "value": "x"}]),
            )],
        )],
    );
    assert!(!wrong_length.passed);
}

#[test]
fn matcher_accepts_nested_object_with_unknown_schema() {
    let expected = json!({
        "items": [{"id": 1, "tags": ["a", "b"]}, {"id": 2}],
        "active": true
    });
    let case = matcher_case("demo_batch", &["payload"], &[("payload", vec![expected])]);
    let outcome = match_case(
        &case,
        &[call(
            "demo_batch",
            &[(
                "payload",
                json!({
                    "items": [{"id": 1, "tags": ["a", "b"]}, {"id": 2}],
                    "active": true
                }),
            )],
        )],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(outcome.deviations.is_empty());
}

#[test]
fn matcher_rejects_numeric_string_inside_standard_array() {
    let case = matcher_case_with_schema(
        "demo_sum",
        &[("values", spec_items(SchemaType::Array, SchemaType::Integer))],
        &["values"],
        &[("values", vec![json!([1, 2.5])])],
    );
    let outcome = match_case(
        &case,
        &[call("demo_sum", &[("values", json!(["1", "2.5"]))])],
    );
    assert!(!outcome.passed);
}

#[test]
fn matcher_accepts_null_alternative() {
    let case = matcher_case("demo_clear", &["value"], &[("value", vec![json!(null)])]);
    let outcome = match_case(&case, &[call("demo_clear", &[("value", json!(null))])]);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(outcome.deviations.is_empty());
}

#[test]
fn matcher_rejects_scalar_against_null() {
    let case = matcher_case("demo_clear", &["value"], &[("value", vec![json!(null)])]);
    let outcome = match_case(&case, &[call("demo_clear", &[("value", json!("null"))])]);
    assert!(!outcome.passed);
}

#[test]
fn matcher_accepts_boolean_alternative() {
    let case = matcher_case_with_schema(
        "demo_toggle",
        &[("enabled", spec(SchemaType::Boolean))],
        &["enabled"],
        &[("enabled", vec![json!(true)])],
    );
    let outcome = match_case(&case, &[call("demo_toggle", &[("enabled", json!(true))])]);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    let wrong = match_case(&case, &[call("demo_toggle", &[("enabled", json!(false))])]);
    assert!(!wrong.passed);
}

#[test]
fn matcher_accepts_array_alternative_among_scalars() {
    let case = matcher_case(
        "demo_mixed",
        &["value"],
        &[("value", vec![json!("none"), json!([1, 2])])],
    );
    let outcome = match_case(&case, &[call("demo_mixed", &[("value", json!([1, 2]))])]);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
}

#[test]
fn matcher_accepts_official_string_standardization() {
    for candidate in ["BRAZIL", "Brazil", "Brazil.", " Brazil "] {
        let case = matcher_case_with_schema(
            "demo_country",
            &[("country", spec(SchemaType::String))],
            &["country"],
            &[("country", vec![json!("Brazil")])],
        );
        let outcome = match_case(
            &case,
            &[call("demo_country", &[("country", json!(candidate))])],
        );
        assert!(
            outcome.passed,
            "candidate {candidate:?} reasons: {:?}",
            outcome.reasons
        );
    }
    let case = matcher_case_with_schema(
        "demo_country",
        &[("country", spec(SchemaType::String))],
        &["country"],
        &[("country", vec![json!("Brazil")])],
    );
    let outcome = match_case(
        &case,
        &[call("demo_country", &[("country", json!("BRAZIL"))])],
    );
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("standardize_string")),
        "deviations: {:?}",
        outcome.deviations
    );
}

#[test]
fn matcher_rejects_number_for_string_schema() {
    let case = matcher_case_with_schema(
        "demo_country",
        &[("year", spec(SchemaType::String))],
        &["year"],
        &[("year", vec![json!("2022")])],
    );
    let outcome = match_case(&case, &[call("demo_country", &[("year", json!(2022))])]);
    assert!(!outcome.passed);
}

#[test]
fn matcher_rejects_float_for_integer_schema() {
    let case = matcher_case_with_schema(
        "demo_prime",
        &[("number", spec(SchemaType::Integer))],
        &["number"],
        &[("number", vec![json!(450)])],
    );
    let outcome = match_case(&case, &[call("demo_prime", &[("number", json!(450.0))])]);
    assert!(!outcome.passed);
}

#[test]
fn matcher_accepts_int_for_float_schema_with_deviation() {
    let case = matcher_case_with_schema(
        "demo_emissions",
        &[("fuel_efficiency", spec(SchemaType::Float))],
        &["fuel_efficiency"],
        &[("fuel_efficiency", vec![json!(25.0)])],
    );
    let outcome = match_case(
        &case,
        &[call("demo_emissions", &[("fuel_efficiency", json!(25))])],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("int-to-float")),
        "deviations: {:?}",
        outcome.deviations
    );
}

#[test]
fn matcher_rejects_empty_string_for_non_string_schema() {
    for (kind, expected) in [
        (SchemaType::Boolean, json!(true)),
        (SchemaType::Integer, json!(0)),
        (SchemaType::Array, json!([1])),
    ] {
        let case = matcher_case_with_schema(
            "demo_optional",
            &[("value", spec(kind))],
            &["value"],
            &[("value", vec![expected, json!("")])],
        );
        let outcome = match_case(&case, &[call("demo_optional", &[("value", json!(""))])]);
        assert!(
            !outcome.passed,
            "empty string must not match schema {kind:?}: {:?}",
            outcome.reasons
        );
    }
}

#[test]
fn matcher_accepts_empty_string_for_string_schema() {
    let case = matcher_case_with_schema(
        "demo_empty_string",
        &[("value", spec(SchemaType::String))],
        &["value"],
        &[("value", vec![json!("")])],
    );
    let outcome = match_case(&case, &[call("demo_empty_string", &[("value", json!(""))])]);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
}

#[test]
fn matcher_keeps_large_integers_exact() {
    let case = matcher_case(
        "demo_big",
        &["value"],
        &[("value", vec![json!(9007199254740993_u64)])],
    );
    let float_candidate = match_case(
        &case,
        &[call("demo_big", &[("value", json!(9007199254740992.0))])],
    );
    assert!(
        !float_candidate.passed,
        "distinct integers above 2^53 must not compare equal through f64"
    );
    let integer_case = matcher_case(
        "demo_big",
        &["value"],
        &[("value", vec![json!(9007199254740992_u64)])],
    );
    let exact = match_case(
        &integer_case,
        &[call("demo_big", &[("value", json!(9007199254740992_u64))])],
    );
    assert!(exact.passed);

    let numeric_string_case = matcher_case(
        "demo_big_str",
        &["value"],
        &[("value", vec![json!(9007199254740993_u64)])],
    );
    let exact_string = match_case(
        &numeric_string_case,
        &[call(
            "demo_big_str",
            &[("value", json!("9007199254740993"))],
        )],
    );
    assert!(exact_string.passed);
    let rounded_string = match_case(
        &numeric_string_case,
        &[call(
            "demo_big_str",
            &[("value", json!("9007199254740992"))],
        )],
    );
    assert!(
        !rounded_string.passed,
        "numeric-string comparison must not collapse distinct integers above 2^53"
    );
}

#[test]
fn matcher_uses_schema_name_and_accepts_underscore_form() {
    let case = matcher_case_with_schema(
        "restaurant_search.find_closest",
        &[("location", spec(SchemaType::String))],
        &["location"],
        &[("location", vec![json!("Boston")])],
    );
    let dotted = match_case(
        &case,
        &[call(
            "restaurant_search.find_closest",
            &[("location", json!("Boston"))],
        )],
    );
    assert!(dotted.passed, "reasons: {:?}", dotted.reasons);
    let underscored = match_case(
        &case,
        &[call(
            "restaurant_search_find_closest",
            &[("location", json!("Boston"))],
        )],
    );
    assert!(underscored.passed, "reasons: {:?}", underscored.reasons);
    assert!(
        underscored
            .deviations
            .iter()
            .any(|deviation| deviation.contains("dotted-to-underscore")),
        "deviations: {:?}",
        underscored.deviations
    );
    let short_answer_name = match_case(
        &case,
        &[call("find_closest", &[("location", json!("Boston"))])],
    );
    assert!(
        !short_answer_name.passed,
        "the possible_answer short name must not replace the schema name"
    );
}

#[test]
fn sampling_is_deterministic_for_same_seed() {
    let ids: Vec<String> = (0..16).map(|index| format!("case_{index}")).collect();
    let first = select_ids(ids.iter().map(String::as_str), 5, 7).expect("sample");
    let second = select_ids(ids.iter().map(String::as_str), 5, 7).expect("sample");
    assert_eq!(first, second);
    assert_eq!(first.len(), 5);
    for id in &first {
        assert!(ids.contains(id));
    }
}

#[test]
fn sampling_matches_documented_hash_order() {
    let ids: Vec<String> = (0..4).map(|index| format!("case_{index}")).collect();
    let selected = select_ids(ids.iter().map(String::as_str), 4, 7).expect("sample");
    assert_eq!(selected, ["case_1", "case_0", "case_3", "case_2"]);
}

#[test]
fn sampling_changes_with_different_seed() {
    let ids: Vec<String> = (0..16).map(|index| format!("case_{index}")).collect();
    let first = select_ids(ids.iter().map(String::as_str), 5, 7).expect("sample");
    let second = select_ids(ids.iter().map(String::as_str), 5, 8).expect("sample");
    assert_ne!(first, second);
    let all = select_ids(ids.iter().map(String::as_str), 100, 7).expect("sample");
    assert_eq!(all.len(), ids.len());
}

#[test]
fn cli_missing_bfcl_data_dir_is_error() {
    let temp = TempDir::new().expect("tempdir");
    let missing = temp.path().join("missing");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write predictions");
    let output = run_tool(&missing, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("does not exist"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_missing_required_files_is_error() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    fs::create_dir_all(&dataset).expect("create dataset dir");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("required BFCL file does not exist"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_bad_ground_truth_line_reports_line_and_writes_no_report() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let answers = dataset.join("possible_answer/BFCL_v3_simple.json");
    let mut file = OpenOptions::new()
        .append(true)
        .open(&answers)
        .expect("open answers");
    writeln!(file, "not json").expect("append bad line");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write predictions");
    let out = temp.path().join("report.json");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--out", out.to_str().expect("path")],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(":6:"),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        !out.exists(),
        "a failed measurement must not write a report"
    );
}

#[test]
fn cli_missing_predictions_file_is_error() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let missing = temp.path().join("missing.jsonl");
    let output = run_tool(&dataset, &missing, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("does not exist"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_bad_predictions_line_is_error() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "{bad line\n").expect("write predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("invalid JSONL"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn predictions_missing_id_means_empty_calls() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(&dataset, &predictions, &["--json", "--sample", "30"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 1);
    let results = report["results"].as_array().expect("results array");
    let demo_1 = results
        .iter()
        .find(|result| result["id"] == "demo_1")
        .expect("demo_1 result");
    assert_eq!(demo_1["calls"], 0);
    assert_eq!(demo_1["passed"], false);
}

#[test]
fn report_c1_when_candidate_gain_is_positive() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["schema_version"], "res0-tool-call-2");
    assert_eq!(report["baseline"]["passed"], 0);
    assert_eq!(report["baseline"]["total"], 5);
    assert_eq!(report["candidate"]["passed"], 1);
    assert_eq!(report["candidate"]["total"], 5);
    assert_eq!(report["gain"], 1);
    assert_eq!(report["claim_grade"], "C1");
    assert_eq!(report["decision"], "ACCEPT");
    assert_eq!(report["sample"]["requested"], 30);
    assert_eq!(report["sample"]["selected"], 5);
    assert_eq!(report["sample"]["seed"], 7);
    assert_eq!(report["sample"]["ids"].as_array().unwrap().len(), 5);
    assert_eq!(report["sample"]["coverage"], 1.0);
    assert!(report.get("anchor").is_none());
    assert!(report.get("transfer").is_none());
    let serialized = serde_json::to_string(&report).expect("serialize");
    assert!(!serialized.contains("\"C2\""));
    assert!(!serialized.contains("\"C3\""));
}

#[test]
fn report_c0_when_candidate_gain_is_zero() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 0);
    assert_eq!(report["gain"], 0);
    assert_eq!(report["claim_grade"], "C0");
    assert_eq!(report["decision"], "REJECT");
}

#[test]
fn report_json_shape_and_defaults() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["dataset"]["name"], "BFCL v3 simple");
    assert_eq!(report["dataset"]["revision"], Value::Null);
    assert_eq!(report["dataset"]["sha256sums_verified"], Value::Null);
    assert_eq!(report["dataset"]["pin_verified"], false);
    assert_eq!(
        report["dataset"]["pinned_revision"],
        tool_suite::PINNED_REVISION
    );
    for hash in [
        &report["dataset"]["questions_sha256"],
        &report["dataset"]["possible_answer_sha256"],
    ] {
        let hash = hash.as_str().expect("hash string");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|character| character.is_ascii_hexdigit()));
    }
    assert_eq!(report["gold_visibility"], "repo_external");
    assert_eq!(report["candidate_authoring"], "hand_written");
    assert_eq!(report["candidate_id"], Value::Null);
    assert_eq!(
        report["predictions_sha256"].as_str().expect("digest").len(),
        64
    );
    assert_eq!(report["contamination_status"], "public_no_sealed");
    assert_eq!(report["verifier"], "derived_expected_call_match");
    assert!(
        !report["caveats"].as_array().unwrap().is_empty(),
        "caveats must be present"
    );
    let caveats = report["caveats"].as_array().unwrap();
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("sha256(id + 0x00 + decimal seed)"))),
        "sampling caveat must state the zero-byte delimiter: {caveats:?}"
    );
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("standardize_string"))),
        "caveats must describe the official string normalization: {caveats:?}"
    );
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("derived-matcher reachability"))),
        "caveats must use derived-matcher reachability terms: {caveats:?}"
    );
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("derived oracle self-check"))),
        "caveats must describe the two derived oracles: {caveats:?}"
    );
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("not the official BFCL AST checker"))),
        "caveats must deny official-checker status: {caveats:?}"
    );
    assert!(report["deviations"].is_array());
    assert!(report["results"].is_array());
    assert_eq!(report["sample"]["available"], 5);
    assert_eq!(report["sample"]["inexpressible"], 0);
    assert_eq!(report["sample"]["reachable"], 5);
    assert_eq!(report["dataset"]["expressible_cases"], 5);
    assert_eq!(report["oracle"]["round_trip_total"], 5);
    assert_eq!(report["oracle"]["official_valid_total"], 5);
    assert_eq!(report["oracle"]["official_valid_passed"], 5);
    assert_eq!(report["oracle"]["semantic_mismatch_cases"], 0);
    for result in report["results"].as_array().unwrap() {
        assert_eq!(result["expressible"], true);
    }
}

#[test]
fn candidate_authoring_flag_is_reported() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--candidate-authoring", "saved_predictions"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate_authoring"], "saved_predictions");
}

#[test]
fn candidate_id_and_predictions_digest_are_reported() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--candidate-id", "caller-a"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate_id"], "caller-a");
    let bytes = fs::read(&predictions).expect("read predictions");
    assert_eq!(report["predictions_sha256"], sha256_hex(&bytes));
}

#[test]
fn gold_data_directory_inside_repository_is_rejected() {
    let temp = TempDir::new_in(env!("CARGO_MANIFEST_DIR")).expect("tempdir in crate");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("resolves inside the repository"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn sha256sums_mismatch_is_error_and_writes_no_report() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let zeros = "0".repeat(64);
    fs::write(
        dataset.join(tool_suite::SHA256SUMS_FILE),
        format!(
            "{zeros}  {}\n{zeros}  {}\n",
            tool_suite::QUESTIONS_FILE,
            tool_suite::ANSWERS_FILE
        ),
    )
    .expect("write bad checksums");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let out = temp.path().join("report.json");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--out", out.to_str().expect("path")],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("checksum mismatch"),
        "stderr: {}",
        stderr(&output)
    );
    assert!(!out.exists(), "a checksum failure must not write a report");
}

#[test]
fn matching_sha256sums_is_verified_but_synthetic_data_stays_unpinned() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    write_sha256sums(&dataset);
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["dataset"]["sha256sums_verified"], true);
    assert_eq!(report["dataset"]["pin_verified"], false);
    let caveats = report["caveats"].as_array().unwrap();
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("do not match the pinned"))),
        "unpinned data must be caveated: {caveats:?}"
    );
}

#[test]
fn array_alternative_is_expressible_and_counted() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(
        &dataset,
        &[
            CaseDef {
                id: "demo_scalar",
                function: "demo_scalar_tool",
                properties: json!({"count": {"type": "integer"}}),
                required: vec!["count"],
                expected: json!({"count": [3]}),
            },
            CaseDef {
                id: "demo_array",
                function: "demo_array_tool",
                properties: json!({"items": {"type": "array"}}),
                required: vec!["items"],
                expected: json!({"items": [[1, 2]]}),
            },
        ],
    );
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "demo_array",
            "calls": [{"name": "demo_array_tool", "arguments": {"items": [1, 2]}}]
        })],
    );
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--sample", "10", "--seed", "1"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["dataset"]["expressible_cases"], 2);
    assert_eq!(report["sample"]["inexpressible"], 0);
    assert_eq!(report["sample"]["reachable"], 2);
    assert_eq!(report["candidate"]["passed"], 1);
    let array_result = report["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["id"] == "demo_array")
        .expect("array result");
    assert_eq!(array_result["expressible"], true);
    assert_eq!(array_result["passed"], true);
    assert!(
        report["caveats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|caveat| caveat
                .as_str()
                .is_some_and(|text| text.contains("derived-matcher reachability"))),
        "reachability caveat missing"
    );
}

#[test]
fn empty_alternatives_are_marked_inexpressible() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(
        &dataset,
        &[
            CaseDef {
                id: "demo_scalar",
                function: "demo_scalar_tool",
                properties: json!({"count": {"type": "integer"}}),
                required: vec!["count"],
                expected: json!({"count": [3]}),
            },
            CaseDef {
                id: "demo_empty",
                function: "demo_empty_tool",
                properties: json!({"items": {"type": "array"}}),
                required: vec!["items"],
                expected: json!({"items": []}),
            },
        ],
    );
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "demo_empty",
            "calls": [{"name": "demo_empty_tool", "arguments": {"items": []}}]
        })],
    );
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--sample", "10", "--seed", "1"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["dataset"]["expressible_cases"], 1);
    assert_eq!(report["sample"]["inexpressible"], 1);
    assert_eq!(report["sample"]["reachable"], 1);
    let empty_result = report["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["id"] == "demo_empty")
        .expect("empty result");
    assert_eq!(empty_result["expressible"], false);
    assert_eq!(empty_result["passed"], false);
    assert!(
        report["caveats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|caveat| caveat
                .as_str()
                .is_some_and(|text| text.contains("derived-matcher reachability"))),
        "reachability caveat missing"
    );
}

#[test]
fn dataset_revision_sidecar_is_reported() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    fs::write(dataset.join("REVISION"), "bfcl-revision-test\n").expect("write revision");
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["dataset"]["revision"], "bfcl-revision-test");
}

#[test]
fn out_is_atomic_and_matches_json_stdout() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let out = temp.path().join("report.json");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--out", out.to_str().expect("path")],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let file = fs::read(&out).expect("read report");
    assert_eq!(
        file, output.stdout,
        "--json and --out must be byte-identical"
    );
    let report: Value = serde_json::from_slice(&file).expect("out JSON");
    assert_eq!(report["schema_version"], "res0-tool-call-2");
    let leftovers: Vec<PathBuf> = fs::read_dir(temp.path())
        .expect("read tempdir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(".tmp"))
        })
        .collect();
    assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
}

#[test]
fn sample_zero_is_usage_error() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write predictions");
    let output = run_tool(&dataset, &predictions, &["--sample", "0"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--sample must be at least 1"));
}

#[test]
fn tool_flags_require_tool_suite_or_run_all() {
    for args in [
        ["--bfcl-data", "/tmp/nowhere"],
        ["--candidate-id", "caller-a"],
        ["--tool-predictions", "/tmp/nowhere.jsonl"],
    ] {
        let output = Command::new(BIN).args(args).output().expect("run binary");
        assert_eq!(output.status.code(), Some(2));
        assert!(stderr(&output).contains("requires --tool-suite or --run-all"));
    }
}

#[test]
fn loader_accepts_answer_name_without_module_prefix() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    fs::create_dir_all(dataset.join("possible_answer")).expect("create dataset dirs");
    let question = json!({
        "id": "demo_module_prefix",
        "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
        "function": [{
            "name": "demo_tools.lookup",
            "description": "synthesized BFCL fixture",
            "parameters": {
                "type": "dict",
                "properties": {
                    "query": {"type": "string"},
                    "locale": {"type": "string"}
                },
                "required": ["query", "locale"]
            }
        }]
    });
    let answer = json!({
        "id": "demo_module_prefix",
        "ground_truth": [{"lookup": {"query": ["synthetic"], "locale": ["nb"]}}]
    });
    fs::write(
        dataset.join("BFCL_v3_simple.json"),
        format!("{}\n", serde_json::to_string(&question).unwrap()),
    )
    .expect("write questions");
    fs::write(
        dataset.join("possible_answer/BFCL_v3_simple.json"),
        format!("{}\n", serde_json::to_string(&answer).unwrap()),
    )
    .expect("write answers");
    let loaded = tool_suite::load_dataset(&dataset).expect("load dataset");
    assert_eq!(loaded.cases[0].function_name, "demo_tools.lookup");
    assert_eq!(loaded.cases[0].answer_function_name, "lookup");
    assert_eq!(loaded.cases[0].schema["query"].kind, SchemaType::String);
}

#[test]
fn dict_schema_accepts_schema_valid_predictions_and_rejects_literal_shape() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(
        &dataset,
        &[CaseDef {
            id: "demo_dict",
            function: "db_fetch_records",
            properties: json!({
                "conditions": {
                    "type": "dict",
                    "properties": {
                        "department": {"type": "string"},
                        "school": {"type": "string"}
                    }
                }
            }),
            required: vec!["conditions"],
            expected: json!({
                "conditions": [{
                    "department": ["Science"],
                    "school": ["Bluebird High School", "Bluebird HS"]
                }]
            }),
        }],
    );
    let predictions = temp.path().join("schema_valid.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "demo_dict",
            "calls": [{
                "name": "db_fetch_records",
                "arguments": {
                    "conditions": {
                        "department": "Science",
                        "school": "Bluebird High School"
                    }
                }
            }]
        })],
    );
    let output = run_tool(&dataset, &predictions, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 1);
    assert_eq!(report["oracle"]["round_trip_passed"], 0);
    assert_eq!(report["oracle"]["official_valid_passed"], 1);
    assert_eq!(report["oracle"]["semantic_mismatch_cases"], 1);
    let result = &report["results"].as_array().unwrap()[0];
    assert_eq!(result["passed"], true);
    assert!(
        result["deviations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|deviation| deviation
                .as_str()
                .is_some_and(|text| text.contains("dict per-key"))),
        "dict deviation missing: {:?}",
        result["deviations"]
    );

    let literal = temp.path().join("literal.jsonl");
    write_predictions(
        &literal,
        &[json!({
            "id": "demo_dict",
            "calls": [{
                "name": "db_fetch_records",
                "arguments": {
                    "conditions": {
                        "department": ["Science"],
                        "school": ["Bluebird High School", "Bluebird HS"]
                    }
                }
            }]
        })],
    );
    let output = run_tool(&dataset, &literal, &["--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 0);
}

#[test]
fn schema_name_is_required_while_underscore_form_is_accepted() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    fs::create_dir_all(dataset.join("possible_answer")).expect("create dataset dirs");
    let question = json!({
        "id": "demo_name",
        "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
        "function": [{
            "name": "restaurant_search.find_closest",
            "description": "synthesized BFCL fixture",
            "parameters": {
                "type": "dict",
                "properties": {"location": {"type": "string"}},
                "required": ["location"]
            }
        }]
    });
    let answer = json!({
        "id": "demo_name",
        "ground_truth": [{"find_closest": {"location": ["Boston"]}}]
    });
    fs::write(
        dataset.join("BFCL_v3_simple.json"),
        format!("{}\n", serde_json::to_string(&question).unwrap()),
    )
    .expect("write questions");
    fs::write(
        dataset.join("possible_answer/BFCL_v3_simple.json"),
        format!("{}\n", serde_json::to_string(&answer).unwrap()),
    )
    .expect("write answers");

    for (name, expected) in [
        ("restaurant_search.find_closest", true),
        ("restaurant_search_find_closest", true),
        ("find_closest", false),
    ] {
        let predictions = temp.path().join(format!("{expected}.jsonl"));
        write_predictions(
            &predictions,
            &[json!({
                "id": "demo_name",
                "calls": [{"name": name, "arguments": {"location": "Boston"}}]
            })],
        );
        let output = run_tool(&dataset, &predictions, &["--json"]);
        assert!(output.status.success(), "stderr: {}", stderr(&output));
        let report = parse_stdout(&output);
        assert_eq!(
            report["candidate"]["passed"],
            usize::from(expected),
            "name {name}: {report}"
        );
    }
}

#[test]
fn run_builds_report_from_loaded_dataset() {
    let temp = TempDir::new().expect("tempdir");
    let dataset_dir = temp.path().join("bfcl");
    write_dataset(&dataset_dir, &fixture_cases());
    let dataset = tool_suite::load_dataset(&dataset_dir).expect("load dataset");
    assert_eq!(dataset.cases.len(), 5);
    let predictions = Predictions {
        calls: [(
            "demo_2".to_string(),
            vec![call("demo.math.hypot", &[("x", json!(3)), ("y", json!(4))])],
        )]
        .into_iter()
        .collect(),
        sha256: "0".repeat(64),
    };
    let report = tool_suite::run(
        &dataset,
        &predictions,
        &ToolSuiteOptions {
            sample: 30,
            seed: 7,
            candidate_authoring: "hand_written".to_string(),
            candidate_id: None,
        },
    )
    .expect("run suite");
    assert_eq!(report.candidate.passed, 1);
    assert_eq!(report.gain, 1);
    assert_eq!(report.claim_grade.as_str(), "C1");
    assert_eq!(report.decision.as_str(), "ACCEPT");
}

#[test]
fn tool_suite_with_ledger_writes_measurement_record() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    fs::write(dataset.join("REVISION"), "bfcl-revision-test\n").expect("write revision");
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &[correct_demo_0()]);
    let ledger_path = temp.path().join("ledger.jsonl");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--ledger", ledger_path.to_str().expect("path")],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let records = ledger::read_records(&ledger_path).expect("ledger parses");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.suite, "tool");
    assert_eq!(record.case_count, 5);
    assert_eq!(record.claim_grade, "C1");
    assert_eq!(record.decision, "ACCEPT");
    assert_eq!(record.claim_scope, "tool_call_correctness_only");
    assert_eq!(record.evidence_level, "real_public_harness_smoke");
    assert_eq!(
        record.dataset_revision.as_deref(),
        Some("bfcl-revision-test")
    );
    assert_eq!(
        record.predictions_sha256.as_deref(),
        Some(sha256_hex(&fs::read(&predictions).expect("read predictions")).as_str())
    );
    assert_eq!(
        record.questions_sha256.as_deref(),
        Some(
            sha256_hex(&fs::read(dataset.join("BFCL_v3_simple.json")).expect("read questions"))
                .as_str()
        )
    );
    assert_eq!(
        record.possible_answer_sha256.as_deref(),
        Some(
            sha256_hex(
                &fs::read(dataset.join("possible_answer/BFCL_v3_simple.json"))
                    .expect("read possible answers"),
            )
            .as_str()
        )
    );
    assert_eq!(record.selected_ids.len(), 5);
    let mut sorted_ids = record.selected_ids.clone();
    sorted_ids.sort();
    assert_eq!(record.selected_ids, sorted_ids, "selected ids are sorted");
    assert_eq!(
        record.measurement_id,
        ledger::tool_measurement_id(
            record.dataset_revision.as_deref(),
            record
                .questions_sha256
                .as_deref()
                .expect("questions digest"),
            record
                .possible_answer_sha256
                .as_deref()
                .expect("possible-answer digest"),
            record.predictions_sha256.as_deref().expect("digest"),
            &record.selected_ids,
            &record.provenance,
        )
    );
    assert_eq!(record.measurement_id.len(), 64);

    let history = Command::new(BIN)
        .args(["--history", ledger_path.to_str().expect("path")])
        .output()
        .expect("run history");
    assert!(history.status.success(), "stderr: {}", stderr(&history));
    let stdout = String::from_utf8_lossy(&history.stdout);
    assert!(
        stdout.contains("tool"),
        "history shows the tool row: {stdout}"
    );
    assert!(
        stdout.contains(&record.measurement_id[..12]),
        "history shows the measurement id: {stdout}"
    );
}

#[test]
fn tool_suite_rejects_run_all_and_run_all_tool_flags() {
    for extra in [
        vec!["--run-all"],
        vec!["--tool-predictions", "/tmp/predictions.jsonl"],
        vec!["--tool-sample", "5"],
        vec!["--tool-seed", "9"],
    ] {
        let mut args = vec![
            "--tool-suite",
            "--bfcl-data",
            "/tmp/nowhere",
            "--predictions",
            "/tmp/predictions.jsonl",
        ];
        args.extend(extra.iter().copied());
        let output = Command::new(BIN).args(&args).output().expect("run binary");
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(
            stderr(&output).contains("--tool-suite cannot be combined with"),
            "stderr: {}",
            stderr(&output)
        );
    }
}
