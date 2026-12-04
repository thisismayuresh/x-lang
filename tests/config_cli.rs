//! `x.toml` configuration, `[scripts]`, and entry-point CLI behaviour —
//! port of the config-related tests of `xpy/tests/test_cli.py`, verified
//! against the Python reference (`/home/admin/Downloads/Personal/X/xlang/cli.py`).
//! Every assertion below was probed pairwise (Python `python3 -m xlang`
//! vs `target/release/xrs`) before being pinned here.
//!
//! Not covered (unported, see PORT_GAPS.md): `--feature`/`--profile`
//! overrides, `.env` loading, `[run].environment` visibility to
//! `System.process.Environment`, feature-gate enforcement.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A scratch project directory. Each test gets a unique directory under
/// the system temp dir; `Drop` removes it. Tests that rely on config
/// discovery write their own `x.toml` — an ancestor `x.toml` outside the
/// scratch dir would otherwise leak in (the same exposure the Python
/// suite accepts).
struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(label: &str) -> Self {
        static COUNTER: std::sync::atomic::AtomicUsize =
            std::sync::atomic::AtomicUsize::new(0);
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "xrs-config-cli-{label}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self { dir }
    }

    /// Write `content` at `relative` (creating parent directories).
    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write file");
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_in(&self.dir.clone(), args)
    }

    fn run_in(&self, cwd: &Path, args: &[&str]) -> Output {
        std::fs::create_dir_all(cwd).expect("cwd dir");
        Command::new(env!("CARGO_BIN_EXE_xrs"))
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("spawn xrs")
    }
}

