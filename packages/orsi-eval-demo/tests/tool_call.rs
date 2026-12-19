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

use orsi_eval_demo::bfcl_pins::BfclCategory;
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
    write_sha256sums_for(dir, BfclCategory::Simple);
}

fn write_sha256sums_for(dir: &Path, category: BfclCategory) {
    let pin = category.pin();
    let questions = fs::read(dir.join(pin.questions_file)).expect("read questions");
    let answers = fs::read(dir.join(pin.answers_file)).expect("read answers");
    let text = format!(
        "{}  {}\n{}  {}\n",
        sha256_hex(&questions),
        pin.questions_file,
        sha256_hex(&answers),
        pin.answers_file
    );
    fs::write(dir.join(tool_suite::SHA256SUMS_FILE), text).expect("write checksums");
}

struct QuestionFunction {
    name: &'static str,
    properties: Value,
    required: Vec<&'static str>,
}

struct CategoryCase {
    id: &'static str,
    functions: Vec<QuestionFunction>,
    answer_function: &'static str,
    expected: Value,
}

fn write_category_dataset(dir: &Path, category: BfclCategory, cases: &[CategoryCase]) {
    let pin = category.pin();
    fs::create_dir_all(dir.join("possible_answer")).expect("create dataset dirs");
    let mut questions = String::new();
    let mut answers = String::new();
    for case in cases {
        let functions: Vec<Value> = case
            .functions
            .iter()
            .map(|function| {
                json!({
                    "name": function.name,
                    "description": "synthesized BFCL fixture",
                    "parameters": {
                        "type": "dict",
                        "properties": function.properties,
                        "required": function.required
                    }
                })
            })
            .collect();
        let question = json!({
            "id": case.id,
            "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
            "function": functions
        });
        questions.push_str(&serde_json::to_string(&question).expect("question JSON"));
        questions.push('\n');

        let mut ground_truth = serde_json::Map::new();
        ground_truth.insert(case.answer_function.to_string(), case.expected.clone());
        let answer = json!({
            "id": case.id,
            "ground_truth": [Value::Object(ground_truth)]
        });
        answers.push_str(&serde_json::to_string(&answer).expect("answer JSON"));
        answers.push('\n');
    }
    fs::write(dir.join(pin.questions_file), questions).expect("write questions");
    fs::write(dir.join(pin.answers_file), answers).expect("write answers");
}

struct ParallelCase {
    id: &'static str,
    function: QuestionFunction,
    /// One object per expected call: `{function_name: {parameter: [alternatives]}}`.
    expected_calls: Vec<Value>,
}

fn expected_call(function: &str, parameters: &[(&str, Vec<Value>)]) -> Value {
    let mut parameter_object = serde_json::Map::new();
    for (parameter, alternatives) in parameters {
        parameter_object.insert((*parameter).to_string(), Value::Array(alternatives.clone()));
    }
    let mut call = serde_json::Map::new();
    call.insert(function.to_string(), Value::Object(parameter_object));
    Value::Object(call)
}

fn write_parallel_dataset(dir: &Path, cases: &[ParallelCase]) {
    let pin = BfclCategory::Parallel.pin();
    fs::create_dir_all(dir.join("possible_answer")).expect("create dataset dirs");
    let mut questions = String::new();
    let mut answers = String::new();
    for case in cases {
        let question = json!({
            "id": case.id,
            "question": [[{"role": "user", "content": "synthesized BFCL parallel fixture"}]],
            "function": [{
                "name": case.function.name,
                "description": "synthesized BFCL fixture",
                "parameters": {
                    "type": "dict",
                    "properties": case.function.properties,
                    "required": case.function.required
                }
            }]
        });
        questions.push_str(&serde_json::to_string(&question).expect("question JSON"));
        questions.push('\n');

        let answer = json!({
            "id": case.id,
            "ground_truth": case.expected_calls
        });
        answers.push_str(&serde_json::to_string(&answer).expect("answer JSON"));
        answers.push('\n');
    }
    fs::write(dir.join(pin.questions_file), questions).expect("write questions");
    fs::write(dir.join(pin.answers_file), answers).expect("write answers");
}

