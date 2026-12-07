//! The whitespace rules: final-line-end, blank-line, and trailing-space.
//! Blank-line and trailing-space do not change a protected line.
//! Blank-line also removes the blank lines between the start of the body and
//! the first block.

use std::ops::Range;

use rushdown::ast::{HeadingKind, KindData, TypeData};

use super::lines::is_blank;
use super::{Document, Edit, RuleOutput};
use crate::fmt::fingerprint;

/// Returns the last line that is protected or not blank, or `None` when each
/// line is blank and not protected.
fn last_content_line(doc: &Document<'_>) -> Option<usize> {
    let lines = &doc.lines;
    (0..lines.count()).rev().find(|&line| {
        doc.protected[line] || !is_blank(&doc.source[lines.start(line)..lines.end(line)])
    })
}

/// Returns the length of the line end of `line`: 2 for `\r\n`, 1 for `\n`,
/// 0 when the line has no line end.
fn line_end_len(line: &str) -> usize {
    if line.ends_with("\r\n") {
        2
    } else if line.ends_with('\n') {
        1
    } else {
        0
    }
}

/// The final-line-end rule: the text ends with one line end. The blank lines
/// after the last line that is protected or not blank are removed. A
/// protected last line without a line end also gets one.
pub(super) fn final_line_end(doc: &Document<'_>) -> RuleOutput {
    let source = doc.source;
    let lines = &doc.lines;
    let edit = match last_content_line(doc) {
        None => Edit {
            range: 0..source.len(),
            text: doc.line_end.to_string(),
        },
        Some(line) => {
            let end = lines.end(line);
            if source[..end].ends_with('\n') {
                Edit {
                    range: end..source.len(),
                    text: String::new(),
                }
            } else {
                Edit {
                    range: end..end,
                    text: doc.line_end.to_string(),
                }
            }
        }
    };
    RuleOutput {
        edits: vec![edit],
        not_formatted: Vec::new(),
    }
}

/// Returns true when line `line` is not protected and has only spaces and
/// tabs before its line end. A line with a `\r` that is not part of a `\r\n`
/// line end gives false.
fn qualifies(doc: &Document<'_>, line: usize) -> bool {
    let text = &doc.source[doc.lines.start(line)..doc.lines.end(line)];
    !doc.protected[line]
        && text[..text.len() - line_end_len(text)]
            .bytes()
            .all(|b| matches!(b, b' ' | b'\t'))
}

/// Returns the lines from the start of the body to the line before the
/// first block, when the blank-line rule removes them: the body has at
/// least one line before the first block, each of these lines qualifies,
/// and the removal keeps the blocks.
pub(super) fn start_lines(doc: &Document<'_>) -> Option<Range<usize>> {
    let first_block = *doc.block_lines.first()?;
    let first = doc.lines.line_of(doc.body_start);
    let removable = first < first_block
        && (first..first_block).all(|line| qualifies(doc, line))
        && keeps_blocks(doc, first_block);
    removable.then_some(first..first_block)
}

/// Returns true when the text gives the same blocks without the lines
/// before line `first_block`. With front matter, this is always true: the
/// parser reads each front matter line as a blank line. Without front
/// matter, the text from line `first_block` must give the same blocks: a
/// first line of `-` characters can start front matter or a metadata block.
fn keeps_blocks(doc: &Document<'_>, first_block: usize) -> bool {
    if doc.body_start > 0 {
        return true;
    }
    let rest = &doc.source[doc.lines.start(first_block)..];
    let (arena, root) = fingerprint::parse(rest);
    fingerprint::tree_fingerprints(&arena, root, rest) == doc.fingerprints
}

