//! `System.utils.Collections`: the OOP collection classes (`new Stack()`,
//! `new HashMap()`, …) and their instance method tables.
//!
//! The reference wraps a plain Python `list` or `dict` in an
//! `XCollectionInstance`; this module keeps the same raw shapes so
//! indexing, iteration, and `stringify` reuse the container rules.
//! Sequence collections store a [`Value::Array`], `HashMap` a
//! [`Value::Object`], and `PriorityQueue`/`Trie` the reference's exact
//! dict layouts (`{"heap", "comparator", "mode"}` and `{"children",
//! "is_end", "count"}`). `Set` stores a [`Value::Array`] as well — the
//! [`CollectionKind`] tag selects set behaviour (sorted `{…}`
//! stringification, index rejection, `_SetKey` membership).

use std::cell::RefCell;
use std::rc::Rc;

use crate::runtime::{
    ClassValue, Closure, CollectionMethodBinding, Native, ObjectKey, ObjectMap, Value, XError,
    loose_equal, range_repr, strict_equal,
};

/// Which builtin collection class an instance or class value belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionKind {
    HashMap,
    LinkedList,
    Stack,
    Queue,
    PriorityQueue,
    Trie,
    Set,
}

impl CollectionKind {
    /// The class's X-level name (`typeOf` and error messages).
    pub fn name(self) -> &'static str {
        match self {
            Self::HashMap => "HashMap",
            Self::LinkedList => "LinkedList",
            Self::Stack => "Stack",
            Self::Queue => "Queue",
            Self::PriorityQueue => "PriorityQueue",
            Self::Trie => "Trie",
            Self::Set => "Set",
        }
    }

    /// Every short-name global the reference installs for the feature.
    pub fn all() -> [Self; 7] {
        [
            Self::HashMap,
            Self::LinkedList,
            Self::Stack,
            Self::Queue,
            Self::PriorityQueue,
            Self::Trie,
            Self::Set,
        ]
    }
}

/// The "class" value itself (`HashMap`, `Stack`, …): constructible with
/// `new`, but its members are never readable as statics.
pub struct CollectionClass {
    pub kind: CollectionKind,
}

/// A collection instance created with `new`.
///
/// Identity (`===`, `in` against another instance) follows the
/// reference: two instances are equal only when they are the same object.
pub struct CollectionValue {
    pub kind: CollectionKind,
    /// The reference's raw data — see the module docs for the shapes.
    pub data: RefCell<Value>,
}

impl std::fmt::Debug for CollectionValue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CollectionValue")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for CollectionClass {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CollectionClass")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Wrap `data` as a fresh instance of `kind`.
pub fn instance(kind: CollectionKind, data: Value) -> Value {
    Value::Collection(Rc::new(CollectionValue {
        kind,
        data: RefCell::new(data),
    }))
}

/// A callable collection value (the reference's
/// `XFunction`/`BuiltinFunction`/`OverloadedFunction` check).
pub fn is_callable(value: &Value) -> bool {
    matches!(
        value,
        Value::Function(_) | Value::Native(_) | Value::Overloaded(_)
    )
}

/// Python `str()` — the reference's key coercion for every `HashMap`
/// method except `set` (which validates scalars first), `groupBy`'s key
/// function result, `HashMap.map` result keys, and `Set.toArray`'s sort
/// key. Scalar spellings differ from X `stringify`: `True` → `"True"`,
/// `null` → `"None"`; containers and objects use Python `repr` (quoted
/// string keys, `[...]`/`{...}`/`<...>` cycle markers).
pub fn py_str(value: &Value) -> String {
    let mut seen = Vec::new();
    python_str_within(value, &mut seen)
}

/// `HashMap` read-path key: the reference coerces with `str(key)` and
/// never validates — only `set` rejects non-scalars.
pub fn hashmap_lookup_key(value: &Value) -> ObjectKey {
    ObjectKey::Str(Rc::from(py_str(value)))
}

/// Stable stand-ins for addresses Python embeds in `str()` (its
/// `_UndefinedValue` singleton and bound-native implementations). The
/// exact value never crosses processes; only in-process equality
/// between two fetches of the same value matters.
const UNDEFINED_ADDRESS: usize = 0xdef1;
const NATIVE_IMPLEMENTATION_ADDRESS: usize = 0x5a17;

