//! The reflow rule: a paragraph whose parent is the Document is wrapped to
//! the line width.
//!
//! The rule divides the paragraph content into words, wrap points, and fixed
//! breaks. A wrap point is a run of spaces and tabs in the range of a Text
//! node, or a soft line break. A fixed break is each other line end. The rule
//! fills each line with words, and the parser decides which line starts are
//! permitted.

use std::any::Any;
use std::ops::Range;

use rushdown::ast::{Arena, KindData, LinkKind, NodeRef, TextQualifier, TypeData};
use rushdown::text::{Index, Segment, Value};

use super::{Document, Edit, NotFormatted, RuleOutput};
use crate::bracketed_span::BracketedSpan;
use crate::fmt::fingerprint;

/// The line width in characters.
const WIDTH: usize = 80;

pub(super) const NO_RANGE: &str = "a text node has no source range in the paragraph";
pub(crate) const NOT_ONE_PARAGRAPH: &str = "the paragraph content alone is not one paragraph";
const NO_LINE_START: &str = "the paragraph has no permitted line start";
pub(crate) const LF_PARSE: &str = "the paragraph parses differently with LF line ends";
pub(super) const PARSE_CHANGED: &str = "the paragraph parses differently after the reflow";
const CHARACTER_CHANGED: &str = "the reflow changes a character of the paragraph";

/// The reasons of the reflow rule for a paragraph that gets no edit.
#[cfg(test)]
const REASONS: &[&str] = &[
    NO_RANGE,
    NOT_ONE_PARAGRAPH,
    NO_LINE_START,
    LF_PARSE,
    PARSE_CHANGED,
    CHARACTER_CHANGED,
];

/// The separator between two words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    /// A wrap point: one space or one new line break in the output.
    Wrap,
    /// A line end that stays. The text is the source line end.
    Fixed(&'static str),
}

/// The words of a paragraph and the separators between them. `breaks[i]` is
/// between `words[i]` and `words[i + 1]`.
struct Content {
    words: Vec<Range<usize>>,
    breaks: Vec<Break>,
}

/// One output line: the words `start..end`.
#[derive(Clone, Copy, Debug)]
struct Line {
    start: usize,
    end: usize,
}

/// A Text node of the paragraph.
struct TextRange {
    range: Range<usize>,
    soft: bool,
    /// True when each ancestor below the paragraph is an Emphasis, a Strong,
    /// a Strikethrough, a Link, or a BracketedSpan.
    wraps: bool,
}

/// The reflow rule. Each paragraph whose parent is the Document gets one
/// edit, or a report when the rule cannot wrap it. The edit replaces the text
/// from the start of the first segment to the end of the spaces and tabs
/// after the last segment.
pub(super) fn reflow(doc: &Document<'_>) -> RuleOutput {
    let mut output = RuleOutput::default();
    for child in doc.arena[doc.root].children(&doc.arena) {
        let node = &doc.arena[child];
        let (KindData::Paragraph(_), TypeData::Block(block)) = (node.kind_data(), node.type_data())
        else {
            continue;
        };
        let segments = block.source();
        let Some(first) = segments.first() else {
            continue;
        };
        match paragraph_edit(doc, child, segments) {
            Ok(edit) => output.edits.push(edit),
            Err(reason) => output.not_formatted.push(NotFormatted {
                line: doc.lines.line_of(first.start()) + 1,
                reason: reason.to_string(),
            }),
        }
    }
    output
}

/// Returns the edit of one paragraph, or the reason when the paragraph gets
/// no edit. The paragraph content after an empty line must be one Paragraph,
/// also with LF line ends.
fn paragraph_edit(
    doc: &Document<'_>,
    node_ref: NodeRef,
    segments: &[Segment],
) -> Result<Edit, &'static str> {
    let source = doc.source;
    let start = segments[0].start();
    let stop = segments[segments.len() - 1].stop();
    let old = &source[start..stop];
    if !is_one_paragraph(&format!("\n{old}")) {
        return Err(NOT_ONE_PARAGRAPH);
    }
    if old.contains("\r\n") && !is_one_paragraph(&format!("\n{}", old.replace("\r\n", "\n"))) {
        return Err(LF_PARSE);
    }
    let content = split(doc, node_ref, segments)?;

    let prefix = &source[doc.lines.start(doc.lines.line_of(start))..start];
    let available = WIDTH.saturating_sub(prefix.chars().count());
    let lines = fill(source, &content, available);
    let lines = fix_line_starts(source, &content, lines).ok_or(NO_LINE_START)?;
    let text = render(doc, &content, &lines, prefix);
    check_paragraph(old, &text, doc.lines.line_of(start) == 0)?;

    let trailing = source[stop..]
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    Ok(Edit {
        range: start..stop + trailing,
        text,
    })
}

