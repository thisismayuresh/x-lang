//! Generated 2x-coverage matrix for `nullish_objects` (Todo #32).
//! Each case is a distinct X expression run through the public API.

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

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

#[test]
fn nullish_objects_0001() {
    ok("import System.utils.JSON\nprint(null ?? 5)", &["5"]);
}

#[test]
fn nullish_objects_0002() {
    ok(
        "import System.utils.JSON\nprint(null ?? \"fallback\")",
        &["fallback"],
    );
}

#[test]
fn nullish_objects_0003() {
    ok("import System.utils.JSON\nprint(null ?? null)", &["null"]);
}

#[test]
fn nullish_objects_0004() {
    ok("import System.utils.JSON\nprint(typeOf(null))", &["object"]);
}

#[test]
fn nullish_objects_0005() {
    ok("import System.utils.JSON\nprint(undefined ?? 5)", &["5"]);
}

#[test]
fn nullish_objects_0006() {
    ok(
        "import System.utils.JSON\nprint(undefined ?? \"fallback\")",
        &["fallback"],
    );
}

#[test]
fn nullish_objects_0007() {
    ok(
        "import System.utils.JSON\nprint(undefined ?? null)",
        &["null"],
    );
}

#[test]
fn nullish_objects_0008() {
    ok(
        "import System.utils.JSON\nprint(typeOf(undefined))",
        &["object"],
    );
}

#[test]
fn nullish_objects_0009() {
    ok("import System.utils.JSON\nprint(0 ?? 5)", &["0"]);
}

#[test]
fn nullish_objects_0010() {
    ok("import System.utils.JSON\nprint(0 ?? \"fallback\")", &["0"]);
}

#[test]
fn nullish_objects_0011() {
    ok("import System.utils.JSON\nprint(0 ?? null)", &["0"]);
}

#[test]
fn nullish_objects_0012() {
    ok("import System.utils.JSON\nprint(typeOf(0))", &["number"]);
}

#[test]
fn nullish_objects_0013() {
    ok("import System.utils.JSON\nprint(1 ?? 5)", &["1"]);
}

#[test]
fn nullish_objects_0014() {
    ok("import System.utils.JSON\nprint(1 ?? \"fallback\")", &["1"]);
}

#[test]
fn nullish_objects_0015() {
    ok("import System.utils.JSON\nprint(1 ?? null)", &["1"]);
}

#[test]
fn nullish_objects_0016() {
    ok("import System.utils.JSON\nprint(typeOf(1))", &["number"]);
}

#[test]
fn nullish_objects_0017() {
    ok("import System.utils.JSON\nprint(-1 ?? 5)", &["-1"]);
}

#[test]
fn nullish_objects_0018() {
    ok(
        "import System.utils.JSON\nprint(-1 ?? \"fallback\")",
        &["-1"],
    );
}

#[test]
fn nullish_objects_0019() {
    ok("import System.utils.JSON\nprint(-1 ?? null)", &["-1"]);
}

#[test]
fn nullish_objects_0020() {
    ok("import System.utils.JSON\nprint(typeOf(-1))", &["number"]);
}

#[test]
fn nullish_objects_0021() {
    ok("import System.utils.JSON\nprint(false ?? 5)", &["false"]);
}

#[test]
fn nullish_objects_0022() {
    ok(
        "import System.utils.JSON\nprint(false ?? \"fallback\")",
        &["false"],
    );
}

#[test]
fn nullish_objects_0023() {
    ok("import System.utils.JSON\nprint(false ?? null)", &["false"]);
}

#[test]
fn nullish_objects_0024() {
    ok(
        "import System.utils.JSON\nprint(typeOf(false))",
        &["boolean"],
    );
}

#[test]
fn nullish_objects_0025() {
    ok("import System.utils.JSON\nprint(true ?? 5)", &["true"]);
}

#[test]
fn nullish_objects_0026() {
    ok(
        "import System.utils.JSON\nprint(true ?? \"fallback\")",
        &["true"],
    );
}

