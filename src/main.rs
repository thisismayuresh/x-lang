//! `xrs` — command-line front end for the X language.
//!
//! Subcommands mirror the reference `x` CLI surface that this port still
//! aims at (`run`, `init`, `format`, `check`, `version`, `help`); running a
//! file with no subcommand is shorthand for `run`. `x.toml` discovery,
//! `--config`/`--no-config`, `[scripts]`, `[cli]`, and `[run]` come from
//! [`x_lang::config`].

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::io::{IsTerminal as _, Write as _};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use x_lang::api::{self, FilePair};
use x_lang::ast::DeclKind;
use x_lang::config::{self, ConfigError};
use x_lang::formatter;
use x_lang::lexer::{LexError, Lexer, LexerOptions};
use x_lang::parser::{ParseError, Parser, ParserOptions};

/// CLI projects may span more files than the playground's 5-file cap.
const MAX_PROJECT_FILES: usize = 64;
/// Guard against pathological import cycles / deep chains.
const MAX_IMPORT_DEPTH: usize = 16;

const USAGE: &str = "\
X language CLI (Rust implementation)

Usage:
  xrs [run] <file.x> [args...]     Run a program (default subcommand)
  xrs init [name]                  Scaffold a self-contained X project
  xrs repl                         Start an interactive session
  xrs format <file.x>              Rewrite the file with canonical formatting
  xrs check <file.x>               Lex and parse only; report errors
  xrs version                      Print the version
  xrs help                         Print this help

Global options:
  -w, --watch, -watch              Re-run whenever a watched file changes
                                   (run, check and format; Ctrl+C stops)
  --config <path>                  Read project settings from x.toml or
                                   another TOML file
  --no-config                      Disable automatic and explicit
                                   configuration loading
  --color auto|always|never       ANSI colour (default auto; NO_COLOR honoured)

Program arguments after the file path are exposed to X as the `args`
string array (same as the reference `x run file.x ...`).
";

/// argparse-shaped usage one-liners printed before usage errors. The
/// reference prints its full multi-line argparse usage block; these carry
/// the same shape with only the flags this binary actually accepts.
const MAIN_USAGE: &str =
    "usage: x [-h] [-V] [--color {auto,always,never}] {run,init,format,check,version,help} ...";
const RUN_USAGE: &str = "usage: x run [-h] [--color {auto,always,never}] source ...";

/// `usage: x <command> [-h] [--color {auto,always,never}] source`
fn one_file_usage(command: &str) -> String {
    format!("usage: x {command} [-h] [--color {{auto,always,never}}] source")
}

/// CLI flags parsed before the command, mirroring the reference's
/// argparse common parent parser (`--config`, `--no-config`, `--color`).
#[derive(Debug, Default)]
struct GlobalFlags {
    /// `--color <mode>` when given; otherwise the config's `[cli].color`.
    color: Option<String>,
    /// `--config <path>` when given; otherwise discovery (unless
    /// `--no-config`).
    config_path: Option<String>,
    /// `--no-config` disables explicit and automatic configuration loading.
    no_config: bool,
    /// `-w` / `--watch` / `-watch`: re-run when a watched file changes.
    watch: bool,
}

/// A flag-parsing failure with its argparse context: flags parsed by a
/// subcommand report with that subcommand's prog and usage.
#[derive(Debug)]
struct FlagError {
    message: String,
    subcommand: Option<&'static str>,
}

/// The configuration a command runs with, plus the effective colour mode.
struct Loaded {
    config: config::Config,
    color: String,
    watch: bool,
}

