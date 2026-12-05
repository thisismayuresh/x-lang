//! Generated 2x-coverage matrix for strings (Todo #32).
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
fn strings_0001() {
    ok("print(\"\".length)", &["0"]);
}

#[test]
fn strings_0002() {
    ok("print(\"\".toUpperCase())", &[""]);
}

#[test]
fn strings_0003() {
    ok("print(\"\".toLowerCase())", &[""]);
}

#[test]
fn strings_0004() {
    ok("print(\"\".trim())", &[""]);
}

#[test]
fn strings_0005() {
    ok("print(\"\".slice(-6))", &[""]);
}

#[test]
fn strings_0006() {
    ok("print(\"\".substring(-6))", &[""]);
}

#[test]
fn strings_0007() {
    ok("print(\"\".slice(-3))", &[""]);
}

#[test]
fn strings_0008() {
    ok("print(\"\".substring(-3))", &[""]);
}

#[test]
fn strings_0009() {
    ok("print(\"\".slice(-1))", &[""]);
}

#[test]
fn strings_0010() {
    ok("print(\"\".substring(-1))", &[""]);
}

#[test]
fn strings_0011() {
    ok("print(\"\".slice(0))", &[""]);
}

#[test]
fn strings_0012() {
    ok("print(\"\".substring(0))", &[""]);
}

#[test]
fn strings_0013() {
    ok("print(\"\".slice(1))", &[""]);
}

#[test]
fn strings_0014() {
    ok("print(\"\".substring(1))", &[""]);
}

#[test]
fn strings_0015() {
    ok("print(\"\".slice(3))", &[""]);
}

#[test]
fn strings_0016() {
    ok("print(\"\".substring(3))", &[""]);
}

#[test]
fn strings_0017() {
    ok("print(\"\".slice(8))", &[""]);
}

#[test]
fn strings_0018() {
    ok("print(\"\".substring(8))", &[""]);
}

#[test]
fn strings_0019() {
    ok("print(\"\".slice(20))", &[""]);
}

#[test]
fn strings_0020() {
    ok("print(\"\".substring(20))", &[""]);
}

#[test]
fn strings_0021() {
    ok("print(\"\".slice(-6, 3))", &[""]);
}

#[test]
fn strings_0022() {
    ok("print(\"\".substring(-6, 3))", &[""]);
}

#[test]
fn strings_0023() {
    ok("print(\"\".slice(-3, 8))", &[""]);
}

#[test]
fn strings_0024() {
    ok("print(\"\".substring(-3, 8))", &[""]);
}

#[test]
fn strings_0025() {
    ok("print(\"\".slice(-1, 1))", &[""]);
}

#[test]
fn strings_0026() {
    ok("print(\"\".substring(-1, 1))", &[""]);
}

#[test]
fn strings_0027() {
    ok("print(\"\".slice(0, 3))", &[""]);
}

#[test]
fn strings_0028() {
    ok("print(\"\".substring(0, 3))", &[""]);
}

#[test]
fn strings_0029() {
    ok("print(\"\".slice(1, 4))", &[""]);
}

#[test]
fn strings_0030() {
    ok("print(\"\".substring(1, 4))", &[""]);
}

#[test]
fn strings_0031() {
    ok("print(\"\".slice(3, 1))", &[""]);
}

#[test]
fn strings_0032() {
    ok("print(\"\".substring(3, 1))", &[""]);
}

#[test]
fn strings_0033() {
    ok("print(\"\".slice(0, 20))", &[""]);
}

#[test]
fn strings_0034() {
    ok("print(\"\".substring(0, 20))", &[""]);
}

#[test]
fn strings_0035() {
    ok("print(\"\".slice(20, 30))", &[""]);
}

#[test]
fn strings_0036() {
    ok("print(\"\".substring(20, 30))", &[""]);
}

#[test]
fn strings_0037() {
    ok("print(\"\".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0038() {
    ok("print(\"\".lastIndexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0039() {
    ok("print(\"\".indexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0040() {
    ok("print(\"\".lastIndexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0041() {
    ok("print(\"\".indexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0042() {
    ok("print(\"\".lastIndexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0043() {
    ok("print(\"\".indexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0044() {
    ok("print(\"\".lastIndexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0045() {
    ok("print(\"\".indexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0046() {
    ok("print(\"\".lastIndexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0047() {
    ok("print(\"\".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0048() {
    ok("print(\"\".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0049() {
    ok("print(\"\".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0050() {
    ok("print(\"\".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0051() {
    ok("print(\"\".startsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0052() {
    ok("print(\"\".endsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0053() {
    ok("print(\"\".startsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0054() {
    ok("print(\"\".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0055() {
    ok("print(\"\".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0056() {
    ok("print(\"\".endsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0057() {
    ok("print(\"\".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0058() {
    ok("print(\"\".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0059() {
    ok("print(\"\".split(\",\"))", &["[]"]);
}

#[test]
fn strings_0060() {
    ok("print(\"\".split(\" \"))", &["[]"]);
}

#[test]
fn strings_0061() {
    ok("print(\"\".split(\"\"))", &["[]"]);
}

#[test]
fn strings_0062() {
    ok("print(\"\".split(\"b\"))", &["[]"]);
}

#[test]
fn strings_0063() {
    ok("print(\"\".repeat(0))", &[""]);
}

#[test]
fn strings_0064() {
    ok("print(\"\".repeat(1))", &[""]);
}

#[test]
fn strings_0065() {
    ok("print(\"\".repeat(2))", &[""]);
}

#[test]
fn strings_0066() {
    ok("print(\"\".repeat(3))", &[""]);
}

#[test]
fn strings_0067() {
    ok("print(\"\".padStart(0, \"0\"))", &[""]);
}

#[test]
fn strings_0068() {
    ok("print(\"\".padEnd(0, \"*\"))", &[""]);
}

#[test]
fn strings_0069() {
    ok("print(\"\".padStart(1, \"0\"))", &["0"]);
}

#[test]
fn strings_0070() {
    ok("print(\"\".padEnd(1, \"*\"))", &["*"]);
}

#[test]
fn strings_0071() {
    ok("print(\"\".padStart(3, \"0\"))", &["000"]);
}

#[test]
fn strings_0072() {
    ok("print(\"\".padEnd(3, \"*\"))", &["***"]);
}

#[test]
fn strings_0073() {
    ok("print(\"\".padStart(8, \"0\"))", &["00000000"]);
}

#[test]
fn strings_0074() {
    ok("print(\"\".padEnd(8, \"*\"))", &["********"]);
}

#[test]
fn strings_0075() {
    ok("print(\"\".toCharArray())", &["[]"]);
}

#[test]
fn strings_0076() {
    ok("print(\"\".replace(\"a\", \"b\"))", &[""]);
}

#[test]
fn strings_0077() {
    ok("print(\"\".replaceAll(\"a\", \"b\"))", &[""]);
}

#[test]
fn strings_0078() {
    ok("print(\"\".replace(\"\", \"x\"))", &["x"]);
}

#[test]
fn strings_0079() {
    ok("print(\"\".replaceAll(\"\", \"x\"))", &["x"]);
}

#[test]
fn strings_0080() {
    ok("print(\"\".replace(\"l\", \"L\"))", &[""]);
}

#[test]
fn strings_0081() {
    ok("print(\"\".replaceAll(\"l\", \"L\"))", &[""]);
}

#[test]
fn strings_0082() {
    ok("print(\"\".replace(\"abc\", \"X\"))", &[""]);
}

#[test]
fn strings_0083() {
    ok("print(\"\".replaceAll(\"abc\", \"X\"))", &[""]);
}

#[test]
fn strings_0084() {
    ok("print(\"a\".length)", &["1"]);
}

#[test]
fn strings_0085() {
    ok("print(\"a\".toUpperCase())", &["A"]);
}

#[test]
fn strings_0086() {
    ok("print(\"a\".toLowerCase())", &["a"]);
}

#[test]
fn strings_0087() {
    ok("print(\"a\".trim())", &["a"]);
}

#[test]
fn strings_0088() {
    ok("print(\"a\".slice(-6))", &["a"]);
}

#[test]
fn strings_0089() {
    ok("print(\"a\".substring(-6))", &["a"]);
}

#[test]
fn strings_0090() {
    ok("print(\"a\".slice(-3))", &["a"]);
}

#[test]
fn strings_0091() {
    ok("print(\"a\".substring(-3))", &["a"]);
}

#[test]
fn strings_0092() {
    ok("print(\"a\".slice(-1))", &["a"]);
}

#[test]
fn strings_0093() {
    ok("print(\"a\".substring(-1))", &["a"]);
}

#[test]
fn strings_0094() {
    ok("print(\"a\".slice(0))", &["a"]);
}

#[test]
fn strings_0095() {
    ok("print(\"a\".substring(0))", &["a"]);
}

#[test]
fn strings_0096() {
    ok("print(\"a\".slice(1))", &[""]);
}

#[test]
fn strings_0097() {
    ok("print(\"a\".substring(1))", &[""]);
}

#[test]
fn strings_0098() {
    ok("print(\"a\".slice(3))", &[""]);
}

#[test]
fn strings_0099() {
    ok("print(\"a\".substring(3))", &[""]);
}

#[test]
fn strings_0100() {
    ok("print(\"a\".slice(8))", &[""]);
}

#[test]
fn strings_0101() {
    ok("print(\"a\".substring(8))", &[""]);
}

#[test]
fn strings_0102() {
    ok("print(\"a\".slice(20))", &[""]);
}

#[test]
fn strings_0103() {
    ok("print(\"a\".substring(20))", &[""]);
}

#[test]
fn strings_0104() {
    ok("print(\"a\".slice(-6, 3))", &["a"]);
}

#[test]
fn strings_0105() {
    ok("print(\"a\".substring(-6, 3))", &["a"]);
}

#[test]
fn strings_0106() {
    ok("print(\"a\".slice(-3, 8))", &["a"]);
}

#[test]
fn strings_0107() {
    ok("print(\"a\".substring(-3, 8))", &["a"]);
}

#[test]
fn strings_0108() {
    ok("print(\"a\".slice(-1, 1))", &["a"]);
}

#[test]
fn strings_0109() {
    ok("print(\"a\".substring(-1, 1))", &["a"]);
}

#[test]
fn strings_0110() {
    ok("print(\"a\".slice(0, 3))", &["a"]);
}

#[test]
fn strings_0111() {
    ok("print(\"a\".substring(0, 3))", &["a"]);
}

#[test]
fn strings_0112() {
    ok("print(\"a\".slice(1, 4))", &[""]);
}

#[test]
fn strings_0113() {
    ok("print(\"a\".substring(1, 4))", &[""]);
}

#[test]
fn strings_0114() {
    ok("print(\"a\".slice(3, 1))", &[""]);
}

#[test]
fn strings_0115() {
    ok("print(\"a\".substring(3, 1))", &[""]);
}

#[test]
fn strings_0116() {
    ok("print(\"a\".slice(0, 20))", &["a"]);
}

#[test]
fn strings_0117() {
    ok("print(\"a\".substring(0, 20))", &["a"]);
}

#[test]
fn strings_0118() {
    ok("print(\"a\".slice(20, 30))", &[""]);
}

#[test]
fn strings_0119() {
    ok("print(\"a\".substring(20, 30))", &[""]);
}

#[test]
fn strings_0120() {
    ok("print(\"a\".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0121() {
    ok("print(\"a\".lastIndexOf(\"\"))", &["1"]);
}

#[test]
fn strings_0122() {
    ok("print(\"a\".indexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0123() {
    ok("print(\"a\".lastIndexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0124() {
    ok("print(\"a\".indexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0125() {
    ok("print(\"a\".lastIndexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0126() {
    ok("print(\"a\".indexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0127() {
    ok("print(\"a\".lastIndexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0128() {
    ok("print(\"a\".indexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0129() {
    ok("print(\"a\".lastIndexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0130() {
    ok("print(\"a\".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0131() {
    ok("print(\"a\".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0132() {
    ok("print(\"a\".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0133() {
    ok("print(\"a\".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0134() {
    ok("print(\"a\".startsWith(\"a\"))", &["true"]);
}

#[test]
fn strings_0135() {
    ok("print(\"a\".endsWith(\"a\"))", &["true"]);
}

#[test]
fn strings_0136() {
    ok("print(\"a\".startsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0137() {
    ok("print(\"a\".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0138() {
    ok("print(\"a\".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0139() {
    ok("print(\"a\".endsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0140() {
    ok("print(\"a\".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0141() {
    ok("print(\"a\".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0142() {
    ok("print(\"a\".split(\",\"))", &["[a]"]);
}

#[test]
fn strings_0143() {
    ok("print(\"a\".split(\" \"))", &["[a]"]);
}

#[test]
fn strings_0144() {
    ok("print(\"a\".split(\"\"))", &["[a]"]);
}

#[test]
fn strings_0145() {
    ok("print(\"a\".split(\"b\"))", &["[a]"]);
}

#[test]
fn strings_0146() {
    ok("print(\"a\".repeat(0))", &[""]);
}

#[test]
fn strings_0147() {
    ok("print(\"a\".repeat(1))", &["a"]);
}

#[test]
fn strings_0148() {
    ok("print(\"a\".repeat(2))", &["aa"]);
}

#[test]
fn strings_0149() {
    ok("print(\"a\".repeat(3))", &["aaa"]);
}

#[test]
fn strings_0150() {
    ok("print(\"a\".padStart(0, \"0\"))", &["a"]);
}

#[test]
fn strings_0151() {
    ok("print(\"a\".padEnd(0, \"*\"))", &["a"]);
}

#[test]
fn strings_0152() {
    ok("print(\"a\".padStart(1, \"0\"))", &["a"]);
}

#[test]
fn strings_0153() {
    ok("print(\"a\".padEnd(1, \"*\"))", &["a"]);
}

#[test]
fn strings_0154() {
    ok("print(\"a\".padStart(3, \"0\"))", &["00a"]);
}

#[test]
fn strings_0155() {
    ok("print(\"a\".padEnd(3, \"*\"))", &["a**"]);
}

#[test]
fn strings_0156() {
    ok("print(\"a\".padStart(8, \"0\"))", &["0000000a"]);
}

#[test]
fn strings_0157() {
    ok("print(\"a\".padEnd(8, \"*\"))", &["a*******"]);
}

#[test]
fn strings_0158() {
    ok("print(\"a\".charAt(-1))", &["a"]);
}

#[test]
fn strings_0159() {
    ok("print(\"a\".charAt(0))", &["a"]);
}

#[test]
fn strings_0160() {
    ok("print(\"a\".toCharArray())", &["[a]"]);
}

#[test]
fn strings_0161() {
    ok("print(\"a\".replace(\"a\", \"b\"))", &["b"]);
}

#[test]
fn strings_0162() {
    ok("print(\"a\".replaceAll(\"a\", \"b\"))", &["b"]);
}

#[test]
fn strings_0163() {
    ok("print(\"a\".replace(\"\", \"x\"))", &["xa"]);
}

#[test]
fn strings_0164() {
    ok("print(\"a\".replaceAll(\"\", \"x\"))", &["xax"]);
}

#[test]
fn strings_0165() {
    ok("print(\"a\".replace(\"l\", \"L\"))", &["a"]);
}

#[test]
fn strings_0166() {
    ok("print(\"a\".replaceAll(\"l\", \"L\"))", &["a"]);
}

#[test]
fn strings_0167() {
    ok("print(\"a\".replace(\"abc\", \"X\"))", &["a"]);
}

#[test]
fn strings_0168() {
    ok("print(\"a\".replaceAll(\"abc\", \"X\"))", &["a"]);
}

#[test]
fn strings_0169() {
    ok("print(\"abc\".length)", &["3"]);
}

#[test]
fn strings_0170() {
    ok("print(\"abc\".toUpperCase())", &["ABC"]);
}

#[test]
fn strings_0171() {
    ok("print(\"abc\".toLowerCase())", &["abc"]);
}

#[test]
fn strings_0172() {
    ok("print(\"abc\".trim())", &["abc"]);
}

#[test]
fn strings_0173() {
    ok("print(\"abc\".slice(-6))", &["abc"]);
}

#[test]
fn strings_0174() {
    ok("print(\"abc\".substring(-6))", &["abc"]);
}

#[test]
fn strings_0175() {
    ok("print(\"abc\".slice(-3))", &["abc"]);
}

#[test]
fn strings_0176() {
    ok("print(\"abc\".substring(-3))", &["abc"]);
}

#[test]
fn strings_0177() {
    ok("print(\"abc\".slice(-1))", &["c"]);
}

#[test]
fn strings_0178() {
    ok("print(\"abc\".substring(-1))", &["abc"]);
}

#[test]
fn strings_0179() {
    ok("print(\"abc\".slice(0))", &["abc"]);
}

#[test]
fn strings_0180() {
    ok("print(\"abc\".substring(0))", &["abc"]);
}

#[test]
fn strings_0181() {
    ok("print(\"abc\".slice(1))", &["bc"]);
}

#[test]
fn strings_0182() {
    ok("print(\"abc\".substring(1))", &["bc"]);
}

#[test]
fn strings_0183() {
    ok("print(\"abc\".slice(3))", &[""]);
}

#[test]
fn strings_0184() {
    ok("print(\"abc\".substring(3))", &[""]);
}

#[test]
fn strings_0185() {
    ok("print(\"abc\".slice(8))", &[""]);
}

#[test]
fn strings_0186() {
    ok("print(\"abc\".substring(8))", &[""]);
}

#[test]
fn strings_0187() {
    ok("print(\"abc\".slice(20))", &[""]);
}

#[test]
fn strings_0188() {
    ok("print(\"abc\".substring(20))", &[""]);
}

#[test]
fn strings_0189() {
    ok("print(\"abc\".slice(-6, 3))", &["abc"]);
}

#[test]
fn strings_0190() {
    ok("print(\"abc\".substring(-6, 3))", &["abc"]);
}

#[test]
fn strings_0191() {
    ok("print(\"abc\".slice(-3, 8))", &["abc"]);
}

#[test]
fn strings_0192() {
    ok("print(\"abc\".substring(-3, 8))", &["abc"]);
}

#[test]
fn strings_0193() {
    ok("print(\"abc\".slice(-1, 1))", &[""]);
}

#[test]
fn strings_0194() {
    ok("print(\"abc\".substring(-1, 1))", &["a"]);
}

#[test]
fn strings_0195() {
    ok("print(\"abc\".slice(0, 3))", &["abc"]);
}

#[test]
fn strings_0196() {
    ok("print(\"abc\".substring(0, 3))", &["abc"]);
}

#[test]
fn strings_0197() {
    ok("print(\"abc\".slice(1, 4))", &["bc"]);
}

#[test]
fn strings_0198() {
    ok("print(\"abc\".substring(1, 4))", &["bc"]);
}

#[test]
fn strings_0199() {
    ok("print(\"abc\".slice(3, 1))", &[""]);
}

#[test]
fn strings_0200() {
    ok("print(\"abc\".substring(3, 1))", &["bc"]);
}

#[test]
fn strings_0201() {
    ok("print(\"abc\".slice(0, 20))", &["abc"]);
}

#[test]
fn strings_0202() {
    ok("print(\"abc\".substring(0, 20))", &["abc"]);
}

#[test]
fn strings_0203() {
    ok("print(\"abc\".slice(20, 30))", &[""]);
}

#[test]
fn strings_0204() {
    ok("print(\"abc\".substring(20, 30))", &[""]);
}

#[test]
fn strings_0205() {
    ok("print(\"abc\".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0206() {
    ok("print(\"abc\".lastIndexOf(\"\"))", &["3"]);
}

#[test]
fn strings_0207() {
    ok("print(\"abc\".indexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0208() {
    ok("print(\"abc\".lastIndexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0209() {
    ok("print(\"abc\".indexOf(\"b\"))", &["1"]);
}

#[test]
fn strings_0210() {
    ok("print(\"abc\".lastIndexOf(\"b\"))", &["1"]);
}

#[test]
fn strings_0211() {
    ok("print(\"abc\".indexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0212() {
    ok("print(\"abc\".lastIndexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0213() {
    ok("print(\"abc\".indexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0214() {
    ok("print(\"abc\".lastIndexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0215() {
    ok("print(\"abc\".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0216() {
    ok("print(\"abc\".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0217() {
    ok("print(\"abc\".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0218() {
    ok("print(\"abc\".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0219() {
    ok("print(\"abc\".startsWith(\"a\"))", &["true"]);
}

#[test]
fn strings_0220() {
    ok("print(\"abc\".endsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0221() {
    ok("print(\"abc\".startsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0222() {
    ok("print(\"abc\".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0223() {
    ok("print(\"abc\".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0224() {
    ok("print(\"abc\".endsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0225() {
    ok("print(\"abc\".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0226() {
    ok("print(\"abc\".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0227() {
    ok("print(\"abc\".split(\",\"))", &["[abc]"]);
}

#[test]
fn strings_0228() {
    ok("print(\"abc\".split(\" \"))", &["[abc]"]);
}

#[test]
fn strings_0229() {
    ok("print(\"abc\".split(\"\"))", &["[a, b, c]"]);
}

#[test]
fn strings_0230() {
    ok("print(\"abc\".split(\"b\"))", &["[a, c]"]);
}

#[test]
fn strings_0231() {
    ok("print(\"abc\".repeat(0))", &[""]);
}

#[test]
fn strings_0232() {
    ok("print(\"abc\".repeat(1))", &["abc"]);
}

#[test]
fn strings_0233() {
    ok("print(\"abc\".repeat(2))", &["abcabc"]);
}

#[test]
fn strings_0234() {
    ok("print(\"abc\".repeat(3))", &["abcabcabc"]);
}

#[test]
fn strings_0235() {
    ok("print(\"abc\".padStart(0, \"0\"))", &["abc"]);
}

#[test]
fn strings_0236() {
    ok("print(\"abc\".padEnd(0, \"*\"))", &["abc"]);
}

#[test]
fn strings_0237() {
    ok("print(\"abc\".padStart(1, \"0\"))", &["abc"]);
}

#[test]
fn strings_0238() {
    ok("print(\"abc\".padEnd(1, \"*\"))", &["abc"]);
}

#[test]
fn strings_0239() {
    ok("print(\"abc\".padStart(3, \"0\"))", &["abc"]);
}

#[test]
fn strings_0240() {
    ok("print(\"abc\".padEnd(3, \"*\"))", &["abc"]);
}

#[test]
fn strings_0241() {
    ok("print(\"abc\".padStart(8, \"0\"))", &["00000abc"]);
}

#[test]
fn strings_0242() {
    ok("print(\"abc\".padEnd(8, \"*\"))", &["abc*****"]);
}

#[test]
fn strings_0243() {
    ok("print(\"abc\".charAt(-3))", &["a"]);
}

#[test]
fn strings_0244() {
    ok("print(\"abc\".charAt(-1))", &["c"]);
}

#[test]
fn strings_0245() {
    ok("print(\"abc\".charAt(0))", &["a"]);
}

#[test]
fn strings_0246() {
    ok("print(\"abc\".charAt(1))", &["b"]);
}

#[test]
fn strings_0247() {
    ok("print(\"abc\".toCharArray())", &["[a, b, c]"]);
}

#[test]
fn strings_0248() {
    ok("print(\"abc\".replace(\"a\", \"b\"))", &["bbc"]);
}

#[test]
fn strings_0249() {
    ok("print(\"abc\".replaceAll(\"a\", \"b\"))", &["bbc"]);
}

#[test]
fn strings_0250() {
    ok("print(\"abc\".replace(\"\", \"x\"))", &["xabc"]);
}

#[test]
fn strings_0251() {
    ok("print(\"abc\".replaceAll(\"\", \"x\"))", &["xaxbxcx"]);
}

#[test]
fn strings_0252() {
    ok("print(\"abc\".replace(\"l\", \"L\"))", &["abc"]);
}

#[test]
fn strings_0253() {
    ok("print(\"abc\".replaceAll(\"l\", \"L\"))", &["abc"]);
}

#[test]
fn strings_0254() {
    ok("print(\"abc\".replace(\"abc\", \"X\"))", &["X"]);
}

#[test]
fn strings_0255() {
    ok("print(\"abc\".replaceAll(\"abc\", \"X\"))", &["X"]);
}

#[test]
fn strings_0256() {
    ok("print(\"hello world\".length)", &["11"]);
}

#[test]
fn strings_0257() {
    ok("print(\"hello world\".toUpperCase())", &["HELLO WORLD"]);
}

#[test]
fn strings_0258() {
    ok("print(\"hello world\".toLowerCase())", &["hello world"]);
}

#[test]
fn strings_0259() {
    ok("print(\"hello world\".trim())", &["hello world"]);
}

#[test]
fn strings_0260() {
    ok("print(\"hello world\".slice(-6))", &[" world"]);
}

#[test]
fn strings_0261() {
    ok("print(\"hello world\".substring(-6))", &["hello world"]);
}

#[test]
fn strings_0262() {
    ok("print(\"hello world\".slice(-3))", &["rld"]);
}

#[test]
fn strings_0263() {
    ok("print(\"hello world\".substring(-3))", &["hello world"]);
}

#[test]
fn strings_0264() {
    ok("print(\"hello world\".slice(-1))", &["d"]);
}

#[test]
fn strings_0265() {
    ok("print(\"hello world\".substring(-1))", &["hello world"]);
}

#[test]
fn strings_0266() {
    ok("print(\"hello world\".slice(0))", &["hello world"]);
}

#[test]
fn strings_0267() {
    ok("print(\"hello world\".substring(0))", &["hello world"]);
}

#[test]
fn strings_0268() {
    ok("print(\"hello world\".slice(1))", &["ello world"]);
}

#[test]
fn strings_0269() {
    ok("print(\"hello world\".substring(1))", &["ello world"]);
}

#[test]
fn strings_0270() {
    ok("print(\"hello world\".slice(3))", &["lo world"]);
}

#[test]
fn strings_0271() {
    ok("print(\"hello world\".substring(3))", &["lo world"]);
}

#[test]
fn strings_0272() {
    ok("print(\"hello world\".slice(8))", &["rld"]);
}

#[test]
fn strings_0273() {
    ok("print(\"hello world\".substring(8))", &["rld"]);
}

#[test]
fn strings_0274() {
    ok("print(\"hello world\".slice(20))", &[""]);
}

#[test]
fn strings_0275() {
    ok("print(\"hello world\".substring(20))", &[""]);
}

#[test]
fn strings_0276() {
    ok("print(\"hello world\".slice(-6, 3))", &[""]);
}

#[test]
fn strings_0277() {
    ok("print(\"hello world\".substring(-6, 3))", &["hel"]);
}

#[test]
fn strings_0278() {
    ok("print(\"hello world\".slice(-3, 8))", &[""]);
}

#[test]
fn strings_0279() {
    ok("print(\"hello world\".substring(-3, 8))", &["hello wo"]);
}

#[test]
fn strings_0280() {
    ok("print(\"hello world\".slice(-1, 1))", &[""]);
}

#[test]
fn strings_0281() {
    ok("print(\"hello world\".substring(-1, 1))", &["h"]);
}

#[test]
fn strings_0282() {
    ok("print(\"hello world\".slice(0, 3))", &["hel"]);
}

#[test]
fn strings_0283() {
    ok("print(\"hello world\".substring(0, 3))", &["hel"]);
}

#[test]
fn strings_0284() {
    ok("print(\"hello world\".slice(1, 4))", &["ell"]);
}

#[test]
fn strings_0285() {
    ok("print(\"hello world\".substring(1, 4))", &["ell"]);
}

#[test]
fn strings_0286() {
    ok("print(\"hello world\".slice(3, 1))", &[""]);
}

#[test]
fn strings_0287() {
    ok("print(\"hello world\".substring(3, 1))", &["el"]);
}

#[test]
fn strings_0288() {
    ok("print(\"hello world\".slice(0, 20))", &["hello world"]);
}

#[test]
fn strings_0289() {
    ok("print(\"hello world\".substring(0, 20))", &["hello world"]);
}

#[test]
fn strings_0290() {
    ok("print(\"hello world\".slice(20, 30))", &[""]);
}

#[test]
fn strings_0291() {
    ok("print(\"hello world\".substring(20, 30))", &[""]);
}

#[test]
fn strings_0292() {
    ok("print(\"hello world\".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0293() {
    ok("print(\"hello world\".lastIndexOf(\"\"))", &["11"]);
}

#[test]
fn strings_0294() {
    ok("print(\"hello world\".indexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0295() {
    ok("print(\"hello world\".lastIndexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0296() {
    ok("print(\"hello world\".indexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0297() {
    ok("print(\"hello world\".lastIndexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0298() {
    ok("print(\"hello world\".indexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0299() {
    ok("print(\"hello world\".lastIndexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0300() {
    ok("print(\"hello world\".indexOf(\"world\"))", &["6"]);
}

#[test]
fn strings_0301() {
    ok("print(\"hello world\".lastIndexOf(\"world\"))", &["6"]);
}

#[test]
fn strings_0302() {
    ok("print(\"hello world\".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0303() {
    ok("print(\"hello world\".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0304() {
    ok("print(\"hello world\".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0305() {
    ok("print(\"hello world\".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0306() {
    ok("print(\"hello world\".startsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0307() {
    ok("print(\"hello world\".endsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0308() {
    ok("print(\"hello world\".startsWith(\"hello\"))", &["true"]);
}

#[test]
fn strings_0309() {
    ok("print(\"hello world\".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0310() {
    ok("print(\"hello world\".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0311() {
    ok("print(\"hello world\".endsWith(\"world\"))", &["true"]);
}

#[test]
fn strings_0312() {
    ok("print(\"hello world\".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0313() {
    ok("print(\"hello world\".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0314() {
    ok("print(\"hello world\".split(\",\"))", &["[hello world]"]);
}

#[test]
fn strings_0315() {
    ok("print(\"hello world\".split(\" \"))", &["[hello, world]"]);
}

#[test]
fn strings_0316() {
    ok(
        "print(\"hello world\".split(\"\"))",
        &["[h, e, l, l, o,  , w, o, r, l, d]"],
    );
}

#[test]
fn strings_0317() {
    ok("print(\"hello world\".split(\"b\"))", &["[hello world]"]);
}

#[test]
fn strings_0318() {
    ok("print(\"hello world\".repeat(0))", &[""]);
}

#[test]
fn strings_0319() {
    ok("print(\"hello world\".repeat(1))", &["hello world"]);
}

#[test]
fn strings_0320() {
    ok(
        "print(\"hello world\".repeat(2))",
        &["hello worldhello world"],
    );
}

#[test]
fn strings_0321() {
    ok(
        "print(\"hello world\".repeat(3))",
        &["hello worldhello worldhello world"],
    );
}

#[test]
fn strings_0322() {
    ok(
        "print(\"hello world\".padStart(0, \"0\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0323() {
    ok("print(\"hello world\".padEnd(0, \"*\"))", &["hello world"]);
}

#[test]
fn strings_0324() {
    ok(
        "print(\"hello world\".padStart(1, \"0\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0325() {
    ok("print(\"hello world\".padEnd(1, \"*\"))", &["hello world"]);
}

#[test]
fn strings_0326() {
    ok(
        "print(\"hello world\".padStart(3, \"0\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0327() {
    ok("print(\"hello world\".padEnd(3, \"*\"))", &["hello world"]);
}

#[test]
fn strings_0328() {
    ok(
        "print(\"hello world\".padStart(8, \"0\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0329() {
    ok("print(\"hello world\".padEnd(8, \"*\"))", &["hello world"]);
}

#[test]
fn strings_0330() {
    ok("print(\"hello world\".charAt(-3))", &["r"]);
}

#[test]
fn strings_0331() {
    ok("print(\"hello world\".charAt(-1))", &["d"]);
}

#[test]
fn strings_0332() {
    ok("print(\"hello world\".charAt(0))", &["h"]);
}

#[test]
fn strings_0333() {
    ok("print(\"hello world\".charAt(1))", &["e"]);
}

#[test]
fn strings_0334() {
    ok("print(\"hello world\".charAt(3))", &["l"]);
}

#[test]
fn strings_0335() {
    ok("print(\"hello world\".charAt(10))", &["d"]);
}

#[test]
fn strings_0336() {
    ok(
        "print(\"hello world\".toCharArray())",
        &["[h, e, l, l, o,  , w, o, r, l, d]"],
    );
}

#[test]
fn strings_0337() {
    ok(
        "print(\"hello world\".replace(\"a\", \"b\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0338() {
    ok(
        "print(\"hello world\".replaceAll(\"a\", \"b\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0339() {
    ok(
        "print(\"hello world\".replace(\"\", \"x\"))",
        &["xhello world"],
    );
}

#[test]
fn strings_0340() {
    ok(
        "print(\"hello world\".replaceAll(\"\", \"x\"))",
        &["xhxexlxlxox xwxoxrxlxdx"],
    );
}

#[test]
fn strings_0341() {
    ok(
        "print(\"hello world\".replace(\"l\", \"L\"))",
        &["heLlo world"],
    );
}

#[test]
fn strings_0342() {
    ok(
        "print(\"hello world\".replaceAll(\"l\", \"L\"))",
        &["heLLo worLd"],
    );
}

#[test]
fn strings_0343() {
    ok(
        "print(\"hello world\".replace(\"abc\", \"X\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0344() {
    ok(
        "print(\"hello world\".replaceAll(\"abc\", \"X\"))",
        &["hello world"],
    );
}

#[test]
fn strings_0345() {
    ok("print(\"  x  \".length)", &["5"]);
}

#[test]
fn strings_0346() {
    ok("print(\"  x  \".toUpperCase())", &["  X  "]);
}

#[test]
fn strings_0347() {
    ok("print(\"  x  \".toLowerCase())", &["  x  "]);
}

#[test]
fn strings_0348() {
    ok("print(\"  x  \".trim())", &["x"]);
}

#[test]
fn strings_0349() {
    ok("print(\"  x  \".slice(-6))", &["  x  "]);
}

#[test]
fn strings_0350() {
    ok("print(\"  x  \".substring(-6))", &["  x  "]);
}

#[test]
fn strings_0351() {
    ok("print(\"  x  \".slice(-3))", &["x  "]);
}

#[test]
fn strings_0352() {
    ok("print(\"  x  \".substring(-3))", &["  x  "]);
}

#[test]
fn strings_0353() {
    ok("print(\"  x  \".slice(-1))", &[" "]);
}

#[test]
fn strings_0354() {
    ok("print(\"  x  \".substring(-1))", &["  x  "]);
}

#[test]
fn strings_0355() {
    ok("print(\"  x  \".slice(0))", &["  x  "]);
}

#[test]
fn strings_0356() {
    ok("print(\"  x  \".substring(0))", &["  x  "]);
}

#[test]
fn strings_0357() {
    ok("print(\"  x  \".slice(1))", &[" x  "]);
}

#[test]
fn strings_0358() {
    ok("print(\"  x  \".substring(1))", &[" x  "]);
}

#[test]
fn strings_0359() {
    ok("print(\"  x  \".slice(3))", &["  "]);
}

#[test]
fn strings_0360() {
    ok("print(\"  x  \".substring(3))", &["  "]);
}

#[test]
fn strings_0361() {
    ok("print(\"  x  \".slice(8))", &[""]);
}

#[test]
fn strings_0362() {
    ok("print(\"  x  \".substring(8))", &[""]);
}

#[test]
fn strings_0363() {
    ok("print(\"  x  \".slice(20))", &[""]);
}

#[test]
fn strings_0364() {
    ok("print(\"  x  \".substring(20))", &[""]);
}

#[test]
fn strings_0365() {
    ok("print(\"  x  \".slice(-6, 3))", &["  x"]);
}

#[test]
fn strings_0366() {
    ok("print(\"  x  \".substring(-6, 3))", &["  x"]);
}

#[test]
fn strings_0367() {
    ok("print(\"  x  \".slice(-3, 8))", &["x  "]);
}

#[test]
fn strings_0368() {
    ok("print(\"  x  \".substring(-3, 8))", &["  x  "]);
}

#[test]
fn strings_0369() {
    ok("print(\"  x  \".slice(-1, 1))", &[""]);
}

#[test]
fn strings_0370() {
    ok("print(\"  x  \".substring(-1, 1))", &[" "]);
}

#[test]
fn strings_0371() {
    ok("print(\"  x  \".slice(0, 3))", &["  x"]);
}

#[test]
fn strings_0372() {
    ok("print(\"  x  \".substring(0, 3))", &["  x"]);
}

#[test]
fn strings_0373() {
    ok("print(\"  x  \".slice(1, 4))", &[" x "]);
}

#[test]
fn strings_0374() {
    ok("print(\"  x  \".substring(1, 4))", &[" x "]);
}

#[test]
fn strings_0375() {
    ok("print(\"  x  \".slice(3, 1))", &[""]);
}

#[test]
fn strings_0376() {
    ok("print(\"  x  \".substring(3, 1))", &[" x"]);
}

#[test]
fn strings_0377() {
    ok("print(\"  x  \".slice(0, 20))", &["  x  "]);
}

#[test]
fn strings_0378() {
    ok("print(\"  x  \".substring(0, 20))", &["  x  "]);
}

#[test]
fn strings_0379() {
    ok("print(\"  x  \".slice(20, 30))", &[""]);
}

#[test]
fn strings_0380() {
    ok("print(\"  x  \".substring(20, 30))", &[""]);
}

#[test]
fn strings_0381() {
    ok("print(\"  x  \".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0382() {
    ok("print(\"  x  \".lastIndexOf(\"\"))", &["5"]);
}

#[test]
fn strings_0383() {
    ok("print(\"  x  \".indexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0384() {
    ok("print(\"  x  \".lastIndexOf(\"a\"))", &["-1"]);
}

#[test]
fn strings_0385() {
    ok("print(\"  x  \".indexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0386() {
    ok("print(\"  x  \".lastIndexOf(\"b\"))", &["-1"]);
}

#[test]
fn strings_0387() {
    ok("print(\"  x  \".indexOf(\"x\"))", &["2"]);
}

#[test]
fn strings_0388() {
    ok("print(\"  x  \".lastIndexOf(\"x\"))", &["2"]);
}

#[test]
fn strings_0389() {
    ok("print(\"  x  \".indexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0390() {
    ok("print(\"  x  \".lastIndexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0391() {
    ok("print(\"  x  \".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0392() {
    ok("print(\"  x  \".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0393() {
    ok("print(\"  x  \".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0394() {
    ok("print(\"  x  \".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0395() {
    ok("print(\"  x  \".startsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0396() {
    ok("print(\"  x  \".endsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0397() {
    ok("print(\"  x  \".startsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0398() {
    ok("print(\"  x  \".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0399() {
    ok("print(\"  x  \".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0400() {
    ok("print(\"  x  \".endsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0401() {
    ok("print(\"  x  \".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0402() {
    ok("print(\"  x  \".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0403() {
    ok("print(\"  x  \".split(\",\"))", &["[  x  ]"]);
}

#[test]
fn strings_0404() {
    ok("print(\"  x  \".split(\" \"))", &["[, , x, , ]"]);
}

#[test]
fn strings_0405() {
    ok("print(\"  x  \".split(\"\"))", &["[ ,  , x,  ,  ]"]);
}

#[test]
fn strings_0406() {
    ok("print(\"  x  \".split(\"b\"))", &["[  x  ]"]);
}

#[test]
fn strings_0407() {
    ok("print(\"  x  \".repeat(0))", &[""]);
}

#[test]
fn strings_0408() {
    ok("print(\"  x  \".repeat(1))", &["  x  "]);
}

#[test]
fn strings_0409() {
    ok("print(\"  x  \".repeat(2))", &["  x    x  "]);
}

#[test]
fn strings_0410() {
    ok("print(\"  x  \".repeat(3))", &["  x    x    x  "]);
}

#[test]
fn strings_0411() {
    ok("print(\"  x  \".padStart(0, \"0\"))", &["  x  "]);
}

#[test]
fn strings_0412() {
    ok("print(\"  x  \".padEnd(0, \"*\"))", &["  x  "]);
}

#[test]
fn strings_0413() {
    ok("print(\"  x  \".padStart(1, \"0\"))", &["  x  "]);
}

#[test]
fn strings_0414() {
    ok("print(\"  x  \".padEnd(1, \"*\"))", &["  x  "]);
}

#[test]
fn strings_0415() {
    ok("print(\"  x  \".padStart(3, \"0\"))", &["  x  "]);
}

#[test]
fn strings_0416() {
    ok("print(\"  x  \".padEnd(3, \"*\"))", &["  x  "]);
}

#[test]
fn strings_0417() {
    ok("print(\"  x  \".padStart(8, \"0\"))", &["000  x  "]);
}

#[test]
fn strings_0418() {
    ok("print(\"  x  \".padEnd(8, \"*\"))", &["  x  ***"]);
}

#[test]
fn strings_0419() {
    ok("print(\"  x  \".charAt(-3))", &["x"]);
}

#[test]
fn strings_0420() {
    ok("print(\"  x  \".charAt(-1))", &[" "]);
}

#[test]
fn strings_0421() {
    ok("print(\"  x  \".charAt(0))", &[" "]);
}

#[test]
fn strings_0422() {
    ok("print(\"  x  \".charAt(1))", &[" "]);
}

#[test]
fn strings_0423() {
    ok("print(\"  x  \".charAt(3))", &[" "]);
}

#[test]
fn strings_0424() {
    ok("print(\"  x  \".toCharArray())", &["[ ,  , x,  ,  ]"]);
}

#[test]
fn strings_0425() {
    ok("print(\"  x  \".replace(\"a\", \"b\"))", &["  x  "]);
}

#[test]
fn strings_0426() {
    ok("print(\"  x  \".replaceAll(\"a\", \"b\"))", &["  x  "]);
}

#[test]
fn strings_0427() {
    ok("print(\"  x  \".replace(\"\", \"x\"))", &["x  x  "]);
}

#[test]
fn strings_0428() {
    ok("print(\"  x  \".replaceAll(\"\", \"x\"))", &["x x xxx x x"]);
}

#[test]
fn strings_0429() {
    ok("print(\"  x  \".replace(\"l\", \"L\"))", &["  x  "]);
}

#[test]
fn strings_0430() {
    ok("print(\"  x  \".replaceAll(\"l\", \"L\"))", &["  x  "]);
}

#[test]
fn strings_0431() {
    ok("print(\"  x  \".replace(\"abc\", \"X\"))", &["  x  "]);
}

#[test]
fn strings_0432() {
    ok("print(\"  x  \".replaceAll(\"abc\", \"X\"))", &["  x  "]);
}

#[test]
fn strings_0433() {
    ok("print(\"a,b,c\".length)", &["5"]);
}

#[test]
fn strings_0434() {
    ok("print(\"a,b,c\".toUpperCase())", &["A,B,C"]);
}

#[test]
fn strings_0435() {
    ok("print(\"a,b,c\".toLowerCase())", &["a,b,c"]);
}

#[test]
fn strings_0436() {
    ok("print(\"a,b,c\".trim())", &["a,b,c"]);
}

#[test]
fn strings_0437() {
    ok("print(\"a,b,c\".slice(-6))", &["a,b,c"]);
}

#[test]
fn strings_0438() {
    ok("print(\"a,b,c\".substring(-6))", &["a,b,c"]);
}

#[test]
fn strings_0439() {
    ok("print(\"a,b,c\".slice(-3))", &["b,c"]);
}

#[test]
fn strings_0440() {
    ok("print(\"a,b,c\".substring(-3))", &["a,b,c"]);
}

#[test]
fn strings_0441() {
    ok("print(\"a,b,c\".slice(-1))", &["c"]);
}

#[test]
fn strings_0442() {
    ok("print(\"a,b,c\".substring(-1))", &["a,b,c"]);
}

#[test]
fn strings_0443() {
    ok("print(\"a,b,c\".slice(0))", &["a,b,c"]);
}

#[test]
fn strings_0444() {
    ok("print(\"a,b,c\".substring(0))", &["a,b,c"]);
}

#[test]
fn strings_0445() {
    ok("print(\"a,b,c\".slice(1))", &[",b,c"]);
}

#[test]
fn strings_0446() {
    ok("print(\"a,b,c\".substring(1))", &[",b,c"]);
}

#[test]
fn strings_0447() {
    ok("print(\"a,b,c\".slice(3))", &[",c"]);
}

#[test]
fn strings_0448() {
    ok("print(\"a,b,c\".substring(3))", &[",c"]);
}

#[test]
fn strings_0449() {
    ok("print(\"a,b,c\".slice(8))", &[""]);
}

#[test]
fn strings_0450() {
    ok("print(\"a,b,c\".substring(8))", &[""]);
}

#[test]
fn strings_0451() {
    ok("print(\"a,b,c\".slice(20))", &[""]);
}

#[test]
fn strings_0452() {
    ok("print(\"a,b,c\".substring(20))", &[""]);
}

#[test]
fn strings_0453() {
    ok("print(\"a,b,c\".slice(-6, 3))", &["a,b"]);
}

#[test]
fn strings_0454() {
    ok("print(\"a,b,c\".substring(-6, 3))", &["a,b"]);
}

#[test]
fn strings_0455() {
    ok("print(\"a,b,c\".slice(-3, 8))", &["b,c"]);
}

#[test]
fn strings_0456() {
    ok("print(\"a,b,c\".substring(-3, 8))", &["a,b,c"]);
}

#[test]
fn strings_0457() {
    ok("print(\"a,b,c\".slice(-1, 1))", &[""]);
}

#[test]
fn strings_0458() {
    ok("print(\"a,b,c\".substring(-1, 1))", &["a"]);
}

#[test]
fn strings_0459() {
    ok("print(\"a,b,c\".slice(0, 3))", &["a,b"]);
}

#[test]
fn strings_0460() {
    ok("print(\"a,b,c\".substring(0, 3))", &["a,b"]);
}

#[test]
fn strings_0461() {
    ok("print(\"a,b,c\".slice(1, 4))", &[",b,"]);
}

#[test]
fn strings_0462() {
    ok("print(\"a,b,c\".substring(1, 4))", &[",b,"]);
}

#[test]
fn strings_0463() {
    ok("print(\"a,b,c\".slice(3, 1))", &[""]);
}

#[test]
fn strings_0464() {
    ok("print(\"a,b,c\".substring(3, 1))", &[",b"]);
}

#[test]
fn strings_0465() {
    ok("print(\"a,b,c\".slice(0, 20))", &["a,b,c"]);
}

#[test]
fn strings_0466() {
    ok("print(\"a,b,c\".substring(0, 20))", &["a,b,c"]);
}

#[test]
fn strings_0467() {
    ok("print(\"a,b,c\".slice(20, 30))", &[""]);
}

#[test]
fn strings_0468() {
    ok("print(\"a,b,c\".substring(20, 30))", &[""]);
}

#[test]
fn strings_0469() {
    ok("print(\"a,b,c\".indexOf(\"\"))", &["0"]);
}

#[test]
fn strings_0470() {
    ok("print(\"a,b,c\".lastIndexOf(\"\"))", &["5"]);
}

#[test]
fn strings_0471() {
    ok("print(\"a,b,c\".indexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0472() {
    ok("print(\"a,b,c\".lastIndexOf(\"a\"))", &["0"]);
}

#[test]
fn strings_0473() {
    ok("print(\"a,b,c\".indexOf(\"b\"))", &["2"]);
}

#[test]
fn strings_0474() {
    ok("print(\"a,b,c\".lastIndexOf(\"b\"))", &["2"]);
}

#[test]
fn strings_0475() {
    ok("print(\"a,b,c\".indexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0476() {
    ok("print(\"a,b,c\".lastIndexOf(\"x\"))", &["-1"]);
}

#[test]
fn strings_0477() {
    ok("print(\"a,b,c\".indexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0478() {
    ok("print(\"a,b,c\".lastIndexOf(\"world\"))", &["-1"]);
}

#[test]
fn strings_0479() {
    ok("print(\"a,b,c\".indexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0480() {
    ok("print(\"a,b,c\".lastIndexOf(\"z\"))", &["-1"]);
}

#[test]
fn strings_0481() {
    ok("print(\"a,b,c\".startsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0482() {
    ok("print(\"a,b,c\".endsWith(\"\"))", &["true"]);
}

#[test]
fn strings_0483() {
    ok("print(\"a,b,c\".startsWith(\"a\"))", &["true"]);
}

#[test]
fn strings_0484() {
    ok("print(\"a,b,c\".endsWith(\"a\"))", &["false"]);
}

#[test]
fn strings_0485() {
    ok("print(\"a,b,c\".startsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0486() {
    ok("print(\"a,b,c\".endsWith(\"hello\"))", &["false"]);
}

#[test]
fn strings_0487() {
    ok("print(\"a,b,c\".startsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0488() {
    ok("print(\"a,b,c\".endsWith(\"world\"))", &["false"]);
}

#[test]
fn strings_0489() {
    ok("print(\"a,b,c\".startsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0490() {
    ok("print(\"a,b,c\".endsWith(\"z\"))", &["false"]);
}

#[test]
fn strings_0491() {
    ok("print(\"a,b,c\".split(\",\"))", &["[a, b, c]"]);
}

#[test]
fn strings_0492() {
    ok("print(\"a,b,c\".split(\" \"))", &["[a,b,c]"]);
}

#[test]
fn strings_0493() {
    ok("print(\"a,b,c\".split(\"\"))", &["[a, ,, b, ,, c]"]);
}

#[test]
fn strings_0494() {
    ok("print(\"a,b,c\".split(\"b\"))", &["[a,, ,c]"]);
}

#[test]
fn strings_0495() {
    ok("print(\"a,b,c\".repeat(0))", &[""]);
}

#[test]
fn strings_0496() {
    ok("print(\"a,b,c\".repeat(1))", &["a,b,c"]);
}

#[test]
fn strings_0497() {
    ok("print(\"a,b,c\".repeat(2))", &["a,b,ca,b,c"]);
}

#[test]
fn strings_0498() {
    ok("print(\"a,b,c\".repeat(3))", &["a,b,ca,b,ca,b,c"]);
}

#[test]
fn strings_0499() {
    ok("print(\"a,b,c\".padStart(0, \"0\"))", &["a,b,c"]);
}

#[test]
fn strings_0500() {
    ok("print(\"a,b,c\".padEnd(0, \"*\"))", &["a,b,c"]);
}
