//! Bytecode container for the X virtual machine.
//!
//! This crate is deliberately value-agnostic: constants are stored as
//! [`Constant`] here and only become runtime [`Value`]s inside `crate::vm`,
//! which keeps the dependency graph acyclic.
//!
//! [`Value`]: crate::runtime

mod chunk;
mod disasm;
mod op;

pub use chunk::{
    CatchClause, ClassParent, ClassProto, Constant, FieldProto, FunctionProto, Handler,
    HandlerKind, MethodProto, NestedClassProto, PatternProto, PatternSource, Program, UpvalueDesc,
    Visibility,
};
pub use disasm::{disassemble_function, disassemble_program, format_op};
pub use op::{Fallback, NO_CONTEXT, Op};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_table_interns_and_reuses() {
        let mut function = FunctionProto::new("main");
        let first = function.name_index("length");
        let second = function.name_index("length");
        let third = function.name_index("push");
        assert_eq!(first, second);
        assert_ne!(first, third);
        assert_eq!(function.names, ["length", "push"]);
    }

    #[test]
    fn constant_pool_deduplicates() {
        let mut function = FunctionProto::new("main");
        let first = function.constant_index(Constant::Int(7));
        let second = function.constant_index(Constant::Int(7));
        let third = function.constant_index(Constant::Str("x".into()));
        assert_eq!(first, second);
        assert_ne!(first, third);
        assert_eq!(function.constants.len(), 2);
    }

    #[test]
    fn emit_records_source_positions() {
        let mut function = FunctionProto::new("main");
        let index = function.emit(Op::Null, 12, 4, 12, 9, Some("main.x"));
        assert_eq!(index, 0);
        assert_eq!(function.lines, [12]);
        assert_eq!(function.columns, [4]);
        assert_eq!(function.code, [Op::Null]);
        assert_eq!(function.file_at(index), Some("main.x"));
    }

    #[test]
    fn jump_targets_round_trip() {
        let mut jump = Op::Jump(9);
        assert_eq!(jump.jump_target(), Some(9));
        jump.set_jump_target(3);
        assert_eq!(jump.jump_target(), Some(3));
        assert_eq!(Op::Add.jump_target(), None);
    }

    #[test]
    fn disassembly_lists_nested_functions() {
        let mut root = FunctionProto::new("main");
        let name = root.name_index("x");
        root.emit(Op::GetGlobal(name), 1, 1, 1, 2, None);
        root.emit(Op::Return, 1, 1, 1, 2, None);
        let mut nested = FunctionProto::new("helper");
        nested.emit(Op::Null, 2, 2, 2, 3, None);
        nested.emit(Op::Return, 2, 2, 2, 3, None);
        root.protos.push(std::rc::Rc::new(nested));
        let listing = disassemble_program(&Program::new(root));
        assert!(listing.contains("== main (arity 0) =="));
        assert!(listing.contains("GET_GLOBAL 0  ; x"));
        assert!(listing.contains("== helper (arity 0) =="));
    }
}
