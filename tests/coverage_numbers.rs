//! Generated 2x-coverage matrix for numbers (Todo #32).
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
fn numbers_0001() {
    ok("print(-12 + -12)", &["-24"]);
}

#[test]
fn numbers_0002() {
    ok("print(-12 - -12)", &["0"]);
}

#[test]
fn numbers_0003() {
    ok("print(-12 * -12)", &["144"]);
}

#[test]
fn numbers_0004() {
    ok("print(-12 / -12)", &["1.0"]);
}

#[test]
fn numbers_0005() {
    ok("print(-12 % -12)", &["0"]);
}

#[test]
fn numbers_0006() {
    ok("print(-12 == -12)", &["true"]);
}

#[test]
fn numbers_0007() {
    ok("print(-12 != -12)", &["false"]);
}

#[test]
fn numbers_0008() {
    ok("print(-12 < -12)", &["false"]);
}

#[test]
fn numbers_0009() {
    ok("print(-12 <= -12)", &["true"]);
}

#[test]
fn numbers_0010() {
    ok("print(-12 > -12)", &["false"]);
}

#[test]
fn numbers_0011() {
    ok("print(-12 >= -12)", &["true"]);
}

#[test]
fn numbers_0012() {
    ok("print(-12 + -11)", &["-23"]);
}

#[test]
fn numbers_0013() {
    ok("print(-12 - -11)", &["-1"]);
}

#[test]
fn numbers_0014() {
    ok("print(-12 * -11)", &["132"]);
}

#[test]
fn numbers_0015() {
    ok("print(-12 / -11)", &["1.0909090909090908"]);
}

#[test]
fn numbers_0016() {
    ok("print(-12 % -11)", &["-1"]);
}

#[test]
fn numbers_0017() {
    ok("print(-12 == -11)", &["false"]);
}

#[test]
fn numbers_0018() {
    ok("print(-12 != -11)", &["true"]);
}

#[test]
fn numbers_0019() {
    ok("print(-12 < -11)", &["true"]);
}

#[test]
fn numbers_0020() {
    ok("print(-12 <= -11)", &["true"]);
}

#[test]
fn numbers_0021() {
    ok("print(-12 > -11)", &["false"]);
}

#[test]
fn numbers_0022() {
    ok("print(-12 >= -11)", &["false"]);
}

#[test]
fn numbers_0023() {
    ok("print(-12 + -10)", &["-22"]);
}

#[test]
fn numbers_0024() {
    ok("print(-12 - -10)", &["-2"]);
}

#[test]
fn numbers_0025() {
    ok("print(-12 * -10)", &["120"]);
}

#[test]
fn numbers_0026() {
    ok("print(-12 / -10)", &["1.2"]);
}

#[test]
fn numbers_0027() {
    ok("print(-12 % -10)", &["-2"]);
}

#[test]
fn numbers_0028() {
    ok("print(-12 == -10)", &["false"]);
}

#[test]
fn numbers_0029() {
    ok("print(-12 != -10)", &["true"]);
}

#[test]
fn numbers_0030() {
    ok("print(-12 < -10)", &["true"]);
}

#[test]
fn numbers_0031() {
    ok("print(-12 <= -10)", &["true"]);
}

#[test]
fn numbers_0032() {
    ok("print(-12 > -10)", &["false"]);
}

#[test]
fn numbers_0033() {
    ok("print(-12 >= -10)", &["false"]);
}

#[test]
fn numbers_0034() {
    ok("print(-12 + -9)", &["-21"]);
}

#[test]
fn numbers_0035() {
    ok("print(-12 - -9)", &["-3"]);
}

#[test]
fn numbers_0036() {
    ok("print(-12 * -9)", &["108"]);
}

#[test]
fn numbers_0037() {
    ok("print(-12 / -9)", &["1.3333333333333333"]);
}

#[test]
fn numbers_0038() {
    ok("print(-12 % -9)", &["-3"]);
}

#[test]
fn numbers_0039() {
    ok("print(-12 == -9)", &["false"]);
}

#[test]
fn numbers_0040() {
    ok("print(-12 != -9)", &["true"]);
}

#[test]
fn numbers_0041() {
    ok("print(-12 < -9)", &["true"]);
}

#[test]
fn numbers_0042() {
    ok("print(-12 <= -9)", &["true"]);
}

#[test]
fn numbers_0043() {
    ok("print(-12 > -9)", &["false"]);
}

#[test]
fn numbers_0044() {
    ok("print(-12 >= -9)", &["false"]);
}

#[test]
fn numbers_0045() {
    ok("print(-12 + -8)", &["-20"]);
}

#[test]
fn numbers_0046() {
    ok("print(-12 - -8)", &["-4"]);
}

#[test]
fn numbers_0047() {
    ok("print(-12 * -8)", &["96"]);
}

#[test]
fn numbers_0048() {
    ok("print(-12 / -8)", &["1.5"]);
}

#[test]
fn numbers_0049() {
    ok("print(-12 % -8)", &["-4"]);
}

#[test]
fn numbers_0050() {
    ok("print(-12 == -8)", &["false"]);
}

#[test]
fn numbers_0051() {
    ok("print(-12 != -8)", &["true"]);
}

#[test]
fn numbers_0052() {
    ok("print(-12 < -8)", &["true"]);
}

#[test]
fn numbers_0053() {
    ok("print(-12 <= -8)", &["true"]);
}

#[test]
fn numbers_0054() {
    ok("print(-12 > -8)", &["false"]);
}

#[test]
fn numbers_0055() {
    ok("print(-12 >= -8)", &["false"]);
}

#[test]
fn numbers_0056() {
    ok("print(-12 + -7)", &["-19"]);
}

#[test]
fn numbers_0057() {
    ok("print(-12 - -7)", &["-5"]);
}

#[test]
fn numbers_0058() {
    ok("print(-12 * -7)", &["84"]);
}

#[test]
fn numbers_0059() {
    ok("print(-12 / -7)", &["1.7142857142857142"]);
}

#[test]
fn numbers_0060() {
    ok("print(-12 % -7)", &["-5"]);
}

#[test]
fn numbers_0061() {
    ok("print(-12 == -7)", &["false"]);
}

#[test]
fn numbers_0062() {
    ok("print(-12 != -7)", &["true"]);
}