#[test]
fn nullish_objects_0027() {
    ok("import System.utils.JSON\nprint(true ?? null)", &["true"]);
}

#[test]
fn nullish_objects_0028() {
    ok(
        "import System.utils.JSON\nprint(typeOf(true))",
        &["boolean"],
    );
}

#[test]
fn nullish_objects_0029() {
    ok("import System.utils.JSON\nprint(\"\" ?? 5)", &[""]);
}

#[test]
fn nullish_objects_0030() {
    ok(
        "import System.utils.JSON\nprint(\"\" ?? \"fallback\")",
        &[""],
    );
}

#[test]
fn nullish_objects_0031() {
    ok("import System.utils.JSON\nprint(\"\" ?? null)", &[""]);
}

#[test]
fn nullish_objects_0032() {
    ok("import System.utils.JSON\nprint(typeOf(\"\"))", &["string"]);
}

#[test]
fn nullish_objects_0033() {
    ok("import System.utils.JSON\nprint(\"x\" ?? 5)", &["x"]);
}

#[test]
fn nullish_objects_0034() {
    ok(
        "import System.utils.JSON\nprint(\"x\" ?? \"fallback\")",
        &["x"],
    );
}

#[test]
fn nullish_objects_0035() {
    ok("import System.utils.JSON\nprint(\"x\" ?? null)", &["x"]);
}

#[test]
fn nullish_objects_0036() {
    ok(
        "import System.utils.JSON\nprint(typeOf(\"x\"))",
        &["string"],
    );
}

#[test]
fn nullish_objects_0037() {
    ok("import System.utils.JSON\nprint([] ?? 5)", &["[]"]);
}

#[test]
fn nullish_objects_0038() {
    ok(
        "import System.utils.JSON\nprint([] ?? \"fallback\")",
        &["[]"],
    );
}

#[test]
fn nullish_objects_0039() {
    ok("import System.utils.JSON\nprint([] ?? null)", &["[]"]);
}

#[test]
fn nullish_objects_0040() {
    ok("import System.utils.JSON\nprint(typeOf([]))", &["Array"]);
}

#[test]
fn nullish_objects_0041() {
    ok("import System.utils.JSON\nprint([1] ?? 5)", &["[1]"]);
}

#[test]
fn nullish_objects_0042() {
    ok(
        "import System.utils.JSON\nprint([1] ?? \"fallback\")",
        &["[1]"],
    );
}

#[test]
fn nullish_objects_0043() {
    ok("import System.utils.JSON\nprint([1] ?? null)", &["[1]"]);
}

#[test]
fn nullish_objects_0044() {
    ok("import System.utils.JSON\nprint(typeOf([1]))", &["Array"]);
}

#[test]
fn nullish_objects_0045() {
    ok("import System.utils.JSON\nprint({} ?? 5)", &["{}"]);
}

#[test]
fn nullish_objects_0046() {
    ok(
        "import System.utils.JSON\nprint({} ?? \"fallback\")",
        &["{}"],
    );
}

#[test]
fn nullish_objects_0047() {
    ok("import System.utils.JSON\nprint({} ?? null)", &["{}"]);
}

#[test]
fn nullish_objects_0048() {
    ok("import System.utils.JSON\nprint(typeOf({}))", &["object"]);
}

#[test]
fn nullish_objects_0049() {
    ok("import System.utils.JSON\nprint({a: 1} ?? 5)", &["{a: 1}"]);
}

#[test]
fn nullish_objects_0050() {
    ok(
        "import System.utils.JSON\nprint({a: 1} ?? \"fallback\")",
        &["{a: 1}"],
    );
}

#[test]
fn nullish_objects_0051() {
    ok(
        "import System.utils.JSON\nprint({a: 1} ?? null)",
        &["{a: 1}"],
    );
}

