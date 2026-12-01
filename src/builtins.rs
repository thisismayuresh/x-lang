//! The builtin global layer: `print`, `range`, parsing helpers, the
//! exception hierarchy, and the `Object` namespace.
//!
//! These names live one level below the module environment (the
//! reference's `globals` fallback), so a program declaration of the same
//! name shadows them. `install` fills the VM's builtin map once at start.

// Natives are invoked through the `NativeFn` signature: arguments arrive
// by value and every result is a `Result`, so the pedantic per-function
// lints about wrapping/consuming do not apply here.
#![allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use crate::runtime::{
    ClassValue, ExceptionValue, NamespaceValue, NativeHost, ObjectKey, ObjectMap, Value, XError,
    stringify, type_of,
};

/// Install every builtin global into `globals` (`args` seeded from
/// `program_args`).
pub fn install<S: std::hash::BuildHasher>(
    globals: &mut HashMap<String, Value, S>,
    program_args: &[String],
) {
    globals.insert(
        "args".to_string(),
        Value::array(program_args.iter().cloned().map(Value::string).collect()),
    );
    globals.insert("print".to_string(), native("print", print));
    globals.insert("range".to_string(), native("range", range));
    globals.insert("typeOf".to_string(), native("typeOf", type_of_builtin));
    globals.insert("parseFloat".to_string(), native("parseFloat", parse_float));
    globals.insert("parseInt".to_string(), native("parseInt", parse_int));
    globals.insert("delete".to_string(), native("delete", delete_indirect));
    globals.insert("sleep".to_string(), native("sleep", sleep));
    globals.insert("input".to_string(), native("input", input));
    globals.insert("trace".to_string(), native("trace", trace));

    // The exception class hierarchy: `Throwable`/`Exception`/`Error` are
    // constructible classes; the leaf types are factory functions that
    // build exception values directly.
    let throwable = exception_class("Throwable", None);
    let exception = exception_class("Exception", Some(Rc::clone(&throwable)));
    let error = exception_class("Error", Some(Rc::clone(&throwable)));
    globals.insert("Throwable".to_string(), Value::Class(throwable));
    globals.insert("Exception".to_string(), Value::Class(exception));
    globals.insert("Error".to_string(), Value::Class(error));
    for name in [
        "RuntimeException",
        "ArithmeticException",
        "TypeException",
        "IllegalArgumentException",
        "IndexOutOfBoundsException",
        "FileSystemException",
        "IOException",
        "HttpException",
        "DatabaseException",
        "DatabaseError",
    ] {
        globals.insert(name.to_string(), native(name, exception_factory(name)));
    }

    globals.insert("Object".to_string(), object_namespace());
}

/// Wrap a plain builtin implementation as a native value.
fn native(
    name: &str,
    func: impl Fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError> + 'static,
) -> Value {
    Value::Native(Rc::new(crate::runtime::Native::new(name, func)))
}

/// An exception class with no members (`Throwable`, `Exception`, `Error`).
fn exception_class(name: &str, parent: Option<Rc<ClassValue>>) -> Rc<ClassValue> {
    Rc::new(ClassValue {
        name: name.to_string(),
        parent,
        is_final: false,
        is_exception_base: true,
        methods: RefCell::new(Vec::new()),
        fields: RefCell::new(Vec::new()),
        static_fields: RefCell::new(ObjectMap::new()),
        nested: RefCell::new(ObjectMap::new()),
    })
}

// ── simple builtins ─────────────────────────────────────────────────────

fn print(host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let rendered: Vec<String> = args.iter().map(stringify).collect();
    host.write_line(&rendered.join(" "));
    Ok(Value::Null)
}

fn range(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(2..=3).contains(&args.len()) {
        return Err(XError::runtime(
            "range expects two or three integer arguments",
        ));
    }
    if args.iter().any(|value| !matches!(value, Value::Int(_))) {
        return Err(XError::runtime("range arguments must be integers"));
    }
    let Value::Int(start) = args[0] else {
        unreachable!("checked above");
    };
    let Value::Int(stop) = args[1] else {
        unreachable!("checked above");
    };
    let step = if args.len() == 3 {
        match args[2] {
            Value::Int(step) => step,
            _ => unreachable!("checked above"),
        }
    } else {
        1
    };
    if step == 0 {
        return Err(XError::runtime("range step cannot be zero"));
    }
    Ok(Value::Range(start, stop, step))
}

