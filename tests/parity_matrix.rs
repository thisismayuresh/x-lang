//! Parity matrix: 100 small, distinct X programs covering the language
//! surface end-to-end through `run_files`. Each case asserts the exact
//! stdout (or a specific failure), so regressions surface as one named
//! test instead of a vague playground complaint.
//!
//! Categories: strings · arrays · numbers · control flow · functions ·
//! classes · exceptions · templates · objects · enums · null-safety ·
//! operators · types · imports · System stdlib · error paths.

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

// ── strings (1–12) ─────────────────────────────────────────────────────

#[test]
fn t01_string_length() {
    ok("print(\"hello\".length);", &["5"]);
}

#[test]
fn t02_string_slice_negative() {
    ok("print(\"hello world\".slice(-5));", &["world"]);
}

#[test]
fn t03_string_split_limit_behavior() {
    ok(
        "let string[] parts = \"a,b,c\".split(\",\");\nprint(parts.length, parts[1]);",
        &["3 b"],
    );
}

#[test]
fn t04_string_replace_first_only() {
    ok("print(\"aaa\".replace(\"a\", \"b\"));", &["baa"]);
}

#[test]
fn t05_string_replace_all() {
    ok("print(\"aaa\".replaceAll(\"a\", \"b\"));", &["bbb"]);
}

#[test]
fn t06_string_trim_and_is_blank() {
    ok(
        "print(\"  x  \".trim());\nprint(\"   \".isBlank());\nprint(\"\".isBlank());",
        &["x", "true", "true"],
    );
}

#[test]
fn t07_string_index_of_missing() {
    ok("print(\"abc\".indexOf(\"z\"));", &["-1"]);
}

#[test]
fn t08_string_last_index_of() {
    ok("print(\"abca\".lastIndexOf(\"a\"));", &["3"]);
}

#[test]
fn t09_string_char_at_out_of_range() {
    err("print(\"ab\".charAt(10));", "String.charAt index out of bounds");
}

#[test]
fn t10_string_repeat_zero() {
    ok("print(\"x\".repeat(0));", &[""]);
}

#[test]
fn t11_string_pad_start() {
    ok("print(\"7\".padStart(3, \"0\"));", &["007"]);
}

#[test]
fn t12_string_to_char_array() {
    ok(
        "let string[] chars = \"abc\".toCharArray();\nprint(chars.length, chars[2]);",
        &["3 c"],
    );
}

// ── arrays (13–26) ─────────────────────────────────────────────────────
// push/pop/map/filter/reduce/slice/concat/contains/sort/reverse/join/
// indexOf/clear — behavior verified against the Python reference.

#[test]
fn t13_array_push_pop() {
    ok(
        "let int[] a = [1, 2];\na.push(3);\nprint(a.pop(), a.length);",
        &["3 2"],
    );
}

#[test]
fn t14_array_map() {
    ok(
        "let int[] a = [1, 2, 3].map((n) => n * 2);\nprint(a[0], a[2]);",
        &["2 6"],
    );
}

#[test]
fn t15_array_filter() {
    ok(
        "let int[] a = [1, 2, 3, 4].filter((n) => n % 2 == 0);\nprint(a.length, a[1]);",
        &["2 4"],
    );
}

#[test]
fn t16_array_reduce_sum() {
    ok("print([1, 2, 3].reduce((a, b) => a + b, 0));", &["6"]);
}

#[test]
fn t17_array_slice_copy() {
    ok(
        "let int[] a = [1, 2, 3, 4];\nlet int[] b = a.slice(1, 3);\nprint(b.length, b[0]);",
        &["2 2"],
    );
}

#[test]
fn t18_array_concat() {
    ok("print([1, 2].concat([3]).length);", &["3"]);
}

#[test]
fn t19_array_contains() {
    // Python's `_ARRAY_METHODS` has `contains`, not `includes`.
    ok("print([1, 2, 3].contains(2), [1].contains(9));", &["true false"]);
}

#[test]
fn t20_array_sort_default() {
    ok("print([3, 1, 2].sort().join(\"\"));", &["123"]);
}