/// The blank-line rule: a line of only spaces and tabs becomes an empty
/// line, and a run of such lines becomes one empty line. The rule applies to
/// the lines before the last line that is protected or not blank, and only
/// to lines that are not protected. The empty line gets the line end of the
/// first line of the run. A line with a `\r` that is not part of a `\r\n`
/// line end does not change. The run of `start_lines` is removed.
pub(super) fn blank_line(doc: &Document<'_>) -> RuleOutput {
    let source = doc.source;
    let lines = &doc.lines;
    let Some(last) = last_content_line(doc) else {
        return RuleOutput::default();
    };
    let start = start_lines(doc);

    let mut edits = Vec::new();
    let mut line = 0;
    while line < last {
        if !qualifies(doc, line) {
            line += 1;
            continue;
        }
        let first = line;
        while line + 1 < last && qualifies(doc, line + 1) {
            line += 1;
        }
        let text = &source[lines.start(first)..lines.end(first)];
        let text = if start == Some(first..line + 1) {
            String::new()
        } else {
            text[text.len() - line_end_len(text)..].to_string()
        };
        edits.push(Edit {
            range: lines.start(first)..lines.end(line),
            text,
        });
        line += 1;
    }
    RuleOutput {
        edits,
        not_formatted: Vec::new(),
    }
}