#[test]
fn numbers_0063() {
    ok("print(-12 < -7)", &["true"]);
}

#[test]
fn numbers_0064() {
    ok("print(-12 <= -7)", &["true"]);
}

#[test]
fn numbers_0065() {
    ok("print(-12 > -7)", &["false"]);
}

#[test]
fn numbers_0066() {
    ok("print(-12 >= -7)", &["false"]);
}

#[test]
fn numbers_0067() {
    ok("print(-12 + -6)", &["-18"]);
}

#[test]
fn numbers_0068() {
    ok("print(-12 - -6)", &["-6"]);
}

#[test]
fn numbers_0069() {
    ok("print(-12 * -6)", &["72"]);
}

#[test]
fn numbers_0070() {
    ok("print(-12 / -6)", &["2.0"]);
}

#[test]
fn numbers_0071() {
    ok("print(-12 % -6)", &["0"]);
}

#[test]
fn numbers_0072() {
    ok("print(-12 == -6)", &["false"]);
}

#[test]
fn numbers_0073() {
    ok("print(-12 != -6)", &["true"]);
}

#[test]
fn numbers_0074() {
    ok("print(-12 < -6)", &["true"]);
}

#[test]
fn numbers_0075() {
    ok("print(-12 <= -6)", &["true"]);
}

#[test]
fn numbers_0076() {
    ok("print(-12 > -6)", &["false"]);
}

#[test]
fn numbers_0077() {
    ok("print(-12 >= -6)", &["false"]);
}

#[test]
fn numbers_0078() {
    ok("print(-12 + -5)", &["-17"]);
}

#[test]
fn numbers_0079() {
    ok("print(-12 - -5)", &["-7"]);
}

#[test]
fn numbers_0080() {
    ok("print(-12 * -5)", &["60"]);
}

#[test]
fn numbers_0081() {
    ok("print(-12 / -5)", &["2.4"]);
}

#[test]
fn numbers_0082() {
    ok("print(-12 % -5)", &["-2"]);
}

#[test]
fn numbers_0083() {
    ok("print(-12 == -5)", &["false"]);
}

#[test]
fn numbers_0084() {
    ok("print(-12 != -5)", &["true"]);
}

#[test]
fn numbers_0085() {
    ok("print(-12 < -5)", &["true"]);
}

#[test]
fn numbers_0086() {
    ok("print(-12 <= -5)", &["true"]);
}

#[test]
fn numbers_0087() {
    ok("print(-12 > -5)", &["false"]);
}

#[test]
fn numbers_0088() {
    ok("print(-12 >= -5)", &["false"]);
}

#[test]
fn numbers_0089() {
    ok("print(-12 + -4)", &["-16"]);
}

#[test]
fn numbers_0090() {
    ok("print(-12 - -4)", &["-8"]);
}

#[test]
fn numbers_0091() {
    ok("print(-12 * -4)", &["48"]);
}

#[test]
fn numbers_0092() {
    ok("print(-12 / -4)", &["3.0"]);
}

#[test]
fn numbers_0093() {
    ok("print(-12 % -4)", &["0"]);
}

#[test]
fn numbers_0094() {
    ok("print(-12 == -4)", &["false"]);
}

#[test]
fn numbers_0095() {
    ok("print(-12 != -4)", &["true"]);
}

#[test]
fn numbers_0096() {
    ok("print(-12 < -4)", &["true"]);
}

#[test]
fn numbers_0097() {
    ok("print(-12 <= -4)", &["true"]);
}

#[test]
fn numbers_0098() {
    ok("print(-12 > -4)", &["false"]);
}

#[test]
fn numbers_0099() {
    ok("print(-12 >= -4)", &["false"]);
}

#[test]
fn numbers_0100() {
    ok("print(-12 + -3)", &["-15"]);
}

#[test]
fn numbers_0101() {
    ok("print(-12 - -3)", &["-9"]);
}

#[test]
fn numbers_0102() {
    ok("print(-12 * -3)", &["36"]);
}

#[test]
fn numbers_0103() {
    ok("print(-12 / -3)", &["4.0"]);
}

#[test]
fn numbers_0104() {
    ok("print(-12 % -3)", &["0"]);
}

#[test]
fn numbers_0105() {
    ok("print(-12 == -3)", &["false"]);
}

#[test]
fn numbers_0106() {
    ok("print(-12 != -3)", &["true"]);
}

#[test]
fn numbers_0107() {
    ok("print(-12 < -3)", &["true"]);
}

#[test]
fn numbers_0108() {
    ok("print(-12 <= -3)", &["true"]);
}

#[test]
fn numbers_0109() {
    ok("print(-12 > -3)", &["false"]);
}

#[test]
fn numbers_0110() {
    ok("print(-12 >= -3)", &["false"]);
}

#[test]
fn numbers_0111() {
    ok("print(-12 + -2)", &["-14"]);
}

#[test]
fn numbers_0112() {
    ok("print(-12 - -2)", &["-10"]);
}

#[test]
fn numbers_0113() {
    ok("print(-12 * -2)", &["24"]);
}

#[test]
fn numbers_0114() {
    ok("print(-12 / -2)", &["6.0"]);
}

#[test]
fn numbers_0115() {
    ok("print(-12 % -2)", &["0"]);
}

#[test]
fn numbers_0116() {
    ok("print(-12 == -2)", &["false"]);
}

#[test]
fn numbers_0117() {
    ok("print(-12 != -2)", &["true"]);
}

#[test]
fn numbers_0118() {
    ok("print(-12 < -2)", &["true"]);
}

#[test]
fn numbers_0119() {
    ok("print(-12 <= -2)", &["true"]);
}

#[test]
fn numbers_0120() {
    ok("print(-12 > -2)", &["false"]);
}

#[test]
fn numbers_0121() {
    ok("print(-12 >= -2)", &["false"]);
}

#[test]
fn numbers_0122() {
    ok("print(-12 + -1)", &["-13"]);
}

#[test]
fn numbers_0123() {
    ok("print(-12 - -1)", &["-11"]);
}

#[test]
fn numbers_0124() {
    ok("print(-12 * -1)", &["12"]);
}

#[test]
fn numbers_0125() {
    ok("print(-12 / -1)", &["12.0"]);
}