/// Collects each Text node in the subtree of `node_ref`. Gives an error when
/// a Text node has no source range, or a range that starts or ends inside a
/// character of `source`.
fn texts(
    arena: &Arena,
    source: &str,
    node_ref: NodeRef,
    wraps: bool,
    out: &mut Vec<TextRange>,
) -> Result<(), &'static str> {
    for child in arena[node_ref].children(arena) {
        let node = &arena[child];
        if let KindData::Text(text) = node.kind_data() {
            let index = text
                .index()
                .or_else(|| url_index(arena[node_ref].kind_data()))
                .ok_or(NO_RANGE)?;
            if !source.is_char_boundary(index.start()) || !source.is_char_boundary(index.stop()) {
                return Err(NO_RANGE);
            }
            out.push(TextRange {
                range: index.start()..index.stop(),
                soft: text.has_qualifiers(TextQualifier::SOFT_LINE_BREAK),
                wraps,
            });
            continue;
        }
        let inner = match node.kind_data() {
            KindData::Emphasis(_)
            | KindData::Strong(_)
            | KindData::Strikethrough(_)
            | KindData::Link(_) => true,
            KindData::Extension(ext) => (ext.as_ref() as &dyn Any).is::<BracketedSpan>(),
            _ => false,
        };
        texts(arena, source, child, wraps && inner, out)?;
    }
    Ok(())
}

/// Returns the source range of the URL when `parent` is a Link of a URL or
/// an email without angle brackets. The Text of such a Link has no range.
fn url_index(parent: &KindData) -> Option<&Index> {
    let KindData::Link(link) = parent else {
        return None;
    };
    match link.link_kind() {
        LinkKind::Auto(auto) => match auto.text() {
            Value::Index(index, _) => Some(index),
            _ => None,
        },
        _ => None,
    }
}

/// Divides the paragraph content into words and separators.
fn split(
    doc: &Document<'_>,
    node_ref: NodeRef,
    segments: &[Segment],
) -> Result<Content, &'static str> {
    let source = doc.source;
    let start = segments[0].start();
    let stop = segments[segments.len() - 1].stop();

    let mut nodes = Vec::new();
    texts(&doc.arena, source, node_ref, true, &mut nodes)?;
    let in_segment = |range: &Range<usize>| {
        segments
            .iter()
            .any(|seg| seg.start() <= range.start && range.end <= seg.stop())
    };
    if !nodes.iter().all(|text| in_segment(&text.range)) {
        return Err(NO_RANGE);
    }

    let mut separators: Vec<(Range<usize>, Break)> = Vec::new();

    // Line ends: a soft line break is a wrap point, each other line end is a
    // fixed break. A segment before another segment ends with a line end.
    for pair in segments.windows(2) {
        let (seg, next) = (&pair[0], &pair[1]);
        let line = &source[seg.start()..seg.stop()];
        let line_end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
        let end_start = seg.stop() - line_end.len();
        let soft = nodes.iter().find(|text| {
            text.wraps
                && text.soft
                && seg.start() <= text.range.start
                && text.range.end <= end_start
                && source[text.range.end..end_start]
                    .bytes()
                    .all(|b| matches!(b, b' ' | b'\t'))
        });
        separators.push(match soft {
            Some(text) => (text.range.end..next.start(), Break::Wrap),
            None => (end_start..next.start(), Break::Fixed(line_end)),
        });
    }

    // Runs of spaces and tabs in which each byte is in the range of a Text
    // node that can wrap.
    let mut covered = vec![false; stop - start];
    for text in nodes.iter().filter(|text| text.wraps) {
        covered[text.range.start - start..text.range.end - start].fill(true);
    }
    let bytes = source.as_bytes();
    let mut offset = start;
    while offset < stop {
        let is_run = |at: usize| covered[at - start] && matches!(bytes[at], b' ' | b'\t');
        if !is_run(offset) {
            offset += 1;
            continue;
        }
        let run_start = offset;
        while offset < stop && is_run(offset) {
            offset += 1;
        }
        separators.push((run_start..offset, Break::Wrap));
    }

    separators.sort_by_key(|(range, _)| range.start);
    let separators = merge(separators, start, stop);
    let separators = apply_backslash_rule(source, separators, start);

    let mut words = Vec::with_capacity(separators.len() + 1);
    let mut breaks = Vec::with_capacity(separators.len());
    let mut word_start = start;
    for (range, kind) in separators {
        words.push(word_start..range.start);
        breaks.push(kind);
        word_start = range.end;
    }
    words.push(word_start..stop);
    Ok(Content { words, breaks })
}

