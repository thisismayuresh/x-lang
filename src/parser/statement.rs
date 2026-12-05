//! Statements: blocks, control flow, and expression statements, ported from
//! the reference implementation's `_statement` / `_parse_statement` pair.

use super::{ParseError, Parser};
use crate::ast::{
    CatchClause, ClassicFor, ClassicForInit, DoWhile, Expr, ExprKind, ForLoop, ForMode,
    IfStatement, LiteralValue, MatchArm, MatchArmBody, MatchExpression, Modifiers, ResourceBinding,
    ReturnStatement, Stmt, StmtKind, SwitchCase, TryStatement, VarDecl, WhileStatement,
};
use crate::lexer::{Keyword, Punct, TokenKind};

/// The statements of a block statement, unwrapped; any other statement
/// becomes a one-statement block (the reference implementation's `_as_block`
/// where a `Vec<Stmt>` is wanted).
fn as_block_vec(statement: Stmt) -> Vec<Stmt> {
    match statement {
        Stmt {
            kind: StmtKind::Block(statements),
            ..
        } => statements,
        other => vec![other],
    }
}

/// Wraps a statement in a block unless it already is one (the reference
/// implementation's `_as_block` where a single statement is wanted).
fn as_block_stmt(statement: Stmt) -> Stmt {
    if matches!(statement.kind, StmtKind::Block(_)) {
        return statement;
    }
    let span = statement.span;
    Stmt::new(StmtKind::Block(vec![statement]), span)
}

impl Parser {
    /// One statement, spanned from its first token to the last consumed one
    /// (guarded by the nesting budget).
    pub(crate) fn statement(&mut self) -> Result<Stmt, ParseError> {
        self.nest(|parser| {
            let start = parser.start();
            let kind = parser.parse_statement()?;
            Ok(Stmt::new(kind, parser.finish(start)))
        })
    }