#[test]
fn numbers_0126() {
    ok("print(-12 % -1)", &["0"]);
}

#[test]
fn numbers_0127() {
    ok("print(-12 == -1)", &["false"]);
}

#[test]
fn numbers_0128() {
    ok("print(-12 != -1)", &["true"]);
}

#[test]
fn numbers_0129() {
    ok("print(-12 < -1)", &["true"]);
}

#[test]
fn numbers_0130() {
    ok("print(-12 <= -1)", &["true"]);
}

#[test]
fn numbers_0131() {
    ok("print(-12 > -1)", &["false"]);
}

#[test]
fn numbers_0132() {
    ok("print(-12 >= -1)", &["false"]);
}

#[test]
fn numbers_0133() {
    ok("print(-12 + 1)", &["-11"]);
}

#[test]
fn numbers_0134() {
    ok("print(-12 - 1)", &["-13"]);
}

#[test]
fn numbers_0135() {
    ok("print(-12 * 1)", &["-12"]);
}

#[test]
fn numbers_0136() {
    ok("print(-12 / 1)", &["-12.0"]);
}

#[test]
fn numbers_0137() {
    ok("print(-12 % 1)", &["0"]);
}

#[test]
fn numbers_0138() {
    ok("print(-12 == 1)", &["false"]);
}

#[test]
fn numbers_0139() {
    ok("print(-12 != 1)", &["true"]);
}

#[test]
fn numbers_0140() {
    ok("print(-12 < 1)", &["true"]);
}

#[test]
fn numbers_0141() {
    ok("print(-12 <= 1)", &["true"]);
}

#[test]
fn numbers_0142() {
    ok("print(-12 > 1)", &["false"]);
}

#[test]
fn numbers_0143() {
    ok("print(-12 >= 1)", &["false"]);
}

#[test]
fn numbers_0144() {
    ok("print(-12 + 2)", &["-10"]);
}

#[test]
fn numbers_0145() {
    ok("print(-12 - 2)", &["-14"]);
}

#[test]
fn numbers_0146() {
    ok("print(-12 * 2)", &["-24"]);
}

#[test]
fn numbers_0147() {
    ok("print(-12 / 2)", &["-6.0"]);
}

#[test]
fn numbers_0148() {
    ok("print(-12 % 2)", &["0"]);
}

#[test]
fn numbers_0149() {
    ok("print(-12 == 2)", &["false"]);
}

#[test]
fn numbers_0150() {
    ok("print(-12 != 2)", &["true"]);
}

#[test]
fn numbers_0151() {
    ok("print(-12 < 2)", &["true"]);
}

#[test]
fn numbers_0152() {
    ok("print(-12 <= 2)", &["true"]);
}

#[test]
fn numbers_0153() {
    ok("print(-12 > 2)", &["false"]);
}

#[test]
fn numbers_0154() {
    ok("print(-12 >= 2)", &["false"]);
}

#[test]
fn numbers_0155() {
    ok("print(-12 + 3)", &["-9"]);
}

#[test]
fn numbers_0156() {
    ok("print(-12 - 3)", &["-15"]);
}

#[test]
fn numbers_0157() {
    ok("print(-12 * 3)", &["-36"]);
}

#[test]
fn numbers_0158() {
    ok("print(-12 / 3)", &["-4.0"]);
}

#[test]
fn numbers_0159() {
    ok("print(-12 % 3)", &["0"]);
}

#[test]
fn numbers_0160() {
    ok("print(-12 == 3)", &["false"]);
}

#[test]
fn numbers_0161() {
    ok("print(-12 != 3)", &["true"]);
}

#[test]
fn numbers_0162() {
    ok("print(-12 < 3)", &["true"]);
}

#[test]
fn numbers_0163() {
    ok("print(-12 <= 3)", &["true"]);
}

#[test]
fn numbers_0164() {
    ok("print(-12 > 3)", &["false"]);
}

#[test]
fn numbers_0165() {
    ok("print(-12 >= 3)", &["false"]);
}

#[test]
fn numbers_0166() {
    ok("print(-12 + 4)", &["-8"]);
}

#[test]
fn numbers_0167() {
    ok("print(-12 - 4)", &["-16"]);
}

#[test]
fn numbers_0168() {
    ok("print(-12 * 4)", &["-48"]);
}

#[test]
fn numbers_0169() {
    ok("print(-12 / 4)", &["-3.0"]);
}

#[test]
fn numbers_0170() {
    ok("print(-12 % 4)", &["0"]);
}

#[test]
fn numbers_0171() {
    ok("print(-12 == 4)", &["false"]);
}

#[test]
fn numbers_0172() {
    ok("print(-12 != 4)", &["true"]);
}

#[test]
fn numbers_0173() {
    ok("print(-12 < 4)", &["true"]);
}

#[test]
fn numbers_0174() {
    ok("print(-12 <= 4)", &["true"]);
}

#[test]
fn numbers_0175() {
    ok("print(-12 > 4)", &["false"]);
}

#[test]
fn numbers_0176() {
    ok("print(-12 >= 4)", &["false"]);
}

#[test]
fn numbers_0177() {
    ok("print(-12 + 5)", &["-7"]);
}

#[test]
fn numbers_0178() {
    ok("print(-12 - 5)", &["-17"]);
}

#[test]
fn numbers_0179() {
    ok("print(-12 * 5)", &["-60"]);
}

#[test]
fn numbers_0180() {
    ok("print(-12 / 5)", &["-2.4"]);
}

#[test]
fn numbers_0181() {
    ok("print(-12 % 5)", &["3"]);
}

#[test]
fn numbers_0182() {
    ok("print(-12 == 5)", &["false"]);
}

#[test]
fn numbers_0183() {
    ok("print(-12 != 5)", &["true"]);
}

#[test]
fn numbers_0184() {
    ok("print(-12 < 5)", &["true"]);
}

#[test]
fn numbers_0185() {
    ok("print(-12 <= 5)", &["true"]);
}

#[test]
fn numbers_0186() {
    ok("print(-12 > 5)", &["false"]);
}

#[test]
fn numbers_0187() {
    ok("print(-12 >= 5)", &["false"]);
}

