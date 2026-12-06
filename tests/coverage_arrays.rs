//! Generated 2x-coverage matrix for arrays (Todo #32).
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

#[test]
fn arrays_0001() {
    ok("print([].length)", &["0"]);
}

#[test]
fn arrays_0002() {
    ok("print([].join(\",\"))", &[""]);
}

#[test]
fn arrays_0003() {
    ok("print([].join(\"-\"))", &[""]);
}

#[test]
fn arrays_0004() {
    ok("print([].slice(-6))", &["[]"]);
}

#[test]
fn arrays_0005() {
    ok("print([].slice(-2))", &["[]"]);
}

#[test]
fn arrays_0006() {
    ok("print([].slice(-1))", &["[]"]);
}

#[test]
fn arrays_0007() {
    ok("print([].slice(0))", &["[]"]);
}

#[test]
fn arrays_0008() {
    ok("print([].slice(1))", &["[]"]);
}

#[test]
fn arrays_0009() {
    ok("print([].slice(3))", &["[]"]);
}

#[test]
fn arrays_0010() {
    ok("print([].slice(10))", &["[]"]);
}

#[test]
fn arrays_0011() {
    ok("print([].slice(-6, 3))", &["[]"]);
}

#[test]
fn arrays_0012() {
    ok("print([].slice(-2, 8))", &["[]"]);
}

#[test]
fn arrays_0013() {
    ok("print([].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0014() {
    ok("print([].slice(0, 2))", &["[]"]);
}

#[test]
fn arrays_0015() {
    ok("print([].slice(1, 3))", &["[]"]);
}

#[test]
fn arrays_0016() {
    ok("print([].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0017() {
    ok("print([].slice(0, 20))", &["[]"]);
}

#[test]
fn arrays_0018() {
    ok("print([].concat([]))", &["[]"]);
}

#[test]
fn arrays_0019() {
    ok("print([].concat([9]))", &["[9]"]);
}

#[test]
fn arrays_0020() {
    ok("print([].concat([7, 8]))", &["[7, 8]"]);
}

#[test]
fn arrays_0021() {
    ok("print([].map((n) => n + -1))", &["[]"]);
}

#[test]
fn arrays_0022() {
    ok("print([].filter((n) => n > -1))", &["[]"]);
}

#[test]
fn arrays_0023() {
    ok("print([].map((n) => n + 0))", &["[]"]);
}

#[test]
fn arrays_0024() {
    ok("print([].filter((n) => n > 0))", &["[]"]);
}

#[test]
fn arrays_0025() {
    ok("print([].map((n) => n + 1))", &["[]"]);
}

#[test]
fn arrays_0026() {
    ok("print([].filter((n) => n > 1))", &["[]"]);
}

#[test]
fn arrays_0027() {
    ok("print([].map((n) => n + 2))", &["[]"]);
}

#[test]
fn arrays_0028() {
    ok("print([].filter((n) => n > 2))", &["[]"]);
}

#[test]
fn arrays_0029() {
    ok("print([].reduce((x, y) => x + y, 0))", &["0"]);
}

#[test]
fn arrays_0030() {
    ok("print([].reduce((x, y) => x + y, 10))", &["10"]);
}

#[test]
fn arrays_0031() {
    ok("print([].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0032() {
    ok("print([].contains(-1))", &["false"]);
}

#[test]
fn arrays_0033() {
    ok("print([].push(-1))", &["null"]);
}

#[test]
fn arrays_0034() {
    ok("print([].add(-1))", &["null"]);
}

#[test]
fn arrays_0035() {
    ok("print([].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0036() {
    ok("print([].contains(0))", &["false"]);
}

#[test]
fn arrays_0037() {
    ok("print([].push(0))", &["null"]);
}

#[test]
fn arrays_0038() {
    ok("print([].add(0))", &["null"]);
}

#[test]
fn arrays_0039() {
    ok("print([].indexOf(1))", &["-1"]);
}

#[test]
fn arrays_0040() {
    ok("print([].contains(1))", &["false"]);
}

#[test]
fn arrays_0041() {
    ok("print([].push(1))", &["null"]);
}

#[test]
fn arrays_0042() {
    ok("print([].add(1))", &["null"]);
}

#[test]
fn arrays_0043() {
    ok("print([].indexOf(3))", &["-1"]);
}

#[test]
fn arrays_0044() {
    ok("print([].contains(3))", &["false"]);
}

#[test]
fn arrays_0045() {
    ok("print([].push(3))", &["null"]);
}

#[test]
fn arrays_0046() {
    ok("print([].add(3))", &["null"]);
}

#[test]
fn arrays_0047() {
    ok("print([].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0048() {
    ok("print([].contains(9))", &["false"]);
}

#[test]
fn arrays_0049() {
    ok("print([].push(9))", &["null"]);
}

#[test]
fn arrays_0050() {
    ok("print([].add(9))", &["null"]);
}

#[test]
fn arrays_0051() {
    ok("print([].reverse())", &["[]"]);
}

#[test]
fn arrays_0052() {
    ok("print([].sort())", &["[]"]);
}

#[test]
fn arrays_0053() {
    ok("print([1].length)", &["1"]);
}

#[test]
fn arrays_0054() {
    ok("print([1].join(\",\"))", &["1"]);
}

#[test]
fn arrays_0055() {
    ok("print([1].join(\"-\"))", &["1"]);
}

#[test]
fn arrays_0056() {
    ok("print([1].slice(-6))", &["[1]"]);
}

#[test]
fn arrays_0057() {
    ok("print([1].slice(-2))", &["[1]"]);
}

#[test]
fn arrays_0058() {
    ok("print([1].slice(-1))", &["[1]"]);
}

#[test]
fn arrays_0059() {
    ok("print([1].slice(0))", &["[1]"]);
}

#[test]
fn arrays_0060() {
    ok("print([1].slice(1))", &["[]"]);
}

#[test]
fn arrays_0061() {
    ok("print([1].slice(3))", &["[]"]);
}

#[test]
fn arrays_0062() {
    ok("print([1].slice(10))", &["[]"]);
}

#[test]
fn arrays_0063() {
    ok("print([1].slice(-6, 3))", &["[1]"]);
}

#[test]
fn arrays_0064() {
    ok("print([1].slice(-2, 8))", &["[1]"]);
}

#[test]
fn arrays_0065() {
    ok("print([1].slice(-1, 1))", &["[1]"]);
}

#[test]
fn arrays_0066() {
    ok("print([1].slice(0, 2))", &["[1]"]);
}

#[test]
fn arrays_0067() {
    ok("print([1].slice(1, 3))", &["[]"]);
}

#[test]
fn arrays_0068() {
    ok("print([1].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0069() {
    ok("print([1].slice(0, 20))", &["[1]"]);
}

#[test]
fn arrays_0070() {
    ok("print([1].concat([]))", &["[1]"]);
}

#[test]
fn arrays_0071() {
    ok("print([1].concat([9]))", &["[1, 9]"]);
}

#[test]
fn arrays_0072() {
    ok("print([1].concat([7, 8]))", &["[1, 7, 8]"]);
}

#[test]
fn arrays_0073() {
    ok("print([1].map((n) => n + -1))", &["[0]"]);
}

#[test]
fn arrays_0074() {
    ok("print([1].filter((n) => n > -1))", &["[1]"]);
}

#[test]
fn arrays_0075() {
    ok("print([1].map((n) => n + 0))", &["[1]"]);
}

#[test]
fn arrays_0076() {
    ok("print([1].filter((n) => n > 0))", &["[1]"]);
}

#[test]
fn arrays_0077() {
    ok("print([1].map((n) => n + 1))", &["[2]"]);
}

#[test]
fn arrays_0078() {
    ok("print([1].filter((n) => n > 1))", &["[]"]);
}

#[test]
fn arrays_0079() {
    ok("print([1].map((n) => n + 2))", &["[3]"]);
}

#[test]
fn arrays_0080() {
    ok("print([1].filter((n) => n > 2))", &["[]"]);
}

#[test]
fn arrays_0081() {
    ok("print([1].reduce((x, y) => x + y, 0))", &["1"]);
}

#[test]
fn arrays_0082() {
    ok("print([1].reduce((x, y) => x + y, 10))", &["11"]);
}

#[test]
fn arrays_0083() {
    ok("print([1].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0084() {
    ok("print([1].contains(-1))", &["false"]);
}

#[test]
fn arrays_0085() {
    ok("print([1].push(-1))", &["null"]);
}

#[test]
fn arrays_0086() {
    ok("print([1].add(-1))", &["null"]);
}

#[test]
fn arrays_0087() {
    ok("print([1].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0088() {
    ok("print([1].contains(0))", &["false"]);
}

#[test]
fn arrays_0089() {
    ok("print([1].push(0))", &["null"]);
}

#[test]
fn arrays_0090() {
    ok("print([1].add(0))", &["null"]);
}

#[test]
fn arrays_0091() {
    ok("print([1].indexOf(1))", &["0"]);
}

#[test]
fn arrays_0092() {
    ok("print([1].contains(1))", &["true"]);
}

#[test]
fn arrays_0093() {
    ok("print([1].push(1))", &["null"]);
}

#[test]
fn arrays_0094() {
    ok("print([1].add(1))", &["null"]);
}

#[test]
fn arrays_0095() {
    ok("print([1].indexOf(3))", &["-1"]);
}

#[test]
fn arrays_0096() {
    ok("print([1].contains(3))", &["false"]);
}

#[test]
fn arrays_0097() {
    ok("print([1].push(3))", &["null"]);
}

#[test]
fn arrays_0098() {
    ok("print([1].add(3))", &["null"]);
}

#[test]
fn arrays_0099() {
    ok("print([1].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0100() {
    ok("print([1].contains(9))", &["false"]);
}

#[test]
fn arrays_0101() {
    ok("print([1].push(9))", &["null"]);
}

#[test]
fn arrays_0102() {
    ok("print([1].add(9))", &["null"]);
}

#[test]
fn arrays_0103() {
    ok("print([1].pop())", &["1"]);
}

#[test]
fn arrays_0104() {
    ok("print([1].reverse())", &["[1]"]);
}

#[test]
fn arrays_0105() {
    ok("print([1].sort())", &["[1]"]);
}

#[test]
fn arrays_0106() {
    err(
        "print([1][-1])",
        "Cannot access index -1: out of range for array of length 1",
    );
}

#[test]
fn arrays_0107() {
    ok("print([1][0])", &["1"]);
}

#[test]
fn arrays_0108() {
    ok("print([1, 2, 3].length)", &["3"]);
}

#[test]
fn arrays_0109() {
    ok("print([1, 2, 3].join(\",\"))", &["1,2,3"]);
}

#[test]
fn arrays_0110() {
    ok("print([1, 2, 3].join(\"-\"))", &["1-2-3"]);
}

#[test]
fn arrays_0111() {
    ok("print([1, 2, 3].slice(-6))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0112() {
    ok("print([1, 2, 3].slice(-2))", &["[2, 3]"]);
}

#[test]
fn arrays_0113() {
    ok("print([1, 2, 3].slice(-1))", &["[3]"]);
}

#[test]
fn arrays_0114() {
    ok("print([1, 2, 3].slice(0))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0115() {
    ok("print([1, 2, 3].slice(1))", &["[2, 3]"]);
}

#[test]
fn arrays_0116() {
    ok("print([1, 2, 3].slice(3))", &["[]"]);
}

#[test]
fn arrays_0117() {
    ok("print([1, 2, 3].slice(10))", &["[]"]);
}

#[test]
fn arrays_0118() {
    ok("print([1, 2, 3].slice(-6, 3))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0119() {
    ok("print([1, 2, 3].slice(-2, 8))", &["[2, 3]"]);
}

#[test]
fn arrays_0120() {
    ok("print([1, 2, 3].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0121() {
    ok("print([1, 2, 3].slice(0, 2))", &["[1, 2]"]);
}

#[test]
fn arrays_0122() {
    ok("print([1, 2, 3].slice(1, 3))", &["[2, 3]"]);
}

#[test]
fn arrays_0123() {
    ok("print([1, 2, 3].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0124() {
    ok("print([1, 2, 3].slice(0, 20))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0125() {
    ok("print([1, 2, 3].concat([]))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0126() {
    ok("print([1, 2, 3].concat([9]))", &["[1, 2, 3, 9]"]);
}

#[test]
fn arrays_0127() {
    ok("print([1, 2, 3].concat([7, 8]))", &["[1, 2, 3, 7, 8]"]);
}

#[test]
fn arrays_0128() {
    ok("print([1, 2, 3].map((n) => n + -1))", &["[0, 1, 2]"]);
}

#[test]
fn arrays_0129() {
    ok("print([1, 2, 3].filter((n) => n > -1))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0130() {
    ok("print([1, 2, 3].map((n) => n + 0))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0131() {
    ok("print([1, 2, 3].filter((n) => n > 0))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0132() {
    ok("print([1, 2, 3].map((n) => n + 1))", &["[2, 3, 4]"]);
}

#[test]
fn arrays_0133() {
    ok("print([1, 2, 3].filter((n) => n > 1))", &["[2, 3]"]);
}

#[test]
fn arrays_0134() {
    ok("print([1, 2, 3].map((n) => n + 2))", &["[3, 4, 5]"]);
}

#[test]
fn arrays_0135() {
    ok("print([1, 2, 3].filter((n) => n > 2))", &["[3]"]);
}

#[test]
fn arrays_0136() {
    ok("print([1, 2, 3].reduce((x, y) => x + y, 0))", &["6"]);
}

#[test]
fn arrays_0137() {
    ok("print([1, 2, 3].reduce((x, y) => x + y, 10))", &["16"]);
}

#[test]
fn arrays_0138() {
    ok("print([1, 2, 3].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0139() {
    ok("print([1, 2, 3].contains(-1))", &["false"]);
}

#[test]
fn arrays_0140() {
    ok("print([1, 2, 3].push(-1))", &["null"]);
}

#[test]
fn arrays_0141() {
    ok("print([1, 2, 3].add(-1))", &["null"]);
}

#[test]
fn arrays_0142() {
    ok("print([1, 2, 3].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0143() {
    ok("print([1, 2, 3].contains(0))", &["false"]);
}

#[test]
fn arrays_0144() {
    ok("print([1, 2, 3].push(0))", &["null"]);
}

#[test]
fn arrays_0145() {
    ok("print([1, 2, 3].add(0))", &["null"]);
}

#[test]
fn arrays_0146() {
    ok("print([1, 2, 3].indexOf(1))", &["0"]);
}

#[test]
fn arrays_0147() {
    ok("print([1, 2, 3].contains(1))", &["true"]);
}

#[test]
fn arrays_0148() {
    ok("print([1, 2, 3].push(1))", &["null"]);
}

#[test]
fn arrays_0149() {
    ok("print([1, 2, 3].add(1))", &["null"]);
}

#[test]
fn arrays_0150() {
    ok("print([1, 2, 3].indexOf(3))", &["2"]);
}

#[test]
fn arrays_0151() {
    ok("print([1, 2, 3].contains(3))", &["true"]);
}

#[test]
fn arrays_0152() {
    ok("print([1, 2, 3].push(3))", &["null"]);
}

#[test]
fn arrays_0153() {
    ok("print([1, 2, 3].add(3))", &["null"]);
}

#[test]
fn arrays_0154() {
    ok("print([1, 2, 3].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0155() {
    ok("print([1, 2, 3].contains(9))", &["false"]);
}

#[test]
fn arrays_0156() {
    ok("print([1, 2, 3].push(9))", &["null"]);
}

#[test]
fn arrays_0157() {
    ok("print([1, 2, 3].add(9))", &["null"]);
}

#[test]
fn arrays_0158() {
    ok("print([1, 2, 3].pop())", &["3"]);
}

#[test]
fn arrays_0159() {
    ok("print([1, 2, 3].reverse())", &["[3, 2, 1]"]);
}

#[test]
fn arrays_0160() {
    ok("print([1, 2, 3].sort())", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0161() {
    err(
        "print([1, 2, 3][-1])",
        "Cannot access index -1: out of range for array of length 3",
    );
}

#[test]
fn arrays_0162() {
    ok("print([1, 2, 3][0])", &["1"]);
}

#[test]
fn arrays_0163() {
    ok("print([1, 2, 3][1])", &["2"]);
}

#[test]
fn arrays_0164() {
    ok("print([3, 1, 2].length)", &["3"]);
}

#[test]
fn arrays_0165() {
    ok("print([3, 1, 2].join(\",\"))", &["3,1,2"]);
}

#[test]
fn arrays_0166() {
    ok("print([3, 1, 2].join(\"-\"))", &["3-1-2"]);
}

#[test]
fn arrays_0167() {
    ok("print([3, 1, 2].slice(-6))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0168() {
    ok("print([3, 1, 2].slice(-2))", &["[1, 2]"]);
}

#[test]
fn arrays_0169() {
    ok("print([3, 1, 2].slice(-1))", &["[2]"]);
}

#[test]
fn arrays_0170() {
    ok("print([3, 1, 2].slice(0))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0171() {
    ok("print([3, 1, 2].slice(1))", &["[1, 2]"]);
}

#[test]
fn arrays_0172() {
    ok("print([3, 1, 2].slice(3))", &["[]"]);
}

#[test]
fn arrays_0173() {
    ok("print([3, 1, 2].slice(10))", &["[]"]);
}

#[test]
fn arrays_0174() {
    ok("print([3, 1, 2].slice(-6, 3))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0175() {
    ok("print([3, 1, 2].slice(-2, 8))", &["[1, 2]"]);
}

#[test]
fn arrays_0176() {
    ok("print([3, 1, 2].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0177() {
    ok("print([3, 1, 2].slice(0, 2))", &["[3, 1]"]);
}

#[test]
fn arrays_0178() {
    ok("print([3, 1, 2].slice(1, 3))", &["[1, 2]"]);
}

#[test]
fn arrays_0179() {
    ok("print([3, 1, 2].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0180() {
    ok("print([3, 1, 2].slice(0, 20))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0181() {
    ok("print([3, 1, 2].concat([]))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0182() {
    ok("print([3, 1, 2].concat([9]))", &["[3, 1, 2, 9]"]);
}

#[test]
fn arrays_0183() {
    ok("print([3, 1, 2].concat([7, 8]))", &["[3, 1, 2, 7, 8]"]);
}

#[test]
fn arrays_0184() {
    ok("print([3, 1, 2].map((n) => n + -1))", &["[2, 0, 1]"]);
}

#[test]
fn arrays_0185() {
    ok("print([3, 1, 2].filter((n) => n > -1))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0186() {
    ok("print([3, 1, 2].map((n) => n + 0))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0187() {
    ok("print([3, 1, 2].filter((n) => n > 0))", &["[3, 1, 2]"]);
}

#[test]
fn arrays_0188() {
    ok("print([3, 1, 2].map((n) => n + 1))", &["[4, 2, 3]"]);
}

#[test]
fn arrays_0189() {
    ok("print([3, 1, 2].filter((n) => n > 1))", &["[3, 2]"]);
}

#[test]
fn arrays_0190() {
    ok("print([3, 1, 2].map((n) => n + 2))", &["[5, 3, 4]"]);
}

#[test]
fn arrays_0191() {
    ok("print([3, 1, 2].filter((n) => n > 2))", &["[3]"]);
}

#[test]
fn arrays_0192() {
    ok("print([3, 1, 2].reduce((x, y) => x + y, 0))", &["6"]);
}

#[test]
fn arrays_0193() {
    ok("print([3, 1, 2].reduce((x, y) => x + y, 10))", &["16"]);
}

#[test]
fn arrays_0194() {
    ok("print([3, 1, 2].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0195() {
    ok("print([3, 1, 2].contains(-1))", &["false"]);
}

#[test]
fn arrays_0196() {
    ok("print([3, 1, 2].push(-1))", &["null"]);
}

#[test]
fn arrays_0197() {
    ok("print([3, 1, 2].add(-1))", &["null"]);
}

#[test]
fn arrays_0198() {
    ok("print([3, 1, 2].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0199() {
    ok("print([3, 1, 2].contains(0))", &["false"]);
}

#[test]
fn arrays_0200() {
    ok("print([3, 1, 2].push(0))", &["null"]);
}

#[test]
fn arrays_0201() {
    ok("print([3, 1, 2].add(0))", &["null"]);
}

#[test]
fn arrays_0202() {
    ok("print([3, 1, 2].indexOf(1))", &["1"]);
}

#[test]
fn arrays_0203() {
    ok("print([3, 1, 2].contains(1))", &["true"]);
}

#[test]
fn arrays_0204() {
    ok("print([3, 1, 2].push(1))", &["null"]);
}

#[test]
fn arrays_0205() {
    ok("print([3, 1, 2].add(1))", &["null"]);
}

#[test]
fn arrays_0206() {
    ok("print([3, 1, 2].indexOf(3))", &["0"]);
}

#[test]
fn arrays_0207() {
    ok("print([3, 1, 2].contains(3))", &["true"]);
}

#[test]
fn arrays_0208() {
    ok("print([3, 1, 2].push(3))", &["null"]);
}

#[test]
fn arrays_0209() {
    ok("print([3, 1, 2].add(3))", &["null"]);
}

#[test]
fn arrays_0210() {
    ok("print([3, 1, 2].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0211() {
    ok("print([3, 1, 2].contains(9))", &["false"]);
}

#[test]
fn arrays_0212() {
    ok("print([3, 1, 2].push(9))", &["null"]);
}

#[test]
fn arrays_0213() {
    ok("print([3, 1, 2].add(9))", &["null"]);
}

#[test]
fn arrays_0214() {
    ok("print([3, 1, 2].pop())", &["2"]);
}

#[test]
fn arrays_0215() {
    ok("print([3, 1, 2].reverse())", &["[2, 1, 3]"]);
}

#[test]
fn arrays_0216() {
    ok("print([3, 1, 2].sort())", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0217() {
    err(
        "print([3, 1, 2][-1])",
        "Cannot access index -1: out of range for array of length 3",
    );
}

#[test]
fn arrays_0218() {
    ok("print([3, 1, 2][0])", &["3"]);
}

#[test]
fn arrays_0219() {
    ok("print([3, 1, 2][1])", &["1"]);
}

#[test]
fn arrays_0220() {
    ok("print([1, 2, 3, 4].length)", &["4"]);
}

#[test]
fn arrays_0221() {
    ok("print([1, 2, 3, 4].join(\",\"))", &["1,2,3,4"]);
}

#[test]
fn arrays_0222() {
    ok("print([1, 2, 3, 4].join(\"-\"))", &["1-2-3-4"]);
}

#[test]
fn arrays_0223() {
    ok("print([1, 2, 3, 4].slice(-6))", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0224() {
    ok("print([1, 2, 3, 4].slice(-2))", &["[3, 4]"]);
}

#[test]
fn arrays_0225() {
    ok("print([1, 2, 3, 4].slice(-1))", &["[4]"]);
}

#[test]
fn arrays_0226() {
    ok("print([1, 2, 3, 4].slice(0))", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0227() {
    ok("print([1, 2, 3, 4].slice(1))", &["[2, 3, 4]"]);
}

#[test]
fn arrays_0228() {
    ok("print([1, 2, 3, 4].slice(3))", &["[4]"]);
}

#[test]
fn arrays_0229() {
    ok("print([1, 2, 3, 4].slice(10))", &["[]"]);
}

#[test]
fn arrays_0230() {
    ok("print([1, 2, 3, 4].slice(-6, 3))", &["[1, 2, 3]"]);
}

#[test]
fn arrays_0231() {
    ok("print([1, 2, 3, 4].slice(-2, 8))", &["[3, 4]"]);
}

#[test]
fn arrays_0232() {
    ok("print([1, 2, 3, 4].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0233() {
    ok("print([1, 2, 3, 4].slice(0, 2))", &["[1, 2]"]);
}

#[test]
fn arrays_0234() {
    ok("print([1, 2, 3, 4].slice(1, 3))", &["[2, 3]"]);
}

#[test]
fn arrays_0235() {
    ok("print([1, 2, 3, 4].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0236() {
    ok("print([1, 2, 3, 4].slice(0, 20))", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0237() {
    ok("print([1, 2, 3, 4].concat([]))", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0238() {
    ok("print([1, 2, 3, 4].concat([9]))", &["[1, 2, 3, 4, 9]"]);
}

#[test]
fn arrays_0239() {
    ok(
        "print([1, 2, 3, 4].concat([7, 8]))",
        &["[1, 2, 3, 4, 7, 8]"],
    );
}

#[test]
fn arrays_0240() {
    ok("print([1, 2, 3, 4].map((n) => n + -1))", &["[0, 1, 2, 3]"]);
}

#[test]
fn arrays_0241() {
    ok(
        "print([1, 2, 3, 4].filter((n) => n > -1))",
        &["[1, 2, 3, 4]"],
    );
}

#[test]
fn arrays_0242() {
    ok("print([1, 2, 3, 4].map((n) => n + 0))", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0243() {
    ok(
        "print([1, 2, 3, 4].filter((n) => n > 0))",
        &["[1, 2, 3, 4]"],
    );
}

#[test]
fn arrays_0244() {
    ok("print([1, 2, 3, 4].map((n) => n + 1))", &["[2, 3, 4, 5]"]);
}

#[test]
fn arrays_0245() {
    ok("print([1, 2, 3, 4].filter((n) => n > 1))", &["[2, 3, 4]"]);
}

#[test]
fn arrays_0246() {
    ok("print([1, 2, 3, 4].map((n) => n + 2))", &["[3, 4, 5, 6]"]);
}

#[test]
fn arrays_0247() {
    ok("print([1, 2, 3, 4].filter((n) => n > 2))", &["[3, 4]"]);
}

#[test]
fn arrays_0248() {
    ok("print([1, 2, 3, 4].reduce((x, y) => x + y, 0))", &["10"]);
}

#[test]
fn arrays_0249() {
    ok("print([1, 2, 3, 4].reduce((x, y) => x + y, 10))", &["20"]);
}

#[test]
fn arrays_0250() {
    ok("print([1, 2, 3, 4].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0251() {
    ok("print([1, 2, 3, 4].contains(-1))", &["false"]);
}

#[test]
fn arrays_0252() {
    ok("print([1, 2, 3, 4].push(-1))", &["null"]);
}

#[test]
fn arrays_0253() {
    ok("print([1, 2, 3, 4].add(-1))", &["null"]);
}

#[test]
fn arrays_0254() {
    ok("print([1, 2, 3, 4].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0255() {
    ok("print([1, 2, 3, 4].contains(0))", &["false"]);
}

#[test]
fn arrays_0256() {
    ok("print([1, 2, 3, 4].push(0))", &["null"]);
}

#[test]
fn arrays_0257() {
    ok("print([1, 2, 3, 4].add(0))", &["null"]);
}

#[test]
fn arrays_0258() {
    ok("print([1, 2, 3, 4].indexOf(1))", &["0"]);
}

#[test]
fn arrays_0259() {
    ok("print([1, 2, 3, 4].contains(1))", &["true"]);
}

#[test]
fn arrays_0260() {
    ok("print([1, 2, 3, 4].push(1))", &["null"]);
}

#[test]
fn arrays_0261() {
    ok("print([1, 2, 3, 4].add(1))", &["null"]);
}

#[test]
fn arrays_0262() {
    ok("print([1, 2, 3, 4].indexOf(3))", &["2"]);
}

#[test]
fn arrays_0263() {
    ok("print([1, 2, 3, 4].contains(3))", &["true"]);
}

#[test]
fn arrays_0264() {
    ok("print([1, 2, 3, 4].push(3))", &["null"]);
}

#[test]
fn arrays_0265() {
    ok("print([1, 2, 3, 4].add(3))", &["null"]);
}

#[test]
fn arrays_0266() {
    ok("print([1, 2, 3, 4].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0267() {
    ok("print([1, 2, 3, 4].contains(9))", &["false"]);
}

#[test]
fn arrays_0268() {
    ok("print([1, 2, 3, 4].push(9))", &["null"]);
}

#[test]
fn arrays_0269() {
    ok("print([1, 2, 3, 4].add(9))", &["null"]);
}

#[test]
fn arrays_0270() {
    ok("print([1, 2, 3, 4].pop())", &["4"]);
}

#[test]
fn arrays_0271() {
    ok("print([1, 2, 3, 4].reverse())", &["[4, 3, 2, 1]"]);
}

#[test]
fn arrays_0272() {
    ok("print([1, 2, 3, 4].sort())", &["[1, 2, 3, 4]"]);
}

#[test]
fn arrays_0273() {
    err(
        "print([1, 2, 3, 4][-1])",
        "Cannot access index -1: out of range for array of length 4",
    );
}

#[test]
fn arrays_0274() {
    ok("print([1, 2, 3, 4][0])", &["1"]);
}

#[test]
fn arrays_0275() {
    ok("print([1, 2, 3, 4][1])", &["2"]);
}

#[test]
fn arrays_0276() {
    ok("print([0, -1, 5].length)", &["3"]);
}

#[test]
fn arrays_0277() {
    ok("print([0, -1, 5].join(\",\"))", &["0,-1,5"]);
}

#[test]
fn arrays_0278() {
    ok("print([0, -1, 5].join(\"-\"))", &["0--1-5"]);
}

#[test]
fn arrays_0279() {
    ok("print([0, -1, 5].slice(-6))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0280() {
    ok("print([0, -1, 5].slice(-2))", &["[-1, 5]"]);
}

#[test]
fn arrays_0281() {
    ok("print([0, -1, 5].slice(-1))", &["[5]"]);
}

#[test]
fn arrays_0282() {
    ok("print([0, -1, 5].slice(0))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0283() {
    ok("print([0, -1, 5].slice(1))", &["[-1, 5]"]);
}

#[test]
fn arrays_0284() {
    ok("print([0, -1, 5].slice(3))", &["[]"]);
}

#[test]
fn arrays_0285() {
    ok("print([0, -1, 5].slice(10))", &["[]"]);
}

#[test]
fn arrays_0286() {
    ok("print([0, -1, 5].slice(-6, 3))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0287() {
    ok("print([0, -1, 5].slice(-2, 8))", &["[-1, 5]"]);
}

#[test]
fn arrays_0288() {
    ok("print([0, -1, 5].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0289() {
    ok("print([0, -1, 5].slice(0, 2))", &["[0, -1]"]);
}

#[test]
fn arrays_0290() {
    ok("print([0, -1, 5].slice(1, 3))", &["[-1, 5]"]);
}

#[test]
fn arrays_0291() {
    ok("print([0, -1, 5].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0292() {
    ok("print([0, -1, 5].slice(0, 20))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0293() {
    ok("print([0, -1, 5].concat([]))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0294() {
    ok("print([0, -1, 5].concat([9]))", &["[0, -1, 5, 9]"]);
}

#[test]
fn arrays_0295() {
    ok("print([0, -1, 5].concat([7, 8]))", &["[0, -1, 5, 7, 8]"]);
}

#[test]
fn arrays_0296() {
    ok("print([0, -1, 5].map((n) => n + -1))", &["[-1, -2, 4]"]);
}

#[test]
fn arrays_0297() {
    ok("print([0, -1, 5].filter((n) => n > -1))", &["[0, 5]"]);
}

#[test]
fn arrays_0298() {
    ok("print([0, -1, 5].map((n) => n + 0))", &["[0, -1, 5]"]);
}

#[test]
fn arrays_0299() {
    ok("print([0, -1, 5].filter((n) => n > 0))", &["[5]"]);
}

#[test]
fn arrays_0300() {
    ok("print([0, -1, 5].map((n) => n + 1))", &["[1, 0, 6]"]);
}

#[test]
fn arrays_0301() {
    ok("print([0, -1, 5].filter((n) => n > 1))", &["[5]"]);
}

#[test]
fn arrays_0302() {
    ok("print([0, -1, 5].map((n) => n + 2))", &["[2, 1, 7]"]);
}

#[test]
fn arrays_0303() {
    ok("print([0, -1, 5].filter((n) => n > 2))", &["[5]"]);
}

#[test]
fn arrays_0304() {
    ok("print([0, -1, 5].reduce((x, y) => x + y, 0))", &["4"]);
}

#[test]
fn arrays_0305() {
    ok("print([0, -1, 5].reduce((x, y) => x + y, 10))", &["14"]);
}

#[test]
fn arrays_0306() {
    ok("print([0, -1, 5].indexOf(-1))", &["1"]);
}

#[test]
fn arrays_0307() {
    ok("print([0, -1, 5].contains(-1))", &["true"]);
}

#[test]
fn arrays_0308() {
    ok("print([0, -1, 5].push(-1))", &["null"]);
}

#[test]
fn arrays_0309() {
    ok("print([0, -1, 5].add(-1))", &["null"]);
}

#[test]
fn arrays_0310() {
    ok("print([0, -1, 5].indexOf(0))", &["0"]);
}

#[test]
fn arrays_0311() {
    ok("print([0, -1, 5].contains(0))", &["true"]);
}

#[test]
fn arrays_0312() {
    ok("print([0, -1, 5].push(0))", &["null"]);
}

#[test]
fn arrays_0313() {
    ok("print([0, -1, 5].add(0))", &["null"]);
}

#[test]
fn arrays_0314() {
    ok("print([0, -1, 5].indexOf(1))", &["-1"]);
}

#[test]
fn arrays_0315() {
    ok("print([0, -1, 5].contains(1))", &["false"]);
}

#[test]
fn arrays_0316() {
    ok("print([0, -1, 5].push(1))", &["null"]);
}

#[test]
fn arrays_0317() {
    ok("print([0, -1, 5].add(1))", &["null"]);
}

#[test]
fn arrays_0318() {
    ok("print([0, -1, 5].indexOf(3))", &["-1"]);
}

#[test]
fn arrays_0319() {
    ok("print([0, -1, 5].contains(3))", &["false"]);
}

#[test]
fn arrays_0320() {
    ok("print([0, -1, 5].push(3))", &["null"]);
}

#[test]
fn arrays_0321() {
    ok("print([0, -1, 5].add(3))", &["null"]);
}

#[test]
fn arrays_0322() {
    ok("print([0, -1, 5].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0323() {
    ok("print([0, -1, 5].contains(9))", &["false"]);
}

#[test]
fn arrays_0324() {
    ok("print([0, -1, 5].push(9))", &["null"]);
}

#[test]
fn arrays_0325() {
    ok("print([0, -1, 5].add(9))", &["null"]);
}

#[test]
fn arrays_0326() {
    ok("print([0, -1, 5].pop())", &["5"]);
}

#[test]
fn arrays_0327() {
    ok("print([0, -1, 5].reverse())", &["[5, -1, 0]"]);
}

#[test]
fn arrays_0328() {
    ok("print([0, -1, 5].sort())", &["[-1, 0, 5]"]);
}

#[test]
fn arrays_0329() {
    err(
        "print([0, -1, 5][-1])",
        "Cannot access index -1: out of range for array of length 3",
    );
}

#[test]
fn arrays_0330() {
    ok("print([0, -1, 5][0])", &["0"]);
}

#[test]
fn arrays_0331() {
    ok("print([0, -1, 5][1])", &["-1"]);
}

#[test]
fn arrays_0332() {
    ok("print([5, 4, 3, 2, 1].length)", &["5"]);
}

#[test]
fn arrays_0333() {
    ok("print([5, 4, 3, 2, 1].join(\",\"))", &["5,4,3,2,1"]);
}

#[test]
fn arrays_0334() {
    ok("print([5, 4, 3, 2, 1].join(\"-\"))", &["5-4-3-2-1"]);
}

#[test]
fn arrays_0335() {
    ok("print([5, 4, 3, 2, 1].slice(-6))", &["[5, 4, 3, 2, 1]"]);
}

#[test]
fn arrays_0336() {
    ok("print([5, 4, 3, 2, 1].slice(-2))", &["[2, 1]"]);
}

#[test]
fn arrays_0337() {
    ok("print([5, 4, 3, 2, 1].slice(-1))", &["[1]"]);
}

#[test]
fn arrays_0338() {
    ok("print([5, 4, 3, 2, 1].slice(0))", &["[5, 4, 3, 2, 1]"]);
}

#[test]
fn arrays_0339() {
    ok("print([5, 4, 3, 2, 1].slice(1))", &["[4, 3, 2, 1]"]);
}

#[test]
fn arrays_0340() {
    ok("print([5, 4, 3, 2, 1].slice(3))", &["[2, 1]"]);
}

#[test]
fn arrays_0341() {
    ok("print([5, 4, 3, 2, 1].slice(10))", &["[]"]);
}

#[test]
fn arrays_0342() {
    ok("print([5, 4, 3, 2, 1].slice(-6, 3))", &["[5, 4, 3]"]);
}

#[test]
fn arrays_0343() {
    ok("print([5, 4, 3, 2, 1].slice(-2, 8))", &["[2, 1]"]);
}

#[test]
fn arrays_0344() {
    ok("print([5, 4, 3, 2, 1].slice(-1, 1))", &["[]"]);
}

#[test]
fn arrays_0345() {
    ok("print([5, 4, 3, 2, 1].slice(0, 2))", &["[5, 4]"]);
}

#[test]
fn arrays_0346() {
    ok("print([5, 4, 3, 2, 1].slice(1, 3))", &["[4, 3]"]);
}

#[test]
fn arrays_0347() {
    ok("print([5, 4, 3, 2, 1].slice(3, 1))", &["[]"]);
}

#[test]
fn arrays_0348() {
    ok("print([5, 4, 3, 2, 1].slice(0, 20))", &["[5, 4, 3, 2, 1]"]);
}

#[test]
fn arrays_0349() {
    ok("print([5, 4, 3, 2, 1].concat([]))", &["[5, 4, 3, 2, 1]"]);
}

#[test]
fn arrays_0350() {
    ok(
        "print([5, 4, 3, 2, 1].concat([9]))",
        &["[5, 4, 3, 2, 1, 9]"],
    );
}

#[test]
fn arrays_0351() {
    ok(
        "print([5, 4, 3, 2, 1].concat([7, 8]))",
        &["[5, 4, 3, 2, 1, 7, 8]"],
    );
}

#[test]
fn arrays_0352() {
    ok(
        "print([5, 4, 3, 2, 1].map((n) => n + -1))",
        &["[4, 3, 2, 1, 0]"],
    );
}

#[test]
fn arrays_0353() {
    ok(
        "print([5, 4, 3, 2, 1].filter((n) => n > -1))",
        &["[5, 4, 3, 2, 1]"],
    );
}

#[test]
fn arrays_0354() {
    ok(
        "print([5, 4, 3, 2, 1].map((n) => n + 0))",
        &["[5, 4, 3, 2, 1]"],
    );
}

#[test]
fn arrays_0355() {
    ok(
        "print([5, 4, 3, 2, 1].filter((n) => n > 0))",
        &["[5, 4, 3, 2, 1]"],
    );
}

#[test]
fn arrays_0356() {
    ok(
        "print([5, 4, 3, 2, 1].map((n) => n + 1))",
        &["[6, 5, 4, 3, 2]"],
    );
}

#[test]
fn arrays_0357() {
    ok(
        "print([5, 4, 3, 2, 1].filter((n) => n > 1))",
        &["[5, 4, 3, 2]"],
    );
}

#[test]
fn arrays_0358() {
    ok(
        "print([5, 4, 3, 2, 1].map((n) => n + 2))",
        &["[7, 6, 5, 4, 3]"],
    );
}

#[test]
fn arrays_0359() {
    ok(
        "print([5, 4, 3, 2, 1].filter((n) => n > 2))",
        &["[5, 4, 3]"],
    );
}

#[test]
fn arrays_0360() {
    ok("print([5, 4, 3, 2, 1].reduce((x, y) => x + y, 0))", &["15"]);
}

#[test]
fn arrays_0361() {
    ok(
        "print([5, 4, 3, 2, 1].reduce((x, y) => x + y, 10))",
        &["25"],
    );
}

#[test]
fn arrays_0362() {
    ok("print([5, 4, 3, 2, 1].indexOf(-1))", &["-1"]);
}

#[test]
fn arrays_0363() {
    ok("print([5, 4, 3, 2, 1].contains(-1))", &["false"]);
}

#[test]
fn arrays_0364() {
    ok("print([5, 4, 3, 2, 1].push(-1))", &["null"]);
}

#[test]
fn arrays_0365() {
    ok("print([5, 4, 3, 2, 1].add(-1))", &["null"]);
}

#[test]
fn arrays_0366() {
    ok("print([5, 4, 3, 2, 1].indexOf(0))", &["-1"]);
}

#[test]
fn arrays_0367() {
    ok("print([5, 4, 3, 2, 1].contains(0))", &["false"]);
}

#[test]
fn arrays_0368() {
    ok("print([5, 4, 3, 2, 1].push(0))", &["null"]);
}

#[test]
fn arrays_0369() {
    ok("print([5, 4, 3, 2, 1].add(0))", &["null"]);
}

#[test]
fn arrays_0370() {
    ok("print([5, 4, 3, 2, 1].indexOf(1))", &["4"]);
}

#[test]
fn arrays_0371() {
    ok("print([5, 4, 3, 2, 1].contains(1))", &["true"]);
}

#[test]
fn arrays_0372() {
    ok("print([5, 4, 3, 2, 1].push(1))", &["null"]);
}

#[test]
fn arrays_0373() {
    ok("print([5, 4, 3, 2, 1].add(1))", &["null"]);
}

#[test]
fn arrays_0374() {
    ok("print([5, 4, 3, 2, 1].indexOf(3))", &["2"]);
}

#[test]
fn arrays_0375() {
    ok("print([5, 4, 3, 2, 1].contains(3))", &["true"]);
}

#[test]
fn arrays_0376() {
    ok("print([5, 4, 3, 2, 1].push(3))", &["null"]);
}

#[test]
fn arrays_0377() {
    ok("print([5, 4, 3, 2, 1].add(3))", &["null"]);
}

#[test]
fn arrays_0378() {
    ok("print([5, 4, 3, 2, 1].indexOf(9))", &["-1"]);
}

#[test]
fn arrays_0379() {
    ok("print([5, 4, 3, 2, 1].contains(9))", &["false"]);
}

#[test]
fn arrays_0380() {
    ok("print([5, 4, 3, 2, 1].push(9))", &["null"]);
}

#[test]
fn arrays_0381() {
    ok("print([5, 4, 3, 2, 1].add(9))", &["null"]);
}

#[test]
fn arrays_0382() {
    ok("print([5, 4, 3, 2, 1].pop())", &["1"]);
}

#[test]
fn arrays_0383() {
    ok("print([5, 4, 3, 2, 1].reverse())", &["[1, 2, 3, 4, 5]"]);
}

#[test]
fn arrays_0384() {
    ok("print([5, 4, 3, 2, 1].sort())", &["[1, 2, 3, 4, 5]"]);
}

#[test]
fn arrays_0385() {
    err(
        "print([5, 4, 3, 2, 1][-1])",
        "Cannot access index -1: out of range for array of length 5",
    );
}

#[test]
fn arrays_0386() {
    ok("print([5, 4, 3, 2, 1][0])", &["5"]);
}

#[test]
fn arrays_0387() {
    ok("print([5, 4, 3, 2, 1][1])", &["4"]);
}

#[test]
fn arrays_0388() {
    ok("print([].join(\"|\"))", &[""]);
}

#[test]
fn arrays_0389() {
    ok("print([].indexOf(\"a\"))", &["-1"]);
}

#[test]
fn arrays_0390() {
    ok("print([].contains(\"a\"))", &["false"]);
}

#[test]
fn arrays_0391() {
    ok("print([].push(\"a\"))", &["null"]);
}

#[test]
fn arrays_0392() {
    ok("print([].add(\"a\"))", &["null"]);
}

#[test]
fn arrays_0393() {
    ok("print([].indexOf(\"z\"))", &["-1"]);
}

#[test]
fn arrays_0394() {
    ok("print([].contains(\"z\"))", &["false"]);
}

#[test]
fn arrays_0395() {
    ok("print([].push(\"z\"))", &["null"]);
}

#[test]
fn arrays_0396() {
    ok("print([].add(\"z\"))", &["null"]);
}

#[test]
fn arrays_0397() {
    ok("print([\"a\"].length)", &["1"]);
}

#[test]
fn arrays_0398() {
    ok("print([\"a\"].join(\"|\"))", &["a"]);
}

#[test]
fn arrays_0399() {
    ok("print([\"a\"].reverse())", &["[a]"]);
}

#[test]
fn arrays_0400() {
    ok("print([\"a\"].sort())", &["[a]"]);
}

#[test]
fn arrays_0401() {
    ok("print([\"a\"].slice(-1))", &["[a]"]);
}

#[test]
fn arrays_0402() {
    err(
        "print([\"a\"][-1])",
        "Cannot access index -1: out of range for array of length 1",
    );
}

#[test]
fn arrays_0403() {
    ok("print([\"a\"].slice(0))", &["[a]"]);
}

#[test]
fn arrays_0404() {
    ok("print([\"a\"][0])", &["a"]);
}

#[test]
fn arrays_0405() {
    ok("print([\"a\"].slice(1))", &["[]"]);
}

#[test]
fn arrays_0406() {
    ok("print([\"a\"].slice(3))", &["[]"]);
}

#[test]
fn arrays_0407() {
    ok("print([\"a\"].indexOf(\"a\"))", &["0"]);
}

#[test]
fn arrays_0408() {
    ok("print([\"a\"].contains(\"a\"))", &["true"]);
}

#[test]
fn arrays_0409() {
    ok("print([\"a\"].push(\"a\"))", &["null"]);
}

#[test]
fn arrays_0410() {
    ok("print([\"a\"].add(\"a\"))", &["null"]);
}

#[test]
fn arrays_0411() {
    ok("print([\"a\"].indexOf(\"z\"))", &["-1"]);
}

#[test]
fn arrays_0412() {
    ok("print([\"a\"].contains(\"z\"))", &["false"]);
}

#[test]
fn arrays_0413() {
    ok("print([\"a\"].push(\"z\"))", &["null"]);
}

#[test]
fn arrays_0414() {
    ok("print([\"a\"].add(\"z\"))", &["null"]);
}

#[test]
fn arrays_0415() {
    ok("print([\"a\"].pop())", &["a"]);
}

#[test]
fn arrays_0416() {
    ok("print([\"a\", \"b\"].length)", &["2"]);
}

#[test]
fn arrays_0417() {
    ok("print([\"a\", \"b\"].join(\"|\"))", &["a|b"]);
}

#[test]
fn arrays_0418() {
    ok("print([\"a\", \"b\"].reverse())", &["[b, a]"]);
}

#[test]
fn arrays_0419() {
    ok("print([\"a\", \"b\"].sort())", &["[a, b]"]);
}

#[test]
fn arrays_0420() {
    ok("print([\"a\", \"b\"].slice(-1))", &["[b]"]);
}

#[test]
fn arrays_0421() {
    err(
        "print([\"a\", \"b\"][-1])",
        "Cannot access index -1: out of range for array of length 2",
    );
}

#[test]
fn arrays_0422() {
    ok("print([\"a\", \"b\"].slice(0))", &["[a, b]"]);
}

#[test]
fn arrays_0423() {
    ok("print([\"a\", \"b\"][0])", &["a"]);
}

#[test]
fn arrays_0424() {
    ok("print([\"a\", \"b\"].slice(1))", &["[b]"]);
}

#[test]
fn arrays_0425() {
    ok("print([\"a\", \"b\"][1])", &["b"]);
}

#[test]
fn arrays_0426() {
    ok("print([\"a\", \"b\"].slice(3))", &["[]"]);
}

#[test]
fn arrays_0427() {
    ok("print([\"a\", \"b\"].indexOf(\"a\"))", &["0"]);
}

#[test]
fn arrays_0428() {
    ok("print([\"a\", \"b\"].contains(\"a\"))", &["true"]);
}

#[test]
fn arrays_0429() {
    ok("print([\"a\", \"b\"].push(\"a\"))", &["null"]);
}

#[test]
fn arrays_0430() {
    ok("print([\"a\", \"b\"].add(\"a\"))", &["null"]);
}

#[test]
fn arrays_0431() {
    ok("print([\"a\", \"b\"].indexOf(\"z\"))", &["-1"]);
}

#[test]
fn arrays_0432() {
    ok("print([\"a\", \"b\"].contains(\"z\"))", &["false"]);
}

#[test]
fn arrays_0433() {
    ok("print([\"a\", \"b\"].push(\"z\"))", &["null"]);
}

#[test]
fn arrays_0434() {
    ok("print([\"a\", \"b\"].add(\"z\"))", &["null"]);
}

#[test]
fn arrays_0435() {
    ok("print([\"a\", \"b\"].pop())", &["b"]);
}

#[test]
fn arrays_0436() {
    ok("print([\"b\", \"a\", \"c\"].length)", &["3"]);
}

#[test]
fn arrays_0437() {
    ok("print([\"b\", \"a\", \"c\"].join(\"|\"))", &["b|a|c"]);
}

#[test]
fn arrays_0438() {
    ok("print([\"b\", \"a\", \"c\"].reverse())", &["[c, a, b]"]);
}

#[test]
fn arrays_0439() {
    ok("print([\"b\", \"a\", \"c\"].sort())", &["[a, b, c]"]);
}

#[test]
fn arrays_0440() {
    ok("print([\"b\", \"a\", \"c\"].slice(-1))", &["[c]"]);
}

#[test]
fn arrays_0441() {
    err(
        "print([\"b\", \"a\", \"c\"][-1])",
        "Cannot access index -1: out of range for array of length 3",
    );
}

#[test]
fn arrays_0442() {
    ok("print([\"b\", \"a\", \"c\"].slice(0))", &["[b, a, c]"]);
}

#[test]
fn arrays_0443() {
    ok("print([\"b\", \"a\", \"c\"][0])", &["b"]);
}

#[test]
fn arrays_0444() {
    ok("print([\"b\", \"a\", \"c\"].slice(1))", &["[a, c]"]);
}

#[test]
fn arrays_0445() {
    ok("print([\"b\", \"a\", \"c\"][1])", &["a"]);
}

#[test]
fn arrays_0446() {
    ok("print([\"b\", \"a\", \"c\"].slice(3))", &["[]"]);
}

#[test]
fn arrays_0447() {
    ok("print([\"b\", \"a\", \"c\"].indexOf(\"a\"))", &["1"]);
}

#[test]
fn arrays_0448() {
    ok("print([\"b\", \"a\", \"c\"].contains(\"a\"))", &["true"]);
}

#[test]
fn arrays_0449() {
    ok("print([\"b\", \"a\", \"c\"].push(\"a\"))", &["null"]);
}

#[test]
fn arrays_0450() {
    ok("print([\"b\", \"a\", \"c\"].add(\"a\"))", &["null"]);
}

#[test]
fn arrays_0451() {
    ok("print([\"b\", \"a\", \"c\"].indexOf(\"z\"))", &["-1"]);
}

#[test]
fn arrays_0452() {
    ok("print([\"b\", \"a\", \"c\"].contains(\"z\"))", &["false"]);
}

#[test]
fn arrays_0453() {
    ok("print([\"b\", \"a\", \"c\"].push(\"z\"))", &["null"]);
}

#[test]
fn arrays_0454() {
    ok("print([\"b\", \"a\", \"c\"].add(\"z\"))", &["null"]);
}

#[test]
fn arrays_0455() {
    ok("print([\"b\", \"a\", \"c\"].pop())", &["c"]);
}

#[test]
fn arrays_0456() {
    ok("print([\"\"].length)", &["1"]);
}

#[test]
fn arrays_0457() {
    ok("print([\"\"].join(\"|\"))", &[""]);
}

#[test]
fn arrays_0458() {
    ok("print([\"\"].reverse())", &["[]"]);
}

#[test]
fn arrays_0459() {
    ok("print([\"\"].sort())", &["[]"]);
}

#[test]
fn arrays_0460() {
    ok("print([\"\"].slice(-1))", &["[]"]);
}

#[test]
fn arrays_0461() {
    err(
        "print([\"\"][-1])",
        "Cannot access index -1: out of range for array of length 1",
    );
}

#[test]
fn arrays_0462() {
    ok("print([\"\"].slice(0))", &["[]"]);
}

#[test]
fn arrays_0463() {
    ok("print([\"\"][0])", &[""]);
}

#[test]
fn arrays_0464() {
    ok("print([\"\"].slice(1))", &["[]"]);
}

#[test]
fn arrays_0465() {
    ok("print([\"\"].slice(3))", &["[]"]);
}

#[test]
fn arrays_0466() {
    ok("print([\"\"].indexOf(\"a\"))", &["-1"]);
}

#[test]
fn arrays_0467() {
    ok("print([\"\"].contains(\"a\"))", &["false"]);
}

#[test]
fn arrays_0468() {
    ok("print([\"\"].push(\"a\"))", &["null"]);
}

#[test]
fn arrays_0469() {
    ok("print([\"\"].add(\"a\"))", &["null"]);
}

#[test]
fn arrays_0470() {
    ok("print([\"\"].indexOf(\"z\"))", &["-1"]);
}

#[test]
fn arrays_0471() {
    ok("print([\"\"].contains(\"z\"))", &["false"]);
}

#[test]
fn arrays_0472() {
    ok("print([\"\"].push(\"z\"))", &["null"]);
}

#[test]
fn arrays_0473() {
    ok("print([\"\"].add(\"z\"))", &["null"]);
}

#[test]
fn arrays_0474() {
    ok("print([\"\"].pop())", &[""]);
}

#[test]
fn arrays_0475() {
    ok("print([[1, 2], [3]].length)", &["2"]);
}

#[test]
fn arrays_0476() {
    ok("print([[1, 2], [3]][0])", &["[1, 2]"]);
}

#[test]
fn arrays_0477() {
    ok("print([[1, 2], [3]][1])", &["[3]"]);
}

#[test]
fn arrays_0478() {
    ok("print([[1, 2], [3]].join(\"|\"))", &["[1, 2]|[3]"]);
}

#[test]
fn arrays_0479() {
    ok("print([[], [1]].length)", &["2"]);
}

#[test]
fn arrays_0480() {
    ok("print([[], [1]][0])", &["[]"]);
}

#[test]
fn arrays_0481() {
    ok("print([[], [1]][1])", &["[1]"]);
}

#[test]
fn arrays_0482() {
    ok("print([[], [1]].join(\"|\"))", &["[]|[1]"]);
}

#[test]
fn arrays_0483() {
    ok("print([1, [2, [3]]].length)", &["2"]);
}

#[test]
fn arrays_0484() {
    ok("print([1, [2, [3]]][0])", &["1"]);
}

#[test]
fn arrays_0485() {
    ok("print([1, [2, [3]]][1])", &["[2, [3]]"]);
}

#[test]
fn arrays_0486() {
    ok("print([1, [2, [3]]].join(\"|\"))", &["1|[2, [3]]"]);
}

#[test]
fn arrays_0487() {
    ok("print([1, 2, 3].map((n) => n * n))", &["[1, 4, 9]"]);
}

#[test]
fn arrays_0488() {
    ok("print([1, 2, 3].filter((n) => n % 2 === 0))", &["[2]"]);
}

#[test]
fn arrays_0489() {
    ok("print([\"a\", \"b\"].map((s) => s + \"!\"))", &["[a!, b!]"]);
}
