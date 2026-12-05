//! Compiled program structure: constant pools, function prototypes, class
//! prototypes, and exception handler tables.

use std::collections::HashMap;
use std::rc::Rc;

use super::op::{Fallback, Op};

/// Member visibility, mirroring the language's access modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Public,
    Private,
    Protected,
}

/// A compile-time constant (the VM turns these into runtime values).
#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    Null,
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

/// Where a closure finds one of its upvalues when it is created.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpvalueDesc {
    /// Capture the caller's local slot `index` by reference.
    Local {
        index: u16,
        /// The captured binding was declared `const` (writes raise).
        is_const: bool,
        /// The variable's name, for the reassignment error.
        name: String,
    },
    /// Capture the enclosing closure's upvalue `index`.
    Upvalue {
        index: u16,
        /// The captured binding was declared `const` (writes raise).
        is_const: bool,
        /// The variable's name, for the reassignment error.
        name: String,
    },
}

impl UpvalueDesc {
    /// The slot index inside the source frame or closure.
    pub fn index(&self) -> u16 {
        match self {
            Self::Local { index, .. } | Self::Upvalue { index, .. } => *index,
        }
    }

    /// Whether writing through this upvalue must raise the constant error.
    pub fn is_const(&self) -> bool {
        match self {
            Self::Local { is_const, .. } | Self::Upvalue { is_const, .. } => *is_const,
        }
    }

    /// The captured variable's name.
    pub fn name(&self) -> &str {
        match self {
            Self::Local { name, .. } | Self::Upvalue { name, .. } => name,
        }
    }
}

/// Where a match arm's enum name resolves at match time.
///
/// The reference resolves `Enum.Member` patterns by walking the
/// environment chain and treating a missing name as "the arm does not
/// match" (its `environment.get` failure is caught), so the compiler
/// pre-resolves the full outward chain here rather than raising like a
/// normal read.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternSource {
    /// Primary binding is local slot `index`; the chain continues through
    /// `fallbacks` (the same steps [`Op::GetLocalOr`] would walk).
    Local(u16, Vec<Fallback>),
    /// Primary binding is upvalue `index`; `fallbacks` continues outward.
    Upvalue(u16, Vec<Fallback>),
    /// The global `names[i]` (terminal step of every chain).
    Global(u32),
    /// A namespace member: name indices from the root segment through
    /// the enum name itself (`GetGlobal` then `GetProperty` per step).
    Path(Vec<u32>),
}

/// One `catch (Type name) { ... }` clause inside a [`HandlerKind::Try`].
#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    /// `None` catches everything; otherwise the `|`-joined type names the
    /// clause accepts (already normalised by the parser, e.g.
    /// `"Error|RangeError"`).
    pub types: Option<String>,
    /// Local slot the VM fills with the exception when entering the
    /// clause (the catch binding).
    pub bind_slot: u16,
    /// Code range of the clause body. When the VM enters the clause it
    /// writes the exception into `bind_slot` first, so the clause body
    /// sees the binding already filled.
    pub start: u32,
    pub end: u32,
}

/// Why the VM should enter a handler when an exception unwinds into
/// [`Handler::start`]..[`Handler::end`].
#[derive(Clone, Debug, PartialEq)]
pub enum HandlerKind {
    /// The `try` body: scan `clauses` for a match; when one matches, jump
    /// to it with the exception pushed. No match means the exception keeps
    /// unwinding (the `finally` handler still runs first because its range
    /// is wider).
    Try { clauses: Vec<CatchClause> },
    /// The `try`/`catch` region guarded by a `finally`: jump to `target`
    /// with the pending exception parked in the frame; after the `finally`
    /// body finishes the VM re-raises it.
    Finally { target: u32 },
    /// Try-with-resources: jump to `target` to close the bound resources
    /// (one `try { close } catch { }` per resource, so a broken `close()`
    /// cannot mask the original error) and then re-raise.
    ResourceClose { target: u32 },
    /// Swallow the exception and continue after the guarded range. Used
    /// for each `close()` on the exception path: a failure there must not
    /// replace the original error.
    Suppress,
}

/// A range of code guarded by exception-handling machinery.
#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    /// First guarded code index (inclusive).
    pub start: u32,
    /// One past the last guarded code index (exclusive).
    pub end: u32,
    /// Frame slot top to restore before running the handler target (the
    /// scopes opened inside the guarded range are discarded).
    pub slot_base: u16,
    /// Expression-stack depth to restore before running the handler
    /// target (an exception may have fired mid-expression).
    pub stack_depth: u16,
    pub kind: HandlerKind,
}

