//! The reflow rule: a paragraph in the Document or in a container is wrapped
//! to the line width.
//!
//! The rule divides the paragraph content into words, wrap points, and fixed
//! breaks. A wrap point is a run of spaces and tabs in the range of a Text
//! node, or a soft line break. A fixed break is each other line end. The rule
//! fills each line with words, and the parser decides which line starts are
//! permitted. Each line after the first gets the continuation prefix of the
//! containers.

use std::any::Any;
use std::ops::Range;

use rushdown::ast::{Arena, KindData, LinkKind, NodeRef, TextQualifier, TypeData};
use rushdown::matches_extension_kind;
use rushdown::text::{Index, Segment, Value};
use rushdown_definition_list::{DefinitionList, TermDefinition};
use rushdown_fenced_div::FencedDiv;
use rushdown_footnote::FootnoteDefinition;

use super::whitespace::start_lines;
use super::{block_start, Document, Edit, NotFormatted, RuleOutput};
use crate::bracketed_span::BracketedSpan;
use crate::caption::Caption;
use crate::fmt::fingerprint;

/// The line width in characters.
const WIDTH: usize = 80;

pub(super) const NO_RANGE: &str = "a text node has no source range in the paragraph";
pub(crate) const NOT_ONE_PARAGRAPH: &str = "the paragraph content alone is not one paragraph";
const NO_LINE_START: &str = "the paragraph has no permitted line start";
pub(crate) const LF_PARSE: &str = "the paragraph parses differently with LF line ends";
pub(super) const PARSE_CHANGED: &str = "the paragraph parses differently after the reflow";
const CHARACTER_CHANGED: &str = "the reflow changes a character of the paragraph";
const CONTAINER: &str = "the paragraph is in a block that the rule does not wrap";
const TAB_PREFIX: &str = "the rule does not copy a tab in this container prefix";

/// The reasons of the reflow rule for a paragraph that gets no edit.
#[cfg(test)]
const REASONS: &[&str] = &[
    CONTAINER,
    TAB_PREFIX,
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

/// The reflow rule. Each paragraph of the tree gets one edit, or a report
/// when the rule cannot wrap it. The edit replaces the text from the start of
/// the first segment to the end of the spaces and tabs after the last
/// segment, before its line end.
pub(super) fn reflow(doc: &Document<'_>) -> RuleOutput {
    let mut output = RuleOutput::default();
    let mut stack = vec![doc.root];
    while let Some(node_ref) = stack.pop() {
        let node = &doc.arena[node_ref];
        let (KindData::Paragraph(_), TypeData::Block(block)) = (node.kind_data(), node.type_data())
        else {
            stack.extend(node.children(&doc.arena));
            continue;
        };
        let segments = block.source();
        let Some(first) = segments.first() else {
            continue;
        };
        let result = match container_ancestors(&doc.arena, node_ref) {
            Some(in_div) => paragraph_edit(doc, node_ref, segments, in_div),
            None => Err(CONTAINER),
        };
        match result {
            Ok(edit) => output.edits.push(edit),
            Err(reason) => output.not_formatted.push(NotFormatted {
                line: doc.lines.line_of(first.start()) + 1,
                reason: reason.to_string(),
            }),
        }
    }
    output
}

/// Returns `Some(in_div)` when each ancestor of `node_ref` is a Document,
/// Blockquote, List, ListItem, FencedDiv, FootnoteDefinition,
/// DefinitionList, TermDefinition, or Caption. `in_div` is true when an
/// ancestor is a FencedDiv. Returns `None` for each other ancestor.
fn container_ancestors(arena: &Arena, node_ref: NodeRef) -> Option<bool> {
    let mut in_div = false;
    let mut parent = arena[node_ref].parent();
    while let Some(node_ref) = parent {
        match arena[node_ref].kind_data() {
            KindData::Document(_)
            | KindData::Blockquote(_)
            | KindData::List(_)
            | KindData::ListItem(_) => {}
            KindData::Extension(_) if matches_extension_kind!(arena, node_ref, FencedDiv) => {
                in_div = true;
            }
            KindData::Extension(_)
                if matches_extension_kind!(arena, node_ref, FootnoteDefinition)
                    || matches_extension_kind!(arena, node_ref, DefinitionList)
                    || matches_extension_kind!(arena, node_ref, TermDefinition)
                    || matches_extension_kind!(arena, node_ref, Caption) => {}
            _ => return None,
        }
        parent = arena[node_ref].parent();
    }
    Some(in_div)
}

/// Returns the edit of one paragraph, or the reason when the paragraph gets
/// no edit. The paragraph content after an empty line must be one Paragraph,
/// also with LF line ends. `in_div` is true when the paragraph is in a
/// FencedDiv: then the content must also be one Paragraph in a FencedDiv.
fn paragraph_edit(
    doc: &Document<'_>,
    node_ref: NodeRef,
    segments: &[Segment],
    in_div: bool,
) -> Result<Edit, &'static str> {
    let source = doc.source;
    let start = segments[0].start();
    let last_stop = segments[segments.len() - 1].stop();
    let stop = content_stop(source, segments);
    // The run of spaces and tabs before a segment after the first stays in
    // the old content: without it, the line can start a block.
    let mut old = String::from(&source[start..segments[0].stop()]);
    for seg in &segments[1..] {
        let indent = source[..seg.start()]
            .bytes()
            .rev()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        old.push_str(&source[seg.start() - indent..seg.stop()]);
    }
    if !is_one_paragraph(&format!("\n{old}")) || (in_div && !is_one_paragraph_in_div(&old)) {
        return Err(NOT_ONE_PARAGRAPH);
    }
    if old.contains("\r\n") && !is_one_paragraph(&format!("\n{}", old.replace("\r\n", "\n"))) {
        return Err(LF_PARSE);
    }
    let content = split(doc, node_ref, segments)?;

    let (first_prefix, rest_prefix) = prefixes(doc, node_ref, start);
    let prefix_widths = (first_prefix.chars().count(), rest_prefix.chars().count());
    let filled = || {
        fill(
            source,
            &content,
            0,
            WIDTH.saturating_sub(prefix_widths.0),
            WIDTH.saturating_sub(prefix_widths.1),
        )
    };
    let line_start = start - first_prefix.len();
    let tab = tab_prefix(doc, node_ref, line_start, first_prefix);
    // With a tab in the prefix, a second line gets a report. An earlier
    // line break only adds lines.
    let (mut lines, broke) = fix_line_starts(
        source,
        &content,
        filled(),
        in_div,
        (!tab).then_some(prefix_widths),
    )
    .ok_or(NO_LINE_START)?;
    // The lines after an earlier line break can join later words. Keep them
    // only when their longest line is not longer and they have fewer
    // characters over the width than the lines without the break.
    if broke {
        if let Some((joined, _)) = fix_line_starts(source, &content, filled(), in_div, None) {
            let (new, old) = (
                overflow(source, &content, &lines, prefix_widths),
                overflow(source, &content, &joined, prefix_widths),
            );
            if new.0 > old.0 || new.1 >= old.1 {
                lines = joined;
            }
        }
    }
    if lines.len() > 1 && tab {
        return Err(TAB_PREFIX);
    }
    // The line parse has no paragraph before the line: a first line `: b`
    // after a paragraph and an empty line makes that paragraph a term.
    let first_line = line_text(source, &content, lines[0]);
    let source_line = source[start..]
        .split(['\r', '\n'])
        .next()
        .unwrap_or_default()
        .trim_end_matches([' ', '\t']);
    if first_line != source_line
        && !is_paragraph_after_paragraph(&first_line)
        && is_paragraph_after_paragraph(source_line)
    {
        return Err(NO_LINE_START);
    }
    let text = render(doc, &content, &lines, &rest_prefix);
    // The old content ends with the line end of the last segment, when the
    // segment has one. The new content gets the same line end.
    let new = render(doc, &content, &lines, "") + &source[stop..last_stop];
    // The blank-line rule removes the blank lines before the first block of
    // a file without front matter. The paragraph can then start on line 0.
    let line = doc.lines.line_of(start);
    let on_first_line = line == 0
        || (doc.body_start == 0
            && doc.block_lines.first() == Some(&line)
            && start_lines(doc).is_some_and(|run| run.end == line));
    check_paragraph(&old, &new, on_first_line)?;

    let trailing = source[stop..]
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    Ok(Edit {
        range: start..stop + trailing,
        text,
    })
}

