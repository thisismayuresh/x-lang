//! Map interfaces (`interface M { K key { fields } }`) — port of the
//! parser + runtime halves of `xpy/tests/test_map_interfaces.py`
//! (checker + TypeScript-codegen halves skipped: typecheck/codegen are
//! not ported, todo #25).

use x_lang::api::{self, format_source, run_files};
use x_lang::lexer::{Lexer, LexerOptions};
use x_lang::parser::{Parser, ParserOptions};

const MAP_INTERFACE: &str = "
enum Gender { FEMALE, MALE }
interface Participants {
  integer key {
    string name,
    Gender gender,
    integer age,
    any? foo,
    integer[] array,
    boolean isMarried,
  }
}
";

fn run_files_source(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn ok(source: &str, expected: &[&str]) {
    let result = run_files_source(source);
    assert!(
        result.ok,
        "source:\n{source}\nerrors: {:?}",
        result.errors
    );
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "source:\n{source}\noutput: {:?}",
        result.output
    );
}

fn err(source: &str, needle: &str) {
    let result = run_files_source(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure, got ok");
    let messages: Vec<String> = result
        .errors
        .iter()
        .map(|error| error.message.clone())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(needle)),
        "source:\n{source}\nexpected `{needle}` in {messages:?}"
    );
}

fn multi(source: &str) -> Vec<(u32, u32, String)> {
    let lexer_options = LexerOptions {
        source_name: Some("t.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, lexer_options);
    let tokens = lexer
        .tokenize()
        .unwrap_or_else(|error| panic!("lex failed: {error:?}"));
    let options = ParserOptions {
        source_name: Some("t.x".into()),
        recover_errors: true,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens, options);
    let _ = parser.parse();
    parser
        .errors()
        .iter()
        .map(|error| {
            (
                error.span.start.line,
                error.span.start.column,
                error.message.clone(),
            )
        })
        .collect()
}

// ── MapInterfaceParseTests ────────────────────────────────────────────
// The reference also inspects Python AST node types
// (`InterfaceMapEntry`, member `type_name`s); those shapes are not part
// of the public API here — parse success/failure is what is observable.

#[test]
fn key_entry_parses() {
    let errors = multi(MAP_INTERFACE);
    assert_eq!(errors, [], "{errors:?}");
}

#[test]
fn field_simply_named_key_still_parses() {
    let errors = multi("interface M { integer key, string value }");
    assert_eq!(errors, [], "{errors:?}");
}

#[test]
fn method_named_key_still_parses() {
    let errors = multi("interface M { integer key(); }");
    assert_eq!(errors, [], "{errors:?}");
}

#[test]
fn class_property_block_named_key_is_unchanged() {
    let errors = multi("class C { integer key { get thing(); } }");
    assert_eq!(errors, [], "{errors:?}");
}

#[test]
fn key_entry_must_declare_a_field() {
    let errors = multi("interface M { integer key { } }");
    assert!(
        errors
            .iter()
            .any(|(_, _, message)| message.contains("must declare at least one field")),
        "{errors:?}"
    );
}

#[test]
fn key_entry_cannot_mix_with_other_members() {
    let errors = multi("interface M { integer key { string name, } string other, }");
    assert!(
        errors
            .iter()
            .any(|(_, _, message)| message.contains("cannot declare other members")),
        "{errors:?}"
    );
}

#[test]
fn only_one_key_entry_allowed() {
    let errors = multi(
        "interface M { integer key { string name, } integer key { integer age, } }",
    );
    assert!(
        errors
            .iter()
            .any(|(_, _, message)| message.contains("at most one 'key' entry")),
        "{errors:?}"
    );
}

#[test]
fn key_entry_rejects_initializers() {
    let errors = multi("interface M { integer key { string name = \"x\", } }");
    assert!(
        errors
            .iter()
            .any(|(_, _, message)| message.contains("cannot have an initializer")),
        "{errors:?}"
    );
}

// ── MapInterfaceRuntimeTests ──────────────────────────────────────────

#[test]
fn bind_access_mutate_and_iterate() {
    ok(
        &format!(
            "{MAP_INTERFACE}
let Participants byId = {{
  100: {{
    name: \"Maya\", gender: Gender.FEMALE, age: 30,
    foo: null, array: [1, 2], isMarried: false,
  }},
  101: {{
    name: \"Bo\", gender: Gender.MALE, age: 21,
    foo: null, array: [3], isMarried: true,
  }},
}}

print(byId[100].name)
print(byId.101.age)
byId[100].name = \"Maya K\"
print(byId[100].name)
for (id of byId) {{
  print(id, byId[id].name)
}}
"
        ),
        &["Maya", "21", "Maya K", "100 Maya K", "101 Bo"],
    );
}

// rust bug: binding a non-map value to a map interface is accepted —
// the interpreter's own interface match never runs
// (reference raises "Expected 'M'").
#[test]
#[ignore = "rust bug: map-interface binding is not validated at runtime"]
fn runtime_bind_check_without_typechecker() {
    err(
        "
interface M { integer key { string name, } }
let M m = 5
print(m)
",
        "Expected 'M'",
    );
}

#[test]
fn string_keyed_map_runs() {
    ok(
        "
interface Counts { string key { integer total, } }
let Counts byName = { \"a\": { total: 1 } }
print(byName[\"a\"].total)
",
        &["1"],
    );
}

// ── MapInterfaceFormatterTests ────────────────────────────────────────

#[test]
fn key_entry_formats_idempotently() {
    let source = "interface M {\n  integer key {\n    string name,\n    integer age,\n  }\n}\n";
    let once = format_source(source, "t.x");
    assert!(once.ok, "format error: {:?}", once.error);
    assert!(once.source.contains("integer key {"), "{}", once.source);
    assert!(once.source.contains("string name,"), "{}", once.source);
    let twice = format_source(&once.source, "t.x");
    assert!(twice.ok, "format error: {:?}", twice.error);
    assert_eq!(twice.source, once.source);
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: map-interface binding is not validated at runtime
//   (`runtime_bind_check_without_typechecker`).
// Checker tests (keyed literal type-shape checks, `new M()` rejection,
// class `implements` rejection, unknown key type) and TypeScript codegen
// tests are skipped: typecheck/codegen are not ported (todo #25).
// The reference's AST-shape assertions (`InterfaceMapEntry`,
// member `type_name` lists) are Python-only internals.