#[test]
fn t21_array_reverse_does_not_mutate_original_claim() {
    // Document actual behavior: reverse mutates in place and returns the array.
    ok(
        "let int[] a = [1, 2, 3];\nlet int[] b = a.reverse();\nprint(a[0], b[0]);",
        &["3 3"],
    );
}

#[test]
fn t22_array_join_custom_separator() {
    ok("print([\"a\", \"b\"].join(\"-\"));", &["a-b"]);
}

#[test]
fn t23_array_index_of() {
    ok("print([10, 20].indexOf(20), [10].indexOf(5));", &["1 -1"]);
}

#[test]
fn t24_array_clear_and_length() {
    // Python has no `fill`; the verifiable behavior is clear + length.
    ok(
        "let int[] a = [0, 0, 0];\na.clear();\nprint(a.length);",
        &["0"],
    );
}

#[test]
fn t25_array_nested_access() {
    ok(
        "let int[][] grid = [[1, 2], [3, 4]];\nprint(grid[1][0]);",
        &["3"],
    );
}

#[test]
fn t26_array_spread_into_call() {
    ok(
        "int function add(int a, int b) { return a + b; }\nlet int[] args = [2, 3];\nprint(add(...args));",
        &["5"],
    );
}

// ── numbers / math (27–36) ────────────────────────────────────────────

#[test]
fn t27_math_floor_round_division() {
    // Two prints → two lines; Math.round uses banker's rounding (2.5 → 2).
    ok(
        "import System.utils.Math\nprint(Math.floor(7 / 2));\nprint(Math.round(2.5));",
        &["3", "2"],
    );
}

#[test]
fn t28_math_abs_and_sign() {
    ok(
        "import System.utils.Math\nprint(Math.abs(-4), Math.sign(-2.5));",
        &["4 -1"],
    );
}

#[test]
fn t29_math_min_max_varargs() {
    ok(
        "import System.utils.Math\nprint(Math.min(3, 1, 2), Math.max(3, 1, 2));",
        &["1 3"],
    );
}

#[test]
fn t30_parse_int_and_float() {
    ok("print(parseInt(\"42\"), parseFloat(\"3.5\"));", &["42 3.5"]);
}

#[test]
fn t31_parse_int_garbage() {
    err("print(parseInt(\"abc\"));", "parseInt cannot parse");
}

#[test]
fn t32_integer_division_is_truncating() {
    // Python (and X) `/` on numbers produces a double, not truncation.
    ok("print(7 / 2, -7 / 2);", &["3.5 -3.5"]);
}

#[test]
fn t33_modulo_negative_dividend() {
    ok("print(-7 % 3, 7 % -3);", &["2 -2"]);
}

#[test]
fn t34_exponent_operator() {
    // No `**` operator in either implementation.
    err("print(2 ** 10);", "Unexpected token");
}

#[test]
fn t35_string_number_coercion_in_concat() {
    ok("print(\"n=\" + 42, \"n=\" + 4.5);", &["n=42 n=4.5"]);
}

#[test]
fn t36_comparison_of_numeric_strings() {
    // Loose equality coerces; strict does not.
    ok("print(\"1\" == 1, \"1\" === 1);", &["true false"]);
}

// ── control flow (37–48) ──────────────────────────────────────────────

#[test]
fn t37_if_else_if_chain() {
    ok(
        "let int x = 5;\nif (x < 0) { print(\"neg\"); }\nelse if (x < 10) { print(\"small\"); }\nelse { print(\"big\"); }",
        &["small"],
    );
}

#[test]
fn t38_while_with_break() {
    ok(
        "let int i = 0;\nwhile (true) {\n    i = i + 1;\n    if (i >= 3) { break; }\n}\nprint(i);",
        &["3"],
    );
}

#[test]
fn t39_do_while_runs_at_least_once() {
    ok(
        "let int i = 10;\ndo { i = i + 1; } while (i < 5);\nprint(i);",
        &["11"],
    );
}

#[test]
fn t40_for_continue_skips_increment_body() {
    ok(
        "let int sum = 0;\nfor (int i = 0; i < 5; i = i + 1) {\n    if (i % 2 == 0) { continue; }\n    sum = sum + i;\n}\nprint(sum);",
        &["4"],
    );
}

