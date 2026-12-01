//! Runtime errors, mirroring the reference interpreter's `RuntimeErrorX`.

use std::fmt;

/// Where an error was raised (filled in by the VM as it unwinds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub source_name: Option<String>,
    pub line: u32,
    pub column: u32,
    pub end_line: Option<u32>,
    pub end_column: Option<u32>,
}

impl Location {
    /// The single-frame stack entry the reference renders for exceptions:
    /// `at file:line:column`.
    pub fn source_stack(&self) -> String {
        format!(
            "at {}:{}:{}",
            self.source_name.as_deref().unwrap_or("<unknown>"),
            self.line,
            self.column.max(1)
        )
    }
}

impl fmt::Display for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}:{}",
            self.source_name.as_deref().unwrap_or("<unknown>"),
            self.line,
            self.column
        )
    }
}

/// A runtime failure equivalent to the reference's `RuntimeErrorX`.
///
/// `exception_name` is the X-side class of the failure
/// (`"RuntimeException"`, `"TypeException"`, …) and decides which `catch`
/// clauses accept it once the VM wraps this error into an exception value.
#[derive(Clone, Debug, PartialEq)]
pub struct XError {
    pub message: String,
    pub exception_name: String,
    pub location: Option<Location>,
}

impl XError {
    /// A `RuntimeException` with `message`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exception_name: "RuntimeException".to_string(),
            location: None,
        }
    }

    /// An error of a specific X exception class.
    pub fn typed(message: impl Into<String>, exception_name: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exception_name: exception_name.into(),
            location: None,
        }
    }

    /// Attach `location` unless one is already recorded (the reference's
    /// `annotate_error` only fills the first location a diagnostic sees).
    pub fn annotate(&mut self, location: Location) {
        if self.location.is_none() {
            self.location = Some(location);
        }
    }
}

impl fmt::Display for XError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for XError {}
