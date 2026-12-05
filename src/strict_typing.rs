//! `[features] strict_typing` enforcement — the reference's
//! `_check_strict_typing` walk (`xlang/typecheck/checker.py`) ported onto
//! the Rust AST.
//!
//! The check runs only when the loaded configuration enables both
//! `type_checker` (the reference gates `_validate_declarations` on it) and
//! `strict_typing`; with `strict_typing = false` — the language default —
//! [`check`] returns nothing and the pipeline is untouched.
//!
//! Diagnostics carry the reference's exact message and `= help:` text and
//! are shaped as [`ErrorItem`]s so the CLI renders them through the same
//! rustc-style blocks as every other diagnostic and the playground worker
//! ships their `helps` array to `playground.js`.

use std::collections::HashSet;

use crate::api::ErrorItem;
use crate::ast::{
    ClassDecl, ClassMember, ClassMemberKind, Decl, DeclKind, FunctionDecl, Modifier, Modifiers,
    Stmt, StmtKind, VarDecl,
};
use crate::diagnostics::Span;

/// Diagnostic label for a callable, exactly as the reference's
/// `callable_kind` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Callable {
    Function,
    Method,
    Constructor,
}

impl Callable {
    /// The noun the message embeds (`Function 'x' …`, `Method 'x' …`).
    fn label(self) -> &'static str {
        match self {
            Self::Function => "Function",
            Self::Method => "Method",
            Self::Constructor => "Constructor",
        }
    }

    /// The same noun lowercased for the parameter message
    /// (`Parameter 'p' in function 'f' …`).
    fn lower(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Method => "method",
            Self::Constructor => "constructor",
        }
    }
}

/// Walk `declarations` and report every missing annotation.
///
/// `source_name` is the reference's checker-level fallback for a node with
/// no file of its own; import splicing stamps every declaration with the
/// file it was parsed from, so it only applies to hand-built programs.
#[must_use]
pub fn check(declarations: &[Decl], source_name: &str) -> Vec<ErrorItem> {
    let mut checker = Checker {
        fallback: source_name.to_string(),
        seen: HashSet::new(),
        errors: Vec::new(),
    };
    checker.declarations(declarations);
    checker.errors
}

/// One pass over a program, mirroring `_check_strict_typing` and its
/// `_check_strict_typing_declaration` / `_check_strict_typing_statement`
/// helpers.
struct Checker {
    /// File name used when a node carries none.
    fallback: String,
    /// `(message, line, column, file)` already reported — the reference's
    /// `_seen` set, so one position cannot produce the same diagnostic twice.
    seen: HashSet<(String, u32, u32, String)>,
    errors: Vec<ErrorItem>,
}

