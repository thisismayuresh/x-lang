# VS Code extension architecture: Python era vs Rust `xlsp`

The X VS Code extension has shipped two language-server implementations. Until
extension `0.1.3` it spawned a Python process running `server/server.py`
(pygls). Extension `0.1.7` spawns a native Rust binary, `xlsp`, built from this
repository. The Python server has been deleted from the working tree; this page
keeps the architecture of both generations in one place and shows how the old
pieces map onto the new ones.

- **Current:** extension `0.1.7` + Rust `xlsp` (`src/lsp/`, `src/bin/xlsp.rs`).
- **Historical:** extension `0.1.3` + Python `server/server.py` + the Python
  `xlang` package. The deleted files remain in git history
  (`git log -- vscode-xlang/server/server.py`).

## At a glance

| Concern | Python era (≤ 0.1.3) | Rust era (0.1.7) |
| --- | --- | --- |
| Server process | `python server/server.py` | native `xlsp` executable |
| Protocol library | `pygls` + `lsprotocol` | hand-written JSON-RPC in `src/lsp/rpc.rs` + `src/lsp/json.rs` |
| Language engine | Python `xlang` package (`Lexer`, `Parser`, `TypeChecker`, `ModuleLoader`) | the same `x_lang` crate used by `xrs` and the WASM playground |
| Transport | stdio, full text sync | stdio, full text sync |
| Editor client | `vscode-languageclient/node` | unchanged (`vscode-languageclient/node`) |
| Server lookup | `.venv` candidate paths, then `python3` / `python`, verify `import pygls` | `xlang.serverPath`, bundled `server/xlsp`, workspace `target/{release,debug}`, then PATH |
| Project config | discovers and caches `x.toml` per directory | discovers the nearest `x.toml` per document; explicit VS Code settings override it |
| Diagnostics scope | open document; checker sees imported declarations | open document only; imports are not loaded |
| Cross-file definition | direct imports | direct imports |
| Cross-file member completion | direct imports | direct imports |
| Packaging | Python script + user/venv dependencies | platform-specific native binary embedded in the `.vsix` |
| Startup measured | Python startup + pygls import | ~1.35 ms initialize round-trip |

## Current architecture (extension 0.1.7)

```text
VS Code window
├── TextMate grammar + language-configuration.json   (highlighting, brackets)
└── extension.ts / out/extension.js
    ├── resolveServerBinary()                        (path search)
    └── vscode-languageclient (LanguageClient)
         │  JSON-RPC 2.0 over stdin/stdout, full text sync
         ▼
      xlsp  (src/bin/xlsp.rs → x_lang::lsp::run_stdio)
      ├── rpc.rs        Content-Length framing, read/write messages
      ├── json.rs       dependency-free JSON parser/emitter
      ├── server.rs     dispatch, documents, diagnostics, LSP handlers
      ├── analysis.rs   lexer + parser + compiler + symbol table + diagnostics
      ├── catalog.rs    static builtin/member completion catalog
      └── crate          formatter, type checker, module/import helpers
```

### Activation and server resolution

`activate()` creates the **X Language** output channel and starts a
`LanguageClient`. The client uses `TransportKind.stdio`: the server is an
ordinary child process, not a socket or an in-process library.

`resolveServerBinary()` checks, in order:

1. `xlang.serverPath` (explicit override);
2. the bundled `server/xlsp` inside the installed extension, so a packaged
   install needs no Rust toolchain;
3. `target/release/xlsp` and `target/debug/xlsp` in each workspace folder
   (repository development);
4. `vscode-xlang/server/xlsp` in each workspace folder;
5. `target/{release,debug}/xlsp` one directory above the extension (the F5
   Extension Development Host layout);
6. `xlsp` from `PATH`.

If none exist, spawning the PATH name fails and the extension shows an error
that points at `cargo build --release --bin xlsp`, `xlang.serverPath`, and the
output channel. The **X Language: Restart Server** command stops the client and
re-resolves the binary, so changing `xlang.serverPath` takes effect without a
window reload.

### Lifecycle and document flow

