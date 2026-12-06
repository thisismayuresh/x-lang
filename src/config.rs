//! Project configuration: the `x.toml` loader.
//!
//! A dependency-free port of the reference `xlang/config.py`: a minimal
//! TOML subset parser (`parse`) plus the exact validation rules and
//! error texts of `_apply_config_tables`. Only the keys the reference
//! actually reads live here — `[cli]`, `[scripts]`, `[run]`,
//! `[compile]`, `[features]`, `[lint]`, `[imports]` — so an unknown root
//! key fails the same way Python's tomllib-backed loader fails.
//!
//! The parse/validate half is pure and always compiled; the half that
//! touches the filesystem (`discover_config`, `load_config`) is host-only
//! (`cfg(not(target_arch = "wasm32"))`), mirroring `builtins.rs`.

use std::path::{Path, PathBuf};

/// Reference `config.BUILTIN_COMMANDS`: a `[scripts]` name may not shadow
/// one of these. `init` is a port-only command, so it is reserved here
/// too.
pub const BUILTIN_COMMANDS: &[&str] = &[
    "run", "check", "build", "install", "repl", "format", "compile", "lint", "init",
];

/// Reference `config.FEATURE_DEFAULTS` (sorted, as the "Available
/// features" list prints it): known `[features]` names and their
/// default-on/off state.
pub const FEATURE_DEFAULTS: &[(&str, bool)] = &[
    ("access_modifiers", true),
    ("array_push", true),
    ("arrow_functions", true),
    ("async", true),
    ("bulk_export", true),
    ("classes", true),
    ("collections", true),
    ("command_input", true),
    ("concurrency_primitives", true),
    ("decorators", true),
    ("destructuring", true),
    ("enhanced_input", true),
    ("enums", true),
    ("equality", true),
    ("exceptions", true),
    ("filesystem", true),
    ("generics", true),
    ("interfaces", true),
    ("loops", true),
    ("math_library", true),
    ("namespaces", true),
    ("network", true),
    ("object_literals", true),
    ("package_manager", false),
    ("pattern_matching", true),
    ("primitive_aliases", false),
    ("records", true),
    ("spread", true),
    ("static_methods", true),
    ("strict_typing", false),
    ("switch", true),
    ("threads", true),
    ("type_checker", true),
    ("unions", true),
    ("url_imports", false),
];

/// Reference `config.LINT_RULE_DEFAULTS`.
pub const LINT_RULE_DEFAULTS: &[(&str, bool)] = &[("undeclared-variables", true)];

/// `[cli].default-command` values the reference accepts.
pub const DEFAULT_COMMANDS: &[&str] = &["run", "check", "build", "compile"];

/// Accepted `[cli].color` / `--color` modes.
pub const COLOR_MODES: &[&str] = &["auto", "always", "never"];

/// A configuration failure with the path it was found at and the
/// optional source location tomllib reported (mirrors the reference
/// `ConfigError`).
#[derive(Debug, Clone)]
pub struct ConfigError {
    pub message: String,
    pub path: PathBuf,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

impl ConfigError {
    fn new(message: impl Into<String>, path: &Path) -> Self {
        Self {
            message: message.into(),
            path: path.to_path_buf(),
            line: None,
            column: None,
        }
    }
}

/// One `[run.profiles.<name>]` entry.
#[derive(Debug, Clone, Default)]
pub struct RunProfile {
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
}

/// The loaded `x.toml`, mirroring the reference `XConfig` dataclass.
///
/// Fields the Rust binary does not consume yet (`features`, `lint`,
/// `default_imports`, `compile_*`, `profiles`) are still parsed and
/// validated so configuration errors surface exactly as Python's do.
#[derive(Debug, Clone)]
pub struct Config {
    pub path: Option<PathBuf>,
    pub features: Vec<(String, bool)>,
    pub run_arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
    pub profiles: Vec<(String, RunProfile)>,
    pub scripts: Vec<(String, String)>,
    pub default_imports: Vec<String>,
    pub default_command: String,
    pub color: String,
    pub compile_target: String,
    pub compile_out: String,
    pub lint: Vec<(String, bool)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            path: None,
            features: FEATURE_DEFAULTS
                .iter()
                .map(|(name, on)| (name.to_string(), *on))
                .collect(),
            run_arguments: Vec::new(),
            environment: Vec::new(),
            profiles: Vec::new(),
            scripts: Vec::new(),
            default_imports: Vec::new(),
            default_command: "run".to_string(),
            color: "auto".to_string(),
            compile_target: String::new(),
            compile_out: String::new(),
            lint: LINT_RULE_DEFAULTS
                .iter()
                .map(|(name, on)| (name.to_string(), *on))
                .collect(),
        }
    }
}

