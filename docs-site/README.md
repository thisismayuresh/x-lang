# X language

X is a small, statically checked language that runs on its own interpreter.
It has real classes, interfaces, exceptions, decorators, and a standard
library, with syntax that reads like the languages you already know.

This page is the complete reference. Where a block is followed by an
**Output** block, the two were run together: the output is exactly what the
interpreter printed. Run any example yourself with `x run file.x` after
[setting up](#setup) the toolchain.

Curious how this page turns a README into a website? See
[How this site is built](?page=about/how-it-works.md) and the
[project ideas](?page=about/project-ideas.md) behind it. Release notes are
in the top bar under **Changelog**.

Want to try a snippet without leaving the browser? Open the
[playground](playground.html) — a Monaco editor with X syntax highlighting
and code suggestions on the left, live output on the right. The same Rust
lexer/parser/compiler/VM that live in `src/` execute in WebAssembly inside
a Web Worker, so nothing is sent to a server.

## Browser playground (WebAssembly)

The [playground](playground.html) runs the **real** X implementation in
your browser. There is no second implementation — the browser executes X
through the same Rust pipeline this repository ships (`src/`), compiled to
a WebAssembly library (`xrs.wasm`), not through a transpiled JavaScript
build.

### Technologies

| Piece | Role |
| --- | --- |
| **`xrs.wasm`** | The `x-lang` crate (lexer → parser → compiler → VM) compiled to **WebAssembly** with `cargo build --release --target wasm32-unknown-unknown --lib`. Checked in at `docs-site/xrs.wasm`; exports the C-ABI (`xrs_alloc`, `xrs_execute`, `xrs_check`, `xrs_format`, …) that the worker calls. |
| **ES-module Web Worker** | `docs-site/playground/worker.js` fetches and instantiates `xrs.wasm` off the main thread so an infinite loop can be terminated without freezing the tab. It is spawned as a **module** worker (`{ type: "module" }`). |
| **Monaco editor** | Microsoft’s VS Code editor core, **vendored** under `docs-site/playground/monaco/` (no CDN). Light/dark (`vs` / `vs-dark`), X Monarch highlighting, colourised matching bracket pairs, auto-close brackets/quotes, completions. Template `{expression}` interpolations are tokenized as real X expressions, including nested braces/templates and `{{`/`}}` literal-brace escapes. |
| **Xterm.js terminal** | `@xterm/xterm` **6.0.0** + `@xterm/addon-fit` **0.11.0**, **vendored** under `docs-site/playground/xterm/` (no CDN). The output pane is an interactive terminal: program output and ANSI-coloured rustc-style diagnostics share it with an `x>` command prompt, command history, a blinking cursor, and dim inline completion (Tab accepts commands/files/history or lists ambiguous matches). Theme follows the docs light/dark palette and refits on pane resizes. |
| **Completions** | **Ctrl+Space** (or as you type): keywords, types, builtins, snippets **plus names declared across all open playground files** (variables, parameters, functions, classes/interfaces/enums, imports). After `.` the member list is picked from the receiver’s inferred type: catalog members (`let s = "hi"` → string methods, `let xs = [1]` → list methods), **user-declared enum members and class/interface fields** (`Gender.`, `IParticipantValue.` — including types imported from another file), and **object-literal keys** for `object`-inferred variables. Inside an object-destructuring pattern (`let { | } = person`, `({ | } = person)`) the right-hand object/class field names are suggested (already-used keys are omitted), and typing at least `im` pins `import` above `implements`. Inside `import` the path completes: other open file names first after `import ` (sort order `0…`), then `System` and the static `System.…` paths (`System.io`, `System.utils.Math`, `System.concurrent.Lock`, … — `System.io.FileSystem` is omitted because the wasm build compiles it out), then that file’s exported declarations plus `*` last (`~~~`) after `import util.`, and exported-namespace members after `import util.Ns.`. Outside imports, `Ns.` offers a namespace’s declared members — including through a dotted `import util.Ns` binding, an `as` alias (`Shapes as S` → `S.`), and nested `A.B.` chains — and `System.` chains walk the member catalog at any depth (`System.io.Console.` → `print`, `input`; `System.process.` → `exit`, `args`, `Environment`). Known catalog names without a local declaration (`Console.`, `Math.`, `Stack.`) resolve straight to their member lists — including while typing a partial member (`Math.Inf` → `Math.Infinity`). Typing `Math` offers the module and accepting it auto-inserts `import System.utils.Math` when missing. Plain and type-position suggestions (after `: `, `extends`, `implements`, bare `let x = `, parameter annotations) scan **every open file**, so a type, function, import, or variable declared in another tab appears here too. Object/interface literals are shape-aware: a `UserDetails` return offers `name`/`gender`/`age`, `gender: ` offers `Gender.MALE`/`Gender.FEMALE`, and inside an interface body user-declared types sort first. Map literals (`object<string, UserDetails>`) suggest value fields inside each entry and at the top level instead of treating top-level keys as fields; one-argument `Object<UserDetails>` completes the single-object shape. The type checker explains two-argument maps and reports missing interface fields. String member completion covers the full runtime catalog, and a variable initialised from a function call uses that function’s declared return type (including after `await`). Static catalog: `playground/completions.js`; declared-name/member scan, shape resolution, and `importCompletions` in `playground.js`. |
| **`x_lang::api`** | Thin Rust API (`run_files`, `check_files`, `format_source`, JSON encoding) in `src/api.rs`, exposed to the worker through the C-ABI in `src/wasm_api.rs` (`xrs_execute`, `xrs_check`, `xrs_format`). By default it runs with the crate’s interpreter defaults; the playground’s **Config** panel edits a full `x.playground.toml` document as text, and the worker hands that string to `xrs_set_config` before every execute/check, so the browser parses and validates configuration with the same loader as the CLI (`config::config_from_str`) — including `strict_typing` enforcement via `run_files_with_config` → `src/strict_typing.rs` and the conservative static type pass in `src/type_checker.rs`. |

### How interpreter changes reach WASM

The playground ships a prebuilt `docs-site/xrs.wasm`. After changing
anything under `src/`:

```sh
cargo build --release --target wasm32-unknown-unknown --lib
cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm
```

The worker fetches `xrs.wasm` with `cache: "no-store"`, so a reload after
a rebuild always runs the new interpreter.

### Terminal commands

The output pane is also a small CLI. Click it to focus the terminal, then
type an `x` command and press Enter; Up/Down recall history, Tab completes
commands/files/history, and Ctrl+C interrupts a running worker. The prompt
starts as `x>` and every command leaves a fresh prompt when it finishes.

| Command | Behaviour |
| --- | --- |
| `x help`, `x --help` | Print the command reference. |
| `x --version`, `x -V` | Print `xrs 0.2.0` (from `X_VERSION` in `playground.js`). |
| `x <file.x>`, `x run [file.x]` | Run an open file through the worker; defaults to `main.x`. |
| `x check [file.x]` | Lex and parse only through the new `xrs_check` C-ABI export and report syntax diagnostics. |
| `x format [file.x]` | Format an open file with `xrs_format`; the editor buffer updates and the terminal reports `Formatted <file>`. |
| `x test [file.x]` | Browser mapping: runs the named file (or the active file). The CLI’s `x test` is a `[scripts]` shell command, which the WASM sandbox cannot spawn. |
| `x repl` | Starts a multiline browser REPL; incomplete blocks continue with `...`, declarations accumulate and rerun in one `repl.x` session, and `.exit` / `exit` / Ctrl+D (or Ctrl+Z) leaves. |
| `x watch [file.x]`, `x watch off` | Re-run the named/active file after a 500 ms debounce whenever the editor changes; `off` stops. |
| `x clear` | Clear the terminal and print a fresh prompt. |

While typing, the best command/file/history completion appears dim after the
cursor; **Tab** accepts it, or lists every match when several share no longer
prefix. Unknown commands print `command not found`. Commands resolve names
against the open playground files (case-insensitive, `.x` added when omitted), so
`x main.x` is the same implicit run as `x run main.x`. UI **Run** and
**Format** keep working and also leave the terminal at a prompt.

### Multi-file projects, format, layout

- Up to **5 files** under the `playground/` virtual folder. The entry is the
  file named `main.x` when present, otherwise the first file; any file name
  works. The entry file runs in full; the other files contribute
  their declarations (and top-level `let`s) to the same program so
  cross-file references resolve. `import` linking is not implemented in
  this VM yet, so a helper file's own top-level statements do **not**
  run. Each file is a separate Monaco **model**.
- **Format** (or **Ctrl+S**, or `x format [file]`) runs the Rust formatter
  (`x_lang::formatter`, a port of the reference token-stream printer) and
  replaces the buffer with the canonical form: two-space indentation, 80-column
  Prettier-style object expansion, match-arm patterns never broken, comments
  and string contents preserved verbatim, and idempotent. If the file has a
  lex or parse error, the buffer is left unchanged and the error is shown in
  the output pane. `x check [file]` performs the CLI’s lex/parse-only pass.
- The **? Shortcuts** button in the editor header opens a **Help** modal
  listing **Ctrl/Cmd+Enter** (run), **Ctrl/Cmd+S** (format),
  **Ctrl/Cmd+Space** (completions), **Ctrl/Cmd+click** or **F12** (go to
  definition), and **Esc** (close). It closes with the × button, Esc, or a
  backdrop click, and returns focus to the button.
- **Ctrl/Cmd+click** or **F12** jumps to a function, type, variable, or
  parameter definition, including definitions in another open file.
- **Fullscreen buttons** at the far right of the editor file bar and the
  Output header maximise that pane. The choice is stored in
  `localStorage` under `x-playground-fullscreen`; clicking again (or Esc)
  restores the split view.
- Drag the vertical splitter between the editor and the output pane.
- Every launch starts clean on the **Hello, world** example — the playground
  no longer restores a previous session from `localStorage`. **Reset** at any
  time returns to the same starter program. (Only the Config dialog’s
  `x.playground.toml` text persists across reloads, under
  `x-playground-config`.)
- **Config** (toolbar) opens a **modal dialog for the full
  `x.playground.toml` document** — a monospace textarea with a **Preset**
  picker (Default, Strict typing, All feature gates off) and
  **Save**/**Cancel** buttons, seeded with the minimal `[features]`
  document (`strict_typing = false`). Pick a preset or edit the text
  directly — flip `strict_typing = true` to require explicit types on
  every declaration — then **Save** (kept in `localStorage`; **Cancel**,
  **×**, `Esc`, or clicking the backdrop reverts unsaved edits). The
  saved text is sent with the next
  **Run**. Save reports `Config saved — …` (and calls out `strict typing
  on`), so the next run’s setting is visible without opening the dialog.
  The worker passes the saved text to `xrs_set_config` on every run, and
  the Rust side parses/validates it with the CLI’s loader. A malformed
  document is refused and reported in the output terminal pointing at
  `x.toml:line:col`; `strict_typing = true` runs the same enforcement
  pass as the CLI (`src/strict_typing.rs`) and reports missing return
  types, parameter types and variable types with the reference’s exact
  messages and `= help:` lines. With `type_checker` on (the default),
  `src/type_checker.rs` also rejects definite initializer, return,
  assignment, and call-argument mismatches. The whole schema is editable — e.g. add
  a `[run]` `args = [...]` section to seed the program’s `args` global
  exactly like `x run`. Disabled features are enforced when the
  worker parses the staged files (`Language feature '…' is disabled in
  x.toml`). The seed matches the interpreter defaults, so an untouched
  panel changes nothing.
- Error lines get Monaco **markers** (squiggles) plus a rustc-style
  diagnostic in the output pane.
- Windows narrower than 820px get a dismissible **wider-window** notice;
  the layout still stacks and remains usable after “Continue anyway”.
- The strip under the output pane is reserved for **fatal errors** (WASM
  boot failure, worker crash). Ordinary program errors are written into
  the **Xterm.js terminal** after the program output, rendered like the
  CLI’s rustc-style blocks: `-->` location, the offending source line, a
  `^^^` caret, and any `= note:` / `= help:` follow-ups the checker
  produced — **coloured the way the CLI colours a TTY**: bold red
  `error` label and caret run, bold blue `-->`/`|` gutter, bold cyan
  line number, red trailing message, cyan `= note:` and green
  `= help:` (all contrast-checked ≥ 4.5:1 against the terminal
  background in both themes). Plain output and diagnostics share the
  same terminal surface on the neutral green-tinted console background;
  the fatal bar stays a heavier red strip with a solid accent edge and a
  bold `Fatal —` prefix so it never reads like an ordinary diagnostic.
  The terminal is cleared on every run and supports scrollback,
  selection and copy; diagnostic text is part of the terminal stream, so
  it can be selected and copied with the rest of the output.

Network, true OS threads, and the **host filesystem** are not available
inside the WebAssembly sandbox: `System.io.Network` will not run in the
browser, and `System.io.FileSystem` is compiled out of `xrs.wasm` entirely
(the `filesystem` feature is off, matching the reference playground). A
program that imports it fails at bind time with the usual `has no member
'FileSystem'` diagnostic. `Thread.start`/`Lock` and the `Async` helpers do run in
the browser, but the VM executes them eagerly on one thread — they are
observable concurrency APIs, not parallel OS workers. Use the CLI for file
I/O and real host processes.

### Serving the playground locally

The playground is plain static files, but it **must be served over HTTP**: the
worker `fetch`es `xrs.wasm` and is loaded as an ES module, neither of which
works from a `file://` URL. Serve the repository
root with any static server:

```sh
python3 -m http.server 8080
```

Then open the docs at `http://127.0.0.1:8080/docs-site/` and the playground at
`http://127.0.0.1:8080/docs-site/playground.html`. The site itself needs no
build; after `src/` changes rebuild `xrs.wasm` with the cargo commands
above.

### Publishing to GitHub Pages

The site is static, so it deploys as-is. GitHub Pages' **Deploy from a branch**
setting only offers `/ (root)` or `/docs`, which is why a folder named
`docs-site/` never appears in that picker. Keep the name and publish through
**GitHub Actions** instead:

1. Push the repository — the workflow lives at
   `.github/workflows/deploy-docs.yml`.
2. On GitHub: **Settings → Pages → Build and deployment → Source = GitHub
   Actions**.
3. Merge to `main` (or `development`), or run the **Deploy docs site** workflow
   manually. It uploads `docs-site/` as the Pages artifact and deploys it, so
   the whole playground ships too.

Because the playground loads `xrs.wasm` and a module
worker, it needs a real HTTP(S) origin — GitHub Pages qualifies. The committed
`docs-site/.nojekyll` keeps Pages from running Jekyll, so the vendored
Monaco assets are served verbatim.

The published URL is `https://<user>.github.io/<repo>/` for a project site, or
`https://<user>.github.io/` for a `<user>.github.io` repository. If you would
rather use branch-based deploys, rename `docs-site/` to `docs/` and select
`/docs` in the picker.

## Setup

The implementation is pure Rust (edition 2024, zero external crates):

```sh
cargo build --release
cargo test --release
```

The `xrs` CLI binary (`src/main.rs`) runs X programs from the terminal;
an `./x` launcher at the repository root rebuilds it when `src/` changes
and forwards its arguments (`./x main.x a b`, `./x check main.x`,
`./x format main.x`, `./x version`, `./x help`). Bare `x` works once the
repo is on your `PATH`. The command reference below is the full intended
CLI surface; `lint`, `build`, and `compile` are **not yet implemented**
in the Rust binary. `--watch` works for `run`, `check`, and `format`, and
`x repl` is interactive. The `x.toml` configuration surface is discovery,
`--config <path>`, `--no-config`, and `[scripts]`. The former Python package
(`pyproject.toml`, `xlang/`) has been removed — there is nothing to
`pip install`.

## Command-line interface

```sh
x run path/to/main.x [arguments...]
x path/to/main.x [arguments...]
x init [name]
x check path/to/main.x
x lint path/to/main.x
x build path/to/main.x
x compile path/to/main.x --target typescript --out dist/main.ts
x format path/to/main.x
x --watch format path/to/main.x
x -watch path/to/main.x
x --config path/to/x.toml --feature async=off check path/to/main.x
x run --profile development path/to/main.x -- --verbose "value with spaces"
x start
x start -- extra script arguments
x repl
x version
x help
```

- `run` executes an X source file and supplies remaining command-line values
  through the `string[] args` parameter to `main`.
- `init [name]` scaffolds a self-contained project in `./<name>/`: a named
  `x.<name>.toml` config, a starter entry file (`main.x`), an executable `x`
  launcher, a bundled copy of the `xrs` runtime, `README.md`, and a
  `.gitignore` for the binary. `x` is the project-local launcher; `xrs` is
  the interpreter binary it executes. The launcher prefers the bundled copy
  and falls back to an `xrs` on `PATH`. On a terminal it asks for the
  project name, entry file, strict typing, type checker, and whether to bundle
  the runtime;
  `--yes` accepts the defaults. `--directory`, `--entry`, `--name`,
  `--strict`/`--no-strict`, `--no-type-checker`, `--no-binary`, `--here`,
  `--force`, and `-y` make it scriptable. A non-empty target is refused
  unless `--force` is given. Run the result with `cd <name> && ./x run main.x`.
- Running `x file.x` is shorthand for `x run file.x`.
- The entry file may have any name; `main.x` is only the CLI/playground
  default. A zero- or one-argument `main` is auto-invoked when present;
  top-level statements run without one, and other function names are not
  auto-invoked.
- `check` lexes and parses the entry file and its imports.
- `lint` runs the `undeclared-variables` rule over the same loaded program:
  a name that resolves to no local, parameter, declaration, import, builtin,
  or enabled feature global is reported as a `lint error` (line and column
  included), and the command exits 1; a clean file prints
  `no lint issues` and exits 0. Runtime-provided names — `input` while
  `command_input` is on, the `[imports].default` aliases, builtins like
  `print` and `range`, exception classes, and the bindings introduced by
  `catch`, destructuring declarations, match patterns, and nested enums —
  all resolve, so the rule matches what `x run` would accept. Ordinary type
  errors belong to `check` and are not re-reported here. The rule can be
  switched off per project in the `[lint]` table of `x.toml` (see below).
- `check`, `build`, and `run` report all recoverable lexical and syntax errors
  found in the loaded source files before execution. A malformed construct can
  limit recovery, so errors after it may not be discoverable in that pass.
- `build` currently performs the same validation; it does not emit a native
  executable.
- `compile` type-checks the program like `check`, then emits a TypeScript
  translation of the entry file and its imports. It runs after type-checking
  succeeds, so type errors abort compilation before any output is written. The
  target language defaults to `typescript` (currently the only supported
  target); the output path defaults to the source file's name with a `.ts`
  extension. Both can be overridden with `--target`/`--out` flags or the
  `[compile]` table in `x.toml` (see below). Missing output directories are
  created automatically.
- `format` rewrites the source file in place with canonical formatting
  (implemented by `src/formatter.rs`, a port of the reference formatter):
  two-space indentation, normalized
  spacing around operators and commas, `if`/`else` and `try`/`catch` kept on
  one line, one statement per line, comments and string literals preserved
  verbatim, and at most one blank line between statements. Object literals
  that do not fit in 80 columns are broken one `key: value` field per line
  with a trailing comma; match-arm patterns are never broken. Formatting is
  idempotent; a file that is already formatted is left untouched. Files with
  syntax errors are diagnosed instead of rewritten.
- `-w`/`--watch` (also spelled `-watch`) runs the command once and re-runs it
  whenever the entry file, one of its imported files, or `x.toml` changes;
  press Ctrl+C to stop. Errors keep the watcher alive, so saving a fix
  triggers the next run. In the Rust binary watch mode works with `run`,
  `check`, and `format`, and must appear before the source file. Combined
  with `format` (`x --watch format file.x`), the file is automatically
  reformatted every time you save it while typing.
- `x repl` starts an interactive session. Declarations keep their state
  between entries, a trailing expression prints its value, and an entry
  continues onto the next line while brackets are open. `.help`, `.exit`,
  `.suggest <prefix>`, `exit(code)`/`quit(code)`, and Ctrl-D work; on a
  terminal, Tab completes names and Up/Down recall history. Each entry is
  parsed and type-checked together with the earlier entries, using the same
  `[features]` gates as `run` (pass `--no-config` or feature flags before
  `repl` to change them).
- Commands listed in the `[scripts]` table of `x.toml` run with `x <name>`,
  similar to `pnpm start` and package.json scripts.
- The process exit code is taken from an integer returned by `main`; a `void`
  or inferred-void `main` returns success. `System.process.exit(code)` stops
  immediately with that status from anywhere — in the REPL, `exit(code)` and
  `quit(code)` do the same. Inside a thread the exit takes effect when the
  thread handle is joined.

## Project configuration

The CLI discovers `x.toml` in the current directory by default, falling back
to the source file's directory when the current directory has none. A named
project config written by `x init`, `x.<project>.toml`, is also discovered
when no `x.toml` is present (`x.toml` always wins; `x.test.toml` is never
treated as a project config). Pass
`--config path/to/file.toml` to select another file, or `--no-config` to
disable discovery. Command-line `--feature NAME=on|off` settings override
feature values in TOML. The supported features are `access_modifiers`,
`array_push`, `arrow_functions`, `async`, `bulk_export`, `classes`,
`collections`, `command_input`, `concurrency_primitives`, `decorators`,
`destructuring`, `enhanced_input`, `enums`, `equality`, `exceptions`,
`filesystem`, `generics`, `interfaces`, `loops`, `math_library`,
`namespaces`, `network`, `object_literals`, `pattern_matching`, `records`,
`spread`, `static_methods`, `switch`, `threads`, `type_checker`, and
`unions`. They all default to enabled. The experimental `url_imports`,
`package_manager`, and `strict_typing` features are also supported but
default to disabled. The `primitive_aliases` feature is also **off by
default**; enabling it makes built-in type spellings case-insensitive (see
[Type names are case-sensitive by default](#type-names-are-case-sensitive-by-default)).

### Turning language features on and off

Feature flags are a core part of the language: every optional syntax and
standard-library area is gated by a boolean in `[features]`, so a project can
restrict itself to exactly the subset it needs. Disabling a feature makes its
syntax a **compile-time** diagnostic, reported before any statement executes.

```toml
[features]
classes = false
pattern_matching = false
primitive_aliases = true
```

Resolution runs in three layers, later ones winning:

1. **Interpreter defaults** (the values a bare `x run` and the
   playground’s Config panel start from): most features are on; the
   experimental `url_imports`, `package_manager` and `strict_typing` are
   off, as is `primitive_aliases`.
2. **`[features]` in `x.toml`**, discovered upward from the working directory
   (or the source file's directory), overrides those defaults.
3. **`--feature NAME=on|off`** on the command line overrides TOML. Repeat the
   flag for several features; it applies to `run`, `check`, `build`, `repl`,
   and `format`.

Values must be TOML booleans (`true` / `false`). An unknown feature name
fails with the list of supported features, and a program that uses a disabled
feature is stopped with a diagnostic naming the feature:

```text
error: Language feature 'classes' is disabled in x.toml
 --> main.x:1:1
  |
1 | class Point {
  | ^^^^^ Language feature 'classes' is disabled in x.toml
```

`--no-config` ignores `x.toml` entirely (defaults only) and
`--config path/to/file.toml` selects a specific file, so a single project can
keep several feature profiles. The browser playground starts from the
interpreter defaults and can override them by editing its full
**`x.playground.toml`** document in the **Config** panel; that text is
parsed with the same loader, disabled features are enforced while the
worker parses the staged files, and `strict_typing = true` runs the same
enforcement pass (`src/strict_typing.rs`) the CLI runs.

The repository's [x.toml](./x.toml) demonstrates the schema:

```toml
[cli]
default-command = "run"
color = "auto" # auto, always, or never

[features]
classes = true
pattern_matching = false

[run]
args = ["from config", "argument with spaces"]

[run.environment]
APP_MODE = "development"

[run.profiles.test]
args = ["profile-specific argument"]

[run.profiles.test.environment]
APP_MODE = "test"

[scripts]
start = "x run path/to/main.x"
test = "x check path/to/main.x"

[compile]
target = "typescript"
out = "dist/main.ts"

[lint]
undeclared-variables = true
```

`[run].args` are passed to the program first, followed by profile arguments
and then any CLI arguments. Use `--` to mark the end of X CLI options and begin
program arguments. Each TOML array entry remains one argument; spaces are not
split. Environment values from the operating system are overlaid by
`[run].environment`, then by the selected profile. X code can read a value
directly as `System.process.Environment.APP_MODE`; the built-in `System` namespace is
available without an import. `System.process.Environment.has("APP_MODE")` and
`System.process.Environment.all()` are also available. Configured environment values
are scoped to the interpreter and do not modify the parent process.
Run profiles are selected with `--profile NAME`.

`[scripts]` maps script names to shell commands, mirroring the `scripts` table
in package.json. Run one with `x start` (or `x run start`); extra command-line
values are appended to the command after shell quoting, profile arguments are
appended when `--profile` is given, and profile/`.env`/`[run.environment]`
values are exported to the process. The command runs in the project root
(directory of `x.toml`) and its exit status becomes the `x` exit code, so
`x test` propagates a failing status exactly like `pnpm test`. Script names
must be single words that do not collide with the built-in commands
(`run`, `check`, `lint`, `build`, `compile`, `format`, `install`, `repl`).
`--watch` cannot be combined
with scripts because a shell command does not expose the files it depends on.

`[compile]` sets the defaults for the `compile` command. Both keys are
optional strings: `target` selects the output language (currently only
`"typescript"`) and `out` sets the output file path (relative to the current
directory). The `--target` and `--out` command-line flags override these
values; when neither is provided, the target falls back to `"typescript"` and
the output to the source file's name with a `.ts` extension. An unknown
target or an invalid key in `[compile]` is a configuration error reported
before compilation begins.

`[lint]` configures the `x lint` rules. The only rule today is
`undeclared-variables` (default `true`); setting it to `false` makes
`x lint` pass over every file, and an unknown rule name or a non-boolean
value is a configuration error reported before the lint runs, listing the
available rules.

The CLI also loads a project-root `.env` file when running a program. Copy the
safe demo values in [.env.example](./.env.example) to `.env`, then run the
configuration example:

```sh
cp .env.example .env
x run examples/configuration/configured_args.x
```

Read values directly as `System.process.Environment.VARIABLE_NAME`; no import or
`get()` call is needed. `.env` assignments support `KEY=VALUE`, optional
`export`, blank lines, full-line comments, and single- or double-quoted values.
The file is not loaded for `check` or `build`. When the script lives outside
the config root, `x run` also reads a `.env` next to the script, and those
values win over the project-root file; `x repl` loads the same files for the
session. Existing operating-system
variables take precedence over matching `.env` values; TOML run environment
settings and then the selected profile override both. `.env` is ignored by
Git, so keep credentials and machine-specific values there, never in the
tracked example.

An explicit subcommand (`run`, `check`, `build`, or `compile`) always wins.
The `[cli].default-command` setting applies to the shorthand `x file.x` form.
Unknown keys, feature names, types, and profile names fail with an actionable
configuration error.

## Your first program

Write a file, run it:

```x hello.x
function main() {
    print("Hello from X");
}
```

```output
Hello from X
```

```sh
x run hello.x
```

`main` is the entry point and is called automatically. Top-level statements
in the entry file run first, and a program that is only statements can skip
`main` altogether:

```x top-level.x
print("top level works");
```

```output
top level works
```

Two commands cover daily use: `x run file.x` executes a program,
`x check file.x` runs the static checks and stops before anything runs.

## Comments and statements

`//` comments run to the end of the line, `/* ... */` comments span lines.
Statements end at the next line break, at a closing `}`, or at the end of
the file — semicolons are optional. The one place a semicolon is required
is inside a classic `for` header, where it separates the three clauses.

```x comments.x
// one line comment
/* block
   comment */
