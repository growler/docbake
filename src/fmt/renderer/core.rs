use std::cell::Cell;
use std::collections::HashSet;
use std::ops::Range;

use anyhow::Result;
use rushdown::as_extension_data;
use rushdown::ast::{Arena, KindData, NodeRef};
use rushdown_footnote::FootnoteReference;

use super::footnotes::{collect_footnote_labels, needs_block_form, write_footnote_definition};
use super::source_recovery::find_backtick_closing_run;
use super::{FootnoteLabels, MarkdownFmtRenderer, HARD_BREAK_SPACES_MARKER};
use crate::conditional::RenderProfile;
use crate::graph::PreparedDocument;

#[derive(Clone)]
struct GraphFootnoteEntry {
    label: String,
    doc_id: usize,
    node_ref: NodeRef,
}

impl MarkdownFmtRenderer {
    pub(crate) fn new(paragraph_width: usize, align_tables: bool) -> Self {
        Self {
            paragraph_width,
            available_width: Cell::new(paragraph_width),
            align_tables,
            graph_profile: None,
            suppress_link_reference_definitions: false,
            suppress_footnote_definitions: false,
            suppress_include_fenced_divs: false,
            graph_doc_id: Default::default(),
            graph_footnote_labels: Default::default(),
            graph_used_footnote_labels: Default::default(),
        }
    }

