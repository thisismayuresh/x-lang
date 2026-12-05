//! End-to-end tests for the Rust LSP server (`x_lang::lsp`).
//!
//! Each test drives `serve()` with an in-memory byte stream: framed JSON-RPC
//! messages go in, framed responses/notifications come out — the same
//! protocol the VS Code extension speaks over stdio with `xlsp`.

use std::io::Cursor;

use x_lang::lsp::json::Json;
use x_lang::lsp::rpc;
use x_lang::lsp::server::serve;

fn frame(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// Run a full session: every message up front, every reply collected after.
fn session(bodies: &[String]) -> (Vec<Json>, i32) {
    let mut input = Vec::new();
    for body in bodies {
        input.extend(frame(body));
    }
    let mut output = Vec::new();
    let code = serve(Cursor::new(input), &mut output);
    let mut reader = Cursor::new(output);
    let mut messages = Vec::new();
    loop {
        match rpc::read_message(&mut reader) {
            Ok(Some(message)) => messages.push(message),
            Ok(None) => break,
            Err(error) => panic!("server wrote a bad frame: {error}"),
        }
    }
    (messages, code)
}

fn envelope(id: i32, method: &str, params: Json) -> String {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", Json::Num(f64::from(id))),
        ("method", Json::Str(method.into())),
        ("params", params),
    ])
    .write()
}

fn notification(method: &str, params: Json) -> String {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("method", Json::Str(method.into())),
        ("params", params),
    ])
    .write()
}

fn position(line: u32, character: u32) -> Json {
    Json::obj(vec![
        ("line", Json::Num(f64::from(line))),
        ("character", Json::Num(f64::from(character))),
    ])
}

fn open_params(uri: &str, text: &str) -> Json {
    Json::obj(vec![(
        "textDocument",
        Json::obj(vec![
            ("uri", Json::Str(uri.into())),
            ("languageId", Json::Str("x".into())),
            ("version", Json::Num(1.0)),
            ("text", Json::Str(text.into())),
        ]),
    )])
}

fn cursor_params(uri: &str, line: u32, character: u32) -> Json {
    Json::obj(vec![
        (
            "textDocument",
            Json::obj(vec![("uri", Json::Str(uri.into()))]),
        ),
        ("position", position(line, character)),
    ])
}

fn initialize() -> String {
    envelope(
        1,
        "initialize",
        Json::obj(vec![("initializationOptions", Json::obj(Vec::new()))]),
    )
}

fn responses(messages: &[Json]) -> Vec<&Json> {
    messages.iter().filter(|m| m.get("id").is_some()).collect()
}

fn notifications<'a>(messages: &'a [Json], method: &str) -> Vec<&'a Json> {
    messages
        .iter()
        .filter(|m| m.get_str("method") == Some(method))
        .collect()
}

fn diagnostics_of(message: &Json) -> &[Json] {
    message
        .get("params")
        .and_then(|params| params.get("diagnostics"))
        .and_then(Json::as_array)
        .unwrap_or(&[])
}

/// The little two-line document most feature tests share:
/// `counter` is declared on line 0 and used on line 1.
const FIXTURE: &str = "let counter = 0;\nprint(counter);\n";

const FIXTURE_URI: &str = "untitled:/fixture.x";

#[test]
fn initialize_advertises_the_full_capability_set() {
    let (messages, _) = session(&[initialize()]);
    let reply = responses(&messages)
        .pop()
        .expect("initialize must be answered");
    assert!(reply.get("result").is_some(), "no result: {reply:?}");
    let caps = reply
        .get("result")
        .and_then(|result| result.get("capabilities"))
        .expect("missing capabilities");
    for flag in [
        "hoverProvider",
        "definitionProvider",
        "referencesProvider",
        "documentFormattingProvider",
        "documentSymbolProvider",
    ] {
        assert!(
            caps.get(flag).is_some(),
            "initialize must advertise {flag}: {caps:?}"
        );
    }
    let sync = caps
        .get("textDocumentSync")
        .and_then(|sync| sync.get("change"))
        .and_then(Json::as_u32);
    assert_eq!(sync, Some(1), "full sync (kind 1) must be advertised");
}

#[test]
fn broken_source_publishes_diagnostics() {
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params("untitled:/broken.x", "let = ;"),
        ),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert_eq!(published.len(), 1, "didOpen must publish exactly once");
    let diagnostics = diagnostics_of(published[0]);
    assert!(
        !diagnostics.is_empty(),
        "a syntax error must produce at least one diagnostic"
    );
    let message = diagnostics[0].get_str("message").unwrap_or_default();
    assert!(!message.is_empty(), "diagnostic message must not be empty");
}

