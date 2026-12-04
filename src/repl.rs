//! Interactive read-eval-print loop for `x repl`.
//!
//! Each entry is parsed and checked with everything typed earlier, then run
//! against one persistent global environment. A trailing expression is
//! rewritten to a temporary binding so its value can be echoed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead, IsTerminal as _, Read as _, Write as _};
use std::process::{Command, Stdio};

use crate::ast::{
    Decl, DeclKind, ImportDecl, Modifiers, Pattern, Program, Stmt, StmtKind, VarDecl,
};
use crate::compiler;
use crate::config::Config;
use crate::diagnostics::{Diagnostic, Span};
use crate::lexer::{LexError, Lexer, LexerOptions};
use crate::parser::{ParseError, Parser, ParserOptions};
use crate::runtime::{self, NativeHost, Value, XError};
use crate::vm::{Unwind, Vm};

const SOURCE: &str = "<repl>";
const PROMPT: &str = "x> ";
const CONTINUATION: &str = "... ";
const BANNER: &str = "X REPL — expressions print their value, declarations keep their state.\n";
const HELP: &str = "\
REPL commands:
  .help, .?   show this help
  .exit       leave the REPL (.quit, exit, quit and Ctrl-D also work)
  .suggest X  list completions for prefix X
  exit(code)  leave with that process exit status; quit(code) also works

An entry continues onto the next line while brackets are still open, so
functions, classes and blocks can be typed over several lines. Press Tab to
complete a name; Up/Down recall history.";

/// Run an interactive session with the loaded project configuration.
pub fn run(config: &Config) -> i32 {
    println!("{BANNER}");
    let mut reader = LineReader::new();
    let mut session = Session::new(config);
    let mut buffer: Vec<String> = Vec::new();

    loop {
        let prompt = if buffer.is_empty() {
            PROMPT
        } else {
            CONTINUATION
        };
        let names = session.names();
        let entry = match reader.read_entry(prompt, &names) {
            Ok(Input::Line(line)) => line,
            Ok(Input::Eof) => {
                println!();
                return 0;
            }
            Ok(Input::Interrupted) => {
                buffer.clear();
                continue;
            }
            Err(error) => {
                eprintln!("x: cannot read input: {error}");
                return 1;
            }
        };

        let stripped = entry.trim();
        if buffer.is_empty() {
            if matches!(stripped, ".help" | ".?") {
                println!("{HELP}");
                continue;
            }
            if matches!(stripped, ".exit" | ".quit") {
                return 0;
            }
            if let Some(prefix) = stripped.strip_prefix(".suggest ") {
                for item in suggestions(prefix.trim(), &names) {
                    println!("{item}");
                }
                continue;
            }
            if matches!(stripped, "exit" | "quit") && !session.has_global(stripped) {
                return 0;
            }
            if let Some(code) = exit_call(stripped, &session) {
                return code;
            }
            if stripped.is_empty() {
                continue;
            }
        }

        buffer.push(entry);
        let source = buffer.join("\n");
        match parse_source(&source, config) {
            Err(error) if is_incomplete(&source, &error) => continue,
            Err(error) => {
                buffer.clear();
                report_diagnostic(&error.to_diagnostic(), &source, 0);
                continue;
            }
            Ok(program) => {
                buffer.clear();
                if let Some(code) = session.evaluate(program, &source) {
                    return code;
                }
            }
        }
    }
}

struct Session<'a> {
    config: &'a Config,
    history: String,
    history_lines: u32,
    globals: HashMap<String, Value>,
    const_globals: HashSet<String>,
}

impl<'a> Session<'a> {
    fn new(config: &'a Config) -> Self {
        Self {
            config,
            history: String::new(),
            history_lines: 0,
            globals: HashMap::new(),
            const_globals: HashSet::new(),
        }
    }

    fn names(&self) -> Vec<String> {
        self.globals.keys().cloned().collect()
    }

    fn has_global(&self, name: &str) -> bool {
        self.globals.contains_key(name)
    }

