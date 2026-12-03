//! Guards the DOT reader so a hostile file cannot hang the parser.
//!
//! `dot-parser` 0.6.1 uses a Pest grammar. Nested `{` groups are parsed by
//! recursion, and the time grows without a bound as the depth grows. Project
//! graphs in this repository have a depth of 2 or less. Depth 8 is allowed;
//! depth 14 already runs for more than 3 seconds on this parser.

use dot_parser::ast;
use std::fs;
use std::path::Path;

/// Greatest brace depth the reader will pass to the parser.
// ss[impl tooling.dot-reader-bound]
pub const MAX_DOT_BRACE_DEPTH: usize = 8;

/// Returns the greatest `{` / `}` depth, ignoring comments, quoted strings, and HTML labels.
// ss[impl tooling.dot-reader-bound]
pub fn brace_depth_outside_literals(input: &str) -> usize {
    #[derive(Clone, Copy)]
    enum State {
        Normal,
        String,
        LineComment,
        BlockComment,
        Html,
    }
    let mut state = State::Normal;
    let mut depth = 0usize;
    let mut max = 0usize;
    let mut at_line_start = true;
    let mut html_depth = 0usize;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match state {
            State::Normal => match c {
                '"' => {
                    state = State::String;
                    at_line_start = false;
                }
                '<' => {
                    state = State::Html;
                    html_depth = 1;
                    at_line_start = false;
                }
                '/' => match chars.peek() {
                    Some('/') => {
                        chars.next();
                        state = State::LineComment;
                    }
                    Some('*') => {
                        chars.next();
                        state = State::BlockComment;
                    }
                    _ => at_line_start = false,
                },
                '#' if at_line_start => state = State::LineComment,
                '{' => {
                    depth += 1;
                    if depth > max {
                        max = depth;
                    }
                    at_line_start = false;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    at_line_start = false;
                }
                '\n' => at_line_start = true,
                c if c.is_whitespace() => {}
                _ => at_line_start = false,
            },
            State::String => {
                if c == '\\' {
                    let _ = chars.next();
                } else if c == '"' {
                    state = State::Normal;
                }
                at_line_start = false;
            }
            State::LineComment => {
                if c == '\n' {
                    state = State::Normal;
                    at_line_start = true;
                }
            }
            State::BlockComment => {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    state = State::Normal;
                }
                if c == '\n' {
                    at_line_start = true;
                }
            }
            State::Html => {
                if c == '<' {
                    html_depth += 1;
                } else if c == '>' {
                    html_depth = html_depth.saturating_sub(1);
                    if html_depth == 0 {
                        state = State::Normal;
                    }
                }
                at_line_start = false;
            }
        }
    }
    max
}

/// Refuses input whose brace depth is greater than [`MAX_DOT_BRACE_DEPTH`].
// ss[impl tooling.dot-reader-bound]
pub fn reject_if_too_deep(input: &str) -> Result<(), String> {
    let depth = brace_depth_outside_literals(input);
    if depth > MAX_DOT_BRACE_DEPTH {
        Err(format!(
            "DOT brace depth {depth} is greater than {MAX_DOT_BRACE_DEPTH}; the file is refused so the parser cannot hang"
        ))
    } else {
        Ok(())
    }
}

/// Reads a DOT file, refuses excess brace depth, then parses it.
// ss[impl tooling.dot-reader-bound]
pub fn load_dot_graph<P: AsRef<Path>>(path: P) -> Result<ast::Graph<(String, String)>, String> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    reject_if_too_deep(&text)?;
    ast::Graph::from_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
// ss[related tooling.dot-reader-bound]
mod tests {
    use super::*;

    #[test]
    // ss[verify tooling.dot-reader-bound]
    fn braces_in_strings_comments_and_html_do_not_count() {
        let input = r#"
digraph G {
    // {{{{{{
    /* {{{{{{ */
    # {{{{{{
    A [label="{{{{{{", xlabel=<<table>{row}</table>>];
}
"#;
        assert_eq!(brace_depth_outside_literals(input), 1);
        assert!(reject_if_too_deep(input).is_ok());
    }

    #[test]
    // ss[verify tooling.dot-reader-bound]
    fn depth_eight_is_allowed_and_sixteen_is_refused() {
        let closed_8 = format!(
            "digraph G {{ {} a {} }}",
            "{".repeat(7),
            "}".repeat(7)
        );
        assert_eq!(brace_depth_outside_literals(&closed_8), 8);
        assert!(reject_if_too_deep(&closed_8).is_ok());

        let unclosed_16 = format!("digraph G {{ a -> b{}", "{".repeat(16));
        assert!(brace_depth_outside_literals(&unclosed_16) > MAX_DOT_BRACE_DEPTH);
        let err = reject_if_too_deep(&unclosed_16).expect_err("must refuse");
        assert!(err.contains("refused"), "{err}");
    }


    #[test]
    // ss[verify tooling.dot-reader-bound]
    fn fuzz_timeout_inputs_are_refused_quickly() {
        let timeout = include_str!("../tests/fixtures/timeout-nested-braces.dot");
        let slow = include_str!("../tests/fixtures/slow-unit-nested-braces.dot");
        let start = std::time::Instant::now();
        assert!(reject_if_too_deep(timeout).is_err(), "95 nested braces must be refused");
        assert!(reject_if_too_deep(slow).is_err(), "15 nested braces must be refused");
        assert!(start.elapsed().as_millis() < 200, "the guard must not call the parser");
    }
}
