//! Deep parity tests: `{ }` inside JSON data and template-literal code
//! (todo #34). Every expectation below was probed against the Python
//! reference (`/tmp/opencode/xpy`) and the Rust port side by side before
//! being pinned here.
//!
//! What is covered:
//!
//! * `JSON.parse` of documents whose *string values* contain `{`, `}`,
//!   `{{`, `${` at depth ≥ 2 — braces in data never count as structure,
//!   and malformed documents whose braces sit inside strings still fail
//!   with `JSON.parse failed` at the call site.
//! * `JSON.toJSON` (the port also aliases `JSON.stringify`) of strings
//!   containing braces/quotes/backslashes, strings that look like JSON,
//!   literal + `\uXXXX`-decoded unicode, and null/undefined fields.
//! * Templates: interpolations holding string-literal braces
//!   (`${ "{" }`), object literals in interpolations, nested and
//!   multiline templates, `{{`/`}}` literal-brace escapes, and the
//!   probed fact that `\$` renders as `\$` yet does **not** suppress the
//!   following `{…}` interpolation.
//! * Plain strings and comments containing `{ }`, `${`, and backticks
//!   are never lexed as code; JSON assembled *from* templates round-trips
//!   through `JSON.parse`; keys named like keywords (`{"if":1}`).
//!
//! KNOWN DIVERGENCES (kept as `#[ignore = "rust bug: …"]` tests; the
//! port must not be edited from this file — repro with
//! `target/release/xrs run <file>` against `/tmp/opencode/xpy`):
//!
//! 1. `parse_garbage_exact_messages_match_reference` — the port's
//!    `JSON.parse` diagnostics are its own wording (`expected string
//!    key`, `trailing characters`, …) where the reference quotes
//!    CPython's `json` module (`Expecting property name enclosed in
//!    double quotes: line 1 column 2 (char 1)`, …). Call-site
//!    line/column agree in both; only the message text differs.
//! 2. `stringify_detects_cycles_at_call_site` — the reference raises
//!    `Converting circular structure to JSON` at the call site; the
//!    port has no cycle detection and recurses until its depth cut-off,
//!    printing deeply nested garbage and exiting 0.
//! 3. `stringify_omits_functions_like_reference` — the reference omits
//!    function fields from objects and nulls them inside arrays
//!    (JS `JSON.stringify` semantics); the port stringifies them as
//!    `"[function f]"`.
//! 4. `stringify_pretty_indent_matches_reference` — `toJSON(value, 2)`
//!    under-indents scalar array items in the port (the pretty skeleton
//!    around containers is right; bare scalars lose their pad).
//! 5. `stringify_alias_missing_in_reference` — the port adds a
//!    `JSON.stringify` alias; the reference namespace only has
//!    `toJSON` and `parse`.
//!
//! Not duplicated from `tests/formatter.rs` (templates preserved
//! verbatim), `tests/lang_behavior.rs` (empty/unterminated
//! interpolation errors, general multiline interpolation), or
//! `tests/interpreter_gaps.rs` (no JSON/template surface there).
//! Typecheck-only expectations are skipped per `PORT_GAPS.md`.

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    // Sources are written with a leading newline (raw-string style);
    // strip it so line numbers match the probed reference files.
    let source = source.strip_prefix('\n').unwrap_or(source);
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

/// Run `source` and assert it succeeds with exactly `expected` stdout lines.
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

/// Run `source` and assert the first error's message contains `needle`.
fn err(source: &str, needle: &str) {
    let result = run(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure, got ok");
    let message = &result.errors[0].message;
    assert!(
        message.contains(needle),
        "source:\n{source}\nexpected `{needle}` in {message:?}"
    );
}

/// `err` plus the call-site position the reference also reports.
fn err_at(source: &str, needle: &str, line: u32, column: u32) {
    let result = run(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure, got ok");
    assert!(
        !result.errors.is_empty(),
        "source:\n{source}\nfailure carried no errors"
    );
    let error = &result.errors[0];
    assert!(
        error.message.contains(needle),
        "source:\n{source}\nexpected `{needle}` in {:?}",
        error.message
    );
    assert_eq!(
        error.line,
        Some(line),
        "source:\n{source}\nline for {:?}",
        error.message
    );
    assert_eq!(
        error.column,
        Some(column),
        "source:\n{source}\ncolumn for {:?}",
        error.message
    );
}

// ── JSON.parse: braces live inside string data ─────────────────────────

#[test]
fn parse_string_values_keep_braces_literal() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let a = JSON.parse("{\"s\":\"{not code}\"}");
    print(a.s);
    let b = JSON.parse("{\"s\":\"{{deep}} {x}\"}");
    print(b.s);
    let c = JSON.parse("{ \"k\" : [ 1 , { \"z\" : \"{u}\" } ] }");
    print(JSON.toJSON(c));
    print(JSON.toJSON(JSON.parse(JSON.toJSON(c))));
    print(JSON.parse("[\"}\", \"{\", \"{}\"]")[2]);
}
"#,
        &[
            "{not code}",
            "{{deep}} {x}",
            r#"{"k":[1,{"z":"{u}"}]}"#,
            r#"{"k":[1,{"z":"{u}"}]}"#,
            "{}",
        ],
    );
}

