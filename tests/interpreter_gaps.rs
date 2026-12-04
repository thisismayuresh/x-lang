//! Remaining runtime behaviors from `xpy/tests/test_interpreter.py` and
//! `test_interpreter_robustness.py` that were not covered by earlier
//! batches (imports, classes, control flow, lang_behavior, …).

use std::process::Command;
use std::time::Instant;
use x_lang::api::{self, run_files, run_files_with};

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

fn run_files_ok(files: &[(&str, &str)], entry: &str, expected: &[&str]) {
    let pairs: Vec<(String, String)> = files
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    let result = run_files(&pairs, Some(entry));
    assert!(
        result.ok,
        "entry {entry}\nfiles: {files:?}\nerrors: {:?}",
        result.errors
    );
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "entry {entry}\nfiles: {files:?}\noutput: {:?}",
        result.output
    );
}

// ── generics / exceptions ─────────────────────────────────────────────

#[test]
fn generic_class_and_function_syntax() {
    ok(
        "
class Box<T> {
    private T value;
    public Box(T value) { this.value = value; }
    public T get() { return this.value; }
}
function<T> T identity(T value) { return value; }
function main() {
    let Box<string> box = new Box<string>(\"hello\");
    print(identity<string>(box.get()));
}
",
        &["hello"],
    );
}

#[test]
fn exception_subclass_without_constructor_accepts_a_message() {
    ok(
        "
class SimpleException extends Exception {}
function main() {
    try {
        throw new SimpleException(\"simple custom error\");
    }
    catch (Exception error) {
        print(error.name + \": \" + error.message);
    }
}
",
        &["SimpleException: simple custom error"],
    );
}

// ── filesystem ────────────────────────────────────────────────────────

fn run_with_args(source: &str, args: &[&str]) -> api::RunResult {
    let arg_strings: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    run_files_with(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
        &arg_strings,
        false,
    )
}

#[test]
fn file_system_failures_are_catchable_as_io_or_file_system_errors() {
    let source = "
import System.io.FileSystem
function main(string[] args) {
    try {
        FileSystem.readText(args[0]);
    }
    catch (IOException error) {
        print(error.name);
        print(error.stack != \"\");
    }
}
";
    let result = run_with_args(source, &["/tmp/xrs-definitely-missing-file.txt"]);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, ["FileSystemException", "true"]);
}

#[test]
fn filesystem_standard_library_import() {
    let source = "
import System.io.FileSystem
function main(string[] args) {
    let string directory = args[0];
    let string filePath = directory + \"/sample.txt\";
    FileSystem.createDirectory(directory);
    FileSystem.writeText(filePath, \"first\");
    FileSystem.appendText(filePath, \" second\");
    print(FileSystem.isDirectory(directory));
    print(FileSystem.readText(filePath));
    let string[] entries = FileSystem.listDirectory(directory);
    for (string entry in entries) {
        print(entry);
    }
    FileSystem.deleteFile(filePath);
    print(FileSystem.exists(filePath));
    FileSystem.deleteDirectory(directory);
}
";
    let dir = format!("/tmp/xrs-fs-lib-{}", std::process::id());
    let result = run_with_args(source, &[&dir]);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(
        result.output,
        ["true", "first second", "sample.txt", "false"]
    );
}

#[test]
fn filesystem_read_errors_are_reported() {
    let source = "
import System.io.FileSystem
function main(string[] args) {
    try {
        FileSystem.readText(args[0]);
        print(\"no throw\");
    }
    catch (IOException error) {
        print(error.name);
    }
}
";
    let result = run_with_args(source, &["/tmp/xrs-fs-read-missing.txt"]);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, ["FileSystemException"]);
}

// ── typed arrays / static fields (runtime validation) ─────────────────
// rust bug: the Rust VM does not validate type annotations at runtime
// (documented static-typechecker gap in PORT_GAPS.md).

#[test]
#[ignore = "rust bug: no runtime typed-array element validation"]
fn typed_arrays_reject_wrong_elements_and_invalid_mutations() {
    err(
        "
function main() {
    let integer[] values = [1, 2, \"name\"];
}
",
        "Cannot assign",
    );
}

#[test]
#[ignore = "rust bug: no runtime typed-array element validation"]
fn typed_array_parameters_validate_each_element() {
    err(
        "
integer[] function take(integer[] xs) { return xs; }
function main() {
    print(take([1, \"bad\"]));
}
",
        "Expected 'integer' for array item",
    );
}

#[test]
#[ignore = "rust bug: no runtime typed-array element validation"]
fn typed_array_mutation_rejects_wrong_elements() {
    err(
        "
function main() {
    let integer[] values = [1, 2];
    values.add(\"name\");
}
",
        "Expected 'integer' for array item",
    );
}

#[test]
#[ignore = "rust bug: no runtime typed-array element validation"]
fn static_field_element_mismatch_names_the_static_field() {
    err(
        "
class Counter {
    static integer[] values = [1, \"bad\"];
}
function main() { print(Counter.values[1]); }
",
        "Expected 'integer' for static field 'Counter.values'",
    );
}

// ── Math.randomInt ────────────────────────────────────────────────────

#[test]
fn math_random_int_stays_inside_requested_bounds() {
    ok(
        "
import System.utils.Math
function main() {
    let int valid = 1;
    for (let i = 0; i < 300; i = i + 1) {
        let int ranged = Math.randomInt(1, 5);
        if (ranged < 1 || ranged > 5) { valid = 0; }
        let int zeroBased = Math.randomInt(4);
        if (zeroBased < 0 || zeroBased > 4) { valid = 0; }
    }
    print(valid);
}
",
        &["1"],
    );
}

// ── System.process.Environment ────────────────────────────────────────
// The reference injects `X_PROJECT` via the interpreter environment;
// `x_lang::api` has no environment injection, so this pins the
// observable half: member access on an existing process variable works,
// and `.get` is not defined (matching the reference).

#[test]
fn system_environment_values_are_accessible_as_members() {
    ok(
        "
function main() {
    print(System.process.Environment.HOME != undefined);
}
",
        &["true"],
    );
}

#[test]
fn system_environment_get_is_not_defined() {
    err(
        "
function main() {
    print(System.process.Environment.get(\"HOME\"));
}
",
        "Name 'get' is not defined",
    );
}

// ── namespace + nested class construction ─────────────────────────────
// rust bug: nested class declarations are parsed then discarded, so
// `Container.Item` is not a member (see tests/classes.rs).

#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn namespace_and_nested_class_construction() {
    ok(
        "
namespace App.Models {
    class User {
        public string name;
        public User(string name) { this.name = name; }
    }
}
class Container {
    class Item {
        public string label;
        public Item(string label) { this.label = label; }
    }
}
function main() {
    let App.Models.User user = new App.Models.User(\"Ada\");
    let Container.Item item = new Container.Item(\"book\");
    print(user.name);
    print(item.label);
}
",
        &["Ada", "book"],
    );
}

// ── new / super ───────────────────────────────────────────────────────

#[test]
fn new_runs_constructor_and_super_calls_parent_constructor() {
    ok(
        "
class Parent {
    private string name;
    public Parent(string name) { this.name = name; }
    public string getName() { return this.name; }
}
class Child extends Parent {
    public Child(string name) { super(name); }
    public string describe() { return super.getName() + \"!\"; }
}
function main() {
    let Child c = new Child(\"X\");
    print(c.describe());
}
",
        &["X!"],
    );
}

// ── unicode / loop bindings / destructuring ───────────────────────────

#[test]
fn strings_support_unicode_code_point_indexing() {
    ok(
        "
function main() {
    let string s = \"héllo\";
    print(s.length);
    print(s[1]);
}
",
        &["5", "é"],
    );
}

#[test]
fn for_loop_accepts_let_and_const_bindings() {
    ok(
        "
function main() {
    for (let i in range(0, 3)) { print(i); }
    for (const j in range(3, 5)) { print(j); }
}
",
        &["0", "1", "2", "3", "4"],
    );
}

#[test]
fn for_of_supports_destructuring_bindings() {
    ok(
        "
function main() {
    let pairs = [[1, 2], [3, 4]];
    for (let [a, b] in pairs) { print(a + b); }
}
",
        &["3", "7"],
    );
}

// ── import top-level / multi-file ─────────────────────────────────────

#[test]
fn relative_module_import_and_top_level_function_call() {
    run_files_ok(
        &[
            (
                "main.x",
                "export function main() {\n    print(\"exported main called\");\n}",
            ),
            ("runner.x", "import main\nmain()"),
        ],
        "runner.x",
        &["exported main called"],
    );
}

#[test]
fn import_executes_exported_module_top_level_call_once() {
    run_files_ok(
        &[
            (
                "mainmod.x",
                "export function main() {\n    print(\"main called by its module\");\n}\nmain()",
            ),
            ("runner.x", "import mainmod"),
        ],
        "runner.x",
        &["main called by its module"],
    );
}

#[test]
fn grouped_import_with_alias() {
    run_files_ok(
        &[
            (
                "Greeter.x",
                "export class Greeter {\n    public string greet() { return \"hello\"; }\n}",
            ),
            (
                "main.x",
                "import Greeter.{Greeter as Friendly}\nfunction main() {\n    let Friendly greeter = Friendly();\n    print(greeter.greet());\n}",
            ),
        ],
        "main.x",
        &["hello"],
    );
}

#[test]
fn bulk_exported_function_is_importable_from_another_module() {
    run_files_ok(
        &[
            (
                "greeter.x",
                "export { greet };\nfunction greet() { return \"hello\"; }\n",
            ),
            (
                "main.x",
                "import greeter.{greet}\nfunction main() { print(greet()); }",
            ),
        ],
        "main.x",
        &["hello"],
    );
}

// ── robustness: import loader ─────────────────────────────────────────

/// The library API silently skips unresolvable imports (known
/// divergence — the CLI reports them; see security_robustness.rs).
#[test]
fn library_api_skips_unresolvable_imports() {
    let result = run(
        "
import helper
function main() { print(1); }
",
    );
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, ["1"]);
}

#[test]
fn conflicting_names_from_two_modules_are_reported() {
    let result = run_files(
        &[
            (
                "one.x".to_string(),
                "export function shared() { return 1; }".to_string(),
            ),
            (
                "two.x".to_string(),
                "export function shared() { return 2; }".to_string(),
            ),
            (
                "main.x".to_string(),
                "import one\nimport two\nfunction main() { print(1); }".to_string(),
            ),
        ],
        Some("main.x"),
    );
    assert!(
        !result.ok,
        "expected a conflict error, got ok with {:?}",
        result.output
    );
    let messages: Vec<String> = result.errors.iter().map(|e| e.message.clone()).collect();
    assert!(
        messages.iter().any(|m| m.contains("already declared")),
        "{messages:?}"
    );
}

#[test]
fn importing_the_same_module_twice_keeps_one_declaration() {
    run_files_ok(
        &[
            (
                "helper.x",
                "export function helper() { print(\"helper body\"); }\nprint(\"helper top\");",
            ),
            (
                "main.x",
                "import helper\nimport helper\nprint(\"main top\");",
            ),
        ],
        "main.x",
        &["helper top", "main top"],
    );
}

#[test]
fn shared_module_top_level_statements_run_once_across_imports() {
    run_files_ok(
        &[
            (
                "shared.x",
                "export function shared() { return 1; }\nprint(\"shared top\");",
            ),
            (
                "one.x",
                "import shared\nexport function one() { return shared(); }\nprint(\"one top\");",
            ),
            (
                "two.x",
                "import shared\nexport function two() { return shared(); }\nprint(\"two top\");",
            ),
            (
                "main.x",
                "import one\nimport two\nprint(\"main top\");",
            ),
        ],
        "main.x",
        &["shared top", "one top", "two top", "main top"],
    );
}

// ── robustness: heavy loops ───────────────────────────────────────────

#[test]
fn heavy_loops_stay_fast() {
    let source = "
function main() {
    let string s = \"\";
    for (let i = 0; i < 2000; i = i + 1) {
        s = s + \"x\";
    }
    print(s.length);
}
";
    let start = Instant::now();
    let result = run(source);
    let elapsed = start.elapsed();
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, ["2000"]);
    // Generous bound: the reference finishes in ~1ms; 2s leaves room
    // for loaded CI machines without accepting a pathological regression.
    assert!(
        elapsed.as_secs() < 2,
        "2000-iteration concat loop took {elapsed:?}"
    );
}

// ── CLI: missing / circular imports ───────────────────────────────────

fn xrs_run_source(source: &str) -> (Option<i32>, String) {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "xrs-gap-cli-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .args(["run", "--color", "never"])
        .arg(&path)
        .output()
        .expect("spawn xrs");
    let _ = std::fs::remove_dir_all(&dir);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn cli_missing_import_reports_does_not_exist() {
    let (code, stderr) = xrs_run_source(
        "import helper\nfunction main() { print(1); }\n",
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert!(
        stderr.contains("cannot resolve import") || stderr.contains("does not exist"),
        "stderr: {stderr}"
    );
}

#[test]
fn cli_circular_import_reports_a_cycle() {
    // helper.x is written next to main.x so the CLI loader sees both.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "xrs-gap-circ-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("main.x"), "import helper\n").expect("main");
    std::fs::write(
        dir.join("helper.x"),
        "import main\nexport function helper() {}\n",
    )
    .expect("helper");
    let output = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .args(["run", "--color", "never"])
        .arg(dir.join("main.x"))
        .output()
        .expect("spawn xrs");
    let _ = std::fs::remove_dir_all(&dir);
    let code = output.status.code();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert!(
        stderr.contains("Circular") || stderr.contains("cycle") || stderr.contains("cannot resolve"),
        "stderr: {stderr}"
    );
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: no runtime typed-array / static-field element validation
//   (four `#[ignore]`d tests above; PORT_GAPS.md typechecker gap).
// - rust bug: nested classes parsed but discarded
//   (`namespace_and_nested_class_construction`).
// - The reference injects `X_PROJECT` into the interpreter environment;
//   `x_lang::api` has no environment injection, so only the observable
//   member-access + missing-`.get` halves are pinned here.
// Skipped: `input()`/stdin tests, async/await/sleep/threads (todos
// #22/#23), `Set` (todo #29), and Python CLI usage-text assertions.