/// How a class's `extends` operand is located when [`Op::Class`] runs.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassParent {
    /// Local slot holding the parent class (already evaluated).
    Local(u16),
    /// Upvalue holding the parent class.
    Upvalue(u16),
    /// Global name resolved at definition time.
    Global(String),
}

/// One method (or constructor) of a class.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodProto {
    pub name: String,
    /// Index into the enclosing function proto's `protos`.
    pub proto: u32,
    pub is_static: bool,
    pub is_constructor: bool,
    /// `final` — a subclass redeclaration is rejected when the class is
    /// defined.
    pub is_final: bool,
    pub visibility: Visibility,
    /// Parameter type names, used to decide whether an inherited overload
    /// is shadowed by a same-signature redeclaration.
    pub signature: Vec<String>,
}

/// One instance field with an optional initializer proto.
///
/// The initializer is a function of zero arguments compiled in the
/// class-definition scope; the reference evaluates field initializers with
/// neither `this` nor sibling fields in scope, so the proto is not a
/// method.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldProto {
    pub name: String,
    /// Index into the enclosing function proto's `protos`, or `None` for
    /// a field declared without an initializer (bound to `null`).
    pub init: Option<u32>,
    pub is_static: bool,
    pub visibility: Visibility,
    pub is_final: bool,
    /// Declared type name, used by runtime coercion for typed fields.
    pub type_name: Option<String>,
}

/// Everything the VM needs to build a class value from [`Op::Class`].
#[derive(Clone, Debug, PartialEq)]
pub struct ClassProto {
    pub name: String,
    /// `None` for a base class.
    pub parent: Option<ClassParent>,
    /// Raw `extends` text from the source (`"Foo<int>"`, `"Outer.Inner"`),
    /// kept for the `Parent type '…' is not a class` error.
    pub parent_name: Option<String>,
    pub methods: Vec<MethodProto>,
    pub fields: Vec<FieldProto>,
    /// Classes declared inside this class body, built when the class is.
    pub nested: Vec<NestedClassProto>,
    /// `implements A, B` interface names (raw text, generics included).
    pub implemented_types: Vec<String>,
    /// `<T, U>` type parameter names; runtime validation treats them as
    /// wildcards (the static checker enforces their use).
    pub generic_parameters: Vec<String>,
    pub is_final: bool,
}

/// A nested class: its source name and the proto that builds it.
#[derive(Clone, Debug, PartialEq)]
pub struct NestedClassProto {
    pub name: String,
    pub proto: u32,
}

