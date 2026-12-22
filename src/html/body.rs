//! The body of a single-page HTML document: the document graph, the Mermaid
//! script, and the footnote list.

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use anyhow::{bail, Result};
use rushdown::as_extension_data;
use rushdown::as_kind_data;
use rushdown::ast::{Arena, Image, KindData, Link, NodeRef, WalkStatus};
use rushdown::context::{ContextKeyRegistry, NodeRefValue};
use rushdown::renderer;
use rushdown::renderer::html::{self, Renderer, RendererExtension, RendererExtensionFn};
use rushdown::renderer::{
    BoxRenderNode, NodeRenderer, NodeRendererRegistry, RenderNode, RenderOptions, TextWrite,
};
use rushdown_definition_list::definition_list_html_renderer_extension;
use rushdown_fenced_div::FencedDivHtmlRendererOptions;
use rushdown_footnote::{FootnoteDefinition, FootnoteReference};

use super::{
    render_footnote_reference, render_image_tag, render_link_open_tag, ImageRenderData,
    LinkRenderData, RenderState, SharedFormatFencedDivHtmlRenderer, SharedHeadingHtmlRenderer,
    SuppressFootnoteDefinitionRenderer, TableWrapHtmlRenderer,
};
use crate::cache::Cache;
use crate::code_block_attribute::{
    code_block_attribute_html_renderer_extension, CodeBlockAttributeHtmlRendererOptions,
};
use crate::conditional::RenderProfile;
use crate::diagram::{
    diagram_html_renderer_extension, write_mermaid_script, DiagramDiagnostic,
    DiagramHtmlRendererOptions, DiagramThemes, MermaidHtmlMode,
};
use crate::graph::{NodeLocation, PreparedDocument};
use crate::labels::Labels;

/// A renderer extension of the caller. [`render_body`] calls it after the
/// docbake renderers are added, with the render state of the page. A node
/// renderer that it adds replaces the docbake renderer of the same node
/// kind. A node renderer can keep a clone of the state and read
/// [`RenderState::current_doc_id`] and [`RenderState::heading_shift`] in
/// each render call.
pub type BodyExtension<'r> = Box<dyn FnOnce(&mut Renderer<'r, String>, &Rc<RenderState>) + 'r>;

/// The options of [`render_body`].
pub struct BodyOptions<'a, 'r> {
    /// Selects the visible nodes.
    pub profile: &'a RenderProfile,
    /// The words that docbake adds to the output, for example the
    /// admonition titles.
    pub labels: &'a Labels,
    /// How the diagrams are written.
    pub diagrams: DiagramHtml<'a>,
    /// How the footnotes are written.
    pub footnotes: FootnoteHtml,
    /// The renderer extensions of the caller, in the order of application.
    pub extensions: Vec<BodyExtension<'r>>,
}

/// How [`render_body`] writes the diagrams.
pub enum DiagramHtml<'a> {
    /// Docbake renders each diagram. PlantUML, Typst, Draw.io, and D2
    /// diagrams are inline SVG. Mermaid diagrams are written as `mermaid`
    /// selects.
    Inline {
        /// The cache of the rendered diagrams.
        cache: &'a Cache,
        /// The theme text to add to the diagram sources.
        themes: &'a DiagramThemes,
        /// The theme text for the dark colour mode. With `Some`, each
        /// diagram in inline SVG is written two times: in
        /// `<div class="diagram-light">` and in `<div class="diagram-dark">`,
        /// where each id has the prefix `light-` or `dark-`. The style sheet
        /// of the caller shows one of them. The light copy is written alone,
        /// without these elements and prefixes, for a Typst diagram, for a
        /// diagram whose colours `dark_themes` does not set, for a Mermaid
        /// diagram without `mmdc`, when both copies are equal, and when the
        /// dark copy does not render.
        dark_themes: Option<&'a DiagramThemes>,
        /// How the Mermaid diagrams are written.
        mermaid: MermaidHtmlMode,
    },
    /// Docbake adds no renderer for `Diagram` nodes. A renderer from
    /// [`BodyOptions::extensions`] writes the diagrams. Without one,
    /// rushdown writes nothing for a `Diagram` node.
    Caller,
}

