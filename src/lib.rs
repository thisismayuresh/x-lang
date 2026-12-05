//! The X language implementation: lexer, parser, compiler, and virtual
//! machine.
//!
//! The pipeline is
//! [`lexer`](crate::lexer) → [`parser`](crate::parser) →
//! [`compiler`](crate::compiler) → [`vm`](crate::vm), with
//! [`runtime`](crate::runtime) providing the value model the VM executes
//! and [`bytecode`](crate::bytecode) defining the instruction set between
//! the compiler and the VM. [`diagnostics`](crate::diagnostics) carries
//! spans and error rendering shared by every stage.

pub mod api;
pub mod ast;
pub mod builtins;
pub mod bytecode;
pub mod collections;
pub mod compiler;
pub mod config;
#[cfg(not(target_arch = "wasm32"))]
pub mod crypto;
pub mod diagnostics;
pub mod formatter;
pub mod lexer;
pub mod lsp;
pub mod parser;
pub mod repl;
pub mod runtime;
pub mod strict_typing;
pub mod type_checker;
pub mod vm;
pub mod wasm_api;
