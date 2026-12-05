# How this site is built

This page documents the site you are reading: how a plain `README.md` in the
repository becomes a rendered static webpage, what the shell does, and what
rules the content follows.

## The files

Everything lives in `docs-site/` and uses no frameworks, no build step, and
no dependencies.

| File | Role |
| --- | --- |
| `index.html` | The fixed shell: top bar (**Docs** · **Changelog** · **Playground**; the active item is highlighted), sidebar, content area, table of contents, script tags. Never changes when content changes. The playground shell (`playground.html`) only links **Docs** in its top bar. |
| `README.md` | The content source. This is a copy of the repository README, extended for the website. Editing this file is all a documentation writer does. |
| `markdown.js` | Fetches the markdown, parses it to HTML (code spans follow CommonMark backtick-run rules), builds the sidebar navigation. |
| `script.js` | Everything the page does after render: theme, mobile menu, table of contents, scroll spy, syntax highlighting, copy buttons. |
| `styles.css` | All styling, light and dark themes, responsive layout. |
| `about/` | Extra pages like this one (how-it-works, vscode-extension, project-ideas, changelog), each a plain markdown file. |
| `playground.html` | The interactive playground (editor + output). Separate shell from the docs pages. |
| `playground/` | Playground assets: Web Worker (`worker.js`), Monaco runtime (`monaco/`), vendored Xterm.js runtime (`xterm/`), X completions, and examples. |
| `xrs.wasm` | The Rust `x-lang` crate (lexer → parser → compiler → VM) compiled to WebAssembly; the worker instantiates it and calls its C-ABI exports. Rebuild with `cargo build --release --target wasm32-unknown-unknown --lib`, then copy `target/wasm32-unknown-unknown/release/x_lang.wasm` here. |

## From README.md to the page

There is no compilation. A browser loads `index.html`, the two scripts run,
and the page assembles itself:

1. `script.js` boots on `DOMContentLoaded`: theme from `localStorage`,
   mobile-menu wiring.
2. `markdown.js` fetches `README.md` (cache disabled, so edits show up on
   reload). Over `file://` this fetch fails and the shell shows the
   "Could not load README.md" box — the site must be served over HTTP.
3. The block parser turns markdown into HTML: headings get slugged ids
   (`Switch statements` → `#switch-statements`), fenced code becomes labelled
   `.code-block` cards, `output` fences become `.output` boxes, plus tables,
   lists, quotes, horizontal rules, and paragraphs with inline formatting.
4. Raw `<svg>` and `<figure>` blocks pass through untouched, which is how the
   architecture diagrams inside the README render as vector graphics.
5. HTML comments are consumed silently — that is how the
   `<!-- verify: skip -->` markers next to some examples stay invisible.
6. The parsed HTML is injected into `#doc-view`.
7. The sidebar is built from the page's `h2` headings (groups) and `h3`
   headings (children). The right-hand "On this page" list comes from the
   same headings.
8. `script.js` refreshes: syntax highlighting wraps `x` code in token spans,
   copy buttons attach to every code card, an `IntersectionObserver` drives
   the scroll spy that highlights the current section in both menus.

## Markdown conventions the parser understands

- ```` ```x file.x ```` — an X example. The label after the language becomes
  the card title.
- ```` ```output ```` — the verified stdout of the example right above it.
  Rendered as a distinct "Output" box.
- ```` ```sh ```` — a shell command.
- Ordinary fenced blocks (`text`, `markdown`, ...) render as labelled code
  cards.
- Tables, nested lists, blockquotes, `---` rules, and `**bold**` / `*em*` /
  `` `code` `` / `[links](...)` inline. A code span closes on an equal run of
  backticks, so ``add `import X` `` keeps its inner backticks (and a literal
  backtick pair like `` ```x file.x `` works too).
- Links to `?page=about/...` switch to another page; links starting with
  `../` or `./` resolve one directory up from `docs-site/`, which is how
  repository paths like `../examples/hello.x` work.

## Verified examples

Every `x` code block in the main README is followed by an `output` block
containing what the interpreter actually printed — each pair was executed
with `x run` and the captured stdout was pasted underneath, so the output
can never drift from the code. Blocks that cannot run standalone (multi-file
import demos, declaration-only snippets) carry a `<!-- verify: skip -->`
marker on the line before the fence; the marker hides the comment from
readers but tells the checker to leave the block alone.