/// How [`render_body`] writes the footnotes.
pub enum FootnoteHtml {
    /// Each reference is a link to the footnote list.
    /// [`RenderedBody::footnotes`] holds the list.
    Endnotes,
    /// As [`FootnoteHtml::Endnotes`], and in [`RenderedBody::html`] each
    /// reference to a footnote definition that has an inline body is
    /// followed by `<span class="footnote-body" hidden>BODY</span>`. BODY is
    /// the inline content of each paragraph of the definition, with `<br>`
    /// between the paragraphs and without the `id` attributes that have a
    /// quoted value. A definition that has a block other than a paragraph,
    /// or that has no paragraph, has no inline body. A footnote reference in
    /// BODY is only its `<sup>`. [`RenderedBody::footnotes`] is the same as
    /// with [`FootnoteHtml::Endnotes`].
    ///
    /// [`render_body`] renders the inline bodies before the document body.
    /// Thus a node renderer from [`BodyOptions::extensions`] gets the inline
    /// nodes of these footnote paragraphs before the document body, and
    /// again in the footnote list.
    EndnotesWithInlineBodies,
}

/// The result of [`render_body`].
#[derive(Debug)]
pub struct RenderedBody {
    /// The HTML of the document. With [`DiagramHtml::Inline`] and a
    /// client-side Mermaid diagram in this HTML, it ends with the Mermaid
    /// script. The script is not written when the only Mermaid diagrams are
    /// in the footnote list. With [`FootnoteHtml::EndnotesWithInlineBodies`],
    /// a `footnote-body` span follows each footnote reference to a
    /// definition that has an inline body.
    pub html: String,
    /// The HTML of the footnote list, or an empty string when the document
    /// has no footnote reference.
    pub footnotes: String,
    /// `true` when [`RenderedBody::html`] or [`RenderedBody::footnotes`] has
    /// a client-side Mermaid diagram.
    pub has_mermaid: bool,
    /// The diagrams that did not render, in render order.
    pub diagnostics: Vec<DiagramDiagnostic>,
}

/// Renders the visible nodes of `doc` as HTML. Prints nothing: each diagram
/// that does not render goes into [`RenderedBody::diagnostics`].
pub fn render_body<'r>(
    doc: &'r PreparedDocument,
    opts: BodyOptions<'_, 'r>,
) -> Result<RenderedBody> {
    render_body_with_diagnostics(doc, opts).map_err(|(error, _)| error)
}

/// Does the work of [`render_body`]. On error, also returns the diagrams
/// that did not render before the error.
pub(crate) fn render_body_with_diagnostics<'r>(
    doc: &'r PreparedDocument,
    opts: BodyOptions<'_, 'r>,
) -> Result<RenderedBody, (anyhow::Error, Vec<DiagramDiagnostic>)> {
    let BodyOptions {
        profile,
        labels,
        diagrams,
        footnotes,
        extensions,
    } = opts;
    let inline_bodies = matches!(footnotes, FootnoteHtml::EndnotesWithInlineBodies);
    let state = Rc::new(RenderState::default());
    let diagram_opts = match diagrams {
        DiagramHtml::Inline {
            cache,
            themes,
            dark_themes,
            mermaid,
        } => Some(DiagramHtmlRendererOptions {
            mermaid,
            themes: themes.clone(),
            dark_themes: dark_themes.cloned(),
            cache: cache.clone(),
            state: state.clone(),
        }),
        DiagramHtml::Caller => None,
    };

    let footnotes = build_footnote_plan(doc, profile).map_err(|error| (error, Vec::new()))?;
    let footnote_bodies: Rc<RefCell<Vec<Option<String>>>> = Rc::default();
    let diagram_extension = diagram_opts.clone();
    let renderer = Renderer::with_extensions(
        html::Options::default(),
        rushdown_fenced_div::fenced_div_html_renderer_extension(FencedDivHtmlRendererOptions)
            .and(code_block_attribute_html_renderer_extension(
                CodeBlockAttributeHtmlRendererOptions,
            ))
            .and(definition_list_html_renderer_extension())
            .and(crate::bracketed_span::bracketed_span_html_renderer_extension())
            .and(crate::caption::caption_html_renderer_extension())
            .and(format_specific_fenced_div_renderer(
                profile.clone(),
                Rc::new(labels.clone()),
            ))
            .and(RendererExtensionFn::new(
                move |renderer: &mut Renderer<'r, String>| {
                    if let Some(options) = diagram_extension {
                        diagram_html_renderer_extension(options).apply(renderer);
                    }
                },
            ))
            .and(graph_html_renderer_extension(
                doc,
                state.clone(),
                footnotes.clone(),
                footnote_bodies.clone(),
            ))
            .and(RendererExtensionFn::new(
                |renderer: &mut Renderer<'r, String>| {
                    for extension in extensions {
                        extension(renderer, &state);
                    }
                },
            )),
    );
    let mut html = String::new();
    let mut footnote_html = String::new();
    let root_id = doc.graph().root_id;
    let bodies_rendered = if inline_bodies {
        render_footnote_inline_bodies(&renderer, doc, &state, &footnotes)
            .map(|bodies| *footnote_bodies.borrow_mut() = bodies)
    } else {
        Ok(())
    };
    let rendered = bodies_rendered
        .and_then(|()| {
            render_graph_document(&renderer, &mut html, doc, profile, &state, root_id, 0)
        })
        .map(|()| {
            // The footnote list gets no inline bodies.
            drop(footnote_bodies.take());
        })
        .and_then(|()| match &diagram_opts {
            Some(options) => write_mermaid_script(&mut html, options),
            None => Ok(()),
        })
        .and_then(|()| {
            render_graph_footnotes(&renderer, &mut footnote_html, doc, &state, &footnotes)
        });
    let diagnostics = state.take_diagram_diagnostics(doc.graph());
    match rendered {
        Ok(()) => Ok(RenderedBody {
            html,
            footnotes: footnote_html,
            has_mermaid: state.has_mermaid_diagram.get(),
            diagnostics,
        }),
        Err(error) => Err((
            anyhow::anyhow!("failed to render HTML body: {error:?}"),
            diagnostics,
        )),
    }
}