fn parallel_tool_case(
    function: &str,
    schema: &[(&str, ParameterSpec)],
    required: &[&str],
    calls: &[&[(&str, Vec<Value>)]],
) -> ToolCase {
    ToolCase {
        id: "parallel_case".to_string(),
        function_name: function.to_string(),
        answer_function_name: function.to_string(),
        schema: schema
            .iter()
            .map(|(parameter, spec)| (parameter.to_string(), *spec))
            .collect(),
        required: required.iter().map(|value| value.to_string()).collect(),
        expected: BTreeMap::new(),
        expected_calls: Some(
            calls
                .iter()
                .map(|parameters| {
                    parameters
                        .iter()
                        .map(|(parameter, alternatives)| {
                            (parameter.to_string(), alternatives.clone())
                        })
                        .collect::<BTreeMap<_, _>>()
                })
                .collect(),
        ),
    }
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
        expected_calls: None,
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
fn matcher_accepts_empty_array_for_empty_string_array_alternative() {
    for alternatives in [vec![json!(["Parking"]), json!("")], vec![json!("")]] {
        let case = matcher_case_with_schema(
            "demo_optional_list",
            &[("amenities", spec(SchemaType::Array))],
            &[],
            &[("amenities", alternatives)],
        );
        let outcome = match_case(
            &case,
            &[call("demo_optional_list", &[("amenities", json!([]))])],
        );
        assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
        assert!(outcome.deviations.is_empty());
    }
}

#[test]
fn matcher_accepts_empty_array_for_empty_string_list_dict_alternative() {
    let case = matcher_case_with_schema(
        "demo_optional_records",
        &[("records", spec_items(SchemaType::Array, SchemaType::Dict))],
        &[],
        &[("records", vec![json!([{"name": ["A"]}]), json!("")])],
    );
    let outcome = match_case(
        &case,
        &[call("demo_optional_records", &[("records", json!([]))])],
    );
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
    assert!(
        outcome
            .deviations
            .iter()
            .any(|deviation| deviation.contains("list_dict")),
        "deviations: {:?}",
        outcome.deviations
    );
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
fn variable_fallback_uses_possible_answer_type_not_candidate_type() {
    // BFCL v3 simple_307 shape: the schema declares a string, but the
    // possible answer is `["", true]`, so the official checker marks the
    // parameter a variable and skips standardize_string. A whitespace-only
    // candidate therefore fails even though it would standardize to "".
    let case = matcher_case_with_schema(
        "simple_307_like",
        &[("venue", spec(SchemaType::String))],
        &["venue"],
        &[("venue", vec![json!(""), json!(true)])],
    );
    let whitespace = match_case(&case, &[call("simple_307_like", &[("venue", json!("  "))])]);
    assert!(
        !whitespace.passed,
        "a whitespace string must not pass a variable whose allowed values are [\"\", true]"
    );
    let empty = match_case(&case, &[call("simple_307_like", &[("venue", json!(""))])]);
    assert!(empty.passed, "reasons: {:?}", empty.reasons);
    assert!(
        empty
            .deviations
            .iter()
            .any(|deviation| deviation.contains("matched as a variable")),
        "deviations: {:?}",
        empty.deviations
    );
    let boolean = match_case(&case, &[call("simple_307_like", &[("venue", json!(true))])]);
    assert!(
        boolean.passed,
        "the candidate may use the possible-answer type: {:?}",
        boolean.reasons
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
    assert_eq!(report["schema_version"], "res0-tool-call-3");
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
    assert_eq!(report["category"], "simple");
    assert_eq!(report["matching_scope"], "single_function");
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
fn gold_questions_symlink_into_repository_is_rejected() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let repo = temp.path().join("repo");
    fs::create_dir_all(repo.join(".git")).expect("create fake git dir");
    let repo_questions = repo.join("BFCL_v3_simple.json");
    fs::rename(dataset.join("BFCL_v3_simple.json"), &repo_questions).expect("move questions");
    symlink(&repo_questions, dataset.join("BFCL_v3_simple.json")).expect("symlink questions");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("resolves inside the repository"),
        "a data dir outside the repo must not read questions through a repo symlink: {}",
        stderr(&output)
    );
}

#[test]
fn gold_sha256sums_symlink_into_repository_is_rejected() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    write_sha256sums(&dataset);
    let repo = temp.path().join("repo");
    fs::create_dir_all(repo.join(".git")).expect("create fake git dir");
    let repo_sums = repo.join("SHA256SUMS");
    fs::rename(dataset.join(tool_suite::SHA256SUMS_FILE), &repo_sums).expect("move sums");
    symlink(&repo_sums, dataset.join(tool_suite::SHA256SUMS_FILE)).expect("symlink sums");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("resolves inside the repository"),
        "a sidecar symlink into the repo must be rejected: {}",
        stderr(&output)
    );
}

#[test]
fn symlinked_possible_answer_directory_is_rejected() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_dataset(&dataset, &fixture_cases());
    let outside = temp.path().join("outside-answers");
    fs::create_dir_all(&outside).expect("create outside answers");
    fs::rename(
        dataset.join("possible_answer/BFCL_v3_simple.json"),
        outside.join("BFCL_v3_simple.json"),
    )
    .expect("move answers");
    fs::remove_dir(dataset.join("possible_answer")).expect("remove real answers dir");
    symlink(&outside, dataset.join("possible_answer")).expect("symlink answers dir");
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("is a symlink"),
        "a symlinked possible_answer directory must be rejected even outside the repo: {}",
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
    assert_eq!(report["schema_version"], "res0-tool-call-3");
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
fn simple_loader_ignores_possible_answer_function_key() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    fs::create_dir_all(dataset.join("possible_answer")).expect("create dataset dirs");
    let questions = [
        json!({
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
        }),
        json!({
            "id": "demo_ignored_answer_key",
            "question": [[{"role": "user", "content": "synthesized BFCL fixture"}]],
            "function": [{
                "name": "demo_tools.lookup_two",
                "description": "synthesized BFCL fixture",
                "parameters": {
                    "type": "dict",
                    "properties": {"query": {"type": "string"}},
                    "required": ["query"]
                }
            }]
        }),
    ];
    let answers = [
        json!({
            "id": "demo_module_prefix",
            "ground_truth": [{"lookup": {"query": ["synthetic"], "locale": ["nb"]}}]
        }),
        // The official simple checker takes the single value of the
        // possible_answer object and never compares its key with the schema
        // name; the loader must do the same.
        json!({
            "id": "demo_ignored_answer_key",
            "ground_truth": [{"not_the_name": {"query": ["synthetic"]}}]
        }),
    ];
    let questions_text: String = questions
        .iter()
        .map(|question| format!("{}\n", serde_json::to_string(question).unwrap()))
        .collect();
    let answers_text: String = answers
        .iter()
        .map(|answer| format!("{}\n", serde_json::to_string(answer).unwrap()))
        .collect();
    fs::write(dataset.join("BFCL_v3_simple.json"), questions_text).expect("write questions");
    fs::write(
        dataset.join("possible_answer/BFCL_v3_simple.json"),
        answers_text,
    )
    .expect("write answers");
    let loaded = tool_suite::load_dataset(&dataset).expect("load dataset");
    assert_eq!(loaded.cases[0].function_name, "demo_tools.lookup");
    assert_eq!(loaded.cases[0].answer_function_name, "lookup");
    assert_eq!(loaded.cases[0].schema["query"].kind, SchemaType::String);
    assert_eq!(loaded.cases[1].function_name, "demo_tools.lookup_two");
    assert_eq!(loaded.cases[1].answer_function_name, "not_the_name");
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
    assert_eq!(record.category, Some(BfclCategory::Simple));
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
            BfclCategory::Simple,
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

