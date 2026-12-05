//! Expressions: precedence climbing, postfix chains, literals, arrows, and
//! template literals, ported from the reference implementation's
//! `_expression` / `_unary` / `_primary` trio.

use super::{ParseError, Parser, is_depth_error};
use crate::ast::{
    ArrayLiteral, AssignOp, Assignment, AssignmentTarget, BinaryOp, Conditional, Expr, ExprKind,
    FunctionExpression, LiteralValue, ObjectEntry, ObjectLiteral, ObjectPatternField,
    OptionalChain, OptionalChainSegment, Parameter, Pattern, ReturnStatement, SegmentKind, Stmt,
    StmtKind, TemplatePart, UnaryOp,
};
use crate::diagnostics::{Position, Span};
use crate::lexer::{
    InterpolationStatus, Keyword, Lexer, LexerOptions, Punct, Token, TokenKind,
    scan_template_interpolation,
};

/// The reference implementation's precedence table, keyed by token kind.
/// Assignment operators (precedence 1) are right-associative; everything
/// else binds one step tighter on its right-hand side.
fn precedence_of(kind: TokenKind) -> i32 {
    match kind {
        TokenKind::Punct(
            Punct::Eq | Punct::PlusEq | Punct::MinusEq | Punct::StarEq | Punct::SlashEq,
        ) => 1,
        TokenKind::Punct(Punct::OrOr | Punct::Nullish) => 2,
        TokenKind::Punct(Punct::AndAnd) => 3,
        TokenKind::Punct(Punct::EqEq | Punct::BangEq | Punct::EqEqEq | Punct::BangEqEq) => 4,
        TokenKind::Punct(Punct::Lt | Punct::Gt | Punct::LtEq | Punct::GtEq)
        | TokenKind::Keyword(Keyword::In) => 5,
        TokenKind::Punct(Punct::Plus | Punct::Minus) => 6,
        TokenKind::Punct(Punct::Star | Punct::Slash | Punct::Percent) => 7,
        _ => 0,
    }
}

/// The binary operator an operator token stands for (precedence >= 2).
fn binary_op_of(kind: TokenKind) -> BinaryOp {
    match kind {
        TokenKind::Punct(Punct::Minus) => BinaryOp::Sub,
        TokenKind::Punct(Punct::Star) => BinaryOp::Mul,
        TokenKind::Punct(Punct::Slash) => BinaryOp::Div,
        TokenKind::Punct(Punct::Percent) => BinaryOp::Mod,
        TokenKind::Punct(Punct::EqEq) => BinaryOp::Eq,
        TokenKind::Punct(Punct::BangEq) => BinaryOp::Ne,
        TokenKind::Punct(Punct::EqEqEq) => BinaryOp::StrictEq,
        TokenKind::Punct(Punct::BangEqEq) => BinaryOp::StrictNe,
        TokenKind::Punct(Punct::Lt) => BinaryOp::Lt,
        TokenKind::Punct(Punct::LtEq) => BinaryOp::Le,
        TokenKind::Punct(Punct::Gt) => BinaryOp::Gt,
        TokenKind::Punct(Punct::GtEq) => BinaryOp::Ge,
        TokenKind::Punct(Punct::AndAnd) => BinaryOp::And,
        TokenKind::Punct(Punct::OrOr) => BinaryOp::Or,
        TokenKind::Punct(Punct::Nullish) => BinaryOp::NullishCoalesce,
        TokenKind::Keyword(Keyword::In) => BinaryOp::In,
        _ => BinaryOp::Add,
    }
}

/// The assignment operator an operator token stands for (precedence 1).
fn assign_op_of(kind: TokenKind) -> AssignOp {
    match kind {
        TokenKind::Punct(Punct::PlusEq) => AssignOp::Add,
        TokenKind::Punct(Punct::MinusEq) => AssignOp::Sub,
        TokenKind::Punct(Punct::StarEq) => AssignOp::Mul,
        TokenKind::Punct(Punct::SlashEq) => AssignOp::Div,
        _ => AssignOp::Assign,
    }
}

/// A number literal: integers stay integers when they fit, everything else
/// (including oversized integers) becomes a float, matching the reference
/// implementation's `int` / `float` split on `.`.
pub(crate) fn number_literal(text: &str) -> LiteralValue {
    if text.contains('.') {
        return LiteralValue::Float(text.parse::<f64>().unwrap_or(f64::NAN));
    }
    match text.parse::<i64>() {
        Ok(value) => LiteralValue::Int(value),
        Err(_) => LiteralValue::Float(text.parse::<f64>().unwrap_or(f64::NAN)),
    }
}

