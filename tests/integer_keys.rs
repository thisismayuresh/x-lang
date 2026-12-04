//! Integer (and float) keys in object literals — parser, runtime, and
//! formatter port of `xpy/tests/test_integer_keys.py`.
//!
//! ``Object<integer, T>`` maps take integer keys: ``{ 200: {...} }`` parses
//! with ``key_is_number`` set, runs with ``m[200]`` subscripting (``m[200]``
//! and ``m["200"]`` are different keys), destructures as ``{ 200: x }``, and
//! formats back out with the numeric key intact.
//!
//! The reference's typecheck half (`IntegerKeyTypecheckTests`, driven by its
//! `check_source` helper) is not ported: this port has no static typechecker
//! (see `PORT_GAPS.md`). AST-shape assertions reach into the public
//! `x_lang::ast` types (the Rust twin of the reference's
//! `Index`/`Literal`/`Member`/`OptionalChain` node checks).

use std::process::Command;

use x_lang::api::{self, run_files};
use x_lang::ast::{
    DeclKind, Expr, ExprKind, LiteralValue, ObjectEntry, Pattern, Program, SegmentKind, StmtKind,
    VarDecl,
};
use x_lang::formatter::format_source;
use x_lang::parser::{ParserOptions, parse_str};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn ok(source: &str, expected: &[&str]) {
    let result = run(source);
    assert!(result.ok, "source:\n{source}\nerrors: {:?}", result.errors);
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "source:\n{source}\noutput: {:?}",
        result.output
    );
}

/// Strict parse — the reference's `parse(...)` for the `errors == []` tests.
fn parsed(source: &str) -> Program {
    parse_str(source, ParserOptions::default())
        .unwrap_or_else(|error| panic!("parse failed: {}", error.message))
}

/// Assert the source fails to *parse* with a message containing `needle`.
fn parse_err(source: &str, needle: &str) {
    let error = parse_str(source, ParserOptions::default()).expect_err("expected a parse error");
    assert!(
        error.message.contains(needle),
        "expected `{needle}` in `{}`",
        error.message
    );
}

/// The first top-level `let`/`const` variable declaration.
fn first_var(program: &Program) -> &VarDecl {
    let Some(declaration) = program.declarations.first() else {
        panic!("no declarations");
    };
    let DeclKind::Statement(statement) = &declaration.kind else {
        panic!(
            "expected a statement declaration, got {:?}",
            declaration.kind
        );
    };
    let StmtKind::Variable(variable) = &statement.kind else {
        panic!("expected a variable statement, got {:?}", statement.kind);
    };
    variable
}

/// The initializer expression of the first top-level variable declaration.
fn first_initializer(program: &Program) -> &Expr {
    first_var(program)
        .initializer
        .as_ref()
        .expect("expected an initializer")
}

fn object_entries(expression: &Expr) -> &[ObjectEntry] {
    match &expression.kind {
        ExprKind::Object(object) => &object.entries,
        other => panic!("expected an object literal, got {other:?}"),
    }
}