let integer n = 1;   // optional semicolon
print(n);
```

```output
1
```

## Variables

`let` binds a variable, `const` binds one that cannot be reassigned. Both
take an optional type before the name; leave it out and the type is
inferred from the value. The TypeScript-style colon form
(`let count: integer = 3;`, `const region: string = "eu";`) is accepted too.

```x variables.x
function main() {
    let integer count = 3;
    const string region = "eu";
    let total = count * 2;
    let int small = 1;
    let var anything = "text";
    print(count, region, total, small, anything);
}
```

```output
3 eu 6 1 text
```

- `int` is an alias for `integer`.
- `var` is a type, not a keyword: `let var x = ...` stores any value, and
  [`typeOf`](#typeof) reports what it holds right now.
- Reassigning a `const` fails before the program runs:
  `Cannot reassign constant 'limit'` with a help line suggesting `let`.

## Types and literals

| Type                    | Example                   | Notes                                                                |
| ----------------------- | ------------------------- | -------------------------------------------------------------------- |
| `integer`               | `42`                      | 64-bit signed; `int` is an alias                                     |
| `float`                 | `3.14`                    | double precision                                                     |
| `string`                | `"hi"`                    | immutable, indexed from 0; `'single'` and `` `backtick` `` also work |
| `boolean`               | `true`                    | `true` / `false`                                                     |
| `var`                   | `let var x = 5`           | accepts any value                                                    |
| `any`                   | `let any x = 5`           | opt out of checking                                                  |
| `object<K, V>`          | `object<string, integer>` | dictionary annotation; keys/values checked statically and at runtime |
| `Function` / `function` | `Function f`              | a function value (callbacks)                                         |
| `null` / `undefined`    | `null`                    | two distinct "absent" values, printed as `null` and `undefined`      |

```x literals.x
function main() {
    let whole = 42;
    let fraction = 3.5;
    let text = "hi";
    let ok = true;
    let nothing = null;
    let unset = undefined;
    print(whole, fraction, text, ok, nothing, unset);
}
```

```output
42 3.5 hi true null undefined
```

Object shapes are described with [`record` type aliases](#type-aliases-and-records);
interfaces describe method contracts (see [Interfaces](#interfaces)).
The full rules for annotated values live in
[Runtime types and typed objects](#runtime-types-and-typed-objects).

### Type names are case-sensitive by default

Built-in type spellings are **case-sensitive**. By default you must write the
canonical lowercase primitive names — `string`, `object`, `integer`, `float`,
`boolean`, `char`, `byte`, `float`, `any`, `var` — and lowercasing a class name
is not accepted. (`Object` and `Function` are the two long-standing capitals
that are still accepted as aliases of `object` and `function`.)

Enable the `primitive_aliases` feature to match built-in type names
case-insensitively, so `String`, `Integer`, `OBJECT`, `Boolean`, `Double`,
`Char`, `Any` and friends all resolve to their canonical lowercase type. Set
it in `x.toml`:

```toml
[features]
primitive_aliases = true
```

or pass `--feature primitive_aliases=on` on the command line. The rewrite is
purely a spelling convenience: the checker canonicalises the name before
comparison, and runtime overload/catch matching folds it too.

- Only **built-in** primitive/alias spellings are folded. User-defined
  classes, interfaces, enums, type aliases and generic parameters keep their
  exact casing — a class named `Palette` is still `Palette`, and `palette`
  is still unknown.
- With the feature **off** (the default), `String` is rejected with
  `Unknown type 'String'` and a `did you mean `string`?` suggestion.

```x primitive-aliases.x
function describe(String text) {
    return "text:" + text;
}
function describe(Integer count) {
    return "count:" + count;
}
function main() {
    let Object<String, Integer> sizes = { small: 1, large: 2 };
    print(describe("s"), describe(2));
    print(sizes.small, sizes.large);
}
```

```output
text:s count:2
1 2
```

The example requires `primitive_aliases = true` in `x.toml` (or
`--feature primitive_aliases=on`).

### any vs var The checker
maps both to one `any` type — diagnostics print `any` for either spelling —
and both are accepted in every annotation position: locals, parameters,
fields, return types, arrays (`any[]` / `var[]`), and nullable forms
(`any?` / `var?`).

```x any-vs-var.x
function store(any value) {
    return typeOf(value);
}

function main() {
    let var a = null;   // null leaves the variable open
    let any b;          // no initializer: stays any
    a = 5;
    a = "text";
    b = true;
    b = [1, 2];
    print(typeOf(a), typeOf(b));
    print(store(42), store("s"));
}
```

```output
string Array
number string
```

One sharp edge applies to **both**: a local initialized with a concrete,
non-null value narrows to that type for every later assignment —
`let var x = 5; x = "text";` fails with
`Cannot assign 'string' to 'x' of type 'integer'`. Declare the local
without an initializer, or start it from `null`, to keep it fully dynamic.
Parameters and fields are never narrowed: a `var`/`any` parameter or field
accepts every value you store through it.

They are interchangeable everywhere — `var` reads like "variable of any
type", `any` matches the TypeScript habit. Pick one and use it consistently;
internally there is no other difference.


## The number type and array annotations

`number` is the annotation for any numeric value: an alias of `float` that
accepts integers and floats alike, so `let number x = 5;` and
`let number y = 1.5;` share one type and `typeOf` reports `"number"` for
both. Use it when the integer/float split does not matter; `integer` and
`float` stay available when it does. Diagnostics echo the spelling the
source used — annotating with `number` reports `number`, with `int` reports
`int`, with `float` reports `float` — never an internal canonical name.

Array annotations carry their element type and nest to any depth:

```x number-arrays.x
number[] function row(number[][] matrix, integer index) {
    return matrix[index];
}

function main() {
    let number[] xs = [1, 2, 3.5];         // one dimension
    let number[][] grid = [[1, 2], [3]];    // two dimensions
    let number[][][] cube = [[[1]]];        // three dimensions
    xs.push(4);
    grid[0][1] = 9;
    print(xs, grid, cube, row(grid, 1));
}
```

```output
[1, 2, 3.5, 4] [[1, 9], [3]] [[[1]]] [3]
```

The checker enforces every element against the annotation:
`let number[] xs = ["a"];` fails with
`Cannot assign 'string[]' to 'xs' of type 'number[]'`.

A variable may also be named after its own type — `number number` reads "a
`number` named `number`". Type positions and value positions resolve
independently, so the annotation keeps working after the name is taken:

```x type-named-variable.x
function main() {
    let number number = 5;
    let string string = "Maya";
    let number[] numbers = [number, number + 1];
    print(number, string, numbers);
}
```

```output
5 Maya [5, 6]
```


## typeOf

`typeOf(value)` is a built-in — no import, exactly one argument. It returns
a JavaScript-style name for the runtime value:

```x typeof.x
function main() {
    let arr = [1, 2];
    let obj = {a: 1};
    print(typeOf(1), typeOf(1.5), typeOf("s"), typeOf(true));
    print(typeOf(null), typeOf(undefined));
    print(typeOf(arr), typeOf(obj));
    function inner() { return 1; }
    print(typeOf(inner));
    print(typeOf(print));
}
```

```output
number number string boolean
object object
Array object
function
function
```

- Integers and floats both report `"number"`.
- Arrays report `"Array"`; plain objects report `"object"`.
- `null` reports `"object"` (the familiar JavaScript quirk); `undefined`
  reports `"object"` too — use `== null`, which is true for both.
- Classes and enums passed as values report `"function"` for methods and
  the class itself behaves like a constructor function.

## Truthiness

Every value is either truthy or falsy, and conditions use that directly.
`if`, `else if`, `while`, `do ... while`, every `for` header, and the `? :`
operator all accept any value — not just booleans, even with
`strict_typing` on.

**Falsy values — and only these:**

| Value               |                                   |
| ------------------- | --------------------------------- |
| `0`, `0.0`          | any zero number, integer or float |
| `""`                | the empty string                  |
| `false`             | the boolean itself                |
| `null`, `undefined` | the two absent values             |
| `[]`                | an array with no elements         |
| `{}`                | an object with no keys            |

**Everything else is truthy**: `-1`, `0.5`, `"0"`, `"false"`, non-empty
arrays and objects, functions, enum cases.

```x truthiness.x
function main() {
    print(1 ? "yes" : "no");
    print(0 ? "yes" : "no");
    print("0" ? "yes" : "no", [] ? "yes" : "no", [1] ? "yes" : "no");

    let integer n = 0;
    while (n) {
        n = n + 1;
    }
    print(n);
}
```

```output
yes
no
yes no yes
0
```

`!`, `&&`, and `||` always produce a **boolean** — unlike JavaScript, they
do not return the deciding operand:

```x logical.x
function main() {
    print(!1, !0, !"", !null, ![], ![1]);
    print(1 && 2, 0 && 2, "a" || "b", "" || "b");
    print(0 || "used", true && "kept");
}
```

```output
false true true true true false
true false true true
true true
```

So `x || fallback` is a boolean test, not a defaulting idiom — to default a
value, use the ternary: `value == null ? fallback : value`. The planned
`??` operator (see [Current limitations](#current-limitations)) will do this
in one step.

## Operators

Arithmetic, comparison, logical, assignment, and increment/decrement
operators behave as expected, with three X-specific rules:

```x operators.x
function main() {
    let integer a = 9;
    let integer b = 3;
    print(a + b, a - b, a * b, a / b, a % b);
    print(a > b, a == b, a != b);
    let label = a > b ? "larger" : "smaller";
    print(label);
}
```

```output
12 6 27 3.0 0
true false true
larger
```

1. **Division always produces a float.** `10 / 5` is `10.0`, `7 / 2` is
   `3.5`. There is no `**` operator — multiply for powers.
2. **`%` follows Python**: `-7 % 3` is `2`, `7 % 2` is `1`.
3. **`==` is loose, `===` is strict.** Loose equality coerces across
   strings, numbers, and booleans; strict compares type and value:

```x equality.x
print(5 == "5", 5 === "5", "a" == "a", "a" === "a");
print(1 == true, 1 === true);
print(0 == false, "" == false, null == undefined, null == 0);
print(5 != "6", 5 !== "6");
```

```output
true false true true
true false
true true true false
true true
```

`null == undefined` is true under `==` (use it to test "absent" once);
`null == 0` is false. Enum cases compare only within their own enum.

Statement operators: `++` / `--` work as statements and inside `for`
headers, `delete(entry)` removes a key, index, or field, and `in` tests
membership:

```x more-operators.x
function main() {
    let integer i = 5;
    i++;
    let order = {id: 1, status: "open"};
    delete(order.status);
    print(i);
    print("status" in order);
    print("id" in order);
}
```

```output
6
false
true
```

How `delete` treats each target is documented under
[Deleting keys, indices and fields](#deleting-keys-indices-and-fields).

## Strings, templates, and print

Single- and double-quoted strings remain single-line strings. Backticks create
multiline template literals. Interpolations contain X expressions, including
calls and arithmetic; calls are evaluated from left to right. Double braces
(`{{` and `}}`) produce literal braces. Interpolation is expression-based, so
it does not accept statement blocks.

`print` accepts zero or more comma-separated expressions. Each argument is
stringified and joined with one space; `+` concatenates values within an
argument:

```x
let string name = "Ada";
print("My Name " + "is", name); // My Name is Ada
print(`Hello {name}, the result is {1 + 2}.`);
print(`A multiline template:
line two has {name}.`);
```

```output
My Name is Ada
Hello Ada, the result is 3.
A multiline template:
line two has Ada.
```

Run the complete example with:

```sh
x run examples/templates_and_print.x
```

Methods on strings:

```x string-methods.x
function main() {
    let names = ["ada", "bob"];
    let upper = [];
    for (let n of names) {
        upper.add(n.toUpperCase());
    }
    print(upper);
    print("a,b,c".split(","));
    print("  pad  ".trim());
    print("Hello".length, "Hello"[0], "Hello"[1]);
}
```

```output
[ADA, BOB]
[a, b, c]
pad
5 H e
```

## Arrays

Array literals are comma-separated values in square brackets. `length`
counts elements, `add` and `push` append, and indexing starts at zero.

```x arrays.x
function main() {
    let names = ["invoice", "refund"];
    names.add("charge");
    print(names.length);
    print(names[0]);

    let integer[] counts = [1, 2, 3];
    print(counts[2]);
}
```

```output
3
invoice
3
```

```x push.x
function main() {
    let data = [5, 1, 4];
    data.push(9);
    print(data, data.length);
}
```

```output
[5, 1, 4, 9] 4
```

Typed arrays (`integer[] values = [1, 2, 3]`) validate every element when
the array is initialised, passed to a typed parameter, or written through
`add()` — `integer[] values = [1, 2, "name"]` is rejected before the
program runs. Iterate arrays with [`for ... of`](#loops); `delete(values[1])`
splices an element out and the array shrinks.

Methods on arrays:

- **Query** — `length`, `isEmpty()`, `first()`/`last()` (`null` when
  empty), `indexOf(value)` (strict equality, `-1` when missing), and
  `contains(value)`.
- **Transform** — `map(callback)` and `filter(callback)` build a new
  array, `reduce(callback, initial?)` folds to one value (an empty array
  without an initial value is an error), `slice(start?, end?)` copies a
  range with negatives counting from the end, and `concat(other)`
  appends another array.
- **In place** — `push(value)`/`pop()` append and remove (`pop` on an
  empty array is an error), `clear()` empties, `reverse()` reverses and
  returns the same array, and `sort()` orders naturally (numbers, then
  booleans, then strings) or by a comparator that returns a
  negative/zero/positive number and must return a number.
- **Iterate** — `forEach(callback)` runs for side effects, `find`
  returns the first truthy match or `null`, `some`/`every` test
  existence/universality, and `join(separator?)` stringifies elements
  with `,` by default (`null`/`undefined` become empty strings).

Callbacks receive `(value, index)`; `reduce` receives
`(accumulator, value, index)`; `sort`'s comparator receives
`(left, right)`. A callback that declares fewer parameters is offered
only what it declares, so `(n) => n * 2` works where the index would
otherwise be a surplus argument.

```x array-methods.x
function main() {
    let numbers = [3, 1, 2];
    numbers.push(4);
    print(numbers.sort().join(","));
    print(numbers.map((n) => n * 2).filter((n) => n > 4));
    print(numbers.reduce((total, n) => total + n, 0));
    print(numbers.indexOf(3), numbers.contains(9));
    print(numbers.first(), numbers.last(), numbers.isEmpty());
    print(numbers.slice(1, 3).concat([99]).join("-"));
    numbers.reverse();
    numbers.clear();
    print(numbers.length);
}
```

```output
1,2,3,4
[6, 8]
10
2 false
1 4 false
2-3-99
0
```

## Objects

Object literals use curly braces with identifier, string, or integer/float
keys, shorthand properties, and spread. Values behave like dictionaries: dot
access (including integer keys, `order.200`), bracket access, and `in` all
work.

```x objects.x
function main() {
    let order = {id: 42, status: "open"};
    print(order.id);
    print(order["status"]);

    let copy = {...order, total: 99};
    print(copy.id, copy.total);
}
```

```output
42
open
42 99
```

The `Object` helper namespace works on object literals:

```x object-helpers.x
function main() {
    print(Object.keys({a: 1, b: 2}));
    print(Object.values({a: 1, b: 2}));
    print(Object.entries({a: 1}));
    print(Object.hasOwn({a: 1}, "a"), Object.hasOwn({a: 1}, "z"));
    print(Object.assign({a: 1}, {b: 2}));
}
```

```output
[a, b]
[1, 2]
[[a, 1]]
true false
{a: 1, b: 2}
```

`delete(obj.key)` removes a key and its value; `"key" in obj` and the
helpers above stop reporting it. Deleting or reading a key that is not
there raises the same error. The full rules, including deleting from
arrays and class instances, are under
[Deleting keys, indices and fields](#deleting-keys-indices-and-fields).

`for (let key in obj)` walks the keys — see [Loops](#loops).

## Destructuring

Bind several names at once from an object or array. Aliases rename a
binding, `...rest` collects the remainder:

```x destructuring.x
function main() {
    let {id, status} = {id: 7, status: "open"};
    print(id, status);

    let {id: theId} = {id: 9};
    print(theId);

    let [first, ...rest] = [1, 2, 3];
    print(first, rest);

    let [a = 1] = [];
    print(a);
}
```

```output
7 open
9
1 [2, 3]
1
```

Array bindings take defaults (`let [a = 1] = []` gives `a` the default
when the element is missing). Defaults inside object bindings
(`{status = "open"}`) are not supported yet and fail to parse. Object
literals also support shorthand keys (`{id, status}`) and spread
(`{...order, total: 99}`) on the construction side.

## Optional chaining and ternary expressions

Use `?.member`, `?.(arguments)`, and `?[index]` to stop a chain and return
`undefined` when the value at that point is `null` or `undefined`. Optional
member access also returns `undefined` for a missing dictionary property.
Optional indexing returns `undefined` for an out-of-range sequence index or
a missing dictionary key. For
example, `users?[0]` is X's optional-index syntax; it does not require
JavaScript's `users?.[0]` punctuation. A non-null value of the wrong kind and
an invalid index type still report an error. Normal `users[0]` access remains
strict and continues to report invalid indexes (and reads a missing
dictionary key as `null` — see
[Reading keys, indices and fields](#reading-keys-indices-and-fields)).

```x
let users = ["Alice", "Bob"];
let profile = [{name: "Ada"}];
let missing = null;
let callback = null;

