# Port Gap Analysis — “100% ported” checklist

Honesty check: how close is the Rust port (`src/`, crate `x-lang`) to the
Python reference (`/tmp/opencode/xpy`, package `xlang/`)?

Language **runtime/interpreter** behavior is at **100/100** on the probed
surface: `tests/parity_matrix.rs` green (all ~100 probes) plus the full
`cargo test --release` suite. The three real parity gaps found during
porting (static field initializers, enum member display, optional chaining
on a present value) were fixed; parity is green again.

## Verdict

- **Interpreter**: ✅ ported to the tested surface (100/100 parity + unit
  tests, formatter, array methods, error messages). One accepted
  behavioral divergence: iterating a `Set` keeps insertion order in the
  port where CPython walks its hash table (the reference's own tests
  only assert order-independent results; documented in
  `tests/collections.rs`).
- **Project-level tooling**: ❌ not fully ported yet — see checklist below.

## Gap checklist

### Not ported at all (Python feature present, Rust missing)
- [ ] **Lint** — `x lint` undeclared-variables rule. Not ported. (Python: 15 tests.)
- [ ] **REPL** — `x repl`. Not ported in Rust. (Python: 17 tests; todo #27.)
- [ ] **TypeScript compile target** — `x compile file.x --target typescript`
  via `xlang/codegen`. Not ported. (Python: 136 tests.)
- [ ] **Regression corpus** — `tests/corpus_data.py` generated corpus
  (run/check/error rows, typecheck included). Not ported.
- [ ] **Extended collections** — `xlang/stdlib/extended_collections.py`
  (TreeMap, TreeSet, LinkedHashMap, LRUCache, ThreadSafeMap, ThreadSafeSet).
  Not ported; only the core `System.utils.Collections` classes are in Rust.

### Partial / stubbed

- [~] **Static type checker** — the full reference checker remains the
  largest gap (`xlang/typecheck/checker.py`, ~3.7k LOC, plus `types.py`
  and `errors.py`). The port now has two pre-execution layers:
  `src/strict_typing.rs` (the `[features] strict_typing` annotation walk,
  probe-pinned in `tests/strict_typing.rs`) and a conservative
  `src/type_checker.rs` pass that infers literals/enum/class/array/union
  shapes and rejects definite initializer, return, assignment, and
  call-argument mismatches (`tests/type_checking.rs`). Both run from
  `run_files_with_config` when `type_checker` is on (strict is separate).
  Still missing: full inference/conformance, interface and generic
  constraints, definite assignment, overload resolution, and the wider
  diagnostic catalog. `xrs check file.x` remains “Lex and parse only”.
- [ ] **Real HTTP** — `System.io.Network.http.fetch` is a stub (“not
  available in this build yet”). (Python: 31 tests, real HTTP.)
- [ ] **Async / threads / locks** — Async namespace exists; no thread spawn /
  lock primitives found. AsyncPromise (23) + Locks (11) Python tests not
  ported.
- [ ] **Security posture** — no-escape-hatch, import resolution, resource
  limits, equality rules. Port pending. (Python: 28 tests.)
- [ ] **Diagnostics extras** — caret spans and locations are ported
  (including the reference's statement/expression rule for uncaught
  throws, and the width-1 fallback for for-header/multi-line assignment
  statements); what remains is breadth: diagnostic hints and the wider
  parse/type diagnostic catalog.

### Out of scope by decision (user)

- [ ] **VS Code language server** — Python LSP stays; only the type-suggestion
  behaviour is in scope, then stop.

## Items that block a literal “100% of the Python project” claim

Without the full static type checker the Rust port delivers the interpreter
and a conservative pre-execution check, but not all the compile-time
guarantees the language documents; without lint/REPL/TS/corpus it also
lacks sibling tooling. All are tracked above.
