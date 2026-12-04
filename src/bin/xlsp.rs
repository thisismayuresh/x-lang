//! `xlsp` — the X language server binary (LSP over stdio).

fn main() {
    let code = x_lang::lsp::run_stdio();
    std::process::exit(code);
}