To check an example yourself, copy it to a file and run:

```sh
x run example.x
```

## Running the site locally

From the repository root:

```sh
python3 -m http.server 8080
```

Then open the docs at `http://127.0.0.1:8080/docs-site/` and the playground at
`http://127.0.0.1:8080/docs-site/playground.html`. Any static file server
works; nothing has to be built first. The playground in particular needs a real
HTTP origin (its module worker and `xrs.wasm` `fetch` do not work from
`file://`).

## Publishing

`.github/workflows/deploy-docs.yml` publishes `docs-site/` to GitHub Pages on
pushes to `main`/`development` (and on manual dispatch). It uploads the folder
as the Pages **artifact** — the branch-based picker only offers `/ (root)` or
`/docs`, so a folder named `docs-site/` is not selectable there. Select
**Settings → Pages → Source = GitHub Actions** once. `docs-site/.nojekyll` keeps
Pages from running Jekyll over the vendored assets.

## The playground

`playground.html` is the interactive editor linked from the top bar and the
docs intro. It is still dependency-free HTML/CSS/JS, with **vendored**
Monaco (no CDN at runtime):

1. The page spawns an **ES-module** Web Worker (`playground/worker.js` with
   `{ type: "module" }`) so a runaway program can be terminated without
   freezing the tab.
2. The worker `fetch`es **`xrs.wasm`** — this repository's Rust
   lexer/parser/compiler/VM (`src/`) built as a WebAssembly library — and
   instantiates it with `WebAssembly.instantiate`. It verifies the C-ABI
   exports (`xrs_alloc`, `xrs_set_config`, `xrs_execute`, `xrs_check`,
   `xrs_format`, …) before reporting
   ready. After changing anything under `src/`:

   ```sh
   cargo build --release --target wasm32-unknown-unknown --lib
   cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm
   ```

   The worker fetches the binary with `cache: "no-store"`, so a reload
   after a rebuild always runs the new interpreter.
