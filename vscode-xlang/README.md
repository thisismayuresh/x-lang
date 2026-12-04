# X Language VS Code Extension

VS Code extension for the X programming language providing:
- Syntax highlighting (TextMate grammar, `{…}` template interpolation included)
- Real-time diagnostics (lex/parse/compile errors, plus the strict type
  checker when enabled)
- Code completion (IntelliSense): keywords, built-ins, document symbols,
  type-aware `receiver.` members, import paths
- Hover type information
- Go to Definition and Find All References (current file)
- Document formatting (the same formatter as `x format`)

The language server is **`xlsp`**, a Rust binary built from this repository's
`x_lang` crate (`src/lsp/`, entry point `src/bin/xlsp.rs`). It speaks LSP over
stdio — no Python, no pygls. The extension spawns it at activation.

> **Migration status:** the old Python server (`server/server.py`, pygls) has
> been superseded by the Rust `xlsp` binary. The Python files remain under
> `server/` as a legacy reference only and are excluded from packaging.

## Installation

### From Source (Development)

1. Build the language server binary (once, from the repository root):
   ```bash
   cargo build --release --bin xlsp
   ```

2. Install Node.js dependencies and compile the extension:
   ```bash
   cd vscode-xlang
   npm install
   npm run compile
   ```

3. Open the `vscode-xlang` folder in VS Code and press F5 to launch the
   Extension Development Host. The extension finds the server automatically:
   bundled `server/xlsp` (when packaged), workspace `target/release`,
   `target/debug`, `vscode-xlang/server/xlsp`, the repo root one level above
   the extension, then PATH.

### Packaged Extension

Bundle the native server into the extension before packaging so a fresh
install works without a Rust toolchain or an open repository:

```bash
cargo build --release --bin xlsp          # from the repo root
cd vscode-xlang
npm run bundle-server                    # copies target/release/xlsp -> server/xlsp
npm run compile
npx --yes @vscode/vsce package --allow-missing-repository --skip-license \
    -o /tmp/opencode/xlang-0.1.5.vsix
code --install-extension /tmp/opencode/xlang-0.1.5.vsix --force
```

The packaged `.vsix` is **platform-specific** because it embeds `xlsp`.
For another OS, run `npm run bundle-server` on that platform (or point
`"xlang.serverPath"` at a local build / put `xlsp` on PATH). The extension
resolves the server in this order: `xlang.serverPath`, the bundled
`server/xlsp`, workspace `target/{release,debug}`, `vscode-xlang/server/xlsp`,
the repository target one level above the extension, then PATH.

Then **Ctrl/Cmd+Shift+P → "Developer: Reload Window"**.

## Features

### Syntax Highlighting
Full TextMate grammar for `.x` files covering:
- Keywords (control flow, declarations, modifiers)
- Types (primitives, generics)
- Strings (double, single, template) and template **`{expression}`**
  interpolation (real X templates interpolate with `{…}`; `{{`/`}}` are
  literal-brace escapes)
- Numbers (integers, floats, hex)
- Operators
- Comments
- Decorators

### Diagnostics (Real-time)
On every open/change/save the server lexes, parses (with error recovery),
compiles and — when enabled — type-checks the buffer, then pushes
`textDocument/publishDiagnostics`:
- Lexer and parser errors always show (recovery keeps the rest of the file
  usable).
