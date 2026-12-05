//! Semantic operations: truthiness, equality, stringification, `typeOf`,
//! arithmetic, and comparisons — a direct port of the reference
//! interpreter's rules.
//!
//! Python compatibility drives two deliberate lint exceptions: float
//! equality is defined as Python defines it (`==` on `float`s), and
//! `i64 as f64` reproduces Python's `int` → `float` conversion, which uses
//! the same IEEE-754 rounding.
#![allow(clippy::float_cmp, clippy::cast_precision_loss)]

use std::rc::Rc;

use super::error::XError;
use super::objects::{Closure, PromiseStatus};
use super::value::{Numeric, ObjectKey, Value};

// ── truthiness ──────────────────────────────────────────────────────────

/// Python truthiness with `undefined` forced falsy (the reference's
/// `_is_truthy`).
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Undefined | Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Int(number) => *number != 0,
        // Python: `bool(float('nan'))` is `True`.
        Value::Float(number) => *number != 0.0,
        Value::Str(text) => !text.is_empty(),
        Value::Array(items) => !items.borrow().is_empty(),
        Value::Object(map) => !map.borrow().is_empty(),
        _ => true,
    }
}

// ── equality ────────────────────────────────────────────────────────────

/// `===` — type-strict equality; numbers compare across `int`/`float`,
/// containers and functions compare by identity (functions structurally,
/// mirroring the reference's dataclass comparison).
pub fn strict_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::EnumMember(a), Value::EnumMember(b)) => {
            Rc::ptr_eq(&a.def, &b.def) && a.index == b.index
        }
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => (*a as f64) == *b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Null, Value::Null) | (Value::Undefined, Value::Undefined) => true,
        (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
        (Value::Object(a), Value::Object(b)) => Rc::ptr_eq(a, b),
        (Value::Function(a), Value::Function(b)) => a == b,
        (Value::Overloaded(a), Value::Overloaded(b)) => a == b,
        (Value::Native(a), Value::Native(b)) => a.name == b.name,
        (Value::Class(a), Value::Class(b)) => Rc::ptr_eq(a, b),
        (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
        (Value::Collection(a), Value::Collection(b)) => Rc::ptr_eq(a, b),
        (Value::CollectionClass(a), Value::CollectionClass(b)) => Rc::ptr_eq(a, b),
        (Value::Namespace(a), Value::Namespace(b)) => Rc::ptr_eq(a, b),
        (Value::Enum(a), Value::Enum(b)) => Rc::ptr_eq(a, b),
        (Value::Exception(a), Value::Exception(b)) => a == b,
        (Value::Range(a1, a2, a3), Value::Range(b1, b2, b3)) => a1 == b1 && a2 == b2 && a3 == b3,
        (Value::Iterator(a), Value::Iterator(b)) => Rc::ptr_eq(a, b),
        (Value::Super(a), Value::Super(b)) => {
            std::ptr::eq(Rc::as_ptr(&a.parent_class), Rc::as_ptr(&b.parent_class))
                && strict_equal(&a.instance, &b.instance)
        }
        (Value::ThreadHandle(a), Value::ThreadHandle(b)) => Rc::ptr_eq(a, b),
        (Value::LockHandle(a), Value::LockHandle(b)) => Rc::ptr_eq(a, b),
        (Value::Promise(a), Value::Promise(b)) => Rc::ptr_eq(a, b),
        // Mixed variants: numbers above already covered the cross-kind
        // numeric case; everything else differs in type.
        _ => false,
    }
}

/// `==` — the reference's `_loose_equal`: `null`/`undefined` collapse,
/// numbers compare by value, booleans coerce to integers, and strings
/// convert to numbers before comparing.
pub fn loose_equal(left: &Value, right: &Value) -> bool {
    if matches!(left, Value::EnumMember(_) | Value::Null | Value::Undefined)
        || matches!(right, Value::EnumMember(_) | Value::Null | Value::Undefined)
    {
        if matches!(left, Value::EnumMember(_)) || matches!(right, Value::EnumMember(_)) {
            return strict_equal(left, right);
        }
        return left.is_nullish() && right.is_nullish();
    }
    if left.is_number() && right.is_number() {
        return numbers_equal(left, right);
    }
    if std::mem::discriminant(left) == std::mem::discriminant(right) {
        return strict_equal(left, right);
    }
    if let Value::Bool(flag) = left {
        return loose_equal(&Value::Int(i64::from(*flag)), right);
    }
    if let Value::Bool(flag) = right {
        return loose_equal(left, &Value::Int(i64::from(*flag)));
    }
    if let Value::Str(text) = left {
        if right.is_number() {
            return string_to_number(text).is_some_and(|converted| loose_equal(&converted, right));
        }
    }
    if let Value::Str(text) = right {
        if left.is_number() {
            return string_to_number(text).is_some_and(|converted| loose_equal(left, &converted));
        }
    }
    false
}

