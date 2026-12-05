//! End-to-end tests for the reference formatter port.

use x_lang::formatter::format_source;

fn formats(source: &str, expected: &str) {
    let formatted = format_source(source, Some("<test>"))
        .unwrap_or_else(|error| panic!("format failed: {}", error.user_message()));
    assert_eq!(formatted, expected, "source: {source:?}");
    // Formatting must be idempotent.
    let again = format_source(&formatted, Some("<test>"))
        .unwrap_or_else(|error| panic!("reformat failed: {}", error.user_message()));
    assert_eq!(again, expected, "not idempotent for: {source:?}");
}

#[test]
fn normalises_spacing_and_indentation() {
    formats(
        "function  f( int a ,int b ){\nlet sum=a+b;\nreturn sum;\n}\n",
        "function f(int a, int b) {\n  let sum = a + b;\n  return sum;\n}\n",
    );
}

#[test]
fn if_else_chain_stays_joined() {
    formats(
        "if(x){print(1);}else if(y){print(2);}else{print(3);}\n",
        "if (x) {\n  print(1);\n} else if (y) {\n  print(2);\n} else {\n  print(3);\n}\n",
    );
}

#[test]
fn for_header_semicolons_stay_inline() {
    formats(
        "for(let i=0;i<10;i++){print(i);}\n",
        "for (let i = 0; i < 10; i++) {\n  print(i);\n}\n",
    );
}

#[test]
fn object_literals_stay_inline() {
    formats(
        "let o={a:1,b:2};\nlet e={};\n",
        "let o = { a: 1, b: 2 };\nlet e = {};\n",
    );
}

#[test]
fn long_object_literals_break_with_trailing_commas() {
    formats(
        "function main() {\nlet config = {alpha: 1, beta: 2, gamma: 3, delta: 4, epsilon: 5, zeta: 6, eta: 7, theta: 8};\n}\n",
        "function main() {\n  let config = {\n    alpha: 1,\n    beta: 2,\n    gamma: 3,\n    delta: 4,\n    epsilon: 5,\n    zeta: 6,\n    eta: 7,\n    theta: 8,\n  };\n}\n",
    );
}

#[test]
fn nested_short_object_stays_inline_when_outer_breaks() {
    formats(
        "function main() {\nlet o = {point: {x: 1, y: 2}, name: \"somewhat long name to force the outer object over eighty columns\"};\n}\n",
        "function main() {\n  let o = {\n    point: { x: 1, y: 2 },\n    name: \"somewhat long name to force the outer object over eighty columns\",\n  };\n}\n",
    );
}

#[test]
fn object_inside_call_parens_breaks_with_joined_close() {
    formats(
        "function main() {\nreport({alpha: 1, beta: 2, gamma: 3, delta: 4, epsilon: 5, zeta: 6, eta: 7, theta: 8});\n}\n",
        "function main() {\n  report({\n    alpha: 1,\n    beta: 2,\n    gamma: 3,\n    delta: 4,\n    epsilon: 5,\n    zeta: 6,\n    eta: 7,\n    theta: 8,\n  });\n}\n",
    );
}

#[test]
fn object_with_line_comment_still_breaks() {
    formats(
        "function main() {\nlet b = {\n// note\nalpha: 1, beta: 2, gamma: 3, delta: 4, epsilon: 5, zeta: 6, eta: 7, theta: 8};\n}\n",
        "function main() {\n  let b = {\n    // note\n    alpha: 1,\n    beta: 2,\n    gamma: 3,\n    delta: 4,\n    epsilon: 5,\n    zeta: 6,\n    eta: 7,\n    theta: 8,\n  };\n}\n",
    );
}

#[test]
fn match_arm_patterns_never_break() {
    // The pattern alone exceeds 80 columns; it must stay on one line.
    let pattern =
        "{alpha: a, beta: b, gamma: c, delta: d, epsilon: e, zeta: f, eta: g, theta: h, iota: i}";
    let source = format!(
        "function main() {{\nlet value = {{alpha: 1}};\nmatch value {{ {pattern} => a, _ => 0 }}\n}}\n"
    );
    let formatted = format_source(&source, Some("<test>")).expect("format");
    let again = format_source(&formatted, Some("<test>")).expect("reformat");
    assert_eq!(again, formatted);
    let arm_lines: Vec<&str> = formatted
        .lines()
        .filter(|line| line.contains("=>"))
        .collect();
    assert_eq!(arm_lines.len(), 2, "{formatted}");
    let expected_pattern =
        "{ alpha: a, beta: b, gamma: c, delta: d, epsilon: e, zeta: f, eta: g, theta: h, iota: i }";
    assert!(arm_lines[0].contains(expected_pattern), "{}", arm_lines[0]);
    assert!(arm_lines[0].starts_with("    "), "{}", arm_lines[0]);
}

#[test]
fn arrays_keep_inner_spacing() {
    formats("let a=[1,  2,3];\n", "let a = [1, 2, 3];\n");
}

#[test]
fn strings_and_templates_are_preserved_verbatim() {
    formats(
        "let s = \"keep   spaces\\n\";\nlet t = `a ${1+2} b`;\n",
        "let s = \"keep   spaces\\n\";\nlet t = `a ${1+2} b`;\n",
    );
}

#[test]
fn line_comments_force_a_newline() {
    formats(
        "let x = 1; // note\nlet y = 2;\n",
        "let x = 1; // note\nlet y = 2;\n",
    );
}