#[test]
fn nullish_objects_0052() {
    ok(
        "import System.utils.JSON\nprint(typeOf({a: 1}))",
        &["object"],
    );
}

#[test]
fn nullish_objects_0053() {
    ok("import System.utils.JSON\nprint(null?.a)", &["undefined"]);
}

#[test]
fn nullish_objects_0054() {
    ok(
        "import System.utils.JSON\nprint(undefined?.a)",
        &["undefined"],
    );
}

#[test]
fn nullish_objects_0055() {
    ok("import System.utils.JSON\nprint(({a: null})?.a)", &["null"]);
}

#[test]
fn nullish_objects_0056() {
    ok(
        "import System.utils.JSON\nprint(({a: {b: null}})?.a?.b)",
        &["null"],
    );
}

#[test]
fn nullish_objects_0057() {
    ok(
        "import System.utils.JSON\nprint(({a: null})?.a?.b)",
        &["undefined"],
    );
}

#[test]
fn nullish_objects_0058() {
    ok("import System.utils.JSON\nprint([1]?.length)", &["1"]);
}

#[test]
fn nullish_objects_0059() {
    ok("import System.utils.JSON\nprint(\"x\"?.length)", &["1"]);
}

#[test]
fn nullish_objects_0060() {
    ok("import System.utils.JSON\nprint({a: 1})", &["{a: 1}"]);
}

#[test]
fn nullish_objects_0061() {
    ok(
        "import System.utils.JSON\nprint({a: 1, b: 2})",
        &["{a: 1, b: 2}"],
    );
}

#[test]
fn nullish_objects_0062() {
    ok(
        "import System.utils.JSON\nprint({name: \"Maya\", age: 21})",
        &["{name: Maya, age: 21}"],
    );
}

#[test]
fn nullish_objects_0063() {
    ok(
        "import System.utils.JSON\nprint({a: {b: 3}})",
        &["{a: {b: 3}}"],
    );
}

#[test]
fn nullish_objects_0064() {
    ok(
        "import System.utils.JSON\nprint(true ? \"yes\" : \"no\")",
        &["yes"],
    );
}

#[test]
fn nullish_objects_0065() {
    ok("import System.utils.JSON\nprint(true ? 1 : 2)", &["1"]);
}

#[test]
fn nullish_objects_0066() {
    ok(
        "import System.utils.JSON\nprint(false ? \"yes\" : \"no\")",
        &["no"],
    );
}

#[test]
fn nullish_objects_0067() {
    ok("import System.utils.JSON\nprint(false ? 1 : 2)", &["2"]);
}

#[test]
fn nullish_objects_0068() {
    ok(
        "import System.utils.JSON\nprint(null ? \"yes\" : \"no\")",
        &["no"],
    );
}

#[test]
fn nullish_objects_0069() {
    ok("import System.utils.JSON\nprint(null ? 1 : 2)", &["2"]);
}

#[test]
fn nullish_objects_0070() {
    ok(
        "import System.utils.JSON\nprint(0 ? \"yes\" : \"no\")",
        &["no"],
    );
}

#[test]
fn nullish_objects_0071() {
    ok("import System.utils.JSON\nprint(0 ? 1 : 2)", &["2"]);
}

#[test]
fn nullish_objects_0072() {
    ok(
        "import System.utils.JSON\nprint(1 ? \"yes\" : \"no\")",
        &["yes"],
    );
}

#[test]
fn nullish_objects_0073() {
    ok("import System.utils.JSON\nprint(1 ? 1 : 2)", &["1"]);
}

#[test]
fn nullish_objects_0074() {
    ok(
        "import System.utils.JSON\nprint(\"\" ? \"yes\" : \"no\")",
        &["no"],
    );
}

#[test]
fn nullish_objects_0075() {
    ok("import System.utils.JSON\nprint(\"\" ? 1 : 2)", &["2"]);
}

#[test]
fn nullish_objects_0076() {
    ok(
        "import System.utils.JSON\nprint(\"x\" ? \"yes\" : \"no\")",
        &["yes"],
    );
}

