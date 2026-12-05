//! Todo #24 user items — U4 array-annotation forms (probed pairwise
//! against the Python reference at `/tmp/opencode/xpy`) and U5
//! `Math.Infinity`/`Math.NaN`.
//!
//! Reference probes (commands below, outputs recorded in comments):
//! * Python: `(cd /tmp/opencode/xpy && python3 -m xlang <file.x>)`
//! * Rust:   `target/release/xrs run <file.x>`
//!
//! U4 headline: the user's exact form `let Asdfghjhg [] array = [1, 2, 3]`
//! is accepted by the Python *parser* (verified via Lexer+Parser directly:
//! `PARSE OK`) but rejected by the pre-run typecheck gate with
//! `Unknown type 'Asdfghjhg'` — so "works in the reference" is false.
//! The Rust port now rejects the same forms too: `run_files` (no config)
//! runs the runtime annotation check in `src/vm.rs`, and `x run` with the
//! default config runs `src/type_checker.rs`. Rejection matches the
//! reference; only the wording differs for unknown-type spellings
//! (`Unknown type` in Python vs `Cannot assign`/`Expected` in the port).
//! The parsers are line-for-line mirrors
//! (`xlang/parser.py:_variable_declaration` vs
//! `src/parser/declaration.rs:variable_declaration`), so any remaining
//! divergence is checker wording, not a grammar difference.
//!
//! U5: `Math.Infinity`/`Math.NaN` are **port-only extensions** (precedent:
//! the `JSON.stringify` alias). The reference's Math holds functions plus
//! `pi`/`e`/`tau`/`inf`/`nan` only — `Math.Infinity` raises
//! `Object has no field 'Infinity'` there, and bare `Infinity` raises
//! `Name 'Infinity' is not defined` in both languages (pinned below).

use x_lang::api::{self, run_files};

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

// ── U4: array vs list annotation forms ─────────────────────────────────
// Divergence table (P = Python reference, R = Rust port):
//
// form                                        | P                          | R
// --------------------------------------------+----------------------------+--------------------------
// let Asdfghjhg [] array = [1,2,3];           | typecheck: Unknown type    | runtime: Cannot assign → rejects
// let Asdfghjhg[] array = [1,2,3];            | typecheck: Unknown type    | runtime: Cannot assign → rejects
// let Asdfghjhg [] array;  (no init)          | 2 type errors              | runtime: Expected '…[]', got null → rejects
// let x: int[] a = [1];                       | parse err (same msg+col)   | same parse err
// let x: Array int = [1];                     | parse err (same msg+col)   | same parse err
// let x: int array = [1];                     | parse err (same msg+col)   | same parse err
// let x: int[] = [1];                         | runs -> [1, 2, 3]          | same
// let int[] a = [1];                          | runs                       | same
// let int [] a = [1];  (space before [])      | runs                       | same
// let x [] int = [1]; print(x)                | typecheck: Unknown type 'x'| runtime: Cannot assign 'x[]' → rejects
// let x [] array = [1]; print(x)              | typecheck: Unknown type 'x'| runtime: Cannot assign 'x[]' → rejects
// let Array<int> a = [1];                     | typecheck: Unknown type    | runtime: Expected 'Array<int>' → rejects
// let Array a = [1];                          | typecheck: Unknown type    | runtime: Cannot assign → rejects
// let List<int> a = [1,2,3];                  | Cannot assign 'integer[]'  | runtime: Expected 'List<int>' → rejects
// let List a = [1];                           | Cannot assign 'integer[]'  | runtime: Cannot assign → rejects
//
// Note on `Array`: the reference has NO `Array` type name at all
// (`BUILTIN_TYPE_NAMES` in `xlang/typecheck/types.py` lacks it); `List` is
// a real annotation (alias of `LinkedList`, normalized at
// `types.py:528`) but an array literal is NOT assignable to it. The port
// rejects every spelling too, but at runtime (`src/vm.rs`
// `check_runtime_type`) with different wording since the full
// unknown-type check is not ported (`PORT_GAPS.md`).

#[test]
fn u4_user_exact_unknown_type_annotation_rejects_like_reference() {
    // P: PARSE OK, then `Unknown type 'Asdfghjhg'` (pre-run gate).
    // R: runtime annotation check rejects the array assignment.
    err(
        "let Asdfghjhg [] array = [1, 2, 3];
print(array);
",
        "Asdfghjhg[]",
    );
}

#[test]
fn u4_unknown_type_annotation_without_space_rejects_like_reference() {
    // P: `Unknown type 'Asdfghjhg'`.
    err(
        "let Asdfghjhg[] array = [1, 2, 3];
print(array);
",
        "Asdfghjhg[]",
    );
}

#[test]
fn u4_uninitialized_unknown_type_annotation_rejects_like_reference() {
    // P: two type errors (`Unknown type 'Asdfghjhg'` +
    // `Variable 'array' is used before it is definitely assigned`).
    // R: the runtime check rejects the null initializer.
    err(
        "let Asdfghjhg [] array;
print(array);
",
        "Asdfghjhg[]",
    );
}

#[test]
fn u4_colon_postfix_with_trailing_name_matches_reference_error() {
    // P: `A variable without a type needs an initial value` at 1:14 —
    // identical message and column in the port.
    err(
        "let x: int[] a = [1, 2, 3];
print(a);
",
        "A variable without a type needs an initial value",
    );
}

