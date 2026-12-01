//! Pretty-printer for X language source files.
//!
//! [`format_source`] re-prints a program from its token stream with
//! consistent indentation (two spaces), spacing, and blank-line handling
//! while preserving string literals, template literals, and comments
//! verbatim. The result is idempotent: formatting already-formatted code
//! returns it unchanged.
//!
//! Object literals that do not fit on one line (80 columns, Prettier-style)
//! are broken with one `key: value` field per line and a trailing comma.
//! Match-arm patterns are never broken, so `{name: person} => ...` stays
//! readable on one line.
//!
//! The formatter runs the real lexer and parser first, so a file with
//! syntax errors is reported instead of rewritten into something even more
//! broken.

use crate::lexer::{LexError, Lexer, LexerOptions, Token, TokenKind};
use crate::parser::{ParseError, Parser, ParserOptions};

/// Levels of indentation per brace level.
const INDENT_WIDTH: usize = 2;

/// Object literals wider than this (Prettier-style print width) are broken
/// with one field per line and a trailing comma.
const MAX_LINE_WIDTH: usize = 80;

/// Operators printed with surrounding spaces.
const BINARY_KINDS: &[&str] = &[
    "=", "==", "===", "!=", "!==", "<", ">", "<=", ">=", "&&", "||", "+", "-", "*", "/", "%", "+=",
    "-=", "*=", "/=", "in", "of",
];

/// Tokens that never take a space before them.
const NO_SPACE_BEFORE: &[&str] = &[";", ",", ")", "]", ".", "?.", "?[", ":"];

/// Tokens that never take a space after them.
const NO_SPACE_AFTER: &[&str] = &["(", "[", ".", "?.", "?[", "!", "@", "..."];

/// Tokens that may sit next to an operand without a separating space.
const OPERAND_KINDS: &[&str] = &[
    "IDENTIFIER",
    "NUMBER",
    "STRING",
    "TEMPLATE_STRING",
    ")",
    "]",
    "this",
    "super",
    "true",
    "false",
    "null",
    "Null",
    "undefined",
    "Undefined",
];

/// After these tokens a following `+`/`-` is unary rather than binary.
const UNARY_CONTEXT_KINDS: &[&str] = &[
    "(", "[", "{", ",", ";", ":", "=>", "?", "return", "case", "throw",
];

/// Keywords after which a `{` opens a code block rather than an object.
const BLOCK_OPEN_KEYWORDS: &[&str] = &["else", "do", "try", "finally", "catch"];

/// Keywords whose parenthesised header is followed by a block.
const PAREN_BLOCK_KEYWORDS: &[&str] =
    &["if", "while", "for", "switch", "catch", "function", "match"];

/// Keywords that mark the next `{` as a declaration-style block.
const DECLARATION_BLOCK_KEYWORDS: &[&str] = &[
    "class",
    "interface",
    "enum",
    "namespace",
    "function",
    "type",
];

/// Kinds that may end an ASI-terminated statement on the previous line.
const STATEMENT_END_KINDS_EXTRA: &[&str] = &["}", "++", "--", "return", "break", "continue", "*"];

/// Kinds that may begin an ASI-terminated statement on a fresh line.
const STATEMENT_START_KINDS: &[&str] = &[
    "IDENTIFIER",
    "NUMBER",
    "STRING",
    "TEMPLATE_STRING",
    "!",
    "@",
    "abstract",
    "async",
    "await",
    "break",
    "class",
    "const",
    "continue",
    "do",
    "enum",
    "export",
    "false",
    "final",
    "for",
    "function",
    "if",
    "import",
    "interface",
    "internal",
    "let",
    "match",
    "namespace",
    "new",
    "null",
    "Null",
    "override",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "undefined",
    "Undefined",
    "virtual",
    "void",
    "while",
];

fn in_set(kind: &str, set: &[&str]) -> bool {
    set.contains(&kind)
}

fn in_binary(kind: &str) -> bool {
    in_set(kind, BINARY_KINDS)
}

fn is_statement_end(kind: &str) -> bool {
    in_set(kind, OPERAND_KINDS) || in_set(kind, STATEMENT_END_KINDS_EXTRA)
}

fn is_unary_context(kind: &str) -> bool {
    in_set(kind, UNARY_CONTEXT_KINDS) || in_binary(kind)
}

/// A formatting failure: the source is not valid X, so it is left alone.
#[derive(Debug)]
pub enum FormatError {
    /// The lexer rejected the source.
    Lex(LexError),
    /// The parser rejected the source.
    Parse(ParseError),
}

