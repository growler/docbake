use std::collections::HashSet;

use anyhow::Result;
use rushdown::as_extension_data;
use rushdown::ast::{KindData, NodeRef};
use rushdown_footnote::FootnoteReference;

use super::footnotes::{needs_block_form, write_footnote_definition};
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
    pub(crate) fn new() -> Self {
        Self {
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
            graph_profile: Some(profile),
            suppress_link_reference_definitions: true,
            suppress_footnote_definitions: true,
            suppress_include_fenced_divs: true,
            graph_doc_id: Default::default(),
            graph_footnote_labels: Default::default(),
            graph_used_footnote_labels: Default::default(),
        }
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
                    self.render_block(
                        &mut body,
                        &doc.arena,
                        child,
                        &doc.source,
                        footnote_labels,
                        0,
                    )?;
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

/// The characters that the printer trims at the ends of paragraph text. A
/// no-break space or other Unicode space is text, because a space or a line
/// break in its place changes the text.
pub(super) const WRAP_SPACE: [char; 3] = [' ', '\t', '\n'];