/// The reference implementation's `repr()` for one token's text: single
/// quotes unless the text contains `'` and not `"`, with the usual escapes.
fn python_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for character in text.chars() {
        let code = character as u32;
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if character == quote => {
                out.push('\\');
                out.push(character);
            }
            _ if code < 32 || code == 127 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\x{code:02x}");
            }
            _ => out.push(character),
        }
    }
    out.push(quote);
    out
}

impl Parser {
    /// Parses a full expression (fresh operator chain; guarded by the
    /// nesting budget).
    pub(crate) fn expression(&mut self) -> Result<Expr, ParseError> {
        self.expression_at(1)
    }

    /// Parses an expression starting at the given minimum precedence.
    fn expression_at(&mut self, minimum_precedence: i32) -> Result<Expr, ParseError> {
        self.nest(|parser| parser.expression_inner(minimum_precedence))
    }

    fn expression_inner(&mut self, minimum_precedence: i32) -> Result<Expr, ParseError> {
        let mut expression = self.unary()?;
        // JavaScript rejects unparenthesized mixes of `??` with `||`/`&&`
        // (at any depth of the same operand chain).  The flags live on the
        // parser so a nested right-operand parse shares them; every
        // minimum_precedence == 1 entry (statements, initialisers, ternary
        // branches, call arguments) starts a fresh chain, and parenthesised
        // groups save/restore around their inner parse.
        if minimum_precedence == 1 {
            self.expr_logical_seen = false;
            self.expr_nullish_seen = false;
        }
        loop {
            let operator = self.peek(0).kind;
            let precedence = precedence_of(operator);
            if precedence < minimum_precedence {
                break;
            }
            if operator == TokenKind::Punct(Punct::Nullish) && self.expr_logical_seen {
                return Err(
                    self.error_here("'??' cannot be mixed with '||' or '&&' without parentheses")
                );
            }
            if matches!(operator, TokenKind::Punct(Punct::OrOr | Punct::AndAnd))
                && self.expr_nullish_seen
            {
                return Err(
                    self.error_here("'||' and '&&' cannot be mixed with '??' without parentheses")
                );
            }
            if operator == TokenKind::Punct(Punct::Nullish) {
                self.expr_nullish_seen = true;
            } else if matches!(operator, TokenKind::Punct(Punct::OrOr | Punct::AndAnd)) {
                self.expr_logical_seen = true;
            }
            if matches!(
                operator,
                TokenKind::Punct(Punct::EqEq | Punct::BangEq | Punct::EqEqEq | Punct::BangEqEq)
            ) {
                self.require_feature("equality", self.peek(0))?;
            }
            self.advance();
            let next_precedence = if precedence == 1 {
                precedence
            } else {
                precedence + 1
            };
            let right = self.expression_at(next_precedence)?;
            let left = expression;
            let left_start = left.span.start;
            if precedence == 1 {
                let op = assign_op_of(operator);
                let target = if op == AssignOp::Assign
                    && matches!(left.kind, ExprKind::Array(_) | ExprKind::Object(_))
                {
                    self.assignment_pattern(left)?
                } else {
                    AssignmentTarget::Expr(Box::new(left))
                };
                expression = Expr::new(
                    ExprKind::Assignment(Assignment {
                        target,
                        op,
                        value: Box::new(right),
                    }),
                    self.finish(left_start),
                );
            } else {
                let op = binary_op_of(operator);
                expression = Expr::new(
                    ExprKind::Binary {
                        left: Box::new(left),
                        op,
                        right: Box::new(right),
                    },
                    self.finish(left_start),
                );
            }
        }
        if minimum_precedence == 1 && self.match_punct(Punct::Question) {
            let condition = expression;
            let condition_start = condition.span.start;
            let when_true = self.expression()?;
            self.consume(
                TokenKind::Punct(Punct::Colon),
                "Expected ':' in conditional expression",
            )?;
            let when_false = self.expression()?;
            expression = Expr::new(
                ExprKind::Conditional(Conditional {
                    condition: Box::new(condition),
                    when_true: Box::new(when_true),
                    when_false: Box::new(when_false),
                }),
                self.finish(condition_start),
            );
        }
        Ok(expression)
    }