1. `initialize` arrives with `initializationOptions` copied from
   `xlang.enableTypeChecking` and `xlang.strictTyping`; either may be `null` to
   mean "use `x.toml`". `xlsp` stores the explicit overrides and replies with
   capabilities: full sync, completion (`.` trigger), hover, definition,
   references, formatting, document symbols, and code actions. There is no
   incremental-sync or completion-resolve provider.
2. `textDocument/didOpen` stores the full buffer in an in-memory
   `uri → text` map and immediately publishes diagnostics.
3. `textDocument/didChange` keeps the **last** `contentChanges` entry, because
   the server advertises `TextDocumentSyncKind.Full`, then republishes.
4. `textDocument/didSave` re-analyzes; `textDocument/didClose` drops the buffer
   and clears its diagnostics.
5. `workspace/didChangeConfiguration` merges the new `{xlang: …}` or flat
   settings and republishes every open document.
6. The extension watches `**/*.{x,toml}`. A change sends
   `workspace/didChangeWatchedFiles`; `xlsp` republishes every open document.
   This is why editing a sibling import can refresh completion, even though the
   server does not run a full project index.
7. `shutdown` followed by `exit` returns 0; end-of-stream without a shutdown,
   or `exit` without `shutdown`, returns 1 as the LSP spec requires.

### Analysis pipeline

`analysis::analyze(text, source_name, settings)` is the single entry point used
by diagnostics, completion, hover, definition, references, and symbols. It:

- runs the crate's lexer and parser with recovery, collecting lexical, parse,
  and compiler diagnostics;
- runs the strict/type-checker passes when the corresponding settings are on;
- produces a `LineMap` so byte/character columns become LSP UTF-16 positions;
- records symbols (`SymKind`: class, interface, enum, enum member, function,
  method, field, parameter, variable, import, type alias, …) with name spans,
  parents, declared types, return types, and display details;
- records tokens for word-based references and object-literal keys for
  destructuring completion.

There is no background index and no long-lived AST: each request re-analyzes
the current buffer. The measured request cost is small (see below), and it keeps
the server stateless between edits apart from the document text.

### Completion pipeline

Completion is layered, in this order:

1. **Import paths.** Inside `import …`, complete local `.x` modules
   (recursively, including nested folders), their exported names, and the
   standard `System.…` namespaces. The typed path is replaced on accept.
2. **Destructuring keys.** Inside `let { | } = person` and assignment patterns,
   complete object-literal keys or class/interface fields of the target.
3. **Member completion after `.`.** Resolve the receiver from the local symbol
   table, then from analyses of direct imported files (`imported_analyses`).
   Follow chained segments (`this.`, aliases, namespace paths), then append
   user fields/methods/isEnum members from the local or imported type, followed
   by the static `catalog::MEMBERS` list and finally the universal member list.
4. **General names + auto-import.** Keywords, builtins, document symbols and
   snippets come from the analysis/catalog. If the typed word matches an export
   of a sibling module, `auto_import_completions` adds the name with an
   `additionalTextEdits` entry that inserts `import module.Name` after the last
   import.

Import completion never fires outside an import context, and auto-import is
deduplicated against names already declared in the buffer.

### Navigation, hover, references and quick fixes

- **Definition** first looks for a local symbol; imports are skipped so the name
  can be chased. `cross_file_definition` resolves the word through direct
  `import` statements into the declaring file and returns that file's range.
- **Hover** shows the symbol's declaration detail as a Markdown `x` block. If
  no symbol exists, `builtin_hover` documents common builtins and types
  (`print`, `range`, `typeOf`, `sleep`, `Promise`, `Lock`, `ThreadHandle`, …).
- **References** is word-based and single-file: every identifier token with the
  same spelling in the open buffer, optionally excluding declarations.
- **Code actions** only handle diagnostics whose message carries an
  ``add `import …` `` help line. They return a preferred `quickfix` with a
  `WorkspaceEdit` that inserts the import after the last existing import.
- **Formatting** runs the same `formatter::format_source` as `x format` and
  returns either a full-document edit, an empty array when already canonical,
  or `null` when the source is broken.
- **Document symbols** lists top-level declarations; `workspace/symbol` is
  intentionally empty.

### Settings, configuration and limits

The Rust server accepts two explicit VS Code overrides from
`initializationOptions` / `didChangeConfiguration`:

- `xlang.enableTypeChecking` (default `true`);
- `xlang.strictTyping` (default `false`).

For each document it also discovers the nearest `x.toml` upward and loads
`[features]` with the same defaults as `xrs`. An explicit setting wins over
the file; omitting the setting (or sending `null`) clears the override and
falls back to `x.toml`. The conservative `type_checker` pass runs when
`enableTypeChecking` is effective, then `strict_typing` runs when both flags
are effective. Diagnostics, hover, and references are single-file. Definition
and member completion follow one direct import, not a transitive import graph.
There are no semantic tokens; highlighting is entirely TextMate. The `.vsix`
embeds one platform's `xlsp`, so build/bundle on each target OS or set
`xlang.serverPath`.

### Measured latency (0.1.6–0.1.7, release build)

These are end-to-end stdio round-trips on the development machine, including
process read/write:

| Operation | Result |
| --- | --- |
| `initialize` | ~1.35 ms |
| Completion (non-dot), 30 runs | p50 0.28 ms, p95 0.41 ms |
| Completion after `p.`, 30 runs | p50 0.06 ms, p95 0.11 ms |

### Performance gain vs the Python server

The Python path paid an interpreter-startup floor before the first LSP response,
even with a warm `.venv`. Measured on the development machine:

| Path | p50 |
| --- | --- |
| `python3 -c pass` (bare interpreter) | **17.4 ms** |
| `python3 -c "import xlang"` | **23.6 ms** |
| Rust `initialize` round-trip | **1.35 ms** |

That makes `initialize` roughly **13–17× faster** than the old startup floor,
before counting `pygls` import and the module-loader/type-checker work the
Python handler did per request. The old server's completion latency was not
recorded; the Rust server completes in p95 **0.41 ms** (non-dot) and
**0.11 ms** (after `p.`).


## Historical architecture (Python era, extension ≤ 0.1.3)

```text
VS Code window
└── extension.ts
    ├── resolvePython()          .venv paths, then python3 / python
    │                            and `python -c "import pygls"` check
    ├── resolveServerModule()    bundled server/server.py
    ├── buildServerEnv()         prepends workspace roots to PYTHONPATH
    └── vscode-languageclient
         │  JSON-RPC 2.0 over stdin/stdout, full text sync
         ▼
      python server/server.py
      ├── pygls.LanguageServer       protocol + lifecycle
      ├── semantic tokens handlers   (none)
      ├── documents / diagnostics_cache
      └── Python xlang package
          ├── Lexer, Parser
          ├── TypeChecker
          ├── ModuleLoader
          └── config.discover_config / load_config
```

### Activation differences

The old extension had two independent lookups:

- `resolvePython()` tried `vscode-xlang/server/.venv`, the workspace `.venv`
  and `venv` (POSIX and Windows layout), then `python3` / `python`. A candidate
  was accepted only if `python -c "import pygls"` succeeded; otherwise the
  extension warned that `pygls`/`lsprotocol` were missing.
- `resolveServerModule()` returned the bundled `server/server.py`, or an
  `xlang.serverPath` override.

`buildServerEnv()` prepended every workspace root to `PYTHONPATH` so
`server.py` could import the repository's `xlang` package. On Windows the
`Scripts/python.exe` layout was tried as well. The server ran with the first
workspace folder as `cwd`.

This produced the failure modes that motivated the rewrite: a stale installed
extension still launching the Python server, a venv without `pygls`, a
`PYTHONPATH` that did not contain the package, and Python startup latency before
any completion appeared.

### Python server internals

`XLanguageServer(pygls.LanguageServer)` kept:

- `documents: dict[str, str]` — full text per URI;
- `diagnostics_cache: dict[str, list[Diagnostic]]`;
- `settings` (`enableTypeChecking`, `strictTyping`);
- `_config_cache` keyed by document directory.

On open/change/save it called `_update_diagnostics()`: lex, parse, then build
the program through `ModuleLoader` and run `TypeChecker`. Every open buffer was
passed to the loader as a source override, so imported declarations — including
unsaved edits in other tabs — were visible to the checker. Only diagnostics
whose `source_name` matched the current file were published; imported files got
their own diagnostics when opened. `project_config()` loaded and cached the
nearest `x.toml` and let the `strictTyping` setting force
`features["strict_typing"]`.