#[test]
fn nullish_objects_0077() {
    ok("import System.utils.JSON\nprint(\"x\" ? 1 : 2)", &["1"]);
}

#[test]
fn nullish_objects_0078() {
    ok("import System.utils.JSON\nprint(true && true)", &["true"]);
}

#[test]
fn nullish_objects_0079() {
    ok("import System.utils.JSON\nprint(true || true)", &["true"]);
}

#[test]
fn nullish_objects_0080() {
    ok("import System.utils.JSON\nprint(true && false)", &["false"]);
}

#[test]
fn nullish_objects_0081() {
    ok("import System.utils.JSON\nprint(true || false)", &["true"]);
}

#[test]
fn nullish_objects_0082() {
    ok("import System.utils.JSON\nprint(true && null)", &["false"]);
}

#[test]
fn nullish_objects_0083() {
    ok("import System.utils.JSON\nprint(true || null)", &["true"]);
}

#[test]
fn nullish_objects_0084() {
    ok("import System.utils.JSON\nprint(true && 0)", &["false"]);
}

#[test]
fn nullish_objects_0085() {
    ok("import System.utils.JSON\nprint(true || 0)", &["true"]);
}

#[test]
fn nullish_objects_0086() {
    ok("import System.utils.JSON\nprint(true && 1)", &["true"]);
}

#[test]
fn nullish_objects_0087() {
    ok("import System.utils.JSON\nprint(true || 1)", &["true"]);
}

#[test]
fn nullish_objects_0088() {
    ok("import System.utils.JSON\nprint(false && true)", &["false"]);
}

#[test]
fn nullish_objects_0089() {
    ok("import System.utils.JSON\nprint(false || true)", &["true"]);
}

#[test]
fn nullish_objects_0090() {
    ok(
        "import System.utils.JSON\nprint(false && false)",
        &["false"],
    );
}

#[test]
fn nullish_objects_0091() {
    ok(
        "import System.utils.JSON\nprint(false || false)",
        &["false"],
    );
}

#[test]
fn nullish_objects_0092() {
    ok("import System.utils.JSON\nprint(false && null)", &["false"]);
}

#[test]
fn nullish_objects_0093() {
    ok("import System.utils.JSON\nprint(false || null)", &["false"]);
}

#[test]
fn nullish_objects_0094() {
    ok("import System.utils.JSON\nprint(false && 0)", &["false"]);
}

#[test]
fn nullish_objects_0095() {
    ok("import System.utils.JSON\nprint(false || 0)", &["false"]);
}

#[test]
fn nullish_objects_0096() {
    ok("import System.utils.JSON\nprint(false && 1)", &["false"]);
}

#[test]
fn nullish_objects_0097() {
    ok("import System.utils.JSON\nprint(false || 1)", &["true"]);
}

#[test]
fn nullish_objects_0098() {
    ok("import System.utils.JSON\nprint(null && true)", &["false"]);
}

#[test]
fn nullish_objects_0099() {
    ok("import System.utils.JSON\nprint(null || true)", &["true"]);
}

#[test]
fn nullish_objects_0100() {
    ok("import System.utils.JSON\nprint(null && false)", &["false"]);
}

#[test]
fn nullish_objects_0101() {
    ok("import System.utils.JSON\nprint(null || false)", &["false"]);
}

#[test]
fn nullish_objects_0102() {
    ok("import System.utils.JSON\nprint(null && null)", &["false"]);
}

#[test]
fn nullish_objects_0103() {
    ok("import System.utils.JSON\nprint(null || null)", &["false"]);
}

#[test]
fn nullish_objects_0104() {
    ok("import System.utils.JSON\nprint(null && 0)", &["false"]);
}

#[test]
fn nullish_objects_0105() {
    ok("import System.utils.JSON\nprint(null || 0)", &["false"]);
}