#[test]
fn numbers_0188() {
    ok("print(-12 + 6)", &["-6"]);
}

#[test]
fn numbers_0189() {
    ok("print(-12 - 6)", &["-18"]);
}

#[test]
fn numbers_0190() {
    ok("print(-12 * 6)", &["-72"]);
}

#[test]
fn numbers_0191() {
    ok("print(-12 / 6)", &["-2.0"]);
}

#[test]
fn numbers_0192() {
    ok("print(-12 % 6)", &["0"]);
}

#[test]
fn numbers_0193() {
    ok("print(-12 == 6)", &["false"]);
}

#[test]
fn numbers_0194() {
    ok("print(-12 != 6)", &["true"]);
}

#[test]
fn numbers_0195() {
    ok("print(-12 < 6)", &["true"]);
}

#[test]
fn numbers_0196() {
    ok("print(-12 <= 6)", &["true"]);
}

#[test]
fn numbers_0197() {
    ok("print(-12 > 6)", &["false"]);
}

#[test]
fn numbers_0198() {
    ok("print(-12 >= 6)", &["false"]);
}

#[test]
fn numbers_0199() {
    ok("print(-12 + 7)", &["-5"]);
}

#[test]
fn numbers_0200() {
    ok("print(-12 - 7)", &["-19"]);
}

#[test]
fn numbers_0201() {
    ok("print(-12 * 7)", &["-84"]);
}

#[test]
fn numbers_0202() {
    ok("print(-12 / 7)", &["-1.7142857142857142"]);
}

#[test]
fn numbers_0203() {
    ok("print(-12 % 7)", &["2"]);
}

#[test]
fn numbers_0204() {
    ok("print(-12 == 7)", &["false"]);
}

#[test]
fn numbers_0205() {
    ok("print(-12 != 7)", &["true"]);
}

#[test]
fn numbers_0206() {
    ok("print(-12 < 7)", &["true"]);
}

#[test]
fn numbers_0207() {
    ok("print(-12 <= 7)", &["true"]);
}

#[test]
fn numbers_0208() {
    ok("print(-12 > 7)", &["false"]);
}

#[test]
fn numbers_0209() {
    ok("print(-12 >= 7)", &["false"]);
}

#[test]
fn numbers_0210() {
    ok("print(-12 + 8)", &["-4"]);
}

#[test]
fn numbers_0211() {
    ok("print(-12 - 8)", &["-20"]);
}

#[test]
fn numbers_0212() {
    ok("print(-12 * 8)", &["-96"]);
}

#[test]
fn numbers_0213() {
    ok("print(-12 / 8)", &["-1.5"]);
}

#[test]
fn numbers_0214() {
    ok("print(-12 % 8)", &["4"]);
}

#[test]
fn numbers_0215() {
    ok("print(-12 == 8)", &["false"]);
}

#[test]
fn numbers_0216() {
    ok("print(-12 != 8)", &["true"]);
}

#[test]
fn numbers_0217() {
    ok("print(-12 < 8)", &["true"]);
}

#[test]
fn numbers_0218() {
    ok("print(-12 <= 8)", &["true"]);
}

#[test]
fn numbers_0219() {
    ok("print(-12 > 8)", &["false"]);
}

#[test]
fn numbers_0220() {
    ok("print(-12 >= 8)", &["false"]);
}

#[test]
fn numbers_0221() {
    ok("print(-12 + 9)", &["-3"]);
}

#[test]
fn numbers_0222() {
    ok("print(-12 - 9)", &["-21"]);
}

#[test]
fn numbers_0223() {
    ok("print(-12 * 9)", &["-108"]);
}

#[test]
fn numbers_0224() {
    ok("print(-12 / 9)", &["-1.3333333333333333"]);
}

#[test]
fn numbers_0225() {
    ok("print(-12 % 9)", &["6"]);
}

#[test]
fn numbers_0226() {
    ok("print(-12 == 9)", &["false"]);
}

#[test]
fn numbers_0227() {
    ok("print(-12 != 9)", &["true"]);
}

#[test]
fn numbers_0228() {
    ok("print(-12 < 9)", &["true"]);
}

#[test]
fn numbers_0229() {
    ok("print(-12 <= 9)", &["true"]);
}

#[test]
fn numbers_0230() {
    ok("print(-12 > 9)", &["false"]);
}

#[test]
fn numbers_0231() {
    ok("print(-12 >= 9)", &["false"]);
}

#[test]
fn numbers_0232() {
    ok("print(-12 + 10)", &["-2"]);
}

#[test]
fn numbers_0233() {
    ok("print(-12 - 10)", &["-22"]);
}

#[test]
fn numbers_0234() {
    ok("print(-12 * 10)", &["-120"]);
}

#[test]
fn numbers_0235() {
    ok("print(-12 / 10)", &["-1.2"]);
}

#[test]
fn numbers_0236() {
    ok("print(-12 % 10)", &["8"]);
}

#[test]
fn numbers_0237() {
    ok("print(-12 == 10)", &["false"]);
}

#[test]
fn numbers_0238() {
    ok("print(-12 != 10)", &["true"]);
}

#[test]
fn numbers_0239() {
    ok("print(-12 < 10)", &["true"]);
}

#[test]
fn numbers_0240() {
    ok("print(-12 <= 10)", &["true"]);
}

#[test]
fn numbers_0241() {
    ok("print(-12 > 10)", &["false"]);
}

#[test]
fn numbers_0242() {
    ok("print(-12 >= 10)", &["false"]);
}

#[test]
fn numbers_0243() {
    ok("print(-12 + 11)", &["-1"]);
}

#[test]
fn numbers_0244() {
    ok("print(-12 - 11)", &["-23"]);
}

#[test]
fn numbers_0245() {
    ok("print(-12 * 11)", &["-132"]);
}

#[test]
fn numbers_0246() {
    ok("print(-12 / 11)", &["-1.0909090909090908"]);
}

#[test]
fn numbers_0247() {
    ok("print(-12 % 11)", &["10"]);
}

#[test]
fn numbers_0248() {
    ok("print(-12 == 11)", &["false"]);
}

#[test]
fn numbers_0249() {
    ok("print(-12 != 11)", &["true"]);
}

#[test]
fn numbers_0250() {
    ok("print(-12 < 11)", &["true"]);
}

