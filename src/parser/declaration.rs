//! Declarations: packages, imports, namespaces, classes, interfaces, enums,
//! type aliases, functions, and the modifier/decorator grammar, ported from
//! the reference implementation's `_declaration` / `_parse_declaration` pair.

use super::{ParseError, Parser};
use crate::ast::{
    ClassDecl, ClassMember, ClassMemberKind, Decl, DeclKind, EnumDecl, EnumMember, Expr, ExprKind,
    FunctionDecl, ImportDecl, ImportTarget, InterfaceMapEntry, Modifier, Modifiers, NamespaceDecl,
    Parameter, Stmt, StmtKind, TypeAliasDecl, VarDecl,
};
use crate::lexer::{Keyword, Punct, TokenKind};

impl Parser {
    /// One top-level declaration, spanned from its first token (guarded by
    /// the nesting budget).  `Ok(None)` marks constructs that produce no
    /// declaration node (`package`, `export { ... }`).
    pub(crate) fn declaration(&mut self) -> Result<Option<Decl>, ParseError> {
        self.nest(|parser| {
            let start = parser.start();
            let kind = parser.parse_declaration()?;
            Ok(kind.map(|kind| Decl::new(kind, parser.finish(start))))
        })
    }

    #[allow(clippy::too_many_lines)]
    fn parse_declaration(&mut self) -> Result<Option<DeclKind>, ParseError> {
        let decorators = self.decorators()?;
        if self.match_keyword(Keyword::Package) {
            if !decorators.is_empty() {
                return Err(self.error_here("Decorators cannot be applied to package declarations"));
            }
            self.qualified_name()?;
            self.match_punct(Punct::Semicolon);
            return Ok(None);
        }
        if self.match_keyword(Keyword::Import) {
            if !decorators.is_empty() {
                return Err(self.error_here("Decorators cannot be applied to imports"));
            }
            return Ok(Some(DeclKind::Import(self.import_declaration()?)));
        }
        let exported = self.match_keyword(Keyword::Export);
        if exported && self.check_punct(Punct::LBrace) {
            self.export_specifier_declaration()?;
            return Ok(None);
        }
        if self.match_keyword(Keyword::Namespace) {
            self.require_feature("namespaces", self.previous())?;
            if !decorators.is_empty() {
                return Err(self.error_here("Decorators cannot be applied to namespaces"));
            }
            let namespace_name = self.qualified_name()?;
            self.consume(
                TokenKind::Punct(Punct::LBrace),
                "Expected '{' after namespace name",
            )?;
            let mut declarations = Vec::new();
            self.namespace_depth += 1;
            while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
                let start_position = self.position;
                match self.declaration() {
                    Ok(Some(declaration)) => declarations.push(declaration),
                    Ok(None) => {}
                    Err(error) => self.recover_item_error(error, start_position, true)?,
                }
            }
            self.namespace_depth -= 1;
            self.consume(
                TokenKind::Punct(Punct::RBrace),
                "Expected '}' after namespace declarations",
            )?;
            let mut modifiers = Modifiers::new();
            if exported {
                modifiers.insert(Modifier::Export);
            }
            return Ok(Some(DeclKind::Namespace(NamespaceDecl {
                name: namespace_name,
                declarations,
                modifiers,
            })));
        }

