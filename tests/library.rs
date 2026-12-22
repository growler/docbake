//! Tests of the public library API. Each test uses only `docbake::` paths for
//! docbake items.

use docbake::rushdown::ast::{walk, Arena, KindData, NodeRef, WalkStatus};
use docbake::rushdown::parser::ParseOptions;

fn parse(source: &str) -> (Arena, NodeRef) {
    docbake::markdown::markdown_parser().parse(source, ParseOptions::default())
}

/// Gives the nodes under `root`, in source order, for which `pred` is true.
fn find(arena: &Arena, root: NodeRef, pred: impl Fn(&Arena, NodeRef) -> bool) -> Vec<NodeRef> {
    let mut found = Vec::new();
    walk(arena, root, &mut |arena: &Arena,
                            node_ref: NodeRef,
                            entering: bool|
     -> std::io::Result<WalkStatus> {
        if entering && pred(arena, node_ref) {
            found.push(node_ref);
        }
        Ok(WalkStatus::Continue)
    })
    .unwrap();
    found
}

fn is_heading(arena: &Arena, node_ref: NodeRef) -> bool {
    matches!(arena[node_ref].kind_data(), KindData::Heading(_))
}

#[test]
fn parser_gives_the_nodes_of_the_reexported_plugins() {
    let source = "---\ntitle: T\n---\n\nText[^1] and {link}.\n\nTerm\n: Definition\n\n\
                  :::note\nInside\n:::\n\n[^1]: Footnote.\n";
    let (arena, root) = parse(source);
    let count = |pred: fn(&Arena, NodeRef) -> bool| find(&arena, root, pred).len();
    assert_eq!(
        count(|a, n| docbake::rushdown::matches_extension_kind!(
            a,
            n,
            docbake::rushdown_meta::MetaBlock
        )),
        1
    );
    assert_eq!(
        count(|a, n| docbake::rushdown::matches_extension_kind!(
            a,
            n,
            docbake::rushdown_footnote::FootnoteDefinition
        )),
        1
    );
    assert_eq!(
        count(|a, n| docbake::rushdown::matches_extension_kind!(
            a,
            n,
            docbake::rushdown_definition_list::DefinitionList
        )),
        1
    );
    assert_eq!(
        count(|a, n| docbake::rushdown::matches_extension_kind!(
            a,
            n,
            docbake::rushdown_fenced_div::FencedDiv
        )),
        1
    );
    let _ = docbake::rushdown_link_attribute::link_attribute_parser_extension;
}

#[test]
fn debug_dumper_with_no_output() {
    let dumper = docbake::debug::DebugDumper::new(false);
    let copy = dumper.clone();
    assert!(format!("{copy:?}").contains("false"));
}

#[test]
fn split_front_matter_gives_the_front_matter_and_the_body() {
    use docbake::markdown::split_front_matter;

    let (front, body) = split_front_matter("---\na: 1\n---\nText\n");
    assert_eq!(front.as_deref(), Some("---\na: 1\n---\n"));
    assert_eq!(body, "Text\n");
    assert_eq!(split_front_matter("Text\n"), (None, "Text\n"));
}

#[test]
fn heading_text_gives_the_plain_text() {
    let source = "# Hello *big* world\n";
    let (arena, root) = parse(source);
    let heading = find(&arena, root, is_heading)[0];
    assert_eq!(
        docbake::markdown::heading_text(&arena, heading, source),
        "Hello big world"
    );
}

#[test]
fn detect_caption_prefix_finds_the_kind_and_the_offset() {
    use docbake::markdown::{detect_caption_prefix, CaptionKind};

    assert_eq!(
        detect_caption_prefix("Table: Values"),
        Some((CaptionKind::Table, 7))
    );
    assert_eq!(
        detect_caption_prefix("Figure:Plan"),
        Some((CaptionKind::Figure, 7))
    );
    assert_eq!(detect_caption_prefix("Text"), None);
}

#[test]
fn mermaid_code_block_is_a_diagram_node() {
    use docbake::markdown::{Diagram, DiagramType};

    let source = "```mermaid\ngraph TD\n  A --> B\n```\n";
    let (arena, root) = parse(source);
    let nodes = find(&arena, root, |a, n| {
        docbake::rushdown::matches_extension_kind!(a, n, Diagram)
    });
    assert_eq!(nodes.len(), 1);
    let diagram = docbake::rushdown::as_extension_data!(arena, nodes[0], Diagram);
    assert_eq!(diagram.diagram_type(), DiagramType::Mermaid);
    let value: String = diagram
        .value()
        .iter(source)
        .map(|line| line.to_string())
        .collect();
    assert_eq!(value, "graph TD\n  A --> B\n");
    assert_eq!(diagram.destination(), None);
    assert_eq!(diagram.drawio_page(), None);
}

#[test]
fn diagram_type_for_path_reads_the_extension() {
    use docbake::markdown::{diagram_type_for_path, DiagramType};

    assert_eq!(
        diagram_type_for_path("a.drawio#2"),
        Some(DiagramType::DrawIo)
    );
    assert_eq!(diagram_type_for_path("b.mmd"), Some(DiagramType::Mermaid));
    assert_eq!(diagram_type_for_path("a.png"), None);
}

#[test]
fn admonition_title_heading_and_type() {
    use docbake::markdown::{admonition_type, is_admonition_title_heading};

    let source = "# Top\n\n:::warning\n## Title\n\nText\n:::\n";
    let (arena, root) = parse(source);
    let headings = find(&arena, root, is_heading);
    assert_eq!(headings.len(), 2);
    assert!(!is_admonition_title_heading(&arena, headings[0], source));
    assert!(is_admonition_title_heading(&arena, headings[1], source));
    assert_eq!(admonition_type("x warning"), Some("warning"));
    assert_eq!(admonition_type("x y"), None);
}

