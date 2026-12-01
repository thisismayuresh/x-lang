//! Line/column positions and the spans that tie AST nodes to source text.

/// A 1-based line/column position in a source file.
///
/// Columns count characters (Unicode scalar values), matching how the
/// reference implementation reports positions to users.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

impl Position {
    /// Creates a position from a 1-based line and column.
    #[must_use]
    pub const fn new(line: u32, column: u32) -> Self {
        Self { line, column }
    }
}

impl std::fmt::Display for Position {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}

/// The region of source text a node or token came from.
///
/// `start` is the first character and `end` the last character the node
/// covers (both inclusive). Spans are always on one line unless a construct
/// spans several; renderers fall back to underlining the start position when
/// the region crosses line boundaries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: Position,
    pub end: Position,
}

impl Span {
    /// Creates a span from two positions.
    #[must_use]
    pub const fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    /// A zero-width span at `line`/`column`.
    #[must_use]
    pub const fn at(line: u32, column: u32) -> Self {
        let position = Position::new(line, column);
        Self {
            start: position,
            end: position,
        }
    }

    /// Smallest span covering both `self` and `other`.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

impl std::fmt::Display for Span {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.start.line == self.end.line {
            write!(formatter, "{}..{}", self.start, self.end.column)
        } else {
            write!(formatter, "{}..{}", self.start, self.end)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_takes_the_widest_range() {
        let inner = Span::at(3, 4);
        let outer = Span::new(Position::new(1, 2), Position::new(9, 1));
        assert_eq!(inner.merge(outer), outer);
        assert_eq!(outer.merge(inner), outer);
    }
}