    /// Converts an array/object literal on the left of `=` into the
    /// destructuring pattern the assignment targets.
    fn assignment_pattern(&mut self, expression: Expr) -> Result<AssignmentTarget, ParseError> {
        let Expr { kind, span } = expression;
        match kind {
            ExprKind::Array(literal) => {
                let total = literal.items.len();
                let mut items = Vec::new();
                let mut rest_name = None;
                for (index, item) in literal.items.into_iter().enumerate() {
                    match item.kind {
                        ExprKind::Spread(value) => {
                            let ExprKind::Identifier(name) = value.kind else {
                                return Err(
                                    self.error_here("Array rest assignment needs a variable")
                                );
                            };
                            if index + 1 != total {
                                return Err(self.error_here("Array rest assignment must be last"));
                            }
                            rest_name = Some(name);
                        }
                        ExprKind::Identifier(name) => items.push(Pattern::Binding(name)),
                        ExprKind::Array(_) | ExprKind::Object(_) => {
                            let AssignmentTarget::Pattern(pattern) = self.pattern_from(item)?
                            else {
                                return Err(self.error_here(
                                    "Destructuring assignment targets must be variables or patterns",
                                ));
                            };
                            items.push(pattern);
                        }
                        _ => {
                            return Err(self.error_here(
                                "Destructuring assignment targets must be variables or patterns",
                            ));
                        }
                    }
                }
                Ok(AssignmentTarget::Pattern(Pattern::Array {
                    items,
                    rest_name,
                }))
            }
            ExprKind::Object(literal) => {
                let total = literal.entries.len();
                let mut fields = Vec::new();
                let mut rest_name = None;
                for (index, entry) in literal.entries.into_iter().enumerate() {
                    let ObjectEntry { key, value, .. } = entry;
                    if key.is_none() {
                        if let ExprKind::Spread(spread) = value.kind {
                            let ExprKind::Identifier(name) = spread.kind else {
                                return Err(
                                    self.error_here("Object rest assignment needs a variable")
                                );
                            };
                            if index + 1 != total {
                                return Err(self.error_here("Object rest assignment must be last"));
                            }
                            rest_name = Some(name);
                            continue;
                        }
                    }
                    let Some(key) = key else {
                        return Err(self.error_here("Invalid object destructuring assignment"));
                    };
                    let target_pattern = match value.kind {
                        ExprKind::Identifier(name) => Pattern::Binding(name),
                        ExprKind::Array(_) | ExprKind::Object(_) => {
                            let AssignmentTarget::Pattern(pattern) = self.pattern_from(value)?
                            else {
                                return Err(self.error_here(
                                    "Object destructuring targets must be variables or patterns",
                                ));
                            };
                            pattern
                        }
                        _ => {
                            return Err(self.error_here(
                                "Object destructuring targets must be variables or patterns",
                            ));
                        }
                    };
                    fields.push(ObjectPatternField {
                        name: key,
                        pattern: target_pattern,
                    });
                }
                Ok(AssignmentTarget::Pattern(Pattern::Object {
                    fields,
                    rest_name,
                }))
            }
            other => Ok(AssignmentTarget::Expr(Box::new(Expr::new(other, span)))),
        }
    }

    /// Recursive helper for [`Self::assignment_pattern`].
    fn pattern_from(&mut self, expression: Expr) -> Result<AssignmentTarget, ParseError> {
        self.assignment_pattern(expression)
    }

