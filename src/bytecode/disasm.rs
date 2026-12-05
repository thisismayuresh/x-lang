//! Human-readable bytecode listings for debugging and tests.

use std::fmt::Write as _;

use super::chunk::{Constant, FunctionProto, Program};
use super::op::{Fallback, Op};

/// Render a whole program as nested listings (root function first, then
/// every nested function and class body in order).
pub fn disassemble_program(program: &Program) -> String {
    let mut output = String::new();
    disassemble_function(&mut output, &program.root, 0);
    output
}

/// Append one function's listing to `output`, indenting nested prototypes
/// by `depth` levels.
pub fn disassemble_function(output: &mut String, function: &FunctionProto, depth: usize) {
    let indent = "  ".repeat(depth);
    let _ = writeln!(
        output,
        "{indent}== {} (arity {}) ==",
        function.name, function.arity
    );
    for (index, op) in function.code.iter().enumerate() {
        let _ = writeln!(
            output,
            "{indent}{index:04} {}{} {}",
            function.lines.get(index).copied().unwrap_or(0),
            function.columns.get(index).copied().unwrap_or(0),
            format_op(op, function)
        );
    }
    for nested in &function.protos {
        let _ = writeln!(output);
        disassemble_function(output, nested, depth + 1);
    }
    for class in &function.classes {
        let _ = writeln!(
            output,
            "{indent}  -- class {} ({} methods, {} fields) --",
            class.name,
            class.methods.len(),
            class.fields.len()
        );
    }
}

/// Format a single instruction with its operands resolved against the
/// function's pools.
#[allow(clippy::too_many_lines)]
pub fn format_op(op: &Op, function: &FunctionProto) -> String {
    let mnemonic = op.mnemonic();
    match op {
        Op::Constant(index) => {
            let constant = function
                .constants
                .get(*index as usize)
                .map_or_else(|| format!("<bad constant {index}>"), format_constant);
            format!("{mnemonic} {index}  ; {constant}")
        }
        Op::GetGlobal(index)
        | Op::SetGlobal(index)
        | Op::MergeOverload(index)
        | Op::MergeMemberOverload(index)
        | Op::DefineMember(index)
        | Op::NewNamespace(index)
        | Op::AssertFunction(index)
        | Op::AssertClass(index)
        | Op::ConstructSpread(index)
        | Op::RebindGlobal(index) => {
            let name = function
                .names
                .get(*index as usize)
                .map_or("<bad name>", String::as_str);
            format!("{mnemonic} {index}  ; {name}")
        }
        Op::DefineGlobal(index, is_const) => {
            let name = function
                .names
                .get(*index as usize)
                .map_or("<bad name>", String::as_str);
            if *is_const {
                format!("{mnemonic} {index}  ; const {name}")
            } else {
                format!("{mnemonic} {index}  ; {name}")
            }
        }
        Op::NamespacePart(part, decl) => {
            let part_name = function
                .names
                .get(*part as usize)
                .map_or("<bad name>", String::as_str);
            let decl_name = function
                .names
                .get(*decl as usize)
                .map_or("<bad name>", String::as_str);
            format!("{mnemonic} {part} {decl}  ; {part_name} ({decl_name})")
        }
        Op::DeleteMember(index, context)
        | Op::GetOptionalMember(index, context)
        | Op::CloseResource(index, context) => {
            let name = function
                .names
                .get(*index as usize)
                .map_or("<bad name>", String::as_str);
            format!("{mnemonic} {index} {context}  ; {name}")
        }
        Op::GetProperty(index) | Op::SetProperty(index) => {
            let name = function
                .names
                .get(*index as usize)
                .map_or("<bad name>", String::as_str);
            format!("{mnemonic} {index}  ; .{name}")
        }
        Op::Construct(argc, index) => {
            let name = function
                .names
                .get(*index as usize)
                .map_or("<bad name>", String::as_str);
            format!("{mnemonic} {argc} {index}  ; {name}")
        }
        Op::Closure(index) | Op::Class(index) => {
            let label = if let Op::Class(_) = op {
                function.classes.get(*index as usize).map_or_else(
                    || format!("<bad class {index}>"),
                    |class| class.name.clone(),
                )
            } else {
                function.protos.get(*index as usize).map_or_else(
                    || format!("<bad proto {index}>"),
                    |nested| nested.name.clone(),
                )
            };
            format!("{mnemonic} {index}  ; {label}")
        }
        Op::Jump(target)
        | Op::JumpIfFalse(target)
        | Op::JumpIfTrue(target)
        | Op::JumpIfNotNullish(target)
        | Op::JumpIfNullish(target) => format!("{mnemonic} -> {target}"),
        Op::JumpIfArgPresent(param, target) => format!("{mnemonic} {param} -> {target}"),
        Op::GetLocalOr(slot, chain) | Op::GetUpvalueOr(slot, chain) => {
            let steps: Vec<String> = chain
                .iter()
                .map(|step| format_fallback(step, function))
                .collect();
            format!("{mnemonic} {slot}  ; {}", steps.join(" -> "))
        }
        Op::GetLocal(slot) | Op::SetLocal(slot) | Op::SetTemp(slot) | Op::InitLocal(slot) => {
            format!("{mnemonic} {slot}")
        }
        Op::MatchPattern(index, slot) | Op::Destructure(index, slot) => {
            let label = function.patterns.get(*index as usize).map_or_else(
                || format!("<bad pattern {index}>"),
                |pattern| format!("{pattern:?}"),
            );
            format!("{mnemonic} {index} {slot}  ; {label}")
        }
        Op::ThrowError(name_index, message_index) => {
            let name = function
                .constants
                .get(*name_index as usize)
                .map_or_else(|| format!("<bad constant {name_index}>"), format_constant);
            let message = function.constants.get(*message_index as usize).map_or_else(
                || format!("<bad constant {message_index}>"),
                format_constant,
            );
            format!("{mnemonic} {name_index} {message_index}  ; {name}: {message}")
        }
        _ => mnemonic.to_string(),
    }
}

fn format_constant(constant: &Constant) -> String {
    match constant {
        Constant::Null => "null".to_string(),
        Constant::Int(value) => value.to_string(),
        Constant::Float(value) => format!("{value:?}"),
        Constant::Str(value) => format!("{value:?}"),
        Constant::Bool(value) => value.to_string(),
    }
}

fn format_fallback(fallback: &Fallback, function: &FunctionProto) -> String {
    match fallback {
        Fallback::Local(slot) => format!("local {slot}"),
        Fallback::Upvalue(index) => format!("upvalue {index}"),
        Fallback::Global(index) => function.names.get(*index as usize).map_or_else(
            || format!("global {index}"),
            |name| format!("global {name}"),
        ),
    }
}
