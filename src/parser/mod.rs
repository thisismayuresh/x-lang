//! The X parser: turns a token stream into an [`crate::ast::Program`].
//!
//! The parser is a faithful port of the reference implementation in
//! `xlang/parser.py`: the same lookahead hacks, the same error messages, and
//! the same recovery rules.  Type annotations are parsed into the canonical
//! strings the rest of the pipeline expects (`"integer"`,
//! `"record{integer id}"`, `"string|int"`, ...).
//!
//! Every [`crate::ast::Expr`], [`crate::ast::Stmt`], [`crate::ast::Decl`], and
//! [`crate::ast::ClassMember`] carries a span covering the tokens it consumed.

mod declaration;
mod expression;
mod pattern;
mod statement;
mod types;

use crate::ast::{Decl, Program};
use crate::diagnostics::{Diagnostic, Position, Span};
use crate::lexer::{Keyword, Lexer, LexerOptions, Punct, Token, TokenKind};
use std::collections::{BTreeMap, HashSet};

/// Options controlling parsing.
#[derive(Clone, Debug, Default)]
pub struct ParserOptions {
    /// File name for diagnostics.
    pub source_name: Option<String>,
    /// Collect errors instead of stopping at the first one.
    pub recover_errors: bool,
    /// `x.toml` feature gates; an absent key means the feature is enabled.
    pub features: BTreeMap<String, bool>,
}

/// One parse failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The message, spelled exactly as the reference implementation reports it.
    pub message: String,
    /// Where the failure was detected.
    pub span: Span,
    /// The file the failure came from, when known.
    pub source_name: Option<String>,
}

impl ParseError {
    /// Converts the error into a renderable [`Diagnostic`].
    #[must_use]
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut diagnostic = Diagnostic::error(self.message.clone(), self.span);
        if let Some(source_name) = &self.source_name {
            diagnostic = diagnostic.with_source_name(source_name.clone());
        }
        diagnostic
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.source_name {
            Some(name) => write!(formatter, "{} ({}:{})", self.message, name, self.span.start),
            None => write!(formatter, "{} ({})", self.message, self.span.start),
        }
    }
}

impl std::error::Error for ParseError {}

/// Reported when the program nests deeper than [`MAX_NESTING_DEPTH`].
const DEPTH_ERROR_MESSAGE: &str = "Program is nested too deeply to parse";

/// Nesting budget for the recursive descent (expressions, statements,
/// declarations, types, patterns).
///
/// The reference implementation relies on the Python interpreter's frame
/// limit; this counter keeps the Rust parser from exhausting the native call
/// stack while drawing the same line for realistic inputs (a few hundred
/// nested constructs parse, pathological ones are rejected).
const MAX_NESTING_DEPTH: usize = 1000;

/// Keywords that begin a statement; used by error recovery to find the next
/// statement boundary.
#[allow(dead_code)]
const STATEMENT_START_KEYWORDS: [Keyword; 28] = [
    Keyword::Abstract,
    Keyword::Async,
    Keyword::Await,
    Keyword::Break,
    Keyword::Class,
    Keyword::Const,
    Keyword::Continue,
    Keyword::Do,
    Keyword::Enum,
    Keyword::Export,
    Keyword::For,
    Keyword::Function,
    Keyword::If,
    Keyword::Import,
    Keyword::Interface,
    Keyword::Let,
    Keyword::Match,
    Keyword::Namespace,
    Keyword::New,
    Keyword::Package,
    Keyword::Private,
    Keyword::Protected,
    Keyword::Public,
    Keyword::Return,
    Keyword::Throw,
    Keyword::Try,
    Keyword::Type,
    Keyword::While,
];

/// A recursive-descent parser over one file's tokens.
// Expression flags and the recovery/abort switches are independent booleans
// on the parser state; a state machine would obscure the direct port.
#[allow(clippy::struct_excessive_bools)]
pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
    options: ParserOptions,
    in_async_function: bool,
    function_depth: u32,
    expr_logical_seen: bool,
    expr_nullish_seen: bool,
    errors: Vec<ParseError>,
    reported_errors: HashSet<(String, u32, u32, Option<String>)>,
    pending_exports: Vec<(String, Option<String>, Token)>,
    /// Suppresses diagnostics while the parenthesized-arrow lookahead is
    /// speculating, so a failed guess rewinds without leaking errors.
    speculating: bool,
    /// Depth of match scrutinees, where the reference discards speculative
    /// arrow-parameter diagnostics instead of leaking them.
    suppress_speculation_errors: usize,
    /// Last diagnostic leaked by a discarded arrow-parameter guess, reused
    /// instead of cascading into `Expected ')' after arguments`.
    last_speculative_error: Option<ParseError>,
    namespace_depth: u32,
    depth: usize,
    aborted: bool,
}

