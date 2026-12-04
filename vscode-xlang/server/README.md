# X Language LSP Server (legacy — Python)

> **Legacy.** This directory holds the old Python language server
> (`server.py`, pygls). It has been superseded by the Rust `xlsp` binary in
> the repository root (`src/lsp/`, `src/bin/xlsp.rs`, build with
> `cargo build --release --bin xlsp`). The extension no longer spawns this
> script, and these files are excluded from the packaged `.vsix`. They are
> kept only as a historical reference.

## Running (historical)

```bash
cd server
python3 -m venv .venv
.venv/bin/pip install pygls lsprotocol
.venv/bin/python server.py
```

The server communicated via stdio (LSP standard) and imported the
Python `xlang` package for type checking — a package that no longer lives in
this repository (the implementation is Rust now).

## Features (as implemented in Python)

- Real-time diagnostics (type errors, parse errors)
- Completion (Ctrl+Space), including auto-import of local module exports
- Quick fixes for missing imports (`Add \`import …\``)
- Hover (type information)
- Go to Definition (crossed direct `import` statements)
- Find References

The current Rust server's behaviour and limits are documented in
[`../README.md`](../README.md).

## Configuration

The server read configuration from VS Code settings:

- `xlang.enableTypeChecking` (boolean, default: true)
- `xlang.strictTyping` (boolean, default: false)

(The current extension still sends these as `initializationOptions`; they
gate the Rust server's strict type checker.)
