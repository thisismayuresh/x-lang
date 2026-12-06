//! The builtin global layer: `print`, `range`, parsing helpers, the
//! exception hierarchy, the `Object` namespace, and the `System` tree
//! (`Console`, `FileSystem`, `Math`, `process`, `Throwable`).
//!
//! These names live one level below the module environment (the
//! reference's `globals` fallback), so a program declaration of the same
//! name shadows them. `install` fills the VM's builtin map once at start.

// Natives are invoked through the `NativeFn` signature: arguments arrive
// by value and every result is a `Result`, so the pedantic per-function
// lints about wrapping/consuming do not apply here.
#![allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use crate::runtime::{
    ClassValue, ExceptionValue, NamespaceValue, NativeHost, ObjectKey, ObjectMap, PromiseState,
    Value, XError, await_value, stringify, type_of, value_type_name,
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
    globals.insert("System".to_string(), system_namespace());

    // Short-name collection classes (`new Stack()` without an import).
    // The reference installs these for the `collections` feature; the
    // Rust build has no x.toml loader, so they are always present.
    for kind in crate::collections::CollectionKind::all() {
        globals.insert(
            kind.name().to_string(),
            Value::CollectionClass(Rc::new(crate::collections::CollectionClass { kind })),
        );
    }
    if let Some(linked_list) = globals.get("LinkedList") {
        globals.insert("List".to_string(), linked_list.clone());
    }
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
        implemented_types: Vec::new(),
        generic_parameters: Vec::new(),
        trace: Cell::new(false),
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
        Value::Function(closure) => {
            closure.trace.set(true);
            Ok(args[0].clone())
        }
        Value::Class(class) => {
            class.trace.set(true);
            Ok(args[0].clone())
        }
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
    if let Some(Value::Str(expected)) = args.get(1) {
        return typed_input(expected.as_ref(), value);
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

// ── the System tree ─────────────────────────────────────────────────────

/// Build a labeled namespace from `(name, value)` pairs.
fn ns(label: &str, entries: Vec<(&str, Value)>) -> Value {
    let mut map = ObjectMap::new();
    for (name, value) in entries {
        map.set(ObjectKey::Str(Rc::from(name)), value);
    }
    Value::Namespace(Rc::new(NamespaceValue {
        label: Some(label.to_string()),
        entries: RefCell::new(map),
    }))
}

/// `System` — the standard-library root available without an import.
fn system_namespace() -> Value {
    let mut io_entries: Vec<(&str, Value)> = vec![("Console", console_namespace())];
    // The browser playground has no host filesystem: `FileSystem` is
    // compiled out of the wasm target entirely (same spirit as the
    // reference playground turning the `filesystem` feature off).
    #[cfg(not(target_arch = "wasm32"))]
    io_entries.push(("FileSystem", file_system_namespace()));
    io_entries.push(("Network", network_namespace()));
    let mut utils_entries: Vec<(&str, Value)> = vec![
        ("Math", math_namespace()),
        ("Collections", collections_namespace()),
    ];
    utils_entries.push(("JSON", json_namespace()));
    // Crypto backs the host-only file-vault example. The wasm playground
    // has no filesystem, so keeping the namespace host-only also keeps the
    // browser binary lean.
    #[cfg(not(target_arch = "wasm32"))]
    utils_entries.push(("Crypto", crypto_namespace()));
    let mut process_entries: Vec<(&str, Value)> = vec![
        ("exit", native("process.exit", process_exit)),
        ("Environment", environment_namespace()),
    ];
    process_entries.push(("args", native("process.args", process_args)));
    let concurrent_entries: Vec<(&str, Value)> = vec![
        ("Thread", thread_namespace()),
        ("Async", async_namespace()),
        ("Lock", native("Lock", lock_factory)),
    ];
    ns(
        "namespace System",
        vec![
            ("io", ns("namespace io", io_entries)),
            ("utils", ns("namespace utils", utils_entries)),
            ("process", ns("namespace process", process_entries)),
            ("concurrent", ns("namespace concurrent", concurrent_entries)),
            ("Throwable", throwable_namespace()),
        ],
    )
}

// ── System.io.Console ───────────────────────────────────────────────────

fn console_namespace() -> Value {
    ns(
        "namespace Console",
        vec![
            ("print", native("Console.print", console_print)),
            ("input", native("Console.input", console_input)),
        ],
    )
}

fn console_print(host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    print(host, args)
}

fn console_input(host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    input(host, args)
}

// ── System.io.FileSystem ────────────────────────────────────────────────
//
// Host-only: every op touches `std::fs`. Compiled out of the wasm
// playground target — `System.io.FileSystem` is simply absent there, so
// `import System.io.FileSystem` fails at bind time with the usual
// "has no member" diagnostic instead of shipping a fake in-browser FS.

#[cfg(not(target_arch = "wasm32"))]
fn file_system_namespace() -> Value {
    let mut entries: Vec<(&str, Value)> = vec![
        ("exists", native("FileSystem.exists", fs_exists)),
        ("isFile", native("FileSystem.isFile", fs_is_file)),
        (
            "isDirectory",
            native("FileSystem.isDirectory", fs_is_directory),
        ),
        ("readText", native("FileSystem.readText", fs_read_text)),
        ("writeText", native("FileSystem.writeText", fs_write_text)),
        (
            "appendText",
            native("FileSystem.appendText", fs_append_text),
        ),
        ("size", native("FileSystem.size", fs_size)),
        ("readBytes", native("FileSystem.readBytes", fs_read_bytes)),
        (
            "writeBytes",
            native("FileSystem.writeBytes", fs_write_bytes),
        ),
        (
            "overwriteBytes",
            native("FileSystem.overwriteBytes", fs_overwrite_bytes),
        ),
        (
            "appendBytes",
            native("FileSystem.appendBytes", fs_append_bytes),
        ),
        (
            "createDirectory",
            native("FileSystem.createDirectory", fs_create_directory),
        ),
        (
            "listDirectory",
            native("FileSystem.listDirectory", fs_list_directory),
        ),
        (
            "deleteFile",
            native("FileSystem.deleteFile", fs_delete_file),
        ),
        (
            "deleteDirectory",
            native("FileSystem.deleteDirectory", fs_delete_directory),
        ),
    ];
    // Async twins share the sync implementation: this VM's `await` is a
    // no-op on plain values, matching the reference's thread offload for
    // hosts without a real event loop.
    let async_pairs: [(
        &str,
        fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError>,
    ); 15] = [
        ("existsAsync", fs_exists),
        ("isFileAsync", fs_is_file),
        ("isDirectoryAsync", fs_is_directory),
        ("readTextAsync", fs_read_text),
        ("writeTextAsync", fs_write_text),
        ("appendTextAsync", fs_append_text),
        ("sizeAsync", fs_size),
        ("readBytesAsync", fs_read_bytes),
        ("writeBytesAsync", fs_write_bytes),
        ("overwriteBytesAsync", fs_overwrite_bytes),
        ("appendBytesAsync", fs_append_bytes),
        ("createDirectoryAsync", fs_create_directory),
        ("listDirectoryAsync", fs_list_directory),
        ("deleteFileAsync", fs_delete_file),
        ("deleteDirectoryAsync", fs_delete_directory),
    ];
    for (name, func) in async_pairs {
        entries.push((name, native(name, func)));
    }
    ns("namespace FileSystem", entries)
}

/// Pull the single string path argument shared by every `FileSystem` op.
#[cfg(not(target_arch = "wasm32"))]
fn fs_path(operation: &str, args: &[Value]) -> Result<std::path::PathBuf, XError> {
    if args.len() != 1 {
        return Err(XError::typed(
            format!("FileSystem.{operation} expects one argument"),
            "TypeException",
        ));
    }
    match &args[0] {
        Value::Str(text) => Ok(std::path::PathBuf::from(text.as_ref())),
        other => Err(XError::typed(
            format!(
                "FileSystem.{operation} expects a string path, got '{}'",
                value_type_name(other)
            ),
            "TypeException",
        )),
    }
}

/// Wrap an I/O failure as `FileSystemException` with the operation context.
#[cfg(not(target_arch = "wasm32"))]
fn fs_error(operation: &str, path: &std::path::Path, error: std::io::Error) -> XError {
    XError::typed(
        format!("Cannot {operation} '{}': {error}", path.display()),
        "FileSystemException",
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_exists(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("exists", &args)?;
    match std::fs::metadata(&path) {
        Ok(_) => Ok(Value::Bool(true)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Bool(false)),
        Err(error) => Err(fs_error("check", &path, error)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_is_file(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("isFile", &args)?;
    match std::fs::metadata(&path) {
        Ok(metadata) => Ok(Value::Bool(metadata.is_file())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Bool(false)),
        Err(error) => Err(fs_error("check", &path, error)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_is_directory(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("isDirectory", &args)?;
    match std::fs::metadata(&path) {
        Ok(metadata) => Ok(Value::Bool(metadata.is_dir())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Bool(false)),
        Err(error) => Err(fs_error("check", &path, error)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_read_text(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("readText", &args)?;
    std::fs::read_to_string(&path)
        .map(Value::string)
        .map_err(|error| fs_error("read text file", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_write_text(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "FileSystem.writeText expects a path and content",
            "TypeException",
        ));
    }
    let Value::Str(path_text) = &args[0] else {
        return Err(XError::typed(
            "FileSystem.writeText expects a string path",
            "TypeException",
        ));
    };
    let Value::Str(content) = &args[1] else {
        return Err(XError::typed(
            "FileSystem.writeText expects string content",
            "TypeException",
        ));
    };
    let path = std::path::PathBuf::from(path_text.as_ref());
    std::fs::write(&path, content.as_ref())
        .map(|()| Value::Null)
        .map_err(|error| fs_error("write text file", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_append_text(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "FileSystem.appendText expects a path and content",
            "TypeException",
        ));
    }
    let Value::Str(path_text) = &args[0] else {
        return Err(XError::typed(
            "FileSystem.appendText expects a string path",
            "TypeException",
        ));
    };
    let Value::Str(content) = &args[1] else {
        return Err(XError::typed(
            "FileSystem.appendText expects string content",
            "TypeException",
        ));
    };
    let path = std::path::PathBuf::from(path_text.as_ref());
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| fs_error("append to text file", &path, error))?;
    file.write_all(content.as_bytes())
        .map(|()| Value::Null)
        .map_err(|error| fs_error("append to text file", &path, error))
}

/// One `FileSystem.readBytes` chunk may not exceed this many bytes. The
/// vault example defaults to 512 KiB, so the cap only catches accidents.
#[cfg(not(target_arch = "wasm32"))]
const MAX_READ_BYTES: usize = 64 * 1024 * 1024;

/// Interpret a string or an integer array of byte values as raw bytes.
#[cfg(not(target_arch = "wasm32"))]
fn value_as_bytes(operation: &str, value: &Value) -> Result<Vec<u8>, XError> {
    match value {
        Value::Str(text) => Ok(text.as_bytes().to_vec()),
        Value::Array(items) => {
            let items = items.borrow();
            let mut bytes = Vec::with_capacity(items.len());
            for item in items.iter() {
                let Value::Int(number) = item else {
                    return Err(XError::typed(
                        format!(
                            "{operation} expects an array of byte integers, found '{}'",
                            value_type_name(item)
                        ),
                        "TypeException",
                    ));
                };
                let Ok(byte) = u8::try_from(*number) else {
                    return Err(XError::typed(
                        format!("{operation} byte values must be between 0 and 255, got {number}"),
                        "TypeException",
                    ));
                };
                bytes.push(byte);
            }
            Ok(bytes)
        }
        other => Err(XError::typed(
            format!(
                "{operation} expects a string or byte array, got '{}'",
                value_type_name(other)
            ),
            "TypeException",
        )),
    }
}

/// Wrap raw bytes as an X integer array.
#[cfg(not(target_arch = "wasm32"))]
fn bytes_as_value(bytes: Vec<u8>) -> Value {
    Value::array(
        bytes
            .into_iter()
            .map(|byte| Value::Int(i64::from(byte)))
            .collect(),
    )
}

/// Parse a non-negative `integer` argument.
#[cfg(not(target_arch = "wasm32"))]
fn non_negative_int(operation: &str, value: &Value) -> Result<u64, XError> {
    let Value::Int(number) = value else {
        return Err(XError::typed(
            format!(
                "{operation} expects an integer, got '{}'",
                value_type_name(value)
            ),
            "TypeException",
        ));
    };
    u64::try_from(*number).map_err(|_| {
        XError::typed(
            format!("{operation} must be a non-negative integer, got {number}"),
            "IllegalArgumentException",
        )
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_size(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("size", &args)?;
    let metadata = std::fs::metadata(&path).map_err(|error| fs_error("stat", &path, error))?;
    let length = i64::try_from(metadata.len()).unwrap_or(i64::MAX);
    Ok(Value::Int(length))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_read_bytes(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 3 {
        return Err(XError::typed(
            "FileSystem.readBytes expects a path, offset, and length",
            "TypeException",
        ));
    }
    let path = fs_path("readBytes", &args[..1])?;
    let offset = non_negative_int("FileSystem.readBytes offset", &args[1])?;
    let length = non_negative_int("FileSystem.readBytes length", &args[2])?;
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    if length > MAX_READ_BYTES {
        return Err(XError::typed(
            format!(
                "FileSystem.readBytes length {length} exceeds the {MAX_READ_BYTES}-byte chunk limit"
            ),
            "IllegalArgumentException",
        ));
    }

    let mut file = std::fs::File::open(&path).map_err(|error| fs_error("open", &path, error))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| fs_error("seek in", &path, error))?;
    let mut buffer = Vec::with_capacity(length);
    file.take(length as u64)
        .read_to_end(&mut buffer)
        .map_err(|error| fs_error("read bytes from", &path, error))?;
    Ok(bytes_as_value(buffer))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_write_bytes(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "FileSystem.writeBytes expects a path and byte array or string",
            "TypeException",
        ));
    }
    let Value::Str(path_text) = &args[0] else {
        return Err(XError::typed(
            "FileSystem.writeBytes expects a string path",
            "TypeException",
        ));
    };
    let bytes = value_as_bytes("FileSystem.writeBytes", &args[1])?;
    let path = std::path::PathBuf::from(path_text.as_ref());
    std::fs::write(&path, bytes)
        .map(|()| Value::Null)
        .map_err(|error| fs_error("write bytes to", &path, error))
}

/// Overwrite bytes at `offset` without truncating the file first, so a
/// caller can stream over an existing file in place (the file-vault
/// `shred` path relies on this). Writes past EOF extend the file.
#[cfg(not(target_arch = "wasm32"))]
fn fs_overwrite_bytes(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 3 {
        return Err(XError::typed(
            "FileSystem.overwriteBytes expects a path, offset, and byte array or string",
            "TypeException",
        ));
    }
    let path = fs_path("overwriteBytes", &args[..1])?;
    let offset = non_negative_int("FileSystem.overwriteBytes offset", &args[1])?;
    let bytes = value_as_bytes("FileSystem.overwriteBytes", &args[2])?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .map_err(|error| fs_error("open for overwrite", &path, error))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| fs_error("seek in", &path, error))?;
    file.write_all(&bytes)
        .map_err(|error| fs_error("overwrite bytes in", &path, error))?;
    file.flush()
        .map(|()| Value::Null)
        .map_err(|error| fs_error("flush", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_append_bytes(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "FileSystem.appendBytes expects a path and byte array or string",
            "TypeException",
        ));
    }
    let Value::Str(path_text) = &args[0] else {
        return Err(XError::typed(
            "FileSystem.appendBytes expects a string path",
            "TypeException",
        ));
    };
    let bytes = value_as_bytes("FileSystem.appendBytes", &args[1])?;
    let path = std::path::PathBuf::from(path_text.as_ref());
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| fs_error("open for append", &path, error))?;
    file.write_all(&bytes)
        .map(|()| Value::Null)
        .map_err(|error| fs_error("append bytes to", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_create_directory(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("createDirectory", &args)?;
    std::fs::create_dir_all(&path)
        .map(|()| Value::Null)
        .map_err(|error| fs_error("create directory", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_list_directory(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("listDirectory", &args)?;
    let mut names: Vec<String> = std::fs::read_dir(&path)
        .map_err(|error| fs_error("list directory", &path, error))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(Value::array(names.into_iter().map(Value::string).collect()))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_delete_file(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("deleteFile", &args)?;
    std::fs::remove_file(&path)
        .map(|()| Value::Null)
        .map_err(|error| fs_error("delete file", &path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_delete_directory(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let path = fs_path("deleteDirectory", &args)?;
    std::fs::remove_dir(&path)
        .map(|()| Value::Null)
        .map_err(|error| fs_error("delete directory", &path, error))
}

// ── System.utils.Crypto (host only) ─────────────────────────────────────

#[cfg(not(target_arch = "wasm32"))]
fn crypto_namespace() -> Value {
    ns(
        "namespace Crypto",
        vec![
            (
                "randomBytes",
                native("Crypto.randomBytes", crypto_random_bytes),
            ),
            ("sha256", native("Crypto.sha256", crypto_sha256)),
            (
                "hmacSha256",
                native("Crypto.hmacSha256", crypto_hmac_sha256),
            ),
            ("pbkdf2", native("Crypto.pbkdf2", crypto_pbkdf2)),
            ("streamXor", native("Crypto.streamXor", crypto_stream_xor)),
            (
                "aes256CtrXor",
                native("Crypto.aes256CtrXor", crypto_aes256_ctr_xor),
            ),
            (
                "aes256EncryptBlock",
                native("Crypto.aes256EncryptBlock", crypto_aes256_encrypt_block),
            ),
        ],
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn hex_encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_random_bytes(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::typed(
            "Crypto.randomBytes expects a byte count",
            "TypeException",
        ));
    }
    let count = non_negative_int("Crypto.randomBytes count", &args[0])?;
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if count > 1024 * 1024 {
        return Err(XError::typed(
            "Crypto.randomBytes count must not exceed 1048576 bytes",
            "IllegalArgumentException",
        ));
    }
    let bytes = crate::crypto::random_bytes(count).map_err(|error| {
        XError::typed(format!("Cannot read random bytes: {error}"), "IOException")
    })?;
    Ok(bytes_as_value(bytes))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_sha256(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::typed(
            "Crypto.sha256 expects a string or byte array",
            "TypeException",
        ));
    }
    let bytes = value_as_bytes("Crypto.sha256", &args[0])?;
    Ok(Value::string(hex_encode(&crate::crypto::sha256(&bytes))))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_hmac_sha256(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "Crypto.hmacSha256 expects a key and data",
            "TypeException",
        ));
    }
    let key = value_as_bytes("Crypto.hmacSha256 key", &args[0])?;
    let data = value_as_bytes("Crypto.hmacSha256 data", &args[1])?;
    Ok(Value::string(hex_encode(&crate::crypto::hmac_sha256(
        &key, &data,
    ))))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_pbkdf2(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 4 {
        return Err(XError::typed(
            "Crypto.pbkdf2 expects password, salt, iterations, and output length",
            "TypeException",
        ));
    }
    let password = value_as_bytes("Crypto.pbkdf2 password", &args[0])?;
    let salt = value_as_bytes("Crypto.pbkdf2 salt", &args[1])?;
    let iterations = non_negative_int("Crypto.pbkdf2 iterations", &args[2])?;
    let length = non_negative_int("Crypto.pbkdf2 output length", &args[3])?;

    let iterations = u32::try_from(iterations).map_err(|_| {
        XError::typed(
            "Crypto.pbkdf2 iterations must fit in 32 bits",
            "IllegalArgumentException",
        )
    })?;
    if iterations == 0 {
        return Err(XError::typed(
            "Crypto.pbkdf2 iterations must be at least 1",
            "IllegalArgumentException",
        ));
    }
    if iterations > 10_000_000 {
        return Err(XError::typed(
            "Crypto.pbkdf2 iterations must not exceed 10000000",
            "IllegalArgumentException",
        ));
    }
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    if !(1..=4096).contains(&length) {
        return Err(XError::typed(
            "Crypto.pbkdf2 output length must be between 1 and 4096 bytes",
            "IllegalArgumentException",
        ));
    }

    let derived = crate::crypto::pbkdf2_hmac_sha256(&password, &salt, iterations, length);
    Ok(bytes_as_value(derived))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_stream_xor(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 4 {
        return Err(XError::typed(
            "Crypto.streamXor expects data, key, nonce, and byte offset",
            "TypeException",
        ));
    }
    let data = value_as_bytes("Crypto.streamXor data", &args[0])?;
    let key = value_as_bytes("Crypto.streamXor key", &args[1])?;
    let nonce = value_as_bytes("Crypto.streamXor nonce", &args[2])?;
    let offset = non_negative_int("Crypto.streamXor offset", &args[3])?;
    if nonce.is_empty() || nonce.len() > 64 {
        return Err(XError::typed(
            "Crypto.streamXor nonce must be between 1 and 64 bytes",
            "IllegalArgumentException",
        ));
    }
    if key.is_empty() {
        return Err(XError::typed(
            "Crypto.streamXor key must not be empty",
            "IllegalArgumentException",
        ));
    }
    Ok(bytes_as_value(crate::crypto::hmac_ctr_xor(
        &data, &key, &nonce, offset,
    )))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_aes256_ctr_xor(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 4 {
        return Err(XError::typed(
            "Crypto.aes256CtrXor expects data, key, nonce, and byte offset",
            "TypeException",
        ));
    }
    let data = value_as_bytes("Crypto.aes256CtrXor data", &args[0])?;
    let key = value_as_bytes("Crypto.aes256CtrXor key", &args[1])?;
    let nonce = value_as_bytes("Crypto.aes256CtrXor nonce", &args[2])?;
    let offset = non_negative_int("Crypto.aes256CtrXor offset", &args[3])?;

    let key: [u8; 32] = key.try_into().map_err(|_| {
        XError::typed(
            "Crypto.aes256CtrXor key must be exactly 32 bytes",
            "IllegalArgumentException",
        )
    })?;
    let nonce: [u8; 16] = nonce.try_into().map_err(|_| {
        XError::typed(
            "Crypto.aes256CtrXor nonce must be exactly 16 bytes",
            "IllegalArgumentException",
        )
    })?;

    Ok(bytes_as_value(crate::crypto::aes256_ctr_xor(
        &data, &key, &nonce, offset,
    )))
}

#[cfg(not(target_arch = "wasm32"))]
fn crypto_aes256_encrypt_block(
    _host: &mut dyn NativeHost,
    args: Vec<Value>,
) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::typed(
            "Crypto.aes256EncryptBlock expects a key and a 16-byte block",
            "TypeException",
        ));
    }
    let key = value_as_bytes("Crypto.aes256EncryptBlock key", &args[0])?;
    let block = value_as_bytes("Crypto.aes256EncryptBlock block", &args[1])?;

    let key: [u8; 32] = key.try_into().map_err(|_| {
        XError::typed(
            "Crypto.aes256EncryptBlock key must be exactly 32 bytes",
            "IllegalArgumentException",
        )
    })?;
    let block: [u8; 16] = block.try_into().map_err(|_| {
        XError::typed(
            "Crypto.aes256EncryptBlock block must be exactly 16 bytes",
            "IllegalArgumentException",
        )
    })?;

    Ok(bytes_as_value(
        crate::crypto::aes256_encrypt_block(&key, &block).to_vec(),
    ))
}

// ── System.io.Network (stub until real HTTP lands) ──────────────────────

fn network_namespace() -> Value {
    ns(
        "namespace Network",
        vec![(
            "http",
            ns(
                "namespace http",
                vec![("fetch", native("http.fetch", http_fetch_unavailable))],
            ),
        )],
    )
}

fn http_fetch_unavailable(_host: &mut dyn NativeHost, _args: Vec<Value>) -> Result<Value, XError> {
    Err(XError::typed(
        "http.fetch is not available in this build yet",
        "HttpException",
    ))
}

// ── System.utils.Collections ────────────────────────────────────────────

/// `System.utils.Collections` — the seven constructible collection
/// classes; `List` is the same value as `LinkedList` (the reference's
/// alias), so `List === LinkedList`.
fn collections_namespace() -> Value {
    let mut classes: Vec<(&str, Rc<crate::collections::CollectionClass>)> = Vec::new();
    for kind in crate::collections::CollectionKind::all() {
        classes.push((
            kind.name(),
            Rc::new(crate::collections::CollectionClass { kind }),
        ));
    }
    let mut entries: Vec<(&str, Value)> = Vec::new();
    for (name, class) in &classes {
        entries.push((name, Value::CollectionClass(Rc::clone(class))));
    }
    if let Some((_, linked_list)) = classes.iter().find(|(name, _)| *name == "LinkedList") {
        entries.push(("List", Value::CollectionClass(Rc::clone(linked_list))));
    }
    ns("namespace Collections", entries)
}

// ── System.utils.Math ───────────────────────────────────────────────────

fn math_namespace() -> Value {
    ns(
        "namespace Math",
        vec![
            ("pi", Value::Float(std::f64::consts::PI)),
            ("e", Value::Float(std::f64::consts::E)),
            ("tau", Value::Float(std::f64::consts::TAU)),
            ("inf", Value::Float(f64::INFINITY)),
            ("nan", Value::Float(f64::NAN)),
            // Port-only JS-style spellings (precedent: the `JSON.stringify`
            // alias). The reference's Math has `inf`/`nan` only and rejects
            // these with "Object has no field 'Infinity'"; bare `Infinity`
            // is `Name 'Infinity' is not defined` there and here.
            ("Infinity", Value::Float(f64::INFINITY)),
            ("NaN", Value::Float(f64::NAN)),
            ("abs", native("Math.abs", math_abs)),
            ("sin", native("Math.sin", math_sin)),
            ("cos", native("Math.cos", math_cos)),
            ("tan", native("Math.tan", math_tan)),
            ("asin", native("Math.asin", math_asin)),
            ("acos", native("Math.acos", math_acos)),
            ("atan", native("Math.atan", math_atan)),
            ("atan2", native("Math.atan2", math_atan2)),
            ("sinh", native("Math.sinh", math_sinh)),
            ("cosh", native("Math.cosh", math_cosh)),
            ("tanh", native("Math.tanh", math_tanh)),
            ("exp", native("Math.exp", math_exp)),
            ("log", native("Math.log", math_log)),
            ("log2", native("Math.log2", math_log2)),
            ("log10", native("Math.log10", math_log10)),
            ("sqrt", native("Math.sqrt", math_sqrt)),
            ("cbrt", native("Math.cbrt", math_cbrt)),
            ("pow", native("Math.pow", math_pow)),
            ("hypot", native("Math.hypot", math_hypot)),
            ("floor", native("Math.floor", math_floor)),
            ("ceil", native("Math.ceil", math_ceil)),
            ("round", native("Math.round", math_round)),
            ("trunc", native("Math.trunc", math_trunc)),
            ("sign", native("Math.sign", math_sign)),
            ("min", native("Math.min", math_min)),
            ("max", native("Math.max", math_max)),
            ("random", native("Math.random", math_random)),
            ("randomInt", native("Math.randomInt", math_random_int)),
            ("degrees", native("Math.degrees", math_degrees)),
            ("radians", native("Math.radians", math_radians)),
            ("isclose", native("Math.isclose", math_isclose)),
            ("factorial", native("Math.factorial", math_factorial)),
            ("gcd", native("Math.gcd", math_gcd)),
            ("lcm", native("Math.lcm", math_lcm)),
            ("perm", native("Math.perm", math_perm)),
            ("comb", native("Math.comb", math_comb)),
        ],
    )
}

/// Coerce one Math argument to `f64`, rejecting bools and non-numbers.
fn math_number(value: &Value) -> Result<f64, XError> {
    match value {
        Value::Int(number) => Ok(*number as f64),
        Value::Float(number) => Ok(*number),
        _ => Err(XError::runtime("Math functions expect a number")),
    }
}

fn math_unary(operation: &str, args: &[Value], func: impl Fn(f64) -> f64) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.{operation} expects 1 argument, got {}",
            args.len()
        )));
    }
    Ok(Value::Float(func(math_number(&args[0])?)))
}

fn math_binary(
    operation: &str,
    args: &[Value],
    func: impl Fn(f64, f64) -> f64,
) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::runtime(format!(
            "Math.{operation} expects 2 arguments, got {}",
            args.len()
        )));
    }
    Ok(Value::Float(func(
        math_number(&args[0])?,
        math_number(&args[1])?,
    )))
}

fn math_variadic(
    operation: &str,
    args: &[Value],
    func: impl Fn(&[f64]) -> f64,
) -> Result<Value, XError> {
    if args.is_empty() {
        return Err(XError::runtime(format!(
            "Math.{operation} expects at least 1 argument"
        )));
    }
    let numbers = args
        .iter()
        .map(math_number)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Float(func(&numbers)))
}

fn math_abs(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.abs expects 1 argument, got {}",
            args.len()
        )));
    }
    // Preserve integer type for integer input (Python `abs`).
    match &args[0] {
        Value::Int(number) => Ok(Value::Int(number.saturating_abs())),
        other => Ok(Value::Float(math_number(other)?.abs())),
    }
}

fn math_sin(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("sin", &a, f64::sin)
}
fn math_cos(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("cos", &a, f64::cos)
}
fn math_tan(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("tan", &a, f64::tan)
}
fn math_asin(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("asin", &a, f64::asin)
}
fn math_acos(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("acos", &a, f64::acos)
}
fn math_atan(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("atan", &a, f64::atan)
}
fn math_atan2(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_binary("atan2", &a, f64::atan2)
}
fn math_sinh(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("sinh", &a, f64::sinh)
}
fn math_cosh(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("cosh", &a, f64::cosh)
}
fn math_tanh(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("tanh", &a, f64::tanh)
}
fn math_exp(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("exp", &a, f64::exp)
}
fn math_sqrt(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("sqrt", &a, f64::sqrt)
}
fn math_cbrt(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("cbrt", &a, f64::cbrt)
}
fn math_log2(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("log2", &a, f64::log2)
}
fn math_log10(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("log10", &a, f64::log10)
}
fn math_pow(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    if a.len() != 2 {
        return Err(XError::runtime(format!(
            "Math.pow expects 2 arguments, got {}",
            a.len()
        )));
    }
    let base = math_number(&a[0])?;
    let exponent = math_number(&a[1])?;
    let result = base.powf(exponent);
    // The port keeps JS-style `nan`/`inf` for domain edge cases (matching
    // the existing math matrix), but a finite overflow like `9^999999999`
    // is the reference's `math range error`.
    if result.is_infinite() && base.abs() > 1.0 && exponent > 0.0 {
        Err(XError::runtime("math range error"))
    } else {
        Ok(Value::Float(result))
    }
}
fn math_degrees(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("degrees", &a, f64::to_degrees)
}
fn math_radians(_h: &mut dyn NativeHost, a: Vec<Value>) -> Result<Value, XError> {
    math_unary("radians", &a, f64::to_radians)
}

fn math_log(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(1..=2).contains(&args.len()) {
        return Err(XError::runtime(format!(
            "Math.log expects 1 or 2 arguments, got {}",
            args.len()
        )));
    }
    let x = math_number(&args[0])?;
    if args.len() == 2 {
        let base = math_number(&args[1])?;
        return Ok(Value::Float(x.log(base)));
    }
    Ok(Value::Float(x.ln()))
}

fn math_hypot(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    math_variadic("hypot", &args, |numbers| {
        numbers.iter().fold(0.0_f64, |acc, n| acc + n * n).sqrt()
    })
}

/// Python `math.floor` → integer.
fn math_floor(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.floor expects 1 argument, got {}",
            args.len()
        )));
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    Ok(Value::Int(math_number(&args[0])?.floor() as i64))
}

/// Python `math.ceil` → integer.
fn math_ceil(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.ceil expects 1 argument, got {}",
            args.len()
        )));
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    Ok(Value::Int(math_number(&args[0])?.ceil() as i64))
}