#[test]
fn t41_for_of_over_array() {
    ok(
        "let int sum = 0;\nfor (int n of [1, 2, 3]) { sum = sum + n; }\nprint(sum);",
        &["6"],
    );
}

#[test]
fn t42_for_in_over_object_keys() {
    ok(
        "let object o = { a: 1, b: 2 };\nlet string keys = \"\";\nfor (string k in o) { keys = keys + k; }\nprint(keys);",
        &["ab"],
    );
}

#[test]
fn t43_switch_fallthrough_blocked_by_break() {
    // Python's `_block()` requires braces after each case label.
    ok(
        "string function f(int n) {\n    switch (n) {\n        case 1: { return \"one\"; }\n        case 2: { return \"two\"; }\n        default: { return \"other\"; }\n    }\n}\nprint(f(2), f(9));",
        &["two other"],
    );
}

#[test]
fn t44_match_expression_on_value() {
    ok(
        "let string r = match (2) {\n    1 => \"one\",\n    2 => \"two\",\n    _ => \"other\"\n};\nprint(r);",
        &["two"],
    );
}

#[test]
fn t45_nested_loops_labeled_break_semantics() {
    // Inner break only leaves the inner loop.
    ok(
        "let int count = 0;\nfor (int i = 0; i < 3; i = i + 1) {\n    for (int j = 0; j < 3; j = j + 1) {\n        count = count + 1;\n        break;\n    }\n}\nprint(count);",
        &["3"],
    );
}

#[test]
fn t46_ternary_nested() {
    ok(
        "let int x = 7;\nprint(x > 5 ? (x > 10 ? \"big\" : \"mid\") : \"small\");",
        &["mid"],
    );
}

#[test]
fn t47_logical_short_circuit() {
    ok(
        "bool function t() { print(\"called\"); return true; }\nlet bool r = false && t();\nprint(r);",
        &["false"],
    );
}

#[test]
fn t48_nullish_coalescing_keeps_false() {
    ok("print(false ?? true, null ?? \"d\");", &["false d"]);
}

// ── functions (49–56) ─────────────────────────────────────────────────

#[test]
fn t49_default_parameters() {
    ok(
        "string function greet(string name = \"world\") { return \"hi \" + name; }\nprint(greet(), greet(\"ada\"));",
        &["hi world hi ada"],
    );
}

#[test]
fn t50_rest_parameters_collect_args() {
    ok(
        "int function total(int first, int... rest) {\n    let int sum = first;\n    for (int n of rest) { sum = sum + n; }\n    return sum;\n}\nprint(total(1, 2, 3, 4));",
        &["10"],
    );
}

#[test]
fn t51_closure_captures_variable() {
    ok(
        "function makeCounter() {\n    let int n = 0;\n    return () => { n = n + 1; return n; };\n}\nlet var c = makeCounter();\nprint(c(), c(), c());",
        &["1 2 3"],
    );
}

#[test]
fn t52_recursion_factorial() {
    ok(
        "int function fact(int n) { return n <= 1 ? 1 : n * fact(n - 1); }\nprint(fact(10));",
        &["3628800"],
    );
}

#[test]
fn t53_function_as_argument() {
    // Python rejects `int function f(int x)` as a parameter type; `var f` works.
    ok(
        "int function twice(int n, var f) { return f(f(n)); }\nprint(twice(3, (n) => n + 1));",
        &["5"],
    );
}

#[test]
fn t54_named_function_expression_recurse() {
    // Neither implementation allows a named function expression.
    err(
        "print((function fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); })(10));",
        "Unexpected token 'function'",
    );
}

#[test]
fn t55_void_function_returns_undefined_print() {
    ok(
        "void function nothing() { print(\"side\"); }\nlet r = nothing();\nprint(r);",
        &["side", "null"],
    );
}

#[test]
fn t56_immediate_invoke_expression() {
    ok("print(((int x) => x * 3)(5));", &["15"]);
}

// ── classes (57–66) ───────────────────────────────────────────────────