fn multiple_cases() -> Vec<CategoryCase> {
    vec![
        CategoryCase {
            id: "synth_multiple_0",
            functions: vec![
                QuestionFunction {
                    name: "distractor.alpha",
                    properties: json!({"x": {"type": "integer"}}),
                    required: vec!["x"],
                },
                QuestionFunction {
                    name: "expected.beta",
                    properties: json!({
                        "alpha": {"type": "integer"},
                        "beta": {"type": "string"}
                    }),
                    required: vec!["alpha"],
                },
                QuestionFunction {
                    name: "distractor.gamma",
                    properties: json!({"z": {"type": "string"}}),
                    required: vec!["z"],
                },
            ],
            answer_function: "expected.beta",
            expected: json!({"alpha": [7], "beta": ["ok", ""]}),
        },
        CategoryCase {
            id: "synth_multiple_1",
            functions: vec![
                QuestionFunction {
                    name: "first.choice",
                    properties: json!({"v": {"type": "integer"}}),
                    required: vec!["v"],
                },
                QuestionFunction {
                    name: "second.choice",
                    properties: json!({"w": {"type": "boolean"}}),
                    required: vec!["w"],
                },
            ],
            answer_function: "second.choice",
            expected: json!({"w": [true]}),
        },
    ]
}

fn multiple_predictions() -> Vec<Value> {
    vec![
        json!({
            "id": "synth_multiple_0",
            "calls": [{
                "name": "expected.beta",
                "arguments": {"alpha": 7, "beta": "ok"}
            }]
        }),
        json!({
            "id": "synth_multiple_1",
            "calls": [{
                "name": "second.choice",
                "arguments": {"w": true}
            }]
        }),
    ]
}

#[test]
fn multiple_category_accepts_expected_function_among_distractors() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &multiple_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &multiple_predictions());
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "multiple", "--sample", "10"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["schema_version"], "res0-tool-call-3");
    assert_eq!(report["category"], "multiple");
    assert_eq!(report["matching_scope"], "expected_function_only");
    assert_eq!(report["dataset"]["name"], "BFCL v3 multiple");
    assert_eq!(
        report["dataset"]["pinned_questions_sha256"],
        BfclCategory::Multiple.pin().questions_sha256
    );
    assert_eq!(
        report["dataset"]["pinned_possible_answer_sha256"],
        BfclCategory::Multiple.pin().answers_sha256
    );
    assert_eq!(report["candidate"]["passed"], 2);
    assert_eq!(report["candidate"]["total"], 2);
    assert_eq!(report["claim_grade"], "C1");
    let caveats = report["caveats"].as_array().expect("caveats");
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("matching_scope=expected_function_only"))),
        "multiple must caveat expected-function-only matching: {caveats:?}"
    );
    let results = report["results"].as_array().expect("results");
    assert!(
        results
            .iter()
            .all(|result| result["function"] == "expected.beta"
                || result["function"] == "second.choice"),
        "report records the expected function, not a distractor: {results:?}"
    );
}

#[test]
fn multiple_category_rejects_distractor_function() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &multiple_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "synth_multiple_0",
            "calls": [{
                "name": "distractor.alpha",
                "arguments": {"x": 1}
            }]
        })],
    );
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "multiple"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 0);
    let result = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|result| result["id"] == "synth_multiple_0")
        .expect("case result");
    assert_eq!(result["passed"], false);
    assert!(
        result["reasons"]
            .as_array()
            .expect("reasons")
            .iter()
            .any(|reason| reason
                .as_str()
                .is_some_and(|text| text.contains("function name mismatch"))),
        "distractor call must fail on the function name: {result:?}"
    );
}

#[test]
fn multiple_category_rejects_zero_and_two_calls() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &multiple_cases());

    let empty = temp.path().join("empty.jsonl");
    fs::write(&empty, "").expect("write empty predictions");
    let output = run_tool(
        &dataset,
        &empty,
        &[
            "--json",
            "--bfcl-category",
            "multiple",
            "--sample",
            "1",
            "--seed",
            "1",
        ],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 0);
    assert!(
        report["results"]
            .as_array()
            .expect("results")
            .iter()
            .any(|result| result["calls"] == 0
                && result["reasons"]
                    .as_array()
                    .expect("reasons")
                    .iter()
                    .any(|reason| reason.as_str().is_some_and(|text| text.contains("found 0")))),
        "zero calls must fail: {report}"
    );

    let two = temp.path().join("two.jsonl");
    write_predictions(
        &two,
        &[json!({
            "id": "synth_multiple_0",
            "calls": [
                {"name": "expected.beta", "arguments": {"alpha": 7}},
                {"name": "distractor.alpha", "arguments": {"x": 1}}
            ]
        })],
    );
    let output = run_tool(&dataset, &two, &["--json", "--bfcl-category", "multiple"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["candidate"]["passed"], 0);
    let result = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|result| result["id"] == "synth_multiple_0")
        .expect("case result");
    assert_eq!(result["calls"], 2);
    assert!(
        result["reasons"]
            .as_array()
            .expect("reasons")
            .iter()
            .any(|reason| reason.as_str().is_some_and(|text| text.contains("found 2"))),
        "two calls must fail: {result:?}"
    );
}

#[test]
fn parallel_category_accepts_two_calls_and_is_order_independent() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_parallel_dataset(
        &dataset,
        &[ParallelCase {
            id: "synth_parallel_0",
            function: QuestionFunction {
                name: "parallel.tool",
                properties: json!({"x": {"type": "integer"}}),
                required: vec!["x"],
            },
            expected_calls: vec![
                expected_call("parallel.tool", &[("x", vec![json!(1)])]),
                expected_call("parallel.tool", &[("x", vec![json!(2)])]),
            ],
        }],
    );
    write_sha256sums_for(&dataset, BfclCategory::Parallel);
    // If the loader ignored the category it would look for the simple file
    // names, which are deliberately absent from this directory.
    assert!(!dataset.join(tool_suite::QUESTIONS_FILE).exists());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "synth_parallel_0",
            "calls": [
                {"name": "parallel.tool", "arguments": {"x": 2}},
                {"name": "parallel.tool", "arguments": {"x": 1}}
            ]
        })],
    );
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "parallel", "--sample", "10"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["schema_version"], "res0-tool-call-3");
    assert_eq!(report["category"], "parallel");
    assert_eq!(report["matching_scope"], "parallel_no_order_greedy");
    assert_eq!(report["dataset"]["name"], "BFCL v3 parallel");
    assert_eq!(
        report["dataset"]["pinned_questions_sha256"],
        BfclCategory::Parallel.pin().questions_sha256
    );
    assert_eq!(
        report["dataset"]["pinned_possible_answer_sha256"],
        BfclCategory::Parallel.pin().answers_sha256
    );
    assert_eq!(report["dataset"]["sha256sums_verified"], true);
    assert_eq!(report["dataset"]["pin_verified"], false);
    assert_eq!(report["candidate"]["passed"], 1);
    assert_eq!(report["candidate"]["total"], 1);
    assert_eq!(report["claim_grade"], "C1");
    assert_eq!(report["decision"], "ACCEPT");
    let caveats = report["caveats"].as_array().expect("caveats");
    assert!(
        caveats.iter().any(|caveat| caveat
            .as_str()
            .is_some_and(|text| text.contains("matching_scope=parallel_no_order_greedy"))),
        "parallel must caveat the no-order greedy scope: {caveats:?}"
    );
}

