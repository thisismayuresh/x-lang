//! `[features] strict_typing` enforcement — probe-then-pin port of the
//! reference's `_check_strict_typing` walk.
//!
//! Every expectation below was produced by running the corresponding
//! program through the Python reference at `/tmp/opencode/xpy`
//! (`python3 -m xlang --config … run file.x`, plus a direct
//! `TypeChecker._check_strict_typing` dump that yields the structured
//! message / line / column / end-line / end-column / helps tuples) and
//! pinning exactly what it reported. The CLI cases assert the rendered
//! rustc-style block and the reference's `x: found N type error(s)`
//! footer with exit code 1.
//!
//! Known, deliberate gaps (documented in `PORT_GAPS.md)`:
//!   * nested `class` members are parsed and discarded by the Rust
//!     parser, so the reference's diagnostics for a nested class's
//!     untyped constructor/method never appear here;
//!   * the reference's `FunctionExpression` statement arm is dead code —
//!     its parser always wraps a bare arrow in `ExpressionStatement` —
//!     so neither side reports `in arrow function`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use x_lang::api::{self, FilePair};
use x_lang::config::{self, Config};

// ── helpers ───────────────────────────────────────────────────────────

fn single(name: &str, source: &str) -> Vec<FilePair> {
    vec![(name.to_string(), source.to_string())]
}

fn config(toml: &str) -> Config {
    config::config_from_str(toml, Path::new("x.toml")).expect("valid x.toml")
}

/// `strict_typing = true` — the reference's `x.toml` for these probes.
fn strict() -> Config {
    config("[features]\nstrict_typing = true\n")
}

/// Interpreter defaults (`strict_typing` off, `type_checker` on).
fn relaxed() -> Config {
    Config::default()
}

fn run_named(name: &str, source: &str, cfg: &Config) -> api::RunResult {
    api::run_files_with_config(&single(name, source), Some(name), &[], false, Some(cfg))
}

/// `(message, line, column, end_line, end_column)` — the tuple the
/// reference's `TypeCheckError` exposes and the strict walk pins.
fn shape(error: &api::ErrorItem) -> (&str, Option<u32>, Option<u32>, Option<u32>, Option<u32>) {
    (
        &error.message,
        error.line,
        error.column,
        error.end_line,
        error.end_column,
    )
}

// ── function return types and parameters ──────────────────────────────

#[test]
fn function_missing_return_and_parameter_types() {
    let source = "function add(a, b) {\n  return a + b;\n}\n";
    let result = run_named("fn.x", source, &strict());
    assert!(
        !result.ok,
        "must fail before compiling: {:?}",
        result.errors
    );
    let errors: Vec<_> = result.errors.iter().map(shape).collect();
    assert_eq!(
        errors,
        vec![
            (
                "Function 'add' must have an explicit return type (strict_typing enabled)",
                Some(1),
                Some(1),
                None,
                None
            ),
            (
                "Parameter 'a' in function 'add' must have an explicit type (strict_typing enabled)",
                Some(1),
                Some(1),
                None,
                None
            ),
            (
                "Parameter 'b' in function 'add' must have an explicit type (strict_typing enabled)",
                Some(1),
                Some(1),
                None,
                None
            ),
        ]
    );
    assert_eq!(result.errors[0].kind, "type");
    assert_eq!(
        result.errors[0].helps,
        vec!["add an explicit return type, e.g. `int function add(int a, int b)`"]
    );
    assert_eq!(
        result.errors[1].helps,
        vec!["type the parameter, e.g. `int function add(int xp)`"]
    );
    assert_eq!(result.errors[1].notes, Vec::<String>::new());
}