/// Python `math.trunc` → integer.
fn math_trunc(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.trunc expects 1 argument, got {}",
            args.len()
        )));
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    Ok(Value::Int(math_number(&args[0])?.trunc() as i64))
}

fn math_sign(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.sign expects 1 argument, got {}",
            args.len()
        )));
    }
    let x = math_number(&args[0])?;
    Ok(Value::Int(if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }))
}

/// Python `round(x)` / `round(x, ndigits)`.
fn math_round(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(1..=2).contains(&args.len()) {
        return Err(XError::runtime(format!(
            "Math.round expects 1 or 2 arguments, got {}",
            args.len()
        )));
    }
    let x = math_number(&args[0])?;
    if args.len() == 2 {
        let Value::Int(ndigits) = args[1] else {
            return Err(XError::runtime("Math.round ndigits must be an integer"));
        };
        #[allow(clippy::cast_precision_loss)]
        let factor = 10_f64.powi(ndigits.min(308) as i32);
        return Ok(Value::Float((x * factor).round() / factor));
    }
    // Python banker's rounding for .5 on the float→int path.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    let floored = x.floor();
    let diff = x - floored;
    let rounded = if (diff - 0.5).abs() < f64::EPSILON {
        // Exactly .5 — round to even.
        let even = floored as i64;
        if even % 2 == 0 { even } else { even + 1 }
    } else {
        x.round() as i64
    };
    Ok(Value::Int(rounded))
}

