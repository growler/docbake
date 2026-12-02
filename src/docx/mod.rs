//! DOCX renderer for Google Docs publishing.
//!
//! Walks the document graph and produces a DOCX file using the `docx-rs`
//! crate.  The output is designed for upload to Google Drive with automatic
//! conversion to native Google Docs format.
//!
//! The main rendering loop mirrors the Typst renderer: it iterates
//! **document-level children** (resolving includes recursively) and calls
//! `render_block` for each top-level block.  `render_block` handles
//! children internally — this avoids the duplication that would occur with
//! a flat preorder walk.
//!
//! Diagrams are rendered to PNG and embedded as inline images.  Before the
//! body walk, the diagrams that the artifact cache does not hold are
//! rendered in parallel into the cache.
//! Regular images are read from disk and embedded directly.  The `width`
//! and `height` attributes set the extent of an image or a diagram. The
//! extent fits in the text height and in the width of its paragraph: the
//! text width minus the indent of the paragraph style or of the list
//! level, or the width of a table cell minus the cell margins.
//!
//! Each footnote reference gives a Word footnote in `word/footnotes.xml`.
//!
//! Links are clickable: see [`links`].

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use docx_rs::*;
use rushdown::ast::Arena;
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::cache::Cache;
use crate::conditional::RenderProfile;
use crate::diagram::DiagramThemes;
use crate::graph::{DocumentGraph, PreparedDocument};
use crate::DebugDumper;

use self::footnotes::FootnotesPart;
use self::lang::CaptionLabels;
use self::links::ExternalLinks;
use self::package::Package;
use self::params::DocxParams;
use self::tables::TableLayout;
use self::title_page::TitleFields;

mod admonition;
mod blocks;
mod doc_props;
mod extent;
mod fields;
mod font_table;
mod footnotes;
mod header_footer;
mod inline;
mod lang;
mod links;
mod media;
mod numbering;
mod package;
pub(crate) mod params;
mod prefetch;
mod stylesheet;
mod tables;
mod title_page;
mod toc;

pub(crate) struct DocxRenderer<'a> {
    cache: &'a Cache,
    diagram_themes: &'a DiagramThemes,
    logger: &'a DebugDumper,
    base_dir: &'a Path,
    logo_asset: Option<(Vec<u8>, String)>,
    params: &'a DocxParams,
    /// The width and the height of the text area in EMU.
    text_area: (u64, u64),
    /// `1em` in EMU.
    em: u64,
    /// The ID of each heading and caption that an internal link can go
    /// to, by its bookmark name.
    link_targets: RefCell<HashMap<String, String>>,
    bookmark_counter: RefCell<usize>,
    /// The URLs of the external links in the body.
    document_links: RefCell<ExternalLinks>,
    /// The URLs of the external links in the footnotes.
    footnote_links: RefCell<ExternalLinks>,
    /// The `w:numId` of the next list.
    list_num_counter: RefCell<usize>,
    /// The layout of each rendered table, in document order.
    tables: RefCell<Vec<TableLayout>>,
    /// The caption labels of the document language.
    caption_labels: Cell<&'static CaptionLabels>,
    /// The number of the last caption of each kind: table, figure and
    /// listing.
    caption_counters: RefCell<[usize; 3]>,
    /// The footnotes, in reference order.
    footnotes: RefCell<FootnotesPart>,
    profile: RenderProfile,
}

#[derive(Clone, Copy)]
struct RenderContext<'a> {
    arena: &'a Arena,
    source: &'a str,
    doc_id: usize,
    heading_shift: usize,
    graph: &'a DocumentGraph,
    /// The style of the body paragraphs in the block that is open, for
    /// example `Quote` in a block quote. `None` gives the `Normal` style.
    paragraph_style: Option<&'static str>,
    /// True in the text of a footnote. An image gives its alt text and a
    /// footnote reference gives nothing.
    footnote: bool,
    /// The largest image width in EMU, and the length of `100%` in an image
    /// width, in the paragraph that is open. Each paragraph sets it before
    /// it collects its runs: the text width minus the left indent of the
    /// paragraph style, the text width minus the indent of the list level
    /// in a list item paragraph, or the width of a table cell minus its
    /// cell margins in a cell. A diagram paragraph uses the width of its
    /// paragraph style.
    max_width: u64,
}