#[test]
fn single_line_declaration_underlines_the_whole_node() {
    // `int function add(a, b) { return a + b; }` is 40 columns wide and
    // the reference sets end-line/end-column only when the last token
    // sits on the start line.
    let source = "int function add(a, b) { return a + b; }\nprint(add(1,2));\n";
    let result = run_named("p20.x", source, &strict());
    assert!(!result.ok);
    assert_eq!(result.errors.len(), 2);
    for error in &result.errors {
        assert_eq!(error.line, Some(1));
        assert_eq!(error.column, Some(1));
        assert_eq!(error.end_line, Some(1));
        assert_eq!(error.end_column, Some(40));
    }
}

// ── local variables and control-flow walking ──────────────────────────

#[test]
fn local_variable_needs_a_type() {
    let source = "function main() {\n  let x = 1;\n  let int y = 2;\n  return x + y;\n}\nmain();\n";
    let result = run_named("probe3.x", source, &strict());
    assert!(!result.ok);
    let errors: Vec<_> = result.errors.iter().map(shape).collect();
    assert_eq!(
        errors,
        vec![
            (
                "Function 'main' must have an explicit return type (strict_typing enabled)",
                Some(1),
                Some(1),
                None,
                None
            ),
            (
                "Local variable 'x' must have an explicit type (strict_typing enabled)",
                Some(2),
                Some(3),
                Some(2),
                Some(12)
            ),
        ]
    );
    assert_eq!(result.errors[1].helps, Vec::<String>::new());
}

#[test]
fn for_headers_are_not_declaration_checked() {
    // Neither the classic `for` initializer (`i`) nor the `for-of` loop
    // variable (`x`) reaches the reference's variable arm; only ordinary
    // `let` statements inside the bodies do.
    let source = "function main() {\n  for (let i = 0; i < 3; i = i + 1) {\n    let a = i;\n  }\n  let items = [1, 2];\n  for (let x of items) {\n    let b = x;\n  }\n  return 0;\n}\nmain();\n";
    let result = run_named("probe4.x", source, &strict());
    assert!(!result.ok);
    let messages: Vec<&str> = result.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages.len(), 4, "{messages:?}");
    assert!(messages[0].contains("'main' must have an explicit return type"));
    assert_eq!(
        messages[1],
        "Local variable 'a' must have an explicit type (strict_typing enabled)"
    );
    assert_eq!(
        messages[2],
        "Local variable 'items' must have an explicit type (strict_typing enabled)"
    );
    assert_eq!(
        messages[3],
        "Local variable 'b' must have an explicit type (strict_typing enabled)"
    );
    assert_eq!(result.errors[1].line, Some(3));
    assert_eq!(result.errors[1].column, Some(5));
    assert_eq!(result.errors[1].end_column, Some(14));
}

#[test]
fn nested_blocks_and_control_flow_are_walked() {
    let source = "interface Shape {\n  int size();\n}\nint function f(int n) {\n  if (n > 0) {\n    let a = n;\n  } else {\n    let b = n;\n  }\n  while (n > 0) {\n    let c = n;\n    n = n - 1;\n  }\n  switch (n) {\n    case 1: {\n      let d = n;\n      break;\n    }\n    default: {\n      let e = n;\n      break;\n    }\n  }\n  try {\n    let g = n;\n  } catch (error) {\n    let h = n;\n  } finally {\n    let i = n;\n  }\n  do {\n    let j = n;\n  } while (false);\n  return 0;\n}\nf(1);\n";
    let result = run_named("p10.x", source, &strict());
    assert!(!result.ok);
    let expected: Vec<(char, u32, u32)> = vec![
        ('a', 6, 5),
        ('b', 8, 5),
        ('c', 11, 5),
        ('d', 16, 7),
        ('e', 20, 7),
        ('g', 25, 5),
        ('h', 27, 5),
        ('i', 29, 5),
        ('j', 32, 5),
    ];
    assert_eq!(result.errors.len(), expected.len(), "{:?}", result.errors);
    for (error, (name, line, column)) in result.errors.iter().zip(expected) {
        assert_eq!(
            error.message,
            format!("Local variable '{name}' must have an explicit type (strict_typing enabled)")
        );
        assert_eq!((error.line, error.column), (Some(line), Some(column)));
    }
}

