//! Pre-execution type conformance checks.
//!
//! Expectations were produced with the Python reference at
//! `/tmp/opencode/xpy` for the same sources; the cases below pin the
//! message, span, notes, and the `type_checker`/`strict_typing` gates.

use std::path::Path;

use x_lang::api::{self, FilePair};
use x_lang::config::{self, Config};

fn single(name: &str, source: &str) -> Vec<FilePair> {
    vec![(name.to_string(), source.to_string())]
}

fn config(toml: &str) -> Config {
    config::config_from_str(toml, Path::new("x.toml")).expect("valid x.toml")
}

fn run(source: &str, cfg: &Config) -> api::RunResult {
    api::run_files_with_config(
        &single("main.x", source),
        Some("main.x"),
        &[],
        false,
        Some(cfg),
    )
}

fn messages(result: &api::RunResult) -> Vec<&str> {
    result
        .errors
        .iter()
        .map(|error| error.message.as_str())
        .collect()
}

const USER_REPORT: &str = "integer function hello() {\n    let integer a =\"Hello\"\n    print(a)\n    return \"hello world\";\n}\n\nprint(hello());\n";

#[test]
fn bare_return_is_allowed_in_void_functions_and_methods() {
    let source = r#"
void function stop(integer value) {
    if (value < 0) {
        return;
    }
    print(value);
}

class Box {
    void close() {
        return;
    }
}

function main() {
    stop(-1);
    stop(3);
    let Box box = new Box();
    box.close();
    return 0;
}
"#;
    let result = run(source, &config(""));
    assert!(
        result.ok,
        "bare return in void code should not be a type error: {:?}",
        result.errors
    );
    assert_eq!(result.output, vec!["3".to_string()]);
}

#[test]
fn reported_strict_program_rejects_initializer_and_return() {
    let result = run(USER_REPORT, &config("[features]\nstrict_typing = true\n"));
    assert!(!result.ok, "expected type errors: {:?}", result.errors);
    assert_eq!(result.output, [] as [std::string::String; 0]);
    assert_eq!(
        messages(&result),
        vec![
            "Cannot assign 'string' to 'a' of type 'integer'",
            "Return type 'string' is not compatible with 'integer'",
        ]
    );
    let first = &result.errors[0];
    assert_eq!(
        (first.kind, first.line, first.column),
        ("type", Some(2), Some(5))
    );
    assert_eq!((first.end_line, first.end_column), (Some(2), Some(26)));
    assert_eq!(first.notes, vec!["expected `integer`, found `string`"]);
    let second = &result.errors[1];
    assert_eq!((second.line, second.column), (Some(4), Some(5)));
    assert_eq!((second.end_line, second.end_column), (Some(4), Some(25)));
    assert_eq!(second.notes, [] as [std::string::String; 0]);
}

