//! Port of `xpy/tests/test_parse_edge_cases.py` — deep-nesting
//! diagnostics (strict and recovery modes) and the legal deep programs
//! that must keep parsing.
//!
//! The reference suite drives the parser directly (no interpreter), so
//! this port goes through `parse_str` / `Parser` / `Lexer` the same way
//! `parse_diagnostics.rs` does. No test in the reference suite is
//! typecheck-only (PORT_GAPS.md), so nothing is skipped for that gap.
//!
//! Note: `parse_diagnostics.rs` (parallel-agent-owned, not editable
//! here) absorbed copies of these 13 cases as well; this file is the
//! dedicated 1:1 port of the Python suite (same names, same
//! expectations, same source strings).

use x_lang::ast::Program;
use x_lang::lexer::{Lexer, LexerOptions};
use x_lang::parser::{ParseError, Parser, ParserOptions, parse_str};

/// Strict parse (no recovery) — the reference's `recover=False`.
fn strict(source: &str) -> Result<Program, ParseError> {
    parse_str(
        source,
        ParserOptions {
            source_name: Some("edge.x".into()),
            ..ParserOptions::default()
        },
    )
}

/// The reference's `DeepNestingTests.assert_reports_depth_error`: either
/// a positioned "Program is nested too deeply to parse" `ParseError`,
/// or the test fails. (The reference also fails on an escaping
/// `RecursionError`; the port's explicit nesting budget never raises
/// one, so only the diagnostic branch is asserted here.)
fn assert_reports_depth_error(source: &str) {
    match strict(source) {
        Ok(program) => panic!(
            "expected a depth error, parsed {} declarations",
            program.declarations.len()
        ),
        Err(error) => {
            assert_eq!(error.message, "Program is nested too deeply to parse");
            assert_eq!(error.span.start.line, 1);
            assert!(
                error.span.start.column > 1,
                "column {} should be > 1",
                error.span.start.column
            );
        }
    }
}

/// Lex + parse in recovery mode and return `(line, column, message)` —
/// the reference's `parse(..., recover=True)`.
fn recovery(source: &str) -> Vec<(u32, u32, String)> {
    let lexer_options = LexerOptions {
        source_name: Some("edge.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let tokens = Lexer::with_options(source, lexer_options)
        .tokenize()
        .unwrap_or_else(|error| panic!("lex failed: {error:?}"));
    let options = ParserOptions {
        source_name: Some("edge.x".into()),
        recover_errors: true,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens, options);
    let _ = parser.parse();
    parser
        .errors()
        .iter()
        .map(|error| {
            (
                error.span.start.line,
                error.span.start.column,
                error.message.clone(),
            )
        })
        .collect()
}

// ── DeepNestingTests ─────────────────────────────────────────────────

#[test]
fn deep_parentheses_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!(
        "let a = {}1{};",
        "(".repeat(500),
        ")".repeat(500)
    ));
}

#[test]
fn deep_brackets_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!(
        "let a = {}{};",
        "[".repeat(500),
        "]".repeat(500)
    ));
}

#[test]
fn deep_object_literals_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!(
        "let a = {}1{};",
        "{a: ".repeat(500),
        "}".repeat(500)
    ));
}

// rust bug: a deep unary chain (`!`×2000) overflows the parser stack and
// aborts the process instead of raising the reference's positioned
// "Program is nested too deeply to parse" diagnostic. Verified:
// `cargo test --release --test parse_edge_cases deep_unary -- --include-ignored`
// → `thread ... has overflowed its stack` / SIGABRT. The reference raises
// a positioned ParseError (Python suite: 13/13 OK).
#[test]
#[ignore = "rust bug: deep unary chain overflows the stack (process abort)"]
fn deep_unary_chains_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!("let a = {}true;", "!".repeat(2000)));
}

#[test]
fn recovery_mode_records_the_depth_error_once() {
    let source = format!("let a = {}1{};", "(".repeat(500), ")".repeat(500));
    let errors = recovery(&source);
    let depth_count = errors
        .iter()
        .filter(|(_, _, message)| message.contains("Program is nested too deeply to parse"))
        .count();
    assert_eq!(depth_count, 1, "errors: {errors:?}");
}