#[test]
fn clean_source_publishes_no_diagnostics() {
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params("untitled:/clean.x", "print(\"hi\");\n"),
        ),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert_eq!(published.len(), 1);
    assert!(
        diagnostics_of(published[0]).is_empty(),
        "clean source must publish zero diagnostics"
    );
}

#[test]
fn sample_x_opens_with_zero_diagnostics() {
    // The extension's showcase file must be valid, compiling X — a stale
    // sample would show red squiggles on the very first open.
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/vscode-xlang/sample.x"
    ))
    .expect("vscode-xlang/sample.x must be readable");
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params("file:///sample.x", &source),
        ),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert_eq!(published.len(), 1);
    let diagnostics = diagnostics_of(published[0]);
    assert!(
        diagnostics.is_empty(),
        "sample.x must open clean, got: {diagnostics:?}"
    );
}

#[test]
fn did_change_republishes_diagnostics() {
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(FIXTURE_URI, "print(1);\n"),
        ),
        notification(
            "textDocument/didChange",
            Json::obj(vec![
                (
                    "textDocument",
                    Json::obj(vec![("uri", Json::Str(FIXTURE_URI.into()))]),
                ),
                (
                    "contentChanges",
                    Json::Arr(vec![Json::obj(vec![(
                        "text",
                        Json::Str("let = ;\n".into()),
                    )])]),
                ),
            ]),
        ),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert_eq!(published.len(), 2, "open then change = two publishes");
    assert!(diagnostics_of(published[0]).is_empty(), "first was clean");
    assert!(
        !diagnostics_of(published[1]).is_empty(),
        "the broken edit must publish a diagnostic"
    );
}

#[test]
fn completion_offers_local_symbols_and_builtins() {
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, FIXTURE)),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(FIXTURE_URI, 0, 0),
        ),
    ]);
    let reply = responses(&messages).pop().expect("completion answer");
    let items = reply
        .get("result")
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert!(
        labels.contains(&"counter"),
        "local let must be offered: {labels:?}"
    );
    assert!(
        labels.contains(&"print"),
        "builtin print must be offered: {labels:?}"
    );
}

#[test]
fn member_completion_offers_the_receiver_type_members() {
    // Regression for the `line_prefix` tuple bug: after `p.` the reply
    // must be Point's fields, not the whole keyword catalog.
    let source = "class Point {\n    public int x = 0;\n    public int y = 0;\n}\nlet p = new Point();\np.\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, source)),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(FIXTURE_URI, 5, 2),
        ),
    ]);
    let reply = responses(&messages).pop().expect("completion answer");
    let items = reply
        .get("result")
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert!(labels.contains(&"x"), "field x must be offered: {labels:?}");
    assert!(labels.contains(&"y"), "field y must be offered: {labels:?}");
    assert!(
        !labels.contains(&"abstract"),
        "member completion must not fall back to keywords: {labels:?}"
    );
}

#[test]
fn import_completion_is_ranked_above_implements() {
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, "im\n")),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(FIXTURE_URI, 0, 2),
        ),
    ]);
    let reply = responses(&messages).pop().expect("completion answer");
    let items = reply
        .get("result")
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let import = items
        .iter()
        .find(|item| item.get_str("label") == Some("import"))
        .expect("import must be offered");
    assert_eq!(import.get_str("sortText"), Some("0import"));
    let ranked: Vec<&str> = items
        .iter()
        .filter(|item| {
            item.get_str("label")
                .is_some_and(|label| label.starts_with("im"))
        })
        .map(|item| {
            item.get_str("sortText")
                .unwrap_or_else(|| item.get_str("label").unwrap())
        })
        .collect();
    assert_eq!(ranked.first(), Some(&"0import"), "{ranked:?}");
}

#[test]
fn destructuring_completion_offers_object_literal_keys() {
    let source = "let person = { name: \"Ada\", age: 36 };\nlet {  } = person;\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, source)),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(FIXTURE_URI, 1, 6),
        ),
    ]);
    let reply = responses(&messages).pop().expect("completion answer");
    let items = reply
        .get("result")
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert_eq!(labels, vec!["name", "age"], "{labels:?}");
}

