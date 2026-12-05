//! Document analysis for the language server: diagnostics straight from
//! the real pipeline (lexer → parser → compiler → strict typing), plus
//! the symbol table that backs completion, hover, definition, and
//! references.

use std::collections::HashMap;

use crate::ast::{
    AssignmentTarget, ClassMemberKind, ClassicForInit, Decl, DeclKind, Expr, ExprKind,
    FunctionDecl, Modifiers, Parameter, Pattern, Program, Stmt, StmtKind, VarDecl,
};
use crate::compiler;
use crate::diagnostics::{Position, Span};
use crate::lexer::{Lexer, LexerOptions, Token, TokenKind};
use crate::parser::{Parser, ParserOptions};

/// Knobs the client sends as `initializationOptions` (and later through
/// `workspace/didChangeConfiguration`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Gate for type-level diagnostics (the strict pass below).
    pub enable_type_checking: bool,
    /// Run the `[features] strict_typing` walk after a clean parse.
    pub strict_typing: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enable_type_checking: true,
            strict_typing: false,
        }
    }
}

// ── position mapping ───────────────────────────────────────────────────

/// Line/column translation between the AST's 1-based scalar (Unicode
/// scalar value) coordinates and LSP's 0-based UTF-16 positions.
#[derive(Clone, Debug)]
pub struct LineMap {
    /// Line contents with `\n` (and a preceding `\r`) stripped.
    lines: Vec<String>,
}

impl LineMap {
    /// Index every line of `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        let lines = source
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
            .collect();
        Self { lines }
    }

    /// Number of lines (always ≥ 1).
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The text of `line0` (0-based, clamped).
    #[must_use]
    pub fn line(&self, line0: u32) -> &str {
        self.lines.get(line0 as usize).map_or("", String::as_str)
    }

    /// 1-based scalar position → LSP `(line, character)` in UTF-16 units.
    #[must_use]
    pub fn to_lsp(&self, line: u32, column: u32) -> (u32, u32) {
        let line0 = line.saturating_sub(1);
        let text = self.line(line0);
        let wanted = column.saturating_sub(1) as usize;
        let mut units = 0usize;
        let mut seen = 0usize;
        for ch in text.chars() {
            if seen >= wanted {
                break;
            }
            units += ch.len_utf16();
            seen += 1;
        }
        // Past the end of the line: clamp to its exclusive end.
        if seen < wanted {
            units = text.encode_utf16().count();
        }
        (line0, units as u32)
    }

    /// LSP `(line, character)` → 0-based `(line, scalar column)`.
    #[must_use]
    pub fn to_scalar(&self, line0: u32, character: u32) -> (u32, u32) {
        let text = self.line(line0);
        let mut units = 0u32;
        let mut seen = 0u32;
        for ch in text.chars() {
            if units >= character {
                break;
            }
            units += ch.len_utf16() as u32;
            seen += 1;
        }
        (line0, seen)
    }

    /// Byte offset of 0-based `(line, scalar column)` inside `source`.
    #[must_use]
    pub fn byte_offset(&self, source: &str, line0: u32, scalar_column: u32) -> usize {
        let mut offset = 0usize;
        for (index, line) in self.lines.iter().enumerate() {
            if index == line0 as usize {
                let byte = line
                    .char_indices()
                    .nth(scalar_column as usize)
                    .map_or(line.len(), |(byte, _)| byte);
                return offset + byte;
            }
            // +1 for the '\n' that split() consumed.
            offset += line.len() + 1;
        }
        source.len()
    }

    /// The whole document as one LSP range.
    #[must_use]
    pub fn full_range(&self) -> ((u32, u32), (u32, u32)) {
        let last = (self.lines.len() - 1) as u32;
        let end = self
            .lines
            .last()
            .map_or(0, |line| line.encode_utf16().count());
        ((0, 0), (last, end as u32))
    }
}

/// An inclusive 1-based span end → LSP-exclusive end position.
fn span_range(map: &LineMap, span: Span) -> ((u32, u32), (u32, u32)) {
    let start = if span.start.line == 0 {
        (0, 0)
    } else {
        map.to_lsp(span.start.line, span.start.column)
    };
    let end = if span.end.line == 0 || span.end.column == 0 {
        // Zero-width span: underline one character.
        (start.0, start.1 + 1)
    } else {
        // `end` is the last covered character; LSP wants one past it.
        map.to_lsp(span.end.line, span.end.column + 1)
    };
    (start, end.max((start.0, start.1 + 1)))
}