/// Returns the prefix of the first line and the continuation prefix of the
/// paragraph whose first segment starts at `start`. The first prefix is the
/// source text before `start` on its line. In the continuation prefix, each
/// `>` and each tab stays, and each other character becomes a space. A `>`
/// whose next character is not a space or a tab gets a space after it. For
/// each FootnoteDefinition that starts on the line, 4 spaces replace the
/// characters from its `pos()` to the start of its first child. When that
/// child is a List, 4 spaces replace only the label text `[^label]:`.
fn prefixes<'s>(doc: &Document<'s>, node_ref: NodeRef, start: usize) -> (&'s str, String) {
    let line_start = doc.lines.start(doc.lines.line_of(start));
    let first = &doc.source[line_start..start];

    let mut footnotes = Vec::new();
    let mut parent = doc.arena[node_ref].parent();
    while let Some(node_ref) = parent {
        let node = &doc.arena[node_ref];
        if let KindData::Extension(ext) = node.kind_data() {
            if let Some(definition) =
                (ext.as_ref() as &dyn Any).downcast_ref::<FootnoteDefinition>()
            {
                let child = node.first_child();
                let mut child_start = child.and_then(|child| block_start(&doc.arena, child));
                let label = format!("[^{}]:", definition.label().str(doc.source));
                if let (Some(child), Some(pos)) = (child, node.pos()) {
                    if matches!(doc.arena[child].kind_data(), KindData::List(_))
                        && doc.source[pos..].starts_with(&label)
                    {
                        child_start = Some(pos + label.len());
                    }
                }
                if let (Some(pos), Some(child_start)) = (node.pos(), child_start) {
                    if line_start <= pos {
                        footnotes.push(pos..child_start);
                    }
                }
            }
        }
        parent = node.parent();
    }

    let mut rest = String::new();
    for (index, character) in first.char_indices() {
        let offset = line_start + index;
        if let Some(span) = footnotes.iter().find(|span| span.contains(&offset)) {
            if offset == span.start {
                rest.push_str("    ");
            }
            continue;
        }
        rest.push(if matches!(character, '>' | '\t') {
            character
        } else {
            ' '
        });
        if character == '>' && !quote_space_follows(first, index) {
            rest.push(' ');
        }
    }
    (first, rest)
}

/// Returns true when the character after the `>` at byte `index` of `text`
/// is a space or a tab.
fn quote_space_follows(text: &str, index: usize) -> bool {
    matches!(text[index + 1..].chars().next(), Some(' ' | '\t'))
}

/// Returns true when the rule does not copy a tab of `first`, the text before
/// the paragraph on its first line: `first` has a tab, and a ListItem or
/// TermDefinition ancestor starts on the line after the line start, or a `>`
/// of `first` has a next character that is not a space or a tab. After a
/// nested list or definition marker, the parser counts a tab stop from the
/// container content, and a space after a `>` moves a later tab stop.
fn tab_prefix(doc: &Document<'_>, node_ref: NodeRef, line_start: usize, first: &str) -> bool {
    if !first.contains('\t') {
        return false;
    }
    if first
        .char_indices()
        .any(|(index, character)| character == '>' && !quote_space_follows(first, index))
    {
        return true;
    }
    let line = doc.lines.line_of(line_start);
    let mut parent = doc.arena[node_ref].parent();
    while let Some(node_ref) = parent {
        let node = &doc.arena[node_ref];
        let marker = matches!(node.kind_data(), KindData::ListItem(_))
            || matches_extension_kind!(doc.arena, node_ref, TermDefinition);
        if let (true, Some(pos)) = (marker, node.pos()) {
            if pos > line_start && doc.lines.line_of(pos) == line {
                return true;
            }
        }
        parent = node.parent();
    }
    false
}