/// Switch-case equality (the reference's `_values_equal`): same runtime
/// type required (so `1` never matches `1.0`), deep for arrays/objects.
pub fn values_equal(left: &Value, right: &Value) -> bool {
    if std::mem::discriminant(left) != std::mem::discriminant(right) {
        return false;
    }
    match (left, right) {
        (Value::Array(a), Value::Array(b)) => {
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| values_equal(value, other)))
        }
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Null, Value::Null) | (Value::Undefined, Value::Undefined) => true,
        // Non-container same-type values (functions, instances, …): the
        // reference falls back to Python `==`; identity is the useful
        // approximation for instances, structural for the rest.
        _ => strict_equal(left, right),
    }
}

fn numbers_equal(left: &Value, right: &Value) -> bool {
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => match (a.as_int(), b.as_int()) {
            (Some(a), Some(b)) => a == b,
            _ => a.to_f64() == b.to_f64(),
        },
        _ => false,
    }
}

// ── string ↔ number ─────────────────────────────────────────────────────

/// The reference's `_string_to_number`: trimmed, `""` is `0`, integral
/// text parses as an integer, decimal/exponent text as a float.
pub fn string_to_number(text: &str) -> Option<Value> {
    let stripped = text.trim();
    if stripped.is_empty() {
        return Some(Value::Int(0));
    }
    if !stripped.contains('.') && !stripped.contains(['e', 'E']) {
        if let Ok(number) = stripped.replace('_', "").parse::<i64>() {
            return Some(Value::Int(number));
        }
    }
    stripped
        .replace('_', "")
        .parse::<f64>()
        .ok()
        .map(Value::Float)
}

// ── stringification ─────────────────────────────────────────────────────

/// Python's `repr` for `range`: step `1` is omitted (`range(0, 5)`).
pub fn range_repr(start: i64, stop: i64, step: i64) -> String {
    if step == 1 {
        format!("range({start}, {stop})")
    } else {
        format!("range({start}, {stop}, {step})")
    }
}

/// Render any value the way Python's `str()` (and therefore X `print`)
/// does.
pub fn stringify(value: &Value) -> String {
    let mut seen = Vec::new();
    stringify_within(value, &mut seen)
}

