//! `x repl` keeps state between entries and echoes trailing expressions.

use std::io::Write as _;
use std::process::{Command, Stdio};

fn repl(input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn xrs repl");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write repl input");
    let output = child.wait_with_output().expect("wait for repl");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn repl_retains_globals_functions_and_echoes_expressions() {
    let stdout = repl(
        "let counter = 41\n\
         counter + 1\n\
         function add(a, b) {\n\
           return a + b\n\
         }\n\
         add(2, 3)\n\
         counter = 7\n\
         counter\n\
         .exit\n",
    );
    assert!(stdout.contains("42"), "stdout: {stdout}");
    assert!(stdout.contains('5'), "stdout: {stdout}");
    assert!(
        stdout.lines().any(|line| line.trim_end().ends_with('7')),
        "stdout: {stdout}"
    );
}

#[test]
fn repl_dot_commands_and_suggestions_work() {
    let stdout = repl(".suggest pri\n.help\n.exit\n");
    assert!(stdout.contains("print"), "stdout: {stdout}");
    assert!(stdout.contains("println"), "stdout: {stdout}");
    assert!(stdout.contains("REPL commands:"), "stdout: {stdout}");
}