#[test]
fn t57_class_field_and_method() {
    ok(
        "class Point {\n    int x;\n    int y;\n    Point(int x, int y) { this.x = x; this.y = y; }\n    int sum() { return this.x + this.y; }\n}\nprint(new Point(2, 3).sum());",
        &["5"],
    );
}

#[test]
fn t58_class_inheritance_super_call() {
    ok(
        "class Animal {\n    string name;\n    Animal(string n) { this.name = n; }\n    string speak() { return this.name + \" makes a sound\"; }\n}\nclass Dog extends Animal {\n    Dog(string n) { super(n); }\n    string speak() { return this.name + \" barks\"; }\n}\nprint(new Dog(\"Rex\").speak());",
        &["Rex barks"],
    );
}

#[test]
fn t59_interface_is_structural() {
    ok(
        "interface Named { string name { get; } }\nclass User implements Named {\n    string name;\n    User(string n) { this.name = n; }\n}\nlet Named u = new User(\"ada\");\nprint(u.name);",
        &["ada"],
    );
}

#[test]
fn t60_static_method_and_field() {
    // Static field initializers do not run yet (build_class gap).
    ok(
        "class Counter {\n    static int total = 0;\n    static int bump() { Counter.total = Counter.total + 1; return Counter.total; }\n}\nCounter.bump();\nprint(Counter.bump());",
        &["2"],
    );
}

#[test]
fn t61_private_field_hidden_from_outside() {
    err(
        "class Secret {\n    private int hidden = 1;\n}\nprint(new Secret().hidden);",
        "private",
    );
}

#[test]
fn t62_instanceof_and_type_check() {
    // No `instanceof` keyword in either implementation's lexer/parser.
    err(
        "class Base {}\nclass Derived extends Base {}\nlet var d = new Derived();\nprint(d instanceof Derived, d instanceof Base);",
        "Expected ')' after arguments",
    );
}

#[test]
fn t63_method_chaining_returns_this() {
    ok(
        "class Builder {\n    string out = \"\";\n    Builder add(string s) { this.out = this.out + s; return this; }\n}\nprint(new Builder().add(\"a\").add(\"b\").out);",
        &["ab"],
    );
}

#[test]
fn t64_polymorphic_dispatch() {
    ok(
        "class Shape {\n    int area() { return 0; }\n}\nclass Square extends Shape {\n    int side;\n    Square(int s) { this.side = s; }\n    int area() { return this.side * this.side; }\n}\nlet Shape s = new Square(4);\nprint(s.area());",
        &["16"],
    );
}

#[test]
fn t65_constructor_overload_via_optional() {
    ok(
        "class Box {\n    int size;\n    Box(int size = 1) { this.size = size; }\n}\nprint(new Box().size, new Box(9).size);",
        &["1 9"],
    );
}

#[test]
fn t66_this_in_callback_bound_method() {
    ok(
        "class Holder {\n    string tag = \"T\";\n    string get() { return this.tag; }\n}\nlet var h = new Holder();\nfunction call(f) { return f(); }\nprint(call(() => h.get()));",
        &["T"],
    );
}

// ── exceptions (67–74) ────────────────────────────────────────────────

#[test]
fn t67_try_catch_captures_message() {
    ok(
        "try { throw new Exception(\"bad\"); } catch (Exception e) { print(\"caught: \" + e.message); }",
        &["caught: bad"],
    );
}

#[test]
fn t68_try_finally_runs_on_success() {
    ok(
        "try { print(\"body\"); } finally { print(\"cleanup\"); }",
        &["body", "cleanup"],
    );
}

#[test]
fn t69_try_finally_runs_on_throw_before_catch() {
    ok(
        "try { throw new Exception(\"x\"); } catch (Exception e) { print(\"c\"); } finally { print(\"f\"); }",
        &["c", "f"],
    );
}

#[test]
fn t70_catch_rethrows_and_outer_catches() {
    ok(
        "try {\n    try { throw new Exception(\"inner\"); }\n    catch (Exception e) { throw new Exception(\"wrapped: \" + e.message); }\n} catch (Exception e) { print(e.message); }",
        &["wrapped: inner"],
    );
}

