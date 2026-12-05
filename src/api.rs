//! Embedding entry points: run and format X source for hosts that do not
//! drive the pipeline themselves — the browser playground's WASM worker is
//! the primary consumer.
//!
//! [`run_files`] mirrors the reference playground's `run_files` result
//! shape (`ok`, `output`, `errors`, plus a `durationMs` slot the worker
//! fills in), and each error carries `kind`, `message`, `line`, `column`,
//! `file`, `notes`, `helps`, `endLine`, `endColumn` so `playground.js`
//! can render it exactly like the CLI diagnostic. JSON encoding lives in
//! this module because the crate is std-only (no serde).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::{
    self, ClassDecl, Decl, DeclKind, Expr, ExprKind, FunctionDecl, ImportDecl, ImportTarget,
    Pattern, Stmt, StmtKind, VarDecl,
};
use crate::compiler;
use crate::config;
use crate::diagnostics::{Diagnostic, Span};
use crate::lexer::{LexError, Lexer, LexerOptions};
use crate::parser::{ParseError, Parser, ParserOptions};
use crate::runtime::NativeHost;
use crate::vm::{self, Unwind, Vm};

/// Default entry file when the host does not name one.
pub const DEFAULT_ENTRY: &str = "main.x";
/// Upper bound on files in one playground project.
pub const MAX_FILES: usize = 5;
/// Upper bound on one file's size, in bytes.
pub const MAX_FILE_BYTES: usize = 64_000;

/// One error entry in a [`RunResult`], shaped for `playground.js`.
#[derive(Clone, Debug)]
pub struct ErrorItem {
    /// Coarse origin: `lex`, `parse`, `compile`, `runtime`, `internal`.
    pub kind: &'static str,
    /// Human-readable message, spelled as the CLI would render it.
    pub message: String,
    /// 1-based line, `None` when unknown.
    pub line: Option<u32>,
    /// 1-based column, `None` when unknown.
    pub column: Option<u32>,
    /// File the error points into; `None` lets the host fall back to the
    /// active editor file.
    pub file: Option<String>,
    /// `= note:` follow-up lines, in order (empty on every diagnostic the
    /// port emits today except `strict_typing`'s).
    pub notes: Vec<String>,
    /// `= help:` follow-up lines, in order.
    pub helps: Vec<String>,
    /// Inclusive end line (the reference's convention), when known.
    pub end_line: Option<u32>,
    /// Inclusive end column (the reference's convention), when known.
    pub end_column: Option<u32>,
}

/// Result of running a small multi-file project.
#[derive(Clone, Debug, Default)]
pub struct RunResult {
    /// True when the program ran to completion without errors.
    pub ok: bool,
    /// Lines the program printed, in order.
    pub output: Vec<String>,
    /// Errors that stopped the run (empty on success).
    pub errors: Vec<ErrorItem>,
    /// Integer `main` returned (the process exit code); `None` for a
    /// void/inferred-void `main` or when top-level statements ran instead
    /// of auto-calling `main` — hosts treat that as success (0).
    pub exit_code: Option<i64>,
}

/// Result of the formatter request.
#[derive(Clone, Debug)]
pub struct FormatResult {
    /// True when `source` was replaced by a canonical rendering.
    pub ok: bool,
    /// The (possibly unchanged) source to put back in the editor.
    pub source: String,
    /// Failure reason when `ok` is false.
    pub error: Option<String>,
}

/// One staged project file: `(name, content)`.
pub type FilePair = (String, String);

/// Execute a small multi-file project and report output/errors.
///
/// * `files` — `(name, content)` pairs; names are sanitized and at most
///   [`MAX_FILES`] entries of [`MAX_FILE_BYTES`] bytes each are accepted.
/// * `entry` — the file to treat as the program entry; when it is not in
///   `files`, `main.x` (else the first file) is used. The entry file runs
///   in full; files reached from it by `import` join the same program with
///   their declarations *and* top-level statements (the reference runs
///   each imported module once, in dependency order). Files never named
///   by an import contribute declarations only (the playground stages
///   files explicitly), and unresolvable imports are skipped silently.
///
/// Playground entry point: empty program `args`, no stdin.
#[must_use]
pub fn run_files(files: &[FilePair], entry: Option<&str>) -> RunResult {
    run_files_with(files, entry, &[], false)
}

/// Like [`run_files`], but seeds the program's `args` global and (when
/// `stdin` is true) lets `input()` read from the process stdin — the
/// CLI's `run` path.
#[must_use]
pub fn run_files_with(
    files: &[FilePair],
    entry: Option<&str>,
    args: &[String],
    stdin: bool,
) -> RunResult {
    run_files_with_config(files, entry, args, stdin, None)
}

/// Like [`run_files_with`], but with the project configuration the run
/// loads: `[features]` gates (`strict_typing`) and `[run].args` flow from
/// `config`. `None` means interpreter defaults, so `strict_typing` stays
/// off exactly as the language default spells it.
#[must_use]
pub fn run_files_with_config(
    files: &[FilePair],
    entry: Option<&str>,
    args: &[String],
    stdin: bool,
    config: Option<&config::Config>,
) -> RunResult {
    run_files_limited_stream_config(files, entry, args, stdin, MAX_FILES, None, config)
}

/// Lex and parse a small project without executing it.
///
/// This is the browser playground's `x check`: it reports every recoverable
/// lexer/parser error but never compiles or runs the program. Feature gates
/// from `config` are enforced exactly as they are during a run.
#[must_use]
pub fn check_files(files: &[FilePair], entry: Option<&str>) -> RunResult {
    check_files_with_config(files, entry, None)
}

/// Like [`check_files`], with project configuration for `[features]` gates.
#[must_use]
pub fn check_files_with_config(
    files: &[FilePair],
    entry: Option<&str>,
    config: Option<&config::Config>,
) -> RunResult {
    let mut result = RunResult::default();
    let Some(ordered) = prepare_files(files, entry, MAX_FILES, &mut result.errors) else {
        return result;
    };
    let features: BTreeMap<String, bool> = config
        .map(|config| config.features.iter().cloned().collect())
        .unwrap_or_default();
    for (name, content) in &ordered {
        match parse_file(name, content, &features) {
            ParseOutcome::Failed(errors) | ParseOutcome::Recovered(errors) => {
                result.errors.extend(errors);
            }
            ParseOutcome::Collected(_) => {}
        }
    }
    result.ok = result.errors.is_empty();
    result
}

/// Like [`run_files_with`], but with an explicit file-count ceiling.
/// The playground keeps [`MAX_FILES`]; the CLI raises it so multi-file
/// examples (banking, nested imports) can load their whole project.
#[must_use]
pub fn run_files_limited(
    files: &[FilePair],
    entry: Option<&str>,
    args: &[String],
    stdin: bool,
    max_files: usize,
) -> RunResult {
    run_files_limited_stream(files, entry, args, stdin, max_files, None)
}

/// Like [`run_files_limited`], but with an optional live output sink.
///
/// When `stream` is `Some`, every `print`/`write` is handed to the callback
/// as it runs (`newline` is true for a full `print` line, false for a partial
/// `write` such as an `input` prompt) and is **not** accumulated into
/// [`RunResult::output`] — an infinite program (e.g. a generator loop) can
/// stream forever without growing the result. When `stream` is `None`
/// behaviour matches [`run_files_limited`]: output is buffered and returned
/// in full once the program finishes.
pub fn run_files_limited_stream(
    files: &[FilePair],
    entry: Option<&str>,
    args: &[String],
    stdin: bool,
    max_files: usize,
    stream: Option<&mut dyn FnMut(&str, bool)>,
) -> RunResult {
    run_files_limited_stream_config(files, entry, args, stdin, max_files, stream, None)
}