#[test]
fn render_profile_and_node_visibility() {
    use docbake::conditional::{node_is_visible, EffectiveFormat, RenderProfile};

    let mut metadata = serde_json::Map::new();
    metadata.insert("variants".to_string(), serde_json::json!(["a"]));
    let html = RenderProfile::from_metadata(EffectiveFormat::Html, &metadata).unwrap();
    assert_eq!(html.format, EffectiveFormat::Html);
    assert_eq!(html.variants.iter().collect::<Vec<_>>(), ["a"]);
    let pdf = RenderProfile::from_metadata(EffectiveFormat::Pdf, &metadata).unwrap();

    let source = ":::{if-format=\"pdf\"}\nOnly PDF\n:::\n\nAlways\n";
    let (arena, root) = parse(source);
    let div = find(&arena, root, |a, n| {
        docbake::rushdown::matches_extension_kind!(a, n, docbake::rushdown_fenced_div::FencedDiv)
    })[0];
    assert!(!node_is_visible(&arena, div, source, &html).unwrap());
    assert!(node_is_visible(&arena, div, source, &pdf).unwrap());
    let paragraph = arena[root].last_child().unwrap();
    assert!(node_is_visible(&arena, paragraph, source, &html).unwrap());
}

#[test]
fn english_labels_and_admonition_titles() {
    let labels = docbake::labels::english();
    assert_eq!(labels.note, "Note");
    assert_eq!(labels.admonition("warning"), "Warning");
    assert_eq!(labels.admonition("unknown"), "Note");
}

#[test]
fn labels_resolve_uses_the_theme_file_first() {
    use docbake::labels::{parse, resolve, LabelsFile};

    let default: LabelsFile = parse(
        "en:\n  note: Note\n  warning: Warning\n  important: Important\n  caution: Caution\n  \
         tip: Tip\n  related: Related\n  table: Table\n  figure: Figure\n  listing: Listing\n  \
         caption_separator: \". \"\n  contents: Contents\n  version: Version\n  \
         on_this_page: On this page\n  previous: Previous\n  next: Next\n  search: Search\n  \
         no_results: No results\n",
    )
    .unwrap();
    let theme = parse("de:\n  note: Hinweis\n").unwrap();

    let (labels, found) = resolve("de-DE", Some(&theme), &default).unwrap();
    assert!(found);
    assert_eq!(labels.note, "Hinweis");
    assert_eq!(labels.warning, "Warning");

    let (labels, found) = resolve("zz", Some(&theme), &default).unwrap();
    assert!(!found);
    assert_eq!(labels.note, "Note");

    assert!(parse("en:\n  unknown_key: Text\n").is_err());
}

const FMT_INPUT: &str = "# Title   \n\n\n\nThis paragraph has many words, and its first line is much longer than the line width of the formatter.\n";

const FMT_OUTPUT: &str = "# Title\n\nThis paragraph has many words, and its first line is much longer than the line\nwidth of the formatter.\n";

#[test]
fn format_markdown_gives_the_formatted_text() {
    let formatted = docbake::fmt::format_markdown(FMT_INPUT).unwrap();
    assert_eq!(formatted.text, FMT_OUTPUT);
    assert!(formatted.not_formatted.is_empty());
    assert_eq!(formatted.output_line(5), 3);
}

#[test]
fn format_markdown_reports_a_block_that_it_does_not_format() {
    use docbake::fmt::{format_markdown, NotFormatted};

    let input = format!("- -\t{}\n", ["word"; 20].join(" "));
    let formatted = format_markdown(&input).unwrap();
    assert_eq!(formatted.text, input);
    let blocks: &[NotFormatted] = &formatted.not_formatted;
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].line, 1);
    assert!(!blocks[0].reason.is_empty());
}

#[cfg(feature = "cli")]
#[test]
fn format_markdown_equals_the_fmt_command() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("index.md");
    let input = format!("{FMT_INPUT}\nTable: Orphan\n\nText\n");
    std::fs::write(&file, &input).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_docbake"))
        .arg("fmt")
        .arg(&file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("caption paragraph has no adjacent captionable block"),
        "{stderr}"
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert_eq!(written, docbake::fmt::format_markdown(&input).unwrap().text);
}

#[test]
fn structure_reports_a_changed_heading_level() {
    use docbake::structure::{structure, FileText, Severity};

    let source = FileText {
        path: "en.md",
        text: "# A\n\nText\n",
    };
    let target = FileText {
        path: "ru.md",
        text: "## A\n\nText\n",
    };
    let findings = structure(source, target);
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.file, "ru.md");
    assert_eq!(finding.line, 1);
    assert!(!finding.message.is_empty());
    assert!(finding.to_string().starts_with("ru.md:1: "));
    let _ = &finding.text;

    assert!(structure(source, source).is_empty());
}

/// Writes `files` (path, text) into a new directory and gives the directory
/// and its canonical path.
fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::TempDir::new().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let root = dir.path().canonicalize().unwrap();
    (dir, root)
}

/// Gives the visible nodes of `prepared` for HTML output: the document ID,
/// the node, and the heading shift.
fn visible_nodes(prepared: &docbake::graph::PreparedDocument) -> Vec<(usize, NodeRef, usize)> {
    use docbake::conditional::{EffectiveFormat, RenderProfile};

    let profile = RenderProfile::from_metadata(EffectiveFormat::Html, &Default::default()).unwrap();
    prepared
        .graph()
        .rendered_nodes_preorder_visible(&profile)
        .unwrap()
}

