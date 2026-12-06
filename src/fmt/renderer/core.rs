use std::cell::Cell;
use std::collections::HashSet;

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
        // A line break in the title of an inline link or image stays at its
        // place. Any other line break (a hard line break, or a line break in
        // raw HTML) keeps the paragraph as it is.
        let link_tails = link_tail_ranges(text);
        if text
            .match_indices('\n')
            .any(|(i, _)| !link_tails.iter().any(|range| range.contains(&i)))
        {
            return text.to_string();
        }

        let mut out = Vec::new();
        let mut current = String::new();

        for unit in wrap_units(text) {
            let mut pieces = unit.split('\n');
            let word = pieces.next().unwrap_or_default();
            if current.is_empty() {
                current.push_str(word);
            } else {
                let next_len = current.chars().count() + 1 + word.chars().count();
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
/// wrapper never puts it at the end of a line.
fn wrap_units(text: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    for word in paragraph_words(text) {
        match units.last_mut() {
            Some(last) if starts_block(word) || ends_with_hard_break_backslash(last) => {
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
    (after.is_empty() || after.starts_with('>') || after.starts_with("/>"))
        && HTML_BLOCK_TAGS.contains(&name.to_ascii_lowercase().as_str())
}

/// The characters at which the wrapper splits and trims paragraph text.
/// Each other whitespace character, for example a no-break space, is a word
/// character, because a space or a line break in its place changes the text.
pub(super) const WRAP_SPACE: [char; 3] = [' ', '\t', '\n'];

/// Splits paragraph text into words at spaces, tabs, and line breaks. Inside
/// a code span, a run of two or more of these characters stays in the word,
/// because CommonMark keeps it in the code span content. Inside the
/// destination and title of an inline link or image, and inside the attribute
/// block of a span, link, or image, all of these characters stay in the word,
/// because a line break there changes or breaks the link or the attributes.
fn paragraph_words(text: &str) -> Vec<&str> {
    let code_spans = code_span_ranges(text);
    let in_code_span = |start: usize, end: usize| {
        code_spans
            .iter()
            .any(|range| range.start <= start && end <= range.end)
    };
    let protected = protected_ranges(text);
    let in_protected = |start: usize, end: usize| {
        protected
            .iter()
            .any(|range| range.start <= start && end <= range.end)
    };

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
        if (run_len >= 2 && in_code_span(start, end)) || in_protected(start, end) {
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

/// Returns the byte ranges of the code span contents in `text`.
fn code_span_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => {
                let mut open_end = i;
                while open_end < bytes.len() && bytes[open_end] == b'`' {
                    open_end += 1;
                }
                match find_backtick_closing_run(bytes, open_end, open_end - i) {
                    Some(close_start) => {
                        ranges.push(open_end..close_start);
                        i = close_start + (open_end - i);
                    }
                    None => i = open_end,
                }
            }
            _ => i += 1,
        }
    }
    ranges
}

/// Returns the byte ranges in `text` in which the wrapper does not split
/// words: the inline link and image tails and the attribute blocks.
fn protected_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges = link_tail_ranges(text);
    ranges.extend(attribute_block_ranges(text));
    ranges
}

/// Returns the byte ranges of the inline link and image tails in `text`. A
/// tail goes from `](` to the closing `)` and holds the destination and the
/// optional title, as the renderer writes them. A tail does not start in a
/// code span. Text that does not match gives no range.
fn link_tail_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let code_spans = code_span_ranges(text);
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(span) = code_spans.iter().find(|range| range.contains(&i)) {
            i = span.end;
            continue;
        }
        match bytes[i] {
            b'\\' => i += 2,
            b']' if bytes.get(i + 1) == Some(&b'(') => match link_tail_end(bytes, i + 2) {
                Some(end) => {
                    ranges.push(i..end);
                    i = end;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    ranges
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

/// Returns the byte ranges of the attribute blocks in `text`. A block is
/// `{...}` directly after the `]` of a span or a reference link, the `)` of an
/// inline link or image, or the `>` of an autolink, as the renderer writes it.
/// A block does not start in a code span. Text that does not match gives no
/// range.
fn attribute_block_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let ends = attribute_block_ends(bytes);
    let mut code_spans = code_span_ranges(text).into_iter().peekable();
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while code_spans.next_if(|span| span.end <= i).is_some() {}
        if let Some(span) = code_spans.peek().filter(|span| span.contains(&i)) {
            i = span.end;
            continue;
        }
        match bytes[i] {
            b'\\' => i += 2,
            b']' | b')' | b'>' if bytes.get(i + 1) == Some(&b'{') => match ends[i + 2] {
                Some(end) => {
                    ranges.push(i + 1..end);
                    i = end;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    ranges
}

/// Returns, for each byte index `i` in `bytes` and the end of `bytes`, the
/// byte index after the `}` that closes an attribute block whose content
/// starts at `i`. A value directly after `=` is `"..."` or `'...'`, which ends
/// at the next same quote and can hold `}`, or a run that ends at whitespace
/// or `}`. A quoted value can have line breaks, but not after a hard line
/// break marker. A line break outside a quoted value gives no end. The scan
/// goes from the end to the start and keeps the result for each state at each
/// index, so it is linear in the length of `bytes`.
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
            b'\n' => None,
            b'=' => match bytes.get(i + 1) {
                Some(b'"') => double[i + 2],
                Some(b'\'') => single[i + 2],
                _ => unquoted[i + 1],
            },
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
    use super::{attribute_block_ranges, link_tail_ranges, paragraph_words, MarkdownFmtRenderer};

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
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges: Vec<_> = link_tail_ranges(text)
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
        ];
        let mut problems = Vec::new();
        for (text, expected) in cases {
            let ranges: Vec<_> = attribute_block_ranges(text)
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
            assert!(attribute_block_ranges(&text).is_empty(), "{start:?}");
        }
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