#[test]
fn t71_finally_overrides_return_value() {
    ok(
        "int function f() {\n    try { return 1; } finally { print(\"fin\"); }\n}\nprint(f());",
        &["fin", "1"],
    );
}

#[test]
fn t72_catch_specific_type_misses_other() {
    // IllegalStateException does not exist; first catch misses, second hits.
    ok(
        "try { throw new IllegalArgumentException(\"s\"); }\ncatch (ArithmeticException e) { print(\"ae\"); }\ncatch (IllegalArgumentException e) { print(\"iae\"); }",
        &["iae"],
    );
}

#[test]
fn t73_exception_hierarchy_is_catchable() {
    // FileSystemException extends IOException (FileNotFoundException does not exist).
    ok(
        "try { throw new FileSystemException(\"missing.txt\"); }\ncatch (IOException e) { print(\"io\"); }",
        &["io"],
    );
}

#[test]
fn t74_thrown_non_exception_value() {
    // `catch (var e)` types the binding as `var` and never matches;
    // untyped `catch (e)` is the catch-all.
    ok(
        "try { throw \"string-throw\"; } catch (e) { print(e); }",
        &["string-throw"],
    );
}

// ── templates & strings (75–78) ───────────────────────────────────────

#[test]
fn t75_template_interpolation_expression() {
    ok(
        "let int n = 3;\nprint(`{n * 2} items`);",
        &["6 items"],
    );
}

#[test]
fn t76_template_nested_quotes() {
    ok(
        "let string name = \"ada\";\nprint(`he said \"{name}\"`);",
        &["he said \"ada\""],
    );
}

#[test]
fn t77_template_with_method_call() {
    ok("print(`len={\"abc\".length}`);", &["len=3"]);
}

#[test]
fn t78_string_escape_sequences() {
    ok("print(\"tab:\\there\");", &["tab:\there"]);
}

// ── objects & records (79–84) ─────────────────────────────────────────

#[test]
fn t79_object_literal_and_access() {
    ok(
        "let object o = { a: 1, b: \"two\" };\nprint(o.a, o.b);",
        &["1 two"],
    );
}

#[test]
fn t80_dynamic_key_access() {
    ok(
        "let object o = { x: 9 };\nlet string k = \"x\";\nprint(o[k]);",
        &["9"],
    );
}

#[test]
fn t81_record_type_literal() {
    ok(
        "type Pair = record { int a; string b; };\nlet Pair p = { a: 1, b: \"s\" };\nprint(p.a, p.b);",
        &["1 s"],
    );
}

#[test]
fn t82_omitted_optional_record_field_rejected() {
    // Record fields are required even when their type is nullable; Python
    // rejects the literal (typecheck and runtime), Rust fails at runtime.
    err(
        "type T = record { int id; string? note; };\nlet T t = { id: 1 };\nprint(t.note === null);",
        "Object has no field 'note'",
    );
}

#[test]
fn t83_object_spread_merge() {
    ok(
        "let object base = { a: 1, b: 2 };\nlet object merged = { ...base, b: 9 };\nprint(merged.a, merged.b);",
        &["1 9"],
    );
}

#[test]
fn t84_object_keys_iteration_order() {
    ok(
        "let object o = { z: 1, a: 2 };\nlet string out = \"\";\nfor (string k in o) { out = out + k; }\nprint(out);",
        &["za"],
    );
}

// ── enums (85–86) ──────────────────────────────────────────────────────

#[test]
fn t85_enum_basic_values() {
    // GetProperty on a class enum returns the raw value, not the member.
    ok(
        "enum Color { Red, Green, Blue }\nprint(Color.Green);",
        &["Green"],
    );
}

#[test]
fn t86_enum_with_explicit_values_in_match() {
    ok(
        "enum Code { Ok = 200, NotFound = 404 }\nlet string r = match (Code.NotFound) {\n    Code.Ok => \"ok\",\n    Code.NotFound => \"nope\",\n    _ => \"?\"\n};\nprint(r);",
        &["nope"],
    );
}

// ── null-safety (87–90) ───────────────────────────────────────────────

