//! Generated 2x-coverage matrix for `math_types` (Todo #32).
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
fn math_types_0001() {
    ok("import System.utils.Math\nprint(Math.Infinity)", &["inf"]);
}

#[test]
fn math_types_0002() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.Infinity))",
        &["number"],
    );
}

#[test]
fn math_types_0003() {
    ok("import System.utils.Math\nprint(Math.NaN)", &["nan"]);
}

#[test]
fn math_types_0004() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.NaN))",
        &["number"],
    );
}

#[test]
fn math_types_0005() {
    ok("import System.utils.Math\nprint(Math.inf)", &["inf"]);
}

#[test]
fn math_types_0006() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.inf))",
        &["number"],
    );
}

#[test]
fn math_types_0007() {
    ok("import System.utils.Math\nprint(Math.nan)", &["nan"]);
}

#[test]
fn math_types_0008() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.nan))",
        &["number"],
    );
}

#[test]
fn math_types_0009() {
    ok(
        "import System.utils.Math\nprint(Math.pi)",
        &["3.141592653589793"],
    );
}

#[test]
fn math_types_0010() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.pi))",
        &["number"],
    );
}

#[test]
fn math_types_0011() {
    ok(
        "import System.utils.Math\nprint(Math.e)",
        &["2.718281828459045"],
    );
}

#[test]
fn math_types_0012() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.e))",
        &["number"],
    );
}

#[test]
fn math_types_0013() {
    ok(
        "import System.utils.Math\nprint(Math.tau)",
        &["6.283185307179586"],
    );
}

#[test]
fn math_types_0014() {
    ok(
        "import System.utils.Math\nprint(typeOf(Math.tau))",
        &["number"],
    );
}

#[test]
fn math_types_0015() {
    ok("import System.utils.Math\nprint(Math.abs(-9))", &["9"]);
}

#[test]
fn math_types_0016() {
    ok("import System.utils.Math\nprint(Math.abs(-2.5))", &["2.5"]);
}

#[test]
fn math_types_0017() {
    ok("import System.utils.Math\nprint(Math.abs(-1))", &["1"]);
}

#[test]
fn math_types_0018() {
    ok("import System.utils.Math\nprint(Math.abs(-0.5))", &["0.5"]);
}

#[test]
fn math_types_0019() {
    ok("import System.utils.Math\nprint(Math.abs(0))", &["0"]);
}

#[test]
fn math_types_0020() {
    ok("import System.utils.Math\nprint(Math.abs(0.5))", &["0.5"]);
}

#[test]
fn math_types_0021() {
    ok("import System.utils.Math\nprint(Math.abs(1))", &["1"]);
}

#[test]
fn math_types_0022() {
    ok("import System.utils.Math\nprint(Math.abs(2))", &["2"]);
}

#[test]
fn math_types_0023() {
    ok("import System.utils.Math\nprint(Math.abs(2.5))", &["2.5"]);
}

#[test]
fn math_types_0024() {
    ok("import System.utils.Math\nprint(Math.abs(9))", &["9"]);
}

#[test]
fn math_types_0025() {
    ok("import System.utils.Math\nprint(Math.abs(16))", &["16"]);
}

#[test]
fn math_types_0026() {
    ok("import System.utils.Math\nprint(Math.abs(100))", &["100"]);
}

#[test]
fn math_types_0027() {
    ok("import System.utils.Math\nprint(Math.ceil(-9))", &["-9"]);
}

#[test]
fn math_types_0028() {
    ok("import System.utils.Math\nprint(Math.ceil(-2.5))", &["-2"]);
}

#[test]
fn math_types_0029() {
    ok("import System.utils.Math\nprint(Math.ceil(-1))", &["-1"]);
}

#[test]
fn math_types_0030() {
    ok("import System.utils.Math\nprint(Math.ceil(-0.5))", &["0"]);
}

#[test]
fn math_types_0031() {
    ok("import System.utils.Math\nprint(Math.ceil(0))", &["0"]);
}

#[test]
fn math_types_0032() {
    ok("import System.utils.Math\nprint(Math.ceil(0.5))", &["1"]);
}

#[test]
fn math_types_0033() {
    ok("import System.utils.Math\nprint(Math.ceil(1))", &["1"]);
}

#[test]
fn math_types_0034() {
    ok("import System.utils.Math\nprint(Math.ceil(2))", &["2"]);
}

#[test]
fn math_types_0035() {
    ok("import System.utils.Math\nprint(Math.ceil(2.5))", &["3"]);
}

#[test]
fn math_types_0036() {
    ok("import System.utils.Math\nprint(Math.ceil(9))", &["9"]);
}

#[test]
fn math_types_0037() {
    ok("import System.utils.Math\nprint(Math.ceil(16))", &["16"]);
}

#[test]
fn math_types_0038() {
    ok("import System.utils.Math\nprint(Math.ceil(100))", &["100"]);
}

#[test]
fn math_types_0039() {
    ok("import System.utils.Math\nprint(Math.floor(-9))", &["-9"]);
}

#[test]
fn math_types_0040() {
    ok("import System.utils.Math\nprint(Math.floor(-2.5))", &["-3"]);
}

#[test]
fn math_types_0041() {
    ok("import System.utils.Math\nprint(Math.floor(-1))", &["-1"]);
}

#[test]
fn math_types_0042() {
    ok("import System.utils.Math\nprint(Math.floor(-0.5))", &["-1"]);
}

#[test]
fn math_types_0043() {
    ok("import System.utils.Math\nprint(Math.floor(0))", &["0"]);
}

#[test]
fn math_types_0044() {
    ok("import System.utils.Math\nprint(Math.floor(0.5))", &["0"]);
}

#[test]
fn math_types_0045() {
    ok("import System.utils.Math\nprint(Math.floor(1))", &["1"]);
}

#[test]
fn math_types_0046() {
    ok("import System.utils.Math\nprint(Math.floor(2))", &["2"]);
}

#[test]
fn math_types_0047() {
    ok("import System.utils.Math\nprint(Math.floor(2.5))", &["2"]);
}

#[test]
fn math_types_0048() {
    ok("import System.utils.Math\nprint(Math.floor(9))", &["9"]);
}

#[test]
fn math_types_0049() {
    ok("import System.utils.Math\nprint(Math.floor(16))", &["16"]);
}

#[test]
fn math_types_0050() {
    ok("import System.utils.Math\nprint(Math.floor(100))", &["100"]);
}

#[test]
fn math_types_0051() {
    ok("import System.utils.Math\nprint(Math.round(-9))", &["-9"]);
}

#[test]
fn math_types_0052() {
    ok("import System.utils.Math\nprint(Math.round(-2.5))", &["-2"]);
}

#[test]
fn math_types_0053() {
    ok("import System.utils.Math\nprint(Math.round(-1))", &["-1"]);
}

#[test]
fn math_types_0054() {
    ok("import System.utils.Math\nprint(Math.round(-0.5))", &["0"]);
}

#[test]
fn math_types_0055() {
    ok("import System.utils.Math\nprint(Math.round(0))", &["0"]);
}

#[test]
fn math_types_0056() {
    ok("import System.utils.Math\nprint(Math.round(0.5))", &["0"]);
}

#[test]
fn math_types_0057() {
    ok("import System.utils.Math\nprint(Math.round(1))", &["1"]);
}

#[test]
fn math_types_0058() {
    ok("import System.utils.Math\nprint(Math.round(2))", &["2"]);
}

#[test]
fn math_types_0059() {
    ok("import System.utils.Math\nprint(Math.round(2.5))", &["2"]);
}

#[test]
fn math_types_0060() {
    ok("import System.utils.Math\nprint(Math.round(9))", &["9"]);
}

#[test]
fn math_types_0061() {
    ok("import System.utils.Math\nprint(Math.round(16))", &["16"]);
}

#[test]
fn math_types_0062() {
    ok("import System.utils.Math\nprint(Math.round(100))", &["100"]);
}

#[test]
fn math_types_0063() {
    ok("import System.utils.Math\nprint(Math.trunc(-9))", &["-9"]);
}

#[test]
fn math_types_0064() {
    ok("import System.utils.Math\nprint(Math.trunc(-2.5))", &["-2"]);
}