fn main() -> ExitCode {
    let mut argv = std::env::args().skip(1).collect::<Vec<_>>();
    let had_args = !argv.is_empty();
    let flags = match extract_global_flags(&mut argv) {
        Ok(flags) => flags,
        Err(error) => {
            let usage = match error.subcommand {
                Some("run") => RUN_USAGE.to_string(),
                Some(command @ ("check" | "format")) => one_file_usage(command),
                _ => MAIN_USAGE.to_string(),
            };
            let prog = error.subcommand.map_or("x", |name| name);
            eprintln!("{usage}\nx {prog}: error: {}", error.message);
            return ExitCode::from(2);
        }
    };
    if argv.is_empty() {
        // No arguments at all → the reference prints help and succeeds;
        // options but no command → the reference loads the configuration
        // first, then reports the missing command.
        if !had_args {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        return with_config(&flags, None, |_| {
            eprintln!("x: expected a command or a source file");
            eprint!("{USAGE}");
            ExitCode::from(2)
        });
    }
    // The reference answers help/version before it ever reads x.toml.
    match argv[0].as_str() {
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        "-V" | "--version" | "version" => {
            println!("xrs {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    let command = argv.remove(0);
    match command.as_str() {
        "run" => run_branch(&argv, &flags),
        "init" => cmd_init(&argv),
        "repl" => with_config(&flags, None, |loaded| {
            ExitCode::from(x_lang::repl::run(&loaded.config) as u8)
        }),
        "check" | "format" => one_file(&command, &argv, &flags),
        // Options are only parsed before the source path; a leading dash is
        // an unknown flag, not a file.
        other if other.starts_with('-') => {
            eprintln!("{MAIN_USAGE}\nx: error: unrecognized arguments: {other}");
            ExitCode::from(2)
        }
        // `x file.x …` (implicit run) and `x <script> …` — both resolve
        // against the configuration, exactly like the reference's
        // `_insert_implicit_run_command` / `_insert_script_command`.
        other => token_dispatch(other, &argv, &flags),
    }
}

/// `x run <source> …` with argparse's ordering: `-h` before the source
/// prints help, a missing source errors first, options before the source
/// are top-level extras, and everything after the source is program input.
fn run_branch(argv: &[String], flags: &GlobalFlags) -> ExitCode {
    let path_index = argv
        .iter()
        .position(|arg| !arg.starts_with('-') || arg == "-");
    let head = &argv[..path_index.unwrap_or(argv.len())];
    if head.iter().any(|arg| arg == "-h" || arg == "--help") {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let Some(path_index) = path_index else {
        eprintln!("{RUN_USAGE}\nx run: error: the following arguments are required: source");
        return ExitCode::from(2);
    };
    let extras: Vec<&str> = argv[..path_index].iter().map(String::as_str).collect();
    if !extras.is_empty() {
        eprintln!(
            "{MAIN_USAGE}\nx: error: unrecognized arguments: {}",
            extras.join(" ")
        );
        return ExitCode::from(2);
    }
    let source = argv[path_index].clone();
    let rest = argv[path_index + 1..].to_vec();
    with_config(flags, Some(&source), |loaded| {
        dispatch_source("run", &source, &rest, false, loaded)
    })
}

/// A bare token: the reference's implicit `run <file>.x` shorthand when it
/// ends in `.x`, otherwise a `[scripts]` invocation.
fn token_dispatch(token: &str, rest: &[String], flags: &GlobalFlags) -> ExitCode {
    let implicit_source = token.ends_with(".x");
    with_config(flags, implicit_source.then_some(token), |loaded| {
        if implicit_source {
            let command = map_default_command(&loaded.config.default_command);
            dispatch_source(command, token, rest, false, loaded)
        } else {
            dispatch_source("run", token, rest, true, loaded)
        }
    })
}

/// One source token: the reference's script decision tree for anything
/// that is not a `.x` file (`xlang/cli.py`), then the entry-point gate,
/// then the command itself. `is_script_invocation` marks the bare
/// `x <name>` form (the reference's `_insert_script_command`).
fn dispatch_source(
    command: &str,
    source: &str,
    rest: &[String],
    is_script_invocation: bool,
    loaded: &Loaded,
) -> ExitCode {
    if !source.ends_with(".x") {
        return script_tree(command, source, rest, is_script_invocation, loaded);
    }
    if let Some(code) = entry_error(source) {
        return code;
    }
    if loaded.watch {
        return cmd_watch(command, source, rest, loaded);
    }
    dispatch_once(command, source, rest, loaded)
}

fn dispatch_once(command: &str, source: &str, rest: &[String], loaded: &Loaded) -> ExitCode {
    match command {
        "check" => cmd_check(source, &loaded.color, &loaded.config),
        "format" => cmd_format(source, &loaded.color),
        _ => cmd_run(source, rest, loaded),
    }
}

/// `[cli].default-command` → the command this binary runs. The reference
/// also accepts `build` and `compile`; their output (native executable,
/// TypeScript translation) is not ported, so both validate like `check`
/// here.
fn map_default_command(command: &str) -> &str {
    match command {
        "build" | "compile" => "check",
        other => other,
    }
}

/// The reference's script decision tree (`xlang/cli.py`): a non-`.x`
/// source is a `[scripts]` entry or an error, and only `run` executes it.
fn script_tree(
    command: &str,
    source: &str,
    rest: &[String],
    is_script_invocation: bool,
    loaded: &Loaded,
) -> ExitCode {
    let config = &loaded.config;
    let Some(script) = config.script(source) else {
        if is_script_invocation || !config.scripts.is_empty() {
            if is_script_invocation && config.scripts.is_empty() {
                let location = config
                    .path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or_else(
                        || "x.toml".to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                eprintln!(
                    "x: '{source}' is not a source file and no [scripts] are defined in {location}"
                );
            } else {
                eprintln!(
                    "x: unknown script '{source}'. Available scripts: {}",
                    config.available_scripts()
                );
            }
            return ExitCode::from(2);
        }
        eprintln!("x: source files must use the .x extension");
        return ExitCode::from(2);
    };
    if command != "run" {
        eprintln!("x: '{source}' is a script; run it with 'x {source}'");
        return ExitCode::from(2);
    }
    let mut arguments = rest.to_vec();
    if arguments.first().is_some_and(|arg| arg == "--") {
        arguments.remove(0);
    }
    run_script(source, script, &arguments, loaded)
}

/// The reference's entry-point gate, in order: directory, existence,
/// readability (`xlang/cli.py`).
fn entry_error(path: &str) -> Option<ExitCode> {
    let target = Path::new(path);
    if target.is_dir() {
        eprintln!("x: '{path}' is a directory");
        return Some(ExitCode::from(2));
    }
    if !target.exists() {
        eprintln!("x: source file '{path}' does not exist");
        return Some(ExitCode::from(2));
    }
    if let Err(error) = std::fs::File::open(target) {
        if error.kind() == std::io::ErrorKind::PermissionDenied {
            eprintln!("x: cannot read '{path}': permission denied");
        } else {
            eprintln!("x: cannot read '{path}': {error}");
        }
        return Some(ExitCode::from(2));
    }
    None
}

/// Execute a `[scripts]` command through the shell, like the reference's
/// `_run_script`: project-root working directory, `[run.environment]`
/// exported, exit status passed through.
fn run_script(name: &str, command: &str, arguments: &[String], loaded: &Loaded) -> ExitCode {
    let mut full = command.to_string();
    for argument in arguments {
        full.push(' ');
        full.push_str(&shell_quote(argument));
    }
    eprintln!("x: running script '{name}': {full}");
    // The reference runs scripts with `subprocess.run(..., shell=True)`,
    // which execs `/bin/sh` — the shell's own diagnostics print that
    // argv[0] (`/bin/sh: 1: …`), so use the same path here.
    let mut process = Command::new("/bin/sh");
    process.arg("-c").arg(&full);
    if let Some(root) = loaded.config.path.as_deref().and_then(Path::parent) {
        process.current_dir(root);
    }
    for (key, value) in &loaded.config.environment {
        process.env(key, value);
    }
    let status = match process.status() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("x: cannot run script '{name}': {error}");
            return ExitCode::from(2);
        }
    };
    ExitCode::from(script_exit_code(status))
}

/// Python `_run_script`'s status mapping: a signal-killed shell becomes
/// `128 + signal`, anything above 255 clamps to 255.
fn script_exit_code(status: std::process::ExitStatus) -> u8 {
    match status.code() {
        Some(code) if code > 255 => 255,
        Some(code) => u8::try_from(code).unwrap_or(1),
        None => {
            #[cfg(unix)]
            {
                status
                    .signal()
                    .map_or(1, |signal| u8::try_from(128 + signal).unwrap_or(255))
            }
            #[cfg(not(unix))]
            {
                let _ = status;
                1
            }
        }
    }
}

/// `shlex.quote` for the arguments appended to a script command.
fn shell_quote(argument: &str) -> String {
    let safe = !argument.is_empty()
        && argument
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_@%+=:,./-".contains(character));
    if safe {
        argument.to_string()
    } else {
        format!("'{}'", argument.replace('\'', "'\"'\"'"))
    }
}

/// Resolve `x.toml`, load it, and run `body` with the resulting
/// configuration — the reference's `_execute` configuration phase.
/// Reports a [`ConfigError`] the reference's way (exit 2) and returns the
/// failure code instead.
fn with_config(
    flags: &GlobalFlags,
    source: Option<&str>,
    body: impl FnOnce(&Loaded) -> ExitCode,
) -> ExitCode {
    if flags.no_config && flags.config_path.is_some() {
        eprintln!("x: --config cannot be combined with --no-config");
        return ExitCode::from(2);
    }
    let config = match resolve_config_path(flags, source) {
        None => config::Config::default(),
        Some(path) => match config::load_config(&path) {
            Ok(config) => config,
            Err(error) => {
                let color = flags.color.as_deref().unwrap_or("auto");
                return report_config_error(&error, color);
            }
        },
    };
    let color = flags.color.clone().unwrap_or_else(|| config.color.clone());
    body(&Loaded {
        config,
        color,
        watch: flags.watch,
    })
}

/// `--config <path>` wins, else `--no-config` disables discovery, else
/// `x.toml` in the working directory and its parents, else (like the
/// reference) the source file's directory and its parents.
fn resolve_config_path(flags: &GlobalFlags, source: Option<&str>) -> Option<PathBuf> {
    if flags.no_config {
        return None;
    }
    if let Some(path) = &flags.config_path {
        return Some(config::resolve_path(Path::new(path)));
    }
    let cwd = std::env::current_dir().ok()?;
    if let Some(found) = config::discover_config(&cwd) {
        return Some(found);
    }
    let source = source?;
    if !source.ends_with(".x") {
        return None;
    }
    // The reference only falls back to the source's directory when the
    // source argument names an existing file — a directory named `*.x`
    // must reach the entry-point checks instead of loading a config
    // beside itself.
    let source_path = std::fs::canonicalize(source).ok()?;
    if !source_path.is_file() {
        return None;
    }
    config::discover_config(source_path.parent()?)
}

/// Render a configuration failure as the reference's rustc-style block
/// (`_report_config_error`), then exit 2.
#[allow(clippy::cast_possible_truncation)]
fn report_config_error(error: &ConfigError, color_mode: &str) -> ExitCode {
    let source = std::fs::read_to_string(&error.path).ok();
    let display = display_name(&error.path.to_string_lossy());
    let block = Block {
        severity: "error",
        message: &error.message,
        source: source.as_deref(),
        source_name: &display,
        line: error.line.map(|line| line as u32),
        column: error.column.map(|column| column as u32),
        end_line: None,
        end_column: None,
        notes: &[],
        helps: &[],
    };
    eprintln!("{}", render_block(&block, should_use_color(color_mode)));
    ExitCode::from(2)
}

/// Pull `--config <path>` / `--config=<path>`, `--no-config`, and
/// `--color <mode>` / `--color=<mode>` out of `argv`, following the
/// reference's argparse parse model: options before the first positional
/// belong to the top parser; `run`/`check`/`format` parse their own; and
/// everything after `run`'s source (or any other first positional, such as
/// a bare file path) is a REMAINDER region where these are program input,
/// not flags.
fn extract_global_flags(argv: &mut Vec<String>) -> Result<GlobalFlags, FlagError> {
    #[derive(PartialEq, Clone, Copy)]
    enum Phase {
        Top,
        Sub(&'static str),
        Remainder,
    }
    let mut flags = GlobalFlags::default();
    let mut out = Vec::with_capacity(argv.len());
    let mut passthrough = false;
    let mut phase = Phase::Top;
    let mut index = 0;
    while index < argv.len() {
        let arg = argv[index].clone();
        if passthrough || arg == "--" {
            passthrough = true;
            out.push(arg);
            index += 1;
            continue;
        }
        if phase == Phase::Remainder {
            out.push(arg);
            index += 1;
            continue;
        }
        let subcommand = match phase {
            Phase::Sub(name) => Some(name),
            Phase::Top | Phase::Remainder => None,
        };
        if arg == "--color" || arg.starts_with("--color=") {
            let value = if let Some(value) = arg.strip_prefix("--color=") {
                value.to_string()
            } else {
                let Some(value) = argv.get(index + 1).cloned() else {
                    return Err(FlagError {
                        message: "argument --color: expected one argument".to_string(),
                        subcommand,
                    });
                };
                index += 1;
                value
            };
            match value.as_str() {
                "auto" | "always" | "never" => flags.color = Some(value),
                _ => {
                    return Err(FlagError {
                        message: format!(
                            "argument --color: invalid choice: '{value}' (choose from auto, always, never)"
                        ),
                        subcommand,
                    });
                }
            }
            index += 1;
            continue;
        }
        if arg == "--config" || arg.starts_with("--config=") {
            let value = if let Some(value) = arg.strip_prefix("--config=") {
                value.to_string()
            } else {
                let Some(value) = argv.get(index + 1).cloned() else {
                    return Err(FlagError {
                        message: "argument --config: expected one argument".to_string(),
                        subcommand,
                    });
                };
                index += 1;
                value
            };
            flags.config_path = Some(value);
            index += 1;
            continue;
        }
        if matches!(arg.as_str(), "-w" | "--watch" | "-watch") {
            flags.watch = true;
            index += 1;
            continue;
        }
        if arg == "--no-config" {
            flags.no_config = true;
            index += 1;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--no-config=") {
            return Err(FlagError {
                message: format!("argument --no-config: ignored explicit argument '{value}'"),
                subcommand,
            });
        }
        if !arg.starts_with('-') || arg == "-" {
            match phase {
                Phase::Top => {
                    phase = match arg.as_str() {
                        "run" | "check" | "format" => Phase::Sub(match arg.as_str() {
                            "run" => "run",
                            "check" => "check",
                            _ => "format",
                        }),
                        _ => Phase::Remainder,
                    };
                }
                Phase::Sub("run") => phase = Phase::Remainder,
                Phase::Sub(_) | Phase::Remainder => {}
            }
        }
        out.push(arg);
        index += 1;
    }
    *argv = out;
    Ok(flags)
}

/// `x --watch`: run once, then poll the entry, its local imports and the
/// loaded config until Ctrl+C. Polling (instead of an OS watch API) keeps the
/// binary dependency-free and matches the reference's 0.2 s cadence.
fn cmd_watch(command: &str, source: &str, rest: &[String], loaded: &Loaded) -> ExitCode {
    let mut watched = watch_paths(source, loaded);
    let _ = dispatch_once(command, source, rest, loaded);
    eprintln!(
        "x: watching {} file(s); press Ctrl+C to stop",
        watched.len()
    );
    let mut snapshot = watch_snapshot(&watched);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let current = watch_snapshot(&watched);
        if current == snapshot {
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        snapshot = watch_snapshot(&watched);
        eprintln!("x: change detected; re-running");
        let _ = dispatch_once(command, source, rest, loaded);
        watched = watch_paths(source, loaded);
        let refreshed = watch_snapshot(&watched);
        if command == "format" {
            snapshot = refreshed;
        } else {
            for (path, signature) in refreshed {
                snapshot.entry(path).or_insert(signature);
            }
        }
    }
}

/// Files that should trigger another run. The entry always seeds the set so
/// a missing/new file can still be detected before imports resolve.
fn watch_paths(source: &str, loaded: &Loaded) -> HashSet<PathBuf> {
    let mut paths = HashSet::new();
    let entry = Path::new(source);
    paths.insert(std::fs::canonicalize(entry).unwrap_or_else(|_| entry.to_path_buf()));
    if source.ends_with(".x") {
        if let Ok(files) = collect_project_files(entry) {
            for (_, path) in files {
                paths.insert(path);
            }
        }
    }
    if let Some(path) = &loaded.config.path {
        paths.insert(path.clone());
    }
    paths
}

fn watch_snapshot(
    paths: &HashSet<PathBuf>,
) -> std::collections::BTreeMap<PathBuf, Option<(u128, u64)>> {
    let mut snapshot = std::collections::BTreeMap::new();
    for path in paths {
        let signature = std::fs::metadata(path).ok().and_then(|metadata| {
            let modified = metadata
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?;
            Some((modified.as_nanos(), metadata.len()))
        });
        snapshot.insert(path.clone(), signature);
    }
    snapshot
}

/// `xrs run file.x [args…]` — the entry checks already ran in
/// `dispatch_source`; here `[run].args` seed the program arguments
/// before the ones from the command line (the reference's
/// `run_profile.arguments` + CLI remainder order).
fn cmd_run(path: &str, cli_args: &[String], loaded: &Loaded) -> ExitCode {
    let mut program_args = loaded.config.run_arguments.clone();
    let mut cli_args = cli_args.to_vec();
    // The reference drops a leading `--` before handing the remainder to
    // the program (xlang/cli.py: the `program_arguments` pop).
    if cli_args.first().is_some_and(|arg| arg == "--") {
        cli_args.remove(0);
    }
    program_args.extend(cli_args);

    let project_files = match collect_project_files(Path::new(path)) {
        Ok(project_files) => project_files,
        Err(error) => {
            eprintln!("x: {error}");
            return ExitCode::FAILURE;
        }
    };
    let files: Vec<FilePair> = project_files.iter().map(|(pair, _)| pair.clone()).collect();
    let displays: Vec<(String, String)> = project_files
        .iter()
        .map(|(pair, file_path)| (pair.0.clone(), display_name(&file_path.to_string_lossy())))
        .collect();
    let entry = file_name(path);

    // Stream output as it is produced: a generator (`while (true)`) never
    // exits, so buffering until the end would show nothing until Ctrl-C —
    // and lose it on the way out.
    let mut stream = |text: &str, newline: bool| {
        if newline {
            println!("{text}");
        } else {
            print!("{text}");
            let _ = std::io::stdout().flush();
        }
    };
    let result = api::run_files_limited_stream_config(
        &files,
        Some(&entry),
        &program_args,
        true,
        MAX_PROJECT_FILES,
        Some(&mut stream),
        Some(&loaded.config),
    );
    print_errors(&result.errors, path, &files, &displays, &loaded.color);
    if !result.ok {
        return ExitCode::FAILURE;
    }
    match result.exit_code {
        // Unix exit codes are 0..=255; anything else is a plain failure.
        Some(code) if !(0..=255).contains(&code) => ExitCode::FAILURE,
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(code) => ExitCode::from(code as u8),
        None => ExitCode::SUCCESS,
    }
}

/// Load `entry` plus every local file it (transitively) imports.
///
/// Resolution mirrors the reference `_path_for_module` rule: for a
/// multi-segment path the source module is all-but-last
/// (`a.b.c` → `a/b.x`), then dotted prefixes (namespace chains), then the
/// full path — each tried relative to the importer's directory first and
/// the project root (cwd) second. `System.*` is stdlib and never loaded
/// from disk. File pairs use basenames (what `prepare_files` expects);
/// the real path rides along for diagnostic display.
fn collect_project_files(entry: &Path) -> Result<Vec<(FilePair, PathBuf)>, String> {
    let project_root = std::env::current_dir().map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    let mut visited = HashSet::new();
    collect_imports_recursive(entry, &project_root, &mut files, &mut visited, 0)?;
    Ok(files)
}

fn collect_imports_recursive(
    path: &Path,
    project_root: &Path,
    files: &mut Vec<(FilePair, PathBuf)>,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_IMPORT_DEPTH {
        return Err(format!(
            "import depth exceeded ({MAX_IMPORT_DEPTH}) while loading `{}`",
            path.display()
        ));
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("cannot read '{}': {error}", path.display()))?;
    if !visited.insert(canonical) {
        return Ok(());
    }

    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read '{}': {error}", path.display()))?;
    if source.len() > api::MAX_FILE_BYTES {
        return Err(format!(
            "File '{}' is too large (max {} bytes)",
            file_name(&path.to_string_lossy()),
            api::MAX_FILE_BYTES
        ));
    }
    if files.len() >= MAX_PROJECT_FILES {
        return Err(format!(
            "too many files (max {MAX_PROJECT_FILES}) while loading `{}`",
            path.display()
        ));
    }

    let name = file_name(&path.to_string_lossy());
    let import_paths = extract_import_paths(&source, &name);
    files.push(((name, source), path.to_path_buf()));

    let importer_dir = path.parent().unwrap_or(project_root);
    for module_path in import_paths {
        if is_stdlib_module(&module_path) {
            continue;
        }
        let Some(resolved) = resolve_module_file(importer_dir, project_root, &module_path) else {
            return Err(format!(
                "cannot resolve import '{module_path}' from '{}'",
                path.display()
            ));
        };
        collect_imports_recursive(&resolved, project_root, files, visited, depth + 1)?;
    }
    Ok(())
}

/// Top-level `import …` target paths in `source` (best-effort: a parse
/// failure yields no paths — `run_files` still reports the real error).
fn extract_import_paths(source: &str, name: &str) -> Vec<String> {
    let lexer_options = LexerOptions {
        source_name: Some(name.to_string()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(source, lexer_options);
    let Ok(tokens) = lexer.tokenize() else {
        return Vec::new();
    };
    let parser_options = ParserOptions {
        source_name: Some(name.to_string()),
        recover_errors: true,
        ..ParserOptions::default()
    };
    let mut parser = Parser::new(tokens, parser_options);
    let Ok(program) = parser.parse() else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for declaration in &program.declarations {
        if let DeclKind::Import(import) = &declaration.kind {
            for target in &import.targets {
                paths.push(target.path.clone());
            }
        }
    }
    paths
}

fn is_stdlib_module(module_path: &str) -> bool {
    module_path == "System" || module_path.starts_with("System.")
}

/// Map a dotted module path to an on-disk `.x` file (Python's
/// `_path_for_module` + namespace-prefix fallback).
fn resolve_module_file(
    importer_dir: &Path,
    project_root: &Path,
    module_path: &str,
) -> Option<PathBuf> {
    let parts: Vec<&str> = module_path
        .split('.')
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }

    // Candidate segment lists, longest/most-specific first:
    // member import source (all-but-last), dotted prefixes, full path.
    let mut candidates: Vec<&[&str]> = Vec::new();
    if parts.len() > 1 {
        candidates.push(&parts[..parts.len() - 1]);
    }
    for cut in (1..parts.len()).rev() {
        let prefix = &parts[..cut];
        if !candidates.contains(&prefix) {
            candidates.push(prefix);
        }
    }
    candidates.push(&parts);

    for candidate in candidates {
        for base in [importer_dir, project_root] {
            let mut path = base.to_path_buf();
            for segment in candidate {
                path.push(segment);
            }
            path.set_extension("x");
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// `xrs format file.x` — rewrite in place when the text changes.
fn cmd_format(path: &str, color_mode: &str) -> ExitCode {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("x: cannot read '{path}': {error}");
            return ExitCode::from(2);
        }
    };
    let name = file_name(path);
    match formatter::format_source(&source, Some(&name)) {
        Ok(formatted) => {
            if formatted == source {
                println!("{path}: already formatted");
            } else {
                if let Err(error) = std::fs::write(path, &formatted) {
                    eprintln!("x: cannot write '{path}': {error}");
                    return ExitCode::from(2);
                }
                println!("{path}: formatted");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let item = format_error_item(&error, &name);
            let files = [(name.clone(), source)];
            print_errors(std::slice::from_ref(&item), path, &files, &[], color_mode);
            ExitCode::FAILURE
        }
    }
}

/// A [`formatter::FormatError`] as the shared [`api::ErrorItem`] shape.
fn format_error_item(error: &formatter::FormatError, name: &str) -> api::ErrorItem {
    match error {
        formatter::FormatError::Lex(error) => api::ErrorItem {
            kind: "lex",
            message: error.message.clone(),
            line: Some(error.line),
            column: Some(error.column),
            file: Some(name.to_string()),
            notes: Vec::new(),
            helps: Vec::new(),
            end_line: None,
            end_column: None,
        },
        formatter::FormatError::Parse(error) => {
            let start = error.span.start;
            let end = error.span.end;
            let past_start = end.line > start.line || end.column >= start.column;
            api::ErrorItem {
                kind: "parse",
                message: error.message.clone(),
                line: Some(start.line),
                column: Some(start.column),
                file: Some(name.to_string()),
                notes: Vec::new(),
                helps: Vec::new(),
                end_line: past_start.then_some(end.line),
                end_column: past_start.then_some(end.column),
            }
        }
    }
}

/// `xrs check file.x` — lex + parse only, every recoverable error.
fn cmd_check(path: &str, color_mode: &str, config: &config::Config) -> ExitCode {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("x: cannot read '{path}': {error}");
            return ExitCode::from(2);
        }
    };
    let name = file_name(path);
    let files = [(name.clone(), source.clone())];
    let mut errors: Vec<api::ErrorItem> = Vec::new();

    // Recovering the lexer (like the reference) lets a bad character be
    // reported *and* the parser keep going, so one file can surface every
    // problem in a single `x: found N error(s)` report.
    let lexer_options = LexerOptions {
        source_name: Some(name.clone()),
        recover_errors: true,
        ..LexerOptions::default()
    };
    let mut lexer = Lexer::with_options(&source, lexer_options);
    let tokens = match lexer.tokenize() {
        Ok(tokens) => {
            errors.extend(
                lexer
                    .errors()
                    .iter()
                    .map(|error| lex_error_item(error, &name)),
            );
            tokens
        }
        Err(error) => {
            errors.push(lex_error_item(&error, &name));
            print_errors(&errors, path, &files, &[], color_mode);
            return ExitCode::FAILURE;
        }
    };

    let features: std::collections::BTreeMap<String, bool> =
        config.features.iter().cloned().collect();
    let parser_options = ParserOptions {
        source_name: Some(name.clone()),
        recover_errors: true,
        features,
    };
    let mut parser = Parser::new(tokens, parser_options);
    if let Err(error) = parser.parse() {
        errors.push(parse_error_item(&error, &name));
    }
    for error in parser.errors() {
        errors.push(parse_error_item(error, &name));
    }

    if !errors.is_empty() {
        print_errors(&errors, path, &files, &[], color_mode);
        return ExitCode::FAILURE;
    }
    println!("{path}: syntax is valid");
    ExitCode::SUCCESS
}

fn lex_error_item(error: &LexError, name: &str) -> api::ErrorItem {
    api::ErrorItem {
        kind: "lex",
        message: error.message.clone(),
        line: (error.line > 0).then_some(error.line),
        column: (error.column > 0).then_some(error.column),
        file: Some(name.to_string()),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line: None,
        end_column: None,
    }
}

fn parse_error_item(error: &ParseError, name: &str) -> api::ErrorItem {
    // The span runs from the offending token's first to last character
    // (inclusive), the reference's `token_end_column` convention.
    let start = error.span.start;
    let end = error.span.end;
    let past_start = end.line > start.line || end.column >= start.column;
    api::ErrorItem {
        kind: "parse",
        message: error.message.clone(),
        line: (start.line > 0).then_some(start.line),
        column: (start.column > 0).then_some(start.column),
        file: Some(name.to_string()),
        notes: Vec::new(),
        helps: Vec::new(),
        end_line: past_start.then_some(end.line),
        end_column: past_start.then_some(end.column),
    }
}

// ── reference-style diagnostic rendering ─────────────────────────────
//
// A faithful port of `xlang/diagnostics.py`: rustc-style blocks with a
// gutter, the source line, a caret run under the offending span, and
// `= note:` / `= help:` follow-ups, coloured per `--color` / `NO_COLOR`.

const ANSI_RED: &str = "\x1b[31m";
const ANSI_GREEN: &str = "\x1b[32m";
const ANSI_CYAN: &str = "\x1b[36m";
const ANSI_YELLOW: &str = "\x1b[33m";
const ANSI_RESET: &str = "\x1b[0m";
const ANSI_RED_BOLD: &str = "\x1b[31m\x1b[1m";
const ANSI_YELLOW_BOLD: &str = "\x1b[33m\x1b[1m";
const ANSI_BLUE_BOLD: &str = "\x1b[34m\x1b[1m";
const ANSI_CYAN_BOLD: &str = "\x1b[36m\x1b[1m";
const ANSI_GREEN_BOLD: &str = "\x1b[32m\x1b[1m";
/// Column width used when a source line is displayed with its tabs
/// expanded, so the caret keeps pointing at the same character.
const TAB_WIDTH: usize = 4;

/// What to render as one block.
struct Block<'a> {
    severity: &'a str,
    message: &'a str,
    source: Option<&'a str>,
    source_name: &'a str,
    line: Option<u32>,
    column: Option<u32>,
    end_line: Option<u32>,
    end_column: Option<u32>,
    notes: &'a [String],
    helps: &'a [String],
}

/// Whether to emit ANSI escapes: an explicit mode wins over the environment.
fn should_use_color(color_mode: &str) -> bool {
    match color_mode {
        "always" => true,
        "never" => false,
        _ => std::env::var_os("NO_COLOR").is_none() && std::io::stderr().is_terminal(),
    }
}

fn colorize(text: &str, codes: &str, use_color: bool) -> String {
    if !use_color || text.contains('\x1b') {
        return text.to_string();
    }
    format!("{codes}{text}{ANSI_RESET}")
}

/// Render `block` as text (no trailing newline).
#[allow(clippy::cast_possible_truncation)]
fn render_block(block: &Block<'_>, use_color: bool) -> String {
    let (plain_label, label_codes, caret_codes, plain_codes) = match block.severity {
        "warning" => ("warning", ANSI_YELLOW_BOLD, ANSI_YELLOW_BOLD, ANSI_YELLOW),
        _ => ("error", ANSI_RED_BOLD, ANSI_RED_BOLD, ANSI_RED),
    };
    let message_lines: Vec<&str> = if block.message.is_empty() {
        vec![block.message]
    } else {
        block.message.lines().collect()
    };
    let label = colorize(plain_label, label_codes, use_color);
    let mut lines = header_lines(plain_label, &label, &message_lines);
    let location_marker = colorize("-->", ANSI_BLUE_BOLD, use_color);

    let Some(line) = block.line.filter(|line| *line >= 1) else {
        lines.push(format!("{location_marker} {}", block.source_name));
        lines.extend(hint_lines(block.notes, block.helps, "", use_color));
        return lines.join("\n");
    };
    let column = block.column.filter(|column| *column >= 1);

    let gutter = " ".repeat(line.to_string().len());
    let mut location = format!("{}:{line}", block.source_name);
    if let Some(column) = column {
        let _ = write!(location, ":{column}");
    }
    lines.push(format!("{gutter}{location_marker} {location}"));

    let source_lines: Vec<&str> = block
        .source
        .map(|source| source.lines().collect())
        .unwrap_or_default();
    if line as usize > source_lines.len() {
        lines.extend(hint_lines(block.notes, block.helps, &gutter, use_color));
        return lines.join("\n");
    }

    let span_end = span_end_for(block.end_line, block.end_column, line, column);
    let (displayed, caret_column, caret_end) =
        display_line(source_lines[line as usize - 1], column, span_end);
    let source_marker = colorize("|", ANSI_BLUE_BOLD, use_color);
    let line_marker = colorize(&line.to_string(), ANSI_CYAN_BOLD, use_color);
    lines.push(format!("{gutter} {source_marker}"));
    lines.push(format!("{line_marker} {source_marker} {displayed}"));
    if let Some(caret_column) = caret_column {
        let base = format!(
            "{gutter} {source_marker} {}",
            " ".repeat(caret_column as usize - 1)
        );
        lines.extend(caret_lines(
            &base,
            caret_column,
            &message_lines,
            caret_codes,
            plain_codes,
            use_color,
            caret_end,
            displayed.chars().count(),
        ));
    }
    lines.extend(hint_lines(block.notes, block.helps, &gutter, use_color));
    lines.join("\n")
}

/// `error: first line` with continuation lines indented under the text.
fn header_lines(plain_label: &str, label: &str, message_lines: &[&str]) -> Vec<String> {
    let first = message_lines[0];
    let mut lines = vec![if first.is_empty() {
        format!("{label}:")
    } else {
        format!("{label}: {first}")
    }];
    let indent = " ".repeat(plain_label.len() + 2);
    lines.extend(
        message_lines[1..]
            .iter()
            .map(|line| format!("{indent}{line}")),
    );
    lines
}

/// Last column of the underline when it stays on one line.
fn span_end_for(
    end_line: Option<u32>,
    end_column: Option<u32>,
    line: u32,
    column: Option<u32>,
) -> Option<u32> {
    if let Some(end_line) = end_line
        && end_line != line
    {
        return None;
    }
    let minimum = column.unwrap_or(1);
    end_column.filter(|end| *end >= minimum)
}

/// Source line to print plus the caret's first and last (inclusive) column.
///
/// Tabs are expanded to [`TAB_WIDTH`]-column stops in both the line and
/// the caret offsets. `end_column` collapses to a single `^` when it sits
/// before `column`.
#[allow(clippy::cast_possible_truncation)]
fn display_line(
    line_text: &str,
    column: Option<u32>,
    end_column: Option<u32>,
) -> (String, Option<u32>, Option<u32>) {
    let Some(column) = column else {
        return (line_text.to_string(), None, None);
    };
    let end_column = end_column.filter(|end| *end >= column);
    if !line_text.contains('\t') {
        return (line_text.to_string(), Some(column), end_column);
    }
    let expanded = expand_tabs(line_text);
    let take = |up_to: u32| -> usize {
        expand_tabs(
            &line_text
                .chars()
                .take(up_to.saturating_sub(1) as usize)
                .collect::<String>(),
        )
        .chars()
        .count()
    };
    let caret_column = take(column) as u32 + 1;
    let caret_end = end_column.map(|end| take(end) as u32 + 1);
    (expanded, Some(caret_column), caret_end)
}

/// Replace tabs with spaces up to the next [`TAB_WIDTH`] stop.
fn expand_tabs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0usize;
    for character in text.chars() {
        if character == '\t' {
            let spaces = TAB_WIDTH - (column % TAB_WIDTH);
            out.push_str(&" ".repeat(spaces));
            column += spaces;
        } else {
            out.push(character);
            column += 1;
        }
    }
    out
}

/// Caret line plus continuation lines, kept inside the source gutter.
#[allow(clippy::too_many_arguments, clippy::cast_possible_truncation)]
fn caret_lines(
    base: &str,
    column: u32,
    message_lines: &[&str],
    caret_codes: &str,
    message_codes: &str,
    use_color: bool,
    end_column: Option<u32>,
    line_width: usize,
) -> Vec<String> {
    let mut width = 1usize;
    if let Some(end) = end_column
        && end >= column
    {
        width = (end - column + 1) as usize;
        let available = line_width + 1 - column as usize;
        width = width.min(available.max(1)).max(1);
    }
    let caret = colorize(&"^".repeat(width), caret_codes, use_color);
    let first = colorize(message_lines[0], message_codes, use_color);
    let mut lines = vec![if first.is_empty() {
        format!("{base}{caret}")
    } else {
        format!("{base}{caret} {first}")
    }];
    for line in &message_lines[1..] {
        if line.is_empty() {
            lines.push(format!("{base}  ").trim_end().to_string());
        } else {
            lines.push(format!(
                "{base}  {}",
                colorize(line, message_codes, use_color)
            ));
        }
    }
    lines
}

/// `= note:` / `= help:` lines for `notes` and `helps`.
fn hint_lines(notes: &[String], helps: &[String], gutter: &str, use_color: bool) -> Vec<String> {
    let prefix = if gutter.is_empty() {
        String::new()
    } else {
        format!("{gutter} ")
    };
    let continuation = if gutter.is_empty() {
        "  ".to_string()
    } else {
        format!("{gutter}   ")
    };
    let mut lines = Vec::new();
    for (kind, items, codes, codes_bold) in [
        ("note", notes, ANSI_CYAN, ANSI_CYAN_BOLD),
        ("help", helps, ANSI_GREEN, ANSI_GREEN_BOLD),
    ] {
        for item in items {
            let parts: Vec<&str> = if item.is_empty() {
                vec![""]
            } else {
                item.lines().collect()
            };
            for (index, text) in parts.iter().enumerate() {
                if index == 0 {
                    let label = colorize(&format!("= {kind}:"), codes_bold, use_color);
                    if text.is_empty() {
                        lines.push(format!("{prefix}{label}"));
                    } else {
                        lines.push(format!(
                            "{prefix}{label} {}",
                            colorize(text, codes, use_color)
                        ));
                    }
                } else if text.is_empty() {
                    lines.push(continuation.trim_end().to_string());
                } else {
                    lines.push(format!(
                        "{continuation}{}",
                        colorize(text, codes, use_color)
                    ));
                }
            }
        }
    }
    lines
}

/// `x: found N …(s)` — only for failures the reference reports at load
/// time; runtime failures print no footer.
fn footer_line(errors: &[api::ErrorItem]) -> Option<String> {
    let compile_time = errors
        .iter()
        .any(|error| matches!(error.kind, "lex" | "parse" | "compile" | "type"));
    if !compile_time {
        return None;
    }
    let label = if errors.iter().all(|error| error.kind == "type") {
        "type error"
    } else {
        "error"
    };
    Some(format!("x: found {} {label}(s)", errors.len()))
}

/// Print `ErrorItem`s as reference-style blocks on stderr, then the footer.
///
/// `entry_path` is the entry file as invoked; `displays` maps import
/// basenames to their reference-style display paths (`cli.py`'s
/// `_display_name`: relative to the working directory when inside it).
fn print_errors(
    errors: &[api::ErrorItem],
    entry_path: &str,
    files: &[FilePair],
    displays: &[(String, String)],
    color_mode: &str,
) {
    if errors.is_empty() {
        return;
    }
    let use_color = should_use_color(color_mode);
    let entry_base = file_name(entry_path);
    let mut ordered: Vec<&api::ErrorItem> = errors.iter().collect();
    ordered.sort_by_key(|error| {
        (
            error.file.clone().unwrap_or_default(),
            error.line.unwrap_or(0),
            error.column.unwrap_or(0),
        )
    });
    for error in ordered {
        let source_name = error.file.as_deref().unwrap_or(entry_base.as_str());
        let display = if source_name == entry_base {
            display_name(entry_path)
        } else {
            displays
                .iter()
                .find(|(name, _)| name == source_name)
                .map_or_else(|| display_name(source_name), |(_, display)| display.clone())
        };
        let source = files
            .iter()
            .find(|(name, _)| name == source_name)
            .map(|(_, content)| content.clone())
            .or_else(|| std::fs::read_to_string(source_name).ok());
        let block = Block {
            severity: "error",
            message: &error.message,
            source: source.as_deref(),
            source_name: &display,
            line: error.line,
            column: error.column,
            end_line: error.end_line,
            end_column: error.end_column,
            notes: &error.notes,
            helps: &error.helps,
        };
        eprintln!("{}", render_block(&block, use_color));
    }
    if let Some(footer) = footer_line(errors) {
        eprintln!("{footer}");
    }
}

/// Reference `cli.py::_display_name`: show the path relative to the
/// working directory when it lives inside it, otherwise as an absolute
/// path (the loader resolves names before diagnostics see them).
fn display_name(source_name: &str) -> String {
    let Ok(cwd) = std::env::current_dir() else {
        return source_name.to_string();
    };
    let path = Path::new(source_name);
    let absolute = normalize_path(if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    });
    match absolute.strip_prefix(&cwd) {
        Ok(relative) => relative.display().to_string(),
        Err(_) => absolute.display().to_string(),
    }
}

/// Collapse `.` and `..` components lexically (no filesystem access).
fn normalize_path(path: PathBuf) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Shared gate for the one-file subcommands (`check`/`format`): `-h`
/// anywhere prints help, a missing source errors first, and every other
/// token is an argparse extra reported at the top level.
fn one_file(command: &str, argv: &[String], flags: &GlobalFlags) -> ExitCode {
    if argv.iter().any(|arg| arg == "-h" || arg == "--help") {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let path_index = argv
        .iter()
        .position(|arg| !arg.starts_with('-') || arg == "-");
    let Some(path_index) = path_index else {
        eprintln!(
            "{}\nx {command}: error: the following arguments are required: source",
            one_file_usage(command)
        );
        return ExitCode::from(2);
    };
    let mut extras: Vec<&str> = argv[..path_index].iter().map(String::as_str).collect();
    extras.extend(
        argv[path_index + 1..]
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    if !extras.is_empty() {
        eprintln!(
            "{MAIN_USAGE}\nx: error: unrecognized arguments: {}",
            extras.join(" ")
        );
        return ExitCode::from(2);
    }
    let source = argv[path_index].clone();
    with_config(flags, Some(&source), |loaded| {
        dispatch_source(command, &source, &[], false, loaded)
    })
}

/// Last path component (matches the reference's `Path(...).name`).
fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

const INIT_USAGE: &str = "\
usage: x init [name] [options]

Scaffold a self-contained X project: a named x.<project>.toml config, a
starter .x file, an `x` launcher, and a bundled copy of the X runtime.

Options:
  --directory <path>   Target directory (default: ./<name>)
  --here               Initialize in the current directory
  --entry <file>       Entry file name (default: main.x)
  --name <name>        Project name (skips the prompt)
  --strict             Enable strict typing
  --no-strict          Disable strict typing (default)
  --no-type-checker    Disable the pre-execution type checker
  --no-binary          Do not bundle the xrs runtime
  --yes, -y            Accept defaults without prompting
  --force              Overwrite files in a non-empty target
  -h, --help           Show this help
";

#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct InitOptions {
    name: Option<String>,
    directory: Option<PathBuf>,
    entry: Option<String>,
    strict: Option<bool>,
    type_checker: Option<bool>,
    bundle_runtime: Option<bool>,
    here: bool,
    yes: bool,
    force: bool,
}

struct InitFailure {
    message: String,
    usage: bool,
}

impl InitFailure {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            usage: true,
        }
    }

    fn fail(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            usage: false,
        }
    }
}

fn cmd_init(argv: &[String]) -> ExitCode {
    match run_init(argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            if failure.usage {
                eprintln!("{INIT_USAGE}\nx init: error: {}", failure.message);
                ExitCode::from(2)
            } else {
                eprintln!("x init: {}", failure.message);
                ExitCode::from(1)
            }
        }
    }
}