        let mut modifiers = self.modifiers()?;
        if modifiers.contains(&Modifier::Static) {
            return Err(self.error_here("'static' is only valid on class members"));
        }
        if modifiers.contains(&Modifier::Final) && !self.check_keyword(Keyword::Class) {
            return Err(self.error_here("'final' is supported only on class declarations"));
        }
        if exported {
            modifiers.insert(Modifier::Export);
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Class),
            TokenKind::Keyword(Keyword::Interface),
            TokenKind::Keyword(Keyword::Abstract),
        ]) {
            let token = self.previous().clone();
            self.require_feature("classes", &token)?;
            if token.kind == TokenKind::Keyword(Keyword::Interface) {
                self.require_feature("interfaces", &token)?;
            }
            if token.kind == TokenKind::Keyword(Keyword::Abstract) {
                self.consume(
                    TokenKind::Keyword(Keyword::Class),
                    "Expected 'class' after 'abstract'",
                )?;
                modifiers.insert(Modifier::Abstract);
                return Ok(Some(DeclKind::Class(self.class_declaration(
                    &modifiers,
                    false,
                    &decorators,
                )?)));
            }
            return Ok(Some(DeclKind::Class(self.class_declaration(
                &modifiers,
                token.kind == TokenKind::Keyword(Keyword::Interface),
                &decorators,
            )?)));
        }
        if self.match_keyword(Keyword::Enum) {
            self.require_feature("enums", self.previous())?;
            if !decorators.is_empty() {
                return Err(self.error_here("Enum decorators are not implemented yet"));
            }
            return Ok(Some(DeclKind::Enum(self.enum_declaration(&modifiers)?)));
        }
        if self.match_keyword(Keyword::Type) {
            if !decorators.is_empty() {
                return Err(self.error_here("Type-alias decorators are not implemented yet"));
            }
            return Ok(Some(DeclKind::TypeAlias(
                self.type_declaration(&modifiers)?,
            )));
        }

        let mut is_async = false;
        if self.match_keyword(Keyword::Async) {
            self.require_feature("async", self.previous())?;
            is_async = true;
        }
        if self.match_keyword(Keyword::Function) {
            return Ok(Some(DeclKind::Function(
                self.function_declaration(&modifiers, None, is_async, decorators)?,
            )));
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
            return Ok(Some(DeclKind::Function(self.function_declaration(
                &modifiers,
                Some(return_type),
                is_async,
                decorators,
            )?)));
        }
        if is_async {
            return Err(self.error_here("'async' must precede a function declaration"));
        }
        if self.check_keyword(Keyword::Let) || self.check_keyword(Keyword::Const) {
            if !decorators.is_empty() {
                return Err(self.error_here("Variable decorators are not implemented yet"));
            }
            let statement_start = self.start();
            let variable = self.variable_declaration(true, false, Some(&modifiers))?;
            let span = self.finish(statement_start);
            return Ok(Some(DeclKind::Statement(Stmt::new(
                StmtKind::Variable(variable),
                span,
            ))));
        }
        if !modifiers.is_empty() {
            return Err(self.error_here("Expected a declaration after modifiers"));
        }
        if exported {
            return Err(self.error_here("'export' must precede a declaration"));
        }
        if !decorators.is_empty() {
            return Err(self.error_here("Decorators must precede a declaration"));
        }
        let statement = self.statement()?;
        Ok(Some(DeclKind::Statement(statement)))
    }

    /// `import path.to.name` / `import a.{b, c as d}` / `import a.*` with an
    /// optional alias and an optional inline call.
    #[allow(clippy::too_many_lines)]
    fn import_declaration(&mut self) -> Result<ImportDecl, ParseError> {
        let import_token = self.previous().clone();
        let mut parts = vec![
            self.consume(TokenKind::Identifier, "Expected import path")?
                .value,
        ];
        let mut wildcard = false;
        while self.match_punct(Punct::Dot) {
            if self.match_punct(Punct::LBrace) {
                let mut targets = Vec::new();
                loop {
                    let imported_name = self
                        .consume(TokenKind::Identifier, "Expected imported name")?
                        .value;
                    let alias = if self.match_keyword(Keyword::As) {
                        Some(
                            self.consume(TokenKind::Identifier, "Expected import alias")?
                                .value,
                        )
                    } else {
                        None
                    };
                    let mut module_path = parts.clone();
                    module_path.push(imported_name);
                    targets.push(ImportTarget {
                        path: module_path.join("."),
                        alias,
                    });
                    if !self.match_punct(Punct::Comma) {
                        break;
                    }
                }
                self.consume(
                    TokenKind::Punct(Punct::RBrace),
                    "Expected '}' after grouped imports",
                )?;
                if self.check_punct(Punct::LParen) {
                    return Err(self.error_here(
                        "Grouped imports cannot be called; import the names first, then call them",
                    ));
                }
                self.match_punct(Punct::Semicolon);
                return Ok(ImportDecl {
                    targets,
                    wildcard: false,
                    statement: None,
                });
            }
            if self.match_punct(Punct::Star) {
                wildcard = true;
                break;
            }
            parts.push(
                self.consume(TokenKind::Identifier, "Expected name after '.'")?
                    .value,
            );
        }
        let alias = if self.match_keyword(Keyword::As) {
            Some(
                self.consume(TokenKind::Identifier, "Expected import alias")?
                    .value,
            )
        } else {
            None
        };
        let mut statement = None;
        if self.check_punct(Punct::LParen) {
            if wildcard {
                return Err(self.error_here(
                    "A wildcard import cannot be called; import the name directly, then call it",
                ));
            }
            self.advance();
            let arguments = self.arguments_after_open_paren()?;
            // `import B.greet("Maya")` binds the import and then calls it
            // right away; the call is kept as a statement so it runs in
            // statement order, after the loader has bound the module.
            let start = crate::diagnostics::Position::new(import_token.line, import_token.column);
            let span = self.finish(start);
            let call = Expr::new(
                ExprKind::ImportCall(crate::ast::ImportCall {
                    path: parts.join("."),
                    alias: alias.clone(),
                    arguments,
                }),
                span,
            );
            statement = Some(Box::new(Stmt::new(StmtKind::Expression(call), span)));
        }
        self.match_punct(Punct::Semicolon);
        if wildcard && alias.is_none() {
            let kind = self.peek(0).kind;
            if kind != TokenKind::Punct(Punct::Semicolon)
                && kind != TokenKind::Eof
                && !self.line_terminator_before_current()
            {
                return Err(self.error_here("Unexpected token after wildcard import"));
            }
        }
        Ok(ImportDecl {
            targets: vec![ImportTarget {
                path: parts.join("."),
                alias,
            }],
            wildcard,
            statement,
        })
    }

    /// `export { name, other as alias };` — the names are collected and
    /// resolved against the parsed declarations at the end of `parse`.
    fn export_specifier_declaration(&mut self) -> Result<(), ParseError> {
        if self.namespace_depth > 0 {
            return Err(self.error_here("'export { ... }' is only valid at the top level"));
        }
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' after 'export'",
        )?;
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let name_token = self.consume(TokenKind::Identifier, "Expected an exported name")?;
            let alias = if self.match_keyword(Keyword::As) {
                Some(
                    self.consume(TokenKind::Identifier, "Expected export alias")?
                        .value,
                )
            } else {
                None
            };
            let name = name_token.value.clone();
            self.pending_exports.push((name, alias, name_token));
            if !self.match_punct(Punct::Comma) {
                break;
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after export list",
        )?;
        self.consume(
            TokenKind::Punct(Punct::Semicolon),
            "Expected ';' after export list",
        )?;
        Ok(())
    }

    /// The declaration modifiers (`public`, `static`, `abstract`, ...).
    fn modifiers(&mut self) -> Result<Modifiers, ParseError> {
        let mut modifiers = Modifiers::new();
        loop {
            let modifier = match self.peek(0).kind {
                TokenKind::Keyword(Keyword::Public) => Modifier::Public,
                TokenKind::Keyword(Keyword::Private) => Modifier::Private,
                TokenKind::Keyword(Keyword::Protected) => Modifier::Protected,
                TokenKind::Keyword(Keyword::Internal) => Modifier::Internal,
                TokenKind::Keyword(Keyword::Static) => Modifier::Static,
                TokenKind::Keyword(Keyword::Virtual) => Modifier::Virtual,
                TokenKind::Keyword(Keyword::Override) => Modifier::Override,
                TokenKind::Keyword(Keyword::Abstract) => Modifier::Abstract,
                TokenKind::Keyword(Keyword::Final) => Modifier::Final,
                _ => break,
            };
            let token = self.advance();
            modifiers.insert(modifier);
            match modifier {
                Modifier::Static => self.require_feature("static_methods", &token)?,
                Modifier::Abstract => self.require_feature("classes", &token)?,
                Modifier::Public | Modifier::Private | Modifier::Protected => {
                    self.require_feature("access_modifiers", &token)?;
                }
                _ => {}
            }
        }
        Ok(modifiers)
    }

    /// The `@decorator` expressions that precede a declaration.
    fn decorators(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut decorators = Vec::new();
        while self.match_punct(Punct::At) {
            self.require_feature("decorators", self.previous())?;
            let mut parts = vec![
                self.consume(TokenKind::Identifier, "Expected decorator name")?
                    .value,
            ];
            while self.match_punct(Punct::Dot) {
                parts.push(
                    self.consume(TokenKind::Identifier, "Expected name after decorator '.'")?
                        .value,
                );
            }
            let start =
                crate::diagnostics::Position::new(self.previous().line, self.previous().column);
            let mut decorator =
                Expr::new(ExprKind::Identifier(parts[0].clone()), self.finish(start));
            for part in parts.iter().skip(1) {
                let span = self.finish(start);
                decorator = Expr::new(
                    ExprKind::Member {
                        object: Box::new(decorator),
                        name: part.clone(),
                    },
                    span,
                );
            }
            if self.match_punct(Punct::LParen) {
                let arguments = self.arguments_after_open_paren()?;
                let span = self.finish(start);
                decorator = Expr::new(
                    ExprKind::Call {
                        callee: Box::new(decorator),
                        arguments,
                        type_arguments: Vec::new(),
                    },
                    span,
                );
            }
            decorators.push(decorator);
        }
        Ok(decorators)
    }
}