/// Returns true when `line` after a paragraph and an empty line gives two
/// Paragraphs.
fn is_paragraph_after_paragraph(line: &str) -> bool {
    let (arena, root) = fingerprint::parse(&format!("p\n\n{line}"));
    let children: Vec<NodeRef> = arena[root].children(&arena).collect();
    children.len() == 2
        && children
            .iter()
            .all(|&child| matches!(arena[child].kind_data(), KindData::Paragraph(_)))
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

/// Returns the end of the paragraph content: the end of the last segment
/// before its line end.
fn content_stop(source: &str, segments: &[Segment]) -> usize {
    let last = &segments[segments.len() - 1];
    let text = &source[last.start()..last.stop()];
    let line_end = if text.ends_with("\r\n") {
        2
    } else {
        usize::from(text.ends_with('\n'))
    };
    last.stop() - line_end
}

/// Divides the paragraph content into words and separators. Gives an error
/// when a segment is empty, or when a segment before the last does not end
/// with a line end.
fn split(
    doc: &Document<'_>,
    node_ref: NodeRef,
    segments: &[Segment],
) -> Result<Content, &'static str> {
    let source = doc.source;
    let start = segments[0].start();
    let stop = content_stop(source, segments);
    if segments.iter().any(|seg| seg.start() == seg.stop())
        || segments[..segments.len() - 1]
            .iter()
            .any(|seg| !source[seg.start()..seg.stop()].ends_with('\n'))
    {
        return Err(NO_RANGE);
    }

    let mut nodes = Vec::new();
    texts(&doc.arena, source, node_ref, true, &mut nodes)?;
    let in_segment = |range: &Range<usize>| {
        range.end <= stop
            && segments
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

/// Fills each line with words from word `from`: the first line up to
/// `first_width` characters, each other line up to `rest_width` characters.
/// A fixed break always starts a new line. A word that is longer than the
/// width stays alone on its line.
fn fill(
    source: &str,
    content: &Content,
    from: usize,
    first_width: usize,
    rest_width: usize,
) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = from;
    let mut used = width(source, &content.words[from]);
    for (index, word) in content.words.iter().enumerate().skip(from + 1) {
        let word_width = width(source, word);
        let available = if lines.is_empty() {
            first_width
        } else {
            rest_width
        };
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

/// Returns true when `text` after the opening line of a fenced div and an
/// empty line gives one FencedDiv with one Paragraph: a line of `text` does
/// not close the div.
fn is_one_paragraph_in_div(text: &str) -> bool {
    let (arena, root) = fingerprint::parse(&format!("::: d\n\n{text}"));
    let mut children = arena[root].children(&arena);
    let (Some(div), None) = (children.next(), children.next()) else {
        return false;
    };
    let mut inner = arena[div].children(&arena);
    matches_extension_kind!(arena, div, FencedDiv)
        && matches!(
            (inner.next(), inner.next()),
            (Some(child), None) if matches!(arena[child].kind_data(), KindData::Paragraph(_))
        )
}

/// Returns true when line `index` of `lines` can start a line of the
/// paragraph: the line after an empty line is one Paragraph, and the line
/// before and the line, after an empty line, are one Paragraph. A line after
/// a fixed break starts with the same word as in the source, so only the
/// second parse applies to it. When `in_div` is true, the line must also not
/// close a fenced div.
///
/// When the line before follows a fixed break, the second parse can also
/// start at line k: the last line before the line that is the first line or
/// follows a wrap point. Line k starts a paragraph alone, so the lines after
/// it are in the paragraph, as in the document.
fn is_permitted(
    source: &str,
    content: &Content,
    lines: &[Line],
    index: usize,
    in_div: bool,
) -> bool {
    let follows_wrap = |i: usize| i == 0 || content.breaks[lines[i].start - 1] == Break::Wrap;
    let text = line_text(source, content, lines[index]);
    if in_div && !is_one_paragraph_in_div(&text) {
        return false;
    }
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
/// When `prefix_widths` has the prefix widths of the first line and of the
/// other lines, and that line fits the line width before the move and not
/// after it, a line break before an earlier word of that line is tried
/// first, one time for each line start (`break_earlier`). When the first
/// line or a line after a fixed break is not permitted, the next word joins
/// it. Returns the lines, and true when a break of `break_earlier` is used.
/// Returns `None` when no word can join such a line.
fn fix_line_starts(
    source: &str,
    content: &Content,
    mut lines: Vec<Line>,
    in_div: bool,
    prefix_widths: Option<(usize, usize)>,
) -> Option<(Vec<Line>, bool)> {
    let mut moved = vec![false; content.words.len()];
    let mut broke = false;
    let mut index = 0;
    while index < lines.len() {
        if is_permitted(source, content, &lines, index, in_div) {
            index += 1;
            continue;
        }
        let start = lines[index].start;
        if start > 0 && content.breaks[start - 1] == Break::Wrap {
            if let Some((first, rest)) = prefix_widths {
                let prefix = if index == 1 { first } else { rest };
                let before = prefix + line_text(source, content, lines[index - 1]).chars().count();
                let joined = before + 1 + width(source, &content.words[start]);
                if before <= WIDTH && joined > WIDTH && !moved[start] {
                    moved[start] = true;
                    let rest_width = WIDTH.saturating_sub(rest);
                    if let Some(earlier) =
                        break_earlier(source, content, &lines, index, in_div, rest_width)
                    {
                        lines = earlier;
                        broke = true;
                        index += 1;
                        continue;
                    }
                }
            }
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
    Some((lines, broke))
}

/// Returns the largest width of `lines` with their prefixes, and the sum of
/// the characters over the line width of each line.
fn overflow(
    source: &str,
    content: &Content,
    lines: &[Line],
    prefix_widths: (usize, usize),
) -> (usize, usize) {
    let widths = lines.iter().enumerate().map(|(index, line)| {
        let prefix = if index == 0 {
            prefix_widths.0
        } else {
            prefix_widths.1
        };
        prefix + line_text(source, content, *line).chars().count()
    });
    widths.fold((0, 0), |(max, over), width| {
        (max.max(width), over + width.saturating_sub(WIDTH))
    })
}

/// Returns the lines with a line break before a word of line `index - 1`
/// other than its first word, and the words from that word filled again:
/// the last such break after which lines `index - 1` and `index` are
/// permitted.
fn break_earlier(
    source: &str,
    content: &Content,
    lines: &[Line],
    index: usize,
    in_div: bool,
    rest_width: usize,
) -> Option<Vec<Line>> {
    let before = lines[index - 1];
    (before.start + 1..before.end).rev().find_map(|start| {
        let mut candidate = lines[..index].to_vec();
        candidate[index - 1].end = start;
        candidate.extend(fill(source, content, start, rest_width, rest_width));
        (is_permitted(source, content, &candidate, index - 1, in_div)
            && is_permitted(source, content, &candidate, index, in_div))
        .then_some(candidate)
    })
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
/// when the paragraph starts on the first line of the file after the
/// blank-line rule: only there a parse differs from the parse after an empty
/// line.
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
    use rushdown::ast::{KindData, NodeRef, TypeData};
    use rushdown::text::Segment;

    use super::{
        check_paragraph, is_one_paragraph, is_one_paragraph_in_div, reflow, texts,
        CHARACTER_CHANGED, LF_PARSE, NOT_ONE_PARAGRAPH, NO_LINE_START, NO_RANGE, PARSE_CHANGED,
        REASONS, TAB_PREFIX,
    };
    use crate::fmt::check::check_format;
    use crate::fmt::edit::{
        format_source, format_with, Document, Formatted, NotFormatted, CHANGED, UNSTABLE,
    };
    use crate::fmt::fingerprint;
    use crate::fmt::generate::{case_count, generate, prefix_lines, BLOCK_START};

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

    /// Returns the values of the RawHtml nodes of `text`.
    fn raw_html_values(text: &str) -> Vec<String> {
        let (arena, root) = fingerprint::parse(text);
        let mut values = Vec::new();
        let mut stack = vec![root];
        while let Some(node_ref) = stack.pop() {
            if let KindData::RawHtml(raw) = arena[node_ref].kind_data() {
                values.push(raw.str(text).to_string());
            }
            stack.extend(arena[node_ref].children(&arena));
        }
        values
    }

    #[test]
    fn breaks_before_word_before_raw_html_with_line_end() {
        let after = vec!["word"; 20].join(" ");
        for n in 0..=40 {
            let before = "word ".repeat(n);
            let input = format!("{before}c <!-- a\nb --> {after}\n");
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "n={n}: {formatted:?}");
            assert_fits(&formatted.text);
            assert_eq!(
                raw_html_values(&formatted.text),
                raw_html_values(&input),
                "n={n}"
            );
            assert_eq!(format(&formatted.text).text, formatted.text, "n={n}");
        }
    }

    #[test]
    fn breaks_before_word_before_line_start_that_is_not_permitted() {
        let words = "word ".repeat(15);
        for (input, want) in [
            (
                format!("{words}word # tail\n"),
                format!("{}\nword # tail\n", words.trim_end()),
            ),
            (
                format!("{words}c <!-- a --> tail\n"),
                format!("{}\nc <!-- a --> tail\n", words.trim_end()),
            ),
            (
                format!("{words}- <!-- a\nb --> tail\n"),
                format!(
                    "{}\nword - <!-- a\nb --> tail\n",
                    "word ".repeat(14).trim_end()
                ),
            ),
        ] {
            assert_formats(&input, &want);
        }
    }

    /// The first line of a footnote has 74 columns after `[^n]: `, and each
    /// other line has 76 columns after 4 spaces. The second input joins to a
    /// first line of 75 columns after the prefix.
    #[test]
    fn breaks_before_word_before_raw_html_on_first_line_of_footnote() {
        let words = |count: usize| vec!["word"; count].join(" ");
        for (count, word) in [(14, "c"), (13, "ccc")] {
            let input = format!(
                "[^n]: {} {word} <!-- a\nb --> {}\n",
                words(count),
                words(14)
            );
            let want = format!(
                "[^n]: {}\n    {word} <!-- a\n    b --> {}\n",
                words(count),
                words(14)
            );
            assert_formats(&input, &want);
        }
    }

    /// A word before inline raw HTML that starts its line stays with the raw
    /// HTML: no line start gives a shorter line. The first input has no
    /// earlier line break. In the second input, each earlier line break
    /// starts a line with `#`, a heading.
    #[test]
    fn keeps_long_line_when_no_earlier_break_is_permitted() {
        let long = "x".repeat(75);
        for input in [
            format!("{long} <!-- a\nb --> tail\n"),
            format!("{long} # # <!-- a\nb --> tail\n"),
        ] {
            assert_formats(&input, &input);
        }
    }

    /// A line break before `ccc` leaves `===` alone on its line, a setext
    /// underline under the line before it.
    #[test]
    fn keeps_long_line_when_earlier_break_leaves_setext_underline() {
        let words = vec!["word"; 16].join(" ");
        let input = format!("{words}\n=== {} <!-- a\nb --> tail\n", "c".repeat(73));
        assert_formats(&input, &input);
    }

    /// A line break before `b` leaves the raw HTML alone on the next line,
    /// so the raw HTML joins `b` on a line with a wider prefix: 88 columns
    /// after `>>>a`, 87 columns without the break. After `>>a`, both lines
    /// have 86 columns.
    #[test]
    fn keeps_long_line_when_earlier_break_gives_no_shorter_line() {
        for quote in [">>>", ">>"] {
            let input = format!("{quote}a b <!--{}-->\n", "x".repeat(73));
            assert_formats(&input, &input);
        }
    }

    /// The raw HTML from `<!-- word` to `-->` does not fit one line. The
    /// line break before `ab` gives a line of 82 columns; without it, the
    /// line has 94 columns.
    #[test]
    fn breaks_earlier_when_new_line_is_shorter_but_over_the_width() {
        let words = "<!-- word column > привет ab <!-- parser 日本語 x привет привет привет <!--";
        assert_formats(
            &format!("x[^n]\n\n[^n]: - $$ é naïve ab {words}\n      --> a 日本語 > é\n"),
            &format!("x[^n]\n\n[^n]: - $$ é naïve\n       ab {words}\n       --> a 日本語 > é\n"),
        );
    }

    /// The line before `<!--` has exactly 80 columns before the join.
    #[test]
    fn breaks_earlier_when_line_before_has_the_width() {
        let words = vec!["word"; 15].join(" ");
        assert_formats(
            &format!("{words} ccccc <!-- a\nb --> tail\n"),
            &format!("{words}\nccccc <!-- a\nb --> tail\n"),
        );
    }

    /// With a tab in this container prefix, a second line gets a report.
    #[test]
    fn keeps_long_line_when_tab_prefix_permits_one_line_only() {
        let input = format!("- -\t{}c <!-- a -->\n", "word ".repeat(14));
        assert_formats(&input, &input);
    }

    /// The second `#` joins a line of 78 columns and gives a line of exactly
    /// 80 columns.
    #[test]
    fn joins_word_when_joined_line_has_the_width() {
        let long = "x".repeat(79);
        let words = "yy ".repeat(25);
        assert_formats(
            &format!("{long} # {words}yyy # tail\n"),
            &format!("{long} #\n{words}yyy #\ntail\n"),
        );
    }

    /// Each `#` after the first joins a line that is longer than the width
    /// before the join, so no earlier line break is tried for it.
    #[test]
    fn breaks_once_before_run_of_words_that_do_not_start_a_line() {
        let hashes = "# ".repeat(200);
        assert_formats(
            &format!("x x x x x x x x x x {hashes}tail\n"),
            &format!("x x x x x x x x x\nx {}\ntail\n", hashes.trim_end()),
        );
    }

    #[test]
    fn setext_underline_word_does_not_start_a_line() {
        let long = "a".repeat(77);
        for underline in ["===", "--", "="] {
            let input = format!("{long}\nb {underline}\n");
            assert_formats(&input, &input);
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
        for tail in ["=", "==", "-", "--"] {
            let input = format!("intro  \n2024.  \n{words}{tail}\n");
            assert_formats(&input, &input);
        }
        assert_formats(
            &format!("intro  \n2024.  \n{words}===\n"),
            &format!("intro  \n2024.  \n{}\nw ===\n", "w ".repeat(38).trim_end()),
        );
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
    /// content alone: there `--` on a line opens a metadata block. The
    /// blank-line rule removes the empty line before `-- {long}`, so that
    /// paragraph is on the first line.
    #[test]
    fn content_alone_is_parsed_only_on_the_first_line() {
        let long = "y".repeat(85);
        for (input, want) in [
            ("a\n\n--\nx\n".to_string(), "a\n\n-- x\n".to_string()),
            (
                "---\na: b\n---\n--\nx\n".to_string(),
                "---\na: b\n---\n-- x\n".to_string(),
            ),
        ] {
            assert_formats(&input, &want);
        }
        for (input, line) in [(format!("-- {long}\n"), 1), (format!("\n-- {long}\n"), 2)] {
            let formatted = format(&input);
            assert_eq!(formatted.text, format!("-- {long}\n"), "{input:?}");
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line,
                    reason: PARSE_CHANGED.to_string(),
                }],
                "{input:?}"
            );
        }
    }

    /// A paragraph after the blank lines that the blank-line rule removes
    /// is wrapped. `--` on the first block line keeps the blank lines, but
    /// after the reflow `-- x` on line 0 lets the blank-line rule remove
    /// them, so a second format changes the block.
    #[test]
    fn paragraph_after_removed_blank_lines_is_on_the_first_line() {
        let words = ["word"; 18].join(" ");
        assert_formats(
            &format!("\n\n{words}\nx\n"),
            &format!("{}\n{} x\n", ["word"; 16].join(" "), ["word"; 2].join(" ")),
        );
        for input in ["\n\n--\nx\n", "\n\n> --\n> x\n"] {
            let formatted = format(input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line: 3,
                    reason: UNSTABLE.to_string(),
                }],
                "{input:?}"
            );
        }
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
    fn generated_paragraphs_get_an_edit_or_a_report() {
        for seed in 0..case_count() {
            let input = generate(seed);
            let doc = Document::new(&input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"));
            let paragraphs = paragraphs(&doc).len();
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

    /// Returns true when the content of the paragraph at 1-based line
    /// `line`, with LF line ends and after an empty line, has a Table.
    fn lf_content_has_table(doc: &Document<'_>, line: usize) -> bool {
        let segments = paragraphs(doc)
            .into_iter()
            .map(|node| segments(doc, node))
            .find(|segments| doc.lines.line_of(segments[0].start()) + 1 == line)
            .unwrap();
        let content: String = segments
            .iter()
            .map(|seg| &doc.source[seg.start()..seg.stop()])
            .collect();
        let text = format!("\n{}", content.replace("\r\n", "\n"));
        let (arena, root) = fingerprint::parse(&text);
        let mut children = arena[root].children(&arena);
        children.any(|child| matches!(arena[child].kind_data(), KindData::Table(_)))
    }

    /// Returns each Paragraph of the tree of `doc`, in source order.
    fn paragraphs(doc: &Document<'_>) -> Vec<NodeRef> {
        let mut out = Vec::new();
        let mut stack = vec![doc.root];
        while let Some(node_ref) = stack.pop() {
            if matches!(doc.arena[node_ref].kind_data(), KindData::Paragraph(_)) {
                out.push(node_ref);
            }
            let children: Vec<NodeRef> = doc.arena[node_ref].children(&doc.arena).collect();
            stack.extend(children.into_iter().rev());
        }
        out
    }

    /// Returns the line segments of the paragraph `node_ref`.
    fn segments<'d>(doc: &'d Document<'_>, node_ref: NodeRef) -> &'d [Segment] {
        match doc.arena[node_ref].type_data() {
            TypeData::Block(block) => block.source(),
            _ => panic!("not a block"),
        }
    }

    /// Returns the kind names of the ancestors of `node_ref` below the
    /// Document, from the top.
    fn ancestor_kinds(doc: &Document<'_>, node_ref: NodeRef) -> Vec<&'static str> {
        let mut out = Vec::new();
        let mut parent = doc.arena[node_ref].parent();
        while let Some(node_ref) = parent {
            if node_ref != doc.root {
                out.push(doc.arena[node_ref].kind_data().kind_name());
            }
            parent = doc.arena[node_ref].parent();
        }
        out.reverse();
        out
    }

    /// Returns the source text before each segment of the paragraph
    /// `node_ref` on its line.
    fn line_prefixes<'s>(doc: &Document<'s>, node_ref: NodeRef) -> Vec<&'s str> {
        segments(doc, node_ref)
            .iter()
            .map(|seg| &doc.source[doc.lines.start(doc.lines.line_of(seg.start()))..seg.start()])
            .collect()
    }

    /// Returns the paragraph of `doc` whose first segment starts with `word`.
    fn paragraph_with(doc: &Document<'_>, word: &str) -> NodeRef {
        paragraphs(doc)
            .into_iter()
            .find(|&node| doc.source[segments(doc, node)[0].start()..].starts_with(word))
            .unwrap_or_else(|| panic!("no paragraph {word:?} in {:?}", doc.source))
    }

    /// A container of the generator.
    struct Container {
        name: &'static str,
        /// The line before the children, or an empty text.
        head: &'static str,
        /// The prefix of the first line and of the other lines of the
        /// children.
        first: &'static str,
        rest: &'static str,
        /// The line after the children, or an empty text.
        tail: &'static str,
        /// The continuation prefix of a paragraph on the first line.
        continuation: &'static str,
        /// The kind names of the container nodes.
        kinds: &'static [&'static str],
        /// The lines before the children when the container holds another
        /// container.
        outer_lead: &'static [&'static str],
    }

    const CONTAINERS: &[Container] = &[
        Container {
            name: "block quote",
            head: "",
            first: "> ",
            rest: "> ",
            tail: "",
            continuation: "> ",
            kinds: &["Blockquote"],
            outer_lead: &[],
        },
        Container {
            name: "bullet list",
            head: "",
            first: "- ",
            rest: "  ",
            tail: "",
            continuation: "  ",
            kinds: &["List", "ListItem"],
            outer_lead: &[],
        },
        Container {
            name: "ordered list",
            head: "",
            first: "10. ",
            rest: "    ",
            tail: "",
            continuation: "    ",
            kinds: &["List", "ListItem"],
            outer_lead: &[],
        },
        // A task box followed by a block is paragraph text, so an outer task
        // item starts with a paragraph.
        Container {
            name: "task list",
            head: "",
            first: "- [ ] ",
            rest: "  ",
            tail: "",
            continuation: "      ",
            kinds: &["List", "ListItem"],
            outer_lead: &["t", ""],
        },
        Container {
            name: "footnote",
            head: "",
            first: "[^1]: ",
            rest: "    ",
            tail: "",
            continuation: "    ",
            kinds: &["FootnoteDefinition"],
            // `[^1]: ::: note` is a paragraph, and a footnote of the generator
            // starts with a paragraph.
            outer_lead: &["t", ""],
        },
        Container {
            name: "definition",
            head: "Term",
            first: ":   ",
            rest: "    ",
            tail: "",
            continuation: "    ",
            kinds: &["DefinitionList", "TermDefinition"],
            outer_lead: &[],
        },
        Container {
            name: "short definition",
            head: "Term",
            first: ": ",
            rest: "  ",
            tail: "",
            continuation: "  ",
            kinds: &["DefinitionList", "TermDefinition"],
            outer_lead: &[],
        },
        Container {
            name: "fenced div",
            head: "::: note",
            first: "",
            rest: "",
            tail: ":::",
            continuation: "",
            kinds: &["FencedDiv"],
            outer_lead: &[],
        },
    ];

    /// Lines with a paragraph: the lines, the index of the first line of the
    /// paragraph, and its expected continuation prefix.
    type Wrapped = (Vec<String>, usize, String);

    /// Puts `inner` into `container`. `outer` tells that `inner` holds a
    /// container.
    fn wrap(container: &Container, inner: Wrapped, outer: bool) -> Wrapped {
        let (lines, line, continuation) = inner;
        let mut children: Vec<String> = Vec::new();
        if outer {
            children.extend(container.outer_lead.iter().map(|line| line.to_string()));
        }
        let line = line + children.len();
        children.extend(lines);
        let own = if line == 0 {
            container.continuation
        } else {
            container.rest
        };
        let mut out: Vec<String> = Vec::new();
        if !container.head.is_empty() {
            out.push(container.head.to_string());
        }
        let line = line + out.len();
        out.extend(prefix_lines(children, container.first, container.rest));
        if !container.tail.is_empty() {
            out.push(container.tail.to_string());
        }
        (out, line, format!("{own}{continuation}"))
    }

    /// Checks the format of `lines`: no report, each line fits, the
    /// paragraph of `forty_words` has the ancestors `kinds`, its first line
    /// keeps its source prefix, each other line has the prefix
    /// `continuation`, and a second format gives the same text.
    fn assert_wraps_in_container(name: &str, wrapped: &Wrapped, kinds: &[&str]) {
        let (lines, line, continuation) = wrapped;
        let input = lines.join("\n") + "\n";
        let formatted = format(&input);
        assert!(formatted.not_formatted.is_empty(), "{name}: {formatted:?}");
        assert_fits(&formatted.text);
        assert_eq!(format(&formatted.text).text, formatted.text, "{name}");
        let problems = check_format(&input, |s| format_source(s).map(|f| f.text));
        assert!(problems.is_empty(), "{name}: {problems:?}");

        let doc = Document::new(&formatted.text).unwrap();
        let paragraph = paragraph_with(&doc, "w1x ");
        assert_eq!(ancestor_kinds(&doc, paragraph), kinds, "{name}: {input:?}");
        let prefixes = line_prefixes(&doc, paragraph);
        assert!(prefixes.len() > 1, "{name}: {formatted:?}");
        let source_first = &lines[*line][..lines[*line].find("w1x ").unwrap()];
        assert_eq!(prefixes[0], source_first, "{name}: {formatted:?}");
        for prefix in &prefixes[1..] {
            assert_eq!(prefix, continuation, "{name}: {formatted:?}");
        }
    }

    #[test]
    fn wraps_paragraph_in_each_container() {
        // A task box followed by a quote marker is paragraph text.
        let doc = Document::new("- [ ] > alpha\n").unwrap();
        let paragraph = paragraph_with(&doc, "> alpha");
        assert_eq!(ancestor_kinds(&doc, paragraph), ["List", "ListItem"]);

        let paragraph = || -> Wrapped { (vec![forty_words().join(" ")], 0, String::new()) };
        for container in CONTAINERS {
            let wrapped = wrap(container, paragraph(), false);
            assert_wraps_in_container(container.name, &wrapped, container.kinds);
        }
        for outer in CONTAINERS {
            for inner in CONTAINERS {
                let wrapped = wrap(outer, wrap(inner, paragraph(), false), true);
                let kinds = [outer.kinds, inner.kinds].concat();
                let name = format!("{} in {}", inner.name, outer.name);
                assert_wraps_in_container(&name, &wrapped, &kinds);
            }
        }
    }

    #[test]
    fn footnote_lines_use_their_own_widths() {
        let words = |count: usize| vec!["a"; count].join(" ");
        let input = format!("Text[^long-label].\n\n[^long-label]: {}\n", words(120));
        // The first line has 65 columns after the prefix of 15 characters,
        // and each other line has 76 columns after 4 spaces.
        let want = format!(
            "Text[^long-label].\n\n[^long-label]: {}\n    {}\n    {}\n    {}\n",
            words(33),
            words(38),
            words(38),
            words(11)
        );
        assert_formats(&input, &want);
        assert_eq!(want.lines().nth(2).unwrap().len(), 80);
        assert_eq!(want.lines().nth(3).unwrap().len(), 79);
    }

    #[test]
    fn lazy_line_gets_continuation_prefix() {
        let words = forty_words();
        let (a, b) = (words[..20].join(" "), words[20..].join(" "));
        for (input, continuation) in [
            (format!("> {a}\n{b}\n"), "> "),
            (format!("- {a}\n{b}\n"), "  "),
            (format!("> - {a}\n{b}\n"), ">   "),
            (format!("[^1]: {a}\n{b}\n"), "    "),
            (format!("Term\n:   {a}\n{b}\n"), "    "),
            (format!("> > {a}\n> {b}\n"), "> > "),
        ] {
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_eq!(format(&formatted.text).text, formatted.text);
            let doc = Document::new(&formatted.text).unwrap();
            let prefixes = line_prefixes(&doc, paragraph_with(&doc, "w1x "));
            assert!(prefixes.len() > 1, "{formatted:?}");
            for prefix in &prefixes[1..] {
                assert_eq!(*prefix, continuation, "{formatted:?}");
            }
        }
    }

    /// The prefix of each footnote that starts on the line becomes 4 spaces.
    /// A quote marker and a tab stay. A `>` line after the first line with
    /// the continuation prefix starts a block quote in the innermost
    /// container of the paragraph: the continuation lines are not lazy.
    #[test]
    fn continuation_prefix_keeps_quote_markers_and_tabs() {
        let words = forty_words().join(" ");
        for (input, continuation) in [
            (format!("[^1]: [^2]: {words}\n"), "        "),
            (format!("[^1]: > {words}\n"), "    > "),
            (format!("- [^1]: {words}\n"), "      "),
            (format!("[^1]: - {words}\n"), "       "),
            (format!("[^1]: - > {words}\n"), "       > "),
            (format!("[^1]: 1. > {words}\n"), "        > "),
            (format!("- [^1]: - {words}\n"), "         "),
            (format!(">[^1]: > {words}\n"), ">     > "),
            (format!(">1)  >{words}\n"), ">     > "),
            (format!("[^1]: - >{words}\n"), "       > "),
            (format!("-\t{words}\n"), " \t"),
            (format!(">\t{words}\n"), ">\t"),
        ] {
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_eq!(format(&formatted.text).text, formatted.text);
            let doc = Document::new(&formatted.text).unwrap();
            let paragraph = paragraph_with(&doc, "w1x ");
            let prefixes = line_prefixes(&doc, paragraph);
            assert!(prefixes.len() > 1, "{formatted:?}");

            let first = formatted.text.lines().next().unwrap();
            let probe = format!("{first}\n{}> probe\n", prefixes[1]);
            let probe_doc = Document::new(&probe).unwrap();
            let mut want = ancestor_kinds(&doc, paragraph);
            want.push("Blockquote");
            let quote = paragraph_with(&probe_doc, "probe");
            assert_eq!(ancestor_kinds(&probe_doc, quote), want, "{probe:?}");

            for prefix in &prefixes[1..] {
                assert_eq!(*prefix, continuation, "{formatted:?}");
            }
        }
    }

    /// The Text nodes of a grid table cell are children of the TableCell.
    #[test]
    fn keeps_grid_table_cell_text() {
        let text = vec!["word"; 18].join(" ");
        let rule = |c: &str| format!("+{}+", c.repeat(text.len() + 2));
        let table = [
            rule("-"),
            format!("| {:width$} |", "h", width = text.len()),
            rule("="),
            format!("| {text} |"),
            rule("-"),
        ];
        for prefix in ["", "> "] {
            let input = prefix_lines(table.to_vec(), prefix, prefix).join("\n") + "\n";
            let doc = Document::new(&input).unwrap();
            assert!(paragraphs(&doc).is_empty(), "{input:?}");
            let mut stack = vec![doc.root];
            let mut cells = 0;
            while let Some(node_ref) = stack.pop() {
                let node = &doc.arena[node_ref];
                if matches!(node.kind_data(), KindData::TableCell(_)) {
                    cells += 1;
                    assert!(node
                        .children(&doc.arena)
                        .all(|child| matches!(doc.arena[child].kind_data(), KindData::Text(_))));
                }
                stack.extend(node.children(&doc.arena));
            }
            assert_eq!(cells, 2, "{input:?}");
            let output = reflow(&doc);
            assert!(output.edits.is_empty() && output.not_formatted.is_empty());
            assert_formats(&input, &input);
        }
    }

    #[test]
    fn wraps_tight_list_item() {
        let input = format!("- {}\n- b\n", forty_words().join(" "));
        let formatted = format(&input);
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        let lines: Vec<&str> = formatted.text.lines().collect();
        assert!(lines.len() > 2, "{lines:?}");
        assert!(lines.iter().all(|line| !line.is_empty()), "{lines:?}");
        assert_fits(&formatted.text);
        let doc = Document::new(&formatted.text).unwrap();
        let mut children = doc.arena[doc.root].children(&doc.arena);
        let (Some(list), None) = (children.next(), children.next()) else {
            panic!("{formatted:?}");
        };
        let KindData::List(list) = doc.arena[list].kind_data() else {
            panic!("{formatted:?}");
        };
        assert!(list.is_tight(), "{formatted:?}");
    }

    /// The inputs with a paragraph of 120 words `a` in a container, with the
    /// available width of the first line and of the other lines.
    fn container_inputs() -> Vec<(String, usize, usize)> {
        let words = vec!["a"; 120].join(" ");
        [
            ("{}\n", 80, 80),
            (":::note\n{}\n:::\n", 80, 80),
            ("- {}\n- x\n", 78, 78),
            ("- {}\n\n- x\n", 78, 78),
            ("> {}\n", 78, 78),
            ("Term\n:  {}\n", 77, 77),
            ("10. {}\n", 76, 76),
            ("- x\n  - {}\n", 76, 76),
            ("> > {}\n", 76, 76),
            ("> - {}\n", 76, 76),
            ("- [ ] {}\n", 74, 74),
            ("Text[^1].\n\n[^1]: {}\n", 74, 76),
            ("Text[^long-label].\n\n[^long-label]: {}\n", 65, 76),
            ("Term\n:  x\n\n   {}\n", 77, 77),
            ("- x\n\n  {}\n", 78, 78),
            ("Text[^1].\n\n[^1]:\n    {}\n", 76, 76),
        ]
        .into_iter()
        .map(|(form, first, rest)| (form.replace("{}", &words), first, rest))
        .collect()
    }

    /// A container input with CRLF line ends gives the output of the input
    /// with LF line ends, with CRLF line ends.
    #[test]
    fn wraps_container_inputs_with_crlf() {
        for (input, _, _) in container_inputs() {
            let crlf = input.replace('\n', "\r\n");
            let formatted = format(&crlf);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_eq!(
                formatted.text,
                format(&input).text.replace('\n', "\r\n"),
                "{crlf:?}"
            );
            assert_eq!(format(&formatted.text).text, formatted.text, "{crlf:?}");
        }
    }

    /// Returns the available width after `prefix`.
    fn available(prefix: &str) -> usize {
        WIDTH.saturating_sub(prefix.chars().count())
    }

    #[test]
    fn wraps_container_inputs_to_their_widths() {
        for (input, first, rest) in container_inputs() {
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_fits(&formatted.text);
            assert_eq!(format(&formatted.text).text, formatted.text, "{input:?}");
            let doc = Document::new(&formatted.text).unwrap();
            for paragraph in paragraphs(&doc) {
                let segments = segments(&doc, paragraph);
                for seg in &segments[..segments.len() - 1] {
                    let line = doc.lines.line_of(seg.start());
                    let text = &doc.source[doc.lines.start(line)..seg.stop()];
                    let width = text.trim_end_matches(['\r', '\n']).chars().count();
                    assert!(width >= WIDTH - 1, "{text:?} in {:?}", formatted.text);
                }
            }
            let prefixes = line_prefixes(&doc, paragraph_with(&doc, "a a "));
            assert!(prefixes.len() > 1, "{formatted:?}");
            assert_eq!(available(prefixes[0]), first, "{formatted:?}");
            for prefix in &prefixes[1..] {
                assert_eq!(available(prefix), rest, "{formatted:?}");
            }
        }
        // The prefix is wider than the line: each word is on its own line.
        let input = format!("{}{}\n", "> ".repeat(45), vec!["word"; 40].join(" "));
        let formatted = format(&input);
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
        assert_eq!(format(&formatted.text).text, formatted.text);
        let doc = Document::new(&formatted.text).unwrap();
        let prefixes = line_prefixes(&doc, paragraph_with(&doc, "word"));
        assert_eq!(prefixes.len(), 40, "{formatted:?}");
        assert!(prefixes.iter().all(|prefix| available(prefix) == 0));
    }

    /// A line of only `:::` closes a fenced div, so the fill does not put
    /// `:::` alone on a line.
    #[test]
    fn in_div_line_does_not_close_the_div() {
        for (text, permitted) in [
            (":::", false),
            ("::::", false),
            ("::: alpha beta", true),
            ("alpha", true),
        ] {
            assert_eq!(is_one_paragraph_in_div(text), permitted, "{text:?}");
        }
        let last = at_column(":::", 81);
        let long = "y".repeat(90);
        for line in [last[..84].to_string(), format!("{last} {long}")] {
            let input = format!("::: note\n{line}\n:::\n");
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_eq!(format(&formatted.text).text, formatted.text);
            let doc = Document::new(&formatted.text).unwrap();
            let children: Vec<NodeRef> = doc.arena[doc.root].children(&doc.arena).collect();
            assert_eq!(children.len(), 1, "{formatted:?}");
            assert_eq!(paragraphs(&doc).len(), 1, "{formatted:?}");
            assert_eq!(
                ancestor_kinds(&doc, paragraphs(&doc)[0]),
                ["FencedDiv"],
                "{formatted:?}"
            );
        }
    }

    /// The paragraph content alone, or in a fenced div, is not one paragraph:
    /// a setext underline of a lazy line, task text that starts a block,
    /// and a `:::` line after an indented code block in a fenced div.
    #[test]
    fn reports_container_paragraph_whose_content_alone_is_not_one_paragraph() {
        for (input, line) in [
            ("> alpha\n===\n", 1),
            ("- [ ] > alpha\n", 1),
            ("- [ ] - alpha\n", 1),
            ("::: note\nx\n\n    code\n:::\n", 5),
        ] {
            let formatted = format(input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line,
                    reason: NOT_ONE_PARAGRAPH.to_string(),
                }],
                "{input:?}"
            );
        }
    }

    /// The spaces before a continuation line stop the line from starting a
    /// block or from being a setext underline, so the content check keeps
    /// them.
    #[test]
    fn continuation_indent_is_part_of_the_old_content() {
        let label = "\n\n[label]: https://example.com\n";
        for (input, want) in [
            (
                format!("A [text\n    > b][label] here.{label}"),
                format!("A [text > b][label] here.{label}"),
            ),
            (
                format!("> A [text\n>     > b][label] here.{label}"),
                format!("> A [text > b][label] here.{label}"),
            ),
            (
                "1.  Ordered item\n\n    -------------------\n   Name   Value\n    \
                 -----  -----------\n"
                    .to_string(),
                "1.  Ordered item\n\n    -------------------\n   Name Value ----- \
                 -----------\n"
                    .to_string(),
            ),
            ("- a\n      ===\n".to_string(), "- a ===\n".to_string()),
            (
                "- [ ] a\n      > b\n".to_string(),
                "- [ ] a > b\n".to_string(),
            ),
            (
                "::: note\n> a\n> :::\n> b\n:::\n".to_string(),
                "::: note\n> a ::: b\n:::\n".to_string(),
            ),
            (
                "::: note\n- a\n  :::\n  b\n:::\n".to_string(),
                "::: note\n- a ::: b\n:::\n".to_string(),
            ),
            (
                "::: note\nx\n  :::\ny\n:::\n".to_string(),
                "::: note\nx ::: y\n:::\n".to_string(),
            ),
            (
                "::: note\nx\n    :::\ny\n:::\n".to_string(),
                "::: note\nx ::: y\n:::\n".to_string(),
            ),
        ] {
            assert_formats(&input, &want);
        }
    }

    /// A task box alone on its line gives the paragraph an empty first
    /// segment.
    #[test]
    fn reports_paragraph_with_empty_segment() {
        let words = vec!["word"; 60].join(" ");
        for input in [
            "- [ ]\nhello\nworld here\n".to_string(),
            "- [ ]\nab   cd\n".to_string(),
            format!("- [x]\n{words}\n"),
        ] {
            let formatted = format(&input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line: 2,
                    reason: NO_RANGE.to_string(),
                }],
                "{input:?}"
            );
        }
    }

    /// The last segment of a grid table candidate ends with a line end. The
    /// edit stops before it, so the indent of the next line stays.
    #[test]
    fn edit_stops_before_line_end_of_last_segment() {
        for input in [
            "- +-+\n b\n",
            "> +-+\n    b\n",
            "+-+\n d\n",
            "+-+\n    d\n",
            "- x\n\n  +-+\n    b\n",
        ] {
            assert_formats(input, input);
        }
    }

    /// A `>` without a space after it gets a space in the continuation
    /// prefix. A list on the line of a footnote marker keeps the columns
    /// after `]:`.
    #[test]
    fn continuation_prefix_of_quote_without_space_and_footnote_list() {
        let y = |count: usize| "y".repeat(count);
        for (input, word, continuation) in [
            (format!(">[^1]: > alpha {}\n", y(70)), "alpha", ">     > "),
            (format!(">1)  >{} {}\n", y(59), y(15)), "y", ">     > "),
            (
                format!("[^a]: - >delta {} {}\n", y(38), y(38)),
                "delta",
                "       > ",
            ),
            (format!("[^a]: - > delta {}\n", y(70)), "delta", "       > "),
            (format!("[^a]: 1. > d {}\n", y(70)), "d\n", "        > "),
            (
                format!("- [^1]: - x {}\n", forty_words().join(" ")),
                "x ",
                "         ",
            ),
        ] {
            let formatted = format(&input);
            assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
            assert_eq!(format(&formatted.text).text, formatted.text);
            let doc = Document::new(&formatted.text).unwrap();
            let prefixes = line_prefixes(&doc, paragraph_with(&doc, word));
            assert!(prefixes.len() > 1, "{formatted:?}");
            for prefix in &prefixes[1..] {
                assert_eq!(*prefix, continuation, "{formatted:?}");
            }
        }
        // A `>` before `_` at a line start is the character before `_`.
        assert_formats(
            &format!(">alpha {} _b\\\n_\n", y(70)),
            &format!(">alpha {}\n> _b\\\n> _\n", y(70)),
        );
    }

    /// The parser counts the tab stop after a nested list or definition
    /// marker from the container content.
    #[test]
    fn reports_paragraph_with_tab_after_nested_marker() {
        let y = "y".repeat(70);
        let words = forty_words().join(" ");
        for (input, line) in [
            (format!("- -\t> alpha {y}\n"), 1),
            (format!("> -\t> alpha {y}\n"), 1),
            (format!("- t\n  :\t > longerword {words} Term Figure:\n"), 2),
            (format!(">>\t-    > a {words}\n"), 1),
        ] {
            let formatted = format(&input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line,
                    reason: TAB_PREFIX.to_string(),
                }],
                "{input:?}"
            );
        }
    }

    /// A first line `: b` after a paragraph and an empty line makes that
    /// paragraph a term.
    #[test]
    fn first_line_does_not_make_a_definition() {
        for input in [
            "a\n\n:\nb\n",
            "- 1) a\n\n     :\n]\n",
            "[^l]:- y\n\n      :\nd\n",
            "x\n\n:\n    b\n",
        ] {
            let formatted = format(input);
            assert_eq!(formatted.text, input);
            assert_eq!(
                formatted.not_formatted,
                [NotFormatted {
                    line: 3,
                    reason: NO_LINE_START.to_string(),
                }],
                "{input:?}"
            );
        }
        // `p` and an empty line before the source line also give a
        // definition: the line check does not apply.
        let input = format!(
            "* ***\n\n  a text\n\n  :   format node {}\n",
            forty_words().join(" ")
        );
        let formatted = format(&input);
        assert_ne!(formatted.text, input);
        assert!(formatted.not_formatted.is_empty(), "{formatted:?}");
    }

    /// The document check removes no edit of the reflow rule.
    #[test]
    fn generated_paragraphs_have_no_removed_edit() {
        for seed in 0..case_count() {
            let input = generate(seed);
            let formatted = format_with(&input, &[reflow])
                .unwrap_or_else(|error| panic!("seed {seed}: {input:?}: {error:#}"));
            for report in &formatted.not_formatted {
                assert!(
                    report.reason != CHANGED && report.reason != UNSTABLE,
                    "seed {seed}: {report:?}: {input:?}"
                );
            }
        }
    }
}