impl Config {
    /// The `[scripts]` command named `name`, if any.
    #[must_use]
    pub fn script(&self, name: &str) -> Option<&str> {
        self.scripts
            .iter()
            .find(|(script_name, _)| script_name == name)
            .map(|(_, command)| command.as_str())
    }

    /// `x: unknown script '…'. Available scripts: a, b` — sorted, like
    /// `", ".join(sorted(config.scripts))`.
    #[must_use]
    pub fn available_scripts(&self) -> String {
        let mut names: Vec<&str> = self.scripts.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        names.join(", ")
    }

    /// `[features]` state (defaults overridden by the file).
    #[must_use]
    pub fn enabled(&self, feature: &str) -> bool {
        self.features
            .iter()
            .find(|(name, _)| name == feature)
            .is_some_and(|(_, on)| *on)
    }
}

// ── TOML subset parser ────────────────────────────────────────────────
//
// Supports what real `x.toml` files use: comments, bare/quoted keys,
// `[table]` and `[a.b]` headers, `key = value` statements, basic and
// literal strings, integers, floats, booleans, datetimes, arrays (with
// newlines and trailing commas), and inline tables. Malformed input is
// reported with tomllib's message shapes (`Invalid TOML: … (at line L,
// column C)`); the wording of rarer errors can differ from CPython's
// — see the port notes in the report/PORT_GAPS notes.

/// A parsed TOML value.
#[derive(Debug, Clone)]
pub enum Value {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Datetime(String),
    Array(Vec<Value>),
    Table(Table),
}

/// An order-preserving TOML table (Python dict order for iteration,
/// which decides which invalid `[features]` entry is reported first).
#[derive(Debug, Clone, Default)]
pub struct Table {
    entries: Vec<(String, Value)>,
}

impl Table {
    fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    fn contains_key(&self, key: &str) -> bool {
        self.entries.iter().any(|(name, _)| name == key)
    }

    fn push(&mut self, key: String, value: Value) {
        self.entries.push((key, value));
    }

    fn keys(&self) -> Vec<String> {
        self.entries.iter().map(|(name, _)| name.clone()).collect()
    }

    /// The table at `path`, creating the intermediate tables when
    /// `create` is set. Returns `None` when a segment already holds a
    /// non-table value.
    fn subtable(&mut self, path: &[String], create: bool) -> Option<&mut Table> {
        let mut current = self;
        for segment in path {
            let position = current.entries.iter().position(|(name, _)| name == segment);
            match position {
                Some(index) => match &mut current.entries[index].1 {
                    Value::Table(table) => current = table,
                    _ => return None,
                },
                None if create => {
                    current.push(segment.clone(), Value::Table(Table::default()));
                    let last = current.entries.len() - 1;
                    match &mut current.entries[last].1 {
                        Value::Table(table) => current = table,
                        _ => return None,
                    }
                }
                None => return None,
            }
        }
        Some(current)
    }
}

fn is_bare_key_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '-'
}

/// A tomllib-shaped syntax failure: `detail` already carries its own
/// `(at line L, column C)` / `(at end of document)` suffix.
#[derive(Debug)]
struct TomlError {
    message: String,
    line: Option<usize>,
    column: Option<usize>,
}

struct Parser {
    characters: Vec<char>,
    position: usize,
}

impl Parser {
    fn new(text: &str) -> Self {
        Self {
            characters: text.chars().collect(),
            position: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.position).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.characters.get(self.position + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let character = self.peek();
        if character.is_some() {
            self.position += 1;
        }
        character
    }

    fn at_end(&self) -> bool {
        self.position >= self.characters.len()
    }

    /// 1-based line/column of `offset`.
    fn line_column(&self, offset: usize) -> (usize, usize) {
        let mut line = 1;
        let mut column = 1;
        for character in self.characters.iter().take(offset) {
            if *character == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        (line, column)
    }

    fn error_at(&self, offset: usize, detail: &str) -> TomlError {
        let (line, column) = self.line_column(offset);
        TomlError {
            message: format!("{detail} (at line {line}, column {column})"),
            line: Some(line),
            column: Some(column),
        }
    }

    fn error_here(&self, detail: &str) -> TomlError {
        self.error_at(self.position, detail)
    }

    fn error_end(&self, detail: &str) -> TomlError {
        TomlError {
            message: format!("{detail} (at end of document)"),
            line: None,
            column: None,
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\r')) {
            self.position += 1;
        }
    }

    fn skip_comment(&mut self) {
        if self.peek() == Some('#') {
            while !self.at_end() && self.peek() != Some('\n') {
                self.position += 1;
            }
        }
    }

    /// Spaces, comments, and newlines — allowed between statements and
    /// inside arrays.
    fn skip_blanks(&mut self) {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\r' | '\n') => self.position += 1,
                Some('#') => self.skip_comment(),
                _ => return,
            }
        }
    }