impl Parser {
    /// `class C ... { ... }` / `interface I ... { ... }`.
    fn class_declaration(
        &mut self,
        modifiers: &Modifiers,
        is_interface: bool,
        decorators: &[Expr],
    ) -> Result<ClassDecl, ParseError> {
        if modifiers.contains(&Modifier::Final) && is_interface {
            return Err(self.error_here("'final' can only be applied to a class"));
        }
        if modifiers.contains(&Modifier::Final) && modifiers.contains(&Modifier::Abstract) {
            return Err(self.error_here("A class cannot be both final and abstract"));
        }
        let name = self
            .consume(TokenKind::Identifier, "Expected a type name")?
            .value;
        let generic_parameters = self.type_parameters()?;
        let parent_name = if self.match_keyword(Keyword::Extends) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let mut implemented_types = Vec::new();
        if self.match_keyword(Keyword::Implements) {
            self.require_feature("interfaces", self.previous())?;
            implemented_types = self.parse_type_list()?;
        }
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' before type body",
        )?;
        let mut members = Vec::new();
        // Every successful `class_member` counts, including nested
        // declarations crate::ast cannot store: the interface `key` checks use the
        // total, exactly like the reference implementation's `len(members)`.
        let mut member_count = 0usize;
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            match self.class_member(&name, is_interface) {
                Ok(member) => {
                    member_count += 1;
                    if let Some(member) = member {
                        members.push(member);
                    }
                }
                Err(error) => self.recover_item_error(error, start_position, true)?,
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after type body",
        )?;
        if is_interface {
            let map_entries = members
                .iter()
                .filter(|member| matches!(member.kind, ClassMemberKind::MapEntry(_)))
                .count();
            if map_entries > 1 {
                return Err(self.error_here("An interface may declare at most one 'key' entry"));
            }
            if map_entries > 0 && member_count > 1 {
                return Err(
                    self.error_here("An interface with a 'key' entry cannot declare other members")
                );
            }
        }
        Ok(ClassDecl {
            name,
            parent_name,
            modifiers: modifiers.clone(),
            is_interface,
            decorators: decorators.to_vec(),
            implemented_types,
            generic_parameters,
            members,
        })
    }

    /// One class/interface member, spanned from its first token (guarded by
    /// the nesting budget).  Nested classes are kept; nested enums are
    /// parsed and discarded.
    fn class_member(
        &mut self,
        class_name: &str,
        is_interface: bool,
    ) -> Result<Option<ClassMember>, ParseError> {
        self.nest(|parser| {
            let start = parser.start();
            let kind = parser.parse_class_member(class_name, is_interface)?;
            Ok(kind.map(|kind| ClassMember {
                kind,
                span: parser.finish(start),
            }))
        })
    }

    #[allow(clippy::too_many_lines)]
    fn parse_class_member(
        &mut self,
        class_name: &str,
        is_interface: bool,
    ) -> Result<Option<ClassMemberKind>, ParseError> {
        let decorators = self.decorators()?;
        let modifiers = self.modifiers()?;
        let visibility_count = [
            Modifier::Private,
            Modifier::Protected,
            Modifier::Public,
            Modifier::Internal,
        ]
        .iter()
        .filter(|modifier| modifiers.contains(modifier))
        .count();
        if modifiers.contains(&Modifier::Internal) {
            return Err(self.error_here(
                "'internal' access is not implemented; use public, protected, or private",
            ));
        }
        if visibility_count > 1 {
            return Err(self.error_here("A class member can have only one access modifier"));
        }
        let mut is_async = false;
        if self.match_keyword(Keyword::Async) {
            self.require_feature("async", self.previous())?;
            is_async = true;
        }
        if self.match_any(&[
            TokenKind::Keyword(Keyword::Class),
            TokenKind::Keyword(Keyword::Interface),
            TokenKind::Keyword(Keyword::Enum),
        ]) {
            let token = self.previous().clone();
            if token.kind == TokenKind::Keyword(Keyword::Enum) {
                self.require_feature("enums", &token)?;
                self.enum_declaration(&modifiers)?;
                return Ok(None);
            }
            self.require_feature("classes", &token)?;
            if token.kind == TokenKind::Keyword(Keyword::Interface) {
                self.require_feature("interfaces", &token)?;
            }
            let nested = self.class_declaration(
                &modifiers,
                token.kind == TokenKind::Keyword(Keyword::Interface),
                &decorators,
            )?;
            return Ok(Some(ClassMemberKind::NestedClass(Box::new(nested))));
        }

        if self.check(TokenKind::Identifier)
            && self.peek(0).value == class_name
            && self.peek(1).kind == TokenKind::Punct(Punct::LParen)
        {
            self.advance();
            let parameters = self.parameters()?;
            let body = self.function_body(false)?;
            if is_async {
                return Err(self.error_at(self.previous(), "Constructors cannot be async"));
            }
            return Ok(Some(ClassMemberKind::Method(FunctionDecl {
                name: class_name.to_string(),
                parameters,
                body,
                return_type: None,
                modifiers,
                generic_parameters: Vec::new(),
                is_async: false,
                decorators,
            })));
        }

        if self.is_typed_constructor(class_name) {
            let type_token = self.peek(0).clone();
            self.parse_type()?;
            self.consume(TokenKind::Identifier, "Expected a member name")?;
            let parameters = self.parameters()?;
            let body = self.function_body(false)?;
            if is_async {
                return Err(self.error_at(self.previous(), "Constructors cannot be async"));
            }
            let _ = (parameters, body);
            return Err(self.error_at(
                &type_token,
                format!("Constructor '{class_name}' must not have a return type (not even 'void')"),
            ));
        }

        let type_name = self.parse_type()?;
        let name = self
            .consume(TokenKind::Identifier, "Expected a member name")?
            .value;
        if self.check_punct(Punct::LParen) {
            let parameters = self.parameters()?;
            let declaration_only = is_interface || modifiers.contains(&Modifier::Abstract);
            let body = if is_interface {
                self.interface_member_terminator()?;
                Vec::new()
            } else if declaration_only && self.match_punct(Punct::Semicolon) {
                Vec::new()
            } else {
                self.function_body(is_async)?
            };
            return Ok(Some(ClassMemberKind::Method(FunctionDecl {
                name,
                parameters,
                body,
                return_type: Some(type_name),
                modifiers,
                generic_parameters: Vec::new(),
                is_async,
                decorators,
            })));
        }
        if is_interface && name == "key" && self.check_punct(Punct::LBrace) {
            return Ok(Some(ClassMemberKind::MapEntry(
                self.parse_interface_map_entry(type_name)?,
            )));
        }
        if !decorators.is_empty() {
            return Err(
                self.error_here("Decorators can only be applied to methods and nested classes")
            );
        }
        if self.match_punct(Punct::LBrace) {
            // Property accessor block.  The reference implementation checks
            // `_check("get")` / `_check("set")`, but `get` and `set` lex as
            // IDENTIFIER (kind is `"IDENTIFIER"`, not the spelling), so that
            // branch never fires — every token is simply consumed.
            while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
                self.advance();
            }
            self.consume(
                TokenKind::Punct(Punct::RBrace),
                "Expected '}' after property",
            )?;
            return Ok(Some(ClassMemberKind::Field(VarDecl {
                name,
                type_name: Some(type_name),
                initializer: None,
                constant: false,
                modifiers,
                pattern: None,
            })));
        }
        let initializer = if self.match_punct(Punct::Eq) {
            Some(self.expression()?)
        } else {
            None
        };
        if is_interface {
            self.interface_member_terminator()?;
        } else {
            self.consume_statement_terminator("Expected ';' after field declaration")?;
        }
        Ok(Some(ClassMemberKind::Field(VarDecl {
            name,
            type_name: Some(type_name),
            initializer,
            constant: false,
            modifiers,
            pattern: None,
        })))
    }

    /// True for `<Type> ClassName (` — a constructor written with a return
    /// type, which the language rejects after parsing it.
    fn is_typed_constructor(&self, class_name: &str) -> bool {
        if !self.check(TokenKind::Identifier) {
            return false;
        }
        if self.peek(1).kind != TokenKind::Identifier {
            return false;
        }
        if self.peek(1).value != class_name {
            return false;
        }
        self.peek(2).kind == TokenKind::Punct(Punct::LParen)
    }

    /// `,` / `;` / `}` / line break after an interface member.
    fn interface_member_terminator(&mut self) -> Result<(), ParseError> {
        if self.match_punct(Punct::Comma) || self.match_punct(Punct::Semicolon) {
            return Ok(());
        }
        if self.check_punct(Punct::RBrace)
            || self.check(TokenKind::Eof)
            || self.line_terminator_before_current()
        {
            return Ok(());
        }
        Err(self.error_here("Expected ',' or ';' after interface member"))
    }

    /// `keyType key { field declarations }` inside an interface.
    ///
    /// `key` is a contextual keyword here (it stays a normal identifier
    /// everywhere else — a field simply named `key` still parses when no
    /// `{` follows).
    fn parse_interface_map_entry(
        &mut self,
        key_type: String,
    ) -> Result<InterfaceMapEntry, ParseError> {
        self.consume(TokenKind::Punct(Punct::LBrace), "Expected '{' after 'key'")?;
        let mut members: Vec<VarDecl> = Vec::new();
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            let member = self.class_member("", true)?;
            let Some(ClassMemberKind::Field(variable)) = member.map(|member| member.kind) else {
                let error = self.error_here("A 'key' entry may only declare fields");
                self.recover_item_error(error, start_position, true)?;
                continue;
            };
            if variable.initializer.is_some() {
                return Err(self.error_here("A 'key' entry field cannot have an initializer"));
            }
            members.push(variable);
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after key entry",
        )?;
        if members.is_empty() {
            return Err(self.error_here("A 'key' entry must declare at least one field"));
        }
        Ok(InterfaceMapEntry { key_type, members })
    }

    /// `enum Name { A, B = 2 }`.
    pub(crate) fn enum_declaration(
        &mut self,
        modifiers: &Modifiers,
    ) -> Result<EnumDecl, ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "Expected enum name")?
            .value;
        self.consume(
            TokenKind::Punct(Punct::LBrace),
            "Expected '{' before enum members",
        )?;
        let mut members = Vec::new();
        while !self.check_punct(Punct::RBrace) && !self.check(TokenKind::Eof) {
            let start_position = self.position;
            if let Err(error) = self.enum_member(&mut members) {
                self.recover_item_error(error, start_position, true)?;
            }
        }
        self.consume(
            TokenKind::Punct(Punct::RBrace),
            "Expected '}' after enum members",
        )?;
        Ok(EnumDecl {
            name,
            members,
            modifiers: modifiers.clone(),
        })
    }

    /// One `Name[, | = value]` member; the member is appended before its
    /// separator is checked so a missing `,` still keeps it on recovery.
    fn enum_member(&mut self, members: &mut Vec<EnumMember>) -> Result<(), ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "Expected enum member name")?
            .value;
        let value = if self.match_punct(Punct::Eq) {
            Some(self.expression()?)
        } else {
            None
        };
        members.push(EnumMember { name, value });
        if !self.match_punct(Punct::Comma) && !self.check_punct(Punct::RBrace) {
            return Err(self.error_here("Expected ',' or '}' after enum member"));
        }
        Ok(())
    }

    /// `type Name = SomeType;`.
    fn type_declaration(&mut self, modifiers: &Modifiers) -> Result<TypeAliasDecl, ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "Expected type alias name")?
            .value;
        self.consume(
            TokenKind::Punct(Punct::Eq),
            "Expected '=' after type alias name",
        )?;
        let type_name = if self.check_punct(Punct::LBrace) {
            // Inline record alias — both `{a: integer}` and `{integer a}` work.
            self.record_type()?
        } else {
            self.parse_type()?
        };
        self.match_punct(Punct::Semicolon);
        Ok(TypeAliasDecl {
            name,
            type_name,
            modifiers: modifiers.clone(),
        })
    }

    /// `function name<T>(params): T { ... }` (also used for methods via
    /// `parse_class_member`).
    pub(crate) fn function_declaration(
        &mut self,
        modifiers: &Modifiers,
        return_type: Option<String>,
        is_async: bool,
        decorators: Vec<Expr>,
    ) -> Result<FunctionDecl, ParseError> {
        let generic_parameters = self.type_parameters()?;
        let return_type = if !generic_parameters.is_empty() && return_type.is_none() {
            Some(self.parse_type()?)
        } else {
            return_type
        };
        let name = self
            .consume(TokenKind::Identifier, "Expected function name")?
            .value;
        let parameters = self.parameters()?;
        let body = self.function_body(is_async)?;
        Ok(FunctionDecl {
            name,
            parameters,
            body,
            return_type,
            modifiers: modifiers.clone(),
            generic_parameters,
            is_async,
            decorators,
        })
    }

    /// The statements of a function body, with the async/function-depth
    /// context set for the duration (restored even when the body fails).
    pub(crate) fn function_body(&mut self, is_async: bool) -> Result<Vec<Stmt>, ParseError> {
        let previous_async = self.in_async_function;
        let previous_depth = self.function_depth;
        self.in_async_function = is_async;
        self.function_depth = previous_depth + 1;
        let result = self.block();
        self.in_async_function = previous_async;
        self.function_depth = previous_depth;
        result
    }

    /// `( parameters )` — the parentheses included.
    fn parameters(&mut self) -> Result<Vec<Parameter>, ParseError> {
        self.consume(
            TokenKind::Punct(Punct::LParen),
            "Expected '(' before parameters",
        )?;
        let parameters = self.parameter_list()?;
        self.consume(
            TokenKind::Punct(Punct::RParen),
            "Expected ')' after parameters",
        )?;
        Ok(parameters)
    }

    /// The parameters between `(` and `)` (the parentheses are left for the
    /// caller, matching the reference implementation's `_parameter_list`).
    pub(crate) fn parameter_list(&mut self) -> Result<Vec<Parameter>, ParseError> {
        let mut parameters = Vec::new();
        let mut optional_parameter_seen = false;
        if self.check_punct(Punct::RParen) {
            return Ok(parameters);
        }
        loop {
            let first = self.parse_type()?;
            let is_rest = self.match_punct(Punct::Spread);
            if is_rest {
                let dots = self.previous().clone();
                self.require_feature("spread", &dots)?;
            }
            let mut type_name = Some(first);
            let name = if self.check(TokenKind::Identifier) {
                self.advance().value
            } else if is_rest {
                return Err(self.error_here("Expected a name after rest parameter type"));
            } else {
                // Shorthand `f(int)` binds the type name itself.
                type_name.take().expect("type name was just parsed")
            };
            let has_default = self.match_punct(Punct::Eq);
            if is_rest && has_default {
                return Err(self.error_here("Rest parameters cannot have default values"));
            }
            let default_value = if has_default {
                Some(self.expression()?)
            } else {
                None
            };
            let optional_parameter =
                has_default || type_name.as_ref().is_some_and(|name| name.ends_with('?'));
            if optional_parameter_seen && !(optional_parameter || is_rest) {
                return Err(
                    self.error_here("Required parameters cannot follow optional parameters")
                );
            }
            optional_parameter_seen = optional_parameter_seen || optional_parameter;
            parameters.push(Parameter {
                name,
                type_name,
                is_rest,
                default_value,
            });
            if is_rest && !self.check_punct(Punct::RParen) {
                return Err(self.error_here("Rest parameter must be last"));
            }
            if !self.match_punct(Punct::Comma) || self.check_punct(Punct::RParen) {
                break;
            }
        }
        Ok(parameters)
    }

    /// `let` / `const` declaration (the keyword is consumed here).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn variable_declaration(
        &mut self,
        require_semicolon: bool,
        allow_uninitialized: bool,
        modifiers: Option<&Modifiers>,
    ) -> Result<VarDecl, ParseError> {
        let modifiers = modifiers.cloned().unwrap_or_default();
        let constant = if self.match_keyword(Keyword::Const) {
            true
        } else {
            self.consume(
                TokenKind::Keyword(Keyword::Let),
                "Expected 'let' or 'const'",
            )?;
            false
        };
        if self.check_punct(Punct::LBracket) || self.check_punct(Punct::LBrace) {
            self.require_feature("destructuring", self.peek(0))?;
            let pattern = self.binding_pattern()?;
            let initializer = if self.match_punct(Punct::Eq) {
                Some(self.expression()?)
            } else {
                None
            };
            if initializer.is_none() && !allow_uninitialized {
                return Err(self.error_here("A destructuring declaration needs an initial value"));
            }
            if require_semicolon {
                self.consume_statement_terminator("Expected ';' after variable declaration")?;
            }
            return Ok(VarDecl {
                name: String::new(),
                type_name: None,
                initializer,
                constant,
                modifiers,
                pattern: Some(pattern),
            });
        }
        if self.is_record_type_start() {
            let record_type = self.record_type()?;
            let name = self
                .consume(TokenKind::Identifier, "Expected variable name")?
                .value;
            let initializer = if self.match_punct(Punct::Eq) {
                Some(self.expression()?)
            } else {
                None
            };
            if initializer.is_none() && !allow_uninitialized {
                return Err(self.error_here("A variable without a type needs an initial value"));
            }
            if require_semicolon {
                self.consume_statement_terminator("Expected ';' after variable declaration")?;
            }
            return Ok(VarDecl {
                name,
                type_name: Some(record_type),
                initializer,
                constant,
                modifiers,
                pattern: None,
            });
        }
        // The first token is a type name, a variable name, or the `function`
        // keyword (`let function = ...` binds a variable named `function`).
        let first = if self.check_keyword(Keyword::Function) {
            self.advance()
        } else {
            self.consume(TokenKind::Identifier, "Expected variable name or type")?
        };
        if self.match_punct(Punct::Colon) {
            let type_name = self.parse_type()?;
            let name = first.value;
            let initializer = if self.match_punct(Punct::Eq) {
                Some(self.expression()?)
            } else {
                None
            };
            if initializer.is_none() && !allow_uninitialized {
                return Err(self.error_here("A variable without a type needs an initial value"));
            }
            if require_semicolon {
                self.consume_statement_terminator("Expected ';' after variable declaration")?;
            }
            return Ok(VarDecl {
                name,
                type_name: Some(type_name),
                initializer,
                constant,
                modifiers,
                pattern: None,
            });
        }
        let mut type_suffix = String::new();
        let mut type_name_parts = vec![first.value];
        while self.match_punct(Punct::Dot) {
            type_name_parts.push(
                self.consume(TokenKind::Identifier, "Expected type name after '.'")?
                    .value,
            );
        }
        if self.match_punct(Punct::Lt) {
            let mut type_arguments = vec![self.parse_type()?];
            while self.match_punct(Punct::Comma) {
                if self.check_punct(Punct::Gt) {
                    break;
                }
                type_arguments.push(self.parse_type()?);
            }
            self.consume(
                TokenKind::Punct(Punct::Gt),
                "Expected '>' after generic type arguments",
            )?;
            type_suffix.push('<');
            type_suffix.push_str(&type_arguments.join(","));
            type_suffix.push('>');
        }
        while self.match_punct(Punct::LBracket) {
            self.consume(
                TokenKind::Punct(Punct::RBracket),
                "Expected ']' in array type",
            )?;
            type_suffix.push_str("[]");
        }
        if self.match_punct(Punct::Question) {
            self.require_feature("unions", self.previous())?;
            type_suffix.push('?');
        }
        if self.match_punct(Punct::Pipe) {
            self.require_feature("unions", self.previous())?;
            type_suffix.push('|');
            type_suffix.push_str(&self.parse_type()?);
        }
        let mut type_name = None;
        let mut name = type_name_parts.join(".");
        if self.check(TokenKind::Identifier) {
            type_name = Some(format!("{name}{type_suffix}"));
            name = self.advance().value;
            while self.match_punct(Punct::LBracket) {
                self.consume(
                    TokenKind::Punct(Punct::RBracket),
                    "Expected ']' in array type",
                )?;
                type_name.as_mut().expect("type set above").push_str("[]");
            }
            if self.match_punct(Punct::Question) {
                self.require_feature("unions", self.previous())?;
                type_name.as_mut().expect("type set above").push('?');
            }
        }
        let initializer = if self.match_punct(Punct::Eq) {
            Some(self.expression()?)
        } else {
            None
        };
        if initializer.is_none() && type_name.is_none() && !allow_uninitialized {
            return Err(self.error_here("A variable without a type needs an initial value"));
        }
        if require_semicolon {
            self.consume_statement_terminator("Expected ';' after variable declaration")?;
        }
        Ok(VarDecl {
            name,
            type_name,
            initializer,
            constant,
            modifiers,
            pattern: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ParserOptions, parse_str};
    use super::*;
    use crate::ast::DeclKind;

    fn parse(source: &str) -> Result<crate::ast::Program, ParseError> {
        parse_str(source, ParserOptions::default())
    }

    fn first_decl(source: &str) -> Decl {
        parse(source)
            .expect("source should parse")
            .declarations
            .into_iter()
            .next()
            .expect("one declaration")
    }

    #[test]
    fn parses_function_declaration() {
        let declaration = first_decl("function add(int a, int b) { return a + b; }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert_eq!(function.name, "add");
        assert_eq!(function.parameters.len(), 2);
        assert_eq!(function.parameters[0].name, "a");
        assert_eq!(function.parameters[0].type_name.as_deref(), Some("int"));
        assert_eq!(function.return_type, None);
        assert!(!function.is_async);
    }

    #[test]
    fn parses_typed_function() {
        let declaration = first_decl("int function f() { return 1; }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert_eq!(function.return_type.as_deref(), Some("int"));
    }

    #[test]
    fn parses_generic_function() {
        let declaration = first_decl("function<T> T id(T x) { return x; }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert_eq!(function.generic_parameters, vec!["T"]);
        assert_eq!(function.return_type.as_deref(), Some("T"));
    }

    #[test]
    fn generic_function_without_return_type_is_rejected() {
        let error = parse("function id<T>(int x) { }").expect_err("should fail");
        assert_eq!(error.message, "Expected '(' before parameters");
    }

    #[test]
    fn parses_class_with_members() {
        let declaration = first_decl("class C extends D implements I { int m = 1; void f() { } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        assert_eq!(class.name, "C");
        assert_eq!(class.parent_name.as_deref(), Some("D"));
        assert_eq!(class.implemented_types, vec!["I"]);
        assert_eq!(class.members.len(), 2);
    }

    #[test]
    fn parses_interface() {
        let declaration = first_decl("interface I { int a; void m(); }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected an interface");
        };
        assert!(class.is_interface);
        assert_eq!(class.members.len(), 2);
    }

    #[test]
    fn interface_method_declaration_needs_terminator() {
        let error = parse("interface I { int m() int a; }").expect_err("should fail");
        assert_eq!(error.message, "Expected ',' or ';' after interface member");
    }

    #[test]
    fn abstract_method_without_body_needs_semicolon() {
        let error = parse("class C { abstract int m() }").expect_err("should fail");
        assert_eq!(error.message, "Expected '{' before block");
        let declaration = first_decl("class C { abstract int m(); }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        assert!(matches!(class.members[0].kind, ClassMemberKind::Method(_)));
    }

    #[test]
    fn regular_method_without_body_is_rejected() {
        let error = parse("class C { int m(); }").expect_err("should fail");
        assert_eq!(error.message, "Expected '{' before block");
    }

    #[test]
    fn parses_constructor() {
        let declaration = first_decl("class C { C(int x) { } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        let ClassMemberKind::Method(method) = &class.members[0].kind else {
            panic!("expected a method");
        };
        assert_eq!(method.name, "C");
        assert_eq!(method.return_type, None);
    }

    #[test]
    fn typed_constructor_is_rejected_after_parsing() {
        let error = parse("class A { int A(int x) { return x; } }").expect_err("should fail");
        assert_eq!(
            error.message,
            "Constructor 'A' must not have a return type (not even 'void')"
        );
    }

    #[test]
    fn async_constructor_is_rejected() {
        let error = parse("class A { async A(int x) { } }").expect_err("should fail");
        assert_eq!(error.message, "Constructors cannot be async");
    }

    #[test]
    fn void_returning_method_named_like_class_is_a_method() {
        let declaration = first_decl("class A { void A(int x) { } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        let ClassMemberKind::Method(method) = &class.members[0].kind else {
            panic!("expected a method");
        };
        assert_eq!(method.name, "A");
        assert_eq!(method.return_type.as_deref(), Some("void"));
    }

    #[test]
    fn parses_enum() {
        let declaration = first_decl("enum E { A, B = 2 }");
        let DeclKind::Enum(item) = declaration.kind else {
            panic!("expected an enum");
        };
        assert_eq!(item.name, "E");
        assert_eq!(item.members.len(), 2);
        assert!(item.members[0].value.is_none());
        assert!(item.members[1].value.is_some());
    }

    #[test]
    fn enum_members_need_separators() {
        let error = parse("enum E { A B }").expect_err("should fail");
        assert_eq!(error.message, "Expected ',' or '}' after enum member");
    }

    #[test]
    fn parses_type_alias() {
        let declaration = first_decl("type T = int;");
        let DeclKind::TypeAlias(alias) = declaration.kind else {
            panic!("expected a type alias");
        };
        assert_eq!(alias.name, "T");
        assert_eq!(alias.type_name, "int");
    }

    #[test]
    fn parses_record_type_alias() {
        let declaration = first_decl("type T = { a: int };");
        let DeclKind::TypeAlias(alias) = declaration.kind else {
            panic!("expected a type alias");
        };
        assert_eq!(alias.type_name, "record{int a}");
    }

    #[test]
    fn parses_namespace() {
        let declaration = first_decl("namespace N { function f() { } }");
        let DeclKind::Namespace(namespace) = declaration.kind else {
            panic!("expected a namespace");
        };
        assert_eq!(namespace.name, "N");
        assert_eq!(namespace.declarations.len(), 1);
    }

    #[test]
    fn parses_export_namespace() {
        let declaration = first_decl("export namespace N { }");
        let DeclKind::Namespace(namespace) = declaration.kind else {
            panic!("expected a namespace");
        };
        assert!(namespace.modifiers.contains(&Modifier::Export));
    }

    #[test]
    fn public_namespace_is_rejected() {
        let error = parse("public namespace N {}").expect_err("should fail");
        assert_eq!(error.message, "Expected a declaration after modifiers");
    }

    #[test]
    fn static_namespace_is_rejected() {
        let error = parse("static namespace N {}").expect_err("should fail");
        assert_eq!(error.message, "'static' is only valid on class members");
    }

    #[test]
    fn export_must_precede_declaration() {
        let error = parse("export foo();").expect_err("should fail");
        assert_eq!(error.message, "Expected a declaration after modifiers");
    }

    #[test]
    fn decorators_must_precede_declaration() {
        let error = parse("@dec foo();").expect_err("should fail");
        assert_eq!(error.message, "Decorators must precede a declaration");
    }

    #[test]
    fn parses_package() {
        let program = parse("package examples.queue;").expect("source should parse");
        assert_eq!(program.declarations, [] as [crate::ast::Decl; 0]);
    }

    #[test]
    fn parses_import() {
        let declaration = first_decl("import a.b.c;");
        let DeclKind::Import(import) = declaration.kind else {
            panic!("expected an import");
        };
        assert_eq!(import.targets[0].path, "a.b.c");
        assert!(!import.wildcard);
    }

    #[test]
    fn parses_grouped_import() {
        let declaration = first_decl("import a.{b, c as d};");
        let DeclKind::Import(import) = declaration.kind else {
            panic!("expected an import");
        };
        assert_eq!(import.targets.len(), 2);
        assert_eq!(import.targets[1].alias.as_deref(), Some("d"));
    }

    #[test]
    fn wildcard_import_call_is_rejected() {
        let error = parse("import a.*()").expect_err("should fail");
        assert_eq!(
            error.message,
            "A wildcard import cannot be called; import the name directly, then call it"
        );
    }

    #[test]
    fn grouped_import_call_is_rejected() {
        let error = parse("import a.{b}()").expect_err("should fail");
        assert_eq!(
            error.message,
            "Grouped imports cannot be called; import the names first, then call them"
        );
    }

    #[test]
    fn unexpected_token_after_wildcard_import() {
        let error = parse("import a.* foo").expect_err("should fail");
        assert_eq!(error.message, "Unexpected token after wildcard import");
    }

    #[test]
    fn parses_export_specifier() {
        let program = parse("function f() { }\nexport { f };").expect("source should parse");
        assert_eq!(program.declarations.len(), 1);
        let DeclKind::Function(function) = &program.declarations[0].kind else {
            panic!("expected a function");
        };
        assert!(function.modifiers.contains(&Modifier::Export));
    }

    #[test]
    fn export_specifier_requires_semicolon() {
        let error = parse("function f() { }\nexport { f }").expect_err("should fail");
        assert_eq!(error.message, "Expected ';' after export list");
    }

    #[test]
    fn export_specifier_inside_namespace_is_rejected() {
        let error = parse("namespace N { export { f }; }").expect_err("should fail");
        assert_eq!(
            error.message,
            "'export { ... }' is only valid at the top level"
        );
    }

    #[test]
    fn unknown_export_name_is_reported() {
        let error = parse("export { nope };").expect_err("should fail");
        assert_eq!(
            error.message,
            "Cannot export 'nope': no declaration named 'nope'"
        );
    }

    #[test]
    fn final_on_interface_is_rejected() {
        let error = parse("final interface I {}").expect_err("should fail");
        assert_eq!(
            error.message,
            "'final' is supported only on class declarations"
        );
    }

    #[test]
    fn final_and_abstract_conflict() {
        let error = parse("final abstract class C {}").expect_err("should fail");
        assert_eq!(error.message, "A class cannot be both final and abstract");
        let error = parse("abstract final class C {}").expect_err("should fail");
        assert_eq!(error.message, "A class cannot be both final and abstract");
    }

    #[test]
    fn nested_final_interface_is_rejected() {
        let error = parse("class C { final interface I {} }").expect_err("should fail");
        assert_eq!(error.message, "'final' can only be applied to a class");
    }

    #[test]
    fn nested_final_class_is_kept_and_enum_is_discarded() {
        let declaration = first_decl("class C { final class D { } final enum E { A } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        assert_eq!(class.members.len(), 1);
        let ClassMemberKind::NestedClass(nested) = &class.members[0].kind else {
            panic!("expected a nested class");
        };
        assert_eq!(nested.name, "D");
    }

    #[test]
    fn interface_key_entry() {
        let declaration = first_decl("interface I { int key { int a; int b; } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected an interface");
        };
        let ClassMemberKind::MapEntry(entry) = &class.members[0].kind else {
            panic!("expected a map entry");
        };
        assert_eq!(entry.key_type, "int");
        assert_eq!(entry.members.len(), 2);
    }

    #[test]
    fn interface_key_entry_cannot_have_siblings() {
        let error = parse("interface I { int key { int a; } int x; }").expect_err("should fail");
        assert_eq!(
            error.message,
            "An interface with a 'key' entry cannot declare other members"
        );
    }

    #[test]
    fn interface_key_entry_must_declare_fields() {
        let error = parse("interface I { int key { } }").expect_err("should fail");
        assert_eq!(
            error.message,
            "A 'key' entry must declare at least one field"
        );
    }

    #[test]
    fn interface_key_field_cannot_have_initializer() {
        let error = parse("interface I { int key { int a = 1; } }").expect_err("should fail");
        assert_eq!(
            error.message,
            "A 'key' entry field cannot have an initializer"
        );
    }

    #[test]
    fn interface_key_entry_rejects_methods() {
        // A terminated method parses as a FunctionDeclaration; the map entry
        // then rejects it.  (An unterminated `void m() { }` fails earlier in
        // the interface-member terminator, matching Python.)
        let error = parse("interface I { int key { void m(); } }").expect_err("should fail");
        assert_eq!(error.message, "A 'key' entry may only declare fields");
    }

    #[test]
    fn multiple_key_entries_are_rejected() {
        let error = parse("interface I { int key { int a; } int key { int b; } }")
            .expect_err("should fail");
        assert_eq!(
            error.message,
            "An interface may declare at most one 'key' entry"
        );
    }

    #[test]
    fn internal_access_is_rejected() {
        let error = parse("class C { internal int m; }").expect_err("should fail");
        assert_eq!(
            error.message,
            "'internal' access is not implemented; use public, protected, or private"
        );
    }

    #[test]
    fn only_one_access_modifier() {
        let error = parse("class C { public private int m; }").expect_err("should fail");
        assert_eq!(
            error.message,
            "A class member can have only one access modifier"
        );
    }

    #[test]
    fn decorators_on_fields_are_rejected() {
        let error = parse("class C { @dec int m; }").expect_err("should fail");
        assert_eq!(
            error.message,
            "Decorators can only be applied to methods and nested classes"
        );
    }

    #[test]
    fn decorators_on_methods_are_accepted() {
        let declaration = first_decl("class C { @dec int m() { } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        let ClassMemberKind::Method(method) = &class.members[0].kind else {
            panic!("expected a method");
        };
        assert_eq!(method.decorators.len(), 1);
    }

    #[test]
    fn parses_variable_at_top_level() {
        let declaration = first_decl("let int x = 1;");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert_eq!(variable.name, "x");
        assert_eq!(variable.type_name.as_deref(), Some("int"));
    }

    #[test]
    fn parses_const_variable() {
        let declaration = first_decl("const x = 1;");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert!(variable.constant);
    }

    #[test]
    fn export_variable_gets_export_modifier() {
        let declaration = first_decl("export let x = 1;");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert!(variable.modifiers.contains(&Modifier::Export));
    }

    #[test]
    fn parses_typed_variable_with_colon() {
        let declaration = first_decl("let x: int = 1;");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert_eq!(variable.type_name.as_deref(), Some("int"));
    }

    #[test]
    fn parses_array_suffixed_variable() {
        let declaration = first_decl("let int[] x = [];");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert_eq!(variable.type_name.as_deref(), Some("int[]"));
        assert_eq!(variable.name, "x");
    }

    #[test]
    fn parses_function_named_variable() {
        let declaration = first_decl("let function = 1;");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Variable(variable) = statement.kind else {
            panic!("expected a variable declaration");
        };
        assert_eq!(variable.name, "function");
    }

    #[test]
    fn untyped_top_level_variable_needs_initializer() {
        let error = parse("let x;").expect_err("should fail");
        assert_eq!(
            error.message,
            "A variable without a type needs an initial value"
        );
    }

    #[test]
    fn parses_shorthand_parameter() {
        let declaration = first_decl("function f(int) { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert_eq!(function.parameters[0].name, "int");
        assert_eq!(function.parameters[0].type_name, None);
    }

    #[test]
    fn rest_parameter_must_be_last() {
        let error = parse("function f(int... rest, int b) { }").expect_err("should fail");
        assert_eq!(error.message, "Rest parameter must be last");
    }

    #[test]
    fn required_cannot_follow_optional() {
        let error = parse("function f(int? a, int b) { }").expect_err("should fail");
        assert_eq!(
            error.message,
            "Required parameters cannot follow optional parameters"
        );
    }

    #[test]
    fn rest_parameter_cannot_have_default() {
        let error = parse("function f(int... rest = 1) { }").expect_err("should fail");
        assert_eq!(error.message, "Rest parameters cannot have default values");
    }

    #[test]
    fn parses_default_parameter() {
        let declaration = first_decl("function f(int a = 1) { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert!(function.parameters[0].has_default());
    }

    #[test]
    fn async_must_precede_function() {
        let error = parse("async let x = 1;").expect_err("should fail");
        assert_eq!(error.message, "'async' must precede a function declaration");
        let error = parse("async foo();").expect_err("should fail");
        assert_eq!(error.message, "'async' must precede a function declaration");
    }

    #[test]
    fn parses_async_function() {
        let declaration = first_decl("async function f() { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert!(function.is_async);
    }

    #[test]
    fn parses_decorated_declaration() {
        let declaration = first_decl("@dec function f() { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert_eq!(function.decorators.len(), 1);
    }

    #[test]
    fn parses_qualified_decorator() {
        let declaration = first_decl("@a.b function f() { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert!(matches!(
            function.decorators[0].kind,
            ExprKind::Member { .. }
        ));
    }

    #[test]
    fn parses_called_decorator() {
        let declaration = first_decl("@dec(1) function f() { }");
        let DeclKind::Function(function) = declaration.kind else {
            panic!("expected a function");
        };
        assert!(matches!(function.decorators[0].kind, ExprKind::Call { .. }));
    }

    #[test]
    fn statement_position_function_is_a_statement() {
        // Inside a block, `function f() {}` is a statement, not a top-level
        // declaration node — but at top level it still becomes DeclKind::Function
        // through the declaration path.
        let declaration = first_decl("{ function f() { } }");
        let DeclKind::Statement(statement) = declaration.kind else {
            panic!("expected a statement");
        };
        let StmtKind::Block(statements) = statement.kind else {
            panic!("expected a block");
        };
        assert!(matches!(statements[0].kind, StmtKind::Function(_)));
    }

    #[test]
    fn property_block_parses_as_field() {
        let declaration = first_decl("class C { int m { get; set; } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        let ClassMemberKind::Field(field) = &class.members[0].kind else {
            panic!("expected a field");
        };
        assert_eq!(field.name, "m");
        assert!(field.initializer.is_none());
    }

    #[test]
    fn parses_static_member() {
        let declaration = first_decl("class C { static int m() { } }");
        let DeclKind::Class(class) = declaration.kind else {
            panic!("expected a class");
        };
        let ClassMemberKind::Method(method) = &class.members[0].kind else {
            panic!("expected a method");
        };
        assert!(method.modifiers.contains(&Modifier::Static));
    }
}