3. **Run** (or Ctrl+Enter) posts the editor’s files **and the Config
   panel’s `x.playground.toml` text** to the worker, which stages the files
   through `xrs_add_file`/`xrs_set_entry`, hands the configuration text
   to `xrs_set_config`, and calls `xrs_execute`. The result is JSON from
   `x_lang::api::run_files_with_config` (`src/api.rs`): printed lines, typed errors
   with line/file/column, `notes`/`helps` follow-ups and the caret’s end
   span (`endLine`/`endColumn`), and a duration measured in the worker.
   `playground.js` builds each error as ANSI text, mirroring the CLI’s
   `render_block` (`src/main.rs`) character for character: a rustc-style
   block with the `-->` location, the offending source line, a `^^^`
   caret, and `= note:` / `= help:` lines — **coloured the way the CLI
   colours a TTY**: bold red `error` label and caret run, bold blue
   `-->`/`|` gutter, bold cyan line number, red trailing message, cyan
   `= note:` and green `= help:` (contrast-checked ≥ 4.5:1 on the
   terminal background in both themes). Configuration follows the
   CLI’s loader (`config::config_from_str` in `src/config.rs`, compiled
   into the wasm — no filesystem on the browser side): disabled
   `[features]` are enforced while the staged files are parsed
   (`Language feature '…' is disabled in x.toml`), a malformed document
   is refused and reported in the output terminal pointing at
   `x.toml:line:col`, and `strict_typing = true` runs the enforcement
   pass (`src/strict_typing.rs`, the port of the reference’s
   `_check_strict_typing` walk) before compilation — the same messages,
   spans, `= help:` lines and `found N type error(s)` footer the CLI
   prints. With `type_checker` on (the default), `src/type_checker.rs`
   also runs a conservative pass over initializers, returns, assignments,
   and call arguments, so definite mismatches fail before execution. The Config dialog is a **modal** with a **Preset picker**
   (Default / Strict typing / All feature gates off) and **Save** /
   **Cancel** buttons around the full `x.playground.toml` textarea;
   Save persists the document under `x-playground-config`, Cancel (or
   `Esc` / backdrop click) reverts unsaved edits, and the saved text
   travels with the next run. Saving reports `Config saved — …` in the
   toolbar status, and `strict_typing = true` is echoed as “strict typing
   on” so it is obvious the run will enforce it. While the toolbar status
   is busy (e.g. `Loading WebAssembly runtime…`) it shows a small **CSS
   ring spinner** with a whitish head, vertically centred with the text in
   both themes. The topbar grows and wraps instead of clipping its dense
   toolbar on narrow windows; below 820px a dismissible dialog recommends
   widening the window (the stacked layout still works via “Continue
   anyway”). A 15s
   timeout restarts the worker if the program hangs. **Format** (Ctrl+S)
   calls `xrs_format`, which runs the Rust formatter
   (`src/formatter.rs` — a faithful port of the reference token-stream
   printer) and returns the canonical source; on a lex or parse error it
   returns the original source plus a `line, column` message instead.
   Up to five files are supported; the entry is the file named `main.x`
   when present, otherwise the first file (any file name works), it runs
   in full, and the others contribute their declarations to the same
   program (see the README’s playground section for the exact merge rules). Fatal infrastructure failures (WASM boot, worker
   crash) render in the
   **fatal bar** under the output pane — a heavier, accent-edged red
   strip labelled `Fatal —`. Plain output and program errors are both
   rendered by a **vendored Xterm.js terminal** (`@xterm/xterm` 6.0.0 +
   `@xterm/addon-fit` 0.11.0 under `playground/xterm/`) with scrollback,
   selection/copy and the docs light/dark palette; a run clears the
   terminal, writes the program output, then appends the rustc-style
   diagnostics as ANSI text so they can be selected and copied with the
   rest of the output.
   The same terminal is an interactive `x>` prompt. `playground.js` keeps
   a command buffer, history, a wide blinking block cursor, and dim inline
   completion;
   Enter submits, Up/Down recall commands, Tab accepts a suggestion or lists
   ambiguous matches, and Ctrl+C terminates the worker. `x help`,
   `x --version`, `x <file>`, `x run`, `x check`, `x format`, `x repl`,
   `x test`, and `x watch` are handled locally or forwarded to the worker.
   `x check` calls the parse-only `xrs_check` export (which uses
   `x_lang::api::check_files` and never compiles/runs); `x format` reuses
   `xrs_format`; `x repl` checks each entry, keeps incomplete blocks on a
   `...` continuation prompt, accumulates a `repl.x` session and reruns it
   eagerly (`.exit` / `exit` / Ctrl+D or Ctrl+Z leaves); `x watch` debounces editor
   changes and re-runs the watched file. Unknown commands print `command not found`. UI **Run** and
   **Format** remain available and return to the prompt when finished.