/// Run `source` through the `xrs` CLI and return
/// `(exit_code, stdout_lines, stderr)` — the pattern from `tests/cli_exit.rs`.
fn xrs_run(source: &str) -> (Option<i32>, Vec<String>, String) {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("xrs-intkey-cli-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, source).expect("write temp source");
    let output = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .args(["run", "--color", "never"])
        .arg(&path)
        .output()
        .expect("spawn xrs");
    let _ = std::fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    (
        output.status.code(),
        stdout,
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn formats(source: &str, expected: &str) {
    let formatted = format_source(source, Some("<test>"))
        .unwrap_or_else(|error| panic!("format failed: {}", error.user_message()));
    assert_eq!(formatted, expected, "source: {source:?}");
    // Formatting must be idempotent (the reference's `assert_formats`).
    let again = format_source(&formatted, Some("<test>"))
        .unwrap_or_else(|error| panic!("reformat failed: {}", error.user_message()));
    assert_eq!(again, expected, "not idempotent for: {source:?}");
}

// ── IntegerKeyParserTests ─────────────────────────────────────────────

#[test]
fn number_key_is_recorded_as_numeric() {
    let program = parsed("let m = { 200: 1, \"x\": 2 };");
    let entries = object_entries(first_initializer(&program));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].key.as_deref(), Some("200"));
    assert!(entries[0].key_is_number);
    assert_eq!(entries[1].key.as_deref(), Some("x"));
    assert!(!entries[1].key_is_number);
}

#[test]
fn float_key_is_numeric_too() {
    let program = parsed("let m = { 1.5: \"a\" };");
    let entries = object_entries(first_initializer(&program));
    assert_eq!(entries.len(), 1);
    assert!(entries[0].key_is_number);
    assert_eq!(entries[0].key.as_deref(), Some("1.5"));
}

#[test]
fn number_key_shorthand_is_a_parse_error() {
    parse_err("let m = { 200 };", "Expected ':' after object field name");
}

#[test]
fn numeric_destructuring_field_parses() {
    let program = parsed("const { 200: x } = m;");
    let pattern = first_var(&program).pattern.as_ref().expect("pattern");
    let Pattern::Object { fields, rest_name } = pattern else {
        panic!("expected an object pattern, got {pattern:?}");
    };
    assert!(rest_name.is_none());
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "200");
    assert_eq!(fields[0].pattern, Pattern::Binding("x".to_string()));
}

#[test]
fn numeric_destructuring_shorthand_is_a_parse_error() {
    parse_err(
        "const { 200 } = m;",
        "Expected ':' after numeric binding field",
    );
}

// ── skipped: typecheck not ported (PORT_GAPS) ────────────────────────
// IntegerKeyTypecheckTests (10 tests) are not ported — each drives the
// reference's `check_source` helper (the static typechecker), which the
// Rust port does not have (PORT_GAPS.md "Static type checker"):
//   test_integer_keys_match_an_integer_object_type
//   test_string_key_is_rejected_for_an_integer_object_type
//   test_integer_key_is_rejected_for_a_string_object_type
//   test_wrong_value_type_names_the_numeric_key
//   test_float_key_matches_a_float_object_type
//   test_float_key_is_rejected_for_an_integer_object_type
//   test_nested_object_values_with_numeric_keys
//   test_function_returning_an_integer_keyed_object
//   test_dot_number_access_is_typechecked
//   test_incompatible_return_reports_readable_record_types

// ── IntegerKeyRuntimeTests ────────────────────────────────────────────

#[test]
fn print_shows_integer_keys() {
    ok("let m = { 200: 1 }\nprint(m)", &["{200: 1}"]);
}

#[test]
fn integer_and_string_keys_are_distinct_entries() {
    ok(
        "let m = { 200: \"int\", \"200\": \"str\" }\nprint(m[200], m[\"200\"])",
        &["int str"],
    );
}

#[test]
fn computed_integer_subscript() {
    ok("let m = { 200: 1 }\nlet k = 200\nprint(m[k])", &["1"]);
}

// The Python file's `test_string_subscript_on_an_integer_keyed_map_fails`
// expects exit 1 + "IndexOutOfBounds", but that expectation fails against
// the reference itself after the falsy-null edit: a missing key yields
// `null` (confirmed by running the reference — prints `null`, exit 0).
// Rust matches the reference, so the port asserts the confirmed behavior.
#[test]
fn string_subscript_on_an_integer_keyed_map_returns_null() {
    ok("let m = { 200: 1 }\nprint(m[\"200\"])", &["null"]);
}

#[test]
fn numeric_field_destructuring() {
    ok("const { 200: x } = { 200: 7 }\nprint(x)", &["7"]);
}

#[test]
fn numeric_match_pattern() {
    ok(
        "print(match (200) { 200 => \"yes\", _ => \"no\" })",
        &["yes"],
    );
}

// rust bug: `({...})` — a parenthesized object literal — fails to parse
// with "Expected a name": the speculative arrow-parameter parse tries the
// `{...}` as a record type, and although that speculation is discarded,
// the recovered error stays in the program's error list. The reference
// parses it and prints 7. (Same root cause as the pending case in
// `tests/objects_delete.rs`.)
#[test]
#[ignore = "rust bug: parenthesized object literal `({...})` leaks a speculative parse error"]
fn numeric_object_match_pattern() {
    ok(
        "print(match ({ 200: 7 }) { { 200: v } => v, _ => 0 })",
        &["7"],
    );
}

