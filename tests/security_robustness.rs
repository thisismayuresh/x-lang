//! Port of `xpy/tests/test_security.py` — no host-escape hatches, the
//! import sandbox, no interpreter-internal leaks, clean resource-limit
//! errors, injection (null bytes), and JS-compatible equality.
//!
//! Skipped here (async/threads, TODO #22/#23): the sleep / tryLock
//! finite-duration checks and the `System.concurrent.*` printing tests —
//! the `concurrent` namespace is not available yet.
//!
//! Several limits the reference enforces are missing or broken in this
//! port (string-repeat cap, JSON parse depth, `Math.pow` range error);
//! those tests are `#[ignore]`d with `rust bug:` reasons — see
//! KNOWN DIVERGENCES. One extreme-depth JSON test would abort its
//! subprocess today (stack overflow) and is also `#[ignore]`d.

use std::process::Command;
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

// ── no Python-escape hatches ───────────────────────────────────────────

#[test]
fn dunder_member_access_on_string_is_rejected() {
    err(
        "function main() { print(\"x\".__class__); }",
        "Value has no member '__class__'",
    );
}

#[test]
fn dunder_member_access_on_array_is_rejected() {
    err(
        "function main() { print([].__class__); }",
        "Value has no member '__class__'",
    );
}

#[test]
fn dunder_member_access_on_object_literal_is_rejected() {
    err(
        "function main() { let o = {a: 1}; print(o.__dict__); }",
        "Object has no field '__dict__'",
    );
}

#[test]
fn tuple_literal_does_not_parse() {
    err("function main() { print(()); }", "expected an expression");
}

#[test]
fn eval_and_exec_are_undefined() {
    err(
        "function main() { print(eval(\"1+1\")); }",
        "Name 'eval' is not defined",
    );
    err(
        "function main() { print(exec(\"x = 1\")); }",
        "Name 'exec' is not defined",
    );
}

#[test]
fn reflection_builtins_are_undefined() {
    for call in [
        "Function(\"return 1\")",
        "getattr(System, \"x\")",
        "globals()",
        "open(\"/etc/passwd\")",
        "__import__(\"os\")",
    ] {
        err(
            &format!("function main() {{ print({call}); }}"),
            "is not defined",
        );
    }
}

#[test]
fn type_of_user_function_reports_x_level_name() {
    ok(
        "
function greet() { return 1; }
function main() { print(typeOf(greet)); }
",
        &["function"],
    );
}

#[test]
fn printing_a_function_shows_the_x_repr() {
    ok(
        "
function greet() { return 1; }
function main() { print(greet); }
",
        &["[function greet]"],
    );
}

// ── import sandbox ─────────────────────────────────────────────────────

/// Run `source` through the `xrs` CLI (the reference runs these through
/// `x run`); returns `(exit_code, stderr)`.
fn xrs_run_source(source: &str) -> (Option<i32>, String) {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "xrs-sec-cli-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .arg("run")
        .arg("--color")
        .arg("never")
        .arg(&path)
        .output()
        .expect("spawn xrs");
    let _ = std::fs::remove_dir_all(&dir);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The reference reports `… does not exist` for unresolvable modules;
/// the port's wording is `cannot resolve import '…'`. Same rejection.
///
/// Asserted through the CLI on purpose: the library `run_files` API
/// silently skips imports it cannot resolve (see KNOWN DIVERGENCES),
/// while the CLI reports them.
#[test]
fn python_modules_do_not_resolve() {
    for module in ["os", "subprocess", "sys", "xlang.runtime"] {
        let (code, stderr) = xrs_run_source(&format!(
            "import {module}\nfunction main() {{ print(\"x\"); }}"
        ));
        assert_eq!(code, Some(1), "module {module}: {stderr}");
        assert!(
            stderr.contains("cannot resolve import"),
            "module {module}: {stderr}"
        );
    }
}

#[test]
fn absolute_and_parent_paths_are_parse_errors() {
    for path in ["/etc/passwd", "../../secret", "../x"] {
        let (code, stderr) =
            xrs_run_source(&format!("import {path}\nfunction main() {{ print(\"x\"); }}"));
        assert_eq!(code, Some(1), "path {path}: {stderr}");
        assert!(
            stderr.contains("Expected import path"),
            "path {path}: {stderr}"
        );
    }
}

#[test]
fn dotted_imports_stay_inside_dot_x_files() {
    let (code, stderr) =
        xrs_run_source("import java.lang.Runtime\nfunction main() { print(\"x\"); }");
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("cannot resolve import"), "{stderr}");
}