const SKIP_ADMONITION_HEADING: &str = "docbake-skip-admonition-heading";

#[derive(Clone)]
struct FootnoteEntry {
    doc_id: usize,
    label: String,
    index: usize,
    reference_indices: Vec<usize>,
    /// `true` when a reference is not in a footnote definition.
    in_text: bool,
}

#[derive(Clone, Default)]
struct FootnotePlan {
    refs: HashMap<NodeLocation, (usize, usize)>,
    ordered: Vec<FootnoteEntry>,
}

fn build_footnote_plan(
    prepared: &PreparedDocument,
    profile: &RenderProfile,
) -> Result<FootnotePlan> {
    let mut refs = HashMap::new();
    let mut ordered = Vec::<FootnoteEntry>::new();
    let mut by_key = HashMap::<(usize, String), usize>::new();
    let mut next_ref_index = 1usize;

    for (doc_id, node_ref, _) in prepared.graph().rendered_nodes_preorder_visible(profile)? {
        let doc = prepared.graph().document(doc_id);
        if !rushdown::matches_extension_kind!(&doc.arena, node_ref, FootnoteReference) {
            continue;
        }
        let footnote = as_extension_data!(&doc.arena, node_ref, FootnoteReference);
        let label = footnote.label().str(&doc.source).to_string();
        if doc.footnote_definition(&label).is_none() {
            bail!(
                "missing footnote definition for `{label}` in {}",
                doc.path.display()
            );
        }
        let index = if let Some(index) = by_key.get(&(doc_id, label.clone())) {
            *index
        } else {
            let index = ordered.len() + 1;
            ordered.push(FootnoteEntry {
                doc_id,
                label: label.clone(),
                index,
                reference_indices: Vec::new(),
                in_text: false,
            });
            by_key.insert((doc_id, label.clone()), index);
            index
        };
        let ref_index = next_ref_index;
        next_ref_index += 1;
        ordered[index - 1].reference_indices.push(ref_index);
        if !ordered[index - 1].in_text {
            ordered[index - 1].in_text = !in_footnote_definition(&doc.arena, node_ref);
        }
        refs.insert(NodeLocation::new(doc_id, node_ref), (index, ref_index));
    }

    Ok(FootnotePlan { refs, ordered })
}

/// `true` when `node_ref` is in a footnote definition.
fn in_footnote_definition(arena: &Arena, node_ref: NodeRef) -> bool {
    let mut parent = arena[node_ref].parent();
    while let Some(p) = parent {
        if rushdown::matches_extension_kind!(arena, p, FootnoteDefinition) {
            return true;
        }
        parent = arena[p].parent();
    }
    false
}