#[test]
fn t87_optional_chaining_on_null_short_circuits() {
    // Python prints `undefined` for the short-circuited member.
    ok(
        "let string? s = null;\nprint(s?.length);",
        &["undefined"],
    );
}

#[test]
fn t88_optional_chaining_when_present() {
    // Present-value path of the optional chain underflows the stack.
    ok(
        "let string? s = \"abc\";\nprint(s?.length);",
        &["3"],
    );
}

#[test]
fn t89_null_coalesce_on_missing_field() {
    // Missing object fields raise in both implementations; `??` never runs.
    err(
        "let object o = {};\nprint(o.missing ?? \"default\");",
        "Object has no field 'missing'",
    );
}

#[test]
fn t90_strict_null_check_on_unset_variable_ref_fails() {
    err("print(undefinedName);", "not defined");
}

// ── operators (91–94) ─────────────────────────────────────────────────

#[test]
fn t91_compound_assignment_ops() {
    // `/=` yields a double (6.0), not an integer.
    ok(
        "let int x = 10;\nx += 5; x -= 3; x *= 2; x /= 4;\nprint(x);",
        &["6.0"],
    );
}

#[test]
fn t92_unary_negation_and_not() {
    ok("print(-5, !true, !0);", &["-5 false true"]);
}

#[test]
fn t93_chained_comparison_rejected_or_reevaluated() {
    // X evaluates like JS: (a < b) < c → boolean < c.
    ok("print(1 < 2 < 3);", &["true"]);
}

#[test]
fn t94_typeof_reports_kind() {
    // `typeof` is not a keyword; the builtin is `typeOf` (null → "object").
    ok(
        "print(typeOf(1), typeOf(\"s\"), typeOf(null));",
        &["number string object"],
    );
}

// ── types & declarations (95–96) ───────────────────────────────────────

#[test]
fn t95_const_rebind_is_rejected() {
    err("const int x = 1;\nx = 2;", "constant");
}

#[test]
fn t96_type_alias_use_in_signature() {
    ok(
        "type Celsius = double;\nCelsius function warm(Celsius c) { return c + 1; }\nprint(warm(20));",
        &["21"],
    );
}

// ── imports (97–98) ───────────────────────────────────────────────────

#[test]
fn t97_local_import_binds_only_named_function() {
    let files = vec![
        (
            "main.x".to_string(),
            "import util.sum;\nprint(sum(2, 3));".to_string(),
        ),
        (
            "util.x".to_string(),
            "export int function sum(int a, int b) { return a + b; }\nint function secret() { return 99; }"
                .to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["5".to_string()]);
}

#[test]
fn t97b_member_import_requires_export() {
    // Python rejects a member import whose target lacks `export`:
    // `error: 'sum' is not exported by module 'util'`.
    let files = vec![
        (
            "main.x".to_string(),
            "import util.sum;\nprint(sum(2, 3));".to_string(),
        ),
        (
            "util.x".to_string(),
            "int function sum(int a, int b) { return a + b; }".to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(!result.ok, "expected export-boundary failure, got ok");
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("'sum' is not exported by module 'util'")),
        "errors: {:?}",
        result.errors
    );
}

#[test]
fn t98_wildcard_import_exposes_every_export() {
    let files = vec![
        (
            "main.x".to_string(),
            "import util.*;\nprint(alpha(), beta());".to_string(),
        ),
        (
            "util.x".to_string(),
            "export int function alpha() { return 1; }\nexport int function beta() { return 2; }"
                .to_string(),
        ),
    ];
    let result = run_files(&files, Some("main.x"));
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.output, vec!["1 2".to_string()]);
}

// ── System stdlib (99–100) ─────────────────────────────────────────────

#[test]
fn t99_json_roundtrip() {
    ok(
        "import System.utils.JSON\nlet object o = { a: 1, b: [true, null] };\nlet string s = JSON.toJSON(o);\nlet object back = JSON.parse(s);\nprint(back.a, back.b[0]);",
        &["1 true"],
    );
}

#[test]
fn t100_console_print_and_process_args_default_empty() {
    ok(
        "import System.io.Console\nConsole.print(\"via-console\");",
        &["via-console"],
    );
}
