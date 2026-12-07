//! Line data of a source text.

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

#[cfg(test)]
mod tests {
    use super::LineIndex;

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
}