4. The editor is **Monaco** (VS Code’s editor core), vendored under
   `playground/monaco/` with the AMD loader — no CDN. An X Monarch
   tokenizer + language configuration provide highlighting, colourised
   matching bracket pairs, and auto-close; inside backtick templates the
   `{expression}` interpolations are re-tokenized as normal X code
   (nested braces/templates work, and `{{` / `}}` stay literal text).
   Completions (Ctrl+Space / after `.`) use `playground/completions.js`
   plus simple type inference (`inferVarType`), declared-name/member
   scan (`collectDeclarations`), and annotation-shape resolution in
   `playground.js` — enum members, class/interface fields, and
   object-literal keys complete after `.`, drawing on every open file so
   imported types work too. Object/interface literals are shape-aware:
   a `UserDetails` return offers its fields, `gender: ` offers
   `Gender.MALE`/`Gender.FEMALE`, two-argument map literals offer their value
   shape while one-argument `Object<T>` completes the single-object shape
   `T`, string members cover the full runtime catalog, and a variable
   initialised from a function call uses the declared return type (including
   after `await`). Interface-body type positions put user-declared types
   first, including when fields are separated by semicolons. Ctrl/Cmd+click
   and F12 go to definitions of functions, types, variables, and parameters
   across every open file through a Monaco definition provider. Inside
   `let { | } = person` (and assignment patterns) the target's object or
   class field names are suggested, and a 2+ character `im` prefix ranks
   `import` above `implements`. Namespaces are
   scanned with their bodies: `Ns.` offers the namespace's declared
   members (also via dotted imports, `as` aliases, and nested `A.B.`
   chains). The plain and type-position pools (after `:`, `extends`,
   `implements`, in parameter annotations) also scan every open file —
   cross-file types, functions, imports, and variables complete in
   whichever file you type.    Inside an
   `import` statement the path itself completes (`importCompletions`):
   other open file names first (sort order `0…`), then `System` and the
   static `System.…` paths (`System.io`, `System.utils.Math`,
   `System.concurrent.Lock`, … — `System.io.FileSystem` is omitted
   because the wasm build compiles it out), then the target file's
   exports plus `*` last (`~~~`). Known catalog names without a local
   declaration (`Console.`, `Math.`, `Stack.`) resolve straight to
   their member lists (also for partial members such as
   `Math.Inf` → `Math.Infinity`), and `System.` chains walk the member
   catalog at any depth (`System.io.Console.` → `print`, `input`).
   Typing `Math` offers the module; accepting it auto-inserts
   `import System.utils.Math` when that import is missing.
   A **? Shortcuts** button in the editor pane header opens a plain
   DOM/CSS **Help** modal (same backdrop/dialog pattern as Config) that
   lists Ctrl/Cmd+Enter, Ctrl/Cmd+S, Ctrl/Cmd+Space, Ctrl/Cmd+click, F12,
   and Esc; it closes with ×, Esc, or a backdrop click and returns focus
   to the button. A fullscreen button at the far right of the file bar and
   the Output header maximises either pane; the choice persists in
   `localStorage` (`x-playground-fullscreen`) and Escape restores the
   split view. Up to five files live as Monaco models under a virtual
   `playground/` folder; the splitter between panes is draggable. Error
   lines use Monaco markers (squiggles).

See the main README section
[Browser playground (WebAssembly)](../README.md) for the full technology
stack and how interpreter edits are republished to WASM.

Sandbox notes: there is no network, OS-thread, or host-filesystem support
inside the
WebAssembly build, so `System.io.Network`, thread demos, and
`System.io.FileSystem` will not run in the browser (`FileSystem` is
compiled out of `xrs.wasm` entirely — import it and you get the usual
`has no member` error). `System.utils.Crypto` is host-only for the same
reason: it backs the CLI file-vault example and uses `/dev/urandom`, so it
is not part of the browser binary.

## Editing rules

- Content changes = edit `docs-site/README.md` (or a file in
  `docs-site/about/`). Reload the page and the site follows.
- `index.html`, `markdown.js`, `script.js`, and `styles.css` are the shell.
  They only change when the behaviour of the site itself changes.
- Keep examples honest: run them, paste the real output underneath.
- **Documentation is part of the change.** Feature additions, bug fixes,
  architecture changes, and other user-visible work must update the
  concerned README (and its parent README) in the same change — see
  `AGENTS.md` at the repository root for the full mapping.
- User-visible changes should also get a bullet under **Unreleased** in
  [Changelog and release notes](?page=about/changelog.md).

## Extra pages and the ?page= parameter

The shell renders one markdown file at a time. The main page always uses
`README.md`. Any other page inside `docs-site/` is selected with a query
parameter:

| URL | Renders |
| --- | --- |
| `/docs-site/` | `docs-site/README.md` |
| `/docs-site/?page=about/how-it-works.md` | `docs-site/about/how-it-works.md` |
| `/docs-site/?page=about/vscode-extension.md` | `docs-site/about/vscode-extension.md` |
| `/docs-site/?page=about/project-ideas.md` | `docs-site/about/project-ideas.md` |
| `/docs-site/?page=about/changelog.md` | `docs-site/about/changelog.md` |

Only names matching `about/<file>.md` style paths are accepted (no `..`, no
outside files). On an extra page the sidebar lists that page's own headings,
the top bar title becomes the page's `h1`, and the first sidebar entry links
back to the main documentation.

## Project ideas

The goals and future ideas for this documentation project are on their own
page: [Project ideas](?page=about/project-ideas.md).
