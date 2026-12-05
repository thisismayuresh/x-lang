//! A conservative static type checker for the Rust pipeline.
//!
//! The reference checker is the largest unported component; this module
//! implements the pre-execution checks that are decidable from annotations
//! and literal/expression inference without requiring a full type solver.
//! Unknown constructs fall back to `any`, so the pass only reports definite
//! incompatibilities.

use std::collections::{HashMap, HashSet};

use crate::api::ErrorItem;
use crate::ast::{
    AssignOp, AssignmentTarget, BinaryOp, ClassDecl, ClassMemberKind, Decl, DeclKind, Expr,
    ExprKind, FunctionDecl, LiteralValue, Pattern, Stmt, StmtKind, TemplatePart, UnaryOp, VarDecl,
};
use crate::diagnostics::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    Any,
    Unknown,
    Void,
    Null,
    Undefined,
    Integer,
    Float,
    String,
    Boolean,
    Object,
    Record(Vec<RecordField>),
    Map(Box<Type>, Box<Type>),
    Array(Box<Type>),
    Named(String),
    Union(Vec<Type>),
    Nullable(Box<Type>),
}

impl Type {
    fn display(&self) -> String {
        match self {
            Self::Any | Self::Unknown => "any".to_string(),
            Self::Void => "void".to_string(),
            Self::Null => "null".to_string(),
            Self::Undefined => "undefined".to_string(),
            Self::Integer => "integer".to_string(),
            Self::Float => "float".to_string(),
            Self::String => "string".to_string(),
            Self::Boolean => "boolean".to_string(),
            Self::Object => "object".to_string(),
            Self::Record(fields) => {
                let text = fields
                    .iter()
                    .map(|field| format!("{}: {}", field.name, field.value.display()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{{ {text} }}")
            }
            Self::Map(key, value) => format!("Object<{}, {}>", key.display(), value.display()),
            Self::Array(inner) => format!("{}[]", inner.display()),
            Self::Named(name) => name.clone(),
            Self::Union(parts) => {
                let text = parts
                    .iter()
                    .map(Self::display)
                    .collect::<Vec<_>>()
                    .join("|");
                format!("({text})")
            }
            Self::Nullable(inner) => format!("{}?", inner.display()),
        }
    }

    fn is_numeric(&self) -> bool {
        matches!(self, Self::Integer | Self::Float)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordField {
    name: String,
    key: Type,
    value: Type,
}

#[derive(Clone, Debug)]
struct FunctionSig {
    name: String,
    parameters: Vec<(Type, bool)>,
    return_type: Option<Type>,
}

impl FunctionSig {
    fn return_or_unknown(&self) -> Type {
        self.return_type.clone().unwrap_or(Type::Unknown)
    }
}

#[derive(Clone, Debug)]
struct ReturnContext {
    expected: Option<Type>,
    void: bool,
    constructor: bool,
    saw_value: bool,
    kind: &'static str,
    name: String,
}

#[must_use]
pub fn check(declarations: &[Decl], source_name: &str) -> Vec<ErrorItem> {
    let mut checker = Checker::new(source_name);
    checker.collect_aliases(declarations);
    checker.collect_symbols(declarations);
    checker.declarations(declarations);
    checker.errors
}

struct Checker {
    fallback: String,
    errors: Vec<ErrorItem>,
    seen: HashSet<(String, u32, u32, String)>,
    aliases: HashMap<String, String>,
    known: HashSet<String>,
    parents: HashMap<String, String>,
    implements: HashMap<String, Vec<String>>,
    interfaces: HashSet<String>,
    enums: HashSet<String>,
    fields: HashMap<String, HashMap<String, Type>>,
    map_interfaces: HashMap<String, (Type, Type)>,
    methods: HashMap<(String, String), FunctionSig>,
    functions: HashMap<String, FunctionSig>,
    scopes: Vec<HashMap<String, Type>>,
    returns: Vec<ReturnContext>,
    current_class: Option<String>,
    active_file: String,
}

impl Checker {
    fn new(fallback: &str) -> Self {
        Self {
            fallback: fallback.to_string(),
            errors: Vec::new(),
            seen: HashSet::new(),
            aliases: HashMap::new(),
            known: HashSet::new(),
            parents: HashMap::new(),
            implements: HashMap::new(),
            interfaces: HashSet::new(),
            enums: HashSet::new(),
            fields: HashMap::new(),
            map_interfaces: HashMap::new(),
            methods: HashMap::new(),
            functions: HashMap::new(),
            scopes: vec![HashMap::new()],
            returns: Vec::new(),
            current_class: None,
            active_file: fallback.to_string(),
        }
    }

    fn collect_aliases(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            match &declaration.kind {
                DeclKind::TypeAlias(alias) => {
                    self.aliases
                        .insert(alias.name.clone(), alias.type_name.clone());
                    self.known.insert(alias.name.clone());
                }
                DeclKind::Namespace(namespace) => self.collect_aliases(&namespace.declarations),
                _ => {}
            }
        }
    }

    fn collect_symbols(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            match &declaration.kind {
                DeclKind::Class(class) => self.collect_class(class),
                DeclKind::Enum(item) => {
                    self.known.insert(item.name.clone());
                    self.enums.insert(item.name.clone());
                }
                DeclKind::Function(function) => {
                    self.functions
                        .insert(function.name.clone(), self.signature(function));
                }
                DeclKind::Statement(statement) => {
                    if let StmtKind::Function(function) = &statement.kind {
                        self.functions
                            .insert(function.name.clone(), self.signature(function));
                    }
                }
                DeclKind::Namespace(namespace) => self.collect_symbols(&namespace.declarations),
                DeclKind::TypeAlias(alias) => {
                    self.known.insert(alias.name.clone());
                }
                DeclKind::Import(_) | DeclKind::Package(_) => {}
            }
        }
    }

    fn collect_class(&mut self, class: &ClassDecl) {
        self.known.insert(class.name.clone());
        if class.is_interface {
            self.interfaces.insert(class.name.clone());
        }
        if let Some(parent) = &class.parent_name {
            self.parents.insert(class.name.clone(), parent.clone());
            self.known.insert(parent.clone());
        }
        for implemented in &class.implemented_types {
            self.known.insert(implemented.clone());
            self.implements
                .entry(class.name.clone())
                .or_default()
                .push(implemented.clone());
        }
        let mut fields = HashMap::new();
        for member in &class.members {
            match &member.kind {
                ClassMemberKind::Field(field) => {
                    fields.insert(
                        field.name.clone(),
                        self.annotation(field.type_name.as_deref()),
                    );
                }
                ClassMemberKind::Method(method) => {
                    let signature = self.signature(method);
                    self.methods
                        .insert((class.name.clone(), method.name.clone()), signature);
                }
                ClassMemberKind::MapEntry(entry) => {
                    if class.is_interface {
                        let key = self.annotation(Some(&entry.key_type));
                        let value_fields = entry
                            .members
                            .iter()
                            .map(|member| RecordField {
                                name: member.name.clone(),
                                key: Type::String,
                                value: self.annotation(member.type_name.as_deref()),
                            })
                            .collect();
                        self.map_interfaces
                            .insert(class.name.clone(), (key, Type::Record(value_fields)));
                    }
                }
                ClassMemberKind::NestedClass(nested) => {
                    self.collect_class(nested);
                }
            }
        }
        self.fields.insert(class.name.clone(), fields);
    }

    fn signature(&self, function: &FunctionDecl) -> FunctionSig {
        FunctionSig {
            name: function.name.clone(),
            parameters: function
                .parameters
                .iter()
                .map(|parameter| {
                    (
                        self.annotation(parameter.type_name.as_deref()),
                        parameter.is_rest,
                    )
                })
                .collect(),
            return_type: function
                .return_type
                .as_deref()
                .map(|text| self.annotation(Some(text))),
        }
    }

    fn declarations(&mut self, declarations: &[Decl]) {
        for declaration in declarations {
            let file = declaration
                .source_name
                .clone()
                .unwrap_or_else(|| self.fallback.clone());
            self.active_file.clone_from(&file);
            match &declaration.kind {
                DeclKind::Function(function) => {
                    self.function(function, declaration.span, &file, None);
                }
                DeclKind::Class(class) => self.class(class, &file),
                DeclKind::Namespace(namespace) => self.declarations(&namespace.declarations),
                DeclKind::Statement(statement) => self.statement(statement, &file),
                DeclKind::Enum(_)
                | DeclKind::TypeAlias(_)
                | DeclKind::Import(_)
                | DeclKind::Package(_) => {}
            }
        }
    }

    fn class(&mut self, class: &ClassDecl, file: &str) {
        if class.is_interface {
            return;
        }
        for member in &class.members {
            match &member.kind {
                ClassMemberKind::Field(field) => {
                    if let Some(initializer) = &field.initializer {
                        let annotated = self.annotation(field.type_name.as_deref());
                        let actual = self.infer(initializer);
                        if !self.compatible(&actual, &annotated) {
                            self.assignment_error(
                                &actual,
                                &annotated,
                                &field.name,
                                member.span,
                                file,
                            );
                        }
                    }
                }
                ClassMemberKind::Method(method) => {
                    self.current_class = Some(class.name.clone());
                    self.function(method, member.span, file, Some(&class.name));
                    self.current_class = None;
                }
                ClassMemberKind::MapEntry(_) => {}
                ClassMemberKind::NestedClass(nested) => self.class(nested, file),
            }
        }
    }

    fn function(
        &mut self,
        function: &FunctionDecl,
        span: Span,
        file: &str,
        class_name: Option<&str>,
    ) {
        self.active_file = file.to_string();
        let is_constructor = class_name.is_some_and(|class| {
            function.return_type.is_none()
                && (function.name == class || function.name == "constructor")
        });
        let kind = if is_constructor {
            "Constructor"
        } else if class_name.is_some() {
            "Method"
        } else {
            "Function"
        };
        let expected = if is_constructor {
            None
        } else {
            function
                .return_type
                .as_deref()
                .map(|text| self.annotation(Some(text)))
                .filter(|value| !matches!(value, Type::Any | Type::Unknown))
        };
        let void = matches!(expected, Some(Type::Void));
        let previous_class = self.current_class.clone();
        if class_name.is_some() {
            self.current_class = class_name.map(str::to_string);
        }
        self.scopes.push(HashMap::new());
        if let Some(class) = class_name {
            self.bind("this", Type::Named(class.to_string()));
        }
        for parameter in &function.parameters {
            self.bind(
                &parameter.name,
                self.annotation(parameter.type_name.as_deref()),
            );
        }
        self.returns.push(ReturnContext {
            expected: expected.clone(),
            void,
            constructor: is_constructor,
            saw_value: false,
            kind,
            name: function.name.clone(),
        });
        self.statements(&function.body, file);
        let context = self.returns.pop().expect("return context");
        if !context.saw_value
            && !context.void
            && !context.constructor
            && !contains_throw(&function.body)
        {
            if let Some(expected) = context.expected {
                self.error(
                    span,
                    file,
                    format!(
                        "{} '{}' must return a value of type '{}'",
                        context.kind,
                        context.name,
                        expected.display()
                    ),
                    Vec::new(),
                );
            }
        }
        self.scopes.pop();
        self.current_class = previous_class;
    }

    fn statements(&mut self, statements: &[Stmt], file: &str) {
        for statement in statements {
            self.statement(statement, file);
        }
    }

    fn statement(&mut self, statement: &Stmt, file: &str) {
        self.active_file = file.to_string();
        match &statement.kind {
            StmtKind::Block(statements) => {
                self.scopes.push(HashMap::new());
                self.statements(statements, file);
                self.scopes.pop();
            }
            StmtKind::Variable(variable) => {
                self.variable(variable, statement.span, file);
            }
            StmtKind::Function(function) => {
                self.function(function, statement.span, file, None);
            }
            StmtKind::Expression(expression) => {
                self.infer(expression);
            }
            StmtKind::If(if_statement) => {
                self.infer(&if_statement.condition);
                self.scopes.push(HashMap::new());
                self.statements(&if_statement.then_branch, file);
                self.scopes.pop();
                if let Some(else_branch) = &if_statement.else_branch {
                    self.statement(else_branch, file);
                }
            }
            StmtKind::While(while_statement) => {
                self.infer(&while_statement.condition);
                self.scopes.push(HashMap::new());
                self.statements(&while_statement.body, file);
                self.scopes.pop();
            }
            StmtKind::DoWhile(do_while) => {
                self.scopes.push(HashMap::new());
                self.statements(&do_while.body, file);
                self.scopes.pop();
                self.infer(&do_while.condition);
            }
            StmtKind::For(for_loop) => {
                let iterable = self.infer(&for_loop.iterable);
                let element = match iterable {
                    Type::Array(inner) => *inner,
                    _ => Type::Unknown,
                };
                self.scopes.push(HashMap::new());
                if !for_loop.variable.is_empty() {
                    let ty = for_loop
                        .type_name
                        .as_deref()
                        .map_or(element, |text| self.annotation(Some(text)));
                    self.bind(&for_loop.variable, ty);
                }
                if let Some(pattern) = &for_loop.binding_pattern {
                    self.bind_pattern(pattern);
                }
                self.statements(&for_loop.body, file);
                self.scopes.pop();
            }
            StmtKind::ClassicFor(classic_for) => {
                self.scopes.push(HashMap::new());
                if let Some(initializer) = &classic_for.initializer {
                    match initializer {
                        crate::ast::ClassicForInit::Variable(variable) => {
                            self.variable(variable, statement.span, file);
                        }
                        crate::ast::ClassicForInit::Expression(expression) => {
                            self.infer(expression);
                        }
                    }
                }
                if let Some(condition) = &classic_for.condition {
                    self.infer(condition);
                }
                if let Some(increment) = &classic_for.increment {
                    self.infer(increment);
                }
                self.statements(&classic_for.body, file);
                self.scopes.pop();
            }
            StmtKind::Switch { expression, cases } => {
                self.infer(expression);
                for case in cases {
                    if let Some(value) = &case.value {
                        self.infer(value);
                    }
                    self.scopes.push(HashMap::new());
                    self.statements(&case.body, file);
                    self.scopes.pop();
                }
            }
            StmtKind::Return(return_statement) => {
                self.return_statement(return_statement.value.as_ref(), statement.span, file);
            }
            StmtKind::Throw { value } => {
                self.infer(value);
            }
            StmtKind::Try(try_statement) => {
                self.scopes.push(HashMap::new());
                for resource in &try_statement.resources {
                    let annotated = self.annotation(resource.type_name.as_deref());
                    let actual = self.infer(&resource.value);
                    if !self.compatible(&actual, &annotated) {
                        self.assignment_error(
                            &actual,
                            &annotated,
                            &resource.name,
                            statement.span,
                            file,
                        );
                    }
                    self.bind(
                        &resource.name,
                        if matches!(annotated, Type::Any | Type::Unknown) {
                            actual
                        } else {
                            annotated
                        },
                    );
                }
                self.statements(&try_statement.body, file);
                self.scopes.pop();
                for catch in &try_statement.catches {
                    self.scopes.push(HashMap::new());
                    if !catch.name.is_empty() {
                        let ty = catch
                            .types
                            .as_deref()
                            .map_or(Type::Any, |text| self.annotation(Some(text)));
                        self.bind(&catch.name, ty);
                    }
                    self.statements(&catch.body, file);
                    self.scopes.pop();
                }
                if let Some(finally_body) = &try_statement.finally_body {
                    self.scopes.push(HashMap::new());
                    self.statements(finally_body, file);
                    self.scopes.pop();
                }
            }
            StmtKind::Enum(_) | StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn variable(&mut self, variable: &VarDecl, span: Span, file: &str) {
        let annotated = self.annotation(variable.type_name.as_deref());
        let mut binding = annotated.clone();
        if let Some(initializer) = &variable.initializer {
            let actual = self.infer(initializer);
            if !self.compatible(&actual, &annotated) {
                self.assignment_error(&actual, &annotated, &variable.name, span, file);
            }
            if matches!(annotated, Type::Any | Type::Unknown)
                && !matches!(
                    actual,
                    Type::Null | Type::Undefined | Type::Void | Type::Any | Type::Unknown
                )
            {
                binding = actual;
            }
        }
        if let Some(pattern) = &variable.pattern {
            self.bind_pattern(pattern);
            return;
        }
        if !variable.name.is_empty() {
            self.bind(&variable.name, binding);
        }
    }

    fn return_statement(&mut self, value: Option<&Expr>, span: Span, file: &str) {
        let Some(context) = self.returns.last().cloned() else {
            if let Some(value) = value {
                self.infer(value);
            }
            return;
        };
        if let Some(value) = value {
            if context.constructor {
                self.error(
                    span,
                    file,
                    "Constructors cannot return a value".to_string(),
                    Vec::new(),
                );
                return;
            }
            let actual = self.infer(value);
            if let Some(last) = self.returns.last_mut() {
                last.saw_value = true;
            }
            if context.void {
                let message = if context.name.is_empty() {
                    format!(
                        "A 'void' {} cannot return a value",
                        context.kind.to_lowercase()
                    )
                } else {
                    format!(
                        "{} '{}' is declared 'void' and cannot return a value",
                        context.kind, context.name
                    )
                };
                self.error(span, file, message, Vec::new());
                return;
            }
            if let Some(expected) = &context.expected {
                if !self.compatible(&actual, expected) {
                    let message = format!(
                        "Return type '{}' is not compatible with '{}'",
                        actual.display(),
                        expected.display()
                    );
                    let notes = self.incompatibility_notes(&actual, expected);
                    self.error(span, file, message, notes);
                }
            }
        } else {
            if let Some(last) = self.returns.last_mut() {
                last.saw_value = true;
            }
            // A bare `return;` is legal in a `void` function/method and in a
            // constructor; only a non-void return type needs a value.
            if context.void || context.constructor {
                return;
            }
            if let Some(expected) = &context.expected {
                let message = format!("Missing return value of type '{}'", expected.display());
                self.error(span, file, message, Vec::new());
            }
        }
    }

    fn infer(&mut self, expression: &Expr) -> Type {
        match &expression.kind {
            ExprKind::Literal(literal) => literal_type(literal),
            ExprKind::Identifier(name) => self.lookup(name).unwrap_or_else(|| {
                if self.enums.contains(name) {
                    Type::Named(name.clone())
                } else {
                    Type::Unknown
                }
            }),
            ExprKind::Template(parts) => {
                for part in parts {
                    if let TemplatePart::Expression(expression) = part {
                        self.infer(expression);
                    }
                }
                Type::String
            }
            ExprKind::Array(array) => {
                let element = self.array_element_type(&array.items);
                Type::Array(Box::new(element))
            }
            ExprKind::Object(object) => {
                let mut fields = Vec::new();
                let mut opaque = false;
                for entry in &object.entries {
                    if let Some(key) = &entry.key {
                        fields.push(RecordField {
                            name: key.clone(),
                            key: object_key_type(key, entry.key_is_number),
                            value: self.infer(&entry.value),
                        });
                    } else {
                        match self.infer(&entry.value) {
                            Type::Record(spread_fields) => fields.extend(spread_fields),
                            _ => opaque = true,
                        }
                    }
                }
                if opaque {
                    Type::Object
                } else {
                    Type::Record(fields)
                }
            }
            ExprKind::Spread(inner) => self.infer(inner),
            ExprKind::Unary { op, operand } => {
                let inner = self.infer(operand);
                match op {
                    UnaryOp::Not => Type::Boolean,
                    UnaryOp::Negate | UnaryOp::Positive => inner,
                    UnaryOp::PreIncrement
                    | UnaryOp::PreDecrement
                    | UnaryOp::PostIncrement
                    | UnaryOp::PostDecrement => inner,
                }
            }
            ExprKind::Binary { left, op, right } => {
                let left = self.infer(left);
                let right = self.infer(right);
                binary_type(&left, *op, &right)
            }
            ExprKind::Conditional(conditional) => {
                self.infer(&conditional.condition);
                let when_true = self.infer(&conditional.when_true);
                let when_false = self.infer(&conditional.when_false);
                merge_types(when_true, when_false)
            }
            ExprKind::Assignment(assignment) => {
                let actual = self.infer(&assignment.value);
                if assignment.op == AssignOp::Assign {
                    if let AssignmentTarget::Expr(target) = &assignment.target {
                        if let ExprKind::Identifier(name) = &target.kind {
                            let expected = self.lookup(name);
                            if let Some(expected) = expected {
                                if !self.compatible(&actual, &expected) {
                                    self.assignment_error(
                                        &actual,
                                        &expected,
                                        name,
                                        expression.span,
                                        &self.active_file.clone(),
                                    );
                                }
                            }
                        }
                    }
                }
                actual
            }
            ExprKind::Call {
                callee, arguments, ..
            } => self.call(callee, arguments, expression.span),
            ExprKind::Member { object, name } => {
                let object_type = self.infer(object);
                self.member_type(&object_type, name)
            }
            ExprKind::Index { object, index } => {
                let object_type = self.infer(object);
                self.infer(index);
                match object_type {
                    Type::Array(inner) => *inner,
                    _ => Type::Unknown,
                }
            }
            ExprKind::OptionalChain(chain) => {
                let mut current = self.infer(&chain.object);
                for segment in &chain.segments {
                    current = match &segment.kind {
                        crate::ast::SegmentKind::Member(name) => self.member_type(&current, name),
                        crate::ast::SegmentKind::Index(index) => {
                            let _ = self.infer(index);
                            Type::Unknown
                        }
                        crate::ast::SegmentKind::Call(arguments) => {
                            let _ = arguments
                                .iter()
                                .map(|argument| self.infer(argument))
                                .count();
                            Type::Unknown
                        }
                    };
                }
                current
            }
            ExprKind::New {
                class_name,
                arguments,
            } => {
                for argument in arguments {
                    self.infer(argument);
                }
                Type::Named(class_name.clone())
            }
            ExprKind::This { .. } => self
                .current_class
                .clone()
                .map_or(Type::Unknown, Type::Named),
            ExprKind::Function(_) => Type::Unknown,
            ExprKind::Match(matched) => {
                self.infer(&matched.value);
                let mut result = Type::Unknown;
                for arm in &matched.arms {
                    let arm_type = match &arm.body {
                        crate::ast::MatchArmBody::Expression(expression) => self.infer(expression),
                        crate::ast::MatchArmBody::Block(statements) => {
                            self.scopes.push(HashMap::new());
                            for statement in statements {
                                self.statement(statement, &self.active_file.clone());
                            }
                            self.scopes.pop();
                            Type::Unknown
                        }
                    };
                    result = merge_types(result, arm_type);
                }
                result
            }
            ExprKind::Await(inner) => {
                self.infer(inner);
                Type::Unknown
            }
            ExprKind::ImportCall(call) => {
                for argument in &call.arguments {
                    self.infer(argument);
                }
                Type::Unknown
            }
        }
    }

    fn call(&mut self, callee: &Expr, arguments: &[Expr], span: Span) -> Type {
        if let ExprKind::Identifier(name) = &callee.kind {
            return self.call_named(name, arguments, span);
        }
        let callee_type = self.infer(callee);
        if let ExprKind::Member { object, name } = &callee.kind {
            let object_type = self.infer(object);
            if let Type::Named(class) = object_type {
                if let Some(signature) = self.methods.get(&(class, name.clone())).cloned() {
                    let actual = arguments
                        .iter()
                        .map(|argument| self.infer(argument))
                        .collect::<Vec<_>>();
                    self.check_arguments(&signature.name, &signature, &actual, span);
                    return signature.return_or_unknown();
                }
            }
        }
        for argument in arguments {
            self.infer(argument);
        }
        let _ = callee_type;
        Type::Unknown
    }

    fn call_named(&mut self, name: &str, arguments: &[Expr], span: Span) -> Type {
        let signature = self.functions.get(name).cloned();
        let actual = arguments
            .iter()
            .map(|argument| self.infer(argument))
            .collect::<Vec<_>>();
        if let Some(signature) = signature {
            self.check_arguments(name, &signature, &actual, span);
            signature.return_or_unknown()
        } else {
            Type::Unknown
        }
    }

    fn check_arguments(
        &mut self,
        name: &str,
        signature: &FunctionSig,
        actual: &[Type],
        span: Span,
    ) {
        if actual.len() > signature.parameters.len()
            && !signature.parameters.iter().any(|(_, rest)| *rest)
        {
            return;
        }
        for (index, (actual, (expected, rest))) in
            actual.iter().zip(signature.parameters.iter()).enumerate()
        {
            if *rest {
                break;
            }
            if !self.compatible(actual, expected) {
                self.error(
                    span,
                    &self.active_file.clone(),
                    format!(
                        "Argument {} of '{}' has type '{}', expected '{}'",
                        index + 1,
                        name,
                        actual.display(),
                        expected.display()
                    ),
                    Vec::new(),
                );
            }
        }
    }

    fn member_type(&self, object: &Type, name: &str) -> Type {
        if let Type::Record(fields) = object {
            return fields
                .iter()
                .rev()
                .find(|field| field.name == name)
                .map_or(Type::Unknown, |field| field.value.clone());
        }
        let Type::Named(class) = object else {
            return Type::Unknown;
        };
        if self.enums.contains(class) {
            return Type::Named(class.clone());
        }
        let mut current = Some(class.clone());
        while let Some(class_name) = current {
            if let Some(fields) = self.fields.get(&class_name) {
                if let Some(field) = fields.get(name) {
                    return field.clone();
                }
            }
            current = self.parents.get(&class_name).cloned();
        }
        Type::Unknown
    }

    fn array_element_type(&mut self, items: &[Expr]) -> Type {
        let mut element: Option<Type> = None;
        for item in items {
            let item_type = self.infer(item);
            element = Some(match element {
                None => item_type,
                Some(previous) if previous == item_type => previous,
                Some(_) => Type::Any,
            });
        }
        element.unwrap_or(Type::Any)
    }

    fn bind_pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Binding(name) => self.bind(name, Type::Any),
            Pattern::Array { items, rest_name } => {
                for item in items {
                    self.bind_pattern(item);
                }
                if let Some(name) = rest_name {
                    self.bind(name, Type::Any);
                }
            }
            Pattern::Object { fields, rest_name } => {
                for field in fields {
                    self.bind_pattern(&field.pattern);
                }
                if let Some(name) = rest_name {
                    self.bind(name, Type::Any);
                }
            }
            Pattern::Default { pattern, .. } => self.bind_pattern(pattern),
            Pattern::Or(alternatives) => {
                for alternative in alternatives {
                    self.bind_pattern(alternative);
                }
            }
            Pattern::Wildcard | Pattern::Literal(_) | Pattern::Undefined | Pattern::Enum { .. } => {
            }
        }
    }

    fn annotation(&self, text: Option<&str>) -> Type {
        let Some(text) = text else {
            return Type::Any;
        };
        self.resolve(parse_annotation(text), &mut HashSet::new())
    }

    fn resolve(&self, ty: Type, seen: &mut HashSet<String>) -> Type {
        match ty {
            Type::Named(name) => {
                if let Some(alias) = self.aliases.get(&name) {
                    if seen.insert(name.clone()) {
                        return self.resolve(parse_annotation(alias), seen);
                    }
                }
                Type::Named(name)
            }
            Type::Array(inner) => Type::Array(Box::new(self.resolve(*inner, seen))),
            Type::Nullable(inner) => Type::Nullable(Box::new(self.resolve(*inner, seen))),
            Type::Union(parts) => Type::Union(
                parts
                    .into_iter()
                    .map(|part| self.resolve(part, seen))
                    .collect(),
            ),
            other => other,
        }
    }

    fn compatible(&self, source: &Type, target: &Type) -> bool {
        if matches!(source, Type::Any | Type::Unknown)
            || matches!(target, Type::Any | Type::Unknown)
        {
            return true;
        }
        if let Type::Union(parts) = source {
            return parts.iter().all(|part| self.compatible(part, target));
        }
        if let Type::Union(parts) = target {
            return parts.iter().any(|part| self.compatible(source, part));
        }
        if let Type::Nullable(inner) = source {
            return matches!(target, Type::Nullable(_)) || self.compatible(inner, target);
        }
        if matches!(source, Type::Null | Type::Undefined) {
            return matches!(
                target,
                Type::Nullable(_) | Type::Null | Type::Undefined | Type::Object
            );
        }
        if let Type::Nullable(inner) = target {
            return self.compatible(source, inner);
        }
        if let (Type::Record(source_fields), Type::Record(target_fields)) = (source, target) {
            return target_fields.iter().all(|target_field| {
                source_fields
                    .iter()
                    .rev()
                    .find(|field| field.name == target_field.name)
                    .is_some_and(|field| self.compatible(&field.value, &target_field.value))
            });
        }
        if let Type::Record(fields) = source {
            match target {
                Type::Named(target) if self.map_interfaces.contains_key(target) => {
                    let (key, value) = &self.map_interfaces[target];
                    return fields.iter().all(|field| {
                        self.compatible(&field.key, key) && self.compatible(&field.value, value)
                    });
                }
                Type::Named(target) if self.interfaces.contains(target) => {
                    return self.record_satisfies_interface(fields, target);
                }
                Type::Map(key, value) => {
                    return fields.iter().all(|field| {
                        self.compatible(&field.key, key) && self.compatible(&field.value, value)
                    });
                }
                Type::Named(target) if self.enums.contains(target) => return false,
                Type::Named(_) | Type::Object => return true,
                _ => {}
            }
        }
        if let Type::Map(source_key, source_value) = source {
            match target {
                Type::Map(target_key, target_value) => {
                    return self.compatible(source_key, target_key)
                        && self.compatible(source_value, target_value);
                }
                Type::Named(target) => {
                    if let Some((key, value)) = self.map_interfaces.get(target) {
                        return self.compatible(source_key, key)
                            && self.compatible(source_value, value);
                    }
                    return !self.enums.contains(target);
                }
                Type::Object => return true,
                _ => {}
            }
        }
        if let Type::Named(source_name) = source {
            if let Type::Map(target_key, target_value) = target {
                if let Some((key, value)) = self.map_interfaces.get(source_name) {
                    return self.compatible(key, target_key)
                        && self.compatible(value, target_value);
                }
            }
        }
        match (source, target) {
            (_, Type::Object) => true,
            (Type::Array(left), Type::Array(right)) => self.compatible(left, right),
            (Type::Array(_), _) => false,
            (_, Type::Array(_)) => matches!(source, Type::Object | Type::Any | Type::Unknown),
            (Type::Integer, Type::Float) => true,
            (Type::Integer, Type::Integer)
            | (Type::Float, Type::Float)
            | (Type::String, Type::String)
            | (Type::Boolean, Type::Boolean)
            | (Type::Void, Type::Void)
            | (Type::Null, Type::Null)
            | (Type::Undefined, Type::Undefined) => true,
            (Type::Named(left), Type::Named(right)) => self.is_subtype(left, right),
            _ => false,
        }
    }

    fn incompatibility_notes(&self, actual: &Type, target: &Type) -> Vec<String> {
        let Type::Record(fields) = actual else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut notes = Vec::new();
        let interface = match target {
            Type::Named(interface) => interface,
            Type::Map(_, value) => {
                let Type::Named(interface) = value.as_ref() else {
                    return Vec::new();
                };
                if self.interfaces.contains(interface) {
                    notes.push(format!(
                        "`Object<{interface}>` is a map; return `{interface}` for a single object"
                    ));
                }
                interface
            }
            _ => return Vec::new(),
        };
        if !self.interfaces.contains(interface) {
            return Vec::new();
        }
        let prefix = if matches!(target, Type::Map(_, _)) {
            "map value "
        } else {
            ""
        };
        for (name, expected) in self.interface_required_fields(interface, &mut seen) {
            match fields.iter().rev().find(|field| field.name == name) {
                None => notes.push(format!(
                    "{prefix}missing required member `{name}: {}`",
                    expected.display()
                )),
                Some(field) if !self.compatible(&field.value, &expected) => notes.push(format!(
                    "{prefix}member `{name}`: expected `{}`, found `{}`",
                    expected.display(),
                    field.value.display()
                )),
                Some(_) => {}
            }
        }
        notes
    }

    fn record_satisfies_interface(&self, fields: &[RecordField], interface: &str) -> bool {
        let mut seen = HashSet::new();
        for (name, expected) in self.interface_required_fields(interface, &mut seen) {
            let Some(field) = fields.iter().rev().find(|field| field.name == name) else {
                return false;
            };
            if !self.compatible(&field.value, &expected) {
                return false;
            }
        }
        true
    }

    fn interface_required_fields(
        &self,
        interface: &str,
        seen: &mut HashSet<String>,
    ) -> Vec<(String, Type)> {
        if !seen.insert(interface.to_string()) {
            return Vec::new();
        }
        let mut required = Vec::new();
        if let Some(parent) = self.parents.get(interface) {
            if self.interfaces.contains(parent) {
                required.extend(self.interface_required_fields(parent, seen));
            }
        }
        if let Some(fields) = self.fields.get(interface) {
            required.extend(fields.iter().map(|(name, ty)| (name.clone(), ty.clone())));
        }
        required
    }

    fn is_subtype(&self, source: &str, target: &str) -> bool {
        if source == target {
            return true;
        }
        if !self.known.contains(source) || !self.known.contains(target) {
            return true;
        }
        let mut current = self.parents.get(source).cloned();
        while let Some(name) = current {
            if name == target {
                return true;
            }
            current = self.parents.get(&name).cloned();
        }
        self.implements
            .get(source)
            .is_some_and(|types| types.iter().any(|name| self.is_subtype(name, target)))
    }

    fn assignment_error(
        &mut self,
        actual: &Type,
        expected: &Type,
        name: &str,
        span: Span,
        file: &str,
    ) {
        self.error(
            span,
            file,
            format!(
                "Cannot assign '{}' to '{}' of type '{}'",
                actual.display(),
                name,
                expected.display()
            ),
            vec![format!(
                "expected `{}`, found `{}`",
                expected.display(),
                actual.display()
            )],
        );
    }

    fn bind(&mut self, name: &str, ty: Type) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    fn error(&mut self, span: Span, file: &str, message: String, notes: Vec<String>) {
        let key = (
            message.clone(),
            span.start.line,
            span.start.column,
            file.to_string(),
        );
        if !self.seen.insert(key) {
            return;
        }
        let (end_line, end_column) = if span.end.line == span.start.line {
            (Some(span.end.line), Some(span.end.column))
        } else {
            (None, None)
        };
        self.errors.push(ErrorItem {
            kind: "type",
            message,
            line: (span.start.line > 0).then_some(span.start.line),
            column: (span.start.column > 0).then_some(span.start.column),
            file: Some(file.to_string()),
            notes,
            helps: Vec::new(),
            end_line,
            end_column,
        });
    }
}

fn literal_type(literal: &LiteralValue) -> Type {
    match literal {
        LiteralValue::Int(_) => Type::Integer,
        LiteralValue::Float(_) => Type::Float,
        LiteralValue::Str(_) => Type::String,
        LiteralValue::Bool(_) => Type::Boolean,
        LiteralValue::Null => Type::Null,
        LiteralValue::Undefined => Type::Undefined,
    }
}

fn binary_type(left: &Type, op: BinaryOp, right: &Type) -> Type {
    match op {
        BinaryOp::Add => {
            if matches!(left, Type::String) || matches!(right, Type::String) {
                Type::String
            } else if left.is_numeric() && right.is_numeric() {
                if matches!(left, Type::Float) || matches!(right, Type::Float) {
                    Type::Float
                } else {
                    Type::Integer
                }
            } else {
                Type::Unknown
            }
        }
        BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
            if left.is_numeric() && right.is_numeric() {
                if matches!(left, Type::Float) || matches!(right, Type::Float) {
                    Type::Float
                } else {
                    Type::Integer
                }
            } else {
                Type::Unknown
            }
        }
        BinaryOp::Eq
        | BinaryOp::Ne
        | BinaryOp::StrictEq
        | BinaryOp::StrictNe
        | BinaryOp::Lt
        | BinaryOp::Le
        | BinaryOp::Gt
        | BinaryOp::Ge
        | BinaryOp::In => Type::Boolean,
        BinaryOp::And | BinaryOp::Or | BinaryOp::NullishCoalesce => Type::Unknown,
    }
}

fn merge_types(left: Type, right: Type) -> Type {
    if left == right {
        return left;
    }
    match (&left, &right) {
        (Type::Any | Type::Unknown, _) | (_, Type::Any | Type::Unknown) => Type::Any,
        (Type::Null, _) => Type::Nullable(Box::new(right)),
        (_, Type::Null) => Type::Nullable(Box::new(left)),
        _ => Type::Union(vec![left, right]),
    }
}

fn parse_annotation(text: &str) -> Type {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("var") || text.eq_ignore_ascii_case("any") {
        return Type::Any;
    }
    if text.starts_with("record{") {
        return Type::Unknown;
    }
    let parts = split_top_level(text, '|');
    if parts.len() > 1 {
        return Type::Union(parts.into_iter().map(parse_annotation).collect());
    }
    let nullable = text.ends_with('?');
    let mut text = text.trim_end_matches('?');
    let mut dimensions = 0;
    while text.ends_with("[]") {
        dimensions += 1;
        text = &text[..text.len() - 2];
    }
    let base = if let Some((generic, arguments)) = split_generic(text) {
        if generic.eq_ignore_ascii_case("object") {
            match arguments.as_slice() {
                // One-argument `Object<T>` is the single-object form used by
                // the reference: it denotes `T` (an interface/object shape),
                // not a string-keyed map. Two arguments stay maps.
                [value] => return parse_annotation(value),
                [key, value] => {
                    return Type::Map(
                        Box::new(parse_annotation(key)),
                        Box::new(parse_annotation(value)),
                    );
                }
                _ => {}
            }
        }
        Type::Unknown
    } else {
        match text.to_ascii_lowercase().as_str() {
            "integer" | "int" => Type::Integer,
            "float" | "number" | "double" => Type::Float,
            "string" | "str" => Type::String,
            "boolean" | "bool" => Type::Boolean,
            "object" => Type::Object,
            "void" => Type::Void,
            "null" => Type::Null,
            "undefined" => Type::Undefined,
            "function" => Type::Unknown,
            _ => Type::Named(text.to_string()),
        }
    };
    let mut ty = base;
    for _ in 0..dimensions {
        ty = Type::Array(Box::new(ty));
    }
    if nullable {
        ty = Type::Nullable(Box::new(ty));
    }
    ty
}

fn object_key_type(key: &str, is_number: bool) -> Type {
    if !is_number {
        return Type::String;
    }
    if key.contains('.') {
        Type::Float
    } else {
        Type::Integer
    }
}

fn split_generic(text: &str) -> Option<(&str, Vec<&str>)> {
    let open = text.find('<')?;
    let inner = text.strip_suffix('>')?.get(open + 1..)?;
    Some((text[..open].trim(), split_top_level(inner, ',')))
}

fn split_top_level(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (index, character) in text.char_indices() {
        match character {
            '<' | '(' | '{' | '[' => depth += 1,
            '>' | ')' | '}' | ']' => depth = (depth - 1).max(0),
            _ if character == separator && depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

fn contains_throw(statements: &[Stmt]) -> bool {
    statements.iter().any(|statement| match &statement.kind {
        StmtKind::Throw { .. } => true,
        StmtKind::Block(body) => contains_throw(body),
        StmtKind::If(if_statement) => {
            contains_throw(&if_statement.then_branch)
                || if_statement
                    .else_branch
                    .as_deref()
                    .is_some_and(|branch| contains_throw(std::slice::from_ref(branch)))
        }
        StmtKind::While(while_statement) => contains_throw(&while_statement.body),
        StmtKind::DoWhile(do_while) => contains_throw(&do_while.body),
        StmtKind::For(for_loop) => contains_throw(&for_loop.body),
        StmtKind::ClassicFor(classic_for) => contains_throw(&classic_for.body),
        StmtKind::Try(try_statement) => {
            contains_throw(&try_statement.body)
                || try_statement
                    .catches
                    .iter()
                    .any(|catch| contains_throw(&catch.body))
                || try_statement
                    .finally_body
                    .as_ref()
                    .is_some_and(|body| contains_throw(body))
        }
        StmtKind::Switch { cases, .. } => cases.iter().any(|case| contains_throw(&case.body)),
        _ => false,
    })
}
