//! End-to-end tests for the embedding API (`x_lang::api`): the same
//! pipeline the playground's WASM worker drives.

use x_lang::api::{self, FilePair, run_files};

fn single(source: &str) -> Vec<FilePair> {
    vec![("main.x".to_string(), source.to_string())]
}

fn run(source: &str) -> api::RunResult {
    run_files(&single(source), Some("main.x"))
}

#[test]
fn hello_world_prints_and_succeeds() {
    let result = run("print(\"Hello, World!\")");
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["Hello, World!".to_string()]);
    assert!(result.errors.is_empty());
}

#[test]
fn print_joins_arguments_with_spaces() {
    let result = run("print(\"a\", 1, true)");
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["a 1 true".to_string()]);
}

#[test]
fn auto_main_runs_when_only_declarations_exist() {
    let source = "string function greet() {\n    return \"hi\";\n}\nprint(greet());";
    let result = run(source);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["hi".to_string()]);
}

#[test]
fn parse_errors_carry_kind_position_and_file() {
    let result = run("let x = ;");
    assert!(!result.ok);
    assert_eq!(result.output, [] as [String; 0]);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.kind, "parse");
    assert_eq!(error.line, Some(1));
    assert!(error.column.unwrap_or(0) >= 1, "column: {:?}", error.column);
    assert_eq!(error.file.as_deref(), Some("main.x"));
    assert_ne!(error.message, "");
}

#[test]
fn lex_errors_report_kind_lex() {
    let result = run("print(\"unterminated");
    assert!(!result.ok);
    // The reference loader recovers the lexer and keeps parsing, so the
    // unterminated string and the unclosed call are both reported.
    assert_eq!(result.errors.len(), 2, "{:?}", result.errors);
    assert_eq!(result.errors[0].kind, "lex");
    assert_eq!(result.errors[1].kind, "parse");
    assert_eq!(result.errors[0].file.as_deref(), Some("main.x"));
    assert_eq!(result.errors[1].file.as_deref(), Some("main.x"));
}

#[test]
fn uncaught_exceptions_become_runtime_errors() {
    let source = "throw \"boom\";";
    let result = run(source);
    assert!(!result.ok);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.kind, "runtime");
    assert!(error.message.contains("boom"), "message: {}", error.message);
    assert_eq!(error.line, Some(1));
    assert_eq!(error.file.as_deref(), Some("main.x"));
}

#[test]
fn output_before_a_crash_is_preserved() {
    let source = "print(\"before\");\nthrow \"boom\";";
    let result = run(source);
    assert!(!result.ok);
    assert_eq!(result.output, vec!["before".to_string()]);
}

#[test]
fn empty_file_list_is_rejected() {
    let result = run_files(&[], None);
    assert!(!result.ok);
    assert_eq!(result.errors[0].kind, "internal");
    assert_eq!(result.errors[0].message, "files must be a non-empty list");
}

#[test]
fn too_many_files_are_rejected() {
    let files: Vec<FilePair> = (0..6)
        .map(|index| (format!("f{index}.x"), String::new()))
        .collect();
    let result = run_files(&files, None);
    assert!(!result.ok);
    assert_eq!(result.errors[0].message, "At most 5 files are allowed");
}

#[test]
fn duplicate_names_after_normalization_are_rejected() {
    let files = vec![
        ("main.x".to_string(), "print(1);".to_string()),
        ("main".to_string(), "print(2);".to_string()),
    ];
    let result = run_files(&files, None);
    assert!(!result.ok);
    assert_eq!(result.errors[0].message, "Duplicate file name 'main.x'");
}

#[test]
fn oversized_files_are_rejected() {
    let files = vec![("main.x".to_string(), "x".repeat(api::MAX_FILE_BYTES + 1))];
    let result = run_files(&files, None);
    assert!(!result.ok);
    assert!(
        result.errors[0]
            .message
            .contains("too large (max 64000 bytes)"),
        "message: {}",
        result.errors[0].message
    );
}