- Compiler errors show on clean parses (e.g. accessing a private field).
- The strict type checker (`strict_typing::check`, the same walk behind
  `x.toml`'s `strict_typing`) runs when `xlang.enableTypeChecking` **and**
  `xlang.strictTyping` are both on.

### Code Completion (Ctrl+Space)
- Keywords, built-in types, built-in functions, snippets (static catalog
  shared with the browser playground's `completions.js`)
- Classes, interfaces, enums, type aliases, functions, methods and `let`
  bindings from the current document, each with a `detail` popup
- **Type-aware `receiver.` suggestions** — after `let p = new Point();` the
  popup for `p.` offers `Point`'s fields and methods; builtin collections
  (`new HashMap()` …) offer their real instance methods from the shared
  catalog. Object-literal variables (`let person = { name, age }`) offer
  their keys after `person.` too.
- **Destructuring suggestions** — inside `let { | } = person` (or
  `({ | } = person)`) the target's object keys or class/interface fields
  are offered, with names already used in the pattern omitted.
- Import path completion: after `import ` the popup offers the standard
  library paths (`System.io.FileSystem`, …) plus sibling `*.x` module
  basenames next to the current file, replacing the typed path on accept.
  A 2+ character `im` prefix ranks `import` above `implements`.

### Hover (Type Information)
Hover over symbols to see their declaration detail (e.g.
`let integer counter`, full function signatures).

### Go to Definition (Ctrl+Click / F12)
Jump to the declaration of the word under the cursor — classes, interfaces,
enums, type aliases, functions, methods, constructors, fields, `let` bindings
and parameters — resolved from the current file's symbol table.

### Find All References
Lists every occurrence of the word under the cursor in the current document
(declaration included by default).

### Formatting
`textDocument/formatting` runs the repository's formatter (`x format`) over
the buffer and returns a single full-document edit.

## Configuration

Settings (in VS Code settings.json):

```json
{
  "xlang.enableTypeChecking": true,
  "xlang.strictTyping": false,
  "xlang.serverPath": ""
}
```

| Setting | Default | Effect | Needs restart? |
|---|---|---|---|
| `xlang.enableTypeChecking` | `true` | Master switch for diagnostics beyond lex/parse/compile | No — pushed live |
| `xlang.strictTyping` | `false` | Run the strict type checker (requires `enableTypeChecking`) | No — pushed live |
| `xlang.serverPath` | `""` | Override which `xlsp` binary to run | **Yes** — "Restart X Language Server" |

## Architecture

```
vscode-xlang/
├── package.json           # Extension manifest
├── tsconfig.json          # TypeScript config
├── language-configuration.json  # Brackets, comments, folding
├── syntaxes/
│   └── x.tmLanguage.json  # TextMate grammar
├── src/
│   └── extension.ts       # VS Code entry point — spawns xlsp over stdio
├── scripts/
│   └── bundle-server.js   # Copies target/release/xlsp into server/ for packaging
├── server/
│   ├── xlsp               # Bundled native server (platform-specific)
│   └── *.py, pyproject.toml  # Legacy Python server (not packaged)
└── sample.x               # Highlighting + diagnostics fixture (valid X)

../src/lsp/                # The Rust LSP server (xlsp)
├── json.rs                # Hand-rolled JSON parser/writer (zero deps)
├── rpc.rs                 # Content-Length framing
├── catalog.rs             # Completion catalog (from playground completions.js)
├── analysis.rs            # Lex/parse/compile pipeline, symbols, LineMap
└── server.rs              # Method handlers + dispatch loop
../src/bin/xlsp.rs         # Binary entry point
```

## Development

### Running the LSP Server Standalone

```bash
cargo build --release --bin xlsp
./target/release/xlsp        # speaks LSP on stdio
```

### Testing the Server

```bash
cargo test --release --test lsp_server   # in-process protocol tests
python3 /tmp/opencode/lsp_client.py      # headless stdio client (if present)
```

`tests/lsp_server.rs` drives `x_lang::lsp::server::serve` through
initialize → didOpen → completion/hover/definition/references/formatting →
shutdown/exit, including `sample.x` opening with zero diagnostics.

## Requirements

- Rust toolchain (builds `xlsp`; see `rust-toolchain.toml`)
- Node.js 18+ (for the VS Code extension only)

## License

MIT

---

# How X syntax highlighting and the language server work

> **Historical note.** The detailed report below was written for the
> Python-era server (`server/server.py`, pygls) and its defect log. The
> current implementation is the Rust `xlsp` binary described above; where
> this report describes Python interpreter selection, pygls, `x.toml`
> discovery or cross-file checks, that is history, not current behaviour.
> Sections that still apply to today's code (grammar wiring, TextMate
> mechanics) remain accurate.

## 1. Two completely separate mechanisms

Nothing in VS Code "knows" X by itself. Two independent pieces are contributed
by this extension, and they fail independently:

| Feature | Provided by | Mechanism | Failure mode |
|---|---|---|---|
| Syntax highlighting | `syntaxes/x.tmLanguage.json` | TextMate grammar, **purely declarative** | Plain white text, no colors |
| Type suggestions, hover, diagnostics, Ctrl+Click | `xlsp` (Rust) | Language Server Protocol over stdio | No completions, no squiggles |

The grammar never talks to the server. The language server never talks to
colors. A VS Code *theme* decides which color each TextMate **scope** gets —
our grammar only labels tokens (`keyword.control.x`, `string.quoted.double.x`,
…).

## 2. Syntax highlighting — how it works

`package.json` declares the wiring:

```jsonc
"contributes": {
  "languages": [
    { "id": "x", "extensions": [".x"], "configuration": "./language-configuration.json" }
  ],
  "grammars": [
    { "language": "x", "scopeName": "source.x", "path": "./syntaxes/x.tmLanguage.json" }
  ]
}
```

Rules for it to work (all of these were verified):

1. `languages[].id` must equal `grammars[].language` → both `"x"`.
2. `grammars[].scopeName` must equal the `scopeName` inside the grammar file →
   both `"source.x"`.
3. The grammar file must be **valid JSON** with **no UTF-8 BOM** (a BOM is
   silently ignored and you get no highlighting at all).
4. The extension must actually be **installed** — a grammar sitting in a
   project folder does nothing.

`language-configuration.json` supplies the non-color basics: `//` and `/* */`
comment toggling, bracket matching/auto-close, folding.

Template strings interpolate with **`{expression}`** (not `${expression}`):
the `interpolation` rule begins at `\{` and nests for object literals, while
`{{` / `}}` are scoped as `constant.character.escape.x` — matching the lexer's
literal-brace escape in `read_template_string`.

## 3. Language server — how it works

```
.vscode/editor ── JSON-RPC over stdio ──► xlsp (src/lsp/, src/bin/xlsp.rs)
     ▲                                        │
     │                                        ├─ Lexer (recover_errors)
     │                                        ├─ Parser (recover_errors)
     └──── completions / hover / ─────────────┼─ compiler::compile
        definition / references / format      └─ strict_typing::check (opt-in)
```

* **Client side** — `src/extension.ts` compiles to `out/extension.js`. It
  activates on `onLanguage:x`, resolves the `xlsp` binary
  (`xlang.serverPath` → workspace `target/{release,debug}/xlsp` →
  `vscode-xlang/server/xlsp` → bundled `server/xlsp` → PATH) and creates a
  `LanguageClient` speaking stdio.
* **Server side** — `src/lsp/server.rs` reads Content-Length-framed messages
  (`rpc.rs`), parses them with the dependency-free `json.rs`, and dispatches
  `initialize` / `didOpen` / `didChange` (full sync) / `didSave` / `didClose` /
  `completion` / `hover` / `definition` / `references` / `formatting` /
  `documentSymbol` / `shutdown` / `exit`.
* **Diagnostics** — on every open/change/save the server re-analyses the
  buffer and pushes `textDocument/publishDiagnostics`. Lex/parse errors always
  show; compile errors show on a clean parse; the strict type checker runs
  when both `xlang.enableTypeChecking` and `xlang.strictTyping` are on.
* **Positions** — internal spans are 1-based inclusive scalar columns; the
  `LineMap` converts to/from 0-based UTF-16 LSP positions.

## 4–8. Historical Python-server report

*(The original build report for `server/server.py`: the eight defects fixed in
the Python server, the venv/pygls installation, the verification performed in
October 2026, and rebuild instructions for that era. Kept as history; the
Python server is no longer used.)*

## 9. Settings reference

| Setting | Default | Effect | Needs restart? |
|---|---|---|---|
| `xlang.enableTypeChecking` | `true` | Master switch for type-check diagnostics (lex/parse/compile errors still show) | No — pushed live |
| `xlang.strictTyping` | `false` | Run the strict type checker | No — pushed live |
| `xlang.serverPath` | `""` | Override which `xlsp` binary is run | **Yes** |

## 10. Troubleshooting

Open **View → Output → "X Language"** (this channel is created by the
extension). It prints the exact server path it chose; if the server fails to
start, the error appears there.

| Symptom | Likely cause |
|---|---|
| No colors at all | Window not reloaded after install; or the file is not associated with language id `x` (status bar bottom-right should say **X**) |
| Colors but no completions/squiggles | `xlsp` not built — run `cargo build --release --bin xlsp`, or set `xlang.serverPath`; see the **X Language** output channel |
| Warning "…failed to start" | The resolved binary path is wrong or not executable |
| Ctrl+Click does nothing | The identifier has no declaration in the *same* file — see §13 |
| Diagnostics differ from `x check` | Editor settings (`strictTyping`) differ from the project's `x.toml` — the server does not read `x.toml`; push the same flags through VS Code settings |

## 11–12. Historical follow-ups

*(Go-to-definition phases and `void`-return checking from the Python era; the
Rust server reimplements definition over its own symbol table — see §13 for
current limits. Cross-file import navigation was Python-only.)*

## 13. Known limitations

* **Single-file analysis.** Definition, references, completion and diagnostics
  only see the open buffer — imports are not chased across files.
* **No `x.toml` discovery.** Type-check flags come from VS Code settings
  (`xlang.*`), not from the project config file.
* **No code actions.** Quick fixes (e.g. "Add `import …`") are not offered.
* **No scope analysis across functions.** Definition picks from the
  document's symbol table with a declaration-priority heuristic; a local that
  shadows a same-named field can resolve to the wrong one.
* **Find All References is word-based** (all identifier tokens with the same
  spelling in the current document), not symbol-based.
* **No semantic tokens** — highlighting is 100 % TextMate, so locals and
  parameters are not colored differently from other identifiers.
* **The packaged `.vsix` does not embed `xlsp`** (platform-specific binary);
  auto-detection, `xlang.serverPath` or PATH must provide it.