/// Joins wrap points that touch. A wrap point that touches a fixed break, or
/// that is at the start or the end of the content, becomes part of a word.
fn merge(
    separators: Vec<(Range<usize>, Break)>,
    start: usize,
    stop: usize,
) -> Vec<(Range<usize>, Break)> {
    let mut out: Vec<(Range<usize>, Break)> = Vec::with_capacity(separators.len());
    for (range, kind) in separators {
        if let Some((last, last_kind)) = out.last_mut() {
            if last.end >= range.start {
                match (*last_kind, kind) {
                    (Break::Wrap, Break::Wrap) => {
                        last.end = last.end.max(range.end);
                        continue;
                    }
                    (Break::Wrap, Break::Fixed(_)) => {
                        out.pop();
                    }
                    (_, Break::Wrap) => continue,
                    (Break::Fixed(_), Break::Fixed(_)) => {}
                }
            }
        }
        out.push((range, kind));
    }
    out.retain(|(range, kind)| *kind != Break::Wrap || (range.start > start && range.end < stop));
    out
}

/// Removes each wrap point after a word that ends with an odd run of
/// backslashes: a backslash before a line end makes a hard line break. A
/// soft line break there becomes a fixed break.
fn apply_backslash_rule(
    source: &str,
    separators: Vec<(Range<usize>, Break)>,
    start: usize,
) -> Vec<(Range<usize>, Break)> {
    let mut out: Vec<(Range<usize>, Break)> = Vec::with_capacity(separators.len());
    for (range, kind) in separators {
        let word_start = out.last().map_or(start, |(last, _)| last.end);
        let word = &source[word_start..range.start];
        let backslashes = word.bytes().rev().take_while(|&b| b == b'\\').count();
        if kind != Break::Wrap || backslashes % 2 == 0 {
            out.push((range, kind));
            continue;
        }
        let gap = &source[range.clone()];
        if let Some(index) = gap.find('\n') {
            let (end_start, line_end) = if gap[..index].ends_with('\r') {
                (range.start + index - 1, "\r\n")
            } else {
                (range.start + index, "\n")
            };
            out.push((end_start..range.end, Break::Fixed(line_end)));
        }
    }
    out
}

/// Returns the width of `word` in characters.
fn width(source: &str, word: &Range<usize>) -> usize {
    source[word.clone()].chars().count()
}

/// Fills each line with words up to `available` characters. A fixed break
/// always starts a new line. A word that is longer than `available` stays
/// alone on its line.
fn fill(source: &str, content: &Content, available: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut used = width(source, &content.words[0]);
    for (index, word) in content.words.iter().enumerate().skip(1) {
        let word_width = width(source, word);
        if content.breaks[index - 1] == Break::Wrap && used + 1 + word_width <= available {
            used += 1 + word_width;
            continue;
        }
        lines.push(Line { start, end: index });
        start = index;
        used = word_width;
    }
    lines.push(Line {
        start,
        end: content.words.len(),
    });
    lines
}

/// Returns the text of `line`: its words, joined by one space.
fn line_text(source: &str, content: &Content, line: Line) -> String {
    let words: Vec<&str> = content.words[line.start..line.end]
        .iter()
        .map(|word| &source[word.clone()])
        .collect();
    words.join(" ")
}

/// Returns true when `text` parses as one Paragraph.
fn is_one_paragraph(text: &str) -> bool {
    let (arena, root) = fingerprint::parse(text);
    let mut children = arena[root].children(&arena);
    matches!(
        (children.next(), children.next()),
        (Some(child), None) if matches!(arena[child].kind_data(), KindData::Paragraph(_))
    )
}

