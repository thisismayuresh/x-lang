//! The JSON-RPC dispatch loop and the LSP method handlers.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::Path;

use super::analysis::{self, Analysis, LineMap, Settings, SymKind, Symbol};
use super::catalog::{self, CatItem};
use super::json::Json;
use super::rpc;

/// Run the server over `reader`/`writer` until `exit` or end of stream.
/// Returns the process exit code the LSP spec prescribes (0 after a
/// `shutdown`, 1 otherwise).
pub fn serve<R: BufRead, W: Write>(reader: R, writer: W) -> i32 {
    let mut server = Server {
        writer,
        documents: HashMap::new(),
        settings: Settings::default(),
        shutdown_requested: false,
    };
    server.run(reader)
}

/// What one handled message asks the loop to do.
enum Outcome {
    /// Write this response (a request carried an `id`).
    Respond(Json),
    /// Write nothing (notification, or a handled response).
    Nothing,
    /// Stop the loop with this exit code (`exit` notification).
    Exit(i32),
}

struct Server<W: Write> {
    writer: W,
    /// Open documents: `uri` → full text.
    documents: HashMap<String, String>,
    settings: Settings,
    shutdown_requested: bool,
}

impl<W: Write> Server<W> {
    fn run<R: BufRead>(&mut self, mut reader: R) -> i32 {
        loop {
            let message = match rpc::read_message(&mut reader) {
                Ok(Some(message)) => message,
                Ok(None) => {
                    return i32::from(!self.shutdown_requested);
                }
                Err(error) => {
                    eprintln!("xlsp: framing error: {error}");
                    return 1;
                }
            };
            let outcome = match (message.get("id"), message.get_str("method")) {
                (Some(id), Some(method)) => {
                    let params = message.get("params").cloned().unwrap_or(Json::Null);
                    self.dispatch(method, &params, Some(id))
                }
                (None, Some(method)) => {
                    let params = message.get("params").cloned().unwrap_or(Json::Null);
                    self.dispatch(method, &params, None)
                }
                // A response to a server→client request: we send none.
                _ => continue,
            };
            match outcome {
                Outcome::Respond(response) => {
                    if let Err(error) = rpc::write_message(&mut self.writer, &response) {
                        eprintln!("xlsp: write failed: {error}");
                        return 1;
                    }
                }
                Outcome::Nothing => {}
                Outcome::Exit(code) => return code,
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn dispatch(&mut self, method: &str, params: &Json, id: Option<&Json>) -> Outcome {
        // Requests get an envelope; notifications are fire-and-forget.
        let respond = |result: Json| match id.cloned() {
            Some(id) => Outcome::Respond(ok(id, result)),
            None => Outcome::Nothing,
        };
        let respond_error = |code: i32, message: &str| match id.cloned() {
            Some(id) => Outcome::Respond(error(id, code, message)),
            None => Outcome::Nothing,
        };

        match method {
            "initialize" => {
                if let Some(options) = params.get("initializationOptions") {
                    self.apply_settings(options);
                }
                respond(initialize_result())
            }
            "initialized" | "workspace/didChangeWorkspaceFolders" => Outcome::Nothing,
            "shutdown" => {
                self.shutdown_requested = true;
                respond(Json::Null)
            }
            "exit" => Outcome::Exit(i32::from(!self.shutdown_requested)),
            "textDocument/didOpen" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|document| document.get_str("uri"))
                {
                    let text = params
                        .get("textDocument")
                        .and_then(|document| document.get_str("text"))
                        .unwrap_or_default()
                        .to_string();
                    self.documents.insert(uri.to_string(), text);
                    self.publish(uri);
                }
                Outcome::Nothing
            }
            "textDocument/didChange" => {
                let uri = params
                    .get("textDocument")
                    .and_then(|document| document.get_str("uri"));
                // Full sync: the last change carries the whole text.
                let text = params
                    .get("contentChanges")
                    .and_then(Json::as_array)
                    .and_then(|changes| changes.last())
                    .and_then(|change| change.get_str("text"))
                    .map(str::to_string);
                if let (Some(uri), Some(text)) = (uri, text) {
                    self.documents.insert(uri.to_string(), text);
                    self.publish(uri);
                }
                Outcome::Nothing
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|document| document.get_str("uri"))
                {
                    self.documents.remove(uri);
                    self.publish_diagnostics(uri, &[]);
                }
                Outcome::Nothing
            }
            "textDocument/didSave" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|document| document.get_str("uri"))
                {
                    self.publish(uri);
                }
                Outcome::Nothing
            }
            "workspace/didChangeConfiguration" => {
                if let Some(settings) = params.get("settings") {
                    self.apply_settings(settings);
                }
                let uris: Vec<String> = self.documents.keys().cloned().collect();
                for uri in &uris {
                    self.publish(uri);
                }
                Outcome::Nothing
            }
            "workspace/didChangeWatchedFiles" => {
                let uris: Vec<String> = self.documents.keys().cloned().collect();
                for uri in &uris {
                    self.publish(uri);
                }
                Outcome::Nothing
            }
            "textDocument/completion" => respond(self.completion(params)),
            "textDocument/hover" => respond(self.hover(params)),
            "textDocument/definition" => respond(self.definition(params)),
            "textDocument/references" => respond(self.references(params)),
            "textDocument/formatting" => respond(self.formatting(params)),
            "textDocument/documentSymbol" => respond(self.document_symbol(params)),
            "workspace/symbol" | "textDocument/codeAction" => {
                respond(Json::Arr(Vec::new()))
            }
            other if id.is_some() => {
                respond_error(-32601, &format!("Method not found: {other}"))
            }
            _ => Outcome::Nothing,
        }
    }

    fn apply_settings(&mut self, settings: &Json) {
        // The extension sends `{enableTypeChecking, strictTyping}` flat;
        // also accept a nested `{xlang: {...}}` wrapper.
        let inner = settings.get("xlang").unwrap_or(settings);
        if let Some(value) = inner.get("enableTypeChecking").and_then(Json::as_bool) {
            self.settings.enable_type_checking = value;
        }
        if let Some(value) = inner.get("strictTyping").and_then(Json::as_bool) {
            self.settings.strict_typing = value;
        }
    }

    fn publish(&mut self, uri: &str) {
        let Some(text) = self.documents.get(uri).cloned() else {
            return;
        };
        let analysis = analysis::analyze(&text, &source_name(uri), self.settings);
        self.publish_diagnostics(uri, &analysis.diagnostics);
    }

    fn publish_diagnostics(&mut self, uri: &str, diagnostics: &[analysis::Diag]) {
        let items = diagnostics
            .iter()
            .map(diagnostic_json)
            .collect::<Vec<_>>();
        let message = Json::obj(vec![
            ("jsonrpc", Json::Str("2.0".into())),
            (
                "method",
                Json::Str("textDocument/publishDiagnostics".into()),
            ),
            (
                "params",
                Json::obj(vec![
                    ("uri", Json::Str(uri.to_string())),
                    ("diagnostics", Json::Arr(items)),
                ]),
            ),
        ]);
        if let Err(error) = rpc::write_message(&mut self.writer, &message) {
            eprintln!("xlsp: write failed: {error}");
        }
    }

    /// Load a document's current analysis for a request.
    fn analyze_at(&self, params: &Json) -> Option<(String, String, Analysis, u32, u32)> {
        let uri = params
            .get("textDocument")
            .and_then(|document| document.get_str("uri"))?
            .to_string();
        let text = self.documents.get(&uri)?.clone();
        let position = params.get("position")?;
        let line = position.get("line").and_then(Json::as_u32)?;
        let character = position.get("character").and_then(Json::as_u32)?;
        let analysis = analysis::analyze(&text, &source_name(&uri), self.settings);
        Some((uri, text, analysis, line, character))
    }

    fn completion(&self, params: &Json) -> Json {
        let Some((uri, _text, analysis, line, character)) = self.analyze_at(params) else {
            return completion_list(Vec::new());
        };
        let prefix = analysis::line_prefix(&analysis.map, line, character);

        if let Some(items) = import_completions(&uri, &analysis.map, line, &prefix) {
            return completion_list(items);
        }

        if let Some(items) = destructuring_completions(&analysis, line, character) {
            return completion_list(items);
        }

        if let Some(receiver) = receiver_before_dot(&prefix) {
            return completion_list(member_completions(
                &receiver,
                &analysis,
                line,
                character,
            ));
        }

        completion_list(general_completions(&analysis, trailing_word(&prefix)))
    }

    fn hover(&self, params: &Json) -> Json {
        let Some((_, _, analysis, line, character)) = self.analyze_at(params) else {
            return Json::Null;
        };
        let Some((word, start, end)) = analysis::word_at(&analysis.map, line, character) else {
            return Json::Null;
        };
        let Some(symbol) = pick_symbol(&analysis.symbols, &word, line, character) else {
            return Json::Null;
        };
        Json::obj(vec![
            (
                "contents",
                Json::obj(vec![
                    ("kind", Json::Str("markdown".into())),
                    (
                        "value",
                        Json::Str(format!("```x\n{}\n```", symbol.detail)),
                    ),
                ]),
            ),
            ("range", range_json(start, end)),
        ])
    }

    fn definition(&self, params: &Json) -> Json {
        let Some((uri, _, analysis, line, character)) = self.analyze_at(params) else {
            return Json::Null;
        };
        let Some((word, _, _)) = analysis::word_at(&analysis.map, line, character) else {
            return Json::Null;
        };
        let Some(symbol) = pick_symbol(&analysis.symbols, &word, line, character) else {
            return Json::Null;
        };
        let (start, end) = span_range(&analysis.map, symbol.name_span);
        Json::Arr(vec![Json::obj(vec![
            ("uri", Json::Str(uri)),
            ("range", range_json(start, end)),
        ])])
    }

    fn references(&self, params: &Json) -> Json {
        let Some((uri, _, analysis, line, character)) = self.analyze_at(params) else {
            return Json::Arr(Vec::new());
        };
        let include_declaration = params
            .get("context")
            .and_then(|context| context.get("includeDeclaration"))
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let Some((word, _, _)) = analysis::word_at(&analysis.map, line, character) else {
            return Json::Arr(Vec::new());
        };
        let declarations: Vec<((u32, u32), (u32, u32))> = if include_declaration {
            Vec::new()
        } else {
            analysis
                .symbols
                .iter()
                .filter(|symbol| symbol.name == word)
                .map(|symbol| span_range(&analysis.map, symbol.name_span))
                .collect()
        };
        let locations = analysis
            .tokens
            .iter()
            .filter(|token| token.value == word)
            .map(|token| {
                let start = analysis.map.to_lsp(token.line, token.column);
                let end = analysis
                    .map
                    .to_lsp(token.line, token.column + word.chars().count() as u32);
                (start, end)
            })
            .filter(|range| include_declaration || !declarations.contains(range))
            .map(|(start, end)| {
                Json::obj(vec![
                    ("uri", Json::Str(uri.clone())),
                    ("range", range_json(start, end)),
                ])
            })
            .collect::<Vec<_>>();
        Json::Arr(locations)
    }

    fn formatting(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|document| document.get_str("uri"))
        else {
            return Json::Null;
        };
        let Some(text) = self.documents.get(uri) else {
            return Json::Null;
        };
        match crate::formatter::format_source(text, Some(&source_name(uri))) {
            Ok(formatted) if formatted == *text => Json::Arr(Vec::new()),
            Ok(formatted) => {
                let (start, end) = self
                    .documents
                    .get(uri)
                    .map_or(((0, 0), (0, 0)), |source| {
                        LineMap::new(source).full_range()
                    });
                Json::Arr(vec![Json::obj(vec![
                    ("range", range_json(start, end)),
                    ("newText", Json::Str(formatted)),
                ])])
            }
            // Broken source cannot be reformatted; the diagnostics already
            // explain why — answer with no edits instead of an error.
            Err(_) => Json::Null,
        }
    }

    fn document_symbol(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|document| document.get_str("uri"))
        else {
            return Json::Arr(Vec::new());
        };
        let Some(text) = self.documents.get(uri) else {
            return Json::Arr(Vec::new());
        };
        let analysis = analysis::analyze(text, &source_name(uri), self.settings);
        let items = analysis
            .symbols
            .iter()
            .filter(|symbol| {
                !matches!(symbol.kind, SymKind::Parameter | SymKind::Import)
            })
            .map(|symbol| {
                let (start, end) = span_range(&analysis.map, symbol.span);
                let (name_start, name_end) = span_range(&analysis.map, symbol.name_span);
                Json::obj(vec![
                    ("name", Json::Str(symbol.name.clone())),
                    ("detail", Json::Str(symbol.detail.clone())),
                    ("kind", Json::Num(f64::from(symbol_kind(symbol.kind)))),
                    ("range", range_json(start, end)),
                    (
                        "selectionRange",
                        range_json(name_start, name_end.max((name_start.0, name_start.1 + 1))),
                    ),
                ])
            })
            .collect::<Vec<_>>();
        Json::Arr(items)
    }
}

