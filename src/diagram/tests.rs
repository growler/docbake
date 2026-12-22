use super::*;
use rushdown::matches_extension_kind;
use rushdown::parser;

fn test_parser() -> parser::Parser {
    parser::Parser::with_extensions(
        parser::Options {
            attributes: true,
            ..Default::default()
        },
        parser::gfm(parser::GfmOptions::default())
            .and(diagram_parser_extension(DiagramParserOptions::default())),
    )
}

fn parse(source: &str) -> (Arena, NodeRef) {
    let parser = test_parser();
    parser.parse(source, rushdown::parser::ParseOptions::default())
}

#[test]
fn mermaid_code_block_becomes_diagram_node() {
    let source = "```mermaid\ngraph LR\n  A --> B\n```\n";
    let (arena, doc_ref) = parse(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1, "expected one Diagram node");
    assert!(
        matches_extension_kind!(&arena, children[0], Diagram),
        "expected Diagram extension node"
    );

    let diagram = as_extension_data!(&arena, children[0], Diagram);
    assert_eq!(diagram.diagram_type(), DiagramType::Mermaid);
}

#[test]
fn plantuml_code_block_becomes_diagram_node() {
    let source = "```plantuml\n@startuml\nAlice -> Bob\n@enduml\n```\n";
    let (arena, doc_ref) = parse(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1, "expected one Diagram node");
    assert!(matches_extension_kind!(&arena, children[0], Diagram));

    let diagram = as_extension_data!(&arena, children[0], Diagram);
    assert_eq!(diagram.diagram_type(), DiagramType::PlantUml);
}

#[test]
fn non_diagram_code_block_unchanged() {
    let source = "```rust\nfn main() {}\n```\n";
    let (arena, doc_ref) = parse(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "rust code block should remain a CodeBlock"
    );
}

#[test]
fn disabled_mermaid_leaves_code_block() {
    let opts = DiagramParserOptions {
        mermaid_enabled: false,
        plantuml_enabled: true,
        typst_enabled: true,
        d2_enabled: true,
    };
    let parser = parser::Parser::with_extensions(
        parser::Options::default(),
        parser::gfm(parser::GfmOptions::default()).and(diagram_parser_extension(opts)),
    );
    let source = "```mermaid\ngraph LR\n```\n";
    let (arena, doc_ref) = parser.parse(source, rushdown::parser::ParseOptions::default());

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "mermaid code block should remain when mermaid is disabled"
    );
}

#[test]
fn disabled_plantuml_leaves_code_block() {
    let opts = DiagramParserOptions {
        mermaid_enabled: true,
        plantuml_enabled: false,
        typst_enabled: true,
        d2_enabled: true,
    };
    let parser = parser::Parser::with_extensions(
        parser::Options::default(),
        parser::gfm(parser::GfmOptions::default()).and(diagram_parser_extension(opts)),
    );
    let source = "```plantuml\n@startuml\nAlice -> Bob\n@enduml\n```\n";
    let (arena, doc_ref) = parser.parse(source, rushdown::parser::ParseOptions::default());

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "plantuml code block should remain when plantuml is disabled"
    );
}

#[test]
fn mermaid_builtin_rendering() {
    let svg = render_mermaid_svg("flowchart LR; A-->B-->C").unwrap();
    assert!(
        svg.contains("<svg"),
        "expected SVG output from mermaid-rs-renderer"
    );
}

#[test]
fn mermaid_typst_config_gives_svg_text_labels() {
    if which::which("mmdc").is_err() {
        eprintln!("skipping: mmdc not found");
        return;
    }
    let svg = render_mermaid_svg_auto(
        None,
        "flowchart LR\n  A[Alpha] --> B[Beta]\n",
        Some(MERMAID_TYPST_CONFIG),
        false,
    )
    .unwrap();
    assert!(
        !svg.contains("foreignObject"),
        "Typst does not draw foreignObject labels"
    );
    assert!(svg.contains("Alpha") && svg.contains("Beta"));
}

#[test]
fn typst_code_block_becomes_diagram_node() {
    let source = "```typst\n#rect(width: 50pt, height: 30pt)\n```\n";
    let (arena, doc_ref) = parse(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1, "expected one Diagram node");
    assert!(
        matches_extension_kind!(&arena, children[0], Diagram),
        "expected Diagram extension node"
    );

    let diagram = as_extension_data!(&arena, children[0], Diagram);
    assert_eq!(diagram.diagram_type(), DiagramType::Typst);
}

#[test]
fn disabled_typst_leaves_code_block() {
    let opts = DiagramParserOptions {
        mermaid_enabled: true,
        plantuml_enabled: true,
        typst_enabled: false,
        d2_enabled: true,
    };
    let parser = parser::Parser::with_extensions(
        parser::Options::default(),
        parser::gfm(parser::GfmOptions::default()).and(diagram_parser_extension(opts)),
    );
    let source = "```typst\n#rect(width: 50pt, height: 30pt)\n```\n";
    let (arena, doc_ref) = parser.parse(source, rushdown::parser::ParseOptions::default());

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "typst code block should remain when typst is disabled"
    );
}

#[test]
fn typst_svg_rendering() {
    // Skip if typst is not on PATH.
    if which::which("typst").is_err() {
        eprintln!("skipping typst_svg_rendering: typst not found on PATH");
        return;
    }
    let svg = render_typst_svg(None, "#rect(width: 50pt, height: 30pt, fill: blue)").unwrap();
    assert!(
        svg.contains("<svg"),
        "expected SVG output from typst compile"
    );
}

#[test]
fn diagram_type_for_path_detects_drawio() {
    assert_eq!(
        diagram_type_for_path("arch.drawio"),
        Some(DiagramType::DrawIo)
    );
    assert_eq!(
        diagram_type_for_path("arch.DRAWIO"),
        Some(DiagramType::DrawIo)
    );
}

#[test]
fn diagram_type_for_path_strips_fragment() {
    assert_eq!(
        diagram_type_for_path("arch.drawio#1"),
        Some(DiagramType::DrawIo)
    );
    assert_eq!(
        diagram_type_for_path("arch.drawio#42"),
        Some(DiagramType::DrawIo)
    );
    // Non-drawio with fragment should still work.
    assert_eq!(
        diagram_type_for_path("seq.puml#something"),
        Some(DiagramType::PlantUml)
    );
}

#[test]
fn drawio_page_extraction() {
    assert_eq!(drawio_page_from_dest("arch.drawio#1"), Some(1));
    assert_eq!(drawio_page_from_dest("arch.drawio#42"), Some(42));
    assert_eq!(drawio_page_from_dest("arch.drawio"), None);
    assert_eq!(drawio_page_from_dest("arch.drawio#"), None);
    assert_eq!(drawio_page_from_dest("arch.drawio#abc"), None);
}

