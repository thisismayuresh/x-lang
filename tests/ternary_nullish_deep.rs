//! Ultra-deep interaction tests for ternary `?:`, nullish `??`, and the
//! optional-chain operators `?.`, `?.()`, and `?[index]` — chains, side
//! effects, precedence, and mid-chain error spans. Every expectation was
//! verified against the Python reference (extracted from git history)
//! before being asserted here.
//!
//! Precedence rules locked in by the passing tests (both implementations
//! agree):
//! - `??` binds tighter than `?:` — the ternary *condition* absorbs it
//!   (`a ?? b ? c : d` parses as `(a ?? b) ? c : d`), while each
//!   *branch* absorbs a trailing `??` (`t ? a : b ?? c` →
//!   `t ? a : (b ?? c)`); the ternary result itself is never
//!   re-coalesced.
//! - `??` binds looser than `+`, `*`, `==`, `>` — arithmetic and
//!   comparison stay inside its operands (`2 ?? 3 + 4` → `2`,
//!   `null ?? 3 + 4` → `7`).
//! - `??` cannot mix with `||`/`&&` without parentheses: a parse error
//!   in both implementations, reported at the operator that would be
//!   ambiguous.
//! - Ternary is right-associative; `?.[` is a parse error (`?[` is the
//!   optional index form).
//!
//! `?[index]` semantics (both agree): in-range element; out-of-range →
//! `undefined`; negative string index wraps; non-integer key →
//! `IndexOutOfBoundsException`; missing object key reads `undefined`
//! through `?[]` but `null` through plain `[]` (falsy-null edit in the
//! reference).
//!
//! Divergences from the reference are documented in the KNOWN
//! DIVERGENCES block at the bottom of this file; fixed ones are recorded
//! there too instead of leaving stale `#[ignore]`d tests.

use std::path::Path;

use x_lang::api::{self, run_files};
use x_lang::config;

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

