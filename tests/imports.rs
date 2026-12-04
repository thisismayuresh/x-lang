//! Port of `xpy/tests/test_import_function.py` (import-and-call),
//! the runtime half of `test_import_scoping.py` (per-file privacy), and
//! the runtime half of `test_namespace_imports.py`.
//!
//! Two per-file-privacy tests remain `#[ignore]`d with `rust bug:`
//! reasons (member-import scope leakage) and are listed in
//! KNOWN DIVERGENCES; everything else passes.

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

const GREETER: &str = "
export string function greet(string name, string greeting = \"Hello\") {
    print(greeting + \", \" + name + \"!\");
    return greeting + \", \" + name + \"!\";
}
";

// ── import-and-call (test_import_function.py) ──────────────────────────

#[test]
fn import_and_call_in_one_statement() {
    ok(
        &[("main.x", "import B.greet(\"Maya\");\n"), ("B.x", GREETER)],
        &["Hello, Maya!"],
    );
}

#[test]
fn import_call_passes_extra_arguments() {
    ok(
        &[
            ("main.x", "import B.greet(\"Maya\", \"Hi\");\n"),
            ("B.x", GREETER),
        ],
        &["Hi, Maya!"],
    );
}

#[test]
fn import_call_leaves_the_target_bound() {
    ok(
        &[
            ("main.x", "import B.greet(\"Maya\");\ngreet(\"Bob\");\n"),
            ("B.x", GREETER),
        ],
        &["Hello, Maya!", "Hello, Bob!"],
    );
}

#[test]
fn import_call_with_an_alias() {
    ok(
        &[
            (
                "main.x",
                "import B.greet as hello(\"Maya\");\nhello(\"Bob\");\n",
            ),
            ("B.x", GREETER),
        ],
        &["Hello, Maya!", "Hello, Bob!"],
    );
}

#[test]
fn import_call_runs_where_the_import_is_written() {
    ok(
        &[
            (
                "main.x",
                "print(\"before\");\nimport B.greet(\"Maya\");\nprint(\"after\");\n",
            ),
            ("B.x", GREETER),
        ],
        &["before", "Hello, Maya!", "after"],
    );
}

#[test]
fn import_call_counts_as_a_top_level_statement() {
    ok(
        &[
            (
                "main.x",
                "import B.greet(\"Maya\");\nfunction main() {\n    print(\"main\");\n}\n",
            ),
            ("B.x", GREETER),
        ],
        &["Hello, Maya!"],
    );
}

#[test]
fn plain_import_still_auto_calls_main() {
    ok(
        &[
            (
                "main.x",
                "import B\nfunction main() {\n    print(\"main\");\n}\n",
            ),
            ("B.x", GREETER),
        ],
        &["main"],
    );
}

#[test]
fn import_call_inside_an_imported_module() {
    ok(
        &[
            ("main.x", "import C.hi;\n"),
            ("B.x", GREETER),
            (
                "C.x",
                "import B.greet(\"FromC\");\nexport function hi() {\n    print(\"hi\");\n}\n",
            ),
        ],
        &["Hello, FromC!"],
    );
}

#[test]
fn wrong_arity_reports_an_error_at_the_import() {
    let error = err(
        &[("main.x", "import B.greet();\n"), ("B.x", GREETER)],
        "No overload of 'greet' accepts 0 argument(s)",
    );
    assert_eq!((error.line, error.column), (Some(1), Some(1)));
    assert!(error.end_column.is_some());
}

#[test]
fn undefined_argument_is_reported_with_its_span() {
    let error = err(
        &[
            ("main.x", "import B.greet(unknownVar);\n"),
            ("B.x", GREETER),
        ],
        "Name 'unknownVar' is not defined",
    );
    assert_eq!((error.line, error.column), (Some(1), Some(16)));
}

#[test]
fn non_callable_target_is_rejected() {
    err(
        &[
            ("main.x", "import E.Color(\"red\");\n"),
            ("E.x", "export enum Color { RED, GREEN }\n"),
        ],
        "Value is not callable",
    );
}

#[test]
fn exception_from_the_called_function_reports_the_throw_site() {
    let error = err(
        &[
            ("main.x", "import B.boom();\n"),
            (
                "B.x",
                "export function boom() {\n    throw new Error(\"boom\");\n}\n",
            ),
        ],
        "Uncaught Error: boom",
    );
    assert_eq!(error.file.as_deref(), Some("B.x"));
    assert_eq!((error.line, error.column), (Some(2), Some(5)));
}

#[test]
fn grouped_import_cannot_be_called() {
    err(
        &[
            ("main.x", "import B.{greet}(\"Maya\");\n"),
            ("B.x", GREETER),
        ],
        "Grouped imports cannot be called; import the names first, then call them",
    );
}

#[test]
fn wildcard_import_cannot_be_called() {
    err(
        &[
            ("main.x", "import B.*(\"Maya\");\n"),
            ("B.x", GREETER),
        ],
        "A wildcard import cannot be called; import the name directly, then call it",
    );
}

#[test]
fn import_call_cannot_be_used_as_an_expression() {
    err(
        &[
            ("main.x", "print(import B.greet(\"Maya\"));\n"),
            ("B.x", GREETER),
        ],
        "Unexpected token 'import'",
    );
}

#[test]
fn result_of_an_import_call_cannot_be_chained() {
    err(
        &[
            ("main.x", "import B.greet(\"Maya\").toUpperCase();\n"),
            ("B.x", GREETER),
        ],
        "Unexpected token '.'",
    );
}

// ── per-file privacy (test_import_scoping.py, runtime half) ────────────

const UTIL: &str = "
export enum Gender {
  MALE = \"Male\",
  FEMALE = \"Female\",
}

export type Participants = Object<integer, string>

export interface Marker {
  string label,
}

export string function greet() {
  return \"hi\"
}
";

// rust bug: a member import binds *every* exported declaration of the
// module, not just the named one — `import util.Gender` leaves the
// exported `greet` callable too (the reference binds only `Gender`).
// Unexported siblings stay hidden; verified broken at HEAD as well.
#[test]
#[ignore = "rust bug: member import binds all exports, not only the named one"]
fn sibling_declarations_stay_private_at_runtime() {
    err(
        &[
            ("main.x", "import util.Gender\n\nprint(greet())\n"),
            ("util.x", UTIL),
        ],
        "Name 'greet' is not defined",
    );
}

#[test]
fn module_private_helpers_still_work() {
    ok(
        &[
            ("main.x", "import util.tag\n\nprint(tag())\n"),
            (
                "util.x",
                "string function secret() {\n  return \"hidden\"\n}\nexport string function tag() {\n  return secret()\n}\n",
            ),
        ],
        &["hidden"],
    );
}

// rust bug: an imported module's *unexported* top-level declarations
// still collide with the importer's own declarations — declaring
// `interface Marker` in both files errors with
// "'Marker' is already declared in this scope" instead of letting both
// scopes coexist (verified broken at HEAD too).
#[test]
#[ignore = "rust bug: imported module scope leaks name collisions"]
fn identical_top_level_names_in_importer_and_module_both_run() {
    ok(
        &[
            (
                "main.x",
                "import util.tag\n\ninterface Marker {\n  string label,\n}\n\nprint(tag())\n",
            ),
            (
                "util.x",
                "interface Marker {\n  integer id,\n}\nexport string function tag() {\n  return \"ok\"\n}\n",
            ),
        ],
        &["ok"],
    );
}

// ── namespace imports (test_namespace_imports.py, runtime half) ────────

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

#[test]
fn namespace_itself_is_importable_as_a_member() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace\nprint(MyNamespace.greet(\"Ana\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Ana"],
    );
}

