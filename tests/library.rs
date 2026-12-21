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