    fn parse_document(&mut self) -> Result<Table, TomlError> {
        let mut root = Table::default();
        let mut current_path: Vec<String> = Vec::new();
        // Tables already declared by a `[header]` or created as the parent
        // of a dotted key — tomllib rejects re-declaring them.
        let mut declared: Vec<Vec<String>> = Vec::new();
        loop {
            self.skip_blanks();
            if self.at_end() {
                return Ok(root);
            }
            if self.peek() == Some('[') {
                current_path = self.parse_table_header(&mut root, &mut declared)?;
                continue;
            }
            let start = self.position;
            if !matches!(self.peek(), Some(character) if is_bare_key_char(character) || character == '"' || character == '\'')
            {
                return Err(self.error_here("Invalid statement"));
            }
            let key = self.parse_dotted_key()?;
            self.skip_spaces();
            if self.peek() != Some('=') {
                return Err(self.error_here("Expected '=' after a key in a key/value pair"));
            }
            self.bump();
            self.skip_spaces();
            let value = self.parse_value()?;
            let mut full_key = current_path.clone();
            full_key.extend(key);
            let (table_path, leaf) = match full_key.split_last() {
                Some((leaf, parents)) => (parents.to_vec(), leaf.clone()),
                None => return Err(self.error_at(start, "Invalid statement")),
            };
            let Some(table) = root.subtable(&table_path, true) else {
                return Err(self.error_at(start, "Cannot overwrite a value"));
            };
            if table.contains_key(&leaf) {
                return Err(self.error_here("Cannot overwrite a value"));
            }
            table.push(leaf, value);
            if !table_path.is_empty() && !declared.contains(&table_path) {
                declared.push(table_path);
            }
            self.skip_spaces();
            match self.peek() {
                None | Some('\n') => {}
                Some('#') => self.skip_comment(),
                _ => {
                    return Err(
                        self.error_here("Expected newline or end of document after a statement")
                    );
                }
            }
        }
    }

    /// `[a.b.c]` — returns the new current table path.
    fn parse_table_header(
        &mut self,
        root: &mut Table,
        declared: &mut Vec<Vec<String>>,
    ) -> Result<Vec<String>, TomlError> {
        self.bump(); // '['
        self.skip_spaces();
        let path = self.parse_dotted_key()?;
        self.skip_spaces();
        if self.peek() != Some(']') {
            if self.at_end() {
                return Err(self.error_end("Expected ']' at the end of a table declaration"));
            }
            return Err(self.error_here("Expected ']' at the end of a table declaration"));
        }
        if declared.contains(&path) {
            return Err(self.error_here(&format!("Cannot declare ({}) twice", tuple_repr(&path))));
        }
        let offset = self.position;
        self.bump(); // ']'
        if root.subtable(&path, true).is_none() {
            return Err(self.error_at(offset, "Cannot overwrite a value"));
        }
        declared.push(path.clone());
        Ok(path)
    }

    fn parse_dotted_key(&mut self) -> Result<Vec<String>, TomlError> {
        let mut parts = Vec::new();
        loop {
            self.skip_spaces();
            parts.push(self.parse_key_part()?);
            self.skip_spaces();
            if self.peek() == Some('.') {
                self.bump();
                continue;
            }
            return Ok(parts);
        }
    }

    fn parse_key_part(&mut self) -> Result<String, TomlError> {
        match self.peek() {
            Some('"') => self.parse_basic_string(),
            Some('\'') => self.parse_literal_string(),
            Some(character) if is_bare_key_char(character) => {
                let start = self.position;
                while matches!(self.peek(), Some(character) if is_bare_key_char(character)) {
                    self.position += 1;
                }
                Ok(self.characters[start..self.position].iter().collect())
            }
            _ => Err(self.error_here("Invalid initial character for a key part")),
        }
    }

