//! The abstract syntax tree for X programs.
//!
//! The tree mirrors the language's surface structure one node per construct:
//! every [`Expr`], [`Stmt`], and [`Decl`] carries the [`Span`] it came from so
//! later stages (the compiler and the virtual machine) can point at the exact
//! source text when something goes wrong.
//!
//! Type annotations are stored as the canonical *strings* the parser
//! produces (`"integer"`, `"record{integer id}"`, `"string|int"`); the type
//! checker re-parses them, and the runtime erases them.
//!
//! Module-level bookkeeping (module tables, import bindings) is added by the
//! module loader on top of [`Program`]; single-file programs only need
//! `declarations`.

mod decl;
mod expr;
mod pattern;
mod stmt;

pub use decl::{
    ClassDecl, ClassMember, ClassMemberKind, Decl, DeclKind, EnumDecl, EnumMember, ImportDecl,
    ImportTarget, InterfaceMapEntry, Modifier, Modifiers, NamespaceDecl, TypeAliasDecl,
};
pub use expr::{
    ArrayLiteral, AssignOp, Assignment, AssignmentTarget, BinaryOp, Conditional, Expr, ExprKind,
    FunctionExpression, ImportCall, LiteralValue, MatchArm, MatchArmBody, MatchExpression,
    ObjectEntry, ObjectLiteral, OptionalChain, OptionalChainSegment, SegmentKind, TemplatePart,
    UnaryOp,
};
pub use pattern::{ObjectPatternField, Pattern};
pub use stmt::{
    CatchClause, ClassicFor, ClassicForInit, DoWhile, ForLoop, ForMode, FunctionDecl, IfStatement,
    Parameter, ResourceBinding, ReturnStatement, Stmt, StmtKind, SwitchCase, TryStatement, VarDecl,
    WhileStatement,
};

use crate::diagnostics::Span;

/// A whole parsed source file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    /// Top-level declarations and statements, in source order.
    pub declarations: Vec<Decl>,
}

impl Program {
    /// Creates a program from its top-level items.
    #[must_use]
    pub fn new(declarations: Vec<Decl>) -> Self {
        Self { declarations }
    }

    /// Convenience: a span covering the whole program (used when a diagnostic
    /// has no more specific location).
    #[must_use]
    pub fn span(&self) -> Span {
        match (self.declarations.first(), self.declarations.last()) {
            (Some(first), Some(last)) => first.span.merge(last.span),
            _ => Span::at(1, 1),
        }
    }
}