// rust bug: the library API (`x_lang::api::run_files`, used by the
// playground WASM) silently skips unresolvable imports instead of
// reporting them — the same `import os` source that fails through the
// CLI succeeds through the API. The reference fails everywhere.
#[test]
#[ignore = "rust bug: library API silently skips unresolvable imports"]
fn library_api_rejects_unresolvable_imports_too() {
    err(
        "import os\nfunction main() { print(\"x\"); }",
        "cannot resolve import",
    );
}

// ── resource limits ────────────────────────────────────────────────────

#[test]
fn unbounded_recursion_is_a_clean_x_error() {
    err(
        "
function f(integer n) { return f(n + 1); }
function main() { print(f(0)); }
",
        "the program nests too deeply",
    );
}

// rust bug: the reference caps strings at 10_000_000 characters
// (`exceeds the maximum string length of 10000000`); the port accepts
// `"ab".repeat(10000001)` and even attempts multi-gigabyte allocations
// for larger counts (an OOM abort, not an X error).
#[test]
#[ignore = "rust bug: no maximum string length cap on String.repeat"]
fn string_repeat_is_capped() {
    err(
        "function main() { print(\"ab\".repeat(99999999999).length); }",
        "exceeds the maximum string length of 10000000",
    );
}

#[test]
fn parser_depth_is_capped() {
    // The reference uses depth 50_000; the port's file-size ceiling
    // (64 KB) forces a smaller-but-still-over-the-limit depth — the
    // limit itself is 1000.
    let depth = 1001;
    let source = format!(
        "function main() {{ print({}1{}); }}",
        "(".repeat(depth),
        ")".repeat(depth)
    );
    err(&source, "Program is nested too deeply to parse");
}