    /// Type-check, execute and commit one finished entry. Returns an exit
    /// code when the entry called `System.process.exit`.
    fn evaluate(&mut self, program: Program, source: &str) -> Option<i32> {
        let previous_lines = self.history_lines;
        if !self.history.is_empty() {
            self.history.push('\n');
        }
        self.history.push_str(source);
        self.history_lines += source.lines().count().max(1) as u32;

        if self.config.enabled("type_checker") {
            let checked = parse_source(&self.history, self.config).ok()?;
            let errors = crate::type_checker::check(&checked.declarations, SOURCE);
            let new_errors: Vec<_> = errors
                .into_iter()
                .filter(|error| error.line.unwrap_or(0) > previous_lines)
                .collect();
            if !new_errors.is_empty() {
                self.rollback(source);
                for error in new_errors {
                    report_error_item(&error, source, previous_lines);
                }
                return None;
            }
        }

        let mut declarations = program.declarations;
        let mut captured = None;
        if let Some(Decl {
            kind:
                DeclKind::Statement(Stmt {
                    kind: StmtKind::Expression(expression),
                    ..
                }),
            ..
        }) = declarations.last()
        {
            let expression = expression.clone();
            let span = declarations
                .last()
                .map_or_else(|| Span::at(1, 1), |decl| decl.span);
            declarations.pop();
            let variable = VarDecl {
                name: "__x_repl_value".to_string(),
                type_name: None,
                initializer: Some(expression),
                constant: false,
                modifiers: Modifiers::new(),
                pattern: None,
            };
            declarations.push(Decl::new(
                DeclKind::Statement(Stmt::new(StmtKind::Variable(variable), span)),
                span,
            ));
            captured = Some("__x_repl_value");
        }

        for name in declared_names(&declarations) {
            self.globals.remove(&name);
            self.const_globals.remove(&name);
        }
        self.globals.remove("__x_repl_value");

        let bytecode = match compiler::compile(&Program::new(declarations)) {
            Ok(bytecode) => bytecode,
            Err(diagnostic) => {
                report_diagnostic(&diagnostic, source, 0);
                return None;
            }
        };

        let mut host = ReplHost::default();
        let mut machine = Vm::new(&mut host);
        machine.install_builtins();
        machine.set_source_name(SOURCE);
        machine.load_session_globals(self.globals.clone(), self.const_globals.clone());
        machine.skip_auto_main();
        let run = machine.run(&bytecode);
        let (globals, constants) = machine.take_session_globals();
        drop(machine);

        let captured_value = captured.and_then(|name| {
            let value = globals.get(name).cloned()?;
            Some(value)
        });
        self.globals = globals;
        self.const_globals = constants;
        self.globals.remove("__x_repl_value");
        self.const_globals.remove("__x_repl_value");

        match run {
            Ok(_) => {
                if let Some(value) = captured_value {
                    if !matches!(value, Value::Null | Value::Undefined | Value::Unbound) {
                        println!("{}", runtime::stringify(&value));
                    }
                }
                None
            }
            Err(Unwind::Fail(error)) => {
                if error.exception_name == "SystemExit" {
                    println!("process exited with code {}", exit_code(&error.message));
                    return Some(exit_code(&error.message));
                }
                report_runtime_error(&error, source);
                None
            }
            Err(Unwind::Throw { value, location }) => {
                eprintln!(
                    "error: Uncaught exception: {} ({}:{}:{})",
                    runtime::stringify(&value),
                    location.source_name.as_deref().unwrap_or(SOURCE),
                    location.line,
                    location.column
                );
                None
            }
        }
    }

    fn rollback(&mut self, source: &str) {
        let remove = source.lines().count().max(1);
        self.history_lines = self.history_lines.saturating_sub(remove as u32);
        if self.history.ends_with(source) {
            let keep = self.history.len().saturating_sub(source.len());
            self.history.truncate(keep);
            if self.history.ends_with('\n') {
                self.history.pop();
            }
        }
    }
}

#[derive(Default)]
struct ReplHost {
    args: Vec<String>,
}

impl NativeHost for ReplHost {
    fn write_line(&mut self, text: &str) {
        println!("{text}");
    }

    fn write(&mut self, text: &str) {
        print!("{text}");
        let _ = io::stdout().flush();
    }

    fn read_line(&mut self) -> Option<String> {
        let mut line = String::new();
        match io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_string()),
        }
    }

    fn program_args(&self) -> &[String] {
        &self.args
    }
}

