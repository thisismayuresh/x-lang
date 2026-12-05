//! The X bytecode virtual machine.
//!
//! The VM executes [`Program`] bytecode produced by [`crate::compiler`].
//! Frames keep their locals in shared [`Rc<RefCell<Value>>`] slot cells
//! (so closures capture by reference) while expression temporaries live on
//! a single shared value stack. Exception handlers are ranges on the
//! function's code; unwinding takes the first containing handler in
//! registration order (innermost first).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::bytecode::{
    ClassParent, ClassProto, Constant, Fallback, FunctionProto, Handler, HandlerKind, MethodProto,
    NO_CONTEXT, Op, PatternProto, PatternSource, Program, Visibility,
};
use crate::collections as x_collections;
use crate::diagnostics::{Diagnostic, Position, Span};
use crate::runtime::{
    ArrayMethodBinding, ArrayMethodKind, ClassValue, Closure, CollectionMethodBinding, EnumDef,
    EnumMemberValue, ExceptionValue, FieldBinding, InstanceValue, IteratorState, Location,
    LockHandle, LockMethod, MethodBinding, NamespaceValue, Native, NativeHost, ObjectKey,
    ObjectMap, OverloadGroup, PromiseState, SuperValue, ThreadHandle, ThreadMethod, ThreadOutcome,
    Value, XError, add, add_compound, await_value, compare, contains, div, div_compound, is_truthy,
    loose_equal, mul, mul_compound, negate, plus, rem, spread_values, strict_equal, stringify, sub,
    sub_compound, type_of, value_type_name, values_equal,
};

/// Nested-call ceiling; exceeding it raises the reference's recursion error.
const FRAME_LIMIT: usize = 10_000;

/// Builtin exception hierarchy: child → parent (the reference's
/// `EXCEPTION_PARENTS`), used when matching `catch` clauses against
/// [`Value::Exception`] payloads.
const EXCEPTION_PARENTS: &[(&str, &str)] = &[
    ("Error", "Throwable"),
    ("Exception", "Throwable"),
    ("RuntimeException", "Exception"),
    ("ArithmeticException", "RuntimeException"),
    ("TypeException", "RuntimeException"),
    ("IllegalArgumentException", "RuntimeException"),
    ("IndexOutOfBoundsException", "RuntimeException"),
    ("IOException", "Exception"),
    ("FileSystemException", "IOException"),
    ("HttpException", "IOException"),
    ("DatabaseException", "Exception"),
    ("DatabaseError", "Error"),
];

/// An exception travelling through the VM.
#[derive(Clone, Debug)]
pub enum Unwind {
    /// An internal error that has not yet passed through a `try`/`finally`
    /// handler (the reference converts it to a thrown value at that point).
    Fail(XError),
    /// A user `throw`, or a converted internal error, with the raise site.
    Throw { value: Value, location: Location },
}

impl From<XError> for Unwind {
    fn from(error: XError) -> Self {
        Self::Fail(error)
    }
}

/// Hidden slot values supplied by a caller that cannot derive them from
/// the closure (method wrappers and field initializers during class
/// construction).
#[derive(Debug, Default)]
struct HiddenFill {
    context: Option<Value>,
    this: Option<Value>,
    super_: Option<Value>,
}

/// One activation record.
struct Frame {
    closure: Rc<Closure>,
    /// Index of the next instruction to run.
    ip: usize,
    /// Shared slot cells for this invocation.
    slots: Vec<Rc<RefCell<Value>>>,
    /// Per-slot declaration flags, parallel to `slots`. A slot's cell
    /// may hold *residue* left by a recycled temp (temps park values in
    /// slots that a later declaration reuses), so `InitLocal` decides
    /// "already declared" from this flag rather than from the cell
    /// being bound. `CloseTo` and handler entry clear the flags in the
    /// range they truncate.
    declared: Vec<bool>,
    /// High-water mark of slots the frame has declared (raised by
    /// `InitLocal`, reset by `CloseTo` and handler entry).
    slot_top: u16,
    /// Expression-stack depth at frame entry (handler entry truncates
    /// back to it).
    expr_base: usize,
    /// Exception parked by a `ResourceClose`/`Finally` entry, re-raised
    /// by `RethrowPending`.
    pending: Option<Unwind>,
    /// Arguments this call received (for `JumpIfArgPresent`).
    argc: usize,
    /// Set while a constructor frame runs: its `Return` yields the
    /// instance being constructed instead of the body's value.
    result_override: Option<Value>,
}

/// A running X program.
pub struct Vm<'a> {
    host: &'a mut dyn NativeHost,
    /// Per-module bindings (starts empty; the reference's module
    /// environment). Functions/classes/lets land here.
    globals: HashMap<String, Value>,
    /// Names declared `const` at module scope (assignment raises).
    const_globals: HashSet<String>,
    /// The builtin layer below `globals` (reads fall through; writes
    /// mutate in place).
    builtins: HashMap<String, Value>,
    /// Shared expression stack across all frames.
    stack: Vec<Value>,
    frames: Vec<Frame>,
    /// Source file name attached to every diagnostic location.
    source_name: Option<String>,
    /// `Op::AutoMain` has already invoked `main`.
    main_called: bool,
    /// Index of the instruction currently executing (fault site for
    /// diagnostics).
    op_ip: usize,
    /// Classes whose constructor frame is on the stack (final-field
    /// assignment window).
    constructor_stack: Vec<Rc<ClassValue>>,
    /// Typed arrays by allocation address, recording their element type.
    typed_arrays: HashMap<usize, String>,
    /// Local binding name → runtime class name, so an imported alias used
    /// as a type annotation (`Friendly greeter`) resolves to the class it
    /// names.
    type_aliases: HashMap<String, String>,
    /// Runtime annotation enforcement. Disabled with
    /// `[features] type_checker = false`.
    runtime_type_checks: bool,
}

impl<'a> Vm<'a> {
    /// A VM driving `host` for output/input/args.
    pub fn new(host: &'a mut dyn NativeHost) -> Self {
        Self {
            host,
            globals: HashMap::new(),
            const_globals: HashSet::new(),
            builtins: HashMap::new(),
            stack: Vec::new(),
            frames: Vec::new(),
            source_name: None,
            main_called: false,
            op_ip: 0,
            constructor_stack: Vec::new(),
            typed_arrays: HashMap::new(),
            type_aliases: HashMap::new(),
            runtime_type_checks: true,
        }
    }

    /// Enable or disable runtime annotation validation.
    pub fn set_runtime_type_checks(&mut self, enabled: bool) {
        self.runtime_type_checks = enabled;
    }

    /// Name recorded in runtime-error locations (`main.x`, …).
    pub fn set_source_name(&mut self, source_name: impl Into<String>) {
        self.source_name = Some(source_name.into());
    }

    /// Skip the synthetic `AutoMain` tail instruction. The REPL compiles one
    /// entry at a time and must not auto-call a `main` declared in it.
    pub fn skip_auto_main(&mut self) {
        self.main_called = true;
    }

    /// Seed a fresh VM with the globals retained by a REPL session.
    pub fn load_session_globals(
        &mut self,
        globals: std::collections::HashMap<String, Value>,
        const_globals: std::collections::HashSet<String>,
    ) {
        self.globals = globals;
        self.const_globals = const_globals;
    }

    /// Take the retained globals back out after a REPL entry finishes.
    pub fn take_session_globals(
        &mut self,
    ) -> (
        std::collections::HashMap<String, Value>,
        std::collections::HashSet<String>,
    ) {
        (
            std::mem::take(&mut self.globals),
            std::mem::take(&mut self.const_globals),
        )
    }

    /// Forget one session binding so the REPL can declare it again.
    pub fn forget_session_global(&mut self, name: &str) {
        self.globals.remove(name);
        self.const_globals.remove(name);
    }

    /// One retained global, if the session still has it.
    pub fn session_global(&self, name: &str) -> Option<&Value> {
        self.globals.get(name)
    }

    /// Install the builtin layer (print, range, exceptions, Object, …).
    pub fn install_builtins(&mut self) {
        let args = self.host.program_args().to_vec();
        crate::builtins::install(&mut self.builtins, &args);
    }

    /// Run `program` to completion; `Ok` carries the root frame's return
    /// value (usually what `main` produced).
    pub fn run(&mut self, program: &Program) -> Result<Option<Value>, Unwind> {
        let closure = Rc::new(Closure {
            proto: Rc::clone(&program.root),
            upvalues: Vec::new(),
            bound_this: None,
            parent_class: None,
            trace: Cell::new(false),
        });
        self.push_frame(closure, Vec::new(), HiddenFill::default())?;
        self.run_until(0)?;
        Ok(self.stack.pop())
    }

    /// Run instructions until the frame depth drops below `floor`,
    /// unwinding faults to handlers within that range. An unwind that
    /// would cross `floor` is handed back to the caller's opcode.
    fn run_until(&mut self, floor: usize) -> Result<(), Unwind> {
        while self.frames.len() > floor {
            match self.step() {
                Ok(()) => {}
                Err(mut unwind) => {
                    if let Unwind::Fail(error) = &mut unwind {
                        if error.location.is_none() {
                            error.annotate(self.location_at(self.op_ip));
                        }
                    }
                    self.unwind_to_handler(unwind, floor)?;
                }
            }
        }
        Ok(())
    }

    // ── the interpreter loop ────────────────────────────────────────────

    /// Execute one instruction on the top frame.
    fn step(&mut self) -> Result<(), Unwind> {
        let frame_index = self.frames.len() - 1;
        let ip = self.frames[frame_index].ip;
        let proto = Rc::clone(&self.frames[frame_index].closure.proto);
        if ip >= proto.code.len() {
            // Defensive: a proto that falls off the end behaves like
            // `Null; Return`.
            self.op_ip = ip;
            return self.do_return(Value::Null);
        }
        self.op_ip = ip;
        self.frames[frame_index].ip = ip + 1;
        let op = proto.code[ip].clone();
        self.execute(op, &proto)
    }

    /// Run the body of one opcode. `proto` is the executing function.
    fn execute(&mut self, op: Op, proto: &Rc<FunctionProto>) -> Result<(), Unwind> {
        match op {
            // ── literals ────────────────────────────────────────────────
            Op::Constant(index) => {
                let value = constant_value(&proto.constants[index as usize]);
                self.stack.push(value);
            }
            Op::Null => self.stack.push(Value::Null),
            Op::Undefined => self.stack.push(Value::Undefined),
            Op::True => self.stack.push(Value::Bool(true)),
            Op::False => self.stack.push(Value::Bool(false)),

            // ── stack ───────────────────────────────────────────────────
            Op::Pop => {
                self.stack.pop();
            }
            Op::PopN(count) => {
                let count = count as usize;
                let len = self.stack.len().saturating_sub(count);
                self.stack.truncate(len);
            }
            Op::CloseTo(base) => self.close_to(base),
            Op::Dup => {
                let value = self.stack.last().cloned().unwrap_or(Value::Undefined);
                self.stack.push(value);
            }

            // ── variables ───────────────────────────────────────────────
            Op::GetLocal(slot) => {
                let value = self.read_slot(slot)?;
                self.stack.push(value);
            }
            Op::GetLocalOr(slot, fallbacks) => {
                let value = self.read_slot_or(slot, &fallbacks)?;
                self.stack.push(value);
            }
            Op::SetLocal(slot) => self.write_slot(slot)?,
            Op::SetTemp(slot) => self.write_temp(slot)?,
            Op::GetUpvalue(slot) => {
                let value = self.read_upvalue(slot)?;
                self.stack.push(value);
            }
            Op::GetUpvalueOr(slot, fallbacks) => {
                let value = self.read_upvalue_or(slot, &fallbacks)?;
                self.stack.push(value);
            }
            Op::SetUpvalue(slot) => self.write_upvalue(slot)?,
            Op::GetGlobal(index) => {
                let name = &proto.names[index as usize];
                let value = self.read_global(name)?;
                self.stack.push(value);
            }
            Op::SetGlobal(index) => self.write_global(index)?,
            Op::DefineGlobal(index, is_const) => self.define_global(index, is_const)?,
            Op::InitLocal(slot) => self.init_local(slot)?,
            Op::CheckType(index, slot) => {
                let type_name = {
                    let frame = self.frames.last().expect("CheckType outside a frame");
                    match frame.closure.proto.constants.get(index as usize) {
                        Some(Constant::Str(name)) => name.clone(),
                        _ => {
                            return Err(
                                self.fail_raw(XError::runtime("CheckType has no type constant"))
                            );
                        }
                    }
                };
                let value = self.peek()?.clone();
                let name = self.slot_name(slot);
                self.validate_declared_value(&name, &type_name, &value)?;
            }
            Op::MergeOverload(index) => self.merge_overload(index)?,
            Op::MergeOverloadLocal(slot) => self.merge_overload_local(slot)?,
            Op::MergeMemberOverload(index) => self.merge_member_overload(index)?,
            Op::DefineMember(index) => self.define_member(index)?,
            Op::RebindGlobal(index) => {
                let name = proto.names[index as usize].clone();
                let value = self.pop()?;
                if let Value::Class(class) = &value {
                    self.type_aliases.insert(name.clone(), class.name.clone());
                }
                self.globals.insert(name, value);
            }

            // ── aggregates ──────────────────────────────────────────────
            Op::NewArray(count) => {
                let count = count as usize;
                let len = self.stack.len().saturating_sub(count);
                let items: Vec<Value> = self.stack.drain(len..).collect();
                self.stack.push(Value::array(items));
            }
            Op::NewObject(count) => {
                let count = count as usize;
                let mut map = ObjectMap::new();
                for _ in 0..count {
                    let value = self.pop()?;
                    let key = self.pop()?;
                    let key = ObjectKey::from_index(&key).ok_or_else(|| {
                        self.fail(XError::typed(
                            format!(
                                "Cannot access key {}: object keys must be strings",
                                stringify(&key)
                            ),
                            "IndexOutOfBoundsException",
                        ))
                    })?;
                    map.set(key, value);
                }
                self.stack.push(Value::object(map));
            }
            Op::ArrayElement => {
                let value = self.pop()?;
                let array = self.pop()?;
                match array {
                    Value::Array(items) => {
                        items.borrow_mut().push(value);
                        self.stack.push(Value::Array(items));
                    }
                    other => {
                        return Err(self.fail(type_error_for_array_element(&other)));
                    }
                }
            }
            Op::ArraySpreadElement => {
                let spread = self.pop()?;
                let array = self.pop()?;
                let items = match array {
                    Value::Array(items) => items,
                    other => return Err(self.fail(type_error_for_array_element(&other))),
                };
                let values = spread_values(&spread)?;
                items.borrow_mut().extend(values);
                self.stack.push(Value::Array(items));
            }
            Op::ObjectEntry => {
                let value = self.pop()?;
                let key = self.pop()?;
                let object = self.pop()?;
                match object {
                    Value::Object(map) => {
                        let key = ObjectKey::from_index(&key).ok_or_else(|| {
                            self.fail(XError::typed(
                                format!(
                                    "Cannot access key {}: object keys must be strings",
                                    stringify(&key)
                                ),
                                "IndexOutOfBoundsException",
                            ))
                        })?;
                        map.borrow_mut().set(key, value);
                        self.stack.push(Value::Object(map));
                    }
                    other => {
                        return Err(self.fail(XError::runtime(format!(
                            "Cannot assign member: {} values do not support object entries",
                            type_of(&other)
                        ))));
                    }
                }
            }
            Op::ObjectSpreadEntry => {
                let source = self.pop()?;
                let object = self.pop()?;
                match object {
                    Value::Object(map) => {
                        let entries: Vec<(ObjectKey, Value)> = match &source {
                            Value::Object(source_map) => source_map
                                .borrow()
                                .iter()
                                .map(|(k, v)| (k.clone(), v.clone()))
                                .collect(),
                            Value::Instance(instance) => instance
                                .fields
                                .borrow()
                                .iter()
                                .map(|(k, v)| (k.clone(), v.clone()))
                                .collect(),
                            other => {
                                return Err(self.fail(XError::runtime(format!(
                                    "Spread source must be an object, got {}",
                                    type_of(other)
                                ))));
                            }
                        };
                        map.borrow_mut().extend(entries);
                        self.stack.push(Value::Object(map));
                    }
                    other => {
                        return Err(self.fail(XError::runtime(format!(
                            "Cannot spread into {}",
                            type_of(&other)
                        ))));
                    }
                }
            }

            // ── members ─────────────────────────────────────────────────
            Op::GetProperty(index) => {
                let name = &proto.names[index as usize];
                let target = self.pop()?;
                let value = self.get_member(&target, name, None)?;
                self.stack.push(value);
            }
            Op::GetPropertyCtx(index, context) => {
                let name = &proto.names[index as usize];
                let target = self.pop()?;
                let access = self.context_class(context);
                let value = self.get_member(&target, name, access.as_ref())?;
                self.stack.push(value);
            }
            Op::SetProperty(index) => {
                let name = proto.names[index as usize].clone();
                let value = self.pop()?;
                let target = self.pop()?;
                self.set_member(&target, &name, value.clone(), None)?;
                self.stack.push(value);
            }
            Op::SetPropertyCtx(index, context) => {
                let name = proto.names[index as usize].clone();
                let value = self.pop()?;
                let target = self.pop()?;
                let access = self.context_class(context);
                self.set_member(&target, &name, value.clone(), access.as_ref())?;
                self.stack.push(value);
            }
            Op::GetIndex => {
                let index = self.pop()?;
                let target = self.pop()?;
                let value = self.read_index(&target, &index, false)?;
                self.stack.push(value);
            }
            Op::GetIndexOpt => {
                let index = self.pop()?;
                let target = self.pop()?;
                let value = self.read_index(&target, &index, true)?;
                self.stack.push(value);
            }
            Op::GetOptionalMember(index, context) => {
                let name = &proto.names[index as usize];
                let target = self.pop()?;
                let value = if target.is_nullish() {
                    Value::Undefined
                } else if let Value::CollectionClass(class) = &target {
                    // The reference models a collection class as a dict
                    // lookup inside an optional chain: only `create` (the
                    // constructor) resolves and any other name is
                    // `undefined`.
                    if name == "create" {
                        let kind = class.kind;
                        make_native(&format!("{}.new", kind.name()), move |_, args| {
                            x_collections::create(kind, &args)
                        })
                    } else {
                        Value::Undefined
                    }
                } else {
                    let access = self.context_class(context);
                    match self.get_member(&target, name, access.as_ref()) {
                        Ok(value) => value,
                        Err(error) if Self::optional_member_absent(&error) => Value::Undefined,
                        Err(error) => return Err(Unwind::Fail(error)),
                    }
                };
                self.stack.push(value);
            }
            Op::SetIndex => {
                let value = self.pop()?;
                let index = self.pop()?;
                let target = self.pop()?;
                self.write_index(&target, &index, value.clone())?;
                self.stack.push(value);
            }
            Op::DeleteIndex => {
                let index = self.pop()?;
                let target = self.pop()?;
                let removed = self.delete_index(&target, &index)?;
                self.stack.push(Value::Bool(removed));
            }
            Op::DeleteMember(index, context) => {
                let name = proto.names[index as usize].clone();
                let target = self.pop()?;
                let access = self.context_class(context);
                self.delete_member(&target, &name, access.as_ref())?;
                self.stack.push(Value::Bool(true));
            }
            Op::CloseResource(index, context) => {
                let name = proto.names[index as usize].clone();
                let resource = self.pop()?;
                let access = self.context_class(context);
                self.close_resource(&resource, &name, access.as_ref())?;
            }

            // ── arithmetic / comparison ─────────────────────────────────
            Op::Add => self.binary_op(add)?,
            Op::Sub => self.binary_op(sub)?,
            Op::Mul => self.binary_op(mul)?,
            Op::Div => self.binary_op(div)?,
            Op::Mod => self.binary_op(rem)?,
            Op::AddAssign => self.compound_op(add_compound)?,
            Op::SubAssign => self.compound_op(sub_compound)?,
            Op::MulAssign => self.compound_op(mul_compound)?,
            Op::DivAssign => self.compound_op(div_compound)?,
            Op::Update(delta) => {
                let old = self.pop()?;
                let updated = update_value(&old, delta).map_err(|error| self.fail(error))?;
                self.stack.push(updated);
            }
            Op::Eq => {
                let right = self.pop()?;
                let left = self.pop()?;
                self.stack.push(Value::Bool(loose_equal(&left, &right)));
            }
            Op::Ne => {
                let right = self.pop()?;
                let left = self.pop()?;
                self.stack.push(Value::Bool(!loose_equal(&left, &right)));
            }
            Op::StrictEq => {
                let right = self.pop()?;
                let left = self.pop()?;
                self.stack.push(Value::Bool(strict_equal(&left, &right)));
            }
            Op::StrictNe => {
                let right = self.pop()?;
                let left = self.pop()?;
                self.stack.push(Value::Bool(!strict_equal(&left, &right)));
            }
            Op::Lt => self.compare_op("<")?,
            Op::Le => self.compare_op("<=")?,
            Op::Gt => self.compare_op(">")?,
            Op::Ge => self.compare_op(">=")?,
            Op::InOp => {
                let right = self.pop()?;
                let left = self.pop()?;
                let result = contains(&left, &right).map_err(|error| self.fail(error))?;
                self.stack.push(Value::Bool(result));
            }
            Op::Neg => {
                let value = self.pop()?;
                let result = negate(&value).map_err(|error| self.fail(error))?;
                self.stack.push(result);
            }
            Op::Pos => {
                let value = self.pop()?;
                let result = plus(&value).map_err(|error| self.fail(error))?;
                self.stack.push(result);
            }
            Op::Not => {
                let value = self.pop()?;
                let result = crate::runtime::logical_not(&value);
                self.stack.push(result);
            }
            Op::Truthy => {
                let value = self.pop()?;
                self.stack.push(Value::Bool(is_truthy(&value)));
            }

            // ── control flow ────────────────────────────────────────────
            Op::Jump(target) => self.jump(target),
            Op::JumpIfFalse(target) => {
                let value = self.pop()?;
                if !is_truthy(&value) {
                    self.jump(target);
                }
            }
            Op::JumpIfTrue(target) => {
                let value = self.pop()?;
                if is_truthy(&value) {
                    self.jump(target);
                }
            }
            Op::JumpIfNotNullish(target) => {
                let value = self.pop()?;
                if !value.is_nullish() {
                    self.jump(target);
                }
            }
            Op::JumpIfNullish(target) => {
                let value = self.pop()?;
                if value.is_nullish() {
                    self.jump(target);
                }
            }
            Op::JumpIfArgPresent(param, target) => {
                let argc = self.frames.last().map_or(0, |frame| frame.argc);
                if (param as usize) < argc {
                    self.jump(target);
                }
            }
            Op::SwitchEq => {
                let right = self.pop()?;
                let left = self.pop()?;
                self.stack.push(Value::Bool(values_equal(&left, &right)));
            }

            // ── functions ───────────────────────────────────────────────
            Op::Closure(index) => {
                let child = Rc::clone(&proto.protos[index as usize]);
                let closure = self.make_closure(child);
                self.stack.push(Value::Function(closure));
            }
            Op::Call(argc) => {
                let argc = argc as usize;
                let mut args = Vec::with_capacity(argc);
                for _ in 0..argc {
                    args.push(self.pop()?);
                }
                args.reverse();
                let callee = self.pop()?;
                self.call_value(callee, args)?;
            }
            Op::CallSpread => {
                let spread = self.pop()?;
                let args = spread_values(&spread)?;
                let callee = self.pop()?;
                self.call_value(callee, args)?;
            }
            Op::AssertFunction(index) => {
                let name = &proto.names[index as usize];
                let value = self.pop()?;
                if !matches!(
                    value,
                    Value::Function(_) | Value::Overloaded(_) | Value::Native(_)
                ) {
                    return Err(self.fail(XError::runtime(format!(
                        "Decorator for '{name}' must return a function"
                    ))));
                }
                self.stack.push(value);
            }
            Op::AssertClass(index) => {
                let name = &proto.names[index as usize];
                let value = self.pop()?;
                if !matches!(value, Value::Class(_)) {
                    return Err(self.fail(XError::runtime(format!(
                        "Decorator for class '{name}' must return a class"
                    ))));
                }
                self.stack.push(value);
            }
            Op::Return => {
                let value = self.pop().unwrap_or(Value::Null);
                return self.do_return(value);
            }
            Op::Await => {
                let value = self.pop()?;
                self.stack.push(await_value(&value));
            }

            // ── classes ─────────────────────────────────────────────────
            Op::Class(index) => self.build_class(index)?,
            Op::Construct(argc, name_index) => {
                let argc = argc as usize;
                let mut args = Vec::with_capacity(argc);
                for _ in 0..argc {
                    args.push(self.pop()?);
                }
                args.reverse();
                let callee = self.pop()?;
                let raw_name = proto.names[name_index as usize].clone();
                self.construct_value(callee, args, &raw_name)?;
            }
            Op::ConstructSpread(name_index) => {
                let spread = self.pop()?;
                let args = spread_values(&spread)?;
                let callee = self.pop()?;
                let raw_name = proto.names[name_index as usize].clone();
                self.construct_value(callee, args, &raw_name)?;
            }

            // ── enums / namespaces ──────────────────────────────────────
            Op::NewEnum(name_index, members) => {
                let name = proto.names[name_index as usize].clone();
                let mut values = Vec::with_capacity(members.len());
                for (member_name_index, slot) in members {
                    let member_name = proto.names[member_name_index as usize].clone();
                    let value = self.read_slot(slot)?;
                    values.push((Rc::from(member_name.into_boxed_str()), value));
                }
                self.stack.push(Value::Enum(Rc::new(EnumDef {
                    name,
                    members: values,
                })));
            }
            Op::NewNamespace(label_index) => {
                let label = proto.names[label_index as usize].clone();
                self.stack
                    .push(Value::Namespace(Rc::new(NamespaceValue::labeled(label))));
            }
            Op::NamespacePart(part_index, decl_index) => {
                let part = proto.names[part_index as usize].clone();
                let decl = proto.names[decl_index as usize].clone();
                self.namespace_part(&part, &decl)?;
            }

            // ── iteration ───────────────────────────────────────────────
            Op::MakeIterator(mode) => {
                let value = self.pop()?;
                let iterator = make_iterator(value, mode).map_err(|error| self.fail(error))?;
                self.stack
                    .push(Value::Iterator(Rc::new(RefCell::new(iterator))));
            }
            Op::IteratorHasNext => {
                let value = self.pop()?;
                let has_next = match &value {
                    Value::Iterator(iterator) => iterator_has_next(iterator),
                    other => {
                        return Err(self.fail(XError::runtime(format!(
                            "Value in for loop is not iterable: {}",
                            type_of(other)
                        ))));
                    }
                };
                self.stack.push(Value::Bool(has_next));
            }
            Op::IteratorNext => {
                let value = self.pop()?;
                let next = match &value {
                    Value::Iterator(iterator) => iterator_next(iterator)
                        .ok_or_else(|| self.fail(XError::runtime("iterator exhausted")))?,
                    other => {
                        return Err(self.fail(XError::runtime(format!(
                            "Value in for loop is not iterable: {}",
                            type_of(other)
                        ))));
                    }
                };
                self.stack.push(next);
            }

            // ── program entry ───────────────────────────────────────────
            Op::AutoMain => self.auto_main()?,

            // ── exceptions ──────────────────────────────────────────────
            Op::Throw => {
                let value = self.pop()?;
                let location = self.location_at(self.op_ip);
                let value = stamp_throw_stack(value, &location);
                return Err(Unwind::Throw { value, location });
            }

            // ── patterns ────────────────────────────────────────────────
            Op::MatchPattern(pattern_index, value_slot) => {
                let value = self.read_slot(value_slot)?;
                let pattern = &proto.patterns[pattern_index as usize];
                let matched = self.match_pattern(pattern, &value)?;
                self.stack.push(Value::Bool(matched));
            }
            Op::Destructure(pattern_index, value_slot) => {
                let value = self.read_slot(value_slot)?;
                let pattern = proto.patterns[pattern_index as usize].clone();
                self.destructure(&pattern, &value)?;
            }
            Op::SafeIndex => {
                let index = self.pop()?;
                let target = self.pop()?;
                let value = match self.read_index(&target, &index, true) {
                    Ok(value) => value,
                    Err(_) if self.index_absent(&target, &index) => Value::Null,
                    Err(error) => return Err(Unwind::Fail(error)),
                };
                self.stack.push(value);
            }
            Op::ThrowError(name_index, message_index) => {
                // `emit_throw_error` interns the class and message in the
                // constant pool (the disassembler reads them from there).
                let name = constant_text(&proto.constants, name_index);
                let message = constant_text(&proto.constants, message_index);
                let mut error = XError::typed(message, name);
                error.annotate(self.location_at(self.op_ip));
                return Err(Unwind::Fail(error));
            }
            Op::RethrowPending => {
                let pending = self
                    .frames
                    .last_mut()
                    .expect("RethrowPending outside a frame")
                    .pending
                    .take()
                    .expect("RethrowPending without a parked exception");
                return Err(pending);
            }
        }
        Ok(())
    }