impl FormatError {
    /// The message the playground shows: `message (line L, column C)`.
    #[must_use]
    pub fn user_message(&self) -> String {
        match self {
            Self::Lex(error) => format!(
                "{} (line {}, column {})",
                error.message, error.line, error.column
            ),
            Self::Parse(error) => format!(
                "{} (line {}, column {})",
                error.message, error.span.start.line, error.span.start.column
            ),
        }
    }
}

/// Return `source` reformatted with canonical X style.
///
/// # Errors
///
/// Returns [`FormatError`] when the input is not valid X, because a broken
/// program cannot be reformatted safely.
pub fn format_source(source: &str, source_name: Option<&str>) -> Result<String, FormatError> {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let lexer_options = LexerOptions {
        source_name: source_name.map(str::to_string),
        recover_errors: false,
        keep_comments: true,
        ..LexerOptions::default()
    };
    let tokens = Lexer::with_options(&normalized, lexer_options)
        .tokenize()
        .map_err(FormatError::Lex)?;
    let options = ParserOptions {
        source_name: source_name.map(str::to_string),
        recover_errors: false,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens.clone(), options);
    parser.parse().map_err(FormatError::Parse)?;
    let mut formatter = Formatter::new(&normalized, tokens);
    Ok(formatter.format())
}

fn is_unary_position(previous: Option<&Token>) -> bool {
    previous.is_none_or(|token| is_unary_context(token.kind.as_str()))
}

/// One `{ ... ` region on the formatter's brace stack.
#[derive(Clone)]
struct BraceFrame {
    /// `"block"`, `"switch"`, `"match"`, or `"object"`.
    kind: &'static str,
    /// Object frames only: one `key: value` field per line, with a
    /// trailing comma before the closing brace.
    expanded: bool,
    /// Paren/bracket depths at open time, so a comma only breaks the
    /// line at this object's own top level.
    open_paren_depth: usize,
    open_bracket_depth: usize,
}

impl BraceFrame {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            expanded: false,
            open_paren_depth: 0,
            open_bracket_depth: 0,
        }
    }
}

// The bool flags mirror the reference formatter's mutable state machine;
// splitting them into enums would obscure the direct port.
#[allow(clippy::struct_excessive_bools)]
struct Formatter<'source> {
    source: &'source str,
    tokens: Vec<Token>,
    index: usize,
    lines: Vec<String>,
    current: Vec<String>,
    indent: usize,
    paren_depth: usize,
    bracket_depth: usize,
    brace_stack: Vec<BraceFrame>,
    paren_contexts: Vec<String>,
    last_closed_paren_context: String,
    pending_paren_keyword: Option<String>,
    pending_block_keyword: bool,
    pending_declaration_block: bool,
    pending_match_brace: bool,
    pending_arrow_block: bool,
    case_colon_pending: bool,
    pending_case_block: bool,
    case_body_pending: bool,
    ternary_depth: usize,
    last_token_was_unary: bool,
    after_inline_comment: bool,
    pending_statement_break: bool,
    last_end_line: u32,
    just_opened_block: bool,
    /// Sub-passes that only measure the flat width of an object never
    /// expand one — expansion is decided by the caller.
    force_inline: bool,
}

impl<'source> Formatter<'source> {
    fn new(source: &'source str, tokens: Vec<Token>) -> Self {
        let tokens = tokens
            .into_iter()
            .filter(|token| token.kind != TokenKind::Eof)
            .collect();
        Self {
            source,
            tokens,
            index: 0,
            lines: Vec::new(),
            current: Vec::new(),
            indent: 0,
            paren_depth: 0,
            bracket_depth: 0,
            brace_stack: Vec::new(),
            paren_contexts: Vec::new(),
            last_closed_paren_context: String::new(),
            pending_paren_keyword: None,
            pending_block_keyword: false,
            pending_declaration_block: false,
            pending_match_brace: false,
            pending_arrow_block: false,
            case_colon_pending: false,
            pending_case_block: false,
            case_body_pending: false,
            ternary_depth: 0,
            last_token_was_unary: false,
            after_inline_comment: false,
            pending_statement_break: false,
            last_end_line: 0,
            just_opened_block: true,
            force_inline: false,
        }
    }

    // ── public entry ────────────────────────────────────────────────