#[test]
fn drawio_page_out_of_range_is_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("two.drawio");
    std::fs::write(
        &file,
        "<mxfile><diagram id=\"a\" name=\"A\">x</diagram>\
         <diagram id=\"b\" name=\"B\">y</diagram></mxfile>",
    )
    .unwrap();
    // The page check runs before the drawio binary starts.
    let missing = Some("/nonexistent/drawio");
    for page in [0, 3] {
        let err = render_drawio(missing, &file, Some(page), DrawioFormat::Svg, None, false)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(&format!("page {page} does not exist")),
            "page {page}: {err}"
        );
    }
    let err = render_drawio(missing, &file, Some(2), DrawioFormat::Svg, None, false)
        .unwrap_err()
        .to_string();
    assert!(!err.contains("does not exist"), "page 2: {err}");
}

#[test]
fn drawio_svg_rendering() {
    // Skip if drawio is not on PATH.
    if which::which("drawio").is_err() {
        eprintln!("skipping drawio_svg_rendering: drawio not found on PATH");
        return;
    }
    // Use the project's test asset.
    let asset = std::path::Path::new("doc/assets/Docbake High Level.drawio");
    if !asset.exists() {
        eprintln!("skipping drawio_svg_rendering: test asset not found");
        return;
    }
    let bytes = render_drawio(None, asset, Some(1), DrawioFormat::Svg, None, false).unwrap();
    let svg = String::from_utf8(bytes).expect("SVG output should be valid UTF-8");
    assert!(svg.contains("<svg"), "expected SVG output from drawio CLI");
}

#[test]
fn d2_code_block_becomes_diagram_node() {
    let source = "```d2\nx -> y: hello\n```\n";
    let (arena, doc_ref) = parse(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1, "expected one Diagram node");
    assert!(
        matches_extension_kind!(&arena, children[0], Diagram),
        "expected Diagram extension node"
    );

    let diagram = as_extension_data!(&arena, children[0], Diagram);
    assert_eq!(diagram.diagram_type(), DiagramType::D2);
}

#[test]
fn disabled_d2_leaves_code_block() {
    let opts = DiagramParserOptions {
        mermaid_enabled: true,
        plantuml_enabled: true,
        typst_enabled: true,
        d2_enabled: false,
    };
    let parser = parser::Parser::with_extensions(
        parser::Options::default(),
        parser::gfm(parser::GfmOptions::default()).and(diagram_parser_extension(opts)),
    );
    let source = "```d2\nx -> y: hello\n```\n";
    let (arena, doc_ref) = parser.parse(source, rushdown::parser::ParseOptions::default());

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "d2 code block should remain when d2 is disabled"
    );
}

#[test]
fn d2_svg_rendering() {
    // Skip if d2 is not on PATH.
    if which::which("d2").is_err() {
        eprintln!("skipping d2_svg_rendering: d2 not found on PATH");
        return;
    }
    let svg = render_d2_svg(None, "x -> y: hello world").unwrap();
    assert!(svg.contains("<svg"), "expected SVG output from d2 CLI");
}

#[test]
fn diagram_type_for_path_detects_d2() {
    assert_eq!(diagram_type_for_path("network.d2"), Some(DiagramType::D2));
    assert_eq!(diagram_type_for_path("network.D2"), Some(DiagramType::D2));
}

#[test]
fn diagram_type_for_language_detects_plantuml() {
    assert_eq!(
        diagram_type_for_language("plantuml"),
        Some(DiagramType::PlantUml)
    );
}

#[test]
fn diagram_type_for_language_detects_mermaid() {
    assert_eq!(
        diagram_type_for_language("mermaid"),
        Some(DiagramType::Mermaid)
    );
}

#[test]
fn diagram_type_for_language_detects_typst() {
    assert_eq!(diagram_type_for_language("typst"), Some(DiagramType::Typst));
}

#[test]
fn diagram_type_for_language_detects_d2() {
    assert_eq!(diagram_type_for_language("d2"), Some(DiagramType::D2));
}

#[test]
fn diagram_type_for_language_is_case_sensitive() {
    assert_eq!(diagram_type_for_language("Mermaid"), None);
    assert_eq!(diagram_type_for_language("PLANTUML"), None);
    assert_eq!(diagram_type_for_language("Typst"), None);
    assert_eq!(diagram_type_for_language("D2"), None);
}

#[test]
fn diagram_type_for_language_ignores_file_extensions() {
    assert_eq!(diagram_type_for_language("puml"), None);
    assert_eq!(diagram_type_for_language("mmd"), None);
    assert_eq!(diagram_type_for_language("typ"), None);
    assert_eq!(diagram_type_for_language("drawio"), None);
}

#[test]
fn diagram_type_for_language_ignores_other_languages() {
    assert_eq!(diagram_type_for_language("rust"), None);
    assert_eq!(diagram_type_for_language(""), None);
    assert_eq!(diagram_type_for_language("mermaid-js"), None);
}

#[test]
fn diagram_code_block_languages_lists_the_table() {
    let languages: Vec<&str> = diagram_code_block_languages().collect();
    assert_eq!(languages, ["mermaid", "plantuml", "typst", "d2"]);
    for language in languages {
        assert!(diagram_type_for_language(language).is_some(), "{language}");
    }
}

#[test]
fn diagram_code_block_language_reverses_the_table() {
    for language in diagram_code_block_languages() {
        let diagram_type = diagram_type_for_language(language).unwrap();
        assert_eq!(diagram_code_block_language(diagram_type), Some(language));
    }
    assert_eq!(diagram_code_block_language(DiagramType::DrawIo), None);
}

#[test]
fn diagram_type_for_language_agrees_with_parser() {
    let languages = [
        "mermaid", "plantuml", "typst", "d2", "Mermaid", "PLANTUML", "Typst", "D2", "puml", "mmd",
        "typ", "drawio", "rust",
    ];
    for language in languages {
        let source = format!("```{language}\nbody\n```\n");
        let (arena, doc_ref) = parse(&source);

        let children: Vec<_> = arena[doc_ref].children(&arena).collect();
        assert_eq!(children.len(), 1, "language {language:?}");
        match diagram_type_for_language(language) {
            Some(expected) => {
                assert!(
                    matches_extension_kind!(&arena, children[0], Diagram),
                    "language {language:?} should give a Diagram node"
                );
                let diagram = as_extension_data!(&arena, children[0], Diagram);
                assert_eq!(diagram.diagram_type(), expected, "language {language:?}");
            }
            None => assert!(
                matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
                "language {language:?} should stay a CodeBlock"
            ),
        }
    }
}

#[test]
fn diagram_type_for_language_agrees_with_parser_for_as_code() {
    assert_eq!(
        diagram_type_for_language("mermaid"),
        Some(DiagramType::Mermaid)
    );
    let source = "```mermaid {.as-code}\ngraph LR\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "mermaid block with .as-code should remain a CodeBlock"
    );
}

/// Parser that includes both the code-block attribute extension (priority
/// 50) and the diagram extension (priority 100), matching production order.
fn parse_with_attrs(source: &str) -> (Arena, NodeRef) {
    let parser = parser::Parser::with_extensions(
        parser::Options {
            attributes: true,
            ..Default::default()
        },
        parser::gfm(parser::GfmOptions::default())
            .and(crate::code_block_attribute::code_block_attribute_parser_extension())
            .and(diagram_parser_extension(DiagramParserOptions::default())),
    );
    parser.parse(source, rushdown::parser::ParseOptions::default())
}