/// Gives the resolved targets of the visible images of `prepared`.
fn image_targets(prepared: &docbake::graph::PreparedDocument) -> Vec<String> {
    let graph = prepared.graph();
    visible_nodes(prepared)
        .into_iter()
        .filter_map(|(doc_id, node_ref, _)| graph.image_target(doc_id, node_ref))
        .map(str::to_string)
        .collect()
}

#[test]
fn asset_prefix_is_put_before_the_base_relative_asset_path() {
    use docbake::graph::{prepare_quietly, PrepareOptions, ASSET_DIR};

    let (_dir, root) = project(&[
        (
            "index.md",
            "# Title\n\n![Cat](img/cat.png)\n\n:::include\n# [Part](sub/part.md)\n:::\n",
        ),
        ("img/cat.png", "png"),
        ("sub/part.md", "# Part\n\n![x](pic.png)\n"),
        ("sub/pic.png", "png"),
    ]);
    let dumper = docbake::debug::DebugDumper::new(false);
    let index = root.join("index.md");

    let (prepared, diagnostics) =
        prepare_quietly(&dumper, &root, &index, PrepareOptions::default()).unwrap();
    assert!(diagnostics.is_empty());
    assert_eq!(ASSET_DIR, "static");
    assert_eq!(
        image_targets(&prepared),
        ["static/img/cat.png", "static/sub/pic.png"]
    );

    let options = PrepareOptions {
        asset_prefix: String::new(),
        ..PrepareOptions::default()
    };
    let (prepared, _) = prepare_quietly(&dumper, &root, &index, options).unwrap();
    assert_eq!(image_targets(&prepared), ["img/cat.png", "sub/pic.png"]);
}

#[test]
fn broken_link_gives_a_link_diagnostic() {
    let (_dir, root) = project(&[("index.md", "# Title\n\nSee [the part](part.md).\n")]);
    let (_, diagnostics) = docbake::graph::prepare_quietly(
        &docbake::debug::DebugDumper::new(false),
        &root,
        &root.join("index.md"),
        docbake::graph::PrepareOptions::default(),
    )
    .unwrap();
    assert_eq!(diagnostics.len(), 1);
    let diagnostic: &docbake::graph::LinkDiagnostic = &diagnostics[0];
    assert_eq!(diagnostic.file, root.join("index.md"));
    assert_eq!(diagnostic.line, 3);
    assert_eq!(diagnostic.target, "part.md");
    assert_eq!(diagnostic.link_text, "the part");
    assert!(!diagnostic.by_title);
}

/// Gives `true` in the child process: the caller then runs the test body.
/// In the parent process, runs the test `name` in a child process, checks
/// that it passes and writes nothing to stderr, and gives `false`.
fn in_quiet_child(name: &str) -> bool {
    const CHILD: &str = "DOCBAKE_LIBRARY_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("test result: ok. 1 passed;"),
        "{output:?}"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    false
}

#[test]
fn prepare_quietly_prints_nothing_for_a_broken_link() {
    if !in_quiet_child("prepare_quietly_prints_nothing_for_a_broken_link") {
        return;
    }
    let (_dir, root) = project(&[("index.md", "[x](missing.md)\n")]);
    let (_, diagnostics) = docbake::graph::prepare_quietly(
        &docbake::debug::DebugDumper::new(false),
        &root,
        &root.join("index.md"),
        docbake::graph::PrepareOptions::default(),
    )
    .unwrap();
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn diagram_image_gives_the_alt_text() {
    use docbake::markdown::Diagram;

    let (_dir, root) = project(&[
        (
            "index.md",
            "![Flow of *data*](flow.puml)\n\n![](flow.puml)\n\n![a \\* b &amp; c](flow.puml)\n",
        ),
        ("flow.puml", "@startuml\nA -> B\n@enduml\n"),
    ]);
    let (prepared, _) = docbake::graph::prepare_quietly(
        &docbake::debug::DebugDumper::new(false),
        &root,
        &root.join("index.md"),
        docbake::graph::PrepareOptions::default(),
    )
    .unwrap();
    let graph = prepared.graph();
    let alts: Vec<Option<&str>> = visible_nodes(&prepared)
        .into_iter()
        .map(|(doc_id, node_ref, _)| (&graph.document(doc_id).arena, node_ref))
        .filter(|&(arena, node_ref)| {
            docbake::rushdown::matches_extension_kind!(arena, node_ref, Diagram)
        })
        .map(|(arena, node_ref)| {
            docbake::rushdown::as_extension_data!(arena, node_ref, Diagram).alt()
        })
        .collect();
    assert_eq!(alts, [Some("Flow of data"), None, Some("a * b & c")]);
}

#[test]
fn footnote_definitions_of_a_document() {
    let source = "Text[^a].\n\n[^a]: Body.\n";
    let (arena, root) = parse(source);
    let definitions = docbake::graph::collect_footnote_definitions(
        &arena,
        root,
        source,
        std::path::Path::new("index.md"),
    )
    .unwrap();
    let entry: &docbake::graph::FootnoteDefinitionEntry = &definitions["a"];
    assert!(docbake::rushdown::matches_extension_kind!(
        arena,
        entry.node_ref,
        docbake::rushdown_footnote::FootnoteDefinition
    ));

    let (_dir, dir) = project(&[("index.md", source)]);
    let (prepared, _) = docbake::graph::prepare_quietly(
        &docbake::debug::DebugDumper::new(false),
        &dir,
        &dir.join("index.md"),
        docbake::graph::PrepareOptions::default(),
    )
    .unwrap();
    let doc_id = visible_nodes(&prepared)[0].0;
    let doc: &docbake::graph::DocumentOccurrence = prepared.graph().document(doc_id);
    assert_eq!(doc.id, doc_id);
    assert_eq!(doc.path, dir.join("index.md"));
    assert_eq!(doc.source, source);
    assert!(doc.metadata.is_empty());
    assert!(doc.footnote_definitions.contains_key("a"));
}

/// Prepares `index.md` of `root` and gives the document.
fn prepare(root: &std::path::Path) -> docbake::graph::PreparedDocument {
    docbake::graph::prepare_quietly(
        &docbake::debug::DebugDumper::new(false),
        root,
        &root.join("index.md"),
        docbake::graph::PrepareOptions::default(),
    )
    .unwrap()
    .0
}

/// Renders the body of `prepared` for HTML output with the English labels
/// and endnotes.
fn render_body<'r>(
    prepared: &'r docbake::graph::PreparedDocument,
    diagrams: docbake::html::DiagramHtml<'_>,
    extensions: Vec<docbake::html::BodyExtension<'r>>,
) -> docbake::html::RenderedBody {
    render_body_with(
        prepared,
        diagrams,
        docbake::html::FootnoteHtml::Endnotes,
        extensions,
    )
}

