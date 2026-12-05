//! Template-literal scanning helpers, shared by the scanner and the parser.
//!
//! Template literals are the one place where X's lexer and parser have to
//! agree on how text is cut up: the scanner keeps a template's interpolations
//! verbatim (`` {expr} ``) and the parser re-scans that text with the helpers
//! here.  Everything is iterative — deeply nested templates cannot exhaust the
//! call stack.

/// How a scan for a template interpolation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationStatus {
    /// The matching ``}`` was found; it sits at the returned index.
    Closed,
    /// Input ended before the matching ``}``.
    Unterminated,
    /// The backtick at the returned index terminates the *enclosing*
    /// template instead of opening a nested one.
    EndsTemplate,
    /// Nesting ran past [`MAX_TEMPLATE_NESTING`], the counterpart of the
    /// reference's `RecursionError` while scanning a template.
    TooDeep,
}

/// Deepest frame stack [`scan_template_interpolation`] will build.
///
/// The reference walks nested templates with mutual recursion and lets its
/// interpreter's recursion limit abort the scan, which for the suite's
/// nested-template stress source trips at `n == 498`.  The frames tracked here line up
/// one-for-one with those Python frames, so the same budget reproduces the
/// reference's `Template literals are nested too deeply` boundary instead of
/// scanning the whole input and reporting a merely unterminated template.
const MAX_TEMPLATE_NESTING: usize = 995;

/// Finds the ``}`` closing an interpolation that opened at `start`.
///
/// `start` is the index right after the opening ``{``.  Nested braces, quoted
/// strings, comments, and nested template literals are skipped so their
/// braces are not mistaken for the end of the interpolation.
#[must_use]
pub fn scan_template_interpolation(text: &str, start: usize) -> (InterpolationStatus, usize) {
    /// What the scanner is currently inside.
    enum Frame {
        /// The expression between ``{`` and ``}``.
        Interpolation,
        /// A nested template literal, remembering where its backtick was.
        Template { opened_at: usize },
    }

    let mut frames = vec![Frame::Interpolation];
    let mut position = start;

    while position < text.len() {
        if frames.len() > MAX_TEMPLATE_NESTING {
            return (InterpolationStatus::TooDeep, position);
        }
        let Some((character, width)) = char_at(text, position) else {
            break;
        };
        if matches!(frames.last(), Some(Frame::Template { .. })) {
            match character {
                '\\' => {
                    position += 1;
                    if let Some((_, escaped_width)) = char_at(text, position) {
                        position += escaped_width;
                    }
                }
                '`' => {
                    frames.pop();
                    position += 1;
                }
                '{' if text[position + 1..].starts_with('{') => position += 2,
                '{' => {
                    frames.push(Frame::Interpolation);
                    position += 1;
                }
                _ => position += width,
            }
        } else {
            match character {
                '\'' | '"' => match skip_quoted(text, position) {
                    Some(next) => position = next,
                    None => break,
                },
                '`' => {
                    frames.push(Frame::Template {
                        opened_at: position,
                    });
                    position += 1;
                }
                '/' if text[position + 1..].starts_with('/') => {
                    position = match text[position..].find('\n') {
                        Some(offset) => position + offset + 1,
                        None => text.len(),
                    };
                }
                '/' if text[position + 1..].starts_with('*') => {
                    match text[position + 2..].find("*/") {
                        Some(offset) => position += 2 + offset + 2,
                        None => break,
                    }
                }
                '{' => {
                    frames.push(Frame::Interpolation);
                    position += 1;
                }
                '}' => {
                    frames.pop();
                    if frames.is_empty() {
                        return (InterpolationStatus::Closed, position);
                    }
                    position += 1;
                }
                _ => position += width,
            }
        }
    }

    // The scan ran out of input.  If a nested template was open, its backtick
    // ends the enclosing template; otherwise the interpolation is unclosed.
    let outermost_template = frames.iter().find_map(|frame| match frame {
        Frame::Template { opened_at } => Some(*opened_at),
        Frame::Interpolation => None,
    });
    match outermost_template {
        Some(opened_at) => (InterpolationStatus::EndsTemplate, opened_at),
        None => (InterpolationStatus::Unterminated, text.len()),
    }
}

/// Index after the quote closing at `start`, or the newline an unterminated
/// quote ran into, or `None` when input ends first.
fn skip_quoted(text: &str, start: usize) -> Option<usize> {
    let (quote, quote_width) = char_at(text, start)?;
    let mut position = start + quote_width;
    while position < text.len() {
        let (character, width) = char_at(text, position)?;
        if character == '\\' {
            position += 1;
            let (_, escaped_width) = char_at(text, position)?;
            position += escaped_width;
            continue;
        }
        if character == quote {
            return Some(position + width);
        }
        if character == '\n' {
            return Some(position);
        }
        position += width;
    }
    None
}

/// The character at a byte index and its UTF-8 width, or `None` when the
/// index is not on a character boundary.
fn char_at(text: &str, index: usize) -> Option<(char, usize)> {
    let character = text[index..].chars().next()?;
    Some((character, character.len_utf8()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_closing_brace() {
        let (status, index) = scan_template_interpolation("a + b} rest", 0);
        assert_eq!(status, InterpolationStatus::Closed);
        assert_eq!(index, 5);
    }

    #[test]
    fn nested_braces_are_skipped() {
        let (status, index) = scan_template_interpolation("f({ x: 1 })} tail", 0);
        assert_eq!(status, InterpolationStatus::Closed);
        assert_eq!(index, 11);
    }

    #[test]
    fn strings_and_comments_do_not_hide_braces() {
        let (status, index) = scan_template_interpolation("\"}\" + `}` + /* } */ 1}", 0);
        assert_eq!(status, InterpolationStatus::Closed);
        assert_eq!(index, 21);
    }

    #[test]
    fn nested_template_is_skipped_inside_an_interpolation() {
        let (status, index) = scan_template_interpolation("`inner }` + 1}", 0);
        assert_eq!(status, InterpolationStatus::Closed);
        assert_eq!(index, 13);
    }

    #[test]
    fn unclosed_interpolation_reports_unterminated() {
        let text = "value + 1";
        let (status, index) = scan_template_interpolation(text, 0);
        assert_eq!(status, InterpolationStatus::Unterminated);
        assert_eq!(index, text.len());
    }

    #[test]
    fn unterminated_nested_template_ends_the_enclosing_one() {
        let text = "value ` dangling";
        let (status, index) = scan_template_interpolation(text, 0);
        assert_eq!(status, InterpolationStatus::EndsTemplate);
        assert_eq!(index, 6);
    }
}
