# X Language VS Code Extension

VS Code extension for the X programming language providing:
- Syntax highlighting (TextMate grammar, `{…}` template interpolation included)
- Real-time diagnostics (lex/parse/compile errors, plus the strict type
  checker when enabled)
- Code completion (IntelliSense): keywords, built-ins, document symbols,
  type-aware `receiver.` members, import paths, exported names with
  auto-import edits
- Hover type information (symbols and builtins)
- Go to Definition (including direct imports) and Find All References
  (current file)
- Import quick fixes when a diagnostic carries an ``add `import …` `` help
- Document formatting (the same formatter as `x format`)

The language server is **`xlsp`**, a Rust binary built from this repository's
`x_lang` crate (`src/lsp/`, entry point `src/bin/xlsp.rs`). It speaks LSP over
stdio — no Python, no pygls. The extension spawns it at activation.

> **Rust-only:** the old Python server (`server/server.py`, pygls) has been
> removed. `server/` contains only the bundled native `xlsp` binary.

### Measured latency

On the development machine (release build, `xlsp` over stdio):

| Operation | Result |
|---|---|
| `initialize` | ~1.35 ms |
| Completion (non-dot), 30 runs | p50 0.28 ms, p95 0.41 ms |
| Completion after `p.`, 30 runs | p50 0.06 ms, p95 0.11 ms |

Measurements include process round-trip; no Python process is started.
For comparison, the old Python path had a startup floor of p50 **17.4 ms** for
`python3 -c pass` and **23.6 ms** for `import xlang` before it answered any
request — roughly 13–17× slower than Rust `initialize`.

### Architecture

```text
extension.ts → LanguageClient → xlsp (stdio)
                                ├── rpc.rs / json.rs    protocol
                                ├── server.rs           handlers + documents
                                ├── analysis.rs         diagnostics + symbols
                                └── catalog.rs          builtin completions
```

The Python-era extension instead resolved a venv interpreter, verified
`import pygls`, set `PYTHONPATH`, and spawned `server/server.py` (pygls + the
Python `xlang` package). The full old/new architecture, request flow, feature
matrix, and migration map live in `docs-site/about/vscode-extension.md`.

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
    -o /tmp/opencode/xlang-0.1.7.vsix
code --install-extension /tmp/opencode/xlang-0.1.7.vsix --force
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
- The conservative type checker (`type_checker::check`, the same pass behind
  `x.toml`'s `type_checker`) runs when `xlang.enableTypeChecking` is on.
- The strict type checker (`strict_typing::check`, the same walk behind
  `x.toml`'s `strict_typing`) runs when `xlang.enableTypeChecking` **and**
  `xlang.strictTyping` are both on.
- The nearest `x.toml` supplies the base values; explicit `xlang.*` settings
  override it. Removing a setting from `settings.json` clears the override.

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
  library paths (`System.io.FileSystem`, …), local `.x` modules (including
  nested folders), and their exported names (`import utils.greet`).
- **Auto-import completions**: typing an exported name from a sibling module
  (for example `gre`) offers it with an edit that inserts
  `import utils.greet` after the last import.
- A 2+ character `im` prefix ranks `import` above `implements`.

### Quick Fixes
When a diagnostic carries an ``add `import …` `` help line, the
`textDocument/codeAction` handler offers **Add `import …`** and inserts the
statement after the last existing import.

### Hover (Type Information)
Hover over symbols to see their declaration detail (e.g.
`let integer counter`, full function signatures), plus builtin docs for
`print`, `range`, `typeOf`, `sleep`, `Promise`, `Lock`, and friends.

### Go to Definition (Ctrl+Click / F12)
Jump to the declaration of the word under the cursor — classes, interfaces,
enums, type aliases, functions, methods, constructors, fields, `let` bindings
and parameters. If the name is not declared locally, direct `import`
statements are followed into the declaring file. Member completion also
resolves class/interface fields through a direct import.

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

For each open document the server searches upward for the nearest `x.toml`
and loads `[features]` using the same defaults as `xrs`. An `xlang.*` setting
is an explicit override on top of that file; unset (or `null`) means "use the
project config". This keeps diagnostics aligned with `xrs check` without
editing `settings.json` for every project.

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
│   └── xlsp               # Bundled native server (platform-specific)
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
> Python-era server (`server/server.py`, pygls, now removed) and its defect log. The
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
  show; compile errors show on a clean parse; the conservative type checker
  runs when `xlang.enableTypeChecking` is on, and the strict walk additionally
  runs when `xlang.strictTyping` is on. Both resolve their base values from the
  nearest `x.toml`, with explicit VS Code settings taking precedence.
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
| Diagnostics differ from `x check` | An explicit `xlang.*` setting overrides the project's `x.toml`; clear the setting or set it to `null`, then reload |

## 11–12. Historical follow-ups

*(Go-to-definition phases and `void`-return checking from the Python era; the
Rust server reimplements definition over its own symbol table — see §13 for
current limits. Cross-file definition and member completion now ship in Rust;
diagnostics, hover and references remain single-file.)*

## 13. Known limitations

* **Mostly single-file analysis.** Definition and member completion follow
  direct `import` statements (one hop, not transitive); diagnostics, hover and
  references only see the open buffer.
* **Narrow code actions.** Quick fixes only handle diagnostics that carry an
  ``add `import …` `` help line; other refactors are not offered.
* **No scope analysis across functions.** Definition picks from the
  document's symbol table with a declaration-priority heuristic; a local that
  shadows a same-named field can resolve to the wrong one.
* **Find All References is word-based** (all identifier tokens with the same
  spelling in the current document), not symbol-based.
* **No semantic tokens** — highlighting is 100 % TextMate, so locals and
  parameters are not colored differently from other identifiers.
* **The packaged `.vsix` embeds one platform's `xlsp`**; build/bundle on each
  target OS or set `xlang.serverPath`.