#[test]
fn parse_nested_depth_two_strings_with_braces() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let deep = JSON.parse("{\"l1\": {\"l2\": {\"s\": \"{{brace}} {x} $\"}}}");
    print(deep.l1.l2.s);
    print(JSON.toJSON(deep));
    let arr = JSON.parse("[{\"t\": \"{}\"}, [\"{\", {\"u\": \"${y}\"}]]");
    print(JSON.toJSON(arr));
    print(arr[1][1].u);
}
"#,
        &[
            "{{brace}} {x} $",
            r#"{"l1":{"l2":{"s":"{{brace}} {x} $"}}}"#,
            r#"[{"t":"{}"},["{",{"u":"${y}"}]]"#,
            "${y}",
        ],
    );
}

#[test]
fn parse_braces_in_strings_do_not_affect_structure() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.parse("{\"a\": \"}\"}").a);
    print(JSON.parse("{\"a\": \"}{\", \"b\": 2}").b);
    print(JSON.toJSON(JSON.parse("[\"}\", \"{\", \"{}\"]")));
    print(JSON.parse("{\"x\": {\"y\": \"}\"}}").x.y);
    print(JSON.parse("[1, 2] ").length);
    print(JSON.parse("  {\"k\": \"v\"}  ").k);
}
"#,
        &["}", "2", r#"["}","{","{}"]"#, "}", "2", "v"],
    );
}

#[test]
fn parse_scalar_string_with_braces() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let top = JSON.parse("\"{deep}\"");
    print(top);
}
"#,
        &["{deep}"],
    );
}

#[test]
fn parse_newline_formatted_json() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.parse("{\n  \"a\": 1,\n  \"b\": {\"c\": \"{x}\"}\n}").b.c);
}
"#,
        &["{x}"],
    );
}

// ── JSON.parse: error cases (call-site line/column pinned) ─────────────

#[test]
fn parse_malformed_json_with_brace_string_fails_at_call_site() {
    // The document's only braces sit inside a string; the failure is
    // structural (object never closed) and points at the call site.
    err_at(
        r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": \"}\"");
}
"#,
        "JSON.parse failed",
        3,
        5,
    );
}

#[test]
fn parse_garbage_errors_point_at_call_site() {
    for source in [
        r#"
import System.utils.JSON
function main() {
    JSON.parse("{");
}
"#,
        r#"
import System.utils.JSON
function main() {
    JSON.parse("");
}
"#,
        r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": 1} trailing");
}
"#,
        r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": \"unterminated}");
}
"#,
        r#"
import System.utils.JSON
function main() {
    JSON.parse("[1, 2");
}
"#,
    ] {
        err_at(source, "JSON.parse failed", 3, 5);
    }
    // Deeper call site: position follows the statement, not the JSON text.
    err_at(
        r#"
import System.utils.JSON
function main() {
    let a = 1;
    let b = JSON.parse("{\"broken\": ");
    print(a, b);
}
"#,
        "JSON.parse failed",
        4,
        13,
    );
}

// ── JSON keys named like code ──────────────────────────────────────────

#[test]
fn json_keys_named_like_code() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let o = {"if": 1, "for": "x", "class": {}};
    print(JSON.toJSON(o));
    let p = JSON.parse("{\"if\":1,\"for\":[1,{\"while\":2}]}");
    print(p.if, p["for"][1].while);
    print(JSON.toJSON(p));
}
"#,
        &[
            r#"{"if":1,"for":"x","class":{}}"#,
            "1 2",
            r#"{"if":1,"for":[1,{"while":2}]}"#,
        ],
    );
}

