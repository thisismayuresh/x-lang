//! Heap object shapes: closures, classes, instances, enums, namespaces,
//! exceptions, and native functions.

//! Class-chain walks assign `Rc` clones because the nodes are shared and
//! their fields can never be moved out.
#![allow(clippy::assigning_clones)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::bytecode::{FunctionProto, Visibility};

use super::error::XError;
use super::value::{ObjectMap, Value};

/// A host service the builtin natives reach through (output, input).
///
/// The VM implements this trait; keeping it here lets `crate::runtime` define
/// builtin signatures without depending on `crate::vm`.
pub trait NativeHost {
    /// Append a line to the program's stdout (the `print` builtin).
    fn write_line(&mut self, text: &str);

    /// Append text to the program's stdout without a trailing newline (the
    /// `input` builtin's prompt).
    fn write(&mut self, text: &str);

    /// Read one line of stdin for the `input` builtin (`None` at EOF).
    fn read_line(&mut self) -> Option<String>;

    /// The argument list the program was started with (`args`).
    fn program_args(&self) -> &[String];
}

/// A builtin function implementation: a plain function (most builtins) or a
/// capturing closure (bound natives such as `array.add`).
pub type NativeFn = Rc<dyn Fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError>>;

/// A builtin such as `print` or `typeOf`.
#[derive(Clone)]
pub struct Native {
    /// Display name (`"[function print]"`, overload messages, …).
    pub name: Rc<str>,
    pub func: NativeFn,
    /// Set for bound array methods whose implementation must re-enter the
    /// VM (callbacks): the interpreter intercepts calls before `func`.
    pub array_method: Option<ArrayMethodBinding>,
    /// Set for bound collection instance methods (`stack.push`): the
    /// interpreter dispatches on the receiver's kind and method name.
    pub collection_method: Option<CollectionMethodBinding>,
    /// `Thread.start` requires re-entering the VM to call the closure.
    pub thread_start: bool,
    /// A bound `ThreadHandle.join` / `.isAlive` method.
    pub thread_method: Option<(Rc<ThreadHandle>, ThreadMethod)>,
    /// A bound `Lock.lock` / `.tryLock` / `.unlock` / `.isLocked` method.
    pub lock_method: Option<(Rc<LockHandle>, LockMethod)>,
}

impl Native {
    /// Wrap `func` under `name`.
    pub fn new(
        name: impl Into<String>,
        func: impl Fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError> + 'static,
    ) -> Self {
        Self {
            name: Rc::from(name.into().into_boxed_str()),
            func: Rc::new(func),
            array_method: None,
            collection_method: None,
            thread_start: false,
            thread_method: None,
            lock_method: None,
        }
    }
}

/// The outcome of a worker run, kept until `join()` reads it.
#[derive(Clone, Debug)]
pub enum ThreadOutcome {
    Value(Value),
    Failed(XError),
    Thrown(Value, super::error::Location),
}

/// `System.concurrent.Thread.start(...)` returns one of these.
#[derive(Clone, Debug)]
pub struct ThreadHandle {
    pub outcome: ThreadOutcome,
}

/// Which `ThreadHandle` member a bound native implements.
#[derive(Clone, Copy, Debug)]
pub enum ThreadMethod {
    Join,
    IsAlive,
}

/// `System.concurrent.Lock()` — a re-entrant lock handle. The VM is
/// single-threaded, so there is no contention; the holder count still makes
/// `isLocked` and unbalanced `unlock` behave like the reference.
#[derive(Clone, Debug)]
pub struct LockHandle {
    pub holders: RefCell<usize>,
}

/// Which `Lock` member a bound native implements.
#[derive(Clone, Copy, Debug)]
pub enum LockMethod {
    Lock,
    TryLock,
    Unlock,
    IsLocked,
}

/// The observable state of an `async` result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromiseStatus {
    /// The body has run, but no `await` has consumed the result yet.
    Pending,
    /// An `await` has consumed the result.
    Awaited,
}

/// An eager async result: the body runs when the function is called, and
/// `await` flips [`PromiseStatus::Pending`] to [`PromiseStatus::Awaited`].
#[derive(Clone, Debug)]
pub struct PromiseState {
    pub status: PromiseStatus,
    pub value: Value,
}

impl PromiseState {
    /// A pending promise holding an already-computed value.
    pub fn pending(value: Value) -> Self {
        Self {
            status: PromiseStatus::Pending,
            value,
        }
    }
}

/// Which VM-dispatched array method a bound native implements.
///
/// These eight need to call back into the VM (user closures), which a
/// plain [`NativeFn`] cannot do; the interpreter routes them through
/// `Vm::array_method_call`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayMethodKind {
    Add,
    Map,
    Filter,
    Reduce,
    ForEach,
    Find,
    Some,
    Every,
    Sort,
}