/// Renders the body of `prepared` for HTML output with the English labels.
fn render_body_with<'r>(
    prepared: &'r docbake::graph::PreparedDocument,
    diagrams: docbake::html::DiagramHtml<'_>,
    footnotes: docbake::html::FootnoteHtml,
    extensions: Vec<docbake::html::BodyExtension<'r>>,
) -> docbake::html::RenderedBody {
    use docbake::conditional::{EffectiveFormat, RenderProfile};

    let profile = RenderProfile::from_metadata(EffectiveFormat::Html, &Default::default()).unwrap();
    let labels = docbake::labels::english();
    let options = docbake::html::BodyOptions {
        profile: &profile,
        labels: &labels,
        diagrams,
        footnotes,
        extensions,
    };
    docbake::html::render_body(prepared, options).unwrap()
}

/// An image renderer of a caller: the docbake `<img>` tag in a `<figure>`.
struct CallerImageRenderer<'a> {
    prepared: &'a docbake::graph::PreparedDocument,
    state: std::rc::Rc<docbake::html::RenderState>,
}

impl<W: docbake::rushdown::renderer::TextWrite> docbake::rushdown::renderer::RenderNode<W>
    for CallerImageRenderer<'_>
{
    fn render_node<'b>(
        &self,
        w: &mut W,
        source: &'b str,
        arena: &'b Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut docbake::rushdown::renderer::Context,
    ) -> docbake::rushdown::Result<WalkStatus> {
        if entering {
            let target = self
                .prepared
                .graph()
                .image_target(self.state.current_doc_id(), node_ref)
                .unwrap();
            w.write_str("<figure class=\"caller\">")?;
            docbake::html::render_image_tag(
                w,
                &docbake::rushdown::renderer::html::Options::default(),
                &docbake::html::ImageRenderData {
                    source,
                    arena,
                    node_ref,
                    image: docbake::rushdown::as_kind_data!(arena, node_ref, Image),
                    target,
                },
            )?;
            w.write_str("</figure>")?;
        }
        Ok(WalkStatus::SkipChildren)
    }
}

impl<'a, 'cb, W> docbake::rushdown::renderer::NodeRenderer<'cb, W> for CallerImageRenderer<'a>
where
    W: docbake::rushdown::renderer::TextWrite + 'cb,
    'a: 'cb,
{
    fn register_node_renderer_fn(
        self,
        nrr: &mut impl docbake::rushdown::renderer::NodeRendererRegistry<'cb, W>,
    ) {
        nrr.register_node_renderer_fn(
            std::any::TypeId::of::<docbake::rushdown::ast::Image>(),
            docbake::rushdown::renderer::BoxRenderNode::new(self),
        );
    }
}

#[test]
fn caller_image_renderer_replaces_the_img_tag() {
    let (_dir, root) = project(&[
        ("index.md", "# Title\n\n![Cat](img/cat.png)\n"),
        ("img/cat.png", "png"),
    ]);
    let prepared = prepare(&root);
    let image: docbake::html::BodyExtension<'_> = Box::new(|renderer, state| {
        let state = state.clone();
        let prepared = &prepared;
        renderer.add_node_renderer(
            move || CallerImageRenderer {
                prepared,
                state: state.clone(),
            },
            docbake::rushdown::renderer::NoRendererOptions,
        );
    });

    let body = render_body(&prepared, docbake::html::DiagramHtml::Caller, vec![image]);
    assert!(
        body.html.contains(
            "<figure class=\"caller\"><img src=\"static/img/cat.png\" alt=\"Cat\"></figure>"
        ),
        "{}",
        body.html
    );
    assert_eq!(body.html.matches("<img").count(), 1, "{}", body.html);
}

/// A diagram renderer of a caller: it adds the type and the alt text of each
/// diagram to `seen` and writes `<div class="caller-diagram"></div>`.
struct CallerDiagramRenderer {
    seen: SeenDiagrams,
}

/// The type and the alt text of each diagram that a caller renderer got.
type SeenDiagrams =
    std::rc::Rc<std::cell::RefCell<Vec<(docbake::markdown::DiagramType, Option<String>)>>>;