fn python_str_within(value: &Value, seen: &mut Vec<usize>) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::Int(number) => number.to_string(),
        Value::Float(number) => py_float_repr(*number),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Null => "None".to_string(),
        Value::Undefined => format!(
            "<xlang.runtime._UndefinedValue object at 0x{UNDEFINED_ADDRESS:x}>"
        ),
        Value::Unbound => "<unbound>".to_string(),
        Value::Array(items) => {
            let pointer = Rc::as_ptr(items) as usize;
            if seen.contains(&pointer) {
                return "[...]".to_string();
            }
            seen.push(pointer);
            let items = items.borrow();
            let rendered: Vec<String> = items
                .iter()
                .map(|item| python_str_within(item, seen))
                .collect();
            seen.pop();
            format!("[{}]", rendered.join(", "))
        }
        Value::Object(map) => {
            let pointer = Rc::as_ptr(map) as usize;
            if seen.contains(&pointer) {
                return "{...}".to_string();
            }
            seen.push(pointer);
            let rendered = object_map_repr(&map.borrow(), seen);
            seen.pop();
            rendered
        }
        Value::Range(start, stop, step) => range_repr(*start, *stop, *step),
        Value::Instance(instance) => {
            // The reference's `XInstance` dataclass repr: class identity
            // (plus mutable statics) and field contents decide equality,
            // so two same-class instances with equal fields share a key.
            let pointer = Rc::as_ptr(instance) as usize;
            if seen.contains(&pointer) {
                return "<...>".to_string();
            }
            seen.push(pointer);
            let rendered = format!(
                "XInstance(xclass={}, fields={})",
                class_repr(&instance.class, seen),
                object_map_repr(&instance.fields.borrow(), seen),
            );
            seen.pop();
            rendered
        }
        Value::Exception(exception) => format!(
            "XExceptionValue(message={}, name={}, cause={}, stack={})",
            python_string_repr(&exception.message),
            python_string_repr(&exception.name),
            exception
                .cause
                .as_ref()
                .map(|cause| python_str_within(cause, seen))
                .unwrap_or_else(|| "None".to_string()),
            python_string_repr(exception.stack.borrow().as_deref().unwrap_or("")),
        ),
        Value::Collection(collection) => format!(
            "<xlang.runtime.XCollectionInstance object at 0x{:x}>",
            Rc::as_ptr(collection) as usize
        ),
        Value::CollectionClass(class) => format!(
            "{{'create': BuiltinFunction(name='{}.new', implementation=<native object at 0x{:x}>)}}",
            class.kind.name(),
            NATIVE_IMPLEMENTATION_ADDRESS
        ),
        Value::Class(class) => class_repr(class, seen),
        // Enum containers and namespaces: Python renders the reference
        // `Environment` by identity (its typecheck rejects enum types as
        // values anyway); identity keeps the key stable per object.
        Value::Enum(definition) => format!(
            "<xlang.runtime.Environment object at 0x{:x}>",
            Rc::as_ptr(definition) as usize
        ),
        Value::Namespace(namespace) => format!(
            "<xlang.runtime.Environment object at 0x{:x}>",
            Rc::as_ptr(namespace) as usize
        ),
        Value::EnumMember(member) => format!(
            "XEnumMember(enum_name={}, name={}, value={}, enum_identity=0x{:x})",
            python_string_repr(&member.def.name),
            python_string_repr(member.name()),
            python_str_within(member.value(), seen),
            Rc::as_ptr(&member.def) as usize
        ),
        Value::Function(closure) => function_repr(closure, seen),
        Value::Overloaded(group) => {
            let functions: Vec<String> = group
                .functions()
                .iter()
                .map(|function| python_str_within(function, seen))
                .collect();
            format!(
                "OverloadedFunction(name={}, functions=[{}])",
                python_string_repr(&group.name),
                functions.join(", ")
            )
        }
        Value::Native(native) => format!(
            "BuiltinFunction(name={}, implementation=<native object at 0x{NATIVE_IMPLEMENTATION_ADDRESS:x}>)",
            python_string_repr(&native.name)
        ),
        Value::Iterator(iterator) => format!(
            "<xlang.runtime.XIterator object at 0x{:x}>",
            Rc::as_ptr(iterator) as usize
        ),
        Value::Super(super_value) => format!(
            "<xlang.runtime.Super object at 0x{:x}>",
            Rc::as_ptr(super_value) as usize
        ),
        Value::ThreadHandle(handle) => format!(
            "<xlang.runtime.XThreadHandle object at 0x{:x}>",
            Rc::as_ptr(handle) as usize
        ),
        Value::LockHandle(handle) => format!(
            "<xlang.runtime.XLockHandle object at 0x{:x}>",
            Rc::as_ptr(handle) as usize
        ),
    }
}

/// The reference's `XClass` dataclass repr, reduced to the parts that
/// affect key equality: class identity, the mutable static-field map,
/// and the parent chain (a parent's statics mutation re-keys instances
/// of the child, exactly like the full repr).
fn class_repr(class: &Rc<ClassValue>, seen: &mut Vec<usize>) -> String {
    let pointer = Rc::as_ptr(class) as usize;
    if seen.contains(&pointer) {
        return "<...>".to_string();
    }
    seen.push(pointer);
    let parent = match &class.parent {
        Some(parent) => class_repr(parent, seen),
        None => "None".to_string(),
    };
    let rendered = format!(
        "XClass(name={}, parent={}, statics={}, id=0x{pointer:x})",
        python_string_repr(&class.name),
        parent,
        object_map_repr(&class.static_fields.borrow(), seen),
    );
    seen.pop();
    rendered
}

/// The reference's `XFunction` dataclass repr, reduced to the parts that
/// decide equality: the declaration (prototype), captured slots, bound
/// receiver, and owning class.
fn function_repr(closure: &Rc<Closure>, seen: &mut Vec<usize>) -> String {
    let upvalues: Vec<String> = closure
        .upvalues
        .iter()
        .map(|cell| format!("0x{:x}", Rc::as_ptr(cell) as usize))
        .collect();
    let bound = match &closure.bound_this {
        Some(value) => python_str_within(value, seen),
        None => "None".to_string(),
    };
    let parent = match &closure.parent_class {
        Some(class) => class_repr(class, seen),
        None => "None".to_string(),
    };
    format!(
        "XFunction(declaration=0x{:x}, up=[{}], bound_this={}, parent_class={})",
        Rc::as_ptr(&closure.proto) as usize,
        upvalues.join(", "),
        bound,
        parent
    )
}

fn object_map_repr(map: &ObjectMap, seen: &mut Vec<usize>) -> String {
    let rendered: Vec<String> = map
        .iter()
        .map(|(key, item)| {
            format!(
                "{}: {}",
                object_key_repr(key),
                python_str_within(item, seen)
            )
        })
        .collect();
    format!("{{{}}}", rendered.join(", "))
}

fn object_key_repr(key: &ObjectKey) -> String {
    match key {
        ObjectKey::Str(text) => python_string_repr(text),
        ObjectKey::Int(number) => number.to_string(),
        ObjectKey::Float(number) => py_float_repr(*number),
        ObjectKey::Bool(true) => "True".to_string(),
        ObjectKey::Bool(false) => "False".to_string(),
    }
}