/// The configurable pipeline behind every [`run_files*`] entry point.
///
/// `config` is the loaded `x.toml` (or `None` for interpreter defaults);
/// it decides whether the pre-execution [`crate::strict_typing`] and
/// [`crate::type_checker`] passes run after parsing and before compiling,
/// so type violations stop the program where the reference checks them.
#[allow(clippy::too_many_arguments)]
pub fn run_files_limited_stream_config(
    files: &[FilePair],
    entry: Option<&str>,
    args: &[String],
    stdin: bool,
    max_files: usize,
    stream: Option<&mut dyn FnMut(&str, bool)>,
    config: Option<&config::Config>,
) -> RunResult {
    let mut result = RunResult::default();

    let Some(ordered) = prepare_files(files, entry, max_files, &mut result.errors) else {
        return result;
    };

    let entry_name = ordered[0].0.clone();
    // `[features]` gates are enforced while parsing, so they must be
    // threaded into every file (imports included), not just the strict
    // type pass below. A missing key means enabled, hence the empty map
    // for the no-config (interpreter defaults) path.
    let features: BTreeMap<String, bool> = config
        .map(|config| config.features.iter().cloned().collect())
        .unwrap_or_default();
    let mut parsed: Vec<(String, Vec<Decl>)> = Vec::new();
    for (name, content) in &ordered {
        match parse_file(name, content, &features) {
            ParseOutcome::Failed(errors) => {
                result.errors.extend(errors);
                return result;
            }
            ParseOutcome::Collected(program) => {
                parsed.push((name.clone(), program.declarations));
            }
            // Keep going so one project can report every broken file,
            // then bail before compiling anything.
            ParseOutcome::Recovered(errors) => result.errors.extend(errors),
        }
    }
    if !result.errors.is_empty() {
        return result;
    }

    // Basename (sans `.x`) → index into `parsed`, for import resolution.
    let mut index: HashMap<String, usize> = HashMap::new();
    for (position, (name, _)) in parsed.iter().enumerate() {
        let base = name.strip_suffix(".x").unwrap_or(name);
        index.entry(base.to_string()).or_insert(position);
    }

    // Reference loader diagnostics, raised while resolving imports:
    // namespace-chain export boundaries and non-namespace hops, empty
    // wildcards, missing members, flatten collisions, and cycles.
    if !validate_imports(&parsed, &index, &mut result.errors) {
        return result;
    }

    // Merge like the reference loader: walking the entry in source order,
    // each local `import` splices the target file's contributing
    // declarations *at the import site* (depth-first, cycle-safe), so a
    // helper's top-level `const`s run before the importer's later
    // statements — Python executes imported modules at import time.
    // Files never named by an import still contribute afterwards (the
    // playground stages files explicitly).
    let mut visited: Vec<bool> = vec![false; parsed.len()];
    let mut selections: Vec<Option<HashSet<String>>> = vec![None; parsed.len()];
    collect_import_selections(
        0,
        &parsed,
        &index,
        &mut selections,
        &mut vec![false; parsed.len()],
    );
    let mut synthesized: HashSet<(String, String)> = HashSet::new();
    let mut declarations = Vec::new();
    splice_declarations(
        0,
        &parsed,
        &index,
        &mut visited,
        &selections,
        &mut declarations,
        true,
        true,
        &mut synthesized,
    );
    for position in 1..parsed.len() {
        splice_declarations(
            position,
            &parsed,
            &index,
            &mut visited,
            &selections,
            &mut declarations,
            false,
            false,
            &mut synthesized,
        );
    }

    // `[imports].default`: prepend the configured stdlib aliases, exactly
    // like a top-level `import System.x` line. Skip an alias the program
    // already imports.
    if let Some(config) = config {
        inject_default_imports(&mut declarations, &config.default_imports);
    }

    // Bind every statement-free `import` (System.* rebinds, local no-ops)
    // before any top-level code runs. Imports carrying an inline call keep
    // their position — the call is executable and must run where written.
    declarations.sort_by_key(|declaration| {
        !matches!(&declaration.kind, DeclKind::Import(import) if import.statement.is_none())
    });

    // `[features] strict_typing` — the reference's pre-execution type
    // check, which runs after the loader has merged every file and before
    // anything compiles or executes. `type_checker` gates it exactly like
    // `Interpreter._interpret_program` gates `_validate_declarations`.
    if let Some(config) = config {
        if config.enabled("type_checker") && config.enabled("strict_typing") {
            let strict_errors = crate::strict_typing::check(&declarations, &entry_name);
            if !strict_errors.is_empty() {
                result.errors.extend(strict_errors);
                return result;
            }
        }
        if config.enabled("type_checker") {
            let type_errors = crate::type_checker::check(&declarations, &entry_name);
            if !type_errors.is_empty() {
                result.errors.extend(type_errors);
                return result;
            }
        }
    }

    let bytecode = match compiler::compile(&ast::Program::new(declarations)) {
        Ok(program) => program,
        Err(diagnostic) => {
            result.errors.push(compile_error(&diagnostic, &entry_name));
            return result;
        }
    };

    let mut host = CaptureHost {
        output: Vec::new(),
        args: args.to_vec(),
        stdin,
        stream,
    };
    {
        let mut machine = Vm::new(&mut host);
        machine.install_builtins();
        machine.set_source_name(&entry_name);
        if config.is_some_and(|config| !config.enabled("type_checker")) {
            machine.set_runtime_type_checks(false);
        }
        match machine.run(&bytecode) {
            Err(unwind) => {
                // `System.process.exit(code)` surfaces as a typed SystemExit
                // error; the host turns it into the process exit code.
                if let Unwind::Fail(error) = &unwind {
                    if error.exception_name == "SystemExit" {
                        result.exit_code = Some(error.message.parse().unwrap_or(0));
                    } else {
                        result.errors.push(runtime_error(&unwind, &entry_name));
                    }
                } else {
                    result.errors.push(runtime_error(&unwind, &entry_name));
                }
            }
            Ok(returned) => {
                if let Some(crate::runtime::Value::Int(code)) = returned {
                    result.exit_code = Some(code);
                }
            }
        }
    }
    result.output = host.output;
    result.ok = result.errors.is_empty();
    result
}

/// Reformat `source` in canonical X style.
///
/// Runs the real lexer and parser first: invalid X is reported and the
/// original source is returned unchanged. On success `source` holds the
/// formatted text and `error` is `None`.
#[must_use]
pub fn format_source(source: &str, name: &str) -> FormatResult {
    match crate::formatter::format_source(source, Some(name)) {
        Ok(formatted) => FormatResult {
            ok: true,
            source: formatted,
            error: None,
        },
        Err(error) => FormatResult {
            ok: false,
            source: source.to_string(),
            error: Some(error.user_message()),
        },
    }
}

/// Encode a [`RunResult`] as the JSON document the worker returns.
#[must_use]
pub fn run_result_json(result: &RunResult) -> String {
    let mut out = String::new();
    out.push_str("{\"ok\":");
    out.push_str(if result.ok { "true" } else { "false" });
    out.push_str(",\"output\":[");
    for (index, line) in result.output.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_json_string(&mut out, line);
    }
    out.push_str("],\"errors\":[");
    for (index, error) in result.errors.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_error_json(&mut out, error);
    }
    // The worker overwrites this with its own wall-clock measurement.
    out.push_str("],\"durationMs\":0}");
    out
}

/// Encode a [`FormatResult`] as the JSON document the worker returns.
#[must_use]
pub fn format_result_json(result: &FormatResult) -> String {
    let mut out = String::new();
    out.push_str("{\"ok\":");
    out.push_str(if result.ok { "true" } else { "false" });
    out.push_str(",\"source\":");
    write_json_string(&mut out, &result.source);
    out.push_str(",\"error\":");
    match &result.error {
        Some(error) => write_json_string(&mut out, error),
        None => out.push_str("null"),
    }
    out.push('}');
    out
}