/// A compiled function: code plus the metadata the VM and disassembler
/// need to run it.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionProto {
    /// Source name for tracebacks (`"main"`, `"<arrow>"`, method names…).
    pub name: String,
    /// Number of parameters (excluding any hidden `this` slot).
    pub arity: u8,
    /// Parameter names, for error messages and default-argument support.
    pub params: Vec<String>,
    /// Parameter type annotations, aligned with `params`; `None` means
    /// unannotated. Used for runtime overload scoring and validation.
    pub param_types: Vec<Option<String>>,
    /// `<T, U>` type parameter names; runtime validation treats them as
    /// wildcards.
    pub generic_parameters: Vec<String>,
    /// Local-slot type annotations, indexed by slot.
    pub slot_types: Vec<Option<String>>,
    /// Module-scope variable annotations, by name.
    pub global_types: HashMap<String, String>,
    pub code: Vec<Op>,
    /// Source line for each entry of `code`.
    pub lines: Vec<u32>,
    /// Source column for each entry of `code`.
    pub columns: Vec<u32>,
    /// Source end-line for each entry of `code` (runtime-error caret).
    pub end_lines: Vec<u32>,
    /// Source end-column for each entry of `code` (runtime-error caret).
    pub end_columns: Vec<u32>,
    /// Source file for each entry of `code`: an index into `file_table`,
    /// or `u32::MAX` when no file was recorded (synthetic instructions).
    /// Spliced imports keep per-declaration file identity here so a
    /// runtime fault names the file the code was written in.
    pub file_ids: Vec<u32>,
    /// Deduplicated source files referenced by `file_ids`.
    pub file_table: Vec<Rc<str>>,
    pub constants: Vec<Constant>,
    /// Interned names referenced by global/property opcodes.
    pub names: Vec<String>,
    /// Nested function prototypes (`Op::Closure` indexes into this).
    pub protos: Vec<Rc<FunctionProto>>,
    /// Nested class prototypes (`Op::Class` indexes into this).
    pub classes: Vec<Rc<ClassProto>>,
    /// Upvalue capture descriptors; populated for closures only.
    pub upvalues: Vec<UpvalueDesc>,
    /// Exception handlers. The compiler registers them innermost-first:
    /// the VM takes the first range containing the faulting index, so a
    /// `ResourceClose` around the `try` body precedes the `Try` dispatch
    /// and both precede the wider `Finally`.
    pub handlers: Vec<Handler>,
    /// Highest local slot count this function can reach (a frame-size
    /// hint; the stack is grown dynamically anyway).
    pub max_slots: u16,
    /// Arrow functions capture `this` from the defining scope instead of
    /// receiving it as a hidden parameter.
    pub is_arrow: bool,
    /// Whether this function was declared `async`; its `return` wraps the
    /// result in a pending promise.
    pub is_async: bool,
    /// Whether this is a class method / constructor.
    /// The VM fills the hidden `this`, `super`, and `__x_current_class__`
    /// slots when invoking one.
    pub is_method: bool,
    /// Hidden slot holding `this` (methods only).
    pub this_slot: Option<u16>,
    /// Hidden slot holding `super` (methods with a parent class only).
    pub super_slot: Option<u16>,
    /// Hidden slot holding `__x_current_class__` (methods only).
    pub context_slot: Option<u16>,
    /// Name for each local slot, used by `Name '…' is not defined`
    /// diagnostics when an unbound slot is read through an upvalue.
    pub slot_names: Vec<String>,
    /// Compiled match patterns indexed by [`Op::MatchPattern`].
    pub patterns: Vec<PatternProto>,
    /// Local slots declared `const` (assignment raises at runtime).
    pub const_slots: Vec<u16>,
    /// Per-parameter flag: the parameter has a default expression that the
    /// prologue runs through [`Op::JumpIfArgPresent`] when the argument
    /// is missing.
    pub param_has_default: Vec<bool>,
    /// Index of a `...rest` parameter, if any (the VM packs the remaining
    /// arguments into an array for that slot).
    pub rest_param: Option<u16>,
    /// Argument count below which the call raises the expects-N error
    /// (non-rest, non-default, non-`type?` parameters).
    pub required_arity: u8,
}

/// A compiled match/destructuring pattern tree.
///
/// Binding leaves carry the arm-local slot the VM writes on success.
/// Nested patterns reference child patterns by index into the same table
/// so the tree stays flat and clone-friendly.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternProto {
    /// `_` — matches anything, binds nothing.
    Wildcard,
    /// `name` — matches anything and binds `name` to `slot`.
    Binding(u16),
    /// A literal matched with strict equality against `constants[index]`.
    Literal(u32),
    /// `undefined`.
    Undefined,
    /// `Enum.Member` — resolve the pre-resolved enum name through
    /// `source` (a missing binding means the pattern does not match)
    /// and compare `member_name` with strict equality.
    Enum {
        source: Option<PatternSource>,
        member_name: String,
    },
    /// `[a, b, ...rest]`.
    Array { items: Vec<u32>, rest: Option<u16> },
    /// `{ key: pattern, ...rest }` — keys are looked up on objects and
    /// instance field maps (with the reference's numeric-key fallback).
    Object {
        fields: Vec<(String, u32)>,
        rest: Option<u16>,
    },
    /// `a | b` — first alternative that matches wins.
    Or(Vec<u32>),
    /// `pattern = default` (destructuring only): when the incoming value
    /// is `null`, bind the result of calling zero-arg proto
    /// `default_proto` instead; otherwise bind the value to `pattern`.
    /// In match arms a default pattern never matches (the reference's
    /// `_match_pattern` has no default branch).
    Default { pattern: u32, default_proto: u32 },
}

