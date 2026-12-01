//! Type annotations, parsed into the canonical strings the rest of the
//! pipeline expects (`"integer"`, `"record{integer id}"`, `"string|int"`, ...).

use super::{ParseError, Parser};
use crate::lexer::{Keyword, Punct, TokenKind};

impl Parser {
    /// Parses one type annotation (guarded by the nesting budget).
    pub(crate) fn parse_type(&mut self) -> Result<String, ParseError> {
        self.nest(Self::parse_type_inner)
    }

    fn parse_type_inner(&mut self) -> Result<String, ParseError> {
        let mut type_name = if self.match_keyword(Keyword::Void) {
            "void".to_string()
        } else if self.match_keyword(Keyword::Function) {
            "Function".to_string()
        } else if matches!(
            self.peek(0).kind,
            TokenKind::Keyword(
                Keyword::Null | Keyword::NullUpper | Keyword::Undefined | Keyword::UndefinedUpper
            )
        ) {
            let keyword = self.advance();
            if matches!(
                keyword.kind,
                TokenKind::Keyword(Keyword::Null | Keyword::NullUpper)
            ) {
                "null".to_string()
            } else {
                "undefined".to_string()
            }
        } else if self.is_record_type_start() {
            self.record_type()?
        } else if self.check(TokenKind::String) {
            let token = self.advance();
            let escaped = token.value.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{escaped}\"")
        } else {
            let mut name = self.qualified_name()?;
            if self.match_punct(Punct::Lt) {
                let mut arguments = Vec::new();
                loop {
                    arguments.push(self.parse_type()?);
                    if !self.match_punct(Punct::Comma) || self.check_punct(Punct::Gt) {
                        break;
                    }
                }
                self.consume(
                    TokenKind::Punct(Punct::Gt),
                    "Expected '>' after generic types",
                )?;
                name.push('<');
                name.push_str(&arguments.join(","));
                name.push('>');
            }
            name
        };
        while self.match_punct(Punct::LBracket) {
            self.consume(
                TokenKind::Punct(Punct::RBracket),
                "Expected ']' in array type",
            )?;
            type_name.push_str("[]");
        }
        if self.match_punct(Punct::Question) {
            self.require_feature("unions", self.previous())?;
            type_name.push('?');
        }
        if self.match_punct(Punct::Pipe) {
            self.require_feature("unions", self.previous())?;
            type_name.push('|');
            type_name.push_str(&self.parse_type()?);
        }
        Ok(type_name)
    }

    /// True when the current token starts a record type: `{...}` inline or
    /// the explicit `record { ... }` spelling.
    pub(crate) fn is_record_type_start(&self) -> bool {
        (self.check(TokenKind::Identifier)
            && self.peek(0).value == "record"
            && self.peek(1).kind == TokenKind::Punct(Punct::LBrace))
            || self.check_punct(Punct::LBrace)
    }

    /// Parses a record type into its canonical `record{type name;...}` form.
    ///
    /// Accepts both the X spelling (`record{integer id; string name}`, also
    /// allowed without the `record` keyword) and TypeScript-style fields
    /// (`{ id: integer, name: string }`).
    pub(crate) fn record_type(&mut self) -> Result<String, ParseError> {
        self.require_feature("records", self.peek(0))?;
        if self.check(TokenKind::Identifier) && self.peek(0).value == "record" {
            self.advance();
        }
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' after 'record'",
        )?;
        let mut fields: Vec<String> = Vec::new();
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            match self.record_field(&mut fields) {
                Ok(()) => {}
                Err(error) => self.recover_item_error(error, start_position, true)?,
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after record type",
        )?;
        Ok(format!("record{{{}}}", fields.join(";")))
    }

    /// One `type name` / `name: type` field of a record type.
    ///
    /// The field is appended before its separator is checked, so a missing
    /// `;` still keeps the field when the parser recovers.
    fn record_field(&mut self, fields: &mut Vec<String>) -> Result<(), ParseError> {
        let mut field_type = self.parse_type()?;
        let field_name = if self.check_punct(Punct::Colon) {
            let field_name = field_type;
            self.advance();
            field_type = self.parse_type()?;
            field_name
        } else {
            self.consume(TokenKind::Identifier, "Expected record field name")?
                .value
        };
        fields.push(format!("{field_type} {field_name}"));
        if self.match_punct(Punct::Semicolon) || self.match_punct(Punct::Comma) {
            return Ok(());
        }
        if self.check_punct(Punct::RBrace) || self.line_terminator_before_current() {
            return Ok(());
        }
        Err(self.error_here("Expected ';' after record field"))
    }

    /// Parses a dotted name (`a.b.c`), with `.*` allowed as a final segment.
    pub(crate) fn qualified_name(&mut self) -> Result<String, ParseError> {
        let mut parts = vec![
            self.consume(TokenKind::Identifier, "Expected a name")?
                .value,
        ];
        while self.match_punct(Punct::Dot) {
            if self.match_punct(Punct::Star) {
                parts.push("*".to_string());
                break;
            }
            parts.push(
                self.consume(TokenKind::Identifier, "Expected name after '.'")?
                    .value,
            );
        }
        Ok(parts.join("."))
    }

    /// Parses a comma-separated type list (the `implements A, B` clause).
    pub(crate) fn parse_type_list(&mut self) -> Result<Vec<String>, ParseError> {
        let mut type_names = vec![self.parse_type()?];
        while self.match_punct(Punct::Comma) {
            if self.check_punct(Punct::LBrace) {
                break;
            }
            type_names.push(self.parse_type()?);
        }
        Ok(type_names)
    }

    /// Parses an optional `<T, U>` type-parameter list (empty when absent).
    pub(crate) fn type_parameters(&mut self) -> Result<Vec<String>, ParseError> {
        if !self.match_punct(Punct::Lt) {
            return Ok(Vec::new());
        }
        self.require_feature("generics", self.previous())?;
        let mut parameters = Vec::new();
        loop {
            parameters.push(
                self.consume(TokenKind::Identifier, "Expected a type parameter")?
                    .value,
            );
            if !self.match_punct(Punct::Comma) {
                break;
            }
        }
        self.consume(
            TokenKind::Punct(Punct::Gt),
            "Expected '>' after type parameters",
        )?;
        Ok(parameters)
    }
}
