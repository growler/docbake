//! The format engine. Rules read the source and its AST and give edits. The
//! engine applies the edits and does the document check: it parses the
//! result and removes the edits of each top-level block that the edits
//! change.
//!
//! Only the first parse of the source writes the warnings of the caption
//! transform to stderr. The parses of the candidates, the line parses, and
//! the paragraph checks write no warning. The graph output uses
//! `format_source_quietly`, because the build parse of the source files
//! writes the caption warnings.

mod lines;
mod reflow;
mod table;
mod whitespace;

use std::any::Any;
use std::ops::Range;

use anyhow::{bail, Result};
use rushdown::ast::{Arena, KindData, NodeRef, TypeData};

use self::lines::{protected_lines, LineIndex};
#[cfg(test)]
pub(crate) use self::reflow::{LF_PARSE, NOT_ONE_PARAGRAPH};
use crate::caption::Caption;
use crate::fmt::engine::reject_meta_block;
use crate::fmt::fingerprint;
use crate::graph::build::split_front_matter;

/// A byte range of the source and the text that replaces it. An empty range
/// is an insertion.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    range: Range<usize>,
    text: String,
}

/// A block that the engine does not format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotFormatted {
    /// The 1-based line of the start of the block.
    pub(crate) line: usize,
    pub(crate) reason: String,
}

/// The result of `format_source`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Formatted {
    pub(crate) text: String,
    /// The blocks that are not formatted, in line order.
    pub(crate) not_formatted: Vec<NotFormatted>,
    /// For each applied edit that changes the number of lines: the first
    /// 0-based source line after the edit, and the change of the number of
    /// lines.
    line_shifts: Vec<(usize, isize)>,
}

impl Formatted {
    /// Returns the 1-based line of `text` that holds the start of the source
    /// line `line` (1-based) of a block that is not formatted.
    pub(crate) fn output_line(&self, line: usize) -> usize {
        let shift: isize = self
            .line_shifts
            .iter()
            .filter(|&&(after, _)| after < line)
            .map(|&(_, shift)| shift)
            .sum();
        line.saturating_add_signed(shift)
    }
}

/// The edits of one rule, and the blocks that the rule does not format.
#[derive(Debug, Default)]
struct RuleOutput {
    edits: Vec<Edit>,
    not_formatted: Vec<NotFormatted>,
}

/// An edit and the index of the unit that holds it.
type UnitEdit = (usize, Edit);

/// Reads the source and the AST of a document and gives edits.
type Rule = fn(&Document<'_>) -> RuleOutput;

/// The rules of `format_source`.
const RULES: &[Rule] = &[
    whitespace::final_line_end,
    whitespace::blank_line,
    whitespace::trailing_space,
    reflow::reflow,
    table::table,
];

/// The reason for a block whose parse changes after the format.
const CHANGED: &str = "the format changes the parsed block";

/// The reason for a block that a second format changes.
const UNSTABLE: &str = "a second format changes the block";

/// One parsed text: the source or a candidate.
struct Document<'a> {
    /// The full text. Each AST offset is an offset in this text.
    source: &'a str,
    arena: Arena,
    root: NodeRef,
    lines: LineIndex,
    /// The offset of the first byte after the front matter, or 0.
    body_start: usize,
    /// The protected lines, one entry for each line.
    protected: Vec<bool>,
    /// The line end for a new line break: the line end of the first line, or
    /// `\n` when the text has no line end.
    line_end: &'static str,
    /// The line of the start of each top-level block.
    block_lines: Vec<usize>,
    /// The fingerprint of each top-level block.
    fingerprints: Vec<String>,
}

impl<'a> Document<'a> {
    /// Parses `text`. The front matter lines are blank lines for the parser.
    /// Gives an error when the start lines of the top-level blocks do not
    /// increase.
    fn new(text: &'a str) -> Result<Self> {
        Self::parse(text, fingerprint::parse)
    }

    /// Parses the source `text` as `new` does, and writes the warnings of the
    /// caption transform to stderr.
    fn source(text: &'a str) -> Result<Self> {
        Self::parse(text, fingerprint::parse_with_warnings)
    }

    /// Parses `text` with `parse`. See `new`.
    fn parse(text: &'a str, parse: fn(&str) -> (Arena, NodeRef)) -> Result<Self> {
        let (_, body) = split_front_matter(text);
        let body_start = text.len() - body.len();
        let mut parse_source: String = text.as_bytes()[..body_start]
            .iter()
            .map(|&b| if b == b'\n' { '\n' } else { ' ' })
            .collect();
        parse_source.push_str(body);

        let (arena, root) = parse(&parse_source);
        let fingerprints = fingerprint::tree_fingerprints(&arena, root, &parse_source);
        let lines = LineIndex::new(text);
        let protected = protected_lines(&arena, root, &lines, body_start);

        let mut block_lines: Vec<usize> = Vec::new();
        for child in arena[root].children(&arena) {
            let Some(start) = block_start(&arena, child) else {
                bail!(
                    "the parser gives no position for a {} block",
                    arena[child].kind_data().kind_name()
                );
            };
            let line = lines.line_of(start);
            if let Some(&previous) = block_lines.last() {
                if line <= previous {
                    bail!(
                        "the parser gives the block after line {} a start at line {}",
                        previous + 1,
                        line + 1
                    );
                }
            }
            block_lines.push(line);
        }

        let line_end = match text.find('\n') {
            Some(index) if text[..index].ends_with('\r') => "\r\n",
            _ => "\n",
        };

        Ok(Self {
            source: text,
            arena,
            root,
            lines,
            body_start,
            protected,
            line_end,
            block_lines,
            fingerprints,
        })
    }

