use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rushdown::as_extension_data;
use rushdown::as_kind_data;
use rushdown::ast::{self, Arena, Heading, Image, KindData, Link, NodeRef, Table, WalkStatus};
use rushdown::context::{ContextKey, NodeRefValue};
use rushdown::renderer;
use rushdown::renderer::html;
use rushdown::renderer::{
    BoxRenderNode, BuiltinNodesRenderer, NodeRenderer, NodeRendererRegistry, RenderNode, TextWrite,
};
use rushdown::util::{escape_html, escape_url, EscapeUrlOptions};
use rushdown_fenced_div::FencedDiv;
use rushdown_footnote::FootnoteDefinition;

use crate::conditional::RenderProfile;
use crate::diagram::DiagramType;
use crate::graph::DocumentGraph;
use crate::labels::Labels;

mod body;

pub use crate::cache::Cache;
pub use crate::diagram::{DiagramDiagnostic, DiagramThemes, MermaidHtmlMode};
#[cfg(feature = "cli")]
pub(crate) use body::{footnote_inline_body, render_body_with_diagnostics, write_footnote_body};
pub use body::{render_body, BodyExtension, BodyOptions, DiagramHtml, FootnoteHtml, RenderedBody};

/// Returns `true` when the image at `node_ref` is not the sole child of a
/// `Paragraph` — i.e. it appears inline alongside other content.
pub(crate) fn is_inline_image(arena: &Arena, node_ref: NodeRef) -> bool {
    if let Some(parent_ref) = arena[node_ref].parent() {
        matches!(arena[parent_ref].kind_data(), KindData::Paragraph(_))
            && (arena[node_ref].previous_sibling().is_some()
                || arena[node_ref].next_sibling().is_some())
    } else {
        false
    }
}

/// Escape text for safe inclusion in HTML content/attributes.
pub(crate) fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Extract heading text as HTML suitable for TOC links.
/// Text content is HTML-escaped; code spans are wrapped in `<code>`.
pub(crate) fn heading_text_html(arena: &Arena, node_ref: NodeRef, source: &str) -> String {
    let mut html = String::new();
    let _ = ast::walk(arena, node_ref, &mut |arena: &Arena,
                                             child_ref: NodeRef,
                                             entering: bool|
     -> std::result::Result<
        WalkStatus,
        std::io::Error,
    > {
        if !entering || child_ref == node_ref {
            return Ok(WalkStatus::Continue);
        }
        match arena[child_ref].kind_data() {
            KindData::Text(value) => html.push_str(&html_escape(&value.value().value(source))),
            KindData::CodeSpan(cs) => {
                html.push_str("<code>");
                html.push_str(&html_escape(&cs.value().value(source)));
                html.push_str("</code>");
            }
            _ => {}
        }
        Ok(WalkStatus::Continue)
    });
    html
}

/// Fenced-div class names recognised as admonitions (callout blocks).
pub(crate) const ADMONITION_TYPES: &[&str] =
    &["note", "warning", "important", "caution", "tip", "related"];

/// Check whether a space-separated class string contains an admonition type.
/// Returns the first matching admonition type, if any.
pub fn admonition_type(classes: &str) -> Option<&'static str> {
    classes
        .split_whitespace()
        .find_map(|c| ADMONITION_TYPES.iter().find(|&&t| t == c).copied())
}

/// Returns `true` when the heading at `node_ref` is the first child of an
/// admonition fenced div.  Such headings are rendered as admonition titles
/// rather than structural headings, so they must be excluded from the TOC.
pub fn is_admonition_title_heading(arena: &Arena, node_ref: NodeRef, source: &str) -> bool {
    if let Some(parent_ref) = arena[node_ref].parent() {
        if rushdown::matches_extension_kind!(arena, parent_ref, FencedDiv) {
            let classes = arena[parent_ref]
                .attributes()
                .get("class")
                .map(|v| v.str(source))
                .unwrap_or_default();
            if admonition_type(&classes).is_some() {
                // Check this heading is the first child.
                return arena[node_ref].previous_sibling().is_none();
            }
        }
    }
    false
}