#[test]
fn nullish_objects_0106() {
    ok("import System.utils.JSON\nprint(null && 1)", &["false"]);
}

#[test]
fn nullish_objects_0107() {
    ok("import System.utils.JSON\nprint(null || 1)", &["true"]);
}

#[test]
fn nullish_objects_0108() {
    ok("import System.utils.JSON\nprint(0 && true)", &["false"]);
}

#[test]
fn nullish_objects_0109() {
    ok("import System.utils.JSON\nprint(0 || true)", &["true"]);
}

#[test]
fn nullish_objects_0110() {
    ok("import System.utils.JSON\nprint(0 && false)", &["false"]);
}

#[test]
fn nullish_objects_0111() {
    ok("import System.utils.JSON\nprint(0 || false)", &["false"]);
}

#[test]
fn nullish_objects_0112() {
    ok("import System.utils.JSON\nprint(0 && null)", &["false"]);
}

#[test]
fn nullish_objects_0113() {
    ok("import System.utils.JSON\nprint(0 || null)", &["false"]);
}

#[test]
fn nullish_objects_0114() {
    ok("import System.utils.JSON\nprint(0 && 0)", &["false"]);
}

#[test]
fn nullish_objects_0115() {
    ok("import System.utils.JSON\nprint(0 || 0)", &["false"]);
}

#[test]
fn nullish_objects_0116() {
    ok("import System.utils.JSON\nprint(0 && 1)", &["false"]);
}

#[test]
fn nullish_objects_0117() {
    ok("import System.utils.JSON\nprint(0 || 1)", &["true"]);
}

#[test]
fn nullish_objects_0118() {
    ok("import System.utils.JSON\nprint(1 && true)", &["true"]);
}

#[test]
fn nullish_objects_0119() {
    ok("import System.utils.JSON\nprint(1 || true)", &["true"]);
}

#[test]
fn nullish_objects_0120() {
    ok("import System.utils.JSON\nprint(1 && false)", &["false"]);
}

#[test]
fn nullish_objects_0121() {
    ok("import System.utils.JSON\nprint(1 || false)", &["true"]);
}

#[test]
fn nullish_objects_0122() {
    ok("import System.utils.JSON\nprint(1 && null)", &["false"]);
}

#[test]
fn nullish_objects_0123() {
    ok("import System.utils.JSON\nprint(1 || null)", &["true"]);
}

#[test]
fn nullish_objects_0124() {
    ok("import System.utils.JSON\nprint(1 && 0)", &["false"]);
}

#[test]
fn nullish_objects_0125() {
    ok("import System.utils.JSON\nprint(1 || 0)", &["true"]);
}

#[test]
fn nullish_objects_0126() {
    ok("import System.utils.JSON\nprint(1 && 1)", &["true"]);
}

#[test]
fn nullish_objects_0127() {
    ok("import System.utils.JSON\nprint(1 || 1)", &["true"]);
}

#[test]
fn nullish_objects_0128() {
    ok(
        "import System.utils.JSON\nprint(JSON.stringify(JSON.parse(\"{\\\"a\\\": 1}\")))",
        &["{\"a\":1}"],
    );
}

#[test]
fn nullish_objects_0129() {
    ok(
        "import System.utils.JSON\nprint(JSON.stringify(JSON.parse(\"[1, 2, 3]\")))",
        &["[1,2,3]"],
    );
}

#[test]
fn nullish_objects_0130() {
    ok(
        "import System.utils.JSON\nprint(JSON.stringify(JSON.parse(\"\\\"hi\\\"\")))",
        &["\"hi\""],
    );
}

#[test]
fn nullish_objects_0131() {
    ok(
        "import System.utils.JSON\nprint(JSON.stringify(JSON.parse(\"true\")))",
        &["true"],
    );
}

#[test]
fn nullish_objects_0132() {
    ok(
        "import System.utils.JSON\nprint(JSON.stringify(JSON.parse(\"null\")))",
        &["null"],
    );
}