/// A bound array-method receiver: the method kind plus the array the
/// method was fetched from (`a.map` → receiver `a`).
#[derive(Clone)]
pub struct ArrayMethodBinding {
    pub kind: ArrayMethodKind,
    pub items: Rc<RefCell<Vec<Value>>>,
}

/// A bound collection instance method: the instance fetched from plus the
/// method name (`stack.push` → receiver `stack`, method `"push"`).
#[derive(Clone)]
pub struct CollectionMethodBinding {
    pub instance: Rc<crate::collections::CollectionValue>,
    pub method: Rc<str>,
}

impl std::fmt::Debug for Native {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Native")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// A compiled function plus its captured environment.
///
/// Equality (used by `===`) follows the reference's dataclass comparison:
/// same declaration (prototype pointer), same captured slots, same bound
/// receiver, same owning class.
#[derive(Debug)]
pub struct Closure {
    pub proto: Rc<FunctionProto>,
    /// Captured slots; [`super::value::Value`] cells shared with enclosing
    /// frames while the upvalue is open.
    pub upvalues: Vec<Rc<RefCell<Value>>>,
    /// The instance a method was fetched from (`this`).
    pub bound_this: Option<Value>,
    /// The class that declared this function, for visibility context and
    /// `typeOf`'s `"method"` classification.
    pub parent_class: Option<Rc<ClassValue>>,
    /// `@trace`: log a `Calling …` line when this closure is invoked.
    pub trace: Cell<bool>,
}

impl Closure {
    /// Whether `typeOf` reports this function as a `"method"`.
    pub fn is_method(&self) -> bool {
        self.bound_this.is_some() || self.parent_class.is_some()
    }

    /// A copy bound to `instance` (method fetch from an instance).
    pub fn bound_to(&self, instance: Value) -> Rc<Closure> {
        Rc::new(Closure {
            proto: Rc::clone(&self.proto),
            upvalues: self.upvalues.clone(),
            bound_this: Some(instance),
            parent_class: self.parent_class.clone(),
            trace: Cell::new(self.trace.get()),
        })
    }

    /// A static binding: same function without a receiver.
    pub fn unbound(&self) -> Rc<Closure> {
        Rc::new(Closure {
            proto: Rc::clone(&self.proto),
            upvalues: self.upvalues.clone(),
            bound_this: None,
            parent_class: self.parent_class.clone(),
            trace: Cell::new(self.trace.get()),
        })
    }
}

impl PartialEq for Closure {
    fn eq(&self, other: &Self) -> bool {
        if !Rc::ptr_eq(&self.proto, &other.proto) {
            return false;
        }
        if self.upvalues.len() != other.upvalues.len() {
            return false;
        }
        // The reference compares closure *environments* by identity; our
        // environments are the captured slot cells, so pointer equality on
        // each slot reproduces it.
        if !self
            .upvalues
            .iter()
            .zip(&other.upvalues)
            .all(|(a, b)| Rc::ptr_eq(a, b))
        {
            return false;
        }
        match (&self.bound_this, &other.bound_this) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                if !receiver_equal(a, b) {
                    return false;
                }
            }
            _ => return false,
        }
        match (&self.parent_class, &other.parent_class) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Bound-receiver comparison for closures: `===` on instances is
/// identity, but the reference's `XFunction` dataclass compares
/// `bound_this` with the `XInstance` dataclass rule (same class, equal
/// field contents) — `b1.m === b2.m` is true for equal-field instances.
fn receiver_equal(left: &Value, right: &Value) -> bool {
    if super::ops::strict_equal(left, right) {
        return true;
    }
    match (left, right) {
        (Value::Instance(a), Value::Instance(b)) => {
            Rc::ptr_eq(&a.class, &b.class) && fields_equal(&a.fields.borrow(), &b.fields.borrow())
        }
        _ => false,
    }
}

/// The reference's dict equality for instance fields: same entries
/// regardless of insertion order, values compared with X `==`.
fn fields_equal(left: &ObjectMap, right: &ObjectMap) -> bool {
    left.len() == right.len()
        && left.iter().all(|(key, value)| {
            right
                .get(key)
                .is_some_and(|other| super::ops::loose_equal(value, other))
        })
}

/// A same-name function overload group (the reference's list of
/// `XFunction`s wrapped as `OverloadedFunction` on read).
///
/// The function list is behind a [`RefCell`] so a later same-name
/// declaration can `push` in place: every earlier `Value::Overloaded`
/// handle shares the group and sees the new overload, matching Python's
/// shared-list semantics (`let a = f; function f(x){}` → `a` sees both).
#[derive(Debug)]
pub struct OverloadGroup {
    pub name: Rc<str>,
    pub functions: RefCell<Vec<Value>>,
}

impl OverloadGroup {
    /// A group holding a single function.
    pub fn single(name: impl Into<String>, function: Value) -> Self {
        Self {
            name: Rc::from(name.into().into_boxed_str()),
            functions: RefCell::new(vec![function]),
        }
    }