#[test]
fn as_code_suppresses_mermaid_diagram() {
    let source = "```mermaid {.as-code}\ngraph LR\n  A --> B\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "mermaid block with .as-code should remain a CodeBlock, got {:?}",
        arena[children[0]].kind_data().kind_name()
    );
}

#[test]
fn as_code_suppresses_d2_diagram() {
    let source = "```d2 {.as-code}\nx -> y: hello\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "d2 block with .as-code should remain a CodeBlock"
    );
}

#[test]
fn as_code_with_multiple_classes() {
    let source = "```mermaid {.as-code .example}\ngraph LR\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "mermaid block with .as-code among multiple classes should remain a CodeBlock"
    );
}

#[test]
fn mermaid_without_as_code_still_becomes_diagram() {
    let source = "```mermaid {#my-diagram}\ngraph LR\n  A --> B\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches_extension_kind!(&arena, children[0], Diagram),
        "mermaid block without .as-code should become a Diagram"
    );
}

#[test]
fn as_code_suppresses_typst_diagram() {
    let source = "```typst {.as-code}\n#rect(width: 50pt)\n```\n";
    let (arena, doc_ref) = parse_with_attrs(source);

    let children: Vec<_> = arena[doc_ref].children(&arena).collect();
    assert_eq!(children.len(), 1);
    assert!(
        matches!(arena[children[0]].kind_data(), KindData::CodeBlock(_)),
        "typst block with .as-code should remain a CodeBlock"
    );
}

#[test]
fn plantuml_java_tool_options_appends_to_inherited_value() {
    assert_eq!(plantuml_java_tool_options(None), "-Djava.awt.headless=true");
    assert_eq!(
        plantuml_java_tool_options(Some("".into())),
        "-Djava.awt.headless=true"
    );
    assert_eq!(
        plantuml_java_tool_options(Some("-Xmx1g".into())),
        "-Xmx1g -Djava.awt.headless=true"
    );
}

#[test]
fn plantuml_error_drops_java_tool_options_notice() {
    let stderr = b"Picked up JAVA_TOOL_OPTIONS: -Djava.awt.headless=true\n\
                   Error line 2 in file: string\n";
    assert_eq!(plantuml_error(stderr), "Error line 2 in file: string");
}

/// Write a fake `plantuml` script that prints `$JAVA_TOOL_OPTIONS` on the
/// first line and each argv entry on its own line after it.  It reads all
/// of stdin first, so the source write never meets a closed pipe.
#[cfg(unix)]
fn fake_plantuml(dir: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("plantuml");
    fs::write(
        &path,
        "#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' \"$JAVA_TOOL_OPTIONS\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
fn assert_plantuml_headless(output: &[u8], format_arg: &str) {
    let text = String::from_utf8(output.to_vec()).unwrap();
    let mut lines = text.lines();
    let java_tool_options = lines.next().unwrap_or_default();
    let args: Vec<&str> = lines.collect();
    assert!(
        java_tool_options.ends_with("-Djava.awt.headless=true"),
        "expected JAVA_TOOL_OPTIONS to end with -Djava.awt.headless=true, got {java_tool_options:?}"
    );
    assert!(
        args.contains(&format_arg),
        "expected {format_arg} in plantuml args, got {args:?}"
    );
    assert!(
        args.contains(&"-p"),
        "expected -p in plantuml args, got {args:?}"
    );
    assert!(
        !args.contains(&"-Djava.awt.headless=true"),
        "expected no -Djava.awt.headless=true in plantuml args, got {args:?}"
    );
}

#[cfg(unix)]
#[test]
fn plantuml_svg_sets_headless_via_java_tool_options() {
    let dir = tempfile::tempdir().unwrap();
    let script = fake_plantuml(dir.path());
    let output = render_plantuml_svg(
        Some(script.to_str().unwrap()),
        b"@startuml\nA -> B\n@enduml\n",
    )
    .unwrap();
    assert_plantuml_headless(&output, "-tsvg");
}

#[cfg(unix)]
#[test]
fn plantuml_png_sets_headless_via_java_tool_options() {
    let dir = tempfile::tempdir().unwrap();
    let script = fake_plantuml(dir.path());
    let output = render_plantuml_png(
        Some(script.to_str().unwrap()),
        b"@startuml\nA -> B\n@enduml\n",
    )
    .unwrap();
    assert_plantuml_headless(&output, "-tpng");
}

/// The PlantUML child process gets the `JAVA_OPTS` value of the parent
/// process without a change.
#[cfg(unix)]
#[test]
fn plantuml_keeps_inherited_java_opts() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("plantuml");
    fs::write(
        &script,
        "#!/bin/sh\ncat >/dev/null\nprintf '%s' \"${JAVA_OPTS-<unset>}\"\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let expected = std::env::var("JAVA_OPTS").unwrap_or_else(|_| "<unset>".into());
    let src = b"@startuml\nA -> B\n@enduml\n";
    let cmd = Some(script.to_str().unwrap());
    let svg = render_plantuml_svg(cmd, src).unwrap();
    assert_eq!(String::from_utf8(svg).unwrap(), expected);
    let png = render_plantuml_png(cmd, src).unwrap();
    assert_eq!(String::from_utf8(png).unwrap(), expected);
}

#[test]
fn mermaid_script_runs_mermaid_explicitly_with_pinned_version() {
    let options = DiagramHtmlRendererOptions::default();
    options.state.has_mermaid_diagram.set(true);
    let mut out = String::new();
    write_mermaid_script(&mut out, &options).unwrap();

    assert!(
        out.contains("mermaid.initialize({ startOnLoad: false });"),
        "{out}"
    );
    assert!(
        out.contains("await mermaid.run({ querySelector: 'pre.mermaid' });"),
        "{out}"
    );
    assert!(
        !out.contains("@latest"),
        "Mermaid version must be pinned: {out}"
    );
    assert!(out.contains("/npm/mermaid@12.4.0/"), "{out}");
}

fn transform_in_dir(source: &str) -> (anyhow::Result<()>, Arena, NodeRef) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    fs::write(base.join("d.mmd"), "graph LR\n  A --> B\n").unwrap();
    let (mut arena, doc_ref) =
        crate::markdown::markdown_parser().parse(source, rushdown::parser::ParseOptions::default());
    let result = transform_diagram_images(&mut arena, doc_ref, source, &base, &base);
    (result, arena, doc_ref)
}

fn count_diagrams(arena: &Arena, node: NodeRef) -> usize {
    let own = usize::from(matches_extension_kind!(arena, node, Diagram));
    own + arena[node]
        .children(arena)
        .map(|c| count_diagrams(arena, c))
        .sum::<usize>()
}

#[test]
fn diagram_image_in_nested_blocks_becomes_diagram_node() {
    let source = "- ![x](d.mmd)\n\n:::note\n![y](d.mmd)\n:::\n";
    let (result, arena, doc_ref) = transform_in_dir(source);
    result.unwrap();
    assert_eq!(count_diagrams(&arena, doc_ref), 2);
}

#[test]
fn diagram_image_inline_in_text_is_an_error() {
    let (result, _, _) = transform_in_dir("See ![x](d.mmd) here.\n");
    let err = result.expect_err("inline diagram image");
    assert!(
        err.to_string()
            .contains("diagram image `d.mmd` must be the only content of its paragraph"),
        "{err}"
    );
}

/// Prepares the document graph of `index` in `root` and renders it to HTML
/// with the diagram renderer. As in the HTML build, each document that an
/// `:::include` block includes renders in place of the block, and
/// `current_doc_id` is the document of each rendered node.
fn render_graph_html(
    root: &Path,
    index: &Path,
    options: DiagramHtmlRendererOptions,
) -> (
    crate::graph::PreparedDocument,
    Rc<crate::html::RenderState>,
    String,
) {
    fn render_document(
        renderer: &rd_html::Renderer<'_, String>,
        html: &mut String,
        graph: &crate::graph::DocumentGraph,
        state: &crate::html::RenderState,
        doc_id: usize,
    ) {
        let doc = graph.document(doc_id);
        for child in doc.arena[doc.doc_ref].children(&doc.arena) {
            if let Some(entries) = graph.include_entries(doc_id, child) {
                for entry in entries {
                    render_document(renderer, html, graph, state, entry.doc_id);
                }
                continue;
            }
            state.current_doc_id.set(doc_id);
            renderer
                .render(
                    html,
                    &doc.source,
                    &doc.arena,
                    child,
                    renderer::RenderOptions::default(),
                )
                .unwrap();
        }
    }

    let (prepared, _) = crate::graph::prepare_quietly(
        &crate::debug::DebugDumper::new(false),
        root,
        index,
        crate::graph::PrepareOptions::default(),
    )
    .unwrap();
    let state = Rc::new(crate::html::RenderState::default());
    let renderer = rd_html::Renderer::with_extensions(
        rd_html::Options::default(),
        rushdown_fenced_div::fenced_div_html_renderer_extension(
            rushdown_fenced_div::FencedDivHtmlRendererOptions,
        )
        .and(diagram_html_renderer_extension(
            DiagramHtmlRendererOptions {
                state: state.clone(),
                ..options
            },
        )),
    );
    let mut html = String::new();
    let graph = prepared.graph();
    render_document(&renderer, &mut html, graph, &state, graph.root_id);
    (prepared, state, html)
}

/// The HTML renderer stores a PlantUML diagram that does not render in the
/// render state and prints nothing. The source is invalid, so the render
/// fails with or without `plantuml` on PATH.
#[test]
fn failed_plantuml_diagram_gives_one_diagnostic_with_the_warning_text() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let index = root.join("index.md");
    fs::write(
        &index,
        "# Title\n\nText.\n\n```plantuml\n@startuml\nthis is not { valid\n@enduml\n```\n",
    )
    .unwrap();
    take_failures();
    let (prepared, state, html) = render_graph_html(&root, &index, Default::default());
    let graph = prepared.graph();
    assert_eq!(take_failures(), 0, "the renderer counts no failure");

    let prefix = "<pre class=\"plantuml-error\">Error rendering PlantUML diagram: ";
    let start = html.find(prefix).expect(&html) + prefix.len();
    let end = start + html[start..].find("</pre>").expect(&html);
    let error = &html[start..end];

    let diagnostics = state.take_diagram_diagnostics(graph);
    assert_eq!(
        diagnostics,
        [DiagramDiagnostic {
            file: index,
            line: 5,
            diagram_type: DiagramType::PlantUml,
            message: diagnostics[0].message.clone(),
        }]
    );
    let message = &diagnostics[0].message;
    assert_eq!(error, crate::html::html_escape(message));
    assert_eq!(
        format!("warning: {}", diagnostics[0]),
        format!("warning: failed to render PlantUML diagram: {message}")
    );
    assert!(state.take_diagram_diagnostics(graph).is_empty());
}

