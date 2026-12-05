//! `x --watch` runs once and re-runs after a watched file changes.

use std::io::Read as _;
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn watch_reruns_after_the_entry_changes() {
    let directory = std::env::temp_dir().join(format!("x-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create temp dir");
    let source = directory.join("main.x");
    std::fs::write(&source, "print(\"one\");\n").expect("write source");

    let mut child = Command::new(env!("CARGO_BIN_EXE_xrs"))
        .args(["--watch", "main.x"])
        .current_dir(&directory)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn watch");
    std::thread::sleep(Duration::from_millis(700));
    std::fs::write(&source, "print(\"two\");\n").expect("rewrite source");
    std::thread::sleep(Duration::from_millis(1200));
    let _ = child.kill();
    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut stdout);
    }
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&directory);

    assert!(stdout.contains("one"), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stdout.contains("two"), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains("watching"), "stderr: {stderr}");
    assert!(stderr.contains("change detected"), "stderr: {stderr}");
}
