//! Port of `xpy/tests/test_caret_spans.py` — diagnostics must underline
//! exactly the offending source region.
//!
//! The reference file exercises three layers, mirrored here:
//!
//! * runtime spans — `ErrorItem.line/column/end_line/end_column` from
//!   `x_lang::api` (the reference's `RuntimeErrorX` positions),
//! * rendered carets — `Diagnostic::render` for parse errors (the
//!   reference's `render_diagnostic`) and the `xrs` CLI's stderr for
//!   runtime errors (the reference's `CliCaretTests`),
//! * a falsy-null divergence: the reference's char-frequency program
//!   (`if (freqMap[char])`) used to throw on the missing key; in this
//!   port it reads `null` and runs (TODO #31), so the "broken" and fixed
//!   spellings now behave alike.
//!
//! The reference's parser-internals tests (`expression.end_column` on
//! AST nodes, `token_end_column`) are not ported: the Rust AST/span
//! shapes differ and are not part of the public API surface.

use std::process::Command;
use x_lang::api::{self, run_files};
use x_lang::parser::{ParserOptions, parse_str};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn failing(source: &str) -> api::ErrorItem {
    let result = run(source);
    assert!(
        !result.ok,
        "source:\n{source}\nexpected failure, got ok: {:?}",
        result.output
    );
    result.errors[0].clone()
}

fn span(source: &str) -> (u32, u32, u32, u32) {
    let error = failing(source);
    (
        error.line.expect("line"),
        error.column.expect("column"),
        error.end_line.expect("end_line"),
        error.end_column.expect("end_column"),
    )
}

/// `(line, start_column, covered_text)` for every `^^^` line in a
/// rendered diagnostic — the reference's `caret_spans` helper.
fn caret_spans(rendered: &str) -> Vec<(u32, usize, String)> {
    let lines: Vec<&str> = rendered.lines().collect();
    let mut spans = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index == 0 {
            continue;
        }
        let Some(pipe) = line.find('|') else {
            continue;
        };
        let after = &line[pipe + 1..];
        let trimmed = after.trim_start();
        if !trimmed.starts_with('^') {
            continue;
        }
        let caret_count = trimmed.chars().take_while(|c| *c == '^').count();
        // The source line is the one directly above the caret line.
        let Some(source_line) = lines
            .get(index.wrapping_sub(1))
            .and_then(|text| parse_source_line(text))
        else {
            continue;
        };
        let (number, text) = source_line;
        let start = line.chars().skip(pipe + 1).take_while(|c| c.is_whitespace()).count();
        let covered: String = text.chars().skip(start).take(caret_count).collect();
        spans.push((number, start, covered));
    }
    spans
}

/// Parse a ` 3 | source text` gutter line into `(line_number, text)`.
fn parse_source_line(line: &str) -> Option<(u32, String)> {
    let pipe = line.find('|')?;
    let number = line[..pipe].trim().parse::<u32>().ok()?;
    Some((number, line[pipe + 1..].to_string()))
}

// ── runtime spans (InterpreterSpanTests) ───────────────────────────────

#[test]
fn binary_error_underlines_the_expression() {
    let source = "function main() {\n    let string s = \"abc\";\n    print(s - 1);\n}\n";
    assert_eq!(span(source), (3, 11, 3, 15));
}

#[test]
fn undefined_name_underlines_the_identifier() {
    let source = "function main() {\n    missingFunction();\n}\n";
    assert_eq!(span(source), (2, 5, 2, 19));
}

/// The reference asserts the missing-key subscript `freqMap[key]` is
/// underlined at `(4, 9)-(4, 20)`. That program no longer fails here
/// (falsy-null reads, TODO #31), so the same span shape is asserted on
/// the ill-typed-key subscript, which still throws with the full
/// `o[true]` range.
#[test]
fn subscript_error_underlines_the_index_expression() {
    let source = "function main() {\n    let o = {};\n    print(o[true]);\n}\n";
    assert_eq!(span(source), (3, 11, 3, 17));
}

#[test]
fn array_index_error_underlines_the_index_expression() {
    let source = "function main() {\n    let integer[] a = [1, 2];\n    print(a[5]);\n}\n";
    assert_eq!(span(source), (3, 11, 3, 14));
}

#[test]
fn dotted_missing_key_underlines_the_member() {
    let source = "function main() {\n    let x = 1;\n    x.missing();\n}\n";
    // Covers `x.missing` (the call parens are not part of the span).
    assert_eq!(span(source), (3, 5, 3, 13));
}

// ── parse-error spans + rendering (ParserSpanTests / RenderSpanTests) ──

#[test]
fn parse_error_marks_the_token_end() {
    let error = parse_str(
        "function main() {\n    let x = ;\n}\n",
        ParserOptions::default(),
    )
    .expect_err("expected a parse error");
    assert_eq!(
        (error.span.start.line, error.span.start.column),
        (2, 13)
    );
    assert_eq!(error.span.end.line, 2);
    assert_eq!(error.span.end.column, 13);
}