    /// Append `function` to the group (in place, visible to all holders).
    pub fn push(&self, function: Value) {
        self.functions.borrow_mut().push(function);
    }

    /// The functions in declaration order.
    pub fn functions(&self) -> std::cell::Ref<'_, Vec<Value>> {
        self.functions.borrow()
    }
}

impl PartialEq for OverloadGroup {
    fn eq(&self, other: &Self) -> bool {
        if self.name != other.name {
            return false;
        }
        let left = self.functions.borrow();
        let right = other.functions.borrow();
        left.len() == right.len()
            && left
                .iter()
                .zip(right.iter())
                .all(|(a, b)| super::ops::strict_equal(a, b))
    }
}

/// One declared method, with its class-body upvalues already captured.
#[derive(Debug)]
pub struct MethodBinding {
    /// The closure template: `bound_this` is `None` until the method is
    /// fetched from an instance.
    pub closure: Rc<Closure>,
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_constructor: bool,
    /// `final` — a subclass redeclaration is rejected at class build.
    pub is_final: bool,
    /// Parameter type names for overload-shadowing decisions.
    pub signature: Vec<String>,
    /// The class that declared the method (set once the class value
    /// exists; methods are attached in a second pass).
    pub owner: RefCell<Option<Rc<ClassValue>>>,
}

/// A declared instance/static field.
#[derive(Debug)]
pub struct FieldBinding {
    pub name: Rc<str>,
    /// Initializer closure (invoked with `this` bound), or `None`.
    pub init: Option<Rc<Closure>>,
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_final: bool,
    pub type_name: Option<String>,
    /// Owning class, filled in the second pass like [`MethodBinding::owner`].
    pub owner: RefCell<Option<Rc<ClassValue>>>,
}

/// A class value: methods and fields attached after construction because
/// method closures capture the class body scope, which needs the class
/// itself to exist first.
#[derive(Debug)]
pub struct ClassValue {
    pub name: String,
    pub parent: Option<Rc<ClassValue>>,
    pub is_final: bool,
    /// `Throwable` and friends: constructing them initializes exception
    /// fields instead of running user constructors.
    pub is_exception_base: bool,
    pub methods: RefCell<Vec<Rc<MethodBinding>>>,
    pub fields: RefCell<Vec<Rc<FieldBinding>>>,
    pub static_fields: RefCell<ObjectMap>,
    /// Nested classes (`Outer.Inner`), if the compiler binds them here.
    pub nested: RefCell<ObjectMap>,
    /// Interface names from `implements`, raw text (generics included).
    pub implemented_types: Vec<String>,
    /// `<T, U>` type parameter names; runtime validation treats them as
    /// wildcards.
    pub generic_parameters: Vec<String>,
    /// `@trace`: log a `Constructing …` line when this class is constructed.
    pub trace: Cell<bool>,
}

impl ClassValue {
    /// Whether `requester` may access `visibility`-protected members of
    /// this class (exact identity for private, subclass walk for
    /// protected).
    pub fn allows(&self, visibility: Visibility, requester: Option<&Rc<ClassValue>>) -> bool {
        match visibility {
            Visibility::Public => true,
            Visibility::Private => {
                requester.is_some_and(|current| std::ptr::eq(Rc::as_ptr(current), self))
            }
            Visibility::Protected => {
                let Some(requester) = requester else {
                    return false;
                };
                let mut current = Some(Rc::clone(requester));
                while let Some(class) = current {
                    if std::ptr::eq(Rc::as_ptr(&class), self) {
                        return true;
                    }
                    current = class.parent.clone();
                }
                false
            }
        }
    }

    /// Every visible method named `name` walking the inheritance chain,
    /// honouring same-signature shadowing (own declaration hides an
    /// inherited one with the same parameter type list).
    ///
    /// Takes the class behind its [`Rc`] because the walk follows `parent`
    /// pointers.
    pub fn find_methods(this: &Rc<ClassValue>, name: &str) -> Vec<Rc<MethodBinding>> {
        let mut found: Vec<Rc<MethodBinding>> = Vec::new();
        let mut signatures: Vec<Vec<String>> = Vec::new();
        let mut cursor = Some(Rc::clone(this));
        while let Some(class) = cursor {
            for method in class.methods.borrow().iter() {
                if method.is_static || method.is_constructor || method.closure.proto.name != name {
                    continue;
                }
                if signatures.iter().any(|sig| *sig == method.signature) {
                    continue;
                }
                signatures.push(method.signature.clone());
                found.push(Rc::clone(method));
            }
            cursor = class.parent.clone();
        }
        found
    }