#[test]
fn nested_function_declarations_are_walked() {
    let source = "function outer() {\n  function inner() {\n    let z = 1;\n    return z;\n  }\n  return inner();\n}\nouter();\n";
    let result = run_named("p17.x", source, &strict());
    assert!(!result.ok);
    let messages: Vec<&str> = result.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        vec![
            "Function 'outer' must have an explicit return type (strict_typing enabled)",
            "Function 'inner' must have an explicit return type (strict_typing enabled)",
            "Local variable 'z' must have an explicit type (strict_typing enabled)",
        ]
    );
    assert_eq!(result.errors[1].line, Some(2));
    assert_eq!(result.errors[1].column, Some(3));
    assert_eq!(result.errors[2].line, Some(3));
    assert_eq!(result.errors[2].column, Some(5));
}

// ── top-level declarations ────────────────────────────────────────────

#[test]
fn top_level_variable_needs_a_type() {
    let source = "let top = 1;\nprint(top);\n";
    let result = run_named("p8.x", source, &strict());
    assert!(!result.ok);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(
        shape(&result.errors[0]),
        (
            "Variable 'top' must have an explicit type (strict_typing enabled)",
            Some(1),
            Some(1),
            Some(1),
            Some(12)
        )
    );
}

#[test]
fn top_level_control_flow_is_not_walked() {
    // The reference's declaration arm inspects only a function or a
    // variable statement; a top-level `if`/`while` never recurses, so
    // its block locals stay unchecked and the program runs.
    let source = "if (true) {\n  let a = 1;\n  print(a);\n}\nwhile (false) {\n  let b = 2;\n}\nint function main() { return 0; }\nmain();\n";
    let result = run_named("p16.x", source, &strict());
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
    assert_eq!(result.output, vec!["1"]);
}

#[test]
fn namespace_bodies_are_not_walked() {
    let source = "namespace ns {\n  function inner(a) {\n    return a;\n  }\n  let nsvar = 1;\n}\nint function main() { return 0; }\nmain();\n";
    let result = run_named("p14.x", source, &strict());
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
}

// ── classes ───────────────────────────────────────────────────────────

#[test]
fn constructor_parameters_are_checked_but_return_types_are_exempt() {
    // `void B(y)` inside `class B` is still labelled a constructor by the
    // reference's `callable_kind`, so it gets no return-type diagnostic
    // but keeps the constructor help text.
    let source = "class A {\n  A(x) { }\n}\nclass B {\n  void B(y) { }\n}\nint function main() {\n  let A a = new A(1);\n  return 0;\n}\nmain();\n";
    let result = run_named("p12.x", source, &strict());
    assert!(!result.ok);
    let errors: Vec<_> = result.errors.iter().map(shape).collect();
    assert_eq!(
        errors,
        vec![
            (
                "Parameter 'x' in constructor 'A' must have an explicit type (strict_typing enabled)",
                Some(2),
                Some(3),
                Some(2),
                Some(10)
            ),
            (
                "Parameter 'y' in constructor 'B' must have an explicit type (strict_typing enabled)",
                Some(5),
                Some(3),
                Some(5),
                Some(15)
            ),
        ]
    );
    assert_eq!(
        result.errors[0].helps,
        vec!["type the parameter, e.g. `public A(int x)`"]
    );
    assert_eq!(
        result.errors[1].helps,
        vec!["type the parameter, e.g. `public B(int x)`"]
    );
}