/// Python's `repr` for strings: single quotes unless the text contains
/// `'` and no `"`, with CPython's escape set (`\n`, `\xNN` for other
/// controls, `\\`, and the active quote).
fn python_string_repr(text: &str) -> String {
    let double_quotes = text.contains('\'') && !text.contains('"');
    let quote = if double_quotes { '"' } else { '\'' };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\u{b}' => out.push_str("\\v"),
            '\'' if quote == '\'' => out.push_str("\\'"),
            '"' if quote == '"' => out.push_str("\\\""),
            _ if (character as u32) < 0x20 || (0x7f..=0x9f).contains(&(character as u32)) => {
                out.push_str(&format!("\\x{:02x}", character as u32));
            }
            _ => out.push(character),
        }
    }
    out.push(quote);
    out
}

/// Python's `repr` for floats: shortest round-trip digits formatted with
/// `CPython`'s fixed/exponential switch (`1.0`, `1e+16`, `1e-07`).
#[allow(clippy::cast_sign_loss)]
pub fn py_float_repr(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_string();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let exponential = format!("{number:e}");
    let (mantissa, exponent) = exponential
        .split_once('e')
        .expect("LowerExp always emits an exponent");
    let exponent: i32 = exponent.parse().expect("LowerExp emits an integer");
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|character| *character != '.').collect();
    if (-4..=15).contains(&exponent) {
        // Fixed notation, always with a fraction (CPython appends `.0`).
        let mut out = String::from(sign);
        if exponent >= 0 {
            let integer_digits = exponent as usize + 1;
            if digits.len() <= integer_digits {
                out.push_str(&digits);
                out.push_str(&"0".repeat(integer_digits - digits.len()));
            } else {
                out.push_str(&digits[..integer_digits]);
                out.push('.');
                out.push_str(&digits[integer_digits..]);
            }
            if !out.contains('.') {
                out.push_str(".0");
            }
        } else {
            out.push_str("0.");
            out.push_str(&"0".repeat((-exponent - 1) as usize));
            out.push_str(&digits);
        }
        out
    } else {
        // Exponential notation: explicit sign, two-or-more digit exponent.
        let (exp_sign, exp_digits) = if exponent < 0 {
            ("-", format!("{:02}", -exponent))
        } else {
            ("+", format!("{exponent:02}"))
        };
        format!("{sign}{mantissa}e{exp_sign}{exp_digits}")
    }
}

/// `_SetKey.__eq__`: numbers and strings compare by value, booleans only
/// against booleans, and every other shape by identity.
pub fn set_key_eq(left: &Value, right: &Value) -> bool {
    if identity_eq(left, right) {
        return true;
    }
    match (left, right) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => {
            matches!((left, right), (Value::Bool(a), Value::Bool(b)) if a == b)
        }
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            loose_equal(left, right)
        }
        (Value::Str(a), Value::Str(b)) => a == b,
        _ => false,
    }
}