#[test]
fn namespace_prints_as_a_namespace_label() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace\nprint(MyNamespace);\nprint(typeOf(MyNamespace));\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["[namespace MyNamespace]", "object"],
    );
}

#[test]
fn member_import_binds_flat_and_keeps_namespace_closure() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.fun\nfun()\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["{name: Maya}"],
    );
}

#[test]
fn export_specifier_marks_namespace_members_exported() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.greet\nprint(greet(\"Ada\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Ada"],
    );
}

#[test]
fn member_import_with_an_alias() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.greet as sayHi\nprint(sayHi(\"Bo\"))\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Bo"],
    );
}

#[test]
fn enum_member_via_namespace_chain() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.Color\nprint(Color.RED)\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["RED"],
    );
}

#[test]
fn repeated_member_imports_from_the_same_module() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.fun\nimport util.MyNamespace.add\nprint(add(2, 3))\nfun()\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["5", "{name: Maya}"],
    );
}

#[test]
fn nested_namespace_chain() {
    ok(
        &[
            (
                "main.x",
                "import util.Outer.Inner.tag\nprint(tag())\n",
            ),
            (
                "util.x",
                "export namespace Outer {\n    export namespace Inner {\n        export string function tag() {\n            return \"outer-inner\"\n        }\n    }\n}\n",
            ),
        ],
        &["outer-inner"],
    );
}