#[test]
fn destructuring_completion_offers_class_fields() {
    let source = "class Point {\n    public int x = 0;\n    public int y = 0;\n}\nlet p = new Point();\nlet {  } = p;\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, source)),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(FIXTURE_URI, 5, 6),
        ),
    ]);
    let reply = responses(&messages).pop().expect("completion answer");
    let items = reply
        .get("result")
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert_eq!(labels, vec!["x", "y"], "{labels:?}");
}

#[test]
fn hover_describes_the_symbol_under_the_cursor() {
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, FIXTURE)),
        // Inside `counter` on the use line:  p(0)r(1)i(2)n(3)t(4)((5)c(6)…
        envelope(2, "textDocument/hover", cursor_params(FIXTURE_URI, 1, 8)),
    ]);
    let reply = responses(&messages).pop().expect("hover answer");
    let contents = reply
        .get("result")
        .and_then(|result| result.get("contents"))
        .and_then(|contents| contents.get_str("value"))
        .unwrap_or_default();
    assert!(
        contents.contains("counter"),
        "hover must mention the symbol: {contents:?}"
    );
}

#[test]
fn definition_jumps_to_the_declaration() {
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, FIXTURE)),
        envelope(
            2,
            "textDocument/definition",
            cursor_params(FIXTURE_URI, 1, 8),
        ),
    ]);
    let reply = responses(&messages).pop().expect("definition answer");
    let locations = reply
        .get("result")
        .and_then(Json::as_array)
        .expect("definition locations");
    assert!(!locations.is_empty(), "definition must resolve");
    let start = locations[0]
        .get("range")
        .and_then(|range| range.get("start"))
        .and_then(|start| start.get("line"))
        .and_then(Json::as_u32);
    assert_eq!(start, Some(0), "counter is declared on line 0");
}

#[test]
fn references_finds_declaration_and_use() {
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, FIXTURE)),
        envelope(
            2,
            "textDocument/references",
            Json::obj(vec![
                (
                    "textDocument",
                    Json::obj(vec![("uri", Json::Str(FIXTURE_URI.into()))]),
                ),
                ("position", position(0, 6)),
                (
                    "context",
                    Json::obj(vec![("includeDeclaration", Json::Bool(true))]),
                ),
            ]),
        ),
    ]);
    let reply = responses(&messages).pop().expect("references answer");
    let locations = reply
        .get("result")
        .and_then(Json::as_array)
        .expect("reference locations");
    assert_eq!(
        locations.len(),
        2,
        "declaration + one use must both be listed: {locations:?}"
    );
}

#[test]
fn formatting_returns_a_single_full_document_edit() {
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(FIXTURE_URI, "let x=1;\n"),
        ),
        envelope(
            2,
            "textDocument/formatting",
            Json::obj(vec![
                (
                    "textDocument",
                    Json::obj(vec![("uri", Json::Str(FIXTURE_URI.into()))]),
                ),
                ("options", Json::obj(Vec::new())),
            ]),
        ),
    ]);
    let reply = responses(&messages).pop().expect("formatting answer");
    let edits = reply
        .get("result")
        .and_then(Json::as_array)
        .expect("edit array");
    assert_eq!(edits.len(), 1, "one full-document edit expected");
    let new_text = edits[0].get_str("newText").unwrap_or_default();
    assert!(
        new_text.contains("let x = 1"),
        "formatter must insert spaces around '=': {new_text:?}"
    );
}

#[test]
fn document_symbol_lists_top_level_declarations() {
    let source = "type Id = int;\nfunction main() {\n    let counter = 0;\n}\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(FIXTURE_URI, source)),
        envelope(
            2,
            "textDocument/documentSymbol",
            Json::obj(vec![(
                "textDocument",
                Json::obj(vec![("uri", Json::Str(FIXTURE_URI.into()))]),
            )]),
        ),
    ]);
    let reply = responses(&messages).pop().expect("documentSymbol answer");
    let symbols = reply
        .get("result")
        .and_then(Json::as_array)
        .expect("symbol array");
    let names: Vec<&str> = symbols
        .iter()
        .filter_map(|symbol| symbol.get_str("name"))
        .collect();
    assert!(
        names.contains(&"Id"),
        "type alias must be listed: {names:?}"
    );
    assert!(
        names.contains(&"main"),
        "function must be listed: {names:?}"
    );
}