fn stringify_within(value: &Value, seen: &mut Vec<usize>) -> String {
    match value {
        Value::Undefined | Value::Unbound => "undefined".to_string(),
        Value::Null => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Int(number) => number.to_string(),
        Value::Float(number) => format_float(*number),
        Value::Str(text) => text.to_string(),
        Value::Array(items) => {
            let pointer = Rc::as_ptr(items) as usize;
            if seen.contains(&pointer) {
                return "[Circular]".to_string();
            }
            seen.push(pointer);
            let items = items.borrow();
            let rendered: Vec<String> = items
                .iter()
                .map(|item| stringify_within(item, seen))
                .collect();
            seen.pop();
            format!("[{}]", rendered.join(", "))
        }
        Value::Object(map) => {
            let pointer = Rc::as_ptr(map) as usize;
            if seen.contains(&pointer) {
                return "[Circular]".to_string();
            }
            seen.push(pointer);
            let map = map.borrow();
            let rendered: Vec<String> = map
                .iter()
                .map(|(key, item)| format!("{key}: {}", stringify_within(item, seen)))
                .collect();
            seen.pop();
            format!("{{{}}}", rendered.join(", "))
        }
        Value::Instance(instance) => format!("[object {}]", instance.class.name),
        Value::Collection(collection) => {
            if collection.kind == crate::collections::CollectionKind::Set {
                // Python stringifies a set as `{…}` sorted by `str`.
                let pointer = Rc::as_ptr(collection) as usize;
                if seen.contains(&pointer) {
                    return "[Circular]".to_string();
                }
                seen.push(pointer);
                let data = collection.data.borrow();
                let mut values = match &*data {
                    Value::Array(items) => items.borrow().clone(),
                    _ => Vec::new(),
                };
                values.sort_by(|a, b| {
                    crate::collections::py_str(a).cmp(&crate::collections::py_str(b))
                });
                let rendered: Vec<String> = values
                    .iter()
                    .map(|item| stringify_within(item, seen))
                    .collect();
                seen.pop();
                format!("{{{}}}", rendered.join(", "))
            } else {
                let inner = collection.data.borrow().clone();
                stringify_within(&inner, seen)
            }
        }
        Value::Class(class) => format!("[class {}]", class.name),
        Value::CollectionClass(class) => format!("[class {}]", class.kind.name()),
        Value::EnumMember(member) => member.name().to_string(),
        Value::Enum(definition) => format!("[enum {}]", definition.name),
        Value::Exception(exception) => exception.message.clone(),
        Value::Namespace(namespace) => {
            if let Some(label) = &namespace.label {
                format!("[{label}]")
            } else {
                let pointer = Rc::as_ptr(namespace) as usize;
                if seen.contains(&pointer) {
                    return "[Circular]".to_string();
                }
                seen.push(pointer);
                let entries = namespace.entries.borrow();
                let rendered: Vec<String> = entries
                    .iter()
                    .map(|(key, item)| format!("{key}: {}", stringify_within(item, seen)))
                    .collect();
                seen.pop();
                format!("{{{}}}", rendered.join(", "))
            }
        }
        Value::Function(closure) => format!("[function {}]", closure.proto.name),
        Value::Overloaded(group) => format!("[function {}]", group.name),
        Value::Native(native) => format!("[function {}]", native.name),
        Value::Range(start, stop, step) => range_repr(*start, *stop, *step),
        Value::Iterator(_) => "<iterator>".to_string(),
        Value::Super(super_value) => {
            format!("[object {}]", super_value.parent_class.name)
        }
        Value::ThreadHandle(_) => "[ThreadHandle]".to_string(),
        Value::LockHandle(_) => "[Lock]".to_string(),
        Value::Promise(promise) => match promise.borrow().status {
            PromiseStatus::Pending => "<Pending>".to_string(),
            PromiseStatus::Awaited => "<Awaited>".to_string(),
        },
    }
}

/// Python's `repr` for `f64`: shortest round-trip digits, positional
/// notation for exponents in `[-4, 16)`, otherwise `d.ddde±XX` with a
/// two-digit signed exponent.
pub fn format_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    // `{:e}` yields the shortest round-tripping digits plus the exponent
    // of the leading digit, e.g. `-1.25e-7`.
    let exponential = format!("{value:e}");
    let (mantissa, exponent) = exponential
        .split_once('e')
        .expect("lowered float has exponent");
    let exponent: i32 = exponent.parse().expect("lowered float exponent parses");
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if (-4..16).contains(&exponent) {
        if exponent >= 0 {
            let point = usize::try_from(exponent).expect("exponent checked non-negative");
            if digits.len() > point + 1 {
                out.push_str(&digits[..=point]);
                out.push('.');
                out.push_str(&digits[point + 1..]);
            } else {
                out.push_str(&digits);
                out.extend(std::iter::repeat_n('0', point + 1 - digits.len()));
                out.push_str(".0");
            }
        } else {
            out.push_str("0.");
            let leading_zeros = usize::try_from(-exponent - 1).expect("exponent in -4..0 here");
            out.extend(std::iter::repeat_n('0', leading_zeros));
            out.push_str(&digits);
        }
    } else {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        if exponent >= 0 {
            out.push('+');
        } else {
            out.push('-');
        }
        let magnitude = exponent.unsigned_abs();
        if magnitude < 10 {
            out.push('0');
        }
        out.push_str(&magnitude.to_string());
    }
    out
}

/// Resolve an async result: mark a promise awaited and return its value,
/// flattening nested promises. Non-promise values pass through unchanged.
pub fn await_value(value: &Value) -> Value {
    let mut current = value.clone();
    loop {
        let Value::Promise(promise) = current else {
            return current;
        };
        let inner = {
            let mut state = promise.borrow_mut();
            state.status = PromiseStatus::Awaited;
            state.value.clone()
        };
        current = inner;
    }
}