#[test]
fn math_types_0065() {
    ok("import System.utils.Math\nprint(Math.trunc(-1))", &["-1"]);
}

#[test]
fn math_types_0066() {
    ok("import System.utils.Math\nprint(Math.trunc(-0.5))", &["0"]);
}

#[test]
fn math_types_0067() {
    ok("import System.utils.Math\nprint(Math.trunc(0))", &["0"]);
}

#[test]
fn math_types_0068() {
    ok("import System.utils.Math\nprint(Math.trunc(0.5))", &["0"]);
}

#[test]
fn math_types_0069() {
    ok("import System.utils.Math\nprint(Math.trunc(1))", &["1"]);
}

#[test]
fn math_types_0070() {
    ok("import System.utils.Math\nprint(Math.trunc(2))", &["2"]);
}

#[test]
fn math_types_0071() {
    ok("import System.utils.Math\nprint(Math.trunc(2.5))", &["2"]);
}

#[test]
fn math_types_0072() {
    ok("import System.utils.Math\nprint(Math.trunc(9))", &["9"]);
}

#[test]
fn math_types_0073() {
    ok("import System.utils.Math\nprint(Math.trunc(16))", &["16"]);
}

#[test]
fn math_types_0074() {
    ok("import System.utils.Math\nprint(Math.trunc(100))", &["100"]);
}

#[test]
fn math_types_0075() {
    ok("import System.utils.Math\nprint(Math.sqrt(-9))", &["nan"]);
}

#[test]
fn math_types_0076() {
    ok("import System.utils.Math\nprint(Math.sqrt(-2.5))", &["nan"]);
}

#[test]
fn math_types_0077() {
    ok("import System.utils.Math\nprint(Math.sqrt(-1))", &["nan"]);
}

#[test]
fn math_types_0078() {
    ok("import System.utils.Math\nprint(Math.sqrt(-0.5))", &["nan"]);
}

#[test]
fn math_types_0079() {
    ok("import System.utils.Math\nprint(Math.sqrt(0))", &["0.0"]);
}

#[test]
fn math_types_0080() {
    ok(
        "import System.utils.Math\nprint(Math.sqrt(0.5))",
        &["0.7071067811865476"],
    );
}

#[test]
fn math_types_0081() {
    ok("import System.utils.Math\nprint(Math.sqrt(1))", &["1.0"]);
}

#[test]
fn math_types_0082() {
    ok(
        "import System.utils.Math\nprint(Math.sqrt(2))",
        &["1.4142135623730951"],
    );
}

#[test]
fn math_types_0083() {
    ok(
        "import System.utils.Math\nprint(Math.sqrt(2.5))",
        &["1.5811388300841898"],
    );
}

#[test]
fn math_types_0084() {
    ok("import System.utils.Math\nprint(Math.sqrt(9))", &["3.0"]);
}

#[test]
fn math_types_0085() {
    ok("import System.utils.Math\nprint(Math.sqrt(16))", &["4.0"]);
}

#[test]
fn math_types_0086() {
    ok("import System.utils.Math\nprint(Math.sqrt(100))", &["10.0"]);
}

#[test]
fn math_types_0087() {
    ok(
        "import System.utils.Math\nprint(Math.exp(-9))",
        &["0.00012340980408667956"],
    );
}

#[test]
fn math_types_0088() {
    ok(
        "import System.utils.Math\nprint(Math.exp(-2.5))",
        &["0.0820849986238988"],
    );
}

#[test]
fn math_types_0089() {
    ok(
        "import System.utils.Math\nprint(Math.exp(-1))",
        &["0.36787944117144233"],
    );
}

#[test]
fn math_types_0090() {
    ok(
        "import System.utils.Math\nprint(Math.exp(-0.5))",
        &["0.6065306597126334"],
    );
}

#[test]
fn math_types_0091() {
    ok("import System.utils.Math\nprint(Math.exp(0))", &["1.0"]);
}

#[test]
fn math_types_0092() {
    ok(
        "import System.utils.Math\nprint(Math.exp(0.5))",
        &["1.6487212707001282"],
    );
}

#[test]
fn math_types_0093() {
    ok(
        "import System.utils.Math\nprint(Math.exp(1))",
        &["2.718281828459045"],
    );
}

#[test]
fn math_types_0094() {
    ok(
        "import System.utils.Math\nprint(Math.exp(2))",
        &["7.38905609893065"],
    );
}

#[test]
fn math_types_0095() {
    ok(
        "import System.utils.Math\nprint(Math.exp(2.5))",
        &["12.182493960703473"],
    );
}

#[test]
fn math_types_0096() {
    ok(
        "import System.utils.Math\nprint(Math.exp(9))",
        &["8103.083927575384"],
    );
}

#[test]
fn math_types_0097() {
    ok(
        "import System.utils.Math\nprint(Math.exp(16))",
        &["8886110.520507872"],
    );
}

#[test]
fn math_types_0098() {
    ok(
        "import System.utils.Math\nprint(Math.exp(100))",
        &["2.6881171418161356e+43"],
    );
}

#[test]
fn math_types_0099() {
    ok("import System.utils.Math\nprint(Math.log(-9))", &["nan"]);
}

#[test]
fn math_types_0100() {
    ok("import System.utils.Math\nprint(Math.log(-2.5))", &["nan"]);
}

#[test]
fn math_types_0101() {
    ok("import System.utils.Math\nprint(Math.log(-1))", &["nan"]);
}

#[test]
fn math_types_0102() {
    ok("import System.utils.Math\nprint(Math.log(-0.5))", &["nan"]);
}

#[test]
fn math_types_0103() {
    ok("import System.utils.Math\nprint(Math.log(0))", &["-inf"]);
}

#[test]
fn math_types_0104() {
    ok(
        "import System.utils.Math\nprint(Math.log(0.5))",
        &["-0.6931471805599453"],
    );
}

#[test]
fn math_types_0105() {
    ok("import System.utils.Math\nprint(Math.log(1))", &["0.0"]);
}

#[test]
fn math_types_0106() {
    ok(
        "import System.utils.Math\nprint(Math.log(2))",
        &["0.6931471805599453"],
    );
}

#[test]
fn math_types_0107() {
    ok(
        "import System.utils.Math\nprint(Math.log(2.5))",
        &["0.9162907318741551"],
    );
}

#[test]
fn math_types_0108() {
    ok(
        "import System.utils.Math\nprint(Math.log(9))",
        &["2.1972245773362196"],
    );
}

#[test]
fn math_types_0109() {
    ok(
        "import System.utils.Math\nprint(Math.log(16))",
        &["2.772588722239781"],
    );
}

#[test]
fn math_types_0110() {
    ok(
        "import System.utils.Math\nprint(Math.log(100))",
        &["4.605170185988092"],
    );
}

#[test]
fn math_types_0111() {
    ok("import System.utils.Math\nprint(Math.log2(-9))", &["nan"]);
}

#[test]
fn math_types_0112() {
    ok("import System.utils.Math\nprint(Math.log2(-2.5))", &["nan"]);
}

#[test]
fn math_types_0113() {
    ok("import System.utils.Math\nprint(Math.log2(-1))", &["nan"]);
}

#[test]
fn math_types_0114() {
    ok("import System.utils.Math\nprint(Math.log2(-0.5))", &["nan"]);
}

#[test]
fn math_types_0115() {
    ok("import System.utils.Math\nprint(Math.log2(0))", &["-inf"]);
}

#[test]
fn math_types_0116() {
    ok("import System.utils.Math\nprint(Math.log2(0.5))", &["-1.0"]);
}

#[test]
fn math_types_0117() {
    ok("import System.utils.Math\nprint(Math.log2(1))", &["0.0"]);
}

#[test]
fn math_types_0118() {
    ok("import System.utils.Math\nprint(Math.log2(2))", &["1.0"]);
}

#[test]
fn math_types_0119() {
    ok(
        "import System.utils.Math\nprint(Math.log2(2.5))",
        &["1.3219280948873624"],
    );
}

#[test]
fn math_types_0120() {
    ok(
        "import System.utils.Math\nprint(Math.log2(9))",
        &["3.169925001442312"],
    );
}

#[test]
fn math_types_0121() {
    ok("import System.utils.Math\nprint(Math.log2(16))", &["4.0"]);
}