    // ── slots, upvalues, globals ────────────────────────────────────────

    fn slot_name(&self, slot: u16) -> String {
        let frame = self.frames.last().expect("slot_name outside a frame");
        frame
            .closure
            .proto
            .slot_names
            .get(slot as usize)
            .filter(|name| !name.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("<slot {slot}>"))
    }

    fn read_slot(&self, slot: u16) -> Result<Value, Unwind> {
        let frame = self.frames.last().expect("read_slot outside a frame");
        let cell = frame
            .slots
            .get(slot as usize)
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid slot {slot}"))))?;
        let value = cell.borrow().clone();
        if matches!(value, Value::Unbound) {
            let name = self.slot_name(slot);
            return Err(self.fail_raw(XError::runtime(format!("Name '{name}' is not defined"))));
        }
        Ok(value)
    }

    fn read_slot_or(&self, slot: u16, fallbacks: &[Fallback]) -> Result<Value, Unwind> {
        let frame = self.frames.last().expect("read_slot_or outside a frame");
        if let Some(cell) = frame.slots.get(slot as usize) {
            let value = cell.borrow().clone();
            if !matches!(value, Value::Unbound) {
                return Ok(value);
            }
        }
        self.walk_fallbacks(fallbacks)
    }

    fn walk_fallbacks(&self, fallbacks: &[Fallback]) -> Result<Value, Unwind> {
        for step in fallbacks {
            match step {
                Fallback::Local(slot) => {
                    let frame = self.frames.last().expect("fallback outside a frame");
                    if let Some(cell) = frame.slots.get(*slot as usize) {
                        let value = cell.borrow().clone();
                        if !matches!(value, Value::Unbound) {
                            return Ok(value);
                        }
                    }
                }
                Fallback::Upvalue(slot) => {
                    let frame = self.frames.last().expect("fallback outside a frame");
                    if let Some(cell) = frame.closure.upvalues.get(*slot as usize) {
                        let value = cell.borrow().clone();
                        if !matches!(value, Value::Unbound) {
                            return Ok(value);
                        }
                    }
                }
                Fallback::Global(index) => {
                    let frame = self.frames.last().expect("fallback outside a frame");
                    let name = &frame.closure.proto.names[*index as usize];
                    if let Some(value) = self.lookup_global(name) {
                        return Ok(value);
                    }
                    return Err(
                        self.fail_raw(XError::runtime(format!("Name '{name}' is not defined")))
                    );
                }
            }
        }
        let name = self.slot_name(slot_from_first(fallbacks));
        Err(self.fail_raw(XError::runtime(format!("Name '{name}' is not defined"))))
    }

    fn write_slot(&mut self, slot: u16) -> Result<(), Unwind> {
        // Writes leave the value on the stack: assignment is an
        // expression, and the compiler pairs every parking `SetLocal`
        // with an explicit `Pop`.
        let value = self.peek()?;
        let named = {
            let frame = self.frames.last().expect("write_slot outside a frame");
            frame
                .closure
                .proto
                .slot_names
                .get(slot as usize)
                .is_some_and(|name| !name.is_empty())
        };
        let frame = self.frames.last_mut().expect("write_slot outside a frame");
        let is_const = frame.closure.proto.slot_is_const(slot);
        let cell = frame
            .slots
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid slot {slot}"))))?;
        if named && matches!(*cell.borrow(), Value::Unbound) {
            let name = self.slot_name(slot);
            return Err(self.fail_raw(XError::runtime(format!("Name '{name}' is not defined"))));
        }
        if is_const {
            let name = self.slot_name(slot);
            return Err(self.fail_raw(XError::runtime(format!(
                "Cannot reassign constant '{name}'"
            ))));
        }
        *cell.borrow_mut() = value;
        Ok(())
    }

    /// Validate a value against a declaration's annotation.
    fn validate_declared_value(
        &mut self,
        name: &str,
        type_name: &str,
        value: &Value,
    ) -> Result<(), Unwind> {
        if !self.runtime_type_checks {
            return Ok(());
        }
        let generics = {
            let frame = self
                .frames
                .last()
                .expect("validate_declared_value outside a frame");
            frame.closure.proto.generic_parameters.clone()
        };
        match check_runtime_type(value, type_name, &generics, &self.type_aliases) {
            Ok(element) => {
                if let (Value::Array(items), Some(element)) = (value, element) {
                    self.typed_arrays
                        .insert(Rc::as_ptr(items) as usize, element);
                }
                Ok(())
            }
            Err(TypeCheckFailure::ArrayItem(actual)) => Err(self.fail(XError::typed(
                format!(
                    "Cannot assign 'array' to '{name}' of type '{type_name}'; expected '{element}' for array item, got '{actual}'",
                    element = type_name.strip_suffix("[]").unwrap_or(type_name)
                ),
                "TypeException",
            ))),
            Err(TypeCheckFailure::Value(actual)) => Err(self.fail(XError::runtime(format!(
                "Expected '{type_name}' for variable '{name}', got '{actual}'"
            )))),
        }
    }

    /// Validate a module-scope declaration against its annotation.
    fn validate_global_value(&mut self, name: &str, value: &Value) -> Result<(), Unwind> {
        if !self.runtime_type_checks {
            return Ok(());
        }
        let (type_name, generics) = {
            let frame = self
                .frames
                .last()
                .expect("validate_global_value outside a frame");
            (
                frame.closure.proto.global_types.get(name).cloned(),
                frame.closure.proto.generic_parameters.clone(),
            )
        };
        let Some(type_name) = type_name else {
            return Ok(());
        };
        match check_runtime_type(value, &type_name, &generics, &self.type_aliases) {
            Ok(element) => {
                if let (Value::Array(items), Some(element)) = (value, element) {
                    self.typed_arrays
                        .insert(Rc::as_ptr(items) as usize, element);
                }
                Ok(())
            }
            Err(TypeCheckFailure::ArrayItem(actual)) => Err(self.fail(XError::typed(
                format!(
                    "Cannot assign 'array' to '{name}' of type '{type_name}'; expected '{element}' for array item, got '{actual}'",
                    element = type_name.strip_suffix("[]").unwrap_or(&type_name)
                ),
                "TypeException",
            ))),
            Err(TypeCheckFailure::Value(actual)) => Err(self.fail(XError::runtime(format!(
                "Expected '{type_name}' for variable '{name}', got '{actual}'"
            )))),
        }
    }

    /// Validate call arguments against parameter annotations.
    fn validate_arguments(&mut self, proto: &FunctionProto, args: &[Value]) -> Result<(), Unwind> {
        if !self.runtime_type_checks {
            return Ok(());
        }
        for (index, type_name) in proto.param_types.iter().enumerate() {
            let Some(type_name) = type_name else {
                continue;
            };
            if proto.rest_param == Some(index as u16) {
                for value in args.iter().skip(index) {
                    self.validate_argument(proto, index, type_name, value)?;
                }
                break;
            }
            if let Some(value) = args.get(index) {
                self.validate_argument(proto, index, type_name, value)?;
            }
        }
        Ok(())
    }

    fn validate_argument(
        &mut self,
        proto: &FunctionProto,
        index: usize,
        type_name: &str,
        value: &Value,
    ) -> Result<(), Unwind> {
        match check_runtime_type(
            value,
            type_name,
            &proto.generic_parameters,
            &self.type_aliases,
        ) {
            Ok(element) => {
                if let (Value::Array(items), Some(element)) = (value, element) {
                    self.typed_arrays
                        .insert(Rc::as_ptr(items) as usize, element);
                }
                Ok(())
            }
            Err(TypeCheckFailure::ArrayItem(actual)) => {
                let element = type_name.strip_suffix("[]").unwrap_or(type_name);
                Err(self.fail(XError::typed(
                    format!("Expected '{element}' for array item, got '{actual}'"),
                    "TypeException",
                )))
            }
            Err(TypeCheckFailure::Value(actual)) => Err(self.fail(XError::typed(
                format!(
                    "Argument {} of '{}' has type '{actual}', expected '{type_name}'",
                    index + 1,
                    proto.name
                ),
                "TypeException",
            ))),
        }
    }

    fn typed_array_element(&self, items: &Rc<RefCell<Vec<Value>>>) -> Option<String> {
        self.typed_arrays
            .get(&(Rc::as_ptr(items) as usize))
            .cloned()
    }

    /// Store into a compiler temporary: same stack behaviour as
    /// [`Vm::write_slot`] but without the use-before-init guard — a
    /// later `let` may legitimately reuse (and rename) the slot after
    /// the temp has already parked a value in it.
    fn write_temp(&mut self, slot: u16) -> Result<(), Unwind> {
        let value = self.peek()?;
        let frame = self.frames.last_mut().expect("write_temp outside a frame");
        let cell = frame
            .slots
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid slot {slot}"))))?;
        *cell.borrow_mut() = value;
        Ok(())
    }

    fn read_upvalue(&self, slot: u16) -> Result<Value, Unwind> {
        let frame = self.frames.last().expect("read_upvalue outside a frame");
        let cell = frame
            .closure
            .upvalues
            .get(slot as usize)
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid upvalue {slot}"))))?;
        let value = cell.borrow().clone();
        if matches!(value, Value::Unbound) {
            let name = frame
                .closure
                .proto
                .slot_names
                .get(slot as usize)
                .cloned()
                .unwrap_or_else(|| format!("<upvalue {slot}>"));
            return Err(self.fail_raw(XError::runtime(format!("Name '{name}' is not defined"))));
        }
        Ok(value)
    }

    fn read_upvalue_or(&self, slot: u16, fallbacks: &[Fallback]) -> Result<Value, Unwind> {
        let frame = self.frames.last().expect("read_upvalue_or outside a frame");
        if let Some(cell) = frame.closure.upvalues.get(slot as usize) {
            let value = cell.borrow().clone();
            if !matches!(value, Value::Unbound) {
                return Ok(value);
            }
        }
        self.walk_fallbacks(fallbacks)
    }

    fn write_upvalue(&mut self, slot: u16) -> Result<(), Unwind> {
        // Like `write_slot`: the value stays on the stack.
        let value = self.peek()?;
        let frame = self.frames.last().expect("write_upvalue outside a frame");
        let is_const = frame
            .closure
            .proto
            .upvalues
            .get(slot as usize)
            .is_some_and(crate::bytecode::UpvalueDesc::is_const);
        let name = frame
            .closure
            .proto
            .upvalues
            .get(slot as usize)
            .map(crate::bytecode::UpvalueDesc::name)
            .map_or_else(|| format!("<upvalue {slot}>"), str::to_string);
        let cell = frame
            .closure
            .upvalues
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid upvalue {slot}"))))?;
        if is_const {
            return Err(self.fail_raw(XError::runtime(format!(
                "Cannot reassign constant '{name}'"
            ))));
        }
        *cell.borrow_mut() = value;
        Ok(())
    }

    fn lookup_global(&self, name: &str) -> Option<Value> {
        if let Some(value) = self.globals.get(name) {
            return Some(value.clone());
        }
        self.builtins.get(name).cloned()
    }