/// Python `left is right` for the heap-backed variants.
fn identity_eq(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
        (Value::Object(a), Value::Object(b)) => Rc::ptr_eq(a, b),
        (Value::Collection(a), Value::Collection(b)) => Rc::ptr_eq(a, b),
        (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
        (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
        (Value::Native(a), Value::Native(b)) => Rc::ptr_eq(a, b),
        (Value::Class(a), Value::Class(b)) => Rc::ptr_eq(a, b),
        (Value::Namespace(a), Value::Namespace(b)) => Rc::ptr_eq(a, b),
        (Value::Exception(a), Value::Exception(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

/// Instance methods defined directly on `kind` (before `LinkedList`'s
/// array-method doubles are consulted).
pub fn has_method(kind: CollectionKind, name: &str) -> bool {
    methods(kind).contains(&name)
}

fn methods(kind: CollectionKind) -> &'static [&'static str] {
    match kind {
        CollectionKind::HashMap => &[
            "set",
            "get",
            "has",
            "remove",
            "size",
            "isEmpty",
            "clear",
            "keys",
            "values",
            "entries",
            "merge",
            "filter",
            "map",
            "reduce",
            "getOrDefault",
            "computeIfAbsent",
            "computeIfPresent",
            "putAll",
        ],
        CollectionKind::LinkedList => &[
            "add",
            "addFirst",
            "addLast",
            "remove",
            "removeFirst",
            "removeLast",
            "get",
            "getFirst",
            "getLast",
            "size",
            "isEmpty",
            "clear",
            "contains",
            "indexOf",
            "toArray",
            "reverse",
            "groupBy",
            "partition",
        ],
        CollectionKind::Stack => &[
            "push", "pop", "peek", "size", "isEmpty", "clear", "toArray",
        ],
        CollectionKind::Queue | CollectionKind::PriorityQueue => &[
            "enqueue", "dequeue", "peek", "size", "isEmpty", "clear", "toArray",
        ],
        CollectionKind::Trie => &[
            "insert",
            "search",
            "startsWith",
            "remove",
            "size",
            "isEmpty",
            "clear",
            "getAllWords",
            "getWordsWithPrefix",
        ],
        CollectionKind::Set => &[
            "add",
            "has",
            "remove",
            "size",
            "isEmpty",
            "clear",
            "toArray",
            "union",
            "intersection",
            "difference",
        ],
    }
}

/// `_ARRAY_METHODS` entries a `LinkedList` inherits (its own same-named
/// members — `indexOf`, `contains`, `reverse`, `isEmpty`, `clear` — win).
pub const LINKEDLIST_ARRAY_DOUBLES: &[&str] = &[
    "map",
    "filter",
    "reduce",
    "forEach",
    "find",
    "some",
    "every",
    "sort",
    "slice",
    "concat",
    "join",
    "first",
    "last",
    "push",
    "pop",
];

/// True when a `LinkedList` dot-call routes to the array-method
/// machinery (the reference's `List.map(array, cb)` doubles).
pub fn is_linkedlist_array_double(name: &str) -> bool {
    LINKEDLIST_ARRAY_DOUBLES.contains(&name)
}

/// The bound native an instance dot-call evaluates to; `None` when the
/// class has no such method.
pub fn bound_method(instance: &Rc<CollectionValue>, name: &str) -> Option<Value> {
    if !has_method(instance.kind, name) {
        return None;
    }
    let display = format!("{}.{}", instance.kind.name(), name);
    let stub = display.clone();
    let mut native = Native::new(display, move |_, _| {
        Err(XError::runtime(format!("{stub} is not callable")))
    });
    native.collection_method = Some(CollectionMethodBinding {
        instance: Rc::clone(instance),
        method: Rc::from(name),
    });
    Some(Value::Native(Rc::new(native)))
}

/// `new Kind(args)` — the reference's `create` builtins, validations and
/// messages included.
pub fn create(kind: CollectionKind, args: &[Value]) -> Result<Value, XError> {
    let data = match kind {
        CollectionKind::Stack | CollectionKind::Queue | CollectionKind::LinkedList => {
            let label = kind.name();
            if args.len() > 1 {
                return Err(XError::runtime(format!(
                    "{label}.create accepts at most one argument (initial array)"
                )));
            }
            match args.first() {
                None => Value::array(Vec::new()),
                Some(Value::Array(items)) => Value::Array(Rc::clone(items)),
                Some(_) => {
                    return Err(XError::runtime(format!(
                        "{label}.create initial value must be an array"
                    )));
                }
            }
        }
        CollectionKind::HashMap => {
            if args.len() > 1 {
                return Err(XError::runtime(
                    "HashMap.create accepts at most one argument (initial capacity)",
                ));
            }
            let capacity_ok = match args.first() {
                // Python: `isinstance(True, int)` and `True >= 1`.
                None | Some(Value::Bool(true)) => true,
                Some(Value::Int(number)) => *number >= 1,
                _ => false,
            };
            if !capacity_ok {
                return Err(XError::runtime(
                    "HashMap.create initial capacity must be a positive integer",
                ));
            }
            Value::Object(Rc::new(RefCell::new(ObjectMap::new())))
        }
        CollectionKind::PriorityQueue => {
            if args.len() > 1 {
                return Err(XError::runtime(
                    "PriorityQueue.create accepts at most one argument ('max' or comparator fn)",
                ));
            }
            let mut mode = "min";
            let mut comparator = Value::Null;
            if let Some(arg) = args.first() {
                match arg {
                    Value::Str(text) if text.as_ref() == "max" => mode = "max",
                    Value::Null => {}
                    other if is_callable(other) => comparator = other.clone(),
                    _ => {
                        return Err(XError::runtime(
                            "PriorityQueue.create argument must be 'max' or a comparator function",
                        ));
                    }
                }
            }
            let mut map = ObjectMap::new();
            map.set(ObjectKey::Str(Rc::from("heap")), Value::array(Vec::new()));
            map.set(ObjectKey::Str(Rc::from("comparator")), comparator);
            map.set(ObjectKey::Str(Rc::from("mode")), Value::string(mode));
            Value::Object(Rc::new(RefCell::new(map)))
        }
        CollectionKind::Trie => {
            if !args.is_empty() {
                return Err(XError::runtime("Trie.create accepts no arguments"));
            }
            let mut root = ObjectMap::new();
            root.set(
                ObjectKey::Str(Rc::from("children")),
                Value::Object(Rc::new(RefCell::new(ObjectMap::new()))),
            );
            root.set(ObjectKey::Str(Rc::from("is_end")), Value::Bool(false));
            root.set(ObjectKey::Str(Rc::from("count")), Value::Int(0));
            Value::Object(Rc::new(RefCell::new(root)))
        }
        CollectionKind::Set => {
            if args.len() > 1 {
                return Err(XError::runtime(
                    "Set.create accepts at most one argument (initial iterable)",
                ));
            }
            match args.first() {
                None => Value::array(Vec::new()),
                Some(value) => {
                    let items = iterable_values(value).ok_or_else(|| {
                        XError::runtime("Set.create initial value must be iterable")
                    })?;
                    let mut unique: Vec<Value> = Vec::new();
                    for item in items {
                        if !unique.iter().any(|kept| set_key_eq(kept, &item)) {
                            unique.push(item);
                        }
                    }
                    Value::array(unique)
                }
            }
        }
    };
    Ok(instance(kind, data))
}

/// Python's iteration protocol for `Set.create`: lists, strings, dict
/// keys, and ranges (the reference's `hasattr(init, "__iter__")` — an
/// `XCollectionInstance` has no `__iter__` and is rejected).
fn iterable_values(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(items) => Some(items.borrow().clone()),
        Value::Str(text) => Some(
            text.chars()
                .map(|character| Value::string(character.to_string()))
                .collect(),
        ),
        Value::Object(map) => Some(
            map.borrow()
                .keys()
                .map(key_to_value)
                .collect(),
        ),
        Value::Range(start, stop, step) => {
            if *step == 0 {
                return Some(Vec::new());
            }
            let mut values = Vec::new();
            let mut current = *start;
            while (*step > 0 && current < *stop) || (*step < 0 && current > *stop) {
                values.push(Value::Int(current));
                current += step;
            }
            Some(values)
        }
        _ => None,
    }
}

pub fn key_to_value(key: &ObjectKey) -> Value {
    match key {
        ObjectKey::Str(text) => Value::Str(Rc::clone(text)),
        ObjectKey::Int(number) => Value::Int(*number),
        ObjectKey::Float(number) => Value::Float(*number),
        ObjectKey::Bool(flag) => Value::Bool(*flag),
    }
}

/// The raw sequence a sequence-kind instance stores, or `None` when the
/// instance's data is not an array (a programming error in this module).
pub fn seq_items(data: &Value) -> Option<Rc<RefCell<Vec<Value>>>> {
    match data {
        Value::Array(items) => Some(Rc::clone(items)),
        _ => None,
    }
}

/// The raw map a map-kind instance stores (`HashMap`, and the reference
/// dict shapes of `PriorityQueue`/`Trie`).
pub fn map_data(data: &Value) -> Option<Rc<RefCell<ObjectMap>>> {
    match data {
        Value::Object(map) => Some(Rc::clone(map)),
        _ => None,
    }
}

/// `call_pure` covers every instance method that never re-enters the VM.
/// The callback-driven ones (`filter`, `groupBy`, `PriorityQueue`'s
/// comparator, …) live in `Vm::collection_method_call`.
pub fn call_pure(
    kind: CollectionKind,
    method: &str,
    data: &Value,
    args: &[Value],
) -> Result<Value, XError> {
    match kind {
        CollectionKind::Stack => stack_call(method, data, args),
        CollectionKind::Queue => queue_call(method, data, args),
        CollectionKind::LinkedList => linkedlist_call(method, data, args),
        CollectionKind::HashMap => hashmap_call(method, data, args),
        CollectionKind::Set => set_call(method, data, args),
        CollectionKind::Trie => trie_call(method, data, args),
        CollectionKind::PriorityQueue => {
            // Handled in the VM (comparators re-enter user code); only
            // comparator-free work can land here.
            priorityqueue_call(method, data, args)
        }
    }
}

fn no_args(label: &str, method: &str, args: &[Value]) -> Result<(), XError> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(XError::runtime(format!(
            "{label}.{method} expects no arguments"
        )))
    }
}

fn one_arg<'a>(
    label: &str,
    method: &str,
    args: &'a [Value],
    message: &str,
) -> Result<&'a Value, XError> {
    if args.len() == 1 {
        Ok(&args[0])
    } else {
        Err(XError::runtime(format!("{label}.{method} {message}")))
    }
}

