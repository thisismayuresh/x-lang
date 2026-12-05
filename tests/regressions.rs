//! Regression guards: each once-broken behavior gets a named,
//! end-to-end test so the fix cannot silently unwind.
//!
//! Keep this file focused on bugs found *during* the port; the curated
//! language-surface matrix lives in `parity_matrix.rs`.

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

/// Run `source` and assert it succeeds with exactly `expected` stdout lines.
fn ok(source: &str, expected: &[&str]) {
    let result = run(source);
    assert!(result.ok, "source:\n{source}\nerrors: {:?}", result.errors);
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(
        result.output, want,
        "source:\n{source}\noutput: {:?}",
        result.output
    );
}

/// Run `source` and assert it fails with an error containing `needle`.
fn err(source: &str, needle: &str) {
    let result = run(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure, got ok");
    let messages: Vec<String> = result
        .errors
        .iter()
        .map(|error| error.message.clone())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(needle)),
        "source:\n{source}\nexpected `{needle}` in {messages:?}"
    );
}

/// A subscript-assign before a `for` loop parks its value in a temp slot
/// that the loop variable later reuses. The write must not trip the
/// loop var's `InitLocal` (bogus `Name 'i' is not defined` / `'i' is
/// already declared`).
#[test]
fn subscript_assign_before_for_loop_runs() {
    ok(
        "
void function main(){
let o = {}
o[1] = \"one\"
print(o[1])
for (let i=0;i<2;i++){
o[i] = i
}
print(o[0])
}
",
        &["one", "0"],
    );
}

/// Missing object keys read as null (falsy) so the check-and-fill idiom
/// `if (o[k]) { … } else { o[k] = v }` works in both implementations.
#[test]
fn missing_object_key_reads_as_null_and_check_fill_works() {
    ok(
        "
let o = {}
print(o[\"missing\"])
if (o[\"missing\"]) {
print(\"truthy\")
} else {
print(\"falsy\")
}
o[\"missing\"] = 1
print(o[\"missing\"])
",
        &["null", "falsy", "1"],
    );
}

/// Only object key *misses* became null: a real array out-of-bounds
/// access still throws `IndexOutOfBoundsException`.
#[test]
fn array_out_of_bounds_still_throws() {
    err("print([1, 2][10]);", "out of range for array");
}

/// Deleting a missing key still reports the miss.
#[test]
fn delete_missing_key_still_throws() {
    err(
        "let o = {\"a\": 1};\ndelete(o[\"b\"]);",
        "Cannot delete key b",
    );
}

/// Dot access on a missing field still reports the miss.
#[test]
fn dot_access_missing_field_still_throws() {
    err(
        "let o = {\"a\": 1};\nprint(o.b);",
        "Object has no field 'b'",
    );
}

/// An ill-typed key (not a string/int) still throws even though string
/// key misses read as null.
#[test]
fn ill_typed_object_key_still_throws() {
    err(
        "let o = {};\nprint(o[true]);",
        "object keys must be strings",
    );
}

/// `?[` on an out-of-range array or string index is a genuine miss:
/// the reference swallows it and yields `undefined` instead of throwing.
#[test]
fn optional_index_out_of_range_reads_undefined() {
    ok("print([1]?[5]);", &["undefined"]);
    ok("print(\"abc\"?[10]);", &["undefined"]);
}

/// The optional chain only swallows misses, never ill-typed indexes.
#[test]
fn optional_index_ill_typed_still_throws() {
    err("print([1]?[true]);", "index must be an integer");
    err("print(\"abc\"?[true]);", "index must be an integer");
}

/// Float keys are storable in an object literal but rejected by every
/// index *access* — read, write, and delete — exactly like the reference.
#[test]
fn float_key_access_is_rejected() {
    err(
        "let o = {1.5: \"x\"};\nprint(o[1.5]);",
        "Cannot access key 1.5: object keys must be strings",
    );
    err(
        "let o = {};\no[1.5] = 2;",
        "Cannot assign to key 1.5: object keys must be strings",
    );
    err(
        "let o = {1.5: \"x\"};\ndelete(o[1.5]);",
        "Cannot delete key 1.5: object keys must be strings",
    );
}

/// The reference names strings as strings in range errors, not arrays.
#[test]
fn string_out_of_range_names_string_length() {
    err("print(\"abc\"[10]);", "out of range for string of length 3");
}

/// `values are not indexable` uses the reference's `_value_type_name`
/// spelling (`integer`, `float`, `null`, `undefined`), not `typeOf`.
#[test]
fn not_indexable_errors_use_value_type_names() {
    err("print(1[0]);", "integer values are not indexable");
    err("print(1.5[0]);", "float values are not indexable");
    err("print(null[0]);", "null values are not indexable");
    err("print(undefined[0]);", "undefined values are not indexable");
}

/// The write path says "assign", never "access".
#[test]
fn array_write_errors_say_assign() {
    err(
        "let a = [1, 2];\na[5] = 9;",
        "Cannot assign to index 5: out of range for array of length 2",
    );
    err(
        "let a = [1];\na[true] = 2;",
        "Cannot assign to index true: index must be an integer",
    );
}

/// Python dict membership: `True in {1: v}` is true (`True == 1`).
#[test]
fn bool_membership_matches_python_dicts() {
    ok("print(true in {1: \"x\"});", &["true"]);
    ok("print(true in {0: \"x\"});", &["false"]);
}

/// The assignment/deletion fallbacks name kinds the way the reference
/// does: writes/reads via `_value_type_name`, deletes via `typeOf`.
#[test]
fn index_fallback_errors_use_reference_type_names() {
    err(
        "1[0] = 2;",
        "integer values do not support index assignment",
    );
    err(
        "delete(1.5[0]);",
        "number values do not support index deletion",
    );
}