// ── project preparation ────────────────────────────────────────────────

/// Sanitize a host-supplied file name the way the reference does:
/// basename, path separators folded to `_`, alphanumeric/`._-` kept,
/// `main.x` as the fallback, truncated to 64 characters.
fn safe_filename(name: &str) -> String {
    let mut base = name.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    base = base.replace(['/', '\\'], "_");
    base = base
        .chars()
        .filter(|ch| ch.is_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    if base.is_empty() || base == "." || base == ".." {
        base = DEFAULT_ENTRY.to_string();
    }
    base.chars().take(64).collect()
}

/// Append the `.x` suffix when missing (case-sensitive, as the
/// reference's `str.endswith(".x")` is).
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn with_extension(name: String) -> String {
    if name.ends_with(".x") {
        name
    } else {
        format!("{name}.x")
    }
}

/// Validate, sanitize, and order the project files (entry first).
/// Returns `None` after pushing every problem into `errors`.
fn prepare_files(
    files: &[FilePair],
    entry: Option<&str>,
    max_files: usize,
    errors: &mut Vec<ErrorItem>,
) -> Option<Vec<FilePair>> {
    if files.is_empty() {
        errors.push(internal_error("files must be a non-empty list"));
        return None;
    }
    if files.len() > max_files {
        errors.push(internal_error(&format!(
            "At most {max_files} files are allowed"
        )));
        return None;
    }

    let mut cleaned: Vec<FilePair> = Vec::new();
    for (index, (name, content)) in files.iter().enumerate() {
        if name.trim().is_empty() {
            errors.push(internal_error(&format!("files[{index}].name is required")));
            continue;
        }
        let file_name = with_extension(safe_filename(name));
        if cleaned.iter().any(|(existing, _)| *existing == file_name) {
            errors.push(internal_error(&format!(
                "Duplicate file name '{file_name}'"
            )));
            continue;
        }
        if content.len() > MAX_FILE_BYTES {
            errors.push(internal_error(&format!(
                "File '{file_name}' is too large (max {MAX_FILE_BYTES} bytes)"
            )));
            continue;
        }
        cleaned.push((file_name, content.clone()));
    }
    if !errors.is_empty() {
        return None;
    }
    if cleaned.is_empty() {
        errors.push(internal_error("No valid files"));
        return None;
    }

    let wanted = with_extension(safe_filename(entry.unwrap_or(DEFAULT_ENTRY)));
    let entry_name = if cleaned.iter().any(|(name, _)| *name == wanted) {
        wanted
    } else if cleaned.iter().any(|(name, _)| name == DEFAULT_ENTRY) {
        DEFAULT_ENTRY.to_string()
    } else {
        cleaned[0].0.clone()
    };
    // Stable partition: the entry file first, everything else in order.
    cleaned.sort_by_key(|(name, _)| usize::from(*name != entry_name));
    Some(cleaned)
}

fn internal_error(message: &str) -> ErrorItem {
    ErrorItem {
        kind: "internal",
        message: message.to_string(),
        line: None,
        column: None,
        file: None,
        notes: Vec::new(),
        helps: Vec::new(),
        end_line: None,
        end_column: None,
    }
}

// ── per-file parse ─────────────────────────────────────────────────────

/// Whether a file **not reachable from the entry** still contributes its
/// top-level item to the merged program. Files reached by `import` join in
/// full (declarations and executable statements — the reference runs each
/// imported module once at `import`); unreachable staged files contribute
/// declarations and top-level `let`s only, so cross-file references
/// resolve without running anyone else's top-level code.
fn contributes(kind: &DeclKind) -> bool {
    match kind {
        DeclKind::Function(_)
        | DeclKind::Class(_)
        | DeclKind::Enum(_)
        | DeclKind::TypeAlias(_)
        | DeclKind::Namespace(_)
        | DeclKind::Package(_)
        | DeclKind::Import(_) => true,
        DeclKind::Statement(statement) => matches!(
            statement.kind,
            StmtKind::Variable(_) | StmtKind::Function(_) | StmtKind::Enum(_)
        ),
    }
}

/// `System` and `System.…` paths are stdlib — never resolved to a file.
fn is_stdlib_module(module_path: &str) -> bool {
    module_path == "System" || module_path.starts_with("System.")
}

/// Pre-pass over the import graph: which top-level exports each file must
/// contribute. A plain/wildcard import selects everything (`None`); a
/// member import selects just that name (namespace chains select the first
/// hop). Unions accumulate when one file is imported several ways.
fn collect_import_selections(
    position: usize,
    parsed: &[(String, Vec<Decl>)],
    index: &HashMap<String, usize>,
    selections: &mut [Option<HashSet<String>>],
    visiting: &mut [bool],
) {
    if visiting[position] {
        return;
    }
    visiting[position] = true;
    for declaration in &parsed[position].1 {
        let DeclKind::Import(import) = &declaration.kind else {
            continue;
        };
        for target in &import.targets {
            if is_stdlib_module(&target.path) {
                continue;
            }
            let Some((target_position, cut)) =
                resolve_import_prefix(&target.path, import.wildcard, index)
            else {
                continue;
            };
            let parts: Vec<&str> = target
                .path
                .split('.')
                .filter(|part| !part.is_empty())
                .collect();
            let remaining = &parts[cut..];
            let requested = if import.wildcard || remaining.is_empty() {
                None
            } else {
                Some(remaining[0].to_string())
            };
            match (&mut selections[target_position], requested.as_ref()) {
                (_, None) => selections[target_position] = None,
                (Some(names), Some(name)) => {
                    names.insert(name.clone());
                }
                (slot @ None, Some(name)) => {
                    let mut names = HashSet::new();
                    names.insert(name.clone());
                    *slot = Some(names);
                }
            }
            collect_import_selections(target_position, parsed, index, selections, visiting);
        }
    }
}

/// Closure of `seeds` over one module's declarations: a selected export
/// plus every module-local declaration it references (private helpers,
/// types, nested constants), so a member import never leaks unrelated
/// exports or unexported siblings.
fn collect_selected_declarations(
    declarations: &[Decl],
    seeds: &HashSet<String>,
    included: &mut HashSet<String>,
) {
    let by_name: HashMap<&str, &Decl> = declarations
        .iter()
        .filter_map(|declaration| decl_name(declaration).map(|name| (name, declaration)))
        .collect();
    let mut queue: Vec<String> = seeds.iter().cloned().collect();
    while let Some(name) = queue.pop() {
        if !included.insert(name.clone()) {
            continue;
        }
        let Some(declaration) = by_name.get(name.as_str()) else {
            continue;
        };
        let mut references = HashSet::new();
        collect_decl_references(declaration, &mut references);
        for reference in references {
            if by_name.contains_key(reference.as_str()) && !included.contains(&reference) {
                queue.push(reference);
            }
        }
    }
}

fn collect_type_references(text: &str, out: &mut HashSet<String>) {
    for word in text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
        if !word.is_empty() && !word.starts_with(|ch: char| ch.is_ascii_digit()) {
            out.insert(word.to_string());
        }
    }
}

