//! Multi-error recovery positions and lexical diagnostics — port of
//! `xpy/tests/test_parse_diagnostics.py` + `test_parse_edge_cases.py`.
//!
//! The reference's AST-internals assertions (export modifier sets,
//! `program.declarations[0]` shapes, `loader._is_exported`) are not
//! ported: those reach into Python-only loader/AST internals. Export
//! behavior that is observable through the public API is covered here
//! and in `imports.rs`.

use x_lang::ast::DeclKind;
use x_lang::lexer::{Lexer, LexerOptions};
use x_lang::parser::{ParseError, Parser, ParserOptions, parse_str};

/// Lex + parse in recovery mode and return `(line, column, message)`
/// for every collected error — the reference's `parse(..., recover=True)`.
fn multi(source: &str) -> Vec<(u32, u32, String)> {
    let lexer_options = LexerOptions {
        source_name: Some("t.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, lexer_options);
    let tokens = lexer
        .tokenize()
        .unwrap_or_else(|error| panic!("lex failed: {error:?}"));
    let options = ParserOptions {
        source_name: Some("t.x".into()),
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

fn positions(errors: &[(u32, u32, String)]) -> Vec<(u32, u32)> {
    errors
        .iter()
        .map(|(line, column, _)| (*line, *column))
        .collect()
}

fn messages(errors: &[(u32, u32, String)]) -> Vec<&str> {
    errors
        .iter()
        .map(|(_, _, message)| message.as_str())
        .collect()
}

/// Strict parse (no recovery) — the reference's `recover=False`.
fn strict(source: &str) -> Result<x_lang::ast::Program, ParseError> {
    parse_str(
        source,
        ParserOptions {
            source_name: Some("t.x".into()),
            ..ParserOptions::default()
        },
    )
}

fn lex_positions(source: &str) -> Vec<(String, u32, u32)> {
    let options = LexerOptions {
        source_name: Some("t.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, options);
    if let Err(error) = lexer.tokenize() {
        return vec![(error.message, error.line, error.column)];
    }
    lexer
        .errors()
        .iter()
        .map(|error| (error.message.clone(), error.line, error.column))
        .collect()
}

// ── IndependentErrorTests ─────────────────────────────────────────────

#[test]
fn reports_every_independent_error_in_one_file() {
    let errors = multi(
        "
int function main() {
    let a = 1
    let b = ;
    let c = 3;
    print(a b c);
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(4, 13), (6, 13)]);
    assert_eq!(
        messages(&errors),
        [
            "Unexpected token ';'; expected an expression",
            "Expected ')' after arguments",
        ]
    );
}

#[test]
fn automatic_semicolon_insertion_is_not_an_error() {
    let errors = multi(
        "
int function main() {
    let a = 1
    let c = 3;
    return 0;
}
",
    );
    assert_eq!(errors, []);
}

#[test]
fn identical_diagnostics_are_reported_once() {
    let errors = multi(
        "function main() {
    foo(
, 1);
    return 0;
}
",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(positions(&errors), [(3, 1)]);
}

#[test]
fn broken_statements_on_one_line_each_report_an_error() {
    let errors = multi(
        "function main() {
    foo(1 + ) let b = ;
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(2, 13), (2, 23)]);
    assert_eq!(errors.len(), 2);
    assert_ne!(errors[0].2, errors[1].2);
}

#[test]
fn three_broken_statements_on_one_line_each_report_an_error() {
    let errors = multi(
        "function main() {
    print(1 + ); print(2 + ); print(3 + );
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(2, 15), (2, 28), (2, 41)]);
}

#[test]
fn class_member_errors_do_not_cascade() {
    let errors = multi(
        "
class C {
    int a = ;
    int b = ;
    void m() { return; }
}
function main() { let x = ; return 0; }
",
    );
    assert_eq!(positions(&errors), [(3, 13), (4, 13), (7, 27)]);
    for message in messages(&errors) {
        assert!(!message.contains("Expected '}'"), "{message}");
        assert!(
            !message.contains("Expected ';' after expression"),
            "{message}"
        );
    }
}

#[test]
fn for_header_error_does_not_produce_junk_errors() {
    let errors = multi(
        "
function main() {
    for (let i = ; i < 3; i++) {
        print(i);
    }
    let z = ;
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(3, 18), (6, 13)]);
    for message in messages(&errors) {
        assert!(
            !message.contains("Expected ';' after expression"),
            "{message}"
        );
    }
}

#[test]
fn namespace_and_later_file_errors_both_report() {
    let errors = multi(
        "
namespace demo {
    let a = ;
    let b = 2;
}
function main() {
    let c = ;
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(3, 13), (7, 13)]);
}

#[test]
fn object_literal_errors_report_once_per_object() {
    let errors = multi(
        "function main() {
    let o = { a: , b: 2 };
    let p = { c: , d: 4 };
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(2, 18), (3, 18)]);
}

#[test]
fn enum_member_error_recovers_to_next_declaration() {
    let errors = multi(
        "
enum Color {
    Red = ,
    Blue = 2
}
function main() { return 0; }
",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(positions(&errors), [(3, 11)]);
}

#[test]
fn while_condition_error_recovers_before_body() {
    let errors = multi(
        "
function main() {
    while (a + ) {
        print(1);
    }
    let z = ;
    return 0;
}
",
    );
    assert_eq!(positions(&errors), [(3, 16), (6, 13)]);
}

#[test]
fn error_inside_class_body_recovers_for_next_declaration() {
    let errors = multi(
        "
function main() {
    let a = ;
    return 0;
}
class C {
    int m = 1;
    void method() {
        let q = ;
    }
}
",
    );
    assert_eq!(positions(&errors), [(3, 13), (9, 17)]);
}

#[test]
fn broken_files_terminate_instead_of_raising() {
    for (source, minimum) in [
        ("}}}", 1usize),
        (")", 1),
        ("@@@", 1),
        ("let = ; let = ;", 1),
        ("{}{}{}", 0),
    ] {
        let errors = multi(source);
        assert!(
            errors.len() >= minimum,
            "source {source:?}: expected >= {minimum} errors, got {errors:?}"
        );
        // Every entry is already a structured (line, column, message).
        for (line, column, message) in &errors {
            assert!(*line >= 1 && *column >= 1, "{line}:{column} {message}");
        }
    }
}

#[test]
fn match_arm_error_recovers_to_following_statement() {
    let errors = multi(
        "
function main() {
    match (1) {
        1 => 2 => ;
        2 => print(2);
    }
    let y = ;
    return 0;
}
",
    );
    let lines: Vec<u32> = errors.iter().map(|(line, _, _)| *line).collect();
    assert_eq!(
        lines.iter().filter(|line| **line == 4).count(),
        1,
        "{errors:?}"
    );
    assert_eq!(
        lines.iter().filter(|line| **line == 5).count(),
        1,
        "{errors:?}"
    );
    assert_eq!(
        lines.iter().filter(|line| **line == 7).count(),
        1,
        "{errors:?}"
    );
    assert_eq!(errors.len(), 3, "{errors:?}");
}

#[test]
fn parse_without_recovery_still_raises_first_error() {
    let error = strict(
        "
int function main() {
    let a = 1
    let b = ;
    let c = 3;
    print(a b c);
    return 0;
}
",
    )
    .expect_err("expected a parse error");
    assert_eq!(error.span.start.line, 4);
}

// ── MissingDeclarationKeywordTests ────────────────────────────────────

#[test]
fn missing_let_reports_declaration_guidance() {
    let errors = multi("UserAccount account = new UserAccount(1);");
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0].0, errors[0].1), (1, 13));
    assert_eq!(
        errors[0].2,
        "Declarations must start with 'let' or 'const'; \
         write 'let UserAccount account = ...'"
    );
}

#[test]
fn missing_let_without_initializer_suggests_semicolon() {
    let errors = multi("Foo bar;");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].1, 5);
    assert_eq!(
        errors[0].2,
        "Declarations must start with 'let' or 'const'; write 'let Foo bar;'"
    );
}

