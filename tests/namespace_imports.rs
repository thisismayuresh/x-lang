//! Port of the *not-yet-covered* tests from
//! `xpy/tests/test_namespace_imports.py` (33 tests).
//!
//! The runtime half of that file is already ported in `tests/imports.rs`
//! (member flat-binding, aliases, enum/namespace chains, whole-module
//! binding, missing-member / import-call errors — several `#[ignore]`d
//! there as `rust bug:`). This file covers only the remainder: wildcard
//! namespace imports, the remaining namespace-chain error paths, flatten
//! collisions, class inheritance through namespace imports, and the
//! repository `examples/namespace_demo` golden.
//!
//! Of the 21 tests not covered by imports.rs: 2 are typecheck-only and
//! skipped (PORT_GAPS.md); the other 19 all pass.

use x_lang::api::{self, run_files};

fn run(files: &[(&str, &str)]) -> api::RunResult {
    let owned: Vec<(String, String)> = files
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    run_files(&owned, Some("main.x"))
}

fn ok(files: &[(&str, &str)], expected: &[&str]) {
    let result = run(files);
    assert!(
        result.ok,
        "files: {files:?}\nerrors: {:?}",
        result.errors
    );
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "files: {files:?}\noutput: {:?}",
        result.output
    );
}

fn err(files: &[(&str, &str)], needle: &str) -> api::ErrorItem {
    let result = run(files);
    assert!(
        !result.ok,
        "files: {files:?}\nexpected failure, got ok: {:?}",
        result.output
    );
    let messages: Vec<String> = result
        .errors
        .iter()
        .map(|error| error.message.clone())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(needle)),
        "files: {files:?}\nexpected `{needle}` in {messages:?}"
    );
    result.errors[0].clone()
}

const NS_UTIL: &str = "
export namespace MyNamespace {

function fun() {
    print(obj)
}

let object<string, any> obj = {
    \"name\": \"Maya\"
}

string function greet(string who) {
    return \"hi, \" + who;
}

integer function add(integer a, integer b) {
    return a + b;
}

export enum Color {
    RED = \"red\",
    GREEN = \"green\",
}

}

export const integer MAX = 100;
";

const NESTED_UTIL: &str = "
export namespace Outer {
    export namespace Inner {
        export string function tag() {
            return \"outer-inner\"
        }
    }
}
";

const SHAPE_MODULE: &str = "
export namespace Shapes {
    export interface Shape {
        integer area();
    }
    export class Square implements Shape {
        integer side = 0;
        Square(integer side) {
            this.side = side;
        }
        integer area() {
            return this.side * this.side;
        }
    }
}
";

// ── NamespaceMemberImportTests (remainder) ─────────────────────────────

#[test]
fn flatten_collision_is_reported_across_namespaces() {
    err(
        &[
            (
                "main.x",
                "import util.MyNamespace.greet\nimport other.Other.greet\nprint(greet(\"X\"))\n",
            ),
            ("util.x", NS_UTIL),
            (
                "other.x",
                "export namespace Other {\n    export string function greet(string who) {\n        return \"other, \" + who;\n    }\n}\n",
            ),
        ],
        "'greet' is already declared",
    );
}

// ── NamespaceMemberImportErrorTests (remainder) ────────────────────────

#[test]
fn nested_unexported_namespace_inside_exported_one() {
    ok(
        &[
            (
                "main.x",
                "import util.Outer.Inner.tag\nprint(tag())\n",
            ),
            (
                "util.x",
                "export namespace Outer {\n    namespace Inner {\n        function tag() {\n            return \"outer-inner\"\n        }\n    }\n}\n",
            ),
        ],
        &["outer-inner"],
    );
}

#[test]
fn unexported_namespace_in_the_chain_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.Secret.peek\nprint(peek())\n",
            ),
            (
                "util.x",
                "namespace Secret {\n    export string function peek() {\n        return \"secret\"\n    }\n}\n",
            ),
        ],
        "'Secret' is not exported by module 'util'",
    );
}

#[test]
fn chain_part_that_is_not_a_namespace_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.MAX.thing\nthing()\n",
            ),
            ("util.x", NS_UTIL),
        ],
        "'MAX' does not name a namespace in module 'util'",
    );
}

// ── NamespaceWildcardImportTests ───────────────────────────────────────

#[test]
fn wildcard_binds_all_exported_members() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nprint(greet(\"Ada\"))\nprint(add(2, 3))\nfun()\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Ada", "5", "{name: Maya}"],
    );
}

#[test]
fn wildcard_binds_unexported_members_too() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nhidden()\n",
            ),
            (
                "util.x",
                "export namespace MyNamespace {\n    export string function greet(string who) {\n        return \"hi, \" + who;\n    }\n    function hidden() {\n        print(\"hidden\")\n    }\n}\n",
            ),
        ],
        &["hidden"],
    );
}

#[test]
fn wildcard_then_namespace_qualified_call() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nprint(MyNamespace.greet(\"Ada\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Ada"],
    );
}

#[test]
fn wildcard_with_an_alias() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.* as N\nprint(N.greet(\"Bo\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Bo"],
    );
}