    fn parse_value(&mut self) -> Result<Value, TomlError> {
        match self.peek() {
            Some('"') => self.parse_basic_string().map(Value::String),
            Some('\'') => self.parse_literal_string().map(Value::String),
            Some('[') => self.parse_array(),
            Some('{') => self.parse_inline_table(),
            Some('t' | 'f') => {
                let start = self.position;
                for expected in ["true", "false"] {
                    if self
                        .characters
                        .get(start..start + expected.len())
                        .is_some_and(|slice| slice.iter().collect::<String>() == expected)
                    {
                        self.position += expected.len();
                        return Ok(Value::Boolean(expected == "true"));
                    }
                }
                Err(self.error_at(start, "Invalid value"))
            }
            Some(character)
                if character.is_ascii_digit() || character == '+' || character == '-' =>
            {
                self.parse_number_like()
            }
            _ => Err(self.error_here("Invalid value")),
        }
    }

    fn parse_basic_string(&mut self) -> Result<String, TomlError> {
        self.bump(); // opening quote
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return Err(self.error_end("Unterminated string")),
                Some('\n') => {
                    return Err(self.error_here("Illegal character '\\n'"));
                }
                Some('"') => {
                    self.bump();
                    return Ok(text);
                }
                Some('\\') => {
                    self.bump();
                    match self.bump() {
                        None => return Err(self.error_end("Unterminated string")),
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('r') => text.push('\r'),
                        Some('b') => text.push('\u{8}'),
                        Some('f') => text.push('\u{c}'),
                        Some('"') => text.push('"'),
                        Some('\\') => text.push('\\'),
                        Some('/') => text.push('/'),
                        Some('u' | 'U') => {
                            let width = if self.characters.get(self.position - 1) == Some(&'u') {
                                4
                            } else {
                                8
                            };
                            let start = self.position;
                            if start + width > self.characters.len() {
                                return Err(self.error_end("Invalid escape value"));
                            }
                            let digits: String =
                                self.characters[start..start + width].iter().collect();
                            let Ok(code) = u32::from_str_radix(&digits, 16) else {
                                return Err(self.error_at(start, "Invalid escape value"));
                            };
                            let Some(character) = char::from_u32(code) else {
                                return Err(self.error_at(start, "Invalid escape value"));
                            };
                            self.position += width;
                            text.push(character);
                        }
                        Some(_) => {
                            return Err(self.error_at(self.position - 1, "Illegal escape sequence"));
                        }
                    }
                }
                Some(_) => {
                    text.push(self.bump().unwrap_or_default());
                }
            }
        }
    }

    fn parse_literal_string(&mut self) -> Result<String, TomlError> {
        self.bump(); // opening quote
        let start = self.position;
        loop {
            match self.peek() {
                None | Some('\n') => {
                    return Err(self.error_end("Expected \"'\""));
                }
                Some('\'') => {
                    let text = self.characters[start..self.position].iter().collect();
                    self.bump();
                    return Ok(text);
                }
                Some(_) => self.position += 1,
            }
        }
    }

    /// Integers, floats, and RFC 3339 date-times (accepted and ignored —
    /// nothing in the configuration schema reads them, but tomllib parses
    /// them, so rejecting would be a divergence).
    fn parse_number_like(&mut self) -> Result<Value, TomlError> {
        let start = self.position;
        if matches!(self.peek(), Some('+' | '-')) {
            self.position += 1;
        }
        let digits_start = self.position;
        if self.peek() == Some('0') && matches!(self.peek_at(1), Some('x' | 'o' | 'b')) {
            self.position += 3;
            while matches!(self.peek(), Some(character) if character.is_ascii_alphanumeric() || character == '_')
            {
                self.position += 1;
            }
        } else if self.peek() == Some('0')
            && matches!(self.peek_at(1), Some(character) if character.is_ascii_digit())
        {
            // tomllib stops after a leading zero; the following digit is
            // then trailing garbage (`x = 01` → "Expected newline…").
            self.position += 1;
        } else {
            while matches!(self.peek(), Some(character) if character.is_ascii_digit() || character == '_')
            {
                self.position += 1;
            }
        }
        if self.position == digits_start {
            return Err(self.error_at(start, "Invalid value"));
        }
        // Date-time: `YYYY-MM-DD…` — swallow the whole token.
        if self
            .characters
            .get(digits_start..digits_start + 4)
            .is_some_and(|slice| slice.iter().all(char::is_ascii_digit))
            && self.characters.get(digits_start + 4) == Some(&'-')
        {
            while matches!(self.peek(), Some(character) if character.is_ascii_digit()
                || matches!(character, '-' | ':' | '.' | '+' | 'T' | 't' | 'Z' | 'z'))
            {
                self.position += 1;
            }
            let token: String = self.characters[start..self.position].iter().collect();
            return Ok(Value::Datetime(token));
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.position += 1;
            let fraction_start = self.position;
            while matches!(self.peek(), Some(character) if character.is_ascii_digit() || character == '_')
            {
                self.position += 1;
            }
            if self.position == fraction_start {
                return Err(self.error_here("Invalid value"));
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            is_float = true;
            self.position += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.position += 1;
            }
            let exponent_start = self.position;
            while matches!(self.peek(), Some(character) if character.is_ascii_digit()) {
                self.position += 1;
            }
            if self.position == exponent_start {
                return Err(self.error_here("Invalid value"));
            }
        }
        let token: String = self.characters[start..self.position]
            .iter()
            .filter(|character| **character != '_')
            .collect();
        if is_float {
            token
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| self.error_at(start, "Invalid value"))
        } else {
            token
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| self.error_at(start, "Invalid value"))
        }
    }

    fn parse_array(&mut self) -> Result<Value, TomlError> {
        self.bump(); // '['
        let mut items = Vec::new();
        loop {
            self.skip_blanks();
            match self.peek() {
                None => return Err(self.error_end("Unclosed array")),
                Some(']') => {
                    self.bump();
                    return Ok(Value::Array(items));
                }
                _ => {}
            }
            items.push(self.parse_value()?);
            self.skip_blanks();
            match self.peek() {
                Some(',') => {
                    self.bump();
                }
                Some(']') => {
                    self.bump();
                    return Ok(Value::Array(items));
                }
                None => return Err(self.error_end("Unclosed array")),
                _ => return Err(self.error_here("Unclosed array")),
            }
        }
    }

    fn parse_inline_table(&mut self) -> Result<Value, TomlError> {
        self.bump(); // '{'
        let mut table = Table::default();
        self.skip_spaces();
        if self.peek() == Some('}') {
            self.bump();
            return Ok(Value::Table(table));
        }
        loop {
            self.skip_spaces();
            match self.peek() {
                None => return Err(self.error_end("Unclosed inline table")),
                Some('\n') => return Err(self.error_here("Unclosed inline table")),
                _ => {}
            }
            let key = self.parse_dotted_key()?;
            self.skip_spaces();
            if self.peek() != Some('=') {
                return Err(self.error_here("Expected '=' after a key in a key/value pair"));
            }
            self.bump();
            self.skip_spaces();
            let value = self.parse_value()?;
            let (parents, leaf) = match key.split_last() {
                Some((leaf, parents)) => (parents.to_vec(), leaf.clone()),
                None => return Err(self.error_here("Invalid initial character for a key part")),
            };
            let Some(target) = table.subtable(&parents, true) else {
                return Err(self.error_here("Cannot overwrite a value"));
            };
            if target.contains_key(&leaf) {
                return Err(self.error_here("Cannot overwrite a value"));
            }
            target.push(leaf, value);
            self.skip_spaces();
            match self.peek() {
                Some(',') => {
                    self.bump();
                }
                Some('}') => {
                    self.bump();
                    return Ok(Value::Table(table));
                }
                None => return Err(self.error_end("Unclosed inline table")),
                Some('\n') => return Err(self.error_here("Unclosed inline table")),
                _ => return Err(self.error_here("Unclosed inline table")),
            }
        }
    }
}