#[test]
fn numbers_0251() {
    ok("print(-12 <= 11)", &["true"]);
}

#[test]
fn numbers_0252() {
    ok("print(-12 > 11)", &["false"]);
}

#[test]
fn numbers_0253() {
    ok("print(-12 >= 11)", &["false"]);
}

#[test]
fn numbers_0254() {
    ok("print(-12 + 12)", &["0"]);
}

#[test]
fn numbers_0255() {
    ok("print(-12 - 12)", &["-24"]);
}

#[test]
fn numbers_0256() {
    ok("print(-12 * 12)", &["-144"]);
}

#[test]
fn numbers_0257() {
    ok("print(-12 / 12)", &["-1.0"]);
}

#[test]
fn numbers_0258() {
    ok("print(-12 % 12)", &["0"]);
}

#[test]
fn numbers_0259() {
    ok("print(-12 == 12)", &["false"]);
}

#[test]
fn numbers_0260() {
    ok("print(-12 != 12)", &["true"]);
}

#[test]
fn numbers_0261() {
    ok("print(-12 < 12)", &["true"]);
}

#[test]
fn numbers_0262() {
    ok("print(-12 <= 12)", &["true"]);
}

#[test]
fn numbers_0263() {
    ok("print(-12 > 12)", &["false"]);
}

#[test]
fn numbers_0264() {
    ok("print(-12 >= 12)", &["false"]);
}

#[test]
fn numbers_0265() {
    ok("print(-11 + -12)", &["-23"]);
}

#[test]
fn numbers_0266() {
    ok("print(-11 - -12)", &["1"]);
}

#[test]
fn numbers_0267() {
    ok("print(-11 * -12)", &["132"]);
}

#[test]
fn numbers_0268() {
    ok("print(-11 / -12)", &["0.9166666666666666"]);
}

#[test]
fn numbers_0269() {
    ok("print(-11 % -12)", &["-11"]);
}

#[test]
fn numbers_0270() {
    ok("print(-11 == -12)", &["false"]);
}

#[test]
fn numbers_0271() {
    ok("print(-11 != -12)", &["true"]);
}

#[test]
fn numbers_0272() {
    ok("print(-11 < -12)", &["false"]);
}

#[test]
fn numbers_0273() {
    ok("print(-11 <= -12)", &["false"]);
}

#[test]
fn numbers_0274() {
    ok("print(-11 > -12)", &["true"]);
}

#[test]
fn numbers_0275() {
    ok("print(-11 >= -12)", &["true"]);
}

#[test]
fn numbers_0276() {
    ok("print(-11 + -11)", &["-22"]);
}

#[test]
fn numbers_0277() {
    ok("print(-11 - -11)", &["0"]);
}

#[test]
fn numbers_0278() {
    ok("print(-11 * -11)", &["121"]);
}

#[test]
fn numbers_0279() {
    ok("print(-11 / -11)", &["1.0"]);
}

#[test]
fn numbers_0280() {
    ok("print(-11 % -11)", &["0"]);
}

#[test]
fn numbers_0281() {
    ok("print(-11 == -11)", &["true"]);
}

#[test]
fn numbers_0282() {
    ok("print(-11 != -11)", &["false"]);
}

#[test]
fn numbers_0283() {
    ok("print(-11 < -11)", &["false"]);
}

#[test]
fn numbers_0284() {
    ok("print(-11 <= -11)", &["true"]);
}

#[test]
fn numbers_0285() {
    ok("print(-11 > -11)", &["false"]);
}

#[test]
fn numbers_0286() {
    ok("print(-11 >= -11)", &["true"]);
}

#[test]
fn numbers_0287() {
    ok("print(-11 + -10)", &["-21"]);
}

#[test]
fn numbers_0288() {
    ok("print(-11 - -10)", &["-1"]);
}

#[test]
fn numbers_0289() {
    ok("print(-11 * -10)", &["110"]);
}

#[test]
fn numbers_0290() {
    ok("print(-11 / -10)", &["1.1"]);
}

#[test]
fn numbers_0291() {
    ok("print(-11 % -10)", &["-1"]);
}

#[test]
fn numbers_0292() {
    ok("print(-11 == -10)", &["false"]);
}

#[test]
fn numbers_0293() {
    ok("print(-11 != -10)", &["true"]);
}

#[test]
fn numbers_0294() {
    ok("print(-11 < -10)", &["true"]);
}

#[test]
fn numbers_0295() {
    ok("print(-11 <= -10)", &["true"]);
}

#[test]
fn numbers_0296() {
    ok("print(-11 > -10)", &["false"]);
}

#[test]
fn numbers_0297() {
    ok("print(-11 >= -10)", &["false"]);
}

#[test]
fn numbers_0298() {
    ok("print(-11 + -9)", &["-20"]);
}

#[test]
fn numbers_0299() {
    ok("print(-11 - -9)", &["-2"]);
}

#[test]
fn numbers_0300() {
    ok("print(-11 * -9)", &["99"]);
}

#[test]
fn numbers_0301() {
    ok("print(-11 / -9)", &["1.2222222222222223"]);
}

#[test]
fn numbers_0302() {
    ok("print(-11 % -9)", &["-2"]);
}

#[test]
fn numbers_0303() {
    ok("print(-11 == -9)", &["false"]);
}

#[test]
fn numbers_0304() {
    ok("print(-11 != -9)", &["true"]);
}

#[test]
fn numbers_0305() {
    ok("print(-11 < -9)", &["true"]);
}

#[test]
fn numbers_0306() {
    ok("print(-11 <= -9)", &["true"]);
}

#[test]
fn numbers_0307() {
    ok("print(-11 > -9)", &["false"]);
}

#[test]
fn numbers_0308() {
    ok("print(-11 >= -9)", &["false"]);
}

#[test]
fn numbers_0309() {
    ok("print(-11 + -8)", &["-19"]);
}

#[test]
fn numbers_0310() {
    ok("print(-11 - -8)", &["-3"]);
}

#[test]
fn numbers_0311() {
    ok("print(-11 * -8)", &["88"]);
}

#[test]
fn numbers_0312() {
    ok("print(-11 / -8)", &["1.375"]);
}