#[test]
fn type_checker_runs_without_strict_typing() {
    let result = run(USER_REPORT, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(result.errors.len(), 2);
}

#[test]
fn type_checker_gate_disables_the_pass() {
    let cfg = config("[features]\ntype_checker = false\nstrict_typing = true\n");
    let result = run(USER_REPORT, &cfg);
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(result.output, vec!["Hello", "hello world"]);
}

#[test]
fn numeric_widening_and_object_targets_are_allowed() {
    let source = "let float f = 1;\nlet object o = 1;\nlet integer[] xs = [1, 2];\nprint(f);\nprint(o);\nprint(xs);\n";
    let result = run(source, &Config::default());
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(result.output, vec!["1", "1", "[1, 2]"]);
}

#[test]
fn assignment_and_argument_mismatches_are_reported() {
    let source = "let integer x = 1;\nx = \"s\";\ninteger function f(integer a) { return a; }\nprint(f(\"s\"));\n";
    let result = run(source, &Config::default());
    assert!(!result.ok);
    assert_eq!(
        messages(&result),
        vec![
            "Cannot assign 'string' to 'x' of type 'integer'",
            "Argument 1 of 'f' has type 'string', expected 'integer'",
        ]
    );
    assert_eq!(result.errors[0].line, Some(2));
    assert_eq!(result.errors[0].column, Some(1));
    assert_eq!(result.errors[1].line, Some(4));
}

#[test]
fn missing_return_value_is_reported() {
    let source = "integer function f() {\n  let integer x = 1;\n}\nprint(f());\n";
    let result = run(source, &Config::default());
    assert!(!result.ok);
    assert_eq!(
        messages(&result),
        vec!["Function 'f' must return a value of type 'integer'"]
    );
    assert_eq!(result.errors[0].line, Some(1));
    assert_eq!(result.errors[0].column, Some(1));
}

fn render_first(result: &api::RunResult, source: &str) -> String {
    use x_lang::diagnostics::{Diagnostic, Position, Span};

    let error = &result.errors[0];
    let line = error.line.expect("line");
    let column = error.column.expect("column");
    let span = Span::new(
        Position::new(line, column),
        Position::new(
            error.end_line.unwrap_or(line),
            error.end_column.unwrap_or(column),
        ),
    );
    Diagnostic::error(error.message.clone(), span)
        .with_source_name(error.file.as_deref().unwrap_or("main.x"))
        .render(source)
}

#[test]
fn statement_spans_stay_width_one_where_the_reference_does() {
    // The reference's `for`-header declaration and multi-line assignment
    // diagnostics fall back to a single caret at the statement start.
    let for_header = "function main() {\n    for (let integer i = \"x\"; i < 1; i = i + 1) {\n        print(i);\n    }\n}\n";
    let result = run(for_header, &Config::default());
    assert!(!result.ok);
    let rendered = render_first(&result, for_header);
    assert!(
        rendered.contains("  |     ^ Cannot assign 'string' to 'i' of type 'integer'"),
        "rendered:\n{rendered}"
    );

    let multiline = "function main() {\n    let integer a = 1\n    a =\n        \"x\"\n}\n";
    let result = run(multiline, &Config::default());
    assert!(!result.ok);
    let rendered = render_first(&result, multiline);
    assert!(
        rendered.contains("  |     ^ Cannot assign 'string' to 'a' of type 'integer'"),
        "rendered:\n{rendered}"
    );
}

#[test]
fn interface_literal_reports_missing_required_member() {
    let source = r#"enum Gender { FEMALE = "female", MALE = "male" }
interface UserDetails {
  string name,
  Gender gender,
  integer age,
}
UserDetails function getUser() {
  return { name: "A", age: 20 };
}
print(getUser());
"#;
    let result = run(source, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(
        messages(&result),
        vec!["Return type '{ name: string, age: integer }' is not compatible with 'UserDetails'"]
    );
    assert_eq!(
        result.errors[0].notes,
        vec!["missing required member `gender: Gender`"]
    );
    assert_eq!(
        (result.errors[0].line, result.errors[0].column),
        (Some(8), Some(3))
    );
}

#[test]
fn generic_object_map_checks_value_shape() {
    let missing = r#"enum Gender { FEMALE = "female", MALE = "male" }
interface UserDetails {
  string name,
  Gender gender,
  integer age,
}
Object<string, UserDetails> function getUsers() {
  return { a: { name: "A", age: 20 } };
}
print(getUsers());
"#;
    let result = run(missing, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(
        messages(&result),
        vec![
            "Return type '{ a: { name: string, age: integer } }' is not compatible with 'Object<string, UserDetails>'"
        ]
    );

    let valid = missing.replace("age: 20", "gender: Gender.MALE, age: 20");
    let result = run(&valid, &Config::default());
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(result.output, vec!["{a: {name: A, gender: MALE, age: 20}}"]);
}

#[test]
fn map_interface_literal_checks_value_shape() {
    let missing = r#"enum Gender { FEMALE = "female", MALE = "male" }
interface Participants {
  integer key {
    string name,
    Gender gender,
    integer age,
  }
}
Participants function getParticipants() {
  return { 1: { name: "A", age: 20 } };
}
print(getParticipants());
"#;
    let result = run(missing, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(
        messages(&result),
        vec![
            "Return type '{ 1: { name: string, age: integer } }' is not compatible with 'Participants'"
        ]
    );

    let valid = missing.replace("age: 20", "gender: Gender.FEMALE, age: 20");
    let result = run(&valid, &Config::default());
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(
        result.output,
        vec!["{1: {name: A, gender: FEMALE, age: 20}}"]
    );
}

#[test]
fn one_argument_object_shorthand_checks_interface_shape() {
    let source = r#"enum Gender { FEMALE = "female", MALE = "male" }
interface UserDetails {
  string name,
  Gender gender,
  integer age,
}
Object<UserDetails> function getUser() {
  return { name: "A", age: 20 };
}
print(getUser());
"#;
    let result = run(source, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(
        messages(&result),
        vec!["Return type '{ name: string, age: integer }' is not compatible with 'UserDetails'"]
    );
    assert_eq!(
        result.errors[0].notes,
        vec!["missing required member `gender: Gender`"]
    );

    let valid = source.replace("age: 20", "gender: Gender.MALE, age: 20");
    let result = run(&valid, &Config::default());
    assert!(result.ok, "{:?}", result.errors);
    assert_eq!(result.output, vec!["{name: A, gender: MALE, age: 20}"]);
}

#[test]
fn direct_object_for_two_argument_map_reports_map_hint_and_missing_fields() {
    let source = r#"enum Gender { FEMALE = "female", MALE = "male" }
interface UserDetails {
  string name,
  Gender gender,
  integer age,
}
Object<string, UserDetails> function getUser() {
  return { name: "A", age: 20 };
}
print(getUser());
"#;
    let result = run(source, &Config::default());
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(
        messages(&result),
        vec![
            "Return type '{ name: string, age: integer }' is not compatible with 'Object<string, UserDetails>'"
        ]
    );
    assert_eq!(
        result.errors[0].notes,
        vec![
            "`Object<UserDetails>` is a map; return `UserDetails` for a single object",
            "map value missing required member `gender: Gender`",
        ]
    );
}