/// The error text of a diagram can quote its source. The page has it as text,
/// and the diagnostic has it without a change.
#[test]
fn diagram_error_is_escaped_in_the_page() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let index = root.join("index.md");
    let src = "graph LR\n  <svg/onload=alert(1)> --> B\n";
    fs::write(&index, format!("# Title\n\n```mermaid\n{src}```\n")).unwrap();
    let cache = crate::cache::Cache::new(None, true).unwrap();
    let (prepared, state, html) = render_graph_html(
        &root,
        &index,
        DiagramHtmlRendererOptions {
            cache,
            mermaid: MermaidHtmlMode::Svg,
            ..Default::default()
        },
    );
    assert!(html.contains("<pre class=\"mermaid-error\">"), "{html}");
    assert!(!html.contains("<svg/onload"), "{html}");
    assert!(html.contains("&lt;svg/onload"), "{html}");
    let diagnostics = state.take_diagram_diagnostics(prepared.graph());
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0].message.contains("<svg/onload"),
        "{diagnostics:?}"
    );
}

/// A diagram that does not render in an included document gives the path of
/// that document and the line of the fence in it. The line count includes the
/// front matter.
#[test]
fn failed_diagram_in_included_document_gives_its_file_and_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let index = root.join("index.md");
    fs::write(
        &index,
        "# Title\n\n:::include\n# [Part](sub/part.md)\n:::\n",
    )
    .unwrap();
    let part = root.join("sub/part.md");
    fs::create_dir(root.join("sub")).unwrap();
    fs::write(
        &part,
        "---\ntitle: Part\n---\n\n# Part\n\n:::note\nText.\n\n\
         ```plantuml\n@startuml\nthis is not { valid\n@enduml\n```\n:::\n",
    )
    .unwrap();

    let (prepared, state, html) = render_graph_html(&root, &index, Default::default());

    assert!(html.contains("plantuml-error"), "{html}");
    let diagnostics = state.take_diagram_diagnostics(prepared.graph());
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].file, part);
    assert_eq!(diagnostics[0].line, 10);
    assert_eq!(diagnostics[0].diagram_type, DiagramType::PlantUml);
}

fn themes(text: &str) -> DiagramThemes {
    DiagramThemes {
        plantuml: Some(text.to_string()),
        mermaid: Some(text.to_string()),
        d2: Some(text.to_string()),
    }
}

/// Render `markdown` with light and dark themes. `stored` is the cached SVG
/// of each diagram source: kind, source, light SVG, dark SVG.
fn render_variants(
    markdown: &str,
    stored: &[(DiagramType, &str, &[u8], &[u8])],
    mermaid: MermaidHtmlMode,
) -> (Vec<DiagramDiagnostic>, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let index = root.join("index.md");
    fs::write(&index, markdown).unwrap();
    let cache = crate::cache::Cache::new(Some(root.join("cache")), false).unwrap();
    let (light_themes, dark_themes) = (themes("light"), themes("dark"));
    for &(kind, source, light, dark) in stored {
        for (themes, variant, svg) in [
            (&light_themes, DiagramVariant::Light, light),
            (&dark_themes, DiagramVariant::Dark, dark),
        ] {
            store_html_svg(&cache, kind, source, themes, variant, svg);
        }
    }
    let (prepared, state, html) = render_graph_html(
        &root,
        &index,
        DiagramHtmlRendererOptions {
            mermaid,
            themes: light_themes,
            dark_themes: Some(dark_themes),
            cache,
            ..Default::default()
        },
    );
    (state.take_diagram_diagnostics(prepared.graph()), html)
}