fn math_min(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.is_empty() {
        return Err(XError::runtime("Math.min expects at least 1 argument"));
    }
    // Preserve the type of the winning argument (Python `min`).
    let mut best = &args[0];
    let mut best_num = math_number(best)?;
    for arg in &args[1..] {
        let num = math_number(arg)?;
        if num < best_num {
            best = arg;
            best_num = num;
        }
    }
    Ok(best.clone())
}

fn math_max(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.is_empty() {
        return Err(XError::runtime("Math.max expects at least 1 argument"));
    }
    let mut best = &args[0];
    let mut best_num = math_number(best)?;
    for arg in &args[1..] {
        let num = math_number(arg)?;
        if num > best_num {
            best = arg;
            best_num = num;
        }
    }
    Ok(best.clone())
}

/// Simple xorshift64* PRNG — deterministic enough for demos, no crates.
#[allow(clippy::cast_precision_loss)]
fn next_random() -> f64 {
    thread_local! {
        static STATE: std::cell::Cell<u64> = const { std::cell::Cell::new(0x9E37_79B9_7F4A_7C15) };
    }
    STATE.with(|cell| {
        let mut x = cell.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        cell.set(x);
        // Top 53 bits → [0, 1).
        ((x >> 11) as f64) / ((1_u64 << 53) as f64)
    })
}

