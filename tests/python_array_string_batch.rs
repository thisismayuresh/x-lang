//! Additional Python-parity coverage for array and string methods
//! (Todo #25), complementing `tests/array_string.rs`.
//!
//! Expectations were produced with the Python reference at
//! `/tmp/opencode/xpy` (`python3 -m xlang file.x`). Cases already pinned
//! by `tests/array_string.rs` are deliberately not repeated here.
//!
//! Fixed while porting these cases: `String.slice` now returns `""` for
//! inverted bounds and accepts `null` bounds, and `String.lastIndexOf`
//! honours its optional `fromIndex`.
//!
//! REMAINING DIVERGENCES (reported, not fixed):
//! - Extra arguments are silently ignored by `String.substring`,
//!   `String.slice`, `String.padStart`, and `String.padEnd`; the
//!   reference rejects them. Not pinned (validation gap).
//! - `Array.add` accepts several arguments; the reference's `.add`
//!   requires exactly one. Not pinned (lenient extension).
//! - `.includes` exists on strings in the port but not in the reference;
//!   not tested.

use x_lang::api::{self, FilePair, run_files};

fn run(source: &str) -> api::RunResult {
    let files: Vec<FilePair> = vec![("main.x".to_string(), source.to_string())];
    run_files(&files, Some("main.x"))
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

// ── array methods ──────────────────────────────────────────────────────

#[test]
fn push_appends_and_returns_null() {
    ok(
        r#"
function main() {
    let a = [1, 2];
    print(a.push(3));
    print(a);
    print(a.length);
    let b = [];
    b.push("x");
    print(b);
}
"#,
        &["null", "[1, 2, 3]", "3", "[x]"],
    );
}

#[test]
fn pop_removes_last() {
    ok(
        r#"
function main() {
    let a = [1, 2, 3];
    print(a.pop());
    print(a);
    print(a.length);
    let single = [9];
    print(single.pop());
    print(single);
}
"#,
        &["3", "[1, 2]", "2", "9", "[]"],
    );
}

#[test]
fn add_appends_single_values() {
    ok(
        r#"
function main() {
    let a = [];
    a.add(1);
    a.add(2);
    print(a);
}
"#,
        &["[1, 2]"],
    );
}

#[test]
fn array_slice_out_of_range() {
    ok(
        r#"
function main() {
    let a = [1, 2, 3, 4];
    print(a.slice(5));
    print(a.slice(-10, 2));
    print(a.slice(2, -10));
    print(a.slice(3, 1));
    print(a.slice(null, null));
    print(a.slice(0, 100));
}
"#,
        &[
            "[]",
            "[1, 2]",
            "[]",
            "[]",
            "[1, 2, 3, 4]",
            "[1, 2, 3, 4]",
        ],
    );
}

#[test]
fn array_concat_is_independent() {
    ok(
        r#"
function main() {
    let a = [1, 2];
    let b = a.concat([3, 4]);
    print(a);
    print(b);
    a.push(9);
    print(a);
    print(b);
    print([].concat([]));
}
"#,
        &["[1, 2]", "[1, 2, 3, 4]", "[1, 2, 9]", "[1, 2, 3, 4]", "[]"],
    );
}

#[test]
fn array_join_renders_values() {
    ok(
        r#"
function main() {
    print([true, false].join("|"));
    print([1.5, 2].join(":"));
    print(["a", "b", "c"].join(""));
    print([null, null].join("-"));
    print([].join("-"));
    print(["x"].join("-"));
}
"#,
        &["true|false", "1.5:2", "abc", "-", "", "x"],
    );
}

#[test]
fn array_join_nested_values() {
    ok(
        r#"
function main() {
    print([["a"], ["b", "c"]].join("|"));
    print([[1, 2], 3].join(";"));
}
"#,
        &["[a]|[b, c]", "[1, 2];3"],
    );
}

#[test]
fn array_index_of_and_contains_edges() {
    ok(
        r#"
function main() {
    print([1, 2, 1].indexOf(1));
    print([1, 2, 1].indexOf(3));
    print(["a", null].indexOf(null));
    print([true, false].indexOf(false));
    print([1, 2, 1].contains(1));
    print([1, 2].contains("1"));
}
"#,
        &["0", "-1", "1", "1", "true", "false"],
    );
}

#[test]
fn array_reverse_empty_and_single() {
    ok(
        r#"
function main() {
    let empty = [];
    print(empty.reverse());
    let one = [7];
    print(one.reverse());
    let a = [1, 2, 3, 4];
    let r = a.reverse();
    print(a);
    print(r);
}
"#,
        &["[]", "[7]", "[4, 3, 2, 1]", "[4, 3, 2, 1]"],
    );
}

#[test]
fn array_sort_natural_edges() {
    ok(
        r#"
function main() {
    print([].sort());
    print([true, false, true].sort());
    print([2.5, 1.5, 2.0].sort());
    print(["10", "2", "1"].sort());
    print([10, 2, 1.5].sort());
}
"#,
        &[
            "[]",
            "[false, true, true]",
            "[1.5, 2.0, 2.5]",
            "[1, 10, 2]",
            "[1.5, 2, 10]",
        ],
    );
}

#[test]
fn array_first_last_after_mutation() {
    ok(
        r#"
function main() {
    let a = [5];
    print(a.first());
    print(a.last());
    a.push(6);
    print(a.first());
    print(a.last());
    print([null].isEmpty());
    print([0].isEmpty());
}
"#,
        &["5", "5", "5", "6", "false", "false"],
    );
}

#[test]
fn array_aliases_share_storage() {
    ok(
        r#"
function main() {
    let a = [1];
    let b = a;
    a.push(2);
    b.push(3);
    print(a);
    print(b);
    print(a.length);
}
"#,
        &["[1, 2, 3]", "[1, 2, 3]", "3"],
    );
}

#[test]
fn array_push_rejects_bad_arity() {
    err(
        "function main() {\n    [1].push();\n}",
        "Array.push expects one value",
    );
    err(
        "function main() {\n    [1].push(2, 3);\n}",
        "Array.push expects one value",
    );
}

#[test]
fn array_pop_rejects_empty_and_arguments() {
    err(
        "function main() {\n    [].pop();\n}",
        "Array.pop: array is empty",
    );
    err(
        "function main() {\n    [1].pop(2);\n}",
        "Array.pop expects no arguments",
    );
}

#[test]
fn array_slice_rejects_too_many_bounds() {
    err(
        "function main() {\n    [1, 2].slice(0, 1, 2);\n}",
        "Array.slice accepts a start and an end index",
    );
}

#[test]
fn array_concat_and_join_reject_bad_arity() {
    err(
        "function main() {\n    [1].concat();\n}",
        "Array.concat expects one array argument",
    );
    err(
        "function main() {\n    [1].join(\"-\", \"x\");\n}",
        "Array.join accepts at most one separator",
    );
}

// ── string methods ─────────────────────────────────────────────────────

#[test]
fn strip_variants() {
    ok(
        r#"
function main() {
    print("  hi  ".stripLeading());
    print("  hi  ".stripTrailing());
    print("  hi  ".strip());
    print("".stripLeading());
    print("".stripTrailing());
}
"#,
        &["hi  ", "  hi", "hi", "", ""],
    );
}

#[test]
fn is_blank_variants() {
    ok(
        r#"
function main() {
    print("".isBlank());
    print("   ".isBlank());
    print("\t\n".isBlank());
    print(" x ".isBlank());
}
"#,
        &["true", "true", "true", "false"],
    );
}

#[test]
fn last_index_of_simple() {
    ok(
        r#"
function main() {
    print("hello".lastIndexOf("l"));
    print("hello".lastIndexOf("lo"));
    print("hello".lastIndexOf("z"));
    print("héllo".lastIndexOf("l"));
    print("".lastIndexOf("a"));
}
"#,
        &["3", "3", "-1", "3", "-1"],
    );
}

#[test]
fn last_index_of_from_index() {
    // Python: unpacked rfind over the code-point window [0, fromIndex].
    ok(
        r#"
function main() {
    print("hello".lastIndexOf("l", 2));
    print("hello".lastIndexOf("l", 1));
    print("aaaa".lastIndexOf("a", 1));
}
"#,
        &["2", "-1", "1"],
    );
}

#[test]
fn code_point_at_variants() {
    ok(
        r#"
function main() {
    print("abc".codePointAt(0));
    print("abc".codePointAt(2));
    print("é".codePointAt(0));
    print("😀".codePointAt(0));
}
"#,
        &["97", "99", "233", "128512"],
    );
}

#[test]
fn char_at_negative_edges() {
    ok(
        r#"
function main() {
    print("abc".charAt(-3));
    print("abc".charAt(-2));
    print("héllo".charAt(-5));
}
"#,
        &["a", "b", "h"],
    );
}

#[test]
fn char_at_negative_out_of_bounds_rejected() {
    err(
        "function main() {\n    \"abc\".charAt(-5);\n}",
        "String.charAt index out of bounds",
    );
}

#[test]
fn substring_more_edges() {
    ok(
        r#"
function main() {
    print("hello".substring(0, 0));
    print("hello".substring(2, 2));
    print("hello".substring(10));
    print("hello".substring(-3));
    print("hello".substring(2, 100));
    print("hello".substring());
}
"#,
        &["", "", "", "hello", "llo", "hello"],
    );
}

#[test]
fn string_slice_reversed_bounds_is_empty() {
    // Python and JS return "" when start > end; the port swaps the bounds.
    ok(
        r#"
function main() {
    print("hello".slice(3, 1));
    print("hello".slice(2, -10));
}
"#,
        &["", ""],
    );
}

#[test]
fn string_slice_clamps_edges() {
    ok(
        r#"
function main() {
    print("hello".slice(10));
    print("hello".slice(-10, 2));
}
"#,
        &["", "he"],
    );
}

#[test]
fn replace_empty_needle() {
    ok(
        r#"
function main() {
    print("abc".replace("", "-"));
    print("abc".replaceAll("", "-"));
}
"#,
        &["-abc", "-a-b-c-"],
    );
}

#[test]
fn replace_all_overlapping_and_unicode() {
    ok(
        r#"
function main() {
    print("aaa".replaceAll("aa", "b"));
    print("banana".replaceAll("ana", "X"));
    print("café café".replaceAll("é", "e"));
    print("αβγα".replace("α", "A"));
}
"#,
        &["ba", "bXna", "cafe cafe", "Aβγα"],
    );
}

#[test]
fn split_preserves_empty_fields() {
    ok(
        r#"
function main() {
    print("a,,b".split(","));
    print(",a,".split(","));
    print("a::b::".split("::"));
}
"#,
        &["[a, , b]", "[, a, ]", "[a, b, ]"],
    );
}

#[test]
fn split_whitespace_runs() {
    ok(
        r#"
function main() {
    print("  a  b \t c ".split());
    print("a\nb\nc".split("\n"));
    print("one two".split(" "));
}
"#,
        &["[a, b, c]", "[a, b, c]", "[one, two]"],
    );
}

#[test]
fn to_case_unicode() {
    ok(
        r#"
function main() {
    print("HÉLLO".toLowerCase());
    print("straße".toUpperCase());
    print("ß".toUpperCase());
}
"#,
        &["héllo", "STRASSE", "SS"],
    );
}

#[test]
fn trim_whitespace_kinds() {
    ok(
        r#"
function main() {
    print("\t hello \n".trim());
    print("\n\n".trim());
    print("\t x \t".stripLeading());
    print("\t x \t".stripTrailing());
}
"#,
        &["hello", "", "x \t", "\t x"],
    );
}

#[test]
fn pad_start_end_unicode_and_exact() {
    ok(
        r#"
function main() {
    print("é".padStart(3, "-"));
    print("é".padEnd(3, "-"));
    print("abc".padStart(3, "*"));
    print("abc".padEnd(3, "*"));
    print("x".padStart(5, "é"));
}
"#,
        &["--é", "é--", "abc", "abc", "ééééx"],
    );
}

#[test]
fn pad_end_negative_rejected() {
    err(
        "function main() {\n    \"abc\".padEnd(-1);\n}",
        "String.padEnd length must be a non-negative integer",
    );
}

#[test]
fn code_point_at_out_of_bounds_rejected() {
    err(
        "function main() {\n    \"abc\".codePointAt(5);\n}",
        "String.codePointAt index out of bounds",
    );
}

#[test]
fn to_char_array_empty_and_aliases() {
    ok(
        r#"
function main() {
    print("".toCharArray());
    print("abc".chars());
    print("aé".codePoints());
}
"#,
        &["[]", "[a, b, c]", "[97, 233]"],
    );
}

#[test]
fn lines_variants() {
    ok(
        r#"
function main() {
    print("a\nb\nc".lines());
    print("a\nb\n".lines());
    print("".lines());
    print("one line".lines());
}
"#,
        &["[a, b, c]", "[a, b]", "[]", "[one line]"],
    );
}

#[test]
fn indent_variants() {
    ok(
        r#"
function main() {
    print("a\nb".indent(2));
    print("a\nb".indent(0));
}
"#,
        &["  a\n  b", "a\nb"],
    );
}

#[test]
fn index_of_multichar_unicode() {
    ok(
        r#"
function main() {
    print("hello".indexOf("ll"));
    print("aébc".indexOf("bc"));
    print("abc".indexOf(""));
    print("héllo".indexOf("é"));
}
"#,
        &["2", "2", "0", "1"],
    );
}

#[test]
fn starts_ends_empty_and_unicode() {
    ok(
        r#"
function main() {
    print("abc".startsWith(""));
    print("abc".endsWith(""));
    print("héllo".startsWith("hé"));
    print("héllo".endsWith("llo"));
    print("".startsWith("x"));
}
"#,
        &["true", "true", "true", "true", "false"],
    );
}

#[test]
fn unicode_length_and_char_access() {
    ok(
        r#"
function main() {
    print("ß".length);
    print("😀".length);
    print("😀x".length);
    print("😀x".charAt(0));
}
"#,
        &["1", "1", "2", "😀"],
    );
}
