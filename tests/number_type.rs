//! The `number` type family — port of `xpy/tests/test_number_type.py`
//! runtime + formatter halves (checker diagnostics skipped: typecheck
//! is not ported, todo #25).

use x_lang::api::{self, format_source, run_files};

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

// ── NumberDeclarationTests ────────────────────────────────────────────

#[test]
fn number_declares_float_values_with_number_typeof() {
    ok(
        "
let number whole = 5;
let number fractional = 1.5;
print(typeOf(whole), typeOf(fractional));
print(whole + fractional);
",
        &["number number", "6.5"],
    );
}

#[test]
fn number_in_function_signature() {
    ok(
        "
number function half(number value) {
    return value / 2;
}
print(half(9));
",
        &["4.5"],
    );
}

#[test]
fn number_in_record_field() {
    ok(
        "
type Price = record {
    number amount;
    number[] history;
};
let Price p = { amount: 2.5, history: [1, 2] };
print(p.amount, p.history);
",
        &["2.5 [1, 2]"],
    );
}

#[test]
fn number_in_interface_and_class() {
    ok(
        "
interface Measurer {
    number measure();
    number[] samples();
}
class Ruler implements Measurer {
    public number base;
    public Ruler(number base) { this.base = base; }
    number measure() { return this.base + 0.5; }
    number[] samples() { return [this.base, this.base + 1]; }
}
let Measurer r = new Ruler(1);
print(r.measure(), r.samples());
",
        &["1.5 [1, 2]"],
    );
}

#[test]
fn number_union_and_alias() {
    ok(
        "
type Score = number;
let number|string streak = 3;
let Score s = 9.5;
print(streak, s);
",
        &["3 9.5"],
    );
}

#[test]
fn number_as_generic_argument() {
    ok(
        "
let HashMap<string, number> best = new HashMap<string, number>();
best.set(\"high\", 12.5);
print(best.get(\"high\"), typeOf(best));
",
        &["12.5 HashMap"],
    );
}

// ── NumberArrayTests ──────────────────────────────────────────────────

#[test]
fn one_dimensional_array() {
    ok(
        "
let number[] xs = [1, 2, 3.5];
xs.push(4);
print(xs, typeOf(xs));
",
        &["[1, 2, 3.5, 4] Array"],
    );
}

#[test]
fn two_dimensional_array() {
    ok(
        "
let number[][] grid = [[1, 2], [3, 4]];
grid[0][1] = 9;
print(grid);
",
        &["[[1, 9], [3, 4]]"],
    );
}

#[test]
fn three_dimensional_array() {
    ok(
        "
let number[][][] cube = [[[1, 2]], [[3]]];
cube[0][0][1] = 5;
print(cube);
",
        &["[[[1, 5]], [[3]]]"],
    );
}

#[test]
fn array_returning_function() {
    ok(
        "
number[] function pair(number first, number second) {
    return [first, second];
}
print(pair(1, 2.5));
",
        &["[1, 2.5]"],
    );
}

#[test]
fn array_in_multidimensional_function_signature() {
    ok(
        "
number[] function row(number[][] matrix, integer index) {
    return matrix[index];
}
print(row([[7, 8], [9]], 1));
",
        &["[9]"],
    );
}

// ── TypeNameAsIdentifierTests ─────────────────────────────────────────

#[test]
fn variable_named_after_its_own_type() {
    ok(
        "
let number number = 5;
print(number, typeOf(number));
",
        &["5 number"],
    );
}

#[test]
fn string_type_name_as_variable() {
    ok(
        "
let string string = \"Maya\";
print(string, typeOf(string));
",
        &["Maya string"],
    );
}

#[test]
fn parameter_named_after_its_own_type() {
    ok(
        "
number function bump(number number) {
    return number + 1;
}
print(bump(41));
",
        &["42"],
    );
}

#[test]
fn type_positions_resolve_while_name_is_shadowed() {
    ok(
        "
let number number = 5;
let string string = \"text\";
let number[] numbers = [number, number + 1];
number[] function copy(number[] values) {
    return values;
}
print(number, string, copy(numbers));
",
        &["5 text [5, 6]"],
    );
}

#[test]
fn nested_scope_redeclares_type_name_locally() {
    ok(
        "
let number total = 10;
{
    let number total = 1;
    print(total);
}
print(total);
",
        &["1", "10"],
    );
}

// ── NumberFormatterTests ──────────────────────────────────────────────

fn assert_round_trip(source: &str) {
    let result = format_source(source, "t.x");
    assert!(
        result.ok,
        "source:\n{source}\nformat error: {:?}",
        result.error
    );
    assert_eq!(
        result.source, source,
        "source:\n{source}\nformatted: {:?}",
        result.source
    );
}

#[test]
fn number_declarations_survive_formatting() {
    assert_round_trip("let number number = 5;\n");
}

#[test]
fn number_arrays_survive_formatting() {
    assert_round_trip("let number[] xs = [1, 2];\n");
    assert_round_trip("let number[][] grid = [[1]];\n");
}

// ── KNOWN DIVERGENCES ─────────────────────────────────────────────────
// - pending: `HashMap<string, number>` generic-argument test skipped —
//   Collections port (todo #29).
// Checker tests in the Python file (typecheck diagnostics for `number[]`,
// unknown types, written-spelling messages) are skipped: typecheck is
// not ported (todo #25).