    fn read_global(&self, name: &str) -> Result<Value, Unwind> {
        self.lookup_global(name)
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("Name '{name}' is not defined"))))
    }

    fn write_global(&mut self, index: u32) -> Result<(), Unwind> {
        let name = {
            let frame = self.frames.last().expect("write_global outside a frame");
            frame.closure.proto.names[index as usize].clone()
        };
        // Like `write_slot`: the value stays on the stack.
        let value = self.peek()?;
        if let Some(slot) = self.globals.get_key_value(&name) {
            let key = slot.0.clone();
            if self.const_globals.contains(&key) {
                return Err(self.fail_raw(XError::runtime(format!(
                    "Cannot reassign constant '{name}'"
                ))));
            }
            self.globals.insert(key, value);
            return Ok(());
        }
        if let Some(slot) = self.builtins.get_mut(&name) {
            *slot = value;
            return Ok(());
        }
        Err(self.fail_raw(XError::runtime(format!(
            "Cannot assign to undefined name '{name}'"
        ))))
    }

    fn define_global(&mut self, index: u32, is_const: bool) -> Result<(), Unwind> {
        let name = {
            let frame = self.frames.last().expect("define_global outside a frame");
            frame.closure.proto.names[index as usize].clone()
        };
        let value = self.pop()?;
        self.validate_global_value(&name, &value)?;
        if self.globals.contains_key(&name) {
            return Err(self.fail_raw(XError::runtime(format!(
                "'{name}' is already declared in this scope"
            ))));
        }
        if is_const {
            self.const_globals.insert(name.clone());
        }
        if let Value::Class(class) = &value {
            self.type_aliases.insert(name.clone(), class.name.clone());
        }
        self.globals.insert(name, value);
        Ok(())
    }

    fn init_local(&mut self, slot: u16) -> Result<(), Unwind> {
        let value = self.pop()?;
        let index = slot as usize;
        // Decide "already declared" from the declaration flag, not the
        // cell: a recycled temp slot can hold residue from an earlier
        // statement, and the declaration must overwrite it.
        let already_declared = {
            let frame = self.frames.last().expect("init_local outside a frame");
            match frame.declared.get(index) {
                Some(declared) => *declared,
                None => {
                    return Err(self.fail_raw(XError::runtime(format!("invalid slot {slot}"))));
                }
            }
        };
        if already_declared {
            let name = self.slot_name(slot);
            return Err(self.fail_raw(XError::runtime(format!(
                "'{name}' is already declared in this scope"
            ))));
        }
        let frame = self.frames.last_mut().expect("init_local outside a frame");
        frame.declared[index] = true;
        *frame.slots[index].borrow_mut() = value;
        frame.slot_top = frame.slot_top.max(slot + 1);
        Ok(())
    }

    fn close_to(&mut self, base: u16) {
        let frame = self.frames.last_mut().expect("close_to outside a frame");
        let top = frame.slot_top;
        for slot in base..top {
            if let Some(cell) = frame.slots.get(slot as usize) {
                *cell.borrow_mut() = Value::Unbound;
            }
            if let Some(declared) = frame.declared.get_mut(slot as usize) {
                *declared = false;
            }
        }
        frame.slot_top = base;
    }

    fn merge_overload(&mut self, index: u32) -> Result<(), Unwind> {
        let name = {
            let frame = self.frames.last().expect("merge_overload outside a frame");
            frame.closure.proto.names[index as usize].clone()
        };
        let function = self.pop()?;
        match self.globals.get(&name).cloned() {
            None => {
                let group = OverloadGroup::single(name.clone(), function);
                self.globals.insert(name, Value::Overloaded(Rc::new(group)));
            }
            Some(Value::Overloaded(group)) => group.push(function),
            Some(_) => {
                return Err(self.fail_raw(XError::runtime(format!("'{name}' is already declared"))));
            }
        }
        Ok(())
    }

    fn merge_overload_local(&mut self, slot: u16) -> Result<(), Unwind> {
        let function = self.pop()?;
        let frame = self
            .frames
            .last()
            .expect("merge_overload_local outside a frame");
        let name = frame
            .closure
            .proto
            .slot_names
            .get(slot as usize)
            .cloned()
            .unwrap_or_default();
        let cell = frame
            .slots
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid slot {slot}"))))?;
        let existing = cell.borrow().clone();
        match existing {
            Value::Unbound => {
                let group = OverloadGroup::single(name.clone(), function);
                *cell.borrow_mut() = Value::Overloaded(Rc::new(group));
            }
            Value::Overloaded(group) => group.push(function),
            _ => {
                return Err(self.fail_raw(XError::runtime(format!("'{name}' is already declared"))));
            }
        }
        Ok(())
    }

    fn merge_member_overload(&mut self, index: u32) -> Result<(), Unwind> {
        let name = {
            let frame = self
                .frames
                .last()
                .expect("merge_member_overload outside a frame");
            frame.closure.proto.names[index as usize].clone()
        };
        let function = self.pop()?;
        let namespace = self.pop()?;
        let Value::Namespace(namespace) = namespace else {
            return Err(self.fail_raw(XError::runtime(format!("'{name}' is already declared"))));
        };
        let existing = namespace
            .entries
            .borrow()
            .get(&ObjectKey::Str(Rc::from(name.as_str())))
            .cloned();
        match existing {
            None => {
                let group = OverloadGroup::single(name.clone(), function);
                namespace.entries.borrow_mut().set(
                    ObjectKey::Str(Rc::from(name.into_boxed_str())),
                    Value::Overloaded(Rc::new(group)),
                );
            }
            Some(Value::Overloaded(group)) => group.push(function),
            Some(_) => {
                return Err(self.fail_raw(XError::runtime(format!("'{name}' is already declared"))));
            }
        }
        self.stack.push(Value::Namespace(namespace));
        Ok(())
    }

    fn define_member(&mut self, index: u32) -> Result<(), Unwind> {
        let name = {
            let frame = self.frames.last().expect("define_member outside a frame");
            frame.closure.proto.names[index as usize].clone()
        };
        let value = self.pop()?;
        let namespace = self.pop()?;
        let Value::Namespace(namespace) = namespace else {
            return Err(self.fail_raw(XError::runtime(format!("Cannot assign member '{name}'"))));
        };
        let key = ObjectKey::Str(Rc::from(name.as_str()));
        if namespace.entries.borrow().contains(&key) {
            return Err(self.fail_raw(XError::runtime(format!(
                "'{name}' is already declared in this scope"
            ))));
        }
        namespace.entries.borrow_mut().set(key, value);
        self.stack.push(Value::Namespace(namespace));
        Ok(())
    }

    // ── calls ───────────────────────────────────────────────────────────

    fn call_value(&mut self, callee: Value, args: Vec<Value>) -> Result<(), Unwind> {
        match callee {
            Value::Function(closure) => self.call_closure(closure, args, HiddenFill::default()),
            Value::Overloaded(group) => {
                let selected = {
                    let functions = group.functions();
                    select_overload(&group.name, &functions, &args)
                        .map_err(|error| self.fail_raw(error))?
                };
                self.call_value(selected, args)
            }
            Value::Native(native) => {
                if let Some(binding) = native.array_method.clone() {
                    let result = self.array_method_call(binding, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some(binding) = native.collection_method.clone() {
                    let result = self.collection_method_call(binding, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some((handle, method)) = native.thread_method.clone() {
                    let result = self.thread_method_call(&handle, method, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if native.thread_start {
                    let result = self.start_thread(args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some((handle, method)) = native.lock_method.clone() {
                    let result = self.lock_method_call(&handle, method, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                let result =
                    (native.func)(self.host, args).map_err(|error| self.fail_raw(error))?;
                self.stack.push(result);
                Ok(())
            }
            Value::Class(class) => self.construct(class, args),
            Value::Super(super_value) => self.call_super(super_value, args),
            // The reference's message is fixed and never names the callee.
            _ => Err(self.fail(XError::runtime("Value is not callable"))),
        }
    }

    fn call_closure(
        &mut self,
        closure: Rc<Closure>,
        args: Vec<Value>,
        hidden: HiddenFill,
    ) -> Result<(), Unwind> {
        if closure.trace.get() {
            self.host
                .write_line(&format!("Calling {}", closure.proto.name));
        }
        self.push_frame(closure, args, hidden)?;
        Ok(())
    }

    /// Push an activation for `closure`, filling parameters, the rest
    /// parameter, and hidden slots.
    fn push_frame(
        &mut self,
        closure: Rc<Closure>,
        args: Vec<Value>,
        hidden: HiddenFill,
    ) -> Result<(), Unwind> {
        let proto = Rc::clone(&closure.proto);
        self.validate_arguments(&proto, &args)?;
        let argc = args.len();
        let required = proto.required_arity as usize;
        let has_rest = proto.rest_param.is_some();
        if argc < required || (!has_rest && argc > proto.arity as usize) {
            let expected = format!("{required}{}", if has_rest { " or more" } else { "" });
            let name = proto.name.clone();
            return Err(self.fail(XError::runtime(format!(
                "'{name}' expects {expected} argument(s), got {argc}"
            ))));
        }
        if self.frames.len() >= FRAME_LIMIT {
            return Err(self.fail(XError::runtime(
                "Maximum recursion depth exceeded; the program nests too deeply",
            )));
        }

        let max_slots = proto.max_slots as usize;
        let mut slots = Vec::with_capacity(max_slots);
        for _ in 0..max_slots {
            slots.push(Rc::new(RefCell::new(Value::Unbound)));
        }
        let declared = vec![false; max_slots];
        // Parameters: present arguments bind; the rest parameter always
        // binds (possibly empty); absent parameters stay unbound for the
        // default-argument prologue.
        for index in 0..proto.arity as usize {
            if Some(index as u16) == proto.rest_param {
                let start = index.min(argc);
                slots[index] = Rc::new(RefCell::new(Value::array(args[start..].to_vec())));
            } else if index < argc {
                slots[index] = Rc::new(RefCell::new(args[index].clone()));
            }
        }
        // Hidden slots.
        if let Some(slot) = proto.context_slot {
            let context = hidden.context.clone().or_else(|| {
                closure
                    .parent_class
                    .as_ref()
                    .map(|class| Value::Class(Rc::clone(class)))
            });
            if let Some(context) = context {
                slots[slot as usize] = Rc::new(RefCell::new(context));
            }
        }
        if let Some(slot) = proto.this_slot {
            let this = hidden.this.clone().or_else(|| closure.bound_this.clone());
            if let Some(this) = this {
                slots[slot as usize] = Rc::new(RefCell::new(this));
            }
        }
        if let Some(slot) = proto.super_slot {
            let super_value = hidden.super_.clone().or_else(|| {
                let this = hidden.this.as_ref().or(closure.bound_this.as_ref())?;
                let owner = closure.parent_class.as_ref()?;
                let parent = Rc::clone(owner.parent.as_ref()?);
                Some(Value::Super(Rc::new(SuperValue {
                    instance: this.clone(),
                    parent_class: parent,
                })))
            });
            if let Some(super_value) = super_value {
                slots[slot as usize] = Rc::new(RefCell::new(super_value));
            }
        }

        // Track constructor frames for the final-field assignment window.
        if is_constructor_closure(&closure) {
            if let Some(owner) = &closure.parent_class {
                self.constructor_stack.push(Rc::clone(owner));
            }
        }

        let expr_base = self.stack.len();
        self.frames.push(Frame {
            closure,
            ip: 0,
            slots,
            declared,
            slot_top: 0,
            expr_base,
            pending: None,
            argc,
            result_override: None,
        });
        Ok(())
    }

    /// Pop the current frame and hand `value` to the caller (or finish
    /// the program when it was the root frame).
    fn do_return(&mut self, value: Value) -> Result<(), Unwind> {
        let frame = self.frames.pop().expect("do_return outside a frame");
        let is_constructor = is_constructor_closure(&frame.closure);
        if is_constructor {
            self.constructor_stack.pop();
        }
        let mut value = frame.result_override.unwrap_or(value);
        if frame.closure.proto.is_async && !is_constructor && !matches!(value, Value::Promise(_)) {
            value = Value::Promise(Rc::new(RefCell::new(PromiseState::pending(value))));
        }
        self.stack.truncate(frame.expr_base);
        self.stack.push(value);
        Ok(())
    }

    /// Call `closure` to completion and return its result (used where an
    /// opcode needs the value immediately: method wrappers, field
    /// initializers, `AutoMain`).
    fn call_and_wait(
        &mut self,
        closure: Rc<Closure>,
        args: Vec<Value>,
        hidden: HiddenFill,
    ) -> Result<Value, Unwind> {
        let depth = self.frames.len();
        self.push_frame(closure, args, hidden)?;
        self.run_until(depth)?;
        Ok(self.stack.pop().unwrap_or(Value::Null))
    }

    fn lock_method_call(
        &mut self,
        handle: &LockHandle,
        method: LockMethod,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        match method {
            LockMethod::Lock => {
                if !args.is_empty() {
                    return Err(self.fail_raw(XError::runtime("Lock.lock takes no arguments")));
                }
                *handle.holders.borrow_mut() += 1;
                Ok(Value::Null)
            }
            LockMethod::TryLock => {
                if args.len() > 1 {
                    return Err(self.fail_raw(XError::runtime(
                        "Lock.tryLock expects no arguments or one timeout in milliseconds",
                    )));
                }
                if let Some(timeout) = args.first() {
                    let numeric = timeout.as_numeric().ok_or_else(|| {
                        self.fail_raw(XError::runtime(
                            "Lock.tryLock duration must be a number of milliseconds",
                        ))
                    })?;
                    let value = numeric.to_f64();
                    if !value.is_finite() {
                        return Err(self.fail_raw(XError::runtime(
                            "Lock.tryLock duration must be a finite number of milliseconds",
                        )));
                    }
                    if value < 0.0 {
                        return Err(self.fail_raw(XError::runtime(
                            "Lock.tryLock duration cannot be negative",
                        )));
                    }
                }
                *handle.holders.borrow_mut() += 1;
                Ok(Value::Bool(true))
            }
            LockMethod::Unlock => {
                if !args.is_empty() {
                    return Err(self.fail_raw(XError::runtime("Lock.unlock takes no arguments")));
                }
                let mut holders = handle.holders.borrow_mut();
                if *holders == 0 {
                    return Err(self.fail_raw(XError::runtime(
                        "Lock.unlock called on a lock this thread does not hold — \
                         each lock()/tryLock() success must be matched by exactly \
                         one unlock() by the same thread",
                    )));
                }
                *holders -= 1;
                Ok(Value::Null)
            }
            LockMethod::IsLocked => {
                if !args.is_empty() {
                    return Err(self.fail_raw(XError::runtime("Lock.isLocked takes no arguments")));
                }
                Ok(Value::Bool(*handle.holders.borrow() > 0))
            }
        }
    }

    /// `Thread.start(fn, args?)`. Worker bodies run eagerly (the VM is
    /// single-threaded); the handle keeps the value or failure so `join()`
    /// has the reference's observable behaviour.
    fn start_thread(&mut self, args: Vec<Value>) -> Result<Value, Unwind> {
        let (function, thread_args) = match args.as_slice() {
            [function] => (function.clone(), Vec::new()),
            [function, Value::Array(items)] => (function.clone(), items.borrow().clone()),
            [_, _] => {
                return Err(
                    self.fail_raw(XError::runtime("Thread.start arguments must be an array"))
                );
            }
            _ => {
                return Err(self.fail_raw(XError::runtime(
                    "Thread.start expects a function and optional argument array",
                )));
            }
        };
        if !matches!(function, Value::Function(_) | Value::Overloaded(_)) {
            return Err(self.fail_raw(XError::runtime("Thread.start expects an X function")));
        }
        let outcome = match self.call_callback(function, thread_args, "Thread.start") {
            Ok(value) => ThreadOutcome::Value(value),
            Err(Unwind::Fail(error)) => ThreadOutcome::Failed(error),
            Err(Unwind::Throw { value, location }) => ThreadOutcome::Thrown(value, location),
        };
        Ok(Value::ThreadHandle(Rc::new(ThreadHandle { outcome })))
    }

    fn thread_method_call(
        &mut self,
        handle: &ThreadHandle,
        method: ThreadMethod,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        match method {
            ThreadMethod::IsAlive => {
                if !args.is_empty() {
                    return Err(
                        self.fail_raw(XError::runtime("ThreadHandle.isAlive expects no arguments"))
                    );
                }
                Ok(Value::Bool(false))
            }
            ThreadMethod::Join => {
                if args.len() > 1 {
                    return Err(self.fail_raw(XError::runtime(
                        "ThreadHandle.join accepts at most one timeout",
                    )));
                }
                if let Some(timeout) = args.first() {
                    let numeric = timeout.as_numeric().ok_or_else(|| {
                        self.fail_raw(XError::runtime(
                            "ThreadHandle.join timeout must be a number of seconds",
                        ))
                    })?;
                    if !numeric.to_f64().is_finite() || numeric.to_f64() < 0.0 {
                        return Err(self.fail_raw(XError::runtime(
                            "ThreadHandle.join timeout cannot be negative",
                        )));
                    }
                }
                match &handle.outcome {
                    ThreadOutcome::Value(value) => Ok(value.clone()),
                    ThreadOutcome::Failed(error) => Err(Unwind::Fail(error.clone())),
                    ThreadOutcome::Thrown(value, location) => Err(Unwind::Throw {
                        value: value.clone(),
                        location: location.clone(),
                    }),
                }
            }
        }
    }

    /// Invoke a callback the way the reference's `_call_callback` does:
    /// offer a closure only the arguments it declares, shrink overload
    /// groups to a count some candidate accepts, and pass natives every
    /// argument (their receiver is already bound).
    fn call_callback(
        &mut self,
        callback: Value,
        args: Vec<Value>,
        context: &str,
    ) -> Result<Value, Unwind> {
        match callback {
            Value::Function(closure) => {
                let trimmed = if closure.proto.rest_param.is_some() {
                    args
                } else {
                    let keep = usize::from(closure.proto.arity).min(args.len());
                    args.into_iter().take(keep).collect()
                };
                self.call_and_wait(closure, trimmed, HiddenFill::default())
            }
            Value::Overloaded(group) => {
                let functions: Vec<Value> = group.functions().iter().cloned().collect();
                // Python tries argument counts from the full list down to
                // zero and keeps the largest some overload accepts.
                let accepted = (0..=args.len()).rev().find(|count| {
                    functions
                        .iter()
                        .any(|function| accepts_argument_count(function, *count))
                });
                let Some(count) = accepted else {
                    return Err(self.fail(XError::runtime(format!(
                        "No overload of {context} accepts {} argument(s)",
                        args.len()
                    ))));
                };
                let trimmed: Vec<Value> = args.into_iter().take(count).collect();
                let selected = select_overload(&group.name, &functions, &trimmed)
                    .map_err(|error| self.fail_raw(error))?;
                self.call_callback(selected, trimmed, context)
            }
            Value::Native(native) => {
                if let Some(binding) = native.array_method.clone() {
                    return self.array_method_call(binding, &args);
                }
                if let Some(binding) = native.collection_method.clone() {
                    return self.collection_method_call(binding, &args);
                }
                (native.func)(self.host, args).map_err(|error| self.fail_raw(error))
            }
            _ => Err(self.fail(XError::runtime(format!("{context} must be a function")))),
        }
    }

    /// Run one of the eight callback-driven array methods on the receiver
    /// bound at member fetch (the reference's `_array_*` builtins).
    ///
    /// Element lists are snapshotted before callbacks run: holding the
    /// receiver's borrow across a VM re-entry would panic if the callback
    /// mutates the array.
    fn array_method_call(
        &mut self,
        binding: ArrayMethodBinding,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        let ArrayMethodBinding { kind, items } = binding;
        match kind {
            ArrayMethodKind::Add => {
                if let Some(element_type) = self.typed_array_element(&items) {
                    for value in args {
                        if let Err(failure) =
                            check_runtime_type(value, &element_type, &[], &self.type_aliases)
                        {
                            let actual = failure.actual();
                            return Err(self.fail(XError::typed(
                                format!("Expected '{element_type}' for array item, got '{actual}'"),
                                "TypeException",
                            )));
                        }
                    }
                }
                items.borrow_mut().extend(args.iter().cloned());
                Ok(Value::Null)
            }
            ArrayMethodKind::Map => {
                if args.len() != 1 {
                    return Err(self.fail(XError::runtime("Array.map expects a callback function")));
                }
                let mapper = require_callback(&args[0], "Array.map callback must be a function")?;
                let values = items.borrow().clone();
                let mut mapped = Vec::with_capacity(values.len());
                for (index, value) in values.into_iter().enumerate() {
                    let result = self.call_callback(
                        mapper.clone(),
                        vec![value, Value::Int(index as i64)],
                        "Array.map callback",
                    )?;
                    mapped.push(result);
                }
                Ok(Value::array(mapped))
            }
            ArrayMethodKind::Filter => {
                if args.len() != 1 {
                    return Err(
                        self.fail(XError::runtime("Array.filter expects a callback function"))
                    );
                }
                let predicate =
                    require_callback(&args[0], "Array.filter callback must be a function")?;
                let values = items.borrow().clone();
                let mut kept = Vec::new();
                for (index, value) in values.into_iter().enumerate() {
                    let matched = self.call_callback(
                        predicate.clone(),
                        vec![value.clone(), Value::Int(index as i64)],
                        "Array.filter callback",
                    )?;
                    if is_truthy(&matched) {
                        kept.push(value);
                    }
                }
                Ok(Value::array(kept))
            }
            ArrayMethodKind::Reduce => {
                if !(1..=2).contains(&args.len()) {
                    return Err(self.fail(XError::runtime(
                        "Array.reduce expects a callback function and an optional initial value",
                    )));
                }
                let reducer =
                    require_callback(&args[0], "Array.reduce callback must be a function")?;
                let values = items.borrow().clone();
                let (mut accumulator, start) = if args.len() == 2 {
                    (args[1].clone(), 0)
                } else if values.is_empty() {
                    return Err(self.fail(XError::runtime(
                        "Array.reduce of an empty array requires an initial value",
                    )));
                } else {
                    (values[0].clone(), 1)
                };
                for (index, value) in values.into_iter().enumerate().skip(start) {
                    accumulator = self.call_callback(
                        reducer.clone(),
                        vec![accumulator, value, Value::Int(index as i64)],
                        "Array.reduce callback",
                    )?;
                }
                Ok(accumulator)
            }
            ArrayMethodKind::ForEach => {
                if args.len() != 1 {
                    return Err(
                        self.fail(XError::runtime("Array.forEach expects a callback function"))
                    );
                }
                let visitor =
                    require_callback(&args[0], "Array.forEach callback must be a function")?;
                let values = items.borrow().clone();
                for (index, value) in values.into_iter().enumerate() {
                    self.call_callback(
                        visitor.clone(),
                        vec![value, Value::Int(index as i64)],
                        "Array.forEach callback",
                    )?;
                }
                Ok(Value::Null)
            }
            ArrayMethodKind::Find => {
                if args.len() != 1 {
                    return Err(
                        self.fail(XError::runtime("Array.find expects a callback function"))
                    );
                }
                let predicate =
                    require_callback(&args[0], "Array.find callback must be a function")?;
                let values = items.borrow().clone();
                for (index, value) in values.into_iter().enumerate() {
                    let matched = self.call_callback(
                        predicate.clone(),
                        vec![value.clone(), Value::Int(index as i64)],
                        "Array.find callback",
                    )?;
                    if is_truthy(&matched) {
                        return Ok(value);
                    }
                }
                Ok(Value::Null)
            }
            ArrayMethodKind::Some => {
                if args.len() != 1 {
                    return Err(
                        self.fail(XError::runtime("Array.some expects a callback function"))
                    );
                }
                let predicate =
                    require_callback(&args[0], "Array.some callback must be a function")?;
                let values = items.borrow().clone();
                for (index, value) in values.into_iter().enumerate() {
                    let matched = self.call_callback(
                        predicate.clone(),
                        vec![value, Value::Int(index as i64)],
                        "Array.some callback",
                    )?;
                    if is_truthy(&matched) {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            ArrayMethodKind::Every => {
                if args.len() != 1 {
                    return Err(
                        self.fail(XError::runtime("Array.every expects a callback function"))
                    );
                }
                let predicate =
                    require_callback(&args[0], "Array.every callback must be a function")?;
                let values = items.borrow().clone();
                for (index, value) in values.into_iter().enumerate() {
                    let matched = self.call_callback(
                        predicate.clone(),
                        vec![value, Value::Int(index as i64)],
                        "Array.every callback",
                    )?;
                    if !is_truthy(&matched) {
                        return Ok(Value::Bool(false));
                    }
                }
                Ok(Value::Bool(true))
            }
            ArrayMethodKind::Sort => {
                if args.len() > 1 {
                    return Err(
                        self.fail(XError::runtime("Array.sort accepts at most one callback"))
                    );
                }
                if let Some(comparator) = args.first() {
                    let comparator =
                        require_callback(comparator, "Array.sort callback must be a function")?;
                    let mut values = items.borrow().clone();
                    let mut sort_error: Option<Unwind> = None;
                    values.sort_by(|left, right| {
                        if sort_error.is_some() {
                            return Ordering::Equal;
                        }
                        let outcome = match self.call_callback(
                            comparator.clone(),
                            vec![left.clone(), right.clone()],
                            "Array.sort callback",
                        ) {
                            Ok(outcome) => outcome,
                            Err(unwind) => {
                                sort_error = Some(unwind);
                                return Ordering::Equal;
                            }
                        };
                        match outcome {
                            Value::Int(value) => value.cmp(&0),
                            Value::Float(value) if value < 0.0 => Ordering::Less,
                            Value::Float(value) if value > 0.0 => Ordering::Greater,
                            // NaN and zero both mean "equal", like the
                            // reference's `< 0` / `> 0` checks.
                            Value::Float(_) => Ordering::Equal,
                            _ => {
                                sort_error = Some(self.fail(XError::runtime(
                                    "Array.sort callback must return a number",
                                )));
                                Ordering::Equal
                            }
                        }
                    });
                    *items.borrow_mut() = values;
                    if let Some(unwind) = sort_error {
                        return Err(unwind);
                    }
                    return Ok(Value::Array(items));
                }
                // No callback: natural order (numbers, booleans, strings,
                // printed forms) — the reference's `_natural_sort_key`.
                items.borrow_mut().sort_by(natural_sort_cmp);
                Ok(Value::Array(items))
            }
        }
    }

    /// Run a bound collection instance method (`stack.push(…)`,
    /// `map.filter(fn)`): callback-driven methods re-enter the VM, the
    /// rest are pure data work in [`x_collections::call_pure`].
    fn collection_method_call(
        &mut self,
        binding: CollectionMethodBinding,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        let CollectionMethodBinding { instance, method } = binding;
        let kind = instance.kind;
        let method = method.as_ref();
        let data = instance.data.borrow().clone();
        match (kind, method) {
            (x_collections::CollectionKind::HashMap, "filter") => self.hashmap_filter(&data, args),
            (x_collections::CollectionKind::HashMap, "map") => self.hashmap_map(&data, args),
            (x_collections::CollectionKind::HashMap, "reduce") => self.hashmap_reduce(&data, args),
            (x_collections::CollectionKind::HashMap, "computeIfAbsent") => {
                self.hashmap_compute_if_absent(&data, args)
            }
            (x_collections::CollectionKind::HashMap, "computeIfPresent") => {
                self.hashmap_compute_if_present(&data, args)
            }
            (x_collections::CollectionKind::LinkedList, "groupBy") => {
                self.linkedlist_group_by(&data, args)
            }
            (x_collections::CollectionKind::LinkedList, "partition") => {
                self.linkedlist_partition(&data, args)
            }
            (x_collections::CollectionKind::PriorityQueue, method) => {
                self.priorityqueue_call(&data, method, args)
            }
            _ => x_collections::call_pure(kind, method, &data, args)
                .map_err(|error| self.fail(error)),
        }
    }

    /// `HashMap.filter(fn)` — keeps entries whose `[key, value]` pair
    /// callback is truthy; callback failures skip the entry (the
    /// reference's bare `except Exception`).
    fn hashmap_filter(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let map = x_collections::map_data(data).ok_or_else(|| {
            self.fail(XError::runtime("HashMap.filter expects a HashMap instance"))
        })?;
        if args.len() != 1 {
            return Err(self.fail(XError::runtime(
                "HashMap.filter expects a predicate function",
            )));
        }
        let predicate = args[0].clone();
        if !x_collections::is_callable(&predicate) {
            return Err(self.fail(XError::runtime(
                "HashMap.filter predicate must be a function",
            )));
        }
        let entries: Vec<(ObjectKey, Value)> = map
            .borrow()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut result = ObjectMap::new();
        for (key, value) in entries {
            let pair = Value::array(vec![x_collections::key_to_value(&key), value.clone()]);
            if let Ok(kept) = self.call_callback(predicate.clone(), vec![pair], "HashMap.filter") {
                if is_truthy(&kept) {
                    result.set(key, value);
                }
            }
        }
        Ok(x_collections::instance(
            x_collections::CollectionKind::HashMap,
            Value::Object(Rc::new(RefCell::new(result))),
        ))
    }

    /// `HashMap.map(fn)` — pairs whose callback returns a two-element
    /// array become `str(pair[0]) → pair[1]`; anything else is dropped.
    fn hashmap_map(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let map = x_collections::map_data(data)
            .ok_or_else(|| self.fail(XError::runtime("HashMap.map expects a HashMap instance")))?;
        if args.len() != 1 {
            return Err(self.fail(XError::runtime("HashMap.map expects a mapper function")));
        }
        let mapper = args[0].clone();
        if !x_collections::is_callable(&mapper) {
            return Err(self.fail(XError::runtime("HashMap.map mapper must be a function")));
        }
        let entries: Vec<(ObjectKey, Value)> = map
            .borrow()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut result = ObjectMap::new();
        for (key, value) in entries {
            let pair = Value::array(vec![x_collections::key_to_value(&key), value.clone()]);
            if let Ok(Value::Array(mapped)) =
                self.call_callback(mapper.clone(), vec![pair], "HashMap.map")
            {
                let mapped = mapped.borrow();
                if mapped.len() == 2 {
                    let entry_key = ObjectKey::Str(Rc::from(x_collections::py_str(&mapped[0])));
                    result.set(entry_key, mapped[1].clone());
                }
            }
        }
        Ok(x_collections::instance(
            x_collections::CollectionKind::HashMap,
            Value::Object(Rc::new(RefCell::new(result))),
        ))
    }

    /// `HashMap.reduce(initial, fn)` — folds `[key, value]` pairs; a
    /// failing callback leaves the accumulator untouched.
    fn hashmap_reduce(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let map = x_collections::map_data(data).ok_or_else(|| {
            self.fail(XError::runtime("HashMap.reduce expects a HashMap instance"))
        })?;
        if args.len() != 2 {
            return Err(self.fail(XError::runtime(
                "HashMap.reduce expects an initial value and reducer function",
            )));
        }
        let reducer = args[1].clone();
        if !x_collections::is_callable(&reducer) {
            return Err(self.fail(XError::runtime("HashMap.reduce reducer must be a function")));
        }
        let entries: Vec<(ObjectKey, Value)> = map
            .borrow()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let mut accumulator = args[0].clone();
        for (key, value) in entries {
            let pair = Value::array(vec![x_collections::key_to_value(&key), value]);
            if let Ok(next) = self.call_callback(
                reducer.clone(),
                vec![accumulator.clone(), pair],
                "HashMap.reduce",
            ) {
                accumulator = next;
            }
        }
        Ok(accumulator)
    }

    /// `HashMap.computeIfAbsent(key, fn)` — fills a missing key from
    /// `fn(key)`; a failing callback leaves the map unchanged.
    fn hashmap_compute_if_absent(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let map = x_collections::map_data(data).ok_or_else(|| {
            self.fail(XError::runtime(
                "HashMap.computeIfAbsent expects a HashMap instance",
            ))
        })?;
        if args.len() != 2 {
            return Err(self.fail(XError::runtime(
                "HashMap.computeIfAbsent expects key and mapping function",
            )));
        }
        let mapping = args[1].clone();
        if !x_collections::is_callable(&mapping) {
            return Err(self.fail(XError::runtime(
                "HashMap.computeIfAbsent mapping function must be a function",
            )));
        }
        let key = ObjectKey::Str(Rc::from(x_collections::py_str(&args[0])));
        let present = map.borrow().contains(&key);
        if !present {
            if let Ok(value) =
                self.call_callback(mapping, vec![args[0].clone()], "HashMap.computeIfAbsent")
            {
                map.borrow_mut().set(key.clone(), value);
            }
        }
        Ok(map.borrow().get(&key).cloned().unwrap_or(Value::Null))
    }

    /// `HashMap.computeIfPresent(key, fn)` — remaps an existing key; a
    /// `null` result deletes it, a failing callback keeps the old value.
    fn hashmap_compute_if_present(
        &mut self,
        data: &Value,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        let map = x_collections::map_data(data).ok_or_else(|| {
            self.fail(XError::runtime(
                "HashMap.computeIfPresent expects a HashMap instance",
            ))
        })?;
        if args.len() != 2 {
            return Err(self.fail(XError::runtime(
                "HashMap.computeIfPresent expects key and remapping function",
            )));
        }
        let remapping = args[1].clone();
        if !x_collections::is_callable(&remapping) {
            return Err(self.fail(XError::runtime(
                "HashMap.computeIfPresent remapping function must be a function",
            )));
        }
        let key = ObjectKey::Str(Rc::from(x_collections::py_str(&args[0])));
        let current = map.borrow().get(&key).cloned();
        if let Some(current) = current {
            if let Ok(next) = self.call_callback(
                remapping,
                vec![args[0].clone(), current],
                "HashMap.computeIfPresent",
            ) {
                if matches!(next, Value::Null) {
                    map.borrow_mut().remove(&key);
                } else {
                    map.borrow_mut().set(key.clone(), next);
                }
            }
        }
        Ok(map.borrow().get(&key).cloned().unwrap_or(Value::Null))
    }

    /// `LinkedList.groupBy(fn)` — a fresh `HashMap` keyed by `str(fn(item))`.
    /// Unlike the `HashMap` callbacks, failures here propagate.
    fn linkedlist_group_by(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let items = x_collections::seq_items(data).ok_or_else(|| {
            self.fail(XError::runtime(
                "LinkedList.groupBy expects a LinkedList instance",
            ))
        })?;
        if args.len() != 1 {
            return Err(self.fail(XError::runtime(
                "LinkedList.groupBy expects a list and a key function",
            )));
        }
        let key_fn = args[0].clone();
        if !x_collections::is_callable(&key_fn) {
            return Err(self.fail(XError::runtime(
                "LinkedList.groupBy: second argument must be a function",
            )));
        }
        let values = items.borrow().clone();
        let mut groups = ObjectMap::new();
        for item in values {
            let key =
                self.call_callback(key_fn.clone(), vec![item.clone()], "LinkedList.groupBy")?;
            let key = ObjectKey::Str(Rc::from(x_collections::py_str(&key)));
            match groups.get(&key) {
                Some(Value::Array(bucket)) => bucket.borrow_mut().push(item),
                _ => {
                    groups.set(key, Value::array(vec![item]));
                }
            }
        }
        Ok(x_collections::instance(
            x_collections::CollectionKind::HashMap,
            Value::Object(Rc::new(RefCell::new(groups))),
        ))
    }

    /// `LinkedList.partition(fn)` — `[[truthy…], [falsy…]]`.
    fn linkedlist_partition(&mut self, data: &Value, args: &[Value]) -> Result<Value, Unwind> {
        let items = x_collections::seq_items(data).ok_or_else(|| {
            self.fail(XError::runtime(
                "LinkedList.partition expects a LinkedList instance",
            ))
        })?;
        if args.len() != 1 {
            return Err(self.fail(XError::runtime(
                "LinkedList.partition expects a list and a predicate function",
            )));
        }
        let predicate = args[0].clone();
        if !x_collections::is_callable(&predicate) {
            return Err(self.fail(XError::runtime(
                "LinkedList.partition: second argument must be a function",
            )));
        }
        let values = items.borrow().clone();
        let mut truthy = Vec::new();
        let mut falsy = Vec::new();
        for item in values {
            let matched = self.call_callback(
                predicate.clone(),
                vec![item.clone()],
                "LinkedList.partition",
            )?;
            if is_truthy(&matched) {
                truthy.push(item);
            } else {
                falsy.push(item);
            }
        }
        Ok(Value::array(vec![
            Value::array(truthy),
            Value::array(falsy),
        ]))
    }

    /// Every `PriorityQueue` method: the heap layout mirrors the
    /// reference's `{"heap", "comparator", "mode"}` dict, and a custom
    /// comparator re-enters the VM during sift and sort.
    fn priorityqueue_call(
        &mut self,
        data: &Value,
        method: &str,
        args: &[Value],
    ) -> Result<Value, Unwind> {
        let root = x_collections::map_data(data).ok_or_else(|| {
            self.fail(XError::runtime(
                "PriorityQueue expects a PriorityQueue instance",
            ))
        })?;
        let (heap, comparator, max) = {
            let borrowed = root.borrow();
            let heap = match borrowed.get(&ObjectKey::Str(Rc::from("heap"))) {
                Some(Value::Array(heap)) => Rc::clone(heap),
                _ => {
                    return Err(self.fail(XError::runtime(
                        "PriorityQueue expects a PriorityQueue instance",
                    )));
                }
            };
            let comparator = borrowed
                .get(&ObjectKey::Str(Rc::from("comparator")))
                .cloned()
                .unwrap_or(Value::Null);
            let max = matches!(
                borrowed.get(&ObjectKey::Str(Rc::from("mode"))),
                Some(Value::Str(text)) if text.as_ref() == "max"
            );
            (heap, comparator, max)
        };
        let expects_none = |vm: &mut Self, message: &str| -> Result<(), Unwind> {
            if args.is_empty() {
                Ok(())
            } else {
                Err(vm.fail(XError::runtime(message.to_string())))
            }
        };
        match method {
            "enqueue" => {
                if args.len() != 1 {
                    return Err(self.fail(XError::runtime(
                        "PriorityQueue.enqueue expects exactly one value argument",
                    )));
                }
                let mut items = heap.borrow().clone();
                items.push(args[0].clone());
                let mut hole = items.len() - 1;
                while hole > 0 {
                    let parent = (hole - 1) / 2;
                    if self.pq_less(&comparator, max, &items[hole], &items[parent])? {
                        items.swap(hole, parent);
                        hole = parent;
                    } else {
                        break;
                    }
                }
                *heap.borrow_mut() = items;
                Ok(Value::Null)
            }
            "dequeue" => {
                expects_none(self, "PriorityQueue.dequeue expects no extra arguments")?;
                let mut items = heap.borrow().clone();
                if items.is_empty() {
                    return Err(self.fail(XError::runtime("PriorityQueue.dequeue: queue is empty")));
                }
                let top = if items.len() == 1 {
                    items.pop().expect("non-empty heap")
                } else {
                    let tail = items.pop().expect("heap tail");
                    let top = std::mem::replace(&mut items[0], tail);
                    let mut hole = 0;
                    loop {
                        let left = hole * 2 + 1;
                        let right = left + 1;
                        let mut smallest = hole;
                        if left < items.len()
                            && self.pq_less(&comparator, max, &items[left], &items[smallest])?
                        {
                            smallest = left;
                        }
                        if right < items.len()
                            && self.pq_less(&comparator, max, &items[right], &items[smallest])?
                        {
                            smallest = right;
                        }
                        if smallest == hole {
                            break;
                        }
                        items.swap(hole, smallest);
                        hole = smallest;
                    }
                    top
                };
                *heap.borrow_mut() = items;
                Ok(top)
            }
            "peek" => {
                expects_none(self, "PriorityQueue.peek expects no extra arguments")?;
                let items = heap.borrow();
                items
                    .first()
                    .cloned()
                    .ok_or_else(|| self.fail(XError::runtime("PriorityQueue.peek: queue is empty")))
            }
            "size" => {
                expects_none(self, "PriorityQueue.size expects no extra arguments")?;
                Ok(Value::Int(heap.borrow().len() as i64))
            }
            "isEmpty" => {
                expects_none(self, "PriorityQueue.isEmpty expects no extra arguments")?;
                Ok(Value::Bool(heap.borrow().is_empty()))
            }
            "clear" => {
                expects_none(self, "PriorityQueue.clear expects no extra arguments")?;
                heap.borrow_mut().clear();
                Ok(Value::Null)
            }
            "toArray" => {
                expects_none(self, "PriorityQueue.toArray expects no extra arguments")?;
                let mut items = heap.borrow().clone();
                let mut sort_error: Option<Unwind> = None;
                items.sort_by(|left, right| {
                    if sort_error.is_some() {
                        return Ordering::Equal;
                    }
                    match self.pq_cmp(&comparator, max, left, right) {
                        Ok(ordering) => ordering,
                        Err(unwind) => {
                            sort_error = Some(unwind);
                            Ordering::Equal
                        }
                    }
                });
                if let Some(unwind) = sort_error {
                    return Err(unwind);
                }
                Ok(Value::array(items))
            }
            other => Err(self.fail(XError::runtime(format!(
                "PriorityQueue has no method '{other}'"
            )))),
        }
    }

    /// Heap ordering: a custom comparator's sign, else natural order
    /// (reversed for max-heaps) via the reference's `<`.
    fn pq_cmp(
        &mut self,
        comparator: &Value,
        max: bool,
        left: &Value,
        right: &Value,
    ) -> Result<Ordering, Unwind> {
        if x_collections::is_callable(comparator) {
            let result = self.call_callback(
                comparator.clone(),
                vec![left.clone(), right.clone()],
                "PriorityQueue comparator",
            )?;
            return Ok(match result {
                Value::Int(number) if number < 0 => Ordering::Less,
                Value::Int(number) if number > 0 => Ordering::Greater,
                Value::Int(_) => Ordering::Equal,
                Value::Float(number) if number < 0.0 => Ordering::Less,
                Value::Float(number) if number > 0.0 => Ordering::Greater,
                Value::Float(_) => Ordering::Equal,
                // `(result or 0) < 0` — falsy comparators compare equal.
                other if !is_truthy(&other) => Ordering::Equal,
                _ => {
                    return Err(
                        self.fail(XError::typed("Invalid operands for '<'", "TypeException"))
                    );
                }
            });
        }
        let left_first = compare("<", left, right).map_err(|error| self.fail(error))?;
        let right_first = compare("<", right, left).map_err(|error| self.fail(error))?;
        Ok(if max {
            if right_first {
                Ordering::Less
            } else if left_first {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        } else if left_first {
            Ordering::Less
        } else if right_first {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    }

    fn pq_less(
        &mut self,
        comparator: &Value,
        max: bool,
        left: &Value,
        right: &Value,
    ) -> Result<bool, Unwind> {
        Ok(self.pq_cmp(comparator, max, left, right)? == Ordering::Less)
    }

    fn call_super(&mut self, super_value: Rc<SuperValue>, args: Vec<Value>) -> Result<(), Unwind> {
        let parent = &super_value.parent_class;
        if parent.is_exception_base {
            self.initialize_exception_instance(&super_value.instance, &args)?;
            self.stack.push(Value::Null);
            return Ok(());
        }
        let constructors = parent.constructors();
        if !constructors.is_empty() {
            let selected = {
                let functions: Vec<Value> = constructors
                    .iter()
                    .map(|binding| Value::Function(Rc::clone(&binding.closure)))
                    .collect();
                select_overload(&parent.name, &functions, &args)
                    .map_err(|error| self.fail_raw(error))?
            };
            let Value::Function(template) = selected else {
                return Err(self.fail(XError::runtime("Value is not callable")));
            };
            let bound = Rc::new(Closure {
                proto: Rc::clone(&template.proto),
                upvalues: template.upvalues.clone(),
                bound_this: Some(super_value.instance.clone()),
                parent_class: Some(Rc::clone(parent)),
                trace: Cell::new(template.trace.get()),
            });
            let hidden = HiddenFill::default();
            return self.call_closure(bound, args, hidden);
        }
        if !args.is_empty() {
            return Err(self.fail(XError::runtime(format!(
                "Parent class '{}' has no matching constructor",
                parent.name
            ))));
        }
        self.stack.push(Value::Null);
        Ok(())
    }

    fn construct_value(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        raw_name: &str,
    ) -> Result<(), Unwind> {
        match callee {
            Value::Class(class) => self.construct(class, args),
            Value::CollectionClass(class) => {
                let value =
                    x_collections::create(class.kind, &args).map_err(|error| self.fail(error))?;
                self.stack.push(value);
                Ok(())
            }
            Value::Native(native) => {
                if let Some(binding) = native.array_method.clone() {
                    let result = self.array_method_call(binding, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some(binding) = native.collection_method.clone() {
                    let result = self.collection_method_call(binding, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some((handle, method)) = native.thread_method.clone() {
                    let result = self.thread_method_call(&handle, method, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if native.thread_start {
                    let result = self.start_thread(args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                if let Some((handle, method)) = native.lock_method.clone() {
                    let result = self.lock_method_call(&handle, method, &args)?;
                    self.stack.push(result);
                    return Ok(());
                }
                let result =
                    (native.func)(self.host, args).map_err(|error| self.fail_raw(error))?;
                self.stack.push(result);
                Ok(())
            }
            Value::Object(map) if map.borrow().contains(&ObjectKey::Str(Rc::from("create"))) => {
                // Object literals with a `create` entry are not constructible;
                // collection classes use [`Value::CollectionClass`].
                Err(self.fail(XError::runtime(format!(
                    "'{raw_name}' is not a constructible class"
                ))))
            }
            _ => Err(self.fail(XError::runtime(format!(
                "'{raw_name}' is not a constructible class"
            )))),
        }
    }

    fn construct(&mut self, class: Rc<ClassValue>, args: Vec<Value>) -> Result<(), Unwind> {
        if class.trace.get() {
            self.host
                .write_line(&format!("Constructing {}", class.name));
        }
        let instance = Value::Instance(Rc::new(InstanceValue {
            class: Rc::clone(&class),
            fields: RefCell::new(ObjectMap::new()),
        }));
        self.initialize_fields(&instance, &class)?;

        if class.is_exception_base {
            self.initialize_exception_instance(&instance, &args)?;
            self.stack.push(instance);
            return Ok(());
        }
        let constructors = class.constructors();
        if !constructors.is_empty() {
            let selected = {
                let functions: Vec<Value> = constructors
                    .iter()
                    .map(|binding| Value::Function(Rc::clone(&binding.closure)))
                    .collect();
                select_overload(&class.name, &functions, &args)
                    .map_err(|error| self.fail_raw(error))?
            };
            let Value::Function(template) = selected else {
                return Err(self.fail(XError::runtime("Value is not callable")));
            };
            let bound = Rc::new(Closure {
                proto: Rc::clone(&template.proto),
                upvalues: template.upvalues.clone(),
                bound_this: Some(instance.clone()),
                parent_class: Some(Rc::clone(&class)),
                trace: Cell::new(template.trace.get()),
            });
            let depth = self.frames.len();
            self.push_frame(bound, args, HiddenFill::default())?;
            // The constructor's Return yields the instance, not the
            // body's value.
            if let Some(frame) = self.frames.last_mut() {
                frame.result_override = Some(instance.clone());
            }
            self.run_until(depth)?;
            self.stack.pop();
            self.stack.push(instance);
            return Ok(());
        }
        if let Some(parent) = &class.parent {
            if parent.is_exception_base {
                self.initialize_exception_instance(&instance, &args)?;
                self.stack.push(instance);
                return Ok(());
            }
        }
        if !args.is_empty() {
            return Err(self.fail(XError::runtime(format!(
                "'{}' has no constructor accepting {} argument(s)",
                class.name,
                args.len()
            ))));
        }
        self.stack.push(instance);
        Ok(())
    }

    /// Parent-first field initialization (the reference's
    /// `_initialize_fields`).
    fn initialize_fields(
        &mut self,
        instance: &Value,
        class: &Rc<ClassValue>,
    ) -> Result<(), Unwind> {
        if let Some(parent) = &class.parent {
            self.initialize_fields(instance, parent)?;
        }
        if class.is_exception_base {
            if let Value::Instance(target) = instance {
                let mut fields = target.fields.borrow_mut();
                for (key, value) in [
                    ("message", Value::string("")),
                    ("name", Value::string(class.name.clone())),
                    ("cause", Value::Null),
                    ("stack", Value::string("")),
                ] {
                    let key = ObjectKey::Str(Rc::from(key));
                    if !fields.contains(&key) {
                        fields.set(key, value);
                    }
                }
            }
        }
        let fields: Vec<Rc<FieldBinding>> = class.fields.borrow().iter().cloned().collect();
        for field in fields {
            if field.is_static {
                continue;
            }
            let value = match &field.init {
                Some(init) => {
                    let hidden = HiddenFill {
                        context: Some(Value::Class(Rc::clone(class))),
                        this: None,
                        super_: None,
                    };
                    self.call_and_wait(Rc::clone(init), Vec::new(), hidden)?
                }
                None => Value::Null,
            };
            if let Value::Instance(target) = instance {
                // Initializers run without an access context: the owner is
                // in the instance's chain, so visibility cannot deny them.
                target
                    .fields
                    .borrow_mut()
                    .set(ObjectKey::Str(Rc::clone(&field.name)), value);
            }
        }
        Ok(())
    }

    /// Exception-base construction: 0–2 arguments become
    /// message/name/cause/stack.
    fn initialize_exception_instance(
        &mut self,
        instance: &Value,
        args: &[Value],
    ) -> Result<(), Unwind> {
        if !(0..=2).contains(&args.len()) {
            let name = match instance {
                Value::Instance(target) => target.class.name.clone(),
                _ => "Exception".to_string(),
            };
            return Err(self.fail(XError::runtime(format!(
                "{name} expects a message and optional cause"
            ))));
        }
        let Value::Instance(target) = instance else {
            return Ok(());
        };
        let mut fields = target.fields.borrow_mut();
        if let Some(message) = args.first() {
            fields.set(
                ObjectKey::Str(Rc::from("message")),
                Value::string(stringify(message)),
            );
        }
        fields.set(
            ObjectKey::Str(Rc::from("name")),
            Value::string(target.class.name.clone()),
        );
        if let Some(cause) = args.get(1) {
            fields.set(ObjectKey::Str(Rc::from("cause")), cause.clone());
        } else if !fields.contains(&ObjectKey::Str(Rc::from("cause"))) {
            fields.set(ObjectKey::Str(Rc::from("cause")), Value::Null);
        }
        if !fields.contains(&ObjectKey::Str(Rc::from("stack"))) {
            fields.set(ObjectKey::Str(Rc::from("stack")), Value::string(""));
        }
        Ok(())
    }

    // ── class construction (Op::Class) ──────────────────────────────────

    fn build_class(&mut self, class_index: u32) -> Result<(), Unwind> {
        let proto = {
            let frame = self.frames.last().expect("build_class outside a frame");
            Rc::clone(&frame.closure.proto)
        };
        let class_proto = Rc::clone(&proto.classes[class_index as usize]);

        // Parent resolution.
        let parent = match &class_proto.parent {
            Some(ClassParent::Local(slot)) => {
                let value = self.read_slot(*slot)?;
                match value {
                    Value::Class(class) => Some(class),
                    other => {
                        let raw = class_proto
                            .parent_name
                            .clone()
                            .unwrap_or_else(|| type_of(&other));
                        return Err(self.fail(XError::runtime(format!(
                            "Parent type '{raw}' is not a class"
                        ))));
                    }
                }
            }
            Some(ClassParent::Upvalue(slot)) => {
                let value = self.read_upvalue(*slot)?;
                match value {
                    Value::Class(class) => Some(class),
                    other => {
                        let raw = class_proto
                            .parent_name
                            .clone()
                            .unwrap_or_else(|| type_of(&other));
                        return Err(self.fail(XError::runtime(format!(
                            "Parent type '{raw}' is not a class"
                        ))));
                    }
                }
            }
            Some(ClassParent::Global(name)) => {
                let value = self.read_global(name)?;
                if let Value::Class(class) = value {
                    Some(class)
                } else {
                    let raw = class_proto
                        .parent_name
                        .clone()
                        .unwrap_or_else(|| name.clone());
                    return Err(self.fail(XError::runtime(format!(
                        "Parent type '{raw}' is not a class"
                    ))));
                }
            }
            None => None,
        };
        if let Some(parent) = &parent {
            if parent.is_final {
                return Err(self.fail(XError::runtime(format!(
                    "Cannot extend final class '{}'",
                    parent.name
                ))));
            }
        }

        let class = Rc::new(ClassValue {
            name: class_proto.name.clone(),
            parent: parent.clone(),
            is_final: class_proto.is_final,
            is_exception_base: false,
            methods: RefCell::new(Vec::new()),
            fields: RefCell::new(Vec::new()),
            static_fields: RefCell::new(ObjectMap::new()),
            nested: RefCell::new(ObjectMap::new()),
            implemented_types: class_proto.implemented_types.clone(),
            generic_parameters: class_proto.generic_parameters.clone(),
            trace: Cell::new(false),
        });

        // Final-override rejection before any member runs.
        if let Some(parent) = &parent {
            self.reject_final_overrides(&class_proto, parent)?;
        }

        // Method wrappers run now: each creates the method closure (and
        // applies decorators) and hands it back.
        let methods: Vec<MethodProto> = class_proto.methods.clone();
        for method in &methods {
            let wrapper_proto = Rc::clone(&proto.protos[method.proto as usize]);
            let wrapper = self.make_closure(wrapper_proto);
            let hidden = HiddenFill {
                context: Some(Value::Class(Rc::clone(&class))),
                this: None,
                super_: None,
            };
            let produced = self.call_and_wait(wrapper, Vec::new(), hidden)?;
            let Value::Function(closure) = produced else {
                return Err(self.fail(XError::runtime(format!(
                    "Decorator for '{}' must return a function",
                    method.name
                ))));
            };
            let binding = Rc::new(MethodBinding {
                closure,
                visibility: method.visibility,
                is_static: method.is_static,
                is_constructor: method.is_constructor,
                is_final: method.is_final,
                signature: method.signature.clone(),
                owner: RefCell::new(Some(Rc::clone(&class))),
            });
            class.methods.borrow_mut().push(binding);
        }

        // Field initializers become closures captured over the class body.
        for field in &class_proto.fields {
            let init = field.init.map(|index| {
                let init_proto = Rc::clone(&proto.protos[index as usize]);
                self.make_closure(init_proto)
            });
            let binding = Rc::new(FieldBinding {
                name: Rc::from(field.name.clone().into_boxed_str()),
                init,
                visibility: field.visibility,
                is_static: field.is_static,
                is_final: field.is_final,
                type_name: field.type_name.clone(),
                owner: RefCell::new(Some(Rc::clone(&class))),
            });
            class.fields.borrow_mut().push(binding);
        }

        // Nested classes are built with the enclosing class as context, then
        // attached to the class value so `Outer.Inner` and bare `Inner`
        // references inside outer methods resolve.
        let nested_classes = class_proto.nested.clone();
        for nested in &nested_classes {
            let wrapper_proto = Rc::clone(&proto.protos[nested.proto as usize]);
            let wrapper = self.make_closure(wrapper_proto);
            let hidden = HiddenFill {
                context: Some(Value::Class(Rc::clone(&class))),
                this: None,
                super_: None,
            };
            let produced = self.call_and_wait(wrapper, Vec::new(), hidden)?;
            let Value::Class(nested_class) = produced else {
                return Err(self.fail(XError::runtime(format!(
                    "Nested class '{}' did not produce a class",
                    nested.name
                ))));
            };
            class.nested.borrow_mut().set(
                ObjectKey::Str(Rc::from(nested.name.as_str())),
                Value::Class(nested_class),
            );
        }

        // Static field initializers run at class-definition time (the
        // reference evaluates static VariableDeclarations while defining
        // the class); a static declared without an initializer is null.
        let statics: Vec<Rc<FieldBinding>> = class
            .fields
            .borrow()
            .iter()
            .filter(|field| field.is_static)
            .cloned()
            .collect();
        for field in statics {
            let value = match &field.init {
                Some(init) => {
                    let hidden = HiddenFill {
                        context: Some(Value::Class(Rc::clone(&class))),
                        this: None,
                        super_: None,
                    };
                    self.call_and_wait(Rc::clone(init), Vec::new(), hidden)?
                }
                None => Value::Null,
            };
            if let Some(type_name) = &field.type_name {
                if !self.runtime_type_checks {
                    class
                        .static_fields
                        .borrow_mut()
                        .set(ObjectKey::Str(Rc::clone(&field.name)), value);
                    continue;
                }
                if let Err(failure) = check_runtime_type(
                    &value,
                    type_name,
                    &class.generic_parameters,
                    &self.type_aliases,
                ) {
                    let actual = failure.actual();
                    let message = if type_name.ends_with("[]") {
                        let element = &type_name[..type_name.len() - 2];
                        format!(
                            "Expected '{element}' for static field '{}.{}', got '{actual}'",
                            class.name, field.name
                        )
                    } else {
                        format!(
                            "Cannot assign '{actual}' to static field '{}.{}' of type '{type_name}'",
                            class.name, field.name
                        )
                    };
                    return Err(self.fail(XError::typed(message, "TypeException")));
                }
                if let (Value::Array(items), Some(element)) = (&value, type_name.strip_suffix("[]"))
                {
                    self.typed_arrays
                        .insert(Rc::as_ptr(items) as usize, element.to_string());
                }
            }
            class
                .static_fields
                .borrow_mut()
                .set(ObjectKey::Str(Rc::clone(&field.name)), value);
        }

        self.stack.push(Value::Class(class));
        Ok(())
    }

    fn reject_final_overrides(
        &mut self,
        class_proto: &Rc<ClassProto>,
        parent: &Rc<ClassValue>,
    ) -> Result<(), Unwind> {
        for method in &class_proto.methods {
            if method.is_constructor || method.name == class_proto.name {
                continue;
            }
            let mut cursor = Some(Rc::clone(parent));
            while let Some(ancestor) = cursor {
                let found = ancestor.methods.borrow().iter().any(|inherited| {
                    !inherited.is_constructor
                        && inherited.is_final
                        && inherited.closure.proto.name == method.name
                });
                if found {
                    return Err(self.fail(XError::runtime(format!(
                        "Cannot override final method '{}.{}'",
                        ancestor.name, method.name
                    ))));
                }
                cursor = ancestor.parent.clone();
            }
        }
        Ok(())
    }

    // ── exception handling ──────────────────────────────────────────────

    /// Search the current frame for a handler covering `fault_ip` and
    /// dispatch it; returns `true` when the unwind was claimed.
    fn dispatch_handler(&mut self, fault_ip: u32, unwind: Unwind) -> bool {
        let proto = {
            let frame = self.frames.last().expect("dispatch outside a frame");
            Rc::clone(&frame.closure.proto)
        };
        for index in 0..proto.handlers.len() {
            let handler = proto.handlers[index].clone();
            if !(handler.start <= fault_ip && fault_ip < handler.end) {
                continue;
            }
            match &handler.kind {
                HandlerKind::ResourceClose { target } => {
                    let target = *target as usize;
                    self.enter_handler(&handler);
                    let frame = self.frames.last_mut().expect("resource handler");
                    frame.pending = Some(unwind);
                    frame.ip = target;
                    return true;
                }
                HandlerKind::Suppress => {
                    self.enter_handler(&handler);
                    let frame = self.frames.last_mut().expect("suppress handler");
                    frame.ip = handler.end as usize;
                    return true;
                }
                HandlerKind::Try { clauses } => {
                    // Conversion happens at handler entry; a non-matching
                    // try hands the original unwind to a wider handler.
                    let converted = convert_at_try(unwind.clone());
                    let value = match &converted {
                        Unwind::Throw { value, .. } => value.clone(),
                        Unwind::Fail(error) => exception_from_error(error),
                    };
                    for clause in clauses {
                        if exception_matches(&value, clause.types.as_deref()) {
                            let bind_slot = clause.bind_slot;
                            let start = clause.start as usize;
                            self.enter_handler(&handler);
                            let frame = self.frames.last_mut().expect("try handler");
                            let cell = Rc::clone(&frame.slots[bind_slot as usize]);
                            *cell.borrow_mut() = value;
                            frame.slot_top = frame.slot_top.max(bind_slot + 1);
                            frame.ip = start;
                            return true;
                        }
                    }
                    // No clause matched: keep scanning (the wider
                    // `Finally` range still contains this instruction).
                }
                HandlerKind::Finally { target } => {
                    let target = *target as usize;
                    let unwind = convert_at_try(unwind);
                    self.enter_handler(&handler);
                    let frame = self.frames.last_mut().expect("finally handler");
                    frame.pending = Some(unwind);
                    frame.ip = target;
                    return true;
                }
            }
        }
        false
    }

    /// Freshen the guarded scopes and truncate the expression stack.
    fn enter_handler(&mut self, handler: &Handler) {
        let frame = self
            .frames
            .last_mut()
            .expect("enter_handler outside a frame");
        let top = frame.slot_top;
        for slot in handler.slot_base..top {
            if let Some(cell) = frame.slots.get(slot as usize) {
                *cell.borrow_mut() = Value::Unbound;
            }
            if let Some(declared) = frame.declared.get_mut(slot as usize) {
                *declared = false;
            }
        }
        frame.slot_top = handler.slot_base;
        let target = frame.expr_base + handler.stack_depth as usize;
        let stack = &mut self.stack;
        if stack.len() > target {
            stack.truncate(target);
        }
    }

    /// Unwind from the current fault through every frame until a handler
    /// claims it or the depth reaches `floor` (then the unwind is handed
    /// back to the caller's opcode).
    fn unwind_to_handler(&mut self, mut unwind: Unwind, floor: usize) -> Result<(), Unwind> {
        loop {
            if self.frames.len() <= floor {
                return Err(unwind);
            }
            let fault_ip = self.op_ip;
            // A fault raised by an instruction in this frame: op_ip is
            // that instruction. A fault that crossed a call boundary was
            // annotated inside the callee; when we pop to the caller the
            // fault site is the Call that is now on top — op_ip still
            // points at the callee's last instruction, so recompute from
            // the frame we are leaving.
            if self.dispatch_handler(fault_ip as u32, unwind.clone()) {
                return Ok(());
            }
            // No handler here: pop the frame and continue in the caller.
            let frame = self.frames.pop().expect("unwind pop");
            if is_constructor_closure(&frame.closure) {
                self.constructor_stack.pop();
            }
            self.stack.truncate(frame.expr_base);
            if self.frames.len() <= floor {
                // Recover the caller's fault site: the Call instruction
                // that pushed this frame sits just before its ip.
                let caller_ip = self.frames.last().map_or(0, |frame| frame.ip);
                if caller_ip > 0 {
                    self.op_ip = caller_ip - 1;
                }
                return Err(unwind);
            }
            // The caller's faulting instruction is the Call that is now
            // the last executed one — its ip was already advanced.
            let caller_ip = self.frames[self.frames.len() - 1].ip;
            self.op_ip = caller_ip.saturating_sub(1);
            // Re-wrap so a later conversion records the caller's
            // location only if the error never had one (annotate is
            // first-wins, so this is a no-op for annotated errors).
            if let Unwind::Fail(error) = &mut unwind {
                if error.location.is_none() {
                    error.annotate(self.location_at(self.op_ip));
                }
            }
        }
    }

    fn fail(&mut self, mut error: XError) -> Unwind {
        error.annotate(self.location_at(self.op_ip));
        Unwind::Fail(error)
    }

    fn fail_raw(&self, mut error: XError) -> Unwind {
        error.annotate(self.location_at(self.op_ip));
        Unwind::Fail(error)
    }

    fn location_at(&self, ip: usize) -> Location {
        let frame = self.frames.last().expect("location outside a frame");
        let proto = &frame.closure.proto;
        Location {
            // The instruction's own file (spliced imports keep theirs);
            // synthetic code falls back to the entry file.
            source_name: proto
                .file_at(ip)
                .map(ToOwned::to_owned)
                .or_else(|| self.source_name.clone()),
            line: proto.lines.get(ip).copied().unwrap_or(0),
            column: proto.columns.get(ip).copied().unwrap_or(0),
            end_line: proto.end_lines.get(ip).copied(),
            end_column: proto.end_columns.get(ip).copied(),
        }
    }

    /// Continue the top frame at `target`.
    fn jump(&mut self, target: u32) {
        if let Some(frame) = self.frames.last_mut() {
            frame.ip = target as usize;
        }
    }

    // ── member access ───────────────────────────────────────────────────

    fn context_class(&self, slot: u16) -> Option<Rc<ClassValue>> {
        if slot == NO_CONTEXT {
            return None;
        }
        let frame = self.frames.last()?;
        let cell = frame.slots.get(slot as usize)?;
        match &*cell.borrow() {
            Value::Class(class) => Some(Rc::clone(class)),
            _ => None,
        }
    }

    fn get_member(
        &mut self,
        target: &Value,
        name: &str,
        access: Option<&Rc<ClassValue>>,
    ) -> Result<Value, XError> {
        match target {
            Value::Exception(exception) => match name {
                "message" => Ok(Value::string(exception.message.clone())),
                "name" => Ok(Value::string(exception.name.clone())),
                "cause" => Ok(exception.cause.clone().unwrap_or(Value::Null)),
                "stack" => Ok(exception
                    .stack
                    .borrow()
                    .clone()
                    .map_or_else(|| Value::string(""), Value::string)),
                _ => Err(XError::runtime(format!(
                    "{} has no property '{name}'",
                    exception.name
                ))),
            },
            Value::Instance(instance) => {
                // Fields first (with visibility via the declaring owner).
                let fields = instance.fields.borrow();
                if let Some(value) = fields.get(&ObjectKey::Str(Rc::from(name))) {
                    let value = value.clone();
                    drop(fields);
                    if let Some((owner, binding)) = find_field_owner(&instance.class, name, false) {
                        if !owner.allows(binding.visibility, access) {
                            return Err(XError::runtime(format!(
                                "Cannot access {} '{}.{name}'",
                                member_noun(binding.visibility, binding.is_static),
                                owner.name
                            )));
                        }
                    }
                    return Ok(value);
                }
                drop(fields);
                // Instance methods (bound, possibly overloaded).
                let bindings = ClassValue::find_methods(&instance.class, name);
                if !bindings.is_empty() {
                    let mut visible = Vec::new();
                    let mut denied: Option<Visibility> = None;
                    for binding in bindings {
                        let owner = binding.owner.borrow().clone();
                        let requester_owner = owner.clone();
                        let allowed = owner
                            .as_ref()
                            .is_some_and(|owner| owner.allows(binding.visibility, access));
                        if !allowed {
                            denied = Some(binding.visibility);
                            let _ = requester_owner;
                            continue;
                        }
                        let owner = owner.unwrap_or_else(|| Rc::clone(&instance.class));
                        visible.push(Value::Function(Rc::new(Closure {
                            proto: Rc::clone(&binding.closure.proto),
                            upvalues: binding.closure.upvalues.clone(),
                            bound_this: Some(target.clone()),
                            parent_class: Some(owner),
                            trace: Cell::new(binding.closure.trace.get()),
                        })));
                    }
                    if visible.is_empty() {
                        if let Some(visibility) = denied {
                            return Err(XError::runtime(format!(
                                "Cannot access {} method '{}.{name}'",
                                visibility_noun(visibility),
                                instance.class.name
                            )));
                        }
                    } else if visible.len() == 1 {
                        return Ok(visible.pop().expect("visible method"));
                    } else {
                        return Ok(Value::Overloaded(Rc::new(OverloadGroup::single(
                            name,
                            Value::Overloaded(Rc::new(OverloadGroup {
                                name: Rc::from(name),
                                functions: RefCell::new(visible),
                            })),
                        ))));
                    }
                }
                // Static fallback (deprecated on instances; v1 returns
                // the value without warning).
                if let Some(value) = self.static_member(&instance.class, name, access)? {
                    return Ok(value);
                }
                Err(XError::runtime(format!(
                    "'{}' has no member '{name}'",
                    instance.class.name
                )))
            }
            Value::Super(super_value) => {
                let bindings = ClassValue::find_methods(&super_value.parent_class, name);
                if bindings.is_empty() {
                    return Err(XError::runtime(format!(
                        "Parent class has no method '{name}'"
                    )));
                }
                let mut visible = Vec::new();
                let mut denied: Option<Visibility> = None;
                for binding in bindings {
                    let owner = binding.owner.borrow().clone();
                    let allowed = owner
                        .as_ref()
                        .is_some_and(|owner| owner.allows(binding.visibility, access));
                    if !allowed {
                        denied = Some(binding.visibility);
                        continue;
                    }
                    let owner = owner.unwrap_or_else(|| Rc::clone(&super_value.parent_class));
                    visible.push(Value::Function(Rc::new(Closure {
                        proto: Rc::clone(&binding.closure.proto),
                        upvalues: binding.closure.upvalues.clone(),
                        bound_this: Some(super_value.instance.clone()),
                        parent_class: Some(owner),
                        trace: Cell::new(binding.closure.trace.get()),
                    })));
                }
                if visible.is_empty() {
                    if let Some(visibility) = denied {
                        return Err(XError::runtime(format!(
                            "Cannot access {} method '{}.{name}'",
                            visibility_noun(visibility),
                            super_value.parent_class.name
                        )));
                    }
                    return Err(XError::runtime(format!(
                        "Parent class has no method '{name}'"
                    )));
                }
                if visible.len() == 1 {
                    return Ok(visible.pop().expect("visible method"));
                }
                Ok(wrap_overloads(name, visible))
            }
            Value::LockHandle(handle) => {
                let method = match name {
                    "lock" => LockMethod::Lock,
                    "tryLock" => LockMethod::TryLock,
                    "unlock" => LockMethod::Unlock,
                    "isLocked" => LockMethod::IsLocked,
                    _ => {
                        return Err(XError::runtime(format!("Lock has no member '{name}'")));
                    }
                };
                let mut native = Native::new(format!("Lock.{name}"), |_, _| {
                    Err(XError::runtime("Lock method called outside the VM"))
                });
                native.lock_method = Some((Rc::clone(handle), method));
                Ok(Value::Native(Rc::new(native)))
            }
            Value::ThreadHandle(handle) => {
                let method = match name {
                    "join" => ThreadMethod::Join,
                    "isAlive" => ThreadMethod::IsAlive,
                    _ => {
                        return Err(XError::runtime(format!(
                            "ThreadHandle has no member '{name}'"
                        )));
                    }
                };
                let mut native = Native::new(format!("ThreadHandle.{name}"), |_, _| {
                    Err(XError::runtime("ThreadHandle method called outside the VM"))
                });
                native.thread_method = Some((Rc::clone(handle), method));
                Ok(Value::Native(Rc::new(native)))
            }
            Value::Namespace(namespace) => {
                let key = ObjectKey::Str(Rc::from(name));
                let entries = namespace.entries.borrow();
                match entries.get(&key) {
                    Some(value) => Ok(value.clone()),
                    None => Err(XError::runtime(format!("Name '{name}' is not defined"))),
                }
            }
            Value::Enum(definition) => match definition.member(name) {
                // The reference hands back an enum member wrapper: it
                // stringifies to the member name, compares by identity
                // with itself only, and is not its raw value.
                Some((index, _)) => Ok(Value::EnumMember(Rc::new(EnumMemberValue {
                    def: Rc::clone(definition),
                    index,
                }))),
                None => Err(XError::runtime(format!("Name '{name}' is not defined"))),
            },
            Value::EnumMember(member) => match name {
                "name" => Ok(Value::string(member.name())),
                "value" => Ok(member.value().clone()),
                _ => Err(XError::runtime(format!("Value has no member '{name}'"))),
            },
            Value::Array(items) => match name {
                "length" => Ok(Value::Int(items.borrow().len() as i64)),
                "add" => Ok(bound_array_vm_method(items, name, ArrayMethodKind::Add)),
                "map" | "filter" | "reduce" | "forEach" | "find" | "some" | "every" | "sort" => {
                    let kind = match name {
                        "map" => ArrayMethodKind::Map,
                        "filter" => ArrayMethodKind::Filter,
                        "reduce" => ArrayMethodKind::Reduce,
                        "forEach" => ArrayMethodKind::ForEach,
                        "find" => ArrayMethodKind::Find,
                        "some" => ArrayMethodKind::Some,
                        "every" => ArrayMethodKind::Every,
                        _ => ArrayMethodKind::Sort,
                    };
                    Ok(bound_array_vm_method(items, name, kind))
                }
                "indexOf" | "contains" | "reverse" | "slice" | "concat" | "join" | "first"
                | "last" | "isEmpty" | "clear" | "push" | "pop" => {
                    bound_array_pure_method(items, name)
                        .ok_or_else(|| XError::runtime(format!("Value has no member '{name}'")))
                }
                _ => Err(XError::runtime(format!("Value has no member '{name}'"))),
            },
            Value::Collection(instance) => {
                if let Some(value) = x_collections::bound_method(instance, name) {
                    return Ok(value);
                }
                if instance.kind == x_collections::CollectionKind::LinkedList {
                    let items = {
                        let data = instance.data.borrow();
                        match &*data {
                            Value::Array(items) => Rc::clone(items),
                            _ => {
                                return Err(XError::runtime("LinkedList data is not an array"));
                            }
                        }
                    };
                    if let Some(kind) = linkedlist_array_method_kind(name) {
                        return Ok(bound_array_vm_method(&items, name, kind));
                    }
                    if let Some(value) = bound_array_pure_method(&items, name) {
                        return Ok(value);
                    }
                }
                Err(XError::runtime(format!(
                    "{} has no method '{name}'",
                    instance.kind.name()
                )))
            }
            Value::CollectionClass(class) => {
                let label = class.kind.name();
                // The static style (`Stack.create()`, `Stack.push(s, …)`)
                // was removed in the reference: collections are classes
                // made with `new`.
                match name {
                    "create" => Err(XError::runtime(format!(
                        "'{label}' is a class — construct with 'new {label}()'"
                    ))),
                    _ => Err(XError::runtime(format!(
                        "'{label}.{name}' is not a static call — create an instance with \
                         'new {label}()' and call 'instance.{name}(...)' on it"
                    ))),
                }
            }
            Value::Str(text) => string_member(text, name)
                .ok_or_else(|| XError::runtime(format!("Value has no member '{name}'"))),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => match name {
                "toString" => {
                    let captured = target.clone();
                    Some(make_native("toString", move |_, _| {
                        Ok(Value::string(stringify(&captured)))
                    }))
                }
                _ => None,
            }
            .ok_or_else(|| XError::runtime(format!("Value has no member '{name}'"))),
            Value::Class(class) => {
                if let Some(value) = self.static_member(class, name, access)? {
                    return Ok(value);
                }
                Err(XError::runtime(format!(
                    "'{}' has no member '{name}'",
                    class.name
                )))
            }
            Value::Object(map) => {
                let key = ObjectKey::Str(Rc::from(name));
                let borrowed = map.borrow();
                match borrowed.get(&key) {
                    Some(value) => Ok(value.clone()),
                    None => Err(XError::runtime(format!("Object has no field '{name}'"))),
                }
            }
            Value::Undefined => Err(XError::runtime(format!(
                "Cannot access member '{name}' on undefined"
            ))),
            Value::Null => Err(XError::runtime(format!(
                "Cannot access member '{name}' on null"
            ))),
            other => Err(XError::runtime(format!(
                "Value has no member '{name}' ({})",
                type_of(other)
            ))),
        }
    }

    /// Static field/method lookup walking the class hierarchy.
    fn static_member(
        &mut self,
        class: &Rc<ClassValue>,
        name: &str,
        access: Option<&Rc<ClassValue>>,
    ) -> Result<Option<Value>, XError> {
        let mut cursor = Some(Rc::clone(class));
        while let Some(current) = cursor {
            // Static field.
            let key = ObjectKey::Str(Rc::from(name));
            let is_static_field = current.static_fields.borrow().contains(&key);
            if is_static_field {
                if let Some((owner, binding)) = find_field_owner(&current, name, true) {
                    if !owner.allows(binding.visibility, access) {
                        return Err(XError::runtime(format!(
                            "Cannot access {} '{}.{name}'",
                            member_noun(binding.visibility, true),
                            owner.name
                        )));
                    }
                }
                let value = current.static_fields.borrow().get(&key).cloned();
                return Ok(value);
            }
            // Static method (first in hierarchy wins, like the
            // reference's `_class_hierarchy` walk).
            let found = current
                .methods
                .borrow()
                .iter()
                .find(|method| {
                    method.is_static && !method.is_constructor && method.closure.proto.name == name
                })
                .cloned();
            if let Some(method) = found {
                let owner = method
                    .owner
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| Rc::clone(&current));
                if !owner.allows(method.visibility, access) {
                    return Err(XError::runtime(format!(
                        "Cannot access {} method '{}.{name}'",
                        visibility_noun(method.visibility),
                        owner.name
                    )));
                }
                return Ok(Some(Value::Function(Rc::new(Closure {
                    proto: Rc::clone(&method.closure.proto),
                    upvalues: method.closure.upvalues.clone(),
                    bound_this: None,
                    parent_class: Some(owner),
                    trace: Cell::new(method.closure.trace.get()),
                }))));
            }
            // Nested class.
            if let Some(value) = current
                .nested
                .borrow()
                .get(&ObjectKey::Str(Rc::from(name)))
                .cloned()
            {
                return Ok(Some(value));
            }
            cursor = current.parent.clone();
        }
        Ok(None)
    }

    fn set_member(
        &mut self,
        target: &Value,
        name: &str,
        value: Value,
        access: Option<&Rc<ClassValue>>,
    ) -> Result<(), XError> {
        match target {
            Value::Instance(instance) => {
                if let Some((owner, binding)) = find_field_owner(&instance.class, name, false) {
                    if !owner.allows(binding.visibility, access) {
                        return Err(XError::runtime(format!(
                            "Cannot modify {} '{}.{name}'",
                            member_noun(binding.visibility, binding.is_static),
                            owner.name
                        )));
                    }
                    if binding.is_final && !self.inside_defining_constructor(&owner) {
                        return Err(XError::runtime(format!(
                            "Cannot assign to final {} '{}.{name}'",
                            member_noun(binding.visibility, binding.is_static),
                            owner.name
                        )));
                    }
                }
                instance
                    .fields
                    .borrow_mut()
                    .set(ObjectKey::Str(Rc::from(name)), value);
                Ok(())
            }
            Value::Class(class) => {
                let Some((owner, binding)) = find_field_owner(class, name, true) else {
                    return Err(XError::runtime(format!(
                        "'{}' has no static field '{name}'",
                        class.name
                    )));
                };
                if !owner.allows(binding.visibility, access) {
                    return Err(XError::runtime(format!(
                        "Cannot modify {} '{}.{name}'",
                        member_noun(binding.visibility, true),
                        owner.name
                    )));
                }
                if binding.is_final {
                    return Err(XError::runtime(format!(
                        "Cannot assign to final static field '{}.{name}'",
                        owner.name
                    )));
                }
                owner
                    .static_fields
                    .borrow_mut()
                    .set(ObjectKey::Str(Rc::from(name)), value);
                Ok(())
            }
            Value::Object(map) => {
                map.borrow_mut().set(ObjectKey::Str(Rc::from(name)), value);
                Ok(())
            }
            Value::Namespace(_) => Err(XError::runtime(format!("Cannot assign member '{name}'"))),
            _ => Err(XError::runtime(format!("Cannot assign member '{name}'"))),
        }
    }

    fn inside_defining_constructor(&self, owner: &Rc<ClassValue>) -> bool {
        self.constructor_stack.iter().any(|cls| {
            let mut cursor = Some(Rc::clone(cls));
            while let Some(current) = cursor {
                if Rc::ptr_eq(&current, owner) {
                    return true;
                }
                cursor = current.parent.clone();
            }
            false
        })
    }

    /// The reference's `_get_optional_member`: an absent member inside an
    /// optional chain yields `undefined` instead of raising. It matches on
    /// the error text because the reference does the same — member-not-found
    /// messages only — so visibility and "is not a static call" failures
    /// still propagate.
    fn optional_member_absent(error: &XError) -> bool {
        const ABSENT: [&str; 6] = [
            "Object has no field",
            "has no member",
            "has no field",
            "has no method",
            "Value has no member",
            "is not defined",
        ];
        ABSENT.iter().any(|message| error.message.contains(message))
    }

    // ── indexing ────────────────────────────────────────────────────────

    fn read_index(
        &mut self,
        target: &Value,
        index: &Value,
        optional: bool,
    ) -> Result<Value, XError> {
        // Instances index like their data (`map["key"]`, `stack[0]`); a
        // Set unwraps to a non-indexable value, matching the reference.
        // The reference's optional-chain absent-check never fires on an
        // instance, so a materialized read keeps hard-error semantics
        // even when `optional` is set.
        let materialized;
        let (target, optional) = match target {
            Value::Collection(collection)
                if collection.kind != x_collections::CollectionKind::Set =>
            {
                materialized = collection.data.borrow().clone();
                (&materialized, false)
            }
            other => (other, optional),
        };
        match target {
            Value::Str(text) => {
                let length = text.chars().count();
                let offset = integer_index(index)?;
                match normalize_offset(offset, length) {
                    Some(offset) => {
                        let character = text.chars().nth(offset).unwrap_or('\0');
                        Ok(Value::string(character.to_string()))
                    }
                    // An optional `?[` swallows a genuine miss — the
                    // reference's `_index_is_absent` — but never an
                    // ill-typed index.
                    None if optional => Ok(Value::Undefined),
                    None => Err(XError::typed(
                        format!(
                            "Cannot access index {offset}: out of range for string of length {length}"
                        ),
                        "IndexOutOfBoundsException",
                    )),
                }
            }
            Value::Array(items) => {
                let length = items.borrow().len();
                let offset = integer_index(index)?;
                match normalize_offset(offset, length) {
                    Some(offset) => {
                        let value = items.borrow().get(offset).cloned().unwrap_or(Value::Null);
                        Ok(value)
                    }
                    None if optional => Ok(Value::Undefined),
                    None => Err(XError::typed(
                        format!(
                            "Cannot access index {offset}: out of range for array of length {length}"
                        ),
                        "IndexOutOfBoundsException",
                    )),
                }
            }
            Value::Object(map) => {
                let key = ObjectKey::from_access_index(index).ok_or_else(|| {
                    XError::typed(
                        format!(
                            "Cannot access key {}: object keys must be strings",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    )
                })?;
                let borrowed = map.borrow();
                match borrowed.get(&key) {
                    Some(value) => Ok(value.clone()),
                    None if optional => Ok(Value::Undefined),
                    // Missing keys read as null (falsy) so check-and-fill
                    // idioms like `if (o[k]) { o[k] = v }` work. Deletes
                    // and dot-access still report missing members.
                    None => Ok(Value::Null),
                }
            }
            other => Err(XError::typed(
                format!(
                    "Cannot access index {}: {} values are not indexable",
                    stringify(index),
                    value_type_name(other)
                ),
                "IndexOutOfBoundsException",
            )),
        }
    }

    fn write_index(&mut self, target: &Value, index: &Value, value: Value) -> Result<(), XError> {
        let materialized;
        let target = match target {
            Value::Collection(collection)
                if collection.kind != x_collections::CollectionKind::Set =>
            {
                materialized = collection.data.borrow().clone();
                &materialized
            }
            other => other,
        };
        match target {
            Value::Str(_) => Err(XError::typed(
                format!(
                    "Cannot assign to index {}: strings are immutable",
                    stringify(index)
                ),
                "TypeException",
            )),
            Value::Array(items) => {
                // The reference's write path says "assign", not "access".
                let Value::Int(offset) = index else {
                    return Err(XError::typed(
                        format!(
                            "Cannot assign to index {}: index must be an integer",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    ));
                };
                let length = items.borrow().len();
                let normalized = if *offset < 0 {
                    length as i64 + offset
                } else {
                    *offset
                };
                if normalized < 0 || normalized as usize >= length {
                    return Err(XError::typed(
                        format!(
                            "Cannot assign to index {offset}: out of range for array of length {length}"
                        ),
                        "IndexOutOfBoundsException",
                    ));
                }
                items.borrow_mut()[normalized as usize] = value;
                Ok(())
            }
            Value::Object(map) => {
                let key = ObjectKey::from_access_index(index).ok_or_else(|| {
                    XError::typed(
                        format!(
                            "Cannot assign to key {}: object keys must be strings",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    )
                })?;
                map.borrow_mut().set(key, value);
                Ok(())
            }
            other => Err(XError::typed(
                format!(
                    "Cannot assign to index {}: {} values do not support index assignment",
                    stringify(index),
                    value_type_name(other)
                ),
                "TypeException",
            )),
        }
    }

    fn delete_index(&mut self, target: &Value, index: &Value) -> Result<bool, XError> {
        match target {
            Value::Array(items) => {
                // Mirrors the reference's `_delete_index` list branch:
                // delete-specific wording, not the read path's.
                let Value::Int(offset) = index else {
                    return Err(XError::typed(
                        format!(
                            "Cannot delete index {}: index must be an integer",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    ));
                };
                let length = items.borrow().len();
                let normalized = if *offset < 0 {
                    length as i64 + offset
                } else {
                    *offset
                };
                if normalized < 0 || normalized as usize >= length {
                    return Err(XError::typed(
                        format!(
                            "Cannot delete index {offset}: out of range for array of length {length}"
                        ),
                        "IndexOutOfBoundsException",
                    ));
                }
                items.borrow_mut().remove(normalized as usize);
                Ok(true)
            }
            Value::Object(map) => {
                let key = ObjectKey::from_access_index(index).ok_or_else(|| {
                    XError::typed(
                        format!(
                            "Cannot delete key {}: object keys must be strings",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    )
                })?;
                let removed = map.borrow_mut().remove(&key);
                if !removed {
                    return Err(XError::typed(
                        format!(
                            "Cannot delete key {}: object has no such key",
                            stringify(index)
                        ),
                        "IndexOutOfBoundsException",
                    ));
                }
                Ok(true)
            }
            Value::Str(_) => Err(XError::typed(
                format!(
                    "Cannot delete index {}: strings are immutable",
                    stringify(index)
                ),
                "TypeException",
            )),
            Value::Instance(instance) => Err(XError::typed(
                format!(
                    "Cannot delete index {}: class '{}' members are named, not indexed",
                    stringify(index),
                    instance.class.name
                ),
                "TypeException",
            )),
            other => Err(XError::typed(
                format!(
                    "Cannot delete index {}: {} values do not support index deletion",
                    stringify(index),
                    type_of(other)
                ),
                "TypeException",
            )),
        }
    }

    fn index_absent(&self, target: &Value, index: &Value) -> bool {
        match target {
            Value::Object(map) => {
                ObjectKey::from_access_index(index).is_some_and(|key| !map.borrow().contains(&key))
            }
            Value::Array(items) => index
                .as_numeric()
                .and_then(crate::runtime::Numeric::as_int)
                .is_some_and(|offset| {
                    let offset = if offset < 0 {
                        items.borrow().len() as i64 + offset
                    } else {
                        offset
                    };
                    offset < 0 || offset as usize >= items.borrow().len()
                }),
            _ => false,
        }
    }

    fn delete_member(
        &mut self,
        target: &Value,
        name: &str,
        access: Option<&Rc<ClassValue>>,
    ) -> Result<(), XError> {
        match target {
            Value::Object(map) => {
                let key = ObjectKey::Str(Rc::from(name));
                let removed = map.borrow_mut().remove(&key);
                if !removed {
                    return Err(XError::typed(
                        format!("Cannot delete key {name}: object has no such key"),
                        "IndexOutOfBoundsException",
                    ));
                }
                Ok(())
            }
            Value::Namespace(_) => Err(XError::runtime(format!(
                "Cannot delete '{name}' from a namespace: imports declare their own members"
            ))),
            Value::Instance(instance) => {
                if let Some((owner, binding)) = find_field_owner(&instance.class, name, false) {
                    if !owner.allows(binding.visibility, access) {
                        return Err(XError::runtime(format!(
                            "Cannot delete {} '{}.{name}'",
                            member_noun(binding.visibility, binding.is_static),
                            owner.name
                        )));
                    }
                }
                let is_method = ClassValue::find_methods(&instance.class, name)
                    .iter()
                    .any(|method| !method.is_static);
                if is_method {
                    return Err(XError::runtime(format!(
                        "Cannot delete method '{}.{name}': methods are declared on the class",
                        instance.class.name
                    )));
                }
                let (is_static_field, _) = find_field_owner(&instance.class, name, true)
                    .map(|(owner, _)| (true, owner))
                    .unwrap_or((false, Rc::clone(&instance.class)));
                if is_static_field {
                    return Err(XError::runtime(format!(
                        "Cannot delete static field '{}.{name}': class members are shared by every instance",
                        instance.class.name
                    )));
                }
                let key = ObjectKey::Str(Rc::from(name));
                if !instance.fields.borrow_mut().remove(&key) {
                    return Err(XError::runtime(format!(
                        "'{}' has no member '{name}'",
                        instance.class.name
                    )));
                }
                Ok(())
            }
            Value::Str(_) => Err(XError::runtime(format!(
                "Cannot delete property '{name}' from a string: strings are immutable"
            ))),
            Value::Class(class) => Err(XError::runtime(format!(
                "Cannot delete '{name}' from class '{}': class members are shared by every instance",
                class.name
            ))),
            Value::Native(_) | Value::Function(_) | Value::Overloaded(_) => Err(XError::typed(
                format!(
                    "Cannot delete '{name}': builtins are declared in the standard library and cannot be removed"
                ),
                "TypeException",
            )),
            other => Err(XError::runtime(format!(
                "Cannot delete property '{name}': {} values do not support property deletion",
                type_of(other)
            ))),
        }
    }

    fn close_resource(
        &mut self,
        resource: &Value,
        name: &str,
        access: Option<&Rc<ClassValue>>,
    ) -> Result<(), Unwind> {
        if matches!(resource, Value::Null) {
            return Ok(());
        }
        let closer = match self.get_member(resource, "close", access) {
            Ok(closer) => closer,
            Err(error) => {
                return Err(self.fail(XError::runtime(format!(
                    "Resource '{name}' has no close() method: {}",
                    error.message
                ))));
            }
        };
        self.call_value(closer, Vec::new())
    }

    // ── namespaces ──────────────────────────────────────────────────────

    fn namespace_part(&mut self, part: &str, decl: &str) -> Result<(), Unwind> {
        let parent = self.pop()?;
        let key = ObjectKey::Str(Rc::from(part));
        let existing = match &parent {
            Value::Null => self.globals.get(part).cloned(),
            Value::Namespace(namespace) => namespace.entries.borrow().get(&key).cloned(),
            other => {
                return Err(self.fail(XError::runtime(format!(
                    "Cannot declare namespace '{decl}': {} is not a namespace",
                    type_of(other)
                ))));
            }
        };
        match existing {
            Some(Value::Namespace(namespace)) => {
                self.stack.push(Value::Namespace(namespace));
                Ok(())
            }
            Some(_) => Err(self.fail(XError::runtime(format!(
                "Cannot declare namespace '{decl}': '{part}' is not a namespace"
            )))),
            None => {
                let namespace = Rc::new(NamespaceValue::labeled(format!("namespace {part}")));
                match &parent {
                    Value::Null => {
                        self.globals
                            .insert(part.to_string(), Value::Namespace(Rc::clone(&namespace)));
                    }
                    Value::Namespace(parent_ns) => {
                        parent_ns
                            .entries
                            .borrow_mut()
                            .set(key, Value::Namespace(Rc::clone(&namespace)));
                    }
                    _ => unreachable!("checked above"),
                }
                self.stack.push(Value::Namespace(namespace));
                Ok(())
            }
        }
    }

    // ── patterns ────────────────────────────────────────────────────────

    fn match_pattern(&mut self, pattern: &PatternProto, value: &Value) -> Result<bool, Unwind> {
        match pattern {
            PatternProto::Wildcard => Ok(true),
            PatternProto::Binding(slot) => {
                let frame = self.frames.last().expect("match outside a frame");
                let cell = Rc::clone(&frame.slots[*slot as usize]);
                *cell.borrow_mut() = value.clone();
                let frame = self.frames.last_mut().expect("match outside a frame");
                frame.slot_top = frame.slot_top.max(*slot + 1);
                Ok(true)
            }
            PatternProto::Literal(index) => {
                let expected = {
                    let frame = self.frames.last().expect("match outside a frame");
                    constant_value(&frame.closure.proto.constants[*index as usize])
                };
                Ok(strict_equal(value, &expected))
            }
            PatternProto::Undefined => Ok(matches!(value, Value::Undefined)),
            PatternProto::Enum {
                source,
                member_name,
            } => {
                let Some(source) = source else {
                    return Ok(false);
                };
                let Some(definition) = self.resolve_enum(source)? else {
                    return Ok(false);
                };
                let Some((index, _)) = definition.member(member_name) else {
                    return Ok(false);
                };
                // The scrutinee holds an enum member wrapper; compare
                // member-to-member, not member-to-raw-value.
                let expected = Value::EnumMember(Rc::new(EnumMemberValue {
                    def: Rc::clone(&definition),
                    index,
                }));
                Ok(strict_equal(value, &expected))
            }
            PatternProto::Array { items, rest } => {
                let sequence: Vec<Value> = match value {
                    Value::Array(array) => array.borrow().clone(),
                    Value::Str(text) => text
                        .chars()
                        .map(|character| Value::string(character.to_string()))
                        .collect(),
                    _ => return Ok(false),
                };
                if sequence.len() < items.len() {
                    return Ok(false);
                }
                if rest.is_none() && sequence.len() != items.len() {
                    return Ok(false);
                }
                for (index, child_index) in items.iter().enumerate() {
                    let child = self.pattern_at(*child_index)?;
                    let child_value = sequence[index].clone();
                    if !self.match_pattern(&child, &child_value)? {
                        return Ok(false);
                    }
                }
                if let Some(rest_slot) = rest {
                    let rest_value =
                        Value::array(sequence.get(items.len()..).unwrap_or(&[]).to_vec());
                    let frame = self.frames.last().expect("match outside a frame");
                    let cell = Rc::clone(&frame.slots[*rest_slot as usize]);
                    *cell.borrow_mut() = rest_value;
                    let frame = self.frames.last_mut().expect("match outside a frame");
                    frame.slot_top = frame.slot_top.max(*rest_slot + 1);
                }
                Ok(true)
            }
            PatternProto::Object { fields, rest } => {
                let source: ObjectMap = match value {
                    Value::Object(map) => map.borrow().clone(),
                    Value::Instance(instance) => instance.fields.borrow().clone(),
                    _ => return Ok(false),
                };
                let mut excluded: Vec<ObjectKey> = Vec::new();
                for (name, child_index) in fields {
                    excluded.push(ObjectKey::Str(Rc::from(name.as_str())));
                    if let Some(numeric) = numeric_pattern_key(name) {
                        excluded.push(numeric);
                    }
                    let Some(child_value) = object_pattern_value(&source, name) else {
                        return Ok(false);
                    };
                    let child = self.pattern_at(*child_index)?;
                    if !self.match_pattern(&child, &child_value)? {
                        return Ok(false);
                    }
                }
                if let Some(rest_slot) = rest {
                    let mut remaining = ObjectMap::new();
                    for (key, entry_value) in source.iter() {
                        if !excluded
                            .iter()
                            .any(|excluded_key| keys_match(excluded_key, key))
                        {
                            remaining.set(key.clone(), entry_value.clone());
                        }
                    }
                    let frame = self.frames.last().expect("match outside a frame");
                    let cell = Rc::clone(&frame.slots[*rest_slot as usize]);
                    *cell.borrow_mut() = Value::object(remaining);
                    let frame = self.frames.last_mut().expect("match outside a frame");
                    frame.slot_top = frame.slot_top.max(*rest_slot + 1);
                }
                Ok(true)
            }
            PatternProto::Or(alternatives) => {
                for index in alternatives {
                    let child = self.pattern_at(*index)?;
                    if self.match_pattern(&child, value)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            // Defaults never match in a match arm (the reference's
            // `_match_pattern` has no default branch).
            PatternProto::Default { .. } => Ok(false),
        }
    }

    fn destructure(&mut self, pattern: &PatternProto, value: &Value) -> Result<(), Unwind> {
        match pattern {
            PatternProto::Default {
                pattern,
                default_proto,
            } => {
                let selected = if matches!(value, Value::Null) {
                    let frame = self.frames.last().expect("destructure outside a frame");
                    let proto = Rc::clone(&frame.closure.proto.protos[*default_proto as usize]);
                    let closure = self.make_closure(proto);
                    self.call_and_wait(closure, Vec::new(), HiddenFill::default())?
                } else {
                    value.clone()
                };
                let child = self.pattern_at(*pattern)?;
                self.destructure(&child, &selected)
            }
            PatternProto::Binding(slot) => {
                let frame = self.frames.last().expect("destructure outside a frame");
                let cell = frame.slots.get(*slot as usize).cloned().ok_or_else(|| {
                    self.fail_raw(XError::runtime(format!("invalid slot {slot}")))
                })?;
                let named = frame
                    .closure
                    .proto
                    .slot_names
                    .get(*slot as usize)
                    .is_some_and(|name| !name.is_empty());
                if named && !matches!(*cell.borrow(), Value::Unbound) {
                    let name = self.slot_name(*slot);
                    return Err(self.fail_raw(XError::runtime(format!(
                        "'{name}' is already declared in this scope"
                    ))));
                }
                *cell.borrow_mut() = value.clone();
                let frame = self.frames.last_mut().expect("destructure outside a frame");
                frame.slot_top = frame.slot_top.max(*slot + 1);
                Ok(())
            }
            PatternProto::Array { items, rest } => {
                let sequence: Vec<Value> = match value {
                    Value::Array(array) => array.borrow().clone(),
                    Value::Str(text) => text
                        .chars()
                        .map(|character| Value::string(character.to_string()))
                        .collect(),
                    _ => {
                        return Err(self.fail(XError::runtime(
                            "Array destructuring requires an array-like value",
                        )));
                    }
                };
                for (index, child_index) in items.iter().enumerate() {
                    let child_value = sequence.get(index).cloned().unwrap_or(Value::Null);
                    let child = self.pattern_at(*child_index)?;
                    self.destructure(&child, &child_value)?;
                }
                if let Some(rest_slot) = rest {
                    let rest_value =
                        Value::array(sequence.get(items.len()..).unwrap_or(&[]).to_vec());
                    self.bind_destructure_slot(*rest_slot, rest_value)?;
                }
                Ok(())
            }
            PatternProto::Object { fields, rest } => {
                let source: ObjectMap = match value {
                    Value::Object(map) => map.borrow().clone(),
                    Value::Instance(instance) => instance.fields.borrow().clone(),
                    _ => {
                        return Err(self.fail(XError::runtime(
                            "Object destructuring requires an object value",
                        )));
                    }
                };
                let mut excluded: Vec<ObjectKey> = Vec::new();
                for (name, child_index) in fields {
                    excluded.push(ObjectKey::Str(Rc::from(name.as_str())));
                    if let Some(numeric) = numeric_pattern_key(name) {
                        excluded.push(numeric);
                    }
                    let child_value = object_pattern_value(&source, name).unwrap_or(Value::Null);
                    let child = self.pattern_at(*child_index)?;
                    self.destructure(&child, &child_value)?;
                }
                if let Some(rest_slot) = rest {
                    let mut remaining = ObjectMap::new();
                    for (key, entry_value) in source.iter() {
                        if !excluded
                            .iter()
                            .any(|excluded_key| keys_match(excluded_key, key))
                        {
                            remaining.set(key.clone(), entry_value.clone());
                        }
                    }
                    self.bind_destructure_slot(*rest_slot, Value::object(remaining))?;
                }
                Ok(())
            }
            PatternProto::Wildcard
            | PatternProto::Literal(_)
            | PatternProto::Undefined
            | PatternProto::Enum { .. }
            | PatternProto::Or(_) => {
                Err(self.fail(XError::runtime("Unsupported destructuring pattern")))
            }
        }
    }

    fn bind_destructure_slot(&mut self, slot: u16, value: Value) -> Result<(), Unwind> {
        let frame = self.frames.last().expect("destructure outside a frame");
        let cell = frame
            .slots
            .get(slot as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime(format!("invalid slot {slot}"))))?;
        let named = frame
            .closure
            .proto
            .slot_names
            .get(slot as usize)
            .is_some_and(|name| !name.is_empty());
        if named && !matches!(*cell.borrow(), Value::Unbound) {
            let name = self.slot_name(slot);
            return Err(self.fail_raw(XError::runtime(format!(
                "'{name}' is already declared in this scope"
            ))));
        }
        *cell.borrow_mut() = value;
        let frame = self.frames.last_mut().expect("destructure outside a frame");
        frame.slot_top = frame.slot_top.max(slot + 1);
        Ok(())
    }

    fn pattern_at(&self, index: u32) -> Result<PatternProto, Unwind> {
        let frame = self.frames.last().expect("pattern outside a frame");
        frame
            .closure
            .proto
            .patterns
            .get(index as usize)
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime("invalid pattern index")))
    }

    fn resolve_enum(&mut self, source: &PatternSource) -> Result<Option<Rc<EnumDef>>, Unwind> {
        let value = match source {
            PatternSource::Global(index) => {
                let frame = self.frames.last().expect("resolve outside a frame");
                let name = frame.closure.proto.names[*index as usize].clone();
                match self.lookup_global(&name) {
                    Some(value) => value,
                    None => return Ok(None),
                }
            }
            PatternSource::Path(steps) => {
                let names: Vec<String> = {
                    let frame = self.frames.last().expect("resolve outside a frame");
                    steps
                        .iter()
                        .map(|step| frame.closure.proto.names[*step as usize].clone())
                        .collect()
                };
                let Some(mut current) = self.lookup_global(&names[0]) else {
                    return Ok(None);
                };
                for name in &names[1..] {
                    current = match self.get_member(&current, name, None) {
                        Ok(value) => value,
                        Err(_) => return Ok(None),
                    };
                }
                current
            }
            PatternSource::Local(slot, fallbacks) => match self.read_slot_or(*slot, fallbacks) {
                Ok(value) => value,
                Err(_) => return Ok(None),
            },
            PatternSource::Upvalue(slot, fallbacks) => match self.read_upvalue_or(*slot, fallbacks)
            {
                Ok(value) => value,
                Err(_) => return Ok(None),
            },
        };
        Ok(match value {
            Value::Enum(definition) => Some(definition),
            _ => None,
        })
    }

    // ── helpers ─────────────────────────────────────────────────────────

    fn pop(&mut self) -> Result<Value, Unwind> {
        self.stack
            .pop()
            .ok_or_else(|| self.fail_raw(XError::runtime("stack underflow")))
    }

    /// Copy the stack top without consuming it (the write ops leave the
    /// value in place so assignment works as an expression).
    fn peek(&self) -> Result<Value, Unwind> {
        self.stack
            .last()
            .cloned()
            .ok_or_else(|| self.fail_raw(XError::runtime("stack underflow")))
    }

    fn binary_op(&mut self, op: fn(&Value, &Value) -> Result<Value, XError>) -> Result<(), Unwind> {
        let right = self.pop()?;
        let left = self.pop()?;
        let result = op(&left, &right).map_err(|error| self.fail(error))?;
        self.stack.push(result);
        Ok(())
    }

    fn compound_op(
        &mut self,
        op: fn(&Value, &Value) -> Result<Value, XError>,
    ) -> Result<(), Unwind> {
        // Stack: [value, old] → [new].
        let old = self.pop()?;
        let value = self.pop()?;
        let result = op(&old, &value).map_err(|error| self.fail(error))?;
        self.stack.push(result);
        Ok(())
    }

    fn compare_op(&mut self, operator: &str) -> Result<(), Unwind> {
        let right = self.pop()?;
        let left = self.pop()?;
        let result = compare(operator, &left, &right).map_err(|error| self.fail(error))?;
        self.stack.push(Value::Bool(result));
        Ok(())
    }

    fn make_closure(&self, proto: Rc<FunctionProto>) -> Rc<Closure> {
        let frame = self.frames.last().expect("make_closure outside a frame");
        let mut upvalues = Vec::with_capacity(proto.upvalues.len());
        for desc in &proto.upvalues {
            let cell = match desc {
                crate::bytecode::UpvalueDesc::Local { index, .. } => {
                    Rc::clone(&frame.slots[*index as usize])
                }
                crate::bytecode::UpvalueDesc::Upvalue { index, .. } => {
                    Rc::clone(&frame.closure.upvalues[*index as usize])
                }
            };
            upvalues.push(cell);
        }
        Rc::new(Closure {
            proto,
            upvalues,
            bound_this: frame.closure.bound_this.clone(),
            parent_class: frame.closure.parent_class.clone(),
            trace: Cell::new(frame.closure.trace.get()),
        })
    }

    // ── AutoMain ────────────────────────────────────────────────────────

    fn auto_main(&mut self) -> Result<(), Unwind> {
        if self.main_called {
            self.stack.push(Value::Null);
            return Ok(());
        }
        let Some(main) = self.globals.get("main").cloned() else {
            self.stack.push(Value::Null);
            return Ok(());
        };
        let candidates: Vec<Value> = match main {
            Value::Function(closure) => vec![Value::Function(closure)],
            Value::Overloaded(group) => group.functions().clone(),
            _ => Vec::new(),
        };
        let valid: Vec<Value> = candidates
            .into_iter()
            .filter(|candidate| match candidate {
                Value::Function(closure) => {
                    let params = closure.proto.params.len();
                    params == 0 || params == 1
                }
                _ => false,
            })
            .collect();
        if valid.is_empty() {
            return Err(self.fail(XError::runtime(
                "main may accept zero parameters or one string[] parameter",
            )));
        }
        if valid.len() > 1 {
            return Err(self.fail(XError::runtime("Program declares multiple main functions")));
        }
        let selected = valid.into_iter().next().expect("one valid main");
        let Value::Function(closure) = selected else {
            return Err(self.fail(XError::runtime(
                "main may accept zero parameters or one string[] parameter",
            )));
        };
        self.main_called = true;
        let args = if closure.proto.params.len() == 1 {
            let args = self.read_global("args")?;
            vec![args]
        } else {
            Vec::new()
        };
        let result = self.call_and_wait(closure, args, HiddenFill::default())?;
        self.stack.push(result);
        Ok(())
    }
}

// ── free helpers ───────────────────────────────────────────────────────

/// Whether a bound closure is a constructor invocation (proto name equals
/// the owning class name).
fn is_constructor_closure(closure: &Closure) -> bool {
    match &closure.parent_class {
        Some(class) => class.name == closure.proto.name,
        None => false,
    }
}

fn constant_value(constant: &Constant) -> Value {
    match constant {
        Constant::Null => Value::Null,
        Constant::Int(number) => Value::Int(*number),
        Constant::Float(number) => Value::Float(*number),
        Constant::Str(text) => Value::string(text.clone()),
        Constant::Bool(flag) => Value::Bool(*flag),
    }
}

/// The text of constant `index` (always a string for compiler-synthesised
/// messages); out-of-range indices render instead of panicking.
fn constant_text(constants: &[Constant], index: u32) -> String {
    match constants.get(index as usize) {
        Some(Constant::Str(text)) => text.clone(),
        Some(other) => stringify(&constant_value(other)),
        None => format!("<bad constant {index}>"),
    }
}

fn slot_from_first(fallbacks: &[Fallback]) -> u16 {
    match fallbacks.first() {
        Some(Fallback::Local(slot)) => *slot,
        Some(Fallback::Upvalue(slot)) => *slot,
        _ => 0,
    }
}

/// Wrap several same-name functions into one overload value.
fn wrap_overloads(name: &str, functions: Vec<Value>) -> Value {
    Value::Overloaded(Rc::new(OverloadGroup {
        name: Rc::from(name),
        functions: RefCell::new(functions),
    }))
}

/// Count-based overload selection (v1: no type scoring — more than one
/// count match is ambiguous, exactly like unannotated Python overloads).
fn select_overload(name: &str, functions: &[Value], args: &[Value]) -> Result<Value, XError> {
    let accepts = |function: &Value| -> Option<(bool, usize)> {
        match function {
            Value::Function(closure) => {
                let proto = &closure.proto;
                let has_rest = proto.rest_param.is_some();
                let required = proto.required_arity as usize;
                let params = proto.params.len();
                let argc = args.len();
                if has_rest {
                    Some((argc >= required, params))
                } else {
                    Some((required <= argc && argc <= params, params))
                }
            }
            _ => None,
        }
    };
    let mut matches = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    for function in functions {
        if let Some((ok, params)) = accepts(function) {
            if !counts.contains(&params) {
                counts.push(params);
            }
            if ok {
                matches.push(function.clone());
            }
        }
    }
    if matches.is_empty() {
        counts.sort_unstable();
        let expected = counts
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(XError::runtime(format!(
            "No overload of '{name}' accepts {} argument(s); available argument counts: {expected}",
            args.len()
        )));
    }
    if functions.len() == 1 {
        return Ok(matches.into_iter().next().expect("one overload match"));
    }
    let mut scored: Vec<(u32, Value)> = Vec::new();
    for function in matches {
        let Value::Function(closure) = &function else {
            continue;
        };
        let proto = &closure.proto;
        let mut score = 0u32;
        let mut compatible = true;
        for (index, parameter_type) in proto.param_types.iter().enumerate() {
            if proto.rest_param == Some(index as u16) {
                for argument in args.iter().skip(index) {
                    if let Some(points) = type_match_score(parameter_type.as_deref(), argument) {
                        score += points;
                    } else {
                        compatible = false;
                        break;
                    }
                }
                break;
            }
            let Some(argument) = args.get(index) else {
                continue;
            };
            if let Some(points) = type_match_score(parameter_type.as_deref(), argument) {
                score += points;
            } else {
                compatible = false;
                break;
            }
        }
        if compatible {
            scored.push((score, function));
        }
    }
    if scored.is_empty() {
        return Err(XError::runtime(format!(
            "No overload of '{name}' matches the supplied argument types"
        )));
    }
    let highest = scored.iter().map(|(score, _)| *score).max().unwrap_or(0);
    let mut best = scored
        .into_iter()
        .filter(|(score, _)| *score == highest)
        .map(|(_, function)| function);
    let selected = best.next().expect("one best overload");
    if best.next().is_some() {
        return Err(XError::runtime(format!(
            "Call to overloaded '{name}' is ambiguous for the supplied argument types"
        )));
    }
    Ok(selected)
}

enum TypeCheckFailure {
    Value(String),
    ArrayItem(String),
}

impl TypeCheckFailure {
    fn actual(&self) -> &str {
        match self {
            Self::Value(actual) | Self::ArrayItem(actual) => actual,
        }
    }
}

/// Whether `class` is `base` or inherits/implements it (walking parents
/// and every `implements` list along the way).
fn class_satisfies(class: &Rc<ClassValue>, base: &str) -> bool {
    let mut cursor = Some(Rc::clone(class));
    while let Some(current) = cursor {
        if current.name == base {
            return true;
        }
        for implemented in &current.implemented_types {
            let name = implemented
                .split('<')
                .next()
                .unwrap_or(implemented)
                .rsplit('.')
                .next()
                .unwrap_or(implemented);
            if name == base {
                return true;
            }
        }
        cursor = current.parent.clone();
    }
    false
}

/// Strict runtime annotation check used outside the static type checker.
/// Returns the element type when `value` is a typed array.
fn check_runtime_type(
    value: &Value,
    type_name: &str,
    generics: &[String],
    aliases: &HashMap<String, String>,
) -> Result<Option<String>, TypeCheckFailure> {
    if type_name == "var" || type_name.eq_ignore_ascii_case("any") {
        return Ok(None);
    }
    if let Some(inner) = type_name.strip_suffix('?') {
        if matches!(value, Value::Null | Value::Undefined) {
            return Ok(None);
        }
        return check_runtime_type(value, inner, generics, aliases);
    }
    if type_name.contains('|') {
        for part in type_name.split('|') {
            if check_runtime_type(value, part.trim(), generics, aliases).is_ok() {
                return Ok(None);
            }
        }
        return Err(TypeCheckFailure::Value(value_type_name(value)));
    }
    if let Some(element_type) = type_name.strip_suffix("[]") {
        let Value::Array(items) = value else {
            return Err(TypeCheckFailure::Value(value_type_name(value)));
        };
        for item in items.borrow().iter() {
            if check_runtime_type(item, element_type, generics, aliases).is_err() {
                return Err(TypeCheckFailure::ArrayItem(value_type_name(item)));
            }
        }
        return Ok(Some(element_type.to_string()));
    }
    if type_name.starts_with("object<") || type_name.eq_ignore_ascii_case("object") {
        return Ok(None);
    }
    if type_name.eq_ignore_ascii_case("function") {
        return if matches!(
            value,
            Value::Function(_) | Value::Overloaded(_) | Value::Native(_)
        ) {
            Ok(None)
        } else {
            Err(TypeCheckFailure::Value(value_type_name(value)))
        };
    }
    let matches = match type_name {
        "integer" | "int" | "byte" => matches!(value, Value::Int(_)),
        "float" | "double" | "number" => matches!(value, Value::Float(_) | Value::Int(_)),
        "boolean" | "bool" => matches!(value, Value::Bool(_)),
        "string" | "char" => matches!(value, Value::Str(_)),
        "null" => matches!(value, Value::Null),
        "undefined" => matches!(value, Value::Undefined),
        _ => {
            let base = type_name
                .split('<')
                .next()
                .unwrap_or(type_name)
                .rsplit('.')
                .next()
                .unwrap_or(type_name);
            if generics.iter().any(|parameter| parameter == base) {
                return Ok(None);
            }
            let base = aliases.get(base).map_or(base, String::as_str);
            match value {
                Value::Instance(instance) => class_satisfies(&instance.class, base),
                Value::EnumMember(member) => member.def.name == base,
                Value::Class(class) => class.name == base,
                // Builtin collections (`LinkedList`, `HashMap`, …) and
                // other host objects do not have a ClassValue identity.
                Value::Object(_)
                | Value::Enum(_)
                | Value::Namespace(_)
                | Value::Collection(_)
                | Value::CollectionClass(_)
                | Value::ThreadHandle(_)
                | Value::LockHandle(_)
                | Value::Promise(_)
                | Value::Range(_, _, _)
                | Value::Iterator(_)
                | Value::Exception(_)
                | Value::Super(_) => true,
                _ => false,
            }
        }
    };
    if matches {
        Ok(None)
    } else {
        Err(TypeCheckFailure::Value(value_type_name(value)))
    }
}

/// Reference-compatible overload score for one argument against one
/// parameter annotation. `None` means incompatible; higher scores are
/// more specific.
fn type_match_score(type_name: Option<&str>, value: &Value) -> Option<u32> {
    let Some(type_name) = type_name else {
        return Some(0);
    };
    if type_name == "var" {
        return Some(0);
    }
    if type_name.eq_ignore_ascii_case("any") {
        return Some(1);
    }
    if let Some(inner) = type_name.strip_suffix('?') {
        if matches!(value, Value::Null | Value::Undefined) {
            return Some(3);
        }
        return type_match_score(Some(inner), value);
    }
    if type_name.contains('|') {
        let mut best = None;
        for part in type_name.split('|') {
            if let Some(score) = type_match_score(Some(part.trim()), value) {
                best = Some(best.map_or(score, |current: u32| current.max(score)));
            }
        }
        return best;
    }
    if matches!(value, Value::Undefined) {
        return matches!(type_name, "undefined" | "Object" | "object").then_some(1);
    }
    if matches!(value, Value::Null) {
        return matches!(type_name, "null" | "Object" | "object").then_some(1);
    }
    if let Some(element_type) = type_name.strip_suffix("[]") {
        let Value::Array(items) = value else {
            return None;
        };
        for item in items.borrow().iter() {
            type_match_score(Some(element_type), item)?;
        }
        return Some(3);
    }
    if type_name.starts_with("object<") {
        return matches!(
            value,
            Value::Object(_) | Value::Instance(_) | Value::Class(_) | Value::Enum(_)
        )
        .then_some(3);
    }
    if type_name.eq_ignore_ascii_case("function") {
        return matches!(
            value,
            Value::Function(_) | Value::Overloaded(_) | Value::Native(_)
        )
        .then_some(3);
    }
    match type_name {
        "integer" | "int" | "byte" => matches!(value, Value::Int(_)).then_some(3),
        "float" | "double" => match value {
            Value::Float(_) => Some(3),
            Value::Int(_) => Some(2),
            _ => None,
        },
        "boolean" => matches!(value, Value::Bool(_)).then_some(3),
        "string" | "char" => matches!(value, Value::Str(_)).then_some(3),
        "object" | "Object" => Some(1),
        _ => {
            let base = type_name.rsplit('.').next().unwrap_or(type_name);
            match value {
                Value::Instance(instance) => {
                    let mut cursor = Some(Rc::clone(&instance.class));
                    while let Some(class) = cursor {
                        if class.name == base {
                            return Some(3);
                        }
                        cursor = class.parent.clone();
                    }
                    None
                }
                Value::EnumMember(member) if member.def.name == base => Some(3),
                Value::Class(class) if class.name == base => Some(3),
                _ => Some(0),
            }
        }
    }
}

/// Convert aFail into a thrown exception value at a try/finally boundary
/// (the reference wraps `RuntimeErrorX` when a `try` statement sees it).
fn convert_at_try(unwind: Unwind) -> Unwind {
    match unwind {
        // `SystemExit` is a `BaseException` in the reference: `finally`
        // blocks run, but the unwind stays typed so the host can turn it
        // into the process exit code instead of an uncaught exception.
        Unwind::Fail(error) if error.exception_name == "SystemExit" => Unwind::Fail(error),
        Unwind::Fail(error) => {
            let location = error.location.clone().unwrap_or(Location {
                source_name: None,
                line: 0,
                column: 0,
                end_line: None,
                end_column: None,
            });
            let value = exception_from_error(&error);
            Unwind::Throw { value, location }
        }
        Unwind::Throw { .. } => unwind,
    }
}

/// The reference stamps `stack` with the throw site the first time a
/// throwable value passes through `try` — only while `stack` is falsy,
/// so a rethrow keeps the original location (`ThrownValue` stamping in
/// `_execute_try`).
fn stamp_throw_stack(value: Value, location: &Location) -> Value {
    match value {
        Value::Exception(exception) => {
            let current = exception.stack.borrow().clone();
            if current.as_deref().is_none_or(str::is_empty) {
                *exception.stack.borrow_mut() = Some(location.source_stack());
            }
            Value::Exception(exception)
        }
        Value::Instance(instance) if is_throwable_instance(&instance.class) => {
            let key = ObjectKey::Str(Rc::from("stack"));
            let unstamped = match instance.fields.borrow().get(&key) {
                None => true,
                Some(stored) => !is_truthy(stored),
            };
            if unstamped {
                instance
                    .fields
                    .borrow_mut()
                    .set(key, Value::string(location.source_stack()));
            }
            Value::Instance(instance)
        }
        other => other,
    }
}

fn exception_from_error(error: &XError) -> Value {
    let exception = ExceptionValue::new(error.exception_name.clone(), error.message.clone());
    *exception.stack.borrow_mut() = error
        .location
        .as_ref()
        .map(crate::runtime::Location::source_stack);
    Value::Exception(Rc::new(exception))
}

/// `catch`-clause matching (the reference's `_exception_matches`).
fn exception_matches(value: &Value, types: Option<&str>) -> bool {
    let Some(types) = types else {
        return true;
    };
    let requested: Vec<&str> = types
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.rsplit('.').next().unwrap_or(part))
        .collect();
    if requested.is_empty() {
        return true;
    }
    if let Value::Exception(exception) = value {
        let mut current = Some(exception.name.as_str());
        while let Some(name) = current {
            if requested.contains(&name) {
                return true;
            }
            current = EXCEPTION_PARENTS
                .iter()
                .find(|(child, _)| *child == name)
                .map(|(_, parent)| *parent);
        }
        false
    } else {
        if requested.contains(&"Throwable") {
            return true;
        }
        if let Value::Instance(instance) = value {
            let mut current = Some(Rc::clone(&instance.class));
            while let Some(class) = current {
                if requested.iter().any(|wanted| *wanted == class.name) {
                    return true;
                }
                current = class.parent.clone();
            }
        }
        false
    }
}

fn member_noun(visibility: Visibility, is_static: bool) -> &'static str {
    match visibility {
        Visibility::Private => "private field",
        Visibility::Protected => "protected field",
        Visibility::Public if is_static => "static field",
        Visibility::Public => "property",
    }
}

fn visibility_noun(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Private => "private",
        Visibility::Protected => "protected",
        Visibility::Public => "public",
    }
}

fn find_field_owner(
    class: &Rc<ClassValue>,
    name: &str,
    is_static: bool,
) -> Option<(Rc<ClassValue>, Rc<FieldBinding>)> {
    let mut cursor = Some(Rc::clone(class));
    while let Some(current) = cursor {
        let found = current
            .fields
            .borrow()
            .iter()
            .find(|field| field.name.as_ref() == name && field.is_static == is_static)
            .cloned();
        if let Some(field) = found {
            return Some((current, field));
        }
        cursor = current.parent.clone();
    }
    None
}

fn type_error_for_array_element(value: &Value) -> XError {
    // Defensive: array literals only ever build on an array base.
    XError::typed(
        format!(
            "Cannot append to {}: array operations require an array",
            type_of(value)
        ),
        "TypeException",
    )
}

/// The integer payload of an index expression. The reference rejects
/// every other index type — booleans included — before any range check.
fn integer_index(index: &Value) -> Result<i64, XError> {
    match index {
        Value::Int(offset) => Ok(*offset),
        _ => Err(XError::typed(
            format!(
                "Cannot access index {}: index must be an integer",
                stringify(index)
            ),
            "IndexOutOfBoundsException",
        )),
    }
}

/// A non-negative slot for `offset` within `length`, or `None` when the
/// (possibly negative) index falls outside the container.
fn normalize_offset(offset: i64, length: usize) -> Option<usize> {
    let normalized = if offset < 0 {
        length as i64 + offset
    } else {
        offset
    };
    if normalized < 0 || normalized as usize >= length {
        None
    } else {
        Some(normalized as usize)
    }
}

fn update_value(old: &Value, delta: i8) -> Result<Value, XError> {
    let label = if delta >= 0 { "++" } else { "--" };
    let step = if delta >= 0 { 1i64 } else { -1i64 };
    match old {
        Value::Int(number) => number.checked_add(step).map(Value::Int).ok_or_else(|| {
            XError::typed(format!("Invalid operands for '{label}'"), "TypeException")
        }),
        Value::Float(number) => Ok(Value::Float(*number + step as f64)),
        Value::Bool(flag) => Ok(Value::Int(i64::from(*flag) + step)),
        _ => Err(XError::typed(
            format!("Invalid operands for '{label}'"),
            "TypeException",
        )),
    }
}

fn make_iterator(value: Value, mode: u8) -> Result<IteratorState, XError> {
    // Instances iterate like their data: `in` mode walks keys of a
    // dict-backed instance, `of` mode prefers a PriorityQueue's heap.
    let value = match value {
        Value::Collection(collection) => {
            let inner = collection.data.borrow().clone();
            if mode == 0 {
                if let Value::Object(map) = &inner {
                    let heap_key = ObjectKey::Str(Rc::from("heap"));
                    let heap = {
                        let borrowed = map.borrow();
                        if borrowed.contains(&heap_key) {
                            borrowed.get(&heap_key).cloned()
                        } else {
                            None
                        }
                    };
                    if let Some(Value::Array(items)) = heap {
                        return Ok(IteratorState::Array { items, index: 0 });
                    }
                }
            }
            inner
        }
        other => other,
    };
    match (mode, value) {
        (0, Value::Array(items)) => Ok(IteratorState::Array { items, index: 0 }),
        (0, Value::Str(text)) => Ok(IteratorState::Sequence {
            values: text
                .chars()
                .map(|character| Value::string(character.to_string()))
                .collect(),
            index: 0,
        }),
        (0, Value::Range(current, stop, step)) => Ok(IteratorState::Range {
            current,
            stop,
            step,
        }),
        (0, Value::Object(map)) => Ok(IteratorState::Sequence {
            values: map
                .borrow()
                .keys()
                .map(|key| match key {
                    ObjectKey::Str(text) => Value::Str(Rc::clone(text)),
                    ObjectKey::Int(number) => Value::Int(*number),
                    ObjectKey::Float(number) => Value::Float(*number),
                    ObjectKey::Bool(flag) => Value::Bool(*flag),
                })
                .collect(),
            index: 0,
        }),
        (1, Value::Object(map)) => Ok(IteratorState::Sequence {
            values: map
                .borrow()
                .keys()
                .map(|key| match key {
                    ObjectKey::Str(text) => Value::Str(Rc::clone(text)),
                    ObjectKey::Int(number) => Value::Int(*number),
                    ObjectKey::Float(number) => Value::Float(*number),
                    ObjectKey::Bool(flag) => Value::Bool(*flag),
                })
                .collect(),
            index: 0,
        }),
        (1, Value::Instance(instance)) => Ok(IteratorState::Sequence {
            values: instance
                .fields
                .borrow()
                .keys()
                .map(|key| match key {
                    ObjectKey::Str(text) => Value::Str(Rc::clone(text)),
                    ObjectKey::Int(number) => Value::Int(*number),
                    ObjectKey::Float(number) => Value::Float(*number),
                    ObjectKey::Bool(flag) => Value::Bool(*flag),
                })
                .collect(),
            index: 0,
        }),
        (1, Value::Array(items)) => Ok(IteratorState::Array { items, index: 0 }),
        (1, Value::Str(text)) => Ok(IteratorState::Sequence {
            values: text
                .chars()
                .map(|character| Value::string(character.to_string()))
                .collect(),
            index: 0,
        }),
        (1, Value::Range(current, stop, step)) => Ok(IteratorState::Range {
            current,
            stop,
            step,
        }),
        (0, other) => Err(XError::typed(
            format!("Value in for loop is not iterable: {}", type_of(&other)),
            "TypeException",
        )),
        (_, other) => Err(XError::runtime(format!(
            "for-in requires an object or iterable value, got {}",
            type_of(&other)
        ))),
    }
}

fn iterator_has_next(iterator: &Rc<RefCell<IteratorState>>) -> bool {
    let state = iterator.borrow();
    match &*state {
        IteratorState::Array { items, index } => *index < items.borrow().len(),
        IteratorState::Sequence { values, index } => *index < values.len(),
        IteratorState::Range {
            current,
            stop,
            step,
        } => match (*step).cmp(&0) {
            Ordering::Greater => current < stop,
            Ordering::Less => current > stop,
            Ordering::Equal => false,
        },
    }
}

fn iterator_next(iterator: &Rc<RefCell<IteratorState>>) -> Option<Value> {
    let mut state = iterator.borrow_mut();
    match &mut *state {
        IteratorState::Array { items, index } => {
            let len = items.borrow().len();
            if *index >= len {
                return None;
            }
            let value = items.borrow().get(*index).cloned()?;
            *index += 1;
            Some(value)
        }
        IteratorState::Sequence { values, index } => {
            if *index >= values.len() {
                return None;
            }
            let value = values[*index].clone();
            *index += 1;
            Some(value)
        }
        IteratorState::Range {
            current,
            stop,
            step,
        } => {
            let in_range = match (*step).cmp(&0) {
                Ordering::Greater => current < stop,
                Ordering::Less => current > stop,
                Ordering::Equal => false,
            };
            if !in_range {
                return None;
            }
            let value = Value::Int(*current);
            *current += *step;
            Some(value)
        }
    }
}

/// Decimal/float pattern names also match numeric object keys.
fn numeric_pattern_key(name: &str) -> Option<ObjectKey> {
    if !name.is_ascii() {
        return None;
    }
    if name.is_empty() {
        return None;
    }
    if name.chars().all(|c| c.is_ascii_digit()) {
        return name.parse::<i64>().ok().map(ObjectKey::Int);
    }
    let parts: Vec<&str> = name.split('.').collect();
    if parts.len() == 2
        && !parts[0].is_empty()
        && !parts[1].is_empty()
        && parts
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_digit()))
    {
        return name.parse::<f64>().ok().map(ObjectKey::Float);
    }
    None
}

fn object_pattern_value(source: &ObjectMap, name: &str) -> Option<Value> {
    let key = ObjectKey::Str(Rc::from(name));
    if let Some(value) = source.get(&key) {
        return Some(value.clone());
    }
    let numeric = numeric_pattern_key(name)?;
    source.get(&numeric).cloned()
}

fn keys_match(left: &ObjectKey, right: &ObjectKey) -> bool {
    match (left, right) {
        (ObjectKey::Str(a), ObjectKey::Str(b)) => a == b,
        (ObjectKey::Int(a), ObjectKey::Int(b)) => a == b,
        (ObjectKey::Float(a), ObjectKey::Float(b)) => a == b,
        (ObjectKey::Bool(a), ObjectKey::Bool(b)) => a == b,
        (ObjectKey::Int(a), ObjectKey::Float(b)) | (ObjectKey::Float(b), ObjectKey::Int(a)) => {
            (*a as f64) == *b
        }
        _ => false,
    }
}

/// Bound receiver for the eight array methods that call back into the VM.
///
/// The display name follows the reference's `Array.{name}` builtins. The
/// `func` stub is defensive: `call_value`, `construct_value`, and
/// [`Vm::call_callback`] intercept `array_method` before it can run.
fn bound_array_vm_method(
    items: &Rc<RefCell<Vec<Value>>>,
    name: &str,
    kind: ArrayMethodKind,
) -> Value {
    let display = format!("Array.{name}");
    let stub = display.clone();
    let mut native = Native::new(display, move |_, _| {
        Err(XError::runtime(format!("{stub} is not callable")))
    });
    native.array_method = Some(ArrayMethodBinding {
        kind,
        items: Rc::clone(items),
    });
    Value::Native(Rc::new(native))
}

/// [`ArrayMethodKind`] for the eight callback-driven array methods a
/// `LinkedList` inherits from the reference's `_ARRAY_METHODS`.
fn linkedlist_array_method_kind(name: &str) -> Option<ArrayMethodKind> {
    Some(match name {
        "map" => ArrayMethodKind::Map,
        "filter" => ArrayMethodKind::Filter,
        "reduce" => ArrayMethodKind::Reduce,
        "forEach" => ArrayMethodKind::ForEach,
        "find" => ArrayMethodKind::Find,
        "some" => ArrayMethodKind::Some,
        "every" => ArrayMethodKind::Every,
        "sort" => ArrayMethodKind::Sort,
        _ => return None,
    })
}

/// Bound receiver for the twelve array methods that never re-enter the
/// VM: they capture the receiver and run as plain natives (the reference's
/// `_ARRAY_METHODS` split around the callback-driven eight).
fn bound_array_pure_method(items: &Rc<RefCell<Vec<Value>>>, name: &str) -> Option<Value> {
    type PureMethod = fn(&Rc<RefCell<Vec<Value>>>, &[Value]) -> Result<Value, XError>;
    let implementation: PureMethod = match name {
        "indexOf" => array_index_of,
        "contains" => array_contains,
        "reverse" => array_reverse,
        "slice" => array_slice,
        "concat" => array_concat,
        "join" => array_join,
        "first" => array_first,
        "last" => array_last,
        "isEmpty" => array_is_empty,
        "clear" => array_clear,
        "push" => array_push,
        "pop" => array_pop,
        _ => return None,
    };
    let captured = Rc::clone(items);
    let display = format!("Array.{name}");
    Some(make_native(&display, move |_, args| {
        implementation(&captured, &args)
    }))
}

fn array_index_of(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("Array.indexOf expects a value argument"));
    }
    let sought = &args[0];
    let found = items
        .borrow()
        .iter()
        .position(|value| strict_equal(value, sought));
    Ok(Value::Int(found.map_or(-1, |index| index as i64)))
}

fn array_contains(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("Array.contains expects a value argument"));
    }
    let sought = &args[0];
    let found = items
        .borrow()
        .iter()
        .any(|value| strict_equal(value, sought));
    Ok(Value::Bool(found))
}

fn array_reverse(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.reverse expects no arguments"));
    }
    items.borrow_mut().reverse();
    Ok(Value::Array(Rc::clone(items)))
}

fn array_slice(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() > 2 {
        return Err(XError::runtime(
            "Array.slice accepts a start and an end index",
        ));
    }
    let length = items.borrow().len() as i64;
    let start = slice_bound(args.first(), 0, length, "Array.slice")?;
    let end = slice_bound(args.get(1), length, length, "Array.slice")?;
    let taken: Vec<Value> = if end <= start {
        Vec::new()
    } else {
        items
            .borrow()
            .iter()
            .skip(start as usize)
            .take((end - start) as usize)
            .cloned()
            .collect()
    };
    Ok(Value::array(taken))
}

/// Normalize one JS-style slice bound: absent/null takes `default`,
/// negatives count from the end, and both clamp into `[0, length]`.
fn slice_bound(
    value: Option<&Value>,
    default: i64,
    length: i64,
    label: &str,
) -> Result<i64, XError> {
    match value {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Int(index)) => {
            let normalized = if *index >= 0 { *index } else { length + index };
            Ok(normalized.clamp(0, length))
        }
        Some(_) => Err(XError::runtime(format!("{label} indices must be integers"))),
    }
}

fn array_concat(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("Array.concat expects one array argument"));
    }
    let Value::Array(other) = &args[0] else {
        return Err(XError::runtime("Array.concat expects an array argument"));
    };
    let mut combined = items.borrow().clone();
    combined.extend(other.borrow().iter().cloned());
    Ok(Value::array(combined))
}

fn array_join(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() > 1 {
        return Err(XError::runtime("Array.join accepts at most one separator"));
    }
    let separator = match args.first() {
        None => ",",
        Some(Value::Str(text)) => text.as_ref(),
        Some(_) => return Err(XError::runtime("Array.join separator must be a string")),
    };
    let parts: Vec<String> = items
        .borrow()
        .iter()
        .map(|element| match element {
            Value::Null | Value::Undefined => String::new(),
            other => stringify(other),
        })
        .collect();
    Ok(Value::string(parts.join(separator)))
}

fn array_first(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.first expects no arguments"));
    }
    Ok(items.borrow().first().cloned().unwrap_or(Value::Null))
}

fn array_last(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.last expects no arguments"));
    }
    Ok(items.borrow().last().cloned().unwrap_or(Value::Null))
}

fn array_is_empty(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.isEmpty expects no arguments"));
    }
    Ok(Value::Bool(items.borrow().is_empty()))
}

fn array_clear(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.clear expects no arguments"));
    }
    items.borrow_mut().clear();
    Ok(Value::Null)
}

fn array_push(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if args.len() != 1 {
        return Err(XError::runtime("Array.push expects one value"));
    }
    items.borrow_mut().push(args[0].clone());
    Ok(Value::Null)
}

fn array_pop(items: &Rc<RefCell<Vec<Value>>>, args: &[Value]) -> Result<Value, XError> {
    if !args.is_empty() {
        return Err(XError::runtime("Array.pop expects no arguments"));
    }
    let popped = {
        let mut borrowed = items.borrow_mut();
        if borrowed.is_empty() {
            None
        } else {
            borrowed.pop()
        }
    };
    popped.ok_or_else(|| XError::runtime("Array.pop: array is empty"))
}

/// Natural ordering ported from the reference's `_natural_sort_key`:
/// numbers compare numerically, then booleans, then strings, and anything
/// else falls back to its printed form so a mixed array never fails.
fn natural_sort_cmp(left: &Value, right: &Value) -> Ordering {
    let (left_rank, right_rank) = (natural_rank(left), natural_rank(right));
    if left_rank != right_rank {
        return left_rank.cmp(&right_rank);
    }
    match (left, right) {
        // Numbers compare as floats (`float(value)` in the key).
        (Value::Int(a), Value::Int(b)) => (*a as f64)
            .partial_cmp(&(*b as f64))
            .unwrap_or(Ordering::Equal),
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b).unwrap_or(Ordering::Equal),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)).unwrap_or(Ordering::Equal),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
        // `false < true`.
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (a, b) => stringify(a).cmp(&stringify(b)),
    }
}

fn natural_rank(value: &Value) -> u8 {
    match value {
        Value::Int(_) | Value::Float(_) => 0,
        Value::Bool(_) => 1,
        Value::Str(_) => 2,
        _ => 3,
    }
}

/// Whether an overload candidate accepts `count` arguments (the
/// reference's `_accepts_argument_count`, used when a callback is an
/// overload group).
fn accepts_argument_count(function: &Value, count: usize) -> bool {
    let Value::Function(closure) = function else {
        return false;
    };
    let proto = &closure.proto;
    let required = usize::from(proto.required_arity);
    if proto.rest_param.is_some() {
        count >= required
    } else {
        required <= count && count <= usize::from(proto.arity)
    }
}

/// The reference's `_require_callback`: only functions, overload groups,
/// and builtins qualify as array-method callbacks.
fn require_callback(value: &Value, message: &str) -> Result<Value, XError> {
    match value {
        Value::Function(_) | Value::Overloaded(_) | Value::Native(_) => Ok(value.clone()),
        _ => Err(XError::runtime(message)),
    }
}

/// Member lookup on a string value: `length` plus the bound method set.
///
/// Methods capture the receiver (like the `add` binding) because a
/// native call receives only the explicit arguments — `s.trim()` arrives
/// as `trim()` with no `self`.
fn string_member(text: &Rc<str>, name: &str) -> Option<Value> {
    let owned: Rc<str> = Rc::clone(text);
    let method = |method_name: &'static str,
                  func: fn(Rc<str>, Vec<Value>) -> Result<Value, XError>| {
        let captured = Rc::clone(&owned);
        make_native(method_name, move |_, args| func(Rc::clone(&captured), args))
    };
    let value = match name {
        "length" => return Some(Value::Int(owned.chars().count() as i64)),
        "toString" | "valueOf" => method("toString", |text, _| Ok(Value::string(text.as_ref()))),
        "toUpperCase" => method("toUpperCase", |text, args| {
            expect_arity("toUpperCase", &args, 0)?;
            Ok(Value::string(text.to_uppercase()))
        }),
        "toLowerCase" => method("toLowerCase", |text, args| {
            expect_arity("toLowerCase", &args, 0)?;
            Ok(Value::string(text.to_lowercase()))
        }),
        "trim" | "strip" => method("trim", |text, args| {
            expect_arity("trim", &args, 0)?;
            Ok(Value::string(text.trim()))
        }),
        "stripLeading" => method("stripLeading", |text, args| {
            expect_arity("stripLeading", &args, 0)?;
            Ok(Value::string(text.trim_start()))
        }),
        "stripTrailing" => method("stripTrailing", |text, args| {
            expect_arity("stripTrailing", &args, 0)?;
            Ok(Value::string(text.trim_end()))
        }),
        "isEmpty" => method("isEmpty", |text, args| {
            expect_arity("isEmpty", &args, 0)?;
            Ok(Value::Bool(text.is_empty()))
        }),
        "isBlank" => method("isBlank", |text, args| {
            expect_arity("isBlank", &args, 0)?;
            Ok(Value::Bool(text.trim().is_empty()))
        }),
        "startsWith" => method("startsWith", |text, args| {
            let prefix = string_arg("startsWith", &args, 0)?;
            Ok(Value::Bool(text.starts_with(prefix)))
        }),
        "endsWith" => method("endsWith", |text, args| {
            let suffix = string_arg("endsWith", &args, 0)?;
            Ok(Value::Bool(text.ends_with(suffix)))
        }),
        "contains" => method("contains", |text, args| {
            let part = string_arg("contains", &args, 0)?;
            Ok(Value::Bool(text.contains(part)))
        }),
        "includes" => method("includes", |text, args| {
            let part = string_arg("includes", &args, 0)?;
            Ok(Value::Bool(text.contains(part)))
        }),
        "indexOf" => method("indexOf", |text, args| {
            let part = string_arg("indexOf", &args, 0)?;
            Ok(Value::Int(
                text.find(part)
                    .map_or(-1, |i| text[..i].chars().count() as i64),
            ))
        }),
        "lastIndexOf" => method("lastIndexOf", |text, args| {
            if args.len() > 2 {
                return Err(XError::runtime(
                    "String.lastIndexOf expects 1 or 2 arguments",
                ));
            }
            let part = string_arg("lastIndexOf", &args, 0)?;
            let haystack = if args.len() == 2 {
                let from = int_arg("lastIndexOf", &args, 1)?;
                let chars: Vec<char> = text.chars().collect();
                let limit = from.saturating_add(1).clamp(0, chars.len() as i64);
                #[allow(clippy::cast_sign_loss)]
                chars[..limit as usize].iter().collect::<String>()
            } else {
                text.to_string()
            };
            Ok(Value::Int(
                haystack
                    .rfind(part)
                    .map_or(-1, |i| haystack[..i].chars().count() as i64),
            ))
        }),
        "replace" => method("replace", |text, args| {
            let old = string_arg("replace", &args, 0)?;
            let new = string_arg("replace", &args, 1)?;
            Ok(Value::string(text.replacen(old, new, 1)))
        }),
        "replaceAll" => method("replaceAll", |text, args| {
            let old = string_arg("replaceAll", &args, 0)?;
            let new = string_arg("replaceAll", &args, 1)?;
            Ok(Value::string(text.replace(old, new)))
        }),
        "split" => method("split", |text, args| {
            if args.len() > 1 {
                return Err(XError::runtime(
                    "String.split accepts at most one separator",
                ));
            }
            let pieces: Vec<Value> = if args.is_empty() {
                text.split_whitespace().map(Value::string).collect()
            } else {
                let sep = string_arg("split", &args, 0)?;
                if sep.is_empty() {
                    text.chars().map(|c| Value::string(c.to_string())).collect()
                } else {
                    text.split(sep).map(Value::string).collect()
                }
            };
            Ok(Value::array(pieces))
        }),
        "charAt" => method("charAt", |text, args| {
            let index = int_arg("charAt", &args, 0)?;
            let chars: Vec<char> = text.chars().collect();
            let resolved = resolve_index(index, chars.len())
                .ok_or_else(|| XError::runtime("String.charAt index out of bounds"))?;
            Ok(Value::string(chars[resolved].to_string()))
        }),
        "codePointAt" => method("codePointAt", |text, args| {
            let index = int_arg("codePointAt", &args, 0)?;
            let chars: Vec<char> = text.chars().collect();
            if index < 0 || index as usize >= chars.len() {
                return Err(XError::runtime("String.codePointAt index out of bounds"));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Ok(Value::Int(chars[index as usize] as i64))
        }),
        "substring" => method("substring", |text, args| {
            let chars: Vec<char> = text.chars().collect();
            let start = if args.is_empty() {
                0
            } else {
                int_arg("substring", &args, 0)?
            };
            let end = if args.len() < 2 {
                chars.len() as i64
            } else {
                int_arg("substring", &args, 1)?
            };
            // JS semantics: negatives clamp to 0, bounds swap if inverted.
            let start = start.max(0) as usize;
            let end = end.max(0) as usize;
            let (lo, hi) = if start > end {
                (end, start)
            } else {
                (start, end)
            };
            let lo = lo.min(chars.len());
            let hi = hi.min(chars.len());
            Ok(Value::string(chars[lo..hi].iter().collect::<String>()))
        }),
        "slice" => method("slice", |text, args| {
            if args.len() > 2 {
                return Err(XError::runtime(
                    "String.slice accepts a start and an end index",
                ));
            }
            let chars: Vec<char> = text.chars().collect();
            let len = chars.len() as i64;
            let start = int_or_default("slice", &args, 0, 0)?;
            let end = int_or_default("slice", &args, 1, len)?;
            let start = if start < 0 {
                (len + start).max(0)
            } else {
                start.min(len)
            };
            let end = if end < 0 {
                (len + end).max(0)
            } else {
                end.min(len)
            };
            if start >= end {
                return Ok(Value::string(""));
            }
            Ok(Value::string(
                chars[start as usize..end as usize]
                    .iter()
                    .collect::<String>(),
            ))
        }),
        "repeat" => method("repeat", |text, args| {
            let count = int_arg("repeat", &args, 0)?;
            if count < 0 {
                return Err(XError::runtime(
                    "String.repeat count must be a non-negative integer",
                ));
            }
            #[allow(clippy::cast_sign_loss)]
            let count = count as usize;
            let length = text
                .len()
                .checked_mul(count)
                .ok_or_else(|| XError::runtime("exceeds the maximum string length of 10000000"))?;
            if length > 10_000_000 {
                return Err(XError::runtime(
                    "exceeds the maximum string length of 10000000",
                ));
            }
            Ok(Value::string(text.repeat(count)))
        }),
        "padStart" => method("padStart", |text, args| {
            pad_text("padStart", &text, &args, true)
        }),
        "padEnd" => method("padEnd", |text, args| {
            pad_text("padEnd", &text, &args, false)
        }),
        "toCharArray" => method("toCharArray", |text, args| {
            expect_arity("toCharArray", &args, 0)?;
            Ok(Value::array(
                text.chars().map(|c| Value::string(c.to_string())).collect(),
            ))
        }),
        "chars" => method("chars", |text, args| {
            expect_arity("chars", &args, 0)?;
            Ok(Value::array(
                text.chars().map(|c| Value::string(c.to_string())).collect(),
            ))
        }),
        "codePoints" => method("codePoints", |text, args| {
            expect_arity("codePoints", &args, 0)?;
            Ok(Value::array(
                text.chars()
                    .map(|c| {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        Value::Int(c as i64)
                    })
                    .collect(),
            ))
        }),
        "lines" => method("lines", |text, args| {
            expect_arity("lines", &args, 0)?;
            Ok(Value::array(text.lines().map(Value::string).collect()))
        }),
        "indent" => method("indent", |text, args| {
            let n = int_arg("indent", &args, 0)?;
            let prefix = " ".repeat(n.max(0) as usize);
            let out: String = text
                .split_inclusive('\n')
                .map(|line| {
                    if line.trim().is_empty() && n == 0 {
                        line.to_string()
                    } else {
                        format!("{prefix}{line}")
                    }
                })
                .collect();
            Ok(Value::string(out))
        }),
        _ => return None,
    };
    Some(value)
}

fn expect_arity(method: &str, args: &[Value], expected: usize) -> Result<(), XError> {
    if args.len() != expected {
        return Err(XError::runtime(format!(
            "String.{method} expects {expected} argument(s), got {}",
            args.len()
        )));
    }
    Ok(())
}

fn string_arg<'a>(method: &str, args: &'a [Value], index: usize) -> Result<&'a str, XError> {
    match args.get(index) {
        Some(Value::Str(text)) => Ok(text.as_ref()),
        Some(other) => Err(XError::typed(
            format!(
                "String.{method} argument must be a string, got '{}'",
                crate::runtime::type_of(other)
            ),
            "TypeException",
        )),
        None => Err(XError::runtime(format!(
            "String.{method} expects an argument at position {index}"
        ))),
    }
}

fn int_or_default(method: &str, args: &[Value], index: usize, default: i64) -> Result<i64, XError> {
    match args.get(index) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Int(value)) => Ok(*value),
        Some(other) => Err(XError::typed(
            format!(
                "String.{method} index must be an integer, got '{}'",
                crate::runtime::type_of(other)
            ),
            "TypeException",
        )),
    }
}

fn int_arg(method: &str, args: &[Value], index: usize) -> Result<i64, XError> {
    match args.get(index) {
        Some(Value::Int(n)) => Ok(*n),
        Some(other) => Err(XError::typed(
            format!(
                "String.{method} index must be an integer, got '{}'",
                crate::runtime::type_of(other)
            ),
            "TypeException",
        )),
        None => Err(XError::runtime(format!(
            "String.{method} expects an index argument"
        ))),
    }
}

/// Negative indices count from the end; `None` when out of range.
fn resolve_index(index: i64, len: usize) -> Option<usize> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let resolved = if index < 0 { len as i64 + index } else { index };
    if resolved < 0 || resolved as usize >= len {
        None
    } else {
        Some(resolved as usize)
    }
}

fn pad_text(method: &str, text: &str, args: &[Value], left: bool) -> Result<Value, XError> {
    let length = int_arg(method, args, 0)?;
    if length < 0 {
        return Err(XError::runtime(format!(
            "String.{method} length must be a non-negative integer"
        )));
    }
    let pad = if args.len() >= 2 {
        string_arg(method, args, 1)?
    } else {
        " "
    };
    #[allow(clippy::cast_sign_loss)]
    let length = length as usize;
    let current = text.chars().count();
    if current >= length || pad.is_empty() {
        return Ok(Value::string(text));
    }
    let missing = length - current;
    let pad_chars: Vec<char> = pad.chars().collect();
    let fill: String = (0..missing)
        .map(|i| pad_chars[i % pad_chars.len()])
        .collect();
    Ok(Value::string(if left {
        format!("{fill}{text}")
    } else {
        format!("{text}{fill}")
    }))
}

fn make_native(
    name: &str,
    func: impl Fn(&mut dyn NativeHost, Vec<Value>) -> Result<Value, XError> + 'static,
) -> Value {
    Value::Native(Rc::new(Native::new(name, func)))
}

// ── diagnostics bridge ─────────────────────────────────────────────────

/// Render an [`Unwind`] as the reference's CLI does (used by `main`).
pub fn describe_unwind(unwind: &Unwind, source: &str) -> Option<Diagnostic> {
    match unwind {
        Unwind::Fail(error) => {
            let display = if error.exception_name == "RuntimeException" {
                // Plain RuntimeException: message only, no prefix.
                return error
                    .location
                    .as_ref()
                    .map(|location| diagnostic_for(&error.message, location, source))
                    .or_else(|| Some(Diagnostic::error(error.message.clone(), Span::at(0, 0))));
            } else if error.exception_name == "ArithmeticException"
                && error.message.contains("Division by zero")
            {
                "Cannot divide by zero"
            } else {
                error.exception_name.as_str()
            };
            let message = format!("{display}: {}", error.message);
            Some(match &error.location {
                Some(location) => diagnostic_for(&message, location, source),
                None => Diagnostic::error(message, Span::at(0, 0)),
            })
        }
        Unwind::Throw { value, location } => {
            let message = describe_throw(value);
            Some(diagnostic_for(&message, location, source))
        }
    }
}

fn describe_throw(value: &Value) -> String {
    match value {
        Value::Exception(exception) => {
            let display = if exception.name == "ArithmeticException"
                && exception.message.contains("Division by zero")
            {
                "Cannot divide by zero".to_string()
            } else {
                format!("Uncaught {}", exception.name)
            };
            format!("{display}: {}", exception.message)
        }
        Value::Instance(instance) if is_throwable_instance(&instance.class) => {
            let message = instance
                .fields
                .borrow()
                .get(&ObjectKey::Str(Rc::from("message")))
                .cloned()
                .unwrap_or(Value::Null);
            format!("Uncaught {}: {}", instance.class.name, stringify(&message))
        }
        other => format!("Uncaught exception: {}", stringify(other)),
    }
}

fn is_throwable_instance(class: &Rc<ClassValue>) -> bool {
    let mut cursor = Some(Rc::clone(class));
    while let Some(current) = cursor {
        if current.is_exception_base {
            return true;
        }
        cursor = current.parent.clone();
    }
    false
}

fn diagnostic_for(message: &str, location: &Location, _source: &str) -> Diagnostic {
    let start = Position::new(location.line, location.column);
    let end = Position::new(
        location.end_line.unwrap_or(location.line),
        location.end_column.unwrap_or(location.column),
    );
    let mut diagnostic = Diagnostic::error(message.to_string(), Span::new(start, end));
    if let Some(name) = &location.source_name {
        diagnostic = diagnostic.with_source_name(name.clone());
    }
    diagnostic
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overload_selection_rejects_ambiguous_counts() {
        let make = |params: usize| {
            let mut proto = FunctionProto::new("f");
            proto.params = (0..params).map(|i| format!("p{i}")).collect();
            proto.arity = params as u8;
            proto.required_arity = params as u8;
            Value::Function(Rc::new(Closure {
                proto: Rc::new(proto),
                upvalues: vec![],
                bound_this: None,
                parent_class: None,
                trace: Cell::new(false),
            }))
        };
        let functions = vec![make(1), make(1)];
        let args = vec![Value::Int(1)];
        let error = select_overload("f", &functions, &args).unwrap_err();
        assert_eq!(
            error.message,
            "Call to overloaded 'f' is ambiguous for the supplied argument types"
        );
        let error = select_overload("f", &functions, &[]).unwrap_err();
        assert_eq!(
            error.message,
            "No overload of 'f' accepts 0 argument(s); available argument counts: 1"
        );
    }

    #[test]
    fn catch_matching_walks_the_exception_hierarchy() {
        let value = Value::Exception(Rc::new(ExceptionValue::new("IOException", "boom")));
        assert!(exception_matches(&value, Some("IOException")));
        assert!(exception_matches(&value, Some("Exception")));
        assert!(exception_matches(&value, Some("Throwable")));
        assert!(!exception_matches(&value, Some("TypeException")));
        assert!(exception_matches(&value, Some("TypeException|IOException")));
        assert!(exception_matches(&Value::Int(1), Some("Throwable")));
        assert!(!exception_matches(&Value::Int(1), Some("Exception")));
        assert!(exception_matches(&Value::Int(1), None));
    }
}