#[test]
fn dark_themes_give_a_light_and_a_dark_copy() {
    for (language, kind, source) in [
        ("plantuml", DiagramType::PlantUml, "@startuml\na\n@enduml\n"),
        ("d2", DiagramType::D2, "a\n"),
        ("mermaid", DiagramType::Mermaid, "a\n"),
    ] {
        let (diagnostics, html) = render_variants(
            &format!("```{language}\n{source}```\n"),
            &[(
                kind,
                source,
                b"<svg id=\"x\">light</svg>",
                b"<svg id=\"x\">dark</svg>",
            )],
            MermaidHtmlMode::Svg,
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            html,
            "<div class=\"diagram-light\"><svg id=\"light-x\">light</svg></div>\n\
             <div class=\"diagram-dark\"><svg id=\"dark-x\">dark</svg></div>\n"
        );
    }
}

/// The page hides one copy, and a browser does not paint the markers of a
/// hidden SVG. The diagram with one copy must not find its marker there.
#[test]
fn single_copy_has_no_id_of_another_diagram() {
    const SVG: &[u8] = b"<svg><marker id=\"m\"/><path marker-end=\"url(#m)\"/></svg>";
    let own_theme = "%%{init: {\"theme\": \"forest\"}}%%\n";
    let (_, html) = render_variants(
        &format!("```mermaid\na\n```\n\n```mermaid\n{own_theme}```\n"),
        &[
            (DiagramType::Mermaid, "a\n", SVG, b"<svg id=\"m\"/>"),
            (DiagramType::Mermaid, own_theme, SVG, b"\xff"),
        ],
        MermaidHtmlMode::Svg,
    );
    assert!(
        html.contains("<marker id=\"light-m\"/><path marker-end=\"url(#light-m)\"/>"),
        "{html}"
    );
    assert_eq!(html.matches("id=\"m\"").count(), 1, "{html}");
    assert!(html.ends_with(std::str::from_utf8(SVG).unwrap()), "{html}");
}

/// The user attributes are on one element that holds both copies.
#[test]
fn user_attributes_are_written_one_time_for_both_copies() {
    let (_, html) = render_variants(
        "```d2 {#fig width=50%}\na\n```\n",
        &[(
            DiagramType::D2,
            "a\n",
            b"<svg>light</svg>",
            b"<svg>dark</svg>",
        )],
        MermaidHtmlMode::Svg,
    );
    assert_eq!(html.matches("id=\"fig\"").count(), 1, "{html}");
    assert_eq!(html.matches("width: 50%;").count(), 1, "{html}");
    assert_eq!(html.matches(SVG_STYLE).count(), 2, "{html}");
    assert!(html.ends_with("dark</svg></div>\n</div>\n"), "{html}");
}

const SVG_STYLE: &str = "<svg style=\"width: 100%; height: auto; display: block;\">";

#[test]
fn diagram_without_a_dark_theme_has_one_copy() {
    let svg = b"<svg>light</svg>".as_slice();
    // The renderer must not ask for the dark copy: it is not valid UTF-8.
    let unused = b"\xff".as_slice();
    for (language, kind, source) in [
        (
            "plantuml",
            DiagramType::PlantUml,
            "@startsalt\n{\n[OK]\n}\n@endsalt\n",
        ),
        (
            "plantuml",
            DiagramType::PlantUml,
            "@startuml\n!theme plain\na -> b\n@enduml\n",
        ),
        ("plantuml", DiagramType::PlantUml, "a -> b : hi\n"),
        (
            "plantuml",
            DiagramType::PlantUml,
            "\n@startuml\na -> b\n@enduml\n",
        ),
        (
            "plantuml",
            DiagramType::PlantUml,
            "@startuml\na -> b\n@enduml\n@startuml\nc -> d\n@enduml\n",
        ),
        (
            "d2",
            DiagramType::D2,
            "vars: {d2-config: {theme-id: 3}}\na\n",
        ),
        (
            "mermaid",
            DiagramType::Mermaid,
            "%%{init: {\"theme\": \"forest\"}}%%\ngraph LR\n",
        ),
        (
            "mermaid",
            DiagramType::Mermaid,
            "---\nconfig:\n  theme: forest\n---\ngraph LR\n",
        ),
        (
            "mermaid",
            DiagramType::Mermaid,
            "%%{ init: {\"theme\": \"forest\"} }%%\ngraph LR\n",
        ),
        (
            "mermaid",
            DiagramType::Mermaid,
            "%%{\n  init: {\"theme\": \"forest\"}\n}%%\ngraph LR\n",
        ),
        ("mermaid", DiagramType::Mermaid, "C4Context\n  title T\n"),
        (
            "mermaid",
            DiagramType::Mermaid,
            "---\ntitle: T\n---\n%% note\n\n%%{wrap}%%\n  sankey-beta\na,b,1\n",
        ),
    ] {
        let (diagnostics, html) = render_variants(
            &format!("```{language}\n{source}```\n"),
            &[(kind, source, svg, unused)],
            MermaidHtmlMode::Svg,
        );
        assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
        assert_eq!(html, "<svg>light</svg>", "{source}");
    }
    let typst = DiagramThemes::default();
    assert!(!theme::takes_dark_theme(DiagramType::Typst, "", &typst));
    // Without a theme file, no dark theme applies.
    for kind in [DiagramType::PlantUml, DiagramType::Mermaid, DiagramType::D2] {
        assert!(!theme::takes_dark_theme(kind, "a", &typst));
    }
    assert!(theme::takes_dark_theme(DiagramType::DrawIo, "", &typst));
    // These words are not the diagram type, and the directive has no colours.
    for source in [
        "graph LR\n  C4Context --> sankey\n",
        "%% C4Context\n%%{wrap}%%\nsequenceDiagram\n",
    ] {
        assert!(theme::takes_dark_theme(
            DiagramType::Mermaid,
            source,
            &themes("dark")
        ));
    }
}

#[test]
fn equal_copies_are_written_one_time() {
    let svg = b"<svg id=\"x\"/>".as_slice();
    let (_, html) = render_variants(
        "```d2\na\n```\n",
        &[(DiagramType::D2, "a\n", svg, svg)],
        MermaidHtmlMode::Svg,
    );
    assert_eq!(html, "<svg id=\"x\"/>");
}