impl<'a> DocxRenderer<'a> {
    pub fn new(
        cache: &'a Cache,
        diagram_themes: &'a DiagramThemes,
        logger: &'a DebugDumper,
        base_dir: &'a Path,
        logo_asset: Option<(Vec<u8>, String)>,
        params: &'a DocxParams,
        profile: RenderProfile,
    ) -> Self {
        Self {
            cache,
            diagram_themes,
            logger,
            base_dir,
            logo_asset,
            params,
            text_area: media::text_area(&params.page),
            em: media::em(params),
            link_targets: RefCell::new(HashMap::new()),
            bookmark_counter: RefCell::new(0),
            document_links: RefCell::new(ExternalLinks::default()),
            footnote_links: RefCell::new(ExternalLinks::default()),
            list_num_counter: RefCell::new(numbering::FIRST_LIST_NUM_ID),
            tables: RefCell::new(Vec::new()),
            caption_labels: Cell::new(lang::caption_labels(crate::lang::DEFAULT_LANG)),
            caption_counters: RefCell::new([0; 3]),
            footnotes: RefCell::new(FootnotesPart::default()),
            profile,
        }
    }

    /// Render the document graph to a DOCX package. `metadata` is the
    /// document metadata after the command-line changes.
    pub fn render(
        &self,
        prepared: &PreparedDocument,
        metadata: &JsonMap<String, JsonValue>,
    ) -> Result<Package> {
        let graph = prepared.graph();
        let lang = crate::lang::document_lang(metadata)?;
        self.caption_labels.set(lang::caption_labels(lang));
        *self.caption_counters.borrow_mut() = [0; 3];
        *self.footnotes.borrow_mut() = FootnotesPart::default();
        *self.document_links.borrow_mut() = ExternalLinks::default();
        *self.footnote_links.borrow_mut() = ExternalLinks::default();

        // ── Page size and margins ───────────────────────────────────────
        let page = &self.params.page;
        let (width, height) = page.size.dimensions();
        let margins = &page.margins;
        let mut docx = Docx::new().page_size(width, height).page_margin(
            PageMargin::new()
                .top(margins.top.0 as i32)
                .right(margins.right.0 as i32)
                .bottom(margins.bottom.0 as i32)
                .left(margins.left.0 as i32)
                .header(margins.header.0 as i32)
                .footer(margins.footer.0 as i32)
                .gutter(0),
        );

        // ── Define list numbering styles ────────────────────────────────
        docx = numbering::add_list_numbering(docx, &self.params.lists);

        // ── Title page ──────────────────────────────────────────────────
        let fields = TitleFields::from_metadata(metadata);

        let logo = self.theme_logo();
        docx = docx.header(self.build_default_header(fields.title, logo.as_ref()));
        docx = docx.footer(self.build_default_footer(&fields.version));

        // The first page of a document with a title page has no header and
        // no footer.
        let has_title_page = !fields.title.is_empty();
        if has_title_page {
            docx = self.add_title_page(docx.title_pg(), &fields, logo.as_ref());
        }

        let (mut docx, has_toc) = self.add_table_of_contents(docx, graph)?;

        self.prefetch_diagrams(graph)?;

        // ── Walk the document graph (top-level children only) ───────────
        // Mirror the Typst renderer approach: iterate document-level
        // children, resolve includes recursively, call render_block for
        // each top-level block.  render_block handles its own children.
        docx = self.render_graph_document(docx, graph, graph.root_id, 0)?;

        let mut package = Package::new(
            docx,
            self.params,
            lang,
            fields.title,
            &fields.version,
            &self.tables.take(),
            self.footnotes.take().finish(),
            has_toc,
        )?;
        package.set_external_links(&self.document_links.take(), &self.footnote_links.take())?;
        Ok(package)
    }

    /// Walk a document occurrence, resolving includes and rendering
    /// top-level blocks.  Mirrors the Typst renderer's
    /// `render_graph_document`.
    fn render_graph_document(
        &self,
        mut docx: Docx,
        graph: &DocumentGraph,
        doc_id: usize,
        heading_shift: usize,
    ) -> Result<Docx> {
        let doc = graph.document(doc_id);
        for child in doc.arena[doc.doc_ref].children(&doc.arena) {
            if !crate::conditional::node_is_visible(&doc.arena, child, &doc.source, &self.profile)?
            {
                continue;
            }
            if let Some(entries) = graph.include_entries(doc_id, child) {
                for entry in entries {
                    docx = self.render_graph_document(
                        docx,
                        graph,
                        entry.doc_id,
                        heading_shift + entry.heading_shift,
                    )?;
                }
                continue;
            }
            let context = RenderContext {
                arena: &doc.arena,
                source: &doc.source,
                doc_id,
                heading_shift,
                graph,
                paragraph_style: None,
                footnote: false,
                max_width: self.text_area.0,
            };
            docx = self.render_block(docx, &context, child)?;
        }
        Ok(docx)
    }
}

#[cfg(test)]
mod tests;