impl<W: docbake::rushdown::renderer::TextWrite> docbake::rushdown::renderer::RenderNode<W>
    for CallerDiagramRenderer
{
    fn render_node<'b>(
        &self,
        w: &mut W,
        _source: &'b str,
        arena: &'b Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut docbake::rushdown::renderer::Context,
    ) -> docbake::rushdown::Result<WalkStatus> {
        use docbake::markdown::Diagram;

        if entering {
            let diagram = docbake::rushdown::as_extension_data!(arena, node_ref, Diagram);
            self.seen
                .borrow_mut()
                .push((diagram.diagram_type(), diagram.alt().map(str::to_string)));
            w.write_str("<div class=\"caller-diagram\"></div>")?;
        }
        Ok(WalkStatus::SkipChildren)
    }
}

impl<'cb, W> docbake::rushdown::renderer::NodeRenderer<'cb, W> for CallerDiagramRenderer
where
    W: docbake::rushdown::renderer::TextWrite + 'cb,
{
    fn register_node_renderer_fn(
        self,
        nrr: &mut impl docbake::rushdown::renderer::NodeRendererRegistry<'cb, W>,
    ) {
        nrr.register_node_renderer_fn(
            std::any::TypeId::of::<docbake::markdown::Diagram>(),
            docbake::rushdown::renderer::BoxRenderNode::new(self),
        );
    }
}

#[test]
fn caller_diagram_renderer_gets_each_diagram() {
    use docbake::markdown::DiagramType;

    let (_dir, root) = project(&[
        (
            "index.md",
            "# Title\n\n```mermaid\ngraph TD\n  Mermaidnode --> B\n```\n\n\
             ```plantuml\n@startuml\nPlantnode -> B\n@enduml\n```\n\n![Flow](flow.puml)\n",
        ),
        ("flow.puml", "@startuml\nFilenode -> B\n@enduml\n"),
    ]);
    let prepared = prepare(&root);
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let renderer_seen = seen.clone();
    let diagrams: docbake::html::BodyExtension<'_> = Box::new(move |renderer, _state| {
        renderer.add_node_renderer(
            move || CallerDiagramRenderer {
                seen: renderer_seen.clone(),
            },
            docbake::rushdown::renderer::NoRendererOptions,
        );
    });

    let body = render_body(
        &prepared,
        docbake::html::DiagramHtml::Caller,
        vec![diagrams],
    );
    assert_eq!(
        *seen.borrow(),
        [
            (DiagramType::Mermaid, None),
            (DiagramType::PlantUml, None),
            (DiagramType::PlantUml, Some("Flow".to_string())),
        ]
    );
    assert_eq!(
        body.html
            .matches("<div class=\"caller-diagram\"></div>")
            .count(),
        3,
        "{}",
        body.html
    );
    assert!(!body.has_mermaid);
    assert!(!body.html.contains("<script"), "{}", body.html);
    assert!(body.diagnostics.is_empty());

    let body = render_body(&prepared, docbake::html::DiagramHtml::Caller, Vec::new());
    for text in ["Mermaidnode", "Plantnode", "Filenode"] {
        assert!(!body.html.contains(text), "{}", body.html);
    }
    assert!(!body.has_mermaid);
    assert!(body.diagnostics.is_empty());
}

/// The source is invalid, so the render fails with or without `typst` on
/// PATH.
#[test]
fn render_body_prints_nothing_for_a_failed_diagram() {
    if !in_quiet_child("render_body_prints_nothing_for_a_failed_diagram") {
        return;
    }
    let (_dir, root) = project(&[("index.md", "# Title\n\n```typst\n#let x = (\n```\n")]);
    let prepared = prepare(&root);
    let cache = docbake::html::Cache::new(None, true).unwrap();
    let themes = docbake::html::DiagramThemes::default();
    let diagrams = docbake::html::DiagramHtml::Inline {
        cache: &cache,
        themes: &themes,
        dark_themes: None,
        mermaid: docbake::html::MermaidHtmlMode::default(),
    };

    let body = render_body(&prepared, diagrams, Vec::new());
    assert!(body.html.contains("typst-error"), "{}", body.html);
    assert_eq!(body.diagnostics.len(), 1, "{:?}", body.diagnostics);
    let diagnostic: &docbake::html::DiagramDiagnostic = &body.diagnostics[0];
    assert_eq!(diagnostic.file, root.join("index.md"));
    assert_eq!(diagnostic.line, 3);
    assert_eq!(
        diagnostic.diagram_type,
        docbake::markdown::DiagramType::Typst
    );
}

/// `mmdc` can be present or absent. Without the `cli` feature there is no
/// other Mermaid renderer.
#[test]
fn render_body_writes_mermaid_as_svg() {
    let (_dir, root) = project(&[(
        "index.md",
        "# Title\n\n```mermaid\ngraph LR\n  A --> B\n```\n",
    )]);
    let prepared = prepare(&root);
    let cache = docbake::html::Cache::new(None, true).unwrap();
    let themes = docbake::html::DiagramThemes::default();
    let diagrams = docbake::html::DiagramHtml::Inline {
        cache: &cache,
        themes: &themes,
        dark_themes: None,
        mermaid: docbake::html::MermaidHtmlMode::Svg,
    };

    let body = render_body(&prepared, diagrams, Vec::new());
    assert!(!body.has_mermaid);
    assert!(!body.html.contains("<script"), "{}", body.html);
    assert!(
        !body.html.contains("<pre class=\"mermaid\">"),
        "{}",
        body.html
    );
    match &body.diagnostics[..] {
        [] => assert!(body.html.contains("<svg"), "{}", body.html),
        [diagnostic] => {
            assert_eq!(
                diagnostic.diagram_type,
                docbake::markdown::DiagramType::Mermaid
            );
            assert!(body.html.contains("mermaid-error"), "{}", body.html);
        }
        more => panic!("{more:?}"),
    }
}

