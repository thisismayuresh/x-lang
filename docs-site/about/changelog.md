# Changelog and release notes

All notable changes to the X language prototype, CLI, playground, and docs
site. Newest entries first. Dates use the local calendar day when the change
landed.

**How versions are recorded.** The repository carried no git tags before this
file existed, so the milestones below are recorded retroactively from git
history (commit dates and merge PRs). The crate version lives in
`Cargo.toml` (it read `0.1.0` while the Python package existed, and is
`0.2.0` since the Rust rewrite); the `0.0.x` labels mark pre-release
development trains, not published packages. The VS Code extension versions
on its own (`vscode-xlang/package.json`).

## Current version

- **`x-lang` crate — `0.2.0`** (`Cargo.toml`; the Python `x` CLI package
  and `pyproject.toml` are gone — the Rust `xrs` binary implements
  `run` / `init` / `check` / `format` / `repl` / `version` / `help`, plus
  `--watch` for `run`, `check`, and `format`)
- **VS Code extension — `0.1.7`** (`vscode-xlang/package.json`; bundles
  the Rust `xlsp` language server; the Python server is gone)
- In progress lands under **Unreleased** below.

## VS Code extension 0.1.6 — Rust-only language server (2026-12-04)

### Editor support

- **VS Code extension `0.1.6` is Rust-only and bundles `xlsp`.** The
  extension now spawns the native `server/xlsp` binary over stdio instead of a
  Python/pygls process. `vscode-xlang/server/server.py`,
  `server/pyproject.toml`, and `server/README.md` were removed; there is no
  Python interpreter lookup, `PYTHONPATH` injection, or `pygls` import check.
  Server resolution is `xlang.serverPath` → bundled `server/xlsp` → workspace
  `target/{release,debug}` → `vscode-xlang/server/xlsp` → PATH.
- **Rust LSP reaches feature parity with the old Python server and gains
  extras.** `xlsp` adds import quick fixes, auto-import completions (exported
  names from sibling modules), nested local-module/export import completion,
  cross-file go-to-definition, cross-file member completion, and builtin hover
  docs. Formatting and document symbols are available too, alongside hover,
  definition, references, and the full-sync lifecycle. Measured startup
  ~1.35 ms; completion p95 ~0.41 ms; dot-completion p95 ~0.11 ms.
- **Startup is roughly 13–17× faster before any language work happens.**
  The old extension had to start Python and import `pygls`/`xlang` before the
  first LSP response. On this machine a bare `python3 -c pass` measured p50
  **17.4 ms** and `python3 -c "import xlang"` p50 **23.6 ms**; the Rust
  `initialize` round-trip is **1.35 ms**. Requests stay fast after startup:
  completion p95 **0.41 ms**, dot-completion p95 **0.11 ms**. The old server's
  per-request latency was not recorded, but it also ran the module loader and
  type checker inside the Python handler.
- **Some Python-era behaviour did not carry over.** The Python module loader
  gave the checker imported declarations (including unsaved buffers); Rust
  diagnostics analyze the open buffer only. At the 0.1.6 cut the server did
  not discover `x.toml` — the Unreleased entries below restore project-config
  discovery with explicit `xlang.*` overrides. Definition and member
  completion still follow one direct `import`, not transitive imports.
- **New architecture documentation.** Added
  [VS Code extension architecture](?page=about/vscode-extension.md), a
  side-by-side walkthrough of the Python-era and Rust servers: process
  diagrams, activation and server lookup, lifecycle, analysis/completion
  pipelines, feature matrix, migration map, packaging, and troubleshooting.


## Unreleased

### Language semantics

- **Negative bracket indices are out of range instead of counting from the
  end.** `values[-1]` now raises the same `IndexOutOfBoundsException` as any
  other out-of-range offset on arrays and strings; the last element is
  `values[values.length - 1]`. This intentionally diverges from Python
  sequence indexing. Writes, deletes, and optional `?[` reads follow the same
  rule (`values?[-1]` yields `undefined`). Range-taking helpers such as
  `slice` and `charAt` keep their existing negative-offset behaviour.

### CLI — `x init`

- **`x init [name]` scaffolds a self-contained X project.** It creates
  `./<name>/` with a named `x.<name>.toml` config, a starter entry file
  (`main.x`), an executable `x` launcher, a bundled copy of the `xrs`
  runtime (`--no-binary` opts out), `README.md`, and a `.gitignore`. The
  executable `x` is the project-level entry point; `xrs` is the interpreter
  it executes, bundled by default and falling back to an `xrs` on `PATH`.
  Generated READMEs explain both. On a
  terminal it asks for the project name, entry file, strict typing, type
  checker, and whether to bundle the runtime; `--yes` accepts defaults, and
  `--directory`, `--entry`, `--name`, `--strict`/`--no-strict`,
  `--no-type-checker`, `--here`, `--force`, and `-y` make it scriptable.
  Non-empty targets are refused unless `--force` is passed.
- **`x.<project>.toml` is discovered when `x.toml` is absent.** Discovery
  still prefers `x.toml`; among named configs the lexicographically first is
  used, and `x.test.toml` is never treated as a project config. The LSP uses
  the same discovery, so editor settings follow the generated project.
- Covered by `tests/cli_init.rs` (5 tests: scaffold + bundled/launcher run,
  named-config discovery, overwrite safety, flag matrix, usage errors).

### Bug fixes

- **Discarded async results and Promise member reads now match the reference
  wording.** An expression statement whose value is a `Promise` raises
  `The asynchronous result was discarded — did you forget 'await'?` instead
  of silently dropping the call (`Op::PopStatement`). Reading a member on a
  `Promise` (`p.then(...)`, `p.catch(...)`) reports
  `Cannot read '<name>' from an asynchronous result — did you forget
  'await'?`. Ported with the `AsyncPromiseRuntimeTests` batch from the Python
  suite (`tests/python_async_promise_batch.rs`, 12 tests).

- **`JSON.parse` failures now quote CPython's `json` wording.** Malformed
  documents report `Expecting property name enclosed in double quotes: line
  1 column 2 (char 1)`, `Expecting value`, `Expecting ',' delimiter`,
  `Extra data`, `Unterminated string starting at`, invalid escapes, and
  control characters with the same `line/column/char` offsets as the
  reference. The parser now carries a positioned `JsonError` and formats
  offsets via `json_location`; the 500-level `nests too deeply` cap is
  unchanged. `tests/json_template_deep.rs::parse_garbage_exact_messages_match_reference`
  is un-ignored.
- **Stale `KNOWN DIVERGENCES` blocks reconciled.** Match-null, destructuring
  default+rest, local `const`, same-arity overloads, `@trace`, nested
  classes, deep unary/template nesting, the string-length cap, `Math.pow`
  range, JSON depth/cycles/functions/indent, and library import rejection
  were already fixed; their comments and `#[ignore]` markers are cleared.
  The `null`-to-non-nullable test now runs through the config/type-checker
  path that the CLI and reference use. Only the intentional Set hash-order
  divergence remains ignored.

### File vault

