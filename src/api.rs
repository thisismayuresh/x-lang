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

use crate::ast::{self, DeclKind, StmtKind};
use crate::compiler;
use crate::diagnostics::{Diagnostic, Span};
use crate::lexer::{Lexer, LexerOptions};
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
    /// Exclusive end line (reference convention), when known.
    pub end_line: Option<u32>,
    /// Exclusive end column (reference convention), when known.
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
///   in full; the remaining files contribute their declarations (and
///   top-level `let`s) to the same program so cross-file references
///   resolve — this VM has no module loader, so their executable
///   statements stay out (the reference would run them at `import`).
#[must_use]
pub fn run_files(files: &[FilePair], entry: Option<&str>) -> RunResult {
    let mut result = RunResult::default();

    let Some(ordered) = prepare_files(files, entry, &mut result.errors) else {
        return result;
    };

    let entry_name = ordered[0].0.clone();
    let mut declarations = Vec::new();
    for (name, content) in &ordered {
        match parse_file(name, content) {
            ParseOutcome::Failed(errors) => {
                result.errors.extend(errors);
                return result;
            }
            ParseOutcome::Collected(program) => {
                if *name == entry_name {
                    declarations.extend(program.declarations);
                } else {
                    declarations.extend(
                        program
                            .declarations
                            .into_iter()
                            .filter(|declaration| contributes(&declaration.kind)),
                    );
                }
            }
            // Keep going so one project can report every broken file,
            // then bail before compiling anything.
            ParseOutcome::Recovered(errors) => result.errors.extend(errors),
        }
    }
    if !result.errors.is_empty() {
        return result;
    }

    let bytecode = match compiler::compile(&ast::Program::new(declarations)) {
        Ok(program) => program,
        Err(diagnostic) => {
            result.errors.push(compile_error(&diagnostic, &entry_name));
            return result;
        }
    };

    let mut host = CaptureHost::default();
    {
        let mut machine = Vm::new(&mut host);
        machine.install_builtins();
        machine.set_source_name(&entry_name);
        if let Err(unwind) = machine.run(&bytecode) {
            result.errors.push(runtime_error(&unwind, &entry_name));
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
    errors: &mut Vec<ErrorItem>,
) -> Option<Vec<FilePair>> {
    if files.is_empty() {
        errors.push(internal_error("files must be a non-empty list"));
        return None;
    }
    if files.len() > MAX_FILES {
        errors.push(internal_error(&format!(
            "At most {MAX_FILES} files are allowed in the playground"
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
        end_line: None,
        end_column: None,
    }
}

// ── per-file parse ─────────────────────────────────────────────────────

/// Whether a helper file's top-level item joins the merged program.
/// Executable statements (prints, control flow) stay out — nothing
/// imports them — while declarations and top-level `let`s contribute so
/// cross-file references resolve.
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

fn parse_file(name: &str, content: &str) -> ParseOutcome {
    let lexer_options = LexerOptions {
        source_name: Some(name.to_string()),
        ..LexerOptions::default()
    };
    let tokens = match Lexer::with_options(content, lexer_options).tokenize() {
        Ok(tokens) => tokens,
        Err(error) => {
            return ParseOutcome::Failed(vec![ErrorItem {
                kind: "lex",
                message: error.message,
                line: position(error.line),
                column: position(error.column),
                file: Some(name.to_string()),
                end_line: None,
                end_column: None,
            }]);
        }
    };

    let options = ParserOptions {
        source_name: Some(name.to_string()),
        recover_errors: true,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens, options);
    match parser.parse() {
        Ok(program) if parser.errors().is_empty() => ParseOutcome::Collected(program),
        Ok(_) => ParseOutcome::Recovered(
            parser
                .errors()
                .iter()
                .map(|error| parse_error(error, name))
                .collect(),
        ),
        Err(error) => ParseOutcome::Failed(vec![parse_error(&error, name)]),
    }
}

fn parse_error(error: &ParseError, file: &str) -> ErrorItem {
    ErrorItem {
        kind: "parse",
        message: error.message.clone(),
        line: position(error.span.start.line),
        column: position(error.span.start.column),
        file: Some(file.to_string()),
        end_line: None,
        end_column: None,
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
        file: Some(entry.to_string()),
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
        // Runtime locations already carry the reference's exclusive ends.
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

/// Rust spans end on the last character (inclusive); the playground's
/// caret math expects the exclusive end the reference emits.
fn span_end(span: &Span) -> (Option<u32>, Option<u32>) {
    let past_start = span.end.line > span.start.line || span.end.column >= span.start.column;
    if position(span.end.line).is_some() && past_start {
        (Some(span.end.line), Some(span.end.column + 1))
    } else {
        (None, None)
    }
}

/// Stdout/input capture for one run.
#[derive(Default)]
struct CaptureHost {
    output: Vec<String>,
}

impl NativeHost for CaptureHost {
    fn write_line(&mut self, text: &str) {
        self.output.push(text.to_string());
    }

    fn write(&mut self, text: &str) {
        self.output.push(text.to_string());
    }

    fn read_line(&mut self) -> Option<String> {
        // The playground has no stdin; `input` sees EOF and yields "".
        None
    }

    fn program_args(&self) -> &[String] {
        &[]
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
    out.push_str(",\"notes\":[],\"helps\":[],\"endLine\":");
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