/// `('a',)` / `('a', 'b')` — Python's tuple repr for duplicate-declaration
/// messages.
fn tuple_repr(parts: &[String]) -> String {
    let quoted: Vec<String> = parts.iter().map(|part| format!("'{part}'")).collect();
    if quoted.len() == 1 {
        format!("{},", quoted.join(", "))
    } else {
        quoted.join(", ")
    }
}

/// Parse a TOML document into the top-level table.
fn parse(text: &str) -> Result<Table, TomlError> {
    Parser::new(text).parse_document()
}

// ── validation (a line-for-line port of `_apply_config_tables`) ───────

fn as_table<'a>(value: &'a Value, setting: &str, path: &Path) -> Result<&'a Table, ConfigError> {
    match value {
        Value::Table(table) => Ok(table),
        _ => Err(ConfigError::new(
            format!("{setting} must be a TOML table"),
            path,
        )),
    }
}

fn string_list(value: &Value, setting: &str, path: &Path) -> Result<Vec<String>, ConfigError> {
    let Value::Array(items) = value else {
        return Err(ConfigError::new(
            format!("{setting} must be an array of strings"),
            path,
        ));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::String(text) => out.push(text.clone()),
            _ => {
                return Err(ConfigError::new(
                    format!("{setting} must be an array of strings"),
                    path,
                ));
            }
        }
    }
    Ok(out)
}

