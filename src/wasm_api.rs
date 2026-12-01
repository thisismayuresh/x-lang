//! C-ABI surface for the browser playground (`docs-site/playground`).
//!
//! The JavaScript worker drives these exports:
//!
//! 1. [`xrs_reset`] clears the staged project.
//! 2. [`xrs_set_entry`] / [`xrs_add_file`] stage the editor's files.
//! 3. [`xrs_execute`] (run) or [`xrs_format`] returns a pointer to a JSON
//!    document; [`xrs_result_len`] reports its byte length. The buffer
//!    stays valid until the next execute/format call.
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

use crate::api::{self, FilePair};

/// The project staged between `xrs_add_file` calls and one execute.
#[derive(Default)]
struct Session {
    entry: Option<String>,
    files: Vec<FilePair>,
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

/// Run the staged project; returns a pointer to the result JSON (length
/// from [`xrs_result_len`]).
#[unsafe(no_mangle)]
pub extern "C" fn xrs_execute() -> *const u8 {
    let (entry, files) = SESSION.with(|session| {
        let session = session.borrow();
        (session.entry.clone(), session.files.clone())
    });
    let result = api::run_files(&files, entry.as_deref());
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
/// [`xrs_execute`] / [`xrs_format`].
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
