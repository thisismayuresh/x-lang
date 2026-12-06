//! `x init` project scaffolding: self-contained layout, named config
//! discovery, interactive defaults (`--yes`), and overwrite safety.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("xrs-init-{tag}-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn xrs() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xrs"))
}

fn init(args: &[&str]) -> Output {
    xrs().arg("init").args(args).output().expect("spawn x init")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn init_scaffolds_a_runnable_self_contained_project() {
    let temp = TempDir::new("scaffold");
    let project = temp.path().join("myapp");
    let output = init(&[
        "myapp",
        "--yes",
        "--directory",
        project.to_str().expect("utf-8 path"),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    for name in [
        "x.myapp.toml",
        "main.x",
        "x",
        "README.md",
        ".gitignore",
        "xrs",
    ] {
        assert!(project.join(name).is_file(), "missing {name}");
    }

    let config = std::fs::read_to_string(project.join("x.myapp.toml")).expect("config");
    assert!(config.contains("[features]"), "{config}");
    assert!(config.contains("strict_typing = false"), "{config}");
    assert!(config.contains("type_checker = true"), "{config}");
    assert!(config.contains("System.utils.Math"), "{config}");

    let run = Command::new(project.join("xrs"))
        .args(["run", "main.x"])
        .current_dir(&project)
        .output()
        .expect("run bundled runtime");
    assert!(run.status.success(), "stderr: {}", stderr(&run));
    assert_eq!(stdout(&run).trim(), "Hello from myapp!");

    #[cfg(unix)]
    {
        let launcher = Command::new(project.join("x"))
            .args(["run", "main.x"])
            .current_dir(&project)
            .output()
            .expect("run ./x launcher");
        assert!(launcher.status.success(), "stderr: {}", stderr(&launcher));
        assert_eq!(stdout(&launcher).trim(), "Hello from myapp!");
    }
}

#[test]
fn init_named_config_is_discovered_by_a_plain_runtime() {
    let temp = TempDir::new("discovery");
    let project = temp.path().join("named");
    let output = init(&[
        "named",
        "--yes",
        "--no-binary",
        "--directory",
        project.to_str().expect("utf-8 path"),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    // `Math` is only available through the generated `[imports].default`
    // list, so this proves `x.<name>.toml` is discovered without `x.toml`.
    std::fs::write(
        project.join("main.x"),
        "function main() {\n    print(Math.max(1, 2));\n}\n",
    )
    .expect("write program");
    let run = xrs()
        .args(["run", "main.x"])
        .current_dir(&project)
        .output()
        .expect("spawn xrs");
    assert!(run.status.success(), "stderr: {}", stderr(&run));
    assert_eq!(stdout(&run).trim(), "2");
}

#[test]
fn init_refuses_a_non_empty_target_without_force() {
    let temp = TempDir::new("refuse");
    let project = temp.path().join("occupied");
    std::fs::create_dir_all(&project).expect("create target");
    std::fs::write(project.join("keep.txt"), "keep me").expect("write existing file");

    let refused = init(&[
        "occupied",
        "--yes",
        "--directory",
        project.to_str().expect("utf-8 path"),
    ]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        stderr(&refused).contains("not empty"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(
        std::fs::read_to_string(project.join("keep.txt")).expect("existing file kept"),
        "keep me"
    );

    let forced = init(&[
        "occupied",
        "--yes",
        "--force",
        "--directory",
        project.to_str().expect("utf-8 path"),
    ]);
    assert!(forced.status.success(), "stderr: {}", stderr(&forced));
    assert!(project.join("x.occupied.toml").is_file());
    assert_eq!(
        std::fs::read_to_string(project.join("keep.txt")).expect("existing file kept"),
        "keep me"
    );
}

#[test]
fn init_flags_control_config_entry_and_binary() {
    let temp = TempDir::new("flags");
    let project = temp.path().join("strictapp");
    let output = init(&[
        "strictapp",
        "--yes",
        "--strict",
        "--no-binary",
        "--entry",
        "app",
        "--directory",
        project.to_str().expect("utf-8 path"),
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let config = std::fs::read_to_string(project.join("x.strictapp.toml")).expect("config");
    assert!(config.contains("strict_typing = true"), "{config}");
    let entry = std::fs::read_to_string(project.join("app.x")).expect("entry");
    assert!(entry.contains("let string greeting"), "{entry}");
    assert!(!project.join("xrs").exists(), "binary should be skipped");

    let readme = std::fs::read_to_string(project.join("README.md")).expect("readme");
    assert!(
        readme.contains("./x run app.x"),
        "readme should name the chosen entry: {readme}"
    );

    let run = xrs()
        .args(["run", "app.x"])
        .current_dir(&project)
        .output()
        .expect("run strict project");
    assert!(run.status.success(), "stderr: {}", stderr(&run));
    assert_eq!(stdout(&run).trim(), "Hello from strictapp!");
}

#[test]
fn init_help_and_unknown_flags_use_usage_exit_codes() {
    let help = init(&["--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("usage: x init"));

    let unknown = init(&["--bogus"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(
        stderr(&unknown).contains("unrecognized arguments: --bogus"),
        "{}",
        stderr(&unknown)
    );
}