/// Renders the visible children of document `doc_id` and, in place of each
/// `:::include` block, the documents that it includes.
fn render_graph_document<W: TextWrite>(
    renderer: &Renderer<'_, W>,
    writer: &mut W,
    prepared: &PreparedDocument,
    profile: &RenderProfile,
    state: &RenderState,
    doc_id: usize,
    heading_shift: usize,
) -> rushdown::Result<()> {
    let doc = prepared.graph().document(doc_id);
    for child in doc.arena[doc.doc_ref].children(&doc.arena) {
        let visible = crate::conditional::node_is_visible(&doc.arena, child, &doc.source, profile)
            .map_err(|error| rushdown::Error::io(format!("{error:#}"), None))?;
        if !visible {
            continue;
        }
        if let Some(entries) = prepared.graph().include_entries(doc_id, child) {
            for entry in entries {
                render_graph_document(
                    renderer,
                    writer,
                    prepared,
                    profile,
                    state,
                    entry.doc_id,
                    heading_shift + entry.heading_shift,
                )?;
            }
            continue;
        }
        state.current_doc_id.set(doc_id);
        state.heading_shift.set(heading_shift);
        renderer.render(
            writer,
            &doc.source,
            &doc.arena,
            child,
            RenderOptions::default(),
        )?;
    }
    Ok(())
}

struct GraphFootnoteReferenceHtmlRenderer<W: TextWrite> {
    _phantom: std::marker::PhantomData<W>,
    state: Rc<RenderState>,
    footnotes: FootnotePlan,
    /// The inline body of each entry of `footnotes.ordered`, by index. Empty
    /// when the references get no inline body.
    bodies: Rc<RefCell<Vec<Option<String>>>>,
}

impl<W: TextWrite> GraphFootnoteReferenceHtmlRenderer<W> {
    fn new(
        state: Rc<RenderState>,
        footnotes: FootnotePlan,
        bodies: Rc<RefCell<Vec<Option<String>>>>,
    ) -> Self {
        Self {
            _phantom: std::marker::PhantomData,
            state,
            footnotes,
            bodies,
        }
    }
}

impl<W: TextWrite> RenderNode<W> for GraphFootnoteReferenceHtmlRenderer<W> {
    fn render_node<'a>(
        &self,
        w: &mut W,
        _source: &'a str,
        arena: &'a Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        let _ = as_extension_data!(arena, node_ref, FootnoteReference);
        if !entering {
            return Ok(WalkStatus::SkipChildren);
        }
        let doc_id = self.state.current_doc_id.get();
        let (index, ref_index) = self
            .footnotes
            .refs
            .get(&NodeLocation::new(doc_id, node_ref))
            .copied()
            .ok_or_else(|| rushdown::Error::io("missing footnote render plan", None))?;
        render_footnote_reference(w, index, ref_index)?;
        if let Some(Some(body)) = self.bodies.borrow().get(index - 1) {
            write_footnote_body(w, body)?;
        }
        Ok(WalkStatus::SkipChildren)
    }
}

/// Writes the inline body `body` of a footnote as the hidden span that
/// follows the footnote reference.
pub(crate) fn write_footnote_body<W: TextWrite>(w: &mut W, body: &str) -> rushdown::Result<()> {
    w.write_str("<span class=\"footnote-body\" hidden>")?;
    w.write_str(body)?;
    w.write_str("</span>")
}

impl<'cb, W> NodeRenderer<'cb, W> for GraphFootnoteReferenceHtmlRenderer<W>
where
    W: TextWrite + 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<FootnoteReference>(), BoxRenderNode::new(self));
    }
}