#[test]
fn math_types_0122() {
    ok(
        "import System.utils.Math\nprint(Math.log2(100))",
        &["6.643856189774724"],
    );
}

#[test]
fn math_types_0123() {
    ok("import System.utils.Math\nprint(Math.log10(-9))", &["nan"]);
}

#[test]
fn math_types_0124() {
    ok(
        "import System.utils.Math\nprint(Math.log10(-2.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0125() {
    ok("import System.utils.Math\nprint(Math.log10(-1))", &["nan"]);
}

#[test]
fn math_types_0126() {
    ok(
        "import System.utils.Math\nprint(Math.log10(-0.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0127() {
    ok("import System.utils.Math\nprint(Math.log10(0))", &["-inf"]);
}

#[test]
fn math_types_0128() {
    ok(
        "import System.utils.Math\nprint(Math.log10(0.5))",
        &["-0.3010299956639812"],
    );
}

#[test]
fn math_types_0129() {
    ok("import System.utils.Math\nprint(Math.log10(1))", &["0.0"]);
}

#[test]
fn math_types_0130() {
    ok(
        "import System.utils.Math\nprint(Math.log10(2))",
        &["0.3010299956639812"],
    );
}

#[test]
fn math_types_0131() {
    ok(
        "import System.utils.Math\nprint(Math.log10(2.5))",
        &["0.3979400086720376"],
    );
}

#[test]
fn math_types_0132() {
    ok(
        "import System.utils.Math\nprint(Math.log10(9))",
        &["0.9542425094393249"],
    );
}

#[test]
fn math_types_0133() {
    ok(
        "import System.utils.Math\nprint(Math.log10(16))",
        &["1.2041199826559248"],
    );
}

#[test]
fn math_types_0134() {
    ok("import System.utils.Math\nprint(Math.log10(100))", &["2.0"]);
}

#[test]
fn math_types_0135() {
    ok(
        "import System.utils.Math\nprint(Math.sin(-9))",
        &["-0.4121184852417566"],
    );
}

#[test]
fn math_types_0136() {
    ok(
        "import System.utils.Math\nprint(Math.sin(-2.5))",
        &["-0.5984721441039565"],
    );
}

#[test]
fn math_types_0137() {
    ok(
        "import System.utils.Math\nprint(Math.sin(-1))",
        &["-0.8414709848078965"],
    );
}

#[test]
fn math_types_0138() {
    ok(
        "import System.utils.Math\nprint(Math.sin(-0.5))",
        &["-0.479425538604203"],
    );
}

#[test]
fn math_types_0139() {
    ok("import System.utils.Math\nprint(Math.sin(0))", &["0.0"]);
}

#[test]
fn math_types_0140() {
    ok(
        "import System.utils.Math\nprint(Math.sin(0.5))",
        &["0.479425538604203"],
    );
}

#[test]
fn math_types_0141() {
    ok(
        "import System.utils.Math\nprint(Math.sin(1))",
        &["0.8414709848078965"],
    );
}

#[test]
fn math_types_0142() {
    ok(
        "import System.utils.Math\nprint(Math.sin(2))",
        &["0.9092974268256817"],
    );
}

#[test]
fn math_types_0143() {
    ok(
        "import System.utils.Math\nprint(Math.sin(2.5))",
        &["0.5984721441039565"],
    );
}

#[test]
fn math_types_0144() {
    ok(
        "import System.utils.Math\nprint(Math.sin(9))",
        &["0.4121184852417566"],
    );
}

#[test]
fn math_types_0145() {
    ok(
        "import System.utils.Math\nprint(Math.sin(16))",
        &["-0.2879033166650653"],
    );
}

#[test]
fn math_types_0146() {
    ok(
        "import System.utils.Math\nprint(Math.sin(100))",
        &["-0.5063656411097588"],
    );
}

#[test]
fn math_types_0147() {
    ok(
        "import System.utils.Math\nprint(Math.cos(-9))",
        &["-0.9111302618846769"],
    );
}

#[test]
fn math_types_0148() {
    ok(
        "import System.utils.Math\nprint(Math.cos(-2.5))",
        &["-0.8011436155469337"],
    );
}

#[test]
fn math_types_0149() {
    ok(
        "import System.utils.Math\nprint(Math.cos(-1))",
        &["0.5403023058681398"],
    );
}

#[test]
fn math_types_0150() {
    ok(
        "import System.utils.Math\nprint(Math.cos(-0.5))",
        &["0.8775825618903728"],
    );
}

#[test]
fn math_types_0151() {
    ok("import System.utils.Math\nprint(Math.cos(0))", &["1.0"]);
}

#[test]
fn math_types_0152() {
    ok(
        "import System.utils.Math\nprint(Math.cos(0.5))",
        &["0.8775825618903728"],
    );
}

#[test]
fn math_types_0153() {
    ok(
        "import System.utils.Math\nprint(Math.cos(1))",
        &["0.5403023058681398"],
    );
}

#[test]
fn math_types_0154() {
    ok(
        "import System.utils.Math\nprint(Math.cos(2))",
        &["-0.4161468365471424"],
    );
}

#[test]
fn math_types_0155() {
    ok(
        "import System.utils.Math\nprint(Math.cos(2.5))",
        &["-0.8011436155469337"],
    );
}

#[test]
fn math_types_0156() {
    ok(
        "import System.utils.Math\nprint(Math.cos(9))",
        &["-0.9111302618846769"],
    );
}

#[test]
fn math_types_0157() {
    ok(
        "import System.utils.Math\nprint(Math.cos(16))",
        &["-0.9576594803233847"],
    );
}

#[test]
fn math_types_0158() {
    ok(
        "import System.utils.Math\nprint(Math.cos(100))",
        &["0.8623188722876839"],
    );
}

#[test]
fn math_types_0159() {
    ok(
        "import System.utils.Math\nprint(Math.tan(-9))",
        &["0.45231565944180985"],
    );
}

#[test]
fn math_types_0160() {
    ok(
        "import System.utils.Math\nprint(Math.tan(-2.5))",
        &["0.7470222972386603"],
    );
}

#[test]
fn math_types_0161() {
    ok(
        "import System.utils.Math\nprint(Math.tan(-1))",
        &["-1.5574077246549023"],
    );
}

#[test]
fn math_types_0162() {
    ok(
        "import System.utils.Math\nprint(Math.tan(-0.5))",
        &["-0.5463024898437905"],
    );
}

#[test]
fn math_types_0163() {
    ok("import System.utils.Math\nprint(Math.tan(0))", &["0.0"]);
}

#[test]
fn math_types_0164() {
    ok(
        "import System.utils.Math\nprint(Math.tan(0.5))",
        &["0.5463024898437905"],
    );
}

#[test]
fn math_types_0165() {
    ok(
        "import System.utils.Math\nprint(Math.tan(1))",
        &["1.5574077246549023"],
    );
}

#[test]
fn math_types_0166() {
    ok(
        "import System.utils.Math\nprint(Math.tan(2))",
        &["-2.185039863261519"],
    );
}

#[test]
fn math_types_0167() {
    ok(
        "import System.utils.Math\nprint(Math.tan(2.5))",
        &["-0.7470222972386603"],
    );
}

#[test]
fn math_types_0168() {
    ok(
        "import System.utils.Math\nprint(Math.tan(9))",
        &["-0.45231565944180985"],
    );
}

#[test]
fn math_types_0169() {
    ok(
        "import System.utils.Math\nprint(Math.tan(16))",
        &["0.3006322420239034"],
    );
}

#[test]
fn math_types_0170() {
    ok(
        "import System.utils.Math\nprint(Math.tan(100))",
        &["-0.5872139151569291"],
    );
}

#[test]
fn math_types_0171() {
    ok("import System.utils.Math\nprint(Math.asin(-9))", &["nan"]);
}

#[test]
fn math_types_0172() {
    ok("import System.utils.Math\nprint(Math.asin(-2.5))", &["nan"]);
}

#[test]
fn math_types_0173() {
    ok(
        "import System.utils.Math\nprint(Math.asin(-1))",
        &["-1.5707963267948966"],
    );
}

#[test]
fn math_types_0174() {
    ok(
        "import System.utils.Math\nprint(Math.asin(-0.5))",
        &["-0.5235987755982989"],
    );
}

#[test]
fn math_types_0175() {
    ok("import System.utils.Math\nprint(Math.asin(0))", &["0.0"]);
}

#[test]
fn math_types_0176() {
    ok(
        "import System.utils.Math\nprint(Math.asin(0.5))",
        &["0.5235987755982989"],
    );
}

#[test]
fn math_types_0177() {
    ok(
        "import System.utils.Math\nprint(Math.asin(1))",
        &["1.5707963267948966"],
    );
}

#[test]
fn math_types_0178() {
    ok("import System.utils.Math\nprint(Math.asin(2))", &["nan"]);
}

#[test]
fn math_types_0179() {
    ok("import System.utils.Math\nprint(Math.asin(2.5))", &["nan"]);
}

#[test]
fn math_types_0180() {
    ok("import System.utils.Math\nprint(Math.asin(9))", &["nan"]);
}

#[test]
fn math_types_0181() {
    ok("import System.utils.Math\nprint(Math.asin(16))", &["nan"]);
}

#[test]
fn math_types_0182() {
    ok("import System.utils.Math\nprint(Math.asin(100))", &["nan"]);
}

#[test]
fn math_types_0183() {
    ok("import System.utils.Math\nprint(Math.acos(-9))", &["nan"]);
}

#[test]
fn math_types_0184() {
    ok("import System.utils.Math\nprint(Math.acos(-2.5))", &["nan"]);
}

#[test]
fn math_types_0185() {
    ok(
        "import System.utils.Math\nprint(Math.acos(-1))",
        &["3.141592653589793"],
    );
}

#[test]
fn math_types_0186() {
    ok(
        "import System.utils.Math\nprint(Math.acos(-0.5))",
        &["2.0943951023931957"],
    );
}

#[test]
fn math_types_0187() {
    ok(
        "import System.utils.Math\nprint(Math.acos(0))",
        &["1.5707963267948966"],
    );
}

#[test]
fn math_types_0188() {
    ok(
        "import System.utils.Math\nprint(Math.acos(0.5))",
        &["1.0471975511965979"],
    );
}

#[test]
fn math_types_0189() {
    ok("import System.utils.Math\nprint(Math.acos(1))", &["0.0"]);
}

#[test]
fn math_types_0190() {
    ok("import System.utils.Math\nprint(Math.acos(2))", &["nan"]);
}

#[test]
fn math_types_0191() {
    ok("import System.utils.Math\nprint(Math.acos(2.5))", &["nan"]);
}

#[test]
fn math_types_0192() {
    ok("import System.utils.Math\nprint(Math.acos(9))", &["nan"]);
}

#[test]
fn math_types_0193() {
    ok("import System.utils.Math\nprint(Math.acos(16))", &["nan"]);
}

#[test]
fn math_types_0194() {
    ok("import System.utils.Math\nprint(Math.acos(100))", &["nan"]);
}

#[test]
fn math_types_0195() {
    ok(
        "import System.utils.Math\nprint(Math.atan(-9))",
        &["-1.460139105621001"],
    );
}

#[test]
fn math_types_0196() {
    ok(
        "import System.utils.Math\nprint(Math.atan(-2.5))",
        &["-1.1902899496825317"],
    );
}

#[test]
fn math_types_0197() {
    ok(
        "import System.utils.Math\nprint(Math.atan(-1))",
        &["-0.7853981633974483"],
    );
}

#[test]
fn math_types_0198() {
    ok(
        "import System.utils.Math\nprint(Math.atan(-0.5))",
        &["-0.4636476090008061"],
    );
}

#[test]
fn math_types_0199() {
    ok("import System.utils.Math\nprint(Math.atan(0))", &["0.0"]);
}

#[test]
fn math_types_0200() {
    ok(
        "import System.utils.Math\nprint(Math.atan(0.5))",
        &["0.4636476090008061"],
    );
}

#[test]
fn math_types_0201() {
    ok(
        "import System.utils.Math\nprint(Math.atan(1))",
        &["0.7853981633974483"],
    );
}

#[test]
fn math_types_0202() {
    ok(
        "import System.utils.Math\nprint(Math.atan(2))",
        &["1.1071487177940904"],
    );
}

#[test]
fn math_types_0203() {
    ok(
        "import System.utils.Math\nprint(Math.atan(2.5))",
        &["1.1902899496825317"],
    );
}

#[test]
fn math_types_0204() {
    ok(
        "import System.utils.Math\nprint(Math.atan(9))",
        &["1.460139105621001"],
    );
}

#[test]
fn math_types_0205() {
    ok(
        "import System.utils.Math\nprint(Math.atan(16))",
        &["1.5083775167989393"],
    );
}

#[test]
fn math_types_0206() {
    ok(
        "import System.utils.Math\nprint(Math.atan(100))",
        &["1.5607966601082315"],
    );
}

#[test]
fn math_types_0207() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(-9))",
        &["-4051.54190208279"],
    );
}