print(users?[0]); // Alice
print(typeOf(users?[5])); // object (the result is undefined)
print(profile?[0]?.name); // Ada
print(typeOf(missing?.profile?.name)); // object (the result is undefined)
print(callback?.()); // undefined; callback is not called

let first = true ? users?[0] : "no user";
```

```output
Alice
object
Ada
object
undefined
```

Optional calls do not evaluate their arguments when the callee is `null`.
Chaining can protect both member access and invocation:
`user?.profile?.getName?.()`. Optional chaining is not a substitute for
guarding an undefined variable name; the identifier itself must first be
declared.
The ternary operator is already supported as `condition ? whenTrue : whenFalse`.
Whitespace-separated `? [` continues to be parsed as a ternary expression
whose true value begins with an array literal; contiguous `?[` is the distinct
optional-index operator.

Run the complete example with `x run examples/optional_chaining.x`.

Nested functions use the same declaration syntax and run only when called.
They can close over local variables:

```x
function main() {
    let integer multiplier = 3;

    integer function multiply(integer value) {
        return value * multiplier;
    }

    print(multiply(7)); // 21
}
```

```output
21
```

Run the example with `x run examples/nested_functions.x`.

### Nullish coalescing: `??`

`a ?? b` (nullish coalescing) yields `a` when `a` is neither `null` nor
`undefined`, otherwise `b` — it only triggers on nullish values, unlike `||`
which also falls through on `0`, `""`, and `false`:

```x
let count = 0;
let nickname = null;

print(count ?? 10);       // 0 (count is not nullish, so ?? keeps it)
print(count || 10);       // 10 (|| treats 0 as falsy)
print(nickname ?? "n/a"); // n/a
```

```output
0
10
n/a
```

Optional chaining composes with it: `user?.profile?.name ?? "anonymous"`.
As in JavaScript, mixing `??` with `&&` or `||` in the same expression
without parentheses is a parse error (`a ?? b || c` must be written
`a ?? (b || c)`).

The conditional operator does not interfere: precedence matches JavaScript,
so `??` binds tighter than `?:` — `a ?? b ? c : d` means `(a ?? b) ? c : d`
and `cond ? x : y ?? z` means `cond ? x : (y ?? z)` — while each ternary
branch is a fresh operand chain (`cond ? a && b : c ?? d` is legal; the
no-mixing rule applies only within a single chain such as the condition).
Parentheses override both, as usual: `a ?? (b ? c : d)`.

### Nullable and union types

A type may be written nullable with `?` or as a union with `|`, in both the
prefix and the `name: type` annotation styles:

```x
let string? maybeName = null;
let string | null altName = null;
let integer | string id = "abc";

function lengthOf(string? text) {
    if (text == null) { return 0; }
    return text.length;
}

string? function firstOrNull(string[] items) {
    if (items.length == 0) { return null; }
    return items[0];
}
```

- `T?` is shorthand for `T | null | undefined`. `null` and `undefined` are
  assignable to a nullable or union type that includes them; assigning
  `null` to a non-nullable `integer` reports
  `Cannot assign 'null' to 'x' of type 'integer'`.
- Union members are matched in declaration order at runtime, and argument
  errors report the whole union — `expected '(string|integer)'` — so a
  `string | integer` parameter accepts either, while a `string?` parameter
  message reads `expected 'string?'`.
- `??`, `?.`, and `if (x == null)` are the idioms for narrowing a nullable
  value before use; the checker does not yet narrow automatically inside
  `if` branches.

## Conditionals

`if` / `else if` / `else` with any condition value — see
[Truthiness](#truthiness) for what counts as true:

```x conditionals.x
function main() {
    let integer balance = 50;
    if (balance > 100) {
        print("approved");
    } else if (balance > 0) {
        print("small balance");
    } else {
        print("blocked");
    }
}
```

```output
small balance
```

The one-liner form is the conditional expression
`condition ? whenTrue : whenFalse`, and it takes the same truthiness rules:

```x ternary.x
let grade = 85;
let result = grade > 50 ? "pass" : "fail";
print(result);
```

```output
pass
```

## Loops

Three loop forms plus the iterating pair. `break` leaves the nearest loop,
`continue` starts the next iteration.

```x loops.x
function main() {
    for (let i = 0; i < 3; i = i + 1) {
        print("tick", i);
    }

    let remaining = 2;
    while (remaining > 0) {
        print("wait", remaining);
        remaining = remaining - 1;
    }

    for (let step of ["start", "stop"]) {
        print(step);
    }
}
```

```output
tick 0
tick 1
tick 2
wait 2
wait 1
start
stop
```

`do ... while` runs the body at least once; `for ... in` walks an object's
keys, an array's elements, or a range's values:

```x iteration.x
function main() {
    let integer n = 0;
    do {
        print("do", n);
        n = n + 1;
    } while (n < 2);

    for (let k in {a: 1, b: 2}) {
        print("in", k);
    }

    for (let v in ["x", "y"]) {
        print("v", v);
    }
}
```

```output
do 0
do 1
in a
in b
v x
v y
```

`range(start, end, step)` is an end-exclusive range you can iterate — it
prints as `range(0, 5)` because it is a lazy sequence, not an array. It is
finite-only: bounds and step must be integers, so `range(1, Math.Infinity)`
is rejected instead of creating an unbounded sequence:

```x range.x
function main() {
    print(range(0, 5));
    for (let i of range(0, 6, 2)) {
        print("r", i);
    }
}
```

```output
range(0, 5)
r 0
r 2
r 4
```

Because `for ... in` over an object walks a snapshot of the keys, deleting
inside the loop is safe.

`for ... of` iterates the *values* of arrays, strings, ranges, and the
collection classes directly — no `.toArray()` call needed — and the checker
infers the element type from what is being iterated, so the annotation in
`for (Student s of students)` really is `Student`:

```x
import System.utils.Collections.LinkedList

function main() {
    let names = new LinkedList();
    names.add("Ada");
    names.add("Grace");

    for (string name of names) {
        print(name);
    }

    for (string key of {a: 1, b: 2}) {
        print(key);   // object keys
    }
}
```

```output
Ada
Grace
a
b
```

`for ... in` works the same way over a range — it yields the values:

```x for-in-range.x
function main() {
    for (let i in range(0, 3)) {
        print("in", i);
    }
}
```

```output
in 0
in 1
in 2
```

`break` leaves the nearest loop early and `continue` skips to the next
iteration:

```x break-continue.x
function main() {
    for (let i = 0; i < 5; i = i + 1) {
        if (i == 2) {
            continue;
        }
        if (i == 4) {
            break;
        }
        print("i", i);
    }

    let integer first = -1;
    for (let n of range(1, 100)) {
        if (n > 10) {
            first = n;
            break;
        }
    }
    print(first);
}
```

```output
i 0
i 1
i 3
11
```

## Switch statements

`switch` runs case bodies starting from the first `case` whose value equals
the scrutinee, then continues through every following body to the closing
brace. Each body is a block — `case` and `default` require `{ ... }`:

```x
function main() {
    let integer code = 2;
    switch (code) {
        case 1: {
            print("one");
        }
        case 2: {
            print("two");
        }
        default: {
            print("other");
        }
    }
    print("after");
}
// two
// other
// after
```

```output
two
other
after
```

The rules, each covered by the test suite:

- Scanning is **positional**: execution starts at the first matching `case`,
  or at `default` when `default` appears first. A `default` placed before the
  matching case therefore wins, and a later matching case still runs its body
  after the default's body.
- From the start point, execution **falls through to the end** of the switch —
  every following body runs, including `default`. Order cases so the likely
  match comes last, or accept the fallthrough.
- There is no switch-level `break`. `break` only ever leaves a **loop**, so
  `break` directly inside a switch fails at runtime with
  `'break' used outside of a loop`. Inside a loop, `break` in a switch case
  exits the enclosing loop — that is the only early exit.
- Case values are ordinary expressions, compared with exact type matching
  (`1.0` does not match `1`). With no match and no `default`, nothing runs.

Bodies nest arbitrarily deep. This six-level example and its fallthrough
output are pinned by the test suite:

```x
function main() {
    let integer a = 1;
    let integer b = 6;
    switch (a) {
        case 1: {
            print("level 1");
            switch (b) {
                case 6: {
                    print("level 2");
                    switch (b) {
                        case 6: {
                            print("level 3");
                        }
                        default: { print("inner other"); }
                    }
                }
                default: { print("mid other"); }
            }
        }
        default: { print("outer other"); }
    }
}
// level 1
// level 2
// level 3
// inner other
// mid other
// outer other
```

```output
level 1
level 2
level 3
inner other
mid other
outer other
```

To stop early, wrap the switch in a loop and break the loop:

```x
function main() {
    let integer result = 0;
    for (let i = 0; i < 5; i = i + 1) {
        switch (i) {
            case 3: { result = 100; break; }
            default: { result = i; }
        }
    }
    print(result); // 100
}
```

```output
100
```

## Pattern matching

`match` selects an arm by value. `_` is the wildcard, `if` guards add a
condition, `|` lists alternatives, and array/object patterns destructure:

```x match.x
function main() {
    let kind = 2;
    let text = match kind {
        1 => "one",
        2 => "two",
        _ => "other"
    };
    print(text);
}
```

```output
two
```

```x match-patterns.x
function main() {
    let m = match 2 {
        1 => "one",
        n if n > 1 => "big",
        _ => "other"
    };
    print(m);

    let r = match "b" {
        "a" | "b" => "short",
        _ => "long"
    };
    print(r);

    let point = {x: 1, y: 2};
    let p = match point {
        {x, y} => x + y,
        _ => 0
    };
    print(p);

    let q = match [7, 8] {
        [a, b] => a * b,
        _ => 0
    };
    print(q);
}
```

```output
big
short
3
56
```

Match arms are expressions (the whole `match` can sit on the right of `=`),
guards run after the pattern binds, and more patterns — literals, enum
cases, rest bindings — are covered in the
[language feature list](#language-features-implemented).

## Functions

Declared with `function`. The return type goes **before** the name when you
write one; leave it off and it is inferred from the returns the checker can
see. Functions are visible across the file regardless of order.

```x functions.x
function tax(integer amount) {
    return amount / 10;
}

float function rate(integer amount) {
    return amount / 100;
}

function main() {
    print(tax(100), tax(250));
    print(rate(500));
    let f = tax;
    print(f(50));
}
```

```output
10.0 25.0
5.0
5.0
```

Declaring the return type makes the checker enforce it — a body returning
`amount / 10` from an `integer function` fails with
`Return type 'float' is not compatible with 'integer'` because division
produces floats.

Functions are first-class values (`let f = tax;`), arrows exist for
callbacks (`(n) => n + 1`), and named functions may nest, capturing the
surrounding locals:

```x nested-functions.x
function outer(integer base) {
    function inner(integer n) {
        return base + n;
    }
    return inner(10);
}

function main() {
    print(outer(5));
}
```

```output
15
```

**Overloads** are several declarations with the same name; calls resolve by
argument count and types. A callback parameter is annotated `Function` (or
`function`) and accepts any function value:

```x overloads.x
function twice(integer n) { return n * 2; }
function twice(string s) { return s + s; }

function apply(Function f, integer n) {
    return f(n);
}

function main() {
    print(twice(21), twice("ab"));
    print(apply((n) => n + 1, 41));
}
```

```output
42 abab
42
```

X has no anonymous `function` expressions — use arrows for inline
callbacks. Defaults, rest parameters, and spread at the call site are in
[Function arguments](#function-arguments).

## Function arguments

### Rest parameters

The X parameter convention places types before names, so rest parameters are
written as `Type ...name`. A rest parameter must be the final parameter and is
available inside the function as an array:

```x rest-parameters.x
integer function sum(integer ...values) {
    let integer total = 0;
    for (integer value in values) {
        total += value;
    }
    return total;
}

function main() {
    print(sum(1, 2, 3), sum(10, 20));
}
```

```output
6 30
```

### Optional parameters

Parameters can also be optional by using a default value or a nullable type.
Default expressions are evaluated when the argument is omitted, in the
function's parameter scope, so they can refer to earlier parameters:

```x optional-parameters.x
type User = record { string id; };

User function getUsers(string id = "10001") {
    return {id: id};
}

User? function findUser(string? id) {
    if (id == null) {
        return null;
    }
    return {id: id};
}

function main() {
    print(getUsers().id);
    print(getUsers("20002").id);
    print(findUser() == null);
    print(findUser("30003").id);
}
```

```output
10001
20002
true
30003
```

Required parameters must come before optional parameters. A nullable parameter
without a default may be omitted and receives `null`; a parameter with a
default uses that value when omitted.

### General error handling

For unknown failures, a broad catch can inspect the concrete exception name:

```x general-error.x
function performOperation() {
    throw new RuntimeException("disk full");
}

try {
    performOperation();
}
catch (Throwable error) {
    print(error.name + ": " + error.message);
}
```

```output
RuntimeException: disk full
```

Uncaught division by zero is reported as
`Cannot divide by zero: Division by zero for '/'`.

### Spread values

Spread expands iterable values in array literals and function calls. Object
spread copies fields from an object value; later fields override earlier ones:

```x spread.x
integer function sum(integer ...values) {
    let integer total = 0;
    for (integer value in values) {
        total += value;
    }
    return total;
}

let integer[] first = [1, 2];
let integer[] all = [0, ...first, 3];
print(sum(...all));

let object defaults = {name: "Ada", role: "Engineer"};
let object profile = {...defaults, role: "Architect"};
```

```output
6
```

Typed arrays validate their elements when initialized or passed to a typed
parameter. Their element type is also enforced by indexed writes and `add()`;
for example, `integer[] values = [1, 2, "name"]` reports the invalid string.

## Classes

A class groups state and behaviour. Fields are declared at the top of the
class, the constructor carries the class name, and `this` is the instance.
Class methods declare their return type (`void` when they return nothing):

```x classes.x
class Invoice {
    integer amount;
    string status;

    public Invoice(integer amount) {
        this.amount = amount;
        this.status = "open";
    }

    public string describe() {
        return "invoice " + this.amount + " is " + this.status;
    }
}

function main() {
    let invoice = new Invoice(250);
    print(invoice.describe());
}
```

```output
invoice 250 is open
```

Constructors overload like functions:

```x constructors.x
class Pair {
    integer a;
    integer b;

    public Pair(integer a) {
        this.a = a;
        this.b = 0;
    }

    public Pair(integer a, integer b) {
        this.a = a;
        this.b = b;
    }
}

function main() {
    let p1 = new Pair(7);
    let p2 = new Pair(7, 8);
    print(p1.a, p1.b, p2.a, p2.b);
}
```

```output
7 0 7 8
```

Classes are declared at the top level of a file or inside a
[namespace](#namespaces) — not inside function bodies. Static members,
access control, and the rest live in the sections below.

## Inheritance

`extends` derives a class, `super(...)` calls the parent constructor, and
`virtual` / `override` control method dispatch. A call through a
base-typed variable runs the most derived implementation:

```x inheritance.x
class Account {
    integer balance;

    public Account(integer balance) {
        this.balance = balance;
    }

    public virtual integer fee() {
        return 1;
    }
}

class BusinessAccount extends Account {
    public BusinessAccount(integer balance) {
        super(balance);
    }

    public override integer fee() {
        return super.fee() + 4;
    }
}

function main() {
    let Account account = new BusinessAccount(100);
    print(account.fee());
    print(account.balance);
}
```

```output
5
100
```

Overriding a `final` method fails with
`Cannot override final method 'Base.id'`, and extending a `final class`
fails with `Cannot extend final class 'Ledger'`.

## Interfaces

An interface is a pure contract: `implements` requires every member, and a
missing one is reported by `x check` before the program runs.

```x interfaces.x
interface Gateway {
    integer process(integer amount);
    string name();
}

class StripeGateway implements Gateway {
    public integer process(integer amount) {
        return amount + 10;
    }

    public string name() {
        return "stripe";
    }
}

function main() {
    let Gateway gateway = new StripeGateway();
    print(gateway.process(5));
    print(gateway.name());
}
```

```output
15
stripe
```

A class may implement several interfaces (`implements A, B`). Conformance
is structural: the checker and the interpreter both require a compatible
method for every signature and the declared types of any fields the
interface names — details are under
[Runtime types and typed objects](#runtime-types-and-typed-objects).

## Abstract classes

An `abstract class` cannot be constructed directly. It holds shared state
and concrete methods beside `abstract` methods every subclass must
implement:

```x abstract.x
abstract class Payment {
    public abstract integer makePayment(integer amount);

    public integer fee() {
        return 2;
    }
}

class CardPayment extends Payment {
    public integer makePayment(integer amount) {
        return amount - this.fee();
    }
}

function main() {
    let Payment payment = new CardPayment();
    print(payment.makePayment(100));
}
```

```output
98
```

Two mistakes fail early:

- `Cannot construct abstract class 'Payment'` — calling `new` on the
  abstract type;
- `Class 'Broken' does not implement abstract method 'makePayment'` — a
  subclass that forgets an abstract member.

## Access control

Members default to `public`. `private` is visible only inside the declaring
class; `protected` also reaches derived classes. Both the type checker and
the interpreter enforce this:

```x access.x
class Wallet {
    private integer balance = 10;
    protected integer limit = 100;

    public integer get() {
        return this.balance;
    }
}

class BankWallet extends Wallet {
    private integer spent = 5;

    public integer room() {
        return this.limit - this.spent;
    }
}

function main() {
    let wallet = new Wallet();
    print(wallet.get());
    print(new BankWallet().room());
}
```

```output
10
95
```

Reading a private member from outside fails with
`Cannot access private field 'Wallet.balance'` (or `... private method ...`
for methods). `internal` exists in the grammar but is rejected until the
prototype has isolated module boundaries. The deliberate failure programs
in [`examples/errors/`](../examples/errors/) demonstrate each rule — see
[Access control, final classes, and error reporting](#access-control-final-classes-and-error-reporting).

## Static and final

`static` members belong to the class and are reached through the class
name. `final` locks a class against inheritance or a method against
re-overriding:

```x static.x
class Registry {
    static integer count = 0;

    public static integer bump() {
        Registry.count = Registry.count + 1;
        return Registry.count;
    }
}

function main() {
    Registry.bump();
    print(Registry.bump());
    print(Registry.count);
}
```

```output
2
2
```

- Extending a `final class` fails with `Cannot extend final class 'Ledger'`.
- Overriding a `final` method fails with
  `Cannot override final method 'Base.id'`.

## Enums

Enums are lists of cases, valid at module and namespace scope as well as
inside functions and blocks. Printing a case prints its name; cases compare
only with cases of the same enum:

```x enums.x
enum Status { PENDING, FAILED, SETTLED }

function main() {
    let s = Status.SETTLED;
    print(s);
    switch (s) {
        case Status.PENDING: {
            print("waiting");
        }
        case Status.FAILED: {
            print("problem");
        }
        case Status.SETTLED: {
            print("paid");
        }
    }
}
```

```output
SETTLED
paid
```

Enum cases compare only with cases of the same enum:

```x enums-compare.x
enum Color { RED, GREEN }

function main() {
    print(Color.RED, Color.GREEN);
    print(Color.RED == Color.RED, Color.RED == Color.GREEN);
}
```

```output
RED GREEN
true false
```

## Decorators

Decorators attach behaviour to a function, class, constructor, or method.
Write `@` and a decorator expression directly above the declaration; the
`decorators` feature (enabled by default) turns them on. Four syntactic forms
are accepted, from a plain lower-case name to a parametrised call on a nested
member path:

```x
function mydecorator(var target) {
    return target;
}

function Mydecorator(var target) {
    return target;
}

function MyDecorator() {
    return (target) => target;
}

@mydecorator                    // 1. lower-case, no parentheses
function greet() {
    return "hi";
}

@Mydecorator                    // 2. capitalised, no parentheses
function save() {
    return "saved";
}

@MyDecorator()                  // 3. with parentheses
function sync() {
    return 1;
}

function main() {
    print(greet());
    print(save());
    print(sync());
}
```

```output
hi
saved
1
```

```x
function load_test_cases() {
    return ["a", "b"];
}

class MyDecorator {
    static var foo = {bar: {parametrizedDecorator: (name, cases) => (target) => target}};
}

@MyDecorator.foo.bar.parametrizedDecorator("case", load_test_cases())  // 4. dotted path + arguments
function demo() {
    return 0;
}

function main() {
    print(demo());
}
```

```output
0
```

The grammar behind those shapes:

- `@name` — a bare identifier. Capitalisation is purely a naming choice; X is
  case-sensitive, so the spelling must match a declaration in scope.
- `@a.b.c.name` — a dotted member chain. Each segment is an identifier.
- `@decorator(...)` — at most one argument list. Arguments are ordinary
  expressions (literals, arrays, dictionaries, and calls such as
  `load_test_cases()`) evaluated **once when the declaration runs** — that is,
  at program load, before `main` starts. `@dec()()` (two argument lists) is a
  parse error.

### What a custom decorator must do

A decorator is an ordinary function that receives the decorated declaration
and **must return the replacement**. Returning anything that is not a
function (or a class, for class decorators) fails when the declaration loads:

```x
function identity(var target) {
    return target;
}

@identity
function twice(integer n) {
    return n * 2;
}

function main() {
    print(twice(21)); // 42
}
```

```output
42
```

For a function, method, or constructor the return value must be a function
(`Decorator for 'f' must return a function`); for a class it must be a class
(`Decorator for class 'Thing' must return a class`). A decorator without a
`return` produces the same error because it returns `null`.

### Wrapping the original

To change what the decorated function does, return an arrow function that
closes over the value you received (X has no anonymous `function`
expressions, so arrows are the tool for wrappers):

```x
function logged(var target) {
    return (a, b) => {
        print("calling add(" + a + ", " + b + ")");
        return target(a, b);
    };
}

@logged
function add(integer a, integer b) {
    return a + b;
}

function main() {
    print(add(2, 3)); // calling add(2, 3) then 5
}
```

```output
calling add(2, 3)
5
```

### Parametrised decorators (factories)

`@dec(args...)` evaluates `dec(args...)` first and uses whatever it returns
as the decorator. A function that returns the real decorator is therefore a
factory — and because arguments are evaluated at load time, the factory runs
once, before `main`:

```x
function load_test_cases() {
    return ["login", "checkout"];
}

function suite(string name, string[] cases) {
    return (target) => {
        print("running " + name + " (" + cases.length + " cases)");
        return target;
    };
}

@suite("smoke", load_test_cases())
function example() {
    return "ok";
}

function main() {
    print(example()); // running smoke (2 cases), then ok
}
```

```output
running smoke (2 cases)
ok
```

### Dotted paths

The chain can resolve through static class fields, static class methods, and
namespace members. Class fields need an explicit type — use `var` for
dictionaries — and class methods need an explicit return type. This is the
full parametrised form:

```x
function load_test_cases() {
    return ["a", "b"];
}

class MyDecorator {
    static var foo = {bar: {parametrizedDecorator: (name, cases) => (target) => {
        print("suite " + name + " with " + cases.length + " cases");
        return target;
    }}};
}

@MyDecorator.foo.bar.parametrizedDecorator("case", load_test_cases())
function demo() {
    return 0;
}

function main() {
    print(demo()); // suite case with 2 cases, then 0
}
```

```output
suite case with 2 cases
0
```

Namespaces work the same way:

```x
namespace Suite {
    function parametrized(string name) {
        return (target) => {
            print("checking " + name);
            return target;
        };
    }
}

@Suite.parametrized("case")
function demo() {
    return 0;
}

function main() {
    print(demo()); // checking case, then 0
}
```

```output
checking case
0
```

### Placement

Decorators may appear above a top-level `function` (including `async`
functions), above a `class`, and above methods and constructors inside a
class — the decorator line comes before `public`, `static`, and the other
modifiers:

```x
function deco(var target) {
    return target;
}

class Widget {
    @deco
    public Widget() {}

    @deco
    public integer count() {
        return 1;
    }

    @deco
    static integer total() {
        return 2;
    }
}

function main() {
    print(new Widget().count()); // 1
    print(Widget.total());       // 2
}
```

```output
1
2
```

Enums, type aliases, and variables do not accept decorators and raise a
parse error such as `Enum decorators are not implemented yet` or
`Variable decorators are not implemented yet`.

### Stacking

Several decorators may stack; they are applied bottom-up, so the one closest
to the declaration runs first:

```x
function audit(var target) {
    print("audit applies");
    return target;
}

function memoize(var target) {
    print("memoize applies");
    return target;
}

@audit
@memoize
function compute() {
    return 42;
}

function main() {
    print(compute());
    // memoize applies
    // audit applies
    // 42
}
```

```output
memoize applies
audit applies
42
```

### The built-in `@trace`

With the `decorators` feature enabled, `trace` is predefined: it flags a
function so every call logs `Calling <name>`, and flags a class so every
construction logs `Constructing <name>`:

```x
@trace
function greet() {
    return "hello";
}

@trace
class Greeter {
    public Greeter() {}
}

function main() {
    print(greet()); // Calling greet, hello
    let g = new Greeter(); // Constructing Greeter
    print("built");
}
```

```output
Calling greet
hello
Constructing Greeter
built
```

Common mistakes and the exact failures they produce:

- Decorator name not in scope — `Name 'nope' is not defined`.
- Using a plain function where a factory is needed (`@Logged()` with
  `function Logged(var target)`) — `No overload of 'Logged' accepts 0
  argument(s)`.
- Forgetting to return the target — `Decorator for 'f' must return a
  function` or `Decorator for class 'Thing' must return a class`.
- Decorating an enum or a variable — a parse error, see Placement above.

A larger, fully commented example combining factories with arguments,
stateful `memoize` caching, validation guards, multi-argument wrappers,
load-time side effects, stacking order, composing one decorator out of
another (`@retry` over `@flaky`), method decorators, and class decorators
lives in
[`examples/decorators/complex.x`](./examples/decorators/complex.x):

```sh
x run examples/decorators/complex.x
```

## Error and exception handling

All built-in thrown errors derive from `Throwable`:

```text
Throwable
├── Error
│   └── DatabaseError
└── Exception
    ├── RuntimeException
    │   ├── ArithmeticException
    │   ├── TypeException
    │   ├── IllegalArgumentException
    │   └── IndexOutOfBoundsException
    ├── IOException
    │   ├── FileSystemException
    │   └── HttpException
    └── DatabaseException
```

Catch a specific type first, then a parent type. `catch (Throwable error)` is
the broad fallback; `catch (Exception error)` catches checked and runtime
exceptions, while `Error` is a separate branch. Catch variables provide
`name`, `message`, `cause`, and `stack` properties. `stack` currently reports
the source location where the error was raised.

Every node of the hierarchy is also importable as a `System.Throwable` path,
and a catch clause may spell the full path inline — no cast or wrapper:

```x
import System.Throwable.Exception.IOException.HttpException

any function main() {
    try {
        throw HttpException("boom");
    } catch (System.Throwable.Exception.IOException.HttpException error) {
        print(error.message);   // boom
    }
}
```

```output
boom
```

Short and long catch types are interchangeable: a leaf path matches exactly,
a parent path (`System.Throwable.Exception.IOException`) matches its
subclasses, and `System.Throwable` matches every exception. Prefixes bind too —
`import System.Throwable.Exception.IOException` still gives you the ordinary
`IOException` constructor — while an alias (`import System.Throwable.Exception
as Errors`) exposes the subtree for `Errors.IOException.HttpException(...)`.

Errors can preserve a cause:

```x
try {
    throw new DatabaseException(
        "query failed",
        new IOException("connection unavailable")
    );
}
catch (DatabaseException error) {
    print(error.message);
    print(error.cause.message);
}
catch (Exception error) {
    print("Other exception: " + error.name);
}
```

```output
query failed
connection unavailable
```

Applications can define their own exception classes by extending `Exception`
or `Error`. Constructor arguments and ordinary public fields provide
application-specific details:

```x
class CustomException extends Exception {
    public integer statusCode;

    public CustomException(string message, integer statusCode) {
        super(message);
        this.statusCode = statusCode;
    }
}

class BadRequestException extends CustomException {
    public BadRequestException(string message) {
        super(message, 400);
    }
}

try {
    throw new BadRequestException("invalid user id");
}
catch (CustomException error) {
    print(error.name + ": " + error.message);
    print(error.statusCode);
}
```

```output
BadRequestException: invalid user id
400
```

Custom exception instances are catchable by their own class, any custom parent,
`Exception` or `Error`, and `Throwable`. A custom constructor should call
`super(message)` so the base exception's `name`, `message`, `cause`, and
`stack` properties are initialized.

Arithmetic failures use `ArithmeticException`; file-system operation failures
use `FileSystemException`, which can also be caught as `IOException`,
`Exception`, or `Throwable`. HTTP failures from `fetch` use `HttpException`,
which likewise extends `IOException`. See the runnable
[exception hierarchy example](./examples/exceptions/exception_hierarchy.x).

### Try with resources

`try (let name = resource) { ... }` binds a resource and calls its `close()`
method automatically when the block exits — on normal completion, on `return`,
and on throw (before any `catch`/`finally` runs). The resource type is
optional; the bound value just needs a `close()` method. Multiple bindings are
closed last-in-first-out.

```x
class Connection {
    private string id;

    public Connection(string id) {
        this.id = id;
        print("open   " + this.id);
    }

    public string getId() { return this.id; }

    public void close() {
        print("close  " + this.id);
    }
}

try (let Connection db = new Connection("db")) {
    print("using " + db.getId());
}
// prints: open db / using db / close db
```

See the runnable [try-with-resources example](./examples/exceptions/try_with_resources.x)
for the throw-before-catch and multi-resource LIFO cases, and the
[Aadhaar CSV generator](./examples/aadhar/main.x) for a file resource
opened in the try parens, written to across an infinite loop, with the
optional `catch` running after `close()`.

## Type aliases and records

`type Name = ...` introduces an alias. Record aliases describe an object
shape field by field; simple aliases name an existing type:

```x records.x
type Point = record { int x; int y; };
type Count = integer;

function main() {
    let Point p = {x: 3, y: 4};
    let Count c = 5;
    print(p.x, p.y);
    print(c);
}
```

```output
3 4
5
```

Annotations come **before** the variable name (`let Point p = ...`). The
checker knows the alias and reports `Unknown type 'profile'` for a type it
does not have — an object literal is not automatically a type name.

A type alias is exportable and importable like any other declaration, so a
project can keep its types in one file and use them elsewhere (see
[`examples/settings_types/`](./examples/settings_types/)). A union of string
literals pins a type to a fixed set of values, and the generic object form
`object<K, V>` names the key and value types:

<!-- verify: skip -->
```x
// settings_types.x
export type SettingsKey = "theme" | "backup_interval_min" | "last_backup_at";

export const object<SettingsKey, string> DEFAULT_SETTINGS = {
    theme: "system",
    backup_interval_min: "0",
    last_backup_at: "0"
};
```

A string that is not one of the literal members is rejected, and so is a plain
`string` value: the compiler only accepts a value it can see is a member.

<!-- verify: skip -->
```x
// main.x
import settings_types.{SettingsKey, DEFAULT_SETTINGS}

function main() {
    let SettingsKey key = "theme";
    print(DEFAULT_SETTINGS[key]); // system
}
```

Annotations normally come **before** the name, but the TypeScript-style colon
form is also accepted for variables and fields: `let SettingsKey key = "theme";`
may be written `let key: SettingsKey = "theme";`.

## Project module imports

Each named import first resolves to a source file beside the importing file;
if it is not found there, it resolves under the current project directory.
Dotted path parts map to folders. For example, `import greeting.sayHello`
loads `greeting.x` and selects its exported `sayHello` declaration.

```text
project/
├── main.x
└── tools/
    └── Greeting.x
```

<!-- verify: skip -->
```x
// tools/Greeting.x
export class Greeting {
    public string message() {
        return "Hello from another module";
    }
}
```

<!-- verify: skip -->
```x
// main.x
import tools.Greeting as Welcome

function main() {
    let Welcome greeting = Welcome();
    print(greeting.message());
}
```

The `export` keyword marks a declaration as public. It may prefix the
declaration — `export type`, `export const`, `export let`, `export function`,
`export class`, `export enum` — or be written as a bulk list,
`export { name, other as alias };`, which also exports variables. A file cannot
re-export a name it only imported; declare it in the file where it is used.
A member import (`import tools.Greeting`) binds only the named declaration,
and every file executes in its own environment: an imported module's other
declarations stay private even at runtime, two files may declare the same
top-level name without a `'X' is already declared` collision, and an imported
function still resolves its own file's helpers.

Grouped imports are also supported:

<!-- verify: skip -->
```x
import tools.{Greeting, Printer as ConsolePrinter}
```

Use `*` to import all exports from a file. Add an alias to access them through
a namespace-like value:

<!-- verify: skip -->
```x
import greeting.* as Greet

Greet.sayGreet()
```

An imported function can be invoked straight from the import, which keeps
one-off helper calls to a single line (see `examples/import_function`):

<!-- verify: skip -->
```x
// import_function/B.x
export string function greet(string name, string greeting = "Hello") {
    print(greeting + ", " + name + "!");
    return greeting + ", " + name + "!";
}
```

<!-- verify: skip -->
```x
// import_function/A.x
import B.greet("Ada");   // imports greet and calls it -> "Hello, Ada!"
greet("Ada");             // the import stays bound, so greet is reusable
```

The import behaves exactly like `import B.greet`; the call runs where the
import is written, so statement order is kept, and it counts as a top-level
statement (no extra automatic `main()` on top of it). Aliases work too:
`import B.greet as hello("Ada")`. The result of the call is discarded — write
`greet("Ada")` if you need the value. A wrong argument count, a target that is
not callable, and the grouped/wildcard forms (`import B.{greet}(...)`,
`import B.*(...)`) are all rejected with a normal diagnostic.

An imported module runs its top-level statements once. If the module calls its
exported `main()` itself, the importing file only needs the import:

```text
project/
└── control_flow/
    ├── main.x
    └── main_file.x
```

```x
// control_flow/main.x
export function main() {
    print("Called by the module");
}
main()
```

```output
Called by the module
```

<!-- verify: skip -->
```x
// control_flow/main_file.x
import main
```

Alternatively, when `main.x` only exports the function and does not call it,
the entry file can import and invoke it:

<!-- verify: skip -->
```x
import main
main()
```

Run the first example with `x run examples/control_flow/main_file.x`. The
import resolves to the sibling `main.x`, executes its top-level call, and
does not implicitly call `main` a second time. Use the second form to control
when the exported function is called.

X warns at each top-level `main()` call in an importer when the imported module
already calls `main()` during import; the warnings do not suppress execution.
It also flags `main//()`. Since `//` starts a line comment, that expression is
parsed as a bare `main` reference followed by a comment and does not invoke the
function. Write `main()` to call it or `// main()` to comment out the call.

The import loader currently combines project declarations into a shared runtime
namespace. Aliased wildcard imports provide a namespace-like object containing
the file's exports; they do not create an isolated module runtime.

## Namespaces

A namespace groups declarations under a dotted name with no file boundary:

```x namespace.x
namespace Billing {
    function tax(integer amount) {
        return amount / 10;
    }
}

function main() {
    print(Billing.tax(100));
}
```

```output
10.0
```

Namespaces nest, and everything inside stays reachable through the full
dotted path. Classes may live inside namespaces — decorated and
instantiated through that path too (see
[`examples/namespaces/`](../examples/namespaces/)).

## Program arguments and input

Everything after the script name lands in the `args` array — no import
needed:

```x args.x
function main() {
    print(args.length);
    print(args);
}
```

```sh
x run args.x extra1 extra2
```

```output
2
[extra1, extra2]
```

`input(prompt)` prints the prompt and reads one line from standard input.
Empty input comes back as an empty string, not an error:

```x greeting.x
function main() {
    let name = input("What is your name? ");
    print("Hello, " + name);
}
```

```sh
printf 'Ada\n' | x run greeting.x
```

```output
What is your name? Hello, Ada
```

`x.toml` can supply default arguments and environment variables per profile
(`x run --profile name file.x`) — see
[Project configuration](#project-configuration).

## Environment variables

The interpreter merges environment values in this order: operating system
variables first, then a project-root `.env`, then a `.env` next to the
script, then `[run.environment]` from `x.toml`. X code reads a value as a
member path:

```text
# .env
PAYMENT_API_KEY=sk_test_example
GATEWAY_MODE=sandbox
```

```x env.x
function main() {
    let key = System.process.Environment.has("PAYMENT_API_KEY")
        ? System.process.Environment.PAYMENT_API_KEY
        : "no key";
    print(key);
}
```

```output
sk_test_example
```

- `System.process.Environment.has("NAME")` tests for a variable,
  `.all()` returns everything.
- Reading a variable that does not exist raises
  `Name 'NAME' is not defined` — guard optional values with `has()`, as
  above, or use the ternary (there is no `??` yet).
- `x.toml` `[run.environment]` and profiles layer on top: see
  [Project configuration](#project-configuration).

## Asynchronous functions and threads

### Async/await

Import the asynchronous helpers and mark async functions with `async`, which
comes *after* the return type — exactly like a TypeScript method signature:

```x
import System.concurrent.Async

async string function loadName(string name, integer delayMilliseconds) {
    await Async.delay(delayMilliseconds);
    return name;
}

async any function main() {
    let string ada = await loadName("Ada", 30);
    let string grace = await loadName("Grace", 10);

    print(ada);
    print(grace);
}
```

```output
Ada
Grace
```

**Promise values.** Every `async` function returns a `Promise<T>` value. A
promise displays as `<Pending>` until `await` consumes it; the same binding
then displays as `<Awaited>`. `typeOf` reports `"Promise"`.

```x
async integer function compute(integer n) { return n * 2; }

async any function main() {
    let p = compute(21);
    print(typeOf(p));   // Promise
    print(p);           // <Pending>
    print(await p);     // 42
    print(p);           // <Awaited>
}
```

The annotation may say `Promise<T>` explicitly or just `T` — the two are the
same:

```x
async function loadName(string name) { return "Ada"; }   // call type Promise<string>

Promise<string> function wrap(string name) {             // non-async: returns a promise
    return loadName(name);                               // value, as in TypeScript
}

Promise<{ obj: { string name ; integer age } }> async function loadUser() {
    return { obj: { name: "Ada", age: 36 } };  // mixed record syntax works
}

async function plainName() { return "Grace"; }  // call type is Promise<string>
```

- With `async`, the body is checked against the unwrapped `T` (so
  `Promise<integer> async function outer() { return inner(); }` is fine —
  the returned promise is implicitly awaited). Without `async`, a `Promise<T>`
  function is a normal function that *returns* a promise value (the result of
  calling an async function), exactly as in TypeScript; returning a plain
  value is a type error.
- `await` unwraps a `Promise` and marks it awaited; awaiting a plain
  (non-promise) value yields the value itself, as in JavaScript.
- Returning a promise from an `async` function body is awaited implicitly,
  so promise results flatten one level (JavaScript semantics).
- `typeOf(promiseCall)` is `"Promise"`.
- There is deliberately **no `Promise` constructor and no `.then`/`.catch`**:
  `new Promise(...)`, `p.then(...)`, and `p.catch(...)` are rejected (the
  checker even parses `.catch` — keywords are legal member names — and fails
  at the call with a "did you forget `await`?" style error). Use `async`
  functions and `await`.
- Calling an async function and discarding the result as a plain statement
  raises a runtime error suggesting `await` (or assigning the promise),
  because the work would otherwise be silently dropped.

`Async.all` accepts one array and returns a pending `Promise` that resolves
to the results in input order. `Async.race` resolves to the first result,
`Async.any` to the first fulfilled result (identical in this eager VM), and
`Async.allSettled` to `{status, value}` objects. Since async bodies run
eagerly, these settle already-started work; they do not add parallelism.
`await` is valid only inside an `async` function. The built-in
`sleep(milliseconds)` waits for the specified non-negative number of
milliseconds (inf/NaN durations are rejected). Its API is:

| Method | Signature | Behavior |
| --- | --- | --- |
| `delay` | `delay(milliseconds, result?)` | Sleeps, then returns a pending `Promise` for the optional result, or `null`. |
| `all` | `all(operations)` | Returns a pending `Promise` resolving to every result in input order. |
| `race` | `race(operations)` | Returns a pending `Promise` resolving to the first result. |
| `allSettled` | `allSettled(operations)` | Returns a pending `Promise` of `{status, value}` objects. |
| `any` | `any(operations)` | Returns a pending `Promise` resolving to the first fulfilled result. |
| `sleep` | `sleep(milliseconds)` | Waits for the specified non-negative finite integer/float duration. |

An `async main` runs eagerly; its result is a `Promise`. `await` unwraps a
promise value and passes plain values through, but it does **not** suspend the
current function: the async body has already run before `await` returns. This
is eager promise compatibility, not a full event-loop/microtask scheduler.
`Async.delay` sleeps the current thread. The *type-level* model is TypeScript's `Promise<T>`, but
there is no microtask queue and CPU-heavy X code is not made faster by
`async`.

### Worker threads

The Rust VM is single-threaded: `Thread.start` runs the function immediately
and stores its result or failure for `join`; `async` functions likewise run
eagerly and `await` unwraps their `Promise` value. This preserves the
program-visible worker
API without OS-level parallelism. Use `System.concurrent.Thread` to start an
X function on a worker handle:

```x
import System.concurrent.Thread

integer function add(integer left, integer right) {
    return left + right;
}

function main() {
    let ThreadHandle worker = Thread.start(add, [20, 22]);
    print(worker.join());
}
```

```output
42
```

- `Thread.start(function, arguments?)` runs the function immediately. The
  optional second argument is an array; when omitted, the function receives no
  arguments.
- `worker.join()` returns the stored function result.
  `worker.join(timeoutSeconds)` validates the timeout and returns the same
  result because the worker has already completed.
- `worker.isAlive()` is always `false` after `start` in this single-threaded
  implementation.
- A worker failure is reported when `join` is called.

### Locks

`System.concurrent.Lock` is a re-entrant lock handle for coordinating
logical workers (which currently run one at a time):

```x
import System.concurrent.Thread

let integer counter = 0;
let System.concurrent.Lock guard = System.concurrent.Lock();

integer function bump() {
    for (integer i in range(0, 1000)) {
        guard.lock();
        counter = counter + 1;
        guard.unlock();
    }
    return 0;
}

function main() {
    print(guard.isLocked());   // false
    let ThreadHandle a = Thread.start(bump, []);
    let ThreadHandle b = Thread.start(bump, []);
    a.join();
    b.join();
    print(counter);            // 2000 — increments are serialised
    print(guard.isLocked());   // false
}
```

```output
false
2000
false
```

| Method | Signature | Behavior |
| --- | --- | --- |
| `lock` | `lock()` | Acquires the lock and increments the holder count. Re-entrant: each successful lock needs one matching unlock. |
| `tryLock` | `tryLock()` / `tryLock(milliseconds)` | Validates the optional non-negative finite timeout, acquires the lock, and returns `true`. There is no contention in the single-threaded VM, so it always succeeds. |
| `unlock` | `unlock()` | Releases one acquisition. Unlocking when the holder count is zero raises a friendly error (not a host traceback). |
| `isLocked` | `isLocked()` | `true` while the holder count is greater than zero. |

- Creating a lock needs no import beyond the qualified path —
  `System.concurrent.Lock()` works anywhere (import `System.concurrent.Lock`
  to use the short name).
- `typeOf(guard)` is `"Lock"`; printing one yields the stable token `[Lock]`.
- Durations are validated: `tryLock(inf)`/`tryLock(NaN)` report
  `Lock.tryLock duration must be a finite number of milliseconds`.

Worker handles share the same interpreter and object values. Because workers
currently run one at a time, `Lock` mainly preserves the reference API and its
balanced `unlock` checks; it does not add protection for future parallel
execution. Collections have no separate thread-safe wrappers.

## Runtime types and typed objects

`typeOf(value)` is a built-in and needs no import. It returns JavaScript-style
runtime type names: `"string"`, `"number"` for both integers and floats,
`"boolean"`, `"Array"` for every array, `"object"` for object literals, enum
members, `null`, and `undefined`, and the class name for instances of a user
class (for example `"User"`). Callable values are labelled by where they are
declared: class methods — instance or static, single or overloaded — report
`"method"`, while functions, lambdas, class objects, and builtins report
`"function"`. Collections report their collection name (`"HashMap"`,
`"Stack"`, `"Queue"`, ...). Both `null`/`Null` and `undefined`/`Undefined`
are accepted literal spellings. Optional access that finds no value produces
`undefined`, so `typeOf(profile[0]?.x)` returns `"object"` while printing that
value displays `undefined`. `typeOf` requires exactly one argument.

```x
let object profile = {
    "name": "Ada",
    age: 21
};

print(typeOf(profile)); // object
print(typeOf(profile.name)); // string
print(typeOf(profile.age)); // number
```

```output
object
string
number
```

X's existing type annotation syntax puts the type before the variable name.
For example, `let object profile = ...` declares a variable named `profile`
with the broad `object` type, while `let profile object = ...` means a
variable named `object` annotated with type `profile`. The type checker
reports an unknown annotation in either order (`Unknown type 'profile'`), so
use the type-before-name order shown here.
For a dictionary whose keys and values are both strings, write
`let object<string, string> user = ...`; the key and value types are checked
when the value is created or assigned, passed to a typed parameter, or
mutated. This generic object type describes key/value types, not a fixed set
of named properties. The TypeScript-style colon form
(`let user: object<string, string> = ...`) is also accepted for variables and
fields.

Run the complete sample with:

```sh
x run examples/type_of.x
```

### Number parsing: parseFloat and parseInt

Two builtins turn strings into numbers, with no import needed:

- `parseFloat(text)` returns a `float` — optional sign, digits with an
  optional decimal point, an optional `e`-exponent, and surrounding
  whitespace are accepted (`"3.5"`, `"-42"`, `".5"`, `"1e3"`).
- `parseInt(text, radix?)` returns an `integer` in `radix` (default 10,
  valid 2–36): `parseInt("ff", 16)` is `255`, `parseInt("1011", 2)` is `11`.

Both parse the whole string. Empty input, trailing garbage (`"12px"`),
digits outside the radix, or a non-string argument raise
`IllegalArgumentException` — unlike JavaScript's parsers, nothing silently
produces `NaN` or a prefix value. The checker knows the result types
(`float` and `integer`), so `let string s = parseFloat(...)` is a type
error, and `typeOf(parseFloat("1"))` is `"number"`.

```x
function main() {
    let float ratio = parseFloat("0.75");
    let integer port = parseInt("8080");
    print(ratio, port);              // 0.75 8080
}
```

### Reading keys, indices and fields

Every read has three spellings with three strictness levels:

- **`object.field` (dot) is strict.** An instance field or dictionary
  property that is not there raises — `'Box' has no member 'label'`,
  `Object has no field 'p'` — instead of quietly reading `null`.
- **`container[index]` (plain index) reads a missing dictionary key as
  `null`** — the falsy-null rule, so `freqMap["p"]` on a map without `"p"`
  prints `null`. Sequences stay strict: an out-of-range array index raises
  `Cannot access index 5: out of range for array of length 2`, a
  non-integer index on an array raises `index must be an integer`, and
  indexing `null` itself raises
  `null values are not indexable`.
- **`container?[index]` and `value?.field` (optional) short-circuit to
  `undefined`** — never `null` — when the value at that point is
  `null`/`undefined`, the member is missing, or the index is absent. See
  [Optional chaining and ternary expressions](#optional-chaining-and-ternary-expressions).

### Deleting keys, indices and fields

`delete(target)` removes exactly one entry and returns `true`. It is a
builtin, so it needs no import: the Python side declares its origin as
`Object.delete` (`DELETE_BUILTIN_NAME` in
`xlang/interpreter/_native_builtins.py`), and — while the `object_literals`
feature is enabled — the qualified `Object.delete(target)` spelling works the
same way. `typeOf(delete)` reports `"function"`.

```x
let object<string, integer> freqMap = {};
freqMap.p = 34;
delete(freqMap.p);          // the key AND the value are gone
print("p" in freqMap);      // false

let integer[] values = [10, 20, 30];
delete(values[1]);          // spliced out: [10, 30], length 2

class Box {
    string label;
    public Box(string label) { this.label = label; }
}
let Box box = new Box("hi");
delete(box.label);          // that instance loses the field
```

```output
false
```

| Target                         | What `delete` does                                                                                |
| ------------------------------ | ------------------------------------------------------------------------------------------------- |
| `object.key` / `object["key"]` | Removes the key and its value; `in`, `Object.keys`, and `Object.values` stop reporting it.        |
| `array[index]`                 | Splices the element out — the array shrinks and later elements shift left. Negative indices are out of range. |
| `instance.field`               | Removes the field from that instance only; visibility rules still apply.                          |

Delete never no-ops: a missing entry is an error even where the matching
read would be lenient (a plain index of a missing dictionary key reads
`null`, but deleting it raises), which is what makes a deleted value
report instead of quietly coming back:

- deleting a key, index, or field that is not there raises
  (`Cannot delete key p: object has no such key`,
  `Cannot delete index 3: out of range for array of length 2`,
  `'Box' has no member 'label'`) — so a second `delete(freqMap.p)` is
  reported rather than allowed to do nothing, even though reading that
  missing key plainly returns `null`;
- reading a deleted entry follows the reading rules above — a dot read
  raises (`Object has no field 'p'`, `'Box' has no member 'label'`), an
  out-of-range index raises, and a plain index of the removed dictionary
  key reads `null` like any missing key;
- `delete` takes exactly one key or index expression: `delete(x)`, `delete(5)`,
  and `delete(f())` report `delete expects an object key or array index`, and
  `delete()` / `delete(a, b)` report the argument count;
- containers that cannot lose an entry refuse with `TypeException`:
  `strings are immutable`, `tuples do not support index deletion`,
  `class members are shared by every instance`, `imports declare their own
  members`, and `builtins are declared in the standard library and cannot be
  removed` (so `delete(Math.abs)` fails).

Because `for (let key in object)` iterates a snapshot of the keys, deleting
inside the loop is safe and empties the object:

```x for-in-delete.x
let object counts = {a: 1, b: 2};

for (let key in counts) {
    delete(counts[key]);
}
print(counts); // {}
```

```output
{}
```

## The System namespace

The built-in `System` tree is available without an import — importing a
standard-library module only brings its short name into scope
(`import System.io.FileSystem` binds `FileSystem`, so you can drop the
`System.io` prefix). Everything that ships with the runtime:

```text
System/
├── Environment                    # process environment (no import needed)
│   ├── has(key)                   # true when the variable exists
│   ├── all()                      # snapshot of every variable
│   └── X_MODE, PATH, HOME, ...    # each process variable as a value
├── io/
│   ├── Console                    # print(message), input(prompt)
│   ├── FileSystem                 # file operations, plus every *Async twin
│   │   ├── exists, isFile, isDirectory
│   │   ├── readText, writeText, appendText
│   │   ├── size, readBytes, writeBytes, overwriteBytes, appendBytes
│   │   ├── createDirectory, listDirectory
│   │   ├── deleteFile, deleteDirectory
│   │   └── existsAsync, readTextAsync, writeTextAsync, ...
│   └── Network/
│       └── http                   # fetch(url, options) — see HTTP client
├── concurrent/
│   ├── Async                      # async combinators and delay helpers
│   └── Thread                     # Thread.start and Thread.join
├── Throwable/                     # the exception hierarchy, node for node
│   ├── Error/                     #   DatabaseError
│   └── Exception/
│       ├── RuntimeException/      #   ArithmeticException, TypeException,
│       │                          #   IllegalArgumentException,
│       │                          #   IndexOutOfBoundsException
│       ├── IOException/           #   FileSystemException, HttpException
│       └── DatabaseException
└── utils/
    ├── Collections/
    │   ├── HashMap, LinkedList, List (alias of LinkedList)
    │   ├── Stack, Queue, PriorityQueue, Trie, Set
    │   ├── TreeMap, TreeSet, LinkedHashMap, LRUCache
    │   └── ThreadSafeMap, ThreadSafeSet
    ├── Math                       # abs, sqrt, pow, sin, cos, log, max, ...
    ├── JSON                       # toJSON(value, indent?), parse(text)
    └── Crypto                     # host only: randomBytes, sha256,
                                   #   hmacSha256, pbkdf2, streamXor
```

Top-level globals that need no namespace and no import: `print`, `range`,
`typeOf`, `parseFloat`, `parseInt`, `delete`, and `args`, plus `sleep` (when `async` is enabled), `input` (when
`command_input` is enabled), `trace` (when `decorators` is enabled), `Object`
(when `object_literals` is enabled), and the short collection names (`Stack`,
`HashMap`, `Queue`, ...) when `collections` is enabled.

The four import forms for the same module:

```x import-forms.x
import System.io.FileSystem              // binds FileSystem
import System.io.Network.http.fetch      // binds fetch
import System.io.Network.http            // binds http  -> http.fetch(...)
import System.io.Network.http.fetch as httpGet  // binds httpGet
import System.Throwable.Exception.IOException.HttpException  // binds HttpException
import System.utils.JSON.toJSON          // binds toJSON

print(toJSON({x: 5}));
```

```output
{"x":5}
```

The `network` feature (enabled by default) gates `System.io.Network`; with it
disabled, importing the module fails with
`feature 'network' is disabled`. The `exceptions` feature gates
`System.Throwable` the same way. `System.utils.JSON` is always available.

## File system standard library

Import the built-in file system class using the X module path:

<!-- verify: skip -->
```x
import System.io.FileSystem
```

`System.io.FileSystem` is a built-in module supplied by the language
runtime; it does not require a `System/io/FileSystem.x` file in the project.
Paths are interpreted relative to the process working directory unless they
are absolute (so `const string CSV_FILE = "data.csv"` writes `./data.csv`
in whichever directory you launch `x` from — not next to the source file).
Text operations use UTF-8. **CLI only:** the browser playground compiles
`FileSystem` out of `xrs.wasm`, so it is unavailable in the sandbox.

| Method            | Signature                                      | Behavior                                                                                  |
| ----------------- | ---------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `exists`          | `boolean exists(string path)`                  | Returns whether a path exists.                                                            |
| `isFile`          | `boolean isFile(string path)`                  | Returns whether a path is a file.                                                         |
| `isDirectory`     | `boolean isDirectory(string path)`             | Returns whether a path is a directory.                                                    |
| `readText`        | `string readText(string path)`                 | Reads a UTF-8 text file; reports missing, unreadable, or invalid UTF-8 files.             |
| `writeText`       | `void writeText(string path, string content)`  | Creates or replaces a UTF-8 text file. Its parent directory must already exist.           |
| `appendText`      | `void appendText(string path, string content)` | Appends UTF-8 text, creating the file if needed. Its parent directory must already exist. |
| `size`            | `integer size(string path)`                    | Returns the file size in bytes.                                                           |
| `readBytes`       | `integer[] readBytes(string path, integer offset, integer length)` | Reads up to `length` raw bytes at `offset`; each element is `0..255`. Capped at 64 MiB per call. |
| `writeBytes`      | `void writeBytes(string path, integer[] bytes)` | Creates or replaces a file with raw bytes (or a string's UTF-8 bytes).                    |
| `overwriteBytes`  | `void overwriteBytes(string path, integer offset, integer[] bytes)` | Writes raw bytes at `offset` in place without truncating, so an existing file can be streamed over chunk by chunk; writing past EOF extends it. |
| `appendBytes`     | `void appendBytes(string path, integer[] bytes)` | Appends raw bytes, creating the file if needed.                                          |
| `createDirectory` | `void createDirectory(string path)`            | Creates a directory and missing parent directories; succeeds if it already exists.        |
| `listDirectory`   | `string[] listDirectory(string path)`          | Returns immediate entry names in sorted order.                                            |
| `deleteFile`      | `void deleteFile(string path)`                 | Deletes one file; it does not recursively delete directories.                             |
| `deleteDirectory` | `void deleteDirectory(string path)`            | Deletes an empty directory only.                                                          |

Each operation also has an asynchronous counterpart with the `Async` suffix,
such as `readTextAsync`, `writeTextAsync`, and `listDirectoryAsync`. These return
awaitable results and perform blocking filesystem work on a worker thread. Use
`await` on these operations inside an `async` function; the original methods
remain synchronous.

Example:

```x
import System.io.FileSystem

function main() {
    let string directory = "build/notes";
    let string filePath = directory + "/readme.txt";

    FileSystem.createDirectory(directory);
    FileSystem.writeText(filePath, "First line.\n");
    FileSystem.appendText(filePath, "Second line.\n");
    print(FileSystem.readText(filePath));
}
```

```output
First line.
Second line.
```

Asynchronous file operations can be awaited in an async function:

```x
import System.io.FileSystem

async function main() {
    await FileSystem.writeTextAsync("notes.txt", "First line.\n");
    let string contents = await FileSystem.readTextAsync("notes.txt");
    await sleep(100);
    print(contents);
}
```

```output
First line.
```

`readText` and `writeText` are for UTF-8 text. For arbitrary binary data — or
to stream a file that is too large to fit in memory — use `size`, `readBytes`,
and `writeBytes`/`appendBytes`. Byte values are ordinary integers, so a chunk
round-trips through `readBytes` and `writeBytes` without becoming text:

```x
import System.io.FileSystem

function main() {
    let string path = "build/chunk.bin";
    FileSystem.createDirectory("build");
    FileSystem.writeBytes(path, [0, 159, 146, 150]);
    FileSystem.appendBytes(path, [255, 0]);
    print(FileSystem.size(path));               // 6
    print(FileSystem.readBytes(path, 1, 3));    // [159, 146, 150]
    FileSystem.deleteFile(path);
}
```

```output
6
[159, 146, 150]
```

The built-in `System.utils.Crypto` namespace provides the host-only building
blocks used by the file-vault example: `randomBytes`, `sha256`, `hmacSha256`,
`pbkdf2`, `streamXor` (HMAC-SHA-256 counter-mode keystream), and
`aes256CtrXor`/`aes256EncryptBlock` (AES-256). Like `FileSystem`, it is
compiled out of the browser playground.

File-system errors are reported as X runtime errors with the attempted
operation and path. File access is **not sandboxed**: X programs run with the
operating-system permissions of the process. Only run programs whose source you
trust.

## HTTP client: System.io.Network.http

`fetch` performs HTTP requests from X. It is asynchronous: call it inside an
`async function` and `await` the result. Every failure — refused connections,
DNS lookup failures, TLS errors, timeouts, bad URLs, bad options, invalid
JSON — raises `HttpException`, so `try` / `catch` / `finally` covers the
whole request lifecycle:

```x
import System.io.Network.http.fetch

async function main() {
    try {
        let response = await fetch("https://api.example.com/users", {
            method: "GET",
            // headers pass through verbatim; User-Agent here wins over
            // the userAgent option and the library default
            headers: {
                "Accept": "application/json",
                "User-Agent": "MyApp/1.0 (contact@example.com)"
            },
            timeout: 10
        });
        print(response.status);          // 200
        print(response.ok);              // true
        let users = response.json();
        print(users.length);
    } catch (HttpException error) {
        print("request failed: " + error.message);
    } finally {
        print("done");
    }
}
```

```output
request failed: DNS lookup failed for 'api.example.com': cannot resolve the host name
done
```

### Request options

All options are validated at the call site — a typo fails immediately with
the source location and the list of valid names, before any network traffic:

| Option            | Type                    | Default     | Meaning                                                                   |
| ----------------- | ----------------------- | ----------- | ------------------------------------------------------------------------- |
| `method`          | string                  | `"GET"`     | `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`                |
| `headers`         | object                  | `{}`        | Extra headers; number/boolean values are stringified                      |
| `body`            | string / object / array | none        | Objects and arrays are JSON-encoded with `Content-Type: application/json` |
| `userAgent`       | string                  | `"X/0.1.0"` | curl-style `User-Agent`; an explicit `headers` entry wins                 |
| `timeout`         | number (seconds)        | `30`        | `0` or `null` disables the limit (JS `fetch` can hang forever)            |
| `followRedirects` | boolean                 | `true`      | Set `false` to receive `3xx` responses directly                           |
| `throwOnError`    | boolean                 | `false`     | Raise `HttpException` for `>= 400` responses, with a body excerpt         |
| `verifySsl`       | boolean                 | `true`      | Set `false` to accept unverified TLS certificates                         |
| `query`           | object                  | none        | Appended as URL query parameters; array values repeat the key             |

```x request-options.x
import System.io.Network.http.fetch

async function main() {
    try {
        let response = await fetch("https://api.example.com/search", {
            method: "POST",
            userAgent: "curl-like client",
            headers: {"Authorization": "Bearer token"},
            body: {query: "x language", limit: 10},
            query: {"pretty": true},
            timeout: 5,
            throwOnError: true
        });
        print(response.status);
    } catch (HttpException error) {
        print("request failed: " + error.message);
    }
}
```

```output
request failed: DNS lookup failed for 'api.example.com': cannot resolve the host name
```

### Response

Every `await fetch(...)` resolves to a response object:

| Member                       | Meaning                                                      |
| ---------------------------- | ------------------------------------------------------------ |
| `status`, `statusText`, `ok` | e.g. `200`, `"OK"`, `true` for `2xx`                         |
| `url`                        | final URL after redirects                                    |
| `headers`                    | object of lowercased header names to values                  |
| `body`, `bodyBytes`          | decoded text, and the raw bytes as an array of integers      |
| `text()`                     | the body text                                                |
| `json()`                     | the body parsed as JSON; raises `HttpException` when invalid |
| `header(name)`               | case-insensitive single-header lookup, `null` when absent    |

### Errors

```x fetch-errors.x
import System.io.Network.http.fetch

async function main() {
    try {
        await fetch("http://127.0.0.1:9/api", {timeout: 2});
    } catch (HttpException error) {
        print(error.message);
        // Cannot reach '127.0.0.1:9': connection refused (while fetching ...)
    } finally {
        print("always runs");
    }
}
```

```output
Cannot reach '127.0.0.1:9': connection refused (while fetching 'http://127.0.0.1:9/api')
always runs
```

- Connection, DNS, TLS, timeout, URL, option, and JSON failures raise
  `HttpException`, catchable also as `IOException`, `Exception`, or
  `Throwable`.
- HTTP error statuses return a normal response (`status` `404`, `ok` `false`)
  unless `throwOnError: true` — closer to `curl --fail` with the status and a
  body excerpt in the message.
- Forgetting `await` is reported explicitly:
  `did you forget 'await'?` instead of silently handing back a promise-like
  value.

Compared with JavaScript's built-in `fetch`: no promise ceremony, a default
timeout, first-class `userAgent`, redirect control, `throwOnError`,
`bodyBytes`, case-insensitive `header(name)`, and call-site validation of
every option — all backed by `HttpException` rather than a grab bag of
`TypeError`/`NetworkError` values.

The `network` feature gates the module; the runnable
[fetch demo](./examples/fetch_demo.x) parses its body with `response.json()`,
prints the first post through `toJSON`, catches `HttpException` by its full
hierarchy path, and degrades into its `catch` clause cleanly when the network
is unavailable:

```sh
x run examples/fetch_demo.x
```

## JSON: System.utils.JSON.toJSON and System.utils.JSON.parse

`toJSON(value)` stringifies a value with JavaScript's `JSON.stringify`
semantics: compact by default, pretty-printed when given an indent
(`toJSON(value, 2)` spaces per level, or a literal string). Object keys are
quoted, functions and `undefined` members are omitted from objects, `undefined`
inside arrays renders as `null`, and circular structures are rejected with
`Converting circular structure to JSON`. Indent validation matches the
spec too: negative indents and boolean indents raise.

```x
import System.utils.JSON.toJSON

class Point {
    int x;
    public Point(int x) { this.x = x; }
}

any function main() {
    print(toJSON({ok: true, tags: ["http"], n: 200}));
    // {"ok":true,"tags":["http"],"n":200}
    print(toJSON({a: {b: 1}}, 2));
    // {
    //   "a": {
    //     "b": 1
    //   }
    // }
    print(toJSON(new Point(5)));
    // {"x":5}
}
```

```output
{"ok":true,"tags":["http"],"n":200}
{
  "a": {
    "b": 1
  }
}
{"x":5}
```

Import forms: `import System.utils.JSON.toJSON` binds `toJSON`,
`import System.utils.JSON` binds `JSON` for `JSON.toJSON(...)`, and the
function needs no import at all as `System.utils.JSON.toJSON(...)`.

### Parsing JSON text: System.utils.JSON.parse

`JSON.parse(text)` is the inverse: strict RFC 8259 parsing that turns JSON
text back into plain X values — objects become objects, arrays become
arrays, and strings/numbers/booleans/`null` come back as themselves.

```x
import System.utils.JSON

any function main() {
    let parsed = JSON.parse("{\"ok\": true, \"n\": [1, 2]}");
    print(JSON.toJSON(parsed));   // {"ok":true,"n":[1,2]}
    print(typeOf(parsed.ok));      // boolean
}
```

Malformed JSON raises `IllegalArgumentException` carrying the parser's
message (for example `JSON.parse failed: Expecting ',' delimiter ...`), and
the non-standard `NaN`/`Infinity` extensions some parsers tolerate are
rejected as well. Documents nested deeper than `MAX_JSON_PARSE_DEPTH`
(500 levels) are rejected up front — `JSON.parse failed: input nests too
deeply (maximum nesting depth 500)` — a deterministic cap X enforces
itself rather than relying on the host json scanner, whose guard depends
on the C stack and became stack-sensitive on CPython 3.14;
`response.json()` and the collections' `fromJSON`/`from_json` share the
same cap. Import forms mirror `toJSON`:
`import System.utils.JSON.parse` binds `parse`, `import System.utils.JSON`
binds `JSON` for `JSON.parse(...)`, and the full
`System.utils.JSON.parse(...)` path needs no import.

## Data Structures and Algorithms (DSA) Library

X provides a robust collection of data structures through the `System.utils.Collections` namespace. Every structure is constructed with `new` and used through instance methods — the styles below differ only in how you import and name the type.

### Usage Styles

All structures are constructed with `new` and used through instance methods —
there is no static call style (`HashMap.set(map, key, value)` raises an error).
The four spellings below differ only in how you *import* and *name* the type:

**1. Inline import + short name** — import one structure and use it directly:

```x
import System.utils.Collections.Stack

let Stack<string> history = new Stack<string>()
history.push("first")
history.push("second")
print(history.peek())   // second
print(history.size())   // 2
history.pop()
```

```output
second
2
```

**2. Namespace style** — import the whole module; prefix the type name in `new`:

```x
import System.utils.Collections

let stack = new Collections.Stack()
stack.push("item")
print(stack.peek())  // item
```

```output
item
```

**3. Full path** — no import needed:

```x stack-full-path.x
let stack = new System.utils.Collections.Stack()
stack.push("item")
print(stack.peek())
```

```output
item
```

**4. Alias** — `List` is a built-in alias for `LinkedList`:

```x
import System.utils.Collections.List

let List<string> names = new List<string>()
names.add("Alice")
names.add("Bob")
print(names.getFirst())  // Alice
```

```output
Alice
```

### Generics

All structures accept a generic type parameter as a documentation/shape hint:

```x generics.x
interface Student { string name; }

let List<Student> students = new List<Student>()
let Stack<integer> ints    = new Stack<integer>()
let Queue<string>  names   = new Queue<string>()
print(students.size(), ints.size(), names.size())
```

```output
0 0 0
```

The type parameter is enforced: the checker substitutes the element type, so
`let List<integer> nums = new List<string>()` reports
`Cannot assign 'List<string>' to 'nums' of type 'List<integer>'`, method
arguments are checked (`list.add("x")` on a `List<integer>` fails), and
generic type arguments are inferred at call sites and from `new`.

### Available Data Structures

| Structure         | Alias    | Description                                     | Advanced Features                                                                                |
| ----------------- | -------- | ----------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| **HashMap**       | —        | True hash map with O(1) average-case operations | `computeIfAbsent`, `computeIfPresent`, `filter`, `map`, `reduce`, `merge`, functional operations |
| **LinkedList**    | **List** | Doubly-linked list with O(1) insertions at ends | `addFirst`, `addLast`, `removeFirst`, `removeLast`, `reverse`, bidirectional traversal           |
| **Stack**         | —        | LIFO stack with O(1) push/pop operations        | Dot-call style, toArray conversion, isEmpty check                                                |
| **Queue**         | —        | FIFO queue with O(1) enqueue/dequeue operations | Dot-call style, peek, toArray conversion                                                         |
| **PriorityQueue** | —        | Min-heap based priority queue                   | Automatic ordering, peek at minimum element                                                      |
| **Set**           | —        | Hash set with O(1) average-case operations      | `union`, `intersection`, `difference`, `toArray`                                                 |
| **Trie**          | —        | Prefix tree for efficient string operations     | `startsWith`, `getAllWords`, prefix search, word count                                           |

`List` is a built-in alias for `LinkedList` — `new List()` and `new LinkedList()` are identical.

### List (LinkedList)

A doubly-linked list. Import as `List` or `LinkedList` — they are the same structure.

```x
import System.utils.Collections.List

interface Student {
    string name;
    integer age;
    string major;
    float gpa;
}

function main() {
    let List<Student> students = new List<Student>()

    students.add({ name: "Alice", age: 20, major: "CS",   gpa: 3.9 })
    students.add({ name: "Bob",   age: 22, major: "Math", gpa: 3.5 })
    students.add({ name: "Carol", age: 21, major: "Data", gpa: 3.8 })

    print(students.size())        // 3
    print(students.getFirst().name)  // Alice
    print(students.getLast().name)   // Carol

    // for...in with range — index-based
    let Student[] arr = students.toArray()
    for (integer i in range(0, students.size())) {
        print(`[{i}] {arr[i].name}`)
    }

    // for...of — element-based
    for (Student s of arr) {
        print(s.name)
    }
}
```

```output
3
Alice
Carol
[0] Alice
[1] Bob
[2] Carol
Alice
Bob
Carol
```

**List / LinkedList Methods:**

| Method        | Signature         | Description                   |
| ------------- | ----------------- | ----------------------------- |
| `add`         | `add(value)`      | Adds to end                   |
| `addFirst`    | `addFirst(value)` | Adds to beginning             |
| `addLast`     | `addLast(value)`  | Adds to end (alias for `add`) |
| `remove`      | `remove(value)`   | Removes first occurrence      |
| `removeFirst` | `removeFirst()`   | Removes and returns first     |
| `removeLast`  | `removeLast()`    | Removes and returns last      |
| `get`         | `get(index)`      | Gets element at index         |
| `getFirst`    | `getFirst()`      | Gets first element            |
| `getLast`     | `getLast()`       | Gets last element             |
| `size`        | `size()`          | Returns size                  |
| `isEmpty`     | `isEmpty()`       | Checks if empty               |
| `clear`       | `clear()`         | Removes all elements          |
| `contains`    | `contains(value)` | Checks if value exists        |
| `indexOf`     | `indexOf(value)`  | Returns index or -1           |
| `toArray`     | `toArray()`       | Converts to array             |
| `reverse`     | `reverse()`       | Reverses in place             |

### HashMap

The HashMap implementation provides a true hash map with advanced functional programming capabilities:

```x
import System.utils.Collections

// Create and use
let map = new Collections.HashMap()

// Basic operations
map.set("name", "Alice")
map.set("age", 30)
print(map.get("name"))  // Alice
print(map.has("age"))   // true
print(map.size())       // 2

// Advanced operations
print(map.getOrDefault("missing", "default"))

// Lazy initialization
let cache = new Collections.HashMap()
function compute(string key) {
    return key.length * 10
}
let value = cache.computeIfAbsent("test", compute)

// Functional operations — filter/map/reduce return fresh HashMaps,
// so they chain
function isLong(string[] entry) {
    return entry[0].length > 3
}
let filtered = map.filter(isLong)

function uppercase(string[] entry) {
    return [entry[0].toUpperCase(), entry[1]]
}
let mapped = map.map(uppercase)

function sum(any acc, any entry) {
    if (typeOf(entry[1]) === "number") {
        return acc + entry[1]
    }
    return acc
}
let total = map.reduce(0, sum)
```

```output
Alice
true
2
default
```

**Note:** You can also use the full path without importing:

```x hashmap-full-path.x
let map = new System.utils.Collections.HashMap()
map.set("key", "value")
print(map.get("key"))
```

```output
value
```

**HashMap Methods:**

| Method             | Signature                          | Description                                  |
| ------------------ | ---------------------------------- | -------------------------------------------- |
| `set`              | `set(key, value)`                  | Sets a key-value pair                        |
| `get`              | `get(key)`                         | Gets value by key (returns null if not found)|
| `has`              | `has(key)`                         | Checks if key exists                         |
| `remove`           | `remove(key)`                      | Removes and returns value by key             |
| `size`             | `size()`                           | Returns number of entries                    |
| `isEmpty`          | `isEmpty()`                        | Checks if map is empty                       |
| `clear`            | `clear()`                          | Removes all entries                          |
| `keys`             | `keys()`                           | Returns array of all keys                    |
| `values`           | `values()`                         | Returns array of all values                  |
| `entries`          | `entries()`                        | Returns array of [key, value] pairs          |
| `getOrDefault`     | `getOrDefault(key, default)`       | Gets value or default if not found           |
| `computeIfAbsent`  | `computeIfAbsent(key, function)`   | Computes value if key absent                 |
| `computeIfPresent` | `computeIfPresent(key, function)`  | Computes new value if key present            |
| `merge`            | `merge(otherMap, ...)`             | Merges into a fresh HashMap                  |
| `filter`           | `filter(predicate)`                | Filters entries into a fresh HashMap         |
| `map`              | `map(mapper)`                      | Transforms entries into a fresh HashMap      |
| `reduce`           | `reduce(initial, reducer)`         | Reduces entries to single value              |
| `putAll`           | `putAll(other)`                    | Copies all entries from other into this map  |

**Keys:** `set` accepts only string, number, and boolean keys and stores
them stringified, so `5` and `"5"` are one entry. Every other method —
`get`, `has`, `remove`, `getOrDefault`, `computeIf*`, `map`, `groupBy`, …
— never rejects a key: it applies Python's `str()` and looks that text up.
`null` reads `"None"`, an array reads its printed form (`[1, 2]`), a range
reads `range(0, 5)`, an instance key carries its class, statics, and fields
(changing a static re-keys it), and a builtin uses its full
`BuiltinFunction(…)` text — so `map.get(print)` never matches a plain
`"print"` entry. Caught exceptions are told apart from fresh ones by their
stamped `stack`.

### LinkedList

### LinkedList / List

A doubly-linked list with efficient operations at both ends. `List` is a built-in alias — `new List()` and `new LinkedList()` are identical. See the **[List (LinkedList)](#list-linkedlist)** section above for the full documentation and example with generics and `for` loop traversal.

Namespace-import style for construction (methods are always called on the instance):

```x
import System.utils.Collections

let list = new Collections.LinkedList()

// Add elements
list.add("middle")
list.addFirst("first")
list.addLast("last")

// Access
print(list.getFirst())  // first
print(list.getLast())   // last
print(list.get(1))      // middle

// Remove
list.remove("middle")
let removed = list.removeFirst()

// Utility
print(list.size())
print(list.contains("last"))
list.reverse()
print(list.toArray())
```

```output
first
last
middle
1
true
[last]
```

### Stack

LIFO (Last-In-First-Out) stack implementation.

```x
import System.utils.Collections.Stack

let Stack<string> history = new Stack<string>()
history.push("first")
history.push("second")
history.push("third")

print(history.peek())    // third
print(history.pop())     // third
print(history.size())    // 2
print(history.isEmpty()) // false
history.clear()
```

```output
third
third
2
false
```

**Stack Methods:**

| Method        | Description                        |
| ------------- | ---------------------------------- |
| `push(value)` | Pushes value onto the top          |
| `pop()`       | Removes and returns top value      |
| `peek()`      | Returns top value without removing |
| `size()`      | Returns stack size                 |
| `isEmpty()`   | Returns true if empty              |
| `clear()`     | Removes all elements               |
| `toArray()`   | Returns all elements as an array   |

### Queue

FIFO (First-In-First-Out) queue implementation.

```x
import System.utils.Collections.Queue

let Queue<string> q = new Queue<string>()
q.enqueue("first")
q.enqueue("second")
q.enqueue("third")

print(q.peek())     // first
print(q.dequeue())  // first
print(q.dequeue())  // second
print(q.size())     // 1
```

```output
first
first
second
1
```

**Queue Methods:**

| Method           | Description                          |
| ---------------- | ------------------------------------ |
| `enqueue(value)` | Adds value to the back               |
| `dequeue()`      | Removes and returns the front value  |
| `peek()`         | Returns front value without removing |
| `size()`         | Returns queue size                   |
| `isEmpty()`      | Returns true if empty                |
| `clear()`        | Removes all elements                 |
| `toArray()`      | Returns all elements as an array     |

### PriorityQueue

Min-heap based priority queue (smallest element has highest priority):

```x
import System.utils.Collections

let pq = new Collections.PriorityQueue()

pq.enqueue(5)
pq.enqueue(2)
pq.enqueue(8)

print(pq.peek())     // 2
print(pq.dequeue())  // 2
print(pq.dequeue())  // 5
```

```output
2
2
5
```

**PriorityQueue Methods:**

| Method    | Signature      | Description                      |
| --------- | -------------- | -------------------------------- |
| `enqueue` | `enqueue(value)` | Adds value (maintains order)   |
| `dequeue` | `dequeue()`      | Removes and returns minimum    |
| `peek`    | `peek()`         | Returns minimum without removing |
| `size`    | `size()`         | Returns queue size             |
| `isEmpty` | `isEmpty()`      | Checks if empty                |
| `clear`   | `clear()`        | Clears queue                   |
| `toArray` | `toArray()`      | Converts to array              |

### Set

A hash set with value semantics for primitives and identity semantics for
objects and arrays (equal-content literals added twice are two members;
the same instance added twice stays one entry):

```x
import System.utils.Collections

let Set<string> names = new Collections.Set()
names.add("pear")
names.add("apple")
names.add("pear")            // duplicate — one entry

print(names.size())          // 2
print(names.has("fig"))      // false
print(names.remove("apple")) // true
print(names)                 // {pear}

let Set<string> more = new Collections.Set()
more.add("apple")
more.add("fig")
print(names.union(more).toArray())        // [apple, fig, pear] — sorted
print(names.intersection(more).toArray()) // []
print(names.difference(more).toArray())   // [pear]

print("pear" in names)       // true — `in` is Set's membership operator
```

```output
2
false
true
{pear}
[apple, fig, pear]
[]
[pear]
true
```

**Set Methods:**

| Method       | Signature       | Description                            |
| ------------ | --------------- | -------------------------------------- |
| `add`        | `add(value)`    | Adds a value (duplicates are ignored)  |
| `has`        | `has(value)`    | Tests membership                       |
| `remove`     | `remove(value)` | Removes a value; `true` when it was there |
| `size`       | `size()`        | Returns member count                   |
| `isEmpty`    | `isEmpty()`     | Checks if empty                        |
| `clear`      | `clear()`       | Removes every member                   |
| `toArray`    | `toArray()`     | Members as a sorted array              |
| `union`      | `union(other)`  | New set with the members of both       |
| `intersection` | `intersection(other)` | Members present in both sets      |
| `difference` | `difference(other)` | Members of this set not in `other`  |

`new Set()` starts empty and `new Set([1, 2])` seeds from an array — a
non-iterable constructor argument rejects with
`Set.create initial value must be iterable`. Indexing
refuses (`Cannot access index 0: object values are not indexable`) — the
set-like data lives behind `add`/`has`/`toArray`, and `for (let v in set)`
iterates the members. The port keeps insertion order where CPython walks
its hash table, so multi-member iteration order can differ from the
reference (documented divergence; `toArray()` is sorted and comparable).

### Trie

Prefix tree for efficient string operations:

```x
import System.utils.Collections

let trie = new Collections.Trie()

trie.insert("hello")
trie.insert("world")
trie.insert("hey")

print(trie.search("hello"))     // true
print(trie.search("hel"))       // false
print(trie.startsWith("he"))    // true
print(trie.getAllWords())       // [hello, hey, world]
print(trie.size())              // 3

trie.remove("hey")
print(trie.size())              // 2
```

```output
true
false
true
[hello, hey, world]
3
2
```

**Trie Methods:**

| Method        | Signature     | Description                           |
| ------------- | ------------- | ------------------------------------- |
| `insert`      | `insert(word)`  | Inserts a word                      |
| `search`      | `search(word)`  | Checks if exact word exists         |
| `startsWith`  | `startsWith(prefix)` | Checks if any word starts with prefix |
| `remove`      | `remove(word)`  | Removes a word                      |
| `size`        | `size()`        | Returns word count                  |
| `isEmpty`     | `isEmpty()`     | Checks if empty                     |
| `clear`       | `clear()`       | Clears all words                    |
| `getAllWords` | `getAllWords()` | Returns all words                   |

### Running DSA Tests

Comprehensive test suites are available in the `examples/dsa_tests` directory:

```sh
# Run all DSA tests
x run examples/dsa_tests/all_tests.x

# Run individual structure tests
x run examples/dsa_tests/hashmap_test.x
x run examples/dsa_tests/linkedlist_test.x
x run examples/dsa_tests/stack_test.x
x run examples/dsa_tests/queue_test.x
x run examples/dsa_tests/priorityqueue_test.x
x run examples/dsa_tests/trie_test.x
```

### Collections Implementation Status

This checklist covers both what is implemented and what remains. Items added or fixed in the current session are marked **[new]**.

#### Core API styles **[new]** ✅

- [x] OOP instance style — `new Stack()` returns an instance; methods called as `stack.push(x)` (the only style — static calls raise an error, e.g. `'Stack' is a class — construct with 'new Stack()'`)
- [x] Inline import — `import System.utils.Collections.Stack` binds `Stack` directly
- [x] Namespace import — `import System.utils.Collections` then `new Collections.Stack()`
- [x] Full path without import — `new System.utils.Collections.Stack()` always works
- [x] `List` as a built-in alias for `LinkedList` — `new List()` and `new LinkedList()` are identical
- [x] Generic type annotations — `let List<Student> students = new List<Student>()` (hint only, not statically enforced yet)
- [x] Short names globally available — `Stack`, `Queue`, `HashMap`, `LinkedList`, `List`, `PriorityQueue`, `Trie`, `Set` without any import
- [x] Re-importing an already-bound name does not crash — `import System.utils.Collections.Stack` is safe even when `Stack` is already in scope

#### HashMap ✅

- [x] Basic CRUD — `create`, `set`, `get`, `has`, `remove`
- [x] O(1) average-case get/set
- [x] String, number, and boolean key support
- [x] `getOrDefault` — safe access with fallback
- [x] `computeIfAbsent` — lazy initialization
- [x] `computeIfPresent` — conditional update
- [x] Functional operations — `filter`, `map`, `reduce`
- [x] `merge` — combine multiple maps **[fixed: now accepts XCollectionInstance]**
- [x] `putAll` — bulk copy from another map **[fixed: now accepts XCollectionInstance]**
- [x] `keys`, `values`, `entries` views
- [x] `size`, `isEmpty`, `clear`
- [x] Callbacks passed as X functions work correctly **[fixed: list[XFunction] normalized to OverloadedFunction]**

#### LinkedList / List ✅

- [x] OOP dot-call style — `list.add(x)`, `list.getFirst()`, `list.size()` **[new]**
- [x] O(1) insertions at both ends — `addFirst`, `addLast`
- [x] O(1) removals at both ends — `removeFirst`, `removeLast`
- [x] Random access by index — `get(index)`
- [x] Bidirectional access — `getFirst`, `getLast`
- [x] Contains and indexOf
- [x] Reverse in place
- [x] `toArray` conversion
- [x] `clear`
- [x] Create from initial array — `new List([1, 2, 3])`
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly, no `.toArray()` needed

#### Stack ✅

- [x] OOP dot-call style — `stack.push(x)`, `stack.pop()`, `stack.peek()` **[new]**
- [x] O(1) push and pop
- [x] Peek without removal
- [x] `size`, `isEmpty`, `clear`
- [x] `toArray`
- [x] Create from initial array
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly

#### Queue ✅

- [x] OOP dot-call style — `queue.enqueue(x)`, `queue.dequeue()` **[new]**
- [x] O(1) enqueue and dequeue
- [x] Peek without removal
- [x] `size`, `isEmpty`, `clear`
- [x] `toArray`
- [x] Create from initial array
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly

#### PriorityQueue ✅

- [x] OOP dot-call style **[new]**
- [x] Automatic ordering — true binary heap (sift-up on enqueue, sift-down on dequeue)
- [x] Peek at minimum element
- [x] `size`, `isEmpty`, `clear`, `toArray`
- [x] True O(log n) binary heap — the reference uses Python's `heapq`; the port sifts directly (no sort-based enqueue)
- [x] Custom comparator support — `new PriorityQueue((a, b) => a.length - b.length)` re-enters the VM during sift
- [x] Max-heap option — `new PriorityQueue("max")`

#### Trie ✅

- [x] OOP dot-call style **[new]**
- [x] O(k) insert/search (k = word length)
- [x] Exact word search
- [x] Prefix search — `startsWith`
- [x] Get all words
- [x] Remove
- [x] `size`, `isEmpty`, `clear`
- [x] Inline import — `import System.utils.Collections.Trie` **[fixed: no longer crashes on re-declaration]**
- [x] `getWordsWithPrefix(prefix)` — return only words starting with a given prefix
- [ ] Wildcard / regex search

### Known Bugs Fixed This Session

| Bug                                                                                                        | Status                                                                             |
| ---------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Interpreter crashed on startup — `_create_wrapper_class` called `VariableDeclaration` with wrong arg count | ✅ Fixed                                                                           |
| `Stack.create()` / bare short names undefined without import                                               | ✅ Fixed — short names defined globally at startup                                 |
| `import System.utils.Collections.Stack` caused "already declared" error                                    | ✅ Fixed — re-import silently re-binds                                             |
| `new Stack()` returned a raw list, not a callable instance                                                 | ✅ Fixed — returns `XCollectionInstance` with bound methods                        |
| `students.add(x)` style (OOP dot-call) not supported                                                       | ✅ Fixed — `_get_member` dispatches on `XCollectionInstance`                       |
| `HashMap.merge` / `putAll` rejected `XCollectionInstance` args                                             | ✅ Fixed — `_unwrap_collection` normalizes before type check                       |
| `HashMap.computeIfAbsent/filter/map/reduce` rejected X function callbacks                                  | ✅ Fixed — `_normalize_callable` wraps `list[XFunction]` into `OverloadedFunction` |
| `hashmap_test.x` used `typeof` (JS) instead of `typeOf` (X)                                                | ✅ Fixed in test file                                                              |

### Remaining Work (Collections)

- [x] **Iterator protocol** — `for (Student s of students)` iterates the instance directly and the checker types `s` as `Student`
- [x] **True binary heap** for PriorityQueue — sift-up/sift-down, O(log n) enqueue (mirrors the reference's `heapq`)
- [x] **Custom comparator** for PriorityQueue — `new PriorityQueue((a, b) => a.priority - b.priority)`
- [x] **Max-heap** option for PriorityQueue — `new PriorityQueue("max")`
- [x] **Static type enforcement** for generics — type parameters substitute and mismatched arguments are reported
- [ ] **Immutable/frozen variants**
- [ ] **`fromJSON()` reachable from X** for the extended collections (TreeMap/TreeSet/LinkedHashMap/LRUCache) — currently only callable from the Python embedding API
- [ ] **Graph** — adjacency list and matrix representations
- [ ] **BST / AVL / Red-Black tree**
- [ ] **Union-Find (Disjoint Set)**
- [ ] **Bloom Filter**

## Interpreter architecture

The execution pipeline is:

<figure class="diagram">
<svg viewBox="0 0 980 210" role="img" aria-label="Pipeline from command line to evaluator, with diagnostics underneath">
<defs>
<marker id="arrow-a" viewBox="0 0 10 10" refX="9" refY="5"
        markerWidth="7" markerHeight="7" orient="auto-start-reverse">
<path d="M0 0 L10 5 L0 10 Z" fill="currentColor"/>
</marker>
</defs>

<g fill="none" stroke="currentColor" stroke-width="1.5">
<rect x="17" y="36" width="118" height="68" rx="6"/>
<rect x="155" y="36" width="118" height="68" rx="6"/>
<rect x="293" y="36" width="118" height="68" rx="6"/>
<rect x="431" y="36" width="118" height="68" rx="6"/>
<rect x="569" y="36" width="118" height="68" rx="6"/>
<rect x="707" y="36" width="118" height="68" rx="6"/>
<rect x="845" y="36" width="118" height="68" rx="6"/>
<path d="M139 70 H148" marker-end="url(#arrow-a)"/>
<path d="M277 70 H286" marker-end="url(#arrow-a)"/>
<path d="M415 70 H424" marker-end="url(#arrow-a)"/>
<path d="M553 70 H562" marker-end="url(#arrow-a)"/>
<path d="M691 70 H700" marker-end="url(#arrow-a)"/>
<path d="M829 70 H838" marker-end="url(#arrow-a)"/>
<rect x="17" y="152" width="946" height="44" rx="6" stroke-dasharray="6 5"/>
<path d="M76 104 V146" stroke-dasharray="4 4" marker-end="url(#arrow-a)"/>
<path d="M490 104 V146" stroke-dasharray="4 4" marker-end="url(#arrow-a)"/>
</g>

<g text-anchor="middle" fill="currentColor">
<text x="76" y="64" font-size="12.5" font-weight="700">x run app.x</text>
<text x="76" y="84" font-size="10.5" opacity="0.6">cli.py</text>
<text x="214" y="64" font-size="12.5" font-weight="700">Config + env</text>
<text x="214" y="84" font-size="10.5" opacity="0.6">config.py</text>
<text x="352" y="64" font-size="12.5" font-weight="700">Module loader</text>
<text x="352" y="84" font-size="10.5" opacity="0.6">module_loader.py</text>
<text x="490" y="64" font-size="12.5" font-weight="700">Lexer</text>
<text x="490" y="84" font-size="10.5" opacity="0.6">lexer.py</text>
<text x="628" y="64" font-size="12.5" font-weight="700">Parser</text>
<text x="628" y="84" font-size="10.5" opacity="0.6">parser.py</text>
<text x="766" y="64" font-size="12.5" font-weight="700">Type check</text>
<text x="766" y="84" font-size="10.5" opacity="0.6">typecheck/</text>
<text x="904" y="64" font-size="12.5" font-weight="700">Evaluator</text>
<text x="904" y="84" font-size="10.5" opacity="0.6">runtime.py</text>
<text x="904" y="126" font-size="10.5" opacity="0.6">stdout</text>
<text x="490" y="179" font-size="12" opacity="0.75">diagnostics.py &#8212; every stage reports file:line:col; warnings continue, errors exit non-zero</text>
</g>
</svg>
<figcaption>The run pipeline. <code>x check</code> stops at the type check; <code>x fmt</code> reads tokens and writes formatted source.</figcaption>
</figure>

<figure class="diagram">
<svg viewBox="0 0 980 276" role="img" aria-label="Four runtime layers from program AST down to host services">
<defs>
<marker id="arrow-b" viewBox="0 0 10 10" refX="9" refY="5"
        markerWidth="7" markerHeight="7" orient="auto-start-reverse">
<path d="M0 0 L10 5 L0 10 Z" fill="currentColor"/>
</marker>
</defs>

<g fill="none" stroke="currentColor" stroke-width="1.5">
<rect x="90" y="14" width="800" height="54" rx="6"/>
<rect x="90" y="84" width="800" height="54" rx="6"/>
<rect x="90" y="154" width="800" height="54" rx="6"/>
<rect x="90" y="224" width="800" height="54" rx="6"/>
<path d="M490 68 V78" marker-end="url(#arrow-b)"/>
<path d="M490 138 V148" marker-end="url(#arrow-b)"/>
<path d="M490 208 V218" marker-end="url(#arrow-b)"/>
</g>

<g fill="currentColor">
<text x="112" y="36" font-size="13" font-weight="700">Program AST</text>
<text x="868" y="36" font-size="11.5" text-anchor="end" opacity="0.6">parsed once per module &#8212; ast_nodes.py</text>
<text x="112" y="47" font-size="11.5" opacity="0.75">declarations, expressions, statements</text>

<text x="112" y="106" font-size="13" font-weight="700">Evaluator</text>
<text x="868" y="106" font-size="11.5" text-anchor="end" opacity="0.6">runtime.py</text>
<text x="112" y="117" font-size="11.5" opacity="0.75">walks the tree; closures capture the surrounding scope</text>

<text x="112" y="176" font-size="13" font-weight="700">Runtime values</text>
<text x="868" y="176" font-size="11.5" text-anchor="end" opacity="0.6">interpreter/</text>
<text x="112" y="187" font-size="11.5" opacity="0.75">objects, arrays, strings, enums, exceptions</text>

<text x="112" y="246" font-size="13" font-weight="700">Host services</text>
<text x="868" y="246" font-size="11.5" text-anchor="end" opacity="0.6">stdlib, network.py</text>
<text x="112" y="257" font-size="11.5" opacity="0.75">print, Math, System.\*, environment, HTTP, files, threads</text>
</g>
</svg>

<figcaption>What an expression rides down on: each layer only talks to the one below it.</figcaption>
</figure>

Configuration parsing and feature defaults live in `xlang/config.py`; terminal
diagnostics live in `xlang/diagnostics.py`. The AST is defined in
`xlang/ast_nodes.py`; tokenization and grammar parsing
live in `xlang/lexer.py` and `xlang/parser.py`; import resolution lives in
`xlang/module_loader.py`; evaluation and built-ins live in
`xlang/runtime.py`; command handling lives in `xlang/cli.py`.

Runtime scopes are chained `Environment` objects. Namespace and class scopes
are nested environments, allowing qualified access such as `App.Models.User`
and `Container.Item`. Function calls create a new
scope whose parent is the function's defining environment, implementing
lexical name lookup. Class construction allocates an instance, initializes
parent fields before child fields, then selects and invokes the matching
constructor. A derived constructor calls `super(arguments...)` explicitly to
run a parent constructor. `super.method()` resolves to a parent implementation.

Loader-built programs execute with one top-level `Environment` per source
file: the module loader records what each file's imports bind
(`Program.import_bindings`) and the order in which files completed
(`Program.modules`), and the interpreter runs them dependencies-first with
every module environment chained to the builtins. A file's own declarations
and its import bindings land in that file's environment, so two files may
declare the same top-level name without colliding, an imported function
still resolves its own module's helpers through its closure, and sibling
declarations stay private to their file at runtime — the type checker's
per-file visibility and the runtime scope now agree. Programs built by hand
(the REPL) keep the single flat scope.

The Rust VM is single-threaded. Async functions compile like ordinary
functions and run eagerly, `await` unwraps their `Promise` value (marking it
awaited), `Async.delay` sleeps the current thread, and `Thread.start` runs the
worker eagerly and stores its outcome for `join`.
`Lock` tracks holders so `isLocked` and unbalanced `unlock` still behave like
the reference. This is observable compatibility, not a parallelism or
memory-safety model.

## Tests

The test suite lives in two places: unit tests sit beside the modules they
cover (`#[cfg(test)]` under `src/`), and `tests/` holds the integration
suites — `tests/api.rs` exercises the embedding API end to end (run files,
diagnostics, multi-file merge, formatting, JSON encoding), `tests/formatter.rs`
pins the reference formatter's output, and `tests/examples.rs`
golden-parses every program under `examples/`. One command runs everything:

```sh
cargo test --release
```

The release suite currently contains **3,492 tests** (3,488 passing,
4 ignored), including generated expression matrices for numbers, strings,
arrays, nullish/object behaviour, and Math/type operations.

### Continuous integration

`.github/workflows/tests.yml` runs on every push and pull request to
`development` and `main` with three jobs:

- **cargo test**: the full suite above.
- **Playground WebAssembly matches current source**: rebuilds the wasm library with
  `cargo build --release --target wasm32-unknown-unknown --lib` and `cmp`s
  it against the committed `docs-site/xrs.wasm`, then verifies the
  committed binary exposes the worker's C-ABI exports
  (`xrs_execute`, `xrs_format`, …). A stale committed wasm fails the check,
  so the browser playground can never silently run an old interpreter.
- **docs-site JS syntax**: `node --check` over every authored `.js` file,
  skipping the vendored `monaco/` tree.

Docs are deployed separately by `.github/workflows/deploy-docs.yml`.

## Runnable examples

### Queue and language-feature demo

```sh
x run examples/queue_tests.x Alice
```

The project in `examples/queue/` and `examples/queue_tests.x` demonstrates
multi-file grouped imports, a generic queue class, enums, command-line
arguments, iterable loops, `range` loops, `while`, and exception handling. It
runs checks for FIFO order, peek, size, empty state, and dequeue-on-empty.

### File system demo

```sh
x run examples/filesystem_demo.x
```

The demo creates `build/filesystem-demo/notes.txt`, writes and appends text,
reads and lists it, then removes the file and its now-empty directory. The
`build/` directory is ignored by Git.

### Password-protected file vault

```sh
x run examples/file_vault/file_vault.x split archive.tar --pieces 8
x run examples/file_vault/file_vault.x split archive.tar --pieces 8 --shred
x run examples/file_vault/file_vault.x info archive.tar.xvault.json
x run examples/file_vault/file_vault.x merge archive.tar.xvault.json
```

[`examples/file_vault/`](../examples/file_vault/) splits a file or folder into N
encrypted pieces plus an authenticated JSON manifest, then verifies and merges
them back with the same password. It streams through bounded
`readBytes`/`appendBytes` chunks, so multi-gigabyte inputs do not have to fit in
memory, and it encrypts pieces with `System.concurrent.Thread` workers (bounded
by `--workers`). The manifest records the PBKDF2-HMAC-SHA-256 salt/iterations,
the AES-256-CTR nonce, the original name/kind/size, folder entries and empty
directories, per-piece lengths and HMAC tags, and a manifest MAC. Pass
`--shred` to overwrite the original file or folder with random bytes (default
three passes, tune with `--shred-passes`) and unlink it only after the vault is
written; this is best-effort, since copy-on-write, journaling, snapshots, and
SSD wear-levelling can retain old blocks. A wrong password, a missing piece, or
a modified byte fails the merge and removes the partial plaintext. See
[`examples/file_vault/README.md`](../examples/file_vault/README.md) for the
format, the worker model, and security notes.

### HTTP fetch demo

```sh
x run examples/fetch_demo.x
```

The demo awaits `fetch("https://example.com/")` with a custom `userAgent`
and prints the status, content type, and body size. When the network is
unavailable the same program reports the `HttpException` and still runs its
`finally` block — see [HTTP client](#http-client-systemionetworkhttp).

### Object-oriented, rest/spread, async, and threading demos

```sh
x run examples/oop_demo.x
x run examples/rest_spread_demo.x
x run examples/async_demo.x
x run examples/async_eager_demo.x
x run examples/async_batch_pipeline.x
x run examples/thread_demo.x
x run examples/lock_demo.x
x run examples/thread_race_pipeline.x
```

These examples demonstrate `new`, overloaded constructor dispatch, explicit
`super` calls, rest/spread parameters and values, eager async/await and
combinators, serialized `Thread.start` worker handles, and the re-entrant
`System.concurrent.Lock` guard. The two long pipeline examples deliberately
include unsynchronized shared-counter paths that would race in a truly
parallel runtime; the VM is single-threaded, so workers and async bodies run
eagerly and the output is deterministic until real parallelism lands.

The multi-file [payment project](./examples/payment_project/) exercises the
whole object model in one runnable program: an `interface` (`Gateway`), an
`abstract class` (`AbstractPayment` with abstract `makePayment` and concrete
`configurePaymentGateway`), `private` fields holding configuration read from
the project `.env` file, `extends`/`super` constructor chaining,
`virtual`/`override` dispatch, a `static` registry counter, a `final` class,
a custom `Exception` thrown and caught, an `enum` status, and polymorphic
`for ... of` iteration over mixed subclasses:

```sh
x run examples/payment_project/main.x
x check examples/payment_project/main.x
```

Copy `examples/payment_project/.env.example` to
`examples/payment_project/.env` to feed the demo credentials through the
loader; the program runs with safe fallback values either way.

The multi-file [banking platform](./examples/banking_platform/) is a
Java-to-X translation of a Spring-flavoured codebase: a five-level-deep
nested `PlatformConfig` hierarchy built with explicit getters, generic
interfaces (`EventHandler<E, C>`, `ProcessingStage<I, O>`), interface-typed
arrays, a composition-root `TransactionConfiguration` in place of
`@Configuration`, and top-level `async` functions standing in for
`CompletionStage` results. Its README documents every adaptation
(`HashMap` instead of `Map`, underscore-prefixed backing fields where Java
records clash with X's no-field/method-name-clash rule, backtick string
interpolation, and more).

```sh
x run examples/banking_platform/main.x
```

## Feature examples

Runnable feature examples are organized by topic:

```text
examples/
├── aadhar/main.x
├── banking_platform/main.x
├── configuration/configured_args.x
├── control_flow/main.x
├── control_flow/main_file.x
├── decorators/trace.x
├── exceptions/try_catch_finally.x
├── exceptions/try_with_resources.x
├── namespaces/nested_classes.x
├── objects/destructuring.x
├── pattern_matching/match.x
├── settings_types/main.x
└── payment_project/main.x
```

For example:

```sh
x run examples/aadhar/main.x
x run examples/control_flow/main_file.x
x run examples/decorators/trace.x
x run examples/exceptions/try_catch_finally.x
x run examples/exceptions/try_with_resources.x
x run examples/filesystem_async_demo.x
x run examples/namespaces/nested_classes.x
x run examples/objects/destructuring.x
x run examples/pattern_matching/match.x
x run examples/settings_types/main.x
x run examples/payment_project/main.x
x run --profile feature-tour examples/configuration/configured_args.x
```

The [`examples/settings_types/`](./examples/settings_types/) project declares
types in one file, imports them into a second, and uses them from a third — the
X equivalent of a TypeScript `export type`/`export const` settings module. The
shared key type is a union of string literals (`type SettingsKey = "theme" |
"backup_interval_min" | "last_backup_at"`), the defaults object uses the
`object<SettingsKey, string>` form, and the middle file exposes a generic
lookup, `lookup<KeyT, ValueT>(object<KeyT, ValueT> store, KeyT key)`, next to
the concrete settings helpers.

The [`examples/dsa/`](./examples/dsa/README.md) folder contains 20 standalone
algorithm demonstrations grouped by common interview patterns, including
sliding windows, two pointers, binary search, stacks, recursion, matrix
traversal, and string encoding. Each `.x` file can be run independently.

`Object` currently operates on X object literals and dictionaries. Object
literals support identifier/string keys plus integer and float keys
(`{ 200: "a" }`, accessed as `m.200` or `m[200]` — integer and string keys
are distinct), shorthand properties, and spread; computed keys, symbols,
prototypes, getters/setters, and anonymous methods are not implemented.
Destructuring supports nested array/object bindings, defaults
in declarations, rest bindings, and variable-target assignment. It does not yet
support computed property targets or every JavaScript destructuring edge case.
ASI is statement-boundary insertion, not a complete ECMAScript parser rule
engine; semicolons remain necessary in classic `for` headers, and ambiguous
leading `[`/`(` continuations should be explicitly separated.

## Access control, final classes, and error reporting

Access modifiers are enforced by the type checker and the interpreter, not
just recorded as documentation. Members with no access modifier default to
public. Private and protected reads, writes, method lookups, and static
members follow the class rules above. `internal` is rejected because this
prototype does not yet have isolated module boundaries.

`final class` is checked when classes are registered; extending one fails
before `main` runs. Lexer, parser, type, runtime, and TOML configuration
errors use source-aware terminal diagnostics with file, line, column, the
relevant source line, and a caret, and type errors can add `= note:` and
`= help:` lines as shown above. Color is automatic for interactive terminals;
use `--color always`, `--color never`, or `NO_COLOR` to control it.

The following examples are deliberately invalid and demonstrate failure
output (`private_access.x`, `final_class_extension.x`, and `runtime_error.x`
are now rejected as type errors before the program starts):

```sh
x run examples/errors/private_access.x
x run examples/errors/final_class_extension.x
x run examples/errors/runtime_error.x
x check examples/errors/syntax_error.x
x check examples/errors/typed_array.x
```

## DSA examples and computational expressiveness

I’ve tried solving 20 data-structures-and-algorithms problems in X to show how
the language’s functions, loops, conditionals, arrays, objects, recursion, and
mutable state work together on practical problems. The collection includes
the longest substring without repeating characters, Container With Most
Water, and run-length encoding/decoding (`aaab` to `a3b`).

Browse the [DSA examples and pattern guide](./examples/dsa/README.md), then
run an individual problem from the repository root, for example:

```sh
x run examples/dsa/05_longest_unique_substring.x
x run examples/dsa/07_container_most_water.x
x run examples/dsa/20_run_length_codec.x
```

These programs are a hands-on demonstration of X's general-purpose
computational expressiveness and its Turing-completeness goal; the examples
themselves are not a formal proof of Turing completeness. The current Python
interpreter remains subject to practical memory, recursion, and execution-time
limits.

Strings are indexable and expose `.length`. Indexing counts Unicode code
points and accepts non-negative offsets only; a negative or otherwise
out-of-range index reports a runtime error, so the last character is
`text[text.length - 1]`. It does not count grapheme clusters, and this
differs from JavaScript's UTF-16 code-unit indexing for some characters.

## Language features implemented

Implemented and currently demonstrated features:

- [x] `.x` source files, `//` comments, and `/* ... */` comments.
- [x] Primitive literals: integers, floating point numbers, strings, booleans,
      `null`/`Null`, and `undefined`/`Undefined`.
- [x] Multiline backtick template literals with `{expression}` interpolation;
      `print` evaluates any number of arguments and separates their string forms
      with spaces.
- [x] `let` variables, `const` constants, inferred and explicit variable types,
      `int` as an alias for `integer` and `number` as an alias for `float`
      (built-in type spellings are
      case-sensitive; the optional `primitive_aliases` feature makes them
      case-insensitive), array literals/indexing, JavaScript-like
      object literals, array/object destructuring declarations and assignments,
      defaults, rest properties, and object spread.
- [x] `delete(target)` removes an object key _and_ its value, splices out an
      array element (the array gets shorter), or drops a class-instance field.
      It is declared in Python as `Object.delete`, is available unqualified with
      no import, returns `true`, and reports a target that is not there with the
      same error reading it would raise.
- [x] Standalone functions, typed parameters, inferred/explicit return types,
      first-class function references, generic declaration/call syntax (with
      type-parameter substitution and inference at call sites, receiver, `new`,
      and member/field access — `List<string>` in a `List<integer>` slot is a
      type error), and overload resolution by argument count and runtime value
      types. Python-backed collection methods are checked too:
      `List<integer>.add("x")` reports `expected 'integer'`, and map
      `set`/`get` check key and value against `HashMap<K, V>` arguments. Generic
      `object<K, V>` annotations validate dictionary key/value types at runtime.
- [x] `Function`/`function` callback annotations validate function values.
      `interface` declarations support comma- or semicolon-separated fields and
      method signatures, including nested interface types and typed arrays.
      Interface-typed values are checked structurally: `x check` rejects a value
      whose type lacks a compatible method or fields, and the interpreter applies
      the same conformance rules again at runtime. A method must exist with a
      compatible signature and fields must satisfy their declared types.
- [x] Nested named functions in blocks; their declarations bind functions without
      executing their bodies, and the functions can capture surrounding locals.
- [x] Typed rest parameters (`integer ...values`), array/call-argument spread, and
      object-literal spread.
- [x] Classes, nested classes, namespaces, fields, constructors, overloaded constructors, instance methods,
      static fields and methods, `new`, `this`, single inheritance, and explicit
      parent constructor/method calls through `super`.
- [x] Enforced `public`, `protected`, and `private` instance/static members.
      Unmodified properties and methods are public. `protected` members are
      available within their declaring class and derived classes; `private`
      members are restricted to the declaring class. `final class Name` cannot be
      extended.
- [x] Function, class, constructor, and method decorators. The built-in `@trace`
      decorator logs calls/construction; custom decorators can transform a
      function or class by returning the target they receive. The accepted forms
      and how to write your own are documented in
      [Decorators](#decorators).
- [x] Enums with implicit ordinal values, valid at module, class, function, and
      nested block scope.
- [x] Arithmetic, comparison, equality, logical, assignment, and increment/
      decrement operators.
- [x] Ternary conditional expressions, null-safe optional chaining for member
      access (`?.`), calls (`?.()`), and indexing (`?[index]`), and `??` nullish
      coalescing (`a ?? b` evaluates to `a` unless it is `null`/`undefined`, in
      which case it evaluates to `b`; mixing `??` with `&&`/`||` without
      parentheses is rejected, matching JavaScript).
- [x] `if`/`else`, `while`, `do ... while`, classic `for`, `for ... in`, `for ...
      of`, `break`, `continue`, and end-exclusive `range(start, end, step)`.
      `for (T item of collection)` iterates arrays, strings, `range`, and the
      collection classes (List, Stack, Queue, Set, and HashMap's keys) directly —
      no `.toArray()` needed — and the checker infers the element type
      (`for (Student s of students)` types `s` as `Student`).
- [x] Rust-inspired `match` expressions with wildcard, binding, literal, enum,
      array/object destructuring, alternatives, guards, and rest patterns.
- [x] Arrow functions (`let double = (value) => value * 2;`), `switch`
      statements, record type aliases (`type Point = record { int x; int y; };`),
      string-literal union type aliases (`type SettingsKey = "theme" | "backup";`)
      with value checking, the TypeScript-style colon annotation
      (`let n: integer = 1;`), array `.push(...)`, bulk `export { ... };` lists,
      and typed `input()` validation when `enhanced_input` is enabled.
- [x] `try`/`catch`/`finally` and `throw`.
- [x] Automatic statement terminators at line breaks, closing braces, and EOF.
- [x] JavaScript-like `==` coercion for supported primitive values and strict
      `===` type/reference comparison. Enum members compare only within the same
      enum.
- [x] A compact `Object` helper namespace: `keys`, `values`, `entries`, `assign`,
      and `hasOwn`.
- [x] `async` functions and `await` (`Promise` values with `<Pending>`/`<Awaited>`
      display), `Async.delay`/`all`/`race`/`allSettled`/`any`, `for await (...)`,
      serialized `Thread.start`
      worker handles (`join`/`isAlive`), and re-entrant `System.concurrent.Lock`
      handles (`lock`/`tryLock`/`unlock`/`isLocked`).
- [x] Program arguments through `args`, plus the `print`, `range`, and `Exception`
      built-ins, and the `typeOf` runtime type helper.
- [x] Project-relative named imports, grouped imports, wildcard imports,
      import aliases, and calling an imported function from the import itself.
- [x] The `System.io` modules (Console, FileSystem, and the awaitable
      `Network.http` `fetch`), `System.process.Environment`, `System.concurrent`, and
      `System.utils` described below.
- [x] Fully-qualified catch types over importable `System.Throwable...`
      exception paths, and `JSON.stringify`-style `System.utils.JSON.toJSON`.

The interpreter executes code dynamically. `x run` applies the ported
pre-execution checks first: the conservative static type pass in
`src/type_checker.rs` rejects definite annotation/initializer, return,
assignment, and call-argument mismatches, and checks object literals
against `object<K, V>` maps and interface shapes (one-argument `Object<T>`
is the single-object shape `T`), while `strict_typing` requires explicit
annotations.
When that static pass is skipped (the bare library API, or a checker
gap), the VM validates declaration and argument annotations at runtime
(`check_runtime_type` in `src/vm.rs`), including typed-array element
checks and static-field assignments; disabling `type_checker` disables
both passes.
The reference's full checker (generic classes, definite assignment,
overloads) is not ported yet, so `x check` remains a lex/parse check and
`x run` can still accept type errors the reference would reject. Runtime
failures still stop execution at the point of failure.

### Diagnostics

Lexical errors identify invalid characters (for example,
`Unexpected character '$'`). Syntax errors identify tokens that cannot appear
in the current grammar position (for example,
`Unexpected token ')'; expected an expression`). The CLI prints each
recoverable source diagnostic with its own file location and excerpt, then
exits unsuccessfully without running the program.

Run `x check examples/errors/syntax_error.x` to see an unexpected-token
diagnostic. The invalid `;` after `=` is a valid character, but it is not a
valid expression token; by contrast, a character such as `$` is reported by
the lexer as an unexpected character. Contextual keywords are checked the
same way: a `return` outside any function body (for example at the top level
or inside a top-level loop) is a parse error —
`'return' is only valid inside a function` — in the same family as
`'await' is only valid inside an async function`.

Type errors use the same rustc-style block, with optional `= note:` and
`= help:` follow-up lines. Run `x check examples/errors/typed_array.x` to
see a note:

```text
error: Cannot assign '(integer|string)[]' to 'values' of type 'integer[]'
 --> examples/errors/typed_array.x:2:5
  |
2 |     let integer[] values = [1, 2, "name"];
  |     ^ Cannot assign '(integer|string)[]' to 'values' of type 'integer[]'
  = note: expected `integer[]`, found `(integer|string)[]`
x: found 1 type error(s)
```

and `x check examples/test/test_interface.x` to see a help:

```text
error: Class 'Animal' does not implement 'getGender()' from interface 'Person'
 --> examples/test/test_interface.x:5:1
  |
5 | class Animal implements Person{
  | ^ Class 'Animal' does not implement 'getGender()' from interface 'Person'
  = help: implement `string getGender()` on class `Animal`
x: found 1 type error(s)
```

When the target is an interface or a record annotation, the notes name
exactly what does not line up instead of only showing the two types: each
missing member is listed (``= note: missing required member `age: integer` ``,
``= note: missing required method `greet()` ``) and each mismatched one
(``member `name`: expected `string`, found `integer` ``). This applies to
returns, variable initialisers, and call arguments alike.

`x check` and `x run` report a type error identically, block for block, and
one run can report several errors at once:
`x check examples/test/test_multiple_errors.x` prints two independent
blocks — each with its own header, location, excerpt, and caret — followed
by the single line `x: found 2 type error(s)`. The excerpt is dropped by
`--no-context` (the location and hints stay), and `--color always`,
`--color never`, or `NO_COLOR` control whether the block carries ANSI
colours.

## Security

X is a local scripting language: an X program can do anything the user
running it can do (read and write files through `System.io.FileSystem`, make
network requests, spawn threads). Treat running untrusted X code like running
an untrusted binary — use the browser playground (WebAssembly sandbox: no
`FileSystem`, no network, no OS threads are compiled into `xrs.wasm`) or a
container for untrusted input. Within that model the interpreter itself is
hardened, and the test suite pins each property:

- **No escape into the host runtime.** There is no `eval`, `exec`,
  `compile`, `Function` constructor, `open`, `globals`, `getattr`, or
  `__import__` — every Python entry point is `Name ... is not defined`.
  Dunder access (`().__class__`, `"x".__class__`, `o.__dict__`) is rejected
  by the parser or member resolution; tuple literals do not parse.
- **Import sandbox.** Imports resolve only to `.x` files inside the project;
  `import os`, `import subprocess`, absolute paths (`/etc/passwd`), and
  parent traversal (`../../secret`) are parse errors or "source file does
  not exist" errors.
- **No interpreter internals in output.** Printing functions, builtins,
  handles, or promises yields stable tokens (`[function greet]`, `[Lock]`,
  `[ThreadHandle]`, `[Promise]`) — never Python `repr`s with memory
  addresses or internal method names.
- **Resource limits fail cleanly.** Deep recursion, over-long strings
  (`MAX_STRING_LENGTH`), and over-deep source nesting raise X errors
  ("the program nests too deeply") rather than Python tracebacks. JSON
  input is depth-capped (`MAX_JSON_PARSE_DEPTH`, 500) at every entry
  point — `JSON.parse`, `response.json()`, and `fromJSON`/`from_json` —
  so hostile documents are rejected deterministically regardless of the
  host's stack or Python version; `Math.pow` overflow reports
  `math range error`; `sleep`/`tryLock` durations must be finite
  (`inf`/`NaN` are rejected).
- **Injection surfaces.** Null bytes cannot enter string or template
  literals — the `\0` escape is a parse error and a raw null byte in source
  is rejected by the lexer; `\r\n` inside strings stays data; exception
  messages and stack displays are X-level (no Python frames leak).
- **Equality.** `==` is JavaScript-loose (`1 == "1"`, `0 == ""` are `true`)
  — security-sensitive checks (tokens, roles, input validation) must use
  `===`, which also rejects `null === undefined`.

## Milestones

Development runs as two milestones. Milestone 1 has landed, so every item
under it is ticked; Milestone 2 stays unticked until it ships.

- [x] **Milestone 1 — production-grade hardening**
  - [x] Per-file module scopes: every source file executes with its own
    top-level environment, so imports expose exactly what they name
  - [x] `parseFloat`, `parseInt`, and `JSON.parse` builtins
  - [x] `typeOf` reports `function` for class and interface values
  - [x] `??` nullish coalescing
  - [x] Nullable (`string?`) and union (`A | B`) types
  - [x] `System.concurrent.Lock` reentrant mutex
  - [x] TypeScript-style `Promise<T>` async/await — no `Promise`
    constructor, no `.then`/`.catch`
  - [x] Generic type-parameter enforcement
  - [x] `for ... of` over collections with element-type inference
  - [x] Security hardening (lexer, printing, durations, literals) —
    covered by the Rust test suite
  - [x] The showcase passes `x check --feature strict_typing=on`
  - [x] Editor completions and hovers for every new feature, in the VS Code
    server and the playground catalog
  - [x] The `examples/aadhar/` try-with-resources CSV generator
  - [x] Documentation, changelog, and a rebuilt WebAssembly wheel for the
    playground
- [ ] **Milestone 2 — self-hosting: bootstrap X in itself**

Possible later directions — may or may not happen, nothing here is
committed:

- **`x-server`: an HTTP/QUIC server written in X**
- **Native Rust core** (bytecode VM later): replace the Python host so X
  runs without Python installed

## Current limitations

The specification includes features beyond this prototype. These are the
remaining implementation goals and documented constraints:

### Language / Compiler

- [ ] Native or bytecode compilation — `build` validates syntax, imports, and
      types, then reports that no executable was produced
- [ ] Automatic type narrowing — `if (x == null)` does not yet refine the
      type of `x` inside the branch (use `??`, `?.`, or an explicit annotation)
- [ ] Inline `record{...}` annotations are checked structurally rather than
      nominally (named `type X = record {...}` aliases are nominal)
- Interfaces have no TypeScript-style index signatures — a TS-style
      `[key: number]: IParticipant` member reports `Expected a name`; declare
      the map as an alias over the builtin instead:
      `type Participants = object<integer, IParticipant>`
- [ ] True parallel threads, atomics, thread-safe collection wrappers, and
      task cancellation — `Thread.start`, `Lock`, and `Promise<T>` async
      exist, but workers run serially and there are no lock-free primitives or
      `AbortController`-style cancellation yet
- [ ] A broader standard library beyond the built-ins documented here

### Collections (see full list in [Collections Implementation Status](#collections-implementation-status))

- [x] True O(log n) binary heap for PriorityQueue
- [x] Custom comparator and max-heap for PriorityQueue
- [ ] TreeMap/TreeSet, LinkedHashMap, LRU Cache
- [ ] Thread-safe collection wrappers
- [ ] Serialization round-trip (`toJSON` / `fromJSON`)

### Known correctness edges

- `&&` and `||` always produce a boolean (`0 || "x"` is `true`, not `"x"`),
  unlike JavaScript's operand-returning operators — conditions themselves do
  accept truthy values (see the documentation site's truthiness table)
- `/` performs floating-point division — code needing an integer index must ensure the calculation is integral
- String indexing counts Unicode code points, not grapheme clusters or UTF-16 code units
- Parser recovery reports multiple recoverable errors but malformed constructs can prevent discovery of later errors; runtime failures stop at the first failure
- Recursive algorithms (flood fill, deep trees) can hit Python's default recursion limit on large inputs
- The run-length codec example is intended for letter-only input, not a general-purpose escaping format

### Fixed: `import B.greet` no longer exposes the whole module scope

**Status:** fixed. A member import (`import lib.greet`) now binds only the
declaration it names. Sibling declarations of the imported module are no
longer visible in the importing file; using one is a type error that suggests
the exact import line to add:

```text
$ x check app.x
error: Name 'Marker' is not defined in this module
 --> app.x:3:1
  |
3 | interface Marker {
  | ^ Name 'Marker' is not defined in this module
  |
  = help: add `import lib.Marker`
```

Whole-module (`import lib`), grouped (`import lib.{A, B as C}`), alias
(`import lib.A as X`), and wildcard (`import lib.*`) imports behave as
before: they expose exactly what they name. Enum and interface names imported
by any form are types, not values — `print(Gender)` reports
`Enum 'Gender' is a type, not a value`, while `typeOf(Gender)` and
`Gender.MALE` are accepted.

The runtime now agrees with the checker: every source file executes with its
own top-level environment (see
[Interpreter architecture](#interpreter-architecture)), so sibling
declarations are invisible across files at runtime too — calling an
unimported helper raises `Name 'greet' is not defined` instead of silently
working. Because bindings no longer land in one shared global scope, two
files may declare the same top-level name: `examples/main.x` and each module
it imports can have their own `interface Serializable` with no
`'Serializable' is already declared` crash. Helpers used by an imported
function still resolve through that function's defining module, so isolation
never breaks a module's own private state.

Historical note: this used to be an open limitation — the loader flattened
every imported module's declarations into the importer, so `import
main_tests.greet` also pulled in `main_tests`' interfaces, classes, and
helpers, colliding with any same-named local declaration. The first fix
recorded per-module visibility in the loader and enforced it in the checker;
the runtime side was completed afterwards by executing each file in its own
environment (`Program.modules`, `Program.import_bindings`) instead of
hoisting everything into one shared scope. Re-importing a module now simply
re-binds it in place of raising.

The detailed syntax proposal is in [Draft.md](./Draft.md). Where the interpreter
behavior is narrower than that draft, this README describes what can currently
be relied upon.

## Editor support (VS Code)

A bundled extension in [`vscode-xlang/`](./vscode-xlang/) provides syntax
highlighting, diagnostics, completions (including auto-import edits), hover,
go-to-definition, Find All References, and import quick fixes for `.x` files. It is installed as `xlang.xlang@0.1.7` and
activates automatically when you open any `.x` file — no manual step, and
nothing to re-do after a reboot. Reload the VS Code window after upgrading so
the bundled `xlsp` binary is restarted. For the full architecture — the
historical Python/pygls server, the current Rust `xlsp` request pipeline,
feature parity, and the migration map — see
[VS Code extension architecture](?page=about/vscode-extension.md).

Editor diagnostics come from the Rust `xlsp` server (`src/lsp/`): lexer and
parser errors always show, compiler errors show on a clean parse, and the
conservative `src/type_checker.rs` pass runs when
`xlang.enableTypeChecking` is on, and `strict_typing` runs when
`xlang.strictTyping` is also on. Settings are explicit editor overrides on top
of the nearest `x.toml`; a removed VS Code setting clears its override.
Completion offers
exported names from sibling modules, and accepting one (or a quick fix that
adds an import) can insert the `import` statement automatically. Diagnostics
remain single-file; only definition and member completion follow direct
imports.

Go-to-definition (Ctrl+Click / F12) resolves functions, methods,
constructors, parameters, fields, variables and enum members inside the
current file, not just type names, and crosses direct `import` statements:
Ctrl+Click on an imported interface jumps to its `export interface` line in
the declaring file. Find All References lists every whole-word use of the
clicked name in the current document.

See **[`vscode-xlang/README.md`](./vscode-xlang/README.md)** for the full
report: architecture, every defect that was fixed, what was installed where,
how to rebuild it, and the current limitations (definition/member completion
follow one direct import but do no scope analysis; Find All References is
single-file and word-based).