#[test]
fn keyword_keys_rejected_in_object_literal() {
    // Keyword-named *fields* are fine as JSON string keys, but the X
    // object-literal syntax refuses bare keywords — both agree.
    err_at(
        r#"
function main() {
    let o = {if: 1, for: "x"};
    print(o);
}
"#,
        "Expected object field name",
        2,
        14,
    );
}

// ── JSON.stringify / toJSON: braces, quotes, unicode, null/undefined ───

#[test]
fn stringify_braces_quotes_backslashes_round_trip() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.toJSON({a: "{x}", b: "${y}", c: "quote\"here", d: "back\\slash"}));
    let s = JSON.toJSON({a: "{x}", b: "${y}", c: "quote\"here", d: "back\\slash"});
    let back = JSON.parse(s);
    print(back.a, back.b, back.c, back.d);
    print(JSON.toJSON(JSON.parse(s)));
}
"#,
        &[
            r#"{"a":"{x}","b":"${y}","c":"quote\"here","d":"back\\slash"}"#,
            r#"{x} ${y} quote"here back\slash"#,
            r#"{"a":"{x}","b":"${y}","c":"quote\"here","d":"back\\slash"}"#,
        ],
    );
}

#[test]
fn stringify_lookalike_json_strings() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.toJSON("{ \"a\": 1 }"));
    print(JSON.toJSON("{\"k\": \"{v}\"}"));
    print(JSON.toJSON(["{", "}{}", "${x}"]));
    print(JSON.toJSON({look: "{\"nested\": true}"}));
}
"#,
        &[
            r#""{ \"a\": 1 }""#,
            r#""{\"k\": \"{v}\"}""#,
            r#"["{","}{}","${x}"]"#,
            r#"{"look":"{\"nested\": true}"}"#,
        ],
    );
}

#[test]
fn stringify_unicode_passthrough_and_escapes() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.toJSON({u: "café ☃", n: 1.5, big: 1000000}));
    let uni = JSON.parse("{\"u\": \"café \\u00e9\", \"snow\": \"\\u2603\"}");
    print(uni.u, uni.snow);
    print(JSON.toJSON(uni));
}
"#,
        &[
            r#"{"u":"café ☃","n":1.5,"big":1000000}"#,
            "café é ☃",
            r#"{"u":"café é","snow":"☃"}"#,
        ],
    );
}

#[test]
fn stringify_null_and_undefined_fields() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.toJSON({n: null}));
    print(JSON.toJSON([null, undefined]));
    let o = {u: undefined};
    print(JSON.toJSON(o));
    print(JSON.toJSON({fn: null, n: 1}));
    print(JSON.toJSON(undefined));
}
"#,
        &[
            r#"{"n":null}"#,
            "[null,null]",
            r#"{"u":null}"#,
            r#"{"fn":null,"n":1}"#,
            "null",
        ],
    );
}

#[test]
fn stringify_missing_key_via_index_reads_null() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let o = JSON.parse("{\"a\": null, \"b\": 1}");
    print(o.a == null, o.b);
    print(o["missing2"]);
    print(JSON.toJSON({a: o["missing2"]}));
    print(o["missing2"] == null);
    print(o["a"] == null);
}
"#,
        &["true 1", "null", r#"{"a":null}"#, "true", "true"],
    );
}

// ── templates: braces in code positions ────────────────────────────────

#[test]
fn template_string_literal_braces_in_interpolation() {
    ok(
        r#"
function main() {
    print(`dollar ${"{"} end`);
    print(`two ${ "{" } ${ "}" }`);
    print(`in-str ${ "a{b}c" } out`);
    print(`sq ${ '{' }`);
}
"#,
        &["dollar ${ end", "two ${ $}", "in-str $a{b}c out", "sq ${"],
    );
}

#[test]
fn template_object_member_nested_and_multiline() {
    ok(
        r#"
function main() {
    print(`a${ "{" }b`);
    print(`x${ "{" + "}" }y`);
    let o = {k: 7};
    print(`v=${ o.k }`);
    print(`brace {{esc}} close`);
    print(`nested ${ `in ${1}` } out`);
    print(`multi
line {1+1} end`);
    print(`obj=${ {a: 1} }`);
    print(`price $5 and ${"{brace}"} end`);
}
"#,
        &[
            "a${b",
            "x${}y",
            "v=$7",
            "brace {esc} close",
            "nested $in $1 out",
            "multi\nline 2 end",
            "obj=${a: 1}",
            "price $5 and ${brace} end",
        ],
    );
}