#[test]
fn own_line_comments_and_blank_lines_survive() {
    formats("// header\n\nlet x = 1;\n", "// header\n\nlet x = 1;\n");
}

#[test]
fn trailing_comment_does_not_glue_to_next_statement() {
    formats(
        "import System.io.Console\n\n// Explains the module\nlet x = 1;\n",
        "import System.io.Console\n\n// Explains the module\nlet x = 1;\n",
    );
}

#[test]
fn asi_newlines_between_statements_are_kept() {
    formats(
        "function f() {\n  print(1)\n  print(2)\n}\n",
        "function f() {\n  print(1)\n  print(2)\n}\n",
    );
}

#[test]
fn switch_cases_use_blocks() {
    formats(
        "function p(int x){switch(x){case 1:{print(1);break;}default:{print(2);}}}\n",
        "function p(int x) {\n  switch (x) {\n    case 1: {\n      print(1);\n      break;\n    }\n    default: {\n      print(2);\n    }\n  }\n}\n",
    );
}

#[test]
fn match_arms_one_per_line() {
    formats(
        "let r = match (x) { 1 => \"a\", _ => \"b\" };\n",
        "let r = match (x) {\n  1 => \"a\",\n  _ => \"b\"\n};\n",
    );
}

#[test]
fn do_while_joins_while_to_the_closing_brace() {
    formats(
        "do{x++;}while(x<10);\n",
        "do {\n  x++;\n} while (x < 10);\n",
    );
}

#[test]
fn class_members_are_indented() {
    formats(
        "class P{int x;P(int x){this.x=x;}}\n",
        "class P {\n  int x;\n  P(int x) {\n    this.x = x;\n  }\n}\n",
    );
}

#[test]
fn unary_and_postfix_operators() {
    formats(
        "let n=-1;\nlet m=!flag;\nlet p=i++;\nlet q=++j;\n",
        "let n = -1;\nlet m = !flag;\nlet p = i++;\nlet q = ++j;\n",
    );
}

#[test]
fn ternary_keeps_spaces() {
    formats("let v=c?a:b;\n", "let v = c ? a : b;\n");
}

#[test]
fn optional_chain_has_no_spaces() {
    formats("let v = obj?.prop;\n", "let v = obj?.prop;\n");
}

#[test]
fn multiple_blank_lines_collapse_to_one() {
    formats(
        "let a = 1;\n\n\n\nlet b = 2;\n",
        "let a = 1;\n\nlet b = 2;\n",
    );
}

#[test]
fn trailing_whitespace_and_final_newline() {
    formats("let a = 1;   \n", "let a = 1;\n");
}

#[test]
fn empty_source_stays_empty() {
    assert_eq!(format_source("", Some("<test>")).unwrap(), "");
    assert_eq!(format_source("   \n\n", Some("<test>")).unwrap(), "");
}

#[test]
fn syntax_errors_are_reported_not_rewritten() {
    let error = format_source("let x = ;\n", Some("<test>")).unwrap_err();
    assert!(error.user_message().contains("line 1"), "{error:?}");
}

#[test]
fn lex_errors_are_reported() {
    let error = format_source("let s = \"unterminated\n", Some("<test>")).unwrap_err();
    let message = error.user_message();
    assert!(
        message.contains("line 1") || message.contains("column"),
        "{message}"
    );
}

#[test]
fn top_level_return_blocks_formatting() {
    let error = format_source("return 1;\n", Some("<test>")).unwrap_err();
    assert!(
        error
            .user_message()
            .contains("'return' is only valid inside a function"),
        "{error:?}"
    );
}

#[test]
fn carriage_returns_are_normalised() {
    formats("let a = 1;\r\nlet b = 2;\r\n", "let a = 1;\nlet b = 2;\n");
}

// ── ReturnOutsideFunctionTests (test_formatter.py) ────────────────────

fn parse_strict(source: &str) -> Result<x_lang::ast::Program, x_lang::parser::ParseError> {
    x_lang::parser::parse_str(
        source,
        x_lang::parser::ParserOptions {
            source_name: Some("<test>".into()),
            ..x_lang::parser::ParserOptions::default()
        },
    )
}

#[test]
fn top_level_return_is_rejected() {
    let error = parse_strict("return 1;").expect_err("top-level return should fail");
    assert!(
        error
            .message
            .contains("'return' is only valid inside a function"),
        "{}",
        error.message
    );
}

#[test]
fn return_inside_top_level_loop_is_rejected() {
    let error = parse_strict("while (true) { return 1; }").expect_err("loop return should fail");
    assert!(
        error
            .message
            .contains("'return' is only valid inside a function"),
        "{}",
        error.message
    );
}

#[test]
fn return_inside_function_is_accepted() {
    let program = parse_strict("function f() { return 1; }").expect("should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn return_inside_nested_function_is_accepted() {
    let program =
        parse_strict("function outer() { function inner() { return 1; } return inner(); }")
            .expect("should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn return_inside_method_is_accepted() {
    let program = parse_strict("class C { int m() { return 1; } }").expect("should parse");
    assert_eq!(program.declarations.len(), 1);
}

#[test]
fn return_inside_arrow_body_is_accepted() {
    let program = parse_strict("let f = (int x) => { return x; };").expect("should parse");
    assert_eq!(program.declarations.len(), 1);
}