#[test]
fn method_and_interface_method_help_texts() {
    let source = "int function add(a, b) {\n  return a + b;\n}\nclass C {\n  void m(x) { }\n  private int p;\n  protected int q;\n  static int s;\n}\ninterface I {\n  int size(n);\n}\nadd(1, 2);\n";
    let result = run_named("p11.x", source, &strict());
    assert!(!result.ok);
    let messages: Vec<&str> = result.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        vec![
            "Parameter 'a' in function 'add' must have an explicit type (strict_typing enabled)",
            "Parameter 'b' in function 'add' must have an explicit type (strict_typing enabled)",
            "Parameter 'x' in method 'm' must have an explicit type (strict_typing enabled)",
            "Parameter 'n' in method 'size' must have an explicit type (strict_typing enabled)",
        ]
    );
    // A method whose return type is known uses it; one that is `void`
    // falls back to `void` in the help.
    assert_eq!(
        result.errors[2].helps,
        vec!["type the parameter, e.g. `void m(int xp)`"]
    );
    assert_eq!(
        result.errors[3].helps,
        vec!["type the parameter, e.g. `int size(int xp)`"]
    );
    // Members that already carry a type never produce a property diagnostic.
    assert!(
        !messages
            .iter()
            .any(|m| m.contains("field") || m.contains("property"))
    );
    assert_eq!(result.errors[2].line, Some(5));
    assert_eq!(result.errors[2].column, Some(3));
    assert_eq!(result.errors[3].line, Some(11));
    assert_eq!(result.errors[3].column, Some(3));
}

// ── try resources ─────────────────────────────────────────────────────

#[test]
fn try_resource_needs_a_type() {
    let source = "class Res {\n  void close() { }\n}\nint function work() {\n  try (let r = new Res()) {\n    print(r);\n  } finally {\n    print(\"done\");\n  }\n  return 0;\n}\nwork();\n";
    let result = run_named("p9.x", source, &strict());
    assert!(!result.ok);
    assert_eq!(result.errors.len(), 1);
    // The try statement spans several lines, so the caret collapses to
    // the start position and no end position is recorded.
    assert_eq!(
        shape(&result.errors[0]),
        (
            "Resource variable 'r' must have an explicit type (strict_typing enabled)",
            Some(5),
            Some(3),
            None,
            None
        )
    );
    assert_eq!(result.errors[0].helps, Vec::<String>::new());
}

// ── dead-code parity: arrow parameters ────────────────────────────────

#[test]
fn arrow_statement_parameters_match_the_reference() {
    // The reference's `FunctionExpression` arm never fires — its parser
    // wraps a bare arrow in `ExpressionStatement` — so `(a) => a;`
    // contributes nothing here either, only `main`'s missing return type.
    let source = "function main() {\n  (a) => a;\n  return 0;\n}\nmain();\n";
    let result = run_named("probe6.x", source, &strict());
    assert!(!result.ok);
    let messages: Vec<&str> = result.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        vec!["Function 'main' must have an explicit return type (strict_typing enabled)"]
    );
    assert!(!messages.iter().any(|m| m.contains("arrow function")));
}

// ── gates: strict off, type_checker off ───────────────────────────────

#[test]
fn strict_typing_off_is_a_no_op() {
    let source = "function add(a, b) {\n  return a + b;\n}\nprint(add(1, 2));\n";
    let result = run_named("fn.x", source, &relaxed());
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
    assert_eq!(result.output, vec!["3"]);
}

#[test]
fn no_config_means_strict_typing_stays_off() {
    let source = "function add(a, b) {\n  return a + b;\n}\nprint(add(1, 2));\n";
    let result =
        api::run_files_with_config(&single("fn.x", source), Some("fn.x"), &[], false, None);
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
    assert_eq!(result.output, vec!["3"]);
}

#[test]
fn type_checker_off_disables_the_gate() {
    // `_validate_declarations` is gated on `type_checker` in the
    // reference, and the strict walk hangs off it.
    let cfg = config("[features]\nstrict_typing = true\ntype_checker = false\n");
    let source = "function add(a, b) {\n  return a + b;\n}\nprint(add(1, 2));\n";
    let result = run_named("fn.x", source, &cfg);
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
    assert_eq!(result.output, vec!["3"]);
}

// ── fully annotated program ───────────────────────────────────────────

