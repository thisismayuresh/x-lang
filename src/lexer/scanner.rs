//! The scanner: turns X source text into a token stream.

use super::template::{InterpolationStatus, scan_template_interpolation};
use super::token::{Keyword, Punct, Token, TokenKind};
use crate::diagnostics::{Diagnostic, Span};

/// The byte-order mark X ignores at the very start of a file.
const BOM: char = '\u{FEFF}';

/// Operator spellings, longest first so `"..."` beats `"."` and `"==="`
/// beats `"=="`.
const OPERATOR_SPELLINGS: [(&str, Punct); 19] = [
    ("...", Punct::Spread),
    ("===", Punct::EqEqEq),
    ("!==", Punct::BangEqEq),
    ("?.", Punct::OptionalDot),
    ("?[", Punct::OptionalBracket),
    ("=>", Punct::Arrow),
    ("??", Punct::Nullish),
    ("==", Punct::EqEq),
    ("!=", Punct::BangEq),
    ("<=", Punct::LtEq),
    (">=", Punct::GtEq),
    ("&&", Punct::AndAnd),
    ("||", Punct::OrOr),
    ("+=", Punct::PlusEq),
    ("-=", Punct::MinusEq),
    ("*=", Punct::StarEq),
    ("/=", Punct::SlashEq),
    ("++", Punct::PlusPlus),
    ("--", Punct::MinusMinus),
];

/// Configuration for [`Lexer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexerOptions {
    /// File name used in diagnostics (`main.x`, `<stdin>`, ...).
    pub source_name: Option<String>,
    /// Keep collecting errors after the first one instead of stopping.
    pub recover_errors: bool,
    /// Emit comments as [`TokenKind::Comment`] tokens instead of dropping
    /// them (the formatter keeps comments; the compiler does not need them).
    pub keep_comments: bool,
    /// Line the first token starts on (the REPL lexes continuation input
    /// starting below line 1).
    pub initial_line: u32,
    /// Column the first token starts on.
    pub initial_column: u32,
}

impl Default for LexerOptions {
    fn default() -> Self {
        Self {
            source_name: None,
            recover_errors: false,
            keep_comments: false,
            initial_line: 1,
            initial_column: 1,
        }
    }
}

/// One problem the scanner found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexError {
    pub message: String,
    pub line: u32,
    pub column: u32,
    pub source_name: Option<String>,
}

impl LexError {
    /// Converts the error into a renderable [`Diagnostic`].
    #[must_use]
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut diagnostic =
            Diagnostic::error(self.message.clone(), Span::at(self.line, self.column));
        if let Some(source_name) = &self.source_name {
            diagnostic = diagnostic.with_source_name(source_name.clone());
        }
        diagnostic
    }
}

impl std::fmt::Display for LexError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.source_name {
            Some(name) => write!(
                formatter,
                "{} ({}:{}:{})",
                self.message, name, self.line, self.column
            ),
            None => write!(
                formatter,
                "{} ({}:{})",
                self.message, self.line, self.column
            ),
        }
    }
}

impl std::error::Error for LexError {}

/// A scanner over one source text.
#[derive(Debug)]
pub struct Lexer<'source> {
    source: &'source str,
    position: usize,
    line: u32,
    column: u32,
    options: LexerOptions,
    errors: Vec<LexError>,
}

impl<'source> Lexer<'source> {
    /// A lexer over `source` with default options.
    #[must_use]
    pub fn new(source: &'source str) -> Self {
        Self::with_options(source, LexerOptions::default())
    }

    /// A lexer over `source` with explicit options.
    #[must_use]
    pub fn with_options(source: &'source str, options: LexerOptions) -> Self {
        let mut lexer = Self {
            source,
            position: 0,
            line: options.initial_line,
            column: options.initial_column,
            options,
            errors: Vec::new(),
        };
        if source.starts_with(BOM) {
            lexer.position = BOM.len_utf8();
        }
        lexer
    }