/// Renders the footnote section of the page: one list item for each entry of
/// `footnotes`, in plan order.
fn render_graph_footnotes<W: TextWrite>(
    renderer: &Renderer<'_, W>,
    w: &mut W,
    prepared: &PreparedDocument,
    state: &RenderState,
    footnotes: &FootnotePlan,
) -> rushdown::Result<()> {
    if footnotes.ordered.is_empty() {
        return Ok(());
    }

    w.write_str("<div class=\"footnotes\" role=\"doc-endnotes\">\n<hr>\n<ol>\n")?;
    for footnote in &footnotes.ordered {
        let doc = prepared.graph().document(footnote.doc_id);
        let definition = doc
            .footnote_definition(&footnote.label)
            .ok_or_else(|| rushdown::Error::io("missing footnote body", None))?;
        w.write_str(&format!("<li id=\"fn:{}\">", footnote.index))?;
        state.current_doc_id.set(footnote.doc_id);
        state.heading_shift.set(0);
        for child in doc.arena[definition.node_ref].children(&doc.arena) {
            renderer.render(w, &doc.source, &doc.arena, child, RenderOptions::default())?;
        }
        for ref_index in &footnote.reference_indices {
            w.write_str(&format!(
                "&#160;<a href=\"#fnref:{ref_index}\" class=\"footnote-backref\" role=\"doc-backlink\">↩</a>"
            ))?;
        }
        w.write_str("</li>\n")?;
    }
    w.write_str("</ol>\n</div>\n")?;
    Ok(())
}

/// Renders the inline body of each entry of `footnotes`, in footnote order.
/// Gives `None` for an entry that has all its references in footnote
/// definitions.
fn render_footnote_inline_bodies(
    renderer: &Renderer<'_, String>,
    prepared: &PreparedDocument,
    state: &RenderState,
    footnotes: &FootnotePlan,
) -> rushdown::Result<Vec<Option<String>>> {
    let mut bodies = Vec::with_capacity(footnotes.ordered.len());
    for footnote in &footnotes.ordered {
        if !footnote.in_text {
            // Each reference is in a footnote definition and gets no span.
            bodies.push(None);
            continue;
        }
        let doc = prepared.graph().document(footnote.doc_id);
        let definition = doc
            .footnote_definition(&footnote.label)
            .ok_or_else(|| rushdown::Error::io("missing footnote body", None))?;
        state.current_doc_id.set(footnote.doc_id);
        state.heading_shift.set(0);
        bodies.push(footnote_inline_body(
            renderer,
            &doc.source,
            &doc.arena,
            definition.node_ref,
        )?);
    }
    Ok(bodies)
}

/// Renders the inline content of each paragraph of the footnote definition
/// `definition`, with `<br>` between the paragraphs and without `id`
/// attributes. Gives `None` when the definition has no paragraph or has a
/// block other than a paragraph. A link reference definition is ignored.
pub(crate) fn footnote_inline_body(
    renderer: &Renderer<'_, String>,
    source: &str,
    arena: &Arena,
    definition: NodeRef,
) -> rushdown::Result<Option<String>> {
    let mut paragraphs = 0;
    for child in arena[definition].children(arena) {
        match arena[child].kind_data() {
            KindData::Paragraph(_) => paragraphs += 1,
            KindData::LinkReferenceDefinition(_) => {}
            _ => return Ok(None),
        }
    }
    if paragraphs == 0 {
        return Ok(None);
    }
    let mut html = String::new();
    let mut first = true;
    for child in arena[definition].children(arena) {
        if !matches!(arena[child].kind_data(), KindData::Paragraph(_)) {
            continue;
        }
        if !first {
            html.push_str("<br>");
        }
        first = false;
        for inline in arena[child].children(arena) {
            renderer.render(&mut html, source, arena, inline, RenderOptions::default())?;
        }
    }
    Ok(Some(remove_id_attributes(html)))
}