#[test]
fn parallel_matcher_accepts_eight_calls() {
    let case = parallel_tool_case(
        "parallel.tool",
        &[("x", spec(SchemaType::Integer))],
        &["x"],
        &[
            &[("x", vec![json!(1)])],
            &[("x", vec![json!(2)])],
            &[("x", vec![json!(3)])],
            &[("x", vec![json!(4)])],
            &[("x", vec![json!(5)])],
            &[("x", vec![json!(6)])],
            &[("x", vec![json!(7)])],
            &[("x", vec![json!(8)])],
        ],
    );
    let candidates: Vec<ToolCall> = (1..=8)
        .rev()
        .map(|value| call("parallel.tool", &[("x", json!(value))]))
        .collect();
    let outcome = match_case(&case, &candidates);
    assert!(outcome.passed, "reasons: {:?}", outcome.reasons);
}

#[test]
fn parallel_matcher_rejects_zero_one_and_nine_candidate_calls() {
    let case = parallel_tool_case(
        "parallel.tool",
        &[("x", spec(SchemaType::Integer))],
        &["x"],
        &[&[("x", vec![json!(1)])], &[("x", vec![json!(2)])]],
    );
    let candidates: Vec<(usize, Vec<ToolCall>)> = vec![
        (0, Vec::new()),
        (1, vec![call("parallel.tool", &[("x", json!(1))])]),
        (
            9,
            (0..9)
                .map(|value| call("parallel.tool", &[("x", json!(value))]))
                .collect(),
        ),
    ];
    for (count, calls) in candidates {
        let outcome = match_case(&case, &calls);
        assert!(!outcome.passed, "{count} candidate calls must fail");
        assert!(
            outcome
                .reasons
                .iter()
                .any(|reason| reason.contains(&format!("found {count}"))),
            "{count} candidate calls must report the wrong count: {:?}",
            outcome.reasons
        );
    }
}

#[test]
fn parallel_matcher_matches_repeated_function_by_arguments() {
    let case = parallel_tool_case(
        "parallel.tool",
        &[("x", spec(SchemaType::Integer))],
        &["x"],
        &[&[("x", vec![json!(1)])], &[("x", vec![json!(2)])]],
    );
    let reordered = match_case(
        &case,
        &[
            call("parallel.tool", &[("x", json!(2))]),
            call("parallel.tool", &[("x", json!(1))]),
        ],
    );
    assert!(reordered.passed, "reasons: {:?}", reordered.reasons);

    let duplicated = match_case(
        &case,
        &[
            call("parallel.tool", &[("x", json!(1))]),
            call("parallel.tool", &[("x", json!(1))]),
        ],
    );
    assert!(!duplicated.passed, "a reused argument value must fail");
    assert!(
        duplicated
            .reasons
            .iter()
            .any(|reason| reason.contains("expected call 2 of 2")),
        "the second expected call must be the one that fails: {:?}",
        duplicated.reasons
    );
}

#[test]
fn parallel_matcher_uses_official_greedy_order_not_maximum_matching() {
    // Expected call 1 accepts x=1 or x=2; expected call 2 accepts only x=2.
    // Candidates are [x=2, x=1], prediction order. Official
    // parallel_function_checker_no_order consumes expected call 1 greedily
    // with the first candidate (x=2), leaving no x=2 for expected call 2, so
    // the case fails. A maximum bipartite matching would instead assign
    // expected 1 -> x=1 and expected 2 -> x=2 and wrongly pass.
    let case = parallel_tool_case(
        "parallel.tool",
        &[("x", spec(SchemaType::Integer))],
        &["x"],
        &[&[("x", vec![json!(1), json!(2)])], &[("x", vec![json!(2)])]],
    );
    let outcome = match_case(
        &case,
        &[
            call("parallel.tool", &[("x", json!(2))]),
            call("parallel.tool", &[("x", json!(1))]),
        ],
    );
    assert!(
        !outcome.passed,
        "greedy order must reject a combination a maximum matching would accept"
    );
    assert!(
        outcome
            .reasons
            .iter()
            .any(|reason| reason.contains("expected call 2 of 2")),
        "reasons: {:?}",
        outcome.reasons
    );
}

#[test]
fn parallel_matcher_rejects_bad_arguments_missing_required_and_extra_arguments() {
    let case = parallel_tool_case(
        "parallel.tool",
        &[
            ("x", spec(SchemaType::Integer)),
            ("y", spec(SchemaType::String)),
        ],
        &["x", "y"],
        &[
            &[("x", vec![json!(1)]), ("y", vec![json!("ok")])],
            &[("x", vec![json!(2)]), ("y", vec![json!("no")])],
        ],
    );

    let wrong_value = match_case(
        &case,
        &[
            call("parallel.tool", &[("x", json!(9)), ("y", json!("ok"))]),
            call("parallel.tool", &[("x", json!(2)), ("y", json!("no"))]),
        ],
    );
    assert!(!wrong_value.passed);
    assert!(
        wrong_value
            .reasons
            .iter()
            .any(|reason| reason.contains("has no unmatched candidate with matching arguments")),
        "reasons: {:?}",
        wrong_value.reasons
    );

    let missing_required = match_case(
        &case,
        &[
            call("parallel.tool", &[("x", json!(1))]),
            call("parallel.tool", &[("x", json!(2)), ("y", json!("no"))]),
        ],
    );
    assert!(!missing_required.passed);
    assert!(
        missing_required
            .reasons
            .iter()
            .any(|reason| reason.contains("has no unmatched candidate with matching arguments")),
        "reasons: {:?}",
        missing_required.reasons
    );

    let extra_argument = match_case(
        &case,
        &[
            call(
                "parallel.tool",
                &[("x", json!(1)), ("y", json!("ok")), ("z", json!(3))],
            ),
            call("parallel.tool", &[("x", json!(2)), ("y", json!("no"))]),
        ],
    );
    assert!(!extra_argument.passed);
    assert!(
        extra_argument
            .reasons
            .iter()
            .any(|reason| reason.contains("has no unmatched candidate with matching arguments")),
        "reasons: {:?}",
        extra_argument.reasons
    );
}