fn math_random(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Math.random expects no arguments"));
    }
    Ok(Value::Float(next_random()))
}

fn math_random_int(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let (low_value, high_value) = match args.len() {
        1 => (Value::Int(0), args[0].clone()),
        2 => (args[0].clone(), args[1].clone()),
        _ => {
            return Err(XError::runtime("Math.randomInt expects 1 or 2 arguments"));
        }
    };
    let (Value::Int(low), Value::Int(high)) = (&low_value, &high_value) else {
        return Err(XError::runtime("Math.randomInt expects integer bounds"));
    };
    if low > high {
        return Err(XError::runtime("Math.randomInt requires min <= max"));
    }
    let span = high - low; // inclusive; may overflow for full i64 range
    if span == i64::MAX {
        #[allow(clippy::cast_possible_wrap)]
        {
            return Ok(Value::Int((next_random() * (i64::MAX as f64)) as i64));
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let offset = (next_random() * ((span + 1) as f64)).floor() as i64;
    Ok(Value::Int(low + offset.min(span)))
}

fn math_factorial(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "Math.factorial expects 1 argument, got {}",
            args.len()
        )));
    }
    let Value::Int(n) = args[0] else {
        return Err(XError::runtime("Math.factorial expects an integer"));
    };
    if n < 0 {
        return Err(XError::runtime("Math.factorial requires n >= 0"));
    }
    let mut result: i64 = 1;
    for factor in 2..=n {
        result = result
            .checked_mul(factor)
            .ok_or_else(|| XError::runtime("Math.factorial result overflows a 64-bit integer"))?;
    }
    Ok(Value::Int(result))
}

