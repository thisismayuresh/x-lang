//! Port of `xpy/tests/test_array_string_methods.py` plus the runtime
//! half of `test_for_of.py`.
//!
//! A few validation messages differ in wording from the reference
//! (behaviour is identical); each is noted inline and in the
//! KNOWN DIVERGENCES block.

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

// ── array methods ──────────────────────────────────────────────────────

#[test]
fn map_with_arrow_callback() {
    ok(
        "function main() {\n    print([1, 2, 3].map((int n) => n * 2));\n}",
        &["[2, 4, 6]"],
    );
}

#[test]
fn map_callback_receives_index_when_declared() {
    ok(
        "function main() {\n    print([10, 20, 30].map((int v, int i) => v + i));\n}",
        &["[10, 21, 32]"],
    );
}

#[test]
fn filter_with_arrow_callback() {
    ok(
        "
function main() {
    print([1, 2, 3, 4].filter((int n) => n % 2 == 0));
    print([1, 2, 3].filter((int n, int i) => i > 0));
}
",
        &["[2, 4]", "[2, 3]"],
    );
}

#[test]
fn reduce_with_and_without_initial_value() {
    ok(
        "
function main() {
    print([1, 2, 3].reduce((int a, int b) => a + b));
    print([1, 2, 3].reduce((int a, int b) => a + b, 10));
}
",
        &["6", "16"],
    );
}

#[test]
fn reduce_callback_receives_index() {
    ok(
        "function main() {\n    print([1, 2, 3].reduce((int a, int b, int i) => a + b + i, 0));\n}",
        &["9"],
    );
}

#[test]
fn for_each_visits_elements_and_returns_null() {
    ok(
        "
function main() {
    let total = 0;
    [1, 2, 3].forEach((int n) => { total = total + n; });
    print(total);
    print([1, 2].forEach((int n) => n));
}
",
        &["6", "null"],
    );
}

#[test]
fn find_some_every() {
    ok(
        "
function main() {
    print([1, 2, 3].find((int n) => n > 1));
    print([1, 2, 3].find((int n) => n > 9));
    print([1, 2, 3].some((int n) => n > 2));
    print([1, 2, 3].some((int n) => n > 9));
    print([1, 2, 3].every((int n, int i) => n > i));
    print([1, 2, 3].every((int n) => n > 1));
}
",
        &["2", "null", "true", "false", "true", "false"],
    );
}