/// Gives `html` without the `id="..."` and `id='...'` attributes of its
/// tags, with the name in any ASCII case. An `id` attribute with an unquoted
/// value stays. The text outside the tags and the attribute values do not
/// change. When `html` has no such attribute, gives `html` itself.
fn remove_id_attributes(html: String) -> String {
    let bytes = html.as_bytes();
    let mut out = String::new();
    let mut copied = 0;
    let mut in_tag = false;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if !in_tag {
            in_tag = byte == b'<';
        } else if byte == b'>' {
            in_tag = false;
        } else if byte == b'"' || byte == b'\'' {
            // Skip the quoted value: it can hold `>` and ` id="`.
            match html[i + 1..].find(char::from(byte)) {
                Some(end) => i += end + 1,
                None => break,
            }
        } else if byte.is_ascii_whitespace() {
            if let Some(quote) = id_attribute_quote(&bytes[i + 1..]) {
                // `i` is the space, `i + 5` is the first byte of the value.
                if let Some(end) = html[i + 5..].find(char::from(quote)) {
                    out.push_str(&html[copied..i]);
                    i += 5 + end + 1;
                    copied = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    if copied == 0 {
        return html;
    }
    out.push_str(&html[copied..]);
    out
}

/// Gives the quote after `id=` when `bytes` starts with `id="` or `id='`,
/// with the name in any ASCII case.
fn id_attribute_quote(bytes: &[u8]) -> Option<u8> {
    match bytes {
        [i, d, b'=', quote @ (b'"' | b'\''), ..] if [*i, *d].eq_ignore_ascii_case(b"id") => {
            Some(*quote)
        }
        _ => None,
    }
}

struct GraphLinkHtmlRenderer<'a, W: TextWrite> {
    prepared: &'a PreparedDocument,
    _phantom: std::marker::PhantomData<W>,
    state: Rc<RenderState>,
    format_options: html::Options,
}

impl<'a, W: TextWrite> GraphLinkHtmlRenderer<'a, W> {
    fn new(prepared: &'a PreparedDocument, options: html::Options, state: Rc<RenderState>) -> Self {
        Self {
            prepared,
            _phantom: std::marker::PhantomData,
            state,
            format_options: options,
        }
    }
}

impl<'a, W: TextWrite> RenderNode<W> for GraphLinkHtmlRenderer<'a, W> {
    fn render_node<'b>(
        &self,
        w: &mut W,
        source: &'b str,
        arena: &'b Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        if entering {
            let link = as_kind_data!(arena, node_ref, Link);
            let doc_id = self.state.current_doc_id.get();
            let target = self
                .prepared
                .graph()
                .link_target(doc_id, node_ref)
                .ok_or_else(|| {
                    rushdown::Error::io(
                        format!(
                            "missing resolved link target for `{}` in {}",
                            link.destination().str(source),
                            self.prepared.graph().document(doc_id).path.display()
                        ),
                        None,
                    )
                })?
                .to_string();
            render_link_open_tag(
                w,
                &self.format_options,
                &LinkRenderData {
                    source,
                    arena,
                    node_ref,
                    link,
                    target: &target,
                },
            )?;
        } else {
            w.write_str("</a>")?;
        }
        Ok(WalkStatus::Continue)
    }
}

impl<'a, 'cb, W> NodeRenderer<'cb, W> for GraphLinkHtmlRenderer<'a, W>
where
    W: TextWrite + 'cb,
    'a: 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<Link>(), BoxRenderNode::new(self));
    }
}

struct GraphImageHtmlRenderer<'a, W: TextWrite> {
    prepared: &'a PreparedDocument,
    _phantom: std::marker::PhantomData<W>,
    state: Rc<RenderState>,
    format_options: html::Options,
}

impl<'a, W: TextWrite> GraphImageHtmlRenderer<'a, W> {
    fn new(prepared: &'a PreparedDocument, options: html::Options, state: Rc<RenderState>) -> Self {
        Self {
            prepared,
            _phantom: std::marker::PhantomData,
            state,
            format_options: options,
        }
    }
}

impl<'a, W: TextWrite> RenderNode<W> for GraphImageHtmlRenderer<'a, W> {
    fn render_node<'b>(
        &self,
        w: &mut W,
        source: &'b str,
        arena: &'b Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut renderer::Context,
    ) -> rushdown::Result<WalkStatus> {
        if entering {
            let image = as_kind_data!(arena, node_ref, Image);
            let doc_id = self.state.current_doc_id.get();
            let target = self
                .prepared
                .graph()
                .image_target(doc_id, node_ref)
                .ok_or_else(|| {
                    rushdown::Error::io(
                        format!(
                            "missing resolved image target for `{}` in {}",
                            image.destination().str(source),
                            self.prepared.graph().document(doc_id).path.display()
                        ),
                        None,
                    )
                })?
                .to_string();
            render_image_tag(
                w,
                &self.format_options,
                &ImageRenderData {
                    source,
                    arena,
                    node_ref,
                    image,
                    target: &target,
                },
            )?;
        }
        Ok(WalkStatus::SkipChildren)
    }
}

impl<'a, 'cb, W> NodeRenderer<'cb, W> for GraphImageHtmlRenderer<'a, W>
where
    W: TextWrite + 'cb,
    'a: 'cb,
{
    fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
        nrr.register_node_renderer_fn(TypeId::of::<Image>(), BoxRenderNode::new(self));
    }
}