/// Writes a fake `mmdc` into `dir`. It adds a line to the file `starts`, and
/// `body` is the rest of the script, with the diagram source in `$src`.
#[cfg(unix)]
fn write_mmdc(dir: &std::path::Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join("mmdc");
    let starts = dir.join("starts");
    let script = format!(
        "#!/bin/sh\nsrc=$(/bin/cat)\necho x >>'{}'\n{body}\n",
        starts.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_file(starts);
}

/// The number of starts of the `mmdc` that [`write_mmdc`] wrote last.
#[cfg(unix)]
fn mmdc_starts(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("starts")).map_or(0, |text| text.lines().count())
}

#[cfg(unix)]
const MMDC_RENDERS: &str =
    "case $src in *darkMode*) echo '<svg id=\"x\">dark</svg>';; *) echo '<svg id=\"x\">light</svg>';; esac";
#[cfg(unix)]
const MMDC_FAILS_FOR_DARK: &str =
    "case $src in *darkMode*) echo 'bad colour' >&2; exit 1;; *) echo '<svg id=\"x\">light</svg>';; esac";

/// The dark copy comes only from `mmdc`: the built-in renderer ignores the
/// theme.
#[cfg(unix)]
#[test]
fn render_body_writes_a_dark_copy_only_from_mmdc() {
    if !in_quiet_child("render_body_writes_a_dark_copy_only_from_mmdc") {
        return;
    }
    let (_dir, root) = project(&[("index.md", "# Title\n\n```mermaid\ngraph LR\n  A\n```\n")]);
    let prepared = prepare(&root);
    // This process runs no other test.
    std::env::set_var("PATH", &root);
    let theme = |text: &str| docbake::html::DiagramThemes {
        mermaid: Some(text.to_string()),
        ..Default::default()
    };
    let (themes, dark_themes) = (
        theme("%%{init: {\"theme\": \"base\"}}%%"),
        theme("%%{init: {\"darkMode\": true}}%%"),
    );
    let render = |cache: &docbake::html::Cache| {
        let diagrams = docbake::html::DiagramHtml::Inline {
            cache,
            themes: &themes,
            dark_themes: Some(&dark_themes),
            mermaid: docbake::html::MermaidHtmlMode::Svg,
        };
        let body = render_body(&prepared, diagrams, Vec::new());
        let messages: Vec<String> = body.diagnostics.into_iter().map(|d| d.message).collect();
        (messages, body.html)
    };
    let no_cache = || docbake::html::Cache::new(None, true).unwrap();

    write_mmdc(&root, MMDC_RENDERS);
    let (messages, html) = render(&no_cache());
    assert!(messages.is_empty(), "{messages:?}");
    assert!(
        html.contains("<div class=\"diagram-light\"><svg id=\"light-x\">light</svg>"),
        "{html}"
    );
    assert!(
        html.contains("<div class=\"diagram-dark\"><svg id=\"dark-x\">dark</svg>"),
        "{html}"
    );
    assert_eq!(mmdc_starts(&root), 2);

    write_mmdc(&root, MMDC_FAILS_FOR_DARK);
    let cache = docbake::html::Cache::new(Some(root.join("cache")), false).unwrap();
    let (messages, html) = render(&cache);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].starts_with("dark variant: bad colour"),
        "{messages:?}"
    );
    assert!(html.contains("<svg id=\"x\">light</svg>"), "{html}");
    assert!(!html.contains("diagram-dark"), "{html}");
    assert_eq!(mmdc_starts(&root), 2);

    // The light copy comes from the cache, and there is no `mmdc`.
    std::fs::remove_file(root.join("mmdc")).unwrap();
    let (messages, html) = render(&cache);
    assert!(messages.is_empty(), "{messages:?}");
    assert!(html.contains("<svg id=\"x\">light</svg>"), "{html}");
    assert!(!html.contains("diagram-dark"), "{html}");

    write_mmdc(&root, "exit 1");
    let (messages, html) = render(&no_cache());
    // The built-in renderer makes the light copy.
    let failures = if cfg!(feature = "cli") { 0 } else { 1 };
    assert_eq!(messages.len(), failures, "{messages:?}");
    assert!(!html.contains("diagram-dark"), "{html}");
    assert_eq!(mmdc_starts(&root), 1);
}

/// `build` and `check -f html` start `mmdc` the same number of times and
/// count the same failures.
#[cfg(all(unix, feature = "cli"))]
#[test]
fn build_and_check_agree_on_mermaid_dark_copies() {
    let (_dir, root) = project(&[("index.md", "# Title\n\n```mermaid\ngraph LR\n  A\n```\n")]);
    for (mmdc, starts, success) in [
        (MMDC_RENDERS, 2, true),
        (MMDC_FAILS_FOR_DARK, 2, false),
        ("exit 1", 1, true),
    ] {
        for command in [
            ["build", "-f", "page", "-o", "out.html"].as_slice(),
            &["check", "-f", "html"],
        ] {
            write_mmdc(&root, mmdc);
            let output = std::process::Command::new(env!("CARGO_BIN_EXE_docbake"))
                .args(["--no-cache", "--theme-set", "diagram-variants=both"])
                .args(["--theme-set", "mermaid=svg"])
                .args(command)
                .args(["-i", "index.md"])
                .current_dir(&root)
                .env("PATH", &root)
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.success(), success, "{command:?}: {stderr}");
            let failures = stderr.matches("dark variant: bad colour").count();
            assert_eq!(failures, usize::from(!success), "{command:?}: {stderr}");
            assert_eq!(mmdc_starts(&root), starts, "{command:?}: {mmdc}");
        }
    }
}