fn type_of_builtin(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "typeOf expects one argument, got {}",
            args.len()
        )));
    }
    Ok(Value::string(type_of(&args[0])))
}

fn trace(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("@trace expects one function or class"));
    }
    match &args[0] {
        Value::Function(_) | Value::Class(_) => Ok(args[0].clone()),
        _ => Err(XError::runtime(
            "@trace can only decorate a function or class",
        )),
    }
}

fn delete_indirect(_host: &mut dyn NativeHost, _args: Vec<Value>) -> Result<Value, XError> {
    // Round-use path (`let f = Object.delete;`): the real delete is the
    // compiler's `delete(target)` special case.
    Err(XError::typed(
        "Object.delete must be called as delete(target) or Object.delete(target), \
         for example delete(user.name) or delete(values[0])",
        "IllegalArgumentException",
    ))
}

fn sleep(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "sleep expects one argument, got {}",
            args.len()
        )));
    }
    let milliseconds = number_of_milliseconds("sleep", &args[0])?;
    thread::sleep(Duration::from_millis(milliseconds));
    Ok(Value::Null)
}

/// Validate a sleep duration and return whole milliseconds.
///
/// The `int → float` conversion mirrors Python's (equally lossy past
/// 2⁵³), and the final cast saturates: a duration beyond `u64::MAX`
/// clamps, where Python would sleep effectively forever.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn number_of_milliseconds(operation: &str, value: &Value) -> Result<u64, XError> {
    let milliseconds = match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        _ => {
            return Err(XError::runtime(format!(
                "{operation} duration must be a number of milliseconds"
            )));
        }
    };
    if !milliseconds.is_finite() {
        return Err(XError::runtime(format!(
            "{operation} duration must be a finite number of milliseconds"
        )));
    }
    if milliseconds < 0.0 {
        return Err(XError::runtime(format!(
            "{operation} duration cannot be negative"
        )));
    }
    Ok(milliseconds.round() as u64)
}

fn input(host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() > 2 {
        return Err(XError::runtime(
            "input expects at most two arguments (prompt, expected_type)",
        ));
    }
    if let Some(prompt) = args.first() {
        host.write(&stringify(prompt));
    }
    let line = host.read_line().unwrap_or_default();
    let value = line.trim_end_matches('\n').to_string();
    if let Some(expected) = args.get(1) {
        if let Value::Str(expected) = expected {
            return typed_input(expected.as_ref(), value);
        }
    }
    Ok(Value::string(value))
}

/// Validate `value` against the enhanced-input type name.
fn typed_input(expected: &str, value: String) -> Result<Value, XError> {
    match expected.to_ascii_lowercase().as_str() {
        "int" | "integer" => parse_decimal_i64(&value)
            .map(Value::Int)
            .ok_or_else(|| XError::runtime(format!("Expected integer input, got '{value}'"))),
        "float" | "number" => parse_python_f64(&value)
            .map(Value::Float)
            .ok_or_else(|| XError::runtime(format!("Expected numeric input, got '{value}'"))),
        "bool" | "boolean" => match value.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "y" => Ok(Value::Bool(true)),
            "false" | "0" | "no" | "n" => Ok(Value::Bool(false)),
            _ => Err(XError::runtime(format!(
                "Expected boolean input (true/false), got '{value}'"
            ))),
        },
        "str" | "string" => Ok(Value::string(value)),
        other => Err(XError::runtime(format!("Unsupported input type: {other}"))),
    }
}

// ── parseFloat / parseInt ───────────────────────────────────────────────