fn format_specific_fenced_div_renderer<'cb, W>(
    profile: RenderProfile,
    labels: Rc<Labels>,
) -> impl RendererExtension<'cb, W>
where
    W: TextWrite + 'cb,
{
    RendererExtensionFn::new(move |renderer: &mut Renderer<'cb, W>| {
        renderer.add_node_renderer(
            move |reg: Rc<RefCell<ContextKeyRegistry>>| {
                let skip_heading_key = reg
                    .borrow_mut()
                    .get_or_create::<NodeRefValue>(SKIP_ADMONITION_HEADING);
                SharedFormatFencedDivHtmlRenderer::with_options(
                    skip_heading_key,
                    false,
                    profile.clone(),
                    labels.clone(),
                )
            },
            rushdown::renderer::NoRendererOptions,
        );
    })
}

fn graph_html_renderer_extension<'cb, W>(
    prepared: &'cb PreparedDocument,
    state: Rc<RenderState>,
    footnotes: FootnotePlan,
    footnote_bodies: Rc<RefCell<Vec<Option<String>>>>,
) -> impl RendererExtension<'cb, W>
where
    W: TextWrite + 'cb,
{
    RendererExtensionFn::new(move |renderer: &mut Renderer<'cb, W>| {
        let heading_state = state.clone();
        renderer.add_node_renderer(
            move |reg: Rc<RefCell<ContextKeyRegistry>>| {
                let skip_heading_key = reg
                    .borrow_mut()
                    .get_or_create::<NodeRefValue>(SKIP_ADMONITION_HEADING);
                SharedHeadingHtmlRenderer::new(skip_heading_key, heading_state.clone())
            },
            rushdown::renderer::NoRendererOptions,
        );
        let link_state = state.clone();
        renderer.add_node_renderer(
            move |options: html::Options| {
                GraphLinkHtmlRenderer::new(prepared, options, link_state.clone())
            },
            rushdown::renderer::NoRendererOptions,
        );
        let image_state = state.clone();
        renderer.add_node_renderer(
            move |options: html::Options| {
                GraphImageHtmlRenderer::new(prepared, options, image_state.clone())
            },
            rushdown::renderer::NoRendererOptions,
        );
        let ref_state = state.clone();
        let ref_footnotes = footnotes.clone();
        renderer.add_node_renderer(
            move || {
                GraphFootnoteReferenceHtmlRenderer::new(
                    ref_state.clone(),
                    ref_footnotes.clone(),
                    footnote_bodies.clone(),
                )
            },
            rushdown::renderer::NoRendererOptions,
        );
        renderer.add_node_renderer(
            || SuppressFootnoteDefinitionRenderer,
            rushdown::renderer::NoRendererOptions,
        );
        renderer.add_node_renderer(
            TableWrapHtmlRenderer::new,
            rushdown::renderer::NoRendererOptions,
        );
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditional::EffectiveFormat;

    /// Renders `source` as the root file of a new project.
    fn render(source: &str, footnotes: FootnoteHtml) -> RenderedBody {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("index.md"), source).unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (prepared, _) = crate::graph::prepare_quietly(
            &crate::debug::DebugDumper::new(false),
            &root,
            &root.join("index.md"),
            crate::graph::PrepareOptions::default(),
        )
        .unwrap();
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Html, &Default::default()).unwrap();
        let labels = crate::labels::english();
        let options = BodyOptions {
            profile: &profile,
            labels: &labels,
            diagrams: DiagramHtml::Caller,
            footnotes,
            extensions: Vec::new(),
        };
        render_body(&prepared, options).unwrap()
    }

    /// Gives the text of each `footnote-body` span of `html` that has no
    /// span inside.
    fn spans(html: &str) -> Vec<&str> {
        const OPEN: &str = "<span class=\"footnote-body\" hidden>";
        html.split(OPEN)
            .skip(1)
            .map(|part| &part[..part.find("</span>").unwrap()])
            .collect()
    }

    #[test]
    fn remove_id_attributes_removes_only_id_attributes() {
        assert_eq!(
            remove_id_attributes("<a href=\"u\" id=\"x\" class=\"c\">t</a>".into()),
            "<a href=\"u\" class=\"c\">t</a>"
        );
        assert_eq!(
            remove_id_attributes("<sup id=\"fnref:2\"><a href=\"#fn:2\">2</a></sup>".into()),
            "<sup><a href=\"#fn:2\">2</a></sup>"
        );
        assert_eq!(
            remove_id_attributes("<span ID=\"x\"></span>".into()),
            "<span></span>"
        );
        assert_eq!(
            remove_id_attributes("<img alt=\"a > b\" id=\"x\">".into()),
            "<img alt=\"a > b\">"
        );
        assert_eq!(
            remove_id_attributes("<a id='x' href=\"u\">t</a>".into()),
            "<a href=\"u\">t</a>"
        );
        assert_eq!(
            remove_id_attributes("<a title='a > b' id=\"z\">t</a>".into()),
            "<a title='a > b'>t</a>"
        );
        assert_eq!(
            remove_id_attributes("<a title=\"it's\" id='z'>t</a>".into()),
            "<a title=\"it's\">t</a>"
        );
        for kept in [
            "<span data-id=\"x\" grid=\"1\">s</span>",
            "a id=&quot;x&quot; b",
            "a id=\"x\" b",
            "<a title=\"t id=&quot;x&quot;\" href=\"u\">t</a>",
            "<img alt=\"a > b\" src=\"u\">",
            "<a title='say \"hi\" id=\"z\" ok' href=\"u\">t</a>",
            "<a id=x>t</a>",
        ] {
            assert_eq!(remove_id_attributes(kept.into()), kept);
        }
    }

    #[test]
    fn remove_id_attributes_gives_the_same_string_without_ids() {
        let html = String::from("<a href=\"u\">t</a>");
        let buffer = html.as_ptr();
        let kept = remove_id_attributes(html);
        assert_eq!(kept.as_ptr(), buffer);
    }

    #[test]
    fn nested_footnote_reference_is_only_its_sup() {
        let body = render(
            "Text[^a].\n\n[^a]: See[^b].\n\n[^b]: Inner.\n",
            FootnoteHtml::EndnotesWithInlineBodies,
        );
        assert_eq!(
            spans(&body.html),
            ["See<sup><a href=\"#fn:2\" class=\"footnote-ref\" role=\"doc-noteref\">2</a></sup>."]
        );
        let page = format!("{}{}", body.html, body.footnotes);
        assert_eq!(page.matches("id=\"fnref:2\"").count(), 1, "{page}");
        assert!(
            !body.footnotes.contains("footnote-body"),
            "{}",
            body.footnotes
        );
    }

    #[test]
    fn self_referencing_footnote_renders_once() {
        let body = render(
            "Text[^a].\n\n[^a]: See[^a].\n",
            FootnoteHtml::EndnotesWithInlineBodies,
        );
        assert_eq!(
            spans(&body.html),
            ["See<sup><a href=\"#fn:1\" class=\"footnote-ref\" role=\"doc-noteref\">1</a></sup>."]
        );
    }

    #[test]
    fn link_reference_definition_in_a_footnote_is_ignored() {
        let body = render(
            "Text[^a].\n\n[^a]: See [r].\n\n    [r]: https://example.com/\n",
            FootnoteHtml::EndnotesWithInlineBodies,
        );
        assert_eq!(
            spans(&body.html),
            ["See <a href=\"https://example.com/\">r</a>."]
        );
    }

    #[test]
    fn empty_footnote_definition_has_no_inline_body() {
        let body = render(
            "Text[^e].\n\n[^e]:\n",
            FootnoteHtml::EndnotesWithInlineBodies,
        );
        assert!(body.html.contains("href=\"#fn:1\""), "{}", body.html);
        assert!(spans(&body.html).is_empty(), "{}", body.html);
    }

    #[test]
    fn inline_body_ids_stay_only_in_the_footnote_list() {
        let source = "Text[^a].\n\n[^a]: A [s]{#sp} and [l](#sp){#lnk}.\n";
        let body = render(source, FootnoteHtml::EndnotesWithInlineBodies);
        let span = "<span class=\"footnote-body\" hidden>A <span>s</span> and \
                    <a href=\"#sp\">l</a>.</span>";
        assert!(body.html.contains(span), "{}", body.html);
        let page = format!("{}{}", body.html, body.footnotes);
        for id in ["id=\"sp\"", "id=\"lnk\""] {
            assert_eq!(page.matches(id).count(), 1, "{page}");
            assert!(body.footnotes.contains(id), "{}", body.footnotes);
        }
    }
}