#[test]
fn footnote_list_is_in_the_footnotes_string() {
    let (_dir, root) = project(&[("index.md", "# Title\n\nText[^a].\n\n[^a]: Note body.\n")]);
    let prepared = prepare(&root);

    let body = render_body(&prepared, docbake::html::DiagramHtml::Caller, Vec::new());
    assert!(
        body.html.contains("class=\"footnote-ref\""),
        "{}",
        body.html
    );
    assert!(!body.html.contains("Note body."), "{}", body.html);
    assert!(
        body.footnotes
            .starts_with("<div class=\"footnotes\" role=\"doc-endnotes\">"),
        "{}",
        body.footnotes
    );
    assert!(body.footnotes.contains("Note body."), "{}", body.footnotes);
}

/// Renders `source` as `index.md` of a new project, with the inline
/// footnote bodies.
fn render_with_inline_bodies(source: &str) -> docbake::html::RenderedBody {
    let (_dir, root) = project(&[("index.md", source)]);
    let prepared = prepare(&root);
    render_body_with(
        &prepared,
        docbake::html::DiagramHtml::Caller,
        docbake::html::FootnoteHtml::EndnotesWithInlineBodies,
        Vec::new(),
    )
}

const FOOTNOTE_BODY: &str = "<span class=\"footnote-body\" hidden>";