fn seq(data: &Value, label: &str) -> Result<Rc<RefCell<Vec<Value>>>, XError> {
    seq_items(data).ok_or_else(|| XError::runtime(format!("{label} expects a {label} instance")))
}

fn stack_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "Stack";
    let items = seq(data, LABEL)?;
    match method {
        "push" => {
            one_arg(LABEL, method, args, "expects a value argument")?;
            items.borrow_mut().push(args[0].clone());
            Ok(Value::Null)
        }
        "pop" => {
            no_args(LABEL, method, args)?;
            let mut items = items.borrow_mut();
            if items.is_empty() {
                return Err(XError::runtime("Stack.pop: stack is empty"));
            }
            Ok(items.pop().expect("non-empty stack"))
        }
        "peek" => {
            no_args(LABEL, method, args)?;
            let items = items.borrow();
            items
                .last()
                .cloned()
                .ok_or_else(|| XError::runtime("Stack.peek: stack is empty"))
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Int(items.borrow().len() as i64))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(items.borrow().is_empty()))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            items.borrow_mut().clear();
            Ok(Value::Null)
        }
        "toArray" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Array(Rc::clone(&items)))
        }
        other => Err(XError::runtime(format!(
            "Stack has no method '{other}'"
        ))),
    }
}

fn queue_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "Queue";
    let items = seq(data, LABEL)?;
    match method {
        "enqueue" => {
            one_arg(LABEL, method, args, "expects a value argument")?;
            items.borrow_mut().push(args[0].clone());
            Ok(Value::Null)
        }
        "dequeue" => {
            no_args(LABEL, method, args)?;
            let mut items = items.borrow_mut();
            if items.is_empty() {
                return Err(XError::runtime("Queue.dequeue: queue is empty"));
            }
            Ok(items.remove(0))
        }
        "peek" => {
            no_args(LABEL, method, args)?;
            let items = items.borrow();
            items
                .first()
                .cloned()
                .ok_or_else(|| XError::runtime("Queue.peek: queue is empty"))
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Int(items.borrow().len() as i64))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(items.borrow().is_empty()))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            items.borrow_mut().clear();
            Ok(Value::Null)
        }
        "toArray" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Array(Rc::clone(&items)))
        }
        other => Err(XError::runtime(format!(
            "Queue has no method '{other}'"
        ))),
    }
}

#[allow(clippy::too_many_lines)]
fn linkedlist_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "LinkedList";
    let items = seq(data, LABEL)?;
    match method {
        "add" | "addFirst" | "addLast" => {
            one_arg(LABEL, method, args, "expects a value argument")?;
            let mut items = items.borrow_mut();
            match method {
                "addFirst" => items.insert(0, args[0].clone()),
                _ => items.push(args[0].clone()),
            }
            Ok(Value::Null)
        }
        "remove" => {
            one_arg(LABEL, method, args, "expects a value argument")?;
            let sought = &args[0];
            let mut items = items.borrow_mut();
            let found = items.iter().position(|value| {
                strict_equal(value, sought)
            });
            match found {
                Some(index) => {
                    items.remove(index);
                    Ok(Value::Bool(true))
                }
                None => Ok(Value::Bool(false)),
            }
        }
        "removeFirst" | "removeLast" => {
            no_args(LABEL, method, args)?;
            let mut items = items.borrow_mut();
            if items.is_empty() {
                return Err(XError::runtime(format!(
                    "LinkedList.{method}: list is empty"
                )));
            }
            Ok(if method == "removeFirst" {
                items.remove(0)
            } else {
                items.pop().expect("non-empty list")
            })
        }
        "get" => {
            one_arg(LABEL, method, args, "expects an index argument")?;
            // Python: `isinstance(index, int)` — booleans count (`true` → 1).
            let offset = match &args[0] {
                Value::Int(number) => *number,
                Value::Bool(flag) => i64::from(*flag),
                _ => {
                    return Err(XError::runtime("LinkedList.get index out of bounds"));
                }
            };
            let items = items.borrow();
            if offset < 0 || offset as usize >= items.len() {
                return Err(XError::runtime("LinkedList.get index out of bounds"));
            }
            Ok(items[offset as usize].clone())
        }
        "getFirst" | "getLast" => {
            no_args(LABEL, method, args)?;
            let items = items.borrow();
            let value = if method == "getFirst" {
                items.first()
            } else {
                items.last()
            };
            value
                .cloned()
                .ok_or_else(|| XError::runtime(format!("LinkedList.{method}: list is empty")))
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Int(items.borrow().len() as i64))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(items.borrow().is_empty()))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            items.borrow_mut().clear();
            Ok(Value::Null)
        }
        "contains" | "indexOf" => {
            one_arg(LABEL, method, args, "expects a value argument")?;
            let sought = &args[0];
            let items = items.borrow();
            let found = items
                .iter()
                .position(|value| strict_equal(value, sought));
            Ok(if method == "contains" {
                Value::Bool(found.is_some())
            } else {
                Value::Int(found.map_or(-1, |index| index as i64))
            })
        }
        "toArray" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Array(Rc::clone(&items)))
        }
        "reverse" => {
            no_args(LABEL, method, args)?;
            items.borrow_mut().reverse();
            Ok(Value::Null)
        }
        other => Err(XError::runtime(format!(
            "LinkedList has no method '{other}'"
        ))),
    }
}

