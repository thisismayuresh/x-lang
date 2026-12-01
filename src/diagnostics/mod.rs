//! Source positions, spans, and diagnostics shared by every compiler stage.
//!
//! Every stage of the pipeline (lexing, parsing, compiling, running) reports
//! problems as [`Diagnostic`]s carrying a [`Span`], so the CLI can render all
//! of them the same way regardless of where they were produced.

mod diagnostic;
mod span;

pub use diagnostic::{Diagnostic, Severity};
pub use span::{Position, Span};