/// Render the image attribute portion of an `<img>` tag: the `.inline-image`
/// class logic, remaining user-supplied attributes, and the closing `>` or
/// `/>`.
///
/// This is called **after** `src="…" alt="…"` and optional `title="…"` have
/// already been written.  It handles:
/// - Auto-adding the `inline-image` CSS class when the image appears inline.
/// - Emitting the existing `class` attribute value (merged with the auto
///   class when needed).
/// - Emitting all other user-supplied attributes.
/// - Writing the closing `>` (or `/>` when `format_options.xhtml` is set).
pub(crate) fn render_image_attributes<W: TextWrite>(
    w: &mut W,
    source: &str,
    arena: &Arena,
    node_ref: NodeRef,
    format_options: &html::Options,
) -> rushdown::Result<()> {
    // Auto-add .inline-image class when the image is not the sole
    // child of a paragraph (i.e. it appears inline alongside text).
    let attrs = arena[node_ref].attributes();
    let is_inline = is_inline_image(arena, node_ref);
    let existing_class = attrs
        .get("class")
        .map(|v| v.str(source))
        .unwrap_or_default();
    let has_inline_class = existing_class
        .split_whitespace()
        .any(|c| c == "inline-image");
    let needs_auto_class = is_inline && !has_inline_class;

    if needs_auto_class || !existing_class.is_empty() {
        w.write_str(" class=\"")?;
        if needs_auto_class {
            w.write_str("inline-image")?;
            if !existing_class.is_empty() {
                w.write_str(" ")?;
            }
        }
        if !existing_class.is_empty() {
            w.write_str(&html_escape(&existing_class))?;
        }
        w.write_str("\"")?;
    }
    // Emit remaining attributes, skipping `class` (already handled).
    for (key, value) in attrs.iter() {
        if key == "class" {
            continue;
        }
        w.write_str(" ")?;
        w.write_str(key)?;
        w.write_str("=\"")?;
        w.write_str(&html_escape(&value.str(source)))?;
        w.write_str("\"")?;
    }
    if format_options.xhtml {
        w.write_str(" />")?;
    } else {
        w.write_str(">")?;
    }
    Ok(())
}

pub(crate) struct LinkRenderData<'a> {
    pub source: &'a str,
    pub arena: &'a Arena,
    pub node_ref: NodeRef,
    pub link: &'a Link,
    pub target: &'a str,
}

/// The image node and the resolved target of [`render_image_tag`].
pub struct ImageRenderData<'a> {
    pub source: &'a str,
    pub arena: &'a Arena,
    pub node_ref: NodeRef,
    pub image: &'a Image,
    pub target: &'a str,
}

pub(crate) fn render_link_open_tag<W: TextWrite>(
    w: &mut W,
    format_options: &html::Options,
    data: &LinkRenderData<'_>,
) -> rushdown::Result<()> {
    let mut dest = escape_url(
        data.target.as_bytes(),
        &EscapeUrlOptions {
            resolves_refs: !matches!(data.link.link_kind(), rushdown::ast::LinkKind::Auto(_)),
            ..EscapeUrlOptions::for_url()
        },
    );
    w.write_str("<a href=\"")?;
    if format_options.allows_unsafe || !html::is_dangerous_url(&dest) {
        dest = escape_html(dest);
        w.write_str(&String::from_utf8_lossy(&dest))?;
    }
    w.write_str("\"")?;
    if let Some(title) = data.link.title().as_option() {
        w.write_str(" title=\"")?;
        title.write_to(&mut html::TextWriter::new(w), data.source)?;
        w.write_str("\"")?;
    }
    html::render_attributes(w, data.source, data.arena[data.node_ref].attributes(), None)?;
    w.write_str(">")
}

/// Writes the `<img>` tag of an image node with `data.target` as `src`, the
/// text of the node as `alt`, the title, and the attributes of the node.
pub fn render_image_tag<W: TextWrite>(
    w: &mut W,
    format_options: &html::Options,
    data: &ImageRenderData<'_>,
) -> rushdown::Result<()> {
    let mut dest = escape_url(
        data.target.as_bytes(),
        &EscapeUrlOptions {
            resolves_refs: true,
            ..EscapeUrlOptions::for_url()
        },
    );
    w.write_str("<img src=\"")?;
    if format_options.allows_unsafe || !html::is_dangerous_url(&dest) {
        dest = escape_html(dest);
        w.write_str(&String::from_utf8_lossy(&dest))?;
    }
    w.write_str("\" alt=\"")?;
    render_image_alt_text(w, data.source, data.arena, data.node_ref)?;
    w.write_str("\"")?;
    if let Some(title) = data.image.title().as_option() {
        w.write_str(" title=\"")?;
        title.write_to(&mut html::TextWriter::new(w), data.source)?;
        w.write_str("\"")?;
    }
    render_image_attributes(w, data.source, data.arena, data.node_ref, format_options)
}