#[test]
fn wildcard_over_a_nested_namespace_chain() {
    ok(
        &[
            (
                "main.x",
                "import util.Outer.Inner.*\nprint(tag())\n",
            ),
            ("util.x", NESTED_UTIL),
        ],
        &["outer-inner"],
    );
}

#[test]
fn wildcard_and_member_import_of_the_same_module() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nimport util.MyNamespace.greet as sayHi\nprint(greet(\"Ada\"))\nprint(sayHi(\"Bo\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Ada", "hi, Bo"],
    );
}

#[test]
fn wildcard_of_a_namespace_without_member_exports() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nprint(greet(\"X\"))\n",
            ),
            (
                "util.x",
                "export namespace MyNamespace {\n    string function greet(string who) {\n        return \"hi, \" + who;\n    }\n}\n",
            ),
        ],
        &["hi, X"],
    );
}

#[test]
fn wildcard_of_an_empty_namespace_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.MyNamespace.*\nprint(MyNamespace)\n",
            ),
            (
                "util.x",
                "export namespace MyNamespace {\n}\n",
            ),
        ],
        "Namespace 'util.MyNamespace' declares no members",
    );
}

#[test]
fn wildcard_chain_part_that_is_not_a_namespace_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.MAX.*\nprint(MAX)\n",
            ),
            ("util.x", NS_UTIL),
        ],
        "'MAX' does not name a namespace in module 'util'",
    );
}

#[test]
fn wildcard_over_an_unexported_namespace_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.Secret.*\nprint(peek())\n",
            ),
            (
                "util.x",
                "namespace Secret {\n    export string function peek() {\n        return \"secret\"\n    }\n}\n",
            ),
        ],
        "'Secret' is not exported by module 'util'",
    );
}

// ── NamespaceClassInheritanceTests ─────────────────────────────────────

#[test]
fn extends_class_imported_through_namespace_chain() {
    ok(
        &[
            (
                "main.x",
                "import util.Shapes.Square\nclass MySquare extends Square {\n    MySquare(integer side) {\n        super(side);\n    }\n}\nprint(MySquare(5).area())\n",
            ),
            ("util.x", SHAPE_MODULE),
        ],
        &["25"],
    );
}

#[test]
fn implements_interface_imported_through_namespace_chain() {
    ok(
        &[
            (
                "main.x",
                "import util.Shapes.Shape\nclass MySquare implements Shape {\n    integer side = 0;\n    MySquare(integer side) {\n        this.side = side;\n    }\n    integer area() {\n        return this.side * this.side;\n    }\n}\nprint(MySquare(4).area())\n",
            ),
            ("util.x", SHAPE_MODULE),
        ],
        &["16"],
    );
}

#[test]
fn implements_interface_via_namespace_wildcard() {
    ok(
        &[
            (
                "main.x",
                "import util.Shapes.*\nclass MySquare implements Shape {\n    integer side = 0;\n    MySquare(integer side) {\n        this.side = side;\n    }\n    integer area() {\n        return this.side * this.side;\n    }\n}\nprint(MySquare(4).area())\n",
            ),
            ("util.x", SHAPE_MODULE),
        ],
        &["16"],
    );
}

#[test]
fn extends_through_dotted_namespace_path() {
    ok(
        &[
            (
                "main.x",
                "import util.Shapes\nclass MySquare extends Shapes.Square {\n    MySquare(integer side) {\n        super(side);\n    }\n}\nprint(MySquare(6).area())\n",
            ),
            ("util.x", SHAPE_MODULE),
        ],
        &["36"],
    );
}

// skipped: typecheck not ported (PORT_GAPS)
// NamespaceClassInheritanceTests::test_implements_dotted_interface_name_is_accepted
// — `x check` asserting "types are valid"; no Rust typecheck stage.

// skipped: typecheck not ported (PORT_GAPS)
// NamespaceMemberImportCheckTests::test_check_accepts_namespace_member_imports
// — `x check` asserting "syntax is valid" + "types are valid"; no Rust
// typecheck stage (the runtime half is covered by imports.rs).

// ── NamespaceImportExampleTests ────────────────────────────────────────

#[test]
fn repository_example_namespace_demo() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("namespace_demo");
    let read = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    };
    let files = [
        ("main.x".to_string(), read("main.x")),
        ("util.x".to_string(), read("util.x")),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(
        result.ok,
        "examples/namespace_demo\nerrors: {:?}",
        result.errors
    );
    for want in ["hi, Ada", "5", "hi, Bo", "42", "100"] {
        assert!(
            result.output.iter().any(|line| line == want),
            "examples/namespace_demo\nexpected line `{want}` in {:?}",
            result.output
        );
    }
}

// KNOWN DIVERGENCES (reported, not fixed): none left in this file — the
// former namespace wildcard / chain-diagnostic / flatten-collision /
// extends-through-member-import / example gaps all pass now.
// - Not re-tested here (covered in tests/imports.rs): member
//   flat-binding, member aliases, whole-module binding, missing-member
//   diagnosis, and namespace-chain import-calls.
// - Skipped (typecheck gap, PORT_GAPS.md): the two `x check` tests
//   noted above (asserting "syntax is valid" / "types are valid").