impl Parser {
    /// Creates a parser over `tokens`.
    ///
    /// [`TokenKind::Comment`] tokens are dropped (the reference lexer never
    /// produces them), and a trailing [`TokenKind::Eof`] is guaranteed.
    pub fn new(mut tokens: Vec<Token>, options: ParserOptions) -> Self {
        tokens.retain(|token| token.kind != TokenKind::Comment);
        if tokens
            .last()
            .is_none_or(|token| token.kind != TokenKind::Eof)
        {
            let (line, column, offset) = match tokens.last() {
                Some(last) => (last.line, last.end_column().saturating_add(1), last.end),
                None => (1, 1, 0),
            };
            tokens.push(Token::new(TokenKind::Eof, "", line, column, offset, offset));
        }
        Self {
            tokens,
            position: 0,
            options,
            in_async_function: false,
            function_depth: 0,
            expr_logical_seen: false,
            expr_nullish_seen: false,
            errors: Vec::new(),
            reported_errors: HashSet::new(),
            pending_exports: Vec::new(),
            speculating: false,
            suppress_speculation_errors: 0,
            last_speculative_error: None,
            namespace_depth: 0,
            depth: 0,
            aborted: false,
        }
    }

    /// Parses all tokens.
    ///
    /// Strict mode (the default): the first error is returned as [`Err`].
    /// Recovery mode: never [`Err`]; errors accumulate in [`Self::errors`].
    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut declarations = Vec::new();
        while !self.check(TokenKind::Eof) && !self.aborted {
            let start_position = self.position;
            match self.declaration() {
                Ok(Some(declaration)) => declarations.push(declaration),
                Ok(None) => {}
                Err(error) => {
                    self.record_error(error)?;
                    if self.aborted {
                        break;
                    }
                    self.synchronize(start_position, false);
                }
            }
        }
        if !self.aborted && !self.pending_exports.is_empty() {
            self.apply_export_specifiers(&mut declarations)?;
        }
        Ok(Program::new(declarations))
    }

    /// Errors collected so far (only populated in recovery mode).
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }

    // -- token stream ------------------------------------------------------

    /// The token about to be consumed.
    fn peek(&self, offset: usize) -> &Token {
        let index = (self.position + offset).min(self.tokens.len() - 1);
        &self.tokens[index]
    }

    /// The most recently consumed token (the last token at position zero,
    /// mirroring the reference implementation's negative indexing).
    fn previous(&self) -> &Token {
        let index = if self.position == 0 {
            self.tokens.len() - 1
        } else {
            self.position - 1
        };
        &self.tokens[index]
    }

    /// Consumes and returns the current token (the end-of-file token is
    /// sticky, exactly like the reference implementation).
    fn advance(&mut self) -> Token {
        if !self.check(TokenKind::Eof) {
            self.position += 1;
        }
        self.previous().clone()
    }

    /// True when the current token has the given kind.
    fn check(&self, kind: TokenKind) -> bool {
        self.peek(0).kind == kind
    }

    /// Consumes the current token when it has the given kind.
    fn match_kind(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            return true;
        }
        false
    }

    /// Consumes the current token when its kind is one of `kinds`.
    fn match_any(&mut self, kinds: &[TokenKind]) -> bool {
        if kinds.contains(&self.peek(0).kind) {
            self.advance();
            return true;
        }
        false
    }

    /// Consumes the current token when it is the given punctuation.
    fn match_punct(&mut self, punct: Punct) -> bool {
        self.match_kind(TokenKind::Punct(punct))
    }

    /// Consumes the current token when it is the given keyword.
    fn match_keyword(&mut self, keyword: Keyword) -> bool {
        self.match_kind(TokenKind::Keyword(keyword))
    }

    /// Consumes the current token when it has the given kind, or fails with
    /// `message` at the current token.
    fn consume(&mut self, kind: TokenKind, message: &str) -> Result<Token, ParseError> {
        if self.check(kind) {
            return Ok(self.advance());
        }
        Err(self.error_here(message))
    }

    /// True when the current token has the given punctuation.
    fn check_punct(&self, punct: Punct) -> bool {
        self.check(TokenKind::Punct(punct))
    }

    /// True when the current token is the given keyword.
    fn check_keyword(&self, keyword: Keyword) -> bool {
        self.check(TokenKind::Keyword(keyword))
    }

    // -- spans -------------------------------------------------------------

    /// Position of the token about to be consumed.
    fn start(&self) -> Position {
        let token = self.peek(0);
        Position::new(token.line, token.column)
    }

    /// Span from `start` to the end of the last consumed token.
    fn finish(&self, start: Position) -> Span {
        let previous = self.previous();
        Span::new(start, Position::new(previous.line, previous.end_column()))
    }

    /// True when a line break separates the previous token from the current
    /// one (automatic semicolon insertion).
    fn line_terminator_before_current(&self) -> bool {
        self.position > 0 && self.peek(0).line > self.previous().line
    }

    // -- errors ------------------------------------------------------------

    /// An error located at the current token.
    fn error_here(&self, message: impl Into<String>) -> ParseError {
        self.error_at(self.peek(0), message)
    }

    /// An error located at `token`.
    fn error_at(&self, token: &Token, message: impl Into<String>) -> ParseError {
        ParseError {
            message: message.into(),
            span: token.span(),
            source_name: self.options.source_name.clone(),
        }
    }

    /// Stores one diagnostic, or returns it when not recovering.
    ///
    /// Diagnostics are deduplicated by message and location so a single
    /// mistake cannot produce the same reported error twice.
    fn record_error(&mut self, mut error: ParseError) -> Result<(), ParseError> {
        if error.source_name.is_none() {
            error.source_name.clone_from(&self.options.source_name);
        }
        if self.speculating {
            // Outside a match scrutinee the reference leaks diagnostics seen
            // while trying an arrow-parameter list even after the candidate
            // is discarded; inside a match scrutinee it discards them.
            if self.suppress_speculation_errors == 0 {
                let key = (
                    error.message.clone(),
                    error.span.start.line,
                    error.span.start.column,
                    error.source_name.clone(),
                );
                if self.reported_errors.insert(key) {
                    self.errors.push(error.clone());
                }
            }
            return Err(error);
        }
        if !self.options.recover_errors {
            return Err(error);
        }
        let key = (
            error.message.clone(),
            error.span.start.line,
            error.span.start.column,
            error.source_name.clone(),
        );
        if self.reported_errors.insert(key) {
            self.errors.push(error);
        }
        Ok(())
    }

    /// Runs the reference implementation's recovery for one failed item:
    /// record the error (or re-raise it when not recovering) and resume at
    /// the next statement boundary.
    ///
    /// Depth-limit errors skip recovery and propagate all the way out, so a
    /// program that nests too deeply stops parsing exactly like the
    /// reference implementation's `RecursionError` handling does.
    fn recover_item_error(
        &mut self,
        error: ParseError,
        start_position: usize,
        stop_at_block_end: bool,
    ) -> Result<(), ParseError> {
        if self.aborted || is_depth_error(&error) {
            self.aborted = true;
            return Err(error);
        }
        self.record_error(error)?;
        self.synchronize(start_position, stop_at_block_end);
        Ok(())
    }

    /// True for the depth-limit diagnostic (including one raised inside a
    /// template literal's sub-parser).
    fn is_depth_error_here(&self) -> bool {
        self.aborted
    }

    /// Resumes parsing after a syntax error at the next statement boundary.
    ///
    /// When the scan starts at the very token the caller began the failed
    /// item with, that token is consumed so recovery makes forward progress
    /// (this bounds every recovery loop by the token count).  Bracket depth
    /// keeps the scan inside the broken construct instead of re-syncing in
    /// the middle of an enclosing one, and the scan stops before keywords
    /// that begin a statement so an independent broken statement on the
    /// same line keeps its own diagnostic instead of being swallowed by the
    /// next `;`.
    fn synchronize(&mut self, start_position: usize, stop_at_block_end: bool) {
        if self.check(TokenKind::Eof) {
            return;
        }
        if stop_at_block_end && self.check_punct(Punct::RBrace) {
            return;
        }
        let mut depth = self.bracket_depth(start_position, self.position);
        if self.position <= start_position {
            let token = self.advance();
            match token.kind {
                TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => {
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
        }
        let limit = self.tokens.len();
        for _ in 0..limit {
            if self.check(TokenKind::Eof) {
                return;
            }
            let kind = self.peek(0).kind;
            if depth == 0 {
                if stop_at_block_end && kind == TokenKind::Punct(Punct::RBrace) {
                    return;
                }
                if kind == TokenKind::Punct(Punct::Semicolon) {
                    self.advance();
                    return;
                }
                if kind == TokenKind::Punct(Punct::LBrace) || is_statement_start(kind) {
                    return;
                }
                if self.peek(0).line > self.previous().line {
                    return;
                }
            }
            match kind {
                TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => {
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
            self.advance();
        }
    }

    /// Bracket nesting between two token positions.
    fn bracket_depth(&self, start: usize, end: usize) -> usize {
        let end = end.min(self.tokens.len());
        let start = start.min(end);
        let mut depth = 0usize;
        for token in &self.tokens[start..end] {
            match token.kind {
                TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => depth += 1,
                TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => {
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
        }
        depth
    }

    // -- feature gates -----------------------------------------------------

    /// Raises when `name` is disabled in `x.toml` (a missing key means the
    /// feature is enabled).
    fn require_feature(&self, name: &str, token: &Token) -> Result<(), ParseError> {
        if self.options.features.get(name).copied().unwrap_or(true) {
            return Ok(());
        }
        Err(self.error_at(
            token,
            format!("Language feature '{name}' is disabled in x.toml"),
        ))
    }

    // -- nesting budget ----------------------------------------------------

    /// Error fired when the recursion budget runs out, located at the token
    /// about to be consumed.
    fn depth_error(&self) -> ParseError {
        self.error_here(DEPTH_ERROR_MESSAGE)
    }

    /// Runs `body` one nesting level deeper, enforcing [`MAX_NESTING_DEPTH`].
    ///
    /// Every recursive construct (declarations, statements, expressions,
    /// types, patterns, class members) enters through this helper.  When the
    /// budget runs out the parser aborts with [`DEPTH_ERROR_MESSAGE`] at the
    /// token about to be consumed — the Rust counterpart of the reference
    /// implementation's `RecursionError` handling.
    fn nest<T>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        self.depth += 1;
        if self.depth > MAX_NESTING_DEPTH {
            self.depth -= 1;
            self.aborted = true;
            return Err(self.depth_error());
        }
        let result = body(self);
        self.depth -= 1;
        result
    }

    /// Consumes a property name after `.` / `?.`.
    ///
    /// JavaScript allows reserved words as property names
    /// (`promise.catch(...)`, `object.new`, ...), so X accepts any keyword
    /// token here and uses its lexeme as the member name.
    fn consume_member_name(&mut self, message: &str) -> Result<String, ParseError> {
        let token = self.peek(0);
        if matches!(token.kind, TokenKind::Identifier | TokenKind::Keyword(_)) {
            return Ok(self.advance().value);
        }
        Err(self.error_here(message))
    }

    /// Consumes a statement terminator: a `;`, or nothing when a `}`, the
    /// end of the file, or a line break makes it optional.
    fn consume_statement_terminator(&mut self, message: &str) -> Result<(), ParseError> {
        if self.match_punct(Punct::Semicolon) {
            return Ok(());
        }
        if self.check_punct(Punct::RBrace)
            || self.check(TokenKind::Eof)
            || self.line_terminator_before_current()
        {
            return Ok(());
        }
        Err(self.error_here(message))
    }

    /// Marks the names of an `export { ... };` specifier list as exported.
    ///
    /// A name may be declared inside a top-level namespace: the specifier
    /// applies to that declaration (nested namespaces included), so a file
    /// can export namespace members for `import module.Ns.member`.
    fn apply_export_specifiers(&mut self, declarations: &mut [Decl]) -> Result<(), ParseError> {
        let pending = std::mem::take(&mut self.pending_exports);
        for (name, _alias, token) in pending {
            let path = export_path(declarations, &name);
            let Some(path) = path else {
                self.record_error(ParseError {
                    message: format!("Cannot export '{name}': no declaration named '{name}'"),
                    span: token.span(),
                    source_name: self.options.source_name.clone(),
                })?;
                continue;
            };
            if let Some(declaration) = navigate(declarations, &path) {
                if let Some(modifiers) = declaration.modifiers_mut() {
                    modifiers.insert(crate::ast::Modifier::Export);
                }
            }
        }
        Ok(())
    }
}

/// True for the depth-limit diagnostic message.
fn is_depth_error(error: &ParseError) -> bool {
    error.message == DEPTH_ERROR_MESSAGE
}

/// True when the token begins a statement (see [`STATEMENT_START_KEYWORDS`]).
const fn is_statement_start(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Punct(Punct::LBrace)
            | TokenKind::Keyword(
                Keyword::Abstract
                    | Keyword::Async
                    | Keyword::Await
                    | Keyword::Break
                    | Keyword::Class
                    | Keyword::Const
                    | Keyword::Continue
                    | Keyword::Do
                    | Keyword::Enum
                    | Keyword::Export
                    | Keyword::For
                    | Keyword::Function
                    | Keyword::If
                    | Keyword::Import
                    | Keyword::Interface
                    | Keyword::Let
                    | Keyword::Match
                    | Keyword::Namespace
                    | Keyword::New
                    | Keyword::Package
                    | Keyword::Private
                    | Keyword::Protected
                    | Keyword::Public
                    | Keyword::Return
                    | Keyword::Throw
                    | Keyword::Try
                    | Keyword::Type
                    | Keyword::While
            )
    )
}

/// Path of declaration indices leading to the named declaration (or its
/// namespace), first match wins — the reference implementation's ordering.
fn export_path(declarations: &[Decl], name: &str) -> Option<Vec<usize>> {
    fn walk(declarations: &[Decl], name: &str, prefix: &mut Vec<usize>) -> Option<Vec<usize>> {
        for (index, declaration) in declarations.iter().enumerate() {
            if let crate::ast::DeclKind::Namespace(namespace) = &declaration.kind {
                if namespace.name == name {
                    let mut path = prefix.clone();
                    path.push(index);
                    return Some(path);
                }
                prefix.push(index);
                let found = walk(&namespace.declarations, name, prefix);
                prefix.pop();
                if found.is_some() {
                    return found;
                }
            } else if is_exportable(&declaration.kind, name) {
                let mut path = prefix.clone();
                path.push(index);
                return Some(path);
            }
        }
        None
    }
    walk(declarations, name, &mut Vec::new())
}

/// True when `kind` is a declaration that can carry the `export` modifier
/// under `name` (class, enum, function, type alias, variable, namespace).
fn is_exportable(kind: &crate::ast::DeclKind, name: &str) -> bool {
    match kind {
        crate::ast::DeclKind::Class(class) => class.name == name,
        crate::ast::DeclKind::Enum(item) => item.name == name,
        crate::ast::DeclKind::Function(function) => function.name == name,
        crate::ast::DeclKind::TypeAlias(alias) => alias.name == name,
        crate::ast::DeclKind::Namespace(namespace) => namespace.name == name,
        crate::ast::DeclKind::Statement(statement) => {
            matches!(&statement.kind, crate::ast::StmtKind::Variable(variable) if variable.name == name)
        }
        crate::ast::DeclKind::Import(_) | crate::ast::DeclKind::Package(_) => false,
    }
}

/// Walks `declarations` along `path`, returning the declaration to mark.
///
/// Every leading index names a namespace to descend into; the final index is
/// the declaration itself.
fn navigate<'a>(declarations: &'a mut [Decl], path: &[usize]) -> Option<&'a mut Decl> {
    let (&last, parents) = path.split_last()?;
    if parents.is_empty() {
        return declarations.get_mut(last);
    }
    let item = declarations.get_mut(parents[0])?;
    let crate::ast::DeclKind::Namespace(namespace) = &mut item.kind else {
        return None;
    };
    let mut nested_path = parents[1..].to_vec();
    nested_path.push(last);
    navigate(&mut namespace.declarations, &nested_path)
}

/// Lexes and parses `source` in one step (strict mode; convenience for
/// tests and the CLI).
///
/// A lexer error becomes a [`ParseError`] with the same message and
/// position.
pub fn parse_str(source: &str, options: ParserOptions) -> Result<Program, ParseError> {
    let lexer_options = LexerOptions {
        source_name: options.source_name.clone(),
        ..LexerOptions::default()
    };
    let tokens = Lexer::with_options(source, lexer_options)
        .tokenize()
        .map_err(|error| ParseError {
            message: error.message,
            span: Span::at(error.line, error.column),
            source_name: error.source_name,
        })?;
    let mut parser = Parser::new(tokens, options);
    parser.parse()
}
