//! Golden test: every `examples/**/*.x` file must parse, except the four
//! files whose reference implementation (`xlang/parser.py`, oracle) also
//! fails — each with the exact error message the Python parser reports.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use x_lang::parser::{ParserOptions, parse_str};

/// Files the Python oracle rejects, with the exact message it produces.
fn expected_failures() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        (
            "examples/errors/syntax_error.x",
            "Unexpected token ';'; expected an expression",
        ),
        (
            "examples/test/test_constructor_return_type.x",
            "Constructor 'Address' must not have a return type (not even 'void')",
        ),
        (
            "examples/test/test_constructor_return_type2.x",
            "Constructor 'Address' must not have a return type (not even 'void')",
        ),
        (
            "examples/test/test_missing_let.x",
            "Declarations must start with 'let' or 'const'; write 'let int x = ...'",
        ),
    ])
}

fn examples_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}

fn collect_x_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|error| {
        panic!("cannot read {}: {error}", dir.display());
    });
    for entry in entries {
        let entry = entry.expect("read_dir entry");
        let path = entry.path();
        if path.is_dir() {
            collect_x_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "x") {
            files.push(path);
        }
    }
}

#[test]
fn all_examples_parse() {
    let root = examples_root();
    let mut files = Vec::new();
    collect_x_files(&root, &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "no .x files found under {}",
        root.display()
    );

    let expected = expected_failures();
    let mut unexpected_failures = Vec::new();
    let mut wrong_error = Vec::new();
    let mut matched_failures = 0;

    for file in &files {
        let relative = file
            .strip_prefix(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(file)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", file.display()));
        let result = parse_str(&source, ParserOptions::default());
        match (result, expected.get(relative.as_str())) {
            (Ok(_), None) => {}
            (Ok(_), Some(wanted)) => {
                unexpected_failures.push(format!(
                    "{relative}: expected failure {wanted:?}, but the file parsed"
                ));
            }
            (Err(error), Some(wanted)) if error.message == *wanted => {
                matched_failures += 1;
            }
            (Err(error), Some(wanted)) => {
                wrong_error.push(format!(
                    "{relative}: expected {wanted:?}, got {:?}",
                    error.message
                ));
            }
            (Err(error), None) => {
                unexpected_failures.push(format!(
                    "{relative}: unexpected parse error {:?}",
                    error.message
                ));
            }
        }
    }

    assert!(
        unexpected_failures.is_empty(),
        "unexpected parse results:\n{}",
        unexpected_failures.join("\n")
    );
    assert!(
        wrong_error.is_empty(),
        "wrong error messages:\n{}",
        wrong_error.join("\n")
    );
    assert_eq!(
        matched_failures,
        expected.len(),
        "not all expected failures occurred"
    );
}