fn collect_decl_references(declaration: &Decl, out: &mut HashSet<String>) {
    match &declaration.kind {
        DeclKind::Function(function) => collect_function_references(function, out),
        DeclKind::Class(class) => collect_class_references(class, out),
        DeclKind::Enum(item) => {
            for member in &item.members {
                if let Some(value) = &member.value {
                    collect_expr_references(value, out);
                }
            }
        }
        DeclKind::TypeAlias(alias) => collect_type_references(&alias.type_name, out),
        DeclKind::Namespace(namespace) => {
            for declaration in &namespace.declarations {
                collect_decl_references(declaration, out);
            }
        }
        DeclKind::Statement(statement) => collect_stmt_references(statement, out),
        DeclKind::Import(_) | DeclKind::Package(_) => {}
    }
}

fn collect_function_references(function: &FunctionDecl, out: &mut HashSet<String>) {
    for decorator in &function.decorators {
        collect_expr_references(decorator, out);
    }
    if let Some(return_type) = &function.return_type {
        collect_type_references(return_type, out);
    }
    for parameter in &function.parameters {
        if let Some(type_name) = &parameter.type_name {
            collect_type_references(type_name, out);
        }
        if let Some(default) = &parameter.default_value {
            collect_expr_references(default, out);
        }
    }
    for statement in &function.body {
        collect_stmt_references(statement, out);
    }
}

fn collect_class_references(class: &ClassDecl, out: &mut HashSet<String>) {
    if let Some(parent) = &class.parent_name {
        collect_type_references(parent, out);
    }
    for implemented in &class.implemented_types {
        collect_type_references(implemented, out);
    }
    for decorator in &class.decorators {
        collect_expr_references(decorator, out);
    }
    for member in &class.members {
        match &member.kind {
            ast::ClassMemberKind::Field(field) => collect_var_references(field, out),
            ast::ClassMemberKind::Method(method) => collect_function_references(method, out),
            ast::ClassMemberKind::MapEntry(entry) => {
                collect_type_references(&entry.key_type, out);
                for field in &entry.members {
                    collect_var_references(field, out);
                }
            }
            ast::ClassMemberKind::NestedClass(nested) => collect_class_references(nested, out),
        }
    }
}

fn collect_var_references(variable: &VarDecl, out: &mut HashSet<String>) {
    if let Some(type_name) = &variable.type_name {
        collect_type_references(type_name, out);
    }
    if let Some(initializer) = &variable.initializer {
        collect_expr_references(initializer, out);
    }
    if let Some(pattern) = &variable.pattern {
        collect_pattern_references(pattern, out);
    }
}

fn collect_pattern_references(pattern: &Pattern, out: &mut HashSet<String>) {
    match pattern {
        Pattern::Enum { enum_name, .. } => {
            out.insert(enum_name.clone());
        }
        Pattern::Array { items, .. } => {
            for item in items {
                collect_pattern_references(item, out);
            }
        }
        Pattern::Object { fields, .. } => {
            for field in fields {
                collect_pattern_references(&field.pattern, out);
            }
        }
        Pattern::Default {
            pattern,
            default_value,
        } => {
            collect_pattern_references(pattern, out);
            collect_expr_references(default_value, out);
        }
        Pattern::Or(alternatives) => {
            for alternative in alternatives {
                collect_pattern_references(alternative, out);
            }
        }
        Pattern::Wildcard | Pattern::Binding(_) | Pattern::Literal(_) | Pattern::Undefined => {}
    }
}

fn collect_stmt_references(statement: &Stmt, out: &mut HashSet<String>) {
    match &statement.kind {
        StmtKind::Expression(expression) => collect_expr_references(expression, out),
        StmtKind::Block(statements) => {
            for statement in statements {
                collect_stmt_references(statement, out);
            }
        }
        StmtKind::Variable(variable) => collect_var_references(variable, out),
        StmtKind::Function(function) => collect_function_references(function, out),
        StmtKind::Enum(item) => {
            for member in &item.members {
                if let Some(value) = &member.value {
                    collect_expr_references(value, out);
                }
            }
        }
        StmtKind::If(if_statement) => {
            collect_expr_references(&if_statement.condition, out);
            for statement in &if_statement.then_branch {
                collect_stmt_references(statement, out);
            }
            if let Some(else_branch) = &if_statement.else_branch {
                collect_stmt_references(else_branch, out);
            }
        }
        StmtKind::While(while_statement) => {
            collect_expr_references(&while_statement.condition, out);
            for statement in &while_statement.body {
                collect_stmt_references(statement, out);
            }
        }
        StmtKind::DoWhile(do_while) => {
            for statement in &do_while.body {
                collect_stmt_references(statement, out);
            }
            collect_expr_references(&do_while.condition, out);
        }
        StmtKind::For(for_loop) => {
            collect_expr_references(&for_loop.iterable, out);
            for statement in &for_loop.body {
                collect_stmt_references(statement, out);
            }
            if let Some(pattern) = &for_loop.binding_pattern {
                collect_pattern_references(pattern, out);
            }
        }
        StmtKind::ClassicFor(for_loop) => {
            if let Some(initializer) = &for_loop.initializer {
                match initializer {
                    ast::ClassicForInit::Variable(variable) => {
                        collect_var_references(variable, out);
                    }
                    ast::ClassicForInit::Expression(expression) => {
                        collect_expr_references(expression, out);
                    }
                }
            }
            if let Some(condition) = &for_loop.condition {
                collect_expr_references(condition, out);
            }
            if let Some(increment) = &for_loop.increment {
                collect_expr_references(increment, out);
            }
            for statement in &for_loop.body {
                collect_stmt_references(statement, out);
            }
        }
        StmtKind::Switch { expression, cases } => {
            collect_expr_references(expression, out);
            for case in cases {
                if let Some(value) = &case.value {
                    collect_expr_references(value, out);
                }
                for statement in &case.body {
                    collect_stmt_references(statement, out);
                }
            }
        }
        StmtKind::Return(return_statement) => {
            if let Some(value) = &return_statement.value {
                collect_expr_references(value, out);
            }
        }
        StmtKind::Throw { value } => collect_expr_references(value, out),
        StmtKind::Try(try_statement) => {
            for statement in &try_statement.body {
                collect_stmt_references(statement, out);
            }
            for catch in &try_statement.catches {
                for statement in &catch.body {
                    collect_stmt_references(statement, out);
                }
            }
            if let Some(finally_body) = &try_statement.finally_body {
                for statement in finally_body {
                    collect_stmt_references(statement, out);
                }
            }
            for resource in &try_statement.resources {
                collect_expr_references(&resource.value, out);
            }
        }
        StmtKind::Break | StmtKind::Continue => {}
    }
}

