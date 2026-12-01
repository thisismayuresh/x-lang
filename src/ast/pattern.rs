//! Patterns: destructuring bindings and match-arm shapes.

use super::expr::{Expr, LiteralValue};

/// A pattern.
///
/// Patterns do not carry their own span: they are always reached through the
/// statement or expression that contains them, whose span covers them.
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    /// `_` — matches anything, binds nothing.
    Wildcard,
    /// `name` — matches anything and binds `name`.
    Binding(String),
    /// A literal (`1`, `"x"`, `true`, `null`) matched with strict equality.
    Literal(LiteralValue),
    /// `undefined` / `Undefined`.
    Undefined,
    /// `Color.Red` — a member of an enum.
    Enum {
        enum_name: String,
        member_name: String,
    },
    /// `[a, b, ...rest]`.
    Array {
        items: Vec<Pattern>,
        rest_name: Option<String>,
    },
    /// `{ key: pattern, ...rest }`.
    Object {
        fields: Vec<ObjectPatternField>,
        rest_name: Option<String>,
    },
    /// `pattern = default` — used when the value does not match.
    Default {
        pattern: Box<Pattern>,
        default_value: Box<Expr>,
    },
    /// `a | b` — matches when any alternative matches.
    Or(Vec<Pattern>),
}

/// One `key: pattern` field of an object pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPatternField {
    pub name: String,
    pub pattern: Pattern,
}

impl Pattern {
    /// True when the pattern binds at least one name (so the runtime must
    /// allocate the binding slots before matching).
    #[must_use]
    pub fn binds_names(&self) -> bool {
        match self {
            Self::Binding(_) => true,
            Self::Array { items, rest_name } => {
                rest_name.is_some() || items.iter().any(Self::binds_names)
            }
            Self::Object { fields, rest_name } => {
                rest_name.is_some() || fields.iter().any(|field| field.pattern.binds_names())
            }
            Self::Default { pattern, .. } => pattern.binds_names(),
            Self::Or(alternatives) => alternatives.iter().any(Self::binds_names),
            Self::Wildcard | Self::Literal(_) | Self::Undefined | Self::Enum { .. } => false,
        }
    }
}