    pub(crate) fn for_graph(&self, profile: RenderProfile) -> Self {
        Self {
            paragraph_width: self.paragraph_width,
            available_width: Cell::new(self.paragraph_width),
            align_tables: self.align_tables,
            graph_profile: Some(profile),
            suppress_link_reference_definitions: true,
            suppress_footnote_definitions: true,
            suppress_include_fenced_divs: true,
            graph_doc_id: Default::default(),
            graph_footnote_labels: Default::default(),
            graph_used_footnote_labels: Default::default(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn render_document(
        &self,
        arena: &Arena,
        doc_ref: NodeRef,
        source: &str,
    ) -> Result<String> {
        let mut out = String::new();
        let footnote_labels = collect_footnote_labels(arena, doc_ref, source)?;
        for child in arena[doc_ref].children(arena) {
            self.render_block(&mut out, arena, child, source, &footnote_labels, 0)?;
        }
        Ok(out)
    }

    pub(crate) fn render_prepared_document(&self, prepared: &PreparedDocument) -> Result<String> {
        let Some(profile) = self.graph_profile.as_ref() else {
            return Ok(String::new());
        };

        let mut out = String::new();
        let footnote_labels: FootnoteLabels = Vec::new();
        self.render_graph_document(
            &mut out,
            prepared,
            prepared.graph().root_id,
            0,
            &footnote_labels,
            profile,
        )?;

        let footnotes = self.collect_graph_footnotes(prepared, profile)?;
        self.render_graph_footnote_definitions(&mut out, prepared, &footnotes, &footnote_labels)?;
        Ok(out)
    }

    fn render_graph_document(
        &self,
        out: &mut String,
        prepared: &PreparedDocument,
        doc_id: usize,
        heading_shift: usize,
        footnote_labels: &FootnoteLabels,
        profile: &RenderProfile,
    ) -> Result<()> {
        let doc = prepared.graph().document(doc_id);
        for child in doc.arena[doc.doc_ref].children(&doc.arena) {
            if !crate::conditional::node_is_visible(&doc.arena, child, &doc.source, profile)? {
                continue;
            }
            if let Some(entries) = prepared.graph().include_entries(doc_id, child) {
                for entry in entries {
                    self.render_graph_document(
                        out,
                        prepared,
                        entry.doc_id,
                        heading_shift + entry.heading_shift,
                        footnote_labels,
                        profile,
                    )?;
                }
                continue;
            }
            self.graph_doc_id.set(Some(doc_id));
            let first_output = out.trim().is_empty();
            let start = out.len();
            self.render_block(
                out,
                &doc.arena,
                child,
                &doc.source,
                footnote_labels,
                heading_shift,
            )?;
            // The parser reads a first line of `---` as the start of front
            // matter, so a thematic break at the start is written as `***`.
            if first_output && matches!(doc.arena[child].kind_data(), KindData::ThematicBreak(_)) {
                out.replace_range(start..start + 3, "***");
            }
        }
        Ok(())
    }

    fn collect_graph_footnotes(
        &self,
        prepared: &PreparedDocument,
        profile: &RenderProfile,
    ) -> Result<Vec<GraphFootnoteEntry>> {
        let mut ordered = Vec::new();
        let mut seen = HashSet::<(usize, String)>::new();
        self.collect_graph_footnotes_in_document(
            prepared,
            prepared.graph().root_id,
            profile,
            &mut seen,
            &mut ordered,
        )?;
        Ok(ordered)
    }

    fn collect_graph_footnotes_in_document(
        &self,
        prepared: &PreparedDocument,
        doc_id: usize,
        profile: &RenderProfile,
        seen: &mut HashSet<(usize, String)>,
        ordered: &mut Vec<GraphFootnoteEntry>,
    ) -> Result<()> {
        let doc = prepared.graph().document(doc_id);
        for child in doc.arena[doc.doc_ref].children(&doc.arena) {
            if !crate::conditional::node_is_visible(&doc.arena, child, &doc.source, profile)? {
                continue;
            }
            if let Some(entries) = prepared.graph().include_entries(doc_id, child) {
                for entry in entries {
                    self.collect_graph_footnotes_in_document(
                        prepared,
                        entry.doc_id,
                        profile,
                        seen,
                        ordered,
                    )?;
                }
                continue;
            }
            self.collect_graph_footnotes_in_node(prepared, doc_id, child, profile, seen, ordered)?;
        }
        Ok(())
    }

    #[allow(clippy::only_used_in_recursion)]
    fn collect_graph_footnotes_in_node(
        &self,
        prepared: &PreparedDocument,
        doc_id: usize,
        node_ref: NodeRef,
        profile: &RenderProfile,
        seen: &mut HashSet<(usize, String)>,
        ordered: &mut Vec<GraphFootnoteEntry>,
    ) -> Result<()> {
        let doc = prepared.graph().document(doc_id);
        if !crate::conditional::node_is_visible(&doc.arena, node_ref, &doc.source, profile)? {
            return Ok(());
        }
        if rushdown::matches_extension_kind!(&doc.arena, node_ref, FootnoteReference) {
            let footnote = as_extension_data!(&doc.arena, node_ref, FootnoteReference);
            let label = footnote.label().str(&doc.source).to_string();
            let key = (doc_id, label.clone());
            if seen.insert(key) {
                if let Some(definition) = doc.footnote_definition(&label) {
                    ordered.push(GraphFootnoteEntry {
                        label,
                        doc_id,
                        node_ref: definition.node_ref,
                    });
                }
            }
        }

        for child in doc.arena[node_ref].children(&doc.arena) {
            self.collect_graph_footnotes_in_node(prepared, doc_id, child, profile, seen, ordered)?;
        }
        Ok(())
    }

    fn render_graph_footnote_definitions(
        &self,
        out: &mut String,
        prepared: &PreparedDocument,
        footnotes: &[GraphFootnoteEntry],
        footnote_labels: &FootnoteLabels,
    ) -> Result<()> {
        if footnotes.is_empty() {
            return Ok(());
        }

        let Some(profile) = self.graph_profile.as_ref() else {
            return Ok(());
        };

        let mut pending = footnotes.to_vec();
        let mut seen: HashSet<(usize, String)> = footnotes
            .iter()
            .map(|entry| (entry.doc_id, entry.label.clone()))
            .collect();

        while !pending.is_empty() {
            let batch = std::mem::take(&mut pending);
            for entry in &batch {
                let doc = prepared.graph().document(entry.doc_id);
                self.graph_doc_id.set(Some(entry.doc_id));
                let label = self.output_footnote_label(&entry.label);
                let mut inline_first_line = true;
                let mut body = String::new();
                for child in doc.arena[entry.node_ref].children(&doc.arena) {
                    // The first child that gives output selects the form.
                    if body.is_empty() {
                        inline_first_line = !needs_block_form(&doc.arena, Some(child));
                    }
                    let prefix_width = if inline_first_line {
                        label.chars().count() + 5
                    } else {
                        4
                    };
                    self.with_prefix(prefix_width, || {
                        self.render_block(
                            &mut body,
                            &doc.arena,
                            child,
                            &doc.source,
                            footnote_labels,
                            0,
                        )
                    })?;
                }

                write_footnote_definition(
                    out,
                    &label,
                    body.trim_end_matches('\n'),
                    inline_first_line,
                )?;
                out.push('\n');

                for child in doc.arena[entry.node_ref].children(&doc.arena) {
                    self.collect_graph_footnotes_in_node(
                        prepared,
                        entry.doc_id,
                        child,
                        profile,
                        &mut seen,
                        &mut pending,
                    )?;
                }
            }
        }

        Ok(())
    }

    /// Runs `f` with the available width made smaller by `prefix_width`,
    /// then restores the width.
    pub(super) fn with_prefix<T>(&self, prefix_width: usize, f: impl FnOnce() -> T) -> T {
        let width = self.available_width.get();
        self.available_width.set(width.saturating_sub(prefix_width));
        let result = f();
        self.available_width.set(width);
        result
    }

    pub(super) fn wrap_paragraph(&self, paragraph: &str) -> String {
        let text = paragraph.trim_matches(WRAP_SPACE);
        if text.is_empty() {
            return String::new();
        }
        // A line break in the title of an inline link or image, in a quoted
        // attribute value, or in raw HTML stays at its place. Any other line
        // break (for example a hard line break) keeps the paragraph as it is.
        let protected = inline_ranges(text).protected();
        if text
            .match_indices('\n')
            .any(|(i, _)| !in_ranges(&protected, i, i + 1))
        {
            return text.to_string();
        }

        let mut out = Vec::new();
        let mut current = String::new();

        for unit in wrap_units(text) {
            let mut pieces = unit.split('\n').peekable();
            let word = pieces.next().unwrap_or_default();
            // The output loses the spaces, tabs, and CR at the end of a line,
            // so they do not count for the width.
            let word_width = match pieces.peek() {
                Some(_) => word.trim_end_matches([' ', '\t', '\r']),
                None => word,
            }
            .chars()
            .count();
            if current.is_empty() {
                current.push_str(word);
            } else {
                let next_len = current.chars().count() + 1 + word_width;
                if next_len <= self.available_width.get() {
                    current.push(' ');
                    current.push_str(word);
                } else {
                    out.push(current);
                    current = word.to_string();
                }
            }
            for piece in pieces {
                out.push(std::mem::take(&mut current));
                current.push_str(piece);
            }
        }

        if !current.is_empty() {
            out.push(current);
        }

        out.join("\n")
    }
}

/// Splits paragraph text into the units that the wrapper puts on lines. A word
/// that can start a block at the start of a line is joined to the word before
/// it, so the wrapper never puts it at the start of a line. A word that ends
/// with an odd run of backslashes is joined to the word after it, so the
/// wrapper never puts it at the end of a line. Only the first line of a word
/// with line breaks can move to the start of a line.
fn wrap_units(text: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    for word in paragraph_words(text) {
        let first_line = word.split('\n').next().unwrap_or_default();
        match units.last_mut() {
            Some(last) if starts_block(first_line) || ends_with_hard_break_backslash(last) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => units.push(word.to_string()),
        }
    }
    units
}

/// Returns true when `word` ends with an odd run of backslashes. At the end of
/// a line, the last backslash of the run can make a hard line break.
fn ends_with_hard_break_backslash(word: &str) -> bool {
    word.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
}

/// Returns true when a line that starts with `word` can start a block (list
/// item, heading, setext underline, thematic break, block quote, fenced code,
/// fenced div fence, HTML block, definition, footnote definition, or table
/// delimiter row) and end the paragraph.
pub(super) fn starts_block(word: &str) -> bool {
    let ordered_marker = word
        .strip_suffix(['.', ')'])
        .is_some_and(|n| (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()));
    matches!(word, "+" | ":")
        || ['-', '=', '*', '_']
            .iter()
            .any(|&c| word.chars().all(|d| d == c))
        || (word.len() <= 6 && word.chars().all(|c| c == '#'))
        || word.starts_with('>')
        || starts_html_block(word)
        || word.starts_with("```")
        || word.starts_with("~~~")
        || word.starts_with(":::")
        || (word.starts_with("[^") && word.contains("]:"))
        || ordered_marker
        || (word.contains('-') && word.chars().all(|c| matches!(c, '|' | ':' | '-')))
}

/// The tag names of the HTML blocks that can end a paragraph (CommonMark HTML
/// block types 1 and 6, with the list of the rushdown parser).
const HTML_BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "meta",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "pre",
    "script",
    "search",
    "section",
    "style",
    "summary",
    "table",
    "tbody",
    "td",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// Returns true when a line that starts with `word` can start an HTML block
/// that ends a paragraph (CommonMark HTML block types 1 to 6). Other HTML
/// tags, placeholders such as `<path>`, and autolinks cannot end a paragraph.
fn starts_html_block(word: &str) -> bool {
    let Some(rest) = word.strip_prefix('<') else {
        return false;
    };
    if rest.starts_with(['!', '?']) {
        return true;
    }
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let name_len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let (name, after) = rest.split_at(name_len);
    (after.is_empty() || after.starts_with(['>', ' ', '\t', '\r']) || after.starts_with("/>"))
        && HTML_BLOCK_TAGS.contains(&name.to_ascii_lowercase().as_str())
}

/// The characters at which the wrapper splits and trims paragraph text.
/// Each other whitespace character, for example a no-break space, is a word
/// character, because a space or a line break in its place changes the text.
pub(super) const WRAP_SPACE: [char; 3] = [' ', '\t', '\n'];

/// Splits paragraph text into words at spaces, tabs, and line breaks. Inside
/// a code span, a run of two or more of these characters stays in the word,
/// because CommonMark keeps it in the code span content. Inside the
/// destination and title of an inline link or image, inside the attribute
/// block of a span, link, or image, and inside raw HTML, all of these
/// characters stay in the word, because a line break there changes or breaks
/// the link, the attributes, or the raw HTML value.
fn paragraph_words(text: &str) -> Vec<&str> {
    let ranges = inline_ranges(text);
    let protected = ranges.protected();

    let mut words = Vec::new();
    let mut word_start = None;
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !WRAP_SPACE.contains(&c) {
            word_start.get_or_insert(start);
            continue;
        }
        let mut end = start + c.len_utf8();
        let mut run_len = 1;
        while let Some(&(next, d)) = chars.peek() {
            if !WRAP_SPACE.contains(&d) {
                break;
            }
            end = next + d.len_utf8();
            run_len += 1;
            chars.next();
        }
        if (run_len >= 2 && in_ranges(&ranges.code_spans, start, end))
            || in_ranges(&protected, start, end)
        {
            word_start.get_or_insert(start);
            continue;
        }
        if let Some(word_start) = word_start.take() {
            words.push(&text[word_start..start]);
        }
    }
    if let Some(word_start) = word_start {
        words.push(&text[word_start..]);
    }
    words
}

/// The byte ranges of the inline constructs in paragraph text, each list in
/// text order.
#[derive(Default)]
struct InlineRanges {
    /// The code span contents.
    code_spans: Vec<Range<usize>>,
    /// The inline link and image tails, from `](` to the closing `)`.
    link_tails: Vec<Range<usize>>,
    /// The attribute blocks `{...}` directly after the `]` of a span or a
    /// reference link, the `)` of an inline link or image, or the `>` of an
    /// autolink.
    attribute_blocks: Vec<Range<usize>>,
    /// The raw HTML tags, comments, processing instructions, declarations,
    /// and CDATA sections.
    raw_html: Vec<Range<usize>>,
}

impl InlineRanges {
    /// Returns the ranges in which the wrapper does not split words: the link
    /// tails, the attribute blocks, and the raw HTML, in text order.
    fn protected(&self) -> Vec<Range<usize>> {
        let mut ranges: Vec<_> = [&self.link_tails, &self.attribute_blocks, &self.raw_html]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        ranges.sort_by_key(|range| range.start);
        ranges
    }
}

/// Returns true when one of `ranges` holds `start..end`. The ranges are in
/// text order and do not overlap.
fn in_ranges(ranges: &[Range<usize>], start: usize, end: usize) -> bool {
    let index = ranges.partition_point(|range| range.end < end);
    ranges.get(index).is_some_and(|range| range.start <= start)
}

/// Returns the code spans, the inline link and image tails, the attribute
/// blocks, and the raw HTML in `text`, as the renderer writes them. One scan
/// goes from left to right: as in the parser, the construct that starts first
/// wins, and a backslash escape starts none. Text that does not match gives no
/// range.
fn inline_ranges(text: &str) -> InlineRanges {
    let bytes = text.as_bytes();
    let attribute_ends = attribute_block_ends(bytes);
    let mut unclosed = Vec::new();
    let mut ranges = InlineRanges::default();
    // A link tail or an attribute block after `]` needs a `[` that no other
    // `]` closed. A `]` in an autolink closes no `[`. An attribute block
    // after `>` needs the `<` of an autolink.
    let mut openers = 0;
    let mut autolink_end = None;
    let mut i = 0;
    while i < bytes.len() {
        let closes = bytes[i] == b']' && openers > 0 && autolink_end.is_none_or(|end| end < i);
        if closes {
            openers -= 1;
        }
        match bytes[i] {
            b'\\' => i += 2,
            b'[' => {
                openers += 1;
                i += 1;
            }
            b'`' => {
                let mut open_end = i;
                while open_end < bytes.len() && bytes[open_end] == b'`' {
                    open_end += 1;
                }
                match find_backtick_closing_run(bytes, open_end, open_end - i) {
                    Some(close_start) => {
                        ranges.code_spans.push(open_end..close_start);
                        i = close_start + (open_end - i);
                    }
                    None => i = open_end,
                }
            }
            b'<' => match raw_html_end(bytes, i, &mut unclosed) {
                Some(end) => {
                    ranges.raw_html.push(i..end);
                    i = end;
                }
                None => {
                    autolink_end = autolink_close(bytes, i);
                    i += 1;
                }
            },
            b']' if closes && bytes.get(i + 1) == Some(&b'(') => {
                match link_tail_end(bytes, i + 2) {
                    Some(end) => {
                        ranges.link_tails.push(i..end);
                        i = end;
                        if bytes.get(end) == Some(&b'{') {
                            if let Some(block_end) = attribute_ends[end + 1] {
                                ranges.attribute_blocks.push(end..block_end);
                                i = block_end;
                            }
                        }
                    }
                    None => i += 1,
                }
            }
            b']' | b'>'
                if (closes || autolink_end == Some(i)) && bytes.get(i + 1) == Some(&b'{') =>
            {
                match attribute_ends[i + 2] {
                    Some(end) => {
                        ranges.attribute_blocks.push(i + 1..end);
                        i = end;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    ranges
}

/// Returns the byte index of the `>` that closes the autolink that starts
/// with the `<` at `i` (rushdown `scan_url` and `scan_email`). The text
/// between has no space, control character, `<`, or `>`. It is a URI with a
/// scheme of 2 to 32 characters, or an email address.
fn autolink_close(bytes: &[u8], i: usize) -> Option<usize> {
    let len = bytes[i + 1..]
        .iter()
        .position(|&b| b <= b' ' || b == b'<' || b == b'>')?;
    let end = i + 1 + len;
    let inner = &bytes[i + 1..end];
    (bytes[end] == b'>' && (is_uri(inner) || is_email(inner))).then_some(end)
}

/// Returns true when `text` starts with a URI scheme and `:`.
fn is_uri(text: &[u8]) -> bool {
    let scheme_len = text
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
        .count();
    text.first().is_some_and(u8::is_ascii_alphabetic)
        && (2..=32).contains(&scheme_len)
        && text.get(scheme_len) == Some(&b':')
}

/// Returns true when `text` is an email address: local part bytes, `@`, and
/// domain labels. The first byte can be any byte when a local part byte
/// follows it.
fn is_email(text: &[u8]) -> bool {
    let is_local = |b: &u8| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(b);
    let is_label = |label: &[u8]| {
        (1..=63).contains(&label.len())
            && label
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
            && label.first() != Some(&b'-')
            && label.last() != Some(&b'-')
    };
    let Some(at) = text.iter().skip(1).position(|&b| b == b'@').map(|p| p + 1) else {
        return false;
    };
    text.len() <= 320
        && (at > 1 || is_local(&text[0]))
        && text[1..at].iter().all(is_local)
        && text[at + 1..].split(|&b| b == b'.').all(is_label)
}

/// Returns the byte index after the raw HTML that starts with the `<` at `i`,
/// as the rushdown parser finds it: an open or closing tag, else a comment, a
/// processing instruction, a declaration, or a CDATA section. Raw HTML can
/// have line breaks.
fn raw_html_end(bytes: &[u8], i: usize, unclosed: &mut Unclosed) -> Option<usize> {
    if let Some(end) = html_tag_end(bytes, i, unclosed) {
        return Some(end);
    }
    let rest = &bytes[i..];
    let (closer, from): (&'static [u8], usize) = if rest.starts_with(b"<!-->") {
        return Some(i + 5);
    } else if rest.starts_with(b"<!--->") {
        return Some(i + 6);
    } else if rest.starts_with(b"<!--") {
        (b"-->", 4)
    } else if rest.starts_with(b"<?") {
        (b"?>", 0)
    } else if rest.get(1) == Some(&b'!') && rest.get(2).is_some_and(u8::is_ascii_alphabetic) {
        (b">", 0)
    } else if rest.starts_with(b"<![CDATA[") {
        (b"]]>", 0)
    } else {
        return None;
    };
    find_closer(bytes, i + from, closer, unclosed).map(|start| start + closer.len())
}

/// Returns the byte index after the open or closing HTML tag that starts with
/// the `<` at `i` (rushdown `scan_html_tag_reader`). A space is a space, tab,
/// CR, or LF.
fn html_tag_end(bytes: &[u8], mut i: usize, unclosed: &mut Unclosed) -> Option<usize> {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\r' | b'\n');
    let skip =
        |i: usize, f: &dyn Fn(u8) -> bool| i + bytes[i..].iter().take_while(|&&b| f(b)).count();
    i += 1;
    let closing = bytes.get(i) == Some(&b'/');
    if closing {
        i += 1;
    }
    if !bytes.get(i)?.is_ascii_alphabetic() {
        return None;
    }
    i = skip(i + 1, &|b| b.is_ascii_alphanumeric() || b == b'-');
    // The attributes. After a value, `has_space` keeps its value from before
    // the `=`, as in the parser.
    let mut has_space = false;
    while !closing && (has_space || bytes.get(i).is_some_and(is_space)) {
        i = skip(i, &|b| is_space(&b));
        if !bytes
            .get(i)
            .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_' || b == b':')
        {
            break;
        }
        let name_end = skip(i + 1, &|b| {
            b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'_' | b'-')
        });
        i = skip(name_end, &|b| is_space(&b));
        has_space = i > name_end;
        if bytes.get(i) == Some(&b'=') {
            i = skip(i + 1, &|b| is_space(&b));
            i = match *bytes.get(i)? {
                b'"' => find_closer(bytes, i + 1, b"\"", unclosed)? + 1,
                b'\'' => find_closer(bytes, i + 1, b"'", unclosed)? + 1,
                b if unquoted_attribute_byte(b) => skip(i, &unquoted_attribute_byte),
                _ => return None,
            };
        }
    }
    i = skip(i, &|b| is_space(&b));
    if !closing && bytes.get(i) == Some(&b'/') {
        i += 1;
    }
    (bytes.get(i) == Some(&b'>')).then_some(i + 1)
}

/// Returns true when `b` can be in an unquoted HTML attribute value.
fn unquoted_attribute_byte(b: u8) -> bool {
    !(b <= b' ' || matches!(b, b'"' | b'\'' | b'=' | b'<' | b'>' | b'`'))
}

/// For each closer of raw HTML that a search did not find, the start of that
/// search.
type Unclosed = Vec<(&'static [u8], usize)>;

/// Returns the byte index of the first `closer` in `bytes` at `from` or after.
/// A search from the start of a search that found no `closer`, or from a later
/// index, cannot find one, so it is skipped. This keeps the scan linear when
/// the text has many raw HTML starts without an end.
fn find_closer(
    bytes: &[u8],
    from: usize,
    closer: &'static [u8],
    unclosed: &mut Unclosed,
) -> Option<usize> {
    if unclosed
        .iter()
        .any(|&(other, start)| other == closer && start <= from)
    {
        return None;
    }
    match memchr::memmem::find(&bytes[from..], closer) {
        Some(pos) => Some(from + pos),
        None => {
            unclosed.push((closer, from));
            None
        }
    }
}

/// Returns the byte index after the `)` that closes a link tail whose
/// destination starts at `i`. The destination is `<...>` without a line
/// break, or a run without whitespace with balanced parentheses. The optional
/// title is `"..."` after one or more spaces or tabs, and `)` follows it
/// directly. The title can have line breaks, but not after a `\` escape or a
/// hard line break marker.
fn link_tail_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    if bytes.get(i) == Some(&b'<') {
        i += 1;
        loop {
            match *bytes.get(i)? {
                b'>' => break,
                b'\n' => return None,
                b'\\' if bytes.get(i + 1) != Some(&b'\n') => i += 2,
                _ => i += 1,
            }
        }
        i += 1;
    } else {
        let mut depth = 0usize;
        loop {
            match *bytes.get(i)? {
                b'\\' if bytes.get(i + 1).is_some_and(|b| !b.is_ascii_whitespace()) => i += 2,
                b'(' => {
                    depth += 1;
                    i += 1;
                }
                b')' if depth == 0 => break,
                b')' => {
                    depth -= 1;
                    i += 1;
                }
                b if b.is_ascii_whitespace() => break,
                _ => i += 1,
            }
        }
    }
    let title_start = i + bytes[i..]
        .iter()
        .take_while(|&&b| b == b' ' || b == b'\t')
        .count();
    if title_start > i && bytes.get(title_start) == Some(&b'"') {
        i = title_start + 1;
        loop {
            match *bytes.get(i)? {
                b'"' => break,
                b'\\' if bytes.get(i + 1) == Some(&b'\n') => return None,
                b'\\' => i += 2,
                b'\n' if bytes[..i].ends_with(HARD_BREAK_SPACES_MARKER.as_bytes()) => return None,
                _ => i += 1,
            }
        }
        i += 1;
    }
    (bytes.get(i) == Some(&b')')).then_some(i + 1)
}

/// Returns, for each byte index `i` in `bytes` and the end of `bytes`, the
/// byte index after the `}` that closes an attribute block whose content
/// starts at `i`. A value after `=` and optional spaces or tabs is `"..."` or
/// `'...'`, which ends at the next same quote and can hold `}`, or a run that
/// ends at whitespace or `}`. A quoted value can have line breaks, but not
/// after a hard line break marker. A line break, a quote, `<`, `>`, or `/`
/// outside a value gives no end, as in the parser. The scan goes from the end
/// to the start and keeps the result for each state at each index, so it is
/// linear in the length of `bytes`.
fn attribute_block_ends(bytes: &[u8]) -> Vec<Option<usize>> {
    let len = bytes.len();
    // The result of a scan at each index: between values, in an unquoted
    // value, and in a value in double or single quotes.
    let mut between = vec![None; len + 1];
    let mut unquoted = vec![None; len + 1];
    let mut double = vec![None; len + 1];
    let mut single = vec![None; len + 1];
    for i in (0..len).rev() {
        between[i] = match bytes[i] {
            b'}' => Some(i + 1),
            b'\n' | b'"' | b'\'' | b'<' | b'>' | b'/' => None,
            b'=' => {
                let blanks = bytes[i + 1..]
                    .iter()
                    .take_while(|&&b| b == b' ' || b == b'\t');
                let value = i + 1 + blanks.count();
                match bytes.get(value) {
                    Some(b'"') => double[value + 1],
                    Some(b'\'') => single[value + 1],
                    _ => unquoted[value],
                }
            }
            _ => between[i + 1],
        };
        unquoted[i] = if bytes[i].is_ascii_whitespace() || bytes[i] == b'}' {
            between[i]
        } else {
            unquoted[i + 1]
        };
        let hard_break =
            bytes[i] == b'\n' && bytes[..i].ends_with(HARD_BREAK_SPACES_MARKER.as_bytes());
        for (quote, table) in [(b'"', &mut double), (b'\'', &mut single)] {
            table[i] = match bytes[i] {
                b if b == quote => between[i + 1],
                _ if hard_break => None,
                _ => table[i + 1],
            };
        }
    }
    between
}

#[cfg(test)]
mod tests {
    use super::{find_closer, inline_ranges, paragraph_words, MarkdownFmtRenderer};

    #[test]
    fn finds_link_tail_ranges() {
        let cases: &[(&str, &[(usize, usize)])] = &[
            (r#"[l](http://x "a \"b\" c") end"#, &[(2, 25)]),
            (r#"[l](http://x "a b \\") end"#, &[(2, 22)]),
            (r#"[l](<a\>b c> "t") end"#, &[(2, 17)]),
            (r#"[l](http://x/a(b)c "t t") end"#, &[(2, 25)]),
            (r#"[a](x) and ![b](y "c d")."#, &[(2, 6), (14, 24)]),
            (r#"`[l](x "a b")` end"#, &[]),
            (r#"[l](http://x "a b"#, &[]),
            ("[l](http://x \"a\nb\") end", &[(2, 19)]),
            (r#"[a\]b](x "t t") end"#, &[(5, 15)]),
            (r#"\](x "a b") end"#, &[]),
            ("[l](<a\nb>) x", &[]),
            (r#"[l](<x>"a b") end"#, &[]),
            (r#"[l](a\)b "t t") end"#, &[(2, 15)]),
            (r#"[l](a\)) end"#, &[(2, 8)]),
            (r#"[l](a\) end"#, &[]),
            (r#"[l](x  "a b") end"#, &[(2, 13)]),
            ("[l](x\t\"a b\") end", &[(2, 12)]),
            ("[l](x\n\"a b\") end", &[]),
            (r#"[l](x "a b" ) end"#, &[]),
            ("[l](x \"a b\"\n) end", &[]),
            ("[l](x \"a\\\nb\") end", &[]),
            ("[l](x \"a\\\\\nb\") end", &[(2, 14)]),
            ("[l](x \"a@@FMT_HARD_BREAK_SPACE@@\nb\") end", &[]),
            (r#"a](x "t t") end"#, &[]),
            (r#"[l] a](x "t t") end"#, &[]),
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges: Vec<_> = inline_ranges(text)
                .link_tails
                .iter()
                .map(|range| (range.start, range.end))
                .collect();
            if ranges != *expected {
                problems.push(format!("{text}: {ranges:?}, expected {expected:?}"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn finds_attribute_block_ranges() {
        let cases: &[(&str, &[(usize, usize)])] = &[
            (r#"[s]{.k title="a b"} x"#, &[(3, 19)]),
            (r#"![i](x.png){title="a b"} x"#, &[(11, 24)]),
            (r#"<http://x>{.c t="a b"} x"#, &[(10, 22)]),
            (r#"[s]{t="a } b"} x"#, &[(3, 14)]),
            (r#"[s]{t='a "b" c'} x"#, &[(3, 16)]),
            (r#"[s]{d=a"b'c t="x y"} z"#, &[(3, 20)]),
            (r#"[s]{k=a="b'} x "y z} w"#, &[(3, 12)]),
            (r#"[s]{k=a="b'} x"#, &[(3, 12)]),
            (r#"`[s]{t="a b"}` x"#, &[]),
            (r#"\]{t="a b"} x"#, &[]),
            (r#"[s] {t="a b"} x"#, &[]),
            (r#"[s]{t="a b" x"#, &[]),
            ("[s]{t=\"a\nb\"} x", &[(3, 12)]),
            ("[s]{.a\n.b} x", &[]),
            ("[s]{t=\"a@@FMT_HARD_BREAK_SPACE@@\nb\"} x", &[]),
            (r#"[s]{t="a\" .k} x"#, &[(3, 14)]),
            (r#"[a](x){t="p q"} and [b]{u="r s"}"#, &[(6, 15), (23, 32)]),
            ("[s]{t=\"a\tb\"} x", &[(3, 12)]),
            (r#"[s]{t='a } "b c"'} x"#, &[(3, 18)]),
            (r#"<b x="]{k='p q'}">t"#, &[]),
            (r#"<!-- ]{k="p q"} -->"#, &[]),
            ("<b>{.a b=c}", &[]),
            ("[s]{t=\"`\"} `x  y`", &[(3, 10)]),
            (r#"a]{t="x y"} b){t="x y"} c >{t="x y"}"#, &[]),
            (r#"[s] a]{t="x y"}"#, &[]),
            (r#"<?a>{t="x y"} <b>>{t="x y"}"#, &[]),
            (r#"<a@b.c>{t="x y"}"#, &[(7, 16)]),
            (r#"<ab:c>{t="x y"} <@a@b>{t="x y"}"#, &[(6, 15), (22, 31)]),
            (
                r#"<a:b>{t="x y"} <a\@>{t="x y"} <(@b>{t="x y"} <((a@b>{t="x y"}"#,
                &[],
            ),
            (r#"<a@-b>{t="x y"} <a@b->{t="x y"} <a@b..c>{t="x y"}"#, &[]),
            (r#"<1a:b>{t="x y"} <@b>{t="x y"}"#, &[]),
            (r#"[s]{a= "x y"} z"#, &[(3, 13)]),
            (
                r#"[s]{a "b"} [t]{a/b} [u]{t="x"<y} [v]{a'b} [w]{a>b} z"#,
                &[],
            ),
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges: Vec<_> = inline_ranges(text)
                .attribute_blocks
                .iter()
                .map(|range| (range.start, range.end))
                .collect();
            if ranges != *expected {
                problems.push(format!("{text:?}: {ranges:?}, expected {expected:?}"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn finds_no_attribute_block_in_long_text_with_many_starts_and_no_end() {
        for start in ["]{a ", "){t=\"a b\" ", ">{a ", "]{t='a ", "]{a="] {
            let text = format!("x{}", start.repeat(20_000));
            assert!(
                inline_ranges(&text).attribute_blocks.is_empty(),
                "{start:?}"
            );
        }
    }

    /// Returns the text of each range of `select(inline_ranges(text))`.
    fn range_texts(
        text: &str,
        select: fn(super::InlineRanges) -> Vec<std::ops::Range<usize>>,
    ) -> Vec<&str> {
        select(inline_ranges(text))
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn finds_raw_html_ranges() {
        let cases: &[(&str, &[&str])] = &[
            (r#"x <span title="a b">y"#, &[r#"<span title="a b">"#]),
            ("<span\nclass=\"x\">", &["<span\nclass=\"x\">"]),
            ("<a b='c d'>", &["<a b='c d'>"]),
            ("<a b=c d>", &["<a b=c d>"]),
            ("<a b=c`d>", &[]),
            ("<a\r\nb>", &["<a\r\nb>"]),
            ("<a _b :c>", &["<a _b :c>"]),
            ("<a x:y.z_w>", &["<a x:y.z_w>"]),
            ("<a b= \"c\" d e>", &["<a b= \"c\" d e>"]),
            (r#"<a b="c>"#, &[]),
            ("<a b=>", &[]),
            (r#"<a b="c"d="e">"#, &[]),
            (r#"<a b = "c"d="e">"#, &[r#"<a b = "c"d="e">"#]),
            ("<a />", &["<a />"]),
            ("<a\n/>", &["<a\n/>"]),
            ("<a/ >", &[]),
            ("<a-1>", &["<a-1>"]),
            ("<1a>", &[]),
            ("</span >", &["</span >"]),
            ("</span x>", &[]),
            ("</a/>", &[]),
            ("<!--> a -->", &["<!-->"]),
            ("<!---> a -->", &["<!--->"]),
            ("<!-- c\nd -->", &["<!-- c\nd -->"]),
            ("<!---- f", &[]),
            ("<?> a ?>", &["<?>"]),
            ("<? a ?>", &["<? a ?>"]),
            ("<!DOCTYPE html>", &["<!DOCTYPE html>"]),
            ("<![CDATA[ a ]]>", &["<![CDATA[ a ]]>"]),
            ("<!1 a>", &[]),
            ("<http://x.y> <a@b.c>", &[]),
            (r#"`<a b="c">`"#, &[]),
            (r#"\<a b="c">"#, &[]),
            (
                "<span title='](x \"a\nb\")'>t",
                &["<span title='](x \"a\nb\")'>"],
            ),
            (r#"[<b c="](x)">](y)"#, &[r#"<b c="](x)">"#]),
            (r#"[l](x "a <b c>")"#, &[]),
            ("<a title=\"`\">t</a> `y  z`", &["<a title=\"`\">", "</a>"]),
            ("<!-- a --> <!-- b <? c ?>", &["<!-- a -->", "<? c ?>"]),
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges = range_texts(text, |ranges| ranges.raw_html);
            if ranges != *expected {
                problems.push(format!("{text:?}: {ranges:?}, expected {expected:?}"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn finds_code_spans_after_backtick_in_other_constructs() {
        let cases: &[(&str, &[&str])] = &[
            ("`a  b` c", &["a  b"]),
            ("x <a title=\"`\">t</a> and `x  y` end", &["x  y"]),
            ("x [s]{title=\"`\"} and `x  y` end", &["x  y"]),
            ("x [l](http://x \"a`b\") and `d  e` end", &["d  e"]),
            ("x <!-- ` --> and `d  e` end", &["d  e"]),
            ("`<a b=\"`\">`", &["<a b=\""]),
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges = range_texts(text, |ranges| ranges.code_spans);
            if ranges != *expected {
                problems.push(format!("{text:?}: {ranges:?}, expected {expected:?}"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
        assert_eq!(
            range_texts("[<b c=\"](x)\">](y)", |ranges| ranges.link_tails),
            ["](y)"]
        );
    }

    #[test]
    fn finds_no_raw_html_in_long_text_with_many_starts_and_no_end() {
        for start in [
            "<!-- ",
            "<? ",
            "<!a ",
            "<![CDATA[ ",
            "<a b=\"x ",
            "<a b='x ",
        ] {
            let text = format!("x{}", start.repeat(20_000));
            assert!(inline_ranges(&text).raw_html.is_empty(), "{start:?}");
        }
    }

    #[test]
    fn skips_closer_search_from_start_of_failed_search_or_later() {
        let mut unclosed = Vec::new();
        assert_eq!(find_closer(b"a?>", 0, b"?>", &mut unclosed), Some(1));
        assert_eq!(find_closer(b"ab -->", 1, b"?>", &mut unclosed), None);
        assert_eq!(find_closer(b"a?>", 1, b"?>", &mut unclosed), None);
        assert_eq!(find_closer(b"a?>", 0, b"?>", &mut unclosed), Some(1));
        assert_eq!(find_closer(b"a-->", 1, b"-->", &mut unclosed), Some(1));
    }

    #[test]
    fn splits_paragraph_words_only_at_space_tab_and_line_break() {
        let cases: &[(&str, &[&str])] = &[
            ("x\u{a0}y", &["x\u{a0}y"]),
            ("x\u{202f}y x\u{2009}y", &["x\u{202f}y", "x\u{2009}y"]),
            ("a \u{a0} b", &["a", "\u{a0}", "b"]),
            ("a \u{a0}b", &["a", "\u{a0}b"]),
            ("a\tb\nc", &["a", "b", "c"]),
            ("`a\u{a0} b` c", &["`a\u{a0}", "b`", "c"]),
            ("`a  b` c", &["`a  b`", "c"]),
            ("a](x\u{a0}\"b c\") end", &["a](x\u{a0}\"b", "c\")", "end"]),
            ("a [s]{t=\"b\tc d\"} e", &["a", "[s]{t=\"b\tc d\"}", "e"]),
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let words = paragraph_words(text);
            if words != *expected {
                problems.push(format!("{text:?}: {words:?}, expected {expected:?}"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn wrap_keeps_odd_backslash_run_off_line_end() {
        let renderer = MarkdownFmtRenderer::new(80, true);
        let a76 = "a".repeat(76);
        let a74 = "a".repeat(74);
        assert_eq!(
            renderer.wrap_paragraph(&format!("{a76} a\\ b c")),
            format!("{a76}\na\\ b c")
        );
        assert_eq!(
            renderer.wrap_paragraph(&format!("{a76} a\\\\ b c")),
            format!("{a76} a\\\\\nb c")
        );
        assert_eq!(
            renderer.wrap_paragraph(&format!("{a74} a\\\\\\ b c")),
            format!("{a74}\na\\\\\\ b c")
        );
        assert_eq!(
            renderer.wrap_paragraph(&format!("{a76} \\ \\ b c")),
            format!("{a76}\n\\ \\ b c")
        );
        assert_eq!(
            renderer.wrap_paragraph(&format!("<span title=\"`\">x</span> {a76} a\\ b c `")),
            format!("<span title=\"`\">x</span>\n{a76}\na\\ b c `")
        );
    }

    #[test]
    fn wrap_keeps_unicode_space_at_paragraph_ends() {
        let renderer = MarkdownFmtRenderer::new(80, true);
        assert_eq!(
            renderer.wrap_paragraph(" \u{a0}x\u{2009}\t\n"),
            "\u{a0}x\u{2009}"
        );
        assert_eq!(renderer.wrap_paragraph("\u{202f}"), "\u{202f}");
    }
}