fn run_init(argv: &[String]) -> Result<(), InitFailure> {
    let mut options = InitOptions::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut index = 0;
    while index < argv.len() {
        let arg = &argv[index];
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag, Some(value)),
            None => (arg.as_str(), None),
        };
        match flag {
            "-h" | "--help" => {
                print!("{INIT_USAGE}");
                return Ok(());
            }
            "-y" | "--yes" => options.yes = true,
            "--force" => options.force = true,
            "--here" => options.here = true,
            "--strict" => options.strict = Some(true),
            "--no-strict" => options.strict = Some(false),
            "--type-checker" => options.type_checker = Some(true),
            "--no-type-checker" => options.type_checker = Some(false),
            "--bundle-binary" => options.bundle_runtime = Some(true),
            "--no-binary" => options.bundle_runtime = Some(false),
            "--name" => {
                options.name = Some(init_value(argv, &mut index, inline, "--name")?);
            }
            "--directory" | "--dir" => {
                let value = init_value(argv, &mut index, inline, flag)?;
                options.directory = Some(PathBuf::from(value));
            }
            "--entry" => {
                options.entry = Some(init_value(argv, &mut index, inline, "--entry")?);
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(InitFailure::usage(format!(
                    "unrecognized arguments: {other}"
                )));
            }
            _ => positionals.push(arg.clone()),
        }
        index += 1;
    }
    if positionals.len() > 1 {
        return Err(InitFailure::usage(format!(
            "unrecognized arguments: {}",
            positionals[1..].join(" ")
        )));
    }
    if options.name.is_none() {
        options.name = positionals.into_iter().next();
    }
    if options.name.as_deref() == Some(".") {
        options.name = None;
        options.here = true;
    }
    let interactive =
        !options.yes && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    create_project(options, interactive)
}

