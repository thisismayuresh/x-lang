//! The JSON-RPC dispatch loop and the LSP method handlers.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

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
        settings: SettingsOverrides::default(),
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
    settings: SettingsOverrides,
    shutdown_requested: bool,
}

/// Editor settings that may override the project's `x.toml`; `None` means
/// "no explicit value, use the config file (or the built-in default)".
#[derive(Clone, Copy, Debug, Default)]
struct SettingsOverrides {
    enable_type_checking: Option<bool>,
    strict_typing: Option<bool>,
}

impl SettingsOverrides {
    fn apply(self, mut settings: Settings) -> Settings {
        if let Some(value) = self.enable_type_checking {
            settings.enable_type_checking = value;
        }
        if let Some(value) = self.strict_typing {
            settings.strict_typing = value;
        }
        settings
    }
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
            "textDocument/codeAction" => respond(self.code_actions(params)),
            "workspace/symbol" => respond(Json::Arr(Vec::new())),
            other if id.is_some() => respond_error(-32601, &format!("Method not found: {other}")),
            _ => Outcome::Nothing,
        }
    }

    fn apply_settings(&mut self, settings: &Json) {
        // The extension sends `{enableTypeChecking, strictTyping}` flat;
        // also accept a nested `{xlang: {...}}` wrapper. A missing key keeps
        // the current override; `null` clears it so `x.toml` wins again.
        let inner = settings.get("xlang").unwrap_or(settings);
        if let Some(value) = inner.get("enableTypeChecking") {
            self.settings.enable_type_checking = settings_bool(value);
        }
        if let Some(value) = inner.get("strictTyping") {
            self.settings.strict_typing = settings_bool(value);
        }
    }

    /// Effective settings for one document: project `x.toml` first, then the
    /// editor's explicit overrides. Mirrors `x check`'s feature gates, so the
    /// editor and CLI agree on whether type checking runs.
    #[cfg(not(target_arch = "wasm32"))]
    fn settings_for(&self, uri: &str) -> Settings {
        let mut settings = Settings::default();
        if let Some(path) = uri_to_path(uri) {
            if let Some(config_path) =
                crate::config::discover_config(path.parent().unwrap_or_else(|| Path::new(".")))
            {
                if let Ok(config) = crate::config::load_config(&config_path) {
                    settings.enable_type_checking = config.enabled("type_checker");
                    settings.strict_typing = config.enabled("strict_typing");
                }
            }
        }
        self.settings.apply(settings)
    }

    /// The browser build has no filesystem, so only editor overrides apply.
    #[cfg(target_arch = "wasm32")]
    fn settings_for(&self, _uri: &str) -> Settings {
        self.settings.apply(Settings::default())
    }

    fn publish(&mut self, uri: &str) {
        let Some(text) = self.documents.get(uri).cloned() else {
            return;
        };
        let analysis = analysis::analyze(&text, &source_name(uri), self.settings_for(uri));
        self.publish_diagnostics(uri, &analysis.diagnostics);
    }

    fn publish_diagnostics(&mut self, uri: &str, diagnostics: &[analysis::Diag]) {
        let items = diagnostics.iter().map(diagnostic_json).collect::<Vec<_>>();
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
    fn analyze_at(&self, params: &Json) -> Option<(String, String, Analysis, u32, u32, Settings)> {
        let uri = params
            .get("textDocument")
            .and_then(|document| document.get_str("uri"))?
            .to_string();
        let text = self.documents.get(&uri)?.clone();
        let position = params.get("position")?;
        let line = position.get("line").and_then(Json::as_u32)?;
        let character = position.get("character").and_then(Json::as_u32)?;
        let settings = self.settings_for(&uri);
        let analysis = analysis::analyze(&text, &source_name(&uri), settings);
        Some((uri, text, analysis, line, character, settings))
    }

    fn completion(&self, params: &Json) -> Json {
        let Some((uri, text, analysis, line, character, settings)) = self.analyze_at(params) else {
            return completion_list(Vec::new());
        };
        let prefix = analysis::line_prefix(&analysis.map, line, character);

        if let Some(items) = import_completions(&uri, &analysis.map, line, &prefix, settings) {
            return completion_list(items);
        }

        if let Some(items) = destructuring_completions(&analysis, line, character) {
            return completion_list(items);
        }

        if let Some(receiver) = receiver_before_dot(&prefix) {
            let imported = imported_analyses(&uri, &text, settings);
            return completion_list(member_completions(
                &receiver, &analysis, &imported, line, character,
            ));
        }

        let word = trailing_word(&prefix);
        let mut items = general_completions(&analysis, word);
        items.extend(auto_import_completions(
            &uri, &text, &analysis, word, settings,
        ));
        completion_list(items)
    }

    fn hover(&self, params: &Json) -> Json {
        let Some((_, _, analysis, line, character, _)) = self.analyze_at(params) else {
            return Json::Null;
        };
        let Some((word, start, end)) = analysis::word_at(&analysis.map, line, character) else {
            return Json::Null;
        };
        if let Some(symbol) = pick_symbol(&analysis.symbols, &word, line, character) {
            return Json::obj(vec![
                (
                    "contents",
                    Json::obj(vec![
                        ("kind", Json::Str("markdown".into())),
                        ("value", Json::Str(format!("```x\n{}\n```", symbol.detail))),
                    ]),
                ),
                ("range", range_json(start, end)),
            ]);
        }
        let Some(info) = builtin_hover(&word) else {
            return Json::Null;
        };
        Json::obj(vec![
            (
                "contents",
                Json::obj(vec![
                    ("kind", Json::Str("markdown".into())),
                    ("value", Json::Str(format!("```x\n{info}\n```"))),
                ]),
            ),
            ("range", range_json(start, end)),
        ])
    }

    fn definition(&self, params: &Json) -> Json {
        let Some((uri, text, analysis, line, character, settings)) = self.analyze_at(params) else {
            return Json::Null;
        };
        let Some((word, _, _)) = analysis::word_at(&analysis.map, line, character) else {
            return Json::Null;
        };
        if let Some(symbol) = pick_symbol(&analysis.symbols, &word, line, character)
            && symbol.kind != SymKind::Import
        {
            let (start, end) = span_range(&analysis.map, symbol.name_span);
            return Json::Arr(vec![Json::obj(vec![
                ("uri", Json::Str(uri)),
                ("range", range_json(start, end)),
            ])]);
        }
        cross_file_definition(&uri, &text, &word, settings)
            .map_or(Json::Null, |location| Json::Arr(vec![location]))
    }

    fn references(&self, params: &Json) -> Json {
        let Some((uri, _, analysis, line, character, _)) = self.analyze_at(params) else {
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

    fn code_actions(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|document| document.get_str("uri"))
        else {
            return Json::Arr(Vec::new());
        };
        let Some(text) = self.documents.get(uri) else {
            return Json::Arr(Vec::new());
        };
        let Some(diagnostics) = params
            .get("context")
            .and_then(|context| context.get("diagnostics"))
            .and_then(Json::as_array)
        else {
            return Json::Arr(Vec::new());
        };
        let mut actions = Vec::new();
        let mut seen = Vec::new();
        for diagnostic in diagnostics {
            let message = diagnostic.get_str("message").unwrap_or_default();
            for import_path in import_help_paths(message) {
                if seen.iter().any(|path| path == &import_path) {
                    continue;
                }
                let Some(edit) = import_edit(text, &import_path) else {
                    continue;
                };
                seen.push(import_path.clone());
                actions.push(Json::obj(vec![
                    ("title", Json::Str(format!("Add `import {import_path}`"))),
                    ("kind", Json::Str("quickfix".into())),
                    ("diagnostics", Json::Arr(vec![diagnostic.clone()])),
                    (
                        "edit",
                        Json::obj(vec![(
                            "changes",
                            Json::obj(vec![(uri, Json::Arr(vec![edit]))]),
                        )]),
                    ),
                    ("isPreferred", Json::Bool(true)),
                ]));
            }
        }
        Json::Arr(actions)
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
                    .map_or(((0, 0), (0, 0)), |source| LineMap::new(source).full_range());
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
        let analysis = analysis::analyze(text, &source_name(uri), self.settings_for(uri));
        let items = analysis
            .symbols
            .iter()
            .filter(|symbol| !matches!(symbol.kind, SymKind::Parameter | SymKind::Import))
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
                        ("triggerCharacters", Json::Arr(vec![Json::Str(".".into())])),
                        ("resolveProvider", Json::Bool(false)),
                    ]),
                ),
                ("hoverProvider", Json::Bool(true)),
                ("definitionProvider", Json::Bool(true)),
                ("referencesProvider", Json::Bool(true)),
                ("documentFormattingProvider", Json::Bool(true)),
                ("documentSymbolProvider", Json::Bool(true)),
                ("codeActionProvider", Json::Bool(true)),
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
    let path = uri.split_once("://").map_or(uri, |(_, path)| path);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let decoded = percent_decode(path);
    Path::new(&decoded).file_name().map_or_else(
        || decoded.clone(),
        |name| name.to_string_lossy().into_owned(),
    )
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
        SymKind::Variable | SymKind::Parameter => 6, // Variable
        SymKind::Function => 3,                      // Function
        SymKind::Class => 7,                         // Class
        SymKind::Interface => 8,                     // Interface
        SymKind::Enum => 13,                         // Enum
        SymKind::EnumMember => 20,                   // EnumMember
        SymKind::TypeAlias => 25,                    // TypeParameter
        SymKind::Namespace | SymKind::Import => 9,   // Module
        SymKind::Field => 5,                         // Field
        SymKind::Method => 2,                        // Method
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
fn destructuring_completions(analysis: &Analysis, line: u32, character: u32) -> Option<Vec<Json>> {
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
                            member.parent.as_deref() == Some(base) && member.kind == SymKind::Field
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
fn destructuring_context(
    map: &LineMap,
    line0: u32,
    character: u32,
) -> Option<(String, Vec<String>)> {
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
    imported: &[Analysis],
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
            let variable = analysis
                .symbols
                .iter()
                .rfind(|symbol| {
                    symbol.name == *first
                        && matches!(
                            symbol.kind,
                            SymKind::Variable | SymKind::Field | SymKind::Parameter
                        )
                })
                .or_else(|| {
                    imported
                        .iter()
                        .flat_map(|source| source.symbols.iter())
                        .rfind(|symbol| {
                            symbol.name == *first
                                && matches!(
                                    symbol.kind,
                                    SymKind::Variable | SymKind::Field | SymKind::Parameter
                                )
                        })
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
                || imported.iter().any(|source| {
                    source
                        .symbols
                        .iter()
                        .any(|symbol| symbol.name == *first && symbol.type_name.is_some())
                })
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
        let local = analysis
            .symbols
            .iter()
            .filter(|symbol| {
                symbol.parent.as_deref() == Some(current.as_deref().unwrap_or_default())
                    && symbol.name == *segment
            })
            .find_map(|symbol| {
                symbol
                    .type_name
                    .clone()
                    .or_else(|| symbol.return_type.clone())
            });
        let next = local.or_else(|| {
            current.as_ref().and_then(|current| {
                imported
                    .iter()
                    .flat_map(|source| source.symbols.iter())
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

    // User members of the resolved type, locally or in an import.
    if let Some(current) = &type_name {
        for source in std::iter::once(analysis).chain(imported.iter()) {
            for symbol in source.symbols.iter().filter(|symbol| {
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
    settings: Settings,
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
    let end = map.to_lsp(
        line + 1,
        import_prefix_len as u32 + typed.chars().count() as u32 + 1,
    );

    let locals = local_module_files(uri);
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

    let mut candidates: Vec<(String, &str)> = stdlib
        .iter()
        .map(|label| ((*label).to_string(), "standard library"))
        .collect();
    for (module, path) in &locals {
        candidates.push((module.clone(), "local module"));
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        for exported in exported_names(&analysis::analyze(&text, &name, settings)) {
            candidates.push((format!("{module}.{exported}"), "local export"));
        }
    }

    let mut items = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (label, detail) in candidates {
        if seen.iter().any(|existing| existing == &label) {
            continue;
        }
        seen.push(label.clone());
        items.push(Json::obj(vec![
            ("label", Json::Str(label.clone())),
            ("kind", Json::Num(9.0)), // Module
            ("detail", Json::Str(detail.to_string())),
            (
                "textEdit",
                Json::obj(vec![
                    ("range", range_json(start, end)),
                    ("newText", Json::Str(label)),
                ]),
            ),
        ]));
    }
    Some(items)
}

/// `Some(bool)` for a JSON boolean, `None` for explicit null (and for any
/// other non-boolean value, which we ignore rather than crash on).
fn settings_bool(value: &Json) -> Option<bool> {
    if matches!(value, Json::Null) {
        None
    } else {
        Json::as_bool(value)
    }
}

/// Filesystem path behind a `file:` URI (other schemes are best effort).
fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let path = uri.split_once("://").map_or(uri, |(_, path)| path);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    (!path.is_empty()).then(|| PathBuf::from(percent_decode(path)))
}

/// A `file:` URI for a local path (enough for definitions in sibling files).
fn path_to_uri(path: &Path) -> String {
    let text = path.to_string_lossy();
    let encoded = text.replace('%', "%25").replace(' ', "%20");
    format!("file://{encoded}")
}

/// Nearest ancestor directory holding an `x.toml`, else the file's folder.
fn project_root(entry: &Path) -> PathBuf {
    let Some(parent) = entry.parent() else {
        return PathBuf::new();
    };
    for ancestor in parent.ancestors() {
        if ancestor.join("x.toml").is_file() {
            return ancestor.to_path_buf();
        }
    }
    parent.to_path_buf()
}

/// Dotted import targets from `import …` lines (comments/strings ignored).
fn imported_paths(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("import ")?;
            let path: String = rest
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '.' || *ch == '/')
                .collect();
            (!path.is_empty()).then_some(path)
        })
        .collect()
}

/// Resolve `import a.b` against the importer and project root, mirroring the
/// module loader's member-import rule (`import util.Gender` → `util.x`).
fn resolve_import_path(entry: &Path, root: &Path, import: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if import.ends_with(".x") {
        if let Some(parent) = entry.parent() {
            candidates.push(parent.join(import));
        }
        candidates.push(root.join(import));
    } else {
        let parts: Vec<&str> = import.split('.').collect();
        if parts.len() > 1 {
            let prefix = parts[..parts.len() - 1].join("/");
            if let Some(parent) = entry.parent() {
                candidates.push(parent.join(format!("{prefix}.x")));
            }
            candidates.push(root.join(format!("{prefix}.x")));
        }
        let full = parts.join("/");
        if let Some(parent) = entry.parent() {
            candidates.push(parent.join(format!("{full}.x")));
        }
        candidates.push(root.join(format!("{full}.x")));
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

fn skipped_module_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "build"
                | "dist"
                | "node_modules"
                | "target"
                | "venv"
                | ".venv"
                | "__pycache__"
                | "site-packages"
        )
}

fn collect_module_files(
    root: &Path,
    directory: &Path,
    entry: &Path,
    out: &mut Vec<(String, PathBuf)>,
    seen: &mut Vec<String>,
    depth: usize,
) {
    if depth > 10 {
        return;
    }
    let Ok(read) = std::fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for item in entries {
        let path = item.path();
        if path == entry {
            continue;
        }
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if !skipped_module_dir(&item.file_name().to_string_lossy()) {
                collect_module_files(root, &path, entry, out, seen, depth + 1);
            }
            continue;
        }
        if !file_type.is_file() || path.extension().is_none_or(|extension| extension != "x") {
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let module = relative
            .with_extension("")
            .to_string_lossy()
            .replace(['/', '\\'], ".");
        if module.is_empty() || seen.iter().any(|existing| existing == &module) {
            continue;
        }
        seen.push(module.clone());
        out.push((module, path));
    }
}

/// Every importable local module (`module.path`, file), relative to the
/// document folder first and then the project root.
fn local_module_files(uri: &str) -> Vec<(String, PathBuf)> {
    let Some(entry) = uri_to_path(uri) else {
        return Vec::new();
    };
    let Some(directory) = entry.parent() else {
        return Vec::new();
    };
    let mut roots = vec![directory.to_path_buf()];
    let root = project_root(&entry);
    if root != directory {
        roots.push(root);
    }
    let mut modules = Vec::new();
    let mut seen = Vec::new();
    for root in roots {
        collect_module_files(&root, &root, &entry, &mut modules, &mut seen, 0);
    }
    modules.sort_by(|left, right| left.0.cmp(&right.0));
    modules
}

fn declaration_export_name(declaration: &crate::ast::Decl) -> Option<String> {
    use crate::ast::{DeclKind, Modifier, StmtKind};
    let (modifiers, name) = match &declaration.kind {
        DeclKind::Function(function) => (&function.modifiers, function.name.as_str()),
        DeclKind::Class(class) => (&class.modifiers, class.name.as_str()),
        DeclKind::Enum(item) => (&item.modifiers, item.name.as_str()),
        DeclKind::TypeAlias(alias) => (&alias.modifiers, alias.name.as_str()),
        DeclKind::Namespace(namespace) => (&namespace.modifiers, namespace.name.as_str()),
        DeclKind::Statement(statement) => match &statement.kind {
            StmtKind::Variable(variable) => (&variable.modifiers, variable.name.as_str()),
            StmtKind::Function(function) => (&function.modifiers, function.name.as_str()),
            _ => return None,
        },
        DeclKind::Import(_) | DeclKind::Package(_) => return None,
    };
    modifiers
        .contains(&Modifier::Export)
        .then(|| name.to_string())
}

fn exported_names(analysis: &Analysis) -> Vec<String> {
    analysis
        .program
        .as_ref()
        .map(|program| {
            program
                .declarations
                .iter()
                .filter_map(declaration_export_name)
                .collect()
        })
        .unwrap_or_default()
}

fn import_insert_line(source: &str) -> u32 {
    let mut insert_at = 0;
    for (index, line) in source.split('\n').enumerate() {
        if line.trim_start().starts_with("import ") {
            insert_at = index as u32 + 1;
        }
    }
    insert_at
}

#[allow(clippy::too_many_arguments)]
fn auto_import_completions(
    uri: &str,
    source: &str,
    analysis: &Analysis,
    word: &str,
    settings: Settings,
) -> Vec<Json> {
    if word.is_empty() || analysis.symbols.iter().any(|symbol| symbol.name == word) {
        return Vec::new();
    }
    let already = imported_paths(source);
    let insert_at = import_insert_line(source);
    let range = range_json((insert_at, 0), (insert_at, 0));
    let mut items = Vec::new();
    let mut seen = Vec::new();
    for (module_path, path) in local_module_files(uri) {
        if already.iter().any(|imported| {
            module_path == *imported || module_path.starts_with(&format!("{imported}."))
        }) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let module_analysis = analysis::analyze(&text, &name, settings);
        for exported in exported_names(&module_analysis) {
            if !exported.starts_with(word)
                || analysis
                    .symbols
                    .iter()
                    .any(|symbol| symbol.name == exported)
                || seen.iter().any(|existing| existing == &exported)
            {
                continue;
            }
            seen.push(exported.clone());
            let statement = format!("import {module_path}.{exported}");
            items.push(Json::obj(vec![
                ("label", Json::Str(exported)),
                ("kind", Json::Num(18.0)), // Reference
                ("detail", Json::Str(statement.clone())),
                ("sortText", Json::Str(format!("0a_{}", statement))),
                (
                    "additionalTextEdits",
                    Json::Arr(vec![Json::obj(vec![
                        ("range", range.clone()),
                        ("newText", Json::Str(format!("{statement}\n"))),
                    ])]),
                ),
            ]));
        }
    }
    items
}

fn import_help_paths(message: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut rest = message;
    while let Some(start) = rest.find("add `import ") {
        let after = &rest[start + "add `import ".len()..];
        let Some(end) = after.find('`') else {
            break;
        };
        let path = &after[..end];
        if !path.is_empty()
            && path
                .chars()
                .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
        {
            paths.push(path.to_string());
        }
        rest = &after[end + 1..];
    }
    paths
}

fn import_edit(source: &str, import_path: &str) -> Option<Json> {
    let statement = format!("import {import_path}");
    if source.lines().any(|line| {
        let trimmed = line.trim();
        trimmed == statement || trimmed == format!("{statement};")
    }) {
        return None;
    }
    let line = import_insert_line(source);
    Some(Json::obj(vec![
        ("range", range_json((line, 0), (line, 0))),
        ("newText", Json::Str(format!("{statement}\n"))),
    ]))
}

fn imported_analyses(uri: &str, source: &str, settings: Settings) -> Vec<Analysis> {
    let Some(entry) = uri_to_path(uri) else {
        return Vec::new();
    };
    let root = project_root(&entry);
    imported_paths(source)
        .into_iter()
        .filter_map(|import| resolve_import_path(&entry, &root, &import))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let name = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            Some(analysis::analyze(&text, &name, settings))
        })
        .collect()
}

fn cross_file_definition(uri: &str, source: &str, word: &str, settings: Settings) -> Option<Json> {
    let entry = uri_to_path(uri)?;
    let root = project_root(&entry);
    for import in imported_paths(source) {
        let Some(path) = resolve_import_path(&entry, &root, &import) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let imported = analysis::analyze(&text, &name, settings);
        if let Some(symbol) = imported
            .symbols
            .iter()
            .find(|symbol| symbol.name == word && symbol.kind != SymKind::Import)
        {
            let (start, end) = span_range(&imported.map, symbol.name_span);
            return Some(Json::obj(vec![
                ("uri", Json::Str(path_to_uri(&path))),
                ("range", range_json(start, end)),
            ]));
        }
    }
    None
}

fn builtin_hover(word: &str) -> Option<&'static str> {
    Some(match word {
        "print" => "print(value: any): void\n\nPrints a value to stdout.",
        "range" => {
            "range(start: int, end?: int, step?: int): int[]\n\nReturns an array of numbers."
        }
        "typeOf" => "typeOf(value: any): string\n\nReturns the type name of a value.",
        "delete" => {
            "delete(target: any): boolean\n\nRemoves one object key/value, splices one array element, or drops one class field."
        }
        "sleep" => "sleep(ms: int): Promise<void>\n\nSleeps for the specified milliseconds.",
        "input" => "input(prompt?: string): string\n\nReads a line from stdin.",
        "integer" => "Primitive integer type.",
        "int" => "Primitive integer type.",
        "string" => "Primitive string type.",
        "float" => "Primitive floating-point type.",
        "boolean" => "Primitive boolean type.",
        "void" => "Represents no value.",
        "any" => "Any type (disables type checking).",
        "var" => "Inferred variable type.",
        "Promise" => "Promise<T>\n\nResult of an async function call; await it with `await`.",
        "Lock" => {
            "System.concurrent.Lock\n\nRe-entrant mutex: lock(), tryLock(ms?), unlock(), isLocked()."
        }
        "ThreadHandle" => {
            "ThreadHandle\n\nHandle for Thread.start(...): join(timeoutSeconds?), isAlive()."
        }
        _ => return None,
    })
}
