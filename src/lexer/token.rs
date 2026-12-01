//! Tokens: what the scanner produces and how each token kind is spelled.

use crate::diagnostics::{Position, Span};

/// A reserved word in X.
///
/// The capitalised variants (`Null`, `Undefined`) are X's alternate
/// spellings of `null` / `undefined`; they are distinct keywords so the
/// parser can report the user's exact text, but they mean the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keyword {
    Abstract,
    As,
    Async,
    Await,
    Break,
    Case,
    Catch,
    Class,
    Const,
    Continue,
    Default,
    Do,
    Else,
    Enum,
    Export,
    Extends,
    False,
    Final,
    Finally,
    For,
    Function,
    If,
    Implements,
    Import,
    In,
    Interface,
    Internal,
    Let,
    Match,
    Namespace,
    New,
    Null,
    NullUpper,
    Of,
    Override,
    Package,
    Private,
    Protected,
    Public,
    Return,
    Static,
    Super,
    Switch,
    This,
    Throw,
    True,
    Try,
    Type,
    Undefined,
    UndefinedUpper,
    Virtual,
    Void,
    While,
}

impl Keyword {
    /// The source spelling of this keyword, or `None` if `text` is not one.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "abstract" => Self::Abstract,
            "as" => Self::As,
            "async" => Self::Async,
            "await" => Self::Await,
            "break" => Self::Break,
            "case" => Self::Case,
            "catch" => Self::Catch,
            "class" => Self::Class,
            "const" => Self::Const,
            "continue" => Self::Continue,
            "default" => Self::Default,
            "do" => Self::Do,
            "else" => Self::Else,
            "enum" => Self::Enum,
            "export" => Self::Export,
            "extends" => Self::Extends,
            "false" => Self::False,
            "final" => Self::Final,
            "finally" => Self::Finally,
            "for" => Self::For,
            "function" => Self::Function,
            "if" => Self::If,
            "implements" => Self::Implements,
            "import" => Self::Import,
            "in" => Self::In,
            "interface" => Self::Interface,
            "internal" => Self::Internal,
            "let" => Self::Let,
            "match" => Self::Match,
            "namespace" => Self::Namespace,
            "new" => Self::New,
            "null" => Self::Null,
            "Null" => Self::NullUpper,
            "of" => Self::Of,
            "override" => Self::Override,
            "package" => Self::Package,
            "private" => Self::Private,
            "protected" => Self::Protected,
            "public" => Self::Public,
            "return" => Self::Return,
            "static" => Self::Static,
            "super" => Self::Super,
            "switch" => Self::Switch,
            "this" => Self::This,
            "throw" => Self::Throw,
            "true" => Self::True,
            "try" => Self::Try,
            "type" => Self::Type,
            "undefined" => Self::Undefined,
            "Undefined" => Self::UndefinedUpper,
            "virtual" => Self::Virtual,
            "void" => Self::Void,
            "while" => Self::While,
            _ => return None,
        })
    }

    /// The source spelling of this keyword.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Abstract => "abstract",
            Self::As => "as",
            Self::Async => "async",
            Self::Await => "await",
            Self::Break => "break",
            Self::Case => "case",
            Self::Catch => "catch",
            Self::Class => "class",
            Self::Const => "const",
            Self::Continue => "continue",
            Self::Default => "default",
            Self::Do => "do",
            Self::Else => "else",
            Self::Enum => "enum",
            Self::Export => "export",
            Self::Extends => "extends",
            Self::False => "false",
            Self::Final => "final",
            Self::Finally => "finally",
            Self::For => "for",
            Self::Function => "function",
            Self::If => "if",
            Self::Implements => "implements",
            Self::Import => "import",
            Self::In => "in",
            Self::Interface => "interface",
            Self::Internal => "internal",
            Self::Let => "let",
            Self::Match => "match",
            Self::Namespace => "namespace",
            Self::New => "new",
            Self::Null => "null",
            Self::NullUpper => "Null",
            Self::Of => "of",
            Self::Override => "override",
            Self::Package => "package",
            Self::Private => "private",
            Self::Protected => "protected",
            Self::Public => "public",
            Self::Return => "return",
            Self::Static => "static",
            Self::Super => "super",
            Self::Switch => "switch",
            Self::This => "this",
            Self::Throw => "throw",
            Self::True => "true",
            Self::Try => "try",
            Self::Type => "type",
            Self::Undefined => "undefined",
            Self::UndefinedUpper => "Undefined",
            Self::Virtual => "virtual",
            Self::Void => "void",
            Self::While => "while",
        }
    }
}

/// An operator or punctuation token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Punct {
    // One character.
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Semicolon,
    Comma,
    Dot,
    Colon,
    Question,
    Pipe,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Lt,
    Gt,
    At,
    Eq,
    // Two characters.
    Nullish,
    EqEq,
    BangEq,
    LtEq,
    GtEq,
    AndAnd,
    OrOr,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PlusPlus,
    MinusMinus,
    Arrow,
    OptionalDot,
    OptionalBracket,
    // Three characters.
    Spread,
    EqEqEq,
    BangEqEq,
}