fn collect_expr_references(expression: &Expr, out: &mut HashSet<String>) {
    match &expression.kind {
        ExprKind::Identifier(name) => {
            out.insert(name.clone());
        }
        ExprKind::Template(parts) => {
            for part in parts {
                if let ast::TemplatePart::Expression(expression) = part {
                    collect_expr_references(expression, out);
                }
            }
        }
        ExprKind::Array(array) => {
            for item in &array.items {
                collect_expr_references(item, out);
            }
        }
        ExprKind::Object(object) => {
            for entry in &object.entries {
                collect_expr_references(&entry.value, out);
            }
        }
        ExprKind::Spread(inner)
        | ExprKind::Unary { operand: inner, .. }
        | ExprKind::Await(inner) => collect_expr_references(inner, out),
        ExprKind::Binary { left, right, .. } => {
            collect_expr_references(left, out);
            collect_expr_references(right, out);
        }
        ExprKind::Conditional(conditional) => {
            collect_expr_references(&conditional.condition, out);
            collect_expr_references(&conditional.when_true, out);
            collect_expr_references(&conditional.when_false, out);
        }
        ExprKind::Assignment(assignment) => {
            match &assignment.target {
                ast::AssignmentTarget::Expr(target) => collect_expr_references(target, out),
                ast::AssignmentTarget::Pattern(pattern) => collect_pattern_references(pattern, out),
            }
            collect_expr_references(&assignment.value, out);
        }
        ExprKind::Call {
            callee,
            arguments,
            type_arguments,
        } => {
            collect_expr_references(callee, out);
            for argument in arguments {
                collect_expr_references(argument, out);
            }
            for argument in type_arguments {
                collect_type_references(argument, out);
            }
        }
        ExprKind::Member { object, .. } => collect_expr_references(object, out),
        ExprKind::Index { object, index } => {
            collect_expr_references(object, out);
            collect_expr_references(index, out);
        }
        ExprKind::OptionalChain(chain) => {
            collect_expr_references(&chain.object, out);
            for segment in &chain.segments {
                match &segment.kind {
                    ast::SegmentKind::Member(_) => {}
                    ast::SegmentKind::Index(index) => collect_expr_references(index, out),
                    ast::SegmentKind::Call(arguments) => {
                        for argument in arguments {
                            collect_expr_references(argument, out);
                        }
                    }
                }
            }
        }
        ExprKind::New {
            class_name,
            arguments,
        } => {
            out.insert(class_name.clone());
            for argument in arguments {
                collect_expr_references(argument, out);
            }
        }
        ExprKind::Function(function) => {
            for parameter in &function.parameters {
                if let Some(type_name) = &parameter.type_name {
                    collect_type_references(type_name, out);
                }
                if let Some(default) = &parameter.default_value {
                    collect_expr_references(default, out);
                }
            }
            if let Some(return_type) = &function.return_type {
                collect_type_references(return_type, out);
            }
            for statement in &function.body {
                collect_stmt_references(statement, out);
            }
        }
        ExprKind::Match(match_expression) => {
            collect_expr_references(&match_expression.value, out);
            for arm in &match_expression.arms {
                collect_pattern_references(&arm.pattern, out);
                if let Some(guard) = &arm.guard {
                    collect_expr_references(guard, out);
                }
                match &arm.body {
                    ast::MatchArmBody::Block(statements) => {
                        for statement in statements {
                            collect_stmt_references(statement, out);
                        }
                    }
                    ast::MatchArmBody::Expression(expression) => {
                        collect_expr_references(expression, out);
                    }
                }
            }
        }
        ExprKind::ImportCall(call) => {
            for argument in &call.arguments {
                collect_expr_references(argument, out);
            }
        }
        ExprKind::Literal(_) | ExprKind::This { .. } => {}
    }
}

/// Depth-first merge of one file into `out`: its own declarations in
/// source order, with each local `import` splicing the target file first
/// (so the target's top-level bindings exist before the importer's next
/// statement). `is_entry` keeps every entry declaration (including
/// executable statements); `executed` marks files the reference loader
/// would run — imported modules keep their statements too, while staged
/// files nobody imports fall back to [`contributes`]. `visited` makes
/// import cycles a no-op.
#[allow(clippy::too_many_arguments)]
fn splice_declarations(
    position: usize,
    parsed: &[(String, Vec<Decl>)],
    index: &HashMap<String, usize>,
    visited: &mut [bool],
    selections: &[Option<HashSet<String>>],
    out: &mut Vec<Decl>,
    is_entry: bool,
    executed: bool,
    synthesized: &mut HashSet<(String, String)>,
) {
    if visited[position] {
        return;
    }
    visited[position] = true;
    let selected = selections[position].as_ref().map(|seeds| {
        let mut included = HashSet::new();
        collect_selected_declarations(&parsed[position].1, seeds, &mut included);
        included
    });
    for declaration in &parsed[position].1 {
        if !is_entry && !executed && !contributes(&declaration.kind) {
            continue;
        }
        if let Some(selected) = &selected {
            if let Some(name) = decl_name(declaration) {
                if !selected.contains(name) {
                    continue;
                }
            }
        }
        if let DeclKind::Import(import) = &declaration.kind {
            for target in &import.targets {
                if is_stdlib_module(&target.path) {
                    continue;
                }
                if let Some((target_position, _)) =
                    resolve_import_prefix(&target.path, import.wildcard, index)
                {
                    splice_declarations(
                        target_position,
                        parsed,
                        index,
                        visited,
                        selections,
                        out,
                        false,
                        executed,
                        synthesized,
                    );
                }
            }
        }
        let mut declaration = declaration.clone();
        let mut extras = Vec::new();
        if let DeclKind::Import(import) = &mut declaration.kind {
            extras = rewrite_import_targets(
                import,
                &declaration.span,
                &parsed[position].0,
                parsed,
                index,
                synthesized,
            );
        }
        out.push(declaration);
        out.extend(extras);
    }
}

/// Map a dotted import path to `(index in `parsed`, number of leading
/// path segments that file's name covers)`. Member imports resolve
/// through the source module (all but the last segment), then
/// progressively shorter prefixes for namespace chains — the same shape
/// as the on-disk `_path_for_module` rule, folded onto the sanitized
/// basename map the playground/CLI both use. The remainder `parts[cut..]`
/// is the chain still to resolve inside that file.
fn resolve_import_prefix(
    path: &str,
    wildcard: bool,
    index: &HashMap<String, usize>,
) -> Option<(usize, usize)> {
    let parts: Vec<&str> = path.split('.').filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let source: &[&str] = if wildcard || parts.len() == 1 {
        &parts
    } else {
        &parts[..parts.len() - 1]
    };
    for cut in (1..=source.len()).rev() {
        let prefix = parts[..cut].join(".");
        if let Some(found) = index.get(&prefix) {
            return Some((*found, cut));
        }
    }
    None
}

// ── import validation & binding shapes ────────────────────────────────

/// The declaration's runtime name (the reference loader's
/// `_declaration_name`); imports and packages bind no names of their own.
fn decl_name(declaration: &Decl) -> Option<&str> {
    Some(match &declaration.kind {
        DeclKind::Function(function) => function.name.as_str(),
        DeclKind::Class(class) => class.name.as_str(),
        DeclKind::Enum(item) => item.name.as_str(),
        DeclKind::TypeAlias(alias) => alias.name.as_str(),
        DeclKind::Namespace(namespace) => namespace.name.as_str(),
        DeclKind::Statement(statement) => match &statement.kind {
            StmtKind::Variable(variable) => variable.name.as_str(),
            StmtKind::Function(function) => function.name.as_str(),
            StmtKind::Enum(item) => item.name.as_str(),
            _ => return None,
        },
        DeclKind::Import(_) | DeclKind::Package(_) => return None,
    })
}

/// Whether the declaration carries the reference loader's `export`
/// modifier (the module-level export boundary).
fn decl_exported(declaration: &Decl) -> bool {
    (match &declaration.kind {
        DeclKind::Function(function) => &function.modifiers,
        DeclKind::Class(class) => &class.modifiers,
        DeclKind::Enum(item) => &item.modifiers,
        DeclKind::TypeAlias(alias) => &alias.modifiers,
        DeclKind::Namespace(namespace) => &namespace.modifiers,
        DeclKind::Statement(statement) => match &statement.kind {
            StmtKind::Variable(variable) => &variable.modifiers,
            StmtKind::Function(function) => &function.modifiers,
            StmtKind::Enum(item) => &item.modifiers,
            _ => return false,
        },
        DeclKind::Import(_) | DeclKind::Package(_) => return false,
    })
    .contains(&ast::Modifier::Export)
}

fn find_decl<'a>(declarations: &'a [Decl], name: &str) -> Option<&'a Decl> {
    declarations
        .iter()
        .find(|declaration| decl_name(declaration) == Some(name))
}

fn namespace_of(declaration: &Decl) -> Option<&ast::NamespaceDecl> {
    match &declaration.kind {
        DeclKind::Namespace(namespace) => Some(namespace),
        _ => None,
    }
}