fn math_gcd(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    math_int_variadic("gcd", &args, |numbers| {
        numbers.iter().copied().reduce(gcd_pair).unwrap_or(0)
    })
}

fn math_lcm(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    math_int_variadic("lcm", &args, |numbers| {
        numbers
            .iter()
            .copied()
            .reduce(|a, b| {
                if a == 0 || b == 0 {
                    0
                } else {
                    (a / gcd_pair(a, b)).saturating_mul(b).abs()
                }
            })
            .unwrap_or(0)
    })
}

fn gcd_pair(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

fn math_int_variadic(
    operation: &str,
    args: &[Value],
    func: impl Fn(&[i64]) -> i64,
) -> Result<Value, XError> {
    if args.is_empty() {
        return Err(XError::runtime(format!(
            "Math.{operation} expects at least 1 argument"
        )));
    }
    let numbers = args
        .iter()
        .map(|value| match value {
            Value::Int(n) => Ok(*n),
            _ => Err(XError::runtime(format!(
                "Math.{operation} expects integers"
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Int(func(&numbers)))
}

fn math_perm(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    math_int_binary("perm", &args, |n, k| {
        if k < 0 || k > n {
            return 0;
        }
        (1..=k)
            .try_fold(1_i64, |acc, i| acc.checked_mul(n - k + i))
            .unwrap_or(i64::MAX)
    })
}

fn math_comb(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    math_int_binary("comb", &args, |n, k| {
        if k < 0 || k > n {
            return 0;
        }
        let k = k.min(n - k);
        (1..=k)
            .try_fold(1_i64, |acc, i| acc.checked_mul(n - k + i).map(|v| v / i))
            .unwrap_or(i64::MAX)
    })
}

fn math_int_binary(
    operation: &str,
    args: &[Value],
    func: impl Fn(i64, i64) -> i64,
) -> Result<Value, XError> {
    if args.len() != 2 {
        return Err(XError::runtime(format!(
            "Math.{operation} expects 2 arguments, got {}",
            args.len()
        )));
    }
    let (Value::Int(a), Value::Int(b)) = (&args[0], &args[1]) else {
        return Err(XError::runtime(format!(
            "Math.{operation} expects integers"
        )));
    };
    Ok(Value::Int(func(*a, *b)))
}

fn math_isclose(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(2..=4).contains(&args.len()) {
        return Err(XError::runtime(format!(
            "Math.isclose expects 2 or 4 arguments, got {}",
            args.len()
        )));
    }
    let a = math_number(&args[0])?;
    let b = math_number(&args[1])?;
    let rel_tol = if args.len() >= 3 {
        math_number(&args[2])?
    } else {
        1e-9
    };
    let abs_tol = if args.len() == 4 {
        math_number(&args[3])?
    } else {
        0.0
    };
    Ok(Value::Bool(
        (a - b).abs() <= (rel_tol * a.abs().max(b.abs())).max(abs_tol),
    ))
}

// ── System.utils.JSON ───────────────────────────────────────────────────

fn json_namespace() -> Value {
    ns(
        "namespace JSON",
        vec![
            ("toJSON", native("JSON.toJSON", json_to_json)),
            ("parse", native("JSON.parse", json_parse)),
            // Alias used by some examples.
            ("stringify", native("JSON.toJSON", json_to_json)),
        ],
    )
}

fn json_to_json(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(1..=2).contains(&args.len()) {
        return Err(XError::runtime(
            "toJSON(value, indent?) expects a value and an optional indent",
        ));
    }
    let indent = match args.get(1) {
        Some(Value::Int(n)) => {
            if *n < 0 {
                return Err(XError::runtime(format!(
                    "toJSON indent cannot be negative, got {n}"
                )));
            }
            let spaces = usize::try_from((*n).min(10)).unwrap_or(0);
            if spaces == 0 {
                None
            } else {
                Some(" ".repeat(spaces))
            }
        }
        Some(Value::Str(text)) => {
            let unit: String = text.chars().take(10).collect();
            if unit.is_empty() { None } else { Some(unit) }
        }
        Some(Value::Null | Value::Undefined) | None => None,
        Some(other) => {
            return Err(XError::typed(
                format!(
                    "toJSON indent must be an integer, got '{}'",
                    value_type_name(other)
                ),
                "IllegalArgumentException",
            ));
        }
    };
    let mut seen = HashSet::new();
    match json_render(&args[0], indent.as_deref(), 0, &mut seen)? {
        Some(text) => Ok(Value::string(text)),
        None => Ok(Value::string("null")),
    }
}

/// Render one value as JSON. `None` means "omit this entry" (functions and
/// classes in objects); arrays turn that into `null`.
fn json_render(
    value: &Value,
    indent: Option<&str>,
    depth: usize,
    seen: &mut HashSet<usize>,
) -> Result<Option<String>, XError> {
    let rendered = match value {
        Value::Null | Value::Undefined => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => {
            if f.is_finite() {
                if f.fract() == 0.0 && f.abs() < 1e21 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    {
                        format!("{}", *f as i64)
                    }
                } else {
                    crate::runtime::format_float(*f)
                }
            } else {
                "null".to_string()
            }
        }
        Value::Str(text) => json_quote(text),
        Value::Array(items) => {
            let identity = Rc::as_ptr(items) as usize;
            if !seen.insert(identity) {
                return Err(XError::runtime("Converting circular structure to JSON"));
            }
            let mut parts = Vec::with_capacity(items.borrow().len());
            for item in items.borrow().iter() {
                parts.push(
                    json_render(item, indent, depth + 1, seen)?
                        .unwrap_or_else(|| "null".to_string()),
                );
            }
            seen.remove(&identity);
            json_container("[", "]", &parts, indent, depth)
        }
        Value::Object(map) => {
            let identity = Rc::as_ptr(map) as usize;
            if !seen.insert(identity) {
                return Err(XError::runtime("Converting circular structure to JSON"));
            }
            let entries: Vec<(String, Value)> = map
                .borrow()
                .iter()
                .map(|(key, value)| (key.to_string(), value.clone()))
                .collect();
            let mut parts = Vec::new();
            for (key, entry) in entries {
                if let Some(text) = json_render(&entry, indent, depth + 1, seen)? {
                    parts.push(json_pair(&key, &text, indent));
                }
            }
            seen.remove(&identity);
            json_container("{", "}", &parts, indent, depth)
        }
        Value::Instance(instance) => {
            let identity = Rc::as_ptr(instance) as usize;
            if !seen.insert(identity) {
                return Err(XError::runtime("Converting circular structure to JSON"));
            }
            let entries: Vec<(String, Value)> = instance
                .fields
                .borrow()
                .iter()
                .map(|(key, value)| (key.to_string(), value.clone()))
                .collect();
            let mut parts = Vec::new();
            for (key, entry) in entries {
                if let Some(text) = json_render(&entry, indent, depth + 1, seen)? {
                    parts.push(json_pair(&key, &text, indent));
                }
            }
            seen.remove(&identity);
            json_container("{", "}", &parts, indent, depth)
        }
        Value::Function(_)
        | Value::Overloaded(_)
        | Value::Native(_)
        | Value::Class(_)
        | Value::Namespace(_) => {
            return Ok(None);
        }
        other => json_quote(&crate::runtime::stringify(other)),
    };
    Ok(Some(rendered))
}

fn json_pair(key: &str, value: &str, indent: Option<&str>) -> String {
    let key = json_quote(key);
    match indent {
        Some(_) => format!("{key}: {value}"),
        None => format!("{key}:{value}"),
    }
}

fn json_container(
    open: &str,
    close: &str,
    parts: &[String],
    indent: Option<&str>,
    depth: usize,
) -> String {
    if parts.is_empty() {
        return format!("{open}{close}");
    }
    match indent {
        Some(unit) => {
            let pad = unit.repeat(depth + 1);
            let end_pad = unit.repeat(depth);
            format!(
                "{open}\n{}{}\n{end_pad}{close}",
                pad,
                parts.join(&format!(",\n{pad}"))
            )
        }
        None => format!("{open}{}{close}", parts.join(",")),
    }
}

fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_parse(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("JSON.parse(text) expects one argument"));
    }
    let Value::Str(text) = &args[0] else {
        return Err(XError::typed(
            format!(
                "JSON.parse(text) expects a string, got '{}'",
                value_type_name(&args[0])
            ),
            "IllegalArgumentException",
        ));
    };
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value(0).map_err(|error| {
        let message = match error.position {
            Some(pos) => format!(
                "JSON.parse failed: {}: {}",
                error.message,
                json_location(text, pos)
            ),
            None => format!("JSON.parse failed: {}", error.message),
        };
        XError::typed(message, "IllegalArgumentException")
    })?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(XError::typed(
            format!(
                "JSON.parse failed: Extra data: {}",
                json_location(text, parser.pos)
            ),
            "IllegalArgumentException",
        ));
    }
    Ok(value)
}

/// Format a byte offset the way `CPython`'s `json` module reports it:
/// `line L column C (char P)`, where `P` is the character offset.
fn json_location(text: &str, byte_pos: usize) -> String {
    let byte_pos = byte_pos.min(text.len());
    let prefix = &text[..byte_pos];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = text[line_start..byte_pos].chars().count() + 1;
    let char_index = prefix.chars().count();
    format!("line {line} column {column} (char {char_index})")
}

/// A JSON parse failure. `position` is the byte offset `CPython`'s `json`
/// module would report; the depth-limit error is positionless, matching
/// the reference wording.
struct JsonError {
    message: String,
    position: Option<usize>,
}

impl JsonError {
    fn at(message: impl Into<String>, position: usize) -> Self {
        Self {
            message: message.into(),
            position: Some(position),
        }
    }

    fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            position: None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth >= 500 {
            return Err(JsonError::plain("value nests too deeply"));
        }
        self.skip_ws();
        match self.peek() {
            None => Err(JsonError::at("Expecting value", self.pos)),
            Some(b'{') => self.parse_object(depth),
            Some(b'[') => self.parse_array(depth),
            Some(b'"') => self.parse_string().map(Value::string),
            Some(b't') => self.expect_literal("true").map(|()| Value::Bool(true)),
            Some(b'f') => self.expect_literal("false").map(|()| Value::Bool(false)),
            Some(b'n') => self.expect_literal("null").map(|()| Value::Null),
            Some(byte) if byte == b'-' || byte.is_ascii_digit() => self.parse_number(),
            Some(_) => Err(JsonError::at("Expecting value", self.pos)),
        }
    }

    fn expect_literal(&mut self, literal: &str) -> Result<(), JsonError> {
        if self.bytes[self.pos..].starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(JsonError::at("Expecting value", self.pos))
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.pos += 1; // '{'
        // Filled only on native; wasm has no environment to enumerate, so the
        // `mut` looks unused in the wasm32 build only.
        #[allow(unused_mut)]
        let mut map = ObjectMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(Rc::new(RefCell::new(map))));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(JsonError::at(
                    "Expecting property name enclosed in double quotes",
                    self.pos,
                ));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(JsonError::at("Expecting ':' delimiter", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value(depth + 1)?;
            map.set(ObjectKey::Str(Rc::from(key.as_str())), value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(JsonError::at("Expecting ',' delimiter", self.pos)),
            }
        }
        Ok(Value::Object(Rc::new(RefCell::new(map))))
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(JsonError::at("Expecting ',' delimiter", self.pos)),
            }
        }
        Ok(Value::array(items))
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        let start = self.pos;
        self.pos += 1; // '"'
        let mut out = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| JsonError::at("Unterminated string starting at", start))?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    let backslash = self.pos;
                    self.pos += 1;
                    let esc = self
                        .peek()
                        .ok_or_else(|| JsonError::at("Unterminated string starting at", start))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err(JsonError::at("Invalid \\uXXXX escape", backslash));
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| JsonError::at("Invalid \\uXXXX escape", backslash))?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| JsonError::at("Invalid \\uXXXX escape", backslash))?;
                            self.pos += 4;
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => return Err(JsonError::at("Invalid \\escape", backslash)),
                    }
                }
                byte if byte < 0x20 => {
                    return Err(JsonError::at("Invalid control character at", self.pos));
                }
                _ => {
                    // Multi-byte UTF-8: copy the full sequence.
                    let start = self.pos;
                    let len = utf8_len(byte);
                    if start + len > self.bytes.len() {
                        return Err(JsonError::at("Unterminated string starting at", start));
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..start + len])
                        .map_err(|_| JsonError::at("Invalid control character at", start))?;
                    out.push_str(chunk);
                    self.pos += len;
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| JsonError::at("Expecting value", start))?;
        if text.is_empty() || text == "-" {
            return Err(JsonError::at("Expecting value", start));
        }
        if text.contains('.') || text.contains('e') || text.contains('E') {
            text.parse::<f64>()
                .map(Value::Float)
                .map_err(|_| JsonError::at("Expecting value", start))
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .or_else(|_| text.parse::<f64>().map(Value::Float))
                .map_err(|_| JsonError::at("Expecting value", start))
        }
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