/// Writes the `<sup>` link of reference `ref_index` (1-based, in page order)
/// to footnote `index` (1-based) of the footnote list.
pub fn render_footnote_reference<W: TextWrite>(
    w: &mut W,
    index: usize,
    ref_index: usize,
) -> rushdown::Result<()> {
    w.write_str(&format!(
        "<sup id=\"fnref:{ref_index}\"><a href=\"#fn:{index}\" class=\"footnote-ref\" role=\"doc-noteref\">{index}</a></sup>"
    ))
}

fn render_image_alt_text<W: TextWrite>(
    w: &mut W,
    source: &str,
    arena: &Arena,
    node_ref: NodeRef,
) -> rushdown::Result<()> {
    for child in arena[node_ref].children(arena) {
        match arena[child].kind_data() {
            KindData::Text(text) => text
                .value()
                .write_to(&mut html::TextWriter::new(w), source)?,
            KindData::CodeSpan(cs) => cs.value().write_to(&mut html::TextWriter::new(w), source)?,
            _ => render_image_alt_text(w, source, arena, child)?,
        }
    }
    Ok(())
}

/// Values that a page build sets before each `render` call and that node
/// renderers read or set. One value is shared by all renderers of one page.
#[derive(Debug, Default)]
pub struct RenderState {
    /// Graph ID of the document that owns the nodes in the render call.
    pub(crate) current_doc_id: Cell<usize>,
    /// Number of levels to add to each heading level.
    pub(crate) heading_shift: Cell<usize>,
    /// Set by the diagram renderer when it writes a client-side Mermaid
    /// diagram.
    pub(crate) has_mermaid_diagram: Cell<bool>,
    /// The diagrams that did not render, in render order.
    diagram_failures: RefCell<Vec<DiagramFailure>>,
}

/// A diagram that did not render, in the document of a graph ID.
#[derive(Debug)]
struct DiagramFailure {
    doc_id: usize,
    line: usize,
    diagram_type: DiagramType,
    message: String,
}

impl RenderState {
    /// Returns the graph ID of the document that owns the nodes in the
    /// current render call.
    pub fn current_doc_id(&self) -> usize {
        self.current_doc_id.get()
    }

    /// Returns the number of levels that the current render call adds to
    /// each heading level.
    pub fn heading_shift(&self) -> usize {
        self.heading_shift.get()
    }

    /// Adds a diagram that did not render in the document of
    /// `current_doc_id`. `line` is 1-based, or 0 when it is not known.
    pub(crate) fn add_diagram_failure(
        &self,
        line: usize,
        diagram_type: DiagramType,
        message: String,
    ) {
        self.diagram_failures.borrow_mut().push(DiagramFailure {
            doc_id: self.current_doc_id.get(),
            line,
            diagram_type,
            message,
        });
    }

    /// Removes the diagrams that did not render and returns them in render
    /// order, with the file path of each document from `graph`.
    pub(crate) fn take_diagram_diagnostics(&self, graph: &DocumentGraph) -> Vec<DiagramDiagnostic> {
        self.diagram_failures
            .take()
            .into_iter()
            .map(|failure| DiagramDiagnostic {
                file: graph.document(failure.doc_id).path.clone(),
                line: failure.line,
                diagram_type: failure.diagram_type,
                message: failure.message,
            })
            .collect()
    }
}

pub(crate) struct SharedHeadingHtmlRenderer<W: TextWrite> {
    _phantom: std::marker::PhantomData<W>,
    skip_heading_key: ContextKey<NodeRefValue>,
    state: Rc<RenderState>,
}