- **`split --shred` removes the original after the vault is written.** It
  overwrites the file (or every file in a folder) in place with random bytes
  through the new `FileSystem.overwriteBytes(path, offset, bytes)` primitive,
  repeats for `--shred-passes` (default 3), then unlinks the file and removes
  empty directories. The new primitive writes at an offset without
  truncating, so shredding streams in 1 MiB chunks; it is documented as
  best-effort because copy-on-write, journaling, snapshots, and SSD
  wear-levelling can retain old blocks.

### Type checker

- **Bare `return;` is legal in `void` functions, methods, and constructors
  again.** The checker treated the missing value as an error
  (`Missing return value of type 'void'`) even though the language permits an
  early bare return. Fixed in `src/type_checker.rs` and pinned by
  `tests/type_checking.rs::bare_return_is_allowed_in_void_functions_and_methods`;
  returning a value from `void` code still errors.

### Async

- **Async calls now produce observable `Promise` values.** Calling an
  `async` function returns a pending promise; `await` marks it awaited and
  unwraps its value. `typeOf` reports `"Promise"`, and printing shows
  `<Pending>` or `<Awaited>` instead of the raw result. Nested promise
  results still flatten one level.
- **`Async.race`, `Async.allSettled`, and `Async.any` exist.** Like
  `Async.all`, they return pending promises; `allSettled` yields
  `{status, value}` objects. The VM is still eager and single-threaded, so
  these settle already-started work rather than adding parallelism.
- **Async examples use real sequential awaits.** `examples/async_demo.x`,
  `examples/async_eager_demo.x`, `examples/async_batch_pipeline.x`, and the
  playground Async examples no longer route every operation through
  `Async.all`.
- **`await` is eager, not suspending.** Async bodies run when called, so
  `await` unwraps an already-computed promise instead of pausing the current
  function. This is deliberate eager compatibility; a real event-loop /
  microtask scheduler remains future work.

### CLI

- **Entry file names are not restricted to `main.x`.** Any `.x` file can be
  the CLI entry; `main.x` is only the playground default. A zero- or
  one-argument `main` is auto-invoked when present, while top-level statements
  run without one and other function names are not auto-invoked.

### File system and crypto

- **Binary file chunks and streaming are available from X.** `System.io.FileSystem`
  adds `size`, `readBytes(path, offset, length)`, `writeBytes`, and
  `appendBytes` (plus async twins). `readBytes` returns `integer[]` values in
  `0..255` and caps one call at 64 MiB so large files can be streamed. These
  APIs, like `FileSystem` itself, are host-only and compiled out of the
  playground wasm.
- **`System.utils.Crypto` provides host-only crypto primitives.**
  `randomBytes`, `sha256`, `hmacSha256`, `pbkdf2`, `streamXor` (HMAC-SHA-256
  counter-mode keystream), and `aes256CtrXor`/`aes256EncryptBlock` (AES-256)
  are implemented in std-only Rust with FIPS/RFC vectors. The LSP catalog
  completes them for CLI projects; the browser playground does not expose them.
- **Password-protected file vault handles files and folders.** The
  multi-module `examples/file_vault/` example splits a file *or* a folder tree
  into encrypted pieces plus an authenticated v2 manifest and merges them
  back, preserving relative paths and empty directories. It uses
  PBKDF2-HMAC-SHA-256, AES-256-CTR, per-piece HMAC tags, and bounded chunks for
  GB-scale inputs, and `--workers` hands independent pieces to
  `Thread.start` jobs (the eager VM serializes them today).
  `tests/file_vault.rs` covers binary and folder roundtrips, worker pieces,
  wrong passwords, tamper cleanup, byte/crypto exports, and usage errors.

### Playground

- **String member completion is complete.** The catalog now mirrors
  `string_member`: `strip*`, `isEmpty`/`isBlank`, `startsWith`/`endsWith`,
  `contains`, `lastIndexOf`, `replaceAll`, `codePointAt`, `repeat`,
  `padStart`/`padEnd`, `toCharArray`/`chars`/`codePoints`/`lines`/`indent`,
  and the existing methods.
- **Function return types drive member completion.** `let user =
  getUser(); user.` resolves `getUser`’s declared return type, including
  `await`ed async calls; primitive aliases such as `String` normalize to the
  lowercase catalog keys.
- **One-argument `Object<T>` is the single-object shape `T`.** It is no
  longer treated as a string-keyed map; two-argument `object<K, V>` remains
  the map form. `Object<UserDetails>` literals therefore suggest
  `name`/`gender`/`age`, require every interface field, and the type checker
  reports ``missing required member `gender: Gender``` for the reported
  sample. Interface bodies with semicolon-separated fields parse and complete
  the same as comma-separated ones, and Ctrl+Space in an interface type slot
  suggests user enums such as `Gender`.
- **Editor and output panes can be maximised.** Fullscreen buttons at the far
  right of the editor file bar and the Output header toggle either pane; the
  choice persists under `x-playground-fullscreen`, and Escape restores the
  split view.
- **The Xterm cursor is a wide blinking block.** It replaces the thin 2px bar
  so the prompt reads like a normal terminal.
- **Ctrl/Cmd+click and F12 navigate to definitions.** A Monaco definition
  provider indexes functions, types, variables, and parameters across every
  open file; explicit handlers cover Ctrl/Cmd+click on platforms where the
  vendored Monaco build does not expose the built-in action.

### Tests

- **Release suite grew from 1,342 to 3,488 tests** (3,484 passing, 4
  ignored), exceeding the 2× Python target. New generated matrices cover
  numbers, strings, arrays, nullish/object expressions, and Math/type
  operations through the public `run_files` API. Two new `tests/api.rs`
  regressions pin the parse-only `check_files` path (valid source, and a
  parse error that is reported without running the program).

### Type checker

- **Object literals now check interface and `object<K, V>` shapes.** The
  Rust type checker infers record fields from object literals and requires
  every member of an interface target, reporting
  ``missing required member `gender: Gender``` for the reported repro. Map
  literals are checked key-by-key against `object<K, V>` and map
  interfaces. One-argument `Object<T>` denotes the single-object shape `T`
  (matching the reference’s permissive single-object usage); only the
  two-argument form is a map.

### Tooling

- **Clippy backlog cleared.** `cargo clippy --all-targets --release -- -D
  warnings` now passes; the few intentional exceptions are documented in
  `Cargo.toml`. `cargo fmt --all` is applied, and the release suite remains
  **3,483 tests (3,479 passing, 4 ignored)** with no runtime language changes.

### Playground

- **The Xterm output pane is now a command prompt.** Click it to focus,
  then type `x help`, `x --version`, `x <file>`, `x run`, `x check`,
  `x format`, `x repl`, `x test`, or `x watch`; Up/Down recall history,
  dim inline completion suggests commands/files/history as you type, Tab
  accepts or lists ambiguous matches, Ctrl+C interrupts the worker, and
  unknown commands print
  `command not found`. The prompt uses a blinking cursor and returns after
  UI Run/Format too. `x check` is backed by a new parse-only `xrs_check`
  C-ABI export (`x_lang::api::check_files`); `x format` reuses
  `xrs_format`; `x watch` debounces editor changes and re-runs; `x repl`
  keeps an accumulated `repl.x` session, uses a `...` continuation prompt
  for incomplete blocks, and leaves with `.exit`, `exit`, Ctrl+D, or Ctrl+Z. `x test` is an explicit browser
  mapping to run a file because the CLI’s `x test` is a shell `[scripts]`
  entry.
