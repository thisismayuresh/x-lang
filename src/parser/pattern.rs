//! Patterns: match-arm shapes (`_pattern`) and destructuring bindings
//! (`_binding_pattern`), faithful to the reference implementation's two
//! separate pattern grammars.

use super::expression::number_literal;
use super::{ParseError, Parser};
use crate::ast::{LiteralValue, ObjectPatternField, Pattern};
use crate::lexer::{Keyword, Punct, TokenKind};

impl Parser {
    /// Parses a match pattern, including `a | b` alternatives (guarded by the
    /// nesting budget).
    pub(crate) fn pattern(&mut self) -> Result<Pattern, ParseError> {
        self.nest(|parser| {
            let mut patterns = vec![parser.single_pattern()?];
            while parser.match_punct(Punct::Pipe) {
                patterns.push(parser.single_pattern()?);
            }
            if patterns.len() == 1 {
                return Ok(patterns.pop().expect("one pattern was parsed"));
            }
            Ok(Pattern::Or(patterns))
        })
    }

    /// Parses one alternative of a pattern (no top-level `|`).
    #[allow(clippy::too_many_lines)]
    fn single_pattern(&mut self) -> Result<Pattern, ParseError> {
        if self.match_kind(TokenKind::Number) {
            let text = self.previous().value.clone();
            return Ok(Pattern::Literal(number_literal(&text)));
        }
        if self.match_kind(TokenKind::String) {
            let text = self.previous().value.clone();
            return Ok(Pattern::Literal(LiteralValue::Str(text)));
        }
        if self.match_keyword(Keyword::True) {
            return Ok(Pattern::Literal(LiteralValue::Bool(true)));
        }
        if self.match_keyword(Keyword::False) {
            return Ok(Pattern::Literal(LiteralValue::Bool(false)));
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Null),
            TokenKind::Keyword(Keyword::NullUpper),
        ]) {
            return Ok(Pattern::Literal(LiteralValue::Null));
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Undefined),
            TokenKind::Keyword(Keyword::UndefinedUpper),
        ]) {
            return Ok(Pattern::Undefined);
        }
        if self.match_punct(Punct::LBracket) {
            let mut items = Vec::new();
            let mut rest_name = None;
            while !self.check_punct(Punct::RBracket) && !self.check(TokenKind::Eof) {
                if self.match_punct(Punct::Spread) {
                    self.require_feature("spread", self.previous())?;
                    rest_name = Some(
                        self.consume(
                            TokenKind::Identifier,
                            "Expected name after array rest pattern",
                        )?
                        .value,
                    );
                    break;
                }
                items.push(self.pattern()?);
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBracket),
                "Expected ']' after array pattern",
            )?;
            return Ok(Pattern::Array { items, rest_name });
        }
        if self.match_punct(Punct::LBrace) {
            let mut fields = Vec::new();
            let mut rest_name = None;
            while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
                if self.match_punct(Punct::Spread) {
                    self.require_feature("spread", self.previous())?;
                    rest_name = Some(
                        self.consume(
                            TokenKind::Identifier,
                            "Expected name after object rest binding",
                        )?
                        .value,
                    );
                    if !self.check_punct(Punct::RBrace) {
                        return Err(self.error_here("Object rest pattern must be last"));
                    }
                    break;
                }
                let (name, pattern) = if self.match_kind(TokenKind::Number) {
                    let name = self.previous().value.clone();
                    self.consume(
                        TokenKind::Punct(Punct::Colon),
                        "Expected ':' after numeric object pattern field",
                    )?;
                    let pattern = self.pattern()?;
                    (name, pattern)
                } else {
                    let name = self
                        .consume(TokenKind::Identifier, "Expected object pattern field")?
                        .value;
                    let pattern = if self.match_punct(Punct::Colon) {
                        self.pattern()?
                    } else {
                        Pattern::Binding(name.clone())
                    };
                    (name, pattern)
                };
                fields.push(ObjectPatternField { name, pattern });
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBrace),
                "Expected '}' after object pattern",
            )?;
            return Ok(Pattern::Object { fields, rest_name });
        }
        if self.match_kind(TokenKind::Identifier) {
            let name = self.previous().value.clone();
            if name == "_" {
                return Ok(Pattern::Wildcard);
            }
            if self.match_punct(Punct::Dot) {
                let member = self
                    .consume(TokenKind::Identifier, "Expected enum member")?
                    .value;
                return Ok(Pattern::Enum {
                    enum_name: name,
                    member_name: member,
                });
            }
            return Ok(Pattern::Binding(name));
        }
        Err(self.error_here("Expected a supported match pattern"))
    }

    /// Parses a `let [a, b]` / `let { x, y }` destructuring binding (guarded
    /// by the nesting budget).
    pub(crate) fn binding_pattern(&mut self) -> Result<Pattern, ParseError> {
        self.nest(Self::binding_pattern_inner)
    }

    fn binding_pattern_inner(&mut self) -> Result<Pattern, ParseError> {
        self.require_feature("destructuring", self.peek(0))?;
        if self.match_punct(Punct::LBracket) {
            let mut items = Vec::new();
            let mut rest_name = None;
            while !self.check_punct(Punct::RBracket) && !self.check(TokenKind::Eof) {
                if self.match_punct(Punct::Spread) {
                    self.require_feature("spread", self.previous())?;
                    rest_name = Some(
                        self.consume(
                            TokenKind::Identifier,
                            "Expected name after array rest pattern",
                        )?
                        .value,
                    );
                    if !self.check_punct(Punct::RBracket) {
                        return Err(self.error_here("Array rest binding must be last"));
                    }
                    break;
                }
                items.push(self.binding_pattern_item()?);
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBracket),
                "Expected ']' after array binding",
            )?;
            return Ok(Pattern::Array { items, rest_name });
        }
        if self.match_punct(Punct::LBrace) {
            let mut fields = Vec::new();
            let mut rest_name = None;
            while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
                if self.match_punct(Punct::Spread) {
                    self.require_feature("spread", self.previous())?;
                    rest_name = Some(
                        self.consume(
                            TokenKind::Identifier,
                            "Expected name after object rest binding",
                        )?
                        .value,
                    );
                    if !self.check_punct(Punct::RBrace) {
                        return Err(self.error_here("Object rest binding must be last"));
                    }
                    break;
                }
                let (name, needs_colon) = if self.match_kind(TokenKind::String) {
                    (self.previous().value.clone(), false)
                } else if self.match_kind(TokenKind::Number) {
                    // A numeric field name is never shorthand — there is no
                    // variable called `200` to bind, so require `200: x`.
                    (self.previous().value.clone(), true)
                } else {
                    let name = self
                        .consume(TokenKind::Identifier, "Expected object binding field")?
                        .value;
                    (name, false)
                };
                let pattern = if needs_colon {
                    self.consume(
                        TokenKind::Punct(Punct::Colon),
                        "Expected ':' after numeric binding field",
                    )?;
                    self.binding_pattern_item()?
                } else if self.match_punct(Punct::Colon) {
                    self.binding_pattern_item()?
                } else {
                    Pattern::Binding(name.clone())
                };
                fields.push(ObjectPatternField { name, pattern });
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBrace),
                "Expected '}' after object binding",
            )?;
            return Ok(Pattern::Object { fields, rest_name });
        }
        Err(self.error_here("Expected an array or object binding pattern"))
    }

    /// One element of a binding pattern: a nested pattern or a name, with an
    /// optional `= default`.
    fn binding_pattern_item(&mut self) -> Result<Pattern, ParseError> {
        let pattern = if self.check_punct(Punct::LBracket) || self.check_punct(Punct::LBrace) {
            self.binding_pattern()?
        } else {
            let name = self
                .consume(TokenKind::Identifier, "Expected binding name")?
                .value;
            Pattern::Binding(name)
        };
        if self.match_punct(Punct::Eq) {
            let default_value = self.expression()?;
            return Ok(Pattern::Default {
                pattern: Box::new(pattern),
                default_value: Box::new(default_value),
            });
        }
        Ok(pattern)
    }
}
