//! Line data of a source text: the line index, blank lines, and protected
//! lines.

use std::any::Any;

use rushdown::ast::{Arena, KindData, NodeRef, TypeData};
use rushdown::text::{Lines, Segment};
use rushdown_meta::MetaBlock;

use crate::diagram::Diagram;

/// The start offset of each line of a text. A line ends after `\n` or at the
/// end of the text. A text that ends with `\n` has no empty last line. An
/// empty text has one empty line.
#[derive(Debug)]
pub(super) struct LineIndex {
    starts: Vec<usize>,
    len: usize,
}

impl LineIndex {
    pub(super) fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.match_indices('\n')
                .map(|(index, _)| index + 1)
                .filter(|&start| start < text.len()),
        );
        Self {
            starts,
            len: text.len(),
        }
    }

    /// Returns the number of lines. It is at least 1.
    pub(super) fn count(&self) -> usize {
        self.starts.len()
    }

    /// Returns the start offset of line `line` (0-based).
    pub(super) fn start(&self, line: usize) -> usize {
        self.starts[line]
    }

    /// Returns the start of the next line, or the text length for the last
    /// line. The range `start(line)..end(line)` includes the line end.
    pub(super) fn end(&self, line: usize) -> usize {
        self.starts.get(line + 1).copied().unwrap_or(self.len)
    }

    /// Returns the line that holds byte `offset`. The text length is in the
    /// last line.
    pub(super) fn line_of(&self, offset: usize) -> usize {
        self.starts.partition_point(|&start| start <= offset) - 1
    }
}