impl Punct {
    /// Parses the exact source spelling of an operator/punctuation token.
    ///
    /// Callers must try longer spellings first (`"==="` before `"=="`), so
    /// that the longest operator always wins.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "{" => Self::LBrace,
            "}" => Self::RBrace,
            "(" => Self::LParen,
            ")" => Self::RParen,
            "[" => Self::LBracket,
            "]" => Self::RBracket,
            ";" => Self::Semicolon,
            "," => Self::Comma,
            "." => Self::Dot,
            ":" => Self::Colon,
            "?" => Self::Question,
            "|" => Self::Pipe,
            "+" => Self::Plus,
            "-" => Self::Minus,
            "*" => Self::Star,
            "/" => Self::Slash,
            "%" => Self::Percent,
            "!" => Self::Bang,
            "<" => Self::Lt,
            ">" => Self::Gt,
            "@" => Self::At,
            "=" => Self::Eq,
            "??" => Self::Nullish,
            "==" => Self::EqEq,
            "!=" => Self::BangEq,
            "<=" => Self::LtEq,
            ">=" => Self::GtEq,
            "&&" => Self::AndAnd,
            "||" => Self::OrOr,
            "+=" => Self::PlusEq,
            "-=" => Self::MinusEq,
            "*=" => Self::StarEq,
            "/=" => Self::SlashEq,
            "++" => Self::PlusPlus,
            "--" => Self::MinusMinus,
            "=>" => Self::Arrow,
            "?." => Self::OptionalDot,
            "?[" => Self::OptionalBracket,
            "..." => Self::Spread,
            "===" => Self::EqEqEq,
            "!==" => Self::BangEqEq,
            _ => return None,
        })
    }

    /// Parses a single character of operator/punctuation source text.
    ///
    /// Longer spellings must be matched first by the caller, so that `"=="`
    /// never wins over `"==="`.
    #[must_use]
    pub fn from_char(character: char) -> Option<Self> {
        Some(match character {
            '{' => Self::LBrace,
            '}' => Self::RBrace,
            '(' => Self::LParen,
            ')' => Self::RParen,
            '[' => Self::LBracket,
            ']' => Self::RBracket,
            ';' => Self::Semicolon,
            ',' => Self::Comma,
            '.' => Self::Dot,
            ':' => Self::Colon,
            '?' => Self::Question,
            '|' => Self::Pipe,
            '+' => Self::Plus,
            '-' => Self::Minus,
            '*' => Self::Star,
            '/' => Self::Slash,
            '%' => Self::Percent,
            '!' => Self::Bang,
            '<' => Self::Lt,
            '>' => Self::Gt,
            '@' => Self::At,
            '=' => Self::Eq,
            _ => return None,
        })
    }

    /// The source spelling of this token.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LBrace => "{",
            Self::RBrace => "}",
            Self::LParen => "(",
            Self::RParen => ")",
            Self::LBracket => "[",
            Self::RBracket => "]",
            Self::Semicolon => ";",
            Self::Comma => ",",
            Self::Dot => ".",
            Self::Colon => ":",
            Self::Question => "?",
            Self::Pipe => "|",
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Star => "*",
            Self::Slash => "/",
            Self::Percent => "%",
            Self::Bang => "!",
            Self::Lt => "<",
            Self::Gt => ">",
            Self::At => "@",
            Self::Eq => "=",
            Self::Nullish => "??",
            Self::EqEq => "==",
            Self::BangEq => "!=",
            Self::LtEq => "<=",
            Self::GtEq => ">=",
            Self::AndAnd => "&&",
            Self::OrOr => "||",
            Self::PlusEq => "+=",
            Self::MinusEq => "-=",
            Self::StarEq => "*=",
            Self::SlashEq => "/=",
            Self::PlusPlus => "++",
            Self::MinusMinus => "--",
            Self::Arrow => "=>",
            Self::OptionalDot => "?.",
            Self::OptionalBracket => "?[",
            Self::Spread => "...",
            Self::EqEqEq => "===",
            Self::BangEqEq => "!==",
        }
    }
}

/// What kind of thing a [`Token`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// A name that is not a reserved word.
    Identifier,
    /// An integer or floating-point literal, stored as written.
    Number,
    /// A single- or double-quoted string; `value` holds the decoded text.
    String,
    /// A backtick template literal; `value` holds the raw text between the
    /// backticks, interpolations still in `{...}` form.
    TemplateString,
    /// A `//` or `/* */` comment (only produced when comments are kept).
    Comment,
    /// End of input.
    Eof,
    /// A reserved word.
    Keyword(Keyword),
    /// An operator or piece of punctuation.
    Punct(Punct),
}

