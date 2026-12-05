//! Regression tests for the parser/lexer half of issue #35.
//!
//! Every assertion here was probed against the Python reference in
//! `/tmp/opencode/xpy` first (`(cd /tmp/opencode/xpy && python3 -m xlang
//! <file.x>)`) and only then pinned, so the expected values are the
//! reference's, not the Rust implementation's.

use x_lang::lexer::{Lexer, LexerOptions};
use x_lang::parser::{Parser, ParserOptions, parse_str};

/// Recover-mode parse errors as `(message, line, column)`, mirroring the
/// reference CLI (`ModuleLoader(..., recover_errors=True)`).
fn recovery_errors(source: &str) -> Vec<(String, u32, u32)> {
    let lexer_options = LexerOptions {
        source_name: Some("bugs.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let tokens = Lexer::with_options(source, lexer_options)
        .tokenize()
        .expect("lex");
    let options = ParserOptions {
        source_name: Some("bugs.x".into()),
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
                error.message.clone(),
                error.span.start.line,
                error.span.start.column,
            )
        })
        .collect()
}

// ── 1. Speculative arrow-parameter candidates ───────────────────────────

/// `print(({ a: 7 }))`: the reference tries `{ a: 7 }` as an arrow-parameter
/// list, discards the candidate, and still reports the diagnostic it saw
/// while trying (recovery mode never rewinds `errors`).  Both the reference
/// CLI and `xrs` report exactly `Expected a name` at column 13.
#[test]
fn speculative_arrow_candidate_reports_the_reference_diagnostic() {
    assert_eq!(
        recovery_errors("print(({ a: 7 }))"),
        vec![("Expected a name".to_string(), 1, 13)]
    );
}

#[test]
fn speculative_arrow_candidates_in_larger_calls_match_too() {
    // `(message, line, column)` straight off `python3 -m xlang`.
    for (source, column) in [
        ("let x = ({ a: 7 });", 15),
        ("({ a: 7 })", 7),
        ("f(({ a: 7 }))", 9),
        ("print(({ a: 7 }), 1)", 13),
        ("print(({ a: 7 }) + 1)", 13),
        ("if (({ a: 7 })) { }", 11),
        ("print(({ 200: 7 }))", 10),
        ("print(({ a: 7 }) => 1)", 13),
    ] {
        assert_eq!(
            recovery_errors(source),
            vec![("Expected a name".to_string(), 1, column)],
            "{source}"
        );
    }
}

// ── 2. Deep unary chains ────────────────────────────────────────────────

/// The reference raises a positioned `ParseError`; the Rust parser used to
/// recurse until the 2 MiB test-thread stack died with
/// `fatal runtime error: stack overflow, aborting`, killing the process
/// instead of reporting anything.
#[test]
fn deep_unary_chain_reports_a_depth_error_instead_of_overflowing() {
    let source = format!("let a = {}true;", "!".repeat(2000));
    let error = parse_str(&source, ParserOptions::default())
        .expect_err("a 2000-deep prefix chain must be rejected");
    assert_eq!(error.message, "Program is nested too deeply to parse");
    assert_eq!(error.span.start.line, 1);
    assert!(
        error.span.start.column > 1,
        "column {} should be > 1",
        error.span.start.column
    );
}

#[test]
fn deep_minus_and_mixed_chains_report_a_depth_error_too() {
    for source in [
        format!("let a = {}true;", "- ".repeat(1500)),
        format!("let a = {}true;", "!!-".repeat(1500)),
    ] {
        let error = parse_str(&source, ParserOptions::default())
            .expect_err("a deep prefix chain must be rejected");
        assert_eq!(error.message, "Program is nested too deeply to parse");
        assert_eq!(error.span.start.line, 1);
        assert!(error.span.start.column > 1, "{source:.40}");
    }
}

/// Chains the reference accepts must keep parsing — the depth guard must not
/// fire early.  These exact sources were checked against `python3 -m xlang`.
#[test]
fn moderately_deep_unary_chains_still_parse() {
    for source in [
        "print(!!!!!true)",
        "print(!!!!!false)",
        "print(- - -5)",
        "print(!!-5)",
        "print(!!!- -5)",
        "print(!!+!!true)",
        "print(!!-+!true)",
        "print(- - - - - - - - - -10)",
        "print(!!!!!!!!!!!!!!!!!!!!!!true)",
        "print(-(-(-(-(-(-(-(-(-(-1))))))))))",
        "let a = true;",
    ] {
        let program = parse_str(source, ParserOptions::default())
            .unwrap_or_else(|error| panic!("{source}: {error}"));
        assert_eq!(program.declarations.len(), 1, "{source}");
    }
    // Well inside the budget on both sides.
    let source = format!("let a = {}true;", "!".repeat(900));
    assert!(parse_str(&source, ParserOptions::default()).is_ok());
}

// ── 3. Template-nesting guard ───────────────────────────────────────────