    #[allow(clippy::too_many_lines)]
    fn parse_statement(&mut self) -> Result<StmtKind, ParseError> {
        if self.match_punct(Punct::LBrace) {
            return Ok(StmtKind::Block(self.block_contents()?));
        }
        let mut is_async = false;
        if self.match_keyword(Keyword::Async) {
            self.require_feature("async", self.previous())?;
            is_async = true;
        }
        if self.match_keyword(Keyword::Function) {
            return Ok(StmtKind::Function(self.function_declaration(
                &Modifiers::new(),
                None,
                is_async,
                Vec::new(),
            )?));
        }
        if self.looks_like_return_type_function() {
            let return_type = self.parse_type()?;
            if self.match_keyword(Keyword::Async) {
                self.require_feature("async", self.previous())?;
                is_async = true;
            }
            self.consume(
                TokenKind::Keyword(Keyword::Function),
                "Expected 'function' after return type",
            )?;
            return Ok(StmtKind::Function(self.function_declaration(
                &Modifiers::new(),
                Some(return_type),
                is_async,
                Vec::new(),
            )?));
        }
        if is_async {
            return Err(self.error_here("'async' must precede a function declaration"));
        }
        if self.match_keyword(Keyword::Enum) {
            self.require_feature("enums", self.previous())?;
            return Ok(StmtKind::Enum(self.enum_declaration(&Modifiers::new())?));
        }
        if self.check_keyword(Keyword::Let) || self.check_keyword(Keyword::Const) {
            let declaration = self.variable_declaration(true, false, None)?;
            return Ok(StmtKind::Variable(declaration));
        }
        if self.match_keyword(Keyword::If) {
            self.consume(TokenKind::Punct(Punct::LParen), "Expected '(' after 'if'")?;
            let condition = self.expression()?;
            self.consume(
                TokenKind::Punct(Punct::RParen),
                "Expected ')' after condition",
            )?;
            let then_branch = as_block_vec(self.statement()?);
            let else_branch = if self.match_keyword(Keyword::Else) {
                let statement = self.statement()?;
                // `else if` keeps the nested `if` unwrapped; every other
                // else-branch is a block, exactly like `_as_block`.
                Some(Box::new(if matches!(statement.kind, StmtKind::If(_)) {
                    statement
                } else {
                    as_block_stmt(statement)
                }))
            } else {
                None
            };
            return Ok(StmtKind::If(IfStatement {
                condition,
                then_branch,
                else_branch,
            }));
        }
        if self.match_keyword(Keyword::While) {
            self.require_feature("loops", self.previous())?;
            self.consume(
                TokenKind::Punct(Punct::LParen),
                "Expected '(' after 'while'",
            )?;
            let condition = self.expression()?;
            self.consume(
                TokenKind::Punct(Punct::RParen),
                "Expected ')' after condition",
            )?;
            let body = as_block_vec(self.statement()?);
            return Ok(StmtKind::While(WhileStatement { condition, body }));
        }
        if self.match_keyword(Keyword::Do) {
            self.require_feature("loops", self.previous())?;
            let body = as_block_vec(self.statement()?);
            self.consume(
                TokenKind::Keyword(Keyword::While),
                "Expected 'while' after do-while body",
            )?;
            self.consume(
                TokenKind::Punct(Punct::LParen),
                "Expected '(' after 'while'",
            )?;
            let condition = self.expression()?;
            self.consume(
                TokenKind::Punct(Punct::RParen),
                "Expected ')' after do-while condition",
            )?;
            self.consume_statement_terminator("Expected ';' after do-while loop")?;
            return Ok(StmtKind::DoWhile(DoWhile { body, condition }));
        }
        if self.match_keyword(Keyword::For) {
            self.require_feature("loops", self.previous())?;
            let is_await = if self.match_keyword(Keyword::Await) {
                let await_token = self.previous().clone();
                self.require_feature("async", &await_token)?;
                if !self.in_async_function {
                    return Err(self.error_at(
                        &await_token,
                        "'await' is only valid inside an async function",
                    ));
                }
                true
            } else {
                false
            };
            self.consume(TokenKind::Punct(Punct::LParen), "Expected '(' after 'for'")?;
            if self.check_punct(Punct::Semicolon) {
                return self.classic_for_statement(None);
            }
            if self.check_keyword(Keyword::Let) || self.check_keyword(Keyword::Const) {
                let initializer = self.variable_declaration(false, true, None)?;
                return self.parse_for_tail(initializer, is_await);
            }
            if self.looks_like_typed_for_initializer() {
                let initializer = self.typed_for_initializer()?;
                return self.parse_for_tail(initializer, is_await);
            }
            let expression = self.expression()?;
            if self.match_punct(Punct::Semicolon) {
                return self.classic_for_statement(Some(ClassicForInit::Expression(expression)));
            }
            if self.match_keyword(Keyword::Of) {
                let ExprKind::Identifier(variable) = expression.kind else {
                    return Err(
                        self.error_at(self.previous(), "For-in/of loop needs a variable name")
                    );
                };
                let iterable = self.expression()?;
                self.consume(
                    TokenKind::Punct(Punct::RParen),
                    "Expected ')' after for-in/of loop",
                )?;
                let body = as_block_vec(self.statement()?);
                return Ok(StmtKind::For(ForLoop {
                    variable,
                    type_name: None,
                    iterable,
                    body,
                    constant: false,
                    mode: ForMode::Of,
                    is_await,
                    binding_pattern: None,
                }));
            }
            return Err(self.error_here("Expected ';', 'in', or 'of' in for loop"));
        }
        if self.match_keyword(Keyword::Switch) {
            self.require_feature("switch", self.previous())?;
            return self.switch_statement();
        }
        if self.check_keyword(Keyword::Match) {
            let start = self.start();
            self.advance();
            self.require_feature("pattern_matching", self.previous())?;
            self.position -= 1;
            let match_expression = self.match_expression()?;
            let span = self.finish(start);
            return Ok(StmtKind::Expression(Expr::new(
                ExprKind::Match(Box::new(match_expression)),
                span,
            )));
        }
        if self.match_keyword(Keyword::Return) {
            let return_token = self.previous().clone();
            if self.function_depth == 0 {
                return Err(
                    self.error_at(&return_token, "'return' is only valid inside a function")
                );
            }
            let value = if self.check_punct(Punct::Semicolon)
                || self.check_punct(Punct::RBrace)
                || self.check(TokenKind::Eof)
                || self.line_terminator_before_current()
            {
                None
            } else {
                Some(self.expression()?)
            };
            self.consume_statement_terminator("Expected ';' after return")?;
            return Ok(StmtKind::Return(ReturnStatement { value }));
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Break),
            TokenKind::Keyword(Keyword::Continue),
        ]) {
            self.require_feature("loops", self.previous())?;
            let is_continue = self.previous().kind == TokenKind::Keyword(Keyword::Continue);
            self.consume_statement_terminator("Expected ';' after loop control statement")?;
            return Ok(if is_continue {
                StmtKind::Continue
            } else {
                StmtKind::Break
            });
        }
        if self.match_keyword(Keyword::Throw) {
            self.require_feature("exceptions", self.previous())?;
            if self.line_terminator_before_current() {
                return Err(self.error_at(self.previous(), "A line break cannot follow 'throw'"));
            }
            let value = self.expression()?;
            self.consume_statement_terminator("Expected ';' after throw")?;
            return Ok(StmtKind::Throw { value });
        }
        if self.match_keyword(Keyword::Try) {
            self.require_feature("exceptions", self.previous())?;
            return self.try_statement();
        }
        if self.match_punct(Punct::Semicolon) {
            // A bare `;` evaluates to `null`, exactly like the reference
            // implementation's `ExpressionStatement(Literal(None))`.
            let token = self.previous().clone();
            return Ok(StmtKind::Expression(Expr::new(
                ExprKind::Literal(LiteralValue::Null),
                token.span(),
            )));
        }
        if let Some(error) = self.declaration_without_keyword_error() {
            return Err(error);
        }
        let expression = self.expression()?;
        self.consume_statement_terminator("Expected ';' after expression")?;
        Ok(StmtKind::Expression(expression))
    }

    /// `switch (value) { case ...: ... default: ... }` — every case body is
    /// a block, like the reference implementation's `_block()` call.
    fn switch_statement(&mut self) -> Result<StmtKind, ParseError> {
        self.consume(
            TokenKind::Punct(Punct::LParen),
            "Expected '(' after 'switch'",
        )?;
        let expression = self.expression()?;
        self.consume(
            TokenKind::Punct(Punct::RParen),
            "Expected ')' after switch expression",
        )?;
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' after switch expression",
        )?;
        let mut cases = Vec::new();
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            if self.match_keyword(Keyword::Case) {
                let value = self.expression()?;
                self.consume(
                    TokenKind::Punct(Punct::Colon),
                    "Expected ':' after case value",
                )?;
                let body = self.block()?;
                cases.push(SwitchCase {
                    value: Some(value),
                    body,
                });
            } else if self.match_keyword(Keyword::Default) {
                self.consume(
                    TokenKind::Punct(Punct::Colon),
                    "Expected ':' after 'default'",
                )?;
                let body = self.block()?;
                cases.push(SwitchCase { value: None, body });
            } else {
                return Err(self.error_here("Expected 'case' or 'default' in switch statement"));
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after switch cases",
        )?;
        Ok(StmtKind::Switch { expression, cases })
    }

    /// `try (...) ... catch ... finally ...` (the `require_feature` call for
    /// `exceptions` already happened at the `try` keyword).
    fn try_statement(&mut self) -> Result<StmtKind, ParseError> {
        let mut resources = Vec::new();
        if self.match_punct(Punct::LParen) {
            loop {
                resources.push(self.resource_binding()?);
                if !self.match_punct(Punct::Comma) {
                    break;
                }
            }
            self.consume(
                TokenKind::Punct(Punct::RParen),
                "Expected ')' after resource bindings",
            )?;
        }
        let body = as_block_vec(self.statement()?);
        let mut catches = Vec::new();
        while self.match_keyword(Keyword::Catch) {
            let mut catch_types = Vec::new();
            let mut catch_name = "error".to_string();
            if self.match_punct(Punct::LParen) {
                let first = self.parse_type()?;
                if self.check(TokenKind::Identifier) {
                    catch_types.push(first);
                    while self.match_punct(Punct::Pipe) {
                        catch_types.push(self.parse_type()?);
                    }
                    catch_name = self
                        .consume(TokenKind::Identifier, "Expected catch variable")?
                        .value;
                } else {
                    // `catch (Error)` binds the type name itself; `catch`
                    // without a parameter list keeps the `error` default.
                    catch_name = first;
                }
                self.consume(
                    TokenKind::Punct(Punct::RParen),
                    "Expected ')' after catch parameter",
                )?;
            }
            let catch_body = as_block_vec(self.statement()?);
            catches.push(CatchClause {
                types: if catch_types.is_empty() {
                    None
                } else {
                    Some(catch_types.join("|"))
                },
                name: catch_name,
                body: catch_body,
            });
        }
        let finally_body = if self.match_keyword(Keyword::Finally) {
            Some(as_block_vec(self.statement()?))
        } else {
            None
        };
        if catches.is_empty() && finally_body.is_none() && resources.is_empty() {
            return Err(self.error_here("A try statement needs catch or finally"));
        }
        Ok(StmtKind::Try(TryStatement {
            body,
            catches,
            finally_body,
            resources,
        }))
    }

    /// One `let name = value` resource declared in `try ( ... )`.
    fn resource_binding(&mut self) -> Result<ResourceBinding, ParseError> {
        let constant = if self.match_keyword(Keyword::Let) {
            false
        } else if self.match_keyword(Keyword::Const) {
            true
        } else {
            return Err(self.error_here("Resource bindings must start with 'let' or 'const'"));
        };
        if !self.check(TokenKind::Identifier) {
            return Err(self.error_here("Expected a resource name"));
        }
        let first = self.consume(TokenKind::Identifier, "Expected a resource name")?;
        let mut offset = 0usize;
        while self.peek(offset).kind == TokenKind::Punct(Punct::LBracket)
            && self.peek(offset + 1).kind == TokenKind::Punct(Punct::RBracket)
        {
            offset += 2;
        }
        // The reference implementation checks `peek(offset)` but consumes at
        // the current position, so a `[]`-suffixed resource type fails here
        // exactly the same way.
        let (name_token, type_name) = if self.peek(offset).kind == TokenKind::Identifier {
            let type_name = format!("{}{}", first.value, "[]".repeat(offset / 2));
            (
                self.consume(TokenKind::Identifier, "Expected a resource name")?,
                Some(type_name),
            )
        } else {
            (first, None)
        };
        if !self.match_punct(Punct::Eq) {
            return Err(self.error_here("Expected '=' after resource name"));
        }
        let value = self.expression()?;
        Ok(ResourceBinding {
            name: name_token.value,
            type_name,
            value,
            constant,
        })
    }

    /// The tail of a `for` loop whose initializer already parsed: either a
    /// classic three-clause loop or an `in` / `of` loop.
    fn parse_for_tail(
        &mut self,
        initializer: VarDecl,
        is_await: bool,
    ) -> Result<StmtKind, ParseError> {
        if self.match_punct(Punct::Semicolon) {
            return self.classic_for_statement(Some(ClassicForInit::Variable(initializer)));
        }
        let mode = if self.match_keyword(Keyword::In) {
            ForMode::In
        } else if self.match_keyword(Keyword::Of) {
            ForMode::Of
        } else {
            return Err(self.error_here("Expected ';', 'in', or 'of' in for loop"));
        };
        // A typed `for (int k in ...)` visits keys of the legacy kind.
        let mode = if mode == ForMode::In && initializer.type_name.is_some() {
            ForMode::Legacy
        } else {
            mode
        };
        let iterable = self.expression()?;
        self.consume(
            TokenKind::Punct(Punct::RParen),
            "Expected ')' after for-in/of loop",
        )?;
        let body = as_block_vec(self.statement()?);
        Ok(StmtKind::For(ForLoop {
            variable: initializer.name,
            type_name: initializer.type_name,
            iterable,
            body,
            constant: initializer.constant,
            mode,
            is_await,
            binding_pattern: initializer.pattern,
        }))
    }

    /// `for (Type name [= value] ...)` — the typed initializer of an `in` /
    /// `of` loop.
    fn typed_for_initializer(&mut self) -> Result<VarDecl, ParseError> {
        let type_name = self.parse_type()?;
        let name = self
            .consume(TokenKind::Identifier, "Expected loop variable")?
            .value;
        let initializer = if self.match_punct(Punct::Eq) {
            Some(self.expression()?)
        } else {
            None
        };
        Ok(VarDecl {
            name,
            type_name: Some(type_name),
            initializer,
            constant: false,
            modifiers: Modifiers::new(),
            pattern: None,
        })
    }

    /// `for (initializer; condition; increment) body`.
    fn classic_for_statement(
        &mut self,
        initializer: Option<ClassicForInit>,
    ) -> Result<StmtKind, ParseError> {
        let condition = if self.check_punct(Punct::Semicolon) {
            None
        } else {
            Some(self.expression()?)
        };
        self.consume(
            TokenKind::Punct(Punct::Semicolon),
            "Expected ';' after for-loop condition",
        )?;
        let increment = if self.check_punct(Punct::RParen) {
            None
        } else {
            Some(self.expression()?)
        };
        self.consume(
            TokenKind::Punct(Punct::RParen),
            "Expected ')' after for-loop clauses",
        )?;
        let body = as_block_vec(self.statement()?);
        Ok(StmtKind::ClassicFor(ClassicFor {
            initializer,
            condition,
            increment,
            body,
        }))
    }

    /// True when the tokens look like `Type name` / `Type[] name` — the
    /// typed initializer of an `in` / `of` loop.
    fn looks_like_typed_for_initializer(&self) -> bool {
        if self.peek(0).kind != TokenKind::Identifier {
            return false;
        }
        self.peek(1).kind == TokenKind::Identifier
            || (self.peek(1).kind == TokenKind::Punct(Punct::LBracket)
                && self.peek(2).kind == TokenKind::Punct(Punct::RBracket))
    }

    /// Diagnoses `Type name = ...` statements that forgot `let` / `const`.
    ///
    /// A statement that starts with `IDENTIFIER IDENTIFIER`, or with a type
    /// name followed by any number of `[]` array suffixes and then another
    /// identifier, cannot be an expression, so it is a botched declaration
    /// rather than a broken expression statement.
    fn declaration_without_keyword_error(&self) -> Option<ParseError> {
        if self.peek(0).kind != TokenKind::Identifier {
            return None;
        }
        let type_token = self.peek(0);
        let mut offset = 1;
        let mut type_text = type_token.value.clone();
        while self.peek(offset).kind == TokenKind::Punct(Punct::LBracket)
            && self.peek(offset + 1).kind == TokenKind::Punct(Punct::RBracket)
        {
            type_text.push_str("[]");
            offset += 2;
        }
        if self.peek(offset).kind != TokenKind::Identifier {
            return None;
        }
        let name_token = self.peek(offset);
        let suggestion = if self.peek(offset + 1).kind == TokenKind::Punct(Punct::Eq) {
            format!("let {type_text} {} = ...", name_token.value)
        } else {
            format!("let {type_text} {};", name_token.value)
        };
        Some(self.error_at(
            name_token,
            format!("Declarations must start with 'let' or 'const'; write '{suggestion}'"),
        ))
    }

    /// `match value { arms }` — also reachable from expression position.
    pub(crate) fn match_expression(&mut self) -> Result<MatchExpression, ParseError> {
        self.require_feature("pattern_matching", self.peek(0))?;
        self.consume(TokenKind::Keyword(Keyword::Match), "Expected 'match'")?;
        self.suppress_speculation_errors += 1;
        let value = self.expression();
        self.suppress_speculation_errors -= 1;
        let value = value?;
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' before match arms",
        )?;
        let mut arms: Vec<MatchArm> = Vec::new();
        let mut recovered_arm = false;
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            let result = match self.match_arm() {
                Ok(arm) => {
                    // The arm is recorded before its separator is checked, so
                    // a missing `,` still keeps the arm when recovering.
                    arms.push(arm);
                    if !self.match_punct(Punct::Comma) && !self.check_punct(Punct::RBrace) {
                        Err(self.error_here("Expected ',' between match arms"))
                    } else {
                        Ok(())
                    }
                }
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                self.recover_item_error(error, start_position, true)?;
                recovered_arm = true;
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after match arms",
        )?;
        if arms.is_empty() && !recovered_arm {
            return Err(self.error_here("A match expression needs at least one arm"));
        }
        Ok(MatchExpression {
            value: Box::new(value),
            arms,
        })
    }

    /// One `pattern [if guard] => body` arm of a match expression.
    fn match_arm(&mut self) -> Result<MatchArm, ParseError> {
        let pattern = self.pattern()?;
        let guard = if self.match_keyword(Keyword::If) {
            Some(self.expression()?)
        } else {
            None
        };
        self.consume(
            TokenKind::Punct(Punct::Arrow),
            "Expected '=>' after pattern",
        )?;
        let body = if self.check_punct(Punct::LBrace) {
            MatchArmBody::Block(self.block()?)
        } else {
            MatchArmBody::Expression(self.expression()?)
        };
        Ok(MatchArm {
            pattern,
            guard,
            body,
        })
    }

    /// A `{ ... }` block, starting at the `{` (the nesting budget is held by
    /// each statement inside it).
    pub(crate) fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.consume(TokenKind::Punct(Punct::LBrace), "Expected '{' before block")?;
        self.block_contents()
    }

    /// The statements of a block whose `{` was already consumed.
    fn block_contents(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut statements = Vec::new();
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            match self.statement() {
                Ok(statement) => statements.push(statement),
                Err(error) => self.recover_item_error(error, start_position, true)?,
            }
        }
        if self.check(TokenKind::Eof) {
            return Err(self.error_here("Unexpected end of file; expected '}' to close block"));
        }
        self.consume(TokenKind::Punct(Punct::RBrace), "Expected '}' after block")?;
        Ok(statements)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ParserOptions, parse_str};
    use super::*;
    use crate::ast::{BinaryOp, DeclKind};

    fn parse(source: &str) -> Result<crate::ast::Program, ParseError> {
        parse_str(source, ParserOptions::default())
    }

    /// The first top-level statement of `source`.
    fn first_statement(source: &str) -> Stmt {
        let program = parse(source).expect("source should parse");
        let declaration = program
            .declarations
            .into_iter()
            .next()
            .expect("one declaration");
        match declaration.kind {
            DeclKind::Statement(statement) => statement,
            other => panic!("expected a statement, got {other:?}"),
        }
    }

    /// The statement at `index` among top-level statements.
    fn statement_at(source: &str, index: usize) -> Stmt {
        let program = parse(source).expect("source should parse");
        let statements: Vec<Stmt> = program
            .declarations
            .into_iter()
            .filter_map(|declaration| match declaration.kind {
                DeclKind::Statement(statement) => Some(statement),
                _ => None,
            })
            .collect();
        statements
            .into_iter()
            .nth(index)
            .unwrap_or_else(|| panic!("no statement at index {index}"))
    }

    #[test]
    fn parses_if_else_chain() {
        let statement = first_statement("if (a) print(1); else if (b) print(2); else print(3);");
        let StmtKind::If(if_statement) = statement.kind else {
            panic!("expected an if statement, got {:?}", statement.kind);
        };
        assert!(if_statement.else_branch.is_some());
        let else_branch = if_statement.else_branch.expect("else branch");
        assert!(matches!(else_branch.kind, StmtKind::If(_)));
    }

    #[test]
    fn else_block_stays_a_block() {
        let statement = first_statement("if (a) { } else { print(1); }");
        let StmtKind::If(if_statement) = statement.kind else {
            panic!("expected an if statement");
        };
        let else_branch = if_statement.else_branch.expect("else branch");
        assert!(matches!(else_branch.kind, StmtKind::Block(_)));
    }

    #[test]
    fn parses_classic_for() {
        let statement = first_statement("for (let i = 0; i < 3; i++) { }");
        let StmtKind::ClassicFor(classic) = statement.kind else {
            panic!("expected a classic for loop");
        };
        assert!(classic.initializer.is_some());
        assert!(classic.condition.is_some());
        assert!(classic.increment.is_some());
    }

    #[test]
    fn parses_for_in_with_typed_initializer() {
        let statement = statement_at("let o = {}; for (int k in o) { }", 1);
        let StmtKind::For(for_loop) = statement.kind else {
            panic!("expected a for loop, got {:?}", statement.kind);
        };
        assert_eq!(for_loop.variable, "k");
        assert_eq!(for_loop.type_name.as_deref(), Some("int"));
        assert_eq!(for_loop.mode, ForMode::Legacy);
    }

    #[test]
    fn parses_for_of() {
        let statement = statement_at("let a = []; for (const x of a) { }", 1);
        let StmtKind::For(for_loop) = statement.kind else {
            panic!("expected a for loop");
        };
        assert_eq!(for_loop.variable, "x");
        assert!(for_loop.constant);
        assert_eq!(for_loop.mode, ForMode::Of);
    }

    #[test]
    fn plain_for_in_is_rejected() {
        let error = parse("for (x in y) { }").expect_err("should fail");
        assert_eq!(error.message, "Expected ';', 'in', or 'of' in for loop");
    }

    #[test]
    fn parses_switch_with_block_cases() {
        let statement =
            first_statement("switch (x) { case 1: { print(1); } default: { print(2); } }");
        let StmtKind::Switch { expression, cases } = statement.kind else {
            panic!("expected a switch statement");
        };
        assert!(matches!(expression.kind, ExprKind::Identifier(_)));
        assert_eq!(cases.len(), 2);
        assert!(cases[0].value.is_some());
        assert!(cases[1].value.is_none());
    }

    #[test]
    fn switch_requires_block_cases() {
        let error = parse("switch (x) { case 1: print(1); }").expect_err("should fail");
        assert_eq!(error.message, "Expected '{' before block");
    }

    #[test]
    fn parses_try_catch_finally() {
        let statement =
            first_statement("try (let c = f()) { g(); } catch (Error e) { h(); } finally { i(); }");
        let StmtKind::Try(try_statement) = statement.kind else {
            panic!("expected a try statement");
        };
        assert_eq!(try_statement.resources.len(), 1);
        assert_eq!(try_statement.catches.len(), 1);
        let catch = &try_statement.catches[0];
        assert_eq!(catch.types.as_deref(), Some("Error"));
        assert_eq!(catch.name, "e");
        assert!(try_statement.finally_body.is_some());
    }

    #[test]
    fn catch_without_parameter_binds_error() {
        let statement = first_statement("try { } catch { }");
        let StmtKind::Try(try_statement) = statement.kind else {
            panic!("expected a try statement");
        };
        let catch = &try_statement.catches[0];
        assert!(catch.types.is_none());
        assert_eq!(catch.name, "error");
    }

    #[test]
    fn catch_type_only_binds_the_type_name() {
        let statement = first_statement("try { } catch (MyError) { }");
        let StmtKind::Try(try_statement) = statement.kind else {
            panic!("expected a try statement");
        };
        let catch = &try_statement.catches[0];
        assert!(catch.types.is_none());
        assert_eq!(catch.name, "MyError");
    }

    #[test]
    fn try_needs_catch_or_finally() {
        let error = parse("try { }").expect_err("should fail");
        assert_eq!(error.message, "A try statement needs catch or finally");
    }

    #[test]
    fn return_is_rejected_outside_functions() {
        let error = parse("return 1;").expect_err("should fail");
        assert_eq!(error.message, "'return' is only valid inside a function");
    }

    #[test]
    fn parses_return_with_asi() {
        let program = parse("function f() {\n  return\n}").expect("source should parse");
        let declaration = program.declarations.into_iter().next().unwrap();
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        let StmtKind::Return(return_statement) = &function.body[0].kind else {
            panic!("expected a return, got {:?}", function.body[0].kind);
        };
        assert!(return_statement.value.is_none());
    }

    #[test]
    fn parses_break_and_continue() {
        let program = parse("while (true) { break; continue; }").expect("source should parse");
        let declaration = program.declarations.into_iter().next().unwrap();
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::While(while_statement) = statement.kind else {
            panic!("expected a while loop");
        };
        let body = &while_statement.body;
        assert!(matches!(body[0].kind, StmtKind::Break));
        assert!(matches!(body[1].kind, StmtKind::Continue));
    }

    #[test]
    fn parses_throw() {
        let statement = first_statement("throw new Error(\"x\");");
        let StmtKind::Throw { value } = statement.kind else {
            panic!("expected a throw statement");
        };
        assert!(matches!(value.kind, ExprKind::New { .. }));
    }

    #[test]
    fn throw_cannot_follow_a_line_break() {
        let error = parse("throw\n1;").expect_err("should fail");
        assert_eq!(error.message, "A line break cannot follow 'throw'");
    }

    #[test]
    fn bare_semicolon_is_a_null_expression() {
        let statement = first_statement(";");
        let StmtKind::Expression(expression) = statement.kind else {
            panic!("expected an expression statement");
        };
        assert!(matches!(
            expression.kind,
            ExprKind::Literal(LiteralValue::Null)
        ));
    }

    #[test]
    fn parses_match_statement() {
        let statement = first_statement("match x { 1 => print(1), _ => print(2) };");
        let StmtKind::Expression(expression) = statement.kind else {
            panic!("expected an expression statement");
        };
        let ExprKind::Match(match_expression) = expression.kind else {
            panic!("expected a match expression");
        };
        assert_eq!(match_expression.arms.len(), 2);
    }

    #[test]
    fn match_needs_at_least_one_arm() {
        let error = parse("match x { };").expect_err("should fail");
        assert_eq!(error.message, "A match expression needs at least one arm");
    }

    #[test]
    fn match_arms_need_commas() {
        let error = parse("match x { 1 => a 2 => b };").expect_err("should fail");
        assert_eq!(error.message, "Expected ',' between match arms");
    }

    #[test]
    fn missing_let_is_diagnosed() {
        let error = parse("int x = 1;").expect_err("should fail");
        assert_eq!(
            error.message,
            "Declarations must start with 'let' or 'const'; write 'let int x = ...'"
        );
    }

    #[test]
    fn missing_let_without_initializer_is_diagnosed() {
        let error = parse("int x;").expect_err("should fail");
        assert_eq!(
            error.message,
            "Declarations must start with 'let' or 'const'; write 'let int x;'"
        );
    }

    #[test]
    fn parses_nested_blocks() {
        let statement = first_statement("{ { print(1); } }");
        let StmtKind::Block(statements) = statement.kind else {
            panic!("expected a block");
        };
        assert_eq!(statements.len(), 1);
        assert!(matches!(statements[0].kind, StmtKind::Block(_)));
    }

    #[test]
    fn unclosed_block_reports_end_of_file() {
        let error = parse("function f() {").expect_err("should fail");
        assert_eq!(
            error.message,
            "Unexpected end of file; expected '}' to close block"
        );
    }

    #[test]
    fn parses_do_while() {
        let statement = first_statement("do print(1); while (false);");
        let StmtKind::DoWhile(do_while) = statement.kind else {
            panic!("expected a do-while loop");
        };
        assert!(matches!(do_while.condition.kind, ExprKind::Literal(_)));
        assert_eq!(do_while.body.len(), 1);
    }

    #[test]
    fn parses_variable_declarations() {
        let statement = first_statement("let int x = 1 + 2;");
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert_eq!(variable.name, "x");
        assert_eq!(variable.type_name.as_deref(), Some("int"));
        assert!(!variable.constant);
        let initializer = variable.initializer.expect("initializer");
        assert!(matches!(
            initializer.kind,
            ExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    #[test]
    fn untyped_variable_needs_an_initializer() {
        let error = parse("let x;").expect_err("should fail");
        assert_eq!(
            error.message,
            "A variable without a type needs an initial value"
        );
    }

    #[test]
    fn parses_destructuring_declaration() {
        let statement = first_statement("let [a, b] = [1, 2];");
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert!(variable.is_destructuring());
        assert_eq!(variable.name, "");
    }

    #[test]
    fn statement_level_function_keeps_async_context() {
        let program = parse("async function f() { await g(); }").expect("source should parse");
        let declaration = program.declarations.into_iter().next().unwrap();
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert!(function.is_async);
        assert!(matches!(
            function.body[0].kind,
            StmtKind::Expression(Expr {
                kind: ExprKind::Await(_),
                ..
            })
        ));
    }

    #[test]
    fn parses_resource_binding() {
        let statement = first_statement("try (let c = f()) { } catch { }");
        let StmtKind::Try(try_statement) = statement.kind else {
            panic!("expected a try statement");
        };
        let binding = &try_statement.resources[0];
        assert_eq!(binding.name, "c");
        assert!(binding.type_name.is_none());
        assert!(!binding.constant);
    }

    #[test]
    fn resource_binding_type_array_suffix_is_rejected_like_python() {
        // The reference implementation peeks past `[]` but consumes at the
        // current position, so a typed array resource always fails.
        let error = parse("try (let int[] buf = f()) { } catch { }").expect_err("should fail");
        assert_eq!(error.message, "Expected a resource name");
    }

    #[test]
    fn parses_interface_free_class_with_field() {
        let program = parse("class C { int m = 1; }").expect("source should parse");
        let declaration = program.declarations.into_iter().next().unwrap();
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        assert_eq!(class.members.len(), 1);
    }
}