    /// Parses a unary/prefix expression and the postfix chain that may
    /// follow it (guarded by the nesting budget).
    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.nest(Self::unary_inner)
    }

    fn unary_inner(&mut self) -> Result<Expr, ParseError> {
        let prefix = if self.match_punct(Punct::Bang) {
            Some(UnaryOp::Not)
        } else if self.match_punct(Punct::Minus) {
            Some(UnaryOp::Negate)
        } else if self.match_punct(Punct::Plus) {
            Some(UnaryOp::Positive)
        } else if self.match_punct(Punct::PlusPlus) {
            Some(UnaryOp::PreIncrement)
        } else if self.match_punct(Punct::MinusMinus) {
            Some(UnaryOp::PreDecrement)
        } else {
            None
        };
        if let Some(op) = prefix {
            let start = {
                let previous = self.previous();
                Position::new(previous.line, previous.column)
            };
            let operand = Box::new(self.unary()?);
            return Ok(Expr::new(
                ExprKind::Unary { op, operand },
                self.finish(start),
            ));
        }
        self.postfix_chain()
    }

    /// The postfix chain that may follow a primary expression.
    ///
    /// Split out of [`Self::unary_inner`] so a long prefix chain (`!`×n)
    /// only pays for the small prefix frame at each recursion level: the
    /// postfix locals would otherwise push every level past the 2 MiB stack
    /// of a test thread before the nesting budget ran out.
    #[allow(clippy::too_many_lines)]
    #[inline(never)]
    fn postfix_chain(&mut self) -> Result<Expr, ParseError> {
        let chain_start = self.start();
        let mut expression = self.primary()?;
        expression.span = self.finish(chain_start);
        let mut chain_segments: Vec<OptionalChainSegment> = Vec::new();
        let mut optional_chain_started = false;
        let mut chain_object = expression.clone();
        loop {
            if self.check_punct(Punct::Lt) && self.looks_like_generic_call() {
                self.advance();
                let mut type_arguments = vec![self.parse_type()?];
                while self.match_punct(Punct::Comma) {
                    if self.check_punct(Punct::Gt) {
                        break;
                    }
                    type_arguments.push(self.parse_type()?);
                }
                self.consume(
                    TokenKind::Punct(Punct::Gt),
                    "Expected '>' after generic call types",
                )?;
                self.consume(
                    TokenKind::Punct(Punct::LParen),
                    "Expected '(' after generic call types",
                )?;
                let arguments = self.arguments_after_open_paren()?;
                if optional_chain_started {
                    // `crate::ast`'s segment kind carries no type arguments.
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Call(arguments),
                        optional: false,
                    });
                } else {
                    expression = Expr::new(
                        ExprKind::Call {
                            callee: Box::new(expression),
                            arguments,
                            type_arguments,
                        },
                        self.finish(chain_start),
                    );
                }
            } else if self.match_punct(Punct::LParen) {
                let arguments = self.arguments_after_open_paren()?;
                if optional_chain_started {
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Call(arguments),
                        optional: false,
                    });
                } else {
                    expression = Expr::new(
                        ExprKind::Call {
                            callee: Box::new(expression),
                            arguments,
                            type_arguments: Vec::new(),
                        },
                        self.finish(chain_start),
                    );
                }
            } else if self.match_punct(Punct::OptionalDot) {
                optional_chain_started = true;
                if chain_segments.is_empty() {
                    chain_object = expression.clone();
                }
                if self.match_punct(Punct::LParen) {
                    let arguments = self.arguments_after_open_paren()?;
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Call(arguments),
                        optional: true,
                    });
                } else if self.check(TokenKind::Number) {
                    // `obj.200` is `obj[200]`: integer-keyed maps are
                    // accessed with the same dot syntax as string keys.
                    let number = self.advance();
                    let value = number_literal(&number.value);
                    let literal = Expr::new(ExprKind::Literal(value), number.span());
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Index(literal),
                        optional: true,
                    });
                } else {
                    let name = self.consume_member_name("Expected member name after '?.'")?;
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Member(name),
                        optional: true,
                    });
                }
            } else if self.match_punct(Punct::OptionalBracket) {
                optional_chain_started = true;
                if chain_segments.is_empty() {
                    chain_object = expression.clone();
                }
                let index = self.expression()?;
                self.consume(
                    TokenKind::Punct(Punct::RBracket),
                    "Expected ']' after optional index",
                )?;
                chain_segments.push(OptionalChainSegment {
                    kind: SegmentKind::Index(index),
                    optional: true,
                });
            } else if self.match_punct(Punct::Dot) {
                if self.check(TokenKind::Number) {
                    // `obj.200` is sugar for `obj[200]` so integer-keyed
                    // maps read the same as string-keyed ones.
                    let number = self.advance();
                    let value = number_literal(&number.value);
                    let literal = Expr::new(ExprKind::Literal(value), number.span());
                    if optional_chain_started {
                        chain_segments.push(OptionalChainSegment {
                            kind: SegmentKind::Index(literal),
                            optional: false,
                        });
                    } else {
                        expression = Expr::new(
                            ExprKind::Index {
                                object: Box::new(expression),
                                index: Box::new(literal),
                            },
                            self.finish(chain_start),
                        );
                    }
                } else {
                    let name = self.consume_member_name("Expected member name after '.'")?;
                    if optional_chain_started {
                        chain_segments.push(OptionalChainSegment {
                            kind: SegmentKind::Member(name),
                            optional: false,
                        });
                    } else {
                        expression = Expr::new(
                            ExprKind::Member {
                                object: Box::new(expression),
                                name,
                            },
                            self.finish(chain_start),
                        );
                    }
                }
            } else if self.match_punct(Punct::LBracket) {
                let index = self.expression()?;
                self.consume(
                    TokenKind::Punct(Punct::RBracket),
                    "Expected ']' after index",
                )?;
                if optional_chain_started {
                    chain_segments.push(OptionalChainSegment {
                        kind: SegmentKind::Index(index),
                        optional: false,
                    });
                } else {
                    expression = Expr::new(
                        ExprKind::Index {
                            object: Box::new(expression),
                            index: Box::new(index),
                        },
                        self.finish(chain_start),
                    );
                }
            } else if !self.line_terminator_before_current()
                && (self.check_punct(Punct::PlusPlus) || self.check_punct(Punct::MinusMinus))
            {
                let operator = self.advance();
                let op = if operator.kind == TokenKind::Punct(Punct::PlusPlus) {
                    UnaryOp::PostIncrement
                } else {
                    UnaryOp::PostDecrement
                };
                if optional_chain_started {
                    expression = Expr::new(
                        ExprKind::OptionalChain(OptionalChain {
                            object: Box::new(chain_object.clone()),
                            segments: std::mem::take(&mut chain_segments),
                        }),
                        self.finish(chain_start),
                    );
                }
                expression = Expr::new(
                    ExprKind::Unary {
                        op,
                        operand: Box::new(expression),
                    },
                    self.finish(chain_start),
                );
                optional_chain_started = false;
                chain_segments = Vec::new();
            } else {
                break;
            }
        }
        if optional_chain_started {
            expression = Expr::new(
                ExprKind::OptionalChain(OptionalChain {
                    object: Box::new(chain_object),
                    segments: chain_segments,
                }),
                self.finish(chain_start),
            );
        }
        Ok(expression)
    }

    /// True when `<` at the current token opens a generic call
    /// (`name<T>(...)`) rather than a comparison.
    fn looks_like_generic_call(&self) -> bool {
        if self.peek(0).kind != TokenKind::Punct(Punct::Lt) {
            return false;
        }
        let mut depth: i32 = 0;
        let mut offset = 0usize;
        loop {
            let kind = self.peek(offset).kind;
            if kind == TokenKind::Eof {
                return false;
            }
            if kind == TokenKind::Punct(Punct::Lt) {
                depth += 1;
            } else if kind == TokenKind::Punct(Punct::Gt) {
                depth -= 1;
                if depth == 0 {
                    return self.peek(offset + 1).kind == TokenKind::Punct(Punct::LParen);
                }
            }
            offset += 1;
        }
    }

    /// True when the current token sequence looks like `Type name (` — a
    /// return type followed by a function declaration.
    pub(crate) fn looks_like_return_type_function(&self) -> bool {
        fn name_like(kind: TokenKind) -> bool {
            // `null`/`undefined` are keywords but valid return-type names.
            matches!(
                kind,
                TokenKind::Identifier
                    | TokenKind::Keyword(
                        Keyword::Null
                            | Keyword::NullUpper
                            | Keyword::Undefined
                            | Keyword::UndefinedUpper
                    )
            )
        }

        let mut offset = 0usize;
        if !name_like(self.peek(0).kind) && !self.check_keyword(Keyword::Void) {
            return false;
        }
        if self.check_keyword(Keyword::Void) {
            offset = 1;
        }
        while name_like(self.peek(offset).kind) {
            offset += 1;
            while self.peek(offset).kind == TokenKind::Punct(Punct::Dot) {
                offset += 2;
            }
            if self.peek(offset).kind == TokenKind::Punct(Punct::Lt) {
                let mut depth: i32 = 0;
                loop {
                    let kind = self.peek(offset).kind;
                    if kind == TokenKind::Eof {
                        return false;
                    }
                    if kind == TokenKind::Punct(Punct::Lt) {
                        depth += 1;
                    } else if kind == TokenKind::Punct(Punct::Gt) {
                        depth -= 1;
                        if depth == 0 {
                            offset += 1;
                            break;
                        }
                    }
                    offset += 1;
                }
            }
            while self.peek(offset).kind == TokenKind::Punct(Punct::LBracket)
                && self.peek(offset + 1).kind == TokenKind::Punct(Punct::RBracket)
            {
                offset += 2;
            }
            if self.peek(offset).kind == TokenKind::Punct(Punct::Question) {
                offset += 1;
            }
            if self.peek(offset).kind == TokenKind::Punct(Punct::Pipe) {
                offset += 1;
                continue;
            }
            break;
        }
        if self.peek(offset).kind == TokenKind::Keyword(Keyword::Async) {
            offset += 1;
        }
        self.peek(offset).kind == TokenKind::Keyword(Keyword::Function)
    }

    /// Parses the arguments after a call's `(` has been consumed.
    pub(crate) fn arguments_after_open_paren(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut arguments = Vec::new();
        if !self.check_punct(Punct::RParen) {
            loop {
                if self.match_punct(Punct::Spread) {
                    let dots = self.previous().clone();
                    self.require_feature("spread", &dots)?;
                    let value = self.expression()?;
                    let span = self.finish(Position::new(dots.line, dots.column));
                    arguments.push(Expr::new(ExprKind::Spread(Box::new(value)), span));
                } else {
                    arguments.push(self.expression()?);
                }
                if !self.match_punct(Punct::Comma) || self.check_punct(Punct::RParen) {
                    break;
                }
            }
        }
        if !self.check_punct(Punct::RParen) && self.check_punct(Punct::Arrow) {
            if let Some(error) = self.last_speculative_error.clone() {
                return Err(error);
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RParen),
            "Expected ')' after arguments",
        )?;
        Ok(arguments)
    }

    /// Parse `(params): T => body` after the `(` was consumed.
    ///
    /// Parsing is speculative: anything before the `=>` token rewinds to
    /// the opening parenthesis so that ordinary parenthesized expressions
    /// such as `(a + b) * 2` keep their usual meaning.  Once the `=>` has
    /// been consumed the arrow is committed and later errors are reported.
    fn parenthesized_arrow(&mut self) -> Result<Option<Expr>, ParseError> {
        let start = self.position;
        let was_speculating = self.speculating;
        self.speculating = true;
        let outcome = self.arrow_signature();
        self.speculating = was_speculating;
        match outcome {
            Ok(Some((parameters, return_type, arrow_token))) => {
                self.require_feature("arrow_functions", &arrow_token)?;
                Ok(Some(self.arrow_body(
                    parameters,
                    return_type,
                    &arrow_token,
                )?))
            }
            Ok(None) => {
                self.position = start;
                Ok(None)
            }
            Err(error) => {
                if self.is_depth_error_here() || is_depth_error(&error) {
                    self.aborted = true;
                    return Err(error);
                }
                if self.suppress_speculation_errors == 0 {
                    self.last_speculative_error = Some(error);
                }
                self.position = start;
                Ok(None)
            }
        }
    }

    /// Speculatively parses `params): T =>` after the `(` was consumed.
    #[allow(clippy::type_complexity)]
    fn arrow_signature(
        &mut self,
    ) -> Result<Option<(Vec<Parameter>, Option<String>, Token)>, ParseError> {
        let parameters = self.parameter_list()?;
        if !self.match_punct(Punct::RParen) {
            return Ok(None);
        }
        let return_type = if self.match_punct(Punct::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        if !self.check_punct(Punct::Arrow) {
            return Ok(None);
        }
        let arrow_token = self.advance();
        Ok(Some((parameters, return_type, arrow_token)))
    }

    /// The body of a (possibly async) function: a block or, for an arrow
    /// with an expression body, a single `return`.
    fn arrow_body(
        &mut self,
        parameters: Vec<Parameter>,
        return_type: Option<String>,
        arrow_token: &Token,
    ) -> Result<Expr, ParseError> {
        let body = if self.check_punct(Punct::LBrace) {
            self.function_body(false)?
        } else {
            let value = self.expression()?;
            let span = value.span;
            vec![Stmt::new(
                StmtKind::Return(ReturnStatement { value: Some(value) }),
                span,
            )]
        };
        let start = Position::new(arrow_token.line, arrow_token.column);
        Ok(Expr::new(
            ExprKind::Function(Box::new(FunctionExpression {
                parameters,
                body,
                return_type,
                is_async: false,
                is_arrow: true,
            })),
            self.finish(start),
        ))
    }

    /// Parses a primary expression: a literal, name, or compound form.
    #[allow(clippy::too_many_lines)]
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let start = self.start();
        if self.match_keyword(Keyword::False) {
            return Ok(Expr::new(
                ExprKind::Literal(LiteralValue::Bool(false)),
                self.finish(start),
            ));
        }
        if self.match_keyword(Keyword::True) {
            return Ok(Expr::new(
                ExprKind::Literal(LiteralValue::Bool(true)),
                self.finish(start),
            ));
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Null),
            TokenKind::Keyword(Keyword::NullUpper),
        ]) {
            return Ok(Expr::new(
                ExprKind::Literal(LiteralValue::Null),
                self.finish(start),
            ));
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Undefined),
            TokenKind::Keyword(Keyword::UndefinedUpper),
        ]) {
            return Ok(Expr::new(
                ExprKind::Literal(LiteralValue::Undefined),
                self.finish(start),
            ));
        }
        if self.match_kind(TokenKind::Number) {
            let text = self.previous().value.clone();
            let value = number_literal(&text);
            return Ok(Expr::new(ExprKind::Literal(value), self.finish(start)));
        }
        if self.match_kind(TokenKind::String) {
            let text = self.previous().value.clone();
            return Ok(Expr::new(
                ExprKind::Literal(LiteralValue::Str(text)),
                self.finish(start),
            ));
        }
        if self.match_kind(TokenKind::TemplateString) {
            let token = self.previous().clone();
            return self.parse_template_literal(&token, start);
        }
        if self.match_keyword(Keyword::This) {
            return Ok(Expr::new(
                ExprKind::This { is_super: false },
                self.finish(start),
            ));
        }
        if self.match_keyword(Keyword::Super) {
            return Ok(Expr::new(
                ExprKind::This { is_super: true },
                self.finish(start),
            ));
        }
        if self.match_keyword(Keyword::New) {
            self.require_feature("classes", self.previous())?;
            let class_name = self.parse_type()?;
            self.consume(
                TokenKind::Punct(Punct::LParen),
                "Expected '(' after type name",
            )?;
            let arguments = self.arguments_after_open_paren()?;
            return Ok(Expr::new(
                ExprKind::New {
                    class_name,
                    arguments,
                },
                self.finish(start),
            ));
        }
        if self.match_keyword(Keyword::Match) {
            self.require_feature("pattern_matching", self.previous())?;
            self.position -= 1;
            let match_expression = self.match_expression()?;
            return Ok(Expr::new(
                ExprKind::Match(Box::new(match_expression)),
                self.finish(start),
            ));
        }
        if self.match_kind(TokenKind::Identifier) {
            let identifier = self.previous().clone();
            if self.check_punct(Punct::Arrow) {
                let arrow_token = self.advance();
                self.require_feature("arrow_functions", &arrow_token)?;
                return self.arrow_body(
                    vec![Parameter {
                        name: identifier.value,
                        type_name: None,
                        is_rest: false,
                        default_value: None,
                    }],
                    None,
                    &arrow_token,
                );
            }
            return Ok(Expr::new(
                ExprKind::Identifier(identifier.value),
                self.finish(start),
            ));
        }
        if self.match_punct(Punct::LParen) {
            if let Some(arrow) = self.parenthesized_arrow()? {
                return Ok(arrow);
            }
            let saved_logical = self.expr_logical_seen;
            let saved_nullish = self.expr_nullish_seen;
            let expression = self.expression()?;
            self.consume(
                TokenKind::Punct(Punct::RParen),
                "Expected ')' after expression",
            )?;
            self.expr_logical_seen = saved_logical;
            self.expr_nullish_seen = saved_nullish;
            return Ok(expression);
        }
        if self.match_punct(Punct::LBracket) {
            let mut items = Vec::new();
            if !self.check_punct(Punct::RBracket) {
                loop {
                    if self.match_punct(Punct::Spread) {
                        let dots = self.previous().clone();
                        self.require_feature("spread", &dots)?;
                        let value = self.expression()?;
                        let span = self.finish(Position::new(dots.line, dots.column));
                        items.push(Expr::new(ExprKind::Spread(Box::new(value)), span));
                    } else {
                        items.push(self.expression()?);
                    }
                    if !self.match_punct(Punct::Comma) || self.check_punct(Punct::RBracket) {
                        break;
                    }
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBracket),
                "Expected ']' after array literal",
            )?;
            return Ok(Expr::new(
                ExprKind::Array(ArrayLiteral { items }),
                self.finish(start),
            ));
        }
        if self.match_punct(Punct::LBrace) {
            self.require_feature("object_literals", self.previous())?;
            let mut entries = Vec::new();
            while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
                if self.match_punct(Punct::Spread) {
                    let dots = self.previous().clone();
                    self.require_feature("spread", &dots)?;
                    let value = self.expression()?;
                    let span = self.finish(Position::new(dots.line, dots.column));
                    entries.push(ObjectEntry {
                        key: None,
                        value: Expr::new(ExprKind::Spread(Box::new(value)), span),
                        span,
                        key_is_number: false,
                    });
                    if !self.match_punct(Punct::Comma) {
                        break;
                    }
                    continue;
                }
                if self.match_kind(TokenKind::Number) {
                    let key_token = self.previous().clone();
                    let key = key_token.value.clone();
                    self.consume(
                        TokenKind::Punct(Punct::Colon),
                        "Expected ':' after object field name",
                    )?;
                    let value = self.expression()?;
                    let mut entry = Self::object_entry(key, &key_token, value);
                    entry.key_is_number = true;
                    entries.push(entry);
                } else if self.match_kind(TokenKind::String) {
                    let key_token = self.previous().clone();
                    let key = key_token.value.clone();
                    self.consume(
                        TokenKind::Punct(Punct::Colon),
                        "Expected ':' after object field name",
                    )?;
                    let value = self.expression()?;
                    entries.push(Self::object_entry(key, &key_token, value));
                } else {
                    let key_token =
                        self.consume(TokenKind::Identifier, "Expected object field name")?;
                    let key = key_token.value.clone();
                    let value = if self.match_punct(Punct::Colon) {
                        self.expression()?
                    } else {
                        Expr::new(ExprKind::Identifier(key.clone()), key_token.span())
                    };
                    entries.push(Self::object_entry(key, &key_token, value));
                }
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RBrace),
                "Expected '}' after object literal",
            )?;
            return Ok(Expr::new(
                ExprKind::Object(ObjectLiteral { entries }),
                self.finish(start),
            ));
        }
        if self.match_punct(Punct::Spread) {
            let dots = self.previous().clone();
            self.require_feature("spread", &dots)?;
            let value = self.expression()?;
            let span = self.finish(Position::new(dots.line, dots.column));
            return Ok(Expr::new(ExprKind::Spread(Box::new(value)), span));
        }
        if self.match_keyword(Keyword::Await) {
            let await_token = self.previous().clone();
            self.require_feature("async", &await_token)?;
            if !self.in_async_function {
                return Err(self.error_at(
                    &await_token,
                    "'await' is only valid inside an async function",
                ));
            }
            let value = self.unary()?;
            return Ok(Expr::new(
                ExprKind::Await(Box::new(value)),
                self.finish(start),
            ));
        }
        let token = self.peek(0).clone();
        let description = if token.value.is_empty() {
            python_repr(token.kind.as_str())
        } else {
            python_repr(&token.value)
        };
        Err(self.error_at(
            &token,
            format!("Unexpected token {description}; expected an expression"),
        ))
    }

    /// Builds one object-literal entry, carrying the key token's span.
    fn object_entry(key: String, key_token: &Token, value: Expr) -> ObjectEntry {
        let byte_width =
            u32::try_from(key_token.end.saturating_sub(key_token.start)).unwrap_or(u32::MAX);
        let char_width = u32::try_from(key.chars().count()).unwrap_or(u32::MAX);
        let width = byte_width.max(char_width);
        ObjectEntry {
            span: Span::new(
                Position::new(key_token.line, key_token.column),
                Position::new(key_token.line, key_token.column + width),
            ),
            key: Some(key),
            value,
            key_is_number: false,
        }
    }

    /// Parses a template literal's interpolations with a fresh sub-parser,
    /// exactly like the reference implementation.
    fn parse_template_literal(
        &mut self,
        token: &Token,
        start: Position,
    ) -> Result<Expr, ParseError> {
        let raw = &token.value;
        let mut parts: Vec<TemplatePart> = Vec::new();
        let mut text = String::new();
        let mut position = 0usize;
        while position < raw.len() {
            if raw[position..].starts_with("{{") {
                text.push('{');
                position += 2;
                continue;
            }
            if raw[position..].starts_with("}}") {
                text.push('}');
                position += 2;
                continue;
            }
            let character = raw[position..]
                .chars()
                .next()
                .expect("position is on a character boundary");
            if character != '{' {
                text.push(character);
                position += character.len_utf8();
                continue;
            }
            if !text.is_empty() {
                parts.push(TemplatePart::Text(std::mem::take(&mut text)));
            }
            let expression_start = position + 1;
            let expression_end = self.template_expression_end(raw, expression_start, token)?;
            let expression_source = &raw[expression_start..expression_end];
            if expression_source.trim().is_empty() {
                let (line, column) = Self::template_source_position(raw, expression_start, token);
                let brace = Token::new(TokenKind::Punct(Punct::LBrace), "{", line, column, 0, 0);
                return Err(self.error_at(&brace, "Template interpolation cannot be empty"));
            }
            let (line, column) = Self::template_source_position(raw, expression_start, token);
            let lexer_options = LexerOptions {
                source_name: self.options.source_name.clone(),
                recover_errors: false,
                keep_comments: false,
                initial_line: line,
                initial_column: column,
            };
            let tokens = Lexer::with_options(expression_source, lexer_options)
                .tokenize()
                .map_err(|error| ParseError {
                    message: error.message,
                    span: Span::at(error.line, error.column),
                    source_name: self.options.source_name.clone(),
                })?;
            let mut sub_parser = Parser::new(
                tokens,
                super::ParserOptions {
                    source_name: self.options.source_name.clone(),
                    recover_errors: false,
                    features: self.options.features.clone(),
                },
            );
            sub_parser.depth = self.depth;
            let result = sub_parser.expression();
            if sub_parser.aborted {
                self.aborted = true;
            }
            let expression = result?;
            if !sub_parser.check(TokenKind::Eof) {
                let rest = sub_parser.peek(0);
                return Err(self.error_at(rest, "Expected '}' after template expression"));
            }
            parts.push(TemplatePart::Expression(expression));
            position = expression_end + 1;
        }
        if !text.is_empty() {
            parts.push(TemplatePart::Text(text));
        }
        Ok(Expr::new(ExprKind::Template(parts), self.finish(start)))
    }

    /// Index of the `}` closing the interpolation opened at `start`.
    fn template_expression_end(
        &self,
        raw: &str,
        start: usize,
        token: &Token,
    ) -> Result<usize, ParseError> {
        let (status, index) = scan_template_interpolation(raw, start);
        if status == InterpolationStatus::Closed {
            return Ok(index);
        }
        let (line, column) = Self::template_source_position(raw, start - 1, token);
        let brace = Token::new(TokenKind::Punct(Punct::LBrace), "{", line, column, 0, 0);
        Err(self.error_at(&brace, "Unterminated template interpolation"))
    }

    /// Source position of `raw[offset]`, counting from the template token.
    fn template_source_position(raw: &str, offset: usize, token: &Token) -> (u32, u32) {
        let mut line = token.line;
        let mut column = token.column + 1;
        for character in raw[..offset].chars() {
            if character == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        (line, column)
    }
}