fn init_value(
    argv: &[String],
    index: &mut usize,
    inline: Option<&str>,
    flag: &str,
) -> Result<String, InitFailure> {
    if let Some(value) = inline {
        return Ok(value.to_string());
    }
    *index += 1;
    argv.get(*index)
        .cloned()
        .ok_or_else(|| InitFailure::usage(format!("argument {flag}: expected one argument")))
}

fn create_project(mut options: InitOptions, interactive: bool) -> Result<(), InitFailure> {
    let cwd = std::env::current_dir().map_err(|error| {
        InitFailure::fail(format!("cannot read the working directory: {error}"))
    })?;

    let mut name = options.name.take();
    if name.as_deref().is_none_or(|value| value.trim().is_empty()) {
        let default = if options.here {
            cwd.file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("x-app")
        } else if let Some(directory) = options.directory.as_deref() {
            directory
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("x-app")
        } else {
            "x-app"
        };
        name = Some(if interactive {
            ask("Project name", default)?
        } else {
            default.to_string()
        });
    }
    let name = sanitize_project_name(&name.unwrap_or_default());

    let entry = match options.entry.take() {
        Some(entry) => normalize_entry(&entry)?,
        None if interactive => normalize_entry(&ask("Entry file", "main.x")?)?,
        None => "main.x".to_string(),
    };

    let strict = match options.strict {
        Some(value) => value,
        None if interactive => ask_bool("Enable strict typing?", false)?,
        None => false,
    };
    let type_checker = match options.type_checker {
        Some(value) => value,
        None if interactive => ask_bool("Enable the type checker?", true)?,
        None => true,
    };
    let bundle = match options.bundle_runtime {
        Some(value) => value,
        None if interactive => ask_bool("Bundle the X runtime binary?", true)?,
        None => true,
    };

    let target = if options.here {
        cwd.clone()
    } else if let Some(directory) = options.directory.take() {
        if directory.is_absolute() {
            directory
        } else {
            cwd.join(directory)
        }
    } else {
        cwd.join(&name)
    };

    if target.exists() {
        let non_empty = fs::read_dir(&target)
            .map_err(|error| {
                InitFailure::fail(format!("cannot read '{}': {error}", target.display()))
            })?
            .next()
            .is_some();
        if non_empty && !options.force {
            return Err(InitFailure::fail(format!(
                "directory '{}' is not empty (pass --force to overwrite)",
                target.display()
            )));
        }
    } else {
        fs::create_dir_all(&target).map_err(|error| {
            InitFailure::fail(format!("cannot create '{}': {error}", target.display()))
        })?;
    }

    let config_name = format!("x.{name}.toml");
    let mut written = vec![config_name.clone(), entry.clone()];
    write_project_file(
        &target,
        &config_name,
        &init_config(&name, strict, type_checker),
        options.force,
    )?;
    write_project_file(&target, &entry, &init_entry(&name, strict), options.force)?;
    write_project_file(&target, "x", init_launcher(), options.force)?;
    write_project_file(
        &target,
        "README.md",
        &init_readme(&name, &config_name, &entry),
        options.force,
    )?;
    write_project_file(&target, ".gitignore", "/xrs\n/build/\n", options.force)?;
    written.push("x".to_string());
    written.push("README.md".to_string());
    written.push(".gitignore".to_string());
    #[cfg(unix)]
    {
        let launcher = target.join("x");
        let _ = fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755));
    }
    if bundle {
        if bundle_runtime(&target)? {
            written.push("xrs".to_string());
        } else {
            println!("note: runtime not bundled (run x init through the xrs binary)");
        }
    }

    println!("Created X project '{name}' in {}", target.display());
    for file in &written {
        println!("  {file}");
    }
    println!();
    println!("Run it with:");
    if options.here {
        println!("  ./x run {entry}");
    } else {
        println!("  cd {} && ./x run {entry}", target.display());
    }
    Ok(())
}