fn string_table(
    value: &Value,
    setting: &str,
    path: &Path,
) -> Result<Vec<(String, String)>, ConfigError> {
    let Value::Table(table) = value else {
        return Err(ConfigError::new(
            format!("{setting} must be a TOML table"),
            path,
        ));
    };
    let mut out = Vec::with_capacity(table.entries.len());
    for (name, entry) in &table.entries {
        match entry {
            Value::String(text) => out.push((name.clone(), text.clone())),
            _ => {
                return Err(ConfigError::new(
                    format!("{setting} must contain only string values"),
                    path,
                ));
            }
        }
    }
    Ok(out)
}

fn validate_keys(
    table: &Table,
    allowed: &[&str],
    section: &str,
    path: &Path,
) -> Result<(), ConfigError> {
    let mut unknown: Vec<String> = table
        .keys()
        .into_iter()
        .filter(|key| !allowed.contains(&key.as_str()))
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    unknown.sort_unstable();
    Err(ConfigError::new(
        format!("Unknown key(s) in {section}: {}", unknown.join(", ")),
        path,
    ))
}

/// Validate a parsed document into a [`Config`] (reference
/// `_apply_config_tables`).
pub fn config_from_table(root: Table, config_path: &Path) -> Result<Config, ConfigError> {
    let mut config = Config {
        path: Some(config_path.to_path_buf()),
        ..Config::default()
    };

    validate_keys(
        &root,
        &[
            "features", "run", "cli", "scripts", "imports", "compile", "lint",
        ],
        "root",
        config_path,
    )?;

    if let Some(value) = root.get("features") {
        let table = as_table(value, "[features]", config_path)?;
        for (name, enabled) in &table.entries {
            if !FEATURE_DEFAULTS.iter().any(|(known, _)| known == name) {
                let available: Vec<&str> =
                    FEATURE_DEFAULTS.iter().map(|(known, _)| *known).collect();
                return Err(ConfigError::new(
                    format!(
                        "Unknown feature '{name}'. Available features: {}",
                        available.join(", ")
                    ),
                    config_path,
                ));
            }
            let Value::Boolean(flag) = enabled else {
                return Err(ConfigError::new(
                    format!("Feature '{name}' must be true or false"),
                    config_path,
                ));
            };
            config.features.retain(|(known, _)| known != name);
            config.features.push((name.clone(), *flag));
        }
    }

    if let Some(value) = root.get("lint") {
        let table = as_table(value, "[lint]", config_path)?;
        for (name, enabled) in &table.entries {
            if !LINT_RULE_DEFAULTS.iter().any(|(known, _)| known == name) {
                let available: Vec<&str> =
                    LINT_RULE_DEFAULTS.iter().map(|(known, _)| *known).collect();
                return Err(ConfigError::new(
                    format!(
                        "Unknown lint rule '{name}'. Available rules: {}",
                        available.join(", ")
                    ),
                    config_path,
                ));
            }
            let Value::Boolean(flag) = enabled else {
                return Err(ConfigError::new(
                    format!("Lint rule '{name}' must be true or false"),
                    config_path,
                ));
            };
            config.lint.retain(|(known, _)| known != name);
            config.lint.push((name.clone(), *flag));
        }
    }

    if let Some(value) = root.get("cli") {
        let table = as_table(value, "[cli]", config_path)?;
        validate_keys(table, &["default-command", "color"], "[cli]", config_path)?;
        if let Some(default_command) = table.get("default-command") {
            match default_command {
                Value::String(command) if DEFAULT_COMMANDS.contains(&command.as_str()) => {
                    config.default_command.clone_from(command);
                }
                _ => {
                    return Err(ConfigError::new(
                        "[cli].default-command must be 'run', 'check', 'build', or 'compile'",
                        config_path,
                    ));
                }
            }
        }
        if let Some(color) = table.get("color") {
            let Value::String(mode) = color else {
                return Err(ConfigError::new(
                    "[cli].color must be a string",
                    config_path,
                ));
            };
            if !COLOR_MODES.contains(&mode.as_str()) {
                return Err(ConfigError::new(
                    "Color mode must be 'auto', 'always', or 'never'",
                    config_path,
                ));
            }
            config.color.clone_from(mode);
        }
    }

    if let Some(value) = root.get("scripts") {
        let table = as_table(value, "[scripts]", config_path)?;
        for (name, command) in &table.entries {
            let Value::String(command) = command else {
                return Err(ConfigError::new(
                    format!("[scripts].{name} must be a string"),
                    config_path,
                ));
            };
            if command.trim().is_empty() {
                return Err(ConfigError::new(
                    format!("[scripts].{name} must not be empty"),
                    config_path,
                ));
            }
            if BUILTIN_COMMANDS.contains(&name.as_str()) {
                return Err(ConfigError::new(
                    format!("Script name '{name}' conflicts with the built-in '{name}' command"),
                    config_path,
                ));
            }
            if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_whitespace) {
                return Err(ConfigError::new(
                    format!(
                        "Invalid script name '{name}': use a single word without spaces or leading dashes"
                    ),
                    config_path,
                ));
            }
            config.scripts.push((name.clone(), command.clone()));
        }
    }

    if let Some(value) = root.get("imports") {
        let table = as_table(value, "[imports]", config_path)?;
        validate_keys(table, &["default"], "[imports]", config_path)?;
        if let Some(default) = table.get("default") {
            config.default_imports = string_list(default, "[imports].default", config_path)?;
        }
    }

    if let Some(value) = root.get("compile") {
        let table = as_table(value, "[compile]", config_path)?;
        validate_keys(table, &["target", "out"], "[compile]", config_path)?;
        if let Some(target) = table.get("target") {
            let Value::String(target) = target else {
                return Err(ConfigError::new(
                    "[compile].target must be a string",
                    config_path,
                ));
            };
            config.compile_target.clone_from(target);
        }
        if let Some(out) = table.get("out") {
            let Value::String(out) = out else {
                return Err(ConfigError::new(
                    "[compile].out must be a string",
                    config_path,
                ));
            };
            config.compile_out.clone_from(out);
        }
    }

    if let Some(value) = root.get("run") {
        let table = as_table(value, "[run]", config_path)?;
        validate_keys(
            table,
            &["args", "environment", "profiles"],
            "[run]",
            config_path,
        )?;
        if let Some(args) = table.get("args") {
            config.run_arguments = string_list(args, "[run].args", config_path)?;
        }
        if let Some(environment) = table.get("environment") {
            config.environment = string_table(environment, "[run].environment", config_path)?;
        }
        if let Some(profiles) = table.get("profiles") {
            let profiles = as_table(profiles, "[run.profiles]", config_path)?;
            for (name, profile) in &profiles.entries {
                let profile = as_table(profile, &format!("Profile '{name}'"), config_path)?;
                validate_keys(
                    profile,
                    &["args", "environment"],
                    &format!("[run.profiles.{name}]"),
                    config_path,
                )?;
                let arguments = match profile.get("args") {
                    Some(args) => {
                        string_list(args, &format!("[run.profiles.{name}].args"), config_path)?
                    }
                    None => Vec::new(),
                };
                let environment = match profile.get("environment") {
                    Some(environment) => string_table(
                        environment,
                        &format!("[run.profiles.{name}].environment"),
                        config_path,
                    )?,
                    None => Vec::new(),
                };
                config.profiles.push((
                    name.clone(),
                    RunProfile {
                        arguments,
                        environment,
                    },
                ));
            }
        }
    }

    Ok(config)
}