#[test]
fn template_nested_template_with_string_braces() {
    ok(
        r#"
function main() {
    print(`outer ${ `mid ${ "{" } inner` } done`);
}
"#,
        &["outer $mid ${ inner done"],
    );
}

#[test]
fn template_literal_brace_escapes_render() {
    // `{{` → `{`, `}}` → `}`; a lone `}` in text stays literal; plain
    // strings keep braces untouched even when they look like templates.
    ok(
        r#"
function main() {
    print("raw {{}} and {x} in string");
    let y = 9;
    print(`$ {{x}} and \${y}`);
    print(`escaped-brace {{lit}}}}`);
    print(`end}}`);
}
"#,
        &[
            "raw {{}} and {x} in string",
            r#"$ {x} and \$9"#,
            "escaped-brace {lit}}",
            "end}",
        ],
    );
}

#[test]
fn template_dollar_and_backslash_are_literal() {
    // `$` is an ordinary character; `\$` prints as `\$`; `\t` and `\\`
    // are ordinary escapes.
    ok(
        r#"
function main() {
    print(`plain \$ dollar`);
    print(`interp \${1+1} done`);
    print(`dollarsign $ alone`);
    print(`money ${"$"}5`);
    print(`tab \t and {1}`);
    print(`double \\ backslash`);
}
"#,
        &[
            r"plain \$ dollar",
            r"interp \$2 done",
            "dollarsign $ alone",
            "money $$5",
            "tab \t and 1",
            r"double \ backslash",
        ],
    );
}

#[test]
fn template_code_like_braces_strings_comments_stay_text() {
    ok(
        r#"
function main() {
    let code = `if (x) {{ y() }}`;
    print(code);
    let s = "fn main() { println!(\"{}\"); } // {not code}";
    print(s);
    // braces in comment: { } ${ ` } let still fine = 1;
    let t = `template ${ "inner { } ${" } outer`;
    print(t);
    let arr = ["{code}", "${interp}", "{{lit}}"];
    print(arr);
}
"#,
        &[
            "if (x) { y() }",
            r#"fn main() { println!("{}"); } // {not code}"#,
            "template $inner { } ${ outer",
            r#"[{code}, ${interp}, {{lit}}]"#,
        ],
    );
}

#[test]
fn template_interpolated_values_never_relexed() {
    // A value that itself contains `{ } ${` and a backtick is inserted
    // verbatim — the template engine never re-lexes interpolated text.
    ok(
        r#"
function main() {
    let text = "{ } and ${ and ` and {";
    print(text);
    print(`tmpl ${ text } end`);
    // ${ fake interpolation } in a comment { also }
    let arr = ["{", "${", "{{", "}"];
    print(arr);
    print(`count ${ arr.length }`);
}
"#,
        &[
            "{ } and ${ and ` and {",
            "tmpl ${ } and ${ and ` and { end",
            r#"[{, ${, {{, }]"#,
            "count $4",
        ],
    );
}

#[test]
fn template_plain_string_never_lexes_braces() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let s = "text with { } and ${";
    print(s);
    let t = `keep ${ s } intact`;
    print(t);
}
"#,
        &[
            "text with { } and ${",
            "keep $text with { } and ${ intact",
        ],
    );
}

#[test]
fn template_escaped_dollar_still_interpolates() {
    // Probed: `\$` renders as `\$` but does NOT stop the following
    // `{…}` from being treated as an interpolation.
    err_at(
        r#"
function main() {
    print(`esc \${notcode} end`);
}
"#,
        "Name 'notcode' is not defined",
        2,
        19,
    );
}

// ── JSON assembled from templates ──────────────────────────────────────

#[test]
fn template_built_json_parses() {
    // `{{`/`}}` escape the JSON braces; `${…}` supplies values; string
    // literals inside interpolations may hold their own braces.
    ok(
        r#"
import System.utils.JSON
function main() {
    let t = `{{"name": "Ada", "tags": ["{{a}}", "${{y}}"], "n": {1 + 1}}}`;
    print(t);
    let o = JSON.parse(t);
    print(o.name, o.tags[0], o.tags[1], o.n);
    print(JSON.toJSON(o));
    let nested = `{{"x": {{"y": "{{deep}}"}}}`;
    print(nested);
    print(JSON.toJSON(JSON.parse(nested)));
}
"#,
        &[
            r#"{"name": "Ada", "tags": ["{a}", "${y}"], "n": 2}"#,
            "Ada {a} ${y} 2",
            r#"{"name":"Ada","tags":["{a}","${y}"],"n":2}"#,
            r#"{"x": {"y": "{deep}"}}"#,
            r#"{"x":{"y":"{deep}"}}"#,
        ],
    );
}