fn ask(label: &str, default: &str) -> Result<String, InitFailure> {
    eprint!("{label} [{default}]: ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let read = std::io::stdin()
        .read_line(&mut line)
        .map_err(|error| InitFailure::fail(format!("cannot read input: {error}")))?;
    if read == 0 {
        return Ok(default.to_string());
    }
    let answer = line.trim();
    if answer.is_empty() {
        Ok(default.to_string())
    } else {
        Ok(answer.to_string())
    }
}

fn ask_bool(label: &str, default: bool) -> Result<bool, InitFailure> {
    loop {
        let hint = if default { "Y/n" } else { "y/N" };
        eprint!("{label} [{hint}]: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let read = std::io::stdin()
            .read_line(&mut line)
            .map_err(|error| InitFailure::fail(format!("cannot read input: {error}")))?;
        if read == 0 {
            return Ok(default);
        }
        match line.trim().to_ascii_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => eprintln!("Please answer y or n."),
        }
    }
}

fn sanitize_project_name(raw: &str) -> String {
    let mut name = String::new();
    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            name.push(character);
        } else if character.is_whitespace() || character == '.' {
            name.push('-');
        }
    }
    let name = name.trim_matches('-');
    if name.is_empty() {
        "x-app".to_string()
    } else {
        name.to_string()
    }
}

