//! The X compiler: lowers the AST to bytecode for the virtual machine.
//!
//! The compiler keeps a stack of [`Unit`]s — one per function proto being
//! built — with a scope stack inside each. Declarations are *pre-scanned*
//! when a scope opens: every `let`/`const`, function, enum, and (through
//! switch cases) statement-level binding gets its slot assigned up front,
//! so reads before the declaration statement runs resolve to the right
//! cell and can fall through to outer bindings via
//! [`Op::GetLocalOr`]'s fallback chain (mirroring the reference's
//! environment walk).
//!
//! Top-level declarations bind to globals (the reference's root
//! environment *is* the globals); everything else binds to frame slots.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::ast::{
    ArrayLiteral, AssignOp, Assignment, AssignmentTarget, BinaryOp, ClassDecl, ClassMemberKind,
    Decl, DeclKind, Expr, ExprKind, FunctionDecl, ImportCall, LiteralValue, MatchArmBody,
    MatchExpression, Modifier, Modifiers, NamespaceDecl, ObjectLiteral, OptionalChain, Parameter,
    Pattern, ReturnStatement, SegmentKind, Stmt, StmtKind, TemplatePart, UnaryOp, VarDecl,
};
use crate::bytecode::{
    ClassParent, ClassProto, Constant, Fallback, FieldProto, FunctionProto, Handler, HandlerKind,
    MethodProto, NO_CONTEXT, NestedClassProto, Op, PatternProto, PatternSource, Program,
    UpvalueDesc, Visibility,
};
use crate::diagnostics::{Diagnostic, Span};

/// Compile a parsed program into a bytecode program.
pub fn compile(program: &crate::ast::Program) -> Result<Program, Diagnostic> {
    let mut compiler = Compiler::new();
    compiler.compile_root(&program.declarations)?;
    Ok(compiler.finish())
}

/// One declared binding inside a scope.
#[derive(Clone, Copy, Debug)]
struct SlotDecl {
    slot: u16,
}

/// A lexical scope of the unit being compiled.
#[derive(Debug, Default)]
struct Scope {
    /// First declared slot of this scope.
    base: u16,
    /// Names declared directly in this scope.
    names: HashMap<String, SlotDecl>,
}

/// Where `break`/`continue` jump and what must be closed first.
#[derive(Debug)]
struct LoopFrame {
    /// Slot level to `CloseTo` when leaving the loop or hopping between
    /// iterations (absolute: it discards every scope opened inside).
    close_base: u16,
    /// `cleanups.len()` when the loop was entered; break/continue only
    /// run cleanups pushed after this point.
    cleanup_depth: usize,
    break_jumps: Vec<usize>,
    continue_jumps: Vec<usize>,
}

/// A `try` region a jump must unwind through.
#[derive(Clone, Debug)]
struct CleanupFrame {
    /// Resources of a try-with-resources body, in declaration order
    /// (closed in reverse).
    resources: Option<Vec<(u16, String)>>,
    /// The `finally` statements to run inline before leaving.
    finally: Option<Vec<Stmt>>,
    /// `scopes.len()` when the `try` scope was pushed. The inline
    /// `finally` compiles with the scope stack truncated to this depth
    /// so it cannot resolve body or resource names — the reference runs
    /// it in the environment *outside* the `try`.
    scope_depth: usize,
}

/// Per-frame slot metadata, indexed by slot.
#[derive(Clone, Debug, Default)]
struct SlotMeta {
    name: String,
    is_const: bool,
}

/// One function proto under construction plus its compilation state.
#[derive(Debug)]
struct Unit {
    proto: FunctionProto,
    scopes: Vec<Scope>,
    /// Next free slot above declared and temporary slots.
    temp_top: u16,
    /// Slots the frame may reach (high-water mark of `temp_top`).
    max_slots: u16,
    loops: Vec<LoopFrame>,
    cleanups: Vec<CleanupFrame>,
    /// Captured bindings: (source unit depth, source slot) → upvalue index.
    captures: HashMap<(usize, u16), u16>,
    /// Name/const metadata per slot of this unit.
    slot_meta: Vec<SlotMeta>,
    /// Class access context slot (`__x_current_class__`) for private and
    /// protected member checks inside methods and field initializers.
    context_slot: Option<u16>,
    /// Nested class names visible through the current class context.
    nested_classes: Vec<String>,
}

impl Unit {
    fn new(name: impl Into<String>) -> Self {
        Self {
            proto: FunctionProto::new(name),
            scopes: Vec::new(),
            temp_top: 0,
            max_slots: 0,
            loops: Vec::new(),
            cleanups: Vec::new(),
            captures: HashMap::new(),
            slot_meta: Vec::new(),
            context_slot: None,
            nested_classes: Vec::new(),
        }
    }

    fn push_scope(&mut self) {
        let base = self.temp_top;
        self.scopes.push(Scope {
            base,
            names: HashMap::new(),
        });
    }

    fn pop_scope(&mut self) -> u16 {
        let scope = self
            .scopes
            .pop()
            .expect("pop_scope called with no open scope");
        self.temp_top = scope.base;
        scope.base
    }

    fn current_scope(&self) -> &Scope {
        self.scopes
            .last()
            .expect("name resolution outside any scope")
    }

    /// Reserve a slot in the innermost scope for `name`.
    fn declare(&mut self, name: &str, is_const: bool) -> u16 {
        let slot = self.temp_top;
        self.temp_top += 1;
        self.max_slots = self.max_slots.max(self.temp_top);
        let scope = self
            .scopes
            .last_mut()
            .expect("declare called outside any scope");
        scope.names.insert(name.to_string(), SlotDecl { slot });
        while self.slot_meta.len() <= slot as usize {
            self.slot_meta.push(SlotMeta::default());
        }
        self.slot_meta[slot as usize] = SlotMeta {
            name: name.to_string(),
            is_const,
        };
        self.proto.set_slot_name(slot, name);
        self.proto.const_slots.retain(|&existing| existing != slot);
        if is_const {
            self.proto.const_slots.push(slot);
        }
        slot
    }

    /// Reserve an unnamed temporary slot above the declared ones.
    /// A slot recycled from a popped scope may still carry that scope's
    /// name in `slot_names`; clear it so `SetLocal` treats the temp as
    /// unnamed instead of tripping the use-before-init check.
    fn alloc_temp(&mut self) -> u16 {
        let slot = self.temp_top;
        self.temp_top += 1;
        self.max_slots = self.max_slots.max(self.temp_top);
        let index = slot as usize;
        if index < self.proto.slot_names.len() {
            self.proto.slot_names[index].clear();
        }
        self.proto.const_slots.retain(|&existing| existing != slot);
        slot
    }

    fn emit(&mut self, op: Op, span: Span, file: Option<&str>) -> usize {
        self.proto.emit(
            op,
            span.start.line,
            span.start.column,
            span.end.line,
            span.end.column,
            file,
        )
    }

    /// Emit a jump with a placeholder target and return its index.
    fn emit_jump(&mut self, make: fn(u32) -> Op, span: Span, file: Option<&str>) -> usize {
        self.emit(make(0), span, file)
    }

    fn patch(&mut self, index: usize) {
        let target = u32_index(self.proto.code.len());
        self.proto.code[index].set_jump_target(target);
    }

    fn patch_to(&mut self, index: usize, target: usize) {
        self.proto.code[index].set_jump_target(u32_index(target));
    }

    fn here(&self) -> usize {
        self.proto.code.len()
    }

    fn constant(&mut self, constant: Constant) -> u32 {
        self.proto.constant_index(constant)
    }

    fn name_index(&mut self, name: &str) -> u32 {
        self.proto.name_index(name)
    }
}

/// The outward resolution of a name read, ready to emit.
enum NameSteps {
    /// The global `names[i]` (no binding found anywhere).
    Global(u32),
    /// Local slot `index` with the remaining outward fallbacks.
    Local(u16, Vec<Fallback>),
    /// Upvalue `index` with the remaining outward fallbacks.
    Upvalue(u16, Vec<Fallback>),
    /// A namespace member: name indices from the root segment through
    /// the member itself (`GetGlobal` then `GetProperty` per step).
    NamespacePath(Vec<u32>),
}

/// Hidden-slot layout for a function being built.
#[derive(Debug, Default)]
struct Hidden {
    /// Declare `__x_current_class__` (methods and field initializers).
    context: bool,
    /// Declare `this` (instance methods and constructors).
    this: bool,
    /// Declare `super` (instance methods of a class with a parent).
    super_: bool,
    /// Bind the class's own name to the context slot (methods and field
    /// initializers resolve `ClassName` to the class being defined).
    class_alias: Option<String>,
    /// Names of classes nested directly in the class being compiled; a
    /// bare reference resolves through the class context.
    nested_classes: Vec<String>,
    /// Generic type parameters in scope (`<T>`), treated as wildcards by
    /// runtime annotation validation.
    generic_parameters: Vec<String>,
}

/// Indexes into bytecode, pool, and slot tables — always well within
/// range for real programs, so the conversion panics rather than
/// silently truncating.
fn u32_index(value: usize) -> u32 {
    u32::try_from(value).expect("index fits u32")
}

/// Slot numbers and small counts (arity, resources) — same contract as
/// [`u32_index`] with the narrower width.
fn u16_index(value: usize) -> u16 {
    u16::try_from(value).expect("index fits u16")
}

fn u8_count(value: usize) -> u8 {
    u8::try_from(value).expect("count fits u8")
}

/// The span a `throw` of `expression` should carry.
///
/// The reference annotates a `ThrownValue` with the interpreter's
/// *current* location: every statement points at itself when it starts,
/// and expression evaluation overwrites that only for the node kinds
/// that call `_set_location` (identifiers, unary/binary operators,
/// assignments, calls, member/index reads, import calls).  A thrown
/// literal or `new` expression therefore keeps the statement's span,
/// while `throw foo()` underlines the call — this picks the matching
/// span statically so both the uncaught diagnostic and the stamped
/// `error.stack` agree with the reference.
fn throw_location(expression: &Expr, statement: Span) -> Span {
    last_expression_location(expression).unwrap_or(statement)
}

/// Span of the last location update a successful evaluation of
/// `expression` performs, mirroring the reference's `_set_location`
/// call sites in evaluation order.
fn last_expression_location(expression: &Expr) -> Option<Span> {
    match &expression.kind {
        ExprKind::Identifier(_)
        | ExprKind::Unary { .. }
        | ExprKind::Assignment(_)
        | ExprKind::Call { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::ImportCall(_) => Some(expression.span),
        // Short-circuiting operators return before their own update, so
        // the winner is whichever operand actually ran.  Prefer the right
        // side — the path both operands reach — and fall back to the left.
        ExprKind::Binary {
            op: BinaryOp::And | BinaryOp::Or | BinaryOp::NullishCoalesce,
            left,
            right,
        } => last_expression_location(right).or_else(|| last_expression_location(left)),
        ExprKind::Binary { .. } => Some(expression.span),
        // Only the selected arm evaluates; statically prefer the true arm.
        ExprKind::Conditional(conditional) => last_expression_location(&conditional.when_true)
            .or_else(|| last_expression_location(&conditional.when_false)),
        ExprKind::Spread(inner) | ExprKind::Await(inner) => last_expression_location(inner),
        ExprKind::Array(ArrayLiteral { items }) => last_subexpression(items.iter()),
        ExprKind::Object(ObjectLiteral { entries }) => {
            last_subexpression(entries.iter().map(|entry| &entry.value))
        }
        ExprKind::Template(parts) => {
            last_subexpression(parts.iter().filter_map(|part| match part {
                TemplatePart::Expression(part) => Some(part),
                TemplatePart::Text(_) => None,
            }))
        }
        ExprKind::New { arguments, .. } => last_subexpression(arguments.iter()),
        ExprKind::OptionalChain(OptionalChain { object, segments }) => {
            let mut location = last_expression_location(object);
            for segment in segments {
                let span = match &segment.kind {
                    SegmentKind::Member(_) => None,
                    SegmentKind::Index(index) => last_expression_location(index),
                    SegmentKind::Call(arguments) => last_subexpression(arguments.iter()),
                };
                if span.is_some() {
                    location = span;
                }
            }
            location
        }
        // Arm selection is a runtime choice; approximate with every arm's
        // guard and expression body in source order (block bodies run
        // statements, which the reference updates per statement — a
        // `throw match` with blocks is too dynamic to pin down here).
        ExprKind::Match(match_expression) => {
            let mut location = last_expression_location(&match_expression.value);
            for arm in &match_expression.arms {
                for update in arm.guard.iter().chain(match &arm.body {
                    MatchArmBody::Expression(body) => Some(body),
                    MatchArmBody::Block(_) => None,
                }) {
                    if let Some(span) = last_expression_location(update) {
                        location = Some(span);
                    }
                }
            }
            location
        }
        ExprKind::This { .. } | ExprKind::Function(_) | ExprKind::Literal(_) => None,
    }
}

/// Latest update among `expressions` evaluated in order; `None` when
/// none of them perform one.
fn last_subexpression<'a>(expressions: impl Iterator<Item = &'a Expr>) -> Option<Span> {
    let mut location = None;
    for expression in expressions {
        if let Some(span) = last_expression_location(expression) {
            location = Some(span);
        }
    }
    location
}

/// The whole compilation: a stack of units and the set of global names
/// the program itself has bound so far. Used for class-parent deferral
/// (the reference's module environment holds only program declarations —
/// builtins live one level down, so a builtin parent defers a class just
/// like an undeclared one) and for recognising user shadowing of the
/// `delete` / `Object` builtins.
struct Compiler {
    units: Vec<Unit>,
    bound: HashSet<String>,
    /// Root names bound with `const`, for the deep-immutability guard on
    /// member/element writes through a constant binding.
    const_globals: HashSet<String>,
    /// `type Name = Other` aliases, used to normalize runtime annotations
    /// (`type Score = number; let Score s`).
    type_aliases: HashMap<String, String>,
    /// Namespaces currently being compiled, innermost last. Unqualified
    /// names missing from the scope chain resolve through these (the
    /// reference's namespace environments sit between module scope and
    /// globals in its environment chain).
    namespaces: Vec<NamespaceLevel>,
    /// Slot of the namespace object while compiling its members.
    namespace_temp: u16,
    /// File of the declaration currently being compiled; stamped onto
    /// every instruction emitted and onto diagnostics, so spliced
    /// imports report the file their code came from.
    current_file: Option<Rc<str>>,
    /// The span the reference's `_set_location` currently points at,
    /// mirrored in evaluation order (statements, identifiers, member and
    /// index reads, assignments, calls, …). Optional chains never
    /// re-locate, so their ops are stamped with this location instead of
    /// the node's own span — a literal base (`5?[0]`) reports whatever
    /// location preceded it, exactly like the reference.
    loc_span: Span,
}

/// One open namespace: its dotted path from the root plus the member
/// names it declares (mapped to their `const` flag).
struct NamespaceLevel {
    path: Vec<String>,
    members: HashMap<String, bool>,
}

impl Compiler {
    fn new() -> Self {
        Self {
            units: vec![Unit::new("main")],
            bound: HashSet::new(),
            const_globals: HashSet::new(),
            type_aliases: HashMap::new(),
            namespaces: Vec::new(),
            namespace_temp: 0,
            current_file: None,
            loc_span: Span::at(0, 0),
        }
    }

    fn unit(&mut self) -> &mut Unit {
        self.units.last_mut().expect("no unit under construction")
    }

    fn unit_ref(&self) -> &Unit {
        self.units.last().expect("no unit under construction")
    }