#[test]
fn math_types_0208() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(-2.5))",
        &["-6.0502044810397875"],
    );
}

#[test]
fn math_types_0209() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(-1))",
        &["-1.1752011936438014"],
    );
}

#[test]
fn math_types_0210() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(-0.5))",
        &["-0.5210953054937474"],
    );
}

#[test]
fn math_types_0211() {
    ok("import System.utils.Math\nprint(Math.sinh(0))", &["0.0"]);
}

#[test]
fn math_types_0212() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(0.5))",
        &["0.5210953054937474"],
    );
}

#[test]
fn math_types_0213() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(1))",
        &["1.1752011936438014"],
    );
}

#[test]
fn math_types_0214() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(2))",
        &["3.626860407847019"],
    );
}

#[test]
fn math_types_0215() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(2.5))",
        &["6.0502044810397875"],
    );
}

#[test]
fn math_types_0216() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(9))",
        &["4051.54190208279"],
    );
}

#[test]
fn math_types_0217() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(16))",
        &["4443055.26025388"],
    );
}

#[test]
fn math_types_0218() {
    ok(
        "import System.utils.Math\nprint(Math.sinh(100))",
        &["1.3440585709080678e+43"],
    );
}

#[test]
fn math_types_0219() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(-9))",
        &["4051.5420254925943"],
    );
}

#[test]
fn math_types_0220() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(-2.5))",
        &["6.132289479663686"],
    );
}

#[test]
fn math_types_0221() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(-1))",
        &["1.5430806348152437"],
    );
}

#[test]
fn math_types_0222() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(-0.5))",
        &["1.1276259652063807"],
    );
}

#[test]
fn math_types_0223() {
    ok("import System.utils.Math\nprint(Math.cosh(0))", &["1.0"]);
}

#[test]
fn math_types_0224() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(0.5))",
        &["1.1276259652063807"],
    );
}

#[test]
fn math_types_0225() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(1))",
        &["1.5430806348152437"],
    );
}

#[test]
fn math_types_0226() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(2))",
        &["3.7621956910836314"],
    );
}

#[test]
fn math_types_0227() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(2.5))",
        &["6.132289479663686"],
    );
}

#[test]
fn math_types_0228() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(9))",
        &["4051.5420254925943"],
    );
}

#[test]
fn math_types_0229() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(16))",
        &["4443055.260253992"],
    );
}

#[test]
fn math_types_0230() {
    ok(
        "import System.utils.Math\nprint(Math.cosh(100))",
        &["1.3440585709080678e+43"],
    );
}

#[test]
fn math_types_0231() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(-9))",
        &["-0.999999969540041"],
    );
}

#[test]
fn math_types_0232() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(-2.5))",
        &["-0.9866142981514303"],
    );
}

#[test]
fn math_types_0233() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(-1))",
        &["-0.7615941559557649"],
    );
}

#[test]
fn math_types_0234() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(-0.5))",
        &["-0.46211715726000974"],
    );
}

#[test]
fn math_types_0235() {
    ok("import System.utils.Math\nprint(Math.tanh(0))", &["0.0"]);
}

#[test]
fn math_types_0236() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(0.5))",
        &["0.46211715726000974"],
    );
}

#[test]
fn math_types_0237() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(1))",
        &["0.7615941559557649"],
    );
}

#[test]
fn math_types_0238() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(2))",
        &["0.9640275800758169"],
    );
}

#[test]
fn math_types_0239() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(2.5))",
        &["0.9866142981514303"],
    );
}