// ── typeOf ──────────────────────────────────────────────────────────────

/// The reference's `typeOf` table, in first-match-wins order.
pub fn type_of(value: &Value) -> String {
    match value {
        Value::Bool(_) => "boolean".to_string(),
        Value::Int(_) | Value::Float(_) => "number".to_string(),
        Value::Str(_) => "string".to_string(),
        Value::Function(closure) => {
            if closure.is_method() {
                "method".to_string()
            } else {
                "function".to_string()
            }
        }
        Value::Overloaded(group) => {
            let functions = group.functions();
            let all_methods = !functions.is_empty()
                && functions.iter().all(
                    |function| matches!(function, Value::Function(closure) if closure.is_method()),
                );
            if all_methods {
                "method".to_string()
            } else {
                "function".to_string()
            }
        }
        Value::Native(_) | Value::Class(_) => "function".to_string(),
        Value::Array(_) => "Array".to_string(),
        Value::Collection(collection) => collection.kind.name().to_string(),
        Value::Exception(exception) => exception.name.clone(),
        Value::Instance(instance) => instance.class.name.clone(),
        Value::ThreadHandle(_) => "ThreadHandle".to_string(),
        Value::LockHandle(_) => "Lock".to_string(),
        Value::Promise(_) => "Promise".to_string(),
        // `null`, `undefined`, super references, object literals, enums,
        // enum members, namespaces, and ranges all fall through here in
        // Python.
        _ => "object".to_string(),
    }
}

/// The reference's `_value_type_name`: the *error-message* spelling of a
/// value's kind (`integer`, `float`, `null`, `undefined`, …). Deliberately
/// different from [`type_of`] — `typeOf(1)` is `number`, but an error that
/// names the value says `integer`.
pub fn value_type_name(value: &Value) -> String {
    match value {
        Value::Undefined | Value::Unbound => "undefined".to_string(),
        Value::Null => "null".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Int(_) => "integer".to_string(),
        Value::Float(_) => "float".to_string(),
        Value::Str(_) => "string".to_string(),
        Value::Array(_) => "array".to_string(),
        Value::Instance(instance) => instance.class.name.clone(),
        Value::Promise(_) => "Promise".to_string(),
        _ => "object".to_string(),
    }
}

// ── arithmetic ──────────────────────────────────────────────────────────

/// `TypeException` for `operator` (`"+"`, `"+="`, …).
pub fn type_error(operator: &str) -> XError {
    XError::typed(
        format!("Invalid operands for '{operator}'"),
        "TypeException",
    )
}

/// `ArithmeticException` when `operator`'s result overflows `i64`.
pub fn overflow(operator: &str) -> XError {
    XError::typed(
        format!("Result of '{operator}' is too large to represent"),
        "ArithmeticException",
    )
}

/// `ArithmeticException` for a zero divisor (`"/"`, `"%"`).
pub fn division_by_zero(operator: &str) -> XError {
    XError::typed(
        format!("Division by zero for '{operator}'"),
        "ArithmeticException",
    )
}

/// `left + right`: string concatenation when either side is a string,
/// otherwise numeric addition with Python's `bool` → `int` coercion.
pub fn add(left: &Value, right: &Value) -> Result<Value, XError> {
    if matches!(left, Value::Str(_)) || matches!(right, Value::Str(_)) {
        return Ok(Value::string(format!(
            "{}{}",
            stringify(left),
            stringify(right)
        )));
    }
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => match (a.as_int(), b.as_int()) {
            (Some(a), Some(b)) => a
                .checked_add(b)
                .map(Value::Int)
                .ok_or_else(|| overflow("+")),
            _ => Ok(Value::Float(a.to_f64() + b.to_f64())),
        },
        _ => Err(type_error("+")),
    }
}

/// `left - right`.
pub fn sub(left: &Value, right: &Value) -> Result<Value, XError> {
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => match (a.as_int(), b.as_int()) {
            (Some(a), Some(b)) => a
                .checked_sub(b)
                .map(Value::Int)
                .ok_or_else(|| overflow("-")),
            _ => Ok(Value::Float(a.to_f64() - b.to_f64())),
        },
        _ => Err(type_error("-")),
    }
}