/// Like [`run`], but through the config path so the pre-execution type
/// checker runs (the reference interpreter always validates).
fn run_typed(source: &str) -> api::RunResult {
    let cfg = config::config_from_str("", Path::new("x.toml")).expect("valid x.toml");
    api::run_files_with_config(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
        &[],
        false,
        Some(&cfg),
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

/// Assert the run fails and that *some* diagnostic contains `needle`
/// at exactly `line:column` (1-based, reference convention).
fn err_at(source: &str, needle: &str, line: u32, column: u32) {
    let result = run(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure, got ok");
    let hits: Vec<(Option<u32>, Option<u32>, &String)> = result
        .errors
        .iter()
        .filter(|error| error.message.contains(needle))
        .map(|error| (error.line, error.column, &error.message))
        .collect();
    assert!(
        !hits.is_empty(),
        "source:\n{source}\nexpected `{needle}` in {:?}",
        result.errors
    );
    assert_eq!(
        (hits[0].0, hits[0].1),
        (Some(line), Some(column)),
        "source:\n{source}\nerror: {}",
        hits[0].2
    );
}

// ── chains over null/undefined/real values, multiple ??, falsy ─────────

#[test]
fn chain_falls_back_over_null_and_undefined() {
    ok(
        r#"
let a = {"b": 11};
let b = {"c": "mid"};
let e = [0];
let u = undefined;
print(a?.b ?? "A");
print(null?.c ?? "A");
print(u?.c ?? "A");
print(b?.c ?? "miss");
print(e?[99]?.x ?? "idx");
print(u ?? "uf");
"#,
        &["11", "A", "A", "mid", "idx", "uf"],
    );
}

#[test]
fn deep_optional_chain_over_real_and_null() {
    ok(
        r#"
let deep = {"a": {"b": {"c": {"d": {"e": "leaf"}}}}};
let shallow = {"a": null};
print(deep?.a?.b?.c?.d?.e ?? "none");
print(shallow?.a?.b?.c?.d?.e ?? "none");
print(null?.a?.b?.c?.d?.e ?? "none");
"#,
        &["leaf", "none", "none"],
    );
}

#[test]
fn task_shape_chain_short_circuits_to_first_fallback() {
    ok(
        r#"
function f(x) { return "called:" + x; }
let a = null;
let a2 = {"b": "B"};
let d = null;
let g = {"h": "H"};
print(a?.b ?? "A" ?? d?[0]?.e ?? "B" ?? f?.(g?.h) ?? "C");
print(a2?.b ?? "A" ?? d?[0]?.e ?? "B" ?? f?.(g?.h) ?? "C");
print(f?.(g?.h) ?? "D");
"#,
        &["A", "B", "called:H"],
    );
}

#[test]
fn multiple_coalesce_falls_through_nullish_lefts() {
    ok(
        r#"
let x = null;
let y = undefined;
print(x ?? y ?? "both-nullish");
print(y ?? x ?? "both-nullish2");
let w = "";
print(w ?? y ?? "empty-wins");
let e = [];
print(e ?? null ?? "empty-arr");
"#,
        &["both-nullish", "both-nullish2", "", "[]"],
    );
}

#[test]
fn falsy_values_are_not_nullish() {
    ok(
        r#"
let z = 0;
print(z ?? 99);
print(z ? "t" : "f");
print("" ?? "x");
print(false ?? true);
let arr = [];
print(arr ?? "x");
"#,
        &["0", "f", "", "false", "[]"],
    );
}

#[test]
fn object_missing_key_reads_null_but_optional_index_reads_undefined() {
    ok(
        r#"
let o = {"k": "v"};
print(o?["k"]);
print(o["missing"]);
print(o?["missing"]);
let o2 = {};
print(o2[0]);
print(o2?[0]);
"#,
        &["v", "null", "undefined", "null", "undefined"],
    );
}

// ── ternary interacting with ??, ?. and ?[ ] in one expression ─────────

#[test]
fn ternary_condition_is_coalesce_expression() {
    ok(
        r#"
print(0 ?? true ? "c" : "d");
print(1 ?? 2 ? "t" : "f");
let cond = null;
print(cond ?? true ? "x" : "y");
print(0 ?? false ? "x" : "y");
print(null ?? true ? "a" : "b");
"#,
        &["d", "t", "x", "y", "a"],
    );
}

#[test]
fn ternary_branches_absorb_coalesce() {
    ok(
        r"
print(true ? 1 : 0 ?? 2);
print(false ? 1 : 0 ?? 2);
print(true ? null : 5 ?? 9);
",
        &["1", "0", "null"],
    );
}

#[test]
fn coalesce_and_optional_chains_in_ternary_branches() {
    ok(
        r#"
let a = null;
let obj = {"d": {"v": 1}, "e": ["E"]};
let fb = "FB";
print(a ?? obj ? obj?.d?.v : obj?.e?[0] ?? fb);
print(0 ?? obj ? obj?.d?.v : obj?.e?[0] ?? fb);
print(obj ?? a ? obj?.d?.v : obj?.e?[0] ?? fb);
print((a ?? obj) ? obj?.d?.v : obj?.e?[0] ?? fb);
"#,
        &["1", "E", "1", "1"],
    );
}

#[test]
fn ternary_is_right_associative() {
    ok(
        r#"
print(1 ? 2 : 3 ? 4 : 5);
print(0 ? 1 : 0 ? 2 : 3);
print(0 ? 1 : 0 ? 2 : 0 ? 3 : 4);
print(true ? false ? "in" : "mid" : "out");
"#,
        &["2", "3", "4", "mid"],
    );
}

// ── side-effect / evaluation ordering ──────────────────────────────────

#[test]
fn coalesce_evaluates_right_side_only_when_left_nullish() {
    ok(
        r#"
integer function log(string t, any v) { print(">>" + t); return v; }
print(log("lhs", null) ?? log("rhs", 1));
print(log("lhs2", 5) ?? log("rhs2", 1));
"#,
        &[">>lhs", ">>rhs", "1", ">>lhs2", "5"],
    );
}

#[test]
fn ternary_only_evaluates_taken_branch() {
    ok(
        r#"
function side(v) { print("side:" + v); return v; }
let t = true;
print(t ? side("then") : side("else"));
print(t ?? side("never"));
print(null ?? side("coal"));
"#,
        &["side:then", "then", "true", "side:coal", "coal"],
    );
}

#[test]
fn optional_chain_cuts_before_nested_calls_and_arguments() {
    ok(
        r#"
let o = null;
print(o?.x.y(print("never")) ?? "cut");
let cb = null;
print(cb?.(print("never2")) ?? "cut2");
"#,
        &["cut", "cut2"],
    );
}

#[test]
fn optional_call_arguments_only_evaluated_when_the_call_happens() {
    ok(
        r#"
function bump(string tag) { print("eval:" + tag); return tag; }
function realcb(string tag) { return "got:" + bump(tag); }
let cb = null;
print(cb?.(bump("arg")) ?? "skip");
print(realcb?.("callme") ?? "no");
print(cb?.() ?? "nocb");
"#,
        &["skip", "eval:callme", "got:callme", "nocb"],
    );
}

// ── non-null wrong kind still raises (agreeing error spans) ────────────

#[test]
fn optional_call_on_number_raises_not_callable() {
    err_at("let n = 5;\nprint(n?.());", "Value is not callable", 2, 7);
}

#[test]
fn optional_call_on_non_callable_variable_raises() {
    err_at(
        "let notfun = 3;\nprint(notfun?.());",
        "Value is not callable",
        2,
        7,
    );
}

#[test]
fn optional_index_on_number_raises() {
    err_at(
        "let n = 5;\nprint(n?[0]);",
        "integer values are not indexable",
        2,
        7,
    );
}

#[test]
fn optional_index_string_key_on_array_raises() {
    err_at(
        "let a = [1,2];\nprint(a?[\"k\"]);",
        "index must be an integer",
        2,
        7,
    );
}

#[test]
fn optional_index_bool_key_on_array_raises() {
    err_at(
        "let a = [1,2];\nprint(a?[true]);",
        "index must be an integer",
        2,
        7,
    );
}

#[test]
fn non_optional_index_oob_raises() {
    err_at(
        "let values = [1,2];\nprint(values[9]);",
        "out of range for array of length 2",
        2,
        7,
    );
}

#[test]
fn non_optional_index_on_number_raises() {
    err_at(
        "let n = 5;\nprint(n[0]);",
        "integer values are not indexable",
        2,
        7,
    );
}

#[test]
fn member_after_valid_chain_step_raises() {
    err_at(
        "let o = {\"x\": 1};\nprint(o?.x.y);",
        "Value has no member 'y'",
        2,
        7,
    );
}

#[test]
fn non_optional_member_on_number_raises() {
    err_at(
        "let n = 5;\nprint(n.foo);",
        "Value has no member 'foo'",
        2,
        7,
    );
}

#[test]
fn optional_index_on_string_bad_key_raises() {
    err_at(
        "let s = \"hey\";\nprint(s?[\"k\"]);",
        "index must be an integer",
        2,
        7,
    );
}

#[test]
fn undefined_index_key_raises() {
    err_at(
        "let arr = [10, 20];\nprint(arr?[undefined] ?? \"u\");",
        "index must be an integer",
        2,
        7,
    );
}

#[test]
fn optional_index_dot_bracket_is_parse_error() {
    err_at("let x = a?.[0];", "Expected member name after '?.'", 1, 12);
    err_at(
        "let x = (5)?.[0];",
        "Expected member name after '?.'",
        1,
        14,
    );
}

// ── class instances through optional chains ────────────────────────────

#[test]
fn optional_member_on_class_instance() {
    ok(
        r#"
class Box {
    int value;
    public Box(int value) { this.value = value; }
}
let b = new Box(7);
print(b?.value ?? "no");
print(b?.missing ?? "no");
"#,
        &["7", "no"],
    );
}

#[test]
fn optional_chain_over_null_class_instance_via_any() {
    ok(
        r#"
let any nb = null;
print(nb?.missing ?? "null");
print(nb?.value ?? "null2");
"#,
        &["null", "null2"],
    );
}

#[test]
fn non_optional_missing_class_member_is_type_error() {
    err_at(
        r#"class Box {
    int value;
    public Box(int value) { this.value = value; }
}
let b = new Box(7);
print(b.missing ?? "no");"#,
        "'Box' has no member 'missing'",
        6,
        7,
    );
}

#[test]
fn divergent_chain_branch_not_evaluated() {
    ok(
        "let cond2 = 0;\nprint(cond2 ? (5?.foo ?? \"no\") : \"f\");",
        &["f"],
    );
}

// ── optional member access on primitives yields `undefined` in the
// reference (`_get_optional_member` swallows member-not-found errors)
// rather than raising `Value has no member '…'`. ────────────────────────

#[test]
fn optional_member_on_number_is_undefined_in_reference() {
    ok("let n = 5;\nprint(n?.foo ?? \"no\");", &["no"]);
}

#[test]
fn optional_member_on_number_literal_is_undefined() {
    ok("print(5?.foo ?? \"no\");", &["no"]);
}

#[test]
fn optional_member_on_string_literal_is_undefined() {
    ok("print(\"str\"?.nope ?? \"no\");", &["no"]);
}

#[test]
fn optional_member_on_bool_literal_is_undefined() {
    ok("print(true?.x ?? \"no\");", &["no"]);
}

#[test]
fn optional_member_on_array_literal_is_undefined() {
    ok("print([1,2]?.foo ?? \"no\");", &["no"]);
}

#[test]
fn optional_member_on_number_in_taken_branch_is_undefined() {
    ok("print(true ? (5?.foo ?? \"no\") : \"f\");", &["no"]);
}

// ── a literal-base chain carries no span of its own: the reference
// reports the innermost location set before the chain — the enclosing
// call callee or the whole statement. ───────────────────────────────────

#[test]
fn literal_base_optional_index_span() {
    err_at("print(5?[0]);", "integer values are not indexable", 1, 1);
}

#[test]
fn parenthesized_literal_base_optional_index_span() {
    err_at("print((5)?[0]);", "integer values are not indexable", 1, 1);
}

#[test]
fn statement_literal_base_optional_index_span() {
    err_at("let x = 5?[0];", "integer values are not indexable", 1, 1);
}

#[test]
fn literal_base_optional_index_as_argument_span() {
    err_at(
        "function show(x) { return x; }\nprint(show((5)?[0]));",
        "integer values are not indexable",
        2,
        7,
    );
}

#[test]
fn multiline_literal_base_optional_index_span() {
    err_at(
        "print(\n  5?[0]\n);",
        "integer values are not indexable",
        1,
        1,
    );
}

#[test]
fn literal_base_optional_call_span() {
    err_at("print((5)?.());", "Value is not callable", 1, 1);
}

// ── continuing a chain from a nullish link raises "Cannot continue
// optional chain from …" at the chain's location (`Op::ThrowError`
// reads its class/message out of the constant pool). ────────────────────

#[test]
fn continue_chain_after_missing_member() {
    err_at(
        "let o = {};\nprint(o?.x.y);",
        "Cannot continue optional chain from undefined",
        2,
        7,
    );
}

#[test]
fn continue_chain_after_null_member() {
    err_at(
        "let o = {\"x\": null};\nprint(o?.x.y);",
        "Cannot continue optional chain from null",
        2,
        7,
    );
}

#[test]
fn continue_index_chain_after_missing_member() {
    err_at(
        "let o = {};\nprint(o?.x[0]);",
        "Cannot continue optional chain from undefined",
        2,
        7,
    );
}

#[test]
fn continue_call_chain_after_missing_member() {
    err_at(
        "let o = {};\nprint(o?.x());",
        "Cannot continue optional chain from undefined",
        2,
        7,
    );
}

// ── fixed: the reference typechecker rejects assigning `null` to a
// declared non-nullable type, and so does the port's type checker.
// (`object` accepts null in both.) ────────────────────────────────────

#[test]
fn null_literal_for_non_nullable_class_type() {
    let result = run_typed(
        r#"class Box {
    int value;
    public Box(int value) { this.value = value; }
}
let nb: Box = null;
print("ran");"#,
    );
    assert!(!result.ok, "expected failure, got ok");
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("Cannot assign 'null'")),
        "errors: {:?}",
        result.errors
    );
    let error = &result.errors[0];
    assert_eq!(
        (error.line, error.column),
        (Some(5), Some(1)),
        "errors: {:?}",
        result.errors
    );
}