#[test]
fn parallel_category_rejects_non_exact_answer_function_name() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_parallel_dataset(
        &dataset,
        &[ParallelCase {
            id: "synth_parallel_suffix",
            function: QuestionFunction {
                name: "parallel.tool",
                properties: json!({"x": {"type": "integer"}}),
                required: vec!["x"],
            },
            // The official find_description comparison is exact; dropping the
            // module prefix is not a documented form for parallel.
            expected_calls: vec![
                expected_call("tool", &[("x", vec![json!(1)])]),
                expected_call("tool", &[("x", vec![json!(2)])]),
            ],
        }],
    );
    let error = tool_suite::load_dataset_for_category(&dataset, BfclCategory::Parallel)
        .expect_err("a short possible_answer name must be rejected for parallel");
    let message = error.to_string();
    assert!(
        message.contains("does not exactly match the question function"),
        "{message}"
    );
}

#[test]
fn parallel_category_rejects_one_or_nine_expected_calls() {
    for count in [1usize, 9] {
        let temp = TempDir::new().expect("tempdir");
        let dataset = temp.path().join("bfcl");
        write_parallel_dataset(
            &dataset,
            &[ParallelCase {
                id: "synth_parallel_count",
                function: QuestionFunction {
                    name: "parallel.tool",
                    properties: json!({"x": {"type": "integer"}}),
                    required: vec!["x"],
                },
                expected_calls: (0..count)
                    .map(|value| expected_call("parallel.tool", &[("x", vec![json!(value)])]))
                    .collect(),
            }],
        );
        let error = tool_suite::load_dataset_for_category(&dataset, BfclCategory::Parallel)
            .expect_err("parallel ground_truth must carry 2..=8 calls");
        let message = error.to_string();
        assert!(message.contains("2..=8"), "{message}");
        assert!(message.contains(&format!("found {count}")), "{message}");
    }
}

#[test]
fn parallel_category_validates_expected_parameters() {
    let temp = TempDir::new().expect("tempdir");
    let unknown_parameter_dataset = temp.path().join("unknown");
    write_parallel_dataset(
        &unknown_parameter_dataset,
        &[ParallelCase {
            id: "synth_parallel_unknown",
            function: QuestionFunction {
                name: "parallel.tool",
                properties: json!({"x": {"type": "integer"}}),
                required: vec!["x"],
            },
            expected_calls: vec![
                expected_call("parallel.tool", &[("x", vec![json!(1)])]),
                expected_call(
                    "parallel.tool",
                    &[("x", vec![json!(2)]), ("z", vec![json!(3)])],
                ),
            ],
        }],
    );
    let error =
        tool_suite::load_dataset_for_category(&unknown_parameter_dataset, BfclCategory::Parallel)
            .expect_err("an undeclared parameter must be rejected");
    assert!(
        error
            .to_string()
            .contains("not declared in the function schema"),
        "{error}"
    );

    let missing_required_dataset = temp.path().join("required");
    write_parallel_dataset(
        &missing_required_dataset,
        &[ParallelCase {
            id: "synth_parallel_required",
            function: QuestionFunction {
                name: "parallel.tool",
                properties: json!({"x": {"type": "integer"}}),
                required: vec!["x"],
            },
            expected_calls: vec![
                expected_call("parallel.tool", &[("x", vec![json!(1)])]),
                expected_call("parallel.tool", &[]),
            ],
        }],
    );
    let error =
        tool_suite::load_dataset_for_category(&missing_required_dataset, BfclCategory::Parallel)
            .expect_err("a missing required parameter must be rejected");
    assert!(
        error.to_string().contains("required parameter `x`"),
        "{error}"
    );
}

#[test]
fn parallel_oracle_expressible_and_reachable_count_every_expected_call() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_parallel_dataset(
        &dataset,
        &[
            ParallelCase {
                id: "synth_parallel_ok",
                function: QuestionFunction {
                    name: "parallel.ok",
                    properties: json!({"x": {"type": "integer"}}),
                    required: vec!["x"],
                },
                expected_calls: vec![
                    expected_call("parallel.ok", &[("x", vec![json!(1)])]),
                    expected_call("parallel.ok", &[("x", vec![json!(2)])]),
                ],
            },
            ParallelCase {
                id: "synth_parallel_inexpressible",
                function: QuestionFunction {
                    name: "parallel.bad",
                    // A required integer whose only alternative is the empty
                    // string cannot be turned into a schema-valid call.
                    properties: json!({"y": {"type": "integer"}}),
                    required: vec!["y"],
                },
                expected_calls: vec![
                    expected_call("parallel.bad", &[("y", vec![json!("")])]),
                    expected_call("parallel.bad", &[("y", vec![json!("")])]),
                ],
            },
        ],
    );
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "parallel", "--sample", "10"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["sample"]["selected"], 2);
    assert_eq!(report["sample"]["inexpressible"], 1);
    assert_eq!(report["sample"]["reachable"], 1);
    assert_eq!(report["dataset"]["expressible_cases"], 1);
    assert_eq!(report["oracle"]["round_trip_total"], 4);
    assert_eq!(report["oracle"]["official_valid_total"], 4);
    assert_eq!(report["oracle"]["round_trip_passed"], 2);
    assert_eq!(report["oracle"]["official_valid_passed"], 2);
    assert_eq!(report["oracle"]["semantic_mismatch_cases"], 0);
    assert_eq!(report["candidate"]["passed"], 0);
    assert_eq!(report["claim_grade"], "C0");
    assert_eq!(report["decision"], "REJECT");
}