#[test]
fn entry_falls_back_to_main_x_then_first_file() {
    // main.x present but another entry requested and missing → main.x wins.
    let files = vec![
        ("util.x".to_string(), "print(\"util\");".to_string()),
        ("main.x".to_string(), "print(\"main\");".to_string()),
    ];
    let result = run_files(&files, Some("missing.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["main".to_string()]);

    // No main.x → the first file runs.
    let files = vec![("a.x".to_string(), "print(\"a\");".to_string())];
    let result = run_files(&files, Some("missing.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["a".to_string()]);
}

#[test]
fn multi_file_project_resolves_cross_file_references() {
    // The playground's shipped "Multi-file project" example: `import`
    // bindings are not linked yet, so declarations merge into one program.
    let files = vec![
        (
            "main.x".to_string(),
            "import util.greet;\n\nprint(greet(\"Ada\"));".to_string(),
        ),
        (
            "util.x".to_string(),
            "export string function greet(string name) {\n    return `Hello, {name}!`;\n}"
                .to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["Hello, Ada!".to_string()]);
}

#[test]
fn parse_error_in_a_secondary_file_names_that_file() {
    let files = vec![
        ("main.x".to_string(), "print(1);".to_string()),
        ("util.x".to_string(), "let = ;".to_string()),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(!result.ok);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].kind, "parse");
    assert_eq!(result.errors[0].file.as_deref(), Some("util.x"));
}

#[test]
fn format_rewrites_source_into_canonical_style() {
    let result = api::format_source("let  x=1;", "main.x");
    assert!(result.ok, "error: {:?}", result.error);
    assert_eq!(result.source, "let x = 1;\n");
    assert_eq!(result.error, None);
}

#[test]
fn format_is_idempotent() {
    let once = api::format_source(
        "function  f( int a ,int b ){\nlet sum=a+b;\nreturn sum;\n}\n",
        "main.x",
    );
    assert!(once.ok, "error: {:?}", once.error);
    let twice = api::format_source(&once.source, "main.x");
    assert!(twice.ok);
    assert_eq!(twice.source, once.source);
}

#[test]
fn format_reports_syntax_errors_without_touching_source() {
    let source = "let x = ;";
    let result = api::format_source(source, "main.x");
    assert!(!result.ok);
    assert_eq!(result.source, source);
    let error = result.error.as_deref().unwrap_or("");
    assert!(error.contains("line 1"), "error: {error}");
    assert!(error.contains("column"), "error: {error}");
}

#[test]
fn run_result_json_has_the_playground_shape() {
    let result = run("print(\"a\\nb\");");
    assert!(result.ok, "errors: {:?}", result.errors);
    let json = api::run_result_json(&result);
    assert!(json.contains("\"ok\":true"), "{json}");
    assert!(json.contains("\"output\":[\"a\\nb\"]"), "{json}");
    assert!(json.contains("\"errors\":[]"), "{json}");
    assert!(json.contains("\"durationMs\":0"), "{json}");
}

#[test]
fn run_result_json_encodes_error_positions() {
    let result = run("let x = ;");
    let json = api::run_result_json(&result);
    assert!(json.contains("\"ok\":false"), "{json}");
    assert!(json.contains("\"kind\":\"parse\""), "{json}");
    assert!(json.contains("\"line\":1"), "{json}");
    assert!(json.contains("\"file\":\"main.x\""), "{json}");
    assert!(json.contains("\"notes\":[]"), "{json}");
    // Parse errors underline the offending token (inclusive end columns).
    assert!(json.contains("\"endLine\":1"), "{json}");
    assert!(json.contains("\"endColumn\":9"), "{json}");
}

#[test]
fn format_result_json_keeps_the_source_on_failure() {
    let result = api::format_source("let x = ;", "main.x");
    let json = api::format_result_json(&result);
    assert!(
        json.starts_with("{\"ok\":false,\"source\":\"let x = ;\""),
        "{json}"
    );
    assert!(json.contains("\"error\":"), "{json}");
    assert!(!json.contains("not available"), "{json}");
}

#[test]
fn integer_main_return_becomes_exit_code() {
    let result = run("int function main() {\n    return 42;\n}");
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.exit_code, Some(42));
}

#[test]
fn void_main_yields_no_exit_code() {
    let result = run("void function main() {\n    print(\"x\");\n}");
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.exit_code, None);
}

#[test]
fn program_args_reach_the_args_global() {
    let source =
        "int function main() {\n    print(args.length);\n    print(args[0]);\n    return 0;\n}";
    let files = single(source);
    let result = api::run_files_with(&files, Some("main.x"), &["a".into(), "b".into()], false);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["2".to_string(), "a".to_string()]);
    assert_eq!(result.exit_code, Some(0));
}

#[test]
fn playground_entry_point_still_sees_empty_args() {
    let source = "print(args.length)";
    let result = run(source);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["0".to_string()]);
    assert_eq!(result.exit_code, None);
}