#[test]
fn numbers_0313() {
    ok("print(-11 % -8)", &["-3"]);
}

#[test]
fn numbers_0314() {
    ok("print(-11 == -8)", &["false"]);
}

#[test]
fn numbers_0315() {
    ok("print(-11 != -8)", &["true"]);
}

#[test]
fn numbers_0316() {
    ok("print(-11 < -8)", &["true"]);
}

#[test]
fn numbers_0317() {
    ok("print(-11 <= -8)", &["true"]);
}

#[test]
fn numbers_0318() {
    ok("print(-11 > -8)", &["false"]);
}

#[test]
fn numbers_0319() {
    ok("print(-11 >= -8)", &["false"]);
}

#[test]
fn numbers_0320() {
    ok("print(-11 + -7)", &["-18"]);
}

#[test]
fn numbers_0321() {
    ok("print(-11 - -7)", &["-4"]);
}

#[test]
fn numbers_0322() {
    ok("print(-11 * -7)", &["77"]);
}

#[test]
fn numbers_0323() {
    ok("print(-11 / -7)", &["1.5714285714285714"]);
}

#[test]
fn numbers_0324() {
    ok("print(-11 % -7)", &["-4"]);
}

#[test]
fn numbers_0325() {
    ok("print(-11 == -7)", &["false"]);
}

#[test]
fn numbers_0326() {
    ok("print(-11 != -7)", &["true"]);
}

#[test]
fn numbers_0327() {
    ok("print(-11 < -7)", &["true"]);
}

#[test]
fn numbers_0328() {
    ok("print(-11 <= -7)", &["true"]);
}

#[test]
fn numbers_0329() {
    ok("print(-11 > -7)", &["false"]);
}

#[test]
fn numbers_0330() {
    ok("print(-11 >= -7)", &["false"]);
}

#[test]
fn numbers_0331() {
    ok("print(-11 + -6)", &["-17"]);
}

#[test]
fn numbers_0332() {
    ok("print(-11 - -6)", &["-5"]);
}

#[test]
fn numbers_0333() {
    ok("print(-11 * -6)", &["66"]);
}

#[test]
fn numbers_0334() {
    ok("print(-11 / -6)", &["1.8333333333333333"]);
}

#[test]
fn numbers_0335() {
    ok("print(-11 % -6)", &["-5"]);
}

#[test]
fn numbers_0336() {
    ok("print(-11 == -6)", &["false"]);
}

#[test]
fn numbers_0337() {
    ok("print(-11 != -6)", &["true"]);
}

#[test]
fn numbers_0338() {
    ok("print(-11 < -6)", &["true"]);
}

#[test]
fn numbers_0339() {
    ok("print(-11 <= -6)", &["true"]);
}

#[test]
fn numbers_0340() {
    ok("print(-11 > -6)", &["false"]);
}

#[test]
fn numbers_0341() {
    ok("print(-11 >= -6)", &["false"]);
}

#[test]
fn numbers_0342() {
    ok("print(-11 + -5)", &["-16"]);
}

#[test]
fn numbers_0343() {
    ok("print(-11 - -5)", &["-6"]);
}

#[test]
fn numbers_0344() {
    ok("print(-11 * -5)", &["55"]);
}

#[test]
fn numbers_0345() {
    ok("print(-11 / -5)", &["2.2"]);
}

#[test]
fn numbers_0346() {
    ok("print(-11 % -5)", &["-1"]);
}

#[test]
fn numbers_0347() {
    ok("print(-11 == -5)", &["false"]);
}

#[test]
fn numbers_0348() {
    ok("print(-11 != -5)", &["true"]);
}

#[test]
fn numbers_0349() {
    ok("print(-11 < -5)", &["true"]);
}

#[test]
fn numbers_0350() {
    ok("print(-11 <= -5)", &["true"]);
}

#[test]
fn numbers_0351() {
    ok("print(-11 > -5)", &["false"]);
}

#[test]
fn numbers_0352() {
    ok("print(-11 >= -5)", &["false"]);
}

#[test]
fn numbers_0353() {
    ok("print(-11 + -4)", &["-15"]);
}

#[test]
fn numbers_0354() {
    ok("print(-11 - -4)", &["-7"]);
}

#[test]
fn numbers_0355() {
    ok("print(-11 * -4)", &["44"]);
}

#[test]
fn numbers_0356() {
    ok("print(-11 / -4)", &["2.75"]);
}

#[test]
fn numbers_0357() {
    ok("print(-11 % -4)", &["-3"]);
}

#[test]
fn numbers_0358() {
    ok("print(-11 == -4)", &["false"]);
}

#[test]
fn numbers_0359() {
    ok("print(-11 != -4)", &["true"]);
}

#[test]
fn numbers_0360() {
    ok("print(-11 < -4)", &["true"]);
}

#[test]
fn numbers_0361() {
    ok("print(-11 <= -4)", &["true"]);
}

#[test]
fn numbers_0362() {
    ok("print(-11 > -4)", &["false"]);
}

#[test]
fn numbers_0363() {
    ok("print(-11 >= -4)", &["false"]);
}

#[test]
fn numbers_0364() {
    ok("print(-11 + -3)", &["-14"]);
}

#[test]
fn numbers_0365() {
    ok("print(-11 - -3)", &["-8"]);
}

#[test]
fn numbers_0366() {
    ok("print(-11 * -3)", &["33"]);
}

#[test]
fn numbers_0367() {
    ok("print(-11 / -3)", &["3.6666666666666665"]);
}

#[test]
fn numbers_0368() {
    ok("print(-11 % -3)", &["-2"]);
}

#[test]
fn numbers_0369() {
    ok("print(-11 == -3)", &["false"]);
}

#[test]
fn numbers_0370() {
    ok("print(-11 != -3)", &["true"]);
}

#[test]
fn numbers_0371() {
    ok("print(-11 < -3)", &["true"]);
}

#[test]
fn numbers_0372() {
    ok("print(-11 <= -3)", &["true"]);
}

#[test]
fn numbers_0373() {
    ok("print(-11 > -3)", &["false"]);
}

#[test]
fn numbers_0374() {
    ok("print(-11 >= -3)", &["false"]);
}

#[test]
fn numbers_0375() {
    ok("print(-11 + -2)", &["-13"]);
}