    /// Returns the number of units. A text without blocks has one unit.
    fn unit_count(&self) -> usize {
        self.block_lines.len().max(1)
    }

    /// Returns the unit that holds byte `offset`.
    fn unit_of(&self, offset: usize) -> usize {
        let line = self.lines.line_of(offset);
        self.block_lines
            .partition_point(|&start| start <= line)
            .saturating_sub(1)
    }

    /// Returns the offset after the last byte of unit `unit`.
    fn unit_end(&self, unit: usize) -> usize {
        self.block_lines
            .get(unit + 1)
            .map_or(self.source.len(), |&line| self.lines.start(line))
    }

    /// Returns the 1-based line to report for unit `unit`.
    fn report_line(&self, unit: usize) -> usize {
        self.block_lines
            .get(unit)
            .copied()
            .unwrap_or_else(|| self.lines.line_of(self.body_start))
            + 1
    }
}

/// Returns the smallest source offset in the subtree of `node_ref`. A node
/// with line segments gives the start of its first segment. A Caption gives
/// the start of its caption paragraph. A TableCell without segments gives no
/// offset. Each other node gives its `pos()`.
fn block_start(arena: &Arena, node_ref: NodeRef) -> Option<usize> {
    let node = &arena[node_ref];
    let own = match (node.type_data(), node.kind_data()) {
        (TypeData::Block(block), _) if !block.source().is_empty() => {
            Some(block.source()[0].start())
        }
        (_, KindData::TableCell(_)) => None,
        (_, KindData::Extension(ext)) => match (ext.as_ref() as &dyn Any).downcast_ref::<Caption>()
        {
            Some(caption) => caption.start(),
            None => node.pos(),
        },
        _ => node.pos(),
    };
    node.children(arena)
        .filter_map(|child| block_start(arena, child))
        .chain(own)
        .min()
}

/// Formats `input` with the rules of the engine. Writes the warnings of the
/// caption transform for `input` to stderr.
pub(crate) fn format_source(input: &str) -> Result<Formatted> {
    format_with(input, RULES)
}

/// Formats `input` as `format_source` does, and writes no caption warnings.
pub(crate) fn format_source_quietly(input: &str) -> Result<Formatted> {
    format_document(Document::new(input)?, RULES)
}

/// Formats `input` with `rules`, and does the document check.
fn format_with(input: &str, rules: &[Rule]) -> Result<Formatted> {
    format_document(Document::source(input)?, rules)
}

/// Formats the text of the parsed `source` with `rules`, and does the
/// document check.
fn format_document(source: Document<'_>, rules: &[Rule]) -> Result<Formatted> {
    let input = source.source;
    reject_meta_block(&source.arena, source.root)?;
    let (mut applied, mut not_formatted) = collect(&source, rules)?;

    let text = loop {
        if applied.is_empty() {
            break input.to_string();
        }
        let text = apply(input, applied.iter().map(|(_, edit)| edit));
        let candidate = Document::new(&text)?;
        let bad = bad_units(&source, &candidate, &applied, rules)?;
        if bad.is_empty() {
            break text;
        }
        let mut removable: Vec<(usize, &str)> = bad
            .iter()
            .copied()
            .filter(|(unit, _)| applied.iter().any(|(u, _)| u == unit))
            .collect();
        // A bad unit without applied edits is changed by an edit of another
        // unit: the next unit after it with applied edits, or else the
        // nearest unit before it with applied edits.
        if removable.is_empty() {
            let unit = bad[0].0;
            let next = applied.iter().map(|(u, _)| *u).find(|&u| u > unit);
            let before = applied.iter().map(|(u, _)| *u).rfind(|&u| u < unit);
            let Some(other) = next.or(before) else {
                bail!(
                    "the format changes the block at line {}, and no block has an edit",
                    source.report_line(unit)
                );
            };
            removable.push((other, CHANGED));
        }
        for (unit, reason) in removable {
            applied.retain(|(u, _)| *u != unit);
            not_formatted.push(NotFormatted {
                line: source.report_line(unit),
                reason: reason.to_string(),
            });
        }
    };

    not_formatted.sort_by_key(|block| block.line);
    let line_shifts = applied
        .iter()
        .filter_map(|(_, edit)| {
            let shift =
                newlines(&edit.text) as isize - newlines(&input[edit.range.clone()]) as isize;
            let line = source.lines.line_of(edit.range.end);
            let after = if source.lines.start(line) == edit.range.end {
                line
            } else {
                line + 1
            };
            (shift != 0).then_some((after, shift))
        })
        .collect();
    Ok(Formatted {
        text,
        not_formatted,
        line_shifts,
    })
}