#[test]
fn parallel_tool_ledger_records_category_and_measurement() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_parallel_dataset(
        &dataset,
        &[ParallelCase {
            id: "synth_parallel_ledger",
            function: QuestionFunction {
                name: "parallel.tool",
                properties: json!({"x": {"type": "integer"}}),
                required: vec!["x"],
            },
            expected_calls: vec![
                expected_call("parallel.tool", &[("x", vec![json!(1)])]),
                expected_call("parallel.tool", &[("x", vec![json!(2)])]),
            ],
        }],
    );
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "synth_parallel_ledger",
            "calls": [
                {"name": "parallel.tool", "arguments": {"x": 1}},
                {"name": "parallel.tool", "arguments": {"x": 2}}
            ]
        })],
    );
    let ledger_path = temp.path().join("ledger.jsonl");
    let output = run_tool(
        &dataset,
        &predictions,
        &[
            "--json",
            "--bfcl-category",
            "parallel",
            "--ledger",
            ledger_path.to_str().expect("path"),
        ],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let records = ledger::read_records(&ledger_path).expect("ledger parses");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.category, Some(BfclCategory::Parallel));
    assert_eq!(record.tool_category(), BfclCategory::Parallel);
    assert_eq!(
        record.measurement_id,
        ledger::tool_measurement_id(
            BfclCategory::Parallel,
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
    let simple_measurement = ledger::tool_measurement_id(
        BfclCategory::Simple,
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
    );
    assert_ne!(
        record.measurement_id, simple_measurement,
        "category must be part of the measurement id"
    );
}

#[test]
fn cli_run_all_rejects_parallel_category() {
    let output = Command::new(BIN)
        .args([
            "--run-all",
            "--bfcl-data",
            "/tmp/nowhere",
            "--bfcl-category",
            "parallel",
        ])
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--run-all does not accept --bfcl-category"),
        "stderr: {}",
        stderr(&output)
    );
}

fn function_count_case(count: usize) -> CategoryCase {
    const NAMES: [&str; 5] = ["f0", "f1", "f2", "f3", "f4"];
    CategoryCase {
        id: "function_count_case",
        functions: (0..count)
            .map(|index| QuestionFunction {
                name: NAMES[index],
                properties: json!({"value": {"type": "integer"}}),
                required: vec!["value"],
            })
            .collect(),
        answer_function: "f0",
        expected: json!({"value": [1]}),
    }
}

#[test]
fn multiple_category_rejects_one_function_question() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &[function_count_case(1)]);
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "multiple"],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr(&output);
    assert!(stderr.contains("2..=4"), "stderr: {stderr}");
    assert!(stderr.contains("found 1"), "stderr: {stderr}");
}

#[test]
fn multiple_category_rejects_five_function_question() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &[function_count_case(5)]);
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, "").expect("write empty predictions");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "multiple"],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr(&output);
    assert!(stderr.contains("2..=4"), "stderr: {stderr}");
    assert!(stderr.contains("found 5"), "stderr: {stderr}");
}

#[test]
fn multiple_category_requires_exact_possible_answer_function_name() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(
        &dataset,
        BfclCategory::Multiple,
        &[CategoryCase {
            id: "synth_multiple_suffix",
            functions: vec![
                QuestionFunction {
                    name: "distractor.alpha",
                    properties: json!({"x": {"type": "integer"}}),
                    required: vec!["x"],
                },
                QuestionFunction {
                    name: "expected.beta",
                    properties: json!({"alpha": {"type": "integer"}}),
                    required: vec!["alpha"],
                },
            ],
            // Official find_description compares the possible_answer key with
            // the schema name exactly; the dropped module prefix is not a
            // documented form for multiple.
            answer_function: "beta",
            expected: json!({"alpha": [7]}),
        }],
    );
    let error = tool_suite::load_dataset_for_category(&dataset, BfclCategory::Multiple)
        .expect_err("a short possible_answer name must be rejected for multiple");
    let message = error.to_string();
    assert!(
        message.contains("does not exactly match a question function"),
        "{message}"
    );
}

#[test]
fn live_simple_category_uses_live_file_names_and_pins() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(
        &dataset,
        BfclCategory::LiveSimple,
        &[CategoryCase {
            id: "synth_live_0",
            functions: vec![QuestionFunction {
                name: "live.tool",
                properties: json!({"text": {"type": "string"}}),
                required: vec!["text"],
            }],
            answer_function: "live.tool",
            expected: json!({"text": ["hello"]}),
        }],
    );
    write_sha256sums_for(&dataset, BfclCategory::LiveSimple);
    // If the loader ignored the category it would look for the simple file
    // names, which are deliberately absent from this directory.
    assert!(!dataset.join(tool_suite::QUESTIONS_FILE).exists());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(
        &predictions,
        &[json!({
            "id": "synth_live_0",
            "calls": [{"name": "live.tool", "arguments": {"text": "hello"}}]
        })],
    );
    let output = run_tool(
        &dataset,
        &predictions,
        &["--json", "--bfcl-category", "live-simple"],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report = parse_stdout(&output);
    assert_eq!(report["category"], "live-simple");
    assert_eq!(report["matching_scope"], "single_function_live");
    assert_eq!(report["dataset"]["name"], "BFCL v3 live simple");
    assert_eq!(
        report["dataset"]["pinned_questions_sha256"],
        BfclCategory::LiveSimple.pin().questions_sha256
    );
    assert_eq!(
        report["dataset"]["pinned_possible_answer_sha256"],
        BfclCategory::LiveSimple.pin().answers_sha256
    );
    assert_eq!(report["dataset"]["sha256sums_verified"], true);
    assert_eq!(report["dataset"]["pin_verified"], false);
    assert_eq!(report["candidate"]["passed"], 1);
}

