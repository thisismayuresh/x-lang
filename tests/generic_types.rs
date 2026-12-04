//! Generic classes and functions: the runtime-portable remainder of
//! `xpy/tests/test_generic_types.py` (28 tests).
//!
//! The three `GenericRuntimeTests` round trips are already ported in
//! `tests/nullable_generics.rs` (Box round trip, nested boxes, call-site
//! inferred `identity`). This file covers the `assertClean` programs of the
//! checker suites as runtime round trips — the checker assertion itself
//! ("types are valid") is not ported — and lists the `assertTypeError`
//! cases, which are checker-only.

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn ok(source: &str, expected: &[&str]) {
    let result = run(source);
    assert!(
        result.ok,
        "source:\n{source}\nerrors: {:?}",
        result.errors
    );
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "source:\n{source}\noutput: {:?}",
        result.output
    );
}

const BOX_CLASS: &str = "
class Box<T> {
    public T item;
    public Box(T v) { this.item = v; }
    public T get() { return this.item; }
    public void set(T v) { this.item = v; }
}
";

// ── GenericCheckerTests (assertClean half, run as runtime) ───────────
// Checker half skipped: `xrs check` does not type check (PORT_GAPS.md).

#[test]
fn test_method_return_substitutes_receiver_arguments() {
    ok(
        &format!(
            "{BOX_CLASS}
function main() {{
    let Box<integer> b = new Box(1);
    let integer n = b.get();
    print(n);
}}
"
        ),
        &["1"],
    );
}

#[test]
fn test_nested_generic_field_access_is_typed() {
    ok(
        "
class Box<T> {
    public T item;
    public Box(T v) { this.item = v; }
}
function main() {
    let Box<Box<integer>> outer = new Box(new Box(1));
    let integer deep = outer.item.item;
    print(deep);
}
",
        &["1"],
    );
}

#[test]
fn test_new_infers_class_arguments_from_constructor() {
    ok(
        &format!(
            "{BOX_CLASS}
function main() {{
    let Box<integer> b = new Box(1);
    let integer n = b.get();
    print(n);
}}
"
        ),
        &["1"],
    );
}

#[test]
fn test_generic_function_argument_drives_result_type() {
    ok(
        "
function <T> T identity(T value) { return value; }
function main() {
    let string a = identity(\"hi\");
    let integer b = identity(5);
    print(a);
    print(b);
}
",
        &["hi", "5"],
    );
}

#[test]
fn test_generic_array_parameter_binds_element_type() {
    ok(
        "
function <T> T first(T[] items) { return items[0]; }
function main() {
    let string s = first([\"a\", \"b\"]);
    print(s);
}
",
        &["a"],
    );
}

// ── CollectionMethodArgumentTests (assertClean half, run as runtime) ──
// Checker half skipped: `xrs check` does not type check (PORT_GAPS.md).

#[test]
fn test_element_add_matching_type_checks_clean() {
    ok(
        "
import System.utils.Collections.LinkedList
function main() {
    let List<integer> nums = new List<integer>();
    nums.add(5);
    print(nums.size());
}
",
        &["1"],
    );
}

#[test]
fn test_dynamic_collection_without_type_arguments_stays_permissive() {
    ok(
        "
import System.utils.Collections.LinkedList
function main() {
    let xs = new LinkedList();
    xs.add(1);
    xs.add(\"any\");
    print(xs.size());
}
",
        &["2"],
    );
}

// ── Skipped: typecheck not ported (PORT_GAPS) ─────────────────────────
// Every remaining Python test asserts an `xrs check` diagnostic, which the
// Rust port has no stage for. Each is listed so coverage stays trackable:
//
// skipped: typecheck not ported (PORT_GAPS) — test_method_return_mismatch_is_reported
// skipped: typecheck not ported (PORT_GAPS) — test_field_access_substitutes_receiver_arguments
// skipped: typecheck not ported (PORT_GAPS) — test_generic_instances_are_invariant
// skipped: typecheck not ported (PORT_GAPS) — test_explicit_new_type_arguments_must_match_annotation
// skipped: typecheck not ported (PORT_GAPS) — test_new_inferred_arguments_clash_with_annotation
// skipped: typecheck not ported (PORT_GAPS) — test_generic_function_inferred_result_rejects_mismatch
// skipped: typecheck not ported (PORT_GAPS) — test_generic_array_parameter_mismatch_is_reported
// skipped: typecheck not ported (PORT_GAPS) — test_explicit_type_arguments_still_check_arguments
// skipped: typecheck not ported (PORT_GAPS) — test_method_argument_checked_against_receiver_type
// skipped: typecheck not ported (PORT_GAPS) — test_method_arity_is_checked
// skipped: typecheck not ported (PORT_GAPS) — test_element_add_type_mismatch_is_reported
// skipped: typecheck not ported (PORT_GAPS) — test_stack_push_checked_against_element_type
// skipped: typecheck not ported (PORT_GAPS) — test_queue_enqueue_checked_against_element_type
// skipped: typecheck not ported (PORT_GAPS) — test_set_add_checked_against_element_type
// skipped: typecheck not ported (PORT_GAPS) — test_list_contains_checked_against_element_type
// skipped: typecheck not ported (PORT_GAPS) — test_list_get_checked_against_integer_index
// skipped: typecheck not ported (PORT_GAPS) — test_map_set_key_and_value_are_both_checked
// skipped: typecheck not ported (PORT_GAPS) — test_map_get_checked_against_key_type
//
// Already covered elsewhere: test_box_round_trip_through_generic_members,
// test_nested_generic_boxes, test_generic_function_inferred_at_call_site
// (GenericRuntimeTests → tests/nullable_generics.rs).