#[allow(clippy::too_many_lines)]
fn hashmap_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "HashMap";
    let map = map_data(data).ok_or_else(|| XError::runtime("HashMap expects a HashMap instance"))?;
    match method {
        "set" => {
            if args.len() != 2 {
                return Err(XError::runtime(
                    "HashMap.set expects hashmap, key, and value arguments",
                ));
            }
            let key = hashmap_key(&args[0])?;
            map.borrow_mut().set(key, args[1].clone());
            Ok(Value::Null)
        }
        "get" => {
            one_arg(LABEL, method, args, "expects key argument")?;
            let key = hashmap_lookup_key(&args[0]);
            Ok(map.borrow().get(&key).cloned().unwrap_or(Value::Null))
        }
        "has" => {
            one_arg(LABEL, method, args, "expects key argument")?;
            let key = hashmap_lookup_key(&args[0]);
            Ok(Value::Bool(map.borrow().contains(&key)))
        }
        "remove" => {
            one_arg(LABEL, method, args, "expects key argument")?;
            let key = hashmap_lookup_key(&args[0]);
            let removed = map.borrow().get(&key).cloned();
            map.borrow_mut().remove(&key);
            Ok(removed.unwrap_or(Value::Null))
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Int(map.borrow().len() as i64))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(map.borrow().is_empty()))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            let mut map = map.borrow_mut();
            for key in map.keys().cloned().collect::<Vec<_>>() {
                map.remove(&key);
            }
            Ok(Value::Null)
        }
        "keys" => {
            no_args(LABEL, method, args)?;
            Ok(Value::array(
                map.borrow().keys().map(key_to_value).collect(),
            ))
        }
        "values" => {
            no_args(LABEL, method, args)?;
            Ok(Value::array(
                map.borrow().iter().map(|(_, value)| value.clone()).collect(),
            ))
        }
        "entries" => {
            no_args(LABEL, method, args)?;
            Ok(Value::array(
                map.borrow()
                    .iter()
                    .map(|(key, value)| Value::array(vec![key_to_value(key), value.clone()]))
                    .collect(),
            ))
        }
        "merge" => {
            if args.is_empty() {
                return Err(XError::runtime(
                    "HashMap.merge expects at least one other HashMap",
                ));
            }
            let mut result = map.borrow().clone();
            for other in args {
                let other_map = match other {
                    Value::Collection(collection)
                        if collection.kind == CollectionKind::HashMap =>
                    {
                        map_data(&collection.data.borrow()).expect("HashMap data")
                    }
                    Value::Object(other) => Rc::clone(other),
                    _ => {
                        return Err(XError::runtime(
                            "HashMap.merge all arguments must be HashMaps",
                        ));
                    }
                };
                for (key, value) in other_map.borrow().iter() {
                    result.set(key.clone(), value.clone());
                }
            }
            let mut fresh = ObjectMap::new();
            for (key, value) in result.iter() {
                fresh.set(key.clone(), value.clone());
            }
            Ok(instance(
                CollectionKind::HashMap,
                Value::Object(Rc::new(RefCell::new(fresh))),
            ))
        }
        "getOrDefault" => {
            if args.len() != 2 {
                return Err(XError::runtime(
                    "HashMap.getOrDefault expects key and default value",
                ));
            }
            let key = hashmap_lookup_key(&args[0]);
            Ok(map
                .borrow()
                .get(&key)
                .cloned()
                .unwrap_or_else(|| args[1].clone()))
        }
        "putAll" => {
            one_arg(LABEL, method, args, "expects another HashMap")?;
            let other_map = match &args[0] {
                Value::Collection(collection)
                    if collection.kind == CollectionKind::HashMap =>
                {
                    map_data(&collection.data.borrow()).expect("HashMap data")
                }
                Value::Object(other) => Rc::clone(other),
                _ => {
                    return Err(XError::runtime(
                        "HashMap.putAll expects HashMap instances",
                    ));
                }
            };
            let updates: Vec<(ObjectKey, Value)> = other_map
                .borrow()
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            let mut map = map.borrow_mut();
            for (key, value) in updates {
                map.set(key, value);
            }
            Ok(Value::Null)
        }
        // Callback-driven methods live in the VM.
        "filter" | "map" | "reduce" | "computeIfAbsent" | "computeIfPresent" => Err(
            XError::runtime(format!("HashMap.{method} requires the VM dispatch")),
        ),
        other => Err(XError::runtime(format!(
            "HashMap has no method '{other}'"
        ))),
    }
}

/// `HashMap`'s `str(key)` coercion with the reference's key-type check.
fn hashmap_key(value: &Value) -> Result<ObjectKey, XError> {
    match value {
        Value::Str(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(ObjectKey::Str(Rc::from(py_str(value))))
        }
        _ => Err(XError::runtime(
            "HashMap keys must be strings, numbers, or booleans",
        )),
    }
}