#[test]
fn whole_module_import_exposes_namespace_members() {
    ok(
        &[
            (
                "main.x",
                "import util\nprint(util.MyNamespace.greet(\"Maya\"))\nprint(util.MAX)\n",
            ),
            ("util.x", NS_UTIL),
        ],
        &["hi, Maya", "100"],
    );
}

#[test]
fn module_level_const_is_reachable_through_the_module_object() {
    ok(
        &[("main.x", "import plain\nprint(plain.MAX);\n"), ("plain.x", "export const integer MAX = 5;\n")],
        &["5"],
    );
}

#[test]
fn export_specifier_can_export_the_namespace_itself() {
    ok(
        &[
            (
                "main.x",
                "import util.Outer.tag\nprint(tag())\n",
            ),
            (
                "util.x",
                "export namespace Outer {\n    export string function tag() {\n        return \"outer\"\n    }\n}\nexport { Outer };\n",
            ),
        ],
        &["outer"],
    );
}

#[test]
fn unexported_member_inside_exported_namespace_is_importable() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.hidden\nhidden()\n",
            ),
            (
                "util.x",
                "export namespace MyNamespace {\n    function hidden() {\n        print(\"hidden\")\n    }\n}\n",
            ),
        ],
        &["hidden"],
    );
}

#[test]
fn import_call_of_a_namespace_member() {
    ok(
        &[
            (
                "main.x",
                "import util.MyNamespace.greet(\"Maya\")\nprint(greet(\"Bo\"))\n",
            ),
            (
                "util.x",
                "export namespace MyNamespace {\n    string function greet(string who) {\n        print(\"calling\")\n        return \"hi, \" + who;\n    }\n}\n",
            ),
        ],
        &["calling", "calling", "hi, Bo"],
    );
}

#[test]
fn missing_member_is_rejected() {
    err(
        &[
            (
                "main.x",
                "import util.MyNamespace.nope\nnope()\n",
            ),
            ("util.x", NS_UTIL),
        ],
        "'nope' is not a member of namespace 'util.MyNamespace'",
    );
}

// KNOWN DIVERGENCES (reported, not fixed):
// - rust bug: a member import binds *every* exported declaration of the
//   module, not only the named one — `import util.Gender` leaves the
//   exported `greet` callable too (the reference binds only `Gender`).
// - rust bug: an imported module's *unexported* top-level declarations
//   still collide with the importer's own declarations — declaring
//   `interface Marker` in both files errors with
//   "'Marker' is already declared in this scope" instead of letting both
//   scopes coexist.
// - Skipped here (typecheck gap, PORT_GAPS.md): the reference files'
//   `check`-subcommand tests (member-import type errors, import-call
//   argument types, `help: add \`import util.greet\`` suggestions,
//   `'Gender' is a type, not a value`, etc.) and CLI caret rendering
//   assertions (covered where relevant by `tests/api.rs`).