#[test]
fn shutdown_then_exit_exits_zero() {
    let (messages, code) = session(&[
        initialize(),
        envelope(2, "shutdown", Json::Null),
        notification("exit", Json::Null),
    ]);
    assert_eq!(code, 0, "exit after shutdown must be 0");
    let shutdown = responses(&messages)
        .into_iter()
        .find(|reply| reply.get("id").and_then(Json::as_i64) == Some(2))
        .expect("shutdown must be answered");
    assert!(
        shutdown.get("result").is_some(),
        "shutdown result must be null, not an error: {shutdown:?}"
    );
}

#[test]
fn exit_without_shutdown_exits_one() {
    let (_, code) = session(&[initialize(), notification("exit", Json::Null)]);
    assert_eq!(code, 1, "exit without shutdown must be 1");
}

#[test]
fn end_of_stream_without_exit_exits_one() {
    let (_, code) = session(&[initialize()]);
    assert_eq!(code, 1, "EOF without shutdown must be 1");
}

// ── Rust parity with the former Python server.py ──────────────────────

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static WORKSPACE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A unique scratch directory for tests that need real sibling `.x` files.
fn workspace(label: &str) -> PathBuf {
    let serial = WORKSPACE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("xlsp-{label}-{}-{serial}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch workspace");
    dir
}

fn file_uri(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}

#[test]
fn code_action_provider_is_advertised() {
    let (messages, _) = session(&[initialize()]);
    let caps = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(|result| result.get("capabilities"))
        .expect("capabilities");
    assert_eq!(
        caps.get("codeActionProvider").and_then(Json::as_bool),
        Some(true),
        "quick fixes must be advertised: {caps:?}"
    );
}

#[test]
fn code_action_adds_the_import_from_a_diagnostic_help() {
    let uri = "file:///tmp/xlsp-code-action.x";
    let diagnostic = Json::obj(vec![
        (
            "range",
            Json::obj(vec![("start", position(0, 4)), ("end", position(0, 10))]),
        ),
        (
            "message",
            Json::Str("Name 'Gender' is not defined\n= help: add `import util.Gender`".into()),
        ),
    ]);
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(uri, "print(Gender.Male);\n"),
        ),
        envelope(
            2,
            "textDocument/codeAction",
            Json::obj(vec![
                (
                    "textDocument",
                    Json::obj(vec![("uri", Json::Str(uri.into()))]),
                ),
                ("range", Json::obj(Vec::new())),
                (
                    "context",
                    Json::obj(vec![("diagnostics", Json::Arr(vec![diagnostic.clone()]))]),
                ),
            ]),
        ),
    ]);
    let actions = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(Json::as_array)
        .expect("code action array");
    assert_eq!(actions.len(), 1, "one quick fix expected: {actions:?}");
    assert_eq!(
        actions[0].get_str("title"),
        Some("Add `import util.Gender`")
    );
    let edit = actions[0]
        .get("edit")
        .and_then(|edit| edit.get("changes"))
        .and_then(|changes| changes.get(uri))
        .and_then(Json::as_array)
        .and_then(|edits| edits.first())
        .expect("workspace edit");
    assert_eq!(edit.get_str("newText"), Some("import util.Gender\n"));
}

#[test]
fn auto_import_completion_adds_the_import_statement() {
    let dir = workspace("auto-import");
    std::fs::write(
        dir.join("utils.x"),
        "export string function greet(string name) {\n    return name;\n}\n",
    )
    .expect("write utils.x");
    let main = dir.join("main.x");
    let uri = file_uri(&main);
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(&uri, "let value = gre\n"),
        ),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(&uri, 0, "let value = gre".len() as u32),
        ),
    ]);
    let items = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let greet = items
        .iter()
        .find(|item| item.get_str("label") == Some("greet"))
        .unwrap_or_else(|| panic!("auto-import greet missing: {items:?}"));
    let edit = greet
        .get("additionalTextEdits")
        .and_then(Json::as_array)
        .and_then(|edits| edits.first())
        .expect("auto-import edit");
    assert_eq!(edit.get_str("newText"), Some("import utils.greet\n"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn import_completion_offers_local_exports() {
    let dir = workspace("import-export");
    std::fs::write(
        dir.join("utils.x"),
        "export string function greet(string name) {\n    return name;\n}\n",
    )
    .expect("write utils.x");
    let main = dir.join("main.x");
    let uri = file_uri(&main);
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(&uri, "import utils.\n")),
        envelope(
            2,
            "textDocument/completion",
            cursor_params(&uri, 0, "import utils.".len() as u32),
        ),
    ]);
    let items = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert!(
        labels.contains(&"utils.greet"),
        "local export must complete after `import utils.`: {labels:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn definition_crosses_one_direct_import() {
    let dir = workspace("definition");
    std::fs::write(dir.join("util.x"), "export enum Gender { Male, Female }\n")
        .expect("write util.x");
    let main = dir.join("main.x");
    let uri = file_uri(&main);
    let source = "import util.Gender\nlet g = Gender.Male;\nprint(g);\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(&uri, source)),
        envelope(2, "textDocument/definition", cursor_params(&uri, 1, 8)),
    ]);
    let locations = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(Json::as_array)
        .expect("definition locations");
    let target = locations
        .first()
        .and_then(|location| location.get_str("uri"))
        .expect("definition uri");
    assert!(
        target.ends_with("/util.x"),
        "definition must land in util.x, got {target}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn hover_describes_builtins() {
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(FIXTURE_URI, "print(1);\n"),
        ),
        envelope(2, "textDocument/hover", cursor_params(FIXTURE_URI, 0, 0)),
    ]);
    let value = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(|result| result.get("contents"))
        .and_then(|contents| contents.get_str("value"))
        .expect("hover contents");
    assert!(
        value.contains("Prints a value to stdout"),
        "builtin hover must describe print: {value:?}"
    );
}

