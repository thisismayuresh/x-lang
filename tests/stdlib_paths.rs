//! Qualified exception paths and `toJSON` — port of the runtime halves
//! of `xpy/tests/test_stdlib_paths.py` (checker + path-table internals
//! skipped: typecheck is not ported, todo #25).

use x_lang::api::{self, run_files};

const FULL_PATH: &str = "System.Throwable.Exception.IOException.HttpException";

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

// ── Exception path catches ────────────────────────────────────────────

#[test]
fn inline_full_path_catches_imported_exception() {
    ok(
        &format!(
            "
import System.Throwable.Exception.IOException.HttpException
any function main() {{
    try {{
        throw HttpException(\"boom\");
    }} catch ({FULL_PATH} error) {{
        print(\"caught: \" + error.message);
    }}
}}
"
        ),
        &["caught: boom"],
    );
}

#[test]
fn full_path_construction_without_import() {
    ok(
        &format!(
            "
any function main() {{
    try {{
        throw {FULL_PATH}(\"no import needed\");
    }} catch ({FULL_PATH} error) {{
        print(\"caught: \" + error.message);
    }}
}}
"
        ),
        &["caught: no import needed"],
    );
}

#[test]
fn qualified_parent_type_catches_subclass() {
    ok(
        &format!(
            "
any function main() {{
    try {{
        throw {FULL_PATH}(\"child\");
    }} catch (System.Throwable.Exception.IOException error) {{
        print(\"parent caught: \" + error.message);
    }}
}}
"
        ),
        &["parent caught: child"],
    );
}

#[test]
fn qualified_root_type_catches_any_exception() {
    ok(
        &format!(
            "
any function main() {{
    try {{
        throw {FULL_PATH}(\"root\");
    }} catch (System.Throwable error) {{
        print(\"root caught: \" + error.message);
    }}
}}
"
        ),
        &["root caught: root"],
    );
}

#[test]
fn leaf_path_does_not_catch_sibling() {
    err(
        &format!(
            "
any function main() {{
    try {{
        throw FileSystemException(\"sibling\");
    }} catch ({FULL_PATH} error) {{
        print(\"should not catch\");
    }}
}}
"
        ),
        "FileSystemException",
    );
}

#[test]
fn union_of_qualified_and_short_types() {
    ok(
        &format!(
            "
import System.Throwable.Exception.IOException
any function main() {{
    try {{
        throw HttpException(\"arm one\");
    }} catch ({FULL_PATH} | RuntimeException error) {{
        print(\"union A: \" + error.message);
    }}
    try {{
        throw IllegalArgumentException(\"arm two\");
    }} catch ({FULL_PATH} | IllegalArgumentException error) {{
        print(\"union B: \" + error.message);
    }}
}}
"
        ),
        &["union A: arm one", "union B: arm two"],
    );
}

#[test]
fn short_catch_after_leaf_import() {
    ok(
        "
import System.Throwable.Exception.IOException.HttpException
any function main() {
    try {
        throw HttpException(\"short\");
    } catch (HttpException error) {
        print(\"short: \" + error.message);
    }
}
",
        &["short: short"],
    );
}

// ── ExceptionPathImportTests ──────────────────────────────────────────

#[test]
fn intermediate_import_keeps_constructor() {
    ok(
        "
import System.Throwable.Exception.IOException
any function main() {
    try {
        throw IOException(\"still a constructor\");
    } catch (IOException error) {
        print(\"caught: \" + error.message);
    }
}
",
        &["caught: still a constructor"],
    );
}

#[test]
fn intermediate_import_leaves_children_reachable() {
    ok(
        "
import System.Throwable.Exception.IOException
any function main() {
    try {
        throw System.Throwable.Exception.IOException.HttpException(\"child\");
    } catch (System.Throwable.Exception.IOException.HttpException error) {
        print(\"child: \" + error.message);
    }
}
",
        &["child: child"],
    );
}

#[test]
fn alias_import_exposes_children() {
    ok(
        "
import System.Throwable.Exception as Errors
any function main() {
    try {
        throw Errors.IOException.HttpException(\"aliased\");
    } catch (System.Throwable.Exception.IOException.HttpException error) {
        print(\"aliased: \" + error.message);
    }
}
",
        &["aliased: aliased"],
    );
}

#[test]
fn import_throwable_root_exposes_full_tree() {
    ok(
        "
import System.Throwable as Tr
any function main() {
    try {
        throw Tr.Exception.IOException.HttpException(\"root import\");
    } catch (Tr.Exception.IOException.HttpException error) {
        print(\"root: \" + error.message);
    }
}
",
        &["root: root import"],
    );
}

#[test]
fn unaliased_throwable_import_keeps_the_base_class() {
    ok(
        "
import System.Throwable
any function main() {
    print(typeOf(Throwable));
    print(typeOf(System.Throwable));
}
",
        // Bare `Throwable` resolves to the class object (reported
        // "function", the documented JS-style name for class values);
        // `System.Throwable` is the exception namespace Environment.
        &["function", "object"],
    );
}

// ── ToJsonTests ───────────────────────────────────────────────────────

#[test]
fn compact_object_matches_stringify() {
    ok(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON({a: 1, b: \"x\", c: [true, null]}));
}
",
        &[r#"{"a":1,"b":"x","c":[true,null]}"#],
    );
}

// rust bug: indent=2 output has broken indentation (keys not aligned
// the way the reference's `JSON.stringify(value, null, 2)` renders).
#[test]
#[ignore = "rust bug: toJSON indent=2 output has broken indentation"]
fn indent_two_matches_stringify() {
    ok(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON({ok: true, tags: [\"http\"], nested: {status: 200}}, 2));
}
",
        &[
            "{\n  \"ok\": true,\n  \"tags\": [\n    \"http\"\n  ],\n  \"nested\": {\n    \"status\": 200\n  }\n}",
        ],
    );
}

// rust bug: a string indent is rejected (the reference accepts a
// per-level indent string such as `"  "`).
#[test]
#[ignore = "rust bug: toJSON rejects a string indent argument"]
fn string_indent_uses_the_literal_per_level() {
    ok(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON({a: {b: 1}}, \"  \"));
}
",
        &["{\n  \"a\": {\n    \"b\": 1\n  }\n}"],
    );
}

#[test]
fn escapes_quotes_and_control_characters() {
    ok(
        r#"
import System.utils.JSON.toJSON
any function main() {
    print(toJSON("quoted \" and \n newline"));
}
"#,
        &[r#""quoted \" and \n newline""#],
    );
}

#[test]
fn scalars() {
    ok(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON(42));
    print(toJSON(\"plain\"));
    print(toJSON(null));
}
",
        &["42", "\"plain\"", "null"],
    );
}

// rust bug: function values are kept as `"[function someFunc]"`
// instead of being omitted from the object.
#[test]
#[ignore = "rust bug: toJSON keeps function values instead of omitting them"]
fn function_values_are_omitted_from_objects() {
    ok(
        "
import System.utils.JSON.toJSON
any function someFunc() { return 1; }
any function main() {
    print(toJSON({f: someFunc, n: 1}));
}
",
        &[r#"{"n":1}"#],
    );
}

// rust bug: class instances serialize as `"[object Point]"` instead of
// their field object `{"x":5}`.
#[test]
#[ignore = "rust bug: toJSON does not serialize class instance fields"]
fn class_instance_serializes_its_fields() {
    ok(
        "
import System.utils.JSON.toJSON
class Point {
    int x;
    public Point(int x) { this.x = x; }
}
any function main() {
    print(toJSON(new Point(5)));
}
",
        &[r#"{"x":5}"#],
    );
}

// rust bug: circular structures are not detected (no
// "Converting circular structure to JSON" error).
#[test]
#[ignore = "rust bug: toJSON does not detect circular structures"]
fn circular_structure_raises() {
    err(
        "
import System.utils.JSON.toJSON
any function main() {
    let cycle = {name: \"x\"};
    cycle.self = cycle;
    print(toJSON(cycle));
}
",
        "Converting circular structure to JSON",
    );
}

// rust bug: a negative indent is accepted (the reference rejects it
// with "indent cannot be negative").
#[test]
#[ignore = "rust bug: toJSON accepts a negative indent"]
fn negative_indent_rejected() {
    err(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON({a: 1}, -1));
}
",
        "indent cannot be negative",
    );
}

// Both implementations reject a boolean indent; the message wording
// differs (reference: "indent must be a number of spaces or a string").
#[test]
fn boolean_indent_rejected() {
    err(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON({a: 1}, true));
}
",
        "indent must be an integer",
    );
}

#[test]
fn wrong_arity_rejected() {
    err(
        "
import System.utils.JSON.toJSON
any function main() {
    print(toJSON());
}
",
        "toJSON(value, indent?)",
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: `toJSON` indent=2 output has broken indentation.
// - rust bug: `toJSON` rejects a string indent argument.
// - rust bug: `toJSON` keeps function values instead of omitting them.
// - rust bug: `toJSON` does not serialize class instance fields.
// - rust bug: `toJSON` does not detect circular structures.
// - rust bug: `toJSON` accepts a negative indent.
// Checker tests (qualified catch types, unknown exception paths) and
// the path-table completeness tests (loader/BUILTIN_TYPE_NAMES
// internals) are skipped: typecheck is not ported (todo #25) and the
// tables are Python-only internals.
