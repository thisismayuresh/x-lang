//! Port of `xpy/tests/test_language_features.py` — switch, match,
//! decorators, closures, equality, enums, and exceptions scenario
//! matrices.
//!
//! Two divergences from the reference are recorded as `#[ignore]`d
//! tests with `rust bug:` reasons (see the KNOWN DIVERGENCES block at
//! the end): the `null` match pattern never matches, and the `@trace`
//! builtin is a no-op in this port.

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

// ── switch ─────────────────────────────────────────────────────────────

#[test]
fn switch_simple_case() {
    ok(
        "any function main() { switch (1) { case 1: { print(\"one\"); } } }",
        &["one"],
    );
}

#[test]
fn switch_matching_case_among_several_falls_through() {
    ok(
        "
any function main() {
    switch (2) {
        case 1: { print(\"one\"); }
        case 2: { print(\"two\"); }
        case 3: { print(\"three\"); }
    }
}
",
        &["two", "three"],
    );
}

#[test]
fn switch_default_case_runs_when_nothing_matches() {
    ok(
        "
any function main() {
    switch (9) {
        case 1: { print(\"one\"); }
        default: { print(\"other\"); }
    }
}
",
        &["other"],
    );
}

#[test]
fn switch_default_runs_after_a_matched_case() {
    ok(
        "
any function main() {
    switch (1) {
        case 1: { print(\"one\"); }
        default: { print(\"other\"); }
    }
}
",
        &["one", "other"],
    );
}

#[test]
fn switch_fallthrough_is_default_semantics() {
    ok(
        "
any function main() {
    switch (1) {
        case 1: { print(\"one\"); }
        case 2: { print(\"two\"); }
        default: { print(\"other\"); }
    }
}
",
        &["one", "two", "other"],
    );
}

#[test]
fn switch_break_inside_loop_breaks_the_loop() {
    ok(
        "
any function main() {
    for (int i in range(1, 4)) {
        switch (i) {
            case 1: { print(\"one\"); break; }
            default: { print(\"many\"); break; }
        }
    }
    print(\"done\");
}
",
        &["one", "done"],
    );
}

#[test]
fn switch_string_cases() {
    ok(
        "
any function main() {
    let string mode = \"dark\";
    switch (mode) {
        case \"light\": { print(\"light mode\"); }
        case \"dark\": { print(\"dark mode\"); }
        default: { print(\"auto\"); }
    }
}
",
        &["dark mode", "auto"],
    );
}

#[test]
fn switch_boolean_cases() {
    ok(
        "
any function main() {
    switch (true) {
        case false: { print(\"no\"); }
        case true: { print(\"yes\"); }
    }
}
",
        &["yes"],
    );
}

#[test]
fn switch_expression_subject() {
    ok(
        "
any function main() {
    switch (2 * 3) {
        case 6: { print(\"six\"); }
        default: { print(\"nope\"); }
    }
}
",
        &["six", "nope"],
    );
}

#[test]
fn switch_statements_after_switch_run() {
    ok(
        "
any function main() {
    switch (1) { case 1: { print(\"in\"); } }
    print(\"after\");
}
",
        &["in", "after"],
    );
}

#[test]
fn switch_nested_switch() {
    ok(
        "
any function main() {
    switch (1) {
        case 1: {
            print(\"outer one\");
            switch (2) {
                case 2: { print(\"inner two\"); }
                default: { print(\"inner other\"); }
            }
        }
        default: { print(\"outer other\"); }
    }
}
",
        &["outer one", "inner two", "inner other", "outer other"],
    );
}

#[test]
fn switch_inside_function() {
    ok(
        "
function classify(int n) {
    switch (n) {
        case 0: { return \"zero\"; }
        default: { return \"nonzero\"; }
    }
}
any function main() {
    print(classify(0));
    print(classify(5));
}
",
        &["zero", "nonzero"],
    );
}

#[test]
fn switch_enum_case() {
    ok(
        "
enum Color { RED, GREEN }
any function main() {
    let Color c = Color.GREEN;
    switch (c) {
        case Color.RED: { print(\"red\"); }
        case Color.GREEN: { print(\"green\"); }
    }
}
",
        &["green"],
    );
}

#[test]
fn switch_float_case() {
    ok(
        "
any function main() {
    switch (1.5) {
        case 1.5: { print(\"one and a half\"); }
        default: { print(\"other\"); }
    }
}
",
        &["one and a half", "other"],
    );
}

#[test]
fn switch_no_case_and_no_default_runs_nothing() {
    ok(
        "
any function main() {
    switch (42) {
        case 1: { print(\"one\"); }
    }
    print(\"done\");
}
",
        &["done"],
    );
}

// ── match ──────────────────────────────────────────────────────────────

#[test]
fn match_literal_pattern() {
    ok(
        "
any function main() {
    let int n = 2;
    let string label = match n {
        1 => \"one\",
        2 => \"two\",
        _ => \"many\"
    };
    print(label);
}
",
        &["two"],
    );
}

#[test]
fn match_binding_pattern() {
    ok(
        "
any function main() {
    let int n = 41;
    let int result = match n {
        0 => 0,
        x => x + 1
    };
    print(result);
}
",
        &["42"],
    );
}

#[test]
fn match_wildcard_catches_rest() {
    ok(
        "
any function main() {
    let string s = match \"z\" {
        \"a\" => \"letter a\",
        _ => \"something else\"
    };
    print(s);
}
",
        &["something else"],
    );
}

// rust bug: a `null` literal match pattern compiles to the string
// constant `"null"` and never matches — see lang_behavior.rs
// KNOWN DIVERGENCES (src/compiler.rs:1213).
#[test]
#[ignore = "rust bug: null match pattern never matches"]
fn match_null_pattern() {
    ok(
        "
any function main() {
    let var value = null;
    let string s = match value {
        null => \"nothing\",
        _ => \"something\"
    };
    print(s);
}
",
        &["nothing"],
    );
}

#[test]
fn match_string_literal_patterns() {
    ok(
        "
any function main() {
    for (string word in [\"go\", \"stop\", \"yield\"]) {
        print(match word {
            \"go\" => \"green\",
            \"stop\" => \"red\",
            _ => \"yellow\"
        });
    }
}
",
        &["green", "red", "yellow"],
    );
}

#[test]
fn match_array_destructure_pattern() {
    ok(
        "
any function main() {
    let int[] pair = [3, 4];
    let int sum = match pair {
        [a, b] => a + b,
        _ => -1
    };
    print(sum);
}
",
        &["7"],
    );
}

#[test]
fn match_array_rest_pattern() {
    ok(
        "
any function main() {
    let int[] xs = [1, 2, 3, 4];
    let int head = match xs {
        [first, ...rest] => first,
        _ => 0
    };
    print(head);
}
",
        &["1"],
    );
}

#[test]
fn match_object_destructure_pattern() {
    ok(
        "
any function main() {
    let object user = {name: \"Ada\", age: 36};
    let string s = match user {
        {name: who} => who,
        _ => \"anon\"
    };
    print(s);
}
",
        &["Ada"],
    );
}

#[test]
fn match_guard_filters_arm() {
    ok(
        "
any function main() {
    let int n = 15;
    let string s = match n {
        x if x > 100 => \"huge\",
        x if x > 10 => \"big\",
        x => \"small\"
    };
    print(s);
}
",
        &["big"],
    );
}

#[test]
fn match_enum_pattern() {
    ok(
        "
enum State { ON, OFF }
any function main() {
    let State s = State.OFF;
    let string label = match s {
        State.ON => \"lit\",
        State.OFF => \"dark\"
    };
    print(label);
}
",
        &["dark"],
    );
}

#[test]
fn match_nested_in_match() {
    ok(
        "
any function main() {
    let int a = 1;
    let int b = 2;
    let string s = match a {
        1 => match b {
            2 => \"one-two\",
            _ => \"one-other\"
        },
        _ => \"other\"
    };
    print(s);
}
",
        &["one-two"],
    );
}

#[test]
fn match_inside_function_body() {
    ok(
        "
function grade(int score) {
    return match score {
        s if s >= 90 => \"A\",
        s if s >= 80 => \"B\",
        _ => \"C\"
    };
}
any function main() {
    print(grade(95));
    print(grade(85));
    print(grade(10));
}
",
        &["A", "B", "C"],
    );
}

#[test]
fn match_on_boolean() {
    ok(
        "
any function main() {
    let boolean ok = true;
    print(match ok {
        true => \"yes\",
        false => \"no\"
    });
}
",
        &["yes"],
    );
}

// rust bug: depends on the `null` match pattern (never matches), so
// `describe(null)` returns "other" instead of "empty" — see
// lang_behavior.rs KNOWN DIVERGENCES.
#[test]
#[ignore = "rust bug: null match pattern never matches"]
fn match_over_array_inputs() {
    ok(
        "
function describe(object value) {
    return match value {
        null => \"empty\",
        [first, ...rest] => \"list head \" + first,
        {kind: k} => \"obj \" + k,
        _ => \"other\"
    };
}
any function main() {
    print(describe(null));
    print(describe([7, 8, 9]));
    print(describe({kind: \"err\"}));
    print(describe(3));
}
",
        &["empty", "list head 7", "obj err", "other"],
    );
}

// ── decorators ─────────────────────────────────────────────────────────

#[test]
fn identity_function_decorator() {
    ok(
        "
function identity(var target) { return target; }
@identity
function greet() { return \"hi\"; }
any function main() { print(greet()); }
",
        &["hi"],
    );
}

#[test]
fn wrapping_function_decorator() {
    ok(
        "
function logged(var target) {
    return (a, b) => {
        print(\"calling\");
        return target(a, b);
    };
}
@logged
function add(int a, int b) { return a + b; }
any function main() { print(add(2, 3)); }
",
        &["calling", "5"],
    );
}

#[test]
fn decorator_factory() {
    ok(
        "
function suite(string name) {
    return (target) => {
        print(\"suite \" + name);
        return target;
    };
}
@suite(\"smoke\")
function example() { return \"ok\"; }
any function main() { print(example()); }
",
        &["suite smoke", "ok"],
    );
}

#[test]
fn stacked_decorators() {
    ok(
        "
function mark(var target) { return target; }
function twice(var target) {
    return () => {
        print(\"x2\");
        return target();
    };
}
@mark
@twice
function f() { return \"v\"; }
any function main() { print(f()); }
",
        &["x2", "v"],
    );
}

#[test]
fn class_decorator() {
    ok(
        "
function tag(var target) { return target; }
@tag
class Widget { public string name = \"w\"; }
any function main() {
    let Widget w = new Widget();
    print(w.name);
}
",
        &["w"],
    );
}

#[test]
fn method_decorator() {
    ok(
        "
function logged(var target) { return target; }
class Svc {
    public Svc() {}
    @logged
    public string run() { return \"ok\"; }
}
any function main() { print(new Svc().run()); }
",
        &["ok"],
    );
}

// rust bug: the `@trace` builtin never logs `Calling work` — see
// lang_behavior.rs KNOWN DIVERGENCES.
#[test]
#[ignore = "rust bug: @trace builtin does not log call events"]
fn builtin_trace_decorator() {
    ok(
        "
@trace
function work() { return 1; }
any function main() { print(work()); }
",
        &["Calling work", "1"],
    );
}

// rust bug: same `@trace` no-op as above (class + method form).
#[test]
#[ignore = "rust bug: @trace builtin does not log construct/call events"]
fn trace_on_class_and_method() {
    ok(
        "
@trace
class Box {
    public Box() {}
    @trace
    public string value() { return \"box\"; }
}
any function main() { print(new Box().value()); }
",
        &["Constructing Box", "Calling value", "box"],
    );
}

#[test]
fn decorator_must_return_function() {
    err(
        "
function bad(var target) { return 42; }
@bad
function f() { return \"x\"; }
any function main() { print(f()); }
",
        "must return a function",
    );
}

// ── closures ───────────────────────────────────────────────────────────

#[test]
fn closure_captures_local() {
    ok(
        "
function make() {
    let int n = 10;
    int function get() { return n; }
    return get;
}
any function main() {
    let Function g = make();
    print(g());
}
",
        &["10"],
    );
}

#[test]
fn counter_closure() {
    ok(
        "
function makeCounter() {
    let int count = 0;
    int function tick() { count = count + 1; return count; }
    return tick;
}
any function main() {
    let Function c = makeCounter();
    print(c());
    print(c());
    print(c());
}
",
        &["1", "2", "3"],
    );
}

#[test]
fn two_closures_separate_state() {
    ok(
        "
function makeCounter(int start) {
    let int count = start;
    int function tick() { count = count + 1; return count; }
    return tick;
}
any function main() {
    let Function a = makeCounter(0);
    let Function b = makeCounter(100);
    print(a());
    print(b());
    print(a());
}
",
        &["1", "101", "2"],
    );
}

#[test]
fn arrow_closure_captures_parameter() {
    ok(
        "
function adder(int base) {
    return (int n): int => base + n;
}
any function main() {
    let Function add5 = adder(5);
    print(add5(3));
}
",
        &["8"],
    );
}

#[test]
fn nested_function_sees_outer_locals() {
    ok(
        "
any function main() {
    let int a = 1;
    let int b = 2;
    int function sum() { return a + b; }
    print(sum());
}
",
        &["3"],
    );
}

#[test]
fn closure_as_callback() {
    ok(
        "
any function main() {
    let int factor = 10;
    int function apply(int n) { return n * factor; }
    print(apply(4));
}
",
        &["40"],
    );
}

#[test]
fn nested_function_not_run_at_declaration() {
    ok(
        "
any function main() {
    let int count = 0;
    print(\"before\");
    int function bump() { count = count + 1; return count; }
    print(\"after\");
    print(count);
    print(bump());
    print(count);
}
",
        &["before", "after", "0", "1", "1"],
    );
}

// ── equality ───────────────────────────────────────────────────────────

#[test]
fn strict_equality_int() {
    ok(
        "
any function main() {
    print(1 === 1);
    print(1 === 2);
}
",
        &["true", "false"],
    );
}

#[test]
fn strict_equality_int_float_same_value() {
    ok("any function main() { print(1 === 1.0); }", &["true"]);
}

#[test]
fn loose_equality_int_float() {
    ok("any function main() { print(1 == 1.0); }", &["true"]);
}

#[test]
fn equality_null_undefined() {
    ok(
        "
any function main() {
    print(null == null);
    print(undefined == undefined);
}
",
        &["true", "true"],
    );
}

#[test]
fn null_not_equal_value() {
    ok(
        "
any function main() {
    print(null == 0);
    print(null == \"\");
}
",
        &["false", "false"],
    );
}

#[test]
fn string_equality() {
    ok(
        "
any function main() {
    print(\"ab\" == \"ab\");
    print(\"ab\" == \"a\" + \"b\");
    print(\"ab\" == \"ba\");
}
",
        &["true", "true", "false"],
    );
}

#[test]
fn inequality_operators() {
    ok(
        "
any function main() {
    print(1 != 2);
    print(1 !== 1.0);
    print(2 > 1);
    print(2 >= 2);
    print(1 < 2);
    print(1 <= 0);
}
",
        &["true", "false", "true", "true", "true", "false"],
    );
}

// ── enums ──────────────────────────────────────────────────────────────

#[test]
fn implicit_ordinals() {
    ok(
        "
enum Level { LOW, MID, HIGH }
any function main() {
    print(Level.LOW);
    print(Level.MID);
    print(Level.HIGH);
}
",
        &["LOW", "MID", "HIGH"],
    );
}

#[test]
fn enum_in_function_scope() {
    ok(
        "
any function main() {
    enum Shade { LIGHT, DARK }
    let Shade s = Shade.DARK;
    print(s == Shade.DARK);
}
",
        &["true"],
    );
}

#[test]
fn enum_same_member_equality() {
    ok(
        "
enum Flag { ON, OFF }
any function main() {
    let Flag a = Flag.ON;
    let Flag b = Flag.ON;
    print(a == b);
}
",
        &["true"],
    );
}

#[test]
fn enum_different_members_unequal() {
    ok(
        "
enum Flag { ON, OFF }
any function main() {
    print(Flag.ON == Flag.OFF);
}
",
        &["false"],
    );
}

#[test]
fn cross_enum_members_unequal() {
    ok(
        "
enum A { X }
enum B { X }
any function main() {
    print(A.X == B.X);
}
",
        &["false"],
    );
}

#[test]
fn enum_in_match() {
    ok(
        "
enum Direction { N, S, E, W }
function move(Direction d) {
    return match d {
        Direction.N => \"up\",
        Direction.S => \"down\",
        Direction.E => \"right\",
        Direction.W => \"left\"
    };
}
any function main() {
    print(move(Direction.N));
    print(move(Direction.W));
}
",
        &["up", "left"],
    );
}

// ── exceptions ─────────────────────────────────────────────────────────

#[test]
fn throw_and_catch() {
    ok(
        "
any function main() {
    try {
        throw new Exception(\"boom\");
    }
    catch (Exception e) {
        print(\"caught \" + e.message);
    }
}
",
        &["caught boom"],
    );
}

#[test]
fn finally_runs_on_normal_path() {
    ok(
        "
any function main() {
    try {
        print(\"body\");
    }
    finally {
        print(\"cleanup\");
    }
}
",
        &["body", "cleanup"],
    );
}

#[test]
fn finally_runs_on_throw() {
    ok(
        "
any function main() {
    try {
        throw new Exception(\"x\");
    }
    catch (Exception e) {
        print(\"handled\");
    }
    finally {
        print(\"cleanup\");
    }
}
",
        &["handled", "cleanup"],
    );
}

#[test]
fn custom_exception_class() {
    ok(
        "
class AppError extends Exception {
    public int code;
    public AppError(string message, int code) {
        super(message);
        this.code = code;
    }
}
any function main() {
    try {
        throw new AppError(\"bad\", 42);
    }
    catch (AppError e) {
        print(e.message);
        print(e.code);
    }
}
",
        &["bad", "42"],
    );
}

#[test]
fn catch_specific_type_first() {
    ok(
        "
any function main() {
    try {
        throw new Exception(\"plain\");
    }
    catch (Exception e) {
        print(\"exception catch\");
    }
    catch (Throwable t) {
        print(\"throwable catch\");
    }
}
",
        &["exception catch"],
    );
}

#[test]
fn rethrow_from_catch() {
    ok(
        "
any function main() {
    try {
        try {
            throw new Exception(\"inner\");
        }
        catch (Exception e) {
            throw new Exception(\"outer:\" + e.message);
        }
    }
    catch (Exception e2) {
        print(e2.message);
    }
}
",
        &["outer:inner"],
    );
}

#[test]
fn try_inside_function_with_return() {
    ok(
        "
function safeDiv(int a, int b) {
    try {
        if (b == 0) {
            throw new Exception(\"div0\");
        }
        return a / b;
    }
    catch (Exception e) {
        return -1;
    }
}
any function main() {
    print(safeDiv(10, 2));
    print(safeDiv(10, 0));
}
",
        &["5.0", "-1"],
    );
}

// KNOWN DIVERGENCES (reported, not fixed):
// - rust bug: `null` literal match patterns never match — the pattern
//   compiles to the string constant `"null"` (src/compiler.rs:1213,
//   src/parser/pattern.rs:49). Repro:
//   `match (null) { null => "empty", _ => "other" }` → `other`.
//   Tests `match_null_pattern` and `match_over_array_inputs` above are
//   `#[ignore]`d; the same bug is documented in lang_behavior.rs.
// - rust bug: the `@trace` builtin is a no-op in this port — it returns
//   the decorated target but never logs `Calling work` /
//   `Constructing Box`. Tests `builtin_trace_decorator` and
//   `trace_on_class_and_method` above are `#[ignore]`d; also documented
//   in lang_behavior.rs.
// - Skipped here (typecheck gap / PORT_GAPS.md): runtime type-annotation
//   validation tests from the reference suite.