/// Returns the number of `\n` bytes in `text`.
fn newlines(text: &str) -> usize {
    text.bytes().filter(|&b| b == b'\n').count()
}

/// Runs `rules` on `doc`. Returns each edit that changes the text, in source
/// order, with its unit, and the blocks that the rules do not format. Gives
/// an error when an edit is out of the body, two edits overlap, or an edit
/// is in two units.
fn collect(doc: &Document<'_>, rules: &[Rule]) -> Result<(Vec<UnitEdit>, Vec<NotFormatted>)> {
    let mut edits = Vec::new();
    let mut not_formatted = Vec::new();
    for rule in rules {
        let output = rule(doc);
        edits.extend(output.edits);
        not_formatted.extend(output.not_formatted);
    }

    let source = doc.source;
    for edit in &edits {
        let Range { start, end } = edit.range;
        if start > end
            || end > source.len()
            || !source.is_char_boundary(start)
            || !source.is_char_boundary(end)
            || start < doc.body_start
        {
            bail!("a rule gives an edit with the range {start}..{end} that is not in the body");
        }
    }
    edits.retain(|edit| source[edit.range.clone()] != edit.text);
    edits.sort_by_key(|edit| (edit.range.start, edit.range.end));
    for pair in edits.windows(2) {
        let (a, b) = (&pair[0].range, &pair[1].range);
        if a.end > b.start || a == b {
            bail!("a rule gives two edits that overlap: {a:?} and {b:?}");
        }
    }

    let mut units = Vec::with_capacity(edits.len());
    for edit in edits {
        let unit = doc.unit_of(edit.range.start);
        if edit.range.end > doc.unit_end(unit) {
            bail!(
                "a rule gives an edit in two blocks: {:?} starts at line {}",
                edit.range,
                doc.lines.line_of(edit.range.start) + 1
            );
        }
        units.push((unit, edit));
    }
    Ok((units, not_formatted))
}