// ── ?.() calls across the value spectrum ───────────────────────────────

#[test]
fn optional_call_suite_over_nullish_and_real_bases() {
    ok(
        r#"
function real(v) { return "got:" + v; }
function twice(x) { return x * 2; }
let obj = {"fn": twice, "arr": [7, 8]};
let missing = null;
let undef = undefined;
print(missing?.("a") ?? "m1");
print(undef?.("b") ?? "m2");
print(real?.("c"));
print(obj?.fn?.(21));
print(obj?.missing?.(1) ?? "nocall");
print(obj?.arr?[1] ?? "noidx");
print(obj?.arr?[99] ?? "oob");
print(missing?.fn?.(1) ?? "noobj");
"#,
        &["m1", "m2", "got:c", "42", "nocall", "8", "oob", "noobj"],
    );
}

#[test]
fn optional_call_passes_through_nullish_argument_reads() {
    ok(
        r#"
function f(x) { return "called:" + x; }
let gn = null;
let gr = {"h": "H"};
print(f?.(gn?.h) ?? "dflt");
print(f?.(gr?.h) ?? "dflt");
"#,
        &["called:undefined", "called:H"],
    );
}

// ── ?[index] semantics on strings, arrays, and objects ─────────────────

#[test]
fn string_optional_index_wraps_and_misses() {
    ok(
        r#"
let s = "hero";
print(s?[1]);
print(s?[99] ?? "oob");
print(s?[-1]);
print(s?[0]);
"#,
        &["e", "oob", "undefined", "h"],
    );
}