fn parse_float(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("parseFloat(text) expects one argument"));
    }
    let Value::Str(text) = &args[0] else {
        return Err(XError::typed(
            format!(
                "parseFloat(text) expects a string, got '{}'",
                value_type_name(&args[0])
            ),
            "IllegalArgumentException",
        ));
    };
    let text = text.as_ref();
    let mut body = text.trim();
    let mut negative = false;
    if let Some(rest) = body.strip_prefix('+') {
        body = rest;
    } else if let Some(rest) = body.strip_prefix('-') {
        negative = true;
        body = rest;
    }
    if body.is_empty() || !decimal_body_is_valid(body) {
        return Err(XError::typed(
            format!("parseFloat cannot parse '{text}' as a number"),
            "IllegalArgumentException",
        ));
    }
    let value: f64 = body.parse().map_err(|_| {
        XError::typed(
            format!("parseFloat cannot parse '{text}' as a number"),
            "IllegalArgumentException",
        )
    })?;
    Ok(Value::Float(if negative { -value } else { value }))
}

/// Sign-less decimal body: `digits[.digits][(e±)digits]`, ASCII only.
fn decimal_body_is_valid(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == 0 {
        if index >= bytes.len() || bytes[index] != b'.' {
            return false;
        }
        index += 1;
        let fraction_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == fraction_start {
            return false;
        }
    } else if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        let fraction_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == fraction_start {
            return false;
        }
    }
    if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
        index += 1;
        if index < bytes.len() && matches!(bytes[index], b'+' | b'-') {
            index += 1;
        }
        let exponent_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == exponent_start {
            return false;
        }
    }
    index == bytes.len()
}

fn parse_int(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(1..=2).contains(&args.len()) {
        return Err(XError::runtime(
            "parseInt(text, radix?) expects one or two arguments",
        ));
    }
    let Value::Str(text) = &args[0] else {
        return Err(XError::typed(
            format!(
                "parseInt(text, radix?) expects a string, got '{}'",
                value_type_name(&args[0])
            ),
            "IllegalArgumentException",
        ));
    };
    let text = text.as_ref();
    let radix = if args.len() == 2 {
        match &args[1] {
            Value::Int(number) if (2..=36).contains(number) => *number as u32,
            _ => {
                return Err(XError::typed(
                    "parseInt radix must be an integer between 2 and 36",
                    "IllegalArgumentException",
                ));
            }
        }
    } else {
        10
    };
    let mut body = text.trim();
    let mut negative = false;
    if let Some(rest) = body.strip_prefix('+') {
        body = rest;
    } else if let Some(rest) = body.strip_prefix('-') {
        negative = true;
        body = rest;
    }
    if body.is_empty() {
        return Err(XError::typed(
            format!("parseInt cannot parse '{text}' as an integer"),
            "IllegalArgumentException",
        ));
    }
    let mut value: i64 = 0;
    for character in body.chars() {
        let digit = if character.is_ascii_digit() {
            i64::from(character as u8 - b'0')
        } else if character.is_ascii_lowercase() {
            i64::from(character as u8 - b'a' + 10)
        } else if character.is_ascii_uppercase() {
            i64::from(character as u8 - b'A' + 10)
        } else {
            return Err(XError::typed(
                format!("parseInt cannot parse '{text}': '{character}' is not a valid digit"),
                "IllegalArgumentException",
            ));
        };
        if digit >= i64::from(radix) {
            return Err(XError::typed(
                format!(
                    "parseInt cannot parse '{text}': '{character}' is not a valid digit in radix {radix}"
                ),
                "IllegalArgumentException",
            ));
        }
        value = value
            .checked_mul(i64::from(radix))
            .and_then(|value| value.checked_add(digit))
            .ok_or_else(|| {
                XError::typed(
                    format!("parseInt cannot parse '{text}' as an integer"),
                    "IllegalArgumentException",
                )
            })?;
    }
    Ok(Value::Int(if negative { -value } else { value }))
}

/// The reference's `_value_type_name` (error messages only).
fn value_type_name(value: &Value) -> String {
    match value {
        Value::Undefined | Value::Unbound => "undefined".to_string(),
        Value::Null => "null".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Int(_) => "integer".to_string(),
        Value::Float(_) => "float".to_string(),
        Value::Str(_) => "string".to_string(),
        Value::Array(_) => "array".to_string(),
        Value::Instance(instance) => instance.class.name.clone(),
        _ => "object".to_string(),
    }
}