/// `left * right`.
pub fn mul(left: &Value, right: &Value) -> Result<Value, XError> {
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => match (a.as_int(), b.as_int()) {
            (Some(a), Some(b)) => a
                .checked_mul(b)
                .map(Value::Int)
                .ok_or_else(|| overflow("*")),
            _ => Ok(Value::Float(a.to_f64() * b.to_f64())),
        },
        _ => Err(type_error("*")),
    }
}

/// `left / right` — Python true division: always a float, zero divisor is
/// an `ArithmeticException`.
pub fn div(left: &Value, right: &Value) -> Result<Value, XError> {
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => {
            let divisor = b.to_f64();
            if divisor == 0.0 {
                return Err(division_by_zero("/"));
            }
            Ok(Value::Float(a.to_f64() / divisor))
        }
        _ => Err(type_error("/")),
    }
}

/// `left + right` with compound-assignment error labels (`'+='`).
///
/// The reference's `_apply_compound_operator` shares the binary semantics
/// (string concatenation included) but reports `'+='` for type errors and
/// overflows, while a zero divisor keeps the binary `'/'` label.
pub fn add_compound(left: &Value, right: &Value) -> Result<Value, XError> {
    add(left, right).map_err(|error| relabel(error, "+="))
}

/// `left - right` with `'-='` error labels.
pub fn sub_compound(left: &Value, right: &Value) -> Result<Value, XError> {
    sub(left, right).map_err(|error| relabel(error, "-="))
}

/// `left * right` with `'*='` error labels.
pub fn mul_compound(left: &Value, right: &Value) -> Result<Value, XError> {
    mul(left, right).map_err(|error| relabel(error, "*="))
}

/// `left / right` with `'/='` type-error labels; a zero divisor keeps the
/// binary `'/'` message exactly like the reference.
pub fn div_compound(left: &Value, right: &Value) -> Result<Value, XError> {
    div(left, right).map_err(|error| {
        if error.exception_name == "ArithmeticException" {
            error
        } else {
            relabel(error, "/=")
        }
    })
}

/// Swap a `TypeException`/`ArithmeticException` operator label for the
/// compound form, leaving every other error untouched.
fn relabel(error: XError, operator: &str) -> XError {
    if error.exception_name == "TypeException" {
        return type_error(operator);
    }
    if error.exception_name == "ArithmeticException" {
        return overflow(operator);
    }
    error
}

/// `left % right` — Python modulo: the result takes the sign of the
/// divisor for both integers and floats.
pub fn rem(left: &Value, right: &Value) -> Result<Value, XError> {
    match (left.as_numeric(), right.as_numeric()) {
        (Some(a), Some(b)) => {
            if let (Some(left), Some(right)) = (a.as_int(), b.as_int()) {
                if right == 0 {
                    return Err(division_by_zero("%"));
                }
                // Floored division: q rounds toward -inf when the signs
                // of a and b differ, then r = a - q*b.
                let mut quotient = left / right;
                if quotient * right != left && (left < 0) != (right < 0) {
                    quotient -= 1;
                }
                Ok(Value::Int(left - quotient * right))
            } else {
                let divisor = b.to_f64();
                if divisor == 0.0 {
                    return Err(division_by_zero("%"));
                }
                let mut result = a.to_f64() % divisor;
                if result != 0.0 && (result < 0.0) != (divisor < 0.0) {
                    result += divisor;
                }
                Ok(Value::Float(result))
            }
        }
        _ => Err(type_error("%")),
    }
}

// ── comparisons ─────────────────────────────────────────────────────────

/// Relational operators: numbers compare numerically (with `bool` →
/// `int`), strings compare lexicographically, anything else is a
/// `TypeException` — matching Python's refusal to compare mixed types.
pub fn compare(operator: &str, left: &Value, right: &Value) -> Result<bool, XError> {
    let ordering = if let (Value::Str(a), Value::Str(b)) = (left, right) {
        a.cmp(b)
    } else {
        let (Some(a), Some(b)) = (left.as_numeric(), right.as_numeric()) else {
            return Err(type_error(operator));
        };
        match (a.as_int(), b.as_int()) {
            (Some(a), Some(b)) => a.cmp(&b),
            _ => a
                .to_f64()
                .partial_cmp(&b.to_f64())
                .unwrap_or(std::cmp::Ordering::Equal),
        }
    };
    Ok(match operator {
        "<" => ordering == std::cmp::Ordering::Less,
        "<=" => ordering != std::cmp::Ordering::Greater,
        ">" => ordering == std::cmp::Ordering::Greater,
        ">=" => ordering != std::cmp::Ordering::Less,
        _ => unreachable!("compare called with {operator}"),
    })
}