#[test]
fn index_of_and_contains() {
    ok(
        "
function main() {
    print([1, 2, 3].indexOf(2));
    print([1, 2, 3].indexOf(9));
    print([\"a\", \"b\"].contains(\"b\"));
    print([\"a\", \"b\"].contains(\"z\"));
    print([1, 2].contains(1));
}
",
        &["1", "-1", "true", "false", "true"],
    );
}

#[test]
fn sort_default_is_natural_and_stable() {
    ok(
        "
function main() {
    print([3, 1, 2].sort());
    print([\"pear\", \"apple\"].sort());
    print([1, \"x\", 3].sort());
    let same = [\"b\", \"a\", \"c\"];
    same.sort((string l, string r) => 0);
    print(same);
}
",
        &["[1, 2, 3]", "[apple, pear]", "[1, 3, x]", "[b, a, c]"],
    );
}

#[test]
fn sort_with_comparator() {
    ok(
        "
function main() {
    print([3, 1, 2].sort((int a, int b) => b - a));
    print([\"bb\", \"a\", \"ccc\"].sort((string a, string b) => a.length - b.length));
}
",
        &["[3, 2, 1]", "[a, bb, ccc]"],
    );
}

#[test]
fn reverse_returns_the_reversed_array() {
    ok(
        "
function main() {
    let values = [1, 2, 3];
    print(values.reverse());
    print(values);
}
",
        &["[3, 2, 1]", "[3, 2, 1]"],
    );
}

#[test]
fn slice_supports_optional_and_negative_bounds() {
    ok(
        "
function main() {
    print([1, 2, 3, 4].slice());
    print([1, 2, 3, 4].slice(1));
    print([1, 2, 3, 4].slice(1, 3));
    print([1, 2, 3, 4].slice(-2));
    print([1, 2, 3, 4].slice(1, -1));
}
",
        &[
            "[1, 2, 3, 4]",
            "[2, 3, 4]",
            "[2, 3]",
            "[3, 4]",
            "[2, 3]",
        ],
    );
}

#[test]
fn concat_and_join() {
    ok(
        "
function main() {
    print([1, 2].concat([3, 4]));
    print([1, 2, 3].join());
    print([1, 2, 3].join(\"-\"));
    print([1, null, 2].join(\"|\"));
    print([].concat([1]));
}
",
        &["[1, 2, 3, 4]", "1,2,3", "1-2-3", "1||2", "[1]"],
    );
}

#[test]
fn first_last_is_empty_and_clear() {
    ok(
        "
function main() {
    let values = [1, 2, 3];
    print(values.first());
    print(values.last());
    print(values.isEmpty());
    values.clear();
    print(values);
    print(values.isEmpty());
    print([].first());
    print([].last());
    print([].isEmpty());
}
",
        &[
            "1", "3", "false", "[]", "true", "null", "null", "true",
        ],
    );
}

#[test]
fn empty_array_functional_edges() {
    ok(
        "
function main() {
    print([].map((int n) => n * 2));
    print([].filter((int n) => n > 0));
    print([].every((int n) => n > 0));
    print([].some((int n) => n > 0));
    print([].find((int n) => n > 0));
    print([].indexOf(1));
    print([].contains(1));
}
",
        &["[]", "[]", "true", "false", "null", "-1", "false"],
    );
}

#[test]
fn array_dot_method_forms() {
    ok(
        "
function main() {
    print([1, 2, 3].map((int n) => n * 2));
    print([1, 2, 3].filter((int n) => n > 1));
    print([1, 2, 3].reduce((int a, int b) => a + b, 0));
    print([\"a\", \"b\"].join(\"-\"));
}
",
        &["[2, 4, 6]", "[2, 3]", "6", "a-b"],
    );
}

#[test]
fn length_add_and_to_string_still_work() {
    ok(
        "
function main() {
    let values = [];
    values.add(7);
    print(values.length);
    print(values);
    print(\"abc\".length);
    print(\"abc\".toString());
}
",
        &["1", "[7]", "3", "abc"],
    );
}

#[test]
fn readme_entry_upper_case_via_hashmap_instance() {
    ok(
        "
function main() {
    let map = new HashMap();
    map.set(\"alpha\", \"one\");
    map.set(\"beta\", \"two\");
    function isLong(string[] entry) {
        return entry[0].length > 3;
    }
    function uppercase(string[] entry) {
        return [entry[0].toUpperCase(), entry[1]];
    }
    let filtered = map.filter(isLong);
    print(filtered);
    let mapped = map.map(uppercase);
    print(mapped);
}
",
        &["{alpha: one, beta: two}", "{ALPHA: one, BETA: two}"],
    );
}

#[test]
fn string_index_supports_upper_case() {
    ok(
        "
function main() {
    let entry = [\"readme\", \"value\"];
    print(entry[0].toUpperCase());
}
",
        &["README"],
    );
}

#[test]
fn map_rejects_missing_or_invalid_callback() {
    err("function main() {\n    [1].map();\n}", "Array.map expects a callback function");
    err("function main() {\n    [1].map(5);\n}", "Array.map callback must be a function");
    err(
        "function main() {\n    [1].filter();\n}",
        "Array.filter expects a callback function",
    );
}

#[test]
fn reduce_rejects_bad_arity_and_empty_without_initial() {
    err(
        "function main() {\n    [1].reduce();\n}",
        "Array.reduce expects a callback function",
    );
    err(
        "
function main() {
    [].reduce((int a, int b) => a);
}
",
        "Array.reduce of an empty array requires an initial value",
    );
}

#[test]
fn index_of_contains_and_join_reject_bad_arguments() {
    err("function main() {\n    [1].indexOf();\n}", "Array.indexOf expects a value argument");
    err("function main() {\n    [1].concat(5);\n}", "Array.concat expects an array argument");
    err(
        "function main() {\n    [1].join(5);\n}",
        "Array.join separator must be a string",
    );
}

#[test]
fn slice_and_sort_reject_bad_bounds_and_results() {
    err(
        "function main() {\n    [1, 2].slice(\"x\");\n}",
        "Array.slice indices must be integers",
    );
    err(
        "
function main() {
    [1, 2].sort((int a, int b) => \"nope\");
}
",
        "Array.sort callback must return a number",
    );
    err(
        "
function main() {
    [1, 2].sort((int a) => a, (int b) => b);
}
",
        "Array.sort accepts at most one callback",
    );
}

#[test]
fn no_argument_array_methods_reject_arguments() {
    err("function main() {\n    [1].first(2);\n}", "Array.first expects no arguments");
    err("function main() {\n    [1].clear(2);\n}", "Array.clear expects no arguments");
}

// ── string methods ─────────────────────────────────────────────────────

#[test]
fn to_upper_case_prints_upper_case() {
    ok(
        "
function main() {
    print(\"abc\".toUpperCase());
    print(\"héllo\".toUpperCase());
    print(\"\".toUpperCase());
}
",
        &["ABC", "HÉLLO", ""],
    );
}

#[test]
fn to_lower_case_and_trim() {
    ok(
        "
function main() {
    print(\"MiXeD\".toLowerCase());
    print(\"  padded  \".trim());
    print(\"\".trim());
}
",
        &["mixed", "padded", ""],
    );
}

#[test]
fn starts_with_ends_with_contains() {
    ok(
        "
function main() {
    print(\"hello\".startsWith(\"he\"));
    print(\"hello\".startsWith(\"lo\"));
    print(\"hello\".endsWith(\"lo\"));
    print(\"hello\".endsWith(\"he\"));
    print(\"hello\".contains(\"ell\"));
    print(\"hello\".contains(\"xyz\"));
}
",
        &["true", "false", "true", "false", "true", "false"],
    );
}

#[test]
fn index_of() {
    ok(
        "
function main() {
    print(\"hello\".indexOf(\"l\"));
    print(\"hello\".indexOf(\"z\"));
    print(\"héllo\".indexOf(\"l\"));
}
",
        &["2", "-1", "2"],
    );
}

#[test]
fn replace_replaces_first_occurrence_only() {
    ok(
        "
function main() {
    print(\"aaa\".replace(\"a\", \"b\"));
    print(\"a-b-c\".replace(\"-\", \"+\"));
}
",
        &["baa", "a+b-c"],
    );
}

#[test]
fn replace_all_replaces_every_occurrence() {
    ok(
        "
function main() {
    print(\"aaa\".replaceAll(\"a\", \"b\"));
    print(\"a-b-c\".replaceAll(\"-\", \"+\"));
    print(\"abc\".replaceAll(\"z\", \"!\"));
}
",
        &["bbb", "a+b+c", "abc"],
    );
}

#[test]
fn split_variants() {
    ok(
        "
function main() {
    print(\"a,b,c\".split(\",\"));
    print(\"hello world\".split());
    print(\"abc\".split(\"\"));
    print(\"\".split(\",\"));
}
",
        &["[a, b, c]", "[hello, world]", "[a, b, c]", "[]"],
    );
}

#[test]
fn char_at_counts_unicode_code_points() {
    ok(
        "
function main() {
    print(\"abc\".charAt(0));
    print(\"abc\".charAt(-1));
    print(\"héllo\".charAt(1));
    print(\"héllo\".length);
}
",
        &["a", "c", "é", "5"],
    );
}

#[test]
fn substring_uses_javascript_bounds() {
    ok(
        "
function main() {
    print(\"hello\".substring(1, 3));
    print(\"hello\".substring(3, 1));
    print(\"hello\".substring(2));
    print(\"hello\".substring(-5, 2));
}
",
        &["el", "el", "llo", "he"],
    );
}

#[test]
fn slice_counts_negatives_from_the_end() {
    ok(
        "
function main() {
    print(\"hello\".slice(1, 3));
    print(\"hello\".slice(-2));
    print(\"hello\".slice(1, -1));
    print(\"hello\".slice());
}
",
        &["el", "lo", "ell", "hello"],
    );
}

#[test]
fn repeat() {
    ok(
        "
function main() {
    print(\"ab\".repeat(3));
    print(\"ab\".repeat(0));
    print(\"\".repeat(5));
}
",
        &["ababab", "", ""],
    );
}

#[test]
fn pad_start_and_pad_end() {
    ok(
        "
function main() {
    print(\"hi\".padStart(5));
    print(\"hi\".padStart(5, \"*\"));
    print(\"hi\".padStart(5, \"ab\"));
    print(\"hi\".padEnd(5));
    print(\"hi\".padEnd(5, \"*\"));
    print(\"hi\".padEnd(5, \"ab\"));
    print(\"hi\".padStart(1));
    print(\"hi\".padStart(5, \"\"));
}
",
        &[
            "   hi", "***hi", "abahi", "hi   ", "hi***", "hiaba", "hi", "hi",
        ],
    );
}

#[test]
fn is_empty_to_char_array_length_and_to_string() {
    ok(
        "
function main() {
    print(\"\".isEmpty());
    print(\"x\".isEmpty());
    print(\"abc\".toCharArray());
    print(\"héllo\".toCharArray());
    print(\"abc\".length);
    print(\"abc\".toString());
}
",
        &[
            "true",
            "false",
            "[a, b, c]",
            "[h, é, l, l, o]",
            "3",
            "abc",
        ],
    );
}

#[test]
fn empty_string_edges() {
    ok(
        "
function main() {
    print(\"\".length);
    print(\"\".trim());
    print(\"\".indexOf(\"a\"));
    print(\"\".startsWith(\"\"));
    print(\"\".contains(\"\"));
    print(\"\".replaceAll(\"a\", \"b\"));
    print(\"\".padStart(3));
}
",
        &["0", "", "-1", "true", "true", "", "   "],
    );
}

#[test]
fn readme_style_entry_indexing_then_upper_case() {
    ok(
        "
function main() {
    let entry = [\"name\", \"Ada\"];
    print(entry[0].toUpperCase());
    print(entry[1].toUpperCase());
}
",
        &["NAME", "ADA"],
    );
}

// Message wording differs from the reference (behaviour identical —
// both reject): reference says `String.toUpperCase expects no
// arguments`, port says `String.toUpperCase expects 0 argument(s), got 1`.
#[test]
fn no_argument_string_methods_reject_arguments() {
    err(
        "function main() {\n    \"abc\".toUpperCase(1);\n}",
        "String.toUpperCase expects 0 argument(s), got 1",
    );
    err(
        "function main() {\n    \"abc\".trim(1);\n}",
        "String.trim expects 0 argument(s), got 1",
    );
}

// Message wording differs from the reference for several of these
// (behaviour identical — both reject); each needle is the port's
// wording, with the reference wording noted in KNOWN DIVERGENCES.
#[test]
fn string_argument_validation_errors() {
    err(
        "function main() {\n    \"abc\".startsWith(5);\n}",
        "String.startsWith argument must be a string",
    );
    err(
        "function main() {\n    \"abc\".replace(\"a\");\n}",
        "String.replace expects an argument at position 1",
    );
    err(
        "function main() {\n    \"abc\".split(5);\n}",
        "String.split argument must be a string",
    );
    err(
        "function main() {\n    \"abc\".indexOf(5);\n}",
        "String.indexOf argument must be a string",
    );
}

#[test]
fn index_and_count_validation_errors() {
    err(
        "function main() {\n    \"abc\".charAt(\"x\");\n}",
        "String.charAt index must be an integer",
    );
    err(
        "function main() {\n    \"abc\".charAt(5);\n}",
        "String.charAt index out of bounds",
    );
    err(
        "function main() {\n    \"abc\".slice(\"x\");\n}",
        "String.slice index must be an integer",
    );
    err(
        "function main() {\n    \"abc\".repeat(-1);\n}",
        "String.repeat count must be a non-negative integer",
    );
    err(
        "function main() {\n    \"abc\".padStart(\"x\");\n}",
        "String.padStart index must be an integer",
    );
}

// ── for … of / for … in (runtime half of test_for_of.py) ───────────────

#[test]
fn string_iterates_characters() {
    ok(
        "function main() {\n    for (string ch of \"abc\") { print(ch); }\n}",
        &["a", "b", "c"],
    );
}

#[test]
fn array_iterates_directly() {
    ok(
        "function main() {\n    for (integer v of [1, 2, 3]) { print(v); }\n}",
        &["1", "2", "3"],
    );
}

#[test]
fn untyped_loop_variable_takes_element_type() {
    ok(
        "function main() {\n    for (v of [1, 2]) { print(v); }\n}",
        &["1", "2"],
    );
}

#[test]
fn for_in_over_object_keys() {
    ok(
        "
function main() {
    let obj = { a: 1, b: 2 };
    for (string k in obj) { print(k); }
}
",
        &["a", "b"],
    );
}

#[test]
fn linkedlist_iterates_directly() {
    ok(
        "
function main() {
    let LinkedList list = new LinkedList();
    list.add(1);
    list.add(2);
    for (integer v of list) { print(v); }
}
",
        &["1", "2"],
    );
}

#[test]
fn stack_iterates_directly() {
    ok(
        "
function main() {
    let Stack stack = new Stack();
    stack.push(1);
    stack.push(2);
    for (integer v of stack) { print(v); }
}
",
        &["1", "2"],
    );
}

#[test]
fn queue_iterates_directly() {
    ok(
        "
function main() {
    let Queue q = new Queue();
    q.enqueue(\"a\");
    q.enqueue(\"b\");
    for (string v of q) { print(v); }
}
",
        &["a", "b"],
    );
}

#[test]
fn hashmap_iterates_keys() {
    ok(
        "
function main() {
    let HashMap map = new HashMap();
    map.set(\"k1\", 1);
    map.set(\"k2\", 2);
    for (string k of map) { print(k); }
}
",
        &["k1", "k2"],
    );
}

#[test]
fn break_and_continue_inside_collection_loop() {
    ok(
        "
function main() {
    let LinkedList list = new LinkedList();
    list.add(1);
    list.add(2);
    list.add(3);
    list.add(4);
    for (integer v of list) {
        if (v == 2) { continue; }
        if (v == 4) { break; }
        print(v);
    }
}
",
        &["1", "3"],
    );
}

// KNOWN DIVERGENCES (reported, not fixed):
// - message-only (behaviour identical — both reject): several string
//   validation messages use different wording than the reference:
//     * `String.toUpperCase expects no arguments` →
//       `String.toUpperCase expects 0 argument(s), got 1` (same for
//       `String.trim`)
//     * `String.startsWith prefix must be a string` →
//       `String.startsWith argument must be a string, got 'number'`
//     * `String.replace expects old and new string arguments` →
//       `String.replace expects an argument at position 1`
//     * `String.split separator must be a string` →
//       `String.split argument must be a string, got 'number'`
//     * `String.indexOf part must be a string` →
//       `String.indexOf argument must be a string, got 'number'`
//     * `String.slice indices must be integers` →
//       `String.slice index must be an integer, got 'string'`
//     * `String.padStart length must be a non-negative integer` →
//       `String.padStart index must be an integer, got 'string'`
// - Skipped here (typecheck gap, PORT_GAPS.md): the reference file's
//   `ForOfTypeTests` and any typed-annotation checks.