# Agent instructions — X language

This repository is the X language prototype: a Rust compiler + bytecode VM
(`src/`, crate `x-lang`, CLI binary `xrs`), examples, and a static docs site
(`docs-site/`) with a browser playground that runs the same implementation
compiled to WebAssembly (`xrs.wasm`).

## Privacy and fabricated details

The user may fabricate or alter personal details — account names, repository
names, URLs, hostnames, tokens in logs — purely to protect their privacy.
Treat user-supplied identifiers as illustrative: a mismatch between what they
say and what you can observe is expected, not something to "correct". Do not
go hunting for the user's real accounts or identity to reconcile it; take the
details they give at face value and work with those.

Never access, collect, infer, or expose the user's personal data. Do not look
up personal accounts, profiles, emails, or other identifying information. If a
task genuinely needs personal data, ask for explicit permission first and use
only what the user provides.

## Always verify interpreter changes

Two checks are **mandatory whenever anything under `src/` changes** — treat a
change without them as unfinished:

1. **Run the full test suite.** Do not run only a subset while iterating and
   stop there; before you call the change done, run
   `cargo test --release` and confirm no *new* failures.
2. **Recompile the WebAssembly playground binary.** The docs-site playground
   ships `docs-site/xrs.wasm`, so it goes stale the moment `src/` changes.
   Rebuild it with:

   ```sh
   cargo build --release --target wasm32-unknown-unknown --lib
   cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm
   ```

   CI's **playground WASM freshness** job `cmp`s a fresh build against the
   committed file (release builds are byte-reproducible for the toolchain
   pinned in `rust-toolchain.toml`) and also verifies the worker's C-ABI
   exports. A stale `xrs.wasm` means the browser playground runs old code.

## Documentation is part of the change

**Every meaningful code change must leave the documentation correct.** If you
skip this, the change is incomplete.

Update docs in the same change (commit / session) as the code for:

| Kind of change | Update at least |
| --- | --- |
| Feature addition | Parent README section + any related sub-README |
| Bug fix that changes user-visible behaviour | The section that described the old behaviour |
| Architecture / pipeline change | The architecture section of the relevant README |
| New CLI flag, config key, or script | CLI / configuration section of `docs-site/README.md` |
| Playground / WASM / docs-site change | `docs-site/README.md` **and** `docs-site/about/how-it-works.md` |
| New file under `docs-site/about/` | Link from the main docs page + how-it-works table if relevant |
| Public API of `x_lang::api` | The playground tech table / worker notes |
| New example that is meant to be published | Nearby prose in `docs-site/README.md` |

### Which file?

1. **Language / interpreter (`src/`, `Cargo.toml`)** →
   - User-facing: `docs-site/README.md` (and root `README.md` if it still
     documents the same topic).
   - Build/packaging notes: `docs-site/README.md` “Browser playground”.
2. **Playground (`docs-site/playground*`)** →
   - `docs-site/README.md` → “Browser playground (WebAssembly)”.
   - `docs-site/about/how-it-works.md` → “The playground”.
3. **Docs site shell (`index.html`, `markdown.js`, `script.js`, `styles.css`)** →
   - `docs-site/about/how-it-works.md` (file table + behaviour).
4. **Examples / tests / DSA library** →
   - Root `README.md` or the matching sub-README
     (`examples/*/README.md`, `DSA_LIBRARY.md`, `LANGUAGE_FEATURES.md`).

Parent READMEs stay the source of truth. When a sub-area has its own README,
keep the parent’s summary in sync — do not leave the parent describing a
removed or renamed behaviour.

### Playground-specific notes

- The worker is an **ES module** (`new Worker(..., { type: "module" })`) and
  loads `xrs.wasm` via `fetch` + `WebAssembly.instantiate` (the C-ABI in
  `src/wasm_api.rs`: `xrs_alloc`, `xrs_execute`, `xrs_format`, …).
- Monaco (VS Code editor core) is **vendored** under
  `docs-site/playground/monaco/` — do not re-introduce CDN script tags.
- Completions live in `playground/completions.js` (static catalog) +
  `collectDeclarations`/`inferVarType` in `playground.js`
  (declared names at top level, type-aware members after `.`).
- After editing `src/`, rebuild the wasm binary:
  `cargo build --release --target wasm32-unknown-unknown --lib` then
  `cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm`.
  Stale `xrs.wasm` → CI's freshness `cmp` fails.
- The worker fetches `xrs.wasm` with `cache: "no-store"`; no fingerprint
  query string is used.
- Fatal / infrastructure errors (WASM boot, worker crash) go to the
  **fatal bar** under the output pane (`#fatal-bar`). User program errors
  stay in `#errors`. Do not put marketing copy in the fatal bar.
- Matching-bracket highlight is colour/underline only — no bar/outline.
- Bracket guide lines are off by default (`bracketGuides: false`).

### Local preview

```sh
python3 -m http.server 8080
# http://127.0.0.1:8080/docs-site/
# http://127.0.0.1:8080/docs-site/playground.html
```

## Committing and pushing

**Do not commit until the user says to commit — no exceptions.** The user
wants to review file changes in the working tree first. Leave your edits
uncommitted and stop — do not stage, commit, amend, reset, or push on your
own initiative, even if committing was requested earlier in the session and
even as part of wrapping up a completed task. A request to "undo commits"
means: reset them back into the working tree (mixed reset, keep the file
contents), leaving nothing staged. When the user does ask for a commit,
follow the conventions they state (for example one logical change per
commit and conventional commit messages).

## What “done” means

- Code and docs updated together.
- For interpreter changes (anything under `src/`): run the **whole** test
  suite — `cargo test --release` — and confirm no *new* failures.
- Recompile the WebAssembly playground binary whenever `src/` changed
  (`cargo build --release --target wasm32-unknown-unknown --lib`, then copy
  `target/wasm32-unknown-unknown/release/x_lang.wasm` to
  `docs-site/xrs.wasm`) and confirm a fresh build `cmp`s equal to the
  committed file. A stale `xrs.wasm` means the browser playground runs old
  interpreter code.
- For playground JS: `node --check` on edited `.js` files.
- Do not commit secrets. Do not invent URLs.