/// Top-level names carrying `export`, in source order.
fn exported_names(declarations: &[Decl]) -> Vec<String> {
    declarations
        .iter()
        .filter(|declaration| decl_exported(declaration))
        .filter_map(decl_name)
        .map(str::to_string)
        .collect()
}

/// Basename key (sans `.x`) of one parsed file — the reference loader's
/// module name in diagnostics.
fn module_key(parsed: &[(String, Vec<Decl>)], position: usize) -> String {
    let name = &parsed[position].0;
    name.strip_suffix(".x").unwrap_or(name).to_string()
}

/// Walk `hops` as a namespace chain inside one file: every hop must name
/// a namespace, and the first hop must carry `export` — an exported
/// namespace publishes everything inside it, nested namespaces included
/// (the reference's `_namespace_in_chain`).
fn namespace_chain<'a>(
    file_decls: &'a [Decl],
    hops: &[&str],
    source_module: &str,
) -> Result<Vec<&'a Decl>, String> {
    let mut scope = file_decls;
    let mut chain = Vec::with_capacity(hops.len());
    for (position, hop) in hops.iter().enumerate() {
        let not_a_namespace =
            || format!("'{hop}' does not name a namespace in module '{source_module}'");
        let declaration = find_decl(scope, hop).ok_or_else(not_a_namespace)?;
        let namespace = namespace_of(declaration).ok_or_else(not_a_namespace)?;
        if position == 0 && !decl_exported(declaration) {
            return Err(format!(
                "'{hop}' is not exported by module '{source_module}'"
            ));
        }
        chain.push(declaration);
        scope = &namespace.declarations;
    }
    Ok(chain)
}

/// Register a flat-bound name; the same name from a *different* module
/// is the reference's flatten collision.
fn record_flatten(
    name: &str,
    module: &str,
    flattened: &mut HashMap<String, String>,
) -> Option<String> {
    match flattened.get(name) {
        Some(existing) if existing != module => Some(format!(
            "'{name}' is already declared (from module '{existing}' and now from module '{module}')"
        )),
        Some(_) => None,
        None => {
            flattened.insert(name.to_string(), module.to_string());
            None
        }
    }
}

/// A load-time loader failure pinned to the `import` that raised it.
fn import_error(message: String, file: &str, span: &Span) -> ErrorItem {
    let (end_line, end_column) = span_end(span);
    ErrorItem {
        kind: "runtime",
        message,
        line: position(span.start.line),
        column: position(span.start.column),
        file: Some(basename(file)),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line,
        end_column,
    }
}

/// One target's loader checks, mirroring the reference `_load_file`
/// branches: empty-namespace wildcards, namespace-chain export boundaries
/// and member existence, module-level export rules, and flatten
/// recording.
#[allow(clippy::too_many_arguments)]
fn validate_target(
    declaration: &Decl,
    importer_position: usize,
    path: &str,
    alias: Option<&str>,
    wildcard: bool,
    file_position: usize,
    cut: usize,
    parsed: &[(String, Vec<Decl>)],
    flattened: &mut HashMap<String, String>,
    errors: &mut Vec<ErrorItem>,
) {
    let parts: Vec<&str> = path.split('.').filter(|part| !part.is_empty()).collect();
    let remaining = &parts[cut..];
    let source_module = parts[..cut].join(".");
    let file_decls = &parsed[file_position].1;
    let source_key = module_key(parsed, file_position);
    let importer = &parsed[importer_position].0;
    let report = |message: String, errors: &mut Vec<ErrorItem>| {
        errors.push(import_error(message, importer, &declaration.span));
    };
    let mut record = |name: &str, errors: &mut Vec<ErrorItem>| {
        if let Some(message) = record_flatten(name, &source_key, flattened) {
            report(message, errors);
        }
    };

    if wildcard {
        if remaining.is_empty() {
            if exported_names(file_decls).is_empty() {
                report(
                    format!("Module '{path}' does not export any declarations"),
                    errors,
                );
            }
            return; // file wildcards bind names but record no flattens
        }
        match namespace_chain(file_decls, remaining, &source_module) {
            Ok(chain) => {
                let Some(namespace) = chain.last().and_then(|decl| namespace_of(decl)) else {
                    return; // namespace_chain guarantees one
                };
                let members: Vec<String> = namespace
                    .declarations
                    .iter()
                    .filter_map(decl_name)
                    .map(str::to_string)
                    .collect();
                if members.is_empty() {
                    report(format!("Namespace '{path}' declares no members"), errors);
                    return;
                }
                for member in &members {
                    record(member, errors);
                }
            }
            Err(message) => report(message, errors),
        }
        return;
    }

    if parts.len() == 1 {
        // Plain module import: every exported name flattens (so two
        // modules exporting one name collide), and an alias over the
        // module's own matching export flattens that name too.
        let exported = exported_names(file_decls);
        for name in &exported {
            record(name, errors);
        }
        if alias.is_some() && exported.iter().any(|name| name == parts[0]) {
            record(parts[0], errors);
        }
        return;
    }

    // Member / namespace-chain import.
    let Some(last) = remaining.last().copied() else {
        return;
    };
    if remaining.len() > 1 {
        match namespace_chain(
            file_decls,
            &remaining[..remaining.len() - 1],
            &source_module,
        ) {
            Ok(chain) => {
                let scope = chain
                    .last()
                    .and_then(|decl| namespace_of(decl))
                    .map_or(file_decls, |namespace| &namespace.declarations);
                if find_decl(scope, last).is_none() {
                    let prefix = parts[..parts.len() - 1].join(".");
                    report(
                        format!("'{last}' is not a member of namespace '{prefix}'"),
                        errors,
                    );
                } else {
                    // Inside an exported namespace every member is reachable.
                    record(last, errors);
                }
            }
            Err(message) => report(message, errors),
        }
    } else {
        // A top-level file member keeps the file's export rules.
        match find_decl(file_decls, last) {
            Some(found) if decl_exported(found) => record(last, errors),
            _ => report(
                format!("'{last}' is not exported by module '{source_module}'"),
                errors,
            ),
        }
    }
}

/// Walk the entry's import graph the way the reference loader walks the
/// file system: cycles raise while a module is still loading, each
/// target's namespace/export rules are checked after its file loads, and
/// flattened names register globally. Returns false when an error was
/// pushed (files the entry never imports are not validated — the loader
/// never loads them).
/// Prepend `[imports].default` entries as statement-free imports.
fn inject_default_imports(declarations: &mut Vec<Decl>, defaults: &[String]) {
    if defaults.is_empty() {
        return;
    }
    let mut bound: HashSet<String> = HashSet::new();
    for declaration in declarations.iter() {
        let DeclKind::Import(import) = &declaration.kind else {
            continue;
        };
        for target in &import.targets {
            bound.insert(target.alias.clone().unwrap_or_else(|| {
                target
                    .path
                    .rsplit('.')
                    .next()
                    .unwrap_or(&target.path)
                    .to_string()
            }));
        }
    }
    let span = declarations
        .first()
        .map_or_else(|| Span::at(1, 1), |declaration| declaration.span);
    let mut injected = Vec::new();
    for path in defaults {
        let alias = path.rsplit('.').next().unwrap_or(path).to_string();
        if !bound.insert(alias.clone()) {
            continue;
        }
        injected.push(Decl::new(
            DeclKind::Import(ImportDecl {
                targets: vec![ImportTarget {
                    path: path.clone(),
                    alias: Some(alias),
                }],
                wildcard: false,
                statement: None,
            }),
            span,
        ));
    }
    declarations.splice(0..0, injected);
}