// ── message helpers ────────────────────────────────────────────────────

fn ok(id: Json, result: Json) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", id),
        ("result", result),
    ])
}

fn error(id: Json, code: i32, message: &str) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::Num(f64::from(code))),
                ("message", Json::Str(message.to_string())),
            ]),
        ),
    ])
}

fn initialize_result() -> Json {
    Json::obj(vec![
        (
            "capabilities",
            Json::obj(vec![
                ("positionEncoding", Json::Str("utf-16".into())),
                (
                    "textDocumentSync",
                    Json::obj(vec![
                        ("openClose", Json::Bool(true)),
                        // TextDocumentSyncKind.Full — the client replaces
                        // the whole buffer on every change.
                        ("change", Json::Num(1.0)),
                        ("save", Json::obj(Vec::new())),
                    ]),
                ),
                (
                    "completionProvider",
                    Json::obj(vec![
                        (
                            "triggerCharacters",
                            Json::Arr(vec![Json::Str(".".into())]),
                        ),
                        ("resolveProvider", Json::Bool(false)),
                    ]),
                ),
                ("hoverProvider", Json::Bool(true)),
                ("definitionProvider", Json::Bool(true)),
                ("referencesProvider", Json::Bool(true)),
                ("documentFormattingProvider", Json::Bool(true)),
                ("documentSymbolProvider", Json::Bool(true)),
            ]),
        ),
        (
            "serverInfo",
            Json::obj(vec![
                ("name", Json::Str("xlsp".into())),
                ("version", Json::Str(env!("CARGO_PKG_VERSION").into())),
            ]),
        ),
    ])
}