/// Returns true when line `index` of `lines` can start a line of the
/// paragraph: the line after an empty line is one Paragraph, and the line
/// before and the line, after an empty line, are one Paragraph. A line after
/// a fixed break starts with the same word as in the source, so only the
/// second parse applies to it.
///
/// When the line before follows a fixed break, the second parse can also
/// start at line k: the last line before the line that is the first line or
/// follows a wrap point. Line k starts a paragraph alone, so the lines after
/// it are in the paragraph, as in the document.
fn is_permitted(source: &str, content: &Content, lines: &[Line], index: usize) -> bool {
    let follows_wrap = |i: usize| i == 0 || content.breaks[lines[i].start - 1] == Break::Wrap;
    let text = line_text(source, content, lines[index]);
    if follows_wrap(index) && !is_one_paragraph(&format!("\n{text}")) {
        return false;
    }
    if index == 0 {
        return true;
    }
    let before = line_text(source, content, lines[index - 1]);
    if is_one_paragraph(&format!("\n{before}\n{text}")) {
        return true;
    }
    if follows_wrap(index - 1) {
        return false;
    }
    let k = (0..index - 1).rev().find(|&i| follows_wrap(i)).unwrap_or(0);
    let mut joined = String::new();
    for line in &lines[k..=index] {
        joined.push('\n');
        joined.push_str(&line_text(source, content, *line));
    }
    is_one_paragraph(&joined)
}

/// Changes the lines until each line start is permitted. When a line after a
/// wrap point is not permitted, its first word moves to the line before it.
/// When the first line or a line after a fixed break is not permitted, the
/// next word joins it. Returns `None` when no word can join such a line.
fn fix_line_starts(source: &str, content: &Content, mut lines: Vec<Line>) -> Option<Vec<Line>> {
    let mut index = 0;
    while index < lines.len() {
        if is_permitted(source, content, &lines, index) {
            index += 1;
            continue;
        }
        let start = lines[index].start;
        if start > 0 && content.breaks[start - 1] == Break::Wrap {
            lines[index - 1].end += 1;
            lines[index].start += 1;
            if lines[index].start == lines[index].end {
                lines.remove(index);
            }
            index -= 1;
            continue;
        }
        let end = lines[index].end;
        if end == content.words.len() || content.breaks[end - 1] != Break::Wrap {
            return None;
        }
        lines[index].end += 1;
        lines[index + 1].start += 1;
        if lines[index + 1].start == lines[index + 1].end {
            lines.remove(index + 1);
        }
    }
    Some(lines)
}

/// Returns the output text of the paragraph from the start of its first
/// word. A new line break gets the line end of the document. A fixed break
/// keeps its source line end. Each line after the first gets `prefix`.
fn render(doc: &Document<'_>, content: &Content, lines: &[Line], prefix: &str) -> String {
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.push_str(match content.breaks[line.start - 1] {
                Break::Wrap => doc.line_end,
                Break::Fixed(line_end) => line_end,
            });
            out.push_str(prefix);
        }
        out.push_str(&line_text(doc.source, content, *line));
    }
    out
}

/// Returns the fingerprints of `text` after an empty line, and of `text`
/// alone when `first_line` is true.
fn fingerprints(text: &str, first_line: bool) -> Vec<Vec<String>> {
    let parse = |text: &str| {
        let (arena, root) = fingerprint::parse(text);
        fingerprint::tree_fingerprints(&arena, root, text)
    };
    let mut out = vec![parse(&format!("\n{text}"))];
    if first_line {
        out.push(parse(text));
    }
    out
}

