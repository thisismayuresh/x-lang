//! Nullable (`T?`) and union (`A | B`, `A | null`) runtime behavior, plus
//! generic Box/identity runtime — port of the runtime halves of
//! `xpy/tests/test_nullable_union_types.py` and
//! `test_generic_types.py` (checker halves skipped: typecheck is not
//! ported, todo #25).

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

// ── NullableRuntimeTests ──────────────────────────────────────────────

#[test]
fn nullable_parameter_accepts_null_and_value() {
    ok(
        "
string function take(string? s) {
    if (s == null) { return \"null\"; }
    return s;
}
function main() {
    print(take(null));
    print(take(\"x\"));
}
",
        &["null", "x"],
    );
}

#[test]
fn nullable_variable_colon_annotation() {
    ok(
        "
function main() {
    let a: integer | null = null;
    print(a);
}
",
        &["null"],
    );
}

#[test]
fn type_first_union_declaration() {
    ok(
        "
function main() {
    let integer | null a = null;
    print(a);
    a = 5;
    print(a);
}
",
        &["null", "5"],
    );
}

#[test]
fn union_return_type_round_trip() {
    ok(
        "
integer | null function maybe(integer v) {
    if (v > 0) { return v; }
    return null;
}
function main() {
    print(maybe(1));
    print(maybe(0));
}
",
        &["1", "null"],
    );
}

#[test]
fn union_parameter_dispatches_at_runtime() {
    ok(
        "
function show(string | integer v) { print(v); }
function main() {
    show(\"a\");
    show(1);
}
",
        &["a", "1"],
    );
}

#[test]
fn undefined_is_nullish_for_nullable_variables() {
    ok(
        "
function main() {
    let string? a = undefined;
    print(a == null);
}
",
        &["true"],
    );
}

#[test]
fn nullable_variable_used_with_nullish_operator() {
    ok(
        "
function main() {
    let string? missing = null;
    print(missing ?? \"fallback\");
    let string? present = \"here\";
    print(present ?? \"fallback\");
}
",
        &["fallback", "here"],
    );
}

// rust bug: the interpreter does not validate argument types at runtime,
// so `take(null)` for `string s` succeeds instead of raising
// "Argument 1 of 'take' has type 'null', expected 'string'".
#[test]
#[ignore = "rust bug: no runtime argument type checks"]
fn non_nullable_parameter_rejects_null_at_runtime() {
    err(
        "
string function take(string s) { return s; }
function main() { print(take(null)); }
",
        "Argument 1 of 'take' has type 'null', expected 'string'",
    );
}

// ── GenericRuntimeTests ───────────────────────────────────────────────

const BOX_CLASS: &str = "
class Box<T> {
    public T item;
    public Box(T v) { this.item = v; }
    public T get() { return this.item; }
    public void set(T v) { this.item = v; }
}
";

#[test]
fn box_round_trip_through_generic_members() {
    ok(
        &format!(
            "{BOX_CLASS}
function main() {{
    let Box<integer> b = new Box(1);
    print(b.get());
    b.set(5);
    print(b.item);
}}
"
        ),
        &["1", "5"],
    );
}

#[test]
fn nested_generic_boxes() {
    ok(
        "
class Box<T> {
    public T item;
    public Box(T v) { this.item = v; }
}
function main() {
    let Box<Box<integer>> outer = new Box(new Box(1));
    print(outer.item.item);
}
",
        &["1"],
    );
}

#[test]
fn generic_function_inferred_at_call_site() {
    ok(
        "
function <T> T identity(T value) { return value; }
function main() {
    print(identity(\"hi\"));
    print(identity(5));
}
",
        &["hi", "5"],
    );
}

// Explicit type arguments: `identity<string>(…)` works at runtime.
#[test]
fn generic_function_explicit_type_arguments() {
    ok(
        "
function <T> T identity(T value) { return value; }
function main() {
    print(identity<string>(\"hi\"));
}
",
        &["hi"],
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: no runtime argument type checks
//   (`non_nullable_parameter_rejects_null_at_runtime`).
// Checker tests in both Python files (nullable/union assignment and
// return diagnostics, generic invariance, receiver substitution,
// collection method argument checks) are skipped: typecheck is not
// ported (todo #25).
