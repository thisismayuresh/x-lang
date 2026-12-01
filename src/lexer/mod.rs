//! The X lexer: turns source text into a token stream.
//!
//! The scanner keeps enough raw detail for the parser (template literals
//! retain their `{...}` interpolations verbatim) and enough position detail
//! for diagnostics (every token knows its line, column, and byte range).

mod scanner;
mod template;
mod token;

pub use scanner::{LexError, Lexer, LexerOptions};
pub use template::{InterpolationStatus, scan_template_interpolation};
pub use token::{Keyword, Punct, Token, TokenKind};
