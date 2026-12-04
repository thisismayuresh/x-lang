//! `parseFloat`, `parseInt`, and `JSON.parse` runtime behavior — port of
//! `xpy/tests/test_parse_builtins.py` runtime half (checker result-type
//! tests skipped: typecheck is not ported, todo #25).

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

// ── ParseFloatTests ───────────────────────────────────────────────────

#[test]
fn valid_decimals_print_with_number_type() {
    ok(
        "
function main() {
    print(parseFloat(\"3.5\"), parseFloat(\"42\"), parseFloat(\"-0.5\"));
    print(parseFloat(\".5\"), parseFloat(\"1e3\"), parseFloat(\"1E2\"));
    print(parseFloat(\" +2.5 \"));
    print(typeOf(parseFloat(\"1\")));
}
",
        &["3.5 42.0 -0.5", "0.5 1000.0 100.0", "2.5", "number"],
    );
}

#[test]
fn rejects_empty_garbage_and_partial_numbers() {
    for text in ["\"\"", "\"abc\"", "\"12px\"", "\"1.2.3\"", "\"5.\"", "\"0x10\""] {
        err(
            &format!(
                "
function main() {{
    parseFloat({text});
}}
"
            ),
            "parseFloat",
        );
    }
}

#[test]
fn rejects_non_string_and_wrong_arity() {
    err(
        "
function main() {
    parseFloat(42);
}
",
        "expects a string",
    );
    err(
        "
function main() {
    parseFloat(\"1\", \"2\");
}
",
        "one argument",
    );
}

#[test]
fn error_is_catchable_as_illegal_argument() {
    ok(
        "
function main() {
    try {
        parseFloat(\"nope\");
        print(\"no throw\");
    } catch (IllegalArgumentException error) {
        print(\"caught: \" + error.message);
    }
}
",
        &["caught: parseFloat cannot parse 'nope' as a number"],
    );
}

// ── ParseIntTests ─────────────────────────────────────────────────────

#[test]
fn default_and_explicit_radices() {
    ok(
        "
function main() {
    print(parseInt(\"255\"), parseInt(\"-42\"), parseInt(\"+7\"));
    print(parseInt(\"ff\", 16), parseInt(\"FF\", 16));
    print(parseInt(\"1011\", 2), parseInt(\"777\", 8), parseInt(\"z\", 36));
    print(parseInt(\" 10 \"), typeOf(parseInt(\"10\")));
}
",
        &["255 -42 7", "255 255", "11 511 35", "10 number"],
    );
}

#[test]
fn rejects_garbage_and_digits_outside_radix() {
    let cases: [(&str, Option<&str>); 8] = [
        ("\"12px\"", None),
        ("\"abc\"", None),
        ("\"\"", None),
        ("\"2\"", Some("2")),
        ("\"8\"", Some("8")),
        ("\"10\"", Some("1")),
        ("\"10\"", Some("37")),
        ("\"10\"", Some("2.5")),
    ];
    for (text, radix) in cases {
        let call = match radix {
            Some(radix) => format!("parseInt({text}, {radix})"),
            None => format!("parseInt({text})"),
        };
        err(
            &format!(
                "
function main() {{
    {call};
}}
"
            ),
            "parseInt",
        );
    }
}

#[test]
fn rejects_non_string_text() {
    err(
        "
function main() {
    parseInt(10);
}
",
        "expects a string",
    );
}

// ── JsonParseTests ────────────────────────────────────────────────────

#[test]
fn parses_objects_arrays_and_scalars() {
    ok(
        "
import System.utils.JSON
function main() {
    print(JSON.parse(\"42\"), JSON.parse(\"true\"), JSON.parse(\"null\"));
    print(JSON.toJSON(JSON.parse(\"{\\\"a\\\": [1, 2.5, true, null]}\")));
    let parsed = JSON.parse(\"{\\\"nested\\\": {\\\"k\\\": [1, 2]}}\");
    print(JSON.toJSON(parsed.nested));
}
",
        &[
            "42 true null",
            "{\"a\":[1,2.5,true,null]}",
            "{\"k\":[1,2]}",
        ],
    );
}

#[test]
fn unqualified_member_import_binds_parse() {
    ok(
        "
import System.utils.JSON.parse
function main() {
    print(parse(\"[1, 2]\"));
}
",
        &["[1, 2]"],
    );
}

#[test]
fn rejects_malformed_json_and_nan_extension() {
    for text in [
        "\"{bad\"",
        "\"[1,\"",
        "\"NaN\"",
        "\"Infinity\"",
        "\"\"",
        "\"{\\\"key\\\": \\\"va\"",
    ] {
        err(
            &format!(
                "
import System.utils.JSON
function main() {{
    JSON.parse({text});
}}
"
            ),
            "JSON.parse failed",
        );
    }
}

#[test]
fn json_rejects_non_string_and_wrong_arity() {
    err(
        "
import System.utils.JSON
function main() {
    JSON.parse(42);
}
",
        "expects a string",
    );
    err(
        "
import System.utils.JSON
function main() {
    JSON.parse(\"{}\", \"{}\");
}
",
        "one argument",
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// Checker tests (declared result types `float`/`integer`, float/int not
// assignable to string) are skipped: typecheck is not ported (todo #25).