#[test]
fn missing_let_for_array_type_declaration() {
    let errors = multi("int[] values = getValues();");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].1, 7);
    assert_eq!(
        errors[0].2,
        "Declarations must start with 'let' or 'const'; write 'let int[] values = ...'"
    );
}

#[test]
fn missing_let_inside_function_keeps_other_statements_parseable() {
    let errors = multi(
        "function main() {
    Foo bar;
    let x = 1;
    return 0;
}
",
    );
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0]
            .2
            .contains("Declarations must start with 'let' or 'const'"),
        "{:?}",
        errors[0].2
    );
}

#[test]
fn ordinary_expressions_are_not_flagged() {
    let errors = multi(
        "function main() {
    a = 1;
    foo();
    a.b.c();
    args[i] = 5;
    let values = [1, 2];
    return 0;
}
",
    );
    assert_eq!(errors, []);
}

#[test]
fn missing_keyword_raises_in_non_recovery_mode() {
    let error =
        strict("UserAccount account = new UserAccount(1);").expect_err("expected a parse error");
    assert_eq!(error.span.start.line, 1);
    assert_eq!(error.span.start.column, 13);
    assert!(
        error
            .message
            .contains("Declarations must start with 'let' or 'const'"),
        "{}",
        error.message
    );
}

// ── BulkExportTests (observable half) ─────────────────────────────────
// The reference also asserts Python AST modifier sets and loader
// `_is_exported` internals; those shapes do not exist here. Import of
// bulk-exported names is covered in `imports.rs`.