fn parse_source(source: &str, config: &Config) -> Result<Program, ParseFailure> {
    let features: BTreeMap<String, bool> = config.features.iter().cloned().collect();
    let options = LexerOptions {
        source_name: Some(SOURCE.to_string()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, options);
    let tokens = lexer.tokenize().map_err(ParseFailure::Lex)?;
    if let Some(error) = lexer.errors().first() {
        return Err(ParseFailure::Lex(error.clone()));
    }
    let options = ParserOptions {
        source_name: Some(SOURCE.to_string()),
        recover_errors: true,
        features,
    };
    let mut parser = Parser::new(tokens, options);
    match parser.parse() {
        Ok(program) if parser.errors().is_empty() => Ok(program),
        Ok(_) => Err(ParseFailure::Parse(parser.errors()[0].clone())),
        Err(error) => Err(ParseFailure::Parse(error)),
    }
}

enum ParseFailure {
    Lex(LexError),
    Parse(ParseError),
}

impl ParseFailure {
    fn to_diagnostic(&self) -> Diagnostic {
        match self {
            Self::Lex(error) => error.to_diagnostic(),
            Self::Parse(error) => error.to_diagnostic(),
        }
    }
}

fn is_incomplete(source: &str, error: &ParseFailure) -> bool {
    if open_construct(source) {
        return true;
    }
    let message = match error {
        ParseFailure::Lex(error) => error.message.to_ascii_lowercase(),
        ParseFailure::Parse(error) => error.message.to_ascii_lowercase(),
    };
    message.contains("end of file")
        || message.contains("end of input")
        || message.contains("unexpected end")
}

fn open_construct(source: &str) -> bool {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut quote = None;
    let mut escaped = false;
    let mut block_comment = false;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == mark {
                quote = None;
            }
            index += 1;
            continue;
        }
        if block_comment {
            if byte == b'*' && next == Some(b'/') {
                block_comment = false;
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        if byte == b'/' && next == Some(b'/') {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if byte == b'/' && next == Some(b'*') {
            block_comment = true;
            index += 2;
            continue;
        }
        match byte {
            b'"' | b'\'' | b'`' => quote = Some(byte),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    block_comment || quote.is_some() || depth > 0
}

fn declared_names(declarations: &[Decl]) -> Vec<String> {
    let mut names = Vec::new();
    for declaration in declarations {
        match &declaration.kind {
            DeclKind::Function(function) => names.push(function.name.clone()),
            DeclKind::Class(class) => names.push(class.name.clone()),
            DeclKind::Enum(item) => names.push(item.name.clone()),
            DeclKind::TypeAlias(alias) => names.push(alias.name.clone()),
            DeclKind::Namespace(namespace) => {
                names.push(
                    namespace
                        .name
                        .split('.')
                        .next()
                        .unwrap_or(&namespace.name)
                        .to_string(),
                );
            }
            DeclKind::Import(import) => import_names(import, &mut names),
            DeclKind::Statement(statement) => match &statement.kind {
                StmtKind::Variable(variable) => {
                    if let Some(pattern) = &variable.pattern {
                        collect_pattern_names(pattern, &mut names);
                    } else {
                        names.push(variable.name.clone());
                    }
                }
                StmtKind::Function(function) => names.push(function.name.clone()),
                StmtKind::Enum(item) => names.push(item.name.clone()),
                _ => {}
            },
            DeclKind::Package(_) => {}
        }
    }
    names
}

fn import_names(import: &ImportDecl, names: &mut Vec<String>) {
    for target in &import.targets {
        let name = target
            .alias
            .clone()
            .or_else(|| target.path.rsplit('.').next().map(str::to_string));
        if let Some(name) = name {
            names.push(name);
        }
    }
}

fn collect_pattern_names(pattern: &Pattern, names: &mut Vec<String>) {
    match pattern {
        Pattern::Binding(name) => names.push(name.clone()),
        Pattern::Array { items, rest_name } => {
            for item in items {
                collect_pattern_names(item, names);
            }
            if let Some(rest) = rest_name {
                names.push(rest.clone());
            }
        }
        Pattern::Object { fields, rest_name } => {
            for field in fields {
                collect_pattern_names(&field.pattern, names);
            }
            if let Some(rest) = rest_name {
                names.push(rest.clone());
            }
        }
        _ => {}
    }
}

fn report_diagnostic(diagnostic: &Diagnostic, source: &str, _line_offset: u32) {
    report_at(
        &diagnostic.message,
        diagnostic.span.start.line,
        diagnostic.span.start.column,
        &[],
        &[],
        source,
    );
}

fn report_error_item(error: &crate::api::ErrorItem, source: &str, line_offset: u32) {
    report_at(
        &error.message,
        error.line.unwrap_or(1).saturating_sub(line_offset).max(1),
        error.column.unwrap_or(1),
        &error.notes,
        &error.helps,
        source,
    );
}

fn report_at(
    message: &str,
    line: u32,
    column: u32,
    notes: &[String],
    helps: &[String],
    source: &str,
) {
    eprintln!("error: {message}");
    eprintln!(" --> {SOURCE}:{line}:{column}");
    if let Some(text) = source.lines().nth(line.saturating_sub(1) as usize) {
        let gutter = line.to_string();
        let pad = " ".repeat(gutter.len());
        eprintln!("{pad} |");
        eprintln!("{gutter} | {text}");
        eprintln!("{pad} | {}^", " ".repeat(column.saturating_sub(1) as usize));
    }
    for note in notes {
        eprintln!("  = note: {note}");
    }
    for help in helps {
        eprintln!("  = help: {help}");
    }
}

fn report_runtime_error(error: &XError, source: &str) {
    eprintln!("error: {}", error.message);
    if let Some(location) = &error.location {
        eprintln!(
            " --> {}:{}:{}",
            location.source_name.as_deref().unwrap_or(SOURCE),
            location.line,
            location.column
        );
        if let Some(text) = source.lines().nth(location.line.saturating_sub(1) as usize) {
            let gutter = location.line.to_string();
            let pad = " ".repeat(gutter.len());
            eprintln!("{pad} |");
            eprintln!("{gutter} | {text}");
            eprintln!(
                "{pad} | {}^",
                " ".repeat(location.column.saturating_sub(1) as usize)
            );
        }
    }
}

fn exit_call(line: &str, session: &Session) -> Option<i32> {
    for name in ["exit", "quit"] {
        if let Some(rest) = line.strip_prefix(name) {
            let rest = rest.trim();
            if !rest.starts_with('(') || !rest.ends_with(')') {
                continue;
            }
            if session.has_global(name) {
                continue;
            }
            let argument = rest[1..rest.len() - 1].trim();
            return Some(
                argument
                    .parse::<i32>()
                    .ok()
                    .filter(|code| (0..=255).contains(code))
                    .unwrap_or(1),
            );
        }
    }
    None
}

fn exit_code(message: &str) -> i32 {
    message
        .parse::<i32>()
        .ok()
        .filter(|code| (0..=255).contains(code))
        .unwrap_or(1)
}

fn suggestions(prefix: &str, names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in crate::lsp::catalog::KEYWORDS
        .iter()
        .chain(crate::lsp::catalog::TYPES.iter())
        .chain(crate::lsp::catalog::BUILTINS.iter())
        .chain(crate::lsp::catalog::CLASSES.iter())
    {
        if item.label.starts_with(prefix) {
            out.push(item.label.to_string());
        }
    }
    for name in names {
        if name.starts_with(prefix) {
            out.push(name.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn completion_word(line: &str) -> &str {
    line.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .next_back()
        .unwrap_or("")
}

enum Input {
    Line(String),
    Eof,
    Interrupted,
}

struct LineReader {
    raw: Option<RawTerminal>,
    history: Vec<String>,
    history_index: usize,
}

impl LineReader {
    fn new() -> Self {
        let raw = if io::stdin().is_terminal() {
            RawTerminal::enter().ok()
        } else {
            None
        };
        Self {
            raw,
            history: Vec::new(),
            history_index: 0,
        }
    }

    fn read_entry(&mut self, prompt: &str, names: &[String]) -> io::Result<Input> {
        if let Some(raw) = &mut self.raw {
            raw.read_line(prompt, &mut self.history, &mut self.history_index, names)
        } else {
            print!("{prompt}");
            io::stdout().flush()?;
            let mut line = String::new();
            let read = io::stdin().lock().read_line(&mut line)?;
            if read == 0 {
                return Ok(Input::Eof);
            }
            let line = line.trim_end_matches(['\n', '\r']).to_string();
            if !line.trim().is_empty() {
                self.history.push(line.clone());
            }
            Ok(Input::Line(line))
        }
    }
}

struct RawTerminal {
    tty: std::fs::File,
    saved: String,
}

impl RawTerminal {
    fn enter() -> io::Result<Self> {
        let tty = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")?;
        let saved = Self::stty(&tty, &["-g"])?;
        Self::apply(
            &tty,
            &["-icanon", "-isig", "-echo", "min", "1", "time", "0"],
        )?;
        Ok(Self { tty, saved })
    }

    fn stty(tty: &std::fs::File, args: &[&str]) -> io::Result<String> {
        let output = Command::new("stty")
            .args(args)
            .stdin(Stdio::from(tty.try_clone()?))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other("stty failed"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn apply(tty: &std::fs::File, args: &[&str]) -> io::Result<()> {
        let status = Command::new("stty")
            .args(args)
            .stdin(Stdio::from(tty.try_clone()?))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("stty failed"))
        }
    }

    fn read_line(
        &mut self,
        prompt: &str,
        history: &mut Vec<String>,
        history_index: &mut usize,
        names: &[String],
    ) -> io::Result<Input> {
        let mut line = String::new();
        print!("{prompt}");
        io::stdout().flush()?;
        loop {
            let Some(ch) = read_char(&mut self.tty)? else {
                return Ok(Input::Eof);
            };
            match ch {
                '\r' | '\n' => {
                    print!("\r\n");
                    io::stdout().flush()?;
                    if !line.trim().is_empty() {
                        history.push(line.clone());
                    }
                    *history_index = history.len();
                    return Ok(Input::Line(line));
                }
                '\u{3}' => {
                    print!("^C\r\n");
                    io::stdout().flush()?;
                    *history_index = history.len();
                    return Ok(Input::Interrupted);
                }
                '\u{4}' => {
                    if line.is_empty() {
                        return Ok(Input::Eof);
                    }
                }
                '\u{7f}' | '\u{8}' => {
                    if line.pop().is_some() {
                        print!("\u{8} \u{8}");
                        io::stdout().flush()?;
                    }
                }
                '\t' => {
                    complete(&mut line, prompt, names)?;
                }
                '\u{1b}' => {
                    let mut seq = [0u8; 2];
                    self.tty.read_exact(&mut seq)?;
                    match seq {
                        [b'[', b'A'] => {
                            if *history_index > 0 {
                                *history_index -= 1;
                                line = history[*history_index].clone();
                                redraw(prompt, &line)?;
                            }
                        }
                        [b'[', b'B'] => {
                            if *history_index < history.len() {
                                *history_index += 1;
                                line = history.get(*history_index).cloned().unwrap_or_default();
                                redraw(prompt, &line)?;
                            }
                        }
                        _ => {}
                    }
                }
                character if !character.is_control() => {
                    line.push(character);
                    print!("{character}");
                    io::stdout().flush()?;
                }
                _ => {}
            }
        }
    }
}

impl Drop for RawTerminal {
    fn drop(&mut self) {
        if !self.saved.is_empty() {
            let _ = Self::apply(&self.tty, &[self.saved.as_str()]);
        }
    }
}

fn read_char(tty: &mut std::fs::File) -> io::Result<Option<char>> {
    let mut first = [0u8; 1];
    if tty.read(&mut first)? == 0 {
        return Ok(None);
    }
    let width = match first[0] {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    };
    let mut bytes = vec![first[0]];
    if width > 1 {
        let mut rest = vec![0u8; width - 1];
        tty.read_exact(&mut rest)?;
        bytes.extend(rest);
    }
    Ok(std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.chars().next()))
}

fn complete(line: &mut String, prompt: &str, names: &[String]) -> io::Result<()> {
    let word = completion_word(line).to_string();
    let candidates = suggestions(&word, names);
    if candidates.is_empty() {
        return Ok(());
    }
    if candidates.len() == 1 {
        let suffix = candidates[0][word.len()..].to_string();
        line.push_str(&suffix);
        print!("{suffix}");
        io::stdout().flush()?;
        return Ok(());
    }
    let common = common_prefix(&candidates);
    if common.len() > word.len() {
        let suffix = common[word.len()..].to_string();
        line.push_str(&suffix);
        print!("{suffix}");
        io::stdout().flush()?;
        return Ok(());
    }
    print!("\r\n{}\r\n{prompt}{line}", candidates.join("  "));
    io::stdout().flush()
}

fn common_prefix(items: &[String]) -> String {
    let Some(first) = items.first() else {
        return String::new();
    };
    let mut end = first.len();
    for item in &items[1..] {
        end = end.min(item.len());
        while end > 0 && !item.is_char_boundary(end) {
            end -= 1;
        }
        while !first[..end].eq(&item[..end]) {
            end -= 1;
            while end > 0 && !first.is_char_boundary(end) {
                end -= 1;
            }
        }
    }
    first[..end].to_string()
}

fn redraw(prompt: &str, line: &str) -> io::Result<()> {
    print!("\r\u{1b}[K{prompt}{line}");
    io::stdout().flush()
}