// ── System.process ──────────────────────────────────────────────────────

/// `System.process.exit([code])` — stops the run with that exit code.
///
/// Implemented as a typed `SystemExit` error the host layer converts into
/// `RunResult.exit_code` (Python raises `SystemExit` the same way).
fn process_exit(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if args.len() > 1 {
        return Err(XError::runtime(
            "System.process.exit expects 0 or 1 argument",
        ));
    }
    let code = match args.first() {
        None => 0_i64,
        Some(Value::Int(code)) => *code,
        Some(Value::Float(f)) if f.fract() == 0.0 => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                *f as i64
            }
        }
        Some(_) => {
            return Err(XError::runtime(
                "System.process.exit expects an integer exit code",
            ));
        }
    };
    Err(XError::typed(code.to_string(), "SystemExit"))
}

fn process_args(_host: &mut dyn NativeHost, _args: Vec<Value>) -> Result<Value, XError> {
    // Reuse the `args` global the host seeded.
    Err(XError::runtime(
        "System.process.args is the same array as the `args` global",
    ))
}

/// Snapshot of the host environment plus `has` / `all` helpers.
///
/// The wasm playground target has no host environment: `std::env::vars()`
/// panics there (`unsupported::env`), so the snapshot loop is compiled
/// out exactly like `FileSystem` — the namespace keeps its helpers and
/// simply reports an empty environment.
fn environment_namespace() -> Value {
    let mut entries = ObjectMap::new();
    #[cfg(not(target_arch = "wasm32"))]
    for (key, value) in std::env::vars() {
        entries.set(ObjectKey::Str(Rc::from(key)), Value::string(value));
    }
    entries.set(
        ObjectKey::Str(Rc::from("has")),
        native("Environment.has", environment_has),
    );
    entries.set(
        ObjectKey::Str(Rc::from("all")),
        native("Environment.all", environment_all),
    );
    Value::Namespace(Rc::new(NamespaceValue {
        label: Some("namespace Environment".to_string()),
        entries: RefCell::new(entries),
    }))
}

