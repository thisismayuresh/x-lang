//! Port of `xpy/tests/test_nullish_operator.py` — runtime `??`
//! semantics, JavaScript mixing rules, and ternary interaction (the
//! typing half of the reference file is part of the typechecker gap in
//! PORT_GAPS.md).
//!
//! Parse-only checks (`parses_ok` / `parse_err`) inspect the `kind` of
//! each diagnostic so runtime `Name … is not defined` errors from
//! deliberately-unbound test variables do not count as parse failures.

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

/// Assert the source *parses* — runtime errors (e.g. `Name … is not
/// defined` for the unbound variables these grammar probes use) are
/// ignored.
fn parses_ok(source: &str) {
    let result = run(source);
    let parse_messages: Vec<String> = result
        .errors
        .iter()
        .filter(|error| error.kind == "parse")
        .map(|error| error.message.clone())
        .collect();
    assert!(
        parse_messages.is_empty(),
        "source:\n{source}\nunexpected parse errors: {parse_messages:?}"
    );
}

/// Assert the source fails to *parse* with a message containing `needle`.
fn parse_err(source: &str, needle: &str) {
    let result = run(source);
    let parse_messages: Vec<String> = result
        .errors
        .iter()
        .filter(|error| error.kind == "parse")
        .map(|error| error.message.clone())
        .collect();
    assert!(
        parse_messages.iter().any(|message| message.contains(needle)),
        "source:\n{source}\nexpected parse error `{needle}` in {parse_messages:?}"
    );
}

// ── runtime semantics ──────────────────────────────────────────────────

#[test]
fn non_null_left_wins() {
    ok("print(5 ?? 3);", &["5"]);
}

#[test]
fn null_falls_through() {
    ok("print(null ?? \"fallback\");", &["fallback"]);
}

#[test]
fn undefined_falls_through() {
    ok("print(undefined ?? \"fallback\");", &["fallback"]);
}

#[test]
fn zero_is_not_nullish() {
    ok("print(0 ?? \"x\");", &["0"]);
}

#[test]
fn empty_string_is_not_nullish() {
    ok("print(\"\" ?? \"x\");", &[""]);
}

#[test]
fn false_is_not_nullish() {
    ok("print(false ?? true);", &["false"]);
}

#[test]
fn right_operand_not_evaluated_when_left_present() {
    ok(
        "
let integer calls = 0;
integer function bump() {
    calls = calls + 1;
    return 99;
}
print(5 ?? bump());
print(calls);
",
        &["5", "0"],
    );
}

#[test]
fn right_operand_evaluated_when_left_nullish() {
    ok(
        "
let integer calls = 0;
integer function bump() {
    calls = calls + 1;
    return 99;
}
print(null ?? bump());
print(calls);
",
        &["99", "1"],
    );
}

#[test]
fn chaining_left_to_right() {
    ok("print(null ?? null ?? \"c\");", &["c"]);
    ok("print(\"a\" ?? \"b\" ?? \"c\");", &["a"]);
}