impl FunctionProto {
    /// A fresh, empty prototype.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            arity: 0,
            params: Vec::new(),
            param_types: Vec::new(),
            generic_parameters: Vec::new(),
            slot_types: Vec::new(),
            global_types: HashMap::new(),
            code: Vec::new(),
            lines: Vec::new(),
            columns: Vec::new(),
            end_lines: Vec::new(),
            end_columns: Vec::new(),
            file_ids: Vec::new(),
            file_table: Vec::new(),
            constants: Vec::new(),
            names: Vec::new(),
            protos: Vec::new(),
            classes: Vec::new(),
            upvalues: Vec::new(),
            handlers: Vec::new(),
            max_slots: 0,
            is_arrow: false,
            is_async: false,
            is_method: false,
            this_slot: None,
            super_slot: None,
            context_slot: None,
            slot_names: Vec::new(),
            patterns: Vec::new(),
            const_slots: Vec::new(),
            param_has_default: Vec::new(),
            rest_param: None,
            required_arity: 0,
        }
    }

    /// Append `op` carrying the span from `(line, column)` to
    /// `(end_line, end_column)` and its source `file`, and return the
    /// instruction's index.
    pub fn emit(
        &mut self,
        op: Op,
        line: u32,
        column: u32,
        end_line: u32,
        end_column: u32,
        file: Option<&str>,
    ) -> usize {
        let index = self.code.len();
        self.code.push(op);
        self.lines.push(line);
        self.columns.push(column);
        self.end_lines.push(end_line);
        self.end_columns.push(end_column);
        let file_id = self.intern_file(file);
        self.file_ids.push(file_id);
        index
    }

    /// Intern `file` in this proto's file table and return its id
    /// (`u32::MAX` for no file).
    fn intern_file(&mut self, file: Option<&str>) -> u32 {
        let Some(file) = file else {
            return u32::MAX;
        };
        if let Some(index) = self
            .file_table
            .iter()
            .position(|entry| entry.as_ref() == file)
        {
            return table_index(index, "file");
        }
        self.file_table.push(Rc::from(file));
        table_index(self.file_table.len() - 1, "file")
    }

    /// Source file of the instruction at `ip`, when one was recorded.
    #[must_use]
    pub fn file_at(&self, ip: usize) -> Option<&str> {
        let id = *self.file_ids.get(ip)?;
        if id == u32::MAX {
            None
        } else {
            self.file_table
                .get(id as usize)
                .map(std::convert::AsRef::as_ref)
        }
    }

    /// Intern `name` in this proto's name table and return its index.
    pub fn name_index(&mut self, name: &str) -> u32 {
        if let Some(index) = self.names.iter().position(|entry| entry == name) {
            return table_index(index, "name");
        }
        self.names.push(name.to_string());
        table_index(self.names.len() - 1, "name")
    }

    /// Add `constant` to this proto's pool and return its index.
    pub fn constant_index(&mut self, constant: Constant) -> u32 {
        if let Some(index) = self.constants.iter().position(|entry| *entry == constant) {
            return table_index(index, "constant");
        }
        self.constants.push(constant);
        table_index(self.constants.len() - 1, "constant")
    }

    /// Record the declared type of local slot `slot`.
    pub fn set_slot_type(&mut self, slot: u16, type_name: Option<&str>) {
        let index = slot as usize;
        if self.slot_types.len() <= index {
            self.slot_types.resize(index + 1, None);
        }
        self.slot_types[index] = type_name.map(str::to_string);
    }

    /// The declared type of local slot `slot`, if any.
    pub fn slot_type(&self, slot: u16) -> Option<&str> {
        self.slot_types
            .get(slot as usize)
            .and_then(Option::as_deref)
    }

    /// Record `name` as the label of local slot `slot`.
    pub fn set_slot_name(&mut self, slot: u16, name: &str) {
        let index = slot as usize;
        if self.slot_names.len() <= index {
            self.slot_names.resize(index + 1, String::new());
        }
        self.slot_names[index] = name.to_string();
    }

    /// The name of local slot `slot`, if recorded.
    pub fn slot_name(&self, slot: u16) -> Option<&str> {
        self.slot_names
            .get(slot as usize)
            .map(String::as_str)
            .filter(|name| !name.is_empty())
    }

    /// Intern `pattern` and return its index for [`Op::MatchPattern`].
    pub fn pattern_index(&mut self, pattern: PatternProto) -> u32 {
        let index = table_index(self.patterns.len(), "pattern");
        self.patterns.push(pattern);
        index
    }

    /// Whether local slot `slot` was declared `const`.
    pub fn slot_is_const(&self, slot: u16) -> bool {
        self.const_slots.contains(&slot)
    }
}

/// A whole compiled program.
///
/// `root` is the implicit function holding every top-level declaration; the
/// VM calls it on startup, after which builtins remain visible through the
/// global environment.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub root: Rc<FunctionProto>,
}

impl Program {
    /// Wrap a root prototype as a program.
    pub fn new(root: FunctionProto) -> Self {
        Self {
            root: Rc::new(root),
        }
    }
}

/// Convert a table offset to an opcode operand.
fn table_index(offset: usize, table: &str) -> u32 {
    u32::try_from(offset).unwrap_or_else(|_| panic!("{table} table exceeds u32::MAX entries"))
}