impl Checker {
    fn declarations(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            let file = declaration
                .source_name
                .clone()
                .unwrap_or_else(|| self.fallback.clone());
            let file = file.as_str();
            match &declaration.kind {
                DeclKind::Function(function) => {
                    self.function(function, declaration.span, file, None, false);
                }
                DeclKind::Class(class) => self.class(class, file),
                // Top-level statements reach the declaration walker, not the
                // statement walker: like the reference, only a function or
                // variable declaration is inspected and nothing recurses —
                // a top-level `if` block's locals are never checked.
                DeclKind::Statement(statement) => match &statement.kind {
                    StmtKind::Function(function) => {
                        self.function(function, statement.span, file, None, false);
                    }
                    StmtKind::Variable(variable) => {
                        self.variable(variable, statement.span, file, None, false);
                    }
                    _ => {}
                },
                DeclKind::Enum(_)
                | DeclKind::TypeAlias(_)
                | DeclKind::Namespace(_)
                | DeclKind::Import(_)
                | DeclKind::Package(_) => {}
            }
        }
    }

    fn class(&mut self, class: &ClassDecl, file: &str) {
        for member in &class.members {
            self.class_member(member, &class.name, class.is_interface, file);
        }
    }

    fn class_member(
        &mut self,
        member: &ClassMember,
        class_name: &str,
        is_interface: bool,
        file: &str,
    ) {
        match &member.kind {
            ClassMemberKind::Method(function) => {
                self.function(function, member.span, file, Some(class_name), is_interface);
            }
            ClassMemberKind::Field(variable) => {
                self.variable(variable, member.span, file, Some(class_name), false);
            }
            ClassMemberKind::NestedClass(nested) => self.class(nested, file),
            // Interface `key { … }` map entries are not walked by the
            // reference either.
            ClassMemberKind::MapEntry(_) => {}
        }
    }

    fn function(
        &mut self,
        function: &FunctionDecl,
        span: Span,
        file: &str,
        class_name: Option<&str>,
        is_interface: bool,
    ) {
        let kind = callable_kind(&function.name, class_name, is_interface);
        // Constructors return nothing, so the return-type rule skips them —
        // including a `void C(…)` member, which the reference still labels
        // a constructor because the member is named after its class.
        if function.return_type.is_none() && kind != Callable::Constructor {
            self.error(
                span,
                file,
                format!(
                    "{} '{}' must have an explicit return type (strict_typing enabled)",
                    kind.label(),
                    function.name
                ),
                vec![return_type_help(kind)],
            );
        }
        for parameter in &function.parameters {
            if parameter.type_name.is_none() {
                self.error(
                    span,
                    file,
                    format!(
                        "Parameter '{}' in {} '{}' must have an explicit type \
                         (strict_typing enabled)",
                        parameter.name,
                        kind.lower(),
                        function.name
                    ),
                    vec![parameter_type_help(
                        kind,
                        &function.name,
                        function.return_type.as_deref(),
                    )],
                );
            }
        }
        self.statements(&function.body, file);
    }

    fn variable(
        &mut self,
        variable: &VarDecl,
        span: Span,
        file: &str,
        class_name: Option<&str>,
        local: bool,
    ) {
        if variable.type_name.is_some() {
            return;
        }
        let label = if local {
            "Local variable".to_string()
        } else if class_name.is_none() {
            "Variable".to_string()
        } else {
            capitalize(member_noun(&variable.modifiers))
        };
        self.error(
            span,
            file,
            format!(
                "{label} '{}' must have an explicit type (strict_typing enabled)",
                variable.name
            ),
            Vec::new(),
        );
    }

    fn statements(&mut self, statements: &[Stmt], file: &str) {
        for statement in statements {
            self.statement(statement, file);
        }
    }

    fn statement(&mut self, statement: &Stmt, file: &str) {
        match &statement.kind {
            StmtKind::Block(statements) => self.statements(statements, file),
            StmtKind::If(if_statement) => {
                self.statements(&if_statement.then_branch, file);
                if let Some(else_branch) = &if_statement.else_branch {
                    match &else_branch.kind {
                        StmtKind::Block(statements) => self.statements(statements, file),
                        _ => self.statement(else_branch, file),
                    }
                }
            }
            StmtKind::While(while_statement) => self.statements(&while_statement.body, file),
            StmtKind::DoWhile(do_while) => self.statements(&do_while.body, file),
            // The `for`-of/`in` loop variable and the classic `for`
            // initializer are not declarations the reference inspects: only
            // the body's statements are walked.
            StmtKind::For(for_loop) => self.statements(&for_loop.body, file),
            StmtKind::ClassicFor(classic_for) => self.statements(&classic_for.body, file),
            StmtKind::Try(try_statement) => {
                for resource in &try_statement.resources {
                    if resource.type_name.is_none() {
                        self.error(
                            statement.span,
                            file,
                            format!(
                                "Resource variable '{}' must have an explicit type \
                                 (strict_typing enabled)",
                                resource.name
                            ),
                            Vec::new(),
                        );
                    }
                }
                self.statements(&try_statement.body, file);
                for catch in &try_statement.catches {
                    self.statements(&catch.body, file);
                }
                if let Some(finally_body) = &try_statement.finally_body {
                    self.statements(finally_body, file);
                }
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    self.statements(&case.body, file);
                }
            }
            StmtKind::Function(function) => {
                self.function(function, statement.span, file, None, false);
            }
            StmtKind::Variable(variable) => {
                self.variable(variable, statement.span, file, None, true);
            }
            // The reference also has an `elif isinstance(statement,
            // FunctionExpression)` arm here, but its parser always yields
            // `ExpressionStatement(FunctionExpression)` — a wrapper the arm
            // never matches — so no reachable program gets an
            // `in arrow function` diagnostic. Emitting one here would
            // diverge, so an expression statement is left alone.
            StmtKind::Expression(_) => {}
            StmtKind::Enum(_)
            | StmtKind::Return(_)
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Throw { .. } => {}
        }
    }

    /// Append one diagnostic, deduplicated on the reference's
    /// `(message, line, column, source_name)` key.
    fn error(&mut self, span: Span, file: &str, message: String, helps: Vec<String>) {
        let key = (
            message.clone(),
            span.start.line,
            span.start.column,
            file.to_string(),
        );
        if !self.seen.insert(key) {
            return;
        }
        // The reference underlines a node only when its last token sits on
        // the start line; a span that runs past it collapses to one caret.
        let (end_line, end_column) = if span.end.line == span.start.line {
            (Some(span.end.line), Some(span.end.column))
        } else {
            (None, None)
        };
        self.errors.push(ErrorItem {
            kind: "type",
            message,
            line: position(span.start.line),
            column: position(span.start.column),
            file: Some(file.to_string()),
            end_line,
            end_column,
            notes: Vec::new(),
            helps,
        });
    }
}