The pygls server implemented completion (import paths, expressions, members,
auto-import), code actions for missing imports, hover, definition, and
references. It did **not** register document formatting or document symbols;
the Rust server added both. Cross-file definition and member completion used
`_type_sources()` / `_imported_files()`, which read direct imported files for
type declarations.

## Feature matrix

| Capability | Python era | Rust 0.1.7 |
| --- | --- | --- |
| Lex/parse/compile diagnostics | yes | yes |
| Strict/type-check settings | yes, plus `x.toml` | yes — nearest `x.toml`, explicit VS Code overrides win |
| Cross-file type checking | yes — module loader sees imported declarations | no — open buffer only |
| Keywords/builtin completion | yes | yes |
| Import path completion | yes | yes, nested local modules + exports |
| Auto-import completion | yes | yes |
| Member completion after `.` | yes, local + direct imports | yes, local + direct imports |
| Destructuring key completion | yes | yes |
| Code actions (`Add import`) | yes | yes |
| Hover (symbols) | yes | yes |
| Hover (builtin docs) | no | yes |
| Definition | local + direct imports | local + direct imports |
| Find references | single file, word-based | single file, word-based |
| Formatting | no handler | `formatter::format_source` |
| Document symbols | no handler | yes |
| Workspace symbols | no | empty result |
| Semantic tokens | no | no |
| Config discovery (`x.toml`) | yes | no |

## Migration map

| Old Python location | New Rust location |
| --- | --- |
| `extension.ts::resolvePython` + `resolveServerModule` | `extension.ts::resolveServerBinary` |
| `extension.ts::buildServerEnv` | removed — no `PYTHONPATH` |
| `server/server.py::XLanguageServer` | `src/lsp/server.rs::Server` |
| pygls dispatch / `INITIALIZE` | `server.rs::dispatch` + `initialize_result` |
| `_update_diagnostics` + `_publish` | `Server::publish` + `analysis::analyze` |
| `_import_completions` / `_module_completion_items` | `server.rs::import_completions` + module helpers |
| `_auto_import_items` / `_import_edit` | `server.rs::auto_import_completions` + `import_edit` |
| `_expression_completions` | `server.rs::general_completions` |
| `_member_completions` / `_type_sources` | `server.rs::member_completions` + `imported_analyses` |
| code action handler | `Server::code_actions` + `import_help_paths` |
| hover handler | `Server::hover` + `builtin_hover` |
| definition handler | `Server::definition` + `cross_file_definition` |
| references handler | `Server::references` |
| Python `xlang` lexer/parser/checker | `src/lexer`, `src/parser`, `src/compiler`, `src/type_checker` |
| `server/pyproject.toml` / venv setup | gone — `xlsp` is dependency-free |

## Building and packaging

```sh
cargo build --release --bin xlsp
cd vscode-xlang
npm run bundle-server      # target/release/xlsp -> server/xlsp
npm run compile
npx --yes @vscode/vsce package --allow-missing-repository --skip-license \
    -o /tmp/opencode/xlang-0.1.7.vsix
code --install-extension /tmp/opencode/xlang-0.1.7.vsix --force
```

Reload the VS Code window after installing. The embedded binary is
platform-specific; repeat `bundle-server` on each OS, or set
`xlang.serverPath` / put `xlsp` on `PATH`.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| No highlighting | Language id must be `x`; the TextMate grammar is independent of `xlsp`. |
| Server failed to start | **X Language** output channel shows the resolved path; run `cargo build --release --bin xlsp` or set `xlang.serverPath`. |
| No suggestions | Server must be 0.1.7 with the bundled `xlsp`; reload after upgrading. |
| Stale completion after editing a sibling module | Save the sibling file so the watcher sends `didChangeWatchedFiles`, or reopen the current buffer. |
| Diagnostics differ from `xrs check` | An explicit `xlang.*` setting overrides the nearest `x.toml`; clear it or set it to `null`, then reload. |
| Definition does not reach a transitive import | Only direct imports are followed. |

See [`vscode-xlang/README.md`](../vscode-xlang/README.md) for the developer
build, the historical defect report, and the current limitations.