    /// The constructor overloads (own class only, like the reference's
    /// "own constructors only" rule).
    pub fn constructors(&self) -> Vec<Rc<MethodBinding>> {
        self.methods
            .borrow()
            .iter()
            .filter(|method| method.is_constructor && !method.is_static)
            .map(Rc::clone)
            .collect()
    }
}

/// An instance: a class pointer plus its own field storage.
#[derive(Debug)]
pub struct InstanceValue {
    pub class: Rc<ClassValue>,
    /// Insertion-ordered instance fields (dynamic fields included).
    pub fields: RefCell<ObjectMap>,
}

/// An enum definition: `Color` in `Color.Red`.
#[derive(Debug)]
pub struct EnumDef {
    pub name: String,
    /// Member values in declaration order (implicit values are 0-based
    /// indices, evaluated in the enclosing scope).
    pub members: Vec<(Rc<str>, Value)>,
}

impl EnumDef {
    /// The member named `name`.
    pub fn member(&self, name: &str) -> Option<(usize, &Value)> {
        self.members
            .iter()
            .position(|(member, _)| member.as_ref() == name)
            .map(|index| (index, &self.members[index].1))
    }
}

/// One enum member: identity is (enum definition, member index).
#[derive(Debug)]
pub struct EnumMemberValue {
    pub def: Rc<EnumDef>,
    pub index: usize,
}

impl EnumMemberValue {
    /// The member's name.
    pub fn name(&self) -> &str {
        &self.def.members[self.index].0
    }

    /// The member's value.
    pub fn value(&self) -> &Value {
        &self.def.members[self.index].1
    }
}

/// A namespace (also used for enum containers in the reference, which
/// stores members in an `Environment`).
#[derive(Debug)]
pub struct NamespaceValue {
    /// Rendered by `print` as `[{label}]` when set.
    pub label: Option<String>,
    pub entries: RefCell<ObjectMap>,
}

impl NamespaceValue {
    /// A namespace with a display label (`"namespace System"`).
    pub fn labeled(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            entries: RefCell::new(ObjectMap::new()),
        }
    }

    /// A namespace without a label (renders as a `{member: value}` map).
    pub fn unlabeled() -> Self {
        Self {
            label: None,
            entries: RefCell::new(ObjectMap::new()),
        }
    }
}

/// The `super` expression value: the receiver plus the parent class whose
/// members `super.name` resolves against.
#[derive(Debug)]
pub struct SuperValue {
    pub instance: Value,
    pub parent_class: Rc<ClassValue>,
}

/// An exception value (`throw` payload and wrapped runtime errors).
#[derive(Clone, Debug, PartialEq)]
pub struct ExceptionValue {
    /// The X class name (`"IOException"`, `"RuntimeException"`, or a user
    /// class name).
    pub name: String,
    pub message: String,
    pub cause: Option<Value>,
    /// Single `at file:line:column` frame attached at throw time.
    ///
    /// [`RefCell`] so the throw-site stamp mutates through every shared
    /// handle, like the reference's in-place `ThrownValue` stamping
    /// (`let e = RuntimeException("y"); throw e;` — `e.stack` fills in).
    pub stack: RefCell<Option<String>>,
}

impl ExceptionValue {
    /// A fresh exception value.
    pub fn new(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
            cause: None,
            stack: RefCell::new(None),
        }
    }
}

/// The state of a live `for`-loop iterator (`Op::MakeIterator`).
///
/// Arrays iterate as a live view so pushes and pops during the loop behave
/// like Python's list iterator; object/instance keys are snapshotted (the
/// reference does the same for `for-in`, so `delete(obj[key])` inside the
/// loop cannot fail mid-iteration).
#[derive(Debug)]
pub enum IteratorState {
    /// Elements of an array (live — the backing `Vec` is shared).
    Array {
        items: Rc<RefCell<Vec<Value>>>,
        index: usize,
    },
    /// A pre-materialised value sequence (string characters, snapshot keys,
    /// instance field names).
    Sequence { values: Vec<Value>, index: usize },
    /// `range(start, stop, step)` walked element by element.
    Range { current: i64, stop: i64, step: i64 },
}