#[test]
fn runtime_error_in_an_imported_file_names_that_file() {
    let files = vec![
        (
            "main.x".to_string(),
            "import util.boom\nvoid function main(){ boom() }\n".to_string(),
        ),
        (
            "util.x".to_string(),
            "export void function boom(){\nlet x = {a:1}\nprint(x.p)\n}\n".to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.kind, "runtime");
    // The caret must name and underline the file the code came from,
    // not the entry file (whose line 3 is unrelated text).
    assert_eq!(error.file.as_deref(), Some("util.x"));
    assert_eq!(error.line, Some(3));
    assert_eq!(error.column, Some(7));
    assert!(
        error.message.contains("Object has no field 'p'"),
        "{}",
        error.message
    );
}

#[test]
fn compile_error_in_an_imported_file_names_that_file() {
    let files = vec![
        (
            "main.x".to_string(),
            "import dup.thing\nvoid function main(){ thing() }\n".to_string(),
        ),
        (
            "dup.x".to_string(),
            "export void function thing(){\nlet a = 1\nlet a = 2\nprint(a)\n}\n".to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    // Duplicate `let` is caught by the VM's InitLocal, so the kind is
    // runtime — but the file must still be the imported one.
    assert_eq!(error.kind, "runtime");
    assert_eq!(error.file.as_deref(), Some("dup.x"));
    assert_eq!(error.line, Some(3));
    assert!(
        error.message.contains("'a' is already declared"),
        "{}",
        error.message
    );
}

#[test]
fn delete_errors_underline_the_target_not_the_call() {
    let result = run("let o = {};\ndelete(o.a);");
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.line, Some(2));
    assert_eq!(error.column, Some(8));
    assert_eq!(error.end_line, Some(2));
    assert_eq!(error.end_column, Some(10));
    assert!(
        error.message.contains("Cannot delete key a"),
        "{}",
        error.message
    );
}

#[test]
fn optional_chain_errors_underline_the_base_expression() {
    // The reference never re-locates during segment evaluation, so the
    // caret sits on `o2`, not the whole `o2?[true]` chain.
    let result = run("let o2 = {};\nprint(o2?[true]);");
    assert!(!result.ok, "{:?}", result.errors);
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.line, Some(2));
    assert_eq!(error.column, Some(7));
    assert_eq!(error.end_line, Some(2));
    assert_eq!(error.end_column, Some(8));
    assert!(
        error.message.contains("object keys must be strings"),
        "{}",
        error.message
    );
}

#[test]
fn check_files_reports_parse_errors_without_running() {
    let files = single("print(\"not executed\");\nlet x = ;");
    let result = api::check_files(&files, Some("main.x"));
    assert!(!result.ok);
    assert!(result.output.is_empty(), "output: {:?}", result.output);
    assert_eq!(result.errors[0].kind, "parse");
}

#[test]
fn check_files_accepts_valid_source_without_output() {
    let files = single("print(\"not executed\");");
    let result = api::check_files(&files, Some("main.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, [] as [String; 0]);
    assert!(result.errors.is_empty());
}