    /// Scans every token, always ending with [`TokenKind::Eof`].
    ///
    /// In strict mode (the default) the first error aborts the scan and is
    /// returned; with [`LexerOptions::recover_errors`] errors accumulate in
    /// [`Lexer::errors`] and scanning continues to the end of the input.
    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        self.scan_tokens(&mut tokens)?;
        tokens.push(Token::new(
            TokenKind::Eof,
            "",
            self.line,
            self.column,
            self.position,
            self.position,
        ));
        Ok(tokens)
    }

    /// Errors collected so far (only used in recovery mode).
    #[must_use]
    pub fn errors(&self) -> &[LexError] {
        &self.errors
    }

    /// The options this lexer was created with.
    #[must_use]
    pub fn options(&self) -> &LexerOptions {
        &self.options
    }

    fn scan_tokens(&mut self, tokens: &mut Vec<Token>) -> Result<(), LexError> {
        while !self.at_end() {
            let character = self.peek().expect("checked not at end of source");

            if character.is_whitespace() {
                self.advance();
                continue;
            }
            if self.starts_with("//") {
                if self.options.keep_comments {
                    let token = self.comment_token(true)?;
                    tokens.push(token);
                } else {
                    self.skip_line_comment();
                }
                continue;
            }
            if self.starts_with("/*") {
                if self.options.keep_comments {
                    let token = self.comment_token(false)?;
                    tokens.push(token);
                } else {
                    self.skip_block_comment()?;
                }
                continue;
            }

            let line = self.line;
            let column = self.column;
            let offset = self.position;

            if character.is_alphabetic() || character == '_' {
                let value = self.read_identifier();
                let kind = match Keyword::from_text(&value) {
                    Some(keyword) => TokenKind::Keyword(keyword),
                    None => TokenKind::Identifier,
                };
                tokens.push(Token::new(kind, value, line, column, offset, self.position));
                continue;
            }
            if character.is_ascii_digit() {
                let value = self.read_number();
                tokens.push(Token::new(
                    TokenKind::Number,
                    value,
                    line,
                    column,
                    offset,
                    self.position,
                ));
                continue;
            }
            if character == '"' || character == '\'' {
                let value = self.read_string(character)?;
                tokens.push(Token::new(
                    TokenKind::String,
                    value,
                    line,
                    column,
                    offset,
                    self.position,
                ));
                continue;
            }
            if character == '`' {
                let value = self.read_template_string()?;
                tokens.push(Token::new(
                    TokenKind::TemplateString,
                    value,
                    line,
                    column,
                    offset,
                    self.position,
                ));
                continue;
            }
            if let Some(punct) = self.match_punct() {
                // Every operator spelling is at most three ASCII bytes, so
                // bytes and characters agree while stepping over it and the
                // cast to a column width cannot truncate.
                let width = punct.as_str().len();
                self.position += width;
                self.column += u32::try_from(width).expect("operator spelling is at most 3 bytes");
                tokens.push(Token::new(
                    TokenKind::Punct(punct),
                    punct.as_str(),
                    line,
                    column,
                    offset,
                    self.position,
                ));
                continue;
            }

            self.record_error(format!("Unexpected character {character:?}"), line, column)?;
            self.advance();
        }
        Ok(())
    }

    /// Reports a problem, stopping the scan unless recovery is enabled.
    fn record_error(&mut self, message: String, line: u32, column: u32) -> Result<(), LexError> {
        let error = LexError {
            message,
            line,
            column,
            source_name: self.options.source_name.clone(),
        };
        if !self.options.recover_errors {
            return Err(error);
        }
        self.errors.push(error);
        Ok(())
    }

    /// Scans a `//` or `/* */` comment into a token (comments are kept).
    fn comment_token(&mut self, line_comment: bool) -> Result<Token, LexError> {
        let line = self.line;
        let column = self.column;
        let offset = self.position;
        if line_comment {
            self.skip_line_comment();
        } else {
            self.skip_block_comment()?;
        }
        Ok(Token::new(
            TokenKind::Comment,
            &self.source[offset..self.position],
            line,
            column,
            offset,
            self.position,
        ))
    }

    fn read_identifier(&mut self) -> String {
        let start = self.position;
        while matches!(self.peek(), Some(c) if c.is_alphanumeric() || c == '_') {
            self.advance();
        }
        self.source[start..self.position].to_string()
    }

    /// Reads an integer or float literal.
    ///
    /// A trailing dot is only part of the number when a float actually forms
    /// (`200.5`), so member access on a numeric literal (`obj.200.array`)
    /// keeps its dot.
    fn read_number(&mut self) -> String {
        let start = self.position;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.advance();
        }
        if self.peek() == Some('.') && self.peek_after() != Some('.') {
            let following = self.peek_after();
            let forms_float = matches!(following, Some(c) if c.is_ascii_digit());
            let continues_member_name =
                matches!(following, Some(c) if c.is_alphabetic() || c == '_');
            if forms_float || !continues_member_name {
                self.advance();
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.advance();
                }
            }
        }
        self.source[start..self.position].to_string()
    }

    /// Reads a quoted string (or a single-character literal in `'...'`).
    fn read_string(&mut self, quote: char) -> Result<String, LexError> {
        let start_line = self.line;
        let start_column = self.column;
        self.advance(); // opening quote

        let mut characters = String::new();
        let mut ended_at_newline = false;
        while !self.at_end() && self.peek() != Some(quote) {
            if self.peek() == Some('\0') {
                // Raw null bytes are never valid X; rejecting them keeps NULs
                // out of string data (paths, headers, regexes).
                self.record_error(
                    "String literal cannot contain a null byte".to_string(),
                    self.line,
                    self.column,
                )?;
                self.advance();
                continue;
            }
            if self.peek() == Some('\n') {
                self.record_error(
                    "String literal cannot contain a newline".to_string(),
                    self.line,
                    self.column,
                )?;
                ended_at_newline = true;
                break;
            }
            if self.peek() == Some('\\') {
                let escape_line = self.line;
                let escape_column = self.column;
                self.advance();
                if self.at_end() {
                    break;
                }
                let escaped = self.advance();
                let unescaped = match escaped {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '\\' => '\\',
                    '"' => '"',
                    '\'' => '\'',
                    other => {
                        self.record_error(
                            format!("Unknown escape sequence \\{other}"),
                            escape_line,
                            escape_column,
                        )?;
                        characters.push(other);
                        continue;
                    }
                };
                characters.push(unescaped);
                continue;
            }
            characters.push(self.advance());
        }

        if !ended_at_newline {
            if self.at_end() {
                self.record_error(
                    "Unterminated string literal".to_string(),
                    start_line,
                    start_column,
                )?;
                return Ok(characters);
            }
            self.advance(); // closing quote
        }

        if quote == '\'' && characters.chars().count() != 1 {
            self.record_error(
                "Character literals must contain exactly one character".to_string(),
                start_line,
                start_column,
            )?;
        }
        Ok(characters)
    }

    /// Reads a backtick template literal, keeping `{...}` interpolations in
    /// their raw form for the parser to re-scan.
    fn read_template_string(&mut self) -> Result<String, LexError> {
        let start_line = self.line;
        let start_column = self.column;
        self.advance(); // opening backtick

        let mut characters = String::new();
        while !self.at_end() {
            let character = self.peek().expect("checked not at end of source");
            if character == '`' {
                self.advance();
                return Ok(characters);
            }
            if character == '\0' {
                self.record_error(
                    "Template literal cannot contain a null byte".to_string(),
                    self.line,
                    self.column,
                )?;
                self.advance();
                continue;
            }
            if self.starts_with("{{") {
                characters.push(self.advance());
                characters.push(self.advance());
                continue;
            }
            if character == '\\' {
                self.advance();
                if self.at_end() {
                    characters.push('\\');
                    break;
                }
                let escaped = self.advance();
                let unescaped = match escaped {
                    'n' => "\n".to_string(),
                    'r' => "\r".to_string(),
                    't' => "\t".to_string(),
                    '\\' => "\\".to_string(),
                    '`' => "`".to_string(),
                    other => format!("\\{other}"),
                };
                characters.push_str(&unescaped);
                continue;
            }
            if character == '{' {
                let interpolation_line = self.line;
                let interpolation_column = self.column;
                let (status, index) = scan_template_interpolation(self.source, self.position + 1);
                match status {
                    InterpolationStatus::EndsTemplate => {
                        // This backtick closes the template we are inside.
                        while self.position < index {
                            characters.push(self.advance());
                        }
                    }
                    InterpolationStatus::Closed => {
                        while self.position <= index {
                            characters.push(self.advance());
                        }
                    }
                    InterpolationStatus::Unterminated => {
                        self.record_error(
                            "Unterminated template interpolation".to_string(),
                            interpolation_line,
                            interpolation_column,
                        )?;
                        while !self.at_end() {
                            characters.push(self.advance());
                        }
                        return Ok(characters);
                    }
                    InterpolationStatus::TooDeep => {
                        // The reference gives up on the whole scan here (its
                        // RecursionError unwinds out of `tokenize`), so report
                        // at the interpolation's `{` and stop reading.
                        self.record_error(
                            "Template literals are nested too deeply".to_string(),
                            interpolation_line,
                            interpolation_column,
                        )?;
                        while !self.at_end() {
                            characters.push(self.advance());
                        }
                        return Ok(characters);
                    }
                }
                continue;
            }
            characters.push(self.advance());
        }

        self.record_error(
            "Unterminated template literal".to_string(),
            start_line,
            start_column,
        )?;
        Ok(characters)
    }

    fn skip_line_comment(&mut self) {
        while !self.at_end() && self.peek() != Some('\n') {
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), LexError> {
        let start_line = self.line;
        let start_column = self.column;
        self.advance(); // '/'
        self.advance(); // '*'
        while !self.at_end() && !self.starts_with("*/") {
            self.advance();
        }
        if self.at_end() {
            return self.record_error(
                "Unterminated block comment".to_string(),
                start_line,
                start_column,
            );
        }
        self.advance(); // '*'
        self.advance(); // '/'
        Ok(())
    }

    /// Matches the longest operator spelling at the cursor.
    fn match_punct(&self) -> Option<Punct> {
        let rest = &self.source[self.position..];
        for (spelling, punct) in OPERATOR_SPELLINGS {
            if rest.starts_with(spelling) {
                return Some(punct);
            }
        }
        rest.chars().next().and_then(Punct::from_char)
    }

    fn at_end(&self) -> bool {
        self.position >= self.source.len()
    }

    fn peek(&self) -> Option<char> {
        self.source[self.position..].chars().next()
    }

    fn peek_after(&self) -> Option<char> {
        let mut characters = self.source[self.position..].chars();
        characters.next();
        characters.next()
    }

    fn starts_with(&self, text: &str) -> bool {
        self.source[self.position..].starts_with(text)
    }

    fn advance(&mut self) -> char {
        let character = self
            .peek()
            .expect("advance() called past the end of the source");
        self.position += character.len_utf8();
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        character
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        Lexer::new(source)
            .tokenize()
            .expect("source should lex")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    fn values(source: &str) -> Vec<String> {
        Lexer::new(source)
            .tokenize()
            .expect("source should lex")
            .into_iter()
            .map(|token| token.value)
            .collect()
    }

    #[test]
    fn lexes_a_variable_declaration() {
        assert_eq!(
            kinds("let x = 5"),
            vec![
                TokenKind::Keyword(Keyword::Let),
                TokenKind::Identifier,
                TokenKind::Punct(Punct::Eq),
                TokenKind::Number,
                TokenKind::Eof,
            ]
        );
        assert_eq!(values("let x = 5"), vec!["let", "x", "=", "5", ""]);
    }

    #[test]
    fn prefers_the_longest_operator() {
        let tokens = Lexer::new("a === b !== c ?? d?.e ...f")
            .tokenize()
            .expect("operators should lex");
        let operators: Vec<&str> = tokens
            .iter()
            .filter_map(|token| match token.kind {
                TokenKind::Punct(punct) => Some(punct.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(operators, vec!["===", "!==", "??", "?.", "..."]);
    }

    #[test]
    fn decodes_string_escapes() {
        assert_eq!(
            values(r#""a\nb""#),
            vec![String::from("a\nb"), String::new()]
        );
        assert_eq!(values(r"'x'"), vec![String::from("x"), String::new()]);
    }

    #[test]
    fn rejects_bad_strings() {
        let error = Lexer::new("\"unterminated").tokenize().unwrap_err();
        assert_eq!(error.message, "Unterminated string literal");
        assert_eq!((error.line, error.column), (1, 1));

        let error = Lexer::new("'ab'").tokenize().unwrap_err();
        assert_eq!(
            error.message,
            "Character literals must contain exactly one character"
        );

        let error = Lexer::new(r#""a\q""#).tokenize().unwrap_err();
        assert_eq!(error.message, r"Unknown escape sequence \q");
    }

    #[test]
    fn keeps_template_interpolations_raw() {
        assert_eq!(
            values("`hello {name}!`"),
            vec![String::from("hello {name}!"), String::new()]
        );
        assert_eq!(
            values("`sum is {a + b}`"),
            vec![String::from("sum is {a + b}"), String::new()]
        );
    }

    #[test]
    fn keeps_comments_only_when_asked() {
        assert_eq!(kinds("// note\n1"), vec![TokenKind::Number, TokenKind::Eof]);
        let options = LexerOptions {
            keep_comments: true,
            ..LexerOptions::default()
        };
        let tokens = Lexer::with_options("// note", options)
            .tokenize()
            .expect("comment should lex");
        assert_eq!(tokens[0].kind, TokenKind::Comment);
        assert_eq!(tokens[0].value, "// note");
    }

    #[test]
    fn skips_the_byte_order_mark() {
        let tokens = Lexer::new("\u{FEFF}let").tokenize().expect("BOM skipped");
        assert_eq!(tokens[0].kind, TokenKind::Keyword(Keyword::Let));
        assert_eq!(tokens[0].line, 1);
        assert_eq!(tokens[0].column, 1);
    }

    #[test]
    fn tracks_lines_and_columns() {
        let tokens = Lexer::new("a\n  b").tokenize().expect("should lex");
        assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
        assert_eq!((tokens[1].line, tokens[1].column), (2, 3));
    }

    #[test]
    fn recovery_mode_collects_errors_and_keeps_scanning() {
        let options = LexerOptions {
            recover_errors: true,
            source_name: Some("broken.x".to_string()),
            ..LexerOptions::default()
        };
        let mut lexer = Lexer::with_options("let x = # + 1", options);
        let tokens = lexer.tokenize().expect("recovery never fails");
        assert_eq!(lexer.errors().len(), 1);
        assert_eq!(lexer.errors()[0].message, "Unexpected character '#'");
        assert_eq!(lexer.errors()[0].source_name.as_deref(), Some("broken.x"));
        assert_eq!(tokens.last().expect("EOF token").kind, TokenKind::Eof);
    }

    #[test]
    fn numeric_member_access_keeps_its_dot() {
        // `200.array` is member access on a numeric literal, while
        // `200.5` is a float.
        assert_eq!(
            values("x.200.array"),
            vec!["x", ".", "200", ".", "array", ""]
        );
        assert_eq!(values("200.5"), vec!["200.5", ""]);
    }
}