impl<W: TextWrite> SharedHeadingHtmlRenderer<W> {
    pub(crate) fn new(skip_heading_key: ContextKey<NodeRefValue>, state: Rc<RenderState>) -> Self {
        Self {
            _phantom: std::marker::PhantomData,
            skip_heading_key,
            state,
        }
    }
}

impl<W: TextWrite> RenderNode<W> for SharedHeadingHtmlRenderer<W> {
    fn render_node<'a>(
        &self,
        w: &mut W,
        source: &'a str,
        arena: &'a Arena,
        node_ref: NodeRef,
        entering: bool,
        ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        let heading = as_kind_data!(arena, node_ref, Heading);
        if let Some(&skip_ref) = ctx.get(self.skip_heading_key) {
            if skip_ref == node_ref {
                if !entering {
                    ctx.remove(self.skip_heading_key);
                }
                return Ok(WalkStatus::SkipChildren);
            }
        }
        let shift = self.state.heading_shift.get();
        let level = (heading.level() as usize + shift).min(6);
        if entering {
            w.write_str(&format!("<h{level}"))?;
            html::render_attributes(w, source, arena[node_ref].attributes(), None)?;
            w.write_str(">")?;
        } else {
            w.write_str(&format!("</h{level}>\n"))?;
        }
        Ok(WalkStatus::Continue)
    }
}

impl<'cb, W> NodeRenderer<'cb, W> for SharedHeadingHtmlRenderer<W>
where
    W: TextWrite + 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<Heading>(), BoxRenderNode::new(self));
    }
}

pub(crate) struct SharedFormatFencedDivHtmlRenderer<W: TextWrite> {
    _phantom: std::marker::PhantomData<W>,
    skip_heading_key: ContextKey<NodeRefValue>,
    skip_include_blocks: bool,
    profile: RenderProfile,
    /// The admonition titles for an admonition without a heading.
    labels: Rc<Labels>,
}

impl<W: TextWrite> SharedFormatFencedDivHtmlRenderer<W> {
    pub(crate) fn with_options(
        skip_heading_key: ContextKey<NodeRefValue>,
        skip_include_blocks: bool,
        profile: RenderProfile,
        labels: Rc<Labels>,
    ) -> Self {
        Self {
            _phantom: std::marker::PhantomData,
            skip_heading_key,
            skip_include_blocks,
            profile,
            labels,
        }
    }
}

impl<W: TextWrite> RenderNode<W> for SharedFormatFencedDivHtmlRenderer<W> {
    fn render_node<'a>(
        &self,
        w: &mut W,
        source: &'a str,
        arena: &'a Arena,
        node_ref: NodeRef,
        entering: bool,
        ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        let _ = as_extension_data!(arena, node_ref, FencedDiv);
        let visible =
            crate::conditional::fenced_div_is_visible(arena, node_ref, source, &self.profile)
                .map_err(|error| rushdown::Error::io(format!("{error:#}"), None))?;
        if !visible {
            return Ok(WalkStatus::SkipChildren);
        }

        let classes = arena[node_ref]
            .attributes()
            .get("class")
            .map(|value| value.str(source))
            .unwrap_or_default();

        if self.skip_include_blocks
            && classes
                .split_whitespace()
                .any(|class_name| class_name == "include")
        {
            return Ok(WalkStatus::SkipChildren);
        }

        let is_admonition = admonition_type(&classes).is_some();