#[test]
fn client_side_mermaid_has_one_copy() {
    let (diagnostics, html) = render_variants(
        "```mermaid\ngraph LR\n```\n",
        &[],
        MermaidHtmlMode::default(),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(html, "<pre class=\"mermaid\">\nlight\ngraph LR\n</pre>\n");
}

/// A cached SVG that is not valid UTF-8 is a failure, without a diagram tool.
#[test]
fn a_failed_copy_gives_one_diagnostic() {
    let (good, bad) = (b"<svg>good</svg>".as_slice(), b"\xff".as_slice());
    let render = |light, dark| {
        let (diagnostics, html) = render_variants(
            "```d2\na\n```\n",
            &[(DiagramType::D2, "a\n", light, dark)],
            MermaidHtmlMode::Svg,
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        (diagnostics[0].message.clone(), html)
    };

    let (message, html) = render(good, bad);
    assert!(
        message.starts_with("dark variant: invalid utf-8"),
        "{message}"
    );
    assert_eq!(html, "<svg>good</svg>");

    for dark in [good, bad] {
        let (message, html) = render(bad, dark);
        assert!(message.starts_with("invalid utf-8"), "{message}");
        assert_eq!(html.matches("<pre class=\"d2-error\">").count(), 1);
        assert!(!html.contains("<div") && !html.contains("<svg"), "{html}");
    }
}

fn request(kind: DiagramType, source: &str) -> DiagramRequest<'_> {
    DiagramRequest {
        kind,
        source: source.as_bytes(),
        source_path: None,
        drawio_page: None,
        theme: None,
        variant: DiagramVariant::Light,
        format: DiagramFormat::Svg,
        transparent: false,
    }
}

#[cfg(unix)]
fn write_script(path: &std::path::Path, script: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_string()
}

/// Write a fake diagram tool that prints each argv entry on its own line and
/// then the content of its input file, to the file after `-o` or to stdout.
#[cfg(unix)]
fn fake_tool(dir: &std::path::Path) -> String {
    write_script(
        &dir.join("tool"),
        "#!/bin/sh\ncat >/dev/null\nprev=\nout=-\n\
         for arg in \"$@\"; do\n  [ \"$prev\" = -o ] && out=$arg\n  prev=$arg\ndone\n\
         [ \"$out\" = - ] || exec >\"$out\"\n\
         printf '%s\\n' \"$@\"\n\
         if [ -f \"$arg\" ]; then cat \"$arg\"; fi\n",
    )
}

/// The arguments that [`fake_tool`] gets for `req`.
#[cfg(unix)]
fn tool_args(tool: &str, req: &DiagramRequest) -> Vec<String> {
    let cache = crate::cache::Cache::new(None, true).unwrap();
    let output = render_diagram_with(&cache, req, Some(tool)).unwrap();
    let text = String::from_utf8(output).unwrap();
    text.lines().map(str::to_string).collect()
}

#[cfg(unix)]
fn has_args(args: &[String], expected: &[&str]) -> bool {
    args.windows(expected.len())
        .any(|window| window == expected)
}

#[cfg(unix)]
fn file_names(dir: &std::path::Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[cfg(unix)]
#[test]
fn render_diagram_caches_each_variant() {
    let dir = tempfile::tempdir().unwrap();
    let tool = fake_tool(dir.path());
    let variants = [DiagramVariant::Light, DiagramVariant::Dark];
    for (kind, tag) in [
        (DiagramType::PlantUml, ".plantuml.svg"),
        (DiagramType::DrawIo, ".drawio.svg"),
    ] {
        let cache_dir = dir.path().join(format!("cache{tag}"));
        let cache = crate::cache::Cache::new(Some(cache_dir.clone()), false).unwrap();
        let render = |variant, command: &str| {
            let req = DiagramRequest {
                variant,
                ..request(kind, "source")
            };
            render_diagram_with(&cache, &req, Some(command)).unwrap()
        };
        let first = variants.map(|variant| render(variant, &tool));
        let names = file_names(&cache_dir);
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|name| name.ends_with(tag)), "{names:?}");
        if kind == DiagramType::DrawIo {
            for (output, theme) in first.iter().zip(["light", "dark"]) {
                let output = String::from_utf8_lossy(output);
                assert!(output.contains(&format!("--theme\n{theme}\n")), "{output}");
            }
        }
        // The tool does not exist, so the results are from the cache.
        let second = variants.map(|variant| render(variant, "/nonexistent/tool"));
        assert_eq!(first, second);
    }
}

#[cfg(unix)]
#[test]
fn mermaid_fallback_result_is_not_cached() {
    let dir = tempfile::tempdir().unwrap();
    let tool = fake_tool(dir.path());
    let broken = write_script(&dir.path().join("broken"), "#!/bin/sh\nexit 1\n");
    let cache_dir = dir.path().join("cache");
    let cache = crate::cache::Cache::new(Some(cache_dir.clone()), false).unwrap();
    let req = request(DiagramType::Mermaid, "graph LR; A-->B");
    let render = |command: &str| {
        String::from_utf8(render_diagram_with(&cache, &req, Some(command)).unwrap()).unwrap()
    };
    assert!(render(&broken).contains("<svg"));
    assert!(!cache_dir.exists());
    // A new process has a new cache instance.
    let cache = crate::cache::Cache::new(Some(cache_dir), false).unwrap();
    let render = |command: &str| {
        String::from_utf8(render_diagram_with(&cache, &req, Some(command)).unwrap()).unwrap()
    };
    let output = render(&tool);
    assert!(output.starts_with("-i\n"), "not from the tool: {output}");
    assert_eq!(render(&broken), output);
}

/// The clones of a cache start `mmdc` one time for each diagram that it
/// cannot render, also when the cache is disabled.
#[cfg(unix)]
#[test]
fn failed_mermaid_svg_starts_the_tool_one_time() {
    for disabled in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let starts = dir.path().join("starts");
        let broken = write_script(
            &dir.path().join("broken"),
            &format!("#!/bin/sh\necho x >>'{}'\nexit 1\n", starts.display()),
        );
        let count = || fs::read_to_string(&starts).unwrap().lines().count();
        let cache = crate::cache::Cache::new(Some(dir.path().join("cache")), disabled).unwrap();
        let first = request(DiagramType::Mermaid, "graph LR; A-->B");
        for cache in [&cache, &cache.clone()] {
            let svg = render_diagram_with(cache, &first, Some(&broken)).unwrap();
            assert!(String::from_utf8(svg).unwrap().contains("<svg"));
        }
        assert_eq!(count(), 1, "disabled: {disabled}");
        let second = request(DiagramType::Mermaid, "graph LR; A-->C");
        render_diagram_with(&cache, &second, Some(&broken)).unwrap();
        assert_eq!(count(), 2, "disabled: {disabled}");
    }
}

#[cfg(unix)]
#[test]
fn svg_that_is_not_utf8_is_an_error_and_is_not_cached() {
    let dir = tempfile::tempdir().unwrap();
    let plantuml = write_script(
        &dir.path().join("plantuml"),
        "#!/bin/sh\ncat >/dev/null\nprintf '<svg>\\351</svg>'\n",
    );
    // The tool copies the source to its output.
    let drawio = fake_tool(dir.path());
    let cache_dir = dir.path().join("cache");
    let cache = crate::cache::Cache::new(Some(cache_dir.clone()), false).unwrap();
    for (kind, tool) in [
        (DiagramType::PlantUml, &plantuml),
        (DiagramType::DrawIo, &drawio),
    ] {
        let mut req = request(kind, "");
        if kind == DiagramType::DrawIo {
            req.source = b"\xe9>";
        }
        let err = render_diagram_with(&cache, &req, Some(tool)).unwrap_err();
        assert!(err.to_string().contains("invalid utf-8"), "{err}");
    }
    // The first stored entry creates the directory.
    assert!(!cache_dir.exists());
}

