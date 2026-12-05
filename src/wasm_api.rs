//! C-ABI surface for the browser playground (`docs-site/playground`).
//!
//! The JavaScript worker drives these exports:
//!
//! 1. [`xrs_reset`] clears the staged project.
//! 2. [`xrs_set_entry`] / [`xrs_add_file`] stage the editor's files.
//! 3. [`xrs_set_config`] stages the panel's `x.toml` text for the next
//!    execute (empty text restores the interpreter defaults).
//! 4. [`xrs_execute`] (run), [`xrs_check`] (parse only), or [`xrs_format`]
//!    returns a pointer to a JSON document; [`xrs_result_len`] reports its
//!    byte length. The buffer stays valid until the next execute/check/
//!    format/config call.
//!
//! Hosts copy strings in with [`xrs_alloc`] / [`xrs_dealloc`].
//!
//! Raw pointers appear only here, at the WASM boundary — the host cannot
//! pass Rust references into linear memory. Every read copies into owned
//! data immediately, so the rest of the crate stays free of `unsafe`.

// The module boundary is the one place raw pointers are unavoidable; see
// the module docs. Everything else in the crate denies `unsafe`.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::Path;

use crate::api::{self, ErrorItem, FilePair, RunResult};
use crate::config::{self, Config, ConfigError};

/// The project staged between `xrs_add_file` calls and one execute.
#[derive(Default)]
struct Session {
    entry: Option<String>,
    files: Vec<FilePair>,
    /// Parsed panel configuration; `None` means interpreter defaults.
    config: Option<Config>,
    /// Last `xrs_set_config` failure, reported by the next execute.
    config_error: Option<ConfigError>,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Copy `len` bytes starting at `pointer` into an owned string (invalid
/// UTF-8 is replaced, matching `String::from_utf8_lossy`).
///
/// # Safety
///
/// `pointer` must be valid for `len` bytes of linear memory, as handed
/// out by [`xrs_alloc`] (a null pointer or zero length reads as "").
unsafe fn take_string(pointer: *const u8, len: usize) -> String {
    if len == 0 || pointer.is_null() {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// Allocate `len` bytes of linear memory for the host to fill with
/// [`xrs_dealloc`]'s matching `len`. A zero-length allocation returns an
/// aligned dangling pointer that must not be dereferenced.
#[unsafe(no_mangle)]
pub extern "C" fn xrs_alloc(len: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len);
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

/// Free a buffer obtained from [`xrs_alloc`] (`len` must match the
/// allocation).
///
/// # Safety
///
/// `pointer`/`len` must come from one [`xrs_alloc`] call and be freed at
/// most once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrs_dealloc(pointer: *mut u8, len: usize) {
    if !pointer.is_null() {
        drop(unsafe { Vec::from_raw_parts(pointer, 0, len) });
    }
}

/// Drop the staged project (call before staging a new one).
///
/// The staged configuration is untouched: the host re-sends it with
/// [`xrs_set_config`] before every execute, so a run always sees the
/// panel's current `x.toml`.
#[unsafe(no_mangle)]
pub extern "C" fn xrs_reset() {
    SESSION.with(|session| *session.borrow_mut() = Session::default());
}

/// Stage the entry file name.
///
/// # Safety
///
/// `pointer`/`len` must describe a live buffer as in [`xrs_alloc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrs_set_entry(pointer: *const u8, len: usize) {
    let entry = unsafe { take_string(pointer, len) };
    SESSION.with(|session| session.borrow_mut().entry = Some(entry));
}

/// Append one `(name, content)` file to the staged project.
///
/// # Safety
///
/// Both pointer/len pairs must describe live buffers as in
/// [`xrs_alloc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrs_add_file(
    name_pointer: *const u8,
    name_len: usize,
    content_pointer: *const u8,
    content_len: usize,
) {
    let name = unsafe { take_string(name_pointer, name_len) };
    let content = unsafe { take_string(content_pointer, content_len) };
    SESSION.with(|session| session.borrow_mut().files.push((name, content)));
}

/// Stage the panel's `x.toml` text for the next [`xrs_execute`].
///
/// Empty (or whitespace-only) text clears the configuration back to the
/// interpreter defaults. The text is parsed and validated exactly like
/// the CLI's `x.toml` loader (`config::config_from_str`); a failure is
/// stored and reported by the next execute, and is also reflected in the
/// returned acknowledgement document:
///
/// * success — `{"ok":true}`
/// * failure — `{"ok":false,"message":"…","line":1,"column":6}`
///   (`line`/`column` are `null` when the failure has no location)
///
/// The pointer stays valid until the next store (`execute/format/set_config`)
/// and its length comes from [`xrs_result_len`].
///
/// # Safety
///
/// `pointer`/`len` must describe a live buffer as in [`xrs_alloc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrs_set_config(pointer: *const u8, len: usize) -> *const u8 {
    let text = unsafe { take_string(pointer, len) };
    let outcome = if text.trim().is_empty() {
        Ok(None)
    } else {
        match config::config_from_str(&text, Path::new("x.toml")) {
            Ok(config) => Ok(Some(config)),
            Err(error) => Err(error),
        }
    };
    let ack = SESSION.with(|session| {
        let mut session = session.borrow_mut();
        session.config = None;
        session.config_error = None;
        match outcome {
            Ok(config) => {
                session.config = config;
                "{\"ok\":true}".to_string()
            }
            Err(error) => {
                let mut json = String::from("{\"ok\":false,\"message\":");
                write_json_string(&mut json, &error.message);
                json.push_str(",\"line\":");
                write_json_opt_number(&mut json, error.line);
                json.push_str(",\"column\":");
                write_json_opt_number(&mut json, error.column);
                json.push('}');
                session.config_error = Some(error);
                json
            }
        }
    });
    store_result(&ack)
}