fn position_json((line, character): (u32, u32)) -> Json {
    Json::obj(vec![
        ("line", Json::Num(f64::from(line))),
        ("character", Json::Num(f64::from(character))),
    ])
}

fn range_json(start: (u32, u32), end: (u32, u32)) -> Json {
    Json::obj(vec![
        ("start", position_json(start)),
        ("end", position_json(end)),
    ])
}

fn diagnostic_json(diagnostic: &analysis::Diag) -> Json {
    Json::obj(vec![
        ("range", range_json(diagnostic.start, diagnostic.end)),
        ("severity", Json::Num(f64::from(diagnostic.severity))),
        ("message", Json::Str(diagnostic.message.clone())),
        ("source", Json::Str("xlsp".into())),
    ])
}

fn completion_list(items: Vec<Json>) -> Json {
    Json::obj(vec![
        ("isIncomplete", Json::Bool(false)),
        ("items", Json::Arr(items)),
    ])
}

fn span_range(map: &LineMap, span: crate::diagnostics::Span) -> ((u32, u32), (u32, u32)) {
    let start = if span.start.line == 0 {
        (0, 0)
    } else {
        map.to_lsp(span.start.line, span.start.column)
    };
    let end = if span.end.line == 0 || span.end.column == 0 {
        (start.0, start.1 + 1)
    } else {
        map.to_lsp(span.end.line, span.end.column + 1)
    };
    (start, end.max((start.0, start.1 + 1)))
}