#[test]
fn math_types_0240() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(9))",
        &["0.999999969540041"],
    );
}

#[test]
fn math_types_0241() {
    ok(
        "import System.utils.Math\nprint(Math.tanh(16))",
        &["0.9999999999999747"],
    );
}

#[test]
fn math_types_0242() {
    ok("import System.utils.Math\nprint(Math.tanh(100))", &["1.0"]);
}

#[test]
fn math_types_0243() {
    ok("import System.utils.Math\nprint(Math.sign(-9))", &["-1"]);
}

#[test]
fn math_types_0244() {
    ok("import System.utils.Math\nprint(Math.sign(-2.5))", &["-1"]);
}

#[test]
fn math_types_0245() {
    ok("import System.utils.Math\nprint(Math.sign(-1))", &["-1"]);
}

#[test]
fn math_types_0246() {
    ok("import System.utils.Math\nprint(Math.sign(-0.5))", &["-1"]);
}

#[test]
fn math_types_0247() {
    ok("import System.utils.Math\nprint(Math.sign(0))", &["0"]);
}

#[test]
fn math_types_0248() {
    ok("import System.utils.Math\nprint(Math.sign(0.5))", &["1"]);
}

#[test]
fn math_types_0249() {
    ok("import System.utils.Math\nprint(Math.sign(1))", &["1"]);
}

#[test]
fn math_types_0250() {
    ok("import System.utils.Math\nprint(Math.sign(2))", &["1"]);
}

#[test]
fn math_types_0251() {
    ok("import System.utils.Math\nprint(Math.sign(2.5))", &["1"]);
}

#[test]
fn math_types_0252() {
    ok("import System.utils.Math\nprint(Math.sign(9))", &["1"]);
}

#[test]
fn math_types_0253() {
    ok("import System.utils.Math\nprint(Math.sign(16))", &["1"]);
}

#[test]
fn math_types_0254() {
    ok("import System.utils.Math\nprint(Math.sign(100))", &["1"]);
}

#[test]
fn math_types_0255() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-9, 2))",
        &["81.0"],
    );
}

#[test]
fn math_types_0256() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-9, 2))",
        &["-1.3521273809209546"],
    );
}

#[test]
fn math_types_0257() {
    ok("import System.utils.Math\nprint(Math.min(-9, 2))", &["-9"]);
}

#[test]
fn math_types_0258() {
    ok("import System.utils.Math\nprint(Math.max(-9, 2))", &["2"]);
}

#[test]
fn math_types_0259() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-9, 3))",
        &["-729.0"],
    );
}

#[test]
fn math_types_0260() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-9, 3))",
        &["-1.2490457723982544"],
    );
}

#[test]
fn math_types_0261() {
    ok("import System.utils.Math\nprint(Math.min(-9, 3))", &["-9"]);
}

#[test]
fn math_types_0262() {
    ok("import System.utils.Math\nprint(Math.max(-9, 3))", &["3"]);
}

#[test]
fn math_types_0263() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-9, 0.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0264() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-9, 0.5))",
        &["-1.5152978215491797"],
    );
}

#[test]
fn math_types_0265() {
    ok(
        "import System.utils.Math\nprint(Math.min(-9, 0.5))",
        &["-9"],
    );
}

#[test]
fn math_types_0266() {
    ok(
        "import System.utils.Math\nprint(Math.max(-9, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0267() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-9, -2))",
        &["0.012345679012345678"],
    );
}

#[test]
fn math_types_0268() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-9, -2))",
        &["-1.7894652726688385"],
    );
}

#[test]
fn math_types_0269() {
    ok("import System.utils.Math\nprint(Math.min(-9, -2))", &["-9"]);
}

#[test]
fn math_types_0270() {
    ok("import System.utils.Math\nprint(Math.max(-9, -2))", &["-2"]);
}

#[test]
fn math_types_0271() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-9, 10))",
        &["3486784401.0"],
    );
}

#[test]
fn math_types_0272() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-9, 10))",
        &["-0.7328151017865066"],
    );
}

#[test]
fn math_types_0273() {
    ok("import System.utils.Math\nprint(Math.min(-9, 10))", &["-9"]);
}

#[test]
fn math_types_0274() {
    ok("import System.utils.Math\nprint(Math.max(-9, 10))", &["10"]);
}

#[test]
fn math_types_0275() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-2.5, 2))",
        &["6.25"],
    );
}

#[test]
fn math_types_0276() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-2.5, 2))",
        &["-0.8960553845713439"],
    );
}

#[test]
fn math_types_0277() {
    ok(
        "import System.utils.Math\nprint(Math.min(-2.5, 2))",
        &["-2.5"],
    );
}

#[test]
fn math_types_0278() {
    ok("import System.utils.Math\nprint(Math.max(-2.5, 2))", &["2"]);
}

#[test]
fn math_types_0279() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-2.5, 3))",
        &["-15.625"],
    );
}

#[test]
fn math_types_0280() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-2.5, 3))",
        &["-0.6947382761967031"],
    );
}

#[test]
fn math_types_0281() {
    ok(
        "import System.utils.Math\nprint(Math.min(-2.5, 3))",
        &["-2.5"],
    );
}

#[test]
fn math_types_0282() {
    ok("import System.utils.Math\nprint(Math.max(-2.5, 3))", &["3"]);
}

#[test]
fn math_types_0283() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-2.5, 0.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0284() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-2.5, 0.5))",
        &["-1.373400766945016"],
    );
}

#[test]
fn math_types_0285() {
    ok(
        "import System.utils.Math\nprint(Math.min(-2.5, 0.5))",
        &["-2.5"],
    );
}

#[test]
fn math_types_0286() {
    ok(
        "import System.utils.Math\nprint(Math.max(-2.5, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0287() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-2.5, -2))",
        &["0.16"],
    );
}

#[test]
fn math_types_0288() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-2.5, -2))",
        &["-2.2455372690184494"],
    );
}

#[test]
fn math_types_0289() {
    ok(
        "import System.utils.Math\nprint(Math.min(-2.5, -2))",
        &["-2.5"],
    );
}

#[test]
fn math_types_0290() {
    ok(
        "import System.utils.Math\nprint(Math.max(-2.5, -2))",
        &["-2"],
    );
}

#[test]
fn math_types_0291() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-2.5, 10))",
        &["9536.7431640625"],
    );
}

#[test]
fn math_types_0292() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-2.5, 10))",
        &["-0.24497866312686414"],
    );
}

#[test]
fn math_types_0293() {
    ok(
        "import System.utils.Math\nprint(Math.min(-2.5, 10))",
        &["-2.5"],
    );
}

#[test]
fn math_types_0294() {
    ok(
        "import System.utils.Math\nprint(Math.max(-2.5, 10))",
        &["10"],
    );
}

#[test]
fn math_types_0295() {
    ok("import System.utils.Math\nprint(Math.pow(-1, 2))", &["1.0"]);
}

#[test]
fn math_types_0296() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-1, 2))",
        &["-0.4636476090008061"],
    );
}

#[test]
fn math_types_0297() {
    ok("import System.utils.Math\nprint(Math.min(-1, 2))", &["-1"]);
}

#[test]
fn math_types_0298() {
    ok("import System.utils.Math\nprint(Math.max(-1, 2))", &["2"]);
}

#[test]
fn math_types_0299() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-1, 3))",
        &["-1.0"],
    );
}

#[test]
fn math_types_0300() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-1, 3))",
        &["-0.3217505543966422"],
    );
}

#[test]
fn math_types_0301() {
    ok("import System.utils.Math\nprint(Math.min(-1, 3))", &["-1"]);
}

#[test]
fn math_types_0302() {
    ok("import System.utils.Math\nprint(Math.max(-1, 3))", &["3"]);
}

#[test]
fn math_types_0303() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-1, 0.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0304() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-1, 0.5))",
        &["-1.1071487177940904"],
    );
}

#[test]
fn math_types_0305() {
    ok(
        "import System.utils.Math\nprint(Math.min(-1, 0.5))",
        &["-1"],
    );
}

#[test]
fn math_types_0306() {
    ok(
        "import System.utils.Math\nprint(Math.max(-1, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0307() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-1, -2))",
        &["1.0"],
    );
}

#[test]
fn math_types_0308() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-1, -2))",
        &["-2.677945044588987"],
    );
}