// rust bug: the reference lexer raises LexError "Template literals are
// nested too deeply" for `x{`y`×1500; the Rust lexer has no
// template-nesting depth limit — verified: `tokenize()` returns `Ok`
// with one giant `TemplateString` token swallowing all 1500 levels.
#[test]
#[ignore = "rust bug: no template-nesting depth limit in the lexer"]
fn nested_templates_report_a_lexical_diagnostic() {
    let source = format!(
        "let a = `x{}1{}`;",
        "{`y".repeat(1500),
        "}`".repeat(1500)
    );
    let options = LexerOptions {
        source_name: Some("edge.x".into()),
        ..LexerOptions::default()
    };
    let error = Lexer::with_options(&source, options)
        .tokenize()
        .expect_err("expected a lex error");
    assert_eq!(error.message, "Template literals are nested too deeply");
    assert_eq!(error.line, 1);
    assert!(error.column > 1, "column {} should be > 1", error.column);
}

// ── LegalDeepProgramsTests ───────────────────────────────────────────

#[test]
fn deeply_nested_blocks_still_parse() {
    let source = format!(
        "function main() {{{}let a = 1;{}}}",
        "{ ".repeat(200),
        " }".repeat(200)
    );
    let program = strict(&source).expect("nested blocks should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn moderately_nested_expressions_still_parse() {
    let source = format!("let a = {}1{};", "(".repeat(250), ")".repeat(250));
    let program = strict(&source).expect("moderate parens should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn long_unary_chains_still_parse() {
    let source = format!("let a = {}true;", "!".repeat(500));
    let program = strict(&source).expect("500 unary nots should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn chained_ternaries_still_parse() {
    let source = format!("let a = {}c;", "a ? b : ".repeat(100));
    let program = strict(&source).expect("chained ternaries should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn one_hundred_thousand_character_line_parses() {
    // Exact reference input: `"let a = " + " + ".join(["1"] * 20000) + ";"`.
    let source = format!("let a = {};", ["1"].repeat(20000).join(" + "));
    let program = strict(&source).expect("long line should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn nested_templates_still_parse() {
    let program = strict("let a = `x{ `y{ `z{1}` }` }z`;")
        .expect("nested templates should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn crlf_tabs_and_byte_order_mark_still_parse() {
    let program = strict("\u{feff}function main() {\r\n\tlet a = 1;\r\n}\r\n")
        .expect("CRLF + tabs + BOM should parse");
    assert_eq!(program.declarations.len(), 1);
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - rust bug: deep unary chain (`!`×2000) aborts via stack overflow
//   (SIGABRT) instead of a positioned depth diagnostic — repro:
//   `let a = ` + `!`*2000 + `true;` through `parse_str`. Verified
//   against the Python reference, which raises
//   "Program is nested too deeply to parse" at 1:1009. Test
//   `deep_unary_chains_report_a_positioned_diagnostic` is `#[ignore]`d;
//   the same bug is `#[ignore]`d in `parse_diagnostics.rs`.
// - rust bug: the lexer has no template-nesting depth limit — repro:
//   `let a = ` + `{`y`*1500 + `1` + `}`y`*1500 + `;` through
//   `Lexer::tokenize` returns `Ok` (one giant TemplateString token)
//   where the reference raises LexError "Template literals are nested
//   too deeply" at 1:>1. Test
//   `nested_templates_report_a_lexical_diagnostic` is `#[ignore]`d; also
//   `#[ignore]`d in `parse_diagnostics.rs`.
// - Skipped for typecheck (PORT_GAPS.md): none — this suite is entirely
//   parser/lexer level (0 of 13 tests are typecheck-only).
// - Note: `parse_diagnostics.rs` carries duplicate copies of these 13
//   cases (its owner absorbed the file); kept here as the dedicated
//   port the brief asked for — dedupe there if counts need it.