fn normalize_entry(raw: &str) -> Result<String, InitFailure> {
    let name = raw.trim();
    if name.is_empty() {
        return Ok("main.x".to_string());
    }
    if name.contains('/') || name.contains('\\') {
        return Err(InitFailure::usage("entry file must be a plain file name"));
    }
    Ok(if name.ends_with(".x") {
        name.to_string()
    } else {
        format!("{name}.x")
    })
}

fn write_project_file(
    directory: &Path,
    name: &str,
    contents: &str,
    force: bool,
) -> Result<(), InitFailure> {
    let path = directory.join(name);
    if path.exists() && !force {
        return Err(InitFailure::fail(format!(
            "'{}' already exists (pass --force to overwrite)",
            path.display()
        )));
    }
    fs::write(&path, contents)
        .map_err(|error| InitFailure::fail(format!("cannot write '{}': {error}", path.display())))
}

fn bundle_runtime(directory: &Path) -> Result<bool, InitFailure> {
    let exe = std::env::current_exe().map_err(|error| {
        InitFailure::fail(format!("cannot locate the running xrs binary: {error}"))
    })?;
    let file_name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if !matches!(file_name, "xrs" | "xrs.exe") {
        return Ok(false);
    }
    let target = directory.join(if cfg!(windows) { "xrs.exe" } else { "xrs" });
    fs::copy(&exe, &target)
        .map_err(|error| InitFailure::fail(format!("cannot bundle the runtime: {error}")))?;
    #[cfg(unix)]
    {
        let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o755));
    }
    Ok(true)
}