#[test]
fn numbers_0376() {
    ok("print(-11 - -2)", &["-9"]);
}

#[test]
fn numbers_0377() {
    ok("print(-11 * -2)", &["22"]);
}

#[test]
fn numbers_0378() {
    ok("print(-11 / -2)", &["5.5"]);
}

#[test]
fn numbers_0379() {
    ok("print(-11 % -2)", &["-1"]);
}

#[test]
fn numbers_0380() {
    ok("print(-11 == -2)", &["false"]);
}

#[test]
fn numbers_0381() {
    ok("print(-11 != -2)", &["true"]);
}

#[test]
fn numbers_0382() {
    ok("print(-11 < -2)", &["true"]);
}

#[test]
fn numbers_0383() {
    ok("print(-11 <= -2)", &["true"]);
}

#[test]
fn numbers_0384() {
    ok("print(-11 > -2)", &["false"]);
}

#[test]
fn numbers_0385() {
    ok("print(-11 >= -2)", &["false"]);
}

#[test]
fn numbers_0386() {
    ok("print(-11 + -1)", &["-12"]);
}

#[test]
fn numbers_0387() {
    ok("print(-11 - -1)", &["-10"]);
}

#[test]
fn numbers_0388() {
    ok("print(-11 * -1)", &["11"]);
}

#[test]
fn numbers_0389() {
    ok("print(-11 / -1)", &["11.0"]);
}

#[test]
fn numbers_0390() {
    ok("print(-11 % -1)", &["0"]);
}

#[test]
fn numbers_0391() {
    ok("print(-11 == -1)", &["false"]);
}

#[test]
fn numbers_0392() {
    ok("print(-11 != -1)", &["true"]);
}

#[test]
fn numbers_0393() {
    ok("print(-11 < -1)", &["true"]);
}

#[test]
fn numbers_0394() {
    ok("print(-11 <= -1)", &["true"]);
}

#[test]
fn numbers_0395() {
    ok("print(-11 > -1)", &["false"]);
}

#[test]
fn numbers_0396() {
    ok("print(-11 >= -1)", &["false"]);
}

#[test]
fn numbers_0397() {
    ok("print(-11 + 1)", &["-10"]);
}

#[test]
fn numbers_0398() {
    ok("print(-11 - 1)", &["-12"]);
}

#[test]
fn numbers_0399() {
    ok("print(-11 * 1)", &["-11"]);
}

#[test]
fn numbers_0400() {
    ok("print(-11 / 1)", &["-11.0"]);
}

#[test]
fn numbers_0401() {
    ok("print(-11 % 1)", &["0"]);
}

#[test]
fn numbers_0402() {
    ok("print(-11 == 1)", &["false"]);
}

#[test]
fn numbers_0403() {
    ok("print(-11 != 1)", &["true"]);
}

#[test]
fn numbers_0404() {
    ok("print(-11 < 1)", &["true"]);
}

#[test]
fn numbers_0405() {
    ok("print(-11 <= 1)", &["true"]);
}

#[test]
fn numbers_0406() {
    ok("print(-11 > 1)", &["false"]);
}

#[test]
fn numbers_0407() {
    ok("print(-11 >= 1)", &["false"]);
}

#[test]
fn numbers_0408() {
    ok("print(-11 + 2)", &["-9"]);
}

#[test]
fn numbers_0409() {
    ok("print(-11 - 2)", &["-13"]);
}

#[test]
fn numbers_0410() {
    ok("print(-11 * 2)", &["-22"]);
}

#[test]
fn numbers_0411() {
    ok("print(-11 / 2)", &["-5.5"]);
}

#[test]
fn numbers_0412() {
    ok("print(-11 % 2)", &["1"]);
}

#[test]
fn numbers_0413() {
    ok("print(-11 == 2)", &["false"]);
}

#[test]
fn numbers_0414() {
    ok("print(-11 != 2)", &["true"]);
}

#[test]
fn numbers_0415() {
    ok("print(-11 < 2)", &["true"]);
}

#[test]
fn numbers_0416() {
    ok("print(-11 <= 2)", &["true"]);
}

#[test]
fn numbers_0417() {
    ok("print(-11 > 2)", &["false"]);
}

#[test]
fn numbers_0418() {
    ok("print(-11 >= 2)", &["false"]);
}

#[test]
fn numbers_0419() {
    ok("print(-11 + 3)", &["-8"]);
}

#[test]
fn numbers_0420() {
    ok("print(-11 - 3)", &["-14"]);
}

#[test]
fn numbers_0421() {
    ok("print(-11 * 3)", &["-33"]);
}

#[test]
fn numbers_0422() {
    ok("print(-11 / 3)", &["-3.6666666666666665"]);
}

#[test]
fn numbers_0423() {
    ok("print(-11 % 3)", &["1"]);
}

#[test]
fn numbers_0424() {
    ok("print(-11 == 3)", &["false"]);
}

#[test]
fn numbers_0425() {
    ok("print(-11 != 3)", &["true"]);
}

#[test]
fn numbers_0426() {
    ok("print(-11 < 3)", &["true"]);
}

#[test]
fn numbers_0427() {
    ok("print(-11 <= 3)", &["true"]);
}

#[test]
fn numbers_0428() {
    ok("print(-11 > 3)", &["false"]);
}

#[test]
fn numbers_0429() {
    ok("print(-11 >= 3)", &["false"]);
}

#[test]
fn numbers_0430() {
    ok("print(-11 + 4)", &["-7"]);
}

#[test]
fn numbers_0431() {
    ok("print(-11 - 4)", &["-15"]);
}

#[test]
fn numbers_0432() {
    ok("print(-11 * 4)", &["-44"]);
}

#[test]
fn numbers_0433() {
    ok("print(-11 / 4)", &["-2.75"]);
}

#[test]
fn numbers_0434() {
    ok("print(-11 % 4)", &["1"]);
}

#[test]
fn numbers_0435() {
    ok("print(-11 == 4)", &["false"]);
}

#[test]
fn numbers_0436() {
    ok("print(-11 != 4)", &["true"]);
}

#[test]
fn numbers_0437() {
    ok("print(-11 < 4)", &["true"]);
}

#[test]
fn numbers_0438() {
    ok("print(-11 <= 4)", &["true"]);
}