// ── diagnostics ────────────────────────────────────────────────────────

/// One publishable diagnostic, already in LSP coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    /// Inclusive start `(line, character)`.
    pub start: (u32, u32),
    /// Exclusive end `(line, character)`.
    pub end: (u32, u32),
    /// Diagnostic text.
    pub message: String,
    /// LSP `DiagnosticSeverity` (1 = error, 2 = warning).
    pub severity: u8,
}

// ── symbols ────────────────────────────────────────────────────────────

/// What a [`Symbol`] names, mapped onto LSP `SymbolKind` /
/// `CompletionItemKind` by the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymKind {
    /// `let` / `const` binding (also loop/catch bindings).
    Variable,
    /// Top-level or nested function.
    Function,
    /// `class`.
    Class,
    /// `interface`.
    Interface,
    /// `enum`.
    Enum,
    /// One `enum` member.
    EnumMember,
    /// `type Name = …`.
    TypeAlias,
    /// `namespace`.
    Namespace,
    /// Class field.
    Field,
    /// Class / interface method.
    Method,
    /// Function parameter.
    Parameter,
    /// Bound name from an `import`.
    Import,
}

/// One declared name in the document.
#[derive(Clone, Debug)]
pub struct Symbol {
    /// The bound name.
    pub name: String,
    /// What kind of declaration it is.
    pub kind: SymKind,
    /// Pop-up detail (`let integer count`, `function main(): void`, …).
    pub detail: String,
    /// Span of the whole declaration (1-based, inclusive).
    pub span: Span,
    /// Span of the name token alone (best effort; falls back to the
    /// declaration's start when no token matches).
    pub name_span: Span,
    /// Value type for variables (annotated or inferred), field type for
    /// fields.
    pub type_name: Option<String>,
    /// Declared return type of functions/methods.
    pub return_type: Option<String>,
    /// Owning class/interface/enum name for members.
    pub parent: Option<String>,
}

/// Everything the feature handlers need about one document revision.
#[derive(Clone, Debug)]
pub struct Analysis {
    /// Problems to publish (lex/parse/compile/strict).
    pub diagnostics: Vec<Diag>,
    /// Declared names, in source order (parents before children).
    pub symbols: Vec<Symbol>,
    /// Top-level keys of `let name = { … }` object literals, by binding.
    pub object_keys: HashMap<String, Vec<String>>,
    /// Identifier tokens (comments dropped) for reference search.
    pub tokens: Vec<Token>,
    /// The parsed program when the parser produced one (even partial).
    pub program: Option<Program>,
    /// Position map for this revision's text.
    pub map: LineMap,
    /// True when lexing and parsing reported nothing.
    pub clean: bool,
}