- **Keyboard shortcuts moved into a Help modal.** The editor header now has
  a **? Shortcuts** button that opens a modal listing Ctrl/Cmd+Enter (run),
  Ctrl/Cmd+S (format), Ctrl/Cmd+Space (completions), and Esc (close). It
  supports ×, Esc, and backdrop dismissal and returns focus to the trigger.
- **The output pane is a real Xterm.js terminal.** `@xterm/xterm` 6.0.0 and
  `@xterm/addon-fit` 0.11.0 are vendored under `docs-site/playground/xterm/`
  (no CDN). Program output and rustc-style diagnostics share the terminal:
  a run clears it, writes the output, then appends the ANSI-coloured
  diagnostics, so errors appear in the terminal instead of a separate block.
  Scrollback, selection/copy, theme sync, resizing, and a no-Xterm fallback
  are supported. The Config dialog stays a plain textarea.
- **Template `{expression}` interpolations are syntax-highlighted.** The
  Monaco tokenizer now re-tokenizes the expression inside backticks as normal
  X code, including nested braces/templates, while `{{` / `}}` remain literal
  text.
- **Math completions are complete.** The catalog covers the full
  `System.utils.Math` namespace, partial members resolve (`Math.Inf` →
  `Math.Infinity`), and accepting `Math` auto-inserts the missing import.
- **Completions understand object/interface shapes.** A function returning
  `UserDetails` suggests the interface's fields inside its object literal;
  a `Gender` field suggests `Gender.MALE`/`Gender.FEMALE`; typed variables
  and nested map values use the same shape; and interface-body type
  positions surface user-declared enums/interfaces before the static
  catalog.
- **Concurrency starters in the playground.** New **Threads & locks** and
  **Async/await** examples mirror `examples/lock_demo.x` and
  `examples/async_eager_demo.x`: eager serialized workers, a re-entrant
  `Lock`, and sequential `await`s without blocking sleeps (the WASM worker cannot
  block). Two longer starters, **Threads: race pipeline** and **Async: batch
  pipeline**, exercise shared counters and deliberate race-condition paths;
  the current VM is eager/serialized, so their output is deterministic until
  true parallelism lands.

### Examples

- **Long concurrency pipelines.** Added `examples/thread_race_pipeline.x`
  (four workers, shared locked/unlocked counters, and a documented race
  window) and `examples/async_batch_pipeline.x` (six awaited tasks with a
  shared counter). Both are registered in the playground. Their comments and
  README prose state that `Thread.start`/`await` are eager on one thread, so
  the race paths are probes for future true parallelism rather than current
  OS races.

### CLI

- **`x repl` is interactive.** Declarations persist across entries, a trailing
  expression echoes its value, open brackets continue onto the next line, and
  `.help` / `.exit` / `.suggest <prefix>` / `exit(code)` / `quit(code)` match
  the reference. Each entry is type-checked with the accumulated session using
  the same `x.toml` feature gates as `run`. On a capable terminal, Tab
  completes names and Up/Down recall history; otherwise plain line input is
  used.
- **`--watch` re-runs `run`, `check`, and `format`.** `-w`, `--watch`, and
  `-watch` poll the entry file, its imports, and `x.toml`, debounce saves, and
  stay alive after user-program or parse errors. Ctrl+C stops the watcher.

### Editor support

- **`xlsp` discovers `x.toml` again.** For each document the server finds the
  nearest `x.toml`, loads `[features]`, and uses it as the base for
  `enableTypeChecking` / `strictTyping`. Explicit `xlang.*` settings override
  the file; removing a setting (or sending `null`) clears the override. The
  conservative type checker now runs in the LSP when enabled, followed by the
  strict walk. Diagnostics remain single-file.

### Language / interpreter

- **`for await (...)` parses inside `async` functions.** The await marker is
  accepted for `for ... of` / `in` forms and currently behaves like the
  ordinary loop because async work is eager.
- **`Async.delay(ms, result?)` and `Async.all(values)` exist.** Both validate
  durations/arguments and resolve in input order. The Rust VM is
  single-threaded, so they do not start parallel work.
- **`System.concurrent.Thread` and `Lock` are available in Rust.** `Thread.start`
  runs the function eagerly and stores its result or failure; `join` returns or
  rethrows it and `isAlive()` is `false`. `Lock` tracks re-entrant holders so
  `lock`/`tryLock`/`unlock`/`isLocked`, `typeOf`, and printing match the
  reference. This preserves observable worker behavior without OS-level
  parallelism.

- **HashMap read methods coerce keys like the reference.** Only `set`
  validates a key's type; `get`, `has`, `remove`, `getOrDefault`,
  `computeIf*`, and the `map`/`groupBy` callbacks now stringify the lookup
  key with Python's `str()` instead of raising `Invalid key type …`. That
  unlocks the reference's full key zoo — `null` → `"None"`, arrays/dicts/
  ranges → their printed forms (`[1, 2]`, `{'a': 1}`, `range(0, 5)`),
  instances → class + statics + fields (mutating a static strands the old
  entry), builtins → their `BuiltinFunction(…)` text (a plain `"print"`
  entry never collides with `print`), and exceptions split on the stamped
  `stack` — fresh `Exception("x")` calls collide while caught ones miss.
- **Bound methods compare like the reference.** `b1.twice === b2.twice` is
  `true` for equal-content instances (the reference's `OverloadedFunction`
  equality routes through the bound receiver), and bound methods used as
  HashMap keys hash the same way.
- **`range` stringify omits a default step.** `print(range(0, 5))` prints
  `range(0, 5)` — not `range(0, 5, 1)` — matching the reference's text
  (this is also the HashMap key form).
- **Thrown exceptions carry `stack`, and throw locations follow the
  reference's statement/expression rule.** A caught `throw` stamps
  `at file:line:col` on the exception's `stack` (the first throw wins — a
  rethrow keeps the original site); fresh `Exception("…")` calls and
  factory natives start with an empty `stack`, and `.stack` reads `""` on
  them rather than `null`. Location choice mirrors the reference's
  `_set_location` walk: uncaught `throw foo()` underlines the call
  expression while `throw 42` keeps the statement's span, and the stamped
  `stack` agrees with the uncaught diagnostic.
- **Falsy-null reads.** Reading a missing dictionary key with a plain
  index (`freqMap["p"]`) returns `null` instead of raising, in both the
  reference and the port; dot access (`obj.field`) stays strict and
  raises, while sequences
  stay strict: an out-of-range index, a non-integer array index, or
  indexing `null` still raises (`Cannot access index … out of range…`,
  `index must be an integer`, `null values are not indexable`). Optional
  reads (`?[]`, `?.`) short-circuit to `undefined` — never `null` — and
  `delete` still refuses a missing entry. Both READMEs gained a
  “Reading keys, indices and fields” section for the three spellings.