#[test]
fn cache_key_depends_on_each_field_except_the_path() {
    let base = DiagramRequest {
        theme: Some("theme"),
        ..request(DiagramType::DrawIo, "source")
    };
    let different = [
        DiagramRequest {
            kind: DiagramType::D2,
            ..base.clone()
        },
        DiagramRequest {
            source: b"other",
            ..base.clone()
        },
        DiagramRequest {
            drawio_page: Some(1),
            ..base.clone()
        },
        DiagramRequest {
            theme: None,
            ..base.clone()
        },
        DiagramRequest {
            variant: DiagramVariant::Dark,
            ..base.clone()
        },
        DiagramRequest {
            format: DiagramFormat::Png,
            ..base.clone()
        },
        DiagramRequest {
            transparent: true,
            ..base.clone()
        },
        // The same bytes with another boundary between source and theme.
        DiagramRequest {
            source: b"sourcet",
            theme: Some("heme"),
            ..base.clone()
        },
    ];
    let mut keys = vec![cache_key(&base)];
    for req in &different {
        let key = cache_key(req);
        assert!(!keys.contains(&key), "{req:?}");
        keys.push(key);
    }
    let moved = DiagramRequest {
        source_path: Some(Path::new("moved.drawio")),
        ..base.clone()
    };
    assert_eq!(cache_key(&moved), cache_key(&base));
}

#[cfg(unix)]
#[test]
fn drawio_gets_the_variant_and_the_background() {
    let dir = tempfile::tempdir().unwrap();
    let tool = fake_tool(dir.path());
    let light = request(DiagramType::DrawIo, "<mxfile/>");
    let args = tool_args(&tool, &light);
    assert!(has_args(&args, &["--theme", "light"]), "{args:?}");
    assert!(!has_args(&args, &["-t"]), "{args:?}");
    let [.., path, content] = &args[..] else {
        panic!("{args:?}");
    };
    assert!(path.ends_with(".drawio"), "{args:?}");
    assert_eq!(content, "<mxfile/>");

    let file = dir.path().join("d.drawio");
    fs::write(&file, "<mxfile/>").unwrap();
    let dark = DiagramRequest {
        source_path: Some(&file),
        variant: DiagramVariant::Dark,
        transparent: true,
        ..light
    };
    let args = tool_args(&tool, &dark);
    assert!(has_args(&args, &["--theme", "dark", "-t"]), "{args:?}");
    assert_eq!(args[args.len() - 2], file.to_str().unwrap());

    let output = render_drawio(Some(&tool), &file, None, DrawioFormat::Svg, None, false).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(
        !output.lines().any(|arg| arg == "--theme" || arg == "-t"),
        "{output}"
    );
}

#[cfg(unix)]
#[test]
fn mermaid_gets_the_background_and_the_format() {
    let dir = tempfile::tempdir().unwrap();
    let tool = fake_tool(dir.path());
    for (format, name, background) in [
        (DiagramFormat::Svg, "svg", true),
        (DiagramFormat::Png, "png", true),
        (DiagramFormat::Pdf, "pdf", false),
    ] {
        for transparent in [false, true] {
            let req = DiagramRequest {
                format,
                transparent,
                ..request(DiagramType::Mermaid, "graph LR; A-->B")
            };
            let args = tool_args(&tool, &req);
            assert!(has_args(&args, &["-e", name]), "{args:?}");
            assert_eq!(
                has_args(&args, &["-b", "transparent"]),
                transparent && background,
                "{args:?}"
            );
        }
    }
}

#[test]
fn mermaid_png_and_pdf_have_no_fallback() {
    let cache = crate::cache::Cache::new(None, true).unwrap();
    let render = |format| {
        let req = DiagramRequest {
            format,
            ..request(DiagramType::Mermaid, "graph LR; A-->B")
        };
        render_diagram_with(&cache, &req, Some("/nonexistent/mmdc"))
    };
    render(DiagramFormat::Svg).unwrap();
    render(DiagramFormat::Png).unwrap_err();
    render(DiagramFormat::Pdf).unwrap_err();
}

/// All checks and all outputs with SVG use the same cache entries for PlantUML,
/// D2, and Typst. The sources are not valid, so the commands pass only with the
/// entries. Typst output holds the source of a Typst diagram.
#[cfg(feature = "cli")]
#[test]
fn checks_and_svg_outputs_share_the_cache_entries() {
    const SVG: &str = "<svg>cached</svg>";
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("index.md");
    let (puml, d2, typst) = ("@startuml\n!bad\n@enduml\n", "a -> {\n", "#let\n");
    fs::write(
        &input,
        format!("# T\n\n```plantuml\n{puml}```\n\n```d2\n{d2}```\n\n```typst\n{typst}```\n"),
    )
    .unwrap();
    let cache = crate::cache::Cache::new(Some(dir.path().join("cache")), false).unwrap();
    let theme_dir = dir.path().join("theme");
    crate::theme::Theme::embedded("default")
        .export_to(&theme_dir)
        .unwrap();
    fs::write(theme_dir.join("theme.d2"), "direction: right\n").unwrap();
    let theme = crate::theme::Theme::custom(&theme_dir);
    let themes = theme.diagram_themes(DiagramVariant::Light).unwrap();
    assert!(themes.plantuml.is_some() && themes.d2.is_some());
    for (kind, src, theme) in [
        (DiagramType::PlantUml, puml, &themes.plantuml),
        (DiagramType::D2, d2, &themes.d2),
        (DiagramType::Typst, typst, &None),
    ] {
        let req = DiagramRequest {
            theme: theme.as_deref(),
            ..request(kind, src)
        };
        let tag = format!("{}.svg", kind.id());
        cache
            .store(cache_key(&req).as_bytes(), &tag, SVG.as_bytes())
            .unwrap();
    }

    let logger = crate::debug::DebugDumper::new(false);
    for format in [
        crate::cli::CheckFormat::Html,
        crate::cli::CheckFormat::Pdf,
        crate::cli::CheckFormat::Docx,
        crate::cli::CheckFormat::Confluence,
        crate::cli::CheckFormat::Markdown,
    ] {
        crate::check_command(
            &logger,
            &cache,
            &theme,
            format,
            &input,
            None,
            &[],
            &[],
            None,
        )
        .unwrap();
    }
    for (format, name, count) in [
        (crate::cli::OutputFormat::Html, "out.html", 3),
        (crate::cli::OutputFormat::Typst, "out.typ", 2),
    ] {
        let output = dir.path().join(name);
        crate::build_command(
            &logger,
            &cache,
            &theme,
            crate::BuildCommandOptions {
                format,
                input: &input,
                output: &output,
                base: None,
                broken_links: crate::cli::BrokenLinkMode::Warn,
                meta_drops: &[],
                meta_overrides: &[],
                meta_file: None,
                language: None,
            },
        )
        .unwrap();
        let text = fs::read_to_string(&output).unwrap();
        assert_eq!(text.matches(SVG).count(), count, "{text}");
    }

    let prepared = crate::prepare_document(
        &logger,
        dir.path(),
        &input,
        None,
        crate::cli::BrokenLinkMode::Error,
    )
    .unwrap();
    let profile = crate::conditional::RenderProfile::from_metadata(
        crate::conditional::EffectiveFormat::Confluence,
        &serde_json::Map::new(),
    )
    .unwrap();
    let document = crate::confluence::renderer::ConfluenceRenderer::new(
        &cache,
        &themes,
        &logger,
        dir.path(),
        profile,
    )
    .render(&prepared)
    .unwrap();
    let data: Vec<_> = document.attachments.iter().map(|a| &a.data[..]).collect();
    assert_eq!(data, [SVG.as_bytes(); 3]);
}