/// Gives `html` without the `footnote-body` spans.
fn without_inline_bodies(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find(FOOTNOTE_BODY) {
        out.push_str(&rest[..start]);
        rest = &rest[start + FOOTNOTE_BODY.len()..];
        let mut depth = 1;
        while depth > 0 {
            let close = rest.find("</span>").unwrap();
            match rest[..close].find("<span") {
                Some(open) => {
                    depth += 1;
                    rest = &rest[open + "<span".len()..];
                }
                None => {
                    depth -= 1;
                    rest = &rest[close + "</span>".len()..];
                }
            }
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn inline_footnote_body_follows_the_reference() {
    let body = render_with_inline_bodies("# Title\n\nText[^a].\n\n[^a]: Note *body*.\n");
    let expected = "<sup id=\"fnref:1\"><a href=\"#fn:1\" class=\"footnote-ref\" \
                    role=\"doc-noteref\">1</a></sup><span class=\"footnote-body\" \
                    hidden>Note <em>body</em>.</span>";
    assert!(body.html.contains(expected), "{}", body.html);
    assert_eq!(body.html.matches(FOOTNOTE_BODY).count(), 1, "{}", body.html);
}

#[test]
fn inline_footnote_body_joins_paragraphs_with_br() {
    let body = render_with_inline_bodies("Text[^a].\n\n[^a]: First.\n\n    Second.\n");
    let expected = "<span class=\"footnote-body\" hidden>First.<br>Second.</span>";
    assert!(body.html.contains(expected), "{}", body.html);
}

#[test]
fn footnote_with_a_list_has_no_inline_body() {
    let body = render_with_inline_bodies("Text[^a].\n\n[^a]: Intro.\n\n    - item\n");
    assert!(body.html.contains("href=\"#fn:1\""), "{}", body.html);
    assert!(!body.html.contains("footnote-body"), "{}", body.html);
    assert!(body.footnotes.contains("<ul>"), "{}", body.footnotes);
}

#[test]
fn footnote_used_two_times_has_two_inline_bodies() {
    let body = render_with_inline_bodies("A[^a] B[^a].\n\n[^a]: Note.\n");
    for ref_index in [1, 2] {
        let expected = format!(
            "<sup id=\"fnref:{ref_index}\"><a href=\"#fn:1\" class=\"footnote-ref\" \
             role=\"doc-noteref\">1</a></sup><span class=\"footnote-body\" hidden>Note.</span>"
        );
        assert!(body.html.contains(&expected), "{}", body.html);
    }
    assert_eq!(body.html.matches(FOOTNOTE_BODY).count(), 2, "{}", body.html);
    assert_eq!(
        body.footnotes.matches("class=\"footnote-backref\"").count(),
        2,
        "{}",
        body.footnotes
    );
}

#[test]
fn inline_footnote_body_has_no_id_attributes() {
    let body = render_with_inline_bodies(
        "Text[^a].\n\n[^a]: A [s]{#sp}, []{#anc}, [l](#sp){#lnk}, and \
         ![i](https://example.com/i.png){#im}.\n",
    );
    let span_start = body.html.find(FOOTNOTE_BODY).unwrap();
    let span = &body.html[span_start..];
    assert!(span.contains("<span>s</span>"), "{span}");
    assert!(!span.contains(" id="), "{span}");
    for id in ["id=\"sp\"", "id=\"anc\"", "id=\"lnk\"", "id=\"im\""] {
        assert!(!body.html.contains(id), "{}", body.html);
        assert_eq!(body.footnotes.matches(id).count(), 1, "{}", body.footnotes);
    }
}

#[test]
fn nested_footnote_reference_in_an_inline_body_is_only_its_sup() {
    let body = render_with_inline_bodies("Text[^a].\n\n[^a]: See[^b].\n\n[^b]: Inner.\n");
    let expected = "<span class=\"footnote-body\" hidden>See<sup><a href=\"#fn:2\" \
                    class=\"footnote-ref\" role=\"doc-noteref\">2</a></sup>.</span>";
    assert!(body.html.contains(expected), "{}", body.html);
    assert_eq!(body.html.matches(FOOTNOTE_BODY).count(), 1, "{}", body.html);
    assert!(!body.html.contains("fnref:2"), "{}", body.html);
    assert!(!body.html.contains("Inner."), "{}", body.html);
    assert!(
        body.footnotes.contains("<sup id=\"fnref:2\">"),
        "{}",
        body.footnotes
    );
    assert!(
        !body.footnotes.contains("footnote-body"),
        "{}",
        body.footnotes
    );
}

#[test]
fn endnotes_output_does_not_change() {
    let (_dir, root) = project(&[("index.md", "Text[^a].\n\n[^a]: Note *body*.\n")]);
    let prepared = prepare(&root);
    let body = render_body(&prepared, docbake::html::DiagramHtml::Caller, Vec::new());
    assert_eq!(
        body.html,
        "<p>Text<sup id=\"fnref:1\"><a href=\"#fn:1\" class=\"footnote-ref\" \
         role=\"doc-noteref\">1</a></sup>.</p>\n"
    );

    let source = "Text[^a], [^b], [^c], [^a], and [^d].\n\n\
                  [^a]: First *one*.\n\n    Second [s]{#sp}.\n\n\
                  [^b]: Intro.\n\n    - item\n\n\
                  [^c]: See[^d].\n\n\
                  [^d]: [l](#sp){#lnk}.\n";
    let (_dir, root) = project(&[("index.md", source)]);
    let prepared = prepare(&root);
    let endnotes = render_body(&prepared, docbake::html::DiagramHtml::Caller, Vec::new());
    let inline = render_body_with(
        &prepared,
        docbake::html::DiagramHtml::Caller,
        docbake::html::FootnoteHtml::EndnotesWithInlineBodies,
        Vec::new(),
    );
    assert!(
        !endnotes.html.contains("footnote-body"),
        "{}",
        endnotes.html
    );
    assert_eq!(
        inline.html.matches(FOOTNOTE_BODY).count(),
        4,
        "{}",
        inline.html
    );
    assert_eq!(without_inline_bodies(&inline.html), endnotes.html);
    assert_eq!(inline.footnotes, endnotes.footnotes);
}

/// An image renderer of a caller: it adds the destination of each image to
/// `seen` and writes nothing.
struct CallerImageRecorder {
    seen: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl<W: docbake::rushdown::renderer::TextWrite> docbake::rushdown::renderer::RenderNode<W>
    for CallerImageRecorder
{
    fn render_node<'b>(
        &self,
        _w: &mut W,
        source: &'b str,
        arena: &'b Arena,
        node_ref: NodeRef,
        entering: bool,
        _ctx: &mut docbake::rushdown::renderer::Context,
    ) -> docbake::rushdown::Result<WalkStatus> {
        if entering {
            let image = docbake::rushdown::as_kind_data!(arena, node_ref, Image);
            self.seen
                .borrow_mut()
                .push(image.destination().str(source).to_string());
        }
        Ok(WalkStatus::SkipChildren)
    }
}

impl<'cb, W> docbake::rushdown::renderer::NodeRenderer<'cb, W> for CallerImageRecorder
where
    W: docbake::rushdown::renderer::TextWrite + 'cb,
{
    fn register_node_renderer_fn(
        self,
        nrr: &mut impl docbake::rushdown::renderer::NodeRendererRegistry<'cb, W>,
    ) {
        nrr.register_node_renderer_fn(
            std::any::TypeId::of::<docbake::rushdown::ast::Image>(),
            docbake::rushdown::renderer::BoxRenderNode::new(self),
        );
    }
}

#[test]
fn caller_renderer_gets_inline_bodies_only_of_footnotes_referenced_in_text() {
    let source = "Text[^a].\n\n[^a]: A ![a](https://example.com/a.png) sees[^b].\n\n\
                  [^b]: B ![b](https://example.com/b.png).\n";
    let (_dir, root) = project(&[("index.md", source)]);
    let prepared = prepare(&root);
    let render = |footnotes| {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let renderer_seen = seen.clone();
        let images: docbake::html::BodyExtension<'_> = Box::new(move |renderer, _state| {
            renderer.add_node_renderer(
                move || CallerImageRecorder {
                    seen: renderer_seen.clone(),
                },
                docbake::rushdown::renderer::NoRendererOptions,
            );
        });
        render_body_with(
            &prepared,
            docbake::html::DiagramHtml::Caller,
            footnotes,
            vec![images],
        );
        seen.take()
    };
    let a = "https://example.com/a.png";
    let b = "https://example.com/b.png";
    assert_eq!(render(docbake::html::FootnoteHtml::Endnotes), [a, b]);
    assert_eq!(
        render(docbake::html::FootnoteHtml::EndnotesWithInlineBodies),
        [a, a, b]
    );
}

#[test]
fn render_diagram_gives_an_error_for_a_format_that_the_tool_does_not_have() {
    use docbake::diagram::{render_diagram, DiagramFormat, DiagramRequest, DiagramVariant};
    let cache = docbake::cache::Cache::new(None, true).unwrap();
    let request = DiagramRequest {
        kind: docbake::diagram::DiagramType::D2,
        source: b"a -> b",
        source_path: None,
        drawio_page: None,
        theme: None,
        variant: DiagramVariant::Dark,
        format: DiagramFormat::Pdf,
        transparent: false,
    };
    let err = render_diagram(&cache, &request).unwrap_err();
    assert_eq!(
        err.to_string(),
        "docbake does not render D2 diagrams to Pdf"
    );
}