/// Analyze `source` (a file named `name`) under `settings`.
#[must_use]
pub fn analyze(source: &str, name: &str, settings: Settings) -> Analysis {
    let map = LineMap::new(source);
    let mut diagnostics: Vec<Diag> = Vec::new();

    // 1. Lex (recovering) — bad characters become diagnostics.
    let lexer_options = LexerOptions {
        source_name: Some(name.to_string()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, lexer_options);
    let tokens = match lexer.tokenize() {
        Ok(tokens) => tokens,
        Err(error) => {
            diagnostics.push(lex_diag(&map, &error.message, error.line, error.column));
            Vec::new()
        }
    };
    for error in lexer.errors() {
        diagnostics.push(lex_diag(&map, &error.message, error.line, error.column));
    }

    // 2. Parse (recovering) — the partial program still feeds symbols.
    let mut program: Option<Program> = None;
    let mut parse_failed = false;
    // Kept before `Parser::new` consumes the stream: references search
    // identifier tokens (comments were already dropped by the lexer).
    let reference_tokens = tokens.clone();
    if !tokens.is_empty() {
        let options = ParserOptions {
            source_name: Some(name.to_string()),
            recover_errors: true,
            ..ParserOptions::default()
        };
        let mut parser = Parser::new(tokens, options);
        match parser.parse() {
            Ok(parsed) => {
                for error in parser.errors() {
                    diagnostics.push(span_diag(&map, &error.message, error.span));
                }
                program = Some(parsed);
            }
            Err(error) => {
                diagnostics.push(span_diag(&map, &error.message, error.span));
                parse_failed = true;
            }
        }
    }

    let clean = diagnostics.is_empty() && !parse_failed;

    // 3. Compile + optional strict typing on a clean single file.
    if clean {
        if let Some(parsed) = program.as_mut() {
            for declaration in &mut parsed.declarations {
                declaration.source_name = Some(name.to_string());
            }
            if let Err(diagnostic) = compiler::compile(parsed) {
                diagnostics.push(span_diag(&map, &diagnostic.message, diagnostic.span));
            } else if settings.enable_type_checking {
                for item in crate::type_checker::check(&parsed.declarations, name) {
                    diagnostics.push(error_item_diag(&map, &item));
                }
                if settings.strict_typing {
                    for item in crate::strict_typing::check(&parsed.declarations, name) {
                        diagnostics.push(error_item_diag(&map, &item));
                    }
                }
            }
        }
    }

    // 4. Symbols for completion / hover / definition / references.
    let mut symbols = Vec::new();
    let mut object_keys = HashMap::new();
    if let Some(parsed) = program.as_ref() {
        let mut collector = Collector {
            symbols: Vec::new(),
            object_keys: HashMap::new(),
        };
        collector.declarations(&parsed.declarations);
        symbols = collector.symbols;
        object_keys = collector.object_keys;
    }
    let identifier_tokens: Vec<Token> = reference_tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Identifier)
        .cloned()
        .collect();
    assign_name_spans(&mut symbols, &identifier_tokens);

    Analysis {
        clean,
        diagnostics,
        symbols,
        object_keys,
        tokens: identifier_tokens,
        program,
        map,
    }
}

fn lex_diag(map: &LineMap, message: &str, line: u32, column: u32) -> Diag {
    let start = map.to_lsp(line.max(1), column.max(1));
    // Underline the word (or number) at the position, like the CLI caret.
    let text = map.line(start.0);
    let (_, scalar0) = map.to_scalar(start.0, start.1);
    let mut length = 0usize;
    for ch in text.chars().skip(scalar0 as usize) {
        if ch.is_alphanumeric() || ch == '_' {
            length += 1;
        } else {
            break;
        }
    }
    let length = length.max(1);
    let end = map.to_lsp(line.max(1), column.max(1) + length as u32);
    Diag {
        start,
        end: (end.0, end.1.max(start.1 + 1)),
        message: message.to_string(),
        severity: 1,
    }
}

fn span_diag(map: &LineMap, message: &str, span: Span) -> Diag {
    let (start, end) = span_range(map, span);
    Diag {
        start,
        end,
        message: message.to_string(),
        severity: 1,
    }
}

fn error_item_diag(map: &LineMap, item: &crate::api::ErrorItem) -> Diag {
    let line = item.line.unwrap_or(1);
    let column = item.column.unwrap_or(1);
    let start = map.to_lsp(line, column);
    let end = match (item.end_line, item.end_column) {
        (Some(end_line), Some(end_column)) if end_line >= line => {
            let position = map.to_lsp(end_line, end_column + 1);
            position.max((start.0, start.1 + 1))
        }
        _ => (start.0, start.1 + 1),
    };
    let mut message = item.message.clone();
    for note in &item.notes {
        message.push_str("\n= note: ");
        message.push_str(note);
    }
    for help in &item.helps {
        message.push_str("\n= help: ");
        message.push_str(help);
    }
    Diag {
        start,
        end,
        message,
        severity: 1,
    }
}

// ── symbol collection ──────────────────────────────────────────────────

struct Collector {
    symbols: Vec<Symbol>,
    object_keys: HashMap<String, Vec<String>>,
}