    /// Record every `type Name = Other` declaration (namespaces included)
    /// before compiling any annotation.
    fn collect_type_aliases(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            match &declaration.kind {
                DeclKind::TypeAlias(alias) => {
                    self.type_aliases
                        .insert(alias.name.clone(), alias.type_name.clone());
                }
                DeclKind::Namespace(namespace) => {
                    self.collect_type_aliases(&namespace.declarations);
                }
                _ => {}
            }
        }
    }

    /// Resolve `type` aliases anywhere in an annotation string (`Score`,
    /// `Score[]`, `Score?`, `Score|string`, `Box<Score>`).
    fn resolved_type_name(&self, type_name: &str) -> String {
        fn resolve(aliases: &HashMap<String, String>, type_name: &str, depth: usize) -> String {
            if depth > 16 {
                return type_name.to_string();
            }
            if let Some(replacement) = aliases.get(type_name) {
                return resolve(aliases, replacement, depth + 1);
            }
            if let Some(inner) = type_name.strip_suffix("[]") {
                return format!("{}[]", resolve(aliases, inner, depth + 1));
            }
            if let Some(inner) = type_name.strip_suffix('?') {
                return format!("{}?", resolve(aliases, inner, depth + 1));
            }
            if type_name.contains('|') {
                return type_name
                    .split('|')
                    .map(|part| {
                        let trimmed = part.trim();
                        resolve(aliases, trimmed, depth + 1)
                    })
                    .collect::<Vec<_>>()
                    .join("|");
            }
            if let Some(index) = type_name.find('<') {
                let (base, rest) = type_name.split_at(index);
                return format!("{}{}", resolve(aliases, base, depth + 1), rest);
            }
            type_name.to_string()
        }
        resolve(&self.type_aliases, type_name, 0)
    }

    fn finish(mut self) -> Program {
        let unit = self.units.pop().expect("no root unit");
        let mut proto = unit.proto;
        proto.max_slots = unit.max_slots;
        Program::new(proto)
    }

    // ── emit helpers ────────────────────────────────────────────────

    fn emit(&mut self, op: Op, span: Span) -> usize {
        let file = self.current_file.clone();
        self.unit().emit(op, span, file.as_deref())
    }

    fn emit_jump(&mut self, make: fn(u32) -> Op, span: Span) -> usize {
        let file = self.current_file.clone();
        self.unit().emit_jump(make, span, file.as_deref())
    }

    fn patch(&mut self, index: usize) {
        self.unit().patch(index);
    }

    fn patch_to(&mut self, index: usize, target: usize) {
        self.unit().patch_to(index, target);
    }

    fn here(&self) -> usize {
        self.unit_ref().here()
    }

    fn constant(&mut self, constant: Constant) -> u32 {
        self.unit().constant(constant)
    }

    fn name_index(&mut self, name: &str) -> u32 {
        self.unit().name_index(name)
    }

    fn emit_const_i64(&mut self, value: i64, span: Span) {
        let index = self.constant(Constant::Int(value));
        self.emit(Op::Constant(index), span);
    }

    fn emit_const_f64(&mut self, value: f64, span: Span) {
        let index = self.constant(Constant::Float(value));
        self.emit(Op::Constant(index), span);
    }

    fn emit_const_str(&mut self, value: &str, span: Span) {
        let index = self.constant(Constant::Str(value.to_string()));
        self.emit(Op::Constant(index), span);
    }

    /// Push the compiler-synthesised error `message` as exception `class`.
    fn emit_throw_error(&mut self, class: &str, message: &str, span: Span) {
        let class_index = self.constant(Constant::Str(class.to_string()));
        let message_index = self.constant(Constant::Str(message.to_string()));
        self.emit(Op::ThrowError(class_index, message_index), span);
    }

    // ── name resolution ─────────────────────────────────────────────

    /// Find `name` walking scopes of every unit from the innermost out,
    /// returning each binding as (unit depth, slot). Does not capture.
    fn lookup_chain(&self, name: &str) -> Vec<(usize, u16)> {
        let mut found = Vec::new();
        for (depth, unit) in self.units.iter().enumerate().rev() {
            for scope in unit.scopes.iter().rev() {
                if let Some(decl) = scope.names.get(name) {
                    found.push((depth, decl.slot));
                }
            }
        }
        found
    }

    /// Ensure the current unit captures the binding at (source depth,
    /// source slot), creating the capture chain across intermediate
    /// units as needed. Returns the upvalue index in the current unit.
    fn ensure_capture(&mut self, source_depth: usize, source_slot: u16) -> u16 {
        let target = self.units.len() - 1;
        Self::ensure_capture_into(&mut self.units, target, source_depth, source_slot)
    }

    /// `units[target_depth]` captures `(source_depth, source_slot)`,
    /// creating parent captures one level at a time. Keyed by source
    /// identity (not name): a fallback chain may need several bindings
    /// that share one name at different depths.
    fn ensure_capture_into(
        units: &mut [Unit],
        target_depth: usize,
        source_depth: usize,
        source_slot: u16,
    ) -> u16 {
        if let Some(index) = units[target_depth]
            .captures
            .get(&(source_depth, source_slot))
        {
            return *index;
        }
        let (is_const, name) = {
            let meta = &units[source_depth].slot_meta[source_slot as usize];
            (meta.is_const, meta.name.clone())
        };
        let upvalue_index = u16_index(units[target_depth].proto.upvalues.len());
        let desc = if target_depth - source_depth == 1 {
            UpvalueDesc::Local {
                index: source_slot,
                is_const,
                name,
            }
        } else {
            let parent =
                Self::ensure_capture_into(units, target_depth - 1, source_depth, source_slot);
            UpvalueDesc::Upvalue {
                index: parent,
                is_const,
                name,
            }
        };
        units[target_depth].proto.upvalues.push(desc);
        units[target_depth]
            .captures
            .insert((source_depth, source_slot), upvalue_index);
        upvalue_index
    }

    /// Emit a read of `name` leaving its value on the stack.
    fn emit_read(&mut self, name: &str, span: Span) {
        if self.lookup_chain(name).is_empty()
            && self.ns_member_path(name).is_none()
            && self
                .unit_ref()
                .nested_classes
                .iter()
                .any(|nested| nested == name)
        {
            if let Some(context) = self.emit_context_setup(span) {
                self.emit(Op::GetLocal(context), span);
                let index = self.name_index(name);
                self.emit(Op::GetProperty(index), span);
                return;
            }
        }
        match self.resolve_name_steps(name) {
            NameSteps::Global(index) => {
                self.emit(Op::GetGlobal(index), span);
            }
            NameSteps::Local(slot, fallbacks) => {
                self.emit(Op::GetLocalOr(slot, fallbacks), span);
            }
            NameSteps::Upvalue(slot, fallbacks) => {
                self.emit(Op::GetUpvalueOr(slot, fallbacks), span);
            }
            NameSteps::NamespacePath(path) => {
                let first = path[0];
                self.emit(Op::GetGlobal(first), span);
                for part in &path[1..] {
                    self.emit(Op::GetProperty(*part), span);
                }
            }
        }
    }

    /// Emit a write of the stack top into `name` (value stays on the
    /// stack, so assignment works as an expression).
    fn emit_write(&mut self, name: &str, span: Span) {
        let chain = self.lookup_chain(name);
        let depth = self.units.len() - 1;
        match chain.first().copied() {
            Some((bind_depth, slot)) if bind_depth == depth => {
                self.emit(Op::SetLocal(slot), span);
            }
            Some((bind_depth, slot)) => {
                let upvalue = self.ensure_capture(bind_depth, slot);
                self.emit(Op::SetUpvalue(upvalue), span);
            }
            None => {
                if let Some(path) = self.ns_member_path(name) {
                    // Park the value, walk to the namespace holding the
                    // member, then write through it.
                    let temp = self.unit().alloc_temp();
                    self.emit(Op::SetTemp(temp), span);
                    self.emit(Op::Pop, span);
                    let first = self.name_index(&path[0]);
                    self.emit(Op::GetGlobal(first), span);
                    for part in &path[1..path.len() - 1] {
                        let index = self.name_index(part);
                        self.emit(Op::GetProperty(index), span);
                    }
                    let index = self.name_index(name);
                    self.emit(Op::GetLocal(temp), span);
                    self.emit(Op::SetProperty(index), span);
                    self.unit().temp_top = temp;
                    return;
                }
                let index = self.name_index(name);
                self.emit(Op::SetGlobal(index), span);
            }
        }
    }

    /// Whether `name` resolves to a local/upvalue binding (used for the
    /// `delete` compile-time special case: only a global `delete` can be
    /// the builtin).
    fn resolves_to_global(&self, name: &str) -> bool {
        self.lookup_chain(name).is_empty()
    }

    /// The full dotted path (root segment through `name`) when `name` is
    /// a member of an open namespace and binds nowhere on the scope
    /// chain; the innermost namespace declaring it wins.
    fn ns_member_path(&self, name: &str) -> Option<Vec<String>> {
        for level in self.namespaces.iter().rev() {
            if level.members.contains_key(name) {
                let mut path = level.path.clone();
                path.push(name.to_string());
                return Some(path);
            }
        }
        None
    }

    /// The class access-context slot for member operations in the
    /// current unit, or `None` outside any class. When the context lives
    /// in an enclosing unit it is captured into a temporary local so the
    /// member op can name it (the reference resolves the context through
    /// the environment chain at access time).
    fn emit_context_setup(&mut self, span: Span) -> Option<u16> {
        if let Some(slot) = self.unit_ref().context_slot {
            return Some(slot);
        }
        let chain = self.lookup_chain("__x_current_class__");
        let depth = self.units.len() - 1;
        match chain.first().copied() {
            Some((bind_depth, slot)) if bind_depth == depth => Some(slot),
            Some((bind_depth, slot)) => {
                let upvalue = self.ensure_capture(bind_depth, slot);
                let temp = self.unit().alloc_temp();
                self.emit(Op::GetUpvalue(upvalue), span);
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
                Some(temp)
            }
            None => None,
        }
    }

    /// The binding an assignment/update target ultimately writes into
    /// (walking `.member` and `[index]` links to a name), matching the
    /// reference's `_assignment_root_name`.
    fn assignment_root_name(target: &Expr) -> Option<String> {
        let mut current = target;
        loop {
            match &current.kind {
                ExprKind::Member { object, .. } | ExprKind::Index { object, .. } => {
                    current = object;
                }
                ExprKind::Identifier(name) => return Some(name.clone()),
                _ => return None,
            }
        }
    }

    /// Whether `name`'s outward resolution is a `const` binding (used by
    /// the deep-immutability guard on member/element writes).
    fn is_const_root(&self, name: &str) -> bool {
        let chain = self.lookup_chain(name);
        if let Some((depth, slot)) = chain.first() {
            return self.units[*depth]
                .slot_meta
                .get(*slot as usize)
                .is_some_and(|meta| meta.is_const);
        }
        for level in self.namespaces.iter().rev() {
            if let Some(is_const) = level.members.get(name) {
                return *is_const;
            }
        }
        self.const_globals.contains(name)
    }

    /// Emit the deep-immutability guard for a member/element write
    /// through `target` when its root name resolves to a `const`.
    fn emit_const_guard(&mut self, target: &Expr, noun: &str, span: Span) {
        let Some(root) = Self::assignment_root_name(target) else {
            return;
        };
        if !self.is_const_root(&root) {
            return;
        }
        let message = format!("Cannot modify {noun} of constant '{root}'");
        self.emit_throw_error("RuntimeException", &message, span);
    }

    // ── statements ──────────────────────────────────────────────────

    fn compile_statements(&mut self, statements: &[Stmt]) -> Result<(), Diagnostic> {
        for statement in statements {
            self.compile_statement(statement)?;
        }
        Ok(())
    }

    fn compile_statement(&mut self, statement: &Stmt) -> Result<(), Diagnostic> {
        let span = statement.span;
        // The reference locates every statement before running it.
        self.loc_span = span;
        match &statement.kind {
            StmtKind::Expression(expression) => {
                self.compile_expression(expression)?;
                self.emit(Op::PopStatement, span);
            }
            StmtKind::Block(statements) => {
                let mark = self.unit().temp_top;
                self.unit().push_scope();
                self.prescan(statements);
                self.compile_statements(statements)?;
                let base = self.unit().pop_scope();
                self.emit(Op::CloseTo(base), span);
                self.unit().temp_top = mark;
            }
            StmtKind::Variable(declaration) => {
                self.compile_variable_declaration(declaration, span)?;
            }
            StmtKind::Function(declaration) => {
                self.compile_function_declaration(declaration, span, false)?;
            }
            StmtKind::Enum(declaration) => {
                self.compile_enum_declaration(declaration, span, false)?;
            }
            StmtKind::If(statement) => self.compile_if(statement, span)?,
            StmtKind::While(statement) => self.compile_while(statement, span)?,
            StmtKind::DoWhile(statement) => self.compile_do_while(statement, span)?,
            StmtKind::For(statement) => self.compile_for(statement, span)?,
            StmtKind::ClassicFor(statement) => self.compile_classic_for(statement, span)?,
            StmtKind::Switch { expression, cases } => {
                self.compile_switch(expression, cases, span)?;
            }
            StmtKind::Return(statement) => self.compile_return(statement, span)?,
            StmtKind::Break => self.compile_break(span)?,
            StmtKind::Continue => self.compile_continue(span)?,
            StmtKind::Throw { value } => {
                // Match the reference's statement-vs-expression location
                // choice so uncaught diagnostics and `error.stack` agree.
                let location = throw_location(value, span);
                self.compile_expression(value)?;
                self.emit(Op::Throw, location);
            }
            StmtKind::Try(statement) => self.compile_try(statement, span)?,
        }
        Ok(())
    }

    fn compile_if(
        &mut self,
        statement: &crate::ast::IfStatement,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.compile_expression(&statement.condition)?;
        let to_else = self.emit_jump(Op::JumpIfFalse, span);
        // The then-branch runs in its own fresh scope.
        let mark = self.unit().temp_top;
        self.unit().push_scope();
        self.prescan(&statement.then_branch);
        self.compile_statements(&statement.then_branch)?;
        let base = self.unit().pop_scope();
        self.emit(Op::CloseTo(base), span);
        self.unit().temp_top = mark;
        if let Some(else_branch) = &statement.else_branch {
            let to_end = self.emit_jump(Op::Jump, span);
            self.patch(to_else);
            self.compile_statement(else_branch)?;
            self.patch(to_end);
        } else {
            self.patch(to_else);
        }
        Ok(())
    }

    fn compile_while(
        &mut self,
        statement: &crate::ast::WhileStatement,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let condition = self.here();
        self.compile_expression(&statement.condition)?;
        let to_end = self.emit_jump(Op::JumpIfFalse, span);
        let loop_index = self.unit().loops.len();
        let cleanup_depth = self.unit().cleanups.len();
        self.unit().loops.push(LoopFrame {
            close_base: 0,
            cleanup_depth,
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
        });
        let mark = self.unit().temp_top;
        self.unit().push_scope();
        self.prescan(&statement.body);
        self.unit().loops[loop_index].close_base =
            self.unit_ref().scopes.last().expect("scope").base;
        self.compile_statements(&statement.body)?;
        let base = self.unit().pop_scope();
        self.emit(Op::CloseTo(base), span);
        self.unit().temp_top = mark;
        let to_condition = self.emit_jump(Op::Jump, span);
        self.patch_to(to_condition, condition);
        self.patch(to_end);
        let frame = self.unit().loops.pop().expect("loop frame");
        for jump in frame.break_jumps {
            self.patch(jump);
        }
        for jump in frame.continue_jumps {
            self.patch_to(jump, condition);
        }
        Ok(())
    }

    fn compile_do_while(
        &mut self,
        statement: &crate::ast::DoWhile,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let body_start = self.here();
        let loop_index = self.unit().loops.len();
        let cleanup_depth = self.unit().cleanups.len();
        self.unit().loops.push(LoopFrame {
            close_base: 0,
            cleanup_depth,
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
        });
        let mark = self.unit().temp_top;
        self.unit().push_scope();
        self.prescan(&statement.body);
        self.unit().loops[loop_index].close_base =
            self.unit_ref().scopes.last().expect("scope").base;
        self.compile_statements(&statement.body)?;
        let base = self.unit().pop_scope();
        self.emit(Op::CloseTo(base), span);
        self.unit().temp_top = mark;
        // `continue` runs the condition — it sits right after the body.
        let condition = self.here();
        self.compile_expression(&statement.condition)?;
        let to_body = self.emit_jump(Op::JumpIfTrue, span);
        self.patch_to(to_body, body_start);
        let frame = self.unit().loops.pop().expect("loop frame");
        for jump in frame.break_jumps {
            self.patch(jump);
        }
        for jump in frame.continue_jumps {
            self.patch_to(jump, condition);
        }
        Ok(())
    }

    /// Leave the innermost loop after running cleanups: suppressed
    /// resource closes and inline `finally` bodies for every `try` the
    /// jump crosses, then `CloseTo` the loop's slot level.
    fn emit_loop_exit(
        &mut self,
        close_base: u16,
        cleanup_depth: usize,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let end = self.unit().cleanups.len();
        for index in (cleanup_depth..end).rev() {
            self.emit_inline_cleanup_at(index, span)?;
        }
        self.emit(Op::CloseTo(close_base), span);
        Ok(())
    }

    /// Run one cleanup frame inline: suppressed `close()` calls for
    /// try-with-resources, then the `finally` statements.
    ///
    /// The frame at `index` is removed from the live cleanup stack while
    /// its `finally` body compiles, so a `break`/`return` inside that
    /// body cannot re-inline the frame it already lives in; the list is
    /// restored afterwards so outer frames still unwind for the jump that
    /// started this.
    fn emit_inline_cleanup_at(&mut self, index: usize, span: Span) -> Result<(), Diagnostic> {
        let cleanup = self.unit().cleanups[index].clone();
        if let Some(resources) = &cleanup.resources {
            for (slot, name) in resources.iter().rev() {
                let name_index = self.name_index(name);
                let context = self.context_operand();
                let get = self.emit(Op::GetLocal(*slot), span);
                let close = self.emit(Op::CloseResource(name_index, context), span);
                let _ = get;
                let end = self.here();
                let slot_base = self.unit().temp_top;
                self.unit().proto.handlers.push(Handler {
                    start: u32_index(close),
                    end: u32_index(end),
                    slot_base,
                    stack_depth: 0,
                    kind: HandlerKind::Suppress,
                });
            }
        }
        if let Some(finally_body) = &cleanup.finally {
            // Compile the `finally` with the `try` scope (and anything
            // opened inside it) removed from name lookup: the reference
            // runs it in the environment outside the `try`, so body and
            // resource names are not visible. The cells themselves stay
            // alive — a pending `return` value parked in a temp below
            // must survive the cleanup.
            let saved_scopes = self.unit().scopes.split_off(cleanup.scope_depth);
            let mark = self.unit().temp_top;
            self.unit().push_scope();
            self.prescan(finally_body);
            let saved = self.unit().cleanups.split_off(index);
            let result = self.compile_statements(finally_body);
            self.unit().cleanups.extend(saved);
            result?;
            let base = self.unit().pop_scope();
            self.emit(Op::CloseTo(base), span);
            self.unit().temp_top = mark;
            self.unit().scopes.extend(saved_scopes);
        }
        Ok(())
    }

    /// The class access-context slot for member operations in the
    /// current unit, or [`crate::bytecode::NO_CONTEXT`] outside a class.
    fn context_operand(&self) -> u16 {
        self.unit_ref()
            .context_slot
            .unwrap_or(crate::bytecode::NO_CONTEXT)
    }

    fn compile_break(&mut self, span: Span) -> Result<(), Diagnostic> {
        let info = self
            .unit()
            .loops
            .last()
            .map(|frame| (frame.close_base, frame.cleanup_depth));
        let Some((close_base, cleanup_depth)) = info else {
            // Python raises when a loop signal escapes the interpreter's
            // statement dispatch — mirrored as a runtime error so dead
            // code never fails at compile time.
            self.emit_throw_error("RuntimeException", "'break' used outside of a loop", span);
            return Ok(());
        };
        self.emit_loop_exit(close_base, cleanup_depth, span)?;
        let jump = self.emit_jump(Op::Jump, span);
        self.unit()
            .loops
            .last_mut()
            .expect("loop frame")
            .break_jumps
            .push(jump);
        Ok(())
    }

    fn compile_continue(&mut self, span: Span) -> Result<(), Diagnostic> {
        let info = self
            .unit()
            .loops
            .last()
            .map(|frame| (frame.close_base, frame.cleanup_depth));
        let Some((close_base, cleanup_depth)) = info else {
            self.emit_throw_error(
                "RuntimeException",
                "'continue' used outside of a loop",
                span,
            );
            return Ok(());
        };
        self.emit_loop_exit(close_base, cleanup_depth, span)?;
        let jump = self.emit_jump(Op::Jump, span);
        self.unit()
            .loops
            .last_mut()
            .expect("loop frame")
            .continue_jumps
            .push(jump);
        Ok(())
    }

    fn compile_return(
        &mut self,
        statement: &crate::ast::ReturnStatement,
        span: Span,
    ) -> Result<(), Diagnostic> {
        // The reference evaluates the value first, parks it, then runs
        // the cleanups the jump crosses; parking it in a slot keeps the
        // value stack at statement depth so every inline handler can
        // restore `stack_depth: 0`.
        let temp = self.unit().alloc_temp();
        match &statement.value {
            Some(value) => self.compile_expression(value)?,
            None => {
                self.emit(Op::Null, span);
            }
        }
        self.emit(Op::SetTemp(temp), span);
        self.emit(Op::Pop, span);
        let end = self.unit().cleanups.len();
        for index in (0..end).rev() {
            self.emit_inline_cleanup_at(index, span)?;
        }
        self.emit(Op::GetLocal(temp), span);
        self.emit(Op::Return, span);
        self.unit().temp_top = temp;
        Ok(())
    }

    /// Emit the runtime annotation check for a local declaration.
    ///
    /// The type is carried on the instruction (not the slot) because slots
    /// are recycled across sibling scopes: a `for…of` binding and a later
    /// `let` can share a slot index, so a per-slot type table would make
    /// the earlier declaration execute with the later declaration's
    /// annotation.
    fn emit_type_check(&mut self, slot: u16, type_name: Option<&str>, span: Span) {
        let Some(type_name) = type_name else {
            return;
        };
        let resolved = self.resolved_type_name(type_name);
        let index = self.constant(Constant::Str(resolved));
        self.emit(Op::CheckType(index, slot), span);
    }

    fn compile_variable_declaration(
        &mut self,
        declaration: &VarDecl,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if let Some(pattern) = &declaration.pattern {
            // Destructuring: evaluate the value once, then bind.
            match &declaration.initializer {
                Some(initializer) => self.compile_expression(initializer)?,
                None => {
                    self.emit(Op::Null, span);
                }
            }
            let temp = self.unit().alloc_temp();
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            if self.unit_ref().scopes.is_empty() {
                // Root: the pattern's names become globals, declared from
                // per-name temporaries so `DefineGlobal` reports duplicates.
                let mut bindings = HashMap::new();
                let mut order = Vec::new();
                for name in pattern_binding_names(pattern) {
                    if bindings.contains_key(&name) {
                        continue;
                    }
                    let slot = self.unit().alloc_temp();
                    bindings.insert(name.clone(), slot);
                    order.push(name);
                }
                let index = self.compile_pattern(pattern, &bindings, span)?;
                self.emit(Op::Destructure(index, temp), span);
                for name in order {
                    let slot = bindings[&name];
                    self.emit(Op::GetLocal(slot), span);
                    let name_index = self.name_index(&name);
                    self.emit(Op::DefineGlobal(name_index, declaration.constant), span);
                    if declaration.constant {
                        self.const_globals.insert(name.clone());
                    }
                    self.bound.insert(name);
                }
                self.unit().temp_top = temp;
                return Ok(());
            }
            let bindings = self.pattern_scope_bindings(pattern);
            let index = self.compile_pattern(pattern, &bindings, span)?;
            self.emit(Op::Destructure(index, temp), span);
            self.unit().temp_top = temp;
            return Ok(());
        }
        match &declaration.initializer {
            Some(initializer) => self.compile_expression(initializer)?,
            None => {
                self.emit(Op::Null, span);
            }
        }
        // Root-level declarations bind to globals; anything inside a
        // scope was pre-scanned into a slot.
        if self.unit_ref().scopes.is_empty() {
            if let Some(type_name) = &declaration.type_name {
                let resolved = self.resolved_type_name(type_name);
                self.unit()
                    .proto
                    .global_types
                    .insert(declaration.name.clone(), resolved);
            }
            let index = self.name_index(&declaration.name);
            self.emit(Op::DefineGlobal(index, declaration.constant), span);
            if declaration.constant {
                self.const_globals.insert(declaration.name.clone());
            }
            self.bound.insert(declaration.name.clone());
        } else if let Some(decl) = self
            .unit_ref()
            .current_scope()
            .names
            .get(&declaration.name)
            .copied()
        {
            self.emit_type_check(decl.slot, declaration.type_name.as_deref(), span);
            self.emit(Op::InitLocal(decl.slot), span);
        } else {
            // Declared in an enclosing scope of this unit but not this
            // one — cannot happen: the pre-scan of the declaring scope
            // always registers it. Fall back to a global define.
            let index = self.name_index(&declaration.name);
            self.emit(Op::DefineGlobal(index, declaration.constant), span);
        }
        Ok(())
    }

    /// The pattern's binding names resolved to slots of the current
    /// scope (the pre-scan declared every one of them there).
    fn pattern_scope_bindings(&self, pattern: &Pattern) -> HashMap<String, u16> {
        let mut bindings = HashMap::new();
        for name in pattern_binding_names(pattern) {
            if bindings.contains_key(&name) {
                continue;
            }
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(&name)
                .map_or(0, |decl| decl.slot);
            bindings.insert(name, slot);
        }
        bindings
    }

    fn compile_switch(
        &mut self,
        expression: &Expr,
        cases: &[crate::ast::SwitchCase],
        span: Span,
    ) -> Result<(), Diagnostic> {
        // Case bodies share the enclosing scope, so their `let`s are
        // pre-scanned there (reads before the declaration skip unrun
        // bindings through the fallback chain). At root there is no
        // scope — case declarations bind to globals, as in the reference.
        if !self.unit_ref().scopes.is_empty() {
            for case in cases {
                self.prescan(&case.body);
            }
        }
        // The discriminant and the matched flag live in temporaries;
        // case bodies share the enclosing scope, exactly like the
        // reference (which runs them in the enclosing environment).
        self.compile_expression(expression)?;
        let mark = self.unit().temp_top;
        let value_slot = self.unit().alloc_temp();
        self.emit(Op::SetTemp(value_slot), span);
        self.emit(Op::Pop, span);
        let matched = self.unit().alloc_temp();
        self.emit(Op::False, span);
        self.emit(Op::SetTemp(matched), span);
        self.emit(Op::Pop, span);
        for case in cases {
            // Once a clause has matched, every later clause body runs
            // unconditionally (fall-through) without re-testing its value.
            self.emit(Op::GetLocal(matched), span);
            let to_body = self.emit_jump(Op::JumpIfTrue, span);
            if let Some(value) = &case.value {
                self.compile_expression(value)?;
                self.emit(Op::GetLocal(value_slot), span);
                self.emit(Op::SwitchEq, span);
                let to_next = self.emit_jump(Op::JumpIfFalse, span);
                self.emit(Op::True, span);
                self.emit(Op::SetTemp(matched), span);
                self.emit(Op::Pop, span);
                self.patch(to_body);
                self.compile_statements(&case.body)?;
                self.patch(to_next);
            } else {
                // `default:` runs only when nothing has matched yet;
                // once something has, the JumpIfTrue above sends
                // execution straight to its body (fall-through).
                self.emit(Op::True, span);
                self.emit(Op::SetTemp(matched), span);
                self.emit(Op::Pop, span);
                self.patch(to_body);
                self.compile_statements(&case.body)?;
            }
        }
        self.unit().temp_top = mark;
        Ok(())
    }

    // ── pre-scan ────────────────────────────────────────────────────

    /// Register every binding the statements of the current scope will
    /// declare, so reads earlier in the scope resolve to the right cell.
    fn prescan(&mut self, statements: &[Stmt]) {
        for statement in statements {
            match &statement.kind {
                StmtKind::Variable(declaration) => {
                    if let Some(pattern) = &declaration.pattern {
                        for name in pattern_binding_names(pattern) {
                            if self.unit_ref().current_scope().names.contains_key(&name) {
                                continue;
                            }
                            self.unit().declare(&name, declaration.constant);
                        }
                    } else if !self
                        .unit_ref()
                        .current_scope()
                        .names
                        .contains_key(&declaration.name)
                    {
                        self.unit().declare(&declaration.name, declaration.constant);
                    }
                    // Else: redeclaration keeps the existing slot; the
                    // runtime `InitLocal` reports the duplicate.
                }
                StmtKind::Function(declaration) => {
                    if !self
                        .unit_ref()
                        .current_scope()
                        .names
                        .contains_key(&declaration.name)
                    {
                        self.unit().declare(&declaration.name, false);
                    }
                }
                StmtKind::Enum(declaration) => {
                    if !self
                        .unit_ref()
                        .current_scope()
                        .names
                        .contains_key(&declaration.name)
                    {
                        self.unit().declare(&declaration.name, false);
                    }
                }
                StmtKind::Switch { cases, .. } => {
                    for case in cases {
                        self.prescan(&case.body);
                    }
                }
                _ => {}
            }
        }
    }

    // ── patterns ─────────────────────────────────────────────────────

    /// Compile `pattern` into the current unit's pattern table, mapping
    /// each binding name to its slot through `bindings`.
    fn compile_pattern(
        &mut self,
        pattern: &Pattern,
        bindings: &HashMap<String, u16>,
        span: Span,
    ) -> Result<u32, Diagnostic> {
        let index = match pattern {
            Pattern::Wildcard => self.unit().proto.pattern_index(PatternProto::Wildcard),
            Pattern::Binding(name) => {
                let slot = bindings.get(name).copied().unwrap_or(0);
                self.unit().proto.pattern_index(PatternProto::Binding(slot))
            }
            Pattern::Literal(value) => {
                let index = self.pattern_literal_constant(value);
                self.unit()
                    .proto
                    .pattern_index(PatternProto::Literal(index))
            }
            Pattern::Undefined => self.unit().proto.pattern_index(PatternProto::Undefined),
            Pattern::Enum {
                enum_name,
                member_name,
            } => {
                let source = self.pattern_enum_source(enum_name);
                self.unit().proto.pattern_index(PatternProto::Enum {
                    source: Some(source),
                    member_name: member_name.clone(),
                })
            }
            Pattern::Array { items, rest_name } => {
                let mut compiled = Vec::with_capacity(items.len());
                for item in items {
                    compiled.push(self.compile_pattern(item, bindings, span)?);
                }
                let rest = rest_name
                    .as_ref()
                    .and_then(|name| bindings.get(name).copied());
                self.unit().proto.pattern_index(PatternProto::Array {
                    items: compiled,
                    rest,
                })
            }
            Pattern::Object { fields, rest_name } => {
                let mut compiled = Vec::with_capacity(fields.len());
                for field in fields {
                    let child = self.compile_pattern(&field.pattern, bindings, span)?;
                    compiled.push((field.name.clone(), child));
                }
                let rest = rest_name
                    .as_ref()
                    .and_then(|name| bindings.get(name).copied());
                self.unit().proto.pattern_index(PatternProto::Object {
                    fields: compiled,
                    rest,
                })
            }
            Pattern::Default {
                pattern,
                default_value,
            } => {
                let child = self.compile_pattern(pattern, bindings, span)?;
                let default_proto = self.compile_default_proto(default_value, span)?;
                self.unit().proto.pattern_index(PatternProto::Default {
                    pattern: child,
                    default_proto,
                })
            }
            Pattern::Or(alternatives) => {
                let mut compiled = Vec::with_capacity(alternatives.len());
                for alternative in alternatives {
                    compiled.push(self.compile_pattern(alternative, bindings, span)?);
                }
                self.unit().proto.pattern_index(PatternProto::Or(compiled))
            }
        };
        Ok(index)
    }

    /// The constant-pool entry for a literal pattern.
    fn pattern_literal_constant(&mut self, value: &LiteralValue) -> u32 {
        match value {
            LiteralValue::Int(value) => self.constant(Constant::Int(*value)),
            LiteralValue::Float(value) => self.constant(Constant::Float(*value)),
            LiteralValue::Str(value) => self.constant(Constant::Str(value.clone())),
            LiteralValue::Bool(value) => self.constant(Constant::Bool(*value)),
            LiteralValue::Null => self.constant(Constant::Null),
            LiteralValue::Undefined => self.constant(Constant::Str("undefined".to_string())),
        }
    }

    /// Pre-resolve an enum-pattern name through the outward binding
    /// chain. A missing binding means the arm does not match (the
    /// reference catches the failed lookup), so the chain ends at the
    /// global without raising.
    fn pattern_enum_source(&mut self, name: &str) -> PatternSource {
        match self.resolve_name_steps(name) {
            NameSteps::Global(index) => PatternSource::Global(index),
            NameSteps::Local(slot, fallbacks) => PatternSource::Local(slot, fallbacks),
            NameSteps::Upvalue(slot, fallbacks) => PatternSource::Upvalue(slot, fallbacks),
            NameSteps::NamespacePath(path) => PatternSource::Path(path),
        }
    }

    /// Compile the default expression of a destructuring `pattern =
    /// default` into a zero-argument nested proto (called by the VM when
    /// the incoming value is `null`).
    fn compile_default_proto(&mut self, value: &Expr, _span: Span) -> Result<u32, Diagnostic> {
        self.units.push(Unit::new("<default>"));
        if let Err(error) = self.compile_expression(value) {
            self.units.pop();
            return Err(error);
        }
        self.emit(Op::Return, value.span);
        let unit = self.units.pop().expect("default proto unit");
        let mut proto = unit.proto;
        proto.max_slots = unit.max_slots;
        let parent = self.units.last_mut().expect("parent unit");
        let index = u32_index(parent.proto.protos.len());
        parent.proto.protos.push(Rc::new(proto));
        Ok(index)
    }

    // ── name resolution helpers ─────────────────────────────────────

    /// The ordered outward resolution of `name`, capturing as needed.
    fn resolve_name_steps(&mut self, name: &str) -> NameSteps {
        let chain = self.lookup_chain(name);
        if chain.is_empty() {
            if let Some(path) = self.ns_member_path(name) {
                let indices = path
                    .iter()
                    .map(|part| self.name_index(part))
                    .collect::<Vec<_>>();
                return NameSteps::NamespacePath(indices);
            }
            return NameSteps::Global(self.name_index(name));
        }
        let depth = self.units.len() - 1;
        let (primary_depth, primary_slot) = chain[0];
        let mut fallbacks = Vec::new();
        for (bind_depth, slot) in &chain[1..] {
            let step = if *bind_depth == depth {
                Fallback::Local(*slot)
            } else {
                Fallback::Upvalue(self.ensure_capture(*bind_depth, *slot))
            };
            fallbacks.push(step);
        }
        let global = self.name_index(name);
        fallbacks.push(Fallback::Global(global));
        if primary_depth == depth {
            NameSteps::Local(primary_slot, fallbacks)
        } else {
            let upvalue = self.ensure_capture(primary_depth, primary_slot);
            NameSteps::Upvalue(upvalue, fallbacks)
        }
    }

    // ── declarations ────────────────────────────────────────────────

    fn compile_enum_declaration(
        &mut self,
        declaration: &crate::ast::EnumDecl,
        span: Span,
        in_namespace: bool,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        let mut members = Vec::with_capacity(declaration.members.len());
        for (index, member) in declaration.members.iter().enumerate() {
            match &member.value {
                Some(value) => self.compile_expression(value)?,
                None => {
                    self.emit_const_i64(i64::try_from(index).expect("member index fits i64"), span);
                }
            }
            let slot = self.unit().alloc_temp();
            self.emit(Op::SetTemp(slot), span);
            self.emit(Op::Pop, span);
            let member_name_index = self.name_index(&member.name);
            members.push((member_name_index, slot));
        }
        let name_index = self.name_index(&declaration.name);
        if in_namespace {
            let ns_temp = self.namespace_temp;
            self.emit(Op::GetLocal(ns_temp), span);
            self.emit(Op::NewEnum(name_index, members), span);
            self.emit(Op::DefineMember(name_index), span);
            self.emit(Op::Pop, span);
        } else if self.unit_ref().scopes.is_empty() {
            self.emit(Op::NewEnum(name_index, members), span);
            self.emit(Op::DefineGlobal(name_index, false), span);
            self.bound.insert(declaration.name.clone());
        } else {
            self.emit(Op::NewEnum(name_index, members), span);
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(&declaration.name)
                .map_or(0, |decl| decl.slot);
            self.emit(Op::InitLocal(slot), span);
        }
        self.unit().temp_top = mark;
        Ok(())
    }

    fn compile_function_declaration(
        &mut self,
        declaration: &FunctionDecl,
        span: Span,
        in_namespace: bool,
    ) -> Result<(), Diagnostic> {
        let hidden = Hidden {
            generic_parameters: declaration.generic_parameters.clone(),
            ..Hidden::default()
        };
        let proto = self.compile_function_unit(
            &declaration.name,
            &declaration.parameters,
            &declaration.body,
            span,
            false,
            declaration.is_async,
            &hidden,
        )?;
        let index = self.push_proto(proto);
        self.emit_function_binding(
            &declaration.name,
            index,
            &declaration.decorators,
            span,
            in_namespace,
        )
    }

    /// Emit the decorator application (if any) and the merge/define that
    /// binds a compiled function under `name` at root, in the current
    /// scope, or as a namespace member. Decorator expressions are
    /// evaluated in reverse source order and applied innermost first
    /// (sequentially through a parked temporary, matching the reference).
    fn emit_function_binding(
        &mut self,
        name: &str,
        proto_index: u32,
        decorators: &[Expr],
        span: Span,
        in_namespace: bool,
    ) -> Result<(), Diagnostic> {
        let name_index = self.name_index(name);
        if in_namespace {
            let ns_temp = self.namespace_temp;
            self.emit(Op::GetLocal(ns_temp), span);
        }
        self.emit(Op::Closure(proto_index), span);
        if !decorators.is_empty() {
            let temp = self.unit().alloc_temp();
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            for decorator in decorators.iter().rev() {
                self.compile_expression(decorator)?;
                self.emit(Op::GetLocal(temp), span);
                self.emit(Op::Call(1), span);
                self.emit(Op::AssertFunction(name_index), span);
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
            }
            self.emit(Op::GetLocal(temp), span);
            self.unit().temp_top = temp;
        }
        if in_namespace {
            // Stack: [ns, fn] → [ns].
            self.emit(Op::MergeMemberOverload(name_index), span);
            self.emit(Op::Pop, span);
        } else if self.unit_ref().scopes.is_empty() {
            self.emit(Op::MergeOverload(name_index), span);
            self.bound.insert(name.to_string());
        } else {
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(name)
                .map_or(0, |decl| decl.slot);
            self.emit(Op::MergeOverloadLocal(slot), span);
        }
        Ok(())
    }

    /// Build one function proto: a fresh unit with a single scope that
    /// holds the parameters, any hidden slots, and the body (the
    /// reference binds both into one environment).
    fn compile_function_unit(
        &mut self,
        name: &str,
        parameters: &[Parameter],
        body: &[Stmt],
        span: Span,
        is_arrow: bool,
        is_async: bool,
        hidden: &Hidden,
    ) -> Result<FunctionProto, Diagnostic> {
        let mut unit = Unit::new(name);
        unit.proto.is_arrow = is_arrow;
        unit.proto.is_async = is_async;
        unit.proto.is_method = hidden.this || hidden.context;
        unit.nested_classes = hidden.nested_classes.clone();
        // Defining a function never runs its body, so the reference's
        // location survives the nested unit untouched.
        let saved_location = self.loc_span;
        self.units.push(unit);
        let outcome = self.compile_function_contents(parameters, body, span, hidden);
        let mut unit = self.units.pop().expect("function unit");
        self.loc_span = saved_location;
        outcome?;
        unit.proto.max_slots = unit.max_slots;
        Ok(unit.proto)
    }

    /// The body of [`Self::compile_function_unit`]: scope, hidden slots,
    /// pre-scan, default-argument prologue, statements, and tail.
    fn compile_function_contents(
        &mut self,
        parameters: &[Parameter],
        body: &[Stmt],
        span: Span,
        hidden: &Hidden,
    ) -> Result<(), Diagnostic> {
        self.unit().push_scope();
        for (index, parameter) in parameters.iter().enumerate() {
            let slot = self.unit().declare(&parameter.name, false);
            debug_assert_eq!(slot as usize, index, "parameters occupy slots 0..n");
        }
        let mut context_slot = None;
        if hidden.context {
            context_slot = Some(self.unit().declare("__x_current_class__", false));
            self.unit().context_slot = context_slot;
        }
        if hidden.this {
            self.unit().declare("this", false);
        }
        if hidden.super_ {
            self.unit().declare("super", false);
        }
        if let Some(alias) = &hidden.class_alias {
            if let Some(context) = context_slot {
                let scope = self.unit().scopes.last_mut().expect("function scope");
                scope
                    .names
                    .insert(alias.clone(), SlotDecl { slot: context });
            }
        }
        self.prescan(body);
        let param_types = parameters
            .iter()
            .map(|parameter| {
                parameter
                    .type_name
                    .as_deref()
                    .map(|type_name| self.resolved_type_name(type_name))
            })
            .collect();
        {
            let proto = &mut self.unit().proto;
            proto.arity = u8_count(parameters.len());
            proto.params = parameters
                .iter()
                .map(|parameter| parameter.name.clone())
                .collect();
            proto.param_types = param_types;
            proto.generic_parameters = hidden.generic_parameters.clone();
            proto.param_has_default = parameters.iter().map(Parameter::has_default).collect();
            proto.rest_param = parameters
                .iter()
                .position(|parameter| parameter.is_rest)
                .map(u16_index);
            proto.required_arity = u8_count(
                parameters
                    .iter()
                    .filter(|parameter| {
                        !parameter.is_rest
                            && !parameter.has_default()
                            && !parameter
                                .type_name
                                .as_deref()
                                .is_some_and(|type_name| type_name.ends_with('?'))
                    })
                    .count(),
            );
            proto.context_slot = context_slot;
            proto.this_slot = if hidden.this {
                Some(u16_index(parameters.len() + usize::from(hidden.context)))
            } else {
                None
            };
            proto.super_slot = if hidden.super_ {
                let base = usize::from(hidden.context) + usize::from(hidden.this);
                Some(u16_index(parameters.len() + base))
            } else {
                None
            };
        }
        // Default-argument prologue: a missing argument runs the default
        // (or binds null for optional/`?` parameters).
        for (index, parameter) in parameters.iter().enumerate() {
            if parameter.is_rest {
                continue;
            }
            let slot = u16::try_from(index).expect("parameter index fits u16");
            let skip = self.emit(Op::JumpIfArgPresent(slot, 0), span);
            match &parameter.default_value {
                Some(default) => self.compile_expression(default)?,
                None => {
                    self.emit(Op::Null, span);
                }
            }
            self.emit(Op::InitLocal(slot), span);
            self.patch(skip);
        }
        self.compile_statements(body)?;
        self.emit(Op::Null, span);
        self.emit(Op::Return, span);
        Ok(())
    }

    /// Build a method as a wrapper proto plus its implementation proto.
    ///
    /// The wrapper is pushed FIRST and the method is built inside it, so
    /// the method's captures of class-unit names chain through the
    /// wrapper's frame. At class build the VM runs the wrapper with the
    /// class bound as context: it creates the method closure and applies
    /// the decorators (source order), returning the stored implementation.
    /// The wrapper carries only the class context; the method keeps its
    /// own hidden `this`/`super` slots, which the VM fills when the
    /// stored function is invoked.
    fn build_method_pair(
        &mut self,
        name: &str,
        parameters: &[Parameter],
        body: &[Stmt],
        decorators: &[Expr],
        span: Span,
        is_async: bool,
        method_hidden: &Hidden,
    ) -> Result<u32, Diagnostic> {
        let mut wrapper = Unit::new(name);
        wrapper.proto.is_method = false;
        self.units.push(wrapper);
        // The wrapper scope holds the context slot that decorator
        // expressions (and the method closure chain) resolve the class
        // name through.
        self.unit().push_scope();
        let context = self.unit().declare("__x_current_class__", false);
        self.unit().context_slot = Some(context);
        if let Some(class_alias) = &method_hidden.class_alias {
            let scope = self.unit().scopes.last_mut().expect("wrapper scope");
            scope
                .names
                .insert(class_alias.clone(), SlotDecl { slot: context });
        }
        let outcome = (|| -> Result<(), Diagnostic> {
            let method = self.compile_function_unit(
                name,
                parameters,
                body,
                span,
                false,
                is_async,
                method_hidden,
            )?;
            let method_index = self.push_proto(method);
            self.emit(Op::Closure(method_index), span);
            let temp = self.unit().alloc_temp();
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            for decorator in decorators.iter().rev() {
                self.compile_expression(decorator)?;
                self.emit(Op::GetLocal(temp), span);
                self.emit(Op::Call(1), span);
                let name_index = self.name_index(name);
                self.emit(Op::AssertFunction(name_index), span);
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
            }
            self.emit(Op::GetLocal(temp), span);
            self.emit(Op::Return, span);
            self.unit().temp_top = temp;
            Ok(())
        })();
        let base = self.unit().pop_scope();
        self.emit(Op::CloseTo(base), span);
        let mut wrapper = self.units.pop().expect("wrapper unit");
        outcome?;
        wrapper.proto.max_slots = wrapper.max_slots;
        wrapper.proto.context_slot = Some(context);
        let parent = self.units.last_mut().expect("parent unit");
        let index = u32_index(parent.proto.protos.len());
        parent.proto.protos.push(Rc::new(wrapper.proto));
        Ok(index)
    }

    /// Move `proto` into the current unit's proto table, returning its
    /// index.
    fn push_proto(&mut self, proto: FunctionProto) -> u32 {
        let parent = self.units.last_mut().expect("parent unit");
        let index = u32_index(parent.proto.protos.len());
        parent.proto.protos.push(Rc::new(proto));
        index
    }

    // ── loops ───────────────────────────────────────────────────────

    /// `for (var name in|of iterable) body`. The iterable is evaluated
    /// once; the binding and the body share one scope (the reference
    /// binds both into the per-iteration environment), freshened each
    /// iteration. `continue` hops to the next `IteratorHasNext` test.
    fn compile_for(
        &mut self,
        statement: &crate::ast::ForLoop,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        self.compile_expression(&statement.iterable)?;
        let iterator = self.unit().alloc_temp();
        let op = match statement.mode {
            crate::ast::ForMode::Of | crate::ast::ForMode::Legacy => Op::MakeIterator(0),
            crate::ast::ForMode::In => Op::MakeIterator(1),
        };
        self.emit(op, span);
        self.emit(Op::SetTemp(iterator), span);
        self.emit(Op::Pop, span);

        self.unit().push_scope();
        let loop_base = self.unit_ref().scopes.last().expect("scope").base;
        let cleanup_depth = self.unit().cleanups.len();
        self.unit().loops.push(LoopFrame {
            close_base: loop_base,
            cleanup_depth,
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
        });
        let pattern = statement.binding_pattern.as_ref();
        let bindings = if let Some(pattern) = pattern {
            for name in pattern_binding_names(pattern) {
                self.unit().declare(&name, statement.constant);
            }
            Some(self.pattern_scope_bindings(pattern))
        } else {
            self.unit().declare(&statement.variable, statement.constant);
            None
        };
        self.prescan(&statement.body);

        let top = self.here();
        self.emit(Op::GetLocal(iterator), span);
        self.emit(Op::IteratorHasNext, span);
        let to_end = self.emit_jump(Op::JumpIfFalse, span);
        self.emit(Op::GetLocal(iterator), span);
        self.emit(Op::IteratorNext, span);
        if let (Some(pattern), Some(bindings)) = (pattern, bindings) {
            let value = self.unit().alloc_temp();
            self.emit(Op::SetTemp(value), span);
            self.emit(Op::Pop, span);
            let index = self.compile_pattern(pattern, &bindings, span)?;
            self.emit(Op::Destructure(index, value), span);
            self.unit().temp_top = value;
        } else {
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(&statement.variable)
                .map_or(0, |decl| decl.slot);
            self.emit_type_check(slot, statement.type_name.as_deref(), span);
            self.emit(Op::InitLocal(slot), span);
        }
        self.compile_statements(&statement.body)?;
        self.emit(Op::CloseTo(loop_base), span);
        self.emit(Op::Jump(u32_index(top)), span);
        self.patch(to_end);
        let frame = self.unit().loops.pop().expect("loop frame");
        for jump in frame.break_jumps {
            self.patch(jump);
        }
        for jump in frame.continue_jumps {
            self.patch_to(jump, top);
        }
        self.unit().pop_scope();
        self.unit().temp_top = mark;
        Ok(())
    }

    /// `for (init; condition; increment) body`. Init/condition/increment
    /// share one scope; the body is a nested scope (so `let i` inside
    /// can shadow the loop variable). `continue` runs the increment.
    fn compile_classic_for(
        &mut self,
        statement: &crate::ast::ClassicFor,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        self.unit().push_scope();
        let loop_base = self.unit_ref().scopes.last().expect("scope").base;
        let cleanup_depth = self.unit().cleanups.len();
        let loop_index = self.unit().loops.len();
        self.unit().loops.push(LoopFrame {
            close_base: loop_base,
            cleanup_depth,
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
        });
        match &statement.initializer {
            Some(crate::ast::ClassicForInit::Variable(declaration)) => {
                // The initializer scope is empty (no pre-scan of a
                // classic-for head): declare the binding here so it takes
                // a local slot instead of falling through to a global
                // define — which would collide on the next `let` loop var.
                if let Some(pattern) = &declaration.pattern {
                    for name in pattern_binding_names(pattern) {
                        self.unit().declare(&name, declaration.constant);
                    }
                } else {
                    self.unit().declare(&declaration.name, declaration.constant);
                }
                self.compile_variable_declaration(declaration, span)?;
            }
            Some(crate::ast::ClassicForInit::Expression(expression)) => {
                self.compile_expression(expression)?;
                self.emit(Op::Pop, span);
            }
            None => {}
        }
        let top = self.here();
        let to_end = match &statement.condition {
            Some(condition) => {
                self.compile_expression(condition)?;
                Some(self.emit_jump(Op::JumpIfFalse, span))
            }
            None => None,
        };
        self.unit().push_scope();
        let body_base = self.unit_ref().scopes.last().expect("body").base;
        self.unit().loops[loop_index].close_base = body_base;
        self.prescan(&statement.body);
        self.compile_statements(&statement.body)?;
        self.unit().pop_scope();
        self.emit(Op::CloseTo(body_base), span);
        let increment = self.here();
        if let Some(expression) = &statement.increment {
            self.compile_expression(expression)?;
            self.emit(Op::Pop, span);
        }
        self.emit(Op::Jump(u32_index(top)), span);
        if let Some(to_end) = to_end {
            self.patch(to_end);
        }
        let frame = self.unit().loops.pop().expect("loop frame");
        for jump in frame.break_jumps {
            self.patch(jump);
        }
        for jump in frame.continue_jumps {
            self.patch_to(jump, increment);
        }
        self.unit().pop_scope();
        self.emit(Op::CloseTo(loop_base), span);
        self.unit().temp_top = mark;
        Ok(())
    }

    // ── try / catch / finally ───────────────────────────────────────

    /// Lower `try (resources) { body } catch … finally …`.
    ///
    /// One scope holds the resources and body declarations; resource
    /// initializers run before any handler range (the reference binds
    /// them outside its `try`, so their failures skip this statement's
    /// catches and `finally`). Normal exit closes the resources and
    /// jumps to `NFIN`; an exception in the body jumps to `close_ex`,
    /// where each close is wrapped in `Suppress` so a broken `close()`
    /// cannot mask the original error, then re-raises into the catch
    /// dispatch. Both `finally` copies run in a scope the `try`
    /// bindings are not visible from.
    #[allow(clippy::too_many_lines)]
    fn compile_try(
        &mut self,
        statement: &crate::ast::TryStatement,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        let scope_depth = self.unit().scopes.len();
        self.unit().push_scope();
        let res_base = self.unit_ref().scopes.last().expect("scope").base;
        for resource in &statement.resources {
            self.unit().declare(&resource.name, resource.constant);
        }
        self.prescan(&statement.body);
        for resource in &statement.resources {
            self.compile_expression(&resource.value)?;
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(&resource.name)
                .map_or(0, |decl| decl.slot);
            self.emit(Op::InitLocal(slot), span);
        }
        let resource_slots = if statement.resources.is_empty() {
            None
        } else {
            Some(
                statement
                    .resources
                    .iter()
                    .map(|resource| {
                        let slot = self
                            .unit_ref()
                            .current_scope()
                            .names
                            .get(&resource.name)
                            .map_or(0, |decl| decl.slot);
                        (slot, resource.name.clone())
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let resource_count = u16_index(statement.resources.len());
        self.unit().cleanups.push(CleanupFrame {
            resources: resource_slots.clone(),
            finally: statement.finally_body.clone(),
            scope_depth,
        });

        let body_start = self.here();
        self.compile_statements(&statement.body)?;
        let body_end = self.here();
        // Normal path: close the resources (a failure here is offerable
        // to this statement's catches, as in the reference), then skip
        // the exception path.
        if let Some(resources) = &resource_slots {
            for (slot, name) in resources.iter().rev() {
                let name_index = self.name_index(name);
                let context = self.context_operand();
                self.emit(Op::GetLocal(*slot), span);
                self.emit(Op::CloseResource(name_index, context), span);
            }
        }
        let to_nfin = self.emit_jump(Op::Jump, span);
        // Exception path: each close is guarded by `Suppress`, then the
        // original exception is re-raised into the catch dispatch.
        let close_ex = self.here();
        if let Some(resources) = &resource_slots {
            for (slot, name) in resources.iter().rev() {
                let name_index = self.name_index(name);
                let context = self.context_operand();
                self.emit(Op::GetLocal(*slot), span);
                let close = self.emit(Op::CloseResource(name_index, context), span);
                let end = self.here();
                self.unit().proto.handlers.push(Handler {
                    start: u32_index(close),
                    end: u32_index(end),
                    slot_base: res_base + resource_count,
                    stack_depth: 0,
                    kind: HandlerKind::Suppress,
                });
            }
        }
        self.emit(Op::RethrowPending, span);
        let catches_start = self.here();
        let mut clauses = Vec::with_capacity(statement.catches.len());
        let mut clause_jumps = Vec::with_capacity(statement.catches.len());
        for clause in &statement.catches {
            self.unit().push_scope();
            let clause_base = self.unit_ref().scopes.last().expect("clause").base;
            let bind_slot = self.unit().declare(&clause.name, false);
            self.prescan(&clause.body);
            let clause_start = self.here();
            self.compile_statements(&clause.body)?;
            self.unit().pop_scope();
            self.emit(Op::CloseTo(clause_base), span);
            clause_jumps.push(self.emit(Op::Jump(0), span)); // → NFIN
            clauses.push(crate::bytecode::CatchClause {
                types: clause.types.clone(),
                bind_slot,
                start: u32_index(clause_start),
                end: u32_index(self.here()),
            });
        }
        let ex_target = self.here();
        if let Some(finally_body) = &statement.finally_body {
            self.compile_finally_copy(finally_body, res_base, span)?;
            self.emit(Op::RethrowPending, span);
        }
        let nfin = self.here();
        self.patch(to_nfin);
        for jump in clause_jumps {
            self.patch_to(jump, nfin);
        }
        self.emit(Op::CloseTo(res_base), span);
        if let Some(finally_body) = &statement.finally_body {
            self.compile_finally_copy(finally_body, res_base, span)?;
        }
        self.unit().pop_scope();
        self.unit().temp_top = mark;
        self.unit().cleanups.pop();

        if resource_slots.is_some() {
            self.unit().proto.handlers.push(Handler {
                start: u32_index(body_start),
                end: u32_index(body_end),
                slot_base: res_base + resource_count,
                stack_depth: 0,
                kind: HandlerKind::ResourceClose {
                    target: u32_index(close_ex),
                },
            });
        }
        if !clauses.is_empty() {
            self.unit().proto.handlers.push(Handler {
                start: u32_index(body_start),
                end: u32_index(catches_start),
                slot_base: res_base,
                stack_depth: 0,
                kind: HandlerKind::Try { clauses },
            });
        }
        if statement.finally_body.is_some() {
            self.unit().proto.handlers.push(Handler {
                start: u32_index(body_start),
                end: u32_index(ex_target),
                slot_base: res_base,
                stack_depth: 0,
                kind: HandlerKind::Finally {
                    target: u32_index(ex_target),
                },
            });
        }
        Ok(())
    }

    /// Compile one `finally` body in a fresh scope whose bindings start
    /// at `base` (the `try` scope's level — its cells were just closed),
    /// so `let`s inside `finally` reuse the released slots.
    fn compile_finally_copy(
        &mut self,
        body: &[Stmt],
        base: u16,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.unit().temp_top = base;
        self.unit().push_scope();
        self.prescan(body);
        let outcome = self.compile_statements(body);
        let scope_base = self.unit().pop_scope();
        self.emit(Op::CloseTo(scope_base), span);
        self.unit().temp_top = base;
        outcome
    }

    // ── expressions ────────────────────────────────────────────────

    fn compile_expression(&mut self, expression: &Expr) -> Result<(), Diagnostic> {
        let span = expression.span;
        match &expression.kind {
            ExprKind::Literal(value) => {
                self.compile_literal(value, span);
                Ok(())
            }
            ExprKind::Identifier(name) => {
                self.loc_span = span;
                self.emit_read(name, span);
                Ok(())
            }
            ExprKind::Template(parts) => self.compile_template(parts, span),
            ExprKind::Array(array) => self.compile_array(array, span),
            ExprKind::Object(object) => self.compile_object(object, span),
            ExprKind::Spread(_) => {
                self.emit_throw_error("RuntimeException", "Unsupported expression 'Spread'", span);
                Ok(())
            }
            ExprKind::Unary { op, operand } => self.compile_unary(*op, operand, span),
            ExprKind::Binary { left, op, right } => self.compile_binary(left, *op, right, span),
            ExprKind::Conditional(conditional) => {
                self.compile_expression(&conditional.condition)?;
                let to_false = self.emit_jump(Op::JumpIfFalse, span);
                self.compile_expression(&conditional.when_true)?;
                let to_end = self.emit_jump(Op::Jump, span);
                self.patch(to_false);
                self.compile_expression(&conditional.when_false)?;
                self.patch(to_end);
                Ok(())
            }
            ExprKind::Assignment(assignment) => self.compile_assignment(assignment, span),
            ExprKind::Call {
                callee,
                arguments,
                type_arguments: _,
            } => self.compile_call(callee, arguments, span),
            ExprKind::Member { object, name } => {
                self.compile_expression(object)?;
                // The reference locates the member expression right
                // before the read itself.
                self.loc_span = span;
                let context = self.emit_context_setup(span);
                let name_index = self.name_index(name);
                match context {
                    Some(context) => self.emit(Op::GetPropertyCtx(name_index, context), span),
                    None => self.emit(Op::GetProperty(name_index), span),
                };
                Ok(())
            }
            ExprKind::Index { object, index } => {
                self.compile_expression(object)?;
                self.compile_expression(index)?;
                self.loc_span = span;
                self.emit(Op::GetIndex, span);
                Ok(())
            }
            ExprKind::OptionalChain(chain) => self.compile_optional_chain(chain, span),
            ExprKind::New {
                class_name,
                arguments,
            } => self.compile_new(class_name, arguments, span),
            ExprKind::This { is_super } => {
                let name = if *is_super { "super" } else { "this" };
                self.emit_read(name, span);
                Ok(())
            }
            ExprKind::Function(expression) => {
                let proto = self.compile_function_unit(
                    "<arrow>",
                    &expression.parameters,
                    &expression.body,
                    span,
                    expression.is_arrow,
                    expression.is_async,
                    &Hidden::default(),
                )?;
                let index = self.push_proto(proto);
                self.emit(Op::Closure(index), span);
                Ok(())
            }
            ExprKind::Match(expression) => self.compile_match(expression, span),
            ExprKind::Await(inner) => {
                self.compile_expression(inner)?;
                self.emit(Op::Await, span);
                Ok(())
            }
            ExprKind::ImportCall(call) => self.compile_import_call(call, span),
        }
    }

    fn compile_literal(&mut self, value: &LiteralValue, span: Span) {
        match value {
            LiteralValue::Int(value) => self.emit_const_i64(*value, span),
            LiteralValue::Float(value) => self.emit_const_f64(*value, span),
            LiteralValue::Str(value) => self.emit_const_str(value, span),
            LiteralValue::Bool(true) => {
                self.emit(Op::True, span);
            }
            LiteralValue::Bool(false) => {
                self.emit(Op::False, span);
            }
            LiteralValue::Null => {
                self.emit(Op::Null, span);
            }
            LiteralValue::Undefined => {
                self.emit(Op::Undefined, span);
            }
        }
    }

    /// `` `text {expr} more` `` — an empty base plus one `Add` per
    /// non-empty part; `Add` with a string operand stringifies the other
    /// side exactly like the reference's template join.
    fn compile_template(&mut self, parts: &[TemplatePart], span: Span) -> Result<(), Diagnostic> {
        let has_expression = parts
            .iter()
            .any(|part| matches!(part, TemplatePart::Expression(_)));
        if !has_expression {
            let mut text = String::new();
            for part in parts {
                if let TemplatePart::Text(chunk) = part {
                    text.push_str(chunk);
                }
            }
            self.emit_const_str(&text, span);
            return Ok(());
        }
        self.emit_const_str("", span);
        for part in parts {
            match part {
                TemplatePart::Text(chunk) if !chunk.is_empty() => {
                    self.emit_const_str(chunk, span);
                    self.emit(Op::Add, span);
                }
                TemplatePart::Text(_) => {}
                TemplatePart::Expression(expression) => {
                    self.compile_expression(expression)?;
                    self.emit(Op::Add, span);
                }
            }
        }
        Ok(())
    }

    fn compile_array(&mut self, array: &ArrayLiteral, span: Span) -> Result<(), Diagnostic> {
        self.emit(Op::NewArray(0), span);
        for item in &array.items {
            if let ExprKind::Spread(inner) = &item.kind {
                self.compile_expression(inner)?;
                self.emit(Op::ArraySpreadElement, span);
            } else {
                self.compile_expression(item)?;
                self.emit(Op::ArrayElement, span);
            }
        }
        Ok(())
    }

    fn compile_object(&mut self, object: &ObjectLiteral, span: Span) -> Result<(), Diagnostic> {
        self.emit(Op::NewObject(0), span);
        for entry in &object.entries {
            match &entry.key {
                None => {
                    let source = match &entry.value.kind {
                        ExprKind::Spread(inner) => inner.as_ref(),
                        _ => &entry.value,
                    };
                    self.compile_expression(source)?;
                    self.emit(Op::ObjectSpreadEntry, span);
                }
                Some(key) => {
                    // A numeric key (`200: value`) stays a real number key
                    // at runtime; unparseable keys fall back to strings.
                    let constant = if entry.key_is_number {
                        let trimmed = key.trim();
                        if trimmed.contains('.') {
                            match trimmed.parse::<f64>() {
                                Ok(value) => Constant::Float(value),
                                Err(_) => Constant::Str(key.clone()),
                            }
                        } else {
                            match trimmed.parse::<i64>() {
                                Ok(value) => Constant::Int(value),
                                Err(_) => Constant::Str(key.clone()),
                            }
                        }
                    } else {
                        Constant::Str(key.clone())
                    };
                    let index = self.constant(constant);
                    self.emit(Op::Constant(index), entry.span);
                    self.compile_expression(&entry.value)?;
                    self.emit(Op::ObjectEntry, span);
                }
            }
        }
        Ok(())
    }

    fn compile_unary(&mut self, op: UnaryOp, operand: &Expr, span: Span) -> Result<(), Diagnostic> {
        if op.is_update() {
            return self.compile_update(op, operand, span);
        }
        // The reference locates the unary expression before evaluating
        // the operand and once more before applying the operator.
        self.loc_span = span;
        self.compile_expression(operand)?;
        self.loc_span = span;
        let opcode = match op {
            UnaryOp::Not => Op::Not,
            UnaryOp::Negate => Op::Neg,
            UnaryOp::Positive => Op::Pos,
            _ => unreachable!("update operators handled above"),
        };
        self.emit(opcode, span);
        Ok(())
    }

    /// `++` / `--`: read the target once, compute the new value, run the
    /// deep-immutability guard, then write — evaluating a member/index
    /// target's object (and index) expression twice, as the reference
    /// does. The expression yields the updated value (prefix) or the
    /// original one (postfix).
    fn compile_update(
        &mut self,
        op: UnaryOp,
        operand: &Expr,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let delta: i8 = if matches!(op, UnaryOp::PreIncrement | UnaryOp::PostIncrement) {
            1
        } else {
            -1
        };
        let postfix = op.is_postfix();
        // The reference locates the update expression before reading the
        // target; the target's own reads may re-locate again, as below.
        self.loc_span = span;
        let mark = self.unit().temp_top;
        match &operand.kind {
            ExprKind::Identifier(name) => {
                self.emit_read(name, span);
                if postfix {
                    self.emit(Op::Dup, span);
                    self.emit(Op::Update(delta), span);
                    self.emit_write(name, span);
                    self.emit(Op::Pop, span);
                } else {
                    self.emit(Op::Update(delta), span);
                    self.emit_write(name, span);
                }
            }
            ExprKind::Member { object, name } => {
                // Read side.
                self.compile_expression(object)?;
                let read_context = self.emit_context_setup(span);
                let name_index = self.name_index(name);
                match read_context {
                    Some(context) => self.emit(Op::GetPropertyCtx(name_index, context), span),
                    None => self.emit(Op::GetProperty(name_index), span),
                };
                let old = self.unit().alloc_temp();
                self.emit(Op::SetTemp(old), span);
                self.emit(Op::Pop, span);
                self.emit(Op::GetLocal(old), span);
                self.emit(Op::Update(delta), span);
                let new = self.unit().alloc_temp();
                self.emit(Op::SetTemp(new), span);
                self.emit(Op::Pop, span);
                // Write side: guard, then re-evaluate the object.
                self.emit_const_guard(operand, "member", span);
                self.compile_expression(object)?;
                let write_context = self.emit_context_setup(span);
                self.emit(Op::GetLocal(new), span);
                match write_context {
                    Some(context) => self.emit(Op::SetPropertyCtx(name_index, context), span),
                    None => self.emit(Op::SetProperty(name_index), span),
                };
                if postfix {
                    self.emit(Op::Pop, span);
                    self.emit(Op::GetLocal(old), span);
                }
            }
            ExprKind::Index { object, index } => {
                // Read side: object then index, both evaluated once here.
                self.compile_expression(object)?;
                self.compile_expression(index)?;
                self.emit(Op::GetIndex, span);
                let old = self.unit().alloc_temp();
                self.emit(Op::SetTemp(old), span);
                self.emit(Op::Pop, span);
                self.emit(Op::GetLocal(old), span);
                self.emit(Op::Update(delta), span);
                let new = self.unit().alloc_temp();
                self.emit(Op::SetTemp(new), span);
                self.emit(Op::Pop, span);
                // Write side: guard, then re-evaluate object and index.
                self.emit_const_guard(operand, "element", span);
                self.compile_expression(object)?;
                self.compile_expression(index)?;
                self.emit(Op::GetLocal(new), span);
                self.emit(Op::SetIndex, span);
                if postfix {
                    self.emit(Op::Pop, span);
                    self.emit(Op::GetLocal(old), span);
                }
            }
            _ => {
                self.emit_throw_error("RuntimeException", "Invalid assignment target", span);
            }
        }
        self.unit().temp_top = mark;
        Ok(())
    }

    fn compile_binary(
        &mut self,
        left: &Expr,
        op: BinaryOp,
        right: &Expr,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match op {
            BinaryOp::And => {
                // `&&` yields a boolean: the truthiness of the side kept.
                self.compile_expression(left)?;
                self.emit(Op::Truthy, span);
                self.emit(Op::Dup, span);
                let to_end = self.emit_jump(Op::JumpIfFalse, span);
                self.emit(Op::Pop, span);
                self.compile_expression(right)?;
                self.emit(Op::Truthy, span);
                self.patch(to_end);
            }
            BinaryOp::Or => {
                self.compile_expression(left)?;
                self.emit(Op::Truthy, span);
                self.emit(Op::Dup, span);
                let to_end = self.emit_jump(Op::JumpIfTrue, span);
                self.emit(Op::Pop, span);
                self.compile_expression(right)?;
                self.emit(Op::Truthy, span);
                self.patch(to_end);
            }
            BinaryOp::NullishCoalesce => {
                // `??` keeps the raw operand (0, "", and false are kept).
                self.compile_expression(left)?;
                self.emit(Op::Dup, span);
                let to_end = self.emit_jump(Op::JumpIfNotNullish, span);
                self.emit(Op::Pop, span);
                self.compile_expression(right)?;
                self.patch(to_end);
            }
            _ => {
                self.compile_expression(left)?;
                self.compile_expression(right)?;
                // The reference locates the binary expression after both
                // operands evaluate and before applying the operator
                // (short-circuit operators never re-locate).
                self.loc_span = span;
                let opcode = match op {
                    BinaryOp::Add => Op::Add,
                    BinaryOp::Sub => Op::Sub,
                    BinaryOp::Mul => Op::Mul,
                    BinaryOp::Div => Op::Div,
                    BinaryOp::Mod => Op::Mod,
                    BinaryOp::Eq => Op::Eq,
                    BinaryOp::Ne => Op::Ne,
                    BinaryOp::StrictEq => Op::StrictEq,
                    BinaryOp::StrictNe => Op::StrictNe,
                    BinaryOp::Lt => Op::Lt,
                    BinaryOp::Le => Op::Le,
                    BinaryOp::Gt => Op::Gt,
                    BinaryOp::Ge => Op::Ge,
                    BinaryOp::In => Op::InOp,
                    BinaryOp::And | BinaryOp::Or | BinaryOp::NullishCoalesce => {
                        unreachable!("short-circuit operators handled above")
                    }
                };
                self.emit(opcode, span);
            }
        }
        Ok(())
    }

    /// `target = value` and the compound forms. The value evaluates
    /// first (as in the reference); a member/index target's object
    /// expression is evaluated again for the write, after the guard.
    fn compile_assignment(
        &mut self,
        assignment: &Assignment,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match &assignment.target {
            AssignmentTarget::Pattern(pattern) => {
                if assignment.op != AssignOp::Assign {
                    // The value still evaluates before the reference raises.
                    self.compile_expression(&assignment.value)?;
                    self.emit_throw_error(
                        "RuntimeException",
                        "Destructuring assignment only supports '='",
                        span,
                    );
                    return Ok(());
                }
                self.compile_expression(&assignment.value)?;
                let temp = self.unit().alloc_temp();
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
                let mut bindings = HashMap::new();
                let mut order = Vec::new();
                for name in pattern_binding_names(pattern) {
                    if bindings.contains_key(&name) {
                        continue;
                    }
                    let slot = self.unit().alloc_temp();
                    bindings.insert(name.clone(), slot);
                    order.push(name);
                }
                let index = self.compile_pattern(pattern, &bindings, span)?;
                self.emit(Op::Destructure(index, temp), span);
                for name in order {
                    let slot = bindings[&name];
                    self.emit(Op::GetLocal(slot), span);
                    self.emit_write(&name, span);
                    self.emit(Op::Pop, span);
                }
                self.emit(Op::GetLocal(temp), span);
                self.unit().temp_top = temp;
                // The reference re-locates to the assignment after its
                // value; destructuring never re-locates afterwards.
                self.loc_span = span;
                Ok(())
            }
            AssignmentTarget::Expr(target) => {
                let mark = self.unit().temp_top;
                let result = self.compile_assign_expr(target, assignment, span);
                self.unit().temp_top = mark;
                result
            }
        }
    }

    /// Assignment to an lvalue expression (identifier, member, index).
    #[allow(clippy::too_many_lines)]
    fn compile_assign_expr(
        &mut self,
        target: &Expr,
        assignment: &Assignment,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let compound = match assignment.op {
            AssignOp::Assign => None,
            AssignOp::Add => Some(Op::AddAssign),
            AssignOp::Sub => Some(Op::SubAssign),
            AssignOp::Mul => Some(Op::MulAssign),
            AssignOp::Div => Some(Op::DivAssign),
        };
        match &target.kind {
            ExprKind::Identifier(name) => {
                self.compile_expression(&assignment.value)?;
                // The reference re-locates to the assignment right after
                // the value evaluates; identifier writes never re-locate.
                self.loc_span = span;
                if let Some(opcode) = compound {
                    self.emit_read(name, span);
                    self.emit(opcode, span);
                }
                self.emit_write(name, span);
                Ok(())
            }
            ExprKind::Member { object, name } => {
                let name_index = self.name_index(name);
                match compound {
                    None => {
                        // Value first, then guard, then the object.
                        self.compile_expression(&assignment.value)?;
                        let temp = self.unit().alloc_temp();
                        self.emit(Op::SetTemp(temp), span);
                        self.emit(Op::Pop, span);
                        self.emit_const_guard(target, "member", span);
                        self.compile_expression(object)?;
                        let context = self.emit_context_setup(span);
                        self.emit(Op::GetLocal(temp), span);
                        match context {
                            Some(context) => {
                                self.emit(Op::SetPropertyCtx(name_index, context), span);
                            }
                            None => {
                                self.emit(Op::SetProperty(name_index), span);
                            }
                        }
                    }
                    Some(opcode) => {
                        // Value, read side, compute, guard, write side.
                        self.compile_expression(&assignment.value)?;
                        self.compile_expression(object)?;
                        let read_context = self.emit_context_setup(span);
                        match read_context {
                            Some(context) => {
                                self.emit(Op::GetPropertyCtx(name_index, context), span);
                            }
                            None => {
                                self.emit(Op::GetProperty(name_index), span);
                            }
                        }
                        self.emit(opcode, span);
                        let temp = self.unit().alloc_temp();
                        self.emit(Op::SetTemp(temp), span);
                        self.emit(Op::Pop, span);
                        self.emit_const_guard(target, "member", span);
                        self.compile_expression(object)?;
                        let write_context = self.emit_context_setup(span);
                        self.emit(Op::GetLocal(temp), span);
                        match write_context {
                            Some(context) => {
                                self.emit(Op::SetPropertyCtx(name_index, context), span);
                            }
                            None => {
                                self.emit(Op::SetProperty(name_index), span);
                            }
                        }
                    }
                }
                Ok(())
            }
            ExprKind::Index { object, index } => {
                match compound {
                    None => {
                        self.compile_expression(&assignment.value)?;
                        let temp = self.unit().alloc_temp();
                        self.emit(Op::SetTemp(temp), span);
                        self.emit(Op::Pop, span);
                        self.emit_const_guard(target, "element", span);
                        self.compile_expression(object)?;
                        self.compile_expression(index)?;
                        self.emit(Op::GetLocal(temp), span);
                        self.emit(Op::SetIndex, span);
                    }
                    Some(opcode) => {
                        self.compile_expression(&assignment.value)?;
                        self.compile_expression(object)?;
                        self.compile_expression(index)?;
                        self.emit(Op::GetIndex, span);
                        self.emit(opcode, span);
                        let temp = self.unit().alloc_temp();
                        self.emit(Op::SetTemp(temp), span);
                        self.emit(Op::Pop, span);
                        self.emit_const_guard(target, "element", span);
                        self.compile_expression(object)?;
                        self.compile_expression(index)?;
                        self.emit(Op::GetLocal(temp), span);
                        self.emit(Op::SetIndex, span);
                    }
                }
                Ok(())
            }
            _ => {
                // The value evaluates before the reference rejects the target.
                self.compile_expression(&assignment.value)?;
                self.emit_throw_error("RuntimeException", "Invalid assignment target", span);
                Ok(())
            }
        }
    }

    fn compile_call(
        &mut self,
        callee: &Expr,
        arguments: &[Expr],
        span: Span,
    ) -> Result<(), Diagnostic> {
        // `delete(target)` runs before its arguments (the reference
        // resolves the callee first so a missing key does not lose the
        // container), and only when the callee really is the builtin.
        if self.is_builtin_delete_callee(callee) {
            self.loc_span = span;
            return self.compile_delete_call(arguments, span);
        }
        self.compile_expression(callee)?;
        self.compile_call_arguments(arguments, span)?;
        // The reference locates the call after its arguments evaluate —
        // a chain built on this call then reports from there.
        self.loc_span = span;
        Ok(())
    }

    /// Push the evaluated arguments and invoke the callee on top of
    /// them. Spread arguments (or more than 255 of them) go through an
    /// intermediate array and `CallSpread`.
    fn compile_call_arguments(&mut self, arguments: &[Expr], span: Span) -> Result<(), Diagnostic> {
        match self.compile_argument_values(arguments, span)? {
            Some(argc) => self.emit(Op::Call(argc), span),
            None => self.emit(Op::CallSpread, span),
        };
        Ok(())
    }

    /// Push a call's argument values without emitting the call op.
    /// Returns `Some(argc)` for the fixed-argc form, or `None` when the
    /// spread array form was built and the caller must emit
    /// [`Op::CallSpread`].
    fn compile_argument_values(
        &mut self,
        arguments: &[Expr],
        span: Span,
    ) -> Result<Option<u8>, Diagnostic> {
        let has_spread = arguments
            .iter()
            .any(|argument| matches!(argument.kind, ExprKind::Spread(_)));
        if has_spread || arguments.len() > usize::from(u8::MAX) {
            self.emit(Op::NewArray(0), span);
            for argument in arguments {
                if let ExprKind::Spread(inner) = &argument.kind {
                    self.compile_expression(inner)?;
                    self.emit(Op::ArraySpreadElement, span);
                } else {
                    self.compile_expression(argument)?;
                    self.emit(Op::ArrayElement, span);
                }
            }
            return Ok(None);
        }
        for argument in arguments {
            self.compile_expression(argument)?;
        }
        let argc = u8::try_from(arguments.len()).expect("argc fits u8");
        Ok(Some(argc))
    }

    /// Whether `callee` resolves to the `delete` builtin — either the
    /// bare `delete(...)` spelling or `Object.delete(...)`. A user
    /// binding of either name disables the special path.
    fn is_builtin_delete_callee(&self, callee: &Expr) -> bool {
        match &callee.kind {
            ExprKind::Identifier(name) if name == "delete" => {
                self.resolves_to_global(name)
                    && self.ns_member_path(name).is_none()
                    && !self.bound.contains(name)
            }
            ExprKind::Member { object, name } if name == "delete" => {
                matches!(&object.kind, ExprKind::Identifier(object) if object == "Object")
                    && self.resolves_to_global("Object")
                    && self.ns_member_path("Object").is_none()
                    && !self.bound.contains("Object")
            }
            _ => false,
        }
    }

    /// The builtin `delete(...)` call: one `Member`/`Index` target (its
    /// container and key evaluate exactly once) or a compile-time error.
    fn compile_delete_call(&mut self, arguments: &[Expr], span: Span) -> Result<(), Diagnostic> {
        if arguments.len() != 1 {
            let message = format!(
                "delete expects exactly one argument, got {}",
                arguments.len()
            );
            self.emit_throw_error("IllegalArgumentException", &message, span);
            return Ok(());
        }
        let target = &arguments[0];
        // The reference points `delete` diagnostics at the target
        // expression, not the whole `delete(...)` call.
        match &target.kind {
            ExprKind::Member { object, name } => {
                self.compile_expression(object)?;
                let context = self.emit_context_setup(target.span).unwrap_or(NO_CONTEXT);
                let name_index = self.name_index(name);
                self.emit(Op::DeleteMember(name_index, context), target.span);
            }
            ExprKind::Index { object, index } => {
                self.compile_expression(object)?;
                self.compile_expression(index)?;
                self.emit(Op::DeleteIndex, target.span);
            }
            _ => {
                self.emit_throw_error(
                    "IllegalArgumentException",
                    "delete expects an object key or array index, for example \
                     delete(user.name) or delete(values[0])",
                    target.span,
                );
            }
        }
        Ok(())
    }

    /// `object?.name?.[index]?.(args)` — each link short-circuits the
    /// whole chain to `undefined` when its base is nullish and the link
    /// is optional; a non-optional link on a nullish base raises. An
    /// absent optional index ends the chain (as the reference does).
    fn compile_optional_chain(
        &mut self,
        chain: &OptionalChain,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.compile_expression(&chain.object)?;
        // The reference never re-locates during chain evaluation, so the
        // chain's own ops carry `loc_span` — the location the base
        // evaluation left behind — rather than the base node's span: an
        // identifier base reports the identifier, a literal base reports
        // whatever preceded the chain (its enclosing call callee or the
        // statement).
        let mark = self.unit().temp_top;
        let temp = self.unit().alloc_temp();
        self.emit(Op::SetTemp(temp), span);
        self.emit(Op::Pop, span);
        let mut end_jumps = Vec::new();
        for segment in &chain.segments {
            // The location at this segment's start: the reference raises
            // the nullish error before evaluating the segment's index
            // expression or call arguments.
            let segment_span = self.loc_span;
            self.emit(Op::GetLocal(temp), span);
            self.emit(Op::Dup, span);
            let to_nullish = self.emit_jump(Op::JumpIfNullish, span);
            // Not nullish: apply the link to the duplicated base.
            match &segment.kind {
                SegmentKind::Member(name) => {
                    let name_index = self.name_index(name);
                    if segment.optional {
                        let context = self.emit_context_setup(segment_span).unwrap_or(NO_CONTEXT);
                        self.emit(Op::GetOptionalMember(name_index, context), segment_span);
                    } else {
                        match self.emit_context_setup(segment_span) {
                            Some(context) => {
                                self.emit(Op::GetPropertyCtx(name_index, context), segment_span);
                            }
                            None => {
                                self.emit(Op::GetProperty(name_index), segment_span);
                            }
                        }
                    }
                }
                SegmentKind::Index(index) => {
                    self.compile_expression(index)?;
                    // The read runs after the index expression evaluates,
                    // which may have re-located (identifiers, calls, …).
                    let read_span = self.loc_span;
                    if segment.optional {
                        self.emit(Op::GetIndexOpt, read_span);
                    } else {
                        self.emit(Op::GetIndex, read_span);
                    }
                }
                SegmentKind::Call(arguments) => {
                    // The arguments evaluate first (each keeping its own
                    // locations); the call op then reports from wherever
                    // they left the reference's location.
                    let call = self.compile_argument_values(arguments, segment_span)?;
                    let call_span = self.loc_span;
                    match call {
                        Some(argc) => self.emit(Op::Call(argc), call_span),
                        None => self.emit(Op::CallSpread, call_span),
                    };
                }
            }
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            // An absent optional index ends the chain entirely; a
            // present `undefined` keeps chaining, as in the reference.
            if segment.optional && matches!(segment.kind, SegmentKind::Index(_)) {
                self.emit(Op::GetLocal(temp), span);
                self.emit(Op::Undefined, span);
                self.emit(Op::StrictEq, span);
                let to_end = self.emit_jump(Op::JumpIfTrue, span);
                end_jumps.push(to_end);
            }
            // The not-nullish path already consumed the duplicated base;
            // jump past this link's nullish handler, which expects the
            // base still on the stack.
            let to_resume = self.emit_jump(Op::Jump, span);
            // Nullish base of this link.
            self.patch(to_nullish);
            if segment.optional {
                self.emit(Op::Pop, span);
                self.emit(Op::Undefined, span);
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
                end_jumps.push(self.emit_jump(Op::Jump, span));
            } else {
                self.emit(Op::Dup, span);
                self.emit(Op::Undefined, span);
                self.emit(Op::StrictEq, span);
                let to_undefined = self.emit_jump(Op::JumpIfTrue, span);
                self.emit(Op::Pop, span);
                self.emit_throw_error(
                    "RuntimeException",
                    "Cannot continue optional chain from null",
                    segment_span,
                );
                self.patch(to_undefined);
                self.emit(Op::Pop, span);
                self.emit_throw_error(
                    "RuntimeException",
                    "Cannot continue optional chain from undefined",
                    segment_span,
                );
            }
            let resume = self.here();
            self.patch_to(to_resume, resume);
        }
        let end = self.here();
        for jump in end_jumps {
            self.patch_to(jump, end);
        }
        self.emit(Op::GetLocal(temp), span);
        self.unit().temp_top = mark;
        Ok(())
    }

    /// `new ClassName(arguments)` — the class resolves first (through
    /// the generic-free prefix of its name), then the arguments; the raw
    /// name travels in the op for the not-constructible error.
    fn compile_new(
        &mut self,
        class_name: &str,
        arguments: &[Expr],
        span: Span,
    ) -> Result<(), Diagnostic> {
        let resolved = class_name.split('<').next().unwrap_or(class_name);
        let parts: Vec<&str> = resolved.split('.').collect();
        self.emit_read(parts[0], span);
        for part in &parts[1..] {
            let index = self.name_index(part);
            self.emit(Op::GetProperty(index), span);
        }
        let name_index = self.name_index(class_name);
        let has_spread = arguments
            .iter()
            .any(|argument| matches!(argument.kind, ExprKind::Spread(_)));
        if has_spread || arguments.len() > usize::from(u8::MAX) {
            self.emit(Op::NewArray(0), span);
            for argument in arguments {
                if let ExprKind::Spread(inner) = &argument.kind {
                    self.compile_expression(inner)?;
                    self.emit(Op::ArraySpreadElement, span);
                } else {
                    self.compile_expression(argument)?;
                    self.emit(Op::ArrayElement, span);
                }
            }
            self.emit(Op::ConstructSpread(name_index), span);
        } else {
            for argument in arguments {
                self.compile_expression(argument)?;
            }
            let argc = u8::try_from(arguments.len()).expect("argc fits u8");
            self.emit(Op::Construct(argc, name_index), span);
        }
        Ok(())
    }

    /// `match value { arms }` — park the value, then per arm: bind the
    /// pattern into an arm scope, test it, run an optional guard with
    /// the bindings live, and yield the body (a block yields `null`).
    fn compile_match(
        &mut self,
        expression: &MatchExpression,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.compile_expression(&expression.value)?;
        let mark = self.unit().temp_top;
        let value_slot = self.unit().alloc_temp();
        self.emit(Op::SetTemp(value_slot), span);
        self.emit(Op::Pop, span);
        let base = self.unit().temp_top;
        let mut end_jumps = Vec::new();
        for arm in &expression.arms {
            self.unit().push_scope();
            for name in pattern_binding_names(&arm.pattern) {
                if !self.unit_ref().current_scope().names.contains_key(&name) {
                    self.unit().declare(&name, false);
                }
            }
            let bindings = self.pattern_scope_bindings(&arm.pattern);
            let pattern_index = self.compile_pattern(&arm.pattern, &bindings, span)?;
            self.emit(Op::MatchPattern(pattern_index, value_slot), span);
            let to_fail = self.emit_jump(Op::JumpIfFalse, span);
            let guard_jump = match &arm.guard {
                Some(guard) => {
                    self.compile_expression(guard)?;
                    Some(self.emit_jump(Op::JumpIfFalse, span))
                }
                None => None,
            };
            match &arm.body {
                MatchArmBody::Block(statements) => {
                    self.unit().push_scope();
                    self.prescan(statements);
                    self.compile_statements(statements)?;
                    let body_base = self.unit().pop_scope();
                    self.emit(Op::CloseTo(body_base), span);
                    // A block arm evaluates to null.
                    self.emit(Op::Null, span);
                }
                MatchArmBody::Expression(expression) => {
                    self.compile_expression(expression)?;
                }
            }
            end_jumps.push(self.emit_jump(Op::Jump, span));
            self.patch(to_fail);
            if let Some(guard_jump) = guard_jump {
                self.patch(guard_jump);
            }
            self.unit().pop_scope();
            self.emit(Op::CloseTo(base), span);
        }
        self.emit_throw_error("RuntimeException", "No pattern matched the value", span);
        let end = self.here();
        for jump in end_jumps {
            self.patch_to(jump, end);
        }
        self.emit(Op::CloseTo(base), span);
        self.unit().temp_top = mark;
        Ok(())
    }

    /// `import path.member(arguments)` — call the bound local name (an
    /// alias or the path's last segment) when anything binds it,
    /// otherwise walk the dotted path from the root.
    fn compile_import_call(&mut self, call: &ImportCall, span: Span) -> Result<(), Diagnostic> {
        // The reference locates the import call before resolving it and
        // again after its arguments evaluate.
        self.loc_span = span;
        let local = call.alias.clone().unwrap_or_else(|| {
            call.path
                .rsplit('.')
                .next()
                .unwrap_or(&call.path)
                .to_string()
        });
        let resolves_local = !self.lookup_chain(&local).is_empty()
            || self.ns_member_path(&local).is_some()
            || self.bound.contains(&local);
        if resolves_local {
            self.emit_read(&local, span);
        } else {
            let parts: Vec<&str> = call.path.split('.').collect();
            self.emit_read(parts[0], span);
            for part in &parts[1..] {
                let index = self.name_index(part);
                self.emit(Op::GetProperty(index), span);
            }
        }
        self.compile_call_arguments(&call.arguments, span)?;
        self.loc_span = span;
        Ok(())
    }

    /// Bind a `System.*` stdlib import to its local name.
    ///
    /// Resolves the dotted path from the `System` global and rebinds the
    /// last segment (or the alias) so `import System.io.Console` makes
    /// `Console` available. Short names of `System.Throwable*` branches are
    /// skipped without an alias: the builtin constructors already occupy
    /// those globals (Python's keep-builtin rule), and the namespace stays
    /// reachable through the full `System.Throwable...` path.
    fn compile_stdlib_import(
        &mut self,
        target: &crate::ast::ImportTarget,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if target.path != "System" && !target.path.starts_with("System.") {
            return Ok(()); // local-file import: bound in the decl pass
        }
        if target.path == "System" {
            // `import System` needs no binding — System is already global.
            return Ok(());
        }
        // Exception-hierarchy branches without an alias keep the builtin
        // constructor in the short-name slot (full path still resolves).
        if target.path.starts_with("System.Throwable") && target.alias.is_none() {
            return Ok(());
        }
        self.emit_import_binding(&target.path, target.alias.as_deref(), span);
        Ok(())
    }

    /// Emit one flat import binding: walk `path` from its root global and
    /// rebind the last segment (or `alias`). The loader has already
    /// stripped module-file prefixes, so `MyNamespace.greet` roots at a
    /// top-level namespace; `bound` records the local so later
    /// declarations (class parents, statements) resolve it.
    fn emit_import_binding(&mut self, path: &str, alias: Option<&str>, span: Span) {
        let local = alias.map_or_else(
            || path.rsplit('.').next().unwrap_or(path).to_string(),
            str::to_string,
        );
        let parts: Vec<&str> = path.split('.').collect();
        // Walk the dotted chain onto the stack.
        let first = self.name_index(parts[0]);
        self.emit(Op::GetGlobal(first), span);
        for part in &parts[1..] {
            let index = self.name_index(part);
            self.emit(Op::GetProperty(index), span);
        }
        let local_index = self.name_index(&local);
        self.emit(Op::RebindGlobal(local_index), span);
        self.bound.insert(local);
    }

    /// Emit the flat bindings of non-`System` file-import targets whose
    /// dotted root either sits in `namespace_roots` (when
    /// `rooted_in_namespaces`) or does not — the two passes of
    /// `compile_root_inner`. `System` targets are bound by the statement
    /// pass's `compile_stdlib_import`, unchanged.
    fn compile_file_import_bindings(
        &mut self,
        declarations: &[Decl],
        namespace_roots: &HashSet<&str>,
        rooted_in_namespaces: bool,
    ) -> Result<(), Diagnostic> {
        for declaration in declarations {
            self.current_file = declaration.source_name.clone().map(Rc::from);
            let DeclKind::Import(import) = &declaration.kind else {
                continue;
            };
            for target in &import.targets {
                if target.path == "System" || target.path.starts_with("System.") {
                    continue;
                }
                let root = target.path.split('.').next().unwrap_or("");
                if namespace_roots.contains(root) == rooted_in_namespaces {
                    self.emit_import_binding(
                        &target.path,
                        target.alias.as_deref(),
                        declaration.span,
                    );
                }
            }
        }
        Ok(())
    }

    // ── classes ────────────────────────────────────────────────────

    /// Compile one class (or interface) declaration: parent evaluation,
    /// member protos, the `Class` op, decorators, and the binding.
    fn compile_class(
        &mut self,
        declaration: &ClassDecl,
        span: Span,
        in_namespace: bool,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        let class_index = self.compile_class_proto(declaration, span)?;
        if in_namespace {
            let ns_temp = self.namespace_temp;
            self.emit(Op::GetLocal(ns_temp), span);
        }
        self.emit(Op::Class(class_index), span);
        if !declaration.decorators.is_empty() {
            let temp = self.unit().alloc_temp();
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            let name_index = self.name_index(&declaration.name);
            for decorator in declaration.decorators.iter().rev() {
                self.compile_expression(decorator)?;
                self.emit(Op::GetLocal(temp), span);
                self.emit(Op::Call(1), span);
                self.emit(Op::AssertClass(name_index), span);
                self.emit(Op::SetTemp(temp), span);
                self.emit(Op::Pop, span);
            }
            self.emit(Op::GetLocal(temp), span);
            self.unit().temp_top = temp;
        }
        if in_namespace {
            let name_index = self.name_index(&declaration.name);
            self.emit(Op::DefineMember(name_index), span);
            self.emit(Op::Pop, span);
        } else if self.unit_ref().scopes.is_empty() {
            let name_index = self.name_index(&declaration.name);
            self.emit(Op::DefineGlobal(name_index, false), span);
            self.bound.insert(declaration.name.clone());
        } else {
            let slot = self
                .unit_ref()
                .current_scope()
                .names
                .get(&declaration.name)
                .map_or(0, |decl| decl.slot);
            self.emit(Op::InitLocal(slot), span);
        }
        self.unit().temp_top = mark;
        Ok(())
    }

    /// Build a class prototype in the current unit without emitting or
    /// binding it. Used by [`Self::compile_class`] and by nested classes,
    /// whose wrapper function emits the class and returns it.
    #[allow(clippy::too_many_lines)]
    fn compile_class_proto(
        &mut self,
        declaration: &ClassDecl,
        span: Span,
    ) -> Result<u32, Diagnostic> {
        let nested_names: Vec<String> = declaration
            .members
            .iter()
            .filter_map(|member| match &member.kind {
                ClassMemberKind::NestedClass(nested) if !nested.is_interface => {
                    Some(nested.name.clone())
                }
                _ => None,
            })
            .collect();

        // The parent resolves through its raw name (generics included),
        // matching the reference — `extends Foo<int>` looks up `Foo<int>`.
        let parent_slot = match &declaration.parent_name {
            Some(parent_name) => {
                let parts: Vec<&str> = parent_name.split('.').collect();
                self.emit_read(parts[0], span);
                for part in &parts[1..] {
                    let index = self.name_index(part);
                    self.emit(Op::GetProperty(index), span);
                }
                let slot = self.unit().alloc_temp();
                self.emit(Op::SetTemp(slot), span);
                self.emit(Op::Pop, span);
                Some(slot)
            }
            None => None,
        };

        let mut methods = Vec::new();
        let mut fields = Vec::new();
        let mut nested = Vec::new();
        for member in &declaration.members {
            match &member.kind {
                ClassMemberKind::Field(field) => {
                    let init = match &field.initializer {
                        Some(value) => {
                            // Field initializers run with neither `this`
                            // nor sibling fields in scope — only the class
                            // access context and the class name alias.
                            let body = vec![Stmt::new(
                                StmtKind::Return(ReturnStatement {
                                    value: Some(value.clone()),
                                }),
                                member.span,
                            )];
                            let hidden = Hidden {
                                context: true,
                                this: false,
                                super_: false,
                                class_alias: Some(declaration.name.clone()),
                                nested_classes: nested_names.clone(),
                                generic_parameters: declaration.generic_parameters.clone(),
                            };
                            let proto = self.compile_function_unit(
                                &field.name,
                                &[],
                                &body,
                                member.span,
                                false,
                                false,
                                &hidden,
                            )?;
                            Some(self.push_proto(proto))
                        }
                        None => None,
                    };
                    fields.push(FieldProto {
                        name: field.name.clone(),
                        init,
                        is_static: field.modifiers.contains(&Modifier::Static),
                        visibility: visibility_of(&field.modifiers),
                        is_final: field.modifiers.contains(&Modifier::Final),
                        type_name: field
                            .type_name
                            .as_deref()
                            .map(|type_name| self.resolved_type_name(type_name)),
                    });
                }
                ClassMemberKind::Method(method) => {
                    let is_static = method.modifiers.contains(&Modifier::Static);
                    let mut generic_parameters = declaration.generic_parameters.clone();
                    generic_parameters.extend(method.generic_parameters.iter().cloned());
                    let hidden = Hidden {
                        context: true,
                        this: !is_static,
                        super_: !is_static && declaration.parent_name.is_some(),
                        class_alias: Some(declaration.name.clone()),
                        nested_classes: nested_names.clone(),
                        generic_parameters,
                    };
                    let wrapper = self.build_method_pair(
                        &method.name,
                        &method.parameters,
                        &method.body,
                        &method.decorators,
                        member.span,
                        method.is_async,
                        &hidden,
                    )?;
                    methods.push(MethodProto {
                        name: method.name.clone(),
                        proto: wrapper,
                        is_static,
                        is_constructor: method.name == declaration.name,
                        is_final: method.modifiers.contains(&Modifier::Final),
                        visibility: visibility_of(&method.modifiers),
                        signature: method
                            .parameters
                            .iter()
                            .map(|parameter| parameter.type_name.clone().unwrap_or_default())
                            .collect(),
                    });
                }
                ClassMemberKind::NestedClass(nested_class) => {
                    if nested_class.is_interface {
                        continue;
                    }
                    let proto =
                        self.compile_nested_class(nested_class, member.span, &nested_names)?;
                    let proto = self.push_proto(proto);
                    nested.push(NestedClassProto {
                        name: nested_class.name.clone(),
                        proto,
                    });
                }
                ClassMemberKind::MapEntry(_) => {}
            }
        }

        let class_proto = ClassProto {
            name: declaration.name.clone(),
            parent: parent_slot.map(ClassParent::Local),
            parent_name: declaration.parent_name.clone(),
            methods,
            fields,
            nested,
            implemented_types: declaration.implemented_types.clone(),
            generic_parameters: declaration.generic_parameters.clone(),
            is_final: declaration.modifiers.contains(&Modifier::Final),
        };
        let unit = self.unit();
        let index = u32_index(unit.proto.classes.len());
        unit.proto.classes.push(Rc::new(class_proto));
        Ok(index)
    }

    /// Compile a nested class as a wrapper function: the wrapper receives
    /// the enclosing class as hidden context, builds the nested class, and
    /// returns it so `Op::Class` can attach it to the outer class.
    fn compile_nested_class(
        &mut self,
        declaration: &ClassDecl,
        span: Span,
        siblings: &[String],
    ) -> Result<FunctionProto, Diagnostic> {
        let mut wrapper = Unit::new(declaration.name.clone());
        wrapper.proto.is_method = false;
        wrapper.nested_classes = siblings.to_vec();
        self.units.push(wrapper);
        self.unit().push_scope();
        let context = self.unit().declare("__x_current_class__", false);
        self.unit().context_slot = Some(context);
        let outcome = (|| -> Result<(), Diagnostic> {
            let class_index = self.compile_class_proto(declaration, span)?;
            self.emit(Op::Class(class_index), span);
            self.emit(Op::Return, span);
            Ok(())
        })();
        let base = self.unit().pop_scope();
        self.emit(Op::CloseTo(base), span);
        let mut wrapper = self.units.pop().expect("nested class wrapper unit");
        outcome?;
        wrapper.proto.max_slots = wrapper.max_slots;
        Ok(wrapper.proto)
    }

    /// True when the class's parent root name is not bound yet — the
    /// reference defers the definition until the import-alias pass has
    /// run (there are no aliases in v1, so only an undeclared root
    /// defers). Namespace members never defer.
    fn class_needs_deferral(&self, declaration: &ClassDecl) -> bool {
        let Some(parent_name) = &declaration.parent_name else {
            return false;
        };
        let root = parent_name
            .split('<')
            .next()
            .unwrap_or(parent_name)
            .trim()
            .split('.')
            .next()
            .unwrap_or("");
        !self.bound.contains(root)
    }

    // ── namespaces ─────────────────────────────────────────────────

    /// Compile `namespace a.b { … }`: walk/create the namespace chain
    /// from a `Null` root marker, then bind members in two passes
    /// (functions/classes/enums/nested namespaces first, in source
    /// order, then variables) exactly like the reference.
    fn compile_namespace(
        &mut self,
        declaration: &NamespaceDecl,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let mark = self.unit().temp_top;
        // Top-level namespaces chain onto the global scope marker; a
        // nested `namespace` chains onto the enclosing namespace value so
        // it becomes a member of its parent (the reference nests them —
        // `Outer.Inner` resolves, a bare `Inner` does not).
        if self.namespaces.is_empty() {
            self.emit(Op::Null, span);
        } else {
            self.emit(Op::GetLocal(self.namespace_temp), span);
        }
        let decl_index = self.name_index(&declaration.name);
        let parts = declaration
            .name
            .split('.')
            .map(str::to_string)
            .collect::<Vec<_>>();
        for part in &parts {
            let part_index = self.name_index(part);
            self.emit(Op::NamespacePart(part_index, decl_index), span);
        }
        let temp = self.unit().alloc_temp();
        self.emit(Op::SetTemp(temp), span);
        self.emit(Op::Pop, span);
        // The root segment becomes a program binding so a later
        // `class X extends N.Square` sees it as bound (no deferral).
        self.bound.insert(parts[0].clone());

        let outer_temp = self.namespace_temp;
        self.namespace_temp = temp;

        // Every member name the two passes below will bind, so
        // unqualified reads inside the body resolve through the path.
        let mut members = HashMap::new();
        for nested in &declaration.declarations {
            match &nested.kind {
                DeclKind::Function(function) => {
                    members.insert(function.name.clone(), false);
                }
                DeclKind::Class(class) => {
                    members.insert(class.name.clone(), false);
                }
                DeclKind::Enum(enum_declaration) => {
                    members.insert(enum_declaration.name.clone(), false);
                }
                DeclKind::Namespace(inner) => {
                    let first = inner.name.split('.').next().unwrap_or(&inner.name);
                    members.insert(first.to_string(), false);
                }
                DeclKind::Statement(statement) => {
                    if let StmtKind::Variable(declaration) = &statement.kind {
                        if let Some(pattern) = &declaration.pattern {
                            for name in pattern_binding_names(pattern) {
                                members.insert(name, declaration.constant);
                            }
                        } else {
                            members.insert(declaration.name.clone(), declaration.constant);
                        }
                    }
                }
                DeclKind::Import(_) | DeclKind::TypeAlias(_) | DeclKind::Package(_) => {}
            }
        }
        self.namespaces.push(NamespaceLevel {
            path: parts.clone(),
            members,
        });

        // Pass 1: everything but variables, in source order. An import
        // raises at the point it is reached (the rest never binds).
        for nested in &declaration.declarations {
            match &nested.kind {
                DeclKind::Function(function) => {
                    self.compile_function_declaration(function, nested.span, true)?;
                }
                DeclKind::Class(class) => {
                    self.compile_class(class, nested.span, true)?;
                }
                DeclKind::Enum(enum_declaration) => {
                    self.compile_enum_declaration(enum_declaration, nested.span, true)?;
                }
                DeclKind::Namespace(inner) => {
                    self.compile_namespace(inner, nested.span)?;
                }
                DeclKind::Import(_) => {
                    self.emit_throw_error(
                        "RuntimeException",
                        "Imports inside namespace blocks are not supported; \
                         import at module scope",
                        nested.span,
                    );
                }
                DeclKind::TypeAlias(_) | DeclKind::Package(_) | DeclKind::Statement(_) => {}
            }
        }
        // Pass 2: variables.
        for nested in &declaration.declarations {
            if let DeclKind::Statement(statement) = &nested.kind {
                if let StmtKind::Variable(declaration) = &statement.kind {
                    self.compile_namespace_variable(declaration, nested.span)?;
                }
            }
        }

        self.namespaces.pop();
        self.namespace_temp = outer_temp;
        self.unit().temp_top = mark;
        Ok(())
    }

    /// One `let`/`const` (or destructuring) bound as a namespace member.
    fn compile_namespace_variable(
        &mut self,
        declaration: &VarDecl,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let ns_temp = self.namespace_temp;
        if let Some(pattern) = &declaration.pattern {
            match &declaration.initializer {
                Some(initializer) => self.compile_expression(initializer)?,
                None => {
                    self.emit(Op::Null, span);
                }
            }
            let temp = self.unit().alloc_temp();
            self.emit(Op::SetTemp(temp), span);
            self.emit(Op::Pop, span);
            let mut bindings = HashMap::new();
            let mut order = Vec::new();
            for name in pattern_binding_names(pattern) {
                if bindings.contains_key(&name) {
                    continue;
                }
                let slot = self.unit().alloc_temp();
                bindings.insert(name.clone(), slot);
                order.push(name);
            }
            let index = self.compile_pattern(pattern, &bindings, span)?;
            self.emit(Op::Destructure(index, temp), span);
            for name in order {
                let slot = bindings[&name];
                self.emit(Op::GetLocal(ns_temp), span);
                self.emit(Op::GetLocal(slot), span);
                let name_index = self.name_index(&name);
                self.emit(Op::DefineMember(name_index), span);
                self.emit(Op::Pop, span);
            }
            self.unit().temp_top = temp;
            return Ok(());
        }
        self.emit(Op::GetLocal(ns_temp), span);
        match &declaration.initializer {
            Some(initializer) => self.compile_expression(initializer)?,
            None => {
                self.emit(Op::Null, span);
            }
        }
        let name_index = self.name_index(&declaration.name);
        self.emit(Op::DefineMember(name_index), span);
        self.emit(Op::Pop, span);
        Ok(())
    }

    // ── program ────────────────────────────────────────────────────

    /// Lower the whole program: namespaces, then functions/enums/classes
    /// (deferring classes whose parent root is not bound yet), then the
    /// statement pass in source order, then the entry tail.
    fn compile_root(&mut self, declarations: &[Decl]) -> Result<(), Diagnostic> {
        self.compile_root_inner(declarations)
            .map_err(|mut diagnostic| {
                if diagnostic.source_name.is_none() {
                    diagnostic.source_name = self
                        .current_file
                        .as_ref()
                        .map(std::string::ToString::to_string);
                }
                diagnostic
            })
    }

    fn compile_root_inner(&mut self, declarations: &[Decl]) -> Result<(), Diagnostic> {
        self.collect_type_aliases(declarations);
        let tail_span = declarations
            .last()
            .map_or_else(|| Span::at(1, 1), |declaration| declaration.span);

        for declaration in declarations {
            self.current_file = declaration.source_name.clone().map(Rc::from);
            if let DeclKind::Namespace(namespace) = &declaration.kind {
                self.compile_namespace(namespace, declaration.span)?;
            }
        }

        // File-import bindings (the loader rewrote every non-stdlib
        // target to a chain rooted at a top-level name): chains rooted at
        // a namespace bind right after the namespace pass — their values
        // exist already — while module-level roots (a `let`/function/
        // class the decl pass has yet to run) bind after the decl pass.
        // Both land before any top-level statement, and the early pass
        // puts `bound` names in place before class-parent deferral runs.
        let namespace_roots: HashSet<&str> = declarations
            .iter()
            .filter_map(|declaration| match &declaration.kind {
                DeclKind::Namespace(namespace) => {
                    Some(namespace.name.split('.').next().unwrap_or(&namespace.name))
                }
                _ => None,
            })
            .collect();
        self.compile_file_import_bindings(declarations, &namespace_roots, true)?;

        let mut deferred: Vec<(&ClassDecl, Span, Option<Rc<str>>)> = Vec::new();
        for declaration in declarations {
            self.current_file = declaration.source_name.clone().map(Rc::from);
            match &declaration.kind {
                DeclKind::Function(function) => {
                    self.compile_function_declaration(function, declaration.span, false)?;
                }
                DeclKind::Enum(enum_declaration) => {
                    self.compile_enum_declaration(enum_declaration, declaration.span, false)?;
                }
                DeclKind::Class(class) => {
                    if self.class_needs_deferral(class) {
                        deferred.push((
                            class,
                            declaration.span,
                            declaration.source_name.clone().map(Rc::from),
                        ));
                    } else {
                        self.compile_class(class, declaration.span, false)?;
                    }
                }
                _ => {}
            }
        }
        // Deferred classes run after everything that could bind their
        // parent root, without re-checking (as the reference does).
        for (class, span, file) in deferred {
            self.current_file = file;
            self.compile_class(class, span, false)?;
        }

        // Module-level import roots bind after the decl pass produced
        // their values (aliases over functions/classes need this), still
        // before the top-level statement pass reads them.
        self.compile_file_import_bindings(declarations, &namespace_roots, false)?;

        for declaration in declarations {
            self.current_file = declaration.source_name.clone().map(Rc::from);
            match &declaration.kind {
                DeclKind::Statement(statement) => self.compile_statement(statement)?,
                DeclKind::Import(import) => {
                    // Bind `System.*` stdlib paths into a local name (the
                    // last path segment, or the alias). Local-file imports
                    // stay no-ops: the loader merges their declarations.
                    for target in &import.targets {
                        self.compile_stdlib_import(target, declaration.span)?;
                    }
                    // An import carrying an inline call runs it here.
                    if let Some(statement) = &import.statement {
                        self.compile_statement(statement)?;
                    }
                }
                DeclKind::Function(_)
                | DeclKind::Class(_)
                | DeclKind::Enum(_)
                | DeclKind::Namespace(_)
                | DeclKind::TypeAlias(_)
                | DeclKind::Package(_) => {}
            }
        }

        // Synthetic tail instructions belong to no declaration; they
        // fall back to the entry file.
        self.current_file = None;
        if has_top_level_statements(declarations) {
            self.emit(Op::Null, tail_span);
        } else {
            self.emit(Op::AutoMain, tail_span);
        }
        self.emit(Op::Return, tail_span);
        Ok(())
    }
}

/// Whether the program runs top-level statements (the auto-main gate):
/// anything except declarations and bare identifier expression
/// statements, plus imports that carry an inline call.
fn has_top_level_statements(declarations: &[Decl]) -> bool {
    declarations
        .iter()
        .any(|declaration| match &declaration.kind {
            DeclKind::Function(_)
            | DeclKind::Class(_)
            | DeclKind::Enum(_)
            | DeclKind::TypeAlias(_)
            | DeclKind::Namespace(_) => false,
            DeclKind::Import(import) => import.statement.is_some(),
            DeclKind::Package(_) => true,
            DeclKind::Statement(statement) => match &statement.kind {
                StmtKind::Variable(_) => false,
                StmtKind::Expression(expression) => {
                    !matches!(expression.kind, ExprKind::Identifier(_))
                }
                _ => true,
            },
        })
}

/// The member's effective visibility (`private` beats `protected`
/// beats `public`, defaulting to `public`), as the reference reads it.
fn visibility_of(modifiers: &Modifiers) -> Visibility {
    if modifiers.contains(&Modifier::Private) {
        Visibility::Private
    } else if modifiers.contains(&Modifier::Protected) {
        Visibility::Protected
    } else {
        Visibility::Public
    }
}

/// Every name a pattern binds, in first-occurrence order with
/// duplicates collapsed — re-binding one name shares a slot, matching
/// the reference's environment dict.
fn pattern_binding_names(pattern: &Pattern) -> Vec<String> {
    let mut names = Vec::new();
    collect_pattern_bindings(pattern, &mut names);
    names
}

/// Append `pattern`'s bindings to `names`, skipping repeats.
fn collect_pattern_bindings(pattern: &Pattern, names: &mut Vec<String>) {
    let push = |name: &str, names: &mut Vec<String>| {
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    };
    match pattern {
        Pattern::Binding(name) => push(name, names),
        Pattern::Array { items, rest_name } => {
            for item in items {
                collect_pattern_bindings(item, names);
            }
            if let Some(rest) = rest_name {
                push(rest, names);
            }
        }
        Pattern::Object { fields, rest_name } => {
            for field in fields {
                collect_pattern_bindings(&field.pattern, names);
            }
            if let Some(rest) = rest_name {
                push(rest, names);
            }
        }
        Pattern::Default { pattern, .. } => collect_pattern_bindings(pattern, names),
        Pattern::Or(alternatives) => {
            for alternative in alternatives {
                collect_pattern_bindings(alternative, names);
            }
        }
        Pattern::Wildcard | Pattern::Literal(_) | Pattern::Undefined | Pattern::Enum { .. } => {}
    }
}