/// Returns true when `line` has only spaces, tabs, and line end bytes. The
/// parser reads a line of these bytes as a blank line.
pub(super) fn is_blank(line: &str) -> bool {
    line.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// Returns one entry for each line of `lines`: true when no whitespace rule
/// changes the line. These lines are protected:
///
/// - the lines before `body_start` (the front matter);
/// - the lines of a CodeBlock, an HtmlBlock, a MetaBlock, or a Diagram, from
///   the smaller of the line of its `pos()` and the line of its first value
///   segment, to the line of the start of its last value segment;
/// - the lines of a Table, from the line of its `pos()` to the last line
///   with a `pos()` or a block segment in its subtree (the bottom border of
///   a grid table and the bottom rule of a multiline table are not in the
///   subtree);
/// - the lines of a Paragraph, from its first segment to its last segment.
pub(super) fn protected_lines(
    arena: &Arena,
    root: NodeRef,
    lines: &LineIndex,
    body_start: usize,
) -> Vec<bool> {
    let mut protected: Vec<bool> = (0..lines.count())
        .map(|line| lines.start(line) < body_start)
        .collect();
    let mut stack = vec![root];
    while let Some(node_ref) = stack.pop() {
        if let Some((first, last)) = protected_range(arena, node_ref, lines) {
            protected[first..=last.max(first)].fill(true);
        }
        let node = &arena[node_ref];
        if matches!(node.type_data(), TypeData::Block(_)) {
            stack.extend(node.children(arena));
        }
    }
    protected
}

/// Returns the first line and the last line that `node_ref` protects.
fn protected_range(arena: &Arena, node_ref: NodeRef, lines: &LineIndex) -> Option<(usize, usize)> {
    let node = &arena[node_ref];
    let pos_line = node.pos().map(|pos| lines.line_of(pos));
    let value = match node.kind_data() {
        KindData::CodeBlock(code) => line_segments(code.value()),
        KindData::HtmlBlock(html) => line_segments(html.value()),
        KindData::Table(_) => return Some((pos_line?, last_line(arena, node_ref, lines)?)),
        KindData::Paragraph(_) => {
            let TypeData::Block(block) = node.type_data() else {
                return None;
            };
            let segments = block.source();
            return Some((
                lines.line_of(segments.first()?.start()),
                lines.line_of(segments.last()?.start()),
            ));
        }
        KindData::Extension(ext) => {
            let any = ext.as_ref() as &dyn Any;
            if let Some(diagram) = any.downcast_ref::<Diagram>() {
                line_segments(diagram.value())
            } else {
                any.downcast_ref::<MetaBlock>()?.value()
            }
        }
        _ => return None,
    };
    match (value.first(), value.last()) {
        (Some(first), Some(last)) => {
            let first = lines.line_of(first.start());
            Some((
                pos_line.map_or(first, |line| line.min(first)),
                lines.line_of(last.start()),
            ))
        }
        _ => pos_line.map(|line| (line, line)),
    }
}

/// Returns the source segments of a block value.
fn line_segments(value: &Lines) -> &[Segment] {
    match value {
        Lines::Segments(segments) => segments,
        _ => &[],
    }
}

/// Returns the largest line of a `pos()` or a block segment in the subtree
/// of `node_ref`.
fn last_line(arena: &Arena, node_ref: NodeRef, lines: &LineIndex) -> Option<usize> {
    let node = &arena[node_ref];
    let segments = match node.type_data() {
        TypeData::Block(block) => block.source(),
        _ => &[],
    };
    node.children(arena)
        .filter_map(|child| last_line(arena, child, lines))
        .chain(node.pos().map(|pos| lines.line_of(pos)))
        .chain(
            segments
                .iter()
                .map(|segment| lines.line_of(segment.start())),
        )
        .max()
}

#[cfg(test)]
mod tests {
    use super::LineIndex;
    use crate::fmt::edit::Document;

    #[test]
    fn line_of_and_start_of_each_line() {
        let lines = LineIndex::new("a\nbc\n\nd");
        assert_eq!(lines.count(), 4);
        let starts: Vec<usize> = (0..4).map(|line| lines.start(line)).collect();
        assert_eq!(starts, [0, 2, 5, 6]);
        let ends: Vec<usize> = (0..4).map(|line| lines.end(line)).collect();
        assert_eq!(ends, [2, 5, 6, 7]);
        assert_eq!(lines.line_of(0), 0);
        assert_eq!(lines.line_of(1), 0);
        assert_eq!(lines.line_of(2), 1);
        assert_eq!(lines.line_of(3), 1);
        assert_eq!(lines.line_of(4), 1);
        assert_eq!(lines.line_of(5), 2);
        assert_eq!(lines.line_of(6), 3);
        assert_eq!(lines.line_of(7), 3);
    }

    #[test]
    fn text_with_final_line_end_has_no_empty_last_line() {
        let lines = LineIndex::new("a\n");
        assert_eq!(lines.count(), 1);
        assert_eq!(lines.line_of(2), 0);
        assert_eq!(lines.end(0), 2);
    }

    #[test]
    fn empty_text_has_one_line() {
        let lines = LineIndex::new("");
        assert_eq!(lines.count(), 1);
        assert_eq!((lines.start(0), lines.end(0)), (0, 0));
        assert_eq!(lines.line_of(0), 0);
    }

    #[test]
    fn crlf_line_end_is_part_of_its_line() {
        let lines = LineIndex::new("a\r\nb\r\n");
        assert_eq!(lines.count(), 2);
        assert_eq!((lines.start(0), lines.end(0)), (0, 3));
        assert_eq!((lines.start(1), lines.end(1)), (3, 6));
        assert_eq!(lines.line_of(1), 0);
        assert_eq!(lines.line_of(2), 0);
        assert_eq!(lines.line_of(3), 1);
    }

    #[test]
    fn protected_lines_of_each_block_kind() {
        for (text, want) in [
            ("---\na: 1\n---\n\nText.\n", vec![1, 2, 3, 5]),
            (
                "Para.\n\n    code a\n\n      \n    code b\n\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 9],
            ),
            ("Para.\n\n    code a\n\n\n", vec![1, 3]),
            // The item uses a part of the tab: `pos()` is on line 4, the
            // first value segment is on line 3.
            ("- a\n\n \t    x\n  \n\n- b\n", vec![1, 3, 6]),
            (
                "Para.\n\n```\nx\n\n\n   \ny\n```\n",
                vec![1, 3, 4, 5, 6, 7, 8],
            ),
            (
                "- item\n\n  ```\n  x\n\n\n     \n  y\n  ```\n",
                vec![1, 3, 4, 5, 6, 7, 8],
            ),
            ("Para.\n\n```\ncode\n\n\n", vec![1, 3, 4, 5, 6]),
            (
                "Para.\n\n<pre>\nkeep  this\n\n   \n</pre>\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 7, 9],
            ),
            (
                "Para.\n\n```mermaid\ngraph TD\n\n   \nA-->B\n```\n",
                vec![1, 3, 4, 5, 6, 7],
            ),
            ("> ---\n> a: 1\n>\n> ---\n", vec![1, 2, 3]),
            (
                "Para.\n\n+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 9],
            ),
            (
                "Para.\n\n-------------\n  Head   Two\n------ ------\n  a      b\n\n  c      d\n\
                 -------------\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 7, 8, 11],
            ),
            (
                "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 8],
            ),
            (
                "Para.\n\na|b\n-|-\n1|2\n3|4\n\nNext.\n",
                vec![1, 3, 4, 5, 6, 8],
            ),
            ("a  \nb\\\nc [l](/u \"t  \nx\")\n", vec![1, 2, 3, 4]),
        ] {
            let doc = Document::new(text).unwrap();
            let protected: Vec<usize> = (0..doc.protected.len())
                .filter(|&line| doc.protected[line])
                .map(|line| line + 1)
                .collect();
            assert_eq!(protected, want, "{text:?}");
        }
    }
}