#[test]
fn array_and_object_optional_index_semantics() {
    ok(
        r#"
let a = [10, 20];
print(a?[1]);
print(a?[99] ?? "oob");
let o = {"k": "v"};
print(o?["k"]);
let u = null;
print(u?[0] ?? "dflt");
"#,
        &["20", "oob", "v", "dflt"],
    );
}

// ── precedence ─────────────────────────────────────────────────────────

#[test]
fn coalesce_looser_than_arithmetic() {
    ok(
        "print(2 ?? 3 + 4);\nprint(null ?? 3 + 4);\nprint(2 ?? 3 * 4);",
        &["2", "7", "2"],
    );
}

#[test]
fn coalesce_looser_than_comparison() {
    ok(
        "print(1 ?? 2 == 2);\nprint(1 ?? 2 > 1);\nprint(null ?? 2 == 2);",
        &["1", "1", "true"],
    );
}

#[test]
fn logical_mix_with_coalesce_requires_parens() {
    err_at(
        "print(1 && 2 ?? 3);",
        "'??' cannot be mixed with '||' or '&&' without parentheses",
        1,
        14,
    );
    err_at(
        "print(1 ?? 2 || 3);",
        "'||' and '&&' cannot be mixed with '??' without parentheses",
        1,
        14,
    );
}