/// Checks that `new` is the same paragraph as `old`. `first_line` is true
/// when the paragraph starts on the first line of the file: only there a
/// parse differs from the parse after an empty line.
fn check_paragraph(old: &str, new: &str, first_line: bool) -> Result<(), &'static str> {
    if fingerprints(old, first_line) != fingerprints(new, first_line) {
        return Err(PARSE_CHANGED);
    }
    let visible = |text: &str| -> String {
        text.chars()
            .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
            .collect()
    };
    if visible(old) != visible(new) {
        return Err(CHARACTER_CHANGED);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rushdown::ast::{KindData, TypeData};

    use super::{
        check_paragraph, is_one_paragraph, reflow, texts, CHARACTER_CHANGED, LF_PARSE,
        NOT_ONE_PARAGRAPH, NO_LINE_START, NO_RANGE, PARSE_CHANGED, REASONS,
    };
    use crate::fmt::check::check_format;
    use crate::fmt::edit::{format_source, Document, Formatted, NotFormatted};
    use crate::fmt::fingerprint;
    use crate::fmt::generate::{case_count, generate, BLOCK_START};

    /// The line width of the tests.
    const WIDTH: usize = 80;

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

    /// Checks that each line of `text` has at most `WIDTH` characters.
    fn assert_fits(text: &str) {
        for line in text.lines() {
            assert!(line.chars().count() <= WIDTH, "{line:?} in {text:?}");
        }
    }

    /// Returns a paragraph line in which `construct` starts at column
    /// `column` (0-based), with words after it.
    fn at_column(construct: &str, column: usize) -> String {
        let mut text = String::new();
        while text.len() + 6 < column {
            text.push_str("word ");
        }
        text.push_str(&"x".repeat(column - text.len() - 1));
        text.push(' ');
        assert_eq!(text.len(), column);
        format!("{text}{construct} tail words after it")
    }

    /// The words of the test paragraphs, `w1` to `w40`, with different
    /// lengths.
    fn forty_words() -> Vec<String> {
        (1..=40)
            .map(|index| format!("w{index}{}", "x".repeat(index % 7)))
            .collect()
    }

    #[test]
    fn wraps_forty_words_in_eighty_columns() {
        let words = forty_words();
        let formatted = format(&format!("{}\n", words.join(" ")));
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        let lines: Vec<&str> = formatted.text.lines().collect();
        assert!(lines.len() > 1, "{lines:?}");
        assert_fits(&formatted.text);
        let output_words: Vec<&str> = formatted.text.split_whitespace().collect();
        assert_eq!(output_words, words);
        // Each line is full: the first word of the next line does not fit.
        for pair in lines.windows(2) {
            let next = pair[1].split(' ').next().unwrap();
            assert!(pair[0].len() + 1 + next.len() > WIDTH, "{pair:?}");
        }
    }

    #[test]
    fn joins_short_lines_into_full_lines() {
        assert_formats(
            "a b c\nd e f\ng h i\nj k l\nm n o\n",
            "a b c d e f g h i j k l m n o\n",
        );
        // The first 14 words fill 80 columns.
        assert_formats(
            "one two three\nfour five six\nseven eight nine\nten eleven twelve\n\
             thirteen fourteen fifteen\n",
            "one two three four five six seven eight nine ten eleven twelve thirteen fourteen\n\
             fifteen\n",
        );
    }

    #[test]
    fn second_format_gives_same_text() {
        let words = forty_words();
        let inputs = [
            words.join(" "),
            words.join("\n"),
            words.join("\t"),
            format!("{}  \n{}", words[..20].join(" "), words[20..].join(" ")),
            format!("{}\\\n{}", words[..20].join("\n"), words[20..].join(" ")),
            at_column("` code span `", 75),
            at_column("[link](/a \"first\nsecond\")", 72),
            at_column("dir\\ next", 78),
            at_column("===", 77),
            format!("  {}", words.join(" ")),
        ];
        for input in inputs {
            let input = format!("Head.\n\n{input}\n");
            let once = format(&input);
            assert_ne!(once.text, input);
            assert!(once.not_formatted.is_empty(), "{input:?}: {once:?}");
            assert_eq!(format(&once.text).text, once.text, "{input:?}");
            let problems = check_format(&input, |s| format_source(s).map(|f| f.text));
            assert!(problems.is_empty(), "{input:?}: {problems:?}");
        }
    }

    #[test]
    fn keeps_constructs_on_one_line() {
        for (construct, after) in [
            ("` code span `", ""),
            ("[l](</a b>)", ""),
            ("[l](/a \"Link title\")", ""),
            ("[l](/a){key=\"v w\"}", ""),
            ("![alt text](img.png){#fig-1 .wide}", ""),
            ("<span class=\"a b\">x</span>", ""),
            ("x[^long label]", "\n[^long label]: Note.\n"),
        ] {
            for column in 70..=80 {
                let input = format!("{}\n{after}", at_column(construct, column));
                let formatted = format(&input);
                assert!(formatted.text.contains(construct), "{formatted:?}");
                assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
                assert_fits(&formatted.text);
            }
        }
    }

    #[test]
    fn keeps_hard_line_breaks() {
        for (input, want) in [
            ("a  \nb c\nd\n", "a  \nb c d\n"),
            ("a\\\nb c\nd\n", "a\\\nb c d\n"),
            ("a  \r\nb c\r\nd\r\n", "a  \r\nb c d\r\n"),
            ("a\\\r\nb c\r\nd\r\n", "a\\\r\nb c d\r\n"),
            ("`x`  \nb\nc\n", "`x`  \nb c\n"),
            ("`x`\\\nb\nc\n", "`x`\\\nb c\n"),
            ("a\nb  \nc\nd\n", "a b  \nc d\n"),
        ] {
            assert_formats(input, want);
        }
    }

    #[test]
    fn keeps_line_end_of_link_title() {
        for (input, want) in [
            (
                "one two\nthree [link](/a \"first\nsecond\") four five\nsix\n",
                "one two three [link](/a \"first\nsecond\") four five six\n",
            ),
            (
                "one\ntwo [link](/a \"first  \nsecond\") three\nfour\n",
                "one two [link](/a \"first  \nsecond\") three four\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    #[test]
    fn keeps_no_break_space() {
        for column in 70..=80 {
            let input = format!("{}\n", at_column("non\u{a0}break", column));
            let formatted = format(&input);
            assert!(formatted.text.contains("non\u{a0}break"), "{formatted:?}");
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_fits(&formatted.text);
        }
    }

    #[test]
    fn tab_becomes_space_or_line_break() {
        let long = "a".repeat(78);
        for (input, want) in [
            ("a\tb\n".to_string(), "a b\n".to_string()),
            ("a \t b\n".to_string(), "a b\n".to_string()),
            (format!("{long}\tnext\n"), format!("{long}\nnext\n")),
        ] {
            assert_formats(&input, &want);
        }
    }

    #[test]
    fn backslash_word_stays_with_next_word() {
        for column in 70..=80 {
            let input = format!("{}\n", at_column("dir\\ next", column));
            let formatted = format(&input);
            assert!(formatted.text.contains("dir\\ next"), "{formatted:?}");
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        }
        // A soft line break after a backslash and a space stays.
        let long = "a".repeat(70);
        assert_formats(
            &format!("{long} dir\\ \nnext b c\nd\n"),
            &format!("{long} dir\\ \nnext b c d\n"),
        );
        // Two backslashes are an escaped backslash: the line can break after
        // them.
        let long = "a".repeat(74);
        assert_formats(
            &format!("{long} dir\\\\ next\n"),
            &format!("{long} dir\\\\\nnext\n"),
        );
    }

    /// Checks that each line of `text` passes the parses of the line start
    /// check.
    fn assert_line_starts(text: &str) {
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            assert!(
                is_one_paragraph(&format!("\n{line}")),
                "{line:?} in {text:?}"
            );
            if index > 0 {
                let before = lines[index - 1];
                assert!(
                    is_one_paragraph(&format!("\n{before}\n{line}")),
                    "{before:?} and {line:?} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn block_start_words_do_not_start_a_line() {
        const NEVER_FIRST: &[&str] = &["-", "+", "1.", "#", ">", "[^x]:foo", "<div>"];
        for word in BLOCK_START {
            for column in 70..=80 {
                let line = at_column(word, column);
                let last = &line[..column + word.len()];
                for input in [format!("{line}\n"), format!("{last}\n")] {
                    let formatted = format(&input);
                    assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
                    assert_line_starts(&formatted.text);
                    for output_line in formatted.text.lines() {
                        let first = output_line.split(' ').next().unwrap();
                        assert!(!NEVER_FIRST.contains(&first), "{formatted:?}");
                        assert!(!["---", "==="].contains(&output_line), "{formatted:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn setext_underline_word_does_not_start_a_line() {
        let long = "a".repeat(77);
        for underline in ["===", "--", "="] {
            assert_formats(
                &format!("{long}\nb {underline}\n"),
                &format!("{long} b {underline}\n"),
            );
        }
    }

    #[test]
    fn space_run_over_two_text_nodes_is_a_wrap_point() {
        assert_formats("a   b\n", "a b\n");
        assert_formats("a  *  b\n", "a * b\n");
    }

    #[test]
    fn keeps_leading_spaces_as_prefix() {
        let words = forty_words();
        let formatted = format(&format!("  {}\n", words.join("\n")));
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        let lines: Vec<&str> = formatted.text.lines().collect();
        assert!(lines.len() > 1, "{lines:?}");
        for line in &lines {
            assert!(
                line.starts_with("  ") && !line.starts_with("   "),
                "{line:?}"
            );
        }
        assert_fits(&formatted.text);
    }

    #[test]
    fn new_line_breaks_use_crlf() {
        let words = forty_words();
        let formatted = format(&format!("{}\r\n", words.join(" ")));
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        assert!(formatted.text.lines().count() > 1, "{formatted:?}");
        assert_eq!(
            formatted.text.matches('\n').count(),
            formatted.text.matches("\r\n").count()
        );
    }

    #[test]
    fn edit_at_end_without_line_end() {
        assert_formats("a b\nc", "a b c\n");
        assert_formats("a b\nc  ", "a b c\n");
    }

    #[test]
    fn container_paragraph_gets_no_edit() {
        let words = forty_words().join(" ");
        for input in [
            format!("> {words}\n"),
            format!("- {words}\n"),
            "> a\n> b\n".to_string(),
        ] {
            let formatted = format(&input);
            assert_eq!(formatted.text, input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        }
    }

    #[test]
    fn reports_paragraph_with_failed_check() {
        let input = "Para.\r\n\r\na | b\r\n--- | ---\r\n1 | 2\r\n";
        let formatted = format(input);
        assert_eq!(formatted.text, input);
        assert_eq!(
            formatted.not_formatted,
            [NotFormatted {
                line: 3,
                reason: LF_PARSE.to_string(),
            }]
        );
    }

    #[test]
    fn check_paragraph_finds_a_changed_paragraph() {
        assert_eq!(check_paragraph("a\nb", "a b", false), Ok(()));
        assert_eq!(
            check_paragraph("a ===", "a\n===", false),
            Err(PARSE_CHANGED)
        );
        // Both texts have a hard line break.
        assert_eq!(
            check_paragraph("a\\\nb", "a  \nb", false),
            Err(CHARACTER_CHANGED)
        );
    }

    /// A URL or an email without angle brackets gives a Link with a Text node
    /// that has no source range. The URL is one word.
    #[test]
    fn wraps_paragraph_with_url_without_brackets() {
        for (input, want) in [
            (
                "See https://example.com/a\nfor more.\n",
                "See https://example.com/a for more.\n",
            ),
            (
                "See www.example.com/a\nfor more.\n",
                "See www.example.com/a for more.\n",
            ),
            (
                "Mail x@example.org\nfor more.\n",
                "Mail x@example.org for more.\n",
            ),
            ("https://example.com/a\nb\n", "https://example.com/a b\n"),
            (
                "a (https://e.com/c)\n*https://e.com/d*\n`x`https://e.com/e\nb\n",
                "a (https://e.com/c) *https://e.com/d* `x`https://e.com/e b\n",
            ),
        ] {
            assert_formats(input, want);
        }
        let long = "a".repeat(60);
        assert_formats(
            &format!("{long} https://example.com/some/long/path/x y\n"),
            &format!("{long}\nhttps://example.com/some/long/path/x y\n"),
        );
    }

    /// The source has a paragraph whose content alone is a list or a fenced
    /// div.
    #[test]
    fn reports_paragraph_whose_content_alone_is_not_one_paragraph() {
        for (input, line) in [
            ("- ---\n\n  ::: note\n  the line\n  :::\n", 3),
            (
                "- a\n  - b\n  - ---\n\n    text\n  - x engine\n    more\n",
                6,
            ),
        ] {
            let formatted = format(input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line,
                    reason: NOT_ONE_PARAGRAPH.to_string(),
                }]
            );
        }
    }

    /// A line after a hard line break starts a block alone, but not after
    /// the lines before it.
    #[test]
    fn line_after_hard_break_is_parsed_with_its_context() {
        for input in [
            "x  \n2. foo bar\n",
            "x\\\n2.\n",
            "w  \n[f]:y\n",
            "b  \n<n a=\"\">\n",
            "a `\n<b>\n` c\n",
            "a  \n2. b  \nc d e\n",
        ] {
            assert_formats(input, input);
        }
    }

    /// The line before a line follows a hard line break and starts a block
    /// alone. The parse from the last line after a wrap point decides.
    #[test]
    fn wraps_lines_after_a_line_that_starts_a_block_alone() {
        let input = "Signed by the author  \n2024. The year in which the work was done and \
                     checked by all\nmembers of the team, and then the report was sent to the \
                     board for a\nfinal review.\n";
        assert_formats(
            input,
            "Signed by the author  \n2024. The year in which the work was done and checked by \
             all members of the\nteam, and then the report was sent to the board for a final \
             review.\n",
        );
        let longer = format!("{}{}\n", input.trim_end(), " more".repeat(60));
        let formatted = format(&longer);
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        assert_fits(&formatted.text);
        assert_formats("x  \n2.\n\\\ne\n", "x  \n2. \\\ne\n");
        assert_formats(
            &format!("a  \n2. b  \n3. c  \nd e f{}\n", " word".repeat(30)),
            &format!(
                "a  \n2. b  \n3. c  \nd e f{}\nword{}\n",
                " word".repeat(15),
                " word".repeat(14)
            ),
        );
    }

    /// The lines before the last line follow hard line breaks. A word at the
    /// wrap column that starts a block does not start the next line.
    #[test]
    fn block_start_word_after_hard_break_context_does_not_start_a_line() {
        let words = "w ".repeat(39);
        for tail in ["=", "==", "-", "--", "==="] {
            let input = format!("intro  \n2024.  \n{words}{tail}\n");
            assert_formats(&input, &input);
        }
        for tail in ["- x", "# x", "> x", "1) x", "+ x"] {
            let input = format!("intro  \n2024.  \n{words}{tail}\n");
            let want = format!("intro  \n2024.  \n{words}{}\n", tail.replace(' ', "\n"));
            assert_formats(&input, &want);
        }
    }

    /// The line with the next word starts a block, and no later word makes
    /// it one Paragraph.
    #[test]
    fn reports_paragraph_without_permitted_line_start() {
        for input in [":::\n_\n", "x\\\n+\n2\n"] {
            let formatted = format(input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line: 1,
                    reason: NO_LINE_START.to_string(),
                }]
            );
        }
    }

    /// Only a paragraph on the first line of the file gets the parse of its
    /// content alone: there `--` on a line opens a metadata block.
    #[test]
    fn content_alone_is_parsed_only_on_the_first_line() {
        let long = "y".repeat(85);
        for (input, want) in [
            ("a\n\n--\nx\n".to_string(), "a\n\n-- x\n".to_string()),
            (
                "---\na: b\n---\n--\nx\n".to_string(),
                "---\na: b\n---\n-- x\n".to_string(),
            ),
            (format!("\n-- {long}\n"), format!("\n--\n{long}\n")),
        ] {
            assert_formats(&input, &want);
        }
        let input = format!("-- {long}\n");
        let formatted = format(&input);
        assert_eq!(formatted.text, input);
        assert_eq!(
            formatted.not_formatted,
            [NotFormatted {
                line: 1,
                reason: PARSE_CHANGED.to_string(),
            }]
        );
    }

    /// The parser gives the Text of a line of one multi-byte space a range
    /// that starts inside the character.
    #[test]
    fn text_range_inside_a_character_is_no_range() {
        for input in ["- [ ]\n\u{a0}\n", "- [ ]\n\u{3000}", "+ [x]\n\u{2003}"] {
            let (arena, root) = fingerprint::parse(input);
            let mut node = root;
            while !matches!(arena[node].kind_data(), KindData::Paragraph(_)) {
                node = arena[node].children(&arena).next().unwrap();
            }
            let result = texts(&arena, input, node, true, &mut Vec::new());
            assert_eq!(result, Err(NO_RANGE), "{input:?}");
        }
    }

    #[test]
    fn generated_top_level_paragraphs_get_an_edit_or_a_report() {
        for seed in 0..case_count() {
            let input = generate(seed);
            let doc = Document::new(&input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"));
            let paragraphs = doc.arena[doc.root]
                .children(&doc.arena)
                .filter(|&child| matches!(doc.arena[child].kind_data(), KindData::Paragraph(_)))
                .count();
            let output = reflow(&doc);
            assert_eq!(
                output.edits.len() + output.not_formatted.len(),
                paragraphs,
                "seed {seed}: {input:?}"
            );
            for report in &output.not_formatted {
                assert!(
                    REASONS.contains(&report.reason.as_str()),
                    "seed {seed}: {report:?}"
                );
                if report.reason == LF_PARSE {
                    assert!(
                        lf_content_has_table(&doc, report.line),
                        "seed {seed}: {report:?}: {input:?}"
                    );
                }
            }
        }
    }

    /// Returns true when the content of the top-level paragraph at 1-based
    /// line `line`, with LF line ends and after an empty line, has a Table.
    fn lf_content_has_table(doc: &Document<'_>, line: usize) -> bool {
        let segments = doc.arena[doc.root]
            .children(&doc.arena)
            .find_map(|child| match doc.arena[child].type_data() {
                TypeData::Block(block)
                    if matches!(doc.arena[child].kind_data(), KindData::Paragraph(_))
                        && doc.lines.line_of(block.source()[0].start()) + 1 == line =>
                {
                    Some(block.source())
                }
                _ => None,
            })
            .unwrap();
        let content = &doc.source[segments[0].start()..segments[segments.len() - 1].stop()];
        let text = format!("\n{}", content.replace("\r\n", "\n"));
        let (arena, root) = fingerprint::parse(&text);
        let mut children = arena[root].children(&arena);
        children.any(|child| matches!(arena[child].kind_data(), KindData::Table(_)))
    }
}
