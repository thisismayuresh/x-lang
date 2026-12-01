//! Expressions: literals, operators, calls, and everything that yields a value.

use super::pattern::Pattern;
use super::stmt::{Parameter, Stmt};
use crate::diagnostics::Span;

/// An expression with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// Wraps a kind in a spanned expression.
    #[must_use]
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// What an expression does.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// A number, string, boolean, or `null`.
    Literal(LiteralValue),
    /// A name read from scope (`x`).
    Identifier(String),
    /// `` `text {expr} more` `` — literal chunks interleaved with expressions.
    Template(Vec<TemplatePart>),
    /// `[a, b, c]`.
    Array(ArrayLiteral),
    /// `{ key: value, ...spread }`.
    Object(ObjectLiteral),
    /// `...value` — only meaningful inside array/object literals and calls.
    Spread(Box<Expr>),
    /// Unary and increment/decrement operators.
    Unary { op: UnaryOp, operand: Box<Expr> },
    /// Binary operators (`a + b`, `a === b`, `a && b`, ...).
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    /// `condition ? when_true : when_false`.
    Conditional(Conditional),
    /// `target = value` (and the compound forms).
    Assignment(Assignment),
    /// `callee(arguments)` — also used for method calls (`obj.m()`).
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
        type_arguments: Vec<String>,
    },
    /// `object.name`.
    Member { object: Box<Expr>, name: String },
    /// `object[index]`.
    Index { object: Box<Expr>, index: Box<Expr> },
    /// `object?.name?.[index]?.(args)` — short-circuits to `undefined`.
    OptionalChain(OptionalChain),
    /// `new ClassName(arguments)`.
    New {
        class_name: String,
        arguments: Vec<Expr>,
    },
    /// `this`, or `super` when `is_super` is set.
    This { is_super: bool },
    /// A function literal: arrow (`x => x + 1`) or `function (x) { ... }`.
    Function(Box<FunctionExpression>),
    /// `match value { pattern => ..., ... }`.
    Match(Box<MatchExpression>),
    /// `await promise`.
    Await(Box<Expr>),
    /// `import path.member(arguments)` — an import invoked inline.
    ImportCall(ImportCall),
}

/// A literal value in the tree.
#[derive(Clone, Debug, PartialEq)]
pub enum LiteralValue {
    /// An integer literal; literals too large for `i64` become [`Float`](Self::Float).
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    /// `null` / `Null`.
    Null,
    /// `undefined` / `Undefined` — distinct from `null` at runtime
    /// (`undefined === null` is false, `typeOf(undefined)` is `"object"`).
    Undefined,
}

impl LiteralValue {
    /// The type name X reports for this literal (`typeOf`).
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Int(_) => "integer",
            Self::Float(_) => "float",
            Self::Str(_) => "string",
            Self::Bool(_) => "boolean",
            Self::Null => "null",
            Self::Undefined => "undefined",
        }
    }
}

/// One piece of a template literal, in source order.
#[derive(Clone, Debug, PartialEq)]
pub enum TemplatePart {
    /// Literal text between interpolations.
    Text(String),
    /// The expression inside one `{...}`.
    Expression(Expr),
}

/// Unary, negation, and increment/decrement operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    /// `!x`
    Not,
    /// `-x`
    Negate,
    /// `+x`
    Positive,
    /// `++x`
    PreIncrement,
    /// `--x`
    PreDecrement,
    /// `x++`
    PostIncrement,
    /// `x--`
    PostDecrement,
}

impl UnaryOp {
    /// True for `x++` / `x--`, which yield the *old* value.
    #[must_use]
    pub fn is_postfix(self) -> bool {
        matches!(self, Self::PostIncrement | Self::PostDecrement)
    }

    /// True for the four increment/decrement forms.
    #[must_use]
    pub fn is_update(self) -> bool {
        matches!(
            self,
            Self::PreIncrement | Self::PreDecrement | Self::PostIncrement | Self::PostDecrement
        )
    }

    /// True when the operator assigns to its operand.
    #[must_use]
    pub fn assigns(self) -> bool {
        self.is_update()
    }
}

