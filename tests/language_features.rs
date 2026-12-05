//! Coverage record for `xpy/tests/test_language_features.py` — switch,
//! match, decorators, closures, equality, enums, and exceptions.
//!
//! **Diff result (0 new tests):** all 65 tests in the reference suite are
//! already ported 1:1 in `tests/control_flow.rs` (verified name-by-name
//! against the Python file: 65 Python `def test_*` ↔ 65 Rust `#[test]`
//! fns, no orphans on either side; sources and expected outputs match).
//! Per the task rule, nothing is duplicated here.
//!
//! Counts:
//! - already-covered in `tests/control_flow.rs`: **65**
//! - new (ported here): **0**
//! - skipped (typecheck-only, `PORT_GAPS.md)`: **0** — the reference file
//!   contains no typecheck-only tests; every test drives the interpreter.
//! - `#[ignore]`d rust bugs (in `control_flow.rs`, not here): **4** —
//!   `match_null_pattern`, `match_over_array_inputs` (null match pattern
//!   never matches), `builtin_trace_decorator`, `trace_on_class_and_method`
//!   (`@trace` builtin is a no-op). See the KNOWN DIVERGENCES block at the
//!   end of `control_flow.rs`.
//!
//! Name mapping (Python → `control_flow.rs`): switch/match tests gained a
//! `switch_`/`match_` prefix, plus three renames —
//! `test_matching_case_among_several` → `switch_matching_case_among_several_falls_through`,
//! `test_default_case` → `switch_default_case_runs_when_nothing_matches`,
//! `test_default_skipped_when_case_matches` → `switch_default_runs_after_a_matched_case`.
//! The remaining sections (decorators, closures, equality, enums,
//! exceptions) keep their names verbatim after stripping `test_`.
//!
//! This file intentionally defines no `#[test]` fns: it exists as the
//! dedicated coverage home for the reference suite so suite-level
//! bookkeeping has a target, and to record that the port is complete.