const MERMAID_THEME: &str = "%%{init: {\"theme\": \"base\"}}%%";

#[test]
fn mermaid_theme_goes_after_front_matter() {
    for (front_matter, body) in [
        ("---\ntitle: T\n---\n", "graph LR\n  A --> B\n"),
        ("---\r\ntitle: T\r\n--- \r\n", "graph LR\r\n  A --> B\r\n"),
        ("", "graph LR\n  A --> B\n"),
        ("", "---\ntitle: T\ngraph LR\n"),
        ("", "graph LR\n---\nA\n---\n"),
        ("", "---"),
        ("", ""),
    ] {
        assert_eq!(
            apply_mermaid_theme(&format!("{front_matter}{body}"), Some(MERMAID_THEME)),
            format!("{front_matter}{MERMAID_THEME}\n{body}")
        );
    }
}

#[test]
fn mermaid_theme_is_not_added_to_front_matter_with_config() {
    for src in [
        "---\nconfig:\n  theme: forest\n---\ngraph LR\n",
        "---\r\ntitle: T\r\nconfig: {theme: forest}\r\n---\r\ngraph LR\r\n",
        "---\n\"config\":\n  theme: forest\n---\ngraph LR\n",
        "---\nconfig :\n  theme: forest\n---\ngraph LR\n",
        "---\n{config: {theme: forest}}\n---\ngraph LR\n",
        "---\n  title: T\n  config:\n    theme: forest\n---\ngraph LR\n",
        // The YAML is not valid.
        "---\ntitle: [\nconfig:\n  theme: forest\n---\ngraph LR\n",
    ] {
        assert_eq!(apply_mermaid_theme(src, Some(MERMAID_THEME)), src);
    }
    // The key is not in the front matter.
    let src = "---\ntitle: T\n---\ngraph LR\nconfig: x\n";
    assert!(apply_mermaid_theme(src, Some(MERMAID_THEME)).contains(MERMAID_THEME));
    // The key is not at the top level.
    let src = "---\ntitle: |\n  config: x\n---\ngraph LR\n";
    assert!(apply_mermaid_theme(src, Some(MERMAID_THEME)).contains(MERMAID_THEME));
}

/// `mmdc` finds the front matter only at the start of its input.
#[test]
fn blank_lines_before_mermaid_front_matter_are_removed() {
    let theme = Some(MERMAID_THEME);
    assert_eq!(
        apply_mermaid_theme("\n \r\n---\ntitle: T\n---\ngraph LR\n", theme),
        format!("---\ntitle: T\n---\n{MERMAID_THEME}\ngraph LR\n")
    );
    let src = "---\nconfig:\n  theme: forest\n---\ngraph LR\n";
    assert_eq!(apply_mermaid_theme(&format!("\n{src}"), theme), src);
    // Without front matter, the blank lines stay.
    assert_eq!(
        apply_mermaid_theme("\ngraph LR\n", theme),
        format!("{MERMAID_THEME}\n\ngraph LR\n")
    );
}

#[test]
fn mermaid_theme_is_not_added_to_indented_front_matter() {
    let src = "  ---\n  title: T\n  ---\n  graph LR\n";
    assert_eq!(apply_mermaid_theme(src, Some(MERMAID_THEME)), src);
}

#[cfg(unix)]
#[test]
fn mermaid_svg_id_depends_on_the_themed_source() {
    let dir = tempfile::tempdir().unwrap();
    let tool = fake_tool(dir.path());
    let id = |source: &str, theme: Option<&str>| {
        let req = DiagramRequest {
            theme,
            ..request(DiagramType::Mermaid, source)
        };
        let args = tool_args(&tool, &req);
        let flag = args.iter().position(|arg| arg == "--svgId").unwrap();
        args[flag + 1].clone()
    };
    let first = id("graph LR; A-->B", None);
    assert!(first.starts_with("mermaid-"), "{first}");
    assert_eq!(first, id("graph LR; A-->B", None));
    assert_ne!(first, id("graph LR; A-->C", None));
    assert_ne!(first, id("graph LR; A-->B", Some(MERMAID_THEME)));
}

/// With the theme parameter `mermaid=svg`, page and site output have the
/// Mermaid SVG inline and no Mermaid script. They use the cache entry of
/// `check -f html`: no command adds an entry.
#[cfg(feature = "cli")]
#[test]
fn mermaid_svg_mode_writes_inline_svg_from_the_shared_cache_entry() {
    const SVG: &str = "<svg>cached</svg>";
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("index.md");
    let src = "graph LR\n  A --> B\n";
    fs::write(&input, format!("# T\n\n```mermaid\n{src}```\n")).unwrap();
    let theme = crate::theme::Theme::resolve(None, &["mermaid=svg".to_string()]).unwrap();
    let themes = theme.diagram_themes(DiagramVariant::Light).unwrap();
    assert!(themes.mermaid.is_some());
    let cache_dir = dir.path().join("cache");
    let cache = crate::cache::Cache::new(Some(cache_dir.clone()), false).unwrap();
    let req = DiagramRequest {
        theme: themes.mermaid.as_deref(),
        ..request(DiagramType::Mermaid, src)
    };
    cache
        .store(cache_key(&req).as_bytes(), "mermaid.svg", SVG.as_bytes())
        .unwrap();

    let logger = crate::debug::DebugDumper::new(false);
    crate::check_command(
        &logger,
        &cache,
        &theme,
        crate::cli::CheckFormat::Html,
        &input,
        None,
        &[],
        &[],
        None,
    )
    .unwrap();
    for (format, output, page) in [
        (crate::cli::OutputFormat::Html, "out.html", "out.html"),
        (
            crate::cli::OutputFormat::HtmlMulti,
            "site",
            "site/index.html",
        ),
    ] {
        crate::build_command(
            &logger,
            &cache,
            &theme,
            crate::BuildCommandOptions {
                format,
                input: &input,
                output: &dir.path().join(output),
                base: None,
                broken_links: crate::cli::BrokenLinkMode::Warn,
                meta_drops: &[],
                meta_overrides: &[],
                meta_file: None,
                language: None,
            },
        )
        .unwrap();
        let html = fs::read_to_string(dir.path().join(page)).unwrap();
        assert_eq!(html.matches(SVG).count(), 1, "{html}");
        assert!(!html.contains("<pre class=\"mermaid\">"), "{html}");
        assert!(!html.contains("/npm/mermaid@"), "{html}");
    }
    assert_eq!(fs::read_dir(&cache_dir).unwrap().count(), 1);
}