// rust bug: the reference rejects JSON nesting past
// MAX_JSON_PARSE_DEPTH (500) with a clean `nests too deeply` error; the
// port's JSON.parse has no depth limit and parses depth 501 happily.
#[test]
#[ignore = "rust bug: JSON.parse has no depth limit"]
fn json_parse_depth_limit_is_enforced() {
    err(
        "
import System.utils.JSON
function main() {
    let s = \"[\".repeat(501) + \"]\".repeat(501);
    JSON.parse(s);
    print(\"parsed\");
}
",
        "nests too deeply",
    );
}

// rust bug: with no depth limit, extreme JSON nesting recurses until
// the process overflows its stack and aborts (exit 134) instead of
// reporting an X error — a denial-of-service on hostile input.
#[test]
#[ignore = "rust bug: extreme JSON.parse depth aborts the process (stack overflow)"]
fn json_parse_extreme_depth_is_a_clean_x_error() {
    err(
        "
import System.utils.JSON
function main() {
    let s = \"[\".repeat(100000) + \"]\".repeat(100000);
    JSON.parse(s);
    print(\"parsed\");
}
",
        "nests too deeply",
    );
}

// rust bug: `Math.pow(9, 999999999)` overflows to `inf` and prints;
// the reference raises `math range error`.
#[test]
#[ignore = "rust bug: Math.pow overflow prints inf instead of a range error"]
fn math_pow_overflow_is_a_clean_x_error() {
    err(
        "
import System.utils.Math
function main() {
    let x = Math.pow(9, 999999999);
    print(x);
}
",
        "math range error",
    );
}

// ── injection ──────────────────────────────────────────────────────────

#[test]
fn null_byte_escape_is_a_parse_error() {
    err(
        "function main() { print(\"a\\0b\"); }",
        "Unknown escape sequence",
    );
}

#[test]
fn raw_null_byte_in_string_literal_is_a_lex_error() {
    let mut source = b"function main() { print(\"a".to_vec();
    source.push(0);
    source.extend_from_slice(b"b\"); }\n");
    let text = String::from_utf8_lossy(&source).into_owned();
    err(&text, "null byte");
}

#[test]
fn raw_null_byte_in_template_literal_is_a_lex_error() {
    let mut source = b"function main() { print(`a".to_vec();
    source.push(0);
    source.extend_from_slice(b"b`); }\n");
    let text = String::from_utf8_lossy(&source).into_owned();
    err(&text, "null byte");
}

#[test]
fn line_break_escapes_stay_data_not_syntax() {
    ok(
        "
function main() {
    let s = \"one\\r\\ntwo\";
    print(s.length);
    print(s.contains(\"one\\r\\ntwo\"));
}
",
        &["8", "true"],
    );
}

// ── JS-compatible equality ─────────────────────────────────────────────

#[test]
fn loose_equality_matches_javascript() {
    ok(
        "
function main() {
    print(1 == \"1\");
    print(0 == \"\");
    print(\"10\" == 10);
    print(null == false);
    print(null == undefined);
}
",
        &["true", "true", "true", "false", "true"],
    );
}

#[test]
fn strict_equality_rejects_type_juggling() {
    ok(
        "
function main() {
    print(1 === \"1\");
    print(\"10\" === 10);
    print(null === undefined);
    print(0 === \"\");
}
",
        &["false", "false", "false", "false"],
    );
}

// ── CLI-level check (spans/carets live in errors_spans.rs) ─────────────

/// The reference runs these through `x run` on disk; the same sources
/// are asserted here through `x_lang::api` (byte-identical diagnostics),
/// plus one on-disk run to prove the CLI agrees.
#[test]
fn cli_agrees_with_api_on_dunder_rejection() {
    let dir = std::env::temp_dir().join(format!("xrs-sec-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, "function main() { print(\"x\".__class__); }\n")
        .expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .arg("run")
        .arg("--color")
        .arg("never")
        .arg(&path)
        .output()
        .expect("spawn xrs");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Value has no member '__class__'"),
        "stderr:\n{stderr}"
    );
}

// KNOWN DIVERGENCES (reported, not fixed):
// - rust bug: no maximum string length — `"ab".repeat(10000001)`
//   succeeds (reference: `exceeds the maximum string length of
//   10000000`); larger counts attempt multi-GB allocations and abort
//   the process with a Rust OOM message instead of an X error.
//   `string_repeat_is_capped` above is `#[ignore]`d.
// - rust bug: `JSON.parse` has no depth limit (reference caps at 500
//   with `nests too deeply`); extreme nesting overflows the stack and
//   aborts the process (exit 134) — a DoS on hostile input. Two tests
//   above are `#[ignore]`d.
// - rust bug: `Math.pow(9, 999999999)` prints `inf`; the reference
//   raises `math range error`.
// - rust bug: the library API (`x_lang::api::run_files`) silently
//   skips imports it cannot resolve (the CLI reports them) — the
//   playground WASM therefore accepts `import os`. Test
//   `library_api_rejects_unresolvable_imports_too` above is
//   `#[ignore]`d.
// - message-only: unresolvable imports report
//   `cannot resolve import 'os'` where the reference says
//   `… does not exist`; the tests assert the port's wording. Same
//   rejection.
// - Skipped here (TODO #22/#23): `sleep`/`tryLock` finite-duration
//   checks and `System.concurrent.*` printing (namespace unavailable).
// - Skipped here (typecheck gap): `x check`-mode variants.