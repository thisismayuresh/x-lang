//! Port of `AsyncPromiseRuntimeTests` from the Python reference
//! (`tests/test_async_promise.py`) — Todo #25.
//!
//! Expectations were verified with the Python reference at
//! `/tmp/opencode/xpy` (`python3 -m xlang file.x`). The sibling
//! `AsyncPromiseTypeTests` class is intentionally skipped: the Rust
//! `xrs check` path is parse-only, so typecheck-dependent assertions are
//! a documented gap (see `PORT_GAPS.md`).

use x_lang::api::{self, FilePair, run_files};

fn run(source: &str) -> api::RunResult {
    let files: Vec<FilePair> = vec![("main.x".to_string(), source.to_string())];
    run_files(&files, Some("main.x"))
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

/// Source: `test_enum_record_promise_example`.
#[test]
fn enum_record_promise_example() {
    ok(
        r#"
enum Gender {
    MALE,
    FEMALE
}

Promise<{ obj: { string name ; Gender gender } }> async function myFunc() {
    return { obj: { name: "John", gender: Gender.MALE } };
}

async function main() {
    const result = await myFunc();
    print(result.obj.name);
    print(result.obj.gender);
}
"#,
        &["John", "MALE"],
    );
}

/// Source: `test_async_call_is_a_promise_and_await_unwraps`.
#[test]
fn async_call_is_a_promise_and_await_unwraps() {
    ok(
        r#"
string async function loadName() { return "Alice"; }
async function main() {
    print(typeOf(loadName()));
    print(typeOf(await loadName()));
    let Promise<string> p = loadName();
    print(await p);
}
"#,
        &["Promise", "string", "Alice"],
    );
}

/// Source: `test_plain_t_async_annotation_awaits_to_t`.
#[test]
fn plain_t_async_annotation_awaits_to_t() {
    ok(
        r#"
string async function loadName() { return "Alice"; }
async function main() { print(await loadName()); }
"#,
        &["Alice"],
    );
}

/// Source: `test_async_body_returning_another_promise_flattens`.
#[test]
fn async_body_returning_another_promise_flattens() {
    ok(
        r"
async function inner() { return 7; }
Promise<integer> async function outer() { return inner(); }
async function main() { print(await outer()); }
",
        &["7"],
    );
}

/// Source: `test_async_body_await_before_return`.
#[test]
fn async_body_await_before_return() {
    ok(
        r"
async function inner() { return 7; }
Promise<integer> async function outer() { return await inner(); }
async function main() { print(await outer()); }
",
        &["7"],
    );
}

/// Source: `test_promise_void_function_needs_no_return`.
#[test]
fn promise_void_function_needs_no_return() {
    ok(
        r#"
Promise<void> async function nothing() { }
async function main() {
    await nothing();
    print("ok");
}
"#,
        &["ok"],
    );
}

/// Source: `test_await_as_statement_is_allowed`.
#[test]
fn await_as_statement_is_allowed() {
    ok(
        r#"
string async function loadName() { return "Alice"; }
async function main() {
    await loadName();
    print("done");
}
"#,
        &["done"],
    );
}

/// Source: `test_await_of_plain_function_result_yields_value`.
#[test]
fn await_of_plain_function_result_yields_value() {
    // JavaScript: awaiting a non-promise value is a no-op unwrap.
    ok(
        r#"
string function plain() { return "ok"; }
async function main() { print(await plain()); }
"#,
        &["ok"],
    );
}

/// Source: `test_new_promise_is_rejected`.
#[test]
fn new_promise_is_rejected() {
    err(
        r"
function main() { let p = new Promise((resolve) => resolve(1)); }
",
        "Name 'Promise' is not defined",
    );
}

/// Source: `test_then_on_async_result_is_rejected`.
#[test]
fn then_on_async_result_is_rejected() {
    err(
        r#"
async function loadName() { return "Alice"; }
function main() {
    let p = loadName();
    print(p.then((v) => v));
}
"#,
        "did you forget 'await'",
    );
}

/// Source: `test_discarded_async_call_is_rejected`.
#[test]
fn discarded_async_call_is_rejected() {
    err(
        r#"
async function loadName() { return "Alice"; }
async function main() {
    loadName();
    print("floating");
}
"#,
        "The asynchronous result was discarded",
    );
}

/// Source: `test_catch_on_async_result_is_rejected`.
#[test]
fn catch_on_async_result_is_rejected() {
    err(
        r#"
async function loadName() { return "Alice"; }
function main() {
    let p = loadName();
    print(p.catch((e) => e));
}
"#,
        "did you forget 'await'",
    );
}