#[test]
fn u4_colon_array_int_missing_name_matches_reference_error() {
    err(
        "let x: Array int = [1];
print(x);
",
        "A variable without a type needs an initial value",
    );
}

#[test]
fn u4_colon_int_array_missing_name_matches_reference_error() {
    err(
        "let x: int array = [1];
print(x);
",
        "A variable without a type needs an initial value",
    );
}

#[test]
fn u4_colon_postfix_without_name_runs_in_both() {
    ok(
        "let x: int[] = [1, 2, 3];
print(x);
",
        &["[1, 2, 3]"],
    );
}

#[test]
fn u4_postfix_int_array_runs_in_both() {
    ok(
        "let int[] a = [1, 2, 3];
print(a);
",
        &["[1, 2, 3]"],
    );
}

#[test]
fn u4_space_between_type_and_brackets_runs_in_both() {
    ok(
        "let int [] a = [1];
print(a);
",
        &["[1]"],
    );
}

#[test]
fn u4_name_brackets_type_rejects_like_reference() {
    // Parses as type `x[]` binding the name `int` (both languages).
    // P rejects in typecheck (`Unknown type 'x'`); R rejects in the
    // runtime annotation check.
    err(
        "let x [] int = [1];
print(x);
",
        "x[]",
    );
}

#[test]
fn u4_name_brackets_array_rejects_like_reference() {
    // P: `Unknown type 'x'`.
    err(
        "let x [] array = [1];
print(x);
",
        "x[]",
    );
}

#[test]
fn u4_array_generic_annotation_rejects_like_reference() {
    // P: `Unknown type 'Array'` — the reference has no `Array` type name.
    err(
        "let Array<int> a = [1];
print(a);
",
        "Array<int>",
    );
}

#[test]
fn u4_array_annotation_rejects_like_reference() {
    // P: `Unknown type 'Array'`.
    err(
        "let Array a = [1];
print(a);
",
        "Array",
    );
}

#[test]
fn u4_list_generic_annotation_rejects_array_literal_like_reference() {
    // P: `Cannot assign 'integer[]' to 'a' of type 'List<int>'` — `List`
    // is a LinkedList annotation, not an array spelling.
    err(
        "let List<int> a = [1, 2, 3];
print(a);
",
        "List<int>",
    );
}

#[test]
fn u4_list_annotation_rejects_array_literal_like_reference() {
    // P: `Cannot assign 'integer[]' to 'a' of type 'List'`.
    err(
        "let List a = [1];
print(a);
",
        "List",
    );
}

// ── U5: Math.Infinity / Math.NaN (port-only extensions) ────────────────
// Python's `System.utils.Math` DOES have constants — `pi`, `e`, `tau`,
// `inf`, `nan` (lowercase, `_math_builtins.py:15-19`) — but no
// JS-style `Infinity`/`NaN`: `Math.Infinity` raises
// `Object has no field 'Infinity'` there. Bare `Infinity` is
// `Name 'Infinity' is not defined` in BOTH languages (parity pinned
// below). The Rust port adds the capital spellings deliberately, like the
// port-only `JSON.stringify` alias.

#[test]
fn u5_math_infinity_is_a_port_only_extension() {
    // P: `error: Object has no field 'Infinity'`.
    // `typeOf` returns `number` for floats in BOTH languages
    // (probed: `typeOf(1.5)` -> `number number` in Python and Rust).
    ok(
        "import System.utils.Math
print(Math.Infinity);
print(typeOf(Math.Infinity));
",
        &["inf", "number"],
    );
}

#[test]
fn u5_math_nan_is_a_port_only_extension() {
    // P: `error: Object has no field 'NaN'`.
    ok(
        "import System.utils.Math
print(Math.NaN);
print(typeOf(Math.NaN));
",
        &["nan", "number"],
    );
}

#[test]
fn u5_math_max_with_spread_and_infinity_returns_infinity() {
    // User's U1 sample shape: max over ints + spread + Math.Infinity.
    ok(
        "import System.utils.Math
let int[] arr = [1, 2, 3];
print(Math.max(18938, ...arr, Math.Infinity));
print(Math.max(18938, Math.Infinity));
",
        &["inf", "inf"],
    );
}

#[test]
fn u5_reference_lowercase_constants_still_match() {
    // Parity guard: the reference's own spellings keep working
    // (`inf nan` line matches Python `print` byte-for-byte).
    ok(
        "import System.utils.Math
print(Math.inf, Math.nan);
print(Math.pi, Math.e, Math.tau);
",
        &[
            "inf nan",
            "3.141592653589793 2.718281828459045 6.283185307179586",
        ],
    );
}

#[test]
fn u5_bare_infinity_stays_undefined_in_both_languages() {
    // P and R both: `Name 'Infinity' is not defined`.
    err("print(Infinity);", "Name 'Infinity' is not defined");
}

#[test]
fn u5_range_rejects_infinite_bound() {
    // Finite-only by design: an infinite stop would make the lazy range
    // unbounded, so the reference's integer check stays in force.
    err(
        "import System.utils.Math
print(range(1, Math.Infinity));
",
        "range arguments must be integers",
    );
}