impl Drop for Proj {
    fn drop(&mut self) {
        // Restore permissions a test may have stripped so cleanup works.
        #[cfg(unix)]
        restore_permissions(&self.dir);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
fn restore_permissions(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
            } else {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
            }
        }
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn code(output: &Output) -> Option<i32> {
    output.status.code()
}

// ── explicit `--config` ───────────────────────────────────────────────

#[test]
fn explicit_config_runs_script() {
    let proj = Proj::new("explicit");
    proj.write(
        "cfg.toml",
        "[scripts]\nstart = \"echo ran-start\"\n",
    );
    let output = proj.run(&["--config", "cfg.toml", "start"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "ran-start\n");
    assert!(
        stderr(&output).contains("x: running script 'start': echo ran-start"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn explicit_config_equals_form() {
    let proj = Proj::new("explicit-eq");
    proj.write("cfg.toml", "[scripts]\nstart = \"echo ran-eq\"\n");
    let output = proj.run(&["--config=cfg.toml", "start"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "ran-eq\n");
}

#[test]
fn explicit_config_overrides_cwd_config() {
    let proj = Proj::new("explicit-wins");
    // cwd discovery would seed two args; the explicit file seeds none.
    proj.write("x.toml", "[run]\nargs = [\"from-cwd\"]\n");
    proj.write("cfg.toml", "[run]\nargs = [\"from-cfg\"]\n");
    proj.write(
        "args.x",
        "function main() { print(args.length); print(args[0]); }\n",
    );
    let output = proj.run(&["--config", "cfg.toml", "args.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "1\nfrom-cfg\n");
}

#[test]
fn missing_config_file_reports_errno() {
    let proj = Proj::new("cfg-missing");
    let output = proj.run(&["--config", "missing.toml", "start"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(
        err.contains("Cannot read configuration: [Errno 2] No such file or directory:"),
        "stderr: {err}"
    );
    assert!(err.contains("--> missing.toml"), "stderr: {err}");
}

#[test]
fn config_path_that_is_a_directory_reports_errno() {
    let proj = Proj::new("cfg-dir");
    proj.write("sub/keep.txt", "");
    let output = proj.run(&["--config", "sub", "start"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(err.contains("[Errno 21] Is a directory"), "stderr: {err}");
    assert!(err.contains("--> sub"), "stderr: {err}");
}

#[test]
fn malformed_config_reports_span() {
    let proj = Proj::new("cfg-malformed");
    proj.write("bad.toml", "[bad\n");
    let output = proj.run(&["--config", "bad.toml", "start"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(
        err.contains(
            "Invalid TOML: Expected ']' at the end of a table declaration (at line 1, column 5)"
        ),
        "stderr: {err}"
    );
    assert!(err.contains("--> bad.toml:1:5"), "stderr: {err}");
}

#[test]
fn unknown_root_key_is_rejected() {
    let proj = Proj::new("cfg-root-key");
    proj.write("u.toml", "entry = true\n");
    let output = proj.run(&["--config", "u.toml", "start"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(err.contains("Unknown key(s) in root: entry"), "stderr: {err}");
    assert!(err.contains("--> u.toml"), "stderr: {err}");
}

#[test]
fn compile_target_must_be_a_string() {
    let proj = Proj::new("cfg-compile-target");
    proj.write("c.toml", "[compile]\ntarget = true\n");
    let output = proj.run(&["--config", "c.toml", "start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output).contains("[compile].target must be a string"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn unknown_compile_key_is_rejected() {
    let proj = Proj::new("cfg-compile-key");
    proj.write("c.toml", "[compile]\nbogus = true\n");
    let output = proj.run(&["--config", "c.toml", "start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output).contains("Unknown key(s) in [compile]: bogus"),
        "stderr: {}",
        stderr(&output)
    );
}

// ── automatic discovery ───────────────────────────────────────────────

#[test]
fn cwd_discovery_applies_default_command() {
    let proj = Proj::new("disc-cwd");
    proj.write("x.toml", "[cli]\ndefault-command = \"check\"\n");
    proj.write("main.x", "function main() {}\n");
    let output = proj.run(&["main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("syntax is valid"),
        "stdout: {}",
        stdout(&output)
    );
}

#[test]
fn discovery_walks_up_from_parent_directories() {
    let proj = Proj::new("disc-up");
    proj.write("x.toml", "[cli]\ndefault-command = \"check\"\n");
    proj.write("deep/main.x", "function main() {}\n");
    let output = proj.run_in(&proj.dir.join("deep"), &["main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("syntax is valid"),
        "stdout: {}",
        stdout(&output)
    );
}

#[test]
fn source_directory_fallback_when_cwd_has_no_config() {
    let proj = Proj::new("disc-source");
    // No x.toml in the scratch dir: discovery must fall back to the
    // directory of the real `.x` source and find `sub/x.toml`.
    proj.write("sub/x.toml", "[cli]\ndefault-command = \"check\"\n");
    proj.write("sub/main.x", "function main() {}\n");
    let output = proj.run_in(&proj.dir.join("elsewhere"), &["../sub/main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert!(
        stdout(&output).contains("syntax is valid"),
        "stdout: {}",
        stdout(&output)
    );
}

#[test]
fn cwd_config_wins_over_source_directory_config() {
    let proj = Proj::new("disc-cwd-wins");
    proj.write("x.toml", "[cli]\ndefault-command = \"check\"\n");
    // If the source-dir config wrongly won, `run` would print `0`.
    proj.write(
        "sub/x.toml",
        "[cli]\ndefault-command = \"run\"\n[run]\nargs = [\"leak\"]\n",
    );
    proj.write("sub/main.x", "function main() { print(args.length); }\n");
    let output = proj.run_in(&proj.dir.join("elsewhere"), &["../sub/main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "../sub/main.x: syntax is valid\n");
}

#[test]
fn no_config_disables_discovery() {
    let proj = Proj::new("no-config");
    proj.write("x.toml", "[run]\nargs = [\"seeded\"]\n");
    proj.write("main.x", "function main() { print(args.length); }\n");
    let output = proj.run(&["--no-config", "main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "0\n");
}

#[test]
fn config_with_no_config_is_a_conflict() {
    let proj = Proj::new("conflict");
    proj.write("x.toml", "");
    let output = proj.run(&["--config", "x.toml", "--no-config", "start"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(
        stderr(&output).trim(),
        "x: --config cannot be combined with --no-config"
    );
}

#[test]
fn run_args_seed_and_merge_with_cli_arguments() {
    let proj = Proj::new("args-merge");
    proj.write("x.toml", "[run]\nargs = [\"seeded\", \"two\"]\n");
    proj.write(
        "args.x",
        "function main() {\n    print(args.length);\n    print(args[0]);\n    print(args[1]);\n    print(args[2]);\n}\n",
    );
    let output = proj.run(&["args.x", "extra", "three"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "4\nseeded\ntwo\nextra\n");
}

// ── missing / unknown command after config load ───────────────────────

#[test]
fn options_without_command_print_message_and_usage() {
    let proj = Proj::new("no-cmd");
    proj.write("x.toml", "");
    let output = proj.run(&["--no-config"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(
        err.contains("x: expected a command or a source file"),
        "stderr: {err}"
    );
    // The reference follows the message with its full usage block; the
    // Rust binary prints its own USAGE (same shape: `Usage:` header).
    assert!(err.contains("Usage:"), "stderr: {err}");
}

#[test]
fn missing_command_after_bad_config_reports_config_error_only() {
    let proj = Proj::new("no-cmd-bad-cfg");
    proj.write("x.toml", "[bad\n");
    let output = proj.run(&["--color", "never"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(err.contains("Invalid TOML"), "stderr: {err}");
    assert!(
        !err.contains("expected a command"),
        "config errors precede the missing-command report: {err}"
    );
}

#[test]
fn default_command_does_not_fill_in_a_missing_command() {
    let proj = Proj::new("no-cmd-default");
    proj.write("x.toml", "[cli]\ndefault-command = \"check\"\n");
    let output = proj.run(&["--color", "never"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(
        err.contains("x: expected a command or a source file"),
        "stderr: {err}"
    );
    assert!(err.contains("Usage:"), "stderr: {err}");
}

#[test]
fn unknown_token_without_scripts_table_names_the_config() {
    let proj = Proj::new("unknown-no-scripts");
    proj.write("x.toml", "");
    let output = proj.run(&["frobnicate"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(
        stderr(&output).trim(),
        "x: 'frobnicate' is not a source file and no [scripts] are defined in x.toml"
    );
}

#[test]
fn unknown_token_lists_available_scripts_sorted() {
    let proj = Proj::new("unknown-scripts");
    proj.write(
        "x.toml",
        "[scripts]\ntest = \"echo t\"\nstart = \"echo s\"\n",
    );
    let output = proj.run(&["deploy"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(
        stderr(&output).trim(),
        "x: unknown script 'deploy'. Available scripts: start, test"
    );
}

// ── `[scripts]` execution ─────────────────────────────────────────────

#[test]
fn script_receives_cli_arguments() {
    let proj = Proj::new("script-args");
    proj.write("x.toml", "[scripts]\nargs = \"echo > args.txt\"\n");
    let output = proj.run(&["args", "one", "two"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        std::fs::read_to_string(proj.dir.join("args.txt")).expect("args.txt"),
        "one two\n"
    );
}

#[test]
fn script_double_dash_separator_is_stripped() {
    let proj = Proj::new("script-dashdash");
    proj.write("x.toml", "[scripts]\nargs = \"echo > args.txt\"\n");
    let output = proj.run(&["args", "--", "-v"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        std::fs::read_to_string(proj.dir.join("args.txt")).expect("args.txt"),
        "-v\n"
    );
}

#[test]
fn script_exit_code_passes_through() {
    let proj = Proj::new("script-exit");
    proj.write("x.toml", "[scripts]\nfail = \"exit 7\"\n");
    let output = proj.run(&["fail"]);
    assert_eq!(code(&output), Some(7));
}

#[test]
fn script_exit_code_above_255_wraps_like_the_shell() {
    // The shell itself reduces `exit 300` to 44; the reference and this
    // binary both report the shell's status unchanged.
    let proj = Proj::new("script-exit-300");
    proj.write("x.toml", "[scripts]\nbig = \"exit 300\"\n");
    let output = proj.run(&["big"]);
    assert_eq!(code(&output), Some(44));
}

#[test]
fn signal_killed_script_maps_to_128_plus_signal() {
    let proj = Proj::new("script-signal");
    proj.write("x.toml", "[scripts]\nkillme = \"kill -9 $$\"\n");
    let output = proj.run(&["killme"]);
    assert_eq!(code(&output), Some(137));
}

#[test]
fn script_runs_in_the_config_directory() {
    let proj = Proj::new("script-cwd");
    proj.write("cfgdir/p.toml", "[scripts]\npwdcmd = \"pwd > pwd.txt\"\n");
    let output = proj.run(&["--config", "cfgdir/p.toml", "pwdcmd"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    let written = std::fs::read_to_string(proj.dir.join("cfgdir/pwd.txt"))
        .expect("cfgdir/pwd.txt")
        .trim()
        .to_string();
    let expected = std::fs::canonicalize(proj.dir.join("cfgdir")).expect("canonical cfgdir");
    assert_eq!(Path::new(&written), expected);
}

#[test]
fn script_environment_comes_from_run_section() {
    let proj = Proj::new("script-env");
    proj.write(
        "e.toml",
        "[run.environment]\nAPP_MODE = \"test-mode\"\n[scripts]\nenv = \"echo $APP_MODE > env.txt\"\n",
    );
    let output = proj.run(&["--config", "e.toml", "env"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        std::fs::read_to_string(proj.dir.join("env.txt")).expect("env.txt"),
        "test-mode\n"
    );
}

#[test]
fn check_and_format_reject_script_names() {
    let proj = Proj::new("check-script");
    proj.write("x.toml", "[scripts]\nstart = \"echo ran-start\"\n");
    for command in ["check", "format"] {
        let output = proj.run(&[command, "start"]);
        assert_eq!(code(&output), Some(2), "{command}: {}", stderr(&output));
        assert_eq!(
            stderr(&output).trim(),
            "x: 'start' is a script; run it with 'x start'"
        );
    }
}

#[test]
fn run_command_runs_a_script() {
    let proj = Proj::new("run-script");
    proj.write("x.toml", "[scripts]\nstart = \"echo ran-start\"\n");
    let output = proj.run(&["run", "start"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "ran-start\n");
}

#[test]
fn script_name_conflicting_with_builtin_is_rejected() {
    let proj = Proj::new("script-conflict");
    proj.write("x.toml", "[scripts]\nrun = \"echo hi\"\n");
    let output = proj.run(&["start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output)
            .contains("Script name 'run' conflicts with the built-in 'run' command"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn invalid_script_name_is_rejected() {
    let proj = Proj::new("script-bad-name");
    proj.write("x.toml", "[scripts]\n\"bad name\" = \"echo hi\"\n");
    let output = proj.run(&["start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output).contains(
            "Invalid script name 'bad name': use a single word without spaces or leading dashes"
        ),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn scripts_section_must_be_a_table() {
    let proj = Proj::new("scripts-type");
    proj.write("x.toml", "scripts = 5\n");
    let output = proj.run(&["start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output).contains("[scripts] must be a TOML table"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn script_value_must_be_a_string() {
    let proj = Proj::new("script-value");
    proj.write("x.toml", "[scripts]\nstart = 5\n");
    let output = proj.run(&["start"]);
    assert_eq!(code(&output), Some(2));
    assert!(
        stderr(&output).contains("[scripts].start must be a string"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn dot_x_file_wins_over_same_name_script() {
    let proj = Proj::new("file-wins");
    proj.write("x.toml", "[scripts]\nmain = \"echo script-wins > win.txt\"\n");
    proj.write("main.x", "function main() { print(\"file wins\"); }\n");
    let output = proj.run(&["main.x"]);
    assert_eq!(code(&output), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "file wins\n");
    assert!(
        !proj.dir.join("win.txt").exists(),
        "the script must not run for a real .x file"
    );
}

// ── entry-point gate ──────────────────────────────────────────────────

#[test]
fn missing_source_file_reports_does_not_exist() {
    let proj = Proj::new("entry-missing");
    proj.write("x.toml", "");
    let output = proj.run(&["check", "nope.x"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(
        stderr(&output).trim(),
        "x: source file 'nope.x' does not exist"
    );
}

#[test]
fn directory_source_reports_is_a_directory() {
    let proj = Proj::new("entry-dir");
    proj.write("x.toml", "");
    proj.write("folder.x/keep.txt", "");
    let output = proj.run(&["check", "folder.x"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(stderr(&output).trim(), "x: 'folder.x' is a directory");
}

#[test]
fn unreadable_source_reports_permission_denied() {
    #[cfg(not(unix))]
    return;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let proj = Proj::new("entry-unreadable");
        proj.write("x.toml", "");
        let path = proj.write("secret.x", "function main() {}\n");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000))
            .expect("chmod 000");
        // Root can read anything; skip rather than assert a false error.
        if std::fs::File::open(&path).is_ok() {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
                .expect("restore");
            return;
        }
        let output = proj.run(&["check", "secret.x"]);
        assert_eq!(code(&output), Some(2));
        assert_eq!(
            stderr(&output).trim(),
            "x: cannot read 'secret.x': permission denied"
        );
    }
}

#[test]
fn source_without_x_extension_reports_extension_error() {
    let proj = Proj::new("entry-ext");
    proj.write("x.toml", "");
    proj.write("file.txt", "not a program\n");
    let output = proj.run(&["check", "file.txt"]);
    assert_eq!(code(&output), Some(2));
    assert_eq!(
        stderr(&output).trim(),
        "x: source files must use the .x extension"
    );
}

#[test]
fn config_error_precedes_entry_error() {
    let proj = Proj::new("cfg-before-entry");
    proj.write("x.toml", "[bad\n");
    let output = proj.run(&["check", "nope.x"]);
    assert_eq!(code(&output), Some(2));
    let err = stderr(&output);
    assert!(err.contains("Invalid TOML"), "stderr: {err}");
    assert!(
        !err.contains("does not exist"),
        "config errors precede entry-point checks: {err}"
    );
}
