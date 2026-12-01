//! The diagnostic type every stage reports errors with, plus its renderer.

use super::span::Span;

/// How serious a [`Diagnostic`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Something the user must fix before the program can run.
    Error,
    /// Something worth mentioning that does not stop the program.
    Warning,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Error => formatter.write_str("error"),
            Self::Warning => formatter.write_str("warning"),
        }
    }
}

/// One problem found in the source, located by a [`Span`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub source_name: Option<String>,
}

impl Diagnostic {
    /// An error diagnostic at `span`.
    #[must_use]
    pub fn error(message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            span,
            source_name: None,
        }
    }

    /// A warning diagnostic at `span`.
    #[must_use]
    pub fn warning(message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
            span,
            source_name: None,
        }
    }

    /// Names the file the diagnostic came from (`main.x`, stdin, ...).
    #[must_use]
    pub fn with_source_name(mut self, source_name: impl Into<String>) -> Self {
        self.source_name = Some(source_name.into());
        self
    }

    /// Renders the diagnostic as an annotated source excerpt:
    ///
    /// ```text
    /// error: expected ';' after expression
    ///  --> main.x:3:12
    ///   |
    /// 3 | let x = 1 +
    ///   |            ^
    /// ```
    ///
    /// `source` is the full text of the file the diagnostic points into.
    #[must_use]
    pub fn render(&self, source: &str) -> String {
        use std::fmt::Write as _;

        let mut rendered = String::new();
        // Writing to a String is infallible; the unwrap-free way to say so.
        let _ = writeln!(rendered, "{}: {}", self.severity, self.message);

        match &self.source_name {
            Some(name) => {
                let _ = writeln!(rendered, " --> {name}:{}", self.span.start);
            }
            None => {
                let _ = writeln!(rendered, " --> {}", self.span.start);
            }
        }

        let line_text = source
            .lines()
            .nth(self.span.start.line.saturating_sub(1) as usize);
        let Some(line_text) = line_text else {
            // The span points past the end of the file (an EOF token can);
            // the header alone still tells the user where to look.
            return rendered;
        };

        let line_number = self.span.start.line.to_string();
        let gutter = " ".repeat(line_number.len());
        let _ = writeln!(rendered, "{gutter}|");
        let _ = writeln!(rendered, "{line_number} | {line_text}");
        let _ = writeln!(
            rendered,
            "{gutter} | {} {}",
            self.caret(line_text),
            self.message
        );
        rendered
    }

    /// The `^~~~` marker under `line_text` covering the diagnostic's span.
    fn caret(&self, line_text: &str) -> String {
        let start = self.span.start.column.max(1) - 1;
        let width = if self.span.start.line == self.span.end.line
            && self.span.end.column >= self.span.start.column
        {
            (self.span.end.column - self.span.start.column + 1) as usize
        } else {
            1
        };

        let total_columns = line_text.chars().count();
        // Clamp to the line so a caret never wraps onto the next one.
        let start = start as usize;
        if start >= total_columns {
            return " ".repeat(total_columns) + "^";
        }
        let width = width.min(total_columns - start).max(1);
        format!("{}{}", " ".repeat(start), "^".repeat(width))
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}: {} at {}",
            self.severity, self.message, self.span.start
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::span::Position;

    #[test]
    fn renders_caret_under_the_span() {
        let source = "let x = 1 +\nlet y = 2\n";
        let diagnostic = Diagnostic::error(
            "expected expression after '+'",
            Span::new(Position::new(1, 12), Position::new(1, 12)),
        )
        .with_source_name("main.x");
        let rendered = diagnostic.render(source);
        assert!(rendered.contains("error: expected expression after '+'"));
        assert!(rendered.contains("--> main.x:1:12"));
        let expected_caret_line =
            format!("  | {}^ expected expression after '+'\n", " ".repeat(11));
        assert!(rendered.ends_with(&format!("1 | let x = 1 +\n{expected_caret_line}")));
    }
}