/// `left in right`: array membership by loose equality, string substring,
/// object key membership, and range containment.
pub fn contains(left: &Value, right: &Value) -> Result<bool, XError> {
    match right {
        Value::Array(items) => Ok(items.borrow().iter().any(|item| loose_equal(left, item))),
        Value::Str(haystack) => match left {
            Value::Str(needle) => Ok(haystack.contains(needle.as_ref())),
            _ => Err(type_error("in")),
        },
        Value::Object(map) => {
            let key = match left {
                // Unhashable in Python: arrays and plain objects raise.
                Value::Array(_) | Value::Object(_) => return Err(type_error("in")),
                // Python dict membership: `True in {1: v}` is true
                // because `True == 1` and they share a hash slot.
                Value::Bool(flag) => ObjectKey::Int(i64::from(*flag)),
                other => match ObjectKey::from_index(other) {
                    Some(key) => key,
                    // Hashable but never an object-literal key.
                    None => return Ok(false),
                },
            };
            Ok(map.borrow().contains(&key))
        }
        Value::Super(super_value) => contains(left, &super_value.instance),
        Value::Collection(collection) => {
            if collection.kind != crate::collections::CollectionKind::Set {
                // Only set instances support `in`; other collection kinds
                // fall through to the reference's `left in right` TypeError.
                return Err(type_error("in"));
            }
            let data = collection.data.borrow();
            let Value::Array(items) = &*data else {
                return Err(type_error("in"));
            };
            Ok(items
                .borrow()
                .iter()
                .any(|item| crate::collections::set_key_eq(left, item)))
        }
        Value::Range(start, stop, step) => match left.as_numeric().and_then(Numeric::as_int) {
            Some(number) => Ok(match step.cmp(&0) {
                std::cmp::Ordering::Greater => number >= *start && number < *stop,
                std::cmp::Ordering::Less => number <= *start && number > *stop,
                std::cmp::Ordering::Equal => false,
            }),
            None => Err(type_error("in")),
        },
        _ => Err(type_error("in")),
    }
}

// ── unary ───────────────────────────────────────────────────────────────

/// `-value` with Python's `bool` → `int` coercion.
pub fn negate(value: &Value) -> Result<Value, XError> {
    match value.as_numeric() {
        Some(Numeric::Int(number)) => number
            .checked_neg()
            .map(Value::Int)
            .ok_or_else(|| XError::typed("Invalid operand for '-'", "TypeException")),
        Some(Numeric::Float(number)) => Ok(Value::Float(-number)),
        None => Err(XError::typed("Invalid operand for '-'", "TypeException")),
    }
}

/// `+value` with Python's `bool` → `int` coercion.
pub fn plus(value: &Value) -> Result<Value, XError> {
    match value.as_numeric() {
        Some(Numeric::Int(number)) => Ok(Value::Int(number)),
        Some(Numeric::Float(number)) => Ok(Value::Float(number)),
        None => Err(XError::typed("Invalid operand for '+'", "TypeException")),
    }
}

/// `!value`.
pub fn logical_not(value: &Value) -> Value {
    Value::Bool(!is_truthy(value))
}

// ── spread ──────────────────────────────────────────────────────────────

/// The reference's `_spread_values`: arrays, tuples, and strings spread
/// element-wise; anything else is an error.
pub fn spread_values(value: &Value) -> Result<Vec<Value>, XError> {
    match value {
        Value::Array(items) => Ok(items.borrow().clone()),
        Value::Str(text) => Ok(text
            .chars()
            .map(|character| Value::string(character.to_string()))
            .collect()),
        _ => Err(XError::runtime(
            "Spread value must be an array, tuple, or string",
        )),
    }
}

/// Whether `closure` came from a class body (drives `typeOf` only through
/// [`Closure::is_method`]; kept for symmetry with the reference's
/// `_is_class_method`).
pub fn is_class_method(closure: &Closure) -> bool {
    closure.is_method()
}