    fn format(&mut self) -> String {
        while self.index < self.tokens.len() {
            let token = self.tokens[self.index].clone();
            if token.kind == TokenKind::Comment {
                self.emit_comment(&token);
                self.index += 1;
                continue;
            }
            self.emit_token(&token);
            self.index += 1;
        }
        self.finish_line();
        let body = self.lines.join("\n").trim_end().to_string();
        if body.is_empty() {
            String::new()
        } else {
            body + "\n"
        }
    }

    // ── token helpers ───────────────────────────────────────────────

    fn peek(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.index + offset)
    }

    fn previous_code_token(&self) -> Option<&Token> {
        self.tokens[..self.index]
            .iter()
            .rev()
            .find(|token| token.kind != TokenKind::Comment)
    }

    fn raw_text(&self, token: &Token) -> String {
        self.source
            .get(token.start..token.end)
            .map_or_else(|| token.value.clone(), str::to_string)
    }

    fn in_object_literal(&self) -> bool {
        self.brace_stack
            .last()
            .is_some_and(|frame| frame.kind == "object")
    }

    // ── output primitives ───────────────────────────────────────────

    fn finish_line(&mut self) {
        if !self.current.is_empty() {
            let text = self.current.concat();
            self.lines.push(text.trim_end().to_string());
            self.current.clear();
        }
    }

    fn newline(&mut self) {
        self.finish_line();
    }

    fn write(&mut self, text: &str) {
        if self.current.is_empty() && self.indent > 0 {
            let spaces = " ".repeat(self.indent * INDENT_WIDTH);
            self.current.push(spaces);
        }
        self.current.push(text.to_string());
    }

    fn ensure_newline(&mut self) {
        if !self.current.is_empty() {
            self.newline();
        }
    }

    fn maybe_blank_before(&mut self, token: &Token) {
        if self.just_opened_block {
            return;
        }
        if self.paren_depth > 0 || self.bracket_depth > 0 {
            return;
        }
        if !self.current.is_empty() || self.lines.is_empty() {
            return;
        }
        if token.line >= self.last_end_line + 2 && self.lines.last().is_some_and(|l| !l.is_empty())
        {
            self.lines.push(String::new());
        }
    }

    // ── spacing ─────────────────────────────────────────────────────

    fn needs_space(&self, previous: Option<&Token>, token: &Token) -> bool {
        let Some(previous) = previous else {
            return false;
        };
        let kind = token.kind.as_str();
        let previous_kind = previous.kind.as_str();
        if kind == ":" {
            return self.colon_needs_space();
        }
        if in_set(kind, NO_SPACE_BEFORE) {
            return false;
        }
        if self.last_token_was_unary && in_set(kind, OPERAND_KINDS) {
            return false;
        }
        if matches!(kind, "++" | "--") && in_set(previous_kind, OPERAND_KINDS) {
            return false;
        }
        if in_set(previous_kind, NO_SPACE_AFTER) {
            return false;
        }
        if matches!(previous_kind, "++" | "--") && in_set(kind, OPERAND_KINDS) {
            return false;
        }
        if kind == "(" {
            if in_set(previous_kind, PAREN_BLOCK_KEYWORDS) {
                return true;
            }
            if previous_kind == "return" {
                return true;
            }
            if in_set(previous_kind, OPERAND_KINDS) {
                return false;
            }
            return true;
        }
        if kind == "[" {
            if in_set(previous_kind, OPERAND_KINDS) {
                return false;
            }
            return true;
        }
        true
    }

    fn colon_needs_space(&self) -> bool {
        if self.case_colon_pending {
            return false;
        }
        if self.ternary_depth > 0 {
            return true;
        }
        if self.in_object_literal() {
            return false;
        }
        true
    }

    // ── comments ────────────────────────────────────────────────────

    fn emit_comment(&mut self, token: &Token) {
        let text = token.value.trim_end().to_string();
        let end_line = token.line + u32::try_from(text.matches('\n').count()).unwrap_or(u32::MAX);
        if self.pending_statement_break && token.line > self.last_end_line {
            self.pending_statement_break = false;
        }
        // A comment only trails code when it sat on the same source line.
        let trailing = !self.current.is_empty() && token.line <= self.last_end_line;
        let parts: Vec<&str> = text.split('\n').collect();
        if trailing {
            let piece = format!(" {}", parts[0].trim_end());
            self.current.push(piece);
        } else {
            self.ensure_newline();
            self.maybe_blank_before(token);
            self.write(parts[0].trim_end());
        }
        for part in &parts[1..] {
            self.newline();
            self.current.push(part.trim_end().to_string());
        }
        // A `//` comment (or a multi-line `/* */`) ends the line; a
        // single-line block comment stays inline with the code around it.
        if token.value.starts_with("//") || parts.len() > 1 {
            self.newline();
        } else {
            self.after_inline_comment = true;
        }
        self.last_end_line = end_line;
        self.just_opened_block = false;
    }

    // ── the main emit path ──────────────────────────────────────────

    fn emit_token(&mut self, token: &Token) {
        let kind = token.kind.as_str().to_string();

        if self.pending_statement_break {
            self.pending_statement_break = false;
            self.ensure_newline();
        }

        if self.case_body_pending && kind != "{" {
            self.case_body_pending = false;
            self.ensure_newline();
        }

        if matches!(kind.as_str(), "case" | "default") && self.at_switch_body_level() {
            self.emit_case_label(token);
            return;
        }

        if kind == ":" && self.case_colon_pending {
            self.finish_case_colon(token);
            return;
        }

        if kind == "{" {
            self.emit_open_brace(token);
            return;
        }
        if kind == "}" {
            self.emit_close_brace(token);
            return;
        }

        if kind == ";" {
            self.emit_semicolon(token);
            return;
        }

        if self.asi_line_break(token) {
            self.ensure_newline();
        }

        self.maybe_blank_before(token);
        self.space_before(token);
        let rendered = self.render(token);
        self.write(&rendered);
        self.after_token(token);
    }

    fn render(&self, token: &Token) -> String {
        match token.kind {
            TokenKind::String | TokenKind::TemplateString => self.raw_text(token),
            _ => token.value.clone(),
        }
    }

    fn space_before(&mut self, token: &Token) {
        if self.current.is_empty() {
            self.after_inline_comment = false;
            return;
        }
        if self.after_inline_comment {
            self.after_inline_comment = false;
            if !in_set(token.kind.as_str(), NO_SPACE_BEFORE) {
                self.current.push(" ".to_string());
            }
            return;
        }
        let previous = self.previous_code_token().cloned();
        if self.needs_space(previous.as_ref(), token) {
            self.current.push(" ".to_string());
        }
    }

    fn after_token(&mut self, token: &Token) {
        let kind = token.kind.as_str().to_string();
        let raw = self.raw_text(token);
        self.last_end_line =
            token.line + u32::try_from(raw.matches('\n').count()).unwrap_or(u32::MAX);
        self.just_opened_block = false;
        let previous = self.previous_code_token().cloned();
        self.last_token_was_unary = kind == "!"
            || (matches!(kind.as_str(), "+" | "-" | "++" | "--")
                && is_unary_position(previous.as_ref()));

        match kind.as_str() {
            "(" => {
                let context = self.pending_paren_keyword.take().unwrap_or_default();
                self.paren_contexts.push(context);
                self.paren_depth += 1;
            }
            ")" => {
                let context = self.paren_contexts.pop().unwrap_or_default();
                self.paren_depth = self.paren_depth.saturating_sub(1);
                self.last_closed_paren_context.clone_from(&context);
                if context == "match" {
                    self.pending_match_brace = true;
                } else if context != "switch"
                    && context != "match"
                    && in_set(&context, PAREN_BLOCK_KEYWORDS)
                {
                    self.pending_block_keyword = true;
                }
                self.pending_paren_keyword = None;
            }
            "[" => self.bracket_depth += 1,
            "]" => self.bracket_depth = self.bracket_depth.saturating_sub(1),
            "?" => self.ternary_depth += 1,
            ":" if self.ternary_depth > 0 => self.ternary_depth -= 1,
            "=>" => {
                self.pending_arrow_block = true;
                self.pending_block_keyword = true;
            }
            _ => {}
        }

        self.pending_case_block = false;

        if in_set(&kind, PAREN_BLOCK_KEYWORDS) {
            self.pending_paren_keyword = Some(kind.clone());
        }
        if in_set(&kind, BLOCK_OPEN_KEYWORDS) {
            self.pending_block_keyword = true;
        }
        if in_set(&kind, DECLARATION_BLOCK_KEYWORDS) {
            self.pending_declaration_block = true;
        }
        if kind == "match" {
            self.pending_match_brace = true;
        }
        if matches!(kind.as_str(), ";" | "}") {
            self.pending_match_brace = false;
            self.pending_declaration_block = false;
        }
        if kind == ","
            && self.top_brace_is("match")
            && self.paren_depth == 0
            && self.bracket_depth == 0
        {
            self.newline();
        }
        if kind == "," && self.top_brace_is("object") {
            let frame = self.brace_stack.last().expect("object frame present");
            if frame.expanded
                && self.paren_depth == frame.open_paren_depth
                && self.bracket_depth == frame.open_bracket_depth
            {
                self.newline();
            }
        }
    }

    fn top_brace_is(&self, kind: &str) -> bool {
        self.brace_stack
            .last()
            .is_some_and(|frame| frame.kind == kind)
    }

    fn asi_line_break(&self, token: &Token) -> bool {
        // X lets a line break terminate a statement when the `;` is
        // omitted, so the formatter has to preserve those breaks even
        // though it collapses cosmetic wrapping inside expressions.
        if self.paren_depth > 0 || self.bracket_depth > 0 {
            return false;
        }
        if self.top_brace_is("object") || self.top_brace_is("match") {
            return false;
        }
        if token.line <= self.last_end_line {
            return false;
        }
        let Some(previous) = self.previous_code_token() else {
            return false;
        };
        is_statement_end(previous.kind.as_str())
            && in_set(token.kind.as_str(), STATEMENT_START_KINDS)
    }

    fn emit_semicolon(&mut self, token: &Token) {
        self.maybe_blank_before(token);
        self.space_before(token);
        self.write(";");
        self.last_end_line = token.line;
        self.just_opened_block = false;
        self.pending_match_brace = false;
        self.pending_declaration_block = false;
        self.pending_case_block = false;
        if self.paren_depth > 0 || self.bracket_depth > 0 {
            return;
        }
        // Defer the line break so a trailing `// comment` can stay on
        // this line; the next code token flushes the break.
        self.pending_statement_break = true;
    }

    // ── braces ──────────────────────────────────────────────────────

    fn at_switch_body_level(&self) -> bool {
        self.paren_depth == 0 && self.top_brace_is("switch")
    }

    fn matching_brace_index(&self, open_index: usize) -> Option<usize> {
        let mut depth = 0usize;
        for position in open_index..self.tokens.len() {
            match self.tokens[position].kind.as_str() {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(position);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn should_expand_object(&self, open_index: usize) -> bool {
        // Renders the object flat with a throwaway `force_inline` pass and
        // compares its width plus the current column against
        // `MAX_LINE_WIDTH`. Match-arm patterns (`{name: person} => ...`)
        // are never broken.
        let Some(close_index) = self.matching_brace_index(open_index) else {
            return false;
        };
        let following = self.tokens.get(close_index + 1);
        if following.is_some_and(|token| token.kind.as_str() == "=>") {
            // Match-arm pattern: breaking it hurts readability.
            return false;
        }
        if close_index <= open_index + 1 {
            return false;
        }
        let inner: Vec<Token> = self.tokens[open_index + 1..close_index].to_vec();
        let mut sub = Formatter::new(self.source, inner);
        sub.force_inline = true;
        sub.brace_stack = vec![BraceFrame::new("object")];
        let body = sub.format().trim_end_matches('\n').to_string();
        let flat = if body.is_empty() {
            "{ }".to_string()
        } else {
            format!("{{ {body} }}")
        };
        if flat.contains('\n') {
            // A nested block (function body, ...) never fits on one line.
            return true;
        }
        // `current` ends with the `{` just written; the column where that
        // brace starts is one to the left.
        let column_before = self.current.concat().chars().count().saturating_sub(1);
        column_before + flat.chars().count() > MAX_LINE_WIDTH
    }

    fn classify_brace(&self) -> &'static str {
        let previous = self.previous_code_token();
        if self.pending_case_block {
            return "block";
        }
        if self.pending_match_brace {
            return "match";
        }
        if self.pending_arrow_block || self.pending_block_keyword {
            return "block";
        }
        if self.pending_declaration_block {
            return "block";
        }
        let Some(previous) = previous else {
            return "block";
        };
        let kind = previous.kind.as_str();
        if kind == ")" {
            match self.last_closed_paren_context.as_str() {
                "switch" => return "switch",
                "match" => return "match",
                _ => return "block",
            }
        }
        if in_set(kind, BLOCK_OPEN_KEYWORDS) {
            return "block";
        }
        if kind == "}" {
            return "block";
        }
        if in_set(kind, OPERAND_KINDS) {
            // class Foo {, enum E {, interface I {, match value {
            return "block";
        }
        "object"
    }

    fn emit_open_brace(&mut self, token: &Token) {
        let kind = self.classify_brace();
        self.case_body_pending = false;
        self.maybe_blank_before(token);
        self.space_before(token);
        self.write("{");
        self.last_end_line = token.line;
        self.pending_arrow_block = false;
        self.pending_block_keyword = false;
        self.pending_declaration_block = false;
        self.pending_match_brace = false;
        self.pending_case_block = false;
        self.case_colon_pending = false;
        self.ternary_depth = 0;

        let following = self.peek(1).cloned();
        if kind == "object" {
            if following.as_ref().is_some_and(|t| t.kind.as_str() == "}") {
                self.write("}");
                self.update_state_after_brace();
                self.index += 1;
                if let Some(next) = following {
                    self.last_end_line = next.line;
                }
                return;
            }
            let mut frame = BraceFrame::new("object");
            frame.open_paren_depth = self.paren_depth;
            frame.open_bracket_depth = self.bracket_depth;
            if !self.force_inline && self.should_expand_object(self.index) {
                frame.expanded = true;
                self.brace_stack.push(frame);
                self.indent += 1;
                self.newline();
                self.just_opened_block = true;
                return;
            }
            self.brace_stack.push(frame);
            return;
        }

        // block / switch / match: the body starts on the next line.
        self.brace_stack.push(BraceFrame::new(kind));
        self.indent += 1;
        self.newline();
        self.just_opened_block = true;
    }

    fn emit_close_brace(&mut self, token: &Token) {
        let frame = self
            .brace_stack
            .pop()
            .unwrap_or_else(|| BraceFrame::new("block"));
        if frame.kind == "object" {
            if frame.expanded {
                // Prettier-style: trailing comma, then `}` at the outer indent.
                let previous = self.previous_code_token().cloned();
                if let Some(previous) = &previous {
                    if previous.kind.as_str() != "," {
                        if !self.current.is_empty() {
                            self.write(",");
                        } else if previous.kind.as_str() == "}"
                            && self
                                .lines
                                .last()
                                .is_some_and(|line| !line.is_empty() && !line.contains("//"))
                        {
                            // A block- or object-valued field closed on its
                            // own line; the trailing comma goes on its
                            // closing brace.
                            if let Some(last) = self.lines.last_mut() {
                                last.push(',');
                            }
                        }
                    }
                }
                self.ensure_newline();
                self.indent = self.indent.saturating_sub(1);
                self.write("}");
                self.last_end_line = token.line;
                self.just_opened_block = false;
                self.update_state_after_brace();
                let following = self.peek(1).cloned();
                let joinable = following.as_ref().is_some_and(|next| {
                    matches!(
                        next.kind.as_str(),
                        "else" | "catch" | "finally" | ";" | "," | ")" | "]"
                    ) || (next.kind.as_str() == "while" && next.line == token.line)
                });
                if !joinable {
                    self.newline();
                }
                return;
            }
            if !self.current.is_empty()
                && !self
                    .current
                    .last()
                    .is_some_and(|piece| piece.ends_with('{'))
            {
                self.current.push(" ".to_string());
            }
            self.write("}");
            self.last_end_line = token.line;
            self.update_state_after_brace();
            return;
        }
        self.ensure_newline();
        self.indent = self.indent.saturating_sub(1);
        self.write("}");
        self.last_end_line = token.line;
        self.just_opened_block = false;
        self.update_state_after_brace();
        let following = self.peek(1).cloned();
        let joinable = following.as_ref().is_some_and(|next| {
            matches!(
                next.kind.as_str(),
                "else" | "catch" | "finally" | ";" | "," | ")" | "]"
            ) || (next.kind.as_str() == "while" && next.line == token.line)
        });
        if !joinable {
            self.newline();
        }
    }

    fn update_state_after_brace(&mut self) {
        self.pending_block_keyword = false;
        self.pending_declaration_block = false;
        self.pending_match_brace = false;
        self.case_colon_pending = false;
        self.ternary_depth = 0;
    }

    // ── switch / case ───────────────────────────────────────────────

    fn emit_case_label(&mut self, token: &Token) {
        self.ensure_newline();
        self.maybe_blank_before(token);
        self.write(&token.value);
        self.last_end_line = token.line;
        self.case_colon_pending = true;
        self.just_opened_block = false;
    }

    fn finish_case_colon(&mut self, token: &Token) {
        self.case_colon_pending = false;
        self.write(":");
        self.last_end_line = token.line;
        self.case_body_pending = true;
        self.pending_case_block = true;
    }
}