/// The file name diagnostics should carry (the URI path's basename).
fn source_name(uri: &str) -> String {
    let path = uri
        .split_once("://")
        .map_or(uri, |(_, path)| path);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let decoded = percent_decode(path);
    Path::new(&decoded)
        .file_name()
        .map_or_else(|| decoded.clone(), |name| name.to_string_lossy().into_owned())
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = &text[index + 1..index + 3];
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ── symbol lookup ──────────────────────────────────────────────────────

/// Choose the declaration to jump to / describe: one whose name sits
/// under the cursor, else the innermost declaration containing the
/// position, else the last declaration starting before it.
fn pick_symbol<'a>(
    symbols: &'a [Symbol],
    word: &str,
    line: u32,
    character: u32,
) -> Option<&'a Symbol> {
    let candidates: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| symbol.name == word)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    // Cursor on the declaration's own name.
    for symbol in &candidates {
        let (start, end) = name_span_lsp(symbol);
        if start.0 == line && start.1 <= character && character < end.1.max(start.1 + 1) {
            return Some(symbol);
        }
    }
    // Cursor inside the declaration body (e.g. a name used in its scope).
    for symbol in &candidates {
        let (start, end) = span_range_approx(symbol);
        if contains(start, end, line, character) {
            return Some(symbol);
        }
    }
    // Last declaration that begins at or before the cursor.
    let mut best: Option<&Symbol> = None;
    for symbol in &candidates {
        let starts_before = symbol.span.start.line < line
            || (symbol.span.start.line == line && symbol.span.start.column <= character + 1);
        if starts_before {
            best = Some(symbol);
        }
    }
    best.or_else(|| candidates.first().copied())
}