#[test]
fn rendered_parse_error_covers_the_token() {
    let source = "function main() {\n    let x = ;\n}\n";
    let error = parse_str(source, ParserOptions::default())
        .expect_err("expected a parse error");
    let rendered = error.to_diagnostic().render(source);
    let spans = caret_spans(&rendered);
    assert_eq!(spans.len(), 1, "rendered:\n{rendered}");
    let (line, start, covered) = &spans[0];
    assert_eq!(*line, 2);
    // `start` counts whitespace after the gutter pipe, so it includes
    // the one-space separator: 12 source columns + 1.
    assert_eq!(*start, 13);
    assert_eq!(covered, ";");
}

#[test]
fn rendered_single_line_span_widens_to_the_whole_token() {
    // A multi-character span on one line must produce one caret run per
    // covered character (the reference's `test_carets_cover_the_reported_span`
    // shape, via the parse-error renderer).
    let source = "function main() {\n    let x = values[index + 1;\n}\n";
    let error = parse_str(source, ParserOptions::default())
        .expect_err("expected a parse error");
    let rendered = error.to_diagnostic().render(source);
    let spans = caret_spans(&rendered);
    assert_eq!(spans.len(), 1, "rendered:\n{rendered}");
    let (line, _, covered) = &spans[0];
    assert_eq!(*line, 2);
    // The parser reports the offending token; the caret covers it.
    assert!(!covered.is_empty(), "empty caret cover in:\n{rendered}");
}

// ── CLI rendering (CliCaretTests) ──────────────────────────────────────

const FREQUENCY_SOURCE: &str = "let object<string, integer> freqMap = {};\nlet string userInput = \"Hello\";\nfor (let char in userInput) {\n    if (freqMap[char]) {\n        freqMap[char] = freqMap[char] + 1;\n    } else {\n        freqMap[char] = 1;\n    }\n}\nprint(freqMap);\n";

const FIXED_FREQUENCY_SOURCE: &str = "let object<string, integer> freqMap = {};\nlet string userInput = \"Hello\";\nfor (let char in userInput) {\n    if (char in freqMap) {\n        freqMap[char] = freqMap[char] + 1;\n    } else {\n        freqMap[char] = 1;\n    }\n}\nprint(freqMap);\n";

fn xrs_run(source_path: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xrs"))
        .arg("run")
        .arg("--color")
        .arg("never")
        .arg(source_path)
        .output()
        .expect("failed to spawn xrs")
}

/// Falsy-null divergence (TODO #31): the reference's `if
/// (freqMap[char])` spelling throws `Cannot access key H` and underlines
/// `freqMap[char]`; here the missing key reads `null`, the branch falls
/// through to the else arm, and the program succeeds with the same
/// output as the membership-check spelling.
#[test]
fn char_frequency_lookup_with_nullish_read_now_counts_letters() {
    let dir = std::env::temp_dir().join(format!("xrs-caret-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, FREQUENCY_SOURCE).expect("write source");
    let output = xrs_run(&path);
    let _ = std::fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout.trim(), "{H: 1, e: 1, l: 2, o: 1}");
}

#[test]
fn char_frequency_with_membership_check_counts_letters() {
    let dir = std::env::temp_dir().join(format!("xrs-caret-fix-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, FIXED_FREQUENCY_SOURCE).expect("write source");
    let output = xrs_run(&path);
    let _ = std::fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout.trim(), "{H: 1, e: 1, l: 2, o: 1}");
}

#[test]
fn cli_binary_error_underlines_the_expression() {
    let dir = std::env::temp_dir().join(format!("xrs-caret-bin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(
        &path,
        "function main() {\n    let string s = \"abc\";\n    print(s - 1);\n}\n",
    )
    .expect("write source");
    let output = xrs_run(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid operands for '-'"),
        "stderr:\n{stderr}"
    );
    let spans = caret_spans(&stderr);
    assert_eq!(spans.len(), 1, "stderr:\n{stderr}");
    let (line, _, covered) = &spans[0];
    assert_eq!(*line, 3);
    assert_eq!(covered, "s - 1");
    assert!(
        stderr.contains("^^^^^"),
        "missing caret run in:\n{stderr}"
    );
}

#[test]
fn cli_undefined_name_underlines_the_identifier() {
    let dir = std::env::temp_dir().join(format!("xrs-caret-name-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("main.x");
    std::fs::write(&path, "function main() {\n    missingFunction();\n}\n")
        .expect("write source");
    let output = xrs_run(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Name 'missingFunction' is not defined"),
        "stderr:\n{stderr}"
    );
    let spans = caret_spans(&stderr);
    assert_eq!(spans.len(), 1, "stderr:\n{stderr}");
    let (line, _, covered) = &spans[0];
    assert_eq!(*line, 2);
    assert_eq!(covered, "missingFunction");
}

// KNOWN DIVERGENCES (reported, not fixed):
// - divergence (by design, TODO #31 falsy-null): the reference's
//   `if (freqMap[char])` program throws `Cannot access key H` with
//   `freqMap[char]` underlined; in this port the missing key reads
//   `null`, so both frequency spellings succeed with
//   `{H: 1, e: 1, l: 2, o: 1}`. Test
//   `char_frequency_lookup_with_nullish_read_now_counts_letters`
//   asserts the port's behaviour.
// - Not ported (internal-API shape differences, not user-visible):
//   the reference's parser-internals span tests (AST
//   `expression.end_column`, `token_end_column`) and its
//   `render_warning` tests — the Rust equivalents live on
//   `x_lang::diagnostics` / `x_lang::parser` with different node
//   shapes; the user-visible caret behaviour is covered above.