#[test]
fn math_types_0309() {
    ok("import System.utils.Math\nprint(Math.min(-1, -2))", &["-2"]);
}

#[test]
fn math_types_0310() {
    ok("import System.utils.Math\nprint(Math.max(-1, -2))", &["-1"]);
}

#[test]
fn math_types_0311() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-1, 10))",
        &["1.0"],
    );
}

#[test]
fn math_types_0312() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-1, 10))",
        &["-0.09966865249116202"],
    );
}

#[test]
fn math_types_0313() {
    ok("import System.utils.Math\nprint(Math.min(-1, 10))", &["-1"]);
}

#[test]
fn math_types_0314() {
    ok("import System.utils.Math\nprint(Math.max(-1, 10))", &["10"]);
}

#[test]
fn math_types_0315() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-0.5, 2))",
        &["0.25"],
    );
}

#[test]
fn math_types_0316() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-0.5, 2))",
        &["-0.24497866312686414"],
    );
}

#[test]
fn math_types_0317() {
    ok(
        "import System.utils.Math\nprint(Math.min(-0.5, 2))",
        &["-0.5"],
    );
}

#[test]
fn math_types_0318() {
    ok("import System.utils.Math\nprint(Math.max(-0.5, 2))", &["2"]);
}

#[test]
fn math_types_0319() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-0.5, 3))",
        &["-0.125"],
    );
}

#[test]
fn math_types_0320() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-0.5, 3))",
        &["-0.16514867741462683"],
    );
}

#[test]
fn math_types_0321() {
    ok(
        "import System.utils.Math\nprint(Math.min(-0.5, 3))",
        &["-0.5"],
    );
}

#[test]
fn math_types_0322() {
    ok("import System.utils.Math\nprint(Math.max(-0.5, 3))", &["3"]);
}

#[test]
fn math_types_0323() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-0.5, 0.5))",
        &["nan"],
    );
}

#[test]
fn math_types_0324() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-0.5, 0.5))",
        &["-0.7853981633974483"],
    );
}

#[test]
fn math_types_0325() {
    ok(
        "import System.utils.Math\nprint(Math.min(-0.5, 0.5))",
        &["-0.5"],
    );
}

#[test]
fn math_types_0326() {
    ok(
        "import System.utils.Math\nprint(Math.max(-0.5, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0327() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-0.5, -2))",
        &["4.0"],
    );
}

#[test]
fn math_types_0328() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-0.5, -2))",
        &["-2.896613990462929"],
    );
}

#[test]
fn math_types_0329() {
    ok(
        "import System.utils.Math\nprint(Math.min(-0.5, -2))",
        &["-2"],
    );
}

#[test]
fn math_types_0330() {
    ok(
        "import System.utils.Math\nprint(Math.max(-0.5, -2))",
        &["-0.5"],
    );
}

#[test]
fn math_types_0331() {
    ok(
        "import System.utils.Math\nprint(Math.pow(-0.5, 10))",
        &["0.0009765625"],
    );
}

#[test]
fn math_types_0332() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(-0.5, 10))",
        &["-0.04995839572194276"],
    );
}

#[test]
fn math_types_0333() {
    ok(
        "import System.utils.Math\nprint(Math.min(-0.5, 10))",
        &["-0.5"],
    );
}

#[test]
fn math_types_0334() {
    ok(
        "import System.utils.Math\nprint(Math.max(-0.5, 10))",
        &["10"],
    );
}

#[test]
fn math_types_0335() {
    ok("import System.utils.Math\nprint(Math.pow(0, 2))", &["0.0"]);
}

#[test]
fn math_types_0336() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0, 2))",
        &["0.0"],
    );
}

#[test]
fn math_types_0337() {
    ok("import System.utils.Math\nprint(Math.min(0, 2))", &["0"]);
}

#[test]
fn math_types_0338() {
    ok("import System.utils.Math\nprint(Math.max(0, 2))", &["2"]);
}

#[test]
fn math_types_0339() {
    ok("import System.utils.Math\nprint(Math.pow(0, 3))", &["0.0"]);
}

#[test]
fn math_types_0340() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0, 3))",
        &["0.0"],
    );
}

#[test]
fn math_types_0341() {
    ok("import System.utils.Math\nprint(Math.min(0, 3))", &["0"]);
}

#[test]
fn math_types_0342() {
    ok("import System.utils.Math\nprint(Math.max(0, 3))", &["3"]);
}

#[test]
fn math_types_0343() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0, 0.5))",
        &["0.0"],
    );
}

#[test]
fn math_types_0344() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0, 0.5))",
        &["0.0"],
    );
}

#[test]
fn math_types_0345() {
    ok("import System.utils.Math\nprint(Math.min(0, 0.5))", &["0"]);
}

#[test]
fn math_types_0346() {
    ok(
        "import System.utils.Math\nprint(Math.max(0, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0347() {
    ok("import System.utils.Math\nprint(Math.pow(0, -2))", &["inf"]);
}

#[test]
fn math_types_0348() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0, -2))",
        &["3.141592653589793"],
    );
}

#[test]
fn math_types_0349() {
    ok("import System.utils.Math\nprint(Math.min(0, -2))", &["-2"]);
}

#[test]
fn math_types_0350() {
    ok("import System.utils.Math\nprint(Math.max(0, -2))", &["0"]);
}

#[test]
fn math_types_0351() {
    ok("import System.utils.Math\nprint(Math.pow(0, 10))", &["0.0"]);
}

#[test]
fn math_types_0352() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0, 10))",
        &["0.0"],
    );
}

#[test]
fn math_types_0353() {
    ok("import System.utils.Math\nprint(Math.min(0, 10))", &["0"]);
}

#[test]
fn math_types_0354() {
    ok("import System.utils.Math\nprint(Math.max(0, 10))", &["10"]);
}

#[test]
fn math_types_0355() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0.5, 2))",
        &["0.25"],
    );
}

#[test]
fn math_types_0356() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0.5, 2))",
        &["0.24497866312686414"],
    );
}

#[test]
fn math_types_0357() {
    ok(
        "import System.utils.Math\nprint(Math.min(0.5, 2))",
        &["0.5"],
    );
}

#[test]
fn math_types_0358() {
    ok("import System.utils.Math\nprint(Math.max(0.5, 2))", &["2"]);
}

#[test]
fn math_types_0359() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0.5, 3))",
        &["0.125"],
    );
}

#[test]
fn math_types_0360() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0.5, 3))",
        &["0.16514867741462683"],
    );
}

#[test]
fn math_types_0361() {
    ok(
        "import System.utils.Math\nprint(Math.min(0.5, 3))",
        &["0.5"],
    );
}

#[test]
fn math_types_0362() {
    ok("import System.utils.Math\nprint(Math.max(0.5, 3))", &["3"]);
}

#[test]
fn math_types_0363() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0.5, 0.5))",
        &["0.7071067811865476"],
    );
}

#[test]
fn math_types_0364() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0.5, 0.5))",
        &["0.7853981633974483"],
    );
}

#[test]
fn math_types_0365() {
    ok(
        "import System.utils.Math\nprint(Math.min(0.5, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0366() {
    ok(
        "import System.utils.Math\nprint(Math.max(0.5, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0367() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0.5, -2))",
        &["4.0"],
    );
}

#[test]
fn math_types_0368() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0.5, -2))",
        &["2.896613990462929"],
    );
}

#[test]
fn math_types_0369() {
    ok(
        "import System.utils.Math\nprint(Math.min(0.5, -2))",
        &["-2"],
    );
}

#[test]
fn math_types_0370() {
    ok(
        "import System.utils.Math\nprint(Math.max(0.5, -2))",
        &["0.5"],
    );
}

#[test]
fn math_types_0371() {
    ok(
        "import System.utils.Math\nprint(Math.pow(0.5, 10))",
        &["0.0009765625"],
    );
}

#[test]
fn math_types_0372() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(0.5, 10))",
        &["0.04995839572194276"],
    );
}

#[test]
fn math_types_0373() {
    ok(
        "import System.utils.Math\nprint(Math.min(0.5, 10))",
        &["0.5"],
    );
}

#[test]
fn math_types_0374() {
    ok(
        "import System.utils.Math\nprint(Math.max(0.5, 10))",
        &["10"],
    );
}