#[test]
fn parenthesized_logical_operands_mix_with_coalesce() {
    ok(
        "print((1 && 2) ?? 3);\nprint((1 || 2) ?? 3);\nprint(1 ?? (2 || 3));",
        &["true", "true", "1"],
    );
}

// ── falsy vs nullish through nested chains ─────────────────────────────

#[test]
fn null_member_read_is_null_but_chain_cut_returns_undefined() {
    ok(
        r#"
let a = {"b": null};
print(a?.b);
print(a?.b ?? "A");
print(a?.b?.c ?? "cut");
print(null?.c ?? "cut2");
"#,
        &["null", "A", "cut", "cut2"],
    );
}

// ── deep nesting ───────────────────────────────────────────────────────

#[test]
fn deep_mixed_member_and_index_chain() {
    ok(
        r#"
let obj = {"a": {"b": [null, {"c": "deep"}]}};
print(obj?.a?.b?[1]?.c ?? "fail");
print(obj?.a?.b?[0]?.c ?? "fail2");
print(obj?.a?.b?[5]?.c ?? "fail3");
"#,
        &["deep", "fail2", "fail3"],
    );
}

#[test]
fn five_level_nested_ternary() {
    ok(
        r#"
print(true ? 1 ? 2 ? 3 ? "L4" : "L3b" : "L2b" : "L1b" : "L0");
print(false ? 1 ? 2 ? 3 ? "L4" : "L3b" : "L2b" : "L1b" : "L0");
print(1 ? 2 ? 3 ? 4 ? "L4" : "x" : "y" : "z" : "w");
"#,
        &["L4", "L0", "L4"],
    );
}

#[test]
fn deep_ternary_branches_contain_chains_and_comparisons() {
    ok(
        r#"
let obj = {"a": {"v": 7}};
print(obj ? (obj?.a?.v ?? 0) > 5 ? "big" : "small" : "noobj");
let objn = null;
print(objn ? (objn?.a?.v ?? 0) > 5 ? "big" : "small" : "noobj");
"#,
        &["big", "noobj"],
    );
}

// KNOWN DIVERGENCES:
//
// - fixed: assigning `null` to a declared non-nullable type
//   (`let s: string = null;`, `let n: int = null;`, `let nb: Box =
//   null;`) is rejected by the pre-execution type checker with the
//   reference message. The test now runs through
//   `run_files_with_config` (type checker on) because the config-less
//   `run_files` library entry point only performs runtime checks;
//   `let o: object = null;` is accepted by both.