/// Reference `callable_kind`: `Function` at top level, `Constructor` for a
/// class member named after its class (or `constructor`), `Method`
/// otherwise. Interfaces never declare constructors.
fn callable_kind(name: &str, class_name: Option<&str>, is_interface: bool) -> Callable {
    let Some(class_name) = class_name else {
        return Callable::Function;
    };
    if !is_interface && (name == class_name || name == "constructor") {
        Callable::Constructor
    } else {
        Callable::Method
    }
}

/// Reference `member_noun`: how a class member variable is declared picks
/// the diagnostic noun (`property`, `static field`, …).
fn member_noun(modifiers: &Modifiers) -> &'static str {
    if modifiers.contains(&Modifier::Private) {
        "private field"
    } else if modifiers.contains(&Modifier::Protected) {
        "protected field"
    } else if modifiers.contains(&Modifier::Static) {
        "static field"
    } else {
        "property"
    }
}

/// `str.capitalize()` — first character upper, the rest lower.
fn capitalize(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => {
            first.to_uppercase().collect::<String>() + &characters.as_str().to_lowercase()
        }
        None => String::new(),
    }
}

/// Reference `_return_type_help`.
fn return_type_help(kind: Callable) -> String {
    if kind == Callable::Method {
        "add an explicit return type, e.g. `string getName()`".to_string()
    } else {
        "add an explicit return type, e.g. `int function add(int a, int b)`".to_string()
    }
}

/// Reference `_parameter_type_help`.
fn parameter_type_help(kind: Callable, name: &str, return_type: Option<&str>) -> String {
    match kind {
        Callable::Constructor => format!("type the parameter, e.g. `public {name}(int x)`"),
        Callable::Function => format!(
            "type the parameter, e.g. `{} function {name}(int xp)`",
            return_type.unwrap_or("int")
        ),
        Callable::Method => format!(
            "type the parameter, e.g. `{} {name}(int xp)`",
            return_type.unwrap_or("void")
        ),
    }
}

/// 1-based position → `Some`, `0` (never produced by the parser) → `None`.
fn position(value: u32) -> Option<u32> {
    (value > 0).then_some(value)
}