fn name_span_lsp(symbol: &Symbol) -> ((u32, u32), (u32, u32)) {
    (
        (
            symbol.name_span.start.line.saturating_sub(1),
            symbol.name_span.start.column.saturating_sub(1),
        ),
        (
            symbol.name_span.end.line.saturating_sub(1),
            symbol.name_span.end.column,
        ),
    )
}

fn span_range_approx(symbol: &Symbol) -> ((u32, u32), (u32, u32)) {
    (
        (
            symbol.span.start.line.saturating_sub(1),
            symbol.span.start.column.saturating_sub(1),
        ),
        (
            symbol.span.end.line.saturating_sub(1),
            symbol.span.end.column,
        ),
    )
}

fn contains(start: (u32, u32), end: (u32, u32), line: u32, character: u32) -> bool {
    let after_start = line > start.0 || (line == start.0 && character >= start.1);
    let before_end = line < end.0 || (line == end.0 && character <= end.1);
    after_start && before_end
}

// ── completions ────────────────────────────────────────────────────────

fn cat_item_json(item: &CatItem) -> Json {
    cat_item_json_ranked(item, None)
}

fn cat_item_json_ranked(item: &CatItem, sort_text: Option<&str>) -> Json {
    let mut pairs = vec![
        ("label", Json::Str(item.label.to_string())),
        ("kind", Json::Num(f64::from(item.kind))),
        ("detail", Json::Str(item.detail.to_string())),
    ];
    if let Some(snippet) = item.snippet {
        pairs.push(("insertText", Json::Str(snippet.to_string())));
        pairs.push(("insertTextFormat", Json::Num(2.0)));
    }
    if let Some(sort_text) = sort_text {
        pairs.push(("sortText", Json::Str(sort_text.to_string())));
    }
    Json::obj(pairs)
}

fn symbol_item_json(symbol: &Symbol) -> Json {
    Json::obj(vec![
        ("label", Json::Str(symbol.name.clone())),
        ("kind", Json::Num(f64::from(completion_kind(symbol.kind)))),
        ("detail", Json::Str(symbol.detail.clone())),
    ])
}

const fn completion_kind(kind: SymKind) -> u8 {
    match kind {
        SymKind::Variable | SymKind::Parameter => 6,  // Variable
        SymKind::Function => 3,                       // Function
        SymKind::Class => 7,                          // Class
        SymKind::Interface => 8,                      // Interface
        SymKind::Enum => 13,                          // Enum
        SymKind::EnumMember => 20,                    // EnumMember
        SymKind::TypeAlias => 25,                     // TypeParameter
        SymKind::Namespace | SymKind::Import => 9,    // Module
        SymKind::Field => 5,                          // Field
        SymKind::Method => 2,                         // Method
    }
}

const fn symbol_kind(kind: SymKind) -> u8 {
    match kind {
        SymKind::Variable | SymKind::Parameter => 13, // Variable
        SymKind::Function => 12,                      // Function
        SymKind::Class => 5,                          // Class
        SymKind::Interface => 11,                     // Interface
        SymKind::Enum => 10,                          // Enum
        SymKind::EnumMember => 22,                    // EnumMember
        SymKind::TypeAlias => 26,                     // TypeParameter
        SymKind::Namespace => 3,                      // Namespace
        SymKind::Import => 9,                         // Module
        SymKind::Field => 8,                          // Field
        SymKind::Method => 6,                         // Method
    }
}

