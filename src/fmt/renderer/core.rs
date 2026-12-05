use std::cell::Cell;
use std::collections::HashSet;
use std::fmt::Write as _;

use anyhow::Result;
use rushdown::as_extension_data;
use rushdown::ast::{Arena, NodeRef};
use rushdown_footnote::FootnoteReference;

use super::footnotes::collect_footnote_labels;
use super::source_recovery::find_backtick_closing_run;
use super::{FootnoteLabels, MarkdownFmtRenderer};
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
            self.render_block(
                out,
                &doc.arena,
                child,
                &doc.source,
                footnote_labels,
                heading_shift,
            )?;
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
                let mut body = String::new();
                self.with_prefix(label.chars().count() + 5, || {
                    for child in doc.arena[entry.node_ref].children(&doc.arena) {
                        self.render_block(
                            &mut body,
                            &doc.arena,
                            child,
                            &doc.source,
                            footnote_labels,
                            0,
                        )?;
                    }
                    anyhow::Ok(())
                })?;

                let trimmed = body.trim_end();
                let mut first_line = true;
                for line in trimmed.lines() {
                    if first_line {
                        writeln!(out, "[^{label}]: {line}")?;
                        first_line = false;
                    } else if line.is_empty() {
                        out.push('\n');
                    } else {
                        writeln!(out, "    {line}")?;
                    }
                }
                if first_line {
                    writeln!(out, "[^{label}]:")?;
                }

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
        let text = paragraph.trim();
        if text.is_empty() {
            return String::new();
        }
        if text.contains('\n') {
            return text.to_string();
        }

        let mut out = Vec::new();
        let mut current = String::new();

        for word in wrap_units(text) {
            if current.is_empty() {
                current.push_str(&word);
                continue;
            }

            let next_len = current.chars().count() + 1 + word.chars().count();
            if next_len <= self.available_width.get() {
                current.push(' ');
                current.push_str(&word);
            } else {
                out.push(current);
                current = word;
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
/// it, so the wrapper never puts it at the start of a line.
fn wrap_units(text: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    for word in paragraph_words(text) {
        match units.last_mut() {
            Some(last) if starts_block(word) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => units.push(word.to_string()),
        }
    }
    units
}

/// Returns true when a line that starts with `word` can start a block (list
/// item, heading, setext underline, thematic break, block quote, fenced code,
/// HTML block, definition, footnote definition, or table delimiter row) and
/// end the paragraph.
fn starts_block(word: &str) -> bool {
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
        || (word.starts_with("[^") && word.ends_with("]:"))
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

/// Splits paragraph text into words at whitespace. Inside a code span, a run
/// of two or more whitespace characters stays in the word, because CommonMark
/// keeps it in the code span content.
fn paragraph_words(text: &str) -> Vec<&str> {
    let code_spans = code_span_ranges(text);
    let in_code_span = |start: usize, end: usize| {
        code_spans
            .iter()
            .any(|range| range.start <= start && end <= range.end)
    };

    let mut words = Vec::new();
    let mut word_start = None;
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_whitespace() {
            word_start.get_or_insert(start);
            continue;
        }
        let mut end = start + c.len_utf8();
        let mut run_len = 1;
        while let Some(&(next, d)) = chars.peek() {
            if !d.is_whitespace() {
                break;
            }
            end = next + d.len_utf8();
            run_len += 1;
            chars.next();
        }
        if run_len >= 2 && in_code_span(start, end) {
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
