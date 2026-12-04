//! Statements: everything that does something when executed.

use super::decl::EnumDecl;
use super::expr::{Expr, FunctionExpression};
use super::pattern::Pattern;
use crate::diagnostics::Span;

/// A statement with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

impl Stmt {
    /// Wraps a kind in a spanned statement.
    #[must_use]
    pub fn new(kind: StmtKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// What a statement does.
///
/// Like [`DeclKind`](super::DeclKind), the variants are kept unboxed: the
/// size cost is bounded and boxing would spread through every consumer.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// `expression;` (including a bare `;`, which evaluates to `null`).
    Expression(Expr),
    /// `{ statements }` — introduces a scope.
    Block(Vec<Stmt>),
    /// `let` / `const` declaration.
    Variable(VarDecl),
    /// A function declaration in statement position.
    Function(FunctionDecl),
    /// An enum declaration in statement position.
    Enum(EnumDecl),
    /// `if (cond) ... else ...`
    If(IfStatement),
    /// `while (cond) ...`
    While(WhileStatement),
    /// `do ... while (cond);`
    DoWhile(DoWhile),
    /// `for (let x of items) ...` and the `in` / legacy forms.
    For(ForLoop),
    /// `for (init; condition; increment) ...`
    ClassicFor(ClassicFor),
    /// `switch (value) { case x: ... default: ... }`
    Switch {
        expression: Expr,
        cases: Vec<SwitchCase>,
    },
    /// `return value;` (or a bare `return;`).
    Return(ReturnStatement),
    /// `break;`
    Break,
    /// `continue;`
    Continue,
    /// `throw value;`
    Throw { value: Expr },
    /// `try (...) ... catch ... finally ...`
    Try(TryStatement),
}

/// `if (condition) then_branch else else_branch`.
#[derive(Clone, Debug, PartialEq)]
pub struct IfStatement {
    pub condition: Expr,
    /// Always a [`Block`](StmtKind::Block), flattened for convenient walking.
    pub then_branch: Vec<Stmt>,
    /// `None`, a block, or a nested `if` (the `else if` chain).
    pub else_branch: Option<Box<Stmt>>,
}

/// `while (condition) body`.
#[derive(Clone, Debug, PartialEq)]
pub struct WhileStatement {
    pub condition: Expr,
    pub body: Vec<Stmt>,
}

/// `do body while (condition);`
#[derive(Clone, Debug, PartialEq)]
pub struct DoWhile {
    pub body: Vec<Stmt>,
    pub condition: Expr,
}

/// A `for` loop over an iterable.
#[derive(Clone, Debug, PartialEq)]
pub struct ForLoop {
    /// The loop variable's name (empty when only `binding_pattern` is set).
    pub variable: String,
    pub type_name: Option<String>,
    pub iterable: Expr,
    pub body: Vec<Stmt>,
    /// `for (const ...)` — the binding cannot be reassigned.
    pub constant: bool,
    pub mode: ForMode,
    /// `for await (...)` — each yielded value is awaited before binding.
    pub is_await: bool,
    /// Destructuring binding: `for (const [a, b] of pairs)`.
    pub binding_pattern: Option<Pattern>,
}

/// Which `for` spelling produced the loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ForMode {
    /// `for (x in collection)` — visits keys / indices (the legacy form).
    #[default]
    Legacy,
    /// `for (x in object)` — visits keys.
    In,
    /// `for (x of iterable)` — visits values.
    Of,
}

/// `for (initializer; condition; increment) body`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassicFor {
    pub initializer: Option<ClassicForInit>,
    pub condition: Option<Expr>,
    pub increment: Option<Expr>,
    pub body: Vec<Stmt>,
}

/// What runs once before a classic `for` loop starts.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassicForInit {
    /// `let i = 0`
    Variable(VarDecl),
    /// Any other expression, evaluated for its side effects.
    Expression(Expr),
}

/// One `case value:` / `default:` clause of a switch statement.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    /// `None` for `default:`.
    pub value: Option<Expr>,
    pub body: Vec<Stmt>,
}

/// `return value;`
#[derive(Clone, Debug, PartialEq)]
pub struct ReturnStatement {
    /// `None` for a bare `return;`.
    pub value: Option<Expr>,
}

/// A `try` statement with its catches, resources, and `finally` block.
#[derive(Clone, Debug, PartialEq)]
pub struct TryStatement {
    pub body: Vec<Stmt>,
    /// At least one catch or a `finally` is always present.
    pub catches: Vec<CatchClause>,
    pub finally_body: Option<Vec<Stmt>>,
    /// `try (let resource = ...) { ... }` bindings, closed after the body.
    pub resources: Vec<ResourceBinding>,
}

/// One `catch (Type name) { ... }` clause.
#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    /// `None` to catch everything, otherwise the `|`-joined type names the
    /// clause accepts (`"Error|RangeError"`).
    pub types: Option<String>,
    /// The name the caught value is bound to (defaults to `error`).
    pub name: String,
    pub body: Vec<Stmt>,
}

/// One `let name = value` resource declared in `try (...)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceBinding {
    pub name: String,
    pub type_name: Option<String>,
    pub value: Expr,
    pub constant: bool,
}

/// A `let` / `const` declaration.
///
/// Destructuring declarations set [`pattern`](Self::pattern) and leave
/// `name` empty; everything else uses `name`.
#[derive(Clone, Debug, PartialEq)]
pub struct VarDecl {
    pub name: String,
    pub type_name: Option<String>,
    pub initializer: Option<Expr>,
    /// `const` — the binding cannot be reassigned.
    pub constant: bool,
    pub modifiers: super::decl::Modifiers,
    pub pattern: Option<Pattern>,
}

impl VarDecl {
    /// True when the declaration binds through a destructuring pattern.
    #[must_use]
    pub fn is_destructuring(&self) -> bool {
        self.pattern.is_some()
    }
}

/// A function: declaration, method, or constructor.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDecl {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub body: Vec<Stmt>,
    pub return_type: Option<String>,
    pub modifiers: super::decl::Modifiers,
    pub generic_parameters: Vec<String>,
    pub is_async: bool,
    /// `@decorator` expressions applied to the function, in source order.
    pub decorators: Vec<Expr>,
}

impl FunctionDecl {
    /// An anonymous function expression's signature as a declaration — used
    /// when the compiler lowers arrow functions through the same path.
    #[must_use]
    pub fn from_expression(name: impl Into<String>, expression: &FunctionExpression) -> Self {
        Self {
            name: name.into(),
            parameters: expression.parameters.clone(),
            body: expression.body.clone(),
            return_type: expression.return_type.clone(),
            modifiers: super::decl::Modifiers::new(),
            generic_parameters: Vec::new(),
            is_async: expression.is_async,
            decorators: Vec::new(),
        }
    }
}

/// One function parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub type_name: Option<String>,
    /// `...rest` collects the remaining arguments.
    pub is_rest: bool,
    /// The default expression used when the argument is missing.
    pub default_value: Option<Expr>,
}

impl Parameter {
    /// True when the parameter has a default value.
    #[must_use]
    pub fn has_default(&self) -> bool {
        self.default_value.is_some()
    }
}
