//! The X value representation.
//!
//! Float equality and `i64 as f64` conversions are load-bearing here:
//! Python defines `==` on floats exactly this way and converts `int` to
//! `float` with the same IEEE-754 rounding.
#![allow(clippy::float_cmp, clippy::cast_precision_loss)]

use std::cell::RefCell;
use std::rc::Rc;

use super::objects::{
    ClassValue, Closure, EnumDef, EnumMemberValue, ExceptionValue, NamespaceValue, Native,
    OverloadGroup,
};

/// A key inside a plain object literal.
///
/// Object literals store `200: value` as a real numeric key so `m[200]`
/// finds it, while string keys stay strings — see the reference's
/// `_evaluate` object-literal branch.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectKey {
    Str(Rc<str>),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl ObjectKey {
    /// The key a runtime index value maps to, or `None` when the index
    /// type is rejected by object indexing (`bool` and everything else).
    ///
    /// Float keys are accepted here because object literals can store
    /// them (`{1.5: v}`) and `in` membership compares like Python's dict.
    pub fn from_index(value: &Value) -> Option<Self> {
        match value {
            Value::Str(text) => Some(Self::Str(Rc::clone(text))),
            Value::Int(number) => Some(Self::Int(*number)),
            Value::Float(number) => Some(Self::Float(*number)),
            _ => None,
        }
    }

    /// The key a read/write/delete index maps to: strings and integers
    /// only. The reference rejects every other type — including floats —
    /// with `object keys must be strings` before touching the map.
    pub fn from_access_index(value: &Value) -> Option<Self> {
        match value {
            Value::Str(text) => Some(Self::Str(Rc::clone(text))),
            Value::Int(number) => Some(Self::Int(*number)),
            _ => None,
        }
    }
}

impl std::fmt::Display for ObjectKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Str(text) => formatter.write_str(text),
            Self::Int(number) => write!(formatter, "{number}"),
            Self::Float(number) => write!(formatter, "{}", super::ops::format_float(*number)),
            Self::Bool(value) => write!(formatter, "{value}"),
        }
    }
}

/// An insertion-ordered object map (the reference's `dict`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectMap {
    entries: Vec<(ObjectKey, Value)>,
}

impl ObjectMap {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// The value stored under `key`, if any.
    pub fn get(&self, key: &ObjectKey) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(entry, _)| keys_equal(entry, key))
            .map(|(_, value)| value)
    }

    /// Insert or replace `key`.
    pub fn set(&mut self, key: ObjectKey, value: Value) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|(entry, _)| keys_equal(entry, &key))
        {
            entry.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// Remove `key`, returning whether it existed.
    pub fn remove(&mut self, key: &ObjectKey) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|(entry, _)| keys_equal(entry, key))
        else {
            return false;
        };
        self.entries.remove(index);
        true
    }

    /// Whether `key` is present.
    pub fn contains(&self, key: &ObjectKey) -> bool {
        self.entries.iter().any(|(entry, _)| keys_equal(entry, key))
    }

    /// Keys in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = &ObjectKey> {
        self.entries.iter().map(|(key, _)| key)
    }

    /// Entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&ObjectKey, &Value)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Replace the whole entry list (used when spreading objects).
    pub fn extend(&mut self, entries: impl IntoIterator<Item = (ObjectKey, Value)>) {
        for (key, value) in entries {
            self.set(key, value);
        }
    }
}

/// Key equality with Python's numeric flexibility: `1` and `1.0` are the
/// same dict key, matching `hash(1) == hash(1.0)`.
fn keys_equal(left: &ObjectKey, right: &ObjectKey) -> bool {
    match (left, right) {
        (ObjectKey::Str(a), ObjectKey::Str(b)) => a == b,
        (ObjectKey::Bool(a), ObjectKey::Bool(b)) => a == b,
        (ObjectKey::Int(a), ObjectKey::Int(b)) => a == b,
        (ObjectKey::Float(a), ObjectKey::Float(b)) => a == b,
        (ObjectKey::Int(a), ObjectKey::Float(b)) | (ObjectKey::Float(b), ObjectKey::Int(a)) => {
            (*a as f64) == *b
        }
        // Python hashes `True` and `1` alike, but X object literals never
        // produce boolean keys and boolean indexes are rejected outright.
        _ => false,
    }
}