/// Returns `text` with `edits` applied. The edits are in source order and do
/// not overlap.
fn apply<'e>(text: &str, edits: impl IntoIterator<Item = &'e Edit>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for edit in edits {
        out.push_str(&text[copied..edit.range.start]);
        out.push_str(&edit.text);
        copied = edit.range.end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Returns the units of `source` that the applied edits make bad, with the
/// reason. `candidate` is the source with the `applied` edits.
fn bad_units(
    source: &Document<'_>,
    candidate: &Document<'_>,
    applied: &[UnitEdit],
    rules: &[Rule],
) -> Result<Vec<(usize, &'static str)>> {
    // An edit that makes front matter at the start changes the first unit.
    if source.body_start == 0 && candidate.body_start > 0 {
        return Ok(vec![(0, CHANGED)]);
    }

    let (before, after) = (&source.fingerprints, &candidate.fingerprints);
    if before.len() != after.len() {
        let index = before
            .iter()
            .zip(after)
            .position(|(a, b)| a != b)
            .unwrap_or(before.len().min(after.len()));
        return Ok(vec![(index.min(source.unit_count() - 1), CHANGED)]);
    }
    let changed: Vec<(usize, &str)> = (0..before.len())
        .filter(|&unit| before[unit] != after[unit])
        .map(|unit| (unit, CHANGED))
        .collect();
    if !changed.is_empty() {
        return Ok(changed);
    }

    // The units of the two documents are equal by index here, because the
    // fingerprint lists are equal.
    let (again, _) = collect(candidate, rules)?;
    let mut unstable: Vec<usize> = applied
        .iter()
        .map(|(unit, _)| *unit)
        .filter(|unit| again.iter().any(|(u, _)| u == unit))
        .collect();
    unstable.dedup();
    Ok(unstable.into_iter().map(|unit| (unit, UNSTABLE)).collect())
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::path::{Path, PathBuf};

    use rushdown::ast::{KindData, TypeData};

    use super::lines::is_blank;
    use super::{
        apply, format_source, format_with, reflow, Document, Edit, Formatted, NotFormatted, Rule,
        RuleOutput, CHANGED, UNSTABLE,
    };
    use crate::fmt::check::check_format;
    use crate::fmt::corpus;
    use crate::fmt::discovery::discover_markdown_files;
    use crate::fmt::fingerprint::block_fingerprints;
    use crate::fmt::generate::{case_count, generate};
    use crate::graph::build::split_front_matter;

    /// Returns the 1-based start line of each top-level block of `text`.
    fn unit_lines(text: &str) -> Vec<usize> {
        let doc = Document::new(text).unwrap_or_else(|error| panic!("{text:?}: {error:#}"));
        doc.block_lines.iter().map(|line| line + 1).collect()
    }

    /// Returns the range from the first segment start to the last segment
    /// end of each top-level paragraph.
    fn paragraph_ranges(doc: &Document<'_>) -> Vec<Range<usize>> {
        doc.arena[doc.root]
            .children(&doc.arena)
            .filter_map(|child| {
                let node = &doc.arena[child];
                match (node.kind_data(), node.type_data()) {
                    (KindData::Paragraph(_), TypeData::Block(block)) => {
                        let segments = block.source();
                        Some(segments[0].start()..segments[segments.len() - 1].stop())
                    }
                    _ => None,
                }
            })
            .collect()
    }

    fn edits(edits: Vec<Edit>) -> RuleOutput {
        RuleOutput {
            edits,
            not_formatted: Vec::new(),
        }
    }

    fn edit(range: Range<usize>, text: &str) -> Edit {
        Edit {
            range,
            text: text.to_string(),
        }
    }

    fn not_formatted(line: usize, reason: &str) -> NotFormatted {
        NotFormatted {
            line,
            reason: reason.to_string(),
        }
    }

    /// Joins the words of each top-level paragraph with one space. The first
    /// word of the second paragraph becomes `Changed`.
    fn join_and_change_second(doc: &Document<'_>) -> RuleOutput {
        edits(
            paragraph_ranges(doc)
                .into_iter()
                .enumerate()
                .map(|(index, range)| {
                    let mut words: Vec<&str> =
                        doc.source[range.clone()].split_whitespace().collect();
                    if index == 1 {
                        words[0] = "Changed";
                    }
                    Edit {
                        range,
                        text: words.join(" "),
                    }
                })
                .collect(),
        )
    }

    /// Adds a space before the line end of the first line of each top-level
    /// paragraph with two or more lines.
    fn add_space(doc: &Document<'_>) -> RuleOutput {
        let mut out = Vec::new();
        for range in paragraph_ranges(doc) {
            let first_line_end = range.start + doc.source[range.clone()].find('\n').unwrap_or(0);
            if first_line_end > range.start {
                out.push(edit(first_line_end..first_line_end, " "));
            }
        }
        edits(out)
    }

    fn format(input: &str) -> Formatted {
        format_source(input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"))
    }

    /// Returns each Markdown file in `doc/`.
    fn doc_files() -> Vec<PathBuf> {
        let files =
            discover_markdown_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("doc")).unwrap();
        assert!(!files.is_empty());
        files
    }

    #[test]
    fn apply_copies_text_between_edits() {
        let edits = [edit(0..0, "X"), edit(2..4, "Y"), edit(5..6, "")];
        assert_eq!(apply("abcdef", &edits), "XabYe");
        assert_eq!(apply("abc", &[]), "abc");
    }

    #[test]
    fn overlapping_edits_give_an_error() {
        let rule: Rule = |_| edits(vec![edit(0..2, "x"), edit(1..3, "y")]);
        let error = format_with("abcd\n", &[rule]).unwrap_err();
        assert!(error.to_string().contains("overlap"), "{error}");
    }

    #[test]
    fn two_insertions_at_one_offset_give_an_error() {
        let rule: Rule = |_| edits(vec![edit(0..0, "x"), edit(0..0, "y")]);
        let error = format_with("abcd\n", &[rule]).unwrap_err();
        assert!(error.to_string().contains("overlap"), "{error}");
    }

    #[test]
    fn edit_over_two_units_gives_an_error() {
        let rule: Rule = |doc| edits(vec![edit(0..doc.source.len(), "c")]);
        let error = format_with("a\n\nb\n", &[rule]).unwrap_err();
        assert!(error.to_string().contains("two blocks"), "{error}");
    }

    #[test]
    fn edit_in_front_matter_gives_an_error() {
        let rule: Rule = |_| edits(vec![edit(0..0, "x")]);
        let error = format_with("---\na: 1\n---\nb\n", &[rule]).unwrap_err();
        assert!(error.to_string().contains("not in the body"), "{error}");
        let rule: Rule = |doc| edits(vec![edit(0..doc.source.len() + 1, "x")]);
        let error = format_with("b\n", &[rule]).unwrap_err();
        assert!(error.to_string().contains("not in the body"), "{error}");
    }

    #[test]
    fn unit_start_lines() {
        let after_paragraph = [
            "Text.\n",
            "# H\n",
            "H\n=\n",
            "```\ncode\n```\n",
            "    code\n",
            "<div>\nx\n</div>\n",
            "***\n",
            "- a\n- b\n",
            "> q\n",
            "[^1]: Note.\n",
            "[x]: /a\n",
            "::: note\ntext\n:::\n",
            "+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+\n",
            "-------------\n  Head   Two\n------ ------\n  a      b\n\n  c      d\n-------------\n",
            "| a |\n|---|\n| 1 |\n",
            "a|b\n-|-\n1|2\n",
            "Term\n: def\n",
            ">\tquote\n",
            "-\tlist\n",
            "Table: Values\n\n| a |\n|---|\n| 1 |\n",
            "Table:\n\n| a |\n|---|\n| 1 |\n",
            "Table: {#t}\n\n| a |\n|---|\n| 1 |\n",
            "Figure: Code\n\n```\nx\n```\n",
        ];
        for block in after_paragraph {
            assert_eq!(
                unit_lines(&format!("Para.[^1]\n\n{block}")),
                [1, 3],
                "{block:?}"
            );
        }
        for (text, lines) in [
            ("", vec![]),
            ("\n\n", vec![]),
            ("\n\n# H\n", vec![3]),
            ("---\na: 1\n---\n\nText.\n", vec![5]),
            ("---\na: 1\n---\n", vec![]),
            ("| a |\n|---|\n| 1 |\n\nTable: cap\n\nNext.\n", vec![1, 7]),
            ("Para.\n\n[x]: /a\ntext [x]\n", vec![1, 3, 4]),
            (
                "Para.\n\n[x]: http://a.example\n[y]: http://b.example\ntext [x]\n",
                vec![1, 3, 4, 5],
            ),
            (
                "Para.\n\n[x]: /a\nTable: cap\n\n| a |\n|---|\n| 1 |\n",
                vec![1, 3, 4],
            ),
            ("Para.\n\nTerm one\nTerm two\n: def\n", vec![1, 3]),
            ("a\r\n\r\nb\r\n", vec![1, 3]),
        ] {
            assert_eq!(unit_lines(text), lines, "{text:?}");
        }
    }

    /// Checks that the start lines of the top-level blocks of `text`
    /// increase and are not blank.
    fn check_unit_starts(name: &str, text: &str) {
        let doc = Document::new(text).unwrap_or_else(|error| panic!("{name}: {text:?}: {error:#}"));
        for &line in &doc.block_lines {
            let line_text = &text[doc.lines.start(line)..doc.lines.end(line)];
            assert!(
                !is_blank(line_text),
                "{name}: block at blank line {}: {text:?}",
                line + 1
            );
        }
    }

    #[test]
    fn unit_starts_increase_and_are_not_blank() {
        for case in corpus::cases() {
            if !matches!(case.expect, corpus::Expect::Skip(_)) {
                check_unit_starts(&case.name, &case.input);
            }
        }
        for file in doc_files() {
            let text = std::fs::read_to_string(&file).unwrap();
            check_unit_starts(&file.display().to_string(), &text);
        }
        for seed in 0..case_count() {
            check_unit_starts(&format!("seed {seed}"), &generate(seed));
        }
    }

    #[test]
    fn parse_with_space_padding_equals_parse_with_empty_lines() {
        let mut files = 0;
        for file in doc_files() {
            let text = std::fs::read_to_string(&file).unwrap();
            let (Some(front_matter), body) = split_front_matter(&text) else {
                continue;
            };
            files += 1;
            let with_empty_lines = "\n".repeat(front_matter.matches('\n').count()) + body;
            assert_eq!(
                Document::new(&text).unwrap().fingerprints,
                block_fingerprints(&with_empty_lines),
                "{}",
                file.display()
            );
        }
        assert!(files > 0);
    }

    #[test]
    fn keeps_front_matter_bytes() {
        for (input, want) in [
            (
                "---\ntitle:  Test  \n---\nSome text.\n\n\n",
                "---\ntitle:  Test  \n---\nSome text.\n",
            ),
            (
                "---\r\na: 1\r\n---\r\n\r\ntext",
                "---\r\na: 1\r\n---\r\ntext\r\n",
            ),
            ("---\na: 1\n---", "---\na: 1\n---\n"),
            ("---\na: 1\n---\n\n  \n", "---\na: 1\n---\n"),
        ] {
            let formatted = format(input);
            assert_eq!(formatted.text, want, "{input:?}");
            assert!(formatted.not_formatted.is_empty(), "{input:?}");
        }
    }

    #[test]
    fn keeps_crlf_line_ends() {
        for (input, want) in [
            ("a\r\nb\r\n\r\n\r\n", "a b\r\n"),
            ("a\r\nb", "a b\r\n"),
            ("a\nb\r\n\r\n", "a b\r\n"),
            ("a\r\n\r\nb\r\n", "a\r\n\r\nb\r\n"),
            ("a\r\n\r\nb\r\n\r\n\r\n", "a\r\n\r\nb\r\n"),
        ] {
            assert_eq!(format(input).text, want, "{input:?}");
        }
    }

    #[test]
    fn keeps_edits_of_other_units_when_a_block_changes() {
        let input = "One two\nthree.\n\nFour five\nsix.\n\nSeven eight\nnine.\n";
        let want = "One two three.\n\nFour five\nsix.\n\nSeven eight nine.\n";
        let formatted = format_with(input, &[join_and_change_second]).unwrap();
        assert_eq!(formatted.text, want);
        assert_eq!(formatted.not_formatted, [not_formatted(4, CHANGED)]);

        let front_matter = "---\na: 1\n---\n";
        let formatted =
            format_with(&format!("{front_matter}{input}"), &[join_and_change_second]).unwrap();
        assert_eq!(formatted.text, format!("{front_matter}{want}"));
        assert_eq!(formatted.not_formatted, [not_formatted(7, CHANGED)]);
    }

    #[test]
    fn removes_edits_that_change_on_second_format() {
        let formatted = format_with(
            "a\nb\n\nc\n\n\n",
            &[add_space, super::whitespace::final_line_end],
        )
        .unwrap();
        assert_eq!(formatted.text, "a\nb\n\nc\n");
        assert_eq!(formatted.not_formatted, [not_formatted(1, UNSTABLE)]);
    }

    #[test]
    fn removes_edit_of_changed_definition() {
        let rule: Rule = |doc| {
            edits(
                doc.source
                    .find("/a")
                    .map(|start| edit(start..start + 2, "/b"))
                    .into_iter()
                    .collect(),
            )
        };
        let input = "[x]\n\n[x]: /a\n";
        let formatted = format_with(input, &[rule]).unwrap();
        assert_eq!(formatted.text, input);
        assert_eq!(formatted.not_formatted, [not_formatted(3, CHANGED)]);
    }

    /// The edit of the thematic break makes the paragraph before it a
    /// setext heading.
    #[test]
    fn change_of_block_without_edit_removes_edits_of_next_unit() {
        let rule: Rule = |doc| {
            let start = doc.source.find("***").unwrap();
            edits(vec![edit(start..start + 3, "===")])
        };
        let formatted = format_with("a\n***\n", &[rule]).unwrap();
        assert_eq!(formatted.text, "a\n***\n");
        assert_eq!(formatted.not_formatted, [not_formatted(2, CHANGED)]);
    }

    /// The edit of the empty line adds a block quote before the paragraph
    /// `b`, and no unit after `b` has an edit.
    #[test]
    fn change_of_block_without_edit_removes_edits_of_unit_before() {
        let rule: Rule = |doc| {
            let start = doc.source.find("\n\n").unwrap() + 1;
            edits(vec![edit(start..start + 1, "\n>\n")])
        };
        let formatted = format_with("a\n\nb\n", &[rule]).unwrap();
        assert_eq!(formatted.text, "a\n\nb\n");
        assert_eq!(formatted.not_formatted, [not_formatted(1, CHANGED)]);
    }

    #[test]
    fn removes_edit_that_adds_a_block() {
        let rule: Rule = |doc| {
            let end = doc.source.len();
            edits(vec![edit(end..end, "\nb\n")])
        };
        let formatted = format_with("a\n", &[rule]).unwrap();
        assert_eq!(formatted.text, "a\n");
        assert_eq!(formatted.not_formatted, [not_formatted(1, CHANGED)]);
    }

    #[test]
    fn removes_edit_that_makes_front_matter() {
        let rule: Rule = |_| edits(vec![edit(0..0, "---\nx: 1\n---\n")]);
        let formatted = format_with("a\n", &[rule]).unwrap();
        assert_eq!(formatted.text, "a\n");
        assert_eq!(formatted.not_formatted, [not_formatted(1, CHANGED)]);
    }

    /// A blank line between two lines of a paragraph ends the paragraph.
    #[test]
    fn blank_line_bytes_are_the_bytes_of_the_parser() {
        for byte in (0x00u8..=0x20).chain([0x7f]).filter(|&b| b != b'\n') {
            let line = format!("{}\n", byte as char);
            let parser_blank = unit_lines(&format!("a\n{line}b\n")) == [1, 3];
            assert_eq!(is_blank(&line), parser_blank, "{byte:#04x}");
        }
    }

    #[test]
    fn metadata_block_at_start_gives_an_error() {
        for input in [
            "-\nfoo\n",
            "-\n- b\n\nMore text.\n",
            "-\n",
            "  -  \nfoo\n",
            "---\n\ntext\n",
            "---\ntitle: x\n\nmore\n",
            "----\ntitle: x\n----\nmore\n",
            "----\r\ntitle: x\r\n----\r\nmore\r\n",
            "-----------\n  Head\n-----------\nrow\n-----------\n",
        ] {
            let error = format_source(input).unwrap_err();
            assert!(
                error.to_string().contains("exactly `---`"),
                "{input:?}: {error}"
            );
        }
    }

    /// After an empty task box, the parser gives the Text of the next line a
    /// range that can start inside a character. The paragraph gets no edit,
    /// and the file gets its other edits.
    #[test]
    fn text_range_inside_a_character_keeps_the_file() {
        for input in [
            "- [ ]\n\u{a0}\n",
            "- [ ]\n\u{3000}",
            "+ [x]\n\u{2003}",
            "- [ ]\nПривет мир\n",
        ] {
            let formatted = format(input);
            let want = format!("{}\n", input.trim_end_matches('\n'));
            assert_eq!(formatted.text, want, "{input:?}");
            assert_eq!(
                formatted.not_formatted,
                [not_formatted(2, reflow::NO_RANGE)],
                "{input:?}"
            );
        }
        let formatted = format("- [ ]\nПривет мир\n\n# H  \n");
        assert_eq!(formatted.text, "- [ ]\nПривет мир\n\n# H\n");
        assert_eq!(
            formatted.not_formatted,
            [not_formatted(2, reflow::NO_RANGE)]
        );
    }

    /// A line of only `---` is a thematic break, so the long word stays on
    /// the line of `---`.
    #[test]
    fn keeps_dash_paragraph() {
        let long = "a".repeat(90);
        for (input, want) in [
            (format!("--- {long}\n"), format!("--- {long}\n")),
            (format!("---\t{long}\n"), format!("--- {long}\n")),
            (format!("--- {long} b\nc\n"), format!("--- {long}\nb c\n")),
        ] {
            let formatted = format(&input);
            assert_eq!(formatted.text, want, "{input:?}");
            assert!(formatted.not_formatted.is_empty(), "{input:?}");
        }
    }

    /// The output line of a block moves with the line breaks that the edits
    /// before it add or remove. Edits after the block do not move it.
    #[test]
    fn output_line_counts_the_line_changes_of_earlier_edits() {
        let item = format!("- -\t{}\n", ["word"; 20].join(" "));
        let long = ["Alpha"; 41].join(" ");
        for (input, source_line, output_line) in [
            (item.clone(), 1, 1),
            (item.trim_end().to_string(), 1, 1),
            (format!("{long}\n\n{item}"), 3, 6),
            (format!("{item}\n{long}\n"), 1, 1),
            (format!("a\nb\nc\n\n\n\n{item}"), 7, 3),
            (format!("\n\n# H  \n\n{item}"), 5, 3),
            (format!("a\r\nb\r\n\r\n{item}"), 4, 3),
        ] {
            let formatted = format(&input);
            let [block] = formatted.not_formatted.as_slice() else {
                panic!("{input:?}: {:?}", formatted.not_formatted);
            };
            assert_eq!(block.line, source_line, "{input:?}");
            let line = formatted.output_line(block.line);
            assert_eq!(line, output_line, "{input:?}");
            assert_eq!(
                formatted.text.lines().nth(line - 1),
                item.lines().next(),
                "{input:?}"
            );
        }
    }

    #[test]
    fn corpus_has_no_problem() {
        let (ran, failed) = corpus::run(|s| crate::fmt::format_markdown(s).map(|f| f.text));
        for (case, problems) in &failed {
            eprintln!("{}: {:?}", case.name, case.input);
            for problem in problems {
                eprintln!("  {problem}");
            }
        }
        assert!(failed.is_empty(), "{} of {ran} cases fail", failed.len());
    }

    /// Returns true when `report` is the report of an HTML block at the end
    /// of `input` without a final line end: the added line end goes into the
    /// block value, so the final-line-end edit changes the block.
    fn is_html_block_at_end_report(input: &str, report: &[NotFormatted]) -> bool {
        let doc = Document::new(input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"));
        let last = doc.arena[doc.root].children(&doc.arena).next_back();
        !input.ends_with('\n')
            && last
                .is_some_and(|node| matches!(doc.arena[node].kind_data(), KindData::HtmlBlock(_)))
            && doc
                .block_lines
                .last()
                .is_some_and(|&line| report == [not_formatted(line + 1, CHANGED)])
    }

    /// The corpus cases with a paragraph that the reflow rule does not
    /// format, the 1-based line of the paragraph, and the reason.
    const REFLOW_REPORTS: &[(&str, usize, &str)] = &[
        // The joined lines of a grid table with a bad row parse differently.
        ("malformed grid table", 1, reflow::PARSE_CHANGED),
        (
            "malformed grid table in a list item",
            1,
            reflow::PARSE_CHANGED,
        ),
        (
            "malformed grid table in a block quote",
            1,
            reflow::PARSE_CHANGED,
        ),
    ];

    #[test]
    fn corpus_reports_only_known_blocks() {
        let mut reflow_reports = Vec::new();
        for case in corpus::cases() {
            if let corpus::Expect::Skip(_) = case.expect {
                continue;
            }
            let Ok(formatted) = crate::fmt::format_markdown(&case.input) else {
                continue;
            };
            let report = &formatted.not_formatted;
            if let Some(&(_, line, reason)) = REFLOW_REPORTS
                .iter()
                .find(|(name, _, _)| *name == case.name)
            {
                assert_eq!(report, &[not_formatted(line, reason)], "{}", case.name);
                reflow_reports.push(case.name.clone());
                continue;
            }
            assert!(
                report.is_empty() || is_html_block_at_end_report(&case.input, report),
                "{}: {:?}: {report:?}",
                case.name,
                case.input
            );
        }
        assert_eq!(
            reflow_reports.len(),
            REFLOW_REPORTS.len(),
            "{reflow_reports:?}"
        );
    }

    #[test]
    fn doc_files_have_no_problem() {
        for file in doc_files() {
            let text = std::fs::read_to_string(&file).unwrap();
            let problems = check_format(&text, |s| crate::fmt::format_markdown(s).map(|f| f.text));
            assert!(problems.is_empty(), "{}: {problems:?}", file.display());
            let formatted = crate::fmt::format_markdown(&text).unwrap();
            assert!(
                formatted.not_formatted.is_empty(),
                "{}: {:?}",
                file.display(),
                formatted.not_formatted
            );
        }
    }

    /// Returns each Markdown file in `doc/` and in the crate root.
    fn compared_files() -> Vec<PathBuf> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files: Vec<PathBuf> = std::fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            })
            .collect();
        files.sort();
        files.extend(doc_files());
        files
    }

    /// Returns the 1-based start lines and the fingerprints of the top-level
    /// blocks of `text`, or the parse error.
    fn blocks_json(text: &str) -> serde_json::Value {
        match Document::new(text) {
            Ok(doc) => serde_json::json!({
                "lines": doc.block_lines.iter().map(|line| line + 1).collect::<Vec<_>>(),
                "fingerprints": doc.fingerprints,
            }),
            Err(error) => serde_json::json!({ "error": format!("{error:#}") }),
        }
    }

    /// Returns the output directory of `value`, or `None` when `value` is not
    /// an absolute path outside the crate. A path with a `..` component gives
    /// `None`, because `..` can lead back into the crate.
    fn compare_dir(value: &str) -> Option<PathBuf> {
        let out = PathBuf::from(value);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let parent = out
            .components()
            .any(|part| part == std::path::Component::ParentDir);
        (out.is_absolute() && !parent && !out.starts_with(root)).then_some(out)
    }

    #[test]
    fn compare_dir_takes_only_an_absolute_path_outside_the_crate() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for value in ["", "out", "./out", "../out"] {
            assert_eq!(compare_dir(value), None, "{value:?}");
        }
        let parent = root.parent().unwrap();
        // The crate directory again, through `..` and the name of the parent.
        let back = parent
            .join("..")
            .join(parent.file_name().unwrap())
            .join(root.file_name().unwrap());
        assert!(!back.starts_with(root));
        for inside in [root.to_path_buf(), root.join("out"), back.join("out")] {
            assert_eq!(compare_dir(inside.to_str().unwrap()), None, "{inside:?}");
        }
        let outside = parent.join("out");
        assert_eq!(compare_dir(outside.to_str().unwrap()), Some(outside));
    }

    #[test]
    #[ignore = "writes the outputs of both formatters to DOCBAKE_FMT_COMPARE_DIR, \
                an absolute path outside the crate"]
    fn writes_outputs_of_both_formatters() {
        use std::time::{Duration, Instant};

        let value =
            std::env::var("DOCBAKE_FMT_COMPARE_DIR").expect("DOCBAKE_FMT_COMPARE_DIR is not set");
        let out = compare_dir(&value)
            .expect("DOCBAKE_FMT_COMPARE_DIR must be an absolute path outside the crate");
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        // Each input: its output path, its corpus case name or an empty
        // string, and its text.
        let mut inputs: Vec<(PathBuf, String, String)> = compared_files()
            .into_iter()
            .map(|file| {
                let text = std::fs::read_to_string(&file).unwrap();
                (
                    file.strip_prefix(root).unwrap().to_path_buf(),
                    String::new(),
                    text,
                )
            })
            .collect();
        let extra = out.join("input");
        if extra.is_dir() {
            for file in discover_markdown_files(&extra).unwrap() {
                let text = std::fs::read_to_string(&file).unwrap();
                inputs.push((
                    file.strip_prefix(&out).unwrap().to_path_buf(),
                    String::new(),
                    text,
                ));
            }
        }
        for (number, case) in corpus::cases().into_iter().enumerate() {
            if !matches!(case.expect, corpus::Expect::Skip(_)) {
                inputs.push((
                    PathBuf::from(format!("corpus/{number:04}.md")),
                    case.name,
                    case.input,
                ));
            }
        }
        for seed in 0..case_count() {
            inputs.push((
                PathBuf::from(format!("generated/{seed:04}.md")),
                String::new(),
                generate(seed),
            ));
        }
        let mut index = Vec::new();
        for (relative, name, text) in inputs {
            let relative = relative.as_path();
            let current = crate::fmt::engine::print_markdown(&text);
            let engine = format_source(&text);
            let mut entry = serde_json::json!({
                "file": relative,
                "name": name,
                "source": blocks_json(&text),
            });
            for (name, output) in [
                ("source", Some(text.clone())),
                ("current", current.as_ref().ok().cloned()),
                ("engine", engine.as_ref().ok().map(|f| f.text.clone())),
            ] {
                if let Some(output) = output {
                    let path = out.join(name).join(relative);
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    std::fs::write(&path, &output).unwrap();
                    entry[name] = blocks_json(&output);
                }
            }
            if let Err(error) = &current {
                entry["current"] = serde_json::json!({ "format_error": format!("{error:#}") });
            }
            match &engine {
                Ok(formatted) => {
                    entry["not_formatted"] = formatted
                        .not_formatted
                        .iter()
                        .map(|block| serde_json::json!({ "line": block.line, "reason": block.reason }))
                        .collect();
                }
                Err(error) => {
                    entry["engine"] = serde_json::json!({ "format_error": format!("{error:#}") });
                }
            }
            index.push(entry);
        }
        std::fs::write(
            out.join("index.json"),
            serde_json::to_string_pretty(&index).unwrap(),
        )
        .unwrap();

        let texts: Vec<String> = doc_files()
            .iter()
            .map(|file| std::fs::read_to_string(file).unwrap())
            .collect();
        let mut current = Duration::MAX;
        let mut engine = Duration::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            for text in &texts {
                let _ = crate::fmt::engine::print_markdown(text);
            }
            current = current.min(start.elapsed());
            let start = Instant::now();
            for text in &texts {
                let _ = format_source(text);
            }
            engine = engine.min(start.elapsed());
        }
        let bytes: usize = texts.iter().map(String::len).sum();
        let timing = format!(
            "doc/: {} files, {bytes} bytes; best of 5 runs: print_markdown {current:?}, format_source {engine:?}\n",
            texts.len()
        );
        std::fs::write(out.join("timing.txt"), &timing).unwrap();
        println!("{timing}");
    }
}