impl TokenKind {
    /// The reference implementation's name for this kind: `"IDENTIFIER"`,
    /// `"NUMBER"`, `"let"`, `"==="`, and so on.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Identifier => "IDENTIFIER",
            Self::Number => "NUMBER",
            Self::String => "STRING",
            Self::TemplateString => "TEMPLATE_STRING",
            Self::Comment => "COMMENT",
            Self::Eof => "EOF",
            Self::Keyword(keyword) => keyword.as_str(),
            Self::Punct(punct) => punct.as_str(),
        }
    }

    /// Convenience constructor for a keyword kind.
    #[must_use]
    pub const fn keyword(keyword: Keyword) -> Self {
        Self::Keyword(keyword)
    }

    /// Convenience constructor for a punctuation kind.
    #[must_use]
    pub const fn punct(punct: Punct) -> Self {
        Self::Punct(punct)
    }
}

/// One lexeme: its kind, decoded value, and position in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// The token's text: the lexeme itself for identifiers, keywords and
    /// operators, the decoded contents for strings, the raw contents for
    /// template literals.
    pub value: String,
    /// 1-based line of the token's first character.
    pub line: u32,
    /// 1-based column of the token's first character.
    pub column: u32,
    /// Byte offset of the token's first byte.
    pub start: usize,
    /// Byte offset one past the token's last byte.
    pub end: usize,
}

impl Token {
    /// Creates a token (used by the scanner and tests).
    #[must_use]
    pub fn new(
        kind: TokenKind,
        value: impl Into<String>,
        line: u32,
        column: u32,
        start: usize,
        end: usize,
    ) -> Self {
        Self {
            kind,
            value: value.into(),
            line,
            column,
            start,
            end,
        }
    }

    /// The column the token's text ends on.
    ///
    /// String literals report the width of their *decoded* contents plus the
    /// closing quote (so escapes underline a little less than they spanned);
    /// template literals and EOF underline their first character only.
    #[must_use]
    pub fn end_column(&self) -> u32 {
        fn width(characters: usize) -> u32 {
            // A single token cannot span more than `u32::MAX` columns in any
            // file a user could open; clamp rather than truncate.
            u32::try_from(characters).unwrap_or(u32::MAX)
        }
        let characters = width(self.value.chars().count());
        match self.kind {
            TokenKind::String => self.column + characters + 1,
            TokenKind::TemplateString | TokenKind::Eof => self.column,
            _ => self.column + characters.max(1) - 1,
        }
    }

    /// The token's span, from its first character to the last.
    #[must_use]
    pub fn span(&self) -> Span {
        Span::new(
            Position::new(self.line, self.column),
            Position::new(self.line, self.end_column()),
        )
    }

    /// True when the token is the given keyword.
    #[must_use]
    pub fn is_keyword(&self, keyword: Keyword) -> bool {
        self.kind == TokenKind::Keyword(keyword)
    }

    /// True when the token is the given punctuation.
    #[must_use]
    pub fn is_punct(&self, punct: Punct) -> bool {
        self.kind == TokenKind::Punct(punct)
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} (`{}`) at {}:{}",
            self.kind.as_str(),
            self.value,
            self.line,
            self.column
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_keyword_round_trips_through_its_spelling() {
        let spellings = [
            "abstract",
            "as",
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "do",
            "else",
            "enum",
            "export",
            "extends",
            "false",
            "final",
            "finally",
            "for",
            "function",
            "if",
            "implements",
            "import",
            "in",
            "interface",
            "internal",
            "let",
            "match",
            "namespace",
            "new",
            "null",
            "Null",
            "of",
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
        for spelling in spellings {
            let keyword = Keyword::from_text(spelling).expect("keyword should parse");
            assert_eq!(keyword.as_str(), spelling);
            assert_eq!(TokenKind::Keyword(keyword).as_str(), spelling);
        }
        assert_eq!(spellings.len(), 53);
        assert_eq!(Keyword::from_text("class"), Some(Keyword::Class));
        assert_eq!(Keyword::from_text("CLASS"), None);
    }

    #[test]
    fn operators_round_trip_through_their_spelling() {
        for spelling in [
            "{", "}", "(", ")", "[", "]", ";", ",", ".", ":", "?", "|", "+", "-", "*", "/", "%",
            "!", "<", ">", "@", "=", "??", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=",
            "/=", "++", "--", "=>", "?.", "?[", "...", "===", "!==",
        ] {
            let punct = Punct::from_text(spelling).expect("punct should parse");
            assert_eq!(punct.as_str(), spelling);
        }
        assert_eq!(Punct::from_text("&"), None);
        assert_eq!(Punct::from_text("===="), None);
    }

    #[test]
    fn string_end_column_counts_the_quotes() {
        let token = Token::new(TokenKind::String, "hi", 1, 3, 0, 5);
        assert_eq!(token.end_column(), 6);
        let eof = Token::new(TokenKind::Eof, "", 4, 7, 0, 0);
        assert_eq!(eof.end_column(), 7);
    }
}