#[test]
fn report_v3_has_category_and_matching_scope_for_every_category() {
    for (category, scope, name) in [
        (BfclCategory::Simple, "single_function", "BFCL v3 simple"),
        (
            BfclCategory::Multiple,
            "expected_function_only",
            "BFCL v3 multiple",
        ),
        (
            BfclCategory::LiveSimple,
            "single_function_live",
            "BFCL v3 live simple",
        ),
        (
            BfclCategory::Parallel,
            "parallel_no_order_greedy",
            "BFCL v3 parallel",
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        let dataset = temp.path().join("bfcl");
        let function = QuestionFunction {
            name: "report.tool",
            properties: json!({"value": {"type": "string"}}),
            required: vec!["value"],
        };
        if category == BfclCategory::Parallel {
            write_parallel_dataset(
                &dataset,
                &[ParallelCase {
                    id: "synth_report_0",
                    function,
                    expected_calls: vec![
                        expected_call("report.tool", &[("value", vec![json!("ok")])]),
                        expected_call("report.tool", &[("value", vec![json!("fine")])]),
                    ],
                }],
            );
        } else {
            let cases = [CategoryCase {
                id: "synth_report_0",
                functions: {
                    let mut functions = vec![function];
                    if category == BfclCategory::Multiple {
                        functions.push(QuestionFunction {
                            name: "report.distractor",
                            properties: json!({"other": {"type": "integer"}}),
                            required: vec!["other"],
                        });
                    }
                    functions
                },
                answer_function: "report.tool",
                expected: json!({"value": ["ok"]}),
            }];
            write_category_dataset(&dataset, category, &cases);
        }
        let predictions = temp.path().join("predictions.jsonl");
        fs::write(&predictions, "").expect("write empty predictions");
        let mut extra = vec!["--json", "--bfcl-category", category.as_str()];
        if category == BfclCategory::Simple {
            extra = vec!["--json"];
        }
        let output = run_tool(&dataset, &predictions, &extra);
        assert!(
            output.status.success(),
            "category {category}: stderr: {}",
            stderr(&output)
        );
        let report = parse_stdout(&output);
        assert_eq!(report["schema_version"], "res0-tool-call-3");
        assert_eq!(report["category"], category.as_str());
        assert_eq!(report["matching_scope"], scope);
        assert_eq!(report["dataset"]["name"], name);
        assert_eq!(report["dataset"]["pin_verified"], false);
    }
}

#[test]
fn cli_bfcl_category_missing_value_exits_two() {
    let output = run_tool(
        Path::new("/tmp/nowhere"),
        Path::new("/tmp/predictions.jsonl"),
        &["--bfcl-category"],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--bfcl-category requires a value"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_bfcl_category_invalid_value_exits_two() {
    let output = run_tool(
        Path::new("/tmp/nowhere"),
        Path::new("/tmp/predictions.jsonl"),
        &["--bfcl-category", "Simple"],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("invalid --bfcl-category"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_bfcl_category_requires_tool_suite_and_rejects_run_all() {
    let output = Command::new(BIN)
        .args(["--bfcl-category", "simple"])
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--bfcl-category requires --tool-suite"),
        "stderr: {}",
        stderr(&output)
    );

    let output = Command::new(BIN)
        .args([
            "--run-all",
            "--bfcl-data",
            "/tmp/nowhere",
            "--bfcl-category",
            "simple",
        ])
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--run-all does not accept --bfcl-category"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn cli_bfcl_category_rejected_by_fetch_modes() {
    for args in [
        vec!["--fetch-bfcl", "/tmp/nowhere", "--bfcl-category", "simple"],
        vec![
            "--fetch-dataset",
            "bfcl-v3-multiple",
            "--dataset-dir",
            "/tmp/nowhere",
            "--bfcl-category",
            "simple",
        ],
        vec![
            "--fetch-all-datasets",
            "--dataset-dir",
            "/tmp/nowhere",
            "--bfcl-category",
            "simple",
        ],
        vec![
            "--verify-datasets",
            "--dataset-dir",
            "/tmp/nowhere",
            "--bfcl-category",
            "simple",
        ],
    ] {
        let output = Command::new(BIN).args(&args).output().expect("run binary");
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(
            stderr(&output).contains("--bfcl-category"),
            "args: {args:?}; stderr: {}",
            stderr(&output)
        );
    }
}

#[test]
fn multiple_tool_ledger_records_category_and_measurement() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    write_category_dataset(&dataset, BfclCategory::Multiple, &multiple_cases());
    let predictions = temp.path().join("predictions.jsonl");
    write_predictions(&predictions, &multiple_predictions());
    let ledger_path = temp.path().join("ledger.jsonl");
    let output = run_tool(
        &dataset,
        &predictions,
        &[
            "--json",
            "--bfcl-category",
            "multiple",
            "--ledger",
            ledger_path.to_str().expect("path"),
        ],
    );
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let records = ledger::read_records(&ledger_path).expect("ledger parses");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.category, Some(BfclCategory::Multiple));
    assert_eq!(record.tool_category(), BfclCategory::Multiple);
    assert_eq!(
        record.measurement_id,
        ledger::tool_measurement_id(
            BfclCategory::Multiple,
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
    let simple_measurement = ledger::tool_measurement_id(
        BfclCategory::Simple,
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
    );
    assert_ne!(
        record.measurement_id, simple_measurement,
        "category must be part of the measurement id"
    );

    let history = Command::new(BIN)
        .args(["--history", ledger_path.to_str().expect("path")])
        .output()
        .expect("run history");
    assert!(history.status.success(), "stderr: {}", stderr(&history));
    let stdout = String::from_utf8_lossy(&history.stdout);
    assert!(
        stdout.contains("tool:multiple"),
        "history distinguishes category: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Duplicate JSON object keys: rejected per JSONL line by a pre-parse byte scan.
// ---------------------------------------------------------------------------

fn inject_line(source: &str, needle: &str, replacement: &str) -> String {
    let injected = source.replacen(needle, replacement, 1);
    assert_ne!(source, injected, "injection needle must exist: {needle}");
    injected
}

#[test]
fn predictions_duplicate_keys_are_typed() {
    let temp = TempDir::new().expect("tempdir");
    let clean_line = serde_json::to_string(&correct_demo_0()).expect("prediction JSON");
    let bs = char::from(0x5c);
    // Escape an UNKNOWN key: serde rejects duplicate known fields itself
    // ("duplicate field"), so the scanner's decoded-key comparison is only
    // observable on keys serde would otherwise skip.
    let escaped_note = format!("\"survey_note\":1,\"{bs}u0073urvey_note\":2");

    // (name, injected line, expected pointer substring)
    let cases = [
        (
            "root-unknown",
            inject_line(
                &clean_line,
                "\"id\":\"demo_0\"",
                "\"id\":\"demo_0\",\"survey_note\":1,\"survey_note\":2",
            ),
            "/survey_note: duplicate object key",
        ),
        (
            "nested-arguments",
            inject_line(&clean_line, "\"base\":6", "\"base\":6,\"base\":7"),
            "/calls/0/arguments/base: duplicate object key",
        ),
        (
            "escaped-unknown",
            inject_line(
                &clean_line,
                "\"id\":\"demo_0\"",
                &format!("\"id\":\"demo_0\",{escaped_note}"),
            ),
            "/survey_note: duplicate object key",
        ),
        (
            "unknown-slash",
            inject_line(
                &clean_line,
                "\"id\":\"demo_0\"",
                "\"id\":\"demo_0\",\"a/b\":1,\"a/b\":2",
            ),
            "/a~1b: duplicate object key",
        ),
        (
            "unknown-tilde",
            inject_line(
                &clean_line,
                "\"id\":\"demo_0\"",
                "\"id\":\"demo_0\",\"a~b\":1,\"a~b\":2",
            ),
            "/a~0b: duplicate object key",
        ),
    ];

    for (name, line, needle) in cases {
        let path = temp.path().join(format!("{name}.jsonl"));
        fs::write(&path, format!("{line}\n")).expect("write predictions");
        match tool_suite::load_predictions(&path) {
            Err(tool_suite::ToolSuiteError::BadJsonLine {
                line: 1, message, ..
            }) => {
                assert!(
                    message.contains(needle),
                    "case {name} message must carry {needle}: {message}"
                );
            }
            other => panic!("case {name}: expected BadJsonLine at line 1, got {other:?}"),
        }
    }

    // A duplicate KNOWN field keeps serde's "duplicate field" message (no
    // pointer), unchanged from before the scan was added.
    let known = inject_line(
        &clean_line,
        "\"id\":\"demo_0\"",
        "\"id\":\"other\",\"id\":\"demo_0\"",
    );
    let path = temp.path().join("known.jsonl");
    fs::write(&path, format!("{known}\n")).expect("write predictions");
    match tool_suite::load_predictions(&path) {
        Err(tool_suite::ToolSuiteError::BadJsonLine {
            line: 1, message, ..
        }) => {
            assert!(
                message.contains("duplicate field `id`"),
                "serde duplicate-field message must be unchanged: {message}"
            );
            assert!(
                !message.contains("duplicate object key"),
                "known-field duplicate must keep the serde message: {message}"
            );
        }
        other => panic!("expected BadJsonLine duplicate field, got {other:?}"),
    }

    // A clean predictions file keeps its exact-byte digest.
    let path = temp.path().join("clean.jsonl");
    let text = format!("{clean_line}\n");
    fs::write(&path, &text).expect("write predictions");
    let predictions = tool_suite::load_predictions(&path).expect("clean predictions load");
    assert_eq!(predictions.sha256, sha256_hex(text.as_bytes()));
}

#[test]
fn tool_suite_duplicate_keys_cli_exit_1_and_write_no_report() {
    let temp = TempDir::new().expect("tempdir");
    let dataset = temp.path().join("bfcl");
    let cases = vec![fixture_cases().remove(0)];
    write_dataset(&dataset, &cases);
    let questions = dataset.join("BFCL_v3_simple.json");
    let answers = dataset.join("possible_answer/BFCL_v3_simple.json");
    let clean_line = serde_json::to_string(&correct_demo_0()).expect("prediction JSON");
    let bad_prediction = inject_line(
        &clean_line,
        "\"id\":\"demo_0\"",
        "\"id\":\"demo_0\",\"survey_note\":1,\"survey_note\":2",
    );

    // Predictions duplicate: exit 1, empty stdout, line + pointer on stderr,
    // and no report written.
    let predictions = temp.path().join("predictions.jsonl");
    fs::write(&predictions, format!("{bad_prediction}\n")).expect("write predictions");
    let out = temp.path().join("report.json");
    let output = run_tool(
        &dataset,
        &predictions,
        &["--out", out.to_str().expect("path")],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stdout.is_empty(),
        "a duplicate-key line must not produce a report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let pred_stderr = stderr(&output);
    assert!(
        pred_stderr.contains("invalid JSONL"),
        "stderr: {pred_stderr}"
    );
    assert!(
        pred_stderr.contains(":1:"),
        "stderr must carry the line: {pred_stderr}"
    );
    assert!(
        pred_stderr.contains("/survey_note: duplicate object key"),
        "stderr must carry the pointer: {pred_stderr}"
    );
    assert!(
        !out.exists(),
        "a failed measurement must not write a report"
    );

    // Questions duplicate unknown key: exit 1 with line + pointer.
    let questions_text = fs::read_to_string(&questions).expect("questions text");
    let bad_questions = inject_line(
        &questions_text,
        "\"id\":\"demo_0\"",
        "\"id\":\"demo_0\",\"survey_note\":1,\"survey_note\":2",
    );
    fs::write(&questions, bad_questions).expect("write questions");
    fs::write(&predictions, format!("{clean_line}\n")).expect("restore predictions");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let questions_stderr = stderr(&output);
    assert!(
        questions_stderr.contains("/survey_note: duplicate object key"),
        "questions stderr: {questions_stderr}"
    );

    // Answers duplicate unknown key: exit 1 with line + pointer.
    write_dataset(&dataset, &cases);
    let answers_text = fs::read_to_string(&answers).expect("answers text");
    let bad_answers = inject_line(
        &answers_text,
        "\"id\":\"demo_0\"",
        "\"id\":\"demo_0\",\"survey_note\":1,\"survey_note\":2",
    );
    fs::write(&answers, bad_answers).expect("write answers");
    let output = run_tool(&dataset, &predictions, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let answers_stderr = stderr(&output);
    assert!(
        answers_stderr.contains("/survey_note: duplicate object key"),
        "answers stderr: {answers_stderr}"
    );
}