fn environment_has(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    match args.as_slice() {
        [Value::Str(key)] => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                Ok(Value::Bool(std::env::var(key.as_ref()).is_ok()))
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = key;
                Ok(Value::Bool(false))
            }
        }
        _ => Err(XError::runtime("Environment.has expects one string key")),
    }
}

fn environment_all(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Environment.all expects no arguments"));
    }
    // Filled only on native; wasm has no environment to enumerate, so the
    // `mut` looks unused in the wasm32 build only.
    #[allow(unused_mut)]
    let mut map = ObjectMap::new();
    #[cfg(not(target_arch = "wasm32"))]
    for (key, value) in std::env::vars() {
        map.set(ObjectKey::Str(Rc::from(key)), Value::string(value));
    }
    Ok(Value::Object(Rc::new(RefCell::new(map))))
}

// ── System.concurrent.Async / Thread ───────────────────────────────────

fn async_namespace() -> Value {
    ns(
        "namespace Async",
        vec![
            ("sleep", native("Async.sleep", sleep)),
            ("delay", native("Async.delay", async_delay)),
            ("all", native("Async.all", async_all)),
            ("race", native("Async.race", async_race)),
            ("allSettled", native("Async.allSettled", async_all_settled)),
            ("any", native("Async.any", async_any)),
            ("run", native("Async.run", async_run)),
        ],
    )
}