fn set_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "Set";
    let items = seq(data, LABEL)?;
    match method {
        "add" => {
            one_arg(LABEL, method, args, "expects exactly one value argument")?;
            let mut items = items.borrow_mut();
            if !items.iter().any(|kept| set_key_eq(kept, &args[0])) {
                items.push(args[0].clone());
            }
            Ok(Value::Null)
        }
        "has" => {
            one_arg(LABEL, method, args, "expects exactly one value argument")?;
            Ok(Value::Bool(
                items.borrow().iter().any(|kept| set_key_eq(kept, &args[0])),
            ))
        }
        "remove" => {
            one_arg(LABEL, method, args, "expects exactly one value argument")?;
            let mut items = items.borrow_mut();
            let found = items.iter().position(|kept| set_key_eq(kept, &args[0]));
            match found {
                Some(index) => {
                    items.remove(index);
                    Ok(Value::Bool(true))
                }
                None => Ok(Value::Bool(false)),
            }
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Int(items.borrow().len() as i64))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(items.borrow().is_empty()))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            items.borrow_mut().clear();
            Ok(Value::Null)
        }
        "toArray" => {
            no_args(LABEL, method, args)?;
            let mut values = items.borrow().clone();
            values.sort_by_key(py_str);
            Ok(Value::array(values))
        }
        "union" | "intersection" | "difference" => {
            one_arg(LABEL, method, args, "expects exactly two Set arguments")?;
            let other = match &args[0] {
                Value::Collection(collection) if collection.kind == CollectionKind::Set => {
                    seq_items(&collection.data.borrow()).expect("Set data")
                }
                _ => {
                    return Err(XError::runtime(format!(
                        "Set.{method}: second argument must be a Set instance"
                    )));
                }
            };
            let mine: Vec<Value> = items.borrow().clone();
            let theirs: Vec<Value> = other.borrow().clone();
            let kept: Vec<Value> = match method {
                "union" => {
                    let mut merged = mine;
                    for value in theirs {
                        if !merged.iter().any(|kept| set_key_eq(kept, &value)) {
                            merged.push(value);
                        }
                    }
                    merged
                }
                "intersection" => mine
                    .into_iter()
                    .filter(|value| theirs.iter().any(|kept| set_key_eq(kept, value)))
                    .collect(),
                _ => mine
                    .into_iter()
                    .filter(|value| !theirs.iter().any(|kept| set_key_eq(kept, value)))
                    .collect(),
            };
            Ok(instance(CollectionKind::Set, Value::array(kept)))
        }
        other => Err(XError::runtime(format!(
            "Set has no method '{other}'"
        ))),
    }
}

fn trie_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "Trie";
    let root = map_data(data).ok_or_else(|| XError::runtime("Trie expects a Trie instance"))?;
    match method {
        "insert" | "search" | "startsWith" | "remove" => {
            let word = trie_word(LABEL, method, args)?;
            match method {
                "insert" => Ok(trie_insert(&root, &word)),
                "search" => Ok(Value::Bool(trie_search(&root, &word))),
                "startsWith" => Ok(Value::Bool(trie_starts_with(&root, &word))),
                _ => Ok(Value::Bool(trie_remove(&root, &word))),
            }
        }
        "size" => {
            no_args(LABEL, method, args)?;
            Ok(trie_count(&root))
        }
        "isEmpty" => {
            no_args(LABEL, method, args)?;
            Ok(Value::Bool(matches!(trie_count(&root), Value::Int(0))))
        }
        "clear" => {
            no_args(LABEL, method, args)?;
            let mut root = root.borrow_mut();
            root.set(
                ObjectKey::Str(Rc::from("children")),
                Value::Object(Rc::new(RefCell::new(ObjectMap::new()))),
            );
            root.set(ObjectKey::Str(Rc::from("is_end")), Value::Bool(false));
            root.set(ObjectKey::Str(Rc::from("count")), Value::Int(0));
            Ok(Value::Null)
        }
        "getAllWords" => {
            no_args(LABEL, method, args)?;
            Ok(Value::array(trie_words(&root, "")))
        }
        "getWordsWithPrefix" => {
            one_arg(LABEL, method, args, "expects a prefix argument")?;
            let prefix = match &args[0] {
                Value::Str(text) => text.clone(),
                _ => {
                    return Err(XError::runtime(
                        "Trie.getWordsWithPrefix: prefix must be a string",
                    ));
                }
            };
            let node = trie_walk(&root, prefix.as_ref());
            match node {
                None => Ok(Value::array(Vec::new())),
                Some(node) => Ok(Value::array(trie_words_from(&node, prefix.as_ref()))),
            }
        }
        other => Err(XError::runtime(format!(
            "Trie has no method '{other}'"
        ))),
    }
}

fn trie_word(label: &str, method: &str, args: &[Value]) -> Result<Rc<str>, XError> {
    if args.len() != 1 {
        return Err(XError::runtime(format!(
            "{label}.{method} expects a {} argument",
            if method == "startsWith" {
                "prefix"
            } else {
                "word"
            }
        )));
    }
    match &args[0] {
        Value::Str(text) => Ok(Rc::clone(text)),
        _ => Err(XError::runtime(format!(
            "{label}.{method} {} must be a string",
            if method == "startsWith" {
                "prefix"
            } else {
                "word"
            }
        ))),
    }
}

fn trie_children(node: &Rc<RefCell<ObjectMap>>) -> Option<Rc<RefCell<ObjectMap>>> {
    let borrowed = node.borrow();
    let children = borrowed.get(&ObjectKey::Str(Rc::from("children")))?;
    match children {
        Value::Object(children) => Some(Rc::clone(children)),
        _ => None,
    }
}