/// Python `int(text)` for the enhanced-input validator: surrounding
/// whitespace, one sign, ASCII digits.
fn parse_decimal_i64(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    let (negative, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let magnitude: i64 = digits.parse().ok()?;
    Some(if negative { -magnitude } else { magnitude })
}

/// Python `float(text)` for the enhanced-input validator: whitespace,
/// sign, decimal/exponent, plus `inf`/`nan`.
fn parse_python_f64(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    let (negative, body) = match lower.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, lower.strip_prefix('+').unwrap_or(&lower)),
    };
    if body == "inf" || body == "infinity" {
        return Some(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if body == "nan" {
        return Some(f64::NAN);
    }
    trimmed.parse::<f64>().ok()
}

// ── exception factories ─────────────────────────────────────────────────

/// `IOException("msg" [, cause])` and friends: one or two arguments.
fn exception_factory(
    name: &'static str,
) -> impl Fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError> {
    move |_host, args| {
        if !(1..=2).contains(&args.len()) {
            return Err(XError::runtime(format!(
                "{name} expects a message and optional cause"
            )));
        }
        let mut exception = ExceptionValue::new(name, stringify(&args[0]));
        if let Some(cause) = args.get(1) {
            exception.cause = Some(cause.clone());
        }
        Ok(Value::Exception(Rc::new(exception)))
    }
}

// ── the Object namespace ────────────────────────────────────────────────

fn object_namespace() -> Value {
    let mut entries = ObjectMap::new();
    entries.set(
        ObjectKey::Str(Rc::from("keys")),
        native("Object.keys", object_keys),
    );
    entries.set(
        ObjectKey::Str(Rc::from("values")),
        native("Object.values", object_values),
    );
    entries.set(
        ObjectKey::Str(Rc::from("entries")),
        native("Object.entries", object_entries),
    );
    entries.set(
        ObjectKey::Str(Rc::from("assign")),
        native("Object.assign", object_assign),
    );
    entries.set(
        ObjectKey::Str(Rc::from("hasOwn")),
        native("Object.hasOwn", object_has_own),
    );
    entries.set(
        ObjectKey::Str(Rc::from("delete")),
        native("Object.delete", delete_indirect),
    );
    Value::Namespace(Rc::new(NamespaceValue {
        label: Some("namespace Object".to_string()),
        entries: RefCell::new(entries),
    }))
}

/// The single-object argument shared by `keys`/`values`/`entries`.
fn object_record(operation: &str, args: &[Value]) -> Result<Rc<RefCell<ObjectMap>>, XError> {
    match args {
        [Value::Object(map)] => Ok(Rc::clone(map)),
        _ => Err(XError::runtime(format!(
            "Object.{operation} expects one object"
        ))),
    }
}

fn object_keys(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let map = object_record("keys", &args)?;
    let keys = map
        .borrow()
        .keys()
        .map(|key| Value::string(key.to_string()))
        .collect();
    Ok(Value::array(keys))
}

fn object_values(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let map = object_record("values", &args)?;
    let values = map
        .borrow()
        .iter()
        .map(|(_, value)| value.clone())
        .collect();
    Ok(Value::array(values))
}

fn object_entries(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let map = object_record("entries", &args)?;
    let entries = map
        .borrow()
        .iter()
        .map(|(key, value)| Value::array(vec![Value::string(key.to_string()), value.clone()]))
        .collect();
    Ok(Value::array(entries))
}

fn object_assign(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let (target, sources) = args
        .split_first()
        .ok_or_else(|| XError::runtime("Object.assign expects a target object"))?;
    let Value::Object(target) = target else {
        return Err(XError::runtime("Object.assign expects a target object"));
    };
    for source in sources {
        let Value::Object(source) = source else {
            return Err(XError::runtime("Object.assign sources must be objects"));
        };
        let entries: Vec<(ObjectKey, Value)> = source
            .borrow()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        target.borrow_mut().extend(entries);
    }
    Ok(Value::Object(Rc::clone(target)))
}

fn object_has_own(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    match &args[..] {
        [Value::Object(map), Value::Str(key)] => Ok(Value::Bool(
            map.borrow().contains(&ObjectKey::Str(Rc::clone(key))),
        )),
        _ => Err(XError::runtime(
            "Object.hasOwn expects an object and a string key",
        )),
    }
}