/// The identifier ending `prefix` (`imp` in `  imp`), case preserved.
fn trailing_word(prefix: &str) -> &str {
    let start = prefix
        .char_indices()
        .rev()
        .take_while(|(_, ch)| ch.is_alphanumeric() || *ch == '_')
        .last()
        .map_or(prefix.len(), |(index, _)| index);
    &prefix[start..]
}

/// Keywords, types, builtins, classes, snippets, and every declared name.
fn general_completions(analysis: &Analysis, word: &str) -> Vec<Json> {
    let mut items: Vec<Json> = analysis.symbols.iter().map(symbol_item_json).collect();
    let mut seen: Vec<String> = analysis
        .symbols
        .iter()
        .map(|symbol| symbol.name.clone())
        .collect();
    for group in [
        catalog::KEYWORDS,
        catalog::TYPES,
        catalog::BUILTINS,
        catalog::CLASSES,
        catalog::SNIPPETS,
    ] {
        for item in group {
            if seen.iter().any(|label| label == item.label) {
                continue;
            }
            seen.push(item.label.to_string());
            // `imp` is far more often `import` than `implements`; pin it
            // above the alphabetically earlier keyword.
            let sort_text = (item.label == "import"
                && word.chars().count() >= 2
                && "import".starts_with(&word.to_ascii_lowercase()))
            .then_some("0import");
            items.push(cat_item_json_ranked(item, sort_text));
        }
    }
    items
}

/// The dotted receiver immediately before the cursor, when the cursor
/// sits right after a `.` (`repo.items.` → `repo.items`).
fn receiver_before_dot(prefix: &str) -> Option<String> {
    let trimmed = prefix.trim_end();
    if !trimmed.ends_with('.') {
        return None;
    }
    let head = &trimmed[..trimmed.len() - 1];
    let receiver: String = head
        .chars()
        .rev()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if receiver.is_empty()
        || receiver.starts_with('.')
        || receiver.ends_with('.')
        || receiver.contains("..")
    {
        return None;
    }
    // `import x.` is a path, not a receiver — handled by import rules.
    if prefix.trim_start().starts_with("import ") {
        return None;
    }
    Some(receiver)
}

/// Field/key suggestions while typing an object destructuring pattern:
/// `let { | } = person;` and `({ | } = person);`. `None` when the cursor
/// is not inside such a pattern.
fn destructuring_completions(
    analysis: &Analysis,
    line: u32,
    character: u32,
) -> Option<Vec<Json>> {
    let (target, used) = destructuring_context(&analysis.map, line, character)?;
    let root = target.split('.').next().unwrap_or(target.as_str());
    let mut keys: Vec<String> = Vec::new();
    for candidate in [target.as_str(), root] {
        if let Some(found) = analysis.object_keys.get(candidate) {
            keys.extend(found.iter().cloned());
        }
        if !keys.is_empty() {
            break;
        }
    }
    if keys.is_empty() {
        if let Some(symbol) = analysis
            .symbols
            .iter()
            .rfind(|symbol| symbol.name == root && symbol.type_name.is_some())
        {
            if let Some(type_name) = &symbol.type_name {
                let base = type_name.split('<').next().unwrap_or(type_name).trim();
                keys.extend(
                    analysis
                        .symbols
                        .iter()
                        .filter(|member| {
                            member.parent.as_deref() == Some(base)
                                && member.kind == SymKind::Field
                        })
                        .map(|member| member.name.clone()),
                );
            }
        }
    }
    if keys.is_empty() {
        return None;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut items = Vec::new();
    for key in keys {
        if used.contains(&key) || seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        items.push(Json::obj(vec![
            ("label", Json::Str(key)),
            ("kind", Json::Num(5.0)), // Field
            ("detail", Json::Str("field".to_string())),
        ]));
    }
    (!items.is_empty()).then_some(items)
}

/// `(right-hand binding, already-used keys)` for the pattern the cursor
/// is inside. Works for `let`/`const`/`var` and assignment destructuring.
fn destructuring_context(map: &LineMap, line0: u32, character: u32) -> Option<(String, Vec<String>)> {
    let text = map.line(line0);
    let (_, scalar0) = map.to_scalar(line0, character);
    let chars: Vec<char> = text.chars().collect();
    let cursor = (scalar0 as usize).min(chars.len());
    let prefix: String = chars[..cursor].iter().collect();
    let rest: String = chars[cursor..].iter().collect();

    let brace = prefix.rfind('{')?;
    let before = prefix[..brace].trim_end();
    let keyword = ["let", "const", "var"]
        .iter()
        .any(|word| before == *word || before.ends_with(&format!(" {word}")));
    if !keyword && !before.ends_with('(') && !before.ends_with(',') {
        return None;
    }
    if prefix[brace + 1..].contains('}') {
        return None;
    }

    let mut tail = rest.trim_start();
    if let Some(after) = tail.strip_prefix('}') {
        tail = after.trim_start();
    }
    if let Some(after) = tail.strip_prefix(')') {
        tail = after.trim_start();
    }
    let tail = tail.strip_prefix('=')?.trim_start();
    let target = identifier_path(tail)?;
    Some((target, used_destructuring_keys(&prefix[brace + 1..])))
}

fn identifier_path(text: &str) -> Option<String> {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if ch == '.' && !out.is_empty() && !out.ends_with('.') {
            out.push(ch);
        } else {
            break;
        }
    }
    while out.ends_with('.') {
        out.pop();
    }
    if out.is_empty() || out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        None
    } else {
        Some(out)
    }
}