/// The trailing-space rule: the spaces and tabs at the end of an ATX heading
/// line are removed. The line of a heading is the line of its first segment.
/// A heading without a segment uses the line of its `pos()` only when its
/// parent is the Document: in a container that uses a part of a tab, that
/// `pos()` can be on the next line. A line with a `\r` after the text and
/// before its trailing spaces and tabs does not change: that `\r` is not a
/// line end.
pub(super) fn trailing_space(doc: &Document<'_>) -> RuleOutput {
    let source = doc.source;
    let lines = &doc.lines;
    let arena = &doc.arena;
    let mut edits = Vec::new();
    let mut stack = vec![doc.root];
    while let Some(node_ref) = stack.pop() {
        let node = &arena[node_ref];
        let TypeData::Block(block) = node.type_data() else {
            continue;
        };
        stack.extend(node.children(arena));
        let KindData::Heading(heading) = node.kind_data() else {
            continue;
        };
        if !matches!(heading.heading_kind(), HeadingKind::Atx) {
            continue;
        }
        let line = match block.source().first() {
            Some(segment) => lines.line_of(segment.start()),
            None if node.parent() == Some(doc.root) => match node.pos() {
                Some(pos) => lines.line_of(pos),
                None => continue,
            },
            None => continue,
        };
        if doc.protected[line] {
            continue;
        }
        let text = &source[lines.start(line)..lines.end(line)];
        let content = &text[..text.len() - line_end_len(text)];
        let kept = content.trim_end_matches([' ', '\t']);
        if kept.ends_with('\r') {
            continue;
        }
        let start = lines.start(line) + kept.len();
        edits.push(Edit {
            range: start..lines.start(line) + content.len(),
            text: String::new(),
        });
    }
    RuleOutput {
        edits,
        not_formatted: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use crate::fmt::edit::{format_source, Formatted, NotFormatted, NOT_ONE_PARAGRAPH};
    use crate::fmt::generate::{first_in_each_container, in_each_container};

    fn format(input: &str) -> Formatted {
        format_source(input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"))
    }

    /// Checks that `input` gives `want` with no block that is not formatted,
    /// and that a second format does not change `want`.
    fn assert_formats(input: &str, want: &str) {
        let formatted = format(input);
        assert_eq!(formatted.text, want, "{input:?}");
        assert!(
            formatted.not_formatted.is_empty(),
            "{input:?}: {:?}",
            formatted.not_formatted
        );
        assert_eq!(format(want).text, want, "{input:?}");
    }

    /// Checks that each input of `in_each_container(block)` stays as it is.
    fn assert_stays_in_each_container(block: &[&str]) {
        for (container, input) in in_each_container(block) {
            let formatted = format(&input);
            assert_eq!(formatted.text, input, "{container}");
            assert!(formatted.not_formatted.is_empty(), "{container}");
        }
    }

    #[test]
    fn blank_line_run_becomes_one_empty_line() {
        for (input, want) in [
            ("a\n\n\n\nb\n", "a\n\nb\n"),
            ("a\r\n  \r\n\r\n\r\nb\r\n", "a\r\n\r\nb\r\n"),
        ] {
            assert_formats(input, want);
        }
    }

    #[test]
    fn blank_lines_at_body_start_are_removed() {
        for (input, want) in [
            ("\n\n\nText.\n", "Text.\n"),
            ("  \n\t\n# H\n", "# H\n"),
            ("\r\n\r\nText.\r\n", "Text.\r\n"),
            ("\n\r\nText.\n", "Text.\n"),
            ("---\na: 1\n---\n\n\nText.\n", "---\na: 1\n---\nText.\n"),
            (
                "---\na: 1\n\n\nb: 2\n---\n\n\n\nText.\n",
                "---\na: 1\n\n\nb: 2\n---\nText.\n",
            ),
            (
                "---\na: 1\n---\n\n---\nText.\n",
                "---\na: 1\n---\n---\nText.\n",
            ),
            (
                "---\na: 1\n---\n\n\n    code\n",
                "---\na: 1\n---\n    code\n",
            ),
            (
                "\n\n   a | b\n---|---\n1|2\n",
                "a   | b\n--- | ---\n1   | 2\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// The blank lines before the first block go at the top level and in
    /// each container, with and without front matter. Each block is the
    /// first block of the container, and the rules do not change it. Thus
    /// the output is the input without the blank lines.
    #[test]
    fn blank_lines_before_first_block_in_each_container_are_removed() {
        let blocks: [&[&str]; 8] = [
            &["Para."],
            &["```", "x", "```"],
            &["<pre>", "x", "</pre>"],
            &["| a   | b   |", "| --- | --- |", "| 1   | 2   |"],
            &["+---+---+", "| a | b |", "+---+---+"],
            &["# H"],
            &["***"],
            &["Table: Cap", "", "| a   |", "| --- |", "| 1   |"],
        ];
        let front_matter = "---\na: 1\n---\n";
        for block in blocks {
            for (container, want) in first_in_each_container(block) {
                // The first block of a task list item is the paragraph of
                // its check box. A grid table on the line of a footnote label
                // is a paragraph.
                if container == "task list" || (container == "footnote" && block[0] == "+---+---+")
                {
                    continue;
                }
                for (input, want) in [
                    (format!("\n\n{want}"), want.clone()),
                    (
                        format!("{front_matter}\n{want}"),
                        format!("{front_matter}{want}"),
                    ),
                ] {
                    let formatted = format(&input);
                    assert_eq!(formatted.text, want, "{container}: {input:?}");
                    assert!(
                        formatted.not_formatted.is_empty(),
                        "{container}: {input:?}: {:?}",
                        formatted.not_formatted
                    );
                }
            }
        }
    }

    /// Without the blank lines, a first line of `-` characters starts front
    /// matter or a metadata block. A container prefix before it on line 0
    /// also opens a metadata block. The run becomes one empty line.
    #[test]
    fn blank_lines_stay_when_first_line_starts_front_matter() {
        for input in [
            "\n---\nfoo\n",
            "\n-\nfoo\n",
            "\n---\na: 1\n---\nText.\n",
            "\n> ---\n> a: 1\n> ---\n",
            "\n* ---\n",
        ] {
            assert_formats(input, input);
        }
        assert_formats("\n\n--\n", "\n--\n");
    }

    #[test]
    fn blank_line_with_lone_cr_at_body_start_stays() {
        let input = "\n \r \nText.\n";
        assert_formats(input, input);
    }

    #[test]
    fn line_of_spaces_becomes_empty_line() {
        for input in ["a\n   \nb\n", "a\n \t\nb\n"] {
            assert_formats(input, "a\n\nb\n");
        }
    }

    #[test]
    fn fenced_code_blank_lines_stay_in_each_container() {
        assert_stays_in_each_container(&["```", "x", "", "", "   ", "y", "```"]);
    }

    /// In a fenced div, the parser makes the `:::` line after an indented
    /// code block a paragraph. In a fenced div alone, that line closes the
    /// div, so the reflow rule reports the paragraph.
    #[test]
    fn indented_code_blank_lines_stay_in_each_container() {
        for (container, input) in in_each_container(&["    a", "", "", "      ", "    b"]) {
            let formatted = format(&input);
            assert_eq!(formatted.text, input, "{container}");
            let want = if container == "fenced div" {
                vec![NotFormatted {
                    line: 9,
                    reason: NOT_ONE_PARAGRAPH.to_string(),
                }]
            } else {
                Vec::new()
            };
            assert_eq!(formatted.not_formatted, want, "{container}");
        }
    }

    #[test]
    fn html_pre_blank_lines_stay_in_each_container() {
        assert_stays_in_each_container(&["<pre>", "x", "", "", "   ", "</pre>"]);
    }

    #[test]
    fn blank_lines_after_indented_code_are_not_protected() {
        assert_formats(
            "Para.\n\n    code a\n    \n\nNext.\n",
            "Para.\n\n    code a\n\nNext.\n",
        );
    }

    #[test]
    fn hard_line_break_spaces_stay() {
        for input in ["a  \nb\n", "- a  \n  b\n", "> a  \n> b\n", "a  \nb\n===\n"] {
            assert_formats(input, input);
        }
    }

    #[test]
    fn link_title_trailing_spaces_stay() {
        let input = "c [l](/u \"t  \nx\")\n";
        assert_formats(input, input);
    }

    #[test]
    fn atx_heading_trailing_spaces_are_removed() {
        for (input, want) in [
            ("# Head  \n", "# Head\n"),
            ("## Two ##  \n", "## Two ##\n"),
            ("### T {#x}\t\n", "### T {#x}\n"),
            ("#   \n", "#\n"),
            ("> # H  \n", "> # H\n"),
            ("# H  \r\n", "# H\r\n"),
            ("# H  ", "# H\n"),
        ] {
            assert_formats(input, want);
        }
    }

    /// A lone `\r` is not a line end. The spaces before it and after it
    /// stay.
    #[test]
    fn atx_heading_with_lone_cr_before_trailing_spaces_stays() {
        for input in ["# H \r \n", "# H \r\t\r\n"] {
            assert_formats(input, input);
        }
    }

    #[test]
    fn setext_heading_trailing_spaces_stay() {
        let input = "Set  \n===  \n";
        assert_formats(input, input);
    }

    /// In a container that uses a part of a tab, the `pos()` of an empty
    /// heading is on the next line.
    #[test]
    fn empty_heading_after_tab_gets_no_edit() {
        for input in [">\t#\n> x  \n> y\n", ">\t#\n> ***  \n"] {
            assert_formats(input, input);
        }
    }

    #[test]
    fn final_line_end() {
        for (input, want) in [
            ("a", "a\n"),
            ("a\n", "a\n"),
            ("a\n\n\n", "a\n"),
            ("a\n  \n\t\n", "a\n"),
            ("a  ", "a\n"),
            ("", "\n"),
            ("  \n\n", "\n"),
            ("\r\n\r\n", "\r\n"),
            ("a\n\r", "a\n"),
        ] {
            assert_formats(input, want);
        }
    }

    /// The empty lines at the end of an unclosed fence or `<pre>` block are
    /// value lines, so they are protected.
    #[test]
    fn keeps_empty_lines_of_unclosed_code_block_at_end() {
        for input in ["Para.\n\n```\ncode\n\n\n", "Para.\n\n<pre>\nx\n\n\n"] {
            assert_formats(input, input);
        }
    }
}