fn thread_namespace() -> Value {
    let mut start = crate::runtime::Native::new("Thread.start", |_, _| {
        Err(XError::runtime("Thread.start called outside the VM"))
    });
    start.thread_start = true;
    ns(
        "namespace Thread",
        vec![("start", Value::Native(Rc::new(start)))],
    )
}

/// `System.concurrent.Lock()` — create a re-entrant lock handle.
fn lock_factory(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime(
            "Lock() takes no arguments — create it, then call \
             lock()/tryLock()/unlock() on the handle",
        ));
    }
    Ok(Value::LockHandle(Rc::new(crate::runtime::LockHandle {
        holders: RefCell::new(0),
    })))
}

/// Wrap an eager result in a pending promise.
fn pending_promise(value: Value) -> Value {
    Value::Promise(Rc::new(RefCell::new(PromiseState::pending(value))))
}

/// Read the one array argument shared by the combinators.
fn async_items<'a>(name: &str, args: &'a [Value]) -> Result<&'a Rc<RefCell<Vec<Value>>>, XError> {
    match args {
        [Value::Array(items)] => Ok(items),
        _ => Err(XError::runtime(format!(
            "Async.{name} expects one array of async results"
        ))),
    }
}

/// `Async.delay(ms, result?)` — sleep, then return a pending promise.
fn async_delay(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    if !(1..=2).contains(&args.len()) {
        return Err(XError::runtime(
            "Async.delay expects milliseconds and optional result",
        ));
    }
    let milliseconds = number_of_milliseconds("Async.delay", &args[0])?;
    thread::sleep(Duration::from_millis(milliseconds));
    Ok(pending_promise(args.get(1).cloned().unwrap_or(Value::Null)))
}

/// `Async.all(values)` — resolve every result and return their values.
fn async_all(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let items = async_items("all", &args)?;
    let values = items.borrow().iter().map(await_value).collect::<Vec<_>>();
    Ok(pending_promise(Value::array(values)))
}

/// `Async.race(values)` — resolve the first result in source order.
fn async_race(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let items = async_items("race", &args)?;
    let first = items.borrow().first().map(await_value);
    Ok(pending_promise(first.unwrap_or(Value::Undefined)))
}

/// `Async.allSettled(values)` — one `{status, value}` object per result.
fn async_all_settled(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let items = async_items("allSettled", &args)?;
    let settled = items
        .borrow()
        .iter()
        .map(|item| {
            let mut map = ObjectMap::new();
            map.set(
                ObjectKey::Str(Rc::from("status")),
                Value::string("fulfilled"),
            );
            map.set(ObjectKey::Str(Rc::from("value")), await_value(item));
            Value::object(map)
        })
        .collect::<Vec<_>>();
    Ok(pending_promise(Value::array(settled)))
}

/// `Async.any(values)` — resolve the first result in source order.
fn async_any(_host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    let items = async_items("any", &args)?;
    let first = items.borrow().first().map(await_value);
    match first {
        Some(value) => Ok(pending_promise(value)),
        None => Err(XError::runtime(
            "Async.any expects at least one async result",
        )),
    }
}

/// `Async.run(fn)` — invoke `fn()` immediately and return its result
/// (this VM has no event loop; the reference offloads to a thread).
fn async_run(host: &mut dyn NativeHost, args: Vec<Value>) -> Result<Value, XError> {
    match args.as_slice() {
        [Value::Function(_) | Value::Native(_)] => {
            // Natives cannot re-enter the VM to call the closure.
            let _ = host;
            Err(XError::runtime(
                "Async.run(fn) requires calling fn from X code; use await fn() instead",
            ))
        }
        _ => Err(XError::runtime("Async.run expects one function argument")),
    }
}

// ── System.Throwable tree ───────────────────────────────────────────────

/// Mirror of the builtin exception hierarchy as nested namespaces so
/// `System.Throwable.Exception.IOException.HttpException` resolves, and
/// leaves hold the same constructor natives the globals expose.
fn throwable_namespace() -> Value {
    // Child → parent pairs, mirroring `EXCEPTION_PARENTS` in `vm.rs`.
    // We build bottom-up: leaves first, then wrap branches.
    fn leaf(name: &'static str) -> Value {
        native(name, exception_factory(name))
    }

    let io_exception = ns(
        "namespace IOException",
        vec![
            ("FileSystemException", leaf("FileSystemException")),
            ("HttpException", leaf("HttpException")),
        ],
    );
    let runtime_exception = ns(
        "namespace RuntimeException",
        vec![
            ("ArithmeticException", leaf("ArithmeticException")),
            ("TypeException", leaf("TypeException")),
            ("IllegalArgumentException", leaf("IllegalArgumentException")),
            (
                "IndexOutOfBoundsException",
                leaf("IndexOutOfBoundsException"),
            ),
        ],
    );
    let exception = ns(
        "namespace Exception",
        vec![
            ("RuntimeException", runtime_exception),
            ("IOException", io_exception),
            ("DatabaseException", leaf("DatabaseException")),
        ],
    );
    let error = ns(
        "namespace Error",
        vec![("DatabaseError", leaf("DatabaseError"))],
    );
    // Top-level `Throwable` in the System tree is a namespace (branches
    // nest); the constructible `Throwable` class stays a global.
    ns(
        "namespace Throwable",
        vec![("Error", error), ("Exception", exception)],
    )
}