#[test]
fn fully_annotated_program_runs_clean() {
    let source = "int function add(int a, int b) {\n  return a + b;\n}\nclass Point {\n  int x;\n  Point(int a) {\n    this.x = a;\n  }\n  int get(int b) {\n    return this.x + b;\n  }\n}\nint function main() {\n  let Point p = new Point(1);\n  let int total = add(p.get(2), 3);\n  print(total);\n  return 0;\n}\nmain();\n";
    let result = run_named("clean.x", source, &strict());
    assert!(result.ok, "expected a clean run: {:?}", result.errors);
    assert!(result.errors.is_empty());
    assert_eq!(result.output, vec!["6"]);
}

// ── worker JSON plumbing ──────────────────────────────────────────────

#[test]
fn run_result_json_carries_help_arrays() {
    let source = "function add(a, b) {\n  return a + b;\n}\n";
    let result = run_named("fn.x", source, &strict());
    let json = api::run_result_json(&result);
    assert!(json.starts_with("{\"ok\":false"), "{json}");
    assert!(
        json.contains(
            "\"helps\":[\"add an explicit return type, e.g. `int function add(int a, int b)`\"]"
        ),
        "{json}"
    );
    assert!(
        json.contains("\"helps\":[\"type the parameter, e.g. `int function add(int xp)`\"]"),
        "{json}"
    );
    assert!(json.contains("\"notes\":[]"), "{json}");
    assert!(json.contains("\"endLine\":null"), "{json}");
    assert!(json.contains("\"kind\":\"type\""), "{json}");
}

// ── CLI plumbing ──────────────────────────────────────────────────────

/// A scratch project directory (same shape as `tests/config_cli.rs`).
struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(label: &str) -> Self {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "xrs-strict-{label}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self { dir }
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write file");
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xrs"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("spawn xrs")
    }
}

impl Drop for Proj {
    fn drop(&mut self) {
        #[cfg(unix)]
        restore_permissions(&self.dir);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
fn restore_permissions(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
            } else {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
            }
        }
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn cli_x_toml_enables_strict_typing_and_fails_with_the_reference_footer() {
    let proj = Proj::new("on");
    proj.write("x.toml", "[features]\nstrict_typing = true\n");
    proj.write("fn.x", "function add(a, b) {\n  return a + b;\n}\n");
    let output = proj.run(&["--color", "never", "run", "fn.x"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let err = stderr(&output);
    assert!(
        err.contains(
            "error: Function 'add' must have an explicit return type (strict_typing enabled)"
        ),
        "stderr: {err}"
    );
    assert!(err.contains(" --> fn.x:1:1"), "stderr: {err}");
    assert!(
        err.contains(" = help: add an explicit return type, e.g. `int function add(int a, int b)`"),
        "stderr: {err}"
    );
    assert!(
        err.contains(
            "error: Parameter 'a' in function 'add' must have an explicit type (strict_typing enabled)"
        ),
        "stderr: {err}"
    );
    assert!(err.contains("x: found 3 type error(s)"), "stderr: {err}");
}

#[test]
fn cli_strict_typing_off_keeps_the_program_green() {
    let proj = Proj::new("off");
    proj.write("x.toml", "[features]\nstrict_typing = false\n");
    proj.write(
        "fn.x",
        "function add(a, b) {\n  return a + b;\n}\nprint(add(1, 2));\n",
    );
    let output = proj.run(&["--color", "never", "run", "fn.x"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
    assert!(!stderr(&output).contains("strict_typing"));
}

#[test]
fn cli_no_config_file_leaves_strict_typing_at_its_default() {
    let proj = Proj::new("default");
    proj.write(
        "fn.x",
        "function add(a, b) {\n  return a + b;\n}\nprint(add(1, 2));\n",
    );
    // `--no-config` skips discovery entirely: defaults only.
    let output = proj.run(&["--no-config", "--color", "never", "run", "fn.x"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
}