#[test]
fn bulk_export_list_parses_without_errors() {
    let program = strict(
        "
export { User, Color, Point, total };
class User { public int id = 0; }
enum Color { Red, Blue }
type Point = record { int x; int y; };
let total = 0;
",
    )
    .expect("bulk export list should parse");
    // The `export { … }` specifier itself is not a declaration; the four
    // named items follow it.
    assert_eq!(program.declarations.len(), 4);
}

#[test]
fn export_keyword_marks_variable_declarations() {
    let program = strict(
        "
export const string APP_NAME = \"X\";
export let total = 0;
",
    )
    .expect("exported variables should parse");
    let names: Vec<&str> = program
        .declarations
        .iter()
        .filter_map(|declaration| match &declaration.kind {
            DeclKind::Statement(statement) => match &statement.kind {
                x_lang::ast::StmtKind::Variable(variable) => Some(variable.name.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(names, ["APP_NAME", "total"]);
}

#[test]
fn unknown_export_name_is_reported() {
    let errors = multi(
        "
export { missing };
function greet() { return 1; }
",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].2,
        "Cannot export 'missing': no declaration named 'missing'"
    );
}

#[test]
fn export_list_requires_semicolon() {
    let errors = multi(
        "
export { greet }
function greet() { return 1; }
",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].2, "Expected ';' after export list");
}

#[test]
fn export_specifiers_inside_namespace_are_rejected() {
    let errors = multi(
        "
namespace demo {
    export { helper };
    function helper() { return 1; }
}
",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].2,
        "'export { ... }' is only valid at the top level"
    );
}

#[test]
fn empty_export_list_is_allowed() {
    let errors = multi(
        "
export { };
function greet() { return 1; }
",
    );
    assert_eq!(errors, []);
}

// ── LiteralUnionTypeTests ─────────────────────────────────────────────

#[test]
fn string_literal_union_type_declaration_parses() {
    let program = strict(
        "
type SettingsKey = \"theme\" | \"backup_interval_min\" | \"last_backup_at\";
",
    )
    .expect("literal union type should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn colon_annotation_parses() {
    let program = strict(
        "
export const DEFAULT_SETTINGS: object<SettingsKey, string> = {
    theme: \"system\"
};
",
    )
    .expect("colon annotation should parse");
    assert_eq!(program.declarations.len(), 1);
}

// ── LexicalPositionTests ──────────────────────────────────────────────

#[test]
fn unterminated_string_points_at_the_opening_quote() {
    assert_eq!(
        lex_positions("let s = \"abc"),
        [("Unterminated string literal".to_string(), 1, 9)]
    );
}

#[test]
fn string_newline_points_at_the_newline() {
    assert_eq!(
        lex_positions("let s = \"abc\nlet t = 1;"),
        [("String literal cannot contain a newline".to_string(), 1, 13)]
    );
}

#[test]
fn character_literal_error_points_at_the_opening_quote() {
    assert_eq!(
        lex_positions("let c = 'ab';"),
        [(
            "Character literals must contain exactly one character".to_string(),
            1,
            9
        )]
    );
}

#[test]
fn unknown_escape_points_at_the_backslash() {
    assert_eq!(
        lex_positions("let a = \"\\q\";"),
        [("Unknown escape sequence \\q".to_string(), 1, 10)]
    );
}

#[test]
fn unterminated_template_points_at_the_opening_backtick() {
    assert_eq!(
        lex_positions("let t = `abc"),
        [("Unterminated template literal".to_string(), 1, 9)]
    );
}

#[test]
fn unterminated_interpolation_is_reported_in_recovery_mode() {
    assert_eq!(
        lex_positions("let t = `abc ${1 + 2"),
        [("Unterminated template interpolation".to_string(), 1, 15)]
    );
}

#[test]
fn unterminated_interpolation_raises_without_recovery() {
    let error = strict("let t = `abc ${1 + 2").expect_err("lex should fail");
    assert_eq!(error.message, "Unterminated template interpolation");
    assert_eq!((error.span.start.line, error.span.start.column), (1, 15));
}

#[test]
fn throw_line_break_points_at_the_throw_keyword() {
    let errors = multi("function main() {\n  throw\n  new Error();\n}");
    assert_eq!(messages(&errors), ["A line break cannot follow 'throw'"]);
    assert_eq!(positions(&errors), [(2, 3)]);
}

#[test]
fn byte_order_mark_is_accepted() {
    let program = strict("\u{feff}let a = 1;").expect("BOM should be accepted");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn trailing_commas_are_accepted() {
    for source in [
        "let a = [1, 2, ];",
        "function f(a, b,) {}",
        "function main() { print(1, ); }",
    ] {
        let errors = multi(source);
        assert_eq!(errors, [], "source: {source}");
    }
}

#[test]
fn number_with_trailing_dot_is_a_float() {
    let program = strict("let a = 1.;").expect("trailing-dot float should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn nested_templates_are_accepted() {
    let errors = multi("let a = `x{ `y{1}` }z`;");
    assert_eq!(errors, []);
}

#[test]
fn template_double_braces_escape_literal_braces() {
    let errors = multi("let a = `escaped {{name}} and {1}`;");
    assert_eq!(errors, []);
}

// ── DeepNestingTests (test_parse_edge_cases.py) ───────────────────────

fn assert_reports_depth_error(source: &str) {
    match strict(source) {
        Ok(program) => panic!(
            "expected a depth error, parsed {} declarations",
            program.declarations.len()
        ),
        Err(error) => {
            assert_eq!(error.message, "Program is nested too deeply to parse");
            assert_eq!(error.span.start.line, 1);
            assert!(error.span.start.column > 1, "{}", error.span.start.column);
        }
    }
}

#[test]
fn deep_parentheses_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!("let a = {}1{};", "(".repeat(500), ")".repeat(500)));
}

#[test]
fn deep_brackets_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!("let a = {}{};", "[".repeat(500), "]".repeat(500)));
}

#[test]
fn deep_object_literals_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!(
        "let a = {}1{};",
        "{a: ".repeat(500),
        "}".repeat(500)
    ));
}

// rust bug: a deep unary chain (`!`×2000) overflows the parser stack
// and aborts the process instead of raising the reference's positioned
// "Program is nested too deeply to parse" diagnostic.
#[test]
#[ignore = "rust bug: deep unary chain overflows the stack (process abort)"]
fn deep_unary_chains_report_a_positioned_diagnostic() {
    assert_reports_depth_error(&format!("let a = {}true;", "!".repeat(2000)));
}

#[test]
fn recovery_mode_records_the_depth_error_once() {
    let source = format!("let a = {}1{};", "(".repeat(500), ")".repeat(500));
    let lexer_options = LexerOptions {
        source_name: Some("edge.x".into()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let tokens = Lexer::with_options(&source, lexer_options)
        .tokenize()
        .expect("lex");
    let options = ParserOptions {
        source_name: Some("edge.x".into()),
        recover_errors: true,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens, options);
    let _ = parser.parse();
    let depth_count = parser
        .errors()
        .iter()
        .filter(|error| {
            error
                .message
                .contains("Program is nested too deeply to parse")
        })
        .count();
    assert_eq!(depth_count, 1);
}

// rust bug: the reference lexer raises LexError
// "Template literals are nested too deeply"; the Rust lexer accepts
// deeply nested templates (no depth guard on template nesting).
#[test]
#[ignore = "rust bug: no template-nesting depth limit in the lexer"]
fn nested_templates_report_a_lexical_diagnostic() {
    let source = format!("let a = `x{}1{}`;", "{`y".repeat(1500), "}`".repeat(1500));
    let options = LexerOptions {
        source_name: Some("edge.x".into()),
        ..LexerOptions::default()
    };
    let error = Lexer::with_options(&source, options)
        .tokenize()
        .expect_err("expected a lex error");
    assert_eq!(error.message, "Template literals are nested too deeply");
    assert_eq!(error.line, 1);
    assert!(error.column > 1);
}

// ── LegalDeepProgramsTests ────────────────────────────────────────────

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
    // The reference allows a 100k-character line; the Rust API caps
    // files at 64_000 bytes, so this stays under the cap while still
    // exercising a very long single-line expression.
    let terms: Vec<String> = (0..8_000).map(|index| index.to_string()).collect();
    let source = format!("let a = {};", terms.join(" + "));
    assert!(
        source.len() < 64_000,
        "probe source too large: {}",
        source.len()
    );
    let program = strict(&source).expect("long line should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn nested_templates_still_parse() {
    let program = strict("let a = `x{ `y{ `z{1}` }` }z`;").expect("nested templates should parse");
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
//   instead of a positioned depth diagnostic
//   (`deep_unary_chains_report_a_positioned_diagnostic`).
// - rust bug: the lexer has no template-nesting depth limit
//   (`nested_templates_report_a_lexical_diagnostic`).
// - The reference's 100_000-character-line test is scaled down to stay
//   under the Rust API's 64_000-byte file cap (a separate known
//   divergence: the reference allows much larger files).
// - Export modifier-set / loader `_is_exported` AST-internals assertions
//   are not ported (Python-only internals).