#[test]
fn math_types_0375() {
    ok("import System.utils.Math\nprint(Math.pow(1, 2))", &["1.0"]);
}

#[test]
fn math_types_0376() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(1, 2))",
        &["0.4636476090008061"],
    );
}

#[test]
fn math_types_0377() {
    ok("import System.utils.Math\nprint(Math.min(1, 2))", &["1"]);
}

#[test]
fn math_types_0378() {
    ok("import System.utils.Math\nprint(Math.max(1, 2))", &["2"]);
}

#[test]
fn math_types_0379() {
    ok("import System.utils.Math\nprint(Math.pow(1, 3))", &["1.0"]);
}

#[test]
fn math_types_0380() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(1, 3))",
        &["0.3217505543966422"],
    );
}

#[test]
fn math_types_0381() {
    ok("import System.utils.Math\nprint(Math.min(1, 3))", &["1"]);
}

#[test]
fn math_types_0382() {
    ok("import System.utils.Math\nprint(Math.max(1, 3))", &["3"]);
}

#[test]
fn math_types_0383() {
    ok(
        "import System.utils.Math\nprint(Math.pow(1, 0.5))",
        &["1.0"],
    );
}

#[test]
fn math_types_0384() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(1, 0.5))",
        &["1.1071487177940904"],
    );
}

#[test]
fn math_types_0385() {
    ok(
        "import System.utils.Math\nprint(Math.min(1, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0386() {
    ok("import System.utils.Math\nprint(Math.max(1, 0.5))", &["1"]);
}

#[test]
fn math_types_0387() {
    ok("import System.utils.Math\nprint(Math.pow(1, -2))", &["1.0"]);
}

#[test]
fn math_types_0388() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(1, -2))",
        &["2.677945044588987"],
    );
}

#[test]
fn math_types_0389() {
    ok("import System.utils.Math\nprint(Math.min(1, -2))", &["-2"]);
}

#[test]
fn math_types_0390() {
    ok("import System.utils.Math\nprint(Math.max(1, -2))", &["1"]);
}

#[test]
fn math_types_0391() {
    ok("import System.utils.Math\nprint(Math.pow(1, 10))", &["1.0"]);
}

#[test]
fn math_types_0392() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(1, 10))",
        &["0.09966865249116202"],
    );
}

#[test]
fn math_types_0393() {
    ok("import System.utils.Math\nprint(Math.min(1, 10))", &["1"]);
}

#[test]
fn math_types_0394() {
    ok("import System.utils.Math\nprint(Math.max(1, 10))", &["10"]);
}

#[test]
fn math_types_0395() {
    ok("import System.utils.Math\nprint(Math.pow(2, 2))", &["4.0"]);
}

#[test]
fn math_types_0396() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2, 2))",
        &["0.7853981633974483"],
    );
}

#[test]
fn math_types_0397() {
    ok("import System.utils.Math\nprint(Math.min(2, 2))", &["2"]);
}

#[test]
fn math_types_0398() {
    ok("import System.utils.Math\nprint(Math.max(2, 2))", &["2"]);
}

#[test]
fn math_types_0399() {
    ok("import System.utils.Math\nprint(Math.pow(2, 3))", &["8.0"]);
}

#[test]
fn math_types_0400() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2, 3))",
        &["0.5880026035475675"],
    );
}

#[test]
fn math_types_0401() {
    ok("import System.utils.Math\nprint(Math.min(2, 3))", &["2"]);
}

#[test]
fn math_types_0402() {
    ok("import System.utils.Math\nprint(Math.max(2, 3))", &["3"]);
}

#[test]
fn math_types_0403() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2, 0.5))",
        &["1.4142135623730951"],
    );
}

#[test]
fn math_types_0404() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2, 0.5))",
        &["1.3258176636680326"],
    );
}

#[test]
fn math_types_0405() {
    ok(
        "import System.utils.Math\nprint(Math.min(2, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0406() {
    ok("import System.utils.Math\nprint(Math.max(2, 0.5))", &["2"]);
}

#[test]
fn math_types_0407() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2, -2))",
        &["0.25"],
    );
}

#[test]
fn math_types_0408() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2, -2))",
        &["2.356194490192345"],
    );
}

#[test]
fn math_types_0409() {
    ok("import System.utils.Math\nprint(Math.min(2, -2))", &["-2"]);
}

#[test]
fn math_types_0410() {
    ok("import System.utils.Math\nprint(Math.max(2, -2))", &["2"]);
}

#[test]
fn math_types_0411() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2, 10))",
        &["1024.0"],
    );
}

#[test]
fn math_types_0412() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2, 10))",
        &["0.19739555984988075"],
    );
}

#[test]
fn math_types_0413() {
    ok("import System.utils.Math\nprint(Math.min(2, 10))", &["2"]);
}

#[test]
fn math_types_0414() {
    ok("import System.utils.Math\nprint(Math.max(2, 10))", &["10"]);
}

#[test]
fn math_types_0415() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2.5, 2))",
        &["6.25"],
    );
}

#[test]
fn math_types_0416() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2.5, 2))",
        &["0.8960553845713439"],
    );
}

#[test]
fn math_types_0417() {
    ok("import System.utils.Math\nprint(Math.min(2.5, 2))", &["2"]);
}

#[test]
fn math_types_0418() {
    ok(
        "import System.utils.Math\nprint(Math.max(2.5, 2))",
        &["2.5"],
    );
}

#[test]
fn math_types_0419() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2.5, 3))",
        &["15.625"],
    );
}

#[test]
fn math_types_0420() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2.5, 3))",
        &["0.6947382761967031"],
    );
}

#[test]
fn math_types_0421() {
    ok(
        "import System.utils.Math\nprint(Math.min(2.5, 3))",
        &["2.5"],
    );
}

#[test]
fn math_types_0422() {
    ok("import System.utils.Math\nprint(Math.max(2.5, 3))", &["3"]);
}

#[test]
fn math_types_0423() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2.5, 0.5))",
        &["1.5811388300841898"],
    );
}

#[test]
fn math_types_0424() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2.5, 0.5))",
        &["1.373400766945016"],
    );
}

#[test]
fn math_types_0425() {
    ok(
        "import System.utils.Math\nprint(Math.min(2.5, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0426() {
    ok(
        "import System.utils.Math\nprint(Math.max(2.5, 0.5))",
        &["2.5"],
    );
}

#[test]
fn math_types_0427() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2.5, -2))",
        &["0.16"],
    );
}

#[test]
fn math_types_0428() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2.5, -2))",
        &["2.2455372690184494"],
    );
}

#[test]
fn math_types_0429() {
    ok(
        "import System.utils.Math\nprint(Math.min(2.5, -2))",
        &["-2"],
    );
}

#[test]
fn math_types_0430() {
    ok(
        "import System.utils.Math\nprint(Math.max(2.5, -2))",
        &["2.5"],
    );
}

#[test]
fn math_types_0431() {
    ok(
        "import System.utils.Math\nprint(Math.pow(2.5, 10))",
        &["9536.7431640625"],
    );
}

#[test]
fn math_types_0432() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(2.5, 10))",
        &["0.24497866312686414"],
    );
}

#[test]
fn math_types_0433() {
    ok(
        "import System.utils.Math\nprint(Math.min(2.5, 10))",
        &["2.5"],
    );
}

#[test]
fn math_types_0434() {
    ok(
        "import System.utils.Math\nprint(Math.max(2.5, 10))",
        &["10"],
    );
}

#[test]
fn math_types_0435() {
    ok("import System.utils.Math\nprint(Math.pow(9, 2))", &["81.0"]);
}

#[test]
fn math_types_0436() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(9, 2))",
        &["1.3521273809209546"],
    );
}

#[test]
fn math_types_0437() {
    ok("import System.utils.Math\nprint(Math.min(9, 2))", &["2"]);
}

#[test]
fn math_types_0438() {
    ok("import System.utils.Math\nprint(Math.max(9, 2))", &["9"]);
}

#[test]
fn math_types_0439() {
    ok(
        "import System.utils.Math\nprint(Math.pow(9, 3))",
        &["729.0"],
    );
}

#[test]
fn math_types_0440() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(9, 3))",
        &["1.2490457723982544"],
    );
}