fn used_destructuring_keys(pattern: &str) -> Vec<String> {
    pattern
        .split(',')
        .filter_map(|piece| {
            let piece = piece.trim();
            if piece.is_empty() || piece.starts_with("...") {
                return None;
            }
            let name: String = piece
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// Members for `receiver.`: user declarations of the resolved type first,
/// then the static catalog, falling back to the universal member list.
fn member_completions(
    receiver: &str,
    analysis: &Analysis,
    line: u32,
    character: u32,
) -> Vec<Json> {
    let segments: Vec<&str> = receiver.split('.').map(str::trim).collect();
    let mut items: Vec<Json> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    let mut type_name: Option<String> = None;
    let mut rest: &[&str] = &[];

    if let Some((first, remaining)) = segments.split_first() {
        if *first == "this" {
            type_name = enclosing_type(analysis, line, character);
            rest = remaining;
        } else {
            // A variable/field/parameter binding, else a type name.
            let variable = analysis.symbols.iter().rfind(|symbol| {
                symbol.name == *first
                    && matches!(
                        symbol.kind,
                        SymKind::Variable | SymKind::Field | SymKind::Parameter
                    )
            });
            if let Some(symbol) = variable {
                type_name.clone_from(&symbol.type_name);
                rest = remaining;
                if rest.is_empty() {
                    if let Some(keys) = analysis.object_keys.get(*first) {
                        for key in keys {
                            if seen.iter().any(|label| label == key) {
                                continue;
                            }
                            seen.push(key.clone());
                            items.push(Json::obj(vec![
                                ("label", Json::Str(key.clone())),
                                ("kind", Json::Num(5.0)), // Field
                                ("detail", Json::Str("object key".to_string())),
                            ]));
                        }
                    }
                }
            } else if analysis
                .symbols
                .iter()
                .any(|symbol| symbol.name == *first && symbol.type_name.is_some())
            {
                type_name = Some(first.to_string());
                rest = remaining;
            } else {
                // Unknown root: try the catalog path walk (`System.io.`).
                type_name = Some(first.to_string());
                rest = remaining;
            }
        }
    }

    // Walk remaining segments through member types where we can.
    for segment in rest {
        let current = type_name.clone();
        let next = current.as_ref().and_then(|current| {
            analysis
                .symbols
                .iter()
                .filter(|symbol| {
                    symbol.parent.as_deref() == Some(current.as_str())
                        && symbol.name == *segment
                })
                .find_map(|symbol| {
                    symbol
                        .type_name
                        .clone()
                        .or_else(|| symbol.return_type.clone())
                })
        });
        match next {
            Some(next) => type_name = Some(next),
            None => {
                // Namespace-style hop (`System.io.`): the segment itself
                // becomes the current key for the catalog.
                type_name = Some(segment.to_string());
            }
        }
    }

    // User members of the resolved type.
    if let Some(current) = &type_name {
        for symbol in analysis.symbols.iter().filter(|symbol| {
            symbol.parent.as_deref() == Some(current.as_str())
                && matches!(
                    symbol.kind,
                    SymKind::Field | SymKind::Method | SymKind::EnumMember
                )
        }) {
            if seen.iter().any(|label| label == &symbol.name) {
                continue;
            }
            seen.push(symbol.name.clone());
            items.push(symbol_item_json(symbol));
        }
        // Catalog members for the same type name.
        for (key, item) in catalog::MEMBERS {
            if *key != current.as_str() {
                continue;
            }
            if seen.iter().any(|label| label == item.label) {
                continue;
            }
            seen.push(item.label.to_string());
            items.push(cat_item_json(item));
        }
    }

    // Unresolved receiver: everything that has a member list.
    if items.is_empty() {
        for (key, item) in catalog::MEMBERS {
            if *key != "*" {
                continue;
            }
            if seen.iter().any(|label| label == item.label) {
                continue;
            }
            seen.push(item.label.to_string());
            items.push(cat_item_json(item));
        }
    }
    items
}

/// The class/interface name whose body encloses the cursor (`this.`).
fn enclosing_type(analysis: &Analysis, line: u32, character: u32) -> Option<String> {
    analysis
        .symbols
        .iter()
        .rfind(|symbol| {
            if !matches!(symbol.kind, SymKind::Class | SymKind::Interface) {
                return false;
            }
            let start = (
                symbol.span.start.line.saturating_sub(1),
                symbol.span.start.column.saturating_sub(1),
            );
            let end = (
                symbol.span.end.line.saturating_sub(1),
                symbol.span.end.column,
            );
            contains(start, end, line, character)
        })
        .map(|symbol| symbol.name.clone())
}

/// Stdlib paths and sibling `.x` modules when typing an `import`.
fn import_completions(
    uri: &str,
    map: &LineMap,
    line: u32,
    prefix: &str,
) -> Option<Vec<Json>> {
    let rest = prefix.trim_start();
    if !rest.starts_with("import ") {
        return None;
    }
    let typed = &rest["import ".len()..];
    if !typed
        .chars()
        .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.' || ch == ' ')
        || typed.contains(' ')
    {
        return None;
    }

    // Replace the typed path (not just the trailing word) so VS Code's
    // filter sees `System.i` rather than `i`.
    let import_prefix_len = prefix.chars().count() - typed.chars().count();
    let start = map.to_lsp(line + 1, import_prefix_len as u32 + 1);
    let end = map.to_lsp(line + 1, import_prefix_len as u32 + typed.chars().count() as u32 + 1);

    let locals = local_modules(uri);
    let stdlib: &[&str] = &[
        "System",
        "System.io",
        "System.io.Console",
        "System.io.Network",
        "System.io.FileSystem",
        "System.utils",
        "System.utils.Math",
        "System.utils.JSON",
        "System.utils.Collections",
        "System.concurrent",
        "System.concurrent.Async",
        "System.process",
        "System.Throwable",
    ];

    let mut items = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for label in stdlib
        .iter()
        .copied()
        .chain(locals.iter().map(String::as_str))
    {
        if seen.contains(&label) {
            continue;
        }
        seen.push(label);
        let detail = if locals.iter().any(|module| module == label) {
            "local module"
        } else {
            "standard library"
        };
        items.push(Json::obj(vec![
            ("label", Json::Str(label.to_string())),
            ("kind", Json::Num(9.0)), // Module
            ("detail", Json::Str(detail.to_string())),
            (
                "textEdit",
                Json::obj(vec![
                    ("range", range_json(start, end)),
                    ("newText", Json::Str(label.to_string())),
                ]),
            ),
        ]));
    }
    Some(items)
}

/// Basenames of sibling `.x` files (the importable local modules).
fn local_modules(uri: &str) -> Vec<String> {
    let path = uri
        .split_once("://")
        .map_or(uri.to_string(), |(_, path)| {
            percent_decode(path.split(['?', '#']).next().unwrap_or(path))
        });
    let directory = Path::new(&path).parent();
    let Some(directory) = directory else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut modules = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(base) = name.strip_suffix(".x") {
            if !base.is_empty() {
                modules.push(base.to_string());
            }
        }
    }
    modules.sort();
    modules.dedup();
    modules
}