impl Collector {
    fn declarations(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            self.declaration(declaration);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn declaration(&mut self, declaration: &Decl) {
        match &declaration.kind {
            DeclKind::Function(function) => self.function(function, declaration.span, None),
            DeclKind::Class(class) => {
                let kind = if class.is_interface {
                    SymKind::Interface
                } else {
                    SymKind::Class
                };
                let mut detail = if class.is_interface {
                    "interface ".to_string()
                } else {
                    "class ".to_string()
                };
                detail.push_str(&class.name);
                if !class.generic_parameters.is_empty() {
                    detail.push('<');
                    detail.push_str(&class.generic_parameters.join(", "));
                    detail.push('>');
                }
                if let Some(parent) = &class.parent_name {
                    detail.push_str(" extends ");
                    detail.push_str(parent);
                }
                if !class.implemented_types.is_empty() {
                    detail.push_str(" implements ");
                    detail.push_str(&class.implemented_types.join(", "));
                }
                self.symbols.push(Symbol {
                    name: class.name.clone(),
                    kind,
                    detail,
                    span: declaration.span,
                    name_span: declaration.span,
                    type_name: Some(class.name.clone()),
                    return_type: None,
                    parent: None,
                });
                for member in &class.members {
                    match &member.kind {
                        ClassMemberKind::Field(field) => {
                            self.variable(field, member.span, Some(&class.name));
                        }
                        ClassMemberKind::Method(method) => {
                            self.function(method, member.span, Some(&class.name));
                        }
                        ClassMemberKind::MapEntry(entry) => {
                            for field in &entry.members {
                                self.variable(field, member.span, Some(&class.name));
                            }
                        }
                        ClassMemberKind::NestedClass(nested) => {
                            self.declaration(&Decl::new(
                                DeclKind::Class((**nested).clone()),
                                member.span,
                            ));
                        }
                    }
                }
            }
            DeclKind::Enum(item) => self.enum_decl(item, declaration.span, None),
            DeclKind::TypeAlias(alias) => self.symbols.push(Symbol {
                name: alias.name.clone(),
                kind: SymKind::TypeAlias,
                detail: format!("type {} = {};", alias.name, alias.type_name),
                span: declaration.span,
                name_span: declaration.span,
                type_name: Some(alias.type_name.clone()),
                return_type: None,
                parent: None,
            }),
            DeclKind::Namespace(namespace) => {
                self.symbols.push(Symbol {
                    name: namespace.name.clone(),
                    kind: SymKind::Namespace,
                    detail: format!("namespace {}", namespace.name),
                    span: declaration.span,
                    name_span: declaration.span,
                    type_name: Some(namespace.name.clone()),
                    return_type: None,
                    parent: None,
                });
                self.declarations(&namespace.declarations);
            }
            DeclKind::Import(import) => {
                for target in &import.targets {
                    if import.wildcard {
                        continue; // file wildcards flatten names we cannot see
                    }
                    let name = target
                        .alias
                        .clone()
                        .unwrap_or_else(|| last_segment(&target.path));
                    self.symbols.push(Symbol {
                        name,
                        kind: SymKind::Import,
                        detail: format!("import {}", target.path),
                        span: declaration.span,
                        name_span: declaration.span,
                        type_name: None,
                        return_type: None,
                        parent: None,
                    });
                }
            }
            DeclKind::Package(_) => {}
            DeclKind::Statement(statement) => self.statement(statement, None),
        }
    }

    fn function(&mut self, function: &FunctionDecl, span: Span, parent: Option<&str>) {
        let detail = function_detail(function);
        self.symbols.push(Symbol {
            name: function.name.clone(),
            kind: if parent.is_some() {
                SymKind::Method
            } else {
                SymKind::Function
            },
            detail,
            span,
            name_span: span,
            type_name: None,
            return_type: function.return_type.clone(),
            parent: parent.map(str::to_string),
        });
        self.parameters(&function.parameters, span);
        for statement in &function.body {
            self.statement(statement, None);
        }
    }

    fn parameters(&mut self, parameters: &[Parameter], span: Span) {
        for parameter in parameters {
            let detail = match &parameter.type_name {
                Some(type_name) => format!("{}: {}", parameter.name, type_name),
                None => parameter.name.clone(),
            };
            self.symbols.push(Symbol {
                name: parameter.name.clone(),
                kind: SymKind::Parameter,
                detail,
                span,
                name_span: Span::at(span.start.line, span.start.column),
                type_name: parameter.type_name.clone(),
                return_type: None,
                parent: None,
            });
        }
    }

    fn enum_decl(&mut self, item: &crate::ast::EnumDecl, span: Span, parent: Option<&str>) {
        let members = item
            .members
            .iter()
            .map(|member| member.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        self.symbols.push(Symbol {
            name: item.name.clone(),
            kind: SymKind::Enum,
            detail: format!("enum {} {{ {} }}", item.name, members),
            span,
            name_span: span,
            type_name: Some(item.name.clone()),
            return_type: None,
            parent: parent.map(str::to_string),
        });
        for member in &item.members {
            self.symbols.push(Symbol {
                name: member.name.clone(),
                kind: SymKind::EnumMember,
                detail: format!("{}.{}", item.name, member.name),
                span,
                name_span: Span::at(span.start.line, span.start.column),
                type_name: Some(item.name.clone()),
                return_type: None,
                parent: Some(item.name.clone()),
            });
        }
    }

    fn variable(&mut self, variable: &VarDecl, span: Span, parent: Option<&str>) {
        let keyword = if variable.constant { "const" } else { "let" };
        let type_name = variable.type_name.clone().or_else(|| {
            variable
                .initializer
                .as_ref()
                .and_then(|value| self.infer(value))
        });
        let detail = match &type_name {
            Some(type_name) => format!("{keyword} {type_name} {}", variable.name),
            None => format!("{keyword} {}", variable.name),
        };
        self.symbols.push(Symbol {
            name: variable.name.clone(),
            kind: if parent.is_some() {
                SymKind::Field
            } else {
                SymKind::Variable
            },
            detail,
            span,
            name_span: span,
            type_name,
            return_type: None,
            parent: parent.map(str::to_string),
        });
        if let Some(initializer) = &variable.initializer {
            if let ExprKind::Object(literal) = &initializer.kind {
                let keys: Vec<String> = literal
                    .entries
                    .iter()
                    .filter_map(|entry| entry.key.clone())
                    .collect();
                if !keys.is_empty() && !variable.name.is_empty() {
                    self.object_keys.insert(variable.name.clone(), keys);
                }
            }
        }
        if let Some(pattern) = &variable.pattern {
            self.pattern(pattern, span, parent);
        }
    }

    fn pattern(&mut self, pattern: &Pattern, span: Span, parent: Option<&str>) {
        match pattern {
            Pattern::Binding(name) => {
                let detail = format!("let {name}");
                self.symbols.push(Symbol {
                    name: name.clone(),
                    kind: if parent.is_some() {
                        SymKind::Field
                    } else {
                        SymKind::Variable
                    },
                    detail,
                    span,
                    name_span: Span::at(span.start.line, span.start.column),
                    type_name: None,
                    return_type: None,
                    parent: parent.map(str::to_string),
                });
            }
            Pattern::Array { items, rest_name } => {
                for item in items {
                    self.pattern(item, span, parent);
                }
                if let Some(rest) = rest_name {
                    self.pattern(&Pattern::Binding(rest.clone()), span, parent);
                }
            }
            Pattern::Object { fields, rest_name } => {
                for field in fields {
                    self.pattern(&field.pattern, span, parent);
                }
                if let Some(rest) = rest_name {
                    self.pattern(&Pattern::Binding(rest.clone()), span, parent);
                }
            }
            Pattern::Default { pattern, .. } => self.pattern(pattern, span, parent),
            Pattern::Or(alternatives) => {
                for alternative in alternatives {
                    self.pattern(alternative, span, parent);
                }
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_lines)]
    fn statement(&mut self, statement: &Stmt, parent: Option<&str>) {
        match &statement.kind {
            StmtKind::Block(statements) => {
                for inner in statements {
                    self.statement(inner, parent);
                }
            }
            StmtKind::Variable(variable) => self.variable(variable, statement.span, parent),
            StmtKind::Function(function) => self.function(function, statement.span, parent),
            StmtKind::Enum(item) => self.enum_decl(item, statement.span, parent),
            StmtKind::If(branch) => {
                for inner in &branch.then_branch {
                    self.statement(inner, parent);
                }
                if let Some(else_branch) = &branch.else_branch {
                    self.statement(else_branch, parent);
                }
            }
            StmtKind::While(wh) => {
                for inner in &wh.body {
                    self.statement(inner, parent);
                }
            }
            StmtKind::DoWhile(looped) => {
                for inner in &looped.body {
                    self.statement(inner, parent);
                }
            }
            StmtKind::For(looped) => {
                if !looped.variable.is_empty() {
                    let variable = VarDecl {
                        name: looped.variable.clone(),
                        type_name: looped.type_name.clone(),
                        initializer: None,
                        constant: looped.constant,
                        modifiers: Modifiers::default(),
                        pattern: None,
                    };
                    self.variable(&variable, statement.span, parent);
                }
                if let Some(pattern) = &looped.binding_pattern {
                    self.pattern(pattern, statement.span, parent);
                }
                for inner in &looped.body {
                    self.statement(inner, parent);
                }
            }
            StmtKind::ClassicFor(looped) => {
                if let Some(ClassicForInit::Variable(variable)) = &looped.initializer {
                    self.variable(variable, statement.span, parent);
                }
                for inner in &looped.body {
                    self.statement(inner, parent);
                }
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    for inner in &case.body {
                        self.statement(inner, parent);
                    }
                }
            }
            StmtKind::Try(try_statement) => {
                for inner in &try_statement.body {
                    self.statement(inner, parent);
                }
                for resource in &try_statement.resources {
                    let variable = VarDecl {
                        name: resource.name.clone(),
                        type_name: resource.type_name.clone(),
                        initializer: Some(resource.value.clone()),
                        constant: resource.constant,
                        modifiers: Modifiers::default(),
                        pattern: None,
                    };
                    self.variable(&variable, statement.span, parent);
                }
                for clause in &try_statement.catches {
                    if !clause.name.is_empty() {
                        let variable = VarDecl {
                            name: clause.name.clone(),
                            type_name: clause.types.clone(),
                            initializer: None,
                            constant: false,
                            modifiers: Modifiers::default(),
                            pattern: None,
                        };
                        self.variable(&variable, statement.span, parent);
                    }
                    for inner in &clause.body {
                        self.statement(inner, parent);
                    }
                }
                if let Some(finally) = &try_statement.finally_body {
                    for inner in finally {
                        self.statement(inner, parent);
                    }
                }
            }
            StmtKind::Return(returned) => {
                if let Some(value) = &returned.value {
                    self.expression(value);
                }
            }
            StmtKind::Throw { value } => self.expression(value),
            StmtKind::Expression(expression) => self.expression(expression),
            StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn expression(&mut self, expression: &Expr) {
        match &expression.kind {
            ExprKind::Literal(_) | ExprKind::Identifier(_) | ExprKind::This { .. } => {}
            ExprKind::Template(parts) => {
                for part in parts {
                    if let crate::ast::TemplatePart::Expression(inner) = part {
                        self.expression(inner);
                    }
                }
            }
            ExprKind::Array(array) => {
                for item in &array.items {
                    self.expression(item);
                }
            }
            ExprKind::Object(object) => {
                for entry in &object.entries {
                    self.expression(&entry.value);
                }
            }
            ExprKind::Spread(inner) | ExprKind::Unary { operand: inner, .. } => {
                self.expression(inner);
            }
            ExprKind::Binary { left, right, .. } => {
                self.expression(left);
                self.expression(right);
            }
            ExprKind::Conditional(conditional) => {
                self.expression(&conditional.condition);
                self.expression(&conditional.when_true);
                self.expression(&conditional.when_false);
            }
            ExprKind::Assignment(assignment) => {
                if let AssignmentTarget::Expr(target) = &assignment.target {
                    self.expression(target);
                }
                self.expression(&assignment.value);
            }
            ExprKind::Call {
                callee, arguments, ..
            } => {
                self.expression(callee);
                for argument in arguments {
                    self.expression(argument);
                }
            }
            ExprKind::Member { object, .. } => self.expression(object),
            ExprKind::Index { object, index } => {
                self.expression(object);
                self.expression(index);
            }
            ExprKind::OptionalChain(chain) => {
                self.expression(&chain.object);
                for segment in &chain.segments {
                    match &segment.kind {
                        crate::ast::SegmentKind::Member(_) => {}
                        crate::ast::SegmentKind::Index(index) => self.expression(index),
                        crate::ast::SegmentKind::Call(arguments) => {
                            for argument in arguments {
                                self.expression(argument);
                            }
                        }
                    }
                }
            }
            ExprKind::New { arguments, .. } => {
                for argument in arguments {
                    self.expression(argument);
                }
            }
            ExprKind::Function(function) => {
                self.parameters(&function.parameters, expression.span);
                for statement in &function.body {
                    self.statement(statement, None);
                }
            }
            ExprKind::Match(matched) => {
                self.expression(&matched.value);
                for arm in &matched.arms {
                    if let Some(guard) = &arm.guard {
                        self.expression(guard);
                    }
                    match &arm.body {
                        crate::ast::MatchArmBody::Block(statements) => {
                            for statement in statements {
                                self.statement(statement, None);
                            }
                        }
                        crate::ast::MatchArmBody::Expression(value) => self.expression(value),
                    }
                }
            }
            ExprKind::Await(inner) => self.expression(inner),
            ExprKind::ImportCall(call) => {
                for argument in &call.arguments {
                    self.expression(argument);
                }
            }
        }
    }

    /// Best-effort value type of an initializer, for `let` details and
    /// `receiver.` member completion (the playground's `inferVarType`).
    fn infer(&self, expression: &Expr) -> Option<String> {
        match &expression.kind {
            ExprKind::Literal(literal) => Some(literal.type_name().to_string()),
            ExprKind::Template(_) => Some("string".to_string()),
            ExprKind::Array(_) => Some("array".to_string()),
            ExprKind::Object(_) => Some("object".to_string()),
            ExprKind::Function(_) => Some("function".to_string()),
            ExprKind::New { class_name, .. } => Some(base_type(class_name)),
            ExprKind::Identifier(name) => self.lookup_type(name),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Identifier(name) => self.lookup_return(name),
                _ => None,
            },
            ExprKind::Await(inner) => self.infer(inner),
            ExprKind::Unary { op, operand } => match op {
                crate::ast::UnaryOp::Not => Some("boolean".to_string()),
                _ => self.infer(operand),
            },
            ExprKind::Binary { left, .. } => self.infer(left),
            ExprKind::Conditional(conditional) => self.infer(&conditional.when_true),
            ExprKind::Assignment(assignment) => self.infer(&assignment.value),
            _ => None,
        }
    }

    /// The value type another binding names. Types were inferred during
    /// collection in source order, so `let b = a` already carries `a`'s
    /// type; no second hop is needed here.
    fn lookup_type(&self, name: &str) -> Option<String> {
        self.symbols
            .iter()
            .rev()
            .find(|symbol| symbol.name == name && symbol.type_name.is_some())
            .and_then(|symbol| symbol.type_name.clone())
    }

    fn lookup_return(&self, name: &str) -> Option<String> {
        self.symbols
            .iter()
            .rev()
            .find(|symbol| symbol.name == name && symbol.return_type.is_some())
            .and_then(|symbol| symbol.return_type.clone())
    }
}

fn last_segment(path: &str) -> String {
    path.rsplit('.').next().unwrap_or(path).to_string()
}

/// Strip generic arguments from a type name (`Box<T>` → `Box`).
fn base_type(name: &str) -> String {
    name.split('<').next().unwrap_or(name).trim().to_string()
}

/// `function name(parameters): return` (with `async` when declared).
fn function_detail(function: &FunctionDecl) -> String {
    let parameters = function
        .parameters
        .iter()
        .map(|parameter| match &parameter.type_name {
            Some(type_name) => format!("{}: {}", parameter.name, type_name),
            None => parameter.name.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let returns = function
        .return_type
        .as_deref()
        .map_or(String::new(), |type_name| format!(": {type_name}"));
    let async_prefix = if function.is_async { "async " } else { "" };
    format!(
        "{async_prefix}function {}({parameters}){returns}",
        function.name
    )
}

/// Point each symbol's `name_span` at its first matching identifier token
/// inside the declaration (the token stream has no name spans of its own).
fn assign_name_spans(symbols: &mut [Symbol], tokens: &[Token]) {
    for symbol in symbols.iter_mut() {
        let mut best: Option<&Token> = None;
        for token in tokens {
            if token.value != symbol.name {
                continue;
            }
            let position = Position::new(token.line, token.column);
            if position < symbol.span.start || position > symbol.span.end {
                continue;
            }
            if best.is_none_or(|current| position < Position::new(current.line, current.column)) {
                best = Some(token);
            }
        }
        symbol.name_span = match best {
            Some(token) => {
                let length = symbol.name.chars().count().max(1) as u32;
                Span::new(
                    Position::new(token.line, token.column),
                    Position::new(token.line, token.column + length - 1),
                )
            }
            None => Span::at(symbol.span.start.line, symbol.span.start.column),
        };
    }
}

// ── position helpers used by the handlers ──────────────────────────────

/// A word under the cursor: `(text, start, end)` in LSP positions.
type WordSpan = (String, (u32, u32), (u32, u32));

/// The identifier (or number) under a 0-based LSP position, with its
/// range — `None` when the position sits on nothing word-like.
#[must_use]
pub fn word_at(map: &LineMap, line0: u32, character: u32) -> Option<WordSpan> {
    let text = map.line(line0);
    let (_, scalar0) = map.to_scalar(line0, character);
    let chars: Vec<char> = text.chars().collect();
    let index = (scalar0 as usize).min(chars.len());
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    if index >= chars.len() || !is_word(chars[index]) {
        // Allow the cursor to sit just past the word (end of typing).
        if index == 0 || index > chars.len() || !is_word(chars[index - 1]) {
            return None;
        }
        return finish_word(map, line0, &chars, index - 1, index - 1);
    }
    let mut start = index;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = index;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    finish_word(map, line0, &chars, start, end - 1)
}

fn finish_word(
    map: &LineMap,
    line0: u32,
    chars: &[char],
    start: usize,
    end_inclusive: usize,
) -> Option<WordSpan> {
    let word: String = chars[start..=end_inclusive].iter().collect();
    if word.is_empty() {
        return None;
    }
    let start_pos = map.to_lsp(line0 + 1, start as u32 + 1);
    let end_pos = map.to_lsp(line0 + 1, end_inclusive as u32 + 2);
    Some((word, start_pos, end_pos))
}

/// Text of `line0` up to `character` (UTF-16 units), for context checks
/// (after `.`, inside `import `, …).
#[must_use]
pub fn line_prefix(map: &LineMap, line0: u32, character: u32) -> String {
    let text = map.line(line0);
    let (_, scalar0) = map.to_scalar(line0, character);
    text.chars().take(scalar0 as usize).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_map_translates_both_directions() {
        let map = LineMap::new("ab\néx");
        assert_eq!(map.to_lsp(1, 1), (0, 0));
        assert_eq!(map.to_lsp(2, 1), (1, 0));
        // `é` is one scalar, one UTF-16 unit.
        assert_eq!(map.to_lsp(2, 2), (1, 1));
        assert_eq!(map.to_scalar(0, 2), (0, 2));
        assert_eq!(map.to_scalar(1, 0), (1, 0));
        assert_eq!(map.to_scalar(1, 1), (1, 1));
        assert_eq!(map.full_range(), ((0, 0), (1, 2)));
    }

    #[test]
    fn line_prefix_stops_at_the_cursor_not_at_the_line_number() {
        // Regression: `line_prefix` destructured `to_scalar` as
        // `(scalar, _)` instead of `(_, scalar)`, so it used the line
        // number as the column. On `p.` (line 4) that returned the whole
        // line and member completion never saw a trailing dot.
        let map = LineMap::new("class Point {\n  int x;\n}\nlet p = new Point();\np.\n");
        assert_eq!(line_prefix(&map, 4, 2), "p.");
        assert_eq!(line_prefix(&map, 0, 5), "class");
        assert_eq!(line_prefix(&map, 4, 1), "p");
    }

    #[test]
    fn analyzes_a_clean_snippet() {
        let source = "function main() {\n    let count = 0;\n}\n";
        let analysis = analyze(source, "sample.x", Settings::default());
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        assert!(analysis.clean);
        let count = analysis
            .symbols
            .iter()
            .find(|symbol| symbol.name == "count")
            .expect("count symbol");
        assert_eq!(count.detail, "let integer count");
    }

    #[test]
    fn reports_a_parse_error_with_a_range() {
        let analysis = analyze("let =", "broken.x", Settings::default());
        assert!(!analysis.clean);
        let diagnostic = analysis
            .diagnostics
            .first()
            .expect("at least one diagnostic");
        assert_eq!(diagnostic.severity, 1);
        assert!(diagnostic.end.1 > diagnostic.start.1 || diagnostic.end.0 > diagnostic.start.0);
    }
}