#[test]
fn template_multiline_json_parses() {
    ok(
        r#"
import System.utils.JSON
function main() {
    let t = `{{"name": "Ada",
  "tags": ["{{a}}", "${{y}}"], "n": {1 + 1}}}`;
    print(t);
    let o = JSON.parse(t);
    print(o.name, o.tags[0], o.tags[1], o.n);
    print(JSON.toJSON(o));
    let fromTpl = JSON.parse(`{{"q": "{{}}"}}`);
    print(JSON.toJSON(fromTpl));
    let top = JSON.parse("\"{deep}\"");
    print(top);
}
"#,
        &[
            "{\"name\": \"Ada\",\n  \"tags\": [\"{a}\", \"${y}\"], \"n\": 2}",
            "Ada {a} ${y} 2",
            r#"{"name":"Ada","tags":["{a}","${y}"],"n":2}"#,
            r#"{"q":"{}"}"#,
            "{deep}",
        ],
    );
}

// ── KNOWN DIVERGENCES ──────────────────────────────────────────────────
// Rust ≠ Python; kept ignored per the file header. Do not "fix" them
// from this file — repro with `target/release/xrs run <file.x>` versus
// `(cd /tmp/opencode/xpy && python3 -m xlang <file.x>)`.

#[test]
#[ignore = "rust bug: JSON.parse failure messages do not match the reference's Python json wording"]
fn parse_garbage_exact_messages_match_reference() {
    for (source, expected) in [
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("{");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Expecting property name enclosed in double quotes: line 1 column 2 (char 1)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Expecting value: line 1 column 1 (char 0)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": 1} trailing");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Extra data: line 1 column 10 (char 9)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": \"unterminated}");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Unterminated string starting at: line 1 column 7 (char 6)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("[1, 2");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Expecting ',' delimiter: line 1 column 6 (char 5)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    JSON.parse("{\"a\": \"}\"");
}
"#,
            "IllegalArgumentException: JSON.parse failed: Expecting ',' delimiter: line 1 column 10 (char 9)",
        ),
        (
            r#"
import System.utils.JSON
function main() {
    let a = 1;
    let b = JSON.parse("{\"broken\": ");
    print(a, b);
}
"#,
            "IllegalArgumentException: JSON.parse failed: Expecting value: line 1 column 12 (char 11)",
        ),
    ] {
        err(source, expected);
    }
}

#[test]
#[ignore = "rust bug: toJSON does not detect circular structures (recurses until its depth cut-off and prints garbage)"]
fn stringify_detects_cycles_at_call_site() {
    err_at(
        r#"
import System.utils.JSON
function main() {
    let cyc = {};
    cyc.self = cyc;
    print(JSON.toJSON(cyc));
}
"#,
        "Converting circular structure to JSON",
        5,
        11,
    );
}

#[test]
#[ignore = "rust bug: toJSON keeps function values instead of omitting them (object fields and array slots)"]
fn stringify_omits_functions_like_reference() {
    ok(
        r#"
import System.utils.JSON
function main() {
    function f() { return 1; }
    print(JSON.toJSON({g: f, keep: "{x}"}));
    print(JSON.toJSON([f, 1, undefined]));
}
"#,
        &[r#"{"keep":"{x}"}"#, "[null,1,null]"],
    );
}

#[test]
#[ignore = "rust bug: toJSON indent=2 output has broken indentation (scalar array items lose their pad)"]
fn stringify_pretty_indent_matches_reference() {
    ok(
        r#"
import System.utils.JSON
function main() {
    print(JSON.toJSON({a: [1, {b: "{c}"}]}, 2));
}
"#,
        &[r#"{
  "a": [
    1,
    {
      "b": "{c}"
    }
  ]
}"#],
    );
}

#[test]
#[ignore = "rust bug: JSON.stringify alias exists only in the port (reference namespace has toJSON/parse only)"]
fn stringify_alias_missing_in_reference() {
    err_at(
        r#"
import System.utils.JSON
function main() {
    print(JSON.stringify({a: "{x}"}));
}
"#,
        "Object has no field 'stringify'",
        3,
        11,
    );
}