fn init_config(name: &str, strict: bool, type_checker: bool) -> String {
    format!(
        r#"# Project: {name}
# Generated by `x init`. Discovery order: x.toml, then x.<project>.toml.

[cli]
default-command = "run"
color = "auto"

[features]
strict_typing = {strict}
type_checker = {type_checker}

[run]
args = []

[imports]
default = [
  "System.utils.Math",
  "System.utils.JSON",
  "System.io.Console",
  "System.io.FileSystem",
]
"#
    )
}

fn init_entry(name: &str, strict: bool) -> String {
    if strict {
        format!(
            r#"// {name} - created by `x init`.
void function main() {{
    let string greeting = "Hello from {name}!";
    print(greeting);
}}
"#
        )
    } else {
        format!(
            r#"// {name} - created by `x init`.
function main() {{
    print("Hello from {name}!");
}}
"#
        )
    }
}

const INIT_LAUNCHER: &str = r#"#!/bin/sh
# Run this project's bundled X runtime.
set -e
dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -x "$dir/xrs" ]; then
    exec "$dir/xrs" "$@"
fi
if command -v xrs >/dev/null 2>&1; then
    exec xrs "$@"
fi
echo "x: no X runtime found; bundle one with 'x init --force' or install xrs" >&2
exit 127
"#;

