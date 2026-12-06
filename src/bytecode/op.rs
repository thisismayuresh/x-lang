//! The X instruction set.
//!
//! X compiles to a stack machine: every operation consumes operands from the
//! top of an expression stack and pushes its result. Locals do *not* live on
//! that stack — each call frame owns a vector of shared slot cells
//! (`Rc<RefCell<Value>>`) so closures can capture them by reference through
//! upvalues, while the expression stack is truncated to the frame's
//! `expr_base` whenever control enters a handler target.

/// Sentinel for an absent class access-context slot operand.
///
/// Member reads/writes, `delete`, and resource closes inside a class
/// carry the slot holding `__x_current_class__` so the VM can enforce
/// `private`/`protected`; code outside any class uses this marker
/// instead (the reference passes `None` as its access context).
pub const NO_CONTEXT: u16 = u16::MAX;

/// A single VM instruction.
///
/// Operands are embedded in the variant rather than stored in a parallel
/// byte stream — the interpreter walks `Vec<Op>` directly, which keeps the
/// compiler and the disassembler free of encode/decode bookkeeping.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Op {
    // ── literals ─────────────────────────────────────────────────────────
    /// Push `constants[i]`.
    Constant(u32),
    /// Push `null`.
    Null,
    /// Push `undefined`.
    Undefined,
    /// Push `true`.
    True,
    /// Push `false`.
    False,

    // ── stack ────────────────────────────────────────────────────────────
    /// Discard the top of the stack.
    Pop,
    /// Discard the result of an expression statement. A `Promise` result
    /// raises (an async call must be awaited).
    PopStatement,
    /// Discard the top `count` values (statement results, temporaries).
    PopN(u16),
    /// Leave a block scope: freshen every local slot at or above `base`
    /// (so captured cells keep their values while the frame forgets them)
    /// and set the frame's slot top to `base`.
    CloseTo(u16),
    /// Duplicate the top of the stack.
    Dup,

    // ── variables ────────────────────────────────────────────────────────
    /// Push the value of local slot `slot` (relative to the call frame).
    GetLocal(u16),
    /// Like [`Op::GetLocal`] but with a fallback chain: when the cell is
    /// still unbound (its `let` has not run yet), try each [`Fallback`]
    /// step in order instead of raising. The compiler records the full
    /// outward resolution of the name (outer locals, captured upvalues,
    /// ending at the global) so reads before the declaration behave like
    /// the reference's environment walk (initializers see the outer
    /// binding, closures called before the declaration fall through,
    /// switch cases skip unrun `let`s). An exhausted chain raises
    /// `Name '…' is not defined`.
    GetLocalOr(u16, Vec<Fallback>),
    /// Overwrite local slot `slot` with the top of the stack (value stays).
    /// An unbound slot raises `Name '…' is not defined` (assignment before
    /// the declaration does not write through to an outer binding).
    SetLocal(u16),
    /// Overwrite local slot `slot` with the top of the stack (value stays)
    /// without the use-before-init guard: compiler-allocated temporaries
    /// share the slot namespace with named locals, and a later `let` may
    /// reuse the slot (and rename it in `slot_names`) after the temp has
    /// already stored — the guard must only apply to real name writes.
    SetTemp(u16),
    /// Push the value captured in upvalue `slot`.
    GetUpvalue(u16),
    /// Like [`Op::GetUpvalue`] with the same unbound-cell fallback chain
    /// as [`Op::GetLocalOr`].
    GetUpvalueOr(u16, Vec<Fallback>),
    /// Overwrite upvalue `slot` with the top of the stack (value stays).
    SetUpvalue(u16),
    /// Push the global named `names[i]`.
    GetGlobal(u32),
    /// Overwrite the global named `names[i]` with the top of the stack
    /// (value stays). Errors if the global does not exist.
    SetGlobal(u32),
    /// Bind the global named `names[i]` to the top of the stack (value
    /// consumed). Errors on redeclaration in the same scope; `is_const`
    /// marks the binding so later assignment raises the constant error.
    DefineGlobal(u32, bool),
    /// Declare local slot `slot` from the top of the stack (value is
    /// consumed). Errors when the slot already holds a declaration
    /// (`let` twice in the same scope).
    InitLocal(u16),
    /// Validate the top of the stack against the annotation stored at
    /// `constants[i]` without consuming it (`slot` only names the binding
    /// in diagnostics). Emitted immediately before a typed
    /// [`Op::InitLocal`] so the check travels with the declaration rather
    /// than the (reusable) slot.
    CheckType(u32, u16),
    /// Merge the top-of-stack function into the binding named `names[i]`
    /// (same-name overload group): creates the group when the global is
    /// unbound, appends when it already holds a group, and errors when it
    /// holds anything else. Consumes the function.
    MergeOverload(u32),
    /// Merge the top-of-stack function into local slot `slot` (same-name
    /// overload group). Consumes the function; the group stays in the
    /// slot.
    MergeOverloadLocal(u16),
    /// `[namespace, fn] -> [namespace]` — merge `fn` into the same-name
    /// overload group held by the namespace member `names[i]` (namespace
    /// function declarations). Errors when the existing member is not a
    /// function.
    MergeMemberOverload(u32),
    /// Bind the namespace member `names[i]` to the top of the stack
    /// (value consumed, namespace stays). Errors on redeclaration.
    DefineMember(u32),
    /// Bind the global named `names[i]` to the top of the stack even when
    /// it already exists (decorator re-binding). Value consumed.
    RebindGlobal(u32),

    // ── aggregates ───────────────────────────────────────────────────────
    /// Pop `count` values and push an array holding them (first-pushed is
    /// index 0).
    NewArray(u32),
    /// Pop `count` key/value pairs (value on top of each key) and push an
    /// object holding them.
    NewObject(u32),
    /// `[array, value] -> [array]` — append one element.
    ArrayElement,
    /// `[array, iterable] -> [array]` — append every element of `iterable`.
    ArraySpreadElement,
    /// `[object, key, value] -> [object]` — set one entry.
    ObjectEntry,
    /// `[object, source] -> [object]` — copy entries from `source` (a
    /// plain object or an instance's fields).
    ObjectSpreadEntry,

    // ── members ──────────────────────────────────────────────────────────
    /// `[target] -> [value]` — read `target.names[i]`.
    GetProperty(u32),
    /// `[target] -> [value]` — read `target.names[i]` with the class
    /// access context held in local slot `context` (visibility checks).
    GetPropertyCtx(u32, u16),
    /// `[target, value] -> [value]` — write `target.names[i] = value`.
    SetProperty(u32),
    /// `[target, value] -> [value]` — like [`Op::SetProperty`] but with
    /// the class access context in local slot `context`.
    SetPropertyCtx(u32, u16),
    /// `[target, index] -> [value]`.
    GetIndex,
    /// `[target, index] -> [value]` — like [`Op::GetIndex`] but yields
    /// `undefined` when the key is genuinely absent (optional-chain
    /// `?.[index]`); ill-typed indices still raise.
    GetIndexOpt,
    /// `[target] -> [value]` — read `target.names[i]` but yield
    /// `undefined` when the member is absent (optional-chain `?.`:
    /// missing members and missing dict keys become `undefined` instead
    /// of raising). `context` is the class access-context slot, or
    /// [`NO_CONTEXT`](u16::MAX) when the read has no class context.
    GetOptionalMember(u32, u16),
    /// `[target, index, value] -> [value]`.
    SetIndex,
    /// `[target, index] -> [true]` — remove the entry. Strict like a read:
    /// an absent key/index raises the same error reading it would.
    DeleteIndex,
    /// `[target] -> [true]` — remove `target.names[i]`. Strict: a missing
    /// member raises the error reading it would. `context` is the class
    /// access-context slot, or [`NO_CONTEXT`](u16::MAX).
    DeleteMember(u32, u16),
    /// `[resource] -> []` — call `resource.close()`; a `null` resource
    /// skips silently. A missing `close` member raises
    /// `Resource '<names[i]>' has no close() method: …`; errors from
    /// `close()` itself propagate (pair with a `Suppress` handler on
    /// paths where they must be swallowed). `context` is the class
    /// access-context slot, or [`NO_CONTEXT`](u16::MAX).
    CloseResource(u32, u16),

    // ── arithmetic / comparison ──────────────────────────────────────────
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    /// `left + right` with compound-assignment error labels (`'+='`).
    /// Stack: `[value, old] -> [new]`.
    AddAssign,
    /// `old - value` with `'-='` error labels. Stack: `[value, old] -> [new]`.
    SubAssign,
    /// `old * value` with `'*='` error labels. Stack: `[value, old] -> [new]`.
    MulAssign,
    /// `old / value` with `'/='` labels (a zero divisor keeps `'/'`).
    /// Stack: `[value, old] -> [new]`.
    DivAssign,
    /// `++`/`--`: pop the old value, push `old + delta`. Type errors and
    /// overflows both report `"Invalid operands for '++'"` / `'--'`.
    Update(i8),
    /// Loose equality (`==`).
    Eq,
    /// Loose inequality (`!=`).
    Ne,
    /// Strict equality (`===`).
    StrictEq,
    /// Strict inequality (`!==`).
    StrictNe,
    Lt,
    Le,
    Gt,
    Ge,
    /// `left in right`.
    InOp,
    /// Numeric / string negation (`-x`).
    Neg,
    /// Numeric sign (`+x`).
    Pos,
    /// Boolean negation (`!x`).
    Not,
    /// Replace the top with its truthiness as a boolean.
    Truthy,

    // ── control flow ─────────────────────────────────────────────────────
    /// Unconditionally jump to `target` (an absolute code index).
    Jump(u32),
    /// Pop the top; jump to `target` when it is falsy.
    JumpIfFalse(u32),
    /// Pop the top; jump to `target` when it is truthy.
    JumpIfTrue(u32),
    /// Pop the top; jump to `target` when it is neither `null` nor
    /// `undefined` (used by `??` after a `Dup`).
    JumpIfNotNullish(u32),
    /// Pop the top; jump to `target` when it is `null` or `undefined`
    /// (used by optional chains after a `Dup`).
    JumpIfNullish(u32),
    /// Jump to `target` when the current call supplied an argument for
    /// parameter `param` (used by the default-argument prologue).
    JumpIfArgPresent(u16, u32),
    /// Compare the top two values with switch semantics (type-strict,
    /// deep for arrays/objects) and pop both, pushing `true`/`false`.
    /// Used to test a switch discriminant that is kept in a local slot.
    SwitchEq,

    // ── functions ────────────────────────────────────────────────────────
    /// Push a closure over nested function proto `index`, capturing
    /// upvalues as described by the proto.
    Closure(u32),
    /// Pop `argc` arguments plus the callee and push the call result.
    Call(u8),
    /// Pop an argument array plus the callee and push the call result
    /// (spread calls: `f(...args)`).
    CallSpread,
    /// `[v] -> [v]` — raise `Decorator for '{names[i]}' must return a
    /// function` unless `v` is a function (function decorator check).
    AssertFunction(u32),
    /// `[v] -> [v]` — raise `Decorator for class '{names[i]}' must return
    /// a class` unless `v` is a class (class decorator check).
    AssertClass(u32),
    /// Return the top of the stack (or `null` when the stack top is the
    /// implicit `Return` with no value — the compiler pushes `Null` first).
    Return,
    /// Resolve an async result: a promise is marked awaited and replaced
    /// by its value; any other value passes through unchanged.
    Await,

    // ── classes ──────────────────────────────────────────────────────────
    /// Push the class described by class proto `index`. `extends` operands
    /// were evaluated by preceding code and sit in local slot
    /// `parent_slot` when `ClassProto::parent_slot` is set.
    Class(u32),
    /// Pop `argc` arguments plus the class and push a fresh instance.
    /// `names[i]` is the raw class name for the not-constructible error.
    Construct(u8, u32),
    /// Pop an argument array plus the class and push a fresh instance
    /// (spread construction: `new C(...args)`).
    ConstructSpread(u32),

    // ── enums / namespaces ───────────────────────────────────────────────
    /// Push an enum definition. `name` is the enum's name index; each
    /// `(member_name_index, value_slot)` pair reads the member value from
    /// local slot `value_slot` (declaration order).
    NewEnum(u32, Vec<(u32, u16)>),
    /// Push an empty namespace labelled `names[i]` (`"namespace System"`).
    NewNamespace(u32),
    /// `[parent] -> [child]` — get-or-create the namespace member
    /// `names[part]`. `Op::Null` on the stack marks the global scope (the
    /// parent of the first path segment). Errors when the existing member
    /// is not a namespace (`Cannot declare namespace 'names[decl]': …`,
    /// where `decl` is the full dotted declaration name for diagnostics).
    NamespacePart(u32, u32),

    // ── iteration (for-in / for-of) ──────────────────────────────────────
    /// Pop the iterable and push an iterator. `mode` is 0 for `of`
    /// (values) and 1 for `in` (keys / indices).
    MakeIterator(u8),
    /// Peek the iterator; push `true` when it has a next element.
    IteratorHasNext,
    /// Advance the iterator and push the next element (error when
    /// exhausted — the compiler pairs this with [`Self::IteratorHasNext`]).
    IteratorNext,

    // ── program entry ────────────────────────────────────────────────────
    /// Invoke the program's `main` when the root ran no top-level
    /// statements (the auto-main gate). No-op when `main` is absent or
    /// already called.
    AutoMain,

    // ── exceptions ───────────────────────────────────────────────────────
    /// Pop the value and raise it as an X exception. Handler selection
    /// happens in the VM via `FunctionProto::handlers`.
    Throw,

    // ── pattern matching ─────────────────────────────────────────────────
    /// Test local slot `value_slot` against `patterns[i]`. On match pushes
    /// `true` (bindings already written to their arm-local slots); on
    /// failure pushes `false` (any partial bindings are discarded when the
    /// arm scope closes).
    MatchPattern(u32, u16),
    /// Strictly destructure local slot `value_slot` with `patterns[i]`,
    /// writing the pattern's binding slots. Unlike [`Self::MatchPattern`]
    /// a shape mismatch raises the destructuring errors (`Array
    /// destructuring requires an array-like value`, …) instead of failing,
    /// and missing object keys / array elements pad with `null`.
    Destructure(u32, u16),
    /// `[target, index] -> [value]` — like [`Op::GetIndex`] but yields
    /// `null` when the element/key is absent (destructuring pads with
    /// `null` instead of raising).
    SafeIndex,
    /// Raise the exception class named `constants[name_index]` with
    /// `constants[message_index]` as its message (compiler-synthesised
    /// errors: break outside a loop, `delete` misuse, match
    /// fall-through). Not a user `throw`.
    ThrowError(u32, u32),
    /// Re-raise the exception the VM parked when entering a `finally`
    /// handler target. Always raises (emitted only on the exception path).
    RethrowPending,
}