/// The reference lexer walks nested templates with mutual recursion and lets
/// its recursion limit abort the scan; the Rust lexer was iterative with no
/// budget at all, so it accepted all 1500 levels as one template token.
#[test]
fn template_nesting_over_the_reference_limit_is_a_lex_error() {
    let source = format!("let a = `x{}1{}`;", "{`y".repeat(1500), "}`".repeat(1500));
    let error = Lexer::with_options(
        &source,
        LexerOptions {
            source_name: Some("edge.x".into()),
            ..LexerOptions::default()
        },
    )
    .tokenize()
    .expect_err("the reference raises LexError here");
    assert_eq!(error.message, "Template literals are nested too deeply");
    assert_eq!(error.line, 1);
    assert!(error.column > 1, "column {} should be > 1", error.column);
}

/// Exact boundary probed on the reference's direct lexer: `n = 498` trips the
/// nesting limit, `n = 497` does not.
#[test]
fn template_nesting_boundary_matches_the_reference() {
    let lex = |n: usize| {
        let source = format!("let a = `x{}1{}`;", "{`y".repeat(n), "}`".repeat(n));
        Lexer::with_options(
            &source,
            LexerOptions {
                source_name: Some("edge.x".into()),
                ..LexerOptions::default()
            },
        )
        .tokenize()
    };
    let error = lex(498).expect_err("498 nested templates exceed the budget");
    assert_eq!(error.message, "Template literals are nested too deeply");
    assert_eq!((error.line, error.column), (1, 11));
    // 497 stays under the budget: no *nesting* diagnostic.
    assert!(
        lex(497)
            .expect("497 nested templates must lex")
            .iter()
            .all(|token| token.value != "Template literals are nested too deeply"),
    );
}

/// Legal nesting must keep working after the guard went in.
#[test]
fn shallow_nested_templates_still_lex_and_parse() {
    for source in [
        "let a = `x{ `y{ `z{1}` }` }z`;",
        "let a = `escaped {{name}} and {1}`;",
        "let a = `x{ `y{1}` }z`;",
        "print(`a{ \"}\" }`)",
        "print(`a{ /* } */ 1 }`)",
    ] {
        let lexer_options = LexerOptions {
            source_name: Some("bugs.x".into()),
            ..LexerOptions::default()
        };
        Lexer::with_options(source, lexer_options)
            .tokenize()
            .unwrap_or_else(|error| panic!("{source}: {error}"));
        parse_str(source, ParserOptions::default())
            .unwrap_or_else(|error| panic!("{source}: {error}"));
    }
}

// ── 4. Nested class declarations ────────────────────────────────────────

/// Parity cases: these behave identically on `python3 -m xlang` and `xrs`.
#[test]
fn nested_class_parsing_matches_the_reference() {
    // Accepted by both, no diagnostic.
    for source in [
        "class A { class B { } }",
        "class A { class B { } class C { } }",
        "class A { enum E { X } }",
    ] {
        parse_str(source, ParserOptions::default())
            .unwrap_or_else(|error| panic!("{source}: {error}"));
    }
    // Rejected by both, same message.
    for (source, message) in [
        (
            "class A { class B { m() { return 7; } } }",
            "Expected a member name",
        ),
        (
            "class A { m() { class Inner { } } }",
            "Expected a member name",
        ),
        ("class A { let x = 1; }", "Expected a name"),
        (
            "function f() { class A { } }",
            "Unexpected token 'class'; expected an expression",
        ),
    ] {
        let error = parse_str(source, ParserOptions::default())
            .expect_err("the reference rejects this too");
        assert_eq!(error.message, message, "{source}");
    }
}

/// A nested class should become a member of the outer class, exactly as the
/// reference binds `A.B`.
///
/// Not yet implemented: `src/parser/declaration.rs` `class_member()` drops a
/// nested `class`/`enum` by returning `Ok(None)`, and closing the gap needs a
/// new `ClassMemberKind` variant plus a matching arm in `src/compiler.rs`
/// (`compile_class`), which this task does not own.
#[test]
#[ignore = "rust bug: nested class is not bound on the outer class (needs src/compiler.rs)"]
fn nested_class_is_visible_on_the_outer_class() {
    let source = "class A { class B { } }\nlet b = A.B;\nprint(b);";
    let program =
        parse_str(source, ParserOptions::default()).expect("the reference parses and runs this");
    assert_eq!(program.declarations.len(), 2);
}

// ── 5. Known-open divergences kept visible ──────────────────────────────

/// The reference's lexer records *nothing* for an interpolation that runs
/// out of input in recovery mode (its parser is the sole reporter); the Rust
/// lexer records it (locked in by `tests/parse_diagnostics.rs`) *and* the
/// Rust parser records it, so `xrs` prints the diagnostic twice where
/// `python3 -m xlang` prints it once.
#[test]
#[ignore = "rust bug: lexer and parser both report 'Unterminated template interpolation'"]
fn unterminated_interpolation_is_reported_once() {
    let errors = recovery_errors("let t = `abc ${1 + 2");
    assert_eq!(
        errors,
        vec![("Unterminated template interpolation".to_string(), 1, 15)],
        "reference reports exactly one diagnostic"
    );
}