/// Parse and validate configuration text already read from `path`.
pub fn config_from_str(text: &str, path: &Path) -> Result<Config, ConfigError> {
    match parse(text) {
        Ok(root) => config_from_table(root, path),
        Err(error) => Err(ConfigError {
            message: format!("Invalid TOML: {}", error.message),
            path: path.to_path_buf(),
            line: error.line,
            column: error.column,
        }),
    }
}

/// Walk `directory` and its parents for an `x.toml` (reference
/// `discover_config`).
///
/// The port also accepts a named project config, `x.<project>.toml`, when
/// no `x.toml` is present (the file `x init` writes). `x.toml` always
/// wins; among named configs the lexicographically first is used, and the
/// repo's `x.test.toml` is never treated as a project config.
#[cfg(not(target_arch = "wasm32"))]
pub fn discover_config(directory: &Path) -> Option<PathBuf> {
    let mut current = Some(directory);
    while let Some(directory) = current {
        let candidate = directory.join("x.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
        if let Some(named) = named_project_config(directory) {
            return Some(named);
        }
        current = directory.parent();
    }
    None
}

/// `x.<name>.toml` in `directory`, ignoring `x.toml` and `x.test.toml`.
/// Deterministic when several exist (first by file name).
#[cfg(not(target_arch = "wasm32"))]
fn named_project_config(directory: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with("x.") && name.ends_with(".toml") && name != "x.test.toml"
                })
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// Read, parse, and validate the configuration file at `path`
/// (reference `load_config`).
#[cfg(not(target_arch = "wasm32"))]
pub fn load_config(path: &Path) -> Result<Config, ConfigError> {
    let resolved = resolve_path(path);
    match std::fs::read_to_string(&resolved) {
        Ok(text) => config_from_str(&text, &resolved),
        Err(error) => Err(ConfigError::new(
            format!(
                "Cannot read configuration: {}",
                io_error_text(&error, &resolved)
            ),
            &resolved,
        )),
    }
}