fn validate_imports(
    parsed: &[(String, Vec<Decl>)],
    index: &HashMap<String, usize>,
    errors: &mut Vec<ErrorItem>,
) -> bool {
    fn visit(
        position: usize,
        edge: Option<(&Decl, usize)>,
        parsed: &[(String, Vec<Decl>)],
        index: &HashMap<String, usize>,
        on_stack: &mut [bool],
        done: &mut [bool],
        flattened: &mut HashMap<String, String>,
        errors: &mut Vec<ErrorItem>,
    ) {
        if on_stack[position] {
            if let Some((declaration, importer)) = edge {
                errors.push(import_error(
                    format!(
                        "Circular module import detected at '{}'",
                        parsed[position].0
                    ),
                    &parsed[importer].0,
                    &declaration.span,
                ));
            }
            return;
        }
        if done[position] {
            return;
        }
        on_stack[position] = true;
        for declaration in &parsed[position].1 {
            let DeclKind::Import(import) = &declaration.kind else {
                continue;
            };
            for target in &import.targets {
                if is_stdlib_module(&target.path) {
                    continue;
                }
                let Some((file_position, cut)) =
                    resolve_import_prefix(&target.path, import.wildcard, index)
                else {
                    errors.push(import_error(
                        format!(
                            "cannot resolve import '{}' from '{}'",
                            target.path, parsed[position].0
                        ),
                        &parsed[position].0,
                        &declaration.span,
                    ));
                    continue;
                };
                visit(
                    file_position,
                    Some((declaration, position)),
                    parsed,
                    index,
                    on_stack,
                    done,
                    flattened,
                    errors,
                );
                validate_target(
                    declaration,
                    position,
                    &target.path,
                    target.alias.as_deref(),
                    import.wildcard,
                    file_position,
                    cut,
                    parsed,
                    flattened,
                    errors,
                );
            }
        }
        on_stack[position] = false;
        done[position] = true;
    }

    let mut on_stack = vec![false; parsed.len()];
    let mut done = vec![false; parsed.len()];
    let mut flattened = HashMap::new();
    visit(
        0,
        None,
        parsed,
        index,
        &mut on_stack,
        &mut done,
        &mut flattened,
        errors,
    );
    errors.is_empty()
}

/// The module namespace object (`import util` → `util.<export>`): one
/// synthetic namespace per (name, source module), like the reference's
/// `_emit_namespace` — exports only, cloned so member values resolve in
/// the merged program.
fn module_namespace(
    name: &str,
    file_decls: &[Decl],
    span: &Span,
    source_name: &str,
    source_key: &str,
    synthesized: &mut HashSet<(String, String)>,
) -> Option<Decl> {
    if !synthesized.insert((name.to_string(), source_key.to_string())) {
        return None;
    }
    let members: Vec<Decl> = file_decls
        .iter()
        .filter(|declaration| decl_exported(declaration))
        .cloned()
        .collect();
    Some(Decl {
        kind: DeclKind::Namespace(ast::NamespaceDecl {
            name: name.to_string(),
            declarations: members,
            modifiers: ast::Modifiers::default(),
        }),
        span: *span,
        source_name: Some(source_name.to_string()),
    })
}

/// Re-shape one import's targets for the flat program, mirroring what
/// the reference loader binds at `import` time:
///
/// * stdlib paths stay untouched (compilation binds those);
/// * unresolvable paths drop (the host already reported or skipped them);
/// * a namespace-chain member becomes a chain rooted at a top-level
///   name — `util.MyNamespace.greet` → `MyNamespace.greet` — so the
///   compiler can emit the flat binding (plus the plain name when the
///   chain is deeper than one hop, and the alias when present);
/// * a name the file splice already introduces at top level stays only
///   under an alias;
/// * wildcards expand into a binding per namespace member plus the
///   namespace itself (and its alias object);
/// * plain module imports synthesise the module namespace object from
///   the file's exports, unless a declaration already owns that name.
///
/// Extra declarations (module namespace objects) come back for the
/// caller to append after the import.
#[allow(clippy::too_many_arguments)]
fn rewrite_import_targets(
    import: &mut ast::ImportDecl,
    span: &Span,
    source_name: &str,
    parsed: &[(String, Vec<Decl>)],
    index: &HashMap<String, usize>,
    synthesized: &mut HashSet<(String, String)>,
) -> Vec<Decl> {
    let wildcard = import.wildcard;
    let mut extras = Vec::new();
    let mut kept: Vec<ast::ImportTarget> = Vec::new();
    let targets = std::mem::take(&mut import.targets);
    for target in targets {
        if is_stdlib_module(&target.path) {
            kept.push(target);
            continue;
        }
        let Some((file_position, cut)) = resolve_import_prefix(&target.path, wildcard, index)
        else {
            continue; // unresolvable: skipped silently (library contract)
        };
        let parts: Vec<&str> = target
            .path
            .split('.')
            .filter(|part| !part.is_empty())
            .collect();
        let remaining = &parts[cut..];
        let source_module = parts[..cut].join(".");
        let file_decls = &parsed[file_position].1;
        let source_key = module_key(parsed, file_position);

        if wildcard {
            import.wildcard = false;
            if remaining.is_empty() {
                // `import util.* as N` — the alias object holds the
                // module's exports; plain `import util.*` binds nothing
                // new (the splice already flattened them).
                if let Some(alias) = &target.alias {
                    if let Some(namespace) = module_namespace(
                        alias,
                        file_decls,
                        span,
                        source_name,
                        &source_key,
                        synthesized,
                    ) {
                        extras.push(namespace);
                    }
                }
                continue;
            }
            let Ok(chain) = namespace_chain(file_decls, remaining, &source_module) else {
                continue; // validation reported it (or the file is unreachable)
            };
            let chain_path = remaining.join(".");
            // The reference appends the namespace itself so flat aliases
            // resolve through it; bind it too (harmless self-rebinding
            // when the splice already put it at top level).
            kept.push(ast::ImportTarget {
                path: chain_path.clone(),
                alias: None,
            });
            if let Some(namespace) = chain.last().and_then(|decl| namespace_of(decl)) {
                for member in &namespace.declarations {
                    let Some(name) = decl_name(member) else {
                        continue;
                    };
                    if matches!(member.kind, DeclKind::TypeAlias(_)) {
                        continue; // type-only: no runtime value to bind
                    }
                    kept.push(ast::ImportTarget {
                        path: format!("{chain_path}.{name}"),
                        alias: None,
                    });
                }
            }
            if let Some(alias) = &target.alias {
                kept.push(ast::ImportTarget {
                    path: chain_path,
                    alias: Some(alias.clone()),
                });
            }
            continue;
        }

        if parts.len() == 1 {
            // Plain module import: `util` (or the alias) becomes the
            // module namespace object over the file's exports.
            let declares_own = find_decl(file_decls, parts[0]).is_some();
            let exported = exported_names(file_decls);
            match &target.alias {
                Some(alias) => {
                    if exported.iter().any(|name| name == parts[0]) {
                        kept.push(ast::ImportTarget {
                            path: target.path.clone(),
                            alias: Some(alias.clone()),
                        });
                    } else if let Some(namespace) = module_namespace(
                        alias,
                        file_decls,
                        span,
                        source_name,
                        &source_key,
                        synthesized,
                    ) {
                        extras.push(namespace);
                    }
                }
                None => {
                    if !exported.is_empty() && !declares_own {
                        if let Some(namespace) = module_namespace(
                            parts[0],
                            file_decls,
                            span,
                            source_name,
                            &source_key,
                            synthesized,
                        ) {
                            extras.push(namespace);
                        }
                    }
                }
            }
            continue;
        }

        // Member / namespace chain: with the module-file prefix dropped
        // the chain roots at a top-level name. A name the splice already
        // introduced stays only under an alias.
        let chain_path = remaining.join(".");
        if remaining.len() > 1 {
            kept.push(ast::ImportTarget {
                path: chain_path.clone(),
                alias: None,
            });
        }
        if let Some(alias) = &target.alias {
            kept.push(ast::ImportTarget {
                path: chain_path,
                alias: Some(alias.clone()),
            });
        }
    }
    import.targets = kept;
    extras
}