fn trie_walk(root: &Rc<RefCell<ObjectMap>>, prefix: &str) -> Option<Rc<RefCell<ObjectMap>>> {
    let mut node = Rc::clone(root);
    for character in prefix.chars() {
        let children = trie_children(&node)?;
        let next = {
            let borrowed = children.borrow();
            borrowed
                .get(&ObjectKey::Str(Rc::from(character.to_string())))?
                .clone()
        };
        node = match next {
            Value::Object(next) => Rc::clone(&next),
            _ => return None,
        };
    }
    Some(node)
}

fn trie_count(root: &Rc<RefCell<ObjectMap>>) -> Value {
    root.borrow()
        .get(&ObjectKey::Str(Rc::from("count")))
        .cloned()
        .unwrap_or(Value::Int(0))
}

fn trie_is_end(node: &Rc<RefCell<ObjectMap>>) -> bool {
    matches!(
        node.borrow().get(&ObjectKey::Str(Rc::from("is_end"))),
        Some(Value::Bool(true))
    )
}

fn trie_insert(root: &Rc<RefCell<ObjectMap>>, word: &str) -> Value {
    let mut node = Rc::clone(root);
    for character in word.chars() {
        let children = trie_children(&node).expect("trie children");
        let key = ObjectKey::Str(Rc::from(character.to_string()));
        let next = {
            let borrowed = children.borrow();
            borrowed.get(&key).cloned()
        };
        let next = if let Some(Value::Object(next)) = next {
            next
        } else {
            let mut fresh = ObjectMap::new();
            fresh.set(
                ObjectKey::Str(Rc::from("children")),
                Value::Object(Rc::new(RefCell::new(ObjectMap::new()))),
            );
            fresh.set(ObjectKey::Str(Rc::from("is_end")), Value::Bool(false));
            let fresh = Rc::new(RefCell::new(fresh));
            children
                .borrow_mut()
                .set(key, Value::Object(Rc::clone(&fresh)));
            fresh
        };
        node = next;
    }
    if !trie_is_end(&node) {
        node.borrow_mut()
            .set(ObjectKey::Str(Rc::from("is_end")), Value::Bool(true));
        let count = match trie_count(root) {
            Value::Int(number) => number + 1,
            _ => 1,
        };
        root.borrow_mut()
            .set(ObjectKey::Str(Rc::from("count")), Value::Int(count));
    }
    Value::Null
}

fn trie_search(root: &Rc<RefCell<ObjectMap>>, word: &str) -> bool {
    trie_walk(root, word).is_some_and(|node| trie_is_end(&node))
}

fn trie_starts_with(root: &Rc<RefCell<ObjectMap>>, prefix: &str) -> bool {
    trie_walk(root, prefix).is_some()
}

fn trie_remove(root: &Rc<RefCell<ObjectMap>>, word: &str) -> bool {
    fn remove_helper(
        root: &Rc<RefCell<ObjectMap>>,
        node: &Rc<RefCell<ObjectMap>>,
        word: &[char],
        index: usize,
    ) -> bool {
        if index == word.len() {
            if !trie_is_end(node) {
                return false;
            }
            node.borrow_mut()
                .set(ObjectKey::Str(Rc::from("is_end")), Value::Bool(false));
            let count = match trie_count(root) {
                Value::Int(number) => number - 1,
                _ => 0,
            };
            root.borrow_mut()
                .set(ObjectKey::Str(Rc::from("count")), Value::Int(count));
            return trie_children(node)
                .is_none_or(|children| children.borrow().is_empty());
        }
        let character = word[index];
        let Some(children) = trie_children(node) else {
            return false;
        };
        let key = ObjectKey::Str(Rc::from(character.to_string()));
        let child = {
            let borrowed = children.borrow();
            borrowed.get(&key).cloned()
        };
        let Some(Value::Object(child)) = child else {
            return false;
        };
        let should_delete = remove_helper(root, &child, word, index + 1);
        if should_delete {
            children.borrow_mut().remove(&key);
            let child_count =
                trie_children(node).map_or(0, |rest| rest.borrow().len());
            return child_count == 0 && !trie_is_end(node);
        }
        false
    }
    let characters: Vec<char> = word.chars().collect();
    remove_helper(root, root, &characters, 0)
}

fn trie_words(root: &Rc<RefCell<ObjectMap>>, prefix: &str) -> Vec<Value> {
    trie_words_from(root, prefix)
}

fn trie_words_from(node: &Rc<RefCell<ObjectMap>>, prefix: &str) -> Vec<Value> {
    let mut words = Vec::new();
    if trie_is_end(node) {
        words.push(Value::string(prefix));
    }
    if let Some(children) = trie_children(node) {
        for (key, child) in children.borrow().iter() {
            let ObjectKey::Str(character) = key else {
                continue;
            };
            let Value::Object(child) = child else {
                continue;
            };
            let mut extended = prefix.to_string();
            extended.push_str(character);
            words.extend(trie_words_from(child, &extended));
        }
    }
    words
}

/// Safety net for [`call_pure`]: every heap-shaped method consults the
/// comparator, so `Vm::collection_method_call` intercepts `PriorityQueue`
/// before the pure dispatcher is reached.
fn priorityqueue_call(method: &str, data: &Value, args: &[Value]) -> Result<Value, XError> {
    const LABEL: &str = "PriorityQueue";
    let root = map_data(data)
        .ok_or_else(|| XError::runtime("PriorityQueue expects a PriorityQueue instance"))?;
    match method {
        "size" | "isEmpty" | "clear" | "toArray" | "enqueue" | "dequeue" | "peek" => {
            // Everything heap-shaped may consult the comparator — the VM
            // owns these. `call_pure` is only reached for unknown kinds.
            let _ = (&root, args);
            Err(XError::runtime(format!(
                "PriorityQueue.{method} requires the VM dispatch"
            )))
        }
        other => Err(XError::runtime(format!(
            "{LABEL} has no method '{other}'"
        ))),
    }
}