        if entering {
            if is_admonition {
                w.write_str("<div class=\"admonition ")?;
                let escaped = escape_html(classes.as_bytes());
                w.write_str(std::str::from_utf8(&escaped).unwrap_or_default())?;
                w.write_str("\"")?;
                for (key, value) in arena[node_ref].attributes().iter() {
                    if key == "class" || key == "if-format" || key == "if-variant" {
                        continue;
                    }
                    w.write_str(" ")?;
                    w.write_str(key)?;
                    w.write_str("=\"")?;
                    let escaped = escape_html(value.bytes(source));
                    w.write_str(std::str::from_utf8(&escaped).unwrap_or_default())?;
                    w.write_str("\"")?;
                }
                w.write_str(">")?;

                let heading = arena[node_ref]
                    .children(arena)
                    .next()
                    .filter(|&first| matches!(arena[first].kind_data(), KindData::Heading(_)));
                match heading {
                    None => {
                        let adm_type = admonition_type(&classes).unwrap_or_default();
                        let title = escape_html(self.labels.admonition(adm_type).as_bytes());
                        w.write_str("<p class=\"admonition-title\">")?;
                        w.write_str(std::str::from_utf8(&title).unwrap_or_default())?;
                        w.write_str("</p>\n")?;
                    }
                    Some(first_child) => {
                        let title_html = heading_text_html(arena, first_child, source);
                        w.write_str("<p class=\"admonition-title\"")?;
                        if let Some(id) = arena[first_child].attributes().get("id") {
                            w.write_str(" id=\"")?;
                            let escaped = escape_html(id.bytes(source));
                            w.write_str(std::str::from_utf8(&escaped).unwrap_or_default())?;
                            w.write_str("\"")?;
                        }
                        w.write_str(">")?;
                        w.write_str(&title_html)?;
                        w.write_str("</p>\n")?;
                        ctx.insert(self.skip_heading_key, first_child);
                    }
                }
            } else {
                w.write_str("<div")?;
                for (key, value) in arena[node_ref].attributes().iter() {
                    if key == "if-format" || key == "if-variant" {
                        continue;
                    }
                    w.write_str(" ")?;
                    w.write_str(key)?;
                    w.write_str("=\"")?;
                    let escaped = escape_html(value.bytes(source));
                    w.write_str(std::str::from_utf8(&escaped).unwrap_or_default())?;
                    w.write_str("\"")?;
                }
                w.write_str(">")?;
            }
        } else {
            w.write_str("</div>")?;
        }
        Ok(WalkStatus::Continue)
    }
}

impl<'cb, W> NodeRenderer<'cb, W> for SharedFormatFencedDivHtmlRenderer<W>
where
    W: TextWrite + 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<FencedDiv>(), BoxRenderNode::new(self));
    }
}

// ---------------------------------------------------------------------------
// Shared renderer structs for suppressing default node rendering
// ---------------------------------------------------------------------------

/// Suppress inline footnote definitions (returns `SkipChildren`).
///
/// Both renderers collect footnotes into a dedicated section at the end of
/// the page, so the inline `FootnoteDefinition` nodes must be silenced.
pub(crate) struct SuppressFootnoteDefinitionRenderer;

impl<W: TextWrite> RenderNode<W> for SuppressFootnoteDefinitionRenderer {
    fn render_node<'a>(
        &self,
        _w: &mut W,
        _source: &'a str,
        arena: &'a Arena,
        node_ref: NodeRef,
        _entering: bool,
        _ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        let _ = as_extension_data!(arena, node_ref, FootnoteDefinition);
        Ok(WalkStatus::SkipChildren)
    }
}

impl<'cb, W> NodeRenderer<'cb, W> for SuppressFootnoteDefinitionRenderer
where
    W: TextWrite + 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<FootnoteDefinition>(), BoxRenderNode::new(self));
    }
}

/// Render a table inside `<div class="table-wrap">`, so that the theme can
/// scroll a wide table horizontally.
pub(crate) struct TableWrapHtmlRenderer<W: TextWrite> {
    builtin: html::BuiltinNodesRenderer<W>,
}

impl<W: TextWrite> TableWrapHtmlRenderer<W> {
    pub(crate) fn new(options: html::Options) -> Self {
        Self {
            builtin: html::BuiltinNodesRenderer::new(options),
        }
    }
}

impl<W: TextWrite> RenderNode<W> for TableWrapHtmlRenderer<W> {
    fn render_node<'a>(
        &self,
        w: &mut W,
        source: &'a str,
        arena: &'a Arena,
        node_ref: NodeRef,
        entering: bool,
        ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        if entering {
            w.write_str("<div class=\"table-wrap\">\n")?;
        }
        let status = self
            .builtin
            .render_table(w, source, arena, node_ref, entering, ctx)?;
        if !entering {
            w.write_str("</div>\n")?;
        }
        Ok(status)
    }
}

impl<'cb, W> NodeRenderer<'cb, W> for TableWrapHtmlRenderer<W>
where
    W: TextWrite + 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<Table>(), BoxRenderNode::new(self));
    }
}