#[test]
fn math_types_0441() {
    ok("import System.utils.Math\nprint(Math.min(9, 3))", &["3"]);
}

#[test]
fn math_types_0442() {
    ok("import System.utils.Math\nprint(Math.max(9, 3))", &["9"]);
}

#[test]
fn math_types_0443() {
    ok(
        "import System.utils.Math\nprint(Math.pow(9, 0.5))",
        &["3.0"],
    );
}

#[test]
fn math_types_0444() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(9, 0.5))",
        &["1.5152978215491797"],
    );
}

#[test]
fn math_types_0445() {
    ok(
        "import System.utils.Math\nprint(Math.min(9, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0446() {
    ok("import System.utils.Math\nprint(Math.max(9, 0.5))", &["9"]);
}

#[test]
fn math_types_0447() {
    ok(
        "import System.utils.Math\nprint(Math.pow(9, -2))",
        &["0.012345679012345678"],
    );
}

#[test]
fn math_types_0448() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(9, -2))",
        &["1.7894652726688385"],
    );
}

#[test]
fn math_types_0449() {
    ok("import System.utils.Math\nprint(Math.min(9, -2))", &["-2"]);
}

#[test]
fn math_types_0450() {
    ok("import System.utils.Math\nprint(Math.max(9, -2))", &["9"]);
}

#[test]
fn math_types_0451() {
    ok(
        "import System.utils.Math\nprint(Math.pow(9, 10))",
        &["3486784401.0"],
    );
}

#[test]
fn math_types_0452() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(9, 10))",
        &["0.7328151017865066"],
    );
}

#[test]
fn math_types_0453() {
    ok("import System.utils.Math\nprint(Math.min(9, 10))", &["9"]);
}

#[test]
fn math_types_0454() {
    ok("import System.utils.Math\nprint(Math.max(9, 10))", &["10"]);
}

#[test]
fn math_types_0455() {
    ok(
        "import System.utils.Math\nprint(Math.pow(16, 2))",
        &["256.0"],
    );
}

#[test]
fn math_types_0456() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(16, 2))",
        &["1.446441332248135"],
    );
}

#[test]
fn math_types_0457() {
    ok("import System.utils.Math\nprint(Math.min(16, 2))", &["2"]);
}

#[test]
fn math_types_0458() {
    ok("import System.utils.Math\nprint(Math.max(16, 2))", &["16"]);
}

#[test]
fn math_types_0459() {
    ok(
        "import System.utils.Math\nprint(Math.pow(16, 3))",
        &["4096.0"],
    );
}

#[test]
fn math_types_0460() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(16, 3))",
        &["1.3854483767992019"],
    );
}

#[test]
fn math_types_0461() {
    ok("import System.utils.Math\nprint(Math.min(16, 3))", &["3"]);
}

#[test]
fn math_types_0462() {
    ok("import System.utils.Math\nprint(Math.max(16, 3))", &["16"]);
}

#[test]
fn math_types_0463() {
    ok(
        "import System.utils.Math\nprint(Math.pow(16, 0.5))",
        &["4.0"],
    );
}

#[test]
fn math_types_0464() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(16, 0.5))",
        &["1.5395564933646284"],
    );
}

#[test]
fn math_types_0465() {
    ok(
        "import System.utils.Math\nprint(Math.min(16, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0466() {
    ok(
        "import System.utils.Math\nprint(Math.max(16, 0.5))",
        &["16"],
    );
}

#[test]
fn math_types_0467() {
    ok(
        "import System.utils.Math\nprint(Math.pow(16, -2))",
        &["0.00390625"],
    );
}

#[test]
fn math_types_0468() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(16, -2))",
        &["1.695151321341658"],
    );
}

#[test]
fn math_types_0469() {
    ok("import System.utils.Math\nprint(Math.min(16, -2))", &["-2"]);
}

#[test]
fn math_types_0470() {
    ok("import System.utils.Math\nprint(Math.max(16, -2))", &["16"]);
}

#[test]
fn math_types_0471() {
    ok(
        "import System.utils.Math\nprint(Math.pow(16, 10))",
        &["1099511627776.0"],
    );
}

#[test]
fn math_types_0472() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(16, 10))",
        &["1.0121970114513341"],
    );
}

#[test]
fn math_types_0473() {
    ok("import System.utils.Math\nprint(Math.min(16, 10))", &["10"]);
}

#[test]
fn math_types_0474() {
    ok("import System.utils.Math\nprint(Math.max(16, 10))", &["16"]);
}

#[test]
fn math_types_0475() {
    ok(
        "import System.utils.Math\nprint(Math.pow(100, 2))",
        &["10000.0"],
    );
}

#[test]
fn math_types_0476() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(100, 2))",
        &["1.550798992821746"],
    );
}

#[test]
fn math_types_0477() {
    ok("import System.utils.Math\nprint(Math.min(100, 2))", &["2"]);
}

#[test]
fn math_types_0478() {
    ok(
        "import System.utils.Math\nprint(Math.max(100, 2))",
        &["100"],
    );
}

#[test]
fn math_types_0479() {
    ok(
        "import System.utils.Math\nprint(Math.pow(100, 3))",
        &["1000000.0"],
    );
}

#[test]
fn math_types_0480() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(100, 3))",
        &["1.5408053219380187"],
    );
}

#[test]
fn math_types_0481() {
    ok("import System.utils.Math\nprint(Math.min(100, 3))", &["3"]);
}

#[test]
fn math_types_0482() {
    ok(
        "import System.utils.Math\nprint(Math.max(100, 3))",
        &["100"],
    );
}

#[test]
fn math_types_0483() {
    ok(
        "import System.utils.Math\nprint(Math.pow(100, 0.5))",
        &["10.0"],
    );
}

#[test]
fn math_types_0484() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(100, 0.5))",
        &["1.5657963684609384"],
    );
}

#[test]
fn math_types_0485() {
    ok(
        "import System.utils.Math\nprint(Math.min(100, 0.5))",
        &["0.5"],
    );
}

#[test]
fn math_types_0486() {
    ok(
        "import System.utils.Math\nprint(Math.max(100, 0.5))",
        &["100"],
    );
}

#[test]
fn math_types_0487() {
    ok(
        "import System.utils.Math\nprint(Math.pow(100, -2))",
        &["0.0001"],
    );
}

#[test]
fn math_types_0488() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(100, -2))",
        &["1.590793660768047"],
    );
}

#[test]
fn math_types_0489() {
    ok(
        "import System.utils.Math\nprint(Math.min(100, -2))",
        &["-2"],
    );
}

#[test]
fn math_types_0490() {
    ok(
        "import System.utils.Math\nprint(Math.max(100, -2))",
        &["100"],
    );
}

#[test]
fn math_types_0491() {
    ok(
        "import System.utils.Math\nprint(Math.pow(100, 10))",
        &["1e+20"],
    );
}

#[test]
fn math_types_0492() {
    ok(
        "import System.utils.Math\nprint(Math.atan2(100, 10))",
        &["1.4711276743037347"],
    );
}

#[test]
fn math_types_0493() {
    ok(
        "import System.utils.Math\nprint(Math.min(100, 10))",
        &["10"],
    );
}

#[test]
fn math_types_0494() {
    ok(
        "import System.utils.Math\nprint(Math.max(100, 10))",
        &["100"],
    );
}

#[test]
fn math_types_0495() {
    ok("import System.utils.Math\nprint(Math.min(1, 2, 3))", &["1"]);
}

#[test]
fn math_types_0496() {
    ok("import System.utils.Math\nprint(Math.max(1, 2, 3))", &["3"]);
}

#[test]
fn math_types_0497() {
    ok(
        "import System.utils.Math\nprint(Math.hypot(1, 2, 3))",
        &["3.7416573867739413"],
    );
}

#[test]
fn math_types_0498() {
    ok(
        "import System.utils.Math\nprint(Math.min(-1, -2, -3))",
        &["-3"],
    );
}

#[test]
fn math_types_0499() {
    ok(
        "import System.utils.Math\nprint(Math.max(-1, -2, -3))",
        &["-1"],
    );
}

#[test]
fn math_types_0500() {
    ok(
        "import System.utils.Math\nprint(Math.hypot(-1, -2, -3))",
        &["3.7416573867739413"],
    );
}