#[test]
fn combined_with_optional_chaining() {
    ok(
        "
let profile = null;
print(profile?.name ?? \"anonymous\");
",
        &["anonymous"],
    );
}

#[test]
fn variable_operand() {
    ok(
        "
let string? nickname = null;
print(nickname ?? \"guest\");
",
        &["guest"],
    );
}

// ── mixing rules ───────────────────────────────────────────────────────

#[test]
fn mixing_or_without_parentheses_is_rejected() {
    parse_err("let x = a || b ?? c;", "'??' cannot be mixed with");
}

#[test]
fn mixing_and_without_parentheses_is_rejected() {
    parse_err(
        "let x = a ?? b && c;",
        "'||' and '&&' cannot be mixed with '??'",
    );
}

#[test]
fn mixing_after_and_without_parentheses_is_rejected() {
    parse_err("let x = a && b ?? c;", "'??' cannot be mixed with");
}

#[test]
fn mixing_or_after_nullish_is_rejected() {
    parse_err(
        "let x = a ?? b || c;",
        "'||' and '&&' cannot be mixed with '??'",
    );
}

#[test]
fn parenthesised_or_group_is_allowed() {
    parses_ok("let x = (a || b) ?? c;");
}

#[test]
fn parenthesised_nullish_group_is_allowed() {
    parses_ok("let x = (a ?? b) || c;");
}

#[test]
fn chained_nullish_is_allowed() {
    parses_ok("let x = a ?? b ?? c;");
}

#[test]
fn plain_logical_operators_still_mix() {
    parses_ok("let x = a || b && c;");
}

// ── ternary interaction ────────────────────────────────────────────────

#[test]
fn nullish_binds_the_condition() {
    ok("print(0 ?? true ? \"c\" : \"d\");", &["d"]);
}

#[test]
fn nullish_condition_with_null_left_selects_true_branch() {
    ok("print(null ?? 1 ? \"a\" : \"b\");", &["a"]);
}

#[test]
fn nullish_condition_falsy_zero_selects_false_branch() {
    ok("print(0 ?? 1 ? \"a\" : \"b\");", &["b"]);
}

#[test]
fn nullish_in_true_branch() {
    ok("print(true ? 0 ?? \"x\" : \"y\");", &["0"]);
}

#[test]
fn nullish_in_true_branch_falls_through() {
    ok("print(true ? null ?? \"x\" : \"y\");", &["x"]);
}

#[test]
fn nullish_in_false_branch_taken_when_condition_false() {
    ok("print(0 ? \"y\" : 5 ?? 9);", &["5"]);
    ok("print(false ? \"t\" : null ?? \"w\");", &["w"]);
}

#[test]
fn false_condition_does_not_rerun_nullish_after_ternary() {
    ok("print(false ? 1 : 0 ?? 2);", &["0"]);
}

#[test]
fn true_condition_result_survives_without_trailing_nullish() {
    ok("print(true ? 1 : 0 ?? 2);", &["1"]);
}

#[test]
fn true_branch_null_result_is_not_coalesced() {
    ok("print(true ? null : 5 ?? 9);", &["null"]);
}

#[test]
fn variable_condition_nullish_grouping() {
    ok(
        "
let a = null;
print(a ?? true ? \"cond-nullish\" : \"no\");
",
        &["cond-nullish"],
    );
}

#[test]
fn assignment_declaration_rhs_with_both_operators() {
    ok(
        "
let c = false;
let picked = c ? 1 ?? \"x\" : null ?? \"y\";
print(picked);
",
        &["y"],
    );
}

#[test]
fn parenthesised_ternary_as_right_operand() {
    ok("print(0 ?? (true ? \"c\" : \"d\"));", &["0"]);
}

#[test]
fn parenthesised_ternary_then_nullish() {
    ok("print((true ? \"a\" : \"b\") ?? \"z\");", &["a"]);
}

#[test]
fn parenthesised_nullish_group_in_logical() {
    ok("print((0 ?? 1) && 2);", &["false"]);
}

#[test]
fn branches_may_mix_logical_and_nullish_independently() {
    ok(
        "print(true ?? false ? 1 && 2 : 3 ?? 4);",
        &["true"],
    );
}

#[test]
fn false_branch_logical_and_nullish_neighbours() {
    ok("print(0 ? 1 && 2 : 3 ?? 4);", &["3"]);
}

#[test]
fn branch_logical_operators_do_not_trigger_mixing_error() {
    parses_ok("let x = a ? b || c : d ?? e;");
    parses_ok("let x = a ? b ?? c : d && e;");
}

#[test]
fn condition_nullish_does_not_leak_into_branches() {
    parses_ok("let x = a ?? b ? c && d : e;");
}

#[test]
fn call_arguments_are_separate_chains() {
    ok(
        "print(0 ?? 1 ? \"a\" : \"b\", 1 && 2);",
        &["b true"],
    );
}

#[test]
fn array_elements_are_separate_chains() {
    ok(
        "print([0 ?? 1 ? \"p\" : \"q\", 1 && 2]);",
        &["[q, true]"],
    );
}

#[test]
fn template_interpolation_expression() {
    ok("print(`t:{0 ?? 1 ? \"a\" : \"b\"}`);", &["t:b"]);
}

#[test]
fn nested_ternary_with_nullish_condition() {
    ok("print(1 ? 2 : 3 ? 4 ?? 5 : 6);", &["2"]);
}

#[test]
fn condition_mixing_nullish_then_and_is_rejected() {
    parse_err(
        "print(0 ?? 1 && 2 ? \"a\" : \"b\");",
        "'||' and '&&' cannot be mixed with '??'",
    );
}

#[test]
fn condition_mixing_and_then_nullish_is_rejected() {
    parse_err(
        "print(1 && 2 ?? 3 ? \"a\" : \"b\");",
        "'??' cannot be mixed with",
    );
}

#[test]
fn condition_mixing_with_declared_variables_is_rejected() {
    parse_err(
        "let a = null; let b = 1;\nprint(a ?? b && true ? \"x\" : \"y\");",
        "cannot be mixed with",
    );
}

// ── malformed shapes stay errors ───────────────────────────────────────

#[test]
fn colon_without_question_mark_is_a_parse_error() {
    parse_err("print(1 ?? 2 : 3);", "Expected");
}

#[test]
fn spaced_double_question_mark_is_a_parse_error() {
    parse_err("print(true ? ? 1 : 2);", "Unexpected token");
}

// ── adjacency and optional chaining idioms ─────────────────────────────

#[test]
fn adjacent_tokens_without_spaces() {
    ok("print(1??2);", &["1"]);
    ok("print(1??2?3:4);", &["3"]);
    ok("print(null??\"a\"??\"b\");", &["a"]);
}

#[test]
fn optional_member_then_nullish() {
    ok(
        "
let u = null;
print(u?.name ?? \"anon\");
",
        &["anon"],
    );
}

#[test]
fn optional_index_then_nullish() {
    ok(
        "
let arr = [null, 5];
print(arr?[0] ?? \"none\");
",
        &["none"],
    );
}

#[test]
fn optional_call_then_nullish() {
    ok(
        "
let callback = null;
print(callback?.() ?? \"fallback\");
",
        &["fallback"],
    );
}

// KNOWN DIVERGENCES (reported, not fixed):
// - None for this file: all runtime, mixing-rule, and parse-error
//   expectations match the reference.
// - Skipped here (typecheck gap, PORT_GAPS.md): the reference file's
//   `NullishTypeTests` (`check` subcommand assertions about inferred
//   result types of `??`).