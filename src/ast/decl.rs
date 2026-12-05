//! Declarations: named, usually hoisted constructs and the top-level items
//! a program is made of.

use super::expr::Expr;
use super::stmt::{FunctionDecl, Stmt, VarDecl};
use crate::diagnostics::Span;
use std::collections::BTreeSet;

/// A top-level (or namespace-level) item with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    pub kind: DeclKind,
    pub span: Span,
    /// File this declaration was parsed from (the loader's file name).
    ///
    /// Import splicing merges declarations from many files into one
    /// program; this field keeps their file identity so compile and
    /// runtime diagnostics name the file the code was written in.
    pub source_name: Option<String>,
}

impl Decl {
    /// Wraps a kind in a spanned declaration.
    #[must_use]
    pub fn new(kind: DeclKind, span: Span) -> Self {
        Self {
            kind,
            span,
            source_name: None,
        }
    }

    /// The declaration's modifiers, when its kind can carry any
    /// (functions, classes, enums, type aliases, namespaces, and the
    /// variable/function statements nested in `DeclKind::Statement`).
    pub fn modifiers_mut(&mut self) -> Option<&mut Modifiers> {
        Some(match &mut self.kind {
            DeclKind::Function(function) => &mut function.modifiers,
            DeclKind::Class(class) => &mut class.modifiers,
            DeclKind::Enum(item) => &mut item.modifiers,
            DeclKind::TypeAlias(alias) => &mut alias.modifiers,
            DeclKind::Namespace(namespace) => &mut namespace.modifiers,
            DeclKind::Statement(statement) => match &mut statement.kind {
                super::stmt::StmtKind::Variable(variable) => &mut variable.modifiers,
                super::stmt::StmtKind::Function(function) => &mut function.modifiers,
                _ => return None,
            },
            DeclKind::Import(_) | DeclKind::Package(_) => return None,
        })
    }
}

/// What a top-level item is.
///
/// The variants differ in size; boxing them all would add an allocation and
/// a pointer chase to every node for no measured gain (the tree is walked
/// once per stage), so the enum stays unboxed.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum DeclKind {
    /// `function f() {}`
    Function(FunctionDecl),
    /// `class C {}` (with `is_interface` set for `interface I {}`).
    Class(ClassDecl),
    /// `enum E { A, B }`
    Enum(EnumDecl),
    /// `type Name = SomeType;`
    TypeAlias(TypeAliasDecl),
    /// `namespace N { ... }`
    Namespace(NamespaceDecl),
    /// `import a.b.c`
    Import(ImportDecl),
    /// `package a.b.c;` — parsed and ignored by the runtime, kept for tooling.
    Package(String),
    /// Any other top-level statement (`print("hi")`, `let x = 1`, ...).
    Statement(Stmt),
}

/// A declaration inside a class or interface body.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassMember {
    pub kind: ClassMemberKind,
    pub span: Span,
}

/// What a class member is.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassMemberKind {
    /// A field: `let name: string = "";` (or a bare interface field).
    Field(VarDecl),
    /// A method (constructors are methods named by the language).
    Method(FunctionDecl),
    /// An interface map entry: `string key { fields }`.
    MapEntry(InterfaceMapEntry),
    /// A class (or interface) declared inside a class body.
    NestedClass(Box<ClassDecl>),
}

/// A `keyType key { fields }` entry inside an interface — a map type whose
/// keys fit `key_type` and whose values are shaped like `members`.
#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceMapEntry {
    pub key_type: String,
    pub members: Vec<VarDecl>,
}

/// `class C extends P implements I, J { ... }` and `interface I { ... }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDecl {
    pub name: String,
    /// `extends Parent`.
    pub parent_name: Option<String>,
    pub modifiers: Modifiers,
    /// True for `interface`; interfaces declare types, not runtime classes.
    pub is_interface: bool,
    /// `@decorator` expressions applied to the class, in source order.
    pub decorators: Vec<Expr>,
    /// `implements A, B`.
    pub implemented_types: Vec<String>,
    /// `<T, U>` type parameter names.
    pub generic_parameters: Vec<String>,
    pub members: Vec<ClassMember>,
}

/// `enum Color { Red, Green = 2 }`.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub members: Vec<EnumMember>,
    pub modifiers: Modifiers,
}

/// One enum member: an identifier with an optional explicit value.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumMember {
    pub name: String,
    pub value: Option<Expr>,
}

/// `type Identifier = SomeType;`.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeAliasDecl {
    pub name: String,
    /// The aliased type in canonical string form.
    pub type_name: String,
    pub modifiers: Modifiers,
}

/// `namespace Name { ... }` — declarations scoped under a dotted name.
#[derive(Clone, Debug, PartialEq)]
pub struct NamespaceDecl {
    /// Dotted name (`a.b`).
    pub name: String,
    pub declarations: Vec<Decl>,
    pub modifiers: Modifiers,
}

/// `import a.b.c` (optionally `as alias`, `{ a, b }`, `*`, or followed by an
/// inline call statement).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportDecl {
    pub targets: Vec<ImportTarget>,
    /// `import module.*`
    pub wildcard: bool,
    /// `import B.greet("Maya")` — an import plus an immediate call, run after
    /// the import is bound.
    pub statement: Option<Box<Stmt>>,
}

/// One `path` (with its optional local alias) in an import.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportTarget {
    pub path: String,
    pub alias: Option<String>,
}

/// Declaration modifiers: visibility, `static`, `abstract`, `final`, and the
/// `export` marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modifier {
    Abstract,
    Export,
    Final,
    Internal,
    Override,
    Private,
    Protected,
    Public,
    Static,
    Virtual,
}

/// The set of modifiers on one declaration (ordered for stable diagnostics).
pub type Modifiers = BTreeSet<Modifier>;