/// Outcome of parsing one project file.
enum ParseOutcome {
    /// Lex or parse failed outright (the caller stops the whole run).
    Failed(Vec<ErrorItem>),
    /// Parsed cleanly; declarations join the merged program.
    Collected(ast::Program),
    /// Recovered from parse errors; the errors are reported, the partial
    /// program discarded.
    Recovered(Vec<ErrorItem>),
}

fn parse_file(name: &str, content: &str, features: &BTreeMap<String, bool>) -> ParseOutcome {
    let lexer_options = LexerOptions {
        source_name: Some(name.to_string()),
        // Recover like the reference loader: a bad character is reported
        // alongside the parser's own errors instead of stopping the file.
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(content, lexer_options);
    let tokens = match lexer.tokenize() {
        Ok(tokens) => tokens,
        Err(error) => {
            return ParseOutcome::Failed(vec![lex_error(error, name)]);
        }
    };
    let mut errors: Vec<ErrorItem> = lexer
        .errors()
        .iter()
        .map(|error| lex_error(error.clone(), name))
        .collect();

    let options = ParserOptions {
        source_name: Some(name.to_string()),
        recover_errors: true,
        features: features.clone(),
    };
    let mut parser = Parser::new(tokens, options);
    match parser.parse() {
        Ok(program) if parser.errors().is_empty() && errors.is_empty() => {
            // Stamp every declaration with the file it came from so
            // diagnostics survive import splicing.
            let mut program = program;
            for declaration in &mut program.declarations {
                declaration.source_name = Some(name.to_string());
            }
            ParseOutcome::Collected(program)
        }
        Ok(_) => {
            errors.extend(parser.errors().iter().map(|error| parse_error(error, name)));
            ParseOutcome::Recovered(errors)
        }
        Err(error) => {
            errors.push(parse_error(&error, name));
            ParseOutcome::Failed(errors)
        }
    }
}

fn lex_error(error: LexError, file: &str) -> ErrorItem {
    ErrorItem {
        kind: "lex",
        message: error.message,
        line: position(error.line),
        column: position(error.column),
        file: Some(file.to_string()),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line: None,
        end_column: None,
    }
}

fn parse_error(error: &ParseError, file: &str) -> ErrorItem {
    let (end_line, end_column) = span_end(&error.span);
    ErrorItem {
        kind: "parse",
        message: error.message.clone(),
        line: position(error.span.start.line),
        column: position(error.span.start.column),
        file: Some(file.to_string()),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line,
        end_column,
    }
}

// ── compile / run errors ───────────────────────────────────────────────

fn compile_error(diagnostic: &Diagnostic, entry: &str) -> ErrorItem {
    let (end_line, end_column) = span_end(&diagnostic.span);
    ErrorItem {
        kind: "compile",
        message: diagnostic.message.clone(),
        line: position(diagnostic.span.start.line),
        column: position(diagnostic.span.start.column),
        // The compiler stamps the failing declaration's file; synthetic
        // diagnostics fall back to the entry.
        file: Some(
            diagnostic
                .source_name
                .clone()
                .unwrap_or_else(|| entry.to_string()),
        ),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line,
        end_column,
    }
}

fn runtime_error(unwind: &Unwind, entry: &str) -> ErrorItem {
    let message = vm::describe_unwind(unwind, "").map_or_else(
        || match unwind {
            Unwind::Fail(error) => error.message.clone(),
            Unwind::Throw { .. } => "Uncaught exception".to_string(),
        },
        |diagnostic| diagnostic.message,
    );
    let location = match unwind {
        Unwind::Fail(error) => error.location.as_ref(),
        Unwind::Throw { location, .. } => Some(location),
    };
    let file = location
        .and_then(|location| location.source_name.as_deref())
        .map_or_else(|| entry.to_string(), basename);
    ErrorItem {
        kind: "runtime",
        message,
        line: location.and_then(|location| position(location.line)),
        column: location.and_then(|location| position(location.column)),
        file: Some(file),
        notes: Vec::new(),
        helps: Vec::new(),
        // Runtime locations already carry the reference's inclusive ends.
        end_line: location.and_then(|location| location.end_line),
        end_column: location.and_then(|location| location.end_column),
    }
}

/// Last file-name component of a path (the reference's `Path(...).name`).
fn basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

// ── shared helpers ─────────────────────────────────────────────────────

/// 1-based position → JSON number; `0` (unknown) becomes `null`.
fn position(value: u32) -> Option<u32> {
    (value > 0).then_some(value)
}

/// Inclusive end of `span`, matching the reference's `end_column` values
/// (both its CLI caret math and its playground JSON use the last column).
fn span_end(span: &Span) -> (Option<u32>, Option<u32>) {
    let past_start = span.end.line > span.start.line || span.end.column >= span.start.column;
    if position(span.end.line).is_some() && past_start {
        (Some(span.end.line), Some(span.end.column))
    } else {
        (None, None)
    }
}

/// Stdout/input capture for one run.
///
/// With `stream` set, output is forwarded live and not buffered (see
/// [`run_files_limited_stream`]); with `stream` None every line is collected
/// into `output` for the host to read after the program exits.
struct CaptureHost<'a> {
    output: Vec<String>,
    args: Vec<String>,
    stdin: bool,
    stream: Option<&'a mut dyn FnMut(&str, bool)>,
}

impl NativeHost for CaptureHost<'_> {
    fn write_line(&mut self, text: &str) {
        if let Some(stream) = self.stream.as_mut() {
            stream(text, true);
        } else {
            self.output.push(text.to_string());
        }
    }

    fn write(&mut self, text: &str) {
        if let Some(stream) = self.stream.as_mut() {
            stream(text, false);
        } else {
            self.output.push(text.to_string());
        }
    }

    fn read_line(&mut self) -> Option<String> {
        if !self.stdin {
            // The playground has no stdin; `input` sees EOF and yields "".
            return None;
        }
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                if line.ends_with('\n') {
                    line.pop();
                    if line.ends_with('\r') {
                        line.pop();
                    }
                }
                Some(line)
            }
        }
    }

    fn program_args(&self) -> &[String] {
        &self.args
    }
}

// ── JSON encoding ──────────────────────────────────────────────────────

fn write_error_json(out: &mut String, error: &ErrorItem) {
    out.push_str("{\"kind\":");
    write_json_string(out, error.kind);
    out.push_str(",\"message\":");
    write_json_string(out, &error.message);
    out.push_str(",\"line\":");
    write_json_number(out, error.line);
    out.push_str(",\"column\":");
    write_json_number(out, error.column);
    out.push_str(",\"file\":");
    match &error.file {
        Some(file) => write_json_string(out, file),
        None => out.push_str("null"),
    }
    out.push_str(",\"notes\":[");
    for (index, note) in error.notes.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_json_string(out, note);
    }
    out.push_str("],\"helps\":[");
    for (index, help) in error.helps.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_json_string(out, help);
    }
    out.push_str("],\"endLine\":");
    write_json_number(out, error.end_line);
    out.push_str(",\"endColumn\":");
    write_json_number(out, error.end_column);
    out.push('}');
}

fn write_json_number(out: &mut String, value: Option<u32>) {
    match value {
        Some(value) => out.push_str(&value.to_string()),
        None => out.push_str("null"),
    }
}

fn write_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}
