//! Checks one format of a Markdown text: the output is the same document,
//! and a second format gives the same text.

use std::fmt;

use anyhow::Result;

use crate::fmt::fingerprint::block_fingerprints;
use crate::graph::build::split_front_matter;

/// A problem that `check_format` finds.
#[derive(Debug)]
pub(crate) enum Problem {
    /// The format of the input gives an error.
    FormatError(String),
    /// The output is a different document. `index` is the first item that
    /// is different. `None` is a missing item.
    Changed {
        index: usize,
        input: Option<String>,
        output: Option<String>,
    },
    /// The format of the output gives an error.
    SecondFormatError(String),
    /// The format of the output gives a different text.
    Unstable { once: String, twice: String },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::FormatError(error) => write!(f, "format error: {error}"),
            Problem::Changed {
                index,
                input,
                output,
            } => write!(
                f,
                "item {index} changed: input {input:?}, output {output:?}"
            ),
            Problem::SecondFormatError(error) => write!(f, "second format error: {error}"),
            Problem::Unstable { once, twice } => {
                write!(f, "second format changed {once:?} to {twice:?}")
            }
        }
    }
}

/// Formats `input` with `format`, and returns each problem.
pub(crate) fn check_format(input: &str, format: impl Fn(&str) -> Result<String>) -> Vec<Problem> {
    let once = match format(input) {
        Ok(once) => once,
        Err(error) => return vec![Problem::FormatError(format!("{error:#}"))],
    };

    let mut problems = Vec::new();
    let before = document_fingerprints(input);
    let after = document_fingerprints(&once);
    if before != after {
        let index = before
            .iter()
            .zip(&after)
            .position(|(a, b)| a != b)
            .unwrap_or(before.len().min(after.len()));
        problems.push(Problem::Changed {
            index,
            input: before.get(index).cloned(),
            output: after.get(index).cloned(),
        });
    }

    match format(&once) {
        Err(error) => problems.push(Problem::SecondFormatError(format!("{error:#}"))),
        Ok(twice) if twice != once => problems.push(Problem::Unstable { once, twice }),
        Ok(_) => {}
    }
    problems
}

/// Returns the front matter as one item, when the text has it, and then the
/// fingerprints of the body. The item does not include the line end of the
/// closing line. Each front matter line becomes an empty line before the
/// parse, as in the format.
fn document_fingerprints(text: &str) -> Vec<String> {
    let (front_matter, body) = split_front_matter(text);
    match front_matter {
        Some(front_matter) => {
            let body_source = "\n".repeat(front_matter.matches('\n').count()) + body;
            let item = front_matter.strip_suffix('\n').unwrap_or(&front_matter);
            let item = item.strip_suffix('\r').unwrap_or(item);
            let mut items = vec![format!("front matter {item:?}")];
            items.extend(block_fingerprints(&body_source));
            items
        }
        None => block_fingerprints(text),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use anyhow::bail;

    use super::{check_format, Problem};
    use crate::graph::build::split_front_matter;

    #[test]
    fn identity_gives_no_problem() {
        for input in [
            "A paragraph\nof two lines.\n",
            "- one\n- two\n",
            "---\ntitle: x\n---\nText.\n",
        ] {
            let problems = check_format(input, |s| Ok(s.to_string()));
            assert!(problems.is_empty(), "{input:?}: {problems:?}");
        }
    }

    #[test]
    fn format_error_is_the_only_problem() {
        let problems = check_format("Text.\n", |_| bail!("x"));
        assert!(
            matches!(problems.as_slice(), [Problem::FormatError(_)]),
            "{problems:?}"
        );
    }

    #[test]
    fn dropped_word_changes_the_document() {
        let problems = check_format("One two three.\n", |s| Ok(s.replace(" three", "")));
        assert!(
            matches!(problems.as_slice(), [Problem::Changed { index: 0, .. }]),
            "{problems:?}"
        );
    }

    #[test]
    fn added_line_end_is_unstable() {
        let problems = check_format("Text.\n", |s| Ok(format!("{s}\n")));
        assert!(
            matches!(problems.as_slice(), [Problem::Unstable { .. }]),
            "{problems:?}"
        );
    }

    #[test]
    fn changed_front_matter_line_changes_the_first_item() {
        let problems = check_format("---\ntitle: x\n---\nText.\n", |s| {
            Ok(s.replace("title: x", "title: y"))
        });
        assert!(
            matches!(problems.as_slice(), [Problem::Changed { index: 0, .. }]),
            "{problems:?}"
        );
    }

    #[test]
    fn added_final_line_end_after_front_matter_is_no_problem() {
        for input in ["---\na: 1\n---", "---\r\na: 1\r\n---", "---\na: 1\n---\r"] {
            let problems = check_format(input, |s| {
                Ok(if s.ends_with('\n') {
                    s.to_string()
                } else {
                    format!("{s}\n")
                })
            });
            assert!(problems.is_empty(), "{input:?}: {problems:?}");
        }
    }

    #[test]
    fn dropped_front_matter_changes_the_first_item() {
        let problems = check_format("---\na: 1\n---\nText.\n", |s| {
            Ok(split_front_matter(s).1.to_string())
        });
        assert!(
            matches!(
                problems.as_slice(),
                [Problem::Changed {
                    index: 0,
                    input: Some(_),
                    output: Some(_),
                }]
            ),
            "{problems:?}"
        );
    }

    #[test]
    fn added_block_changes_the_list_length() {
        let problems = check_format("Text.\n", |s| {
            Ok(if s.ends_with("More.\n") {
                s.to_string()
            } else {
                format!("{s}\nMore.\n")
            })
        });
        assert!(
            matches!(
                problems.as_slice(),
                [Problem::Changed {
                    index: 1,
                    input: None,
                    output: Some(_),
                }]
            ),
            "{problems:?}"
        );
    }

    #[test]
    fn changed_item_text_names_the_item() {
        let problem = Problem::Changed {
            index: 0,
            input: None,
            output: None,
        };
        assert_eq!(
            problem.to_string(),
            "item 0 changed: input None, output None"
        );
    }

    #[test]
    fn error_of_second_format_is_a_problem() {
        let calls = Cell::new(0);
        let problems = check_format("Text.\n", |s| {
            calls.set(calls.get() + 1);
            if calls.get() > 1 {
                bail!("x");
            }
            Ok(s.to_string())
        });
        assert!(
            matches!(problems.as_slice(), [Problem::SecondFormatError(_)]),
            "{problems:?}"
        );
    }
}