#[test]
fn member_completion_follows_an_imported_class() {
    let dir = workspace("imported-members");
    std::fs::write(
        dir.join("util.x"),
        "export class Point {\n    public int x;\n    public int y;\n}\n",
    )
    .expect("write util.x");
    let main = dir.join("main.x");
    let uri = file_uri(&main);
    let source = "import util.Point\nlet p = new Point();\np.\n";
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(&uri, source)),
        envelope(2, "textDocument/completion", cursor_params(&uri, 2, 2)),
    ]);
    let labels: Vec<&str> = responses(&messages)
        .pop()
        .and_then(|reply| reply.get("result"))
        .and_then(|result| result.get("items"))
        .and_then(Json::as_array)
        .expect("completion list")
        .iter()
        .filter_map(|item| item.get_str("label"))
        .collect();
    assert!(
        labels.contains(&"x") && labels.contains(&"y"),
        "imported class members must complete: {labels:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
fn temp_project(name: &str, source: &str, config: &str) -> (std::path::PathBuf, String) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let directory = std::env::temp_dir().join(format!(
        "x-lsp-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&directory).expect("create temp project");
    std::fs::write(directory.join("x.toml"), config).expect("write x.toml");
    let file = directory.join("main.x");
    std::fs::write(&file, source).expect("write source");
    (directory, format!("file://{}", file.display()))
}

#[test]
fn x_toml_strict_typing_reaches_the_editor() {
    let (directory, uri) = temp_project(
        "strict",
        "function f(value) {\n  return value;\n}\n",
        "[features]\nstrict_typing = true\n",
    );
    let (messages, _) = session(&[
        initialize(),
        notification(
            "textDocument/didOpen",
            open_params(&uri, "function f(value) {\n  return value;\n}\n"),
        ),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert!(
        !diagnostics_of(published[0]).is_empty(),
        "x.toml strict_typing must produce diagnostics"
    );
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn explicit_editor_setting_overrides_x_toml() {
    let source = "let integer value = \"hi\";\n";
    let (directory, uri) = temp_project("override", source, "[features]\ntype_checker = false\n");
    let (messages, _) = session(&[
        envelope(
            1,
            "initialize",
            Json::obj(vec![(
                "initializationOptions",
                Json::obj(vec![("enableTypeChecking", Json::Bool(true))]),
            )]),
        ),
        notification("textDocument/didOpen", open_params(&uri, source)),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert!(
        !diagnostics_of(published[0]).is_empty(),
        "an explicit editor override must beat x.toml"
    );
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn x_toml_can_disable_type_checking() {
    let source = "let integer value = \"hi\";\n";
    let (directory, uri) = temp_project("disable", source, "[features]\ntype_checker = false\n");
    let (messages, _) = session(&[
        initialize(),
        notification("textDocument/didOpen", open_params(&uri, source)),
    ]);
    let published = notifications(&messages, "textDocument/publishDiagnostics");
    assert!(
        diagnostics_of(published[0]).is_empty(),
        "x.toml type_checker = false must silence type diagnostics"
    );
    let _ = std::fs::remove_dir_all(directory);
}