#[test]
fn numbers_0439() {
    ok("print(-11 > 4)", &["false"]);
}

#[test]
fn numbers_0440() {
    ok("print(-11 >= 4)", &["false"]);
}

#[test]
fn numbers_0441() {
    ok("print(-11 + 5)", &["-6"]);
}

#[test]
fn numbers_0442() {
    ok("print(-11 - 5)", &["-16"]);
}

#[test]
fn numbers_0443() {
    ok("print(-11 * 5)", &["-55"]);
}

#[test]
fn numbers_0444() {
    ok("print(-11 / 5)", &["-2.2"]);
}

#[test]
fn numbers_0445() {
    ok("print(-11 % 5)", &["4"]);
}

#[test]
fn numbers_0446() {
    ok("print(-11 == 5)", &["false"]);
}

#[test]
fn numbers_0447() {
    ok("print(-11 != 5)", &["true"]);
}

#[test]
fn numbers_0448() {
    ok("print(-11 < 5)", &["true"]);
}

#[test]
fn numbers_0449() {
    ok("print(-11 <= 5)", &["true"]);
}

#[test]
fn numbers_0450() {
    ok("print(-11 > 5)", &["false"]);
}

#[test]
fn numbers_0451() {
    ok("print(-11 >= 5)", &["false"]);
}

#[test]
fn numbers_0452() {
    ok("print(-11 + 6)", &["-5"]);
}

#[test]
fn numbers_0453() {
    ok("print(-11 - 6)", &["-17"]);
}

#[test]
fn numbers_0454() {
    ok("print(-11 * 6)", &["-66"]);
}

#[test]
fn numbers_0455() {
    ok("print(-11 / 6)", &["-1.8333333333333333"]);
}

#[test]
fn numbers_0456() {
    ok("print(-11 % 6)", &["1"]);
}

#[test]
fn numbers_0457() {
    ok("print(-11 == 6)", &["false"]);
}

#[test]
fn numbers_0458() {
    ok("print(-11 != 6)", &["true"]);
}

#[test]
fn numbers_0459() {
    ok("print(-11 < 6)", &["true"]);
}

#[test]
fn numbers_0460() {
    ok("print(-11 <= 6)", &["true"]);
}

#[test]
fn numbers_0461() {
    ok("print(-11 > 6)", &["false"]);
}

#[test]
fn numbers_0462() {
    ok("print(-11 >= 6)", &["false"]);
}

#[test]
fn numbers_0463() {
    ok("print(-11 + 7)", &["-4"]);
}

#[test]
fn numbers_0464() {
    ok("print(-11 - 7)", &["-18"]);
}

#[test]
fn numbers_0465() {
    ok("print(-11 * 7)", &["-77"]);
}

#[test]
fn numbers_0466() {
    ok("print(-11 / 7)", &["-1.5714285714285714"]);
}

#[test]
fn numbers_0467() {
    ok("print(-11 % 7)", &["3"]);
}

#[test]
fn numbers_0468() {
    ok("print(-11 == 7)", &["false"]);
}

#[test]
fn numbers_0469() {
    ok("print(-11 != 7)", &["true"]);
}

#[test]
fn numbers_0470() {
    ok("print(-11 < 7)", &["true"]);
}

#[test]
fn numbers_0471() {
    ok("print(-11 <= 7)", &["true"]);
}

#[test]
fn numbers_0472() {
    ok("print(-11 > 7)", &["false"]);
}

#[test]
fn numbers_0473() {
    ok("print(-11 >= 7)", &["false"]);
}

#[test]
fn numbers_0474() {
    ok("print(-11 + 8)", &["-3"]);
}

#[test]
fn numbers_0475() {
    ok("print(-11 - 8)", &["-19"]);
}

#[test]
fn numbers_0476() {
    ok("print(-11 * 8)", &["-88"]);
}

#[test]
fn numbers_0477() {
    ok("print(-11 / 8)", &["-1.375"]);
}

#[test]
fn numbers_0478() {
    ok("print(-11 % 8)", &["5"]);
}

#[test]
fn numbers_0479() {
    ok("print(-11 == 8)", &["false"]);
}

#[test]
fn numbers_0480() {
    ok("print(-11 != 8)", &["true"]);
}

#[test]
fn numbers_0481() {
    ok("print(-11 < 8)", &["true"]);
}

#[test]
fn numbers_0482() {
    ok("print(-11 <= 8)", &["true"]);
}

#[test]
fn numbers_0483() {
    ok("print(-11 > 8)", &["false"]);
}

#[test]
fn numbers_0484() {
    ok("print(-11 >= 8)", &["false"]);
}

#[test]
fn numbers_0485() {
    ok("print(-11 + 9)", &["-2"]);
}

#[test]
fn numbers_0486() {
    ok("print(-11 - 9)", &["-20"]);
}

#[test]
fn numbers_0487() {
    ok("print(-11 * 9)", &["-99"]);
}

#[test]
fn numbers_0488() {
    ok("print(-11 / 9)", &["-1.2222222222222223"]);
}

#[test]
fn numbers_0489() {
    ok("print(-11 % 9)", &["7"]);
}

#[test]
fn numbers_0490() {
    ok("print(-11 == 9)", &["false"]);
}

#[test]
fn numbers_0491() {
    ok("print(-11 != 9)", &["true"]);
}

#[test]
fn numbers_0492() {
    ok("print(-11 < 9)", &["true"]);
}

#[test]
fn numbers_0493() {
    ok("print(-11 <= 9)", &["true"]);
}

#[test]
fn numbers_0494() {
    ok("print(-11 > 9)", &["false"]);
}

#[test]
fn numbers_0495() {
    ok("print(-11 >= 9)", &["false"]);
}

#[test]
fn numbers_0496() {
    ok("print(-11 + 10)", &["-1"]);
}

#[test]
fn numbers_0497() {
    ok("print(-11 - 10)", &["-21"]);
}

#[test]
fn numbers_0498() {
    ok("print(-11 * 10)", &["-110"]);
}

#[test]
fn numbers_0499() {
    ok("print(-11 / 10)", &["-1.1"]);
}

#[test]
fn numbers_0500() {
    ok("print(-11 % 10)", &["9"]);
}
