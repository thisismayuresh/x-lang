//! `[features]` enforcement: the `x.toml` gate table must reach every
//! parse path (CLI run/check and the playground's `run_files_with_config`),
//! not just the strict-typing pass.
//!
//! Before this suite the parser always used `ParserOptions::default()`,
//! so `[features] class = false` (and every other gate) was silently
//! ignored by `xrs run`/`xrs check`. The playground masked the gap with a
//! separate wasm-only pre-pass; both now share the same threaded parser
//! options.

use std::path::Path;
use std::process::Command;

use x_lang::api;
use x_lang::config::{self, Config};

fn config_with(feature: &str, enabled: bool) -> Config {
    let toml = format!("[features]\n{feature} = {enabled}\n");
    config::config_from_str(&toml, Path::new("x.toml")).expect("valid config")
}

fn run(source: &str, cfg: &Config) -> api::RunResult {
    let files = [("main.x".to_string(), source.to_string())];
    api::run_files_with_config(&files, Some("main.x"), &[], false, Some(cfg))
}

fn gate_message(result: &api::RunResult, feature: &str) -> bool {
    result.errors.iter().any(|error| {
        error.message.contains(&format!(
            "Language feature '{feature}' is disabled in x.toml"
        ))
    })
}

/// One representative program per parser feature gate.
fn samples() -> &'static [(&'static str, &'static str)] {
    &[
        ("classes", "class A { integer x; }\n"),
        (
            "spread",
            "int function add(int a, int b) { return a + b; }\n\
             let int[] xs = [1, 2];\nprint(add(...xs));\n",
        ),
        ("switch", "switch (1) { case 1: { print(1); } }\n"),
        (
            "pattern_matching",
            "let x = match (1) { 1 => \"a\", _ => \"b\" };\nprint(x);\n",
        ),
        (
            "arrow_functions",
            "let f = (integer x) => x + 1;\nprint(f(1));\n",
        ),
        ("destructuring", "let [a, b] = [1, 2];\nprint(a);\n"),
        ("object_literals", "let o = {a: 1};\nprint(o.a);\n"),
        ("enums", "enum Color { RED, GREEN }\nprint(Color.RED);\n"),
        (
            "interfaces",
            "interface Shape { integer area(); }\n\
             class S implements Shape { public integer area() { return 1; } }\n",
        ),
        (
            "namespaces",
            "namespace N { integer function f() { return 1; } }\n",
        ),
        (
            "exceptions",
            "try { print(1); } catch (Exception e) { print(e.message); }\n",
        ),
        (
            "unions",
            "function f(integer | null x) { print(x); }\nf(1);\n",
        ),
        (
            "generics",
            "function <T> T identity(T value) { return value; }\n",
        ),
        (
            "records",
            "function f(record{integer id} r) { print(r.id); }\n",
        ),
        (
            "decorators",
            "function tag(var target) { return target; }\n\
             @tag\nfunction greet() { return \"hi\"; }\nprint(greet());\n",
        ),
        (
            "static_methods",
            "class A { static integer f() { return 1; } }\nprint(A.f());\n",
        ),
        (
            "access_modifiers",
            "class A { private integer x; public A() { this.x = 1; } }\n",
        ),
        ("async", "async function f() { return 1; }\n"),
        (
            "loops",
            "integer i = 0;\nwhile (i < 2) { i = i + 1; }\nprint(i);\n",
        ),
        ("equality", "print(1 == 1);\n"),
    ]
}

#[test]
fn every_parser_gate_is_enforced_by_the_shared_run_path() {
    for (feature, source) in samples() {
        let off = run(source, &config_with(feature, false));
        assert!(
            !off.ok && gate_message(&off, feature),
            "'{feature}' was not gated off.\nsource:\n{source}\nerrors: {:?}",
            off.errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>()
        );
    }
}

/// The same samples must not raise a gate when the feature is on (some may
/// still fail for unrelated runtime reasons, but never with the gate text).
#[test]
fn gates_are_silent_when_the_feature_is_enabled() {
    for (feature, source) in samples() {
        let on = run(source, &config_with(feature, true));
        assert!(
            !gate_message(&on, feature),
            "'{feature}' was gated on.\nsource:\n{source}\nerrors: {:?}",
            on.errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>()
        );
    }
}

// ── CLI parity ─────────────────────────────────────────────────────────

fn scratch(label: &str) -> std::path::PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "xrs-config-features-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn xrs(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xrs"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn xrs")
}

#[test]
fn cli_run_and_check_honour_a_feature_gate() {
    let dir = scratch("cli");
    std::fs::write(dir.join("a.x"), "class A { integer x; }\n").unwrap();
    std::fs::write(dir.join("off.toml"), "[features]\nclasses = false\n").unwrap();

    let run = xrs(&dir, &["--config", "off.toml", "run", "a.x"]);
    assert_eq!(run.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&run.stderr)
            .contains("Language feature 'classes' is disabled in x.toml"),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );

    let check = xrs(&dir, &["--config", "off.toml", "check", "a.x"]);
    assert_eq!(check.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&check.stderr)
            .contains("Language feature 'classes' is disabled in x.toml"),
        "stderr: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    // `--no-config` keeps the interpreter defaults (gate on).
    let default = xrs(&dir, &["--no-config", "run", "a.x"]);
    assert_eq!(
        default.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&default.stderr)
    );
}

#[test]
fn default_imports_are_injected_and_existing_aliases_win() {
    let toml = "[imports]\ndefault = [\"System.utils.Math\", \"System.utils.JSON\"]\n";
    let cfg = config::config_from_str(toml, Path::new("x.toml")).expect("valid config");

    let implicit = run(
        "int function main() { print(Math.max(3, 10)); return 0; }\n",
        &cfg,
    );
    assert!(implicit.errors.is_empty(), "{:?}", implicit.errors);
    assert_eq!(implicit.output, ["10"]);

    let explicit = run(
        "import System.utils.Math\nint function main() { print(Math.min(3, 10)); return 0; }\n",
        &cfg,
    );
    assert!(explicit.errors.is_empty(), "{:?}", explicit.errors);
    assert_eq!(explicit.output, ["3"]);
}