/// Binary operators, in the language's own spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    /// `+` — numbers add, anything else concatenates after coercion.
    Add,
    Sub,
    Mul,
    /// `/` — division; `x / 0` follows the runtime's numeric rules.
    Div,
    Mod,
    /// `==` — loose equality (coercing).
    Eq,
    /// `!=` — loose inequality.
    Ne,
    /// `===` — strict equality (no coercion).
    StrictEq,
    /// `!==` — strict inequality.
    StrictNe,
    Lt,
    Le,
    Gt,
    Ge,
    /// `&&` — short-circuiting.
    And,
    /// `||` — short-circuiting.
    Or,
    /// `??` — short-circuits on `null`/`undefined`.
    NullishCoalesce,
    /// `in` — key membership (`"k" in obj`).
    In,
}

impl BinaryOp {
    /// True for `&&` and `||`, which must not evaluate their right operand
    /// unconditionally.
    #[must_use]
    pub fn is_short_circuiting(self) -> bool {
        matches!(self, Self::And | Self::Or | Self::NullishCoalesce)
    }

    /// True for the equality operators (used by feature gating).
    #[must_use]
    pub fn is_equality(self) -> bool {
        matches!(self, Self::Eq | Self::Ne | Self::StrictEq | Self::StrictNe)
    }
}

/// `condition ? when_true : when_false`.
#[derive(Clone, Debug, PartialEq)]
pub struct Conditional {
    pub condition: Box<Expr>,
    pub when_true: Box<Expr>,
    pub when_false: Box<Expr>,
}

/// An assignment or compound assignment.
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    /// What gets written: an lvalue expression or a destructuring pattern.
    pub target: AssignmentTarget,
    pub op: AssignOp,
    pub value: Box<Expr>,
}

/// The left-hand side of an assignment.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentTarget {
    /// A name, member, or index expression.
    Expr(Box<Expr>),
    /// Destructuring: `[a, b] = ...` or `{ x, y } = ...`.
    Pattern(Pattern),
}

/// Assignment operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    /// `=`
    Assign,
    /// `+=`
    Add,
    /// `-=`
    Sub,
    /// `*=`
    Mul,
    /// `/=`
    Div,
}

/// `[a, b, c]`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayLiteral {
    pub items: Vec<Expr>,
}

/// `{ key: value, ...spread }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectLiteral {
    pub entries: Vec<ObjectEntry>,
}

/// One `key: value` (or `...spread`) entry of an object literal.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectEntry {
    /// `None` for a spread entry (then `value` is a [`Spread`](ExprKind::Spread)).
    pub key: Option<String>,
    pub value: Expr,
    /// Span of the key token, so diagnostics underline the key itself.
    pub span: Span,
    /// A numeric field name (`200: value`) stays a real number key at runtime.
    pub key_is_number: bool,
}

/// `object?.a?.[0]?.(x)`.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionalChain {
    pub object: Box<Expr>,
    pub segments: Vec<OptionalChainSegment>,
}

/// One link of an optional chain.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionalChainSegment {
    pub kind: SegmentKind,
    /// True for `?.` links, false for ordinary `.`/`[`/`(` links after one.
    pub optional: bool,
}

/// What one chain segment accesses.
#[derive(Clone, Debug, PartialEq)]
pub enum SegmentKind {
    /// `?.name`
    Member(String),
    /// `?.[index]`
    Index(Expr),
    /// `?.(args)`
    Call(Vec<Expr>),
}

/// An anonymous function expression.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionExpression {
    pub parameters: Vec<Parameter>,
    pub body: Vec<Stmt>,
    pub return_type: Option<String>,
    pub is_async: bool,
    /// True for `x => ...` arrow functions (which capture `this`).
    pub is_arrow: bool,
}

/// `match value { arms }`.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchExpression {
    pub value: Box<Expr>,
    pub arms: Vec<MatchArm>,
}

/// One `pattern if guard => body` arm of a match expression.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: MatchArmBody,
}

/// The body of a match arm: a block or a single expression.
#[derive(Clone, Debug, PartialEq)]
pub enum MatchArmBody {
    Block(Vec<Stmt>),
    Expression(Expr),
}

/// `import path.member(args)` used inline as an expression.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportCall {
    pub path: String,
    pub alias: Option<String>,
    pub arguments: Vec<Expr>,
}