- **The full array-method set** — the twenty `Array.{name}` builtins of
  the reference (`map`, `filter`, `reduce`, `forEach`, `find`, `some`,
  `every`, `indexOf`, `contains`, `sort`, `reverse`, `slice`, `concat`,
  `join`, `first`, `last`, `isEmpty`, `clear`, `push`, `pop`) now exist
  on array values.
  The twelve non-callback methods run as bound natives; the eight that
  take callbacks (`map`/`filter`/`reduce`/`forEach`/`find`/`some`/
  `every`/`sort`) re-enter the VM so user closures and overloads work,
  are offered only the parameters they declare (a one-parameter
  callback never sees the surplus index argument), and keep the
  reference's error messages verbatim (`Array.map expects a callback
  function`, `Array.reduce of an empty array requires an initial value`,
  `Array.sort callback must return a number`, …). `sort()` without a
  comparator uses the reference's natural order — numbers numerically,
  then booleans, then strings, then printed forms — and is stable;
  `reverse()` mutates in place and returns the same array; `slice`
  counts negatives from the end; `join` turns `null`/`undefined` into
  empty strings. The parity matrix (`tests/parity_matrix.rs`) is at
  **100/100**.
- **The three remaining parity gaps are fixed.** Static field
  initialisers now run when the class is defined (`Counter.total = 0`
  starts at `0`, a static declared without an initialiser reads back
  as `null`). Reading a member off an enum type yields an enum member
  wrapper — `print(Color.Green)` prints `Green`, `Color.Green == 1` is
  false, `Color.Green == Color.Green` is true, `.value`/`.name` work,
  and match/switch patterns compare member-to-member — exactly as the
  reference does. Optional chaining on a non-null value no longer
  underflows the stack: `s?.length`, `obj?.f?.()`, and `f?.(1)` all
  evaluate, while the nullish short-circuit still yields `undefined`.
- **The `System.utils.Collections` classes** — `HashMap`, `LinkedList`
  (with the `List` alias), `Stack`, `Queue`, `PriorityQueue`, `Trie`, and
  `Set` are constructible with `new` (imported as
  `System.utils.Collections.X` or used from the short-name globals) and
  used through instance methods, matching the reference: sequence
  collections index like their data (`list[0]`, `map["key"]`, missing
  keys read as `null`), `Set` rejects indexing, supports `in`, stringifies
  as a sorted `{…}`, and keeps `_SetKey` identity/value membership;
  `HashMap` coerces keys with Python's `str()` (`1.5` → `"1.5"`,
  `true` → `"True"`); `PriorityQueue` accepts `"max"` or a comparator
  function (comparators re-enter the VM during sift and `toArray`);
  `LinkedList` inherits the callback array methods plus `groupBy`/
  `partition`; `filter`/`map`/`reduce`/`computeIf*` swallow callback
  failures like the reference's bare `except Exception`, while
  `groupBy`/`partition` propagate them. The static style
  (`Stack.create()`, `Stack.push(s, 1)`) raises the reference's error
  messages verbatim. Covered by `tests/collections.rs` (39 cases,
  goldens captured from the Python reference) and the
  `examples/dsa_tests/*.x` goldens; one documented divergence —
  `Set` iteration keeps insertion order where CPython walks its
  hash table (Python's own tests only assert order-independent
  results).
- **Playground/WASM note** — `docs-site/xrs.wasm` was rebuilt for the
  array methods, the collections, and the key/stack/throw-location
  parity fixes; the browser playground runs the same implementation.

## 0.2.0 — Rust rewrite & WebAssembly playground (2026-12-01)

Branch: `feat/rust-compiler-and-wasm-playground`.

### Implementation

- **The Python implementation has been deleted; the language now lives in
  Rust.** The `xlang/` package, the Python test suite (`tests/*.py`,
  including the generated corpus), `pyproject.toml`, and the Pyodide
  playground assets are gone. In their place: the `x-lang` crate under
  `src/` — std-only, edition 2024, zero external crates — covering
  lexer → parser → compiler → bytecode VM → diagnostics, plus the
  embedding API (`x_lang::api`), the C-ABI for WebAssembly
  (`src/wasm_api.rs`), and a faithful port of the reference formatter
  (`src/formatter.rs`). The toolchain is pinned in `rust-toolchain.toml`
  (1.99.1 + `wasm32-unknown-unknown`), which is what makes release wasm
  builds byte-reproducible for CI's Playground WebAssembly matches current source check.
- **190 tests, one command** — `cargo test --release` runs the unit tests
  beside the modules (`#[cfg(test)]` under `src/`), the embedding-API
  integration suite (`tests/api.rs`: run files, diagnostics, multi-file
  merge, formatting, JSON encoding), the formatter pins
  (`tests/formatter.rs`), and a golden parse of every program under
  `examples/` (`tests/examples.rs`).
- **Known gaps after the migration** — the Rust `xrs` CLI implements
  `run` (default for `x file.x`), `check`, `format`, `version`, and
  `help`, but the rest of the command surface below (`lint`, `build`,
  `compile`, `--watch`, `x.toml` config, `[scripts]`) is not yet wired up
  (run programs in the playground or through the test suite); the VS Code
  language server is still the Python script (see Editor / LSP); and the
  Rust crate has no type checker, so `check`-style type diagnostics are
  not yet reproduced outside the old Python pipeline.

### CLI

- **`xrs` is wired up** — `src/main.rs` implements `xrs [run] <file.x>
  [args…]` (running a `.x` path is shorthand for `run`), `xrs check`
  (lex + parse only, every recoverable error), `xrs format` (in-place
  rewrite via `src/formatter.rs`; prints `already formatted` when the
  text is unchanged), `xrs version`, and `xrs help`. Program arguments
  after the file path seed the `args` string array (same as the
  reference `x run file.x …`); `input()` reads process stdin when run
  from a terminal (the playground still sees EOF). An integer returned
  by `main` becomes the process exit code (0 when `main` is void);
  errors print rustc-style on stderr and exit 1, bad usage exits 2.
  A root-level `./x` launcher rebuilds `target/release/xrs` on demand
  so `./x main.x` works straight from the project directory. Program
  output is **streamed line-by-line to stdout as it is produced**
  (`run_files_limited_stream` in `src/api.rs`), so an infinite generator
  (e.g. `examples/aadhar`) shows rows live instead of buffering until
  exit. Relative `FileSystem` paths resolve against the shell's working
  directory — `const string CSV_FILE = "data.csv"` writes `./data.csv`
  wherever you launch `x` from.

### Playground

- **The browser playground runs the Rust implementation** — the compiler
  and VM in `src/` are compiled to WebAssembly (`docs-site/xrs.wasm`) and
  loaded by `playground/worker.js` through a small C-ABI. Pyodide, the
  interpreter wheel, and the `x playground` rebuild commands are gone; after
  changing `src/`, rebuild with
  `cargo build --release --target wasm32-unknown-unknown --lib` and copy
  `target/wasm32-unknown-unknown/release/x_lang.wasm` to
  `docs-site/xrs.wasm`. CI's **Playground WebAssembly matches current source** job rebuilds and
  `cmp`s the binary so a stale committed wasm fails the check. Multi-file
  runs merge helper-file declarations into the entry program (`import`
  linking is not implemented in this VM yet), and **Format** (Ctrl+S) runs
  the Rust formatter (`src/formatter.rs`, a port of the reference
  token-stream printer) and replaces the buffer with the canonical source
  (or leaves it untouched and reports the error on a lex/parse failure).
  **`System.io.FileSystem` is compiled out of `xrs.wasm`** (cfg-gated on
  `target_arch = "wasm32")` in `src/builtins.rs`) — the browser sandbox has
  no host filesystem, so the module is simply absent there; the CLI keeps
  full file I/O. Playground completions no longer offer `FileSystem`.
- **Migrating the playground from Pyodide to Rust made it dramatically
  faster.** Both runtimes were benchmarked head-to-head in Node on the same
  machine, loading the same X sources through the same JSON interface
  (median of 7 runs after warmup; outputs verified identical):

  | workload | Pyodide (before) | Rust WASM (now) | speedup |
  | --- | ---: | ---: | ---: |
  | Cold start (runtime boot to ready) | 6,942 ms | 101 ms | **69×** |
  | Hello world (per Run click) | 3.9 ms | 0.1 ms | **30×** |
  | `fib(24)` recursive (compute-bound) | 22,272 ms | 199 ms | **112×** |
  | 200k-iteration loop (mixed) | 2,573 ms | 128 ms | **20×** |

  The old stack shipped ~14 MB of Pyodide plus a Python wheel; the new one
  ships a single ~0.9 MB `xrs.wasm`.

### Formatter

- **Object literals that do not fit in 80 columns** are broken one
  `key: value` field per line with a trailing comma (Prettier-style print
  width). Short literals stay inline, nested short objects stay inline on
  their field line, and match-arm patterns (`{name: person} => ...`) are
  never broken.

### Language / interpreter

- **Diagnostics echo the source's type spelling** — error messages repeat the
  annotation exactly as it was written instead of the internal canonical
  name: `let number[] xs = ["a"];` reports `type 'number[]'` (not
  `float[]`), `let int n = "text";` reports `type 'int'` (not `integer`),
  and an aliased annotation reports the alias (`Score`, `Function`). The
  "found" side still shows the inferred type. Compatibility and equality
  are unchanged — only the wording. The `number` alias itself, its array
  forms (`number[]` through `number[][][]`), and variables named after
  their own type (`let number number = 5;`) are covered by the Rust test
  suite and documented in a new "The number type
  and array annotations" section.
- **`??` nullish coalescing** — `a ?? b` evaluates to `a` unless it is
  `null`/`undefined` (then `b`), with JavaScript's mixing restriction:
  `??` combined with `&&`/`||` without parentheses is a parse error. The
  operator chains with `?.` (`user?.profile?.name ?? "anonymous"`), works
  in both statement and expression positions, and the checker strips the
  nullish step when inferring (`a ?? b` where `a` is `string?` infers
  `string` for the non-null branch). Interaction with `?:` matches
  JavaScript: `a ?? b ? c : d` groups as `(a ?? b) ? c : d`, ternary
  branches are independent operand chains, and the no-mixing rule
  applies inside the condition — expected values cross-checked
  against Node. Closes the `??` does-not-parse
  limitation.
- **Nullable and union types** — `T?` (shorthand for `T | null | undefined`)
  and `A | B` unions now work in prefix (`let integer | null a`) and colon
  annotations, parameters, and return types. `null`/`undefined` are
  assignable where the type allows them; assigning `null` to `integer`
  reports `Cannot assign 'null' to 'x' of type 'integer'`. Argument errors
  show the whole union (`expected '(string|integer)'` /
  `expected 'string?'`), and runtime matching scores union members in
  declaration order. Closes the union/nullable limitation.
- **TypeScript-style `Promise<T>` async/await** — an `async` function's call
  type is always `Promise<T>` (declared `Promise<T>` kept as-is, plain `T`
  wrapped, `void`/`any` untouched), `async` may follow the return type
  (`Promise<{obj: {...}}> async function f()`), and async bodies are checked
  against the unwrapped `T`. Returning a promise from an async body is
  implicitly awaited (one level of flattening, as in JavaScript); `await` on
  a plain value yields the value; `typeOf(promiseCall)` is `"Promise"`.
  There is no `Promise` constructor and no `.then`/`.catch` — `new
  Promise(...)`, `.then(...)`, and `.catch(...)` are rejected (keywords are
  legal member names after `.`, so `p.catch(...)` parses and then fails at
  the call). Discarding an async call's result as a statement raises a
  runtime error suggesting `await`, and Python's "coroutine never awaited"
  warning is suppressed. `Promise<void>` functions need no return.
- **Generic type-parameter substitution is enforced** — `_signature_type`
  resolves through class + base mappings, member/field access substitutes
  receiver arguments (`Box<integer>.item` is `integer`), `new` infers type
  arguments from constructor arguments, call sites infer them from argument
  types, and overloads see the substituted signatures (method argument and
  arity errors included). `List<string>` in a `List<integer>` slot, and now
  `List<integer>.add("x")`, are type errors; Python-backed collection
  methods get a dedicated rule table (`add`/`push`/`enqueue`/`has`/`get`…
  against the element type, map `set`/`get`/`getOrDefault`/`computeIf*`
  against `K`/`V`), while dynamic collections without type arguments stay
  permissive.
- **`for ... of` over collections with element-type inference** — arrays,
  strings, `range`, and the collection classes (LinkedList/List, Stack,
  Queue, PriorityQueue, Set, HashMap keys) iterate directly without
  `.toArray()`; the checker infers the loop variable's element type from
  what is iterated (`for (Student s of students)` types `s` as `Student`)
  and validates annotated loop variables. Closes the iterator-protocol
  limitation.
- **`System.concurrent.Lock`** — a re-entrant mutex for coordinating OS
  threads: `lock()`, `tryLock()`/`tryLock(ms)` (non-blocking or bounded
  wait), `unlock()` (friendly not-owner error), `isLocked()`. Constructed
  as `System.concurrent.Lock()` (short `Lock` after import), typed as
  `Lock` in annotations, `typeOf` reports `"Lock"`, printing yields `[Lock]`,
  and the `threads` feature flag gates the module. Closes part of the
  "no locks" limitation.
- **Security hardening** — printing
  functions, builtins, thread handles, locks, and promises no longer leaks
  host-language `repr`s with memory addresses (`[function greet]`, `[Lock]`,
  `[ThreadHandle]`, `[Promise]`; unknown objects render as their class
  name); `sleep`/`tryLock`/`delay` durations must be finite (`inf`/`NaN`
  rejected instead of hanging `asyncio.sleep` or overflowing `time_t`);
  raw null bytes in string and template literals are lex errors (the `\0`
  escape already was). The suite also pins: no `eval`/`exec`/`Function`/
  `open`/`globals`/`getattr`/`__import__`, dunder and tuple-literal
  rejection, the `.x` import sandbox, clean X errors for recursion/depth/
  repeat/`Math.pow` overflow (no Python tracebacks), and the JS-compatible
  loose/strict equality semantics security checks must account for.

- **Per-file module scopes — imports no longer share one global namespace**
  (closes the `Independent module namespaces` roadmap item and the
  `import B.greet` scope-leak limitation). The loader now records what each
  file's imports bind (`Program.import_bindings`) and the order in which
  files completed (`Program.modules`), and the interpreter executes each
  source file in its own top-level `Environment` chained to the builtins,
  dependencies first. Sibling declarations stay private at runtime (calling
  an unimported helper raises `Name 'greet' is not defined` instead of
  resolving through a shared scope), an imported function still resolves its
  own file's helpers through its closure, type aliases are never bound at
  runtime (matching the flat path), and two files may declare the same
  top-level name without `'Serializable' is already declared in this scope` —
  **`x run examples/main.x` runs again** instead of failing at load. The flat
  `program.declarations` list is still built for the type checker, TypeScript
  codegen, and hand-built programs such as the REPL, which keep a single
  shared scope.
- **`typeOf` reports `"function"` for class and interface values again**,
  matching the documented JavaScript-style mapping (a regression from the
  interface work had it return `"class"` / `"interface"` and broke three
  tests while README and the builtin's own docstring said `"function"`).
- **`parseFloat(text)` and `parseInt(text, radix?)` builtins** — strict
  whole-string number parsing with no import. `parseFloat` returns a
  `float` (optional sign, decimal point, `e`-exponent, surrounding
  whitespace); `parseInt` returns an `integer` in a radix of 2–36
  (default 10). Empty input, trailing garbage (`"12px"`), and digits
  outside the radix raise `IllegalArgumentException` instead of returning
  `NaN` or a prefix value. The checker types the results `float` and
  `integer`; both names are also registered in the VS Code completions
  (they were already listed there) and the playground catalog.
- **`System.utils.JSON.parse(text)`** — strict RFC 8259 parsing back into
  X objects/arrays/scalars, the inverse of `toJSON`. Malformed JSON raises
  `IllegalArgumentException`, and non-standard `NaN`/`Infinity` literals are
  rejected. Documents nested deeper than `MAX_JSON_PARSE_DEPTH` (500
  levels) are rejected up front — `JSON.parse failed: input nests too
  deeply` — instead of relying on the host json scanner, whose guard
  depends on the C stack and became stack-sensitive on CPython 3.14;
  `response.json()` and the collections' `fromJSON`/`from_json` share the
  cap. The loader allowlists `System.utils.JSON.parse` for member
  imports (`import System.utils.JSON.parse` binds `parse`), and the
  playground catalog gains the `JSON.parse` completion.
- **`examples/main.x` passes `--feature strict_typing=on`**: the showcase's
  23 untyped `let` declarations in `examples/main_tests.x` now carry
  explicit annotations, and `deserialize` converts its string with the new
  `parseFloat` instead of the string-concatenating `0 + parts[2]`.
- **Integer and float keys** in object literals: `{ 200: "a", 1.5: "b" }`
  type-checks against `object<integer, ...>` / `object<float, ...>`, runs
  with `m[200]`, destructures as `{ 200: x }`, matches as `{ 200: v } =>`,
  and formats with the numeric key intact. Integer and string keys are
  distinct entries (`m[200]` ≠ `m["200"]`).
- **Dot access for numeric keys**: `m.200` is sugar for `m[200]` (and
  `m?.200` for `m?.[200]`), so integer-keyed maps read the same as
  string-keyed ones. The lexer no longer swallows the dot in `200.array`
  into a float, so chains like `Partipants.200.array[0]` parse.
- **Member imports no longer leak the module scope**. `import lib.greet`
  binds only `greet`; sibling declarations stay private to `lib`. Using a
  hidden sibling is a type error with an ``add `import lib.X` `` suggestion.
  Whole-module, grouped, alias, and wildcard imports are unchanged.
- **Namespace-member imports**: `export namespace` is now a declaration
  (previously a parse error), `export { ... };` may name declarations inside
  a top-level namespace, and `import util.MyNamespace.fun` walks namespaces
  inside the shortest existing prefix file to bind the member flat —
  keeping its namespace closure, so sibling references still resolve. The
  exported namespace is the export boundary (like a class and its methods):
  only the module-level namespace needs `export`, and its members and
  nested namespaces are reachable through the chain without their own
  `export`. Aliases (`import util.MyNamespace.greet as sayHi`), enums,
  import calls (`import util.MyNamespace.greet("Ada")`), and
  `import util.MyNamespace.*` (wildcard over every member, bare names and
  `MyNamespace.greet` both working, optionally aliased) work the same way;
  a missing member reports `'greet' is not a member of namespace
  'util.MyNamespace'`, and an unexported module-level hop or non-namespace
  chain part reports the usual style of error. See
  `examples/namespace_demo`. Also fixes a latent crash when a flatten
  collision was reported for a module outside the project root, and stops
  repeated imports of the same namespace member from emitting duplicate
  `const` bindings in TypeScript codegen.
- **`extends` / `implements` through namespace imports**: a class imported
  via a namespace chain (flat or dotted: `extends Shapes.Square`,
  `implements Shapes.Shape`) resolves its parent/interface — the
  interpreter defers classes whose parent is an import alias until the
  aliases bind, and the checker resolves dotted interface names the same
  way it already resolves dotted `extends`. The playground's
  `collectDeclarations` now also registers `as alias` import names for
  completions.
- **Map interfaces**: an interface whose only member is a
  `keyType key { fields }` entry names a dictionary type —
  `interface Participants { integer key { string name, ... } }` binds
  `let Participants byId = { 100: { name: "Maya", ... } }` with the same
  per-key diagnostics as `object<K, V>`, the same runtime structural check,
  `m[100]` / `m.100` access, and a TypeScript index-signature emit
  (`[key: number]: { name: string; ... };`). `key` stays a normal
  identifier elsewhere (a field or method named `key` still parses); a map
  interface cannot mix with other members, be implemented by a class, or
  be constructed with `new`.
- **Enums and interfaces used as values are rejected**: `print(Gender)`
  reports `Enum 'Gender' is a type, not a value`; `IFoo(...)` reports only
  `Cannot construct interface`; `typeOf(Gender)` stays accepted.
  Accessing a member through a type alias (`Participants.Gender`)
  reports `Type alias '…' has no member` with an import suggestion.
- **Readable record types in diagnostics**: object-shaped types print as
  `{ name: string, age: integer }` (and nested/numeric keys as
  `{ 200: { name: string } }`) instead of the internal
  `record{string name;integer age}` spelling.
- `print` on an enum or namespace prints `[enum Gender]` /
  `[namespace util]` instead of leaking a Python `Environment` repr.
- Enum member access (`Gender.FEMALE`) now infers as the enum type rather
  than `any`.
- **Interface/record mismatches say what is missing**. Returning, assigning,
  or passing an object literal where an interface (or record) is expected now
  adds gap notes: ``missing required member `age: integer` ``,
  ``missing required method `greet()` ``, and
  ``member `name`: expected `string`, found `integer` `` for each member that
  does not line up.

### Editor / LSP

- **The VS Code language server is still Python; a Rust port has been
  assessed but not started.** Everything under `src/` (lexer, parser,
  compiler, VM, formatter) is now Rust, but `vscode-xlang/server/server.py`
  (2,296 lines, `pygls` + `lsprotocol`) still drives editor diagnostics,
  completions, hover, go-to-definition, references, and code actions by
  importing the Python `xlang` package (type checker 3,715 lines +
  module loader 1,011 lines + config — packages that no longer exist in
  this repository). Assessment summary: lex/parse diagnostics and
  `textDocument/formatting` map directly onto `x_lang` (the Python server
  has no formatting handler at all — a Rust port would gain one for free
  from `format_source`); completion/hover/definition/references are
  regex-driven (~1,400 lines) and portable as logic or rebuildable on the
  Rust AST; full diagnostics parity requires porting the type checker and
  module loader (~5,000+ lines). The extension client
  (`vscode-xlang/src/extension.ts`) only needs its spawn path changed
  (drop Python interpreter resolution / `PYTHONPATH`, launch a native
  binary). The std-only rule applies to the `x-lang` crate (it must keep
  building for `wasm32-unknown-unknown`); an LSP binary would be a
  separate target free to take its own dependencies.

- **New completion and hover entries for Milestone 1 features** — the
  language server (`vscode-xlang/server/server.py`) and the playground
  catalog (`docs-site/playground/completions.js`) both offer `Promise<T>`,
  `Lock`, and `ThreadHandle` in type positions, the `Lock` members
  (`lock`/`tryLock`/`unlock`/`isLocked`) and `ThreadHandle` members
  (`join`/`isAlive`) after a `.`, the `System.concurrent` namespace
  children (`Lock`, `Thread`, `Async`) with `Async.delay`/`Async.all` and
  `Thread.start`, and the `sleep` builtin. The server's type list also
  gains the previously missing `integer` and `var` spellings, with hovers
  for `integer`, `var`, `Promise`, `Lock`, and `ThreadHandle`.

- **Quick fixes for missing imports**: the checker's
  ``add `import utils.greet` `` suggestion now surfaces as an
  ``Add `import utils.greet` `` code action in the VS Code extension,
  inserting the statement after the file's last import.
- **Auto-import completions**: typing the name of an export from a local
  `.x` file offers it with the matching `import` edit applied on accept.
  Already-declared names and already-imported modules are skipped.
- **Member suggestions resolve across imports**: `Gender.` offers the
  enum's members even when the enum lives in an imported file (same for
  interfaces behind `object<K, V>` aliases, with dotted paths like `t.200.`
  walked segment by segment), and object-literal receivers offer the
  literal's own keys before the builtin `keys`/`values` methods.
- **Playground completions after `.` for user types**: the browser
  playground now offers user-declared enum members (`Gender.`),
  class/interface fields (`IParticipantValue.`), and object-literal keys
  (`let object<string, any> obj = { "name": ... }` → `obj.` offers `name`),
  scanning **every open playground file** so types imported from another
  tab complete too. Type-before-name annotations (`let IParticipantValue p
  = ...`) and enum-valued bindings (`let g = Gender.FEMALE`) infer the
  receiver's type; `let g = Gender.FEMALE` also works.
- **Playground import-path completions**: `import ` (Ctrl+Space) offers the
  other open playground files; `import util.` offers that file's exported
  declarations plus a `*` wildcard; `import util.Ns.` offers the names
  inside its exported namespace. Non-exported declarations stay hidden.
- **Playground `Ns.` completions**: a namespace's declared members
  (functions, classes, interfaces, enums, types, variables, nested
  namespaces) now complete after `Ns.` — for same-file namespaces,
  dotted `import util.Ns` bindings, and `as` aliases alike, with nested
  `A.B.` chains walked. Class-member scanning also accepts method
  signatures that end in `{` (the usual multi-line style).
- **Playground suggestions scan every open file** in plain and
  type-position contexts too (`let x: `, parameter annotations,
  `extends`/`implements`): types, functions, imports, and variables
  declared in another tab complete in whichever file you type. The plain
  pool now includes user types, so `let Participant` offers
  `Participant`.

### Tooling / CI

- **CI rewritten for Rust** — `.github/workflows/tests.yml` now runs three
  jobs on every push and pull request: `cargo test --release` (the whole
  suite); a **Playground WebAssembly matches current source** check that rebuilds the wasm
  library and `cmp`s it against the committed `docs-site/xrs.wasm` (then
  verifies the binary exports the worker's C-ABI); and `node --check` over
  the authored docs-site JavaScript. The Python jobs (pytest on 3.10 and
  3.14, playground-wheel staleness against `xlang/`) and the generated
  regression corpus are gone with the implementation they tested; the
  `pyproject.toml` `dev` extra went with `pyproject.toml`.
- **`x lint` (Python CLI, since removed)** — the `undeclared-variables`
  rule landed on the Python CLI before the rewrite: a name that resolves
  to no local, parameter, declaration, import, builtin, or enabled feature
  global is reported with the runtime's `Name 'x' is not defined` wording
  and exits 1; a clean file prints `no lint issues`. Configured per
  project in the `[lint]` table (`undeclared-variables`, default `true`).
  The rule itself is not yet available in the Rust `xrs` CLI — see the
  known gaps under Implementation.

### Documentation

- **New example: `examples/aadhar/`** — the JS resume-aware Aadhaar CSV
  generator, transpiled to statically-typed X. `aadhar_generator.x`
  validates Verhoeff checksums with module-private tables; `main.x` resumes
  from the last `id,value` row and writes each record through a `CsvWriter`
  opened in `try (...)` parens — `close()` runs on every exit path, before
  the optional `catch` reports a failed append as `[STOP]`. Both files pass
  `x check --feature strict_typing=on`; linked from the try-with-resources
  section and the examples tree in both READMEs.

- **Milestone 1 language docs** across `README.md` and `docs-site/README.md`:
  new `### Nullish coalescing: ??` and `### Nullable and union types`
  sections, a rewritten `### Async/await` section documenting
  `Promise<T>`/await/implicit flattening and the deliberate absence of
  `new Promise`/`.then`/`.catch`, a `### Locks` section with the full
  `System.concurrent.Lock` API table, a `for ... of` collections example in
  the loops chapter, a `## Security` section describing the hardened
  interpreter model (with the warning that X has the OS user's
  permissions), collection-method argument checking in the generics
  bullet and DSA chapter, and refreshed "Language features implemented"
  bullets. The stale limitation bullets (`??` does not parse, unions do
  not exist, generics not enforced, iterator protocol TODO, no locks) and
  the collections "Iterator protocol" / "Static type enforcement" TODOs
  are now marked done; the remaining limitations list names automatic type
  narrowing, nominal inline records, and atomics/cancellation instead.

- Both READMEs describe the new per-file module scopes: the interpreter
  architecture section explains `Program.modules` / `Program.import_bindings`
  and one environment per file, the import section notes runtime privacy, and
  the root README's `import B.greet` entry plus the docs README's `Known
  issue` write-up are re-marked as fixed (the roadmap's `Independent module
  namespaces` item is gone).
- The docs renderer understands **CommonMark code spans**: closing on an
  equal run of backticks, so help strings like ``add `import X` `` and the
  inline `` ```x file.x `` examples in how-it-works render correctly.
- Restored five lost list-continuation indents in `docs-site/README.md`
  (decorator and `delete` bullets plus the checklist wrap), whose
  continuation lines were rendering as stray paragraphs.
- "Current limitations" now records that interfaces have no
  TypeScript-style index signatures (`[key: number]: T` reports
  `Expected a name`) and shows the `object<K, V>` alias equivalent.
- The root README links the published site and the
  **[browser playground](https://thisismayuresh.github.io/x-lang/playground.html)**
  up top and documents the new CI workflow under Tests.

## 0.1.0 — Monaco playground, topbar navigation & changelog (2026-10-19)

Merge: PR #14 (`feat/playground-monaco-and-changelog`).

- **Monaco editor** replaces CodeMirror 5 in the browser playground. Monaco
  and its AMD loader are **vendored** under `docs-site/playground/monaco/`
  (about 4.3 MB) — no CDN at runtime. Light (`vs`) and dark (`vs-dark`)
  themes follow the site theme toggle.
- Custom **X language** support: Monarch tokenizer (keywords, types,
  strings including templates, comments), language configuration for
  auto-closing brackets/quotes, and a completion provider (Ctrl+Space /
  as you type after `.`) with type-aware members
  (`let s = "hi"` → string methods).
- Multi-file projects use up to 5 virtual files, each a separate Monaco
  **model** (`inmemory://playground/<name>.x`); error lines use Monaco
  **markers** plus the rustc-style diagnostic block in the output pane.
- **Topbar navigation** across the docs site: Docs / Changelog / Playground
  with an active tab.
- New **Changelog and release notes** page (`docs-site/about/changelog.md`),
  linked from the docs intro and the docs-site README.
- `project-ideas.md` is no longer tracked (gitignored).

## 0.0.7 — TypeScript compilation & test hardening (2026-10-18)

Merge: PR #13 (`feat/typescript-compile-and-tests`).

- **`x compile`** — type-checks like `check`, then emits a TypeScript
  translation of the entry file and its imports (`codegen` package with a
  tree-walking TypeScript emitter). `--target`/`--out` flags and a
  `[compile]` table in `x.toml`.
- **Tests grow by ~300 cases**: 133 TypeScript-compile emitter/CLI tests,
  39 class/inheritance/nesting, 61 object-literal/type-annotation/value-type,
  and 65 switch/match/decorator/closure/equality/enum/exception cases.
- TypeScript compile demos for oop, match, async, exceptions and nesting;
  config docs for `[compile]` and the full built-in command list.
- Playground wheel rebuilt from the updated `xlang/` sources.

## 0.0.6 — Example gallery (2026-10-15)

Merge: PR #12 (`feat/examples`).

- New examples: `exceptions/try_with_resources.x`, `subscription_demo.x`,
  `toString.x`, with README entries for each.

## 0.0.5 — Diagnostics, completions & cross-file editor intelligence (2026-10-13)

Merges: PR #8 / #9 (`feat/doc-site-and-wsam-playground`), PR #11
(`feat/banking-platform-and-lsp-navigation`).

- **`object<K, V>` literals are validated key by key** with friendly
  diagnostics (a numeric key against `object<integer, …>` etc.).
- The playground renders **rustc-style diagnostics** in the browser and
  always launches clean on the hello-world example.
- **Type-aware member completions** in VS Code: after
  `let p = new Point();` the popup for `p.` offers only `Point`'s fields
  and methods; built-in collections get the same treatment.
- **Collections switch to `new` + instance methods** (from static call
  style) — the VS Code extension version bumps to **0.1.1** here.
- **Import-aware LSP diagnostics and cross-file Go to Definition**:
  the server loads the document through the same `ModuleLoader` as
  `x check`, so cross-file `implements`/`extends` type errors surface, and
  Ctrl+Click crosses direct `import` statements.
- `banking_platform` — a Java-to-X translation example.
- Decorators demo extended (composing, method and class decorators);
  `settings_types` fixed to pass strict typing; `INTROSPECTION.md` design
  notes added.

## 0.0.4 — Doc site, type-system flags & browser playground (2026-10-10 → 2026-10-11)

Merges: PR #6 / #7 (`feat/doc-site-and-wsam-playground`).

- **Docs site** ships (`docs-site/`), later published via the GitHub Pages
  workflow (with `.nojekyll` so assets serve verbatim).
- **String-literal types and literal unions**: annotations like
  `"theme" | "backup"` (also with colon syntax), enforced by the type
  checker, plus
  case-insensitive **primitive aliases** behind the `primitive_aliases`
  feature flag in `x.toml` (parser, type checker, runtime overload
  matching, config, tests).
- **Browser playground** (first cut): the real `xlang` interpreter inside
  **Pyodide** (CPython → WebAssembly) in an **ES-module** Web Worker;
  `run_files` / `run_source` / `format_file` API; wheel build script
  (`x playground`, `x playground-watch`, `x playground-check`).
  Pyodide and CodeMirror 5 are **vendored** (no CDN, with CDN fallback only
  if the local files are missing).
- Playground editor: CodeMirror X syntax mode, bracket guides, static
  completion catalog, bundled example programs, multi-file (max 5),
  Format (Ctrl+S), draggable splitter, localStorage restore, fatal error
  bar.
- `AGENTS.md` repository agent instructions; playground internals docs;
  `settings_types` example.

## 0.0.3 — REPL, import suggestions & formatter (2026-10-09)

Merges: PR #4 (`feat/repl-implemented`), PR #5 (`feat/implemented-formatter`).

- **REPL** — session-scoped type checking of each entry before execution.
- **File member import suggestions**: using a hidden sibling declaration
  suggests the `import` that would bind it.
- **`x format`** — the token-stream formatter (two-space indentation,
  normalized spacing, idempotent).
- `dev` script added to `x.toml` scripts.

## 0.0.2 — HTTP module, LSP & type suggestions (2026-10-08)

Merges: PR #2 (`feat/implemented-http-module`), PR #3
(`feat/lsp-and-type-suggestions`).

- **HTTP `fetch`** in `System.io.Network`.
- **Language Server Protocol server + type suggestions** for VS Code
  (diagnostics, completions, hover) and the first `vscode-xlang`
  extension scaffold.
- **File watch mode** (`x --watch` / `-w`) wired into the CLI usage, and
  toml default-export fixes.

## 0.0.1 — Core language, runtime & standard library (2026-10-05 → 2026-10-07)

Merge: PR #1 (`feat/implement-toml-and-language-specs`).

- **The language itself**: lexer, parser and tree-walking interpreter for
  the full surface — classes, interfaces, enums, decorators, pattern
  matching, exceptions, namespaces, async and threads; multiline template
  literals with interpolation; top-level executable statements.
- **Modules**: import/export with module structure, duplicate-`main`
  warnings, an enhanced module loader, and language utils.
- **Standard library**: `Console` built-in io module, asynchronous
  filesystem operations, and the **DSA collections library** — HashMap,
  LinkedList, Stack, Queue, PriorityQueue (heapq), Trie (incl.
  `getWordsWithPrefix`), Set, the iterator protocol and `List.groupBy` /
  `partition`.
- **Configuration**: `x.toml`-based configuration and feature flags, a
  sample `x.test.toml`, and configuration management in the CLI.
- **Diagnostics**: proper type-error reporting; constructor rules (a
  constructor may not return a value, return-type validation).
- **Tests begin**: the first interpreter/type-checker test batches.
- 20 DSA algorithm examples; interface declarations with runtime
  validation of function types.

---

When you add a user-visible change, append a bullet under **Unreleased**
(or a dated section if you cut a release) in the same change as the code.
See `AGENTS.md` for the documentation policy.