/// `Path.resolve()` for a possibly missing path: make it absolute
/// against the working directory and collapse `.`/`..` lexically (the
/// reference resolves symlinks too; a lexical resolve is what the error
/// messages need).
#[cfg(not(target_arch = "wasm32"))]
pub fn resolve_path(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `OSError.strerror` styling: `[Errno 2] No such file or directory:
/// '/path'`. Common errnos are spelled exactly like `CPython`'s; the rest
/// fall back to Rust's `Display` (a documented divergence).
#[cfg(not(target_arch = "wasm32"))]
fn io_error_text(error: &std::io::Error, path: &Path) -> String {
    let text = match error.raw_os_error() {
        Some(2) => "No such file or directory".to_string(),
        Some(13) => "Permission denied".to_string(),
        Some(20) => "Not a directory".to_string(),
        Some(21) => "Is a directory".to_string(),
        Some(code) => format!("{error} (os error {code})"),
        None => error.to_string(),
    };
    match error.raw_os_error() {
        Some(code) => format!("[Errno {code}] {text}: '{}'", path.display()),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_configs_parse_and_validate() {
        for text in [include_str!("../x.toml"), include_str!("../x.test.toml")] {
            let config = config_from_str(text, Path::new("x.toml")).expect("valid config");
            assert_eq!(config.default_command, "run");
            assert_eq!(config.color, "auto");
        }
    }

    #[test]
    fn root_x_toml_scripts_and_run_args_are_read() {
        let config =
            config_from_str(include_str!("../x.toml"), Path::new("x.toml")).expect("valid config");
        assert_eq!(
            config.script("dev"),
            Some("x --watch format"),
            "scripts table must load"
        );
        assert_eq!(
            config.available_scripts(),
            "dev, playground, playground-check, playground-watch"
        );
        assert_eq!(config.run_arguments, [] as [std::string::String; 0]);
        assert_eq!(
            config.environment,
            vec![("X_PROJECT".to_string(), "x-language".to_string())]
        );
        assert!(config.enabled("primitive_aliases"));
        assert!(!config.enabled("strict_typing"));
    }

    #[test]
    fn test_config_compile_table_is_read() {
        let config = config_from_str(include_str!("../x.test.toml"), Path::new("x.test.toml"))
            .expect("valid config");
        assert_eq!(config.compile_target, "typescript");
        assert_eq!(config.compile_out, "dist/main.ts");
        assert_eq!(config.default_imports.len(), 33);
    }

    #[test]
    fn malformed_toml_reports_the_reference_location() {
        let error = config_from_str("this is [not valid toml\n", Path::new("x.toml")).unwrap_err();
        assert_eq!(
            error.message,
            "Invalid TOML: Expected '=' after a key in a key/value pair (at line 1, column 6)"
        );
        assert_eq!(error.line, Some(1));
        assert_eq!(error.column, Some(6));
    }

    #[test]
    fn unknown_root_key_matches_the_reference_message() {
        let error = config_from_str("[entry]\nmain = \"x\"\n", Path::new("x.toml")).unwrap_err();
        assert_eq!(error.message, "Unknown key(s) in root: entry");
    }
}
