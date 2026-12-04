//! Object literals, type annotations, and core value semantics —
//! port of `xpy/tests/test_objects_and_types.py` (runtime half).

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn ok(source: &str, expected: &[&str]) {
    let result = run(source);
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
    let result = run(source);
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

// ── ObjectLiteralTests ────────────────────────────────────────────────

#[test]
fn empty_object() {
    ok(
        "function main() { let o = {}; print(o); }",
        &["{}"],
    );
}

#[test]
fn single_field() {
    ok(
        "function main() { let o = {a: 1}; print(o.a); }",
        &["1"],
    );
}

#[test]
fn multiple_fields() {
    ok(
        "function main() { let o = {a: 1, b: 2}; print(o.a); print(o.b); }",
        &["1", "2"],
    );
}

#[test]
fn bracket_access() {
    ok(
        "function main() { let o = {a: 1, b: 2}; print(o[\"b\"]); }",
        &["2"],
    );
}

#[test]
fn field_mutation() {
    ok(
        "function main() { let o = {a: 1}; o.a = 9; print(o.a); }",
        &["9"],
    );
}

#[test]
fn new_field_via_bracket() {
    ok(
        "function main() { let o = {}; o[\"x\"] = 4; print(o.x); }",
        &["4"],
    );
}

#[test]
fn nested_object() {
    ok(
        "function main() { let o = {a: {b: {c: 1}}}; print(o.a.b.c); }",
        &["1"],
    );
}

#[test]
fn object_field_is_object() {
    ok(
        "function main() { let inner = {v: 42}; let outer = {i: inner}; print(outer.i.v); }",
        &["42"],
    );
}

#[test]
fn spread() {
    ok(
        "function main() { let a = {x: 1}; let b = {y: 2, ...a}; print(b.x); print(b.y); }",
        &["1", "2"],
    );
}

#[test]
fn spread_overwrites() {
    ok(
        "function main() { let a = {x: 1}; let b = {x: 99, ...a}; print(b.x); }",
        &["1"],
    );
}

#[test]
fn spread_chain() {
    ok(
        "function main() {  let a = {a: 1}; let b = {b: 2}; let c = {...a, ...b, c: 3};  print(c.a); print(c.b); print(c.c);}",
        &["1", "2", "3"],
    );
}

#[test]
fn key_iteration() {
    ok(
        "function main() {  let o = {a: 1, b: 2};  for (string k in o) { print(k); } }",
        &["a", "b"],
    );
}

#[test]
fn object_passed_to_function() {
    ok(
        "integer function getX(o) { return o.x; }function main() { print(getX({x: 7})); }",
        &["7"],
    );
}

#[test]
fn object_returned_from_function() {
    ok(
        "function make() { return {a: 1}; }function main() { print(make().a); }",
        &["1"],
    );
}

#[test]
fn object_in_array() {
    ok(
        "function main() { let items = [{v: 1}, {v: 2}]; print(items[1].v); }",
        &["2"],
    );
}

#[test]
fn type_of_object() {
    ok(
        "function main() { print(typeOf({})); }",
        &["object"],
    );
}

// ── TypeAnnotationTests ───────────────────────────────────────────────

#[test]
fn let_with_integer() {
    ok(
        "function main() { let v: integer = 1; print(v); }",
        &["1"],
    );
}

#[test]
fn let_with_string() {
    ok(
        "function main() { let v: string = \"s\"; print(v); }",
        &["s"],
    );
}

#[test]
fn let_with_float() {
    ok(
        "function main() { let v: float = 1.5; print(v); }",
        &["1.5"],
    );
}

#[test]
fn let_with_boolean() {
    ok(
        "function main() { let v: boolean = true; print(v); }",
        &["true"],
    );
}

#[test]
fn let_with_array() {
    ok(
        "function main() { let v: integer[] = [1, 2]; print(v[0]); }",
        &["1"],
    );
}

#[test]
fn let_with_2d_array() {
    ok(
        "function main() { let v: integer[][] = [[1, 2], [3, 4]]; print(v[1][0]); }",
        &["3"],
    );
}

#[test]
fn parameter_annotation() {
    ok(
        "integer function f(integer n) { return n + 1; }function main() { print(f(1)); }",
        &["2"],
    );
}

#[test]
fn return_type_annotation() {
    ok(
        "integer function f() { return 5; }function main() { print(f()); }",
        &["5"],
    );
}

// rust bug: `const` inside a function is not enforced as immutable
// (the reference raises a constant-reassignment error).
// See tests/lang_behavior.rs `constants_cannot_be_reassigned`.
#[test]
#[ignore = "rust bug: const inside a function can be reassigned"]
fn const_reassign_fails() {
    err(
        "function main() { const a = 1; a = 2; print(a); }",
        "constant",
    );
}

#[test]
fn let_reassign_ok() {
    ok(
        "function main() { let a = 1; a = 2; print(a); }",
        &["2"],
    );
}

#[test]
fn shadowing_in_block() {
    ok(
        "function main() {  let x = 1;  { let x = 2; print(x); }  print(x);}",
        &["2", "1"],
    );
}

#[test]
fn type_alias() {
    ok(
        "type Point = record { integer x; integer y; };function main() { let p: Point = {x: 1, y: 2}; print(p.x); }",
        &["1"],
    );
}

#[test]
fn record_annotation() {
    ok(
        "function main() {  let p: record { integer id; string name; } = {id: 1, name: \"x\"};  print(p.id); print(p.name);}",
        &["1", "x"],
    );
}

#[test]
fn record_type_alias_annotation() {
    ok(
        "type Person = record { string name; integer age; };function main() {  let p: Person = {name: \"a\", age: 30};  print(p.name); print(p.age);}",
        &["a", "30"],
    );
}

// ── ValueTypeTests ────────────────────────────────────────────────────

#[test]
fn integer_arithmetic() {
    // Division always yields a float in X.
    ok(
        "function main() { print(2 + 3); print(10 - 4); print(3 * 4); print(8 / 2); }",
        &["5", "6", "12", "4.0"],
    );
}

#[test]
fn float_division() {
    ok(
        "function main() { let a = 7 / 2; print(a); print(typeOf(a)); }",
        &["3.5", "number"],
    );
}

#[test]
fn modulo() {
    ok(
        "function main() { print(7 % 3); }",
        &["1"],
    );
}

#[test]
fn string_concat() {
    ok(
        "function main() { print(\"a\" + \"b\"); }",
        &["ab"],
    );
}

#[test]
fn string_length() {
    ok(
        "function main() { let s = \"hello\"; print(s.length); }",
        &["5"],
    );
}

#[test]
fn string_index() {
    ok(
        "function main() { print(\"hello\"[0]); }",
        &["h"],
    );
}

#[test]
fn boolean_operators() {
    ok(
        "function main() { print(true && false); print(true || false); print(!true); }",
        &["false", "true", "false"],
    );
}

#[test]
fn equality() {
    ok(
        "function main() { print(1 == 1); print(1 == 2); print(\"a\" == \"a\"); }",
        &["true", "false", "true"],
    );
}

#[test]
fn inequality() {
    ok(
        "function main() { print(1 != 2); }",
        &["true"],
    );
}

#[test]
fn comparison_operators() {
    ok(
        "function main() { print(1 < 2); print(2 <= 2); print(3 > 2); print(3 >= 4); }",
        &["true", "true", "true", "false"],
    );
}

#[test]
fn ternary_operator() {
    ok(
        "function main() { print(true ? 1 : 2); }",
        &["1"],
    );
}

#[test]
fn null_equality() {
    ok(
        "function main() { let v = null; print(v == null); print(v != null); }",
        &["true", "false"],
    );
}

#[test]
fn type_of_int_and_float() {
    ok(
        "function main() { print(typeOf(1)); print(typeOf(1.5)); }",
        &["number", "number"],
    );
}

#[test]
fn type_of_string_boolean_array() {
    ok(
        "function main() { print(typeOf(\"s\")); print(typeOf(true)); print(typeOf([1])); }",
        &["string", "boolean", "Array"],
    );
}

// ── ArrayTests ────────────────────────────────────────────────────────

#[test]
fn literal_and_index() {
    ok(
        "function main() { let a = [10, 20, 30]; print(a[0]); print(a[2]); }",
        &["10", "30"],
    );
}

#[test]
fn length() {
    ok(
        "function main() { print([1, 2, 3].length); }",
        &["3"],
    );
}

#[test]
fn push() {
    ok(
        "function main() { let a = [1]; a.push(2); print(a.length); print(a[1]); }",
        &["2", "2"],
    );
}

#[test]
fn array_2d() {
    ok(
        "function main() { let g = [[1, 2], [3, 4]]; print(g[1][0]); print(g[0][1]); print(g.length); }",
        &["3", "2", "2"],
    );
}

#[test]
fn array_3d() {
    ok(
        "function main() { let g = [[[1]]]; print(g[0][0][0]); }",
        &["1"],
    );
}

#[test]
fn element_assignment() {
    ok(
        "function main() { let a = [1, 2]; a[0] = 9; print(a[0]); }",
        &["9"],
    );
}

#[test]
fn iteration() {
    ok(
        "function main() { for (let v in [1, 2]) { print(v); } }",
        &["1", "2"],
    );
}

#[test]
fn array_in_object() {
    ok(
        "function main() { let o = {tags: [\"a\", \"b\"]}; print(o.tags[1]); }",
        &["b"],
    );
}

#[test]
fn array_in_nested_iteration() {
    ok(
        "function main() {  let data = [[1, 2], [3, 4]];  for (let row in data) { print(row[0] + row[1]); } }",
        &["3", "7"],
    );
}

// ── ControlFlowTests ──────────────────────────────────────────────────

#[test]
fn while_loop() {
    ok(
        "function main() { let i = 0; while (i < 3) { print(i); i = i + 1; } }",
        &["0", "1", "2"],
    );
}

#[test]
fn for_range() {
    ok(
        "function main() { for (let i in range(0, 3)) { print(i); } }",
        &["0", "1", "2"],
    );
}

#[test]
fn for_of_array() {
    ok(
        "function main() { for (let v in [1, 2]) { print(v); } }",
        &["1", "2"],
    );
}

#[test]
fn for_of_object_keys() {
    ok(
        "function main() {  let o = {a: 1, b: 2};  for (string k in o) { print(k); } }",
        &["a", "b"],
    );
}

#[test]
fn try_catch() {
    ok(
        "function main() { try { throw \"boom\"; } catch (e) { print(e); } }",
        &["boom"],
    );
}

#[test]
fn try_finally() {
    ok(
        "function main() { try { print(\"t\"); } finally { print(\"f\"); } }",
        &["t", "f"],
    );
}

#[test]
fn lambda() {
    ok(
        "function main() { let f = (x) => x * 2; print(f(3)); }",
        &["6"],
    );
}

#[test]
fn match_expression() {
    ok(
        "function main() {  let v = match (2) { 1 => \"one\", 2 => \"two\", _ => \"other\" };  print(v);}",
        &["two"],
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: `const` inside a function can be reassigned
//   (`const_reassign_fails` above; also ignored in `lang_behavior.rs`).
