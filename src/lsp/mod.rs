//! The X language server (`xlsp`) — an LSP implementation over the
//! crate's own lexer/parser/compiler, speaking JSON-RPC 2.0 on stdio.
//!
//! The server is dependency-free by design: [`json`] parses and emits
//! the protocol documents, [`rpc`] handles the `Content-Length` framing,
//! [`analysis`] turns a buffer into diagnostics plus the symbol table,
//! and [`server`] dispatches the methods the VS Code extension uses
//! (diagnostics, completion, hover, definition, references, formatting,
//! document symbols). The `xlsp` binary in `src/bin/` is a thin wrapper
//! around [`serve`].

pub mod analysis;
pub mod catalog;
pub mod json;
pub mod rpc;
pub mod server;

/// Run the language server on stdin/stdout until the client sends
/// `exit`. Returns the LSP-prescribed process exit code.
pub fn run_stdio() -> i32 {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    server::serve(stdin.lock(), stdout.lock())
}
