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

## Voice: product and research, not a service vendor

This repository is a research prototype and a product the user is building —
not a client engagement. Talk like a collaborator with a product mindset:
describe behavior, design, experiments, evidence, and tradeoffs. The user has
explicitly asked agents to stop using service-company language.

Avoid vendor/agency framing and vocabulary: *defect*, *deliverable*,
*completeness*, *scope*, *SOW*, *client*, *stakeholder*, *sign-off*,
*acceptance criteria*, *QA pass*, *sprint*, *service level*, *ticket*,
*hand-off*, *close out*, *roadmap commitment*. Do not grade work as
"complete/incomplete against a contract" or report progress like a status
deck. Do not call a wrong behavior a "defect" — say what the program does,
what was expected, and what changed.

Prefer the language of the product and the research: *behavior*, *the
implementation*, *the parser*, *the VM*, *the playground*, *the CLI*,
*the test*, *the probe*, *the experiment*, *the result*, *the tradeoff*,
*the root cause*, *what is still open*, *a port extension*, *a deliberate
divergence*. Report findings as observations backed by evidence (run the
Rust port and the Python reference, quote exact output), not as a vendor
reporting status. When something is wrong, state the observed result, the
root cause, and the change; keep judgment descriptive and technical.

Default to evidence and curiosity: reproduce, probe, compare, then explain.
The tone is a person working on a language and its tooling with the user —
not an agency delivering a contract.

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

   CI's **Playground WebAssembly matches current source** job `cmp`s a fresh build against
   the committed file (release builds are byte-reproducible for the toolchain
   pinned in `rust-toolchain.toml`) and also verifies the worker's C-ABI
   exports. A stale `xrs.wasm` means the browser playground runs old code.

## CI naming conventions

CI check names are user-facing: they show up in the PR checks list, branch
protection rules, and status badges. Name every workflow job and step for
what it verifies, not for a metaphor or an internal shorthand. A reader
should know what passed or failed without opening the workflow file.

Rules:

- **Say what is checked and what a failure means.** Prefer
  `Playground WebAssembly matches current source` over `playground WASM freshness`,
  `Docs-site JS syntax` over `js-syntax`, `Full test suite` over `tests`.
- **Name the artifact or subject first**, then the action:
  `Playground WebAssembly matches current source`, not `refresh wasm`.
- **Use plain words, not slang or invented jargon** (“freshness”, “staleness”,
  “sanity”, “smoke”, “magic”). If the check compares or rebuilds, say so.
- **Keep job ids and step names aligned with their display name** so the
  workflow file and the UI read the same.
- **One job = one concern.** Do not bundle unrelated checks under a vague
  name like “misc” or “checks”.
- **Rename references everywhere** when a check changes: `.github/workflows/`,
  `README.md`, `docs-site/README.md`, `docs-site/about/changelog.md`, and
  this file. A stale name in docs is a documentation bug.

## Language bugs are root-cause work

When a user reports that a language feature does not work, do not patch the
symptom, weaken the test, or only add a probe. Reproduce it in the Rust port
and, where possible, the Python reference; find the root cause in `src/`;
fix it; add a regression test that would have failed before; then run the
whole `cargo test --release` suite and rebuild/cmp the playground wasm (and
`node --check` for playground JS changes). Update docs and Todo.md in the
same change. If the reference is ambiguous or intentionally differs, state
the divergence and chosen behavior before changing semantics.

This applies to **any** language-feature issue you encounter while working,
even one discovered incidentally and not the task you were asked to do: stop,
root-cause it, fix it, add the regression, and rerun the full suite rather
than leaving a known failure or only recording a note.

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
  Stale `xrs.wasm` → CI's **Playground WebAssembly matches current source** check fails.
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

## Working speed: parallel subagents + todo updates

**Run independent work in parallel — do not grind through 4–6 separate
tasks serially.** When the session todo list has several independent
rows (test-suite ports, doc fixes, probes, deep-test authoring), split
them across **4–5+ Task subagents launched in a single message**, one
work unit per agent:

- **Isolation:** each agent creates/edits exactly **one new file** (e.g.
  its own `tests/<name>.rs`); shared files, `src/`, and docs stay with
  the coordinator unless a row is explicitly a src/docs task. This makes
  parallel edits conflict-free.
- **Agent prompts must be self-contained:** paths (repo root, Python
  reference at `/tmp/opencode/xpy`), how to run both implementations,
  test conventions, skip rules (typecheck-dependent assertions — see
  `PORT_GAPS.md`), the no-commit rule, and exactly what to report back
  (files, test counts passed/ignored, bugs found, commands run).
- **Verification split:** each agent runs only
  `cargo test --release --test <its-file>`; the coordinator runs the
  full `cargo test --release` + wasm rebuild once after all agents
  return (never let N agents each run the full suite).
- **Resume, don't restart:** when the network is flaky, subagents die —
  a Task call may return "cancelled" or the session may drop mid-work.
  **Continue the dead agent from wherever it left off** using its
  `task_id` (the Task tool resumes the same session with full context).
  Never regenerate its prompt from scratch or redo finished work — a
  restart throws away hours. Only if no `task_id` exists, start a fresh
  prompt that first inspects the working tree (files the dead agent
  already created/edited) and explicitly continues from that state.
- **Todo discipline:** update the session todo list (todowrite tool) as
  work progresses — mark rows in_progress/completed when their agent
  reports back, and keep counts (pass/fail/ignored) in the row text.
  Forgetting to update the todo mid-flight is a failure; this section is
  the standing reminder.

## Python reference test suite (deleted from the repo)

The Python implementation and its test suite are gone from the working
tree but live in git history (last commit carrying them: `8ffcd70`).
Extract them to a scratch dir before porting or comparing:

```sh
mkdir -p /tmp/opencode/xpy
git archive 8ffcd70 xlang tests examples xlang-dsa x.toml x.test.toml \
  pyproject.toml .env.example DSA_LIBRARY.md LANGUAGE_FEATURES.md \
  INTROSPECTION.md | tar -x -C /tmp/opencode/xpy
```

If wiped, re-extract (it has been wiped twice), then re-apply the
falsy-null edit: in `_read_indexed_value`'s dict branch change the
missing-key `raise` to `return None` (with a comment). Run X programs
from inside that dir so relative paths resolve:

```sh
(cd /tmp/opencode/xpy && python3 -m xlang <file.x>)
```

Always use a subshell/`cd` — running `python3 -m xlang` from the repo
root picks up the wrong `xlang`. Generated fixtures live under
`/tmp/opencode/gen/` and may need regeneration.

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