/// Run the staged project; returns a pointer to the result JSON (length
/// from [`xrs_result_len`]).
///
/// With a staged configuration the run seeds the program's `args` global
/// from `[run].args` (like the CLI's `x run`) and enforces disabled
/// `[features]` gates at parse time; a stored configuration failure is
/// reported instead of running.
#[unsafe(no_mangle)]
pub extern "C" fn xrs_execute() -> *const u8 {
    let (entry, files, config, config_error) = SESSION.with(|session| {
        let session = session.borrow();
        (
            session.entry.clone(),
            session.files.clone(),
            session.config.clone(),
            session.config_error.clone(),
        )
    });
    let result = if let Some(error) = config_error {
        config_error_result(&error)
    } else if let Some(config) = config {
        api::run_files_with_config(
            &files,
            entry.as_deref(),
            &config.run_arguments,
            false,
            Some(&config),
        )
    } else {
        api::run_files(&files, entry.as_deref())
    };
    store_result(&api::run_result_json(&result))
}

/// Lex and parse the staged project without running it; returns the same
/// result JSON shape as [`xrs_execute`] (length from [`xrs_result_len`]).
#[unsafe(no_mangle)]
pub extern "C" fn xrs_check() -> *const u8 {
    let (entry, files, config, config_error) = SESSION.with(|session| {
        let session = session.borrow();
        (
            session.entry.clone(),
            session.files.clone(),
            session.config.clone(),
            session.config_error.clone(),
        )
    });
    let result = if let Some(error) = config_error {
        config_error_result(&error)
    } else if let Some(config) = config {
        api::check_files_with_config(&files, entry.as_deref(), Some(&config))
    } else {
        api::check_files(&files, entry.as_deref())
    };
    store_result(&api::run_result_json(&result))
}

/// Format the source at `pointer`/`len`; returns a pointer to the result
/// JSON (length from [`xrs_result_len`]).
///
/// # Safety
///
/// `pointer`/`len` must describe a live buffer as in [`xrs_alloc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xrs_format(pointer: *const u8, len: usize) -> *const u8 {
    let source = unsafe { take_string(pointer, len) };
    let result = api::format_source(&source, "main.x");
    store_result(&api::format_result_json(&result))
}

/// Byte length of the JSON buffer most recently returned by
/// [`xrs_execute`] / [`xrs_check`] / [`xrs_format`] / [`xrs_set_config`].
#[unsafe(no_mangle)]
pub extern "C" fn xrs_result_len() -> usize {
    RESULT.with(|result| result.borrow().len())
}

/// Publish `json` and hand back a pointer that stays valid until the
/// next store.
fn store_result(json: &str) -> *const u8 {
    RESULT.with(|cell| {
        let mut buffer = cell.borrow_mut();
        buffer.clear();
        buffer.extend_from_slice(json.as_bytes());
        buffer.as_ptr()
    })
}

/// A configuration failure as the run result the worker would have
/// gotten: one `parse`-kind error pointing at `x.toml`, matching the
/// CLI's config-error block (which also prints before exit 2).
fn config_error_result(error: &ConfigError) -> RunResult {
    RunResult {
        ok: false,
        output: Vec::new(),
        errors: vec![ErrorItem {
            kind: "parse",
            message: error.message.clone(),
            line: error
                .line
                .and_then(|line| u32::try_from(line).ok())
                .filter(|line| *line > 0),
            column: error
                .column
                .and_then(|column| u32::try_from(column).ok())
                .filter(|column| *column > 0),
            file: Some("x.toml".to_string()),
            notes: Vec::new(),
            helps: Vec::new(),
            end_line: None,
            end_column: None,
        }],
        exit_code: None,
    }
}

/// Minimal JSON string encoder for the `xrs_set_config` acknowledgement
/// (the host reads it before any execute overwrites the buffer).
fn write_json_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if (character as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", character as u32);
            }
            character => out.push(character),
        }
    }
    out.push('"');
}

/// `null` for `None`, otherwise the number.
fn write_json_opt_number(out: &mut String, value: Option<usize>) {
    match value {
        Some(value) => out.push_str(&value.to_string()),
        None => out.push_str("null"),
    }
}