/// Any X runtime value.
///
/// Heap-backed variants share structure through [`Rc`]: identity-sensitive
/// operations (`===`, `in`, mutation) compare pointers, exactly like the
/// reference's Python object identity.
#[derive(Clone, Debug)]
pub enum Value {
    /// `null`
    Null,
    /// `undefined`
    Undefined,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    /// A mutable array (Python list semantics: identity equality).
    Array(Rc<RefCell<Vec<Value>>>),
    /// A plain object literal (Python dict semantics: identity equality).
    Object(Rc<RefCell<ObjectMap>>),
    /// A user function or method.
    Function(Rc<Closure>),
    /// An overload group bound by same-name function declarations.
    Overloaded(Rc<OverloadGroup>),
    /// A native (builtin) function.
    Native(Rc<Native>),
    /// A class.
    Class(Rc<ClassValue>),
    /// An instance of a class.
    Instance(Rc<super::objects::InstanceValue>),
    /// A namespace or enum container.
    Namespace(Rc<NamespaceValue>),
    /// An enum type (`Color` in `Color.Red`).
    Enum(Rc<EnumDef>),
    /// One enum member (`Color.Red`).
    EnumMember(Rc<EnumMemberValue>),
    /// A thrown/built exception value.
    Exception(Rc<ExceptionValue>),
    /// The `range(a, b, step)` value.
    Range(i64, i64, i64),
    /// A live `for`-loop iterator created by `Op::MakeIterator`.
    Iterator(Rc<RefCell<super::objects::IteratorState>>),
    /// A builtin collection instance (`new Stack()`, `new HashMap()`, …).
    Collection(Rc<crate::collections::CollectionValue>),
    /// The collection "class" itself (`HashMap`, `Stack`, …).
    CollectionClass(Rc<crate::collections::CollectionClass>),
    /// A pre-scanned local that has not executed its `let` yet.
    ///
    /// Direct code never reads an unbound slot (visibility hides it); a
    /// nested function that captured the slot before the declaration ran
    /// sees this and the VM raises `Name '…' is not defined`.
    Unbound,
    /// The `super` receiver: a bound instance plus the parent class to
    /// resolve members against.
    Super(Rc<super::objects::SuperValue>),
    /// A handle returned by `Thread.start`.
    ThreadHandle(Rc<super::objects::ThreadHandle>),
    /// A handle returned by `System.concurrent.Lock()`.
    LockHandle(Rc<super::objects::LockHandle>),
    /// The eager result of calling an `async` function.
    Promise(Rc<RefCell<super::objects::PromiseState>>),
}

impl Value {
    /// `null`.
    pub const NULL: Value = Value::Null;
    /// `undefined`.
    pub const UNDEFINED: Value = Value::Undefined;

    /// A string value.
    pub fn string(text: impl Into<String>) -> Self {
        Value::Str(Rc::from(text.into().into_boxed_str()))
    }

    /// An array value from owned elements.
    pub fn array(items: Vec<Value>) -> Self {
        Value::Array(Rc::new(RefCell::new(items)))
    }

    /// An object value from a map.
    pub fn object(map: ObjectMap) -> Self {
        Value::Object(Rc::new(RefCell::new(map)))
    }

    /// Whether the value is `null` or `undefined` (nullish test used by
    /// `??` and optional chains).
    pub fn is_nullish(&self) -> bool {
        matches!(self, Value::Null | Value::Undefined)
    }

    /// Whether the value is a number (Python `int`/`float`, never `bool`).
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Float(_))
    }

    /// The numeric value with booleans coerced the way Python does
    /// (`True + 1 == 2`), or `None` for non-numbers.
    pub fn as_numeric(&self) -> Option<Numeric> {
        match self {
            Value::Int(number) => Some(Numeric::Int(*number)),
            Value::Float(number) => Some(Numeric::Float(*number)),
            Value::Bool(flag) => Some(Numeric::Int(i64::from(*flag))),
            _ => None,
        }
    }
}

/// A numeric operand with booleans already coerced to integers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Numeric {
    Int(i64),
    Float(f64),
}

impl Numeric {
    /// Widen to `f64` (used for mixed arithmetic and comparisons).
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Int(number) => number as f64,
            Self::Float(number) => number,
        }
    }

    /// Whether both operands are integral (so `int op int` stays `int`).
    pub fn is_int(self) -> bool {
        matches!(self, Self::Int(_))
    }

    /// The integer operand, when integral.
    pub fn as_int(self) -> Option<i64> {
        match self {
            Self::Int(number) => Some(number),
            Self::Float(_) => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        super::ops::loose_equal(self, other)
    }
}