#[test]
fn dot_number_access_parses_as_subscript() {
    let program = parsed("let a = m.200.array[0];");
    // Outermost: `…[0]`.
    let ExprKind::Index { object, index } = &first_initializer(&program).kind else {
        panic!(
            "expected an index expression, got {:?}",
            first_initializer(&program).kind
        );
    };
    assert!(
        matches!(&index.kind, ExprKind::Literal(LiteralValue::Int(0))),
        "expected literal 0, got {index:?}"
    );
    // Then the `.array` member.
    let ExprKind::Member {
        object: member_object,
        name,
    } = &object.kind
    else {
        panic!("expected a member expression, got {:?}", object.kind);
    };
    assert_eq!(name, "array");
    // Innermost: `m.200` as a subscript with a numeric literal index.
    let ExprKind::Index {
        object: subscript_object,
        index: subscript_index,
    } = &member_object.kind
    else {
        panic!("expected an index expression, got {:?}", member_object.kind);
    };
    assert!(
        matches!(&subscript_object.kind, ExprKind::Identifier(name) if name == "m"),
        "expected identifier `m`, got {subscript_object:?}"
    );
    assert!(
        matches!(
            &subscript_index.kind,
            ExprKind::Literal(LiteralValue::Int(200))
        ),
        "expected literal 200, got {subscript_index:?}"
    );
}

#[test]
fn dot_optional_number_access_parses_as_index_segment() {
    let program = parsed("let a = m?.200;");
    let ExprKind::OptionalChain(chain) = &first_initializer(&program).kind else {
        panic!(
            "expected an optional chain, got {:?}",
            first_initializer(&program).kind
        );
    };
    assert_eq!(chain.segments.len(), 1);
    let segment = &chain.segments[0];
    assert!(segment.optional);
    let SegmentKind::Index(value) = &segment.kind else {
        panic!("expected an index segment, got {:?}", segment.kind);
    };
    assert!(
        matches!(&value.kind, ExprKind::Literal(LiteralValue::Int(200))),
        "expected literal 200, got {value:?}"
    );
}

#[test]
fn dot_number_access_runs() {
    ok(
        "let m = { 200: { \"array\": [7] } }\nprint(m.200.array[0], m.200)",
        &["7 {array: [7]}"],
    );
}

#[test]
fn dot_number_access_with_cli() {
    let (code, stdout, stderr) = xrs_run("let m = { 200: 1, 210: 2 }\nprint(m.200, m.210)\n");
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stdout.join("\n").contains("1 2"), "stdout: {stdout:?}");
}

// ── IntegerKeyFormatterTests ──────────────────────────────────────────

#[test]
fn numeric_keys_stay_inline() {
    formats("let m={200:1,210:2};\n", "let m = { 200: 1, 210: 2 };\n");
}

#[test]
fn float_and_string_keys_keep_their_spelling() {
    formats(
        "let m={1.5:\"a\",\"200\":1};\n",
        "let m = { 1.5: \"a\", \"200\": 1 };\n",
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: `numeric_object_match_pattern` (ignored above) —
//   `match ({ 200: 7 }) { { 200: v } => v, _ => 0 }` fails to parse with
//   "Expected a name": the speculative arrow-parameter parse treats the
//   parenthesized `{...}` as a record type and keeps the recovered error
//   even though the speculation is discarded. The reference prints 7.
//   (Not integer-key-specific: `print(({ a: 7 }))` fails the same way.)
// - The reference file's `test_string_subscript_on_an_integer_keyed_map_fails`
//   expects exit 1 + "IndexOutOfBounds"; after the falsy-null edit the
//   reference itself returns `null`/exit 0 (the Python test fails against
//   it). `string_subscript_on_an_integer_keyed_map_returns_null` above
//   asserts the reference's confirmed behavior, which Rust matches.