/// Where an unbound local/upvalue read goes instead of raising.
///
/// The reference resolves names by walking environment chains at read
/// time, so a `let` that has not run yet transparently falls through to
/// the outer binding of the same name. Slot-based locals need the
/// compiler to record that outer resolution up front as an ordered chain
/// of [`Fallback`] steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// Fall back to local slot `index` of the current frame.
    Local(u16),
    /// Fall back to upvalue `index` of the function containing the read.
    Upvalue(u16),
    /// Fall back to the global `names[i]` (terminal: a missing global
    /// raises `Name '…' is not defined`).
    Global(u32),
}

impl Op {
    /// Mnemonic used by the disassembler and tests.
    pub fn mnemonic(&self) -> &'static str {
        match self {
            Self::Constant(_) => "CONSTANT",
            Self::Null => "NULL",
            Self::Undefined => "UNDEFINED",
            Self::True => "TRUE",
            Self::False => "FALSE",
            Self::Pop => "POP",
            Self::PopStatement => "POP_STATEMENT",
            Self::PopN(_) => "POP_N",
            Self::CloseTo(_) => "CLOSE_TO",
            Self::Dup => "DUP",
            Self::GetLocal(_) => "GET_LOCAL",
            Self::GetLocalOr(_, _) => "GET_LOCAL_OR",
            Self::SetLocal(_) => "SET_LOCAL",
            Self::SetTemp(_) => "SET_TEMP",
            Self::GetUpvalue(_) => "GET_UPVALUE",
            Self::GetUpvalueOr(_, _) => "GET_UPVALUE_OR",
            Self::SetUpvalue(_) => "SET_UPVALUE",
            Self::GetGlobal(_) => "GET_GLOBAL",
            Self::SetGlobal(_) => "SET_GLOBAL",
            Self::DefineGlobal(_, _) => "DEFINE_GLOBAL",
            Self::InitLocal(_) => "INIT_LOCAL",
            Self::CheckType(_, _) => "CHECK_TYPE",
            Self::MergeOverload(_) => "MERGE_OVERLOAD",
            Self::MergeOverloadLocal(_) => "MERGE_OVERLOAD_LOCAL",
            Self::MergeMemberOverload(_) => "MERGE_MEMBER_OVERLOAD",
            Self::DefineMember(_) => "DEFINE_MEMBER",
            Self::RebindGlobal(_) => "REBIND_GLOBAL",
            Self::NewArray(_) => "NEW_ARRAY",
            Self::NewObject(_) => "NEW_OBJECT",
            Self::ArrayElement => "ARRAY_ELEMENT",
            Self::ArraySpreadElement => "ARRAY_SPREAD",
            Self::ObjectEntry => "OBJECT_ENTRY",
            Self::ObjectSpreadEntry => "OBJECT_SPREAD",
            Self::GetProperty(_) => "GET_PROPERTY",
            Self::GetPropertyCtx(_, _) => "GET_PROPERTY_CTX",
            Self::SetProperty(_) => "SET_PROPERTY",
            Self::SetPropertyCtx(_, _) => "SET_PROPERTY_CTX",
            Self::GetIndex => "GET_INDEX",
            Self::GetIndexOpt => "GET_INDEX_OPT",
            Self::GetOptionalMember(_, _) => "GET_OPTIONAL_MEMBER",
            Self::SetIndex => "SET_INDEX",
            Self::DeleteIndex => "DELETE_INDEX",
            Self::DeleteMember(_, _) => "DELETE_MEMBER",
            Self::CloseResource(_, _) => "CLOSE_RESOURCE",
            Self::Add => "ADD",
            Self::Sub => "SUB",
            Self::Mul => "MUL",
            Self::Div => "DIV",
            Self::Mod => "MOD",
            Self::AddAssign => "ADD_ASSIGN",
            Self::SubAssign => "SUB_ASSIGN",
            Self::MulAssign => "MUL_ASSIGN",
            Self::DivAssign => "DIV_ASSIGN",
            Self::Update(_) => "UPDATE",
            Self::Eq => "EQ",
            Self::Ne => "NE",
            Self::StrictEq => "STRICT_EQ",
            Self::StrictNe => "STRICT_NE",
            Self::Lt => "LT",
            Self::Le => "LE",
            Self::Gt => "GT",
            Self::Ge => "GE",
            Self::InOp => "IN",
            Self::Neg => "NEG",
            Self::Pos => "POS",
            Self::Not => "NOT",
            Self::Truthy => "TRUTHY",
            Self::Jump(_) => "JUMP",
            Self::JumpIfFalse(_) => "JUMP_IF_FALSE",
            Self::JumpIfTrue(_) => "JUMP_IF_TRUE",
            Self::JumpIfNotNullish(_) => "JUMP_IF_NOT_NULLISH",
            Self::JumpIfNullish(_) => "JUMP_IF_NULLISH",
            Self::JumpIfArgPresent(_, _) => "JUMP_IF_ARG_PRESENT",
            Self::SwitchEq => "SWITCH_EQ",
            Self::Closure(_) => "CLOSURE",
            Self::Call(_) => "CALL",
            Self::CallSpread => "CALL_SPREAD",
            Self::AssertFunction(_) => "ASSERT_FUNCTION",
            Self::AssertClass(_) => "ASSERT_CLASS",
            Self::Return => "RETURN",
            Self::Await => "AWAIT",
            Self::Class(_) => "CLASS",
            Self::Construct(_, _) => "CONSTRUCT",
            Self::ConstructSpread(_) => "CONSTRUCT_SPREAD",
            Self::NewEnum(_, _) => "NEW_ENUM",
            Self::NewNamespace(_) => "NEW_NAMESPACE",
            Self::NamespacePart(_, _) => "NAMESPACE_PART",
            Self::MakeIterator(_) => "MAKE_ITERATOR",
            Self::IteratorHasNext => "ITERATOR_HAS_NEXT",
            Self::IteratorNext => "ITERATOR_NEXT",
            Self::AutoMain => "AUTO_MAIN",
            Self::Throw => "THROW",
            Self::MatchPattern(_, _) => "MATCH_PATTERN",
            Self::Destructure(_, _) => "DESTRUCTURE",
            Self::SafeIndex => "SAFE_INDEX",
            Self::ThrowError(_, _) => "THROW_ERROR",
            Self::RethrowPending => "RETHROW_PENDING",
        }
    }

    /// The jump target when this instruction is a jump, `None` otherwise.
    pub fn jump_target(&self) -> Option<u32> {
        match self {
            Self::Jump(target)
            | Self::JumpIfFalse(target)
            | Self::JumpIfTrue(target)
            | Self::JumpIfNotNullish(target)
            | Self::JumpIfNullish(target)
            | Self::JumpIfArgPresent(_, target) => Some(*target),
            _ => None,
        }
    }

    /// Rewrite the target of a jump instruction (used by the compiler when
    /// patching forward jumps).
    pub fn set_jump_target(&mut self, target: u32) {
        match self {
            Self::Jump(slot)
            | Self::JumpIfFalse(slot)
            | Self::JumpIfTrue(slot)
            | Self::JumpIfNotNullish(slot)
            | Self::JumpIfNullish(slot)
            | Self::JumpIfArgPresent(_, slot) => *slot = target,
            _ => panic!("set_jump_target called on a non-jump instruction"),
        }
    }
}