fn init_launcher() -> &'static str {
    INIT_LAUNCHER
}

fn init_readme(name: &str, config_name: &str, entry: &str) -> String {
    format!(
        r"# {name}

A self-contained X project created by `x init`.

## Run

```sh
./x run {entry}
```

## Layout

- `x` — the project-local launcher (a small shell script). It is only the
  entry point: it finds and executes the interpreter for you.
- `xrs` — the X interpreter binary that `./x` runs. `x init` bundles a copy
  so the project runs without a global install; if the file is absent (for
  example after `--no-binary`), `./x` falls back to an `xrs` on your `PATH`.
- `{config_name}` — project settings: default command, features, and the
  default import list.
- `{entry}` — the starter program.

Both `x` and `xrs` run the same compiler and VM; `x` is the convenient
project-level wrapper.
"
    )
}

#[cfg(test)]
mod cli_render_tests {
    use super::*;

    const RUNTIME_SOURCE: &str = "function main() {\n    print(undefinedName + 1);\n}\n";

    fn block<'a>(message: &'a str, source: Option<&'a str>) -> Block<'a> {
        Block {
            severity: "error",
            message,
            source,
            source_name: "prog.x",
            line: Some(2),
            column: Some(11),
            end_line: Some(2),
            end_column: Some(23),
            notes: &[],
            helps: &[],
        }
    }

    #[test]
    fn runtime_block_matches_reference_layout() {
        let rendered = render_block(
            &Block {
                message: "Name 'undefinedName' is not defined",
                ..block("", Some(RUNTIME_SOURCE))
            },
            false,
        );
        let expected = concat!(
            "error: Name 'undefinedName' is not defined\n",
            " --> prog.x:2:11\n",
            "  |\n",
            "2 |     print(undefinedName + 1);\n",
            "  |           ^^^^^^^^^^^^^ Name 'undefinedName' is not defined",
        );
        assert_eq!(rendered, expected);
    }

    #[test]
    fn point_span_draws_a_single_caret() {
        let source = "let x = 1\nlet y = 2\nlet z = ;\n";
        let rendered = render_block(
            &Block {
                message: "Unexpected token ';'; expected an expression",
                source: Some(source),
                line: Some(3),
                column: Some(9),
                end_line: Some(3),
                end_column: Some(9),
                ..block("", None)
            },
            false,
        );
        assert!(
            rendered.contains("3 | let z = ;\n  |         ^ Unexpected token"),
            "{rendered}"
        );
    }

    #[test]
    fn multiline_span_and_missing_source_degrade_gracefully() {
        // end on another line → no span, single caret.
        let source = "aaaa\nbbbb\n";
        let rendered = render_block(
            &Block {
                message: "boom",
                source: Some(source),
                line: Some(1),
                column: Some(2),
                end_line: Some(2),
                end_column: Some(3),
                ..block("", None)
            },
            false,
        );
        assert!(rendered.contains("1 | aaaa\n  |  ^ boom"), "{rendered}");

        // line past the end of the source → no snippet, hints only.
        let rendered = render_block(
            &Block {
                message: "boom",
                source: Some("only one line\n"),
                line: Some(9),
                column: Some(1),
                end_line: None,
                end_column: None,
                ..block("", None)
            },
            false,
        );
        assert!(!rendered.contains('|'), "{rendered}");
        assert!(rendered.contains(" --> prog.x:9:1"), "{rendered}");
    }

    #[test]
    fn color_mode_gates_ansi_escapes() {
        let base = block("boom", Some(RUNTIME_SOURCE));
        let plain = render_block(&base, false);
        assert!(!plain.contains('\x1b'), "{plain:?}");
        let colored = render_block(&base, true);
        assert!(colored.contains("\x1b[31m"), "{colored:?}");
        assert!(colored.contains("\x1b[34m"), "{colored:?}");
        assert!(colored.contains("\x1b[36m"), "{colored:?}");
    }

    #[test]
    fn footer_only_for_compile_time_errors() {
        let parse = api::ErrorItem {
            kind: "parse",
            message: "m".into(),
            line: Some(1),
            column: Some(1),
            file: None,
            notes: Vec::new(),
            helps: Vec::new(),
            end_line: None,
            end_column: None,
        };
        let runtime = api::ErrorItem {
            kind: "runtime",
            ..parse.clone()
        };
        let type_error = api::ErrorItem {
            kind: "type",
            ..parse.clone()
        };
        assert_eq!(
            footer_line(std::slice::from_ref(&parse)).as_deref(),
            Some("x: found 1 error(s)")
        );
        assert_eq!(
            footer_line(&[parse, type_error.clone()]).as_deref(),
            Some("x: found 2 error(s)")
        );
        assert_eq!(
            footer_line(std::slice::from_ref(&type_error)).as_deref(),
            Some("x: found 1 type error(s)")
        );
        assert_eq!(footer_line(std::slice::from_ref(&runtime)), None);
    }

    #[test]
    fn expand_tabs_walks_four_column_stops() {
        assert_eq!(expand_tabs("\ta"), "    a");
        assert_eq!(expand_tabs("ab\tc"), "ab  c");
        assert_eq!(expand_tabs("abcd\te"), "abcd    e");
    }

    #[test]
    fn color_flag_forms_are_extracted_and_validated() {
        let mut argv = vec![
            "--color".to_string(),
            "never".to_string(),
            "run".to_string(),
        ];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.color.as_deref(), Some("never"));
        assert_eq!(argv, vec!["run".to_string()]);

        let mut argv = vec!["check".to_string(), "--color=always".to_string()];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.color.as_deref(), Some("always"));
        assert_eq!(argv, vec!["check".to_string()]);

        let mut argv = vec!["run".to_string(), "--".to_string(), "--color".to_string()];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.color, None);
        assert_eq!(
            argv,
            vec!["run".to_string(), "--".to_string(), "--color".to_string()]
        );

        let mut argv = vec!["--color".to_string(), "pink".to_string()];
        assert!(extract_global_flags(&mut argv).is_err());
        let mut argv = vec!["--color".to_string()];
        assert!(extract_global_flags(&mut argv).is_err());
    }

    #[test]
    fn config_flag_forms_are_extracted() {
        let mut argv = vec![
            "--config".to_string(),
            "cfg/x.toml".to_string(),
            "check".to_string(),
        ];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.config_path.as_deref(), Some("cfg/x.toml"));
        assert!(!flags.no_config);
        assert_eq!(argv, vec!["check".to_string()]);

        let mut argv = vec![
            "--config=inline.toml".to_string(),
            "--no-config".to_string(),
            "version".to_string(),
        ];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.config_path.as_deref(), Some("inline.toml"));
        assert!(flags.no_config);
        assert_eq!(argv, vec!["version".to_string()]);

        let mut argv = vec!["--no-config=1".to_string()];
        assert!(extract_global_flags(&mut argv).is_err());

        let mut argv = vec!["run".to_string(), "--".to_string(), "--config".to_string()];
        let flags = extract_global_flags(&mut argv).unwrap();
        assert_eq!(flags.config_path, None);
        assert_eq!(
            argv,
            vec!["run".to_string(), "--".to_string(), "--config".to_string()]
        );
    }
}
