use anyhow::Result;
use rushdown::ast::{KindData, Link, LinkKind, NodeRef};

use crate::conditional::RenderProfile;
use crate::fmt::Formatted;
use crate::graph::PreparedDocument;

pub(crate) struct MarkdownRenderer {
    profile: RenderProfile,
}

struct LinkRewrite {
    doc_id: usize,
    node_ref: NodeRef,
    destination: String,
    is_image: bool,
}

impl MarkdownRenderer {
    pub(crate) fn new(profile: RenderProfile) -> Self {
        Self { profile }
    }

    /// Writes the graph document as one formatted Markdown text. Gives the
    /// text and the blocks that the formatter does not format.
    pub(crate) fn render_document(&self, prepared: &mut PreparedDocument) -> Result<Formatted> {
        rewrite_graph_links_in_place(prepared);
        crate::fmt::format_prepared_markdown(prepared, &self.profile)
    }
}

fn rewrite_graph_links_in_place(prepared: &mut PreparedDocument) {
    let rewrites = {
        let graph = prepared.graph();
        let mut rewrites = Vec::<LinkRewrite>::new();
        for doc_id in 0..graph.documents.len() {
            let doc = graph.document(doc_id);
            let mut nodes = Vec::new();
            collect_doc_nodes(&doc.arena, doc.doc_ref, &mut nodes);
            for node_ref in nodes {
                match doc.arena[node_ref].kind_data() {
                    KindData::Link(_) => {
                        if let Some(target) = graph.link_target(doc_id, node_ref) {
                            rewrites.push(LinkRewrite {
                                doc_id,
                                node_ref,
                                destination: rewrite_target_for_output(target),
                                is_image: false,
                            });
                        }
                    }
                    KindData::Image(_) => {
                        if let Some(target) = graph.image_target(doc_id, node_ref) {
                            rewrites.push(LinkRewrite {
                                doc_id,
                                node_ref,
                                destination: rewrite_target_for_output(target),
                                is_image: true,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        rewrites
    };

    let graph = prepared.graph_mut();
    for rewrite in rewrites {
        let doc = graph.document_mut(rewrite.doc_id);
        if rewrite.is_image {
            let Some(new_kind) = (match doc.arena[rewrite.node_ref].kind_data() {
                KindData::Image(image) => Some(if let Some(title) = image.title().as_option() {
                    KindData::Image(rushdown::ast::Image::inline_with_title(
                        rewrite.destination.clone(),
                        title.clone(),
                    ))
                } else {
                    KindData::Image(rushdown::ast::Image::inline(rewrite.destination.clone()))
                }),
                _ => None,
            }) else {
                continue;
            };
            *doc.arena[rewrite.node_ref].kind_data_mut() = new_kind;
            continue;
        }

        let Some(new_kind) = (match doc.arena[rewrite.node_ref].kind_data() {
            KindData::Link(link) => Some(match link.link_kind() {
                LinkKind::Auto(auto) => {
                    KindData::Link(Link::auto(rewrite.destination.clone(), auto.text().clone()))
                }
                _ => {
                    if let Some(title) = link.title().as_option() {
                        KindData::Link(Link::inline_with_title(
                            rewrite.destination.clone(),
                            title.clone(),
                        ))
                    } else {
                        KindData::Link(Link::inline(rewrite.destination.clone()))
                    }
                }
            }),
            _ => None,
        }) else {
            continue;
        };
        *doc.arena[rewrite.node_ref].kind_data_mut() = new_kind;
    }
}

fn collect_doc_nodes(arena: &rushdown::ast::Arena, node_ref: NodeRef, out: &mut Vec<NodeRef>) {
    for child in arena[node_ref].children(arena) {
        out.push(child);
        collect_doc_nodes(arena, child, out);
    }
}

fn rewrite_target_for_output(target: &str) -> String {
    let target = target.trim();
    let unwrapped = if target.starts_with('<') && target.ends_with('>') && target.len() >= 2 {
        &target[1..target.len() - 1]
    } else {
        target
    };

    if unwrapped.starts_with('#') || unwrapped.contains("://") || unwrapped.starts_with("mailto:") {
        return unwrapped.to_string();
    }

    let asset = crate::graph::resolve::strip_asset_dir(unwrapped);
    if asset.is_some() || unwrapped.starts_with('/') {
        let base_relative = asset.unwrap_or_else(|| unwrapped.trim_start_matches('/'));
        return base_relative.replace('\\', "/");
    }

    unwrapped.to_string()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use anyhow::Result;
    use tempfile::TempDir;

    use crate::conditional::{EffectiveFormat, RenderProfile};
    use crate::debug::DebugDumper;
    use crate::graph::BrokenLinkMode;
    use crate::graph::{prepare_document_with_options, PrepareOptions};

    /// Formats `text` with the formatter of the `fmt` command, and checks
    /// that the formatter formats each block.
    fn fmt_text(text: &str) -> Result<String> {
        let formatted = crate::fmt::format_markdown_with_warnings(text)?;
        assert!(
            formatted.not_formatted.is_empty(),
            "{:?}",
            formatted.not_formatted
        );
        Ok(formatted.text)
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    #[test]
    fn rewrites_link_and_image_targets_before_formatting() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            "# Root\n\n:::include\n# [Builder](builder/index.md)\n:::\n",
        );
        write(
            &root.join("builder/index.md"),
            concat!(
                "# Builder\n\n",
                "[file-ref][f] ![img-ref][i] [absolute](/shared/manual.pdf)\n\n",
                "[f]: file.pdf\n",
                "[i]: image.png\n",
            ),
        );
        write(&root.join("builder/file.pdf"), "%PDF-1.7\n");
        write(&root.join("builder/image.png"), "png\n");
        write(&root.join("shared/manual.pdf"), "%PDF-1.7\n");

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;

        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("[file-ref](builder/file.pdf)"));
        assert!(rendered.contains("![img-ref](builder/image.png)"));
        assert!(rendered.contains("[absolute](shared/manual.pdf)"));
        assert!(!rendered.contains("[f]:"));
        assert!(!rendered.contains("[i]:"));
        assert!(!rendered.contains("static/"));

        Ok(())
    }

    #[test]
    fn rewrites_asset_paths_as_base_relative() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            "# Root\n\n:::include\n## [Builder](builder/index.md)\n:::\n",
        );
        write(
            &root.join("builder/index.md"),
            "# Builder\n\n[file](file.pdf)\n",
        );
        write(&root.join("builder/file.pdf"), "%PDF-1.7\n");

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("## Builder"));
        assert!(rendered.contains("[file](builder/file.pdf)"));
        assert!(!rendered.contains("../"));

        Ok(())
    }

    #[test]
    fn gives_unique_footnote_labels_across_files() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            "# Root\n\n:::include\n## [A](a.md)\n## [B](b.md)\n:::\n",
        );
        write(&root.join("a.md"), "# A\n\nAlpha[^n].\n\n[^n]: Note A.\n");
        write(&root.join("b.md"), "# B\n\nBeta[^n].\n\n[^n]: Note B.\n");

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("Alpha[^n]."), "{rendered}");
        assert!(rendered.contains("Beta[^n-2]."), "{rendered}");
        assert!(rendered.contains("[^n]: Note A."), "{rendered}");
        assert!(rendered.contains("[^n-2]: Note B."), "{rendered}");

        Ok(())
    }

    #[test]
    fn wraps_footnote_definitions_within_width() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        let words = vec!["a"; 120].join(" ");
        write(
            &root.join("index.md"),
            &format!("# Root\n\nText[^long-label].\n\n[^long-label]: {words}\n"),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("[^long-label]: a"), "{rendered}");
        let units = rendered.split_whitespace().filter(|w| *w == "a").count();
        assert_eq!(units, 120, "{rendered}");
        for line in rendered.lines() {
            assert!(
                line.chars().count() <= 80,
                "line over 80 chars: {line:?}\n{rendered}"
            );
        }
        let longest = rendered
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        assert!(longest >= 79, "longest line {longest} chars\n{rendered}");

        Ok(())
    }

    #[test]
    fn does_not_break_line_in_title_of_reference_link() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            &format!(
                concat!(
                    "# Root\n\n",
                    "{} [link][r] end of the text.\n\n",
                    "[r]: http://x \"title words here and more\"\n",
                ),
                "a".repeat(55)
            ),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(
            rendered
                .lines()
                .any(|line| line.contains("[link](http://x \"title words here and more\")")),
            "{rendered}"
        );
        assert_eq!(fmt_text(&rendered)?, rendered);

        Ok(())
    }

    #[test]
    fn writes_footnote_definitions_that_fmt_keeps() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            concat!(
                "# Root\n\n",
                "One[^a] two[^b].\n\n",
                ":::include\n## [Part](part.md)\n## [Part again](part.md)\n:::\n\n",
                "[^a]: First note.\n\n",
                "[^b]: Second note.\n\n",
                "    Second paragraph of the second note.\n",
            ),
        );
        write(
            &root.join("part.md"),
            "# Part\n\nPart[^p].\n\n[^p]: Part note.\n",
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(
            rendered.ends_with(concat!(
                "[^a]: First note.\n\n",
                "[^b]: Second note.\n\n",
                "    Second paragraph of the second note.\n\n",
                "[^p]: Part note.\n\n",
                "[^p-2]: Part note.\n",
            )),
            "{rendered}"
        );
        assert_eq!(fmt_text(&rendered)?, rendered);

        Ok(())
    }

    #[test]
    fn writes_html_and_code_on_footnote_marker_line_once() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            concat!(
                "# Root\n\nText[^1][^2][^3].\n\n",
                "[^1]: <div> x\n\n",
                "[^2]:\n    <div> y\n\n",
                "[^3]:     code\n",
            ),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("[^1]: <div> x\n"), "{rendered}");
        assert!(rendered.contains("[^2]: <div> y\n"), "{rendered}");
        assert!(rendered.contains("[^3]:     code\n"), "{rendered}");

        Ok(())
    }

    #[test]
    fn keeps_code_block_lines_in_footnote_definitions() -> Result<()> {
        for body in [
            "    ```\n    one   \n\n\n    two\n    ```\n",
            "        one\n\n\n        two   \n",
            "    <pre>\n    one\n\n\n    two   \n",
        ] {
            let temp = TempDir::new()?;
            let root = temp.path();
            write(
                &root.join("index.md"),
                &format!("# Root\n\nA[^c].\n\n[^c]: Code:\n\n{body}"),
            );

            let rendered = render_markdown(root)?;

            assert!(rendered.ends_with(body), "{rendered:?}");
            assert_eq!(fmt_text(&rendered)?, rendered);
        }

        Ok(())
    }

    #[test]
    fn writes_pipe_table_in_footnote_that_fmt_keeps() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            concat!(
                "# Root\n\nA[^a] B[^b].\n\n[^a]:\n\n",
                "    | a | b |\n    |---|---|\n    | 1 | 2 |\n\n[^b]: B.\n",
            ),
        );

        let rendered = render_markdown(root)?;

        assert!(
            rendered.contains("[^a]: | a   | b   |\n    | --- | --- |\n    | 1   | 2   |\n"),
            "{rendered:?}"
        );
        assert_eq!(fmt_text(&rendered)?, rendered);

        Ok(())
    }

    #[test]
    fn keeps_empty_lines_at_end_of_html_block_in_containers() -> Result<()> {
        for (src, expected) in [
            ("- <pre>\n  one\n\n\n- b\n", "- <pre>\n  one\n\n\n- b\n"),
            (
                "A[^c] B[^d].\n\n[^c]: <pre>\n    one\n\n\n[^d]: x\n",
                "[^c]: <pre>\n    one\n\n\n[^d]: x\n",
            ),
            (
                "Term\n:   <pre>\n    one\n\n\nTerm2\n:   x\n",
                "Term\n:   <pre>\n    one\n\n\nTerm2\n",
            ),
        ] {
            let temp = TempDir::new()?;
            let root = temp.path();
            write(&root.join("index.md"), &format!("# Root\n\n{src}"));

            let rendered = render_markdown(root)?;

            assert!(rendered.contains(expected), "{rendered:?}");
            assert_eq!(fmt_text(&rendered)?, rendered);
        }

        Ok(())
    }

    #[test]
    fn writes_html_on_footnote_marker_line_once_from_repeated_include() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            "# Root\n\n:::include\n## [Z](z.md)\n## [Z](z.md)\n:::\n",
        );
        write(&root.join("z.md"), "# Z\n\nZed[^n].\n\n[^n]: <div> z\n");

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(rendered.contains("[^n]: <div> z\n"), "{rendered}");
        assert!(rendered.contains("[^n-2]: <div> z\n"), "{rendered}");

        Ok(())
    }

    #[test]
    fn writes_code_list_and_div_below_footnote_marker_line() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            concat!(
                "# Root\n\nText[^f][^l][^d][^i][^c][^v][^p].\n\n",
                "[^f]:\n    ```python\n    def f():\n        return 1\n    ```\n\n",
                "[^l]:\n    - a\n\n      b\n    - c\n      - nested\n\n",
                "[^d]:\n    :::{if-format=\"markdown\"}\n    md only\n    :::\n\n    shared\n\n",
                "[^i]: - a\n       - nested\n\n",
                "[^c]: ```python\n    def f():\n        return 1\n    ```\n\n",
                "[^v]::::note\n    inside\n    :::\n\n",
                "[^p]: Plain note.\n",
            ),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(
            rendered.ends_with(concat!(
                "[^f]:\n    ```python\n    def f():\n        return 1\n    ```\n\n",
                "[^l]:\n    - a\n\n      b\n\n    - c\n\n      - nested\n\n",
                "[^d]:\n    :::{if-format=\"markdown\"}\n    md only\n    :::\n\n    shared\n\n",
                "[^i]:\n    - a\n      - nested\n\n",
                "[^c]:\n    ```python\n    def f():\n       return 1\n    ```\n\n",
                "[^v]:\n    :::note\n    inside\n    :::\n\n",
                "[^p]: Plain note.\n",
            )),
            "{rendered}"
        );
        assert_eq!(fmt_text(&rendered)?, rendered);

        Ok(())
    }

    #[test]
    fn selects_footnote_form_from_first_block_in_output() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            concat!(
                "# Root\n\nText[^r][^h][^c] [a].\n\n",
                "[^r]: [a]: http://x\n\n    ```\n    code\n      more\n    ```\n\n",
                "[^h]:\n    :::{if-format=\"html\"}\n    html only\n    :::\n\n    shared\n\n",
                "[^c]:\n    :::{if-format=\"html\"}\n    html only\n    :::\n\n",
                "    ```\n    code\n      more\n    ```\n",
            ),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let renderer = super::MarkdownRenderer::new(profile);
        let rendered = renderer.render_document(&mut prepared)?.text;

        assert!(
            rendered.ends_with(concat!(
                "[^r]:\n    ```\n    code\n      more\n    ```\n\n",
                "[^h]: shared\n\n",
                "[^c]:\n    ```\n    code\n      more\n    ```\n",
            )),
            "{rendered}"
        );
        assert_eq!(fmt_text(&rendered)?, rendered);

        Ok(())
    }

    fn render_markdown(root: &Path) -> Result<String> {
        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let formatted = super::MarkdownRenderer::new(profile).render_document(&mut prepared)?;
        assert!(
            formatted.not_formatted.is_empty(),
            "{:?}",
            formatted.not_formatted
        );
        Ok(formatted.text)
    }

    #[test]
    fn writes_thematic_break_at_start_as_asterisks() -> Result<()> {
        for (index, part, expected) in [
            ("***\n\nfoo\n", "", "***\n\nfoo\n"),
            ("***", "", "***\n"),
            (
                "[r]: http://u\n\n***\n\nfoo [r]\n",
                "",
                "***\n\nfoo [r](http://u)\n",
            ),
            (
                ":::include\n## [Part](part.md)\n:::\n",
                "***\n\nchild\n",
                "***\n\nchild\n",
            ),
            (
                ":::include\n## [Part](part.md)\n:::\n",
                "---\na: 1\n---\n***\n\nchild\n",
                "***\n\nchild\n",
            ),
        ] {
            let temp = TempDir::new()?;
            let root = temp.path();
            write(&root.join("index.md"), index);
            write(&root.join("part.md"), part);

            let rendered = render_markdown(root)?;
            assert_eq!(rendered, expected, "{index:?}");
            assert_eq!(fmt_text(&rendered)?, rendered);
        }
        Ok(())
    }

    #[test]
    fn does_not_write_paragraph_dash_line_as_thematic_break() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(&root.join("index.md"), &format!("--- {}\n", "a".repeat(90)));

        let rendered = render_markdown(root)?;
        assert!(!rendered.starts_with("***"), "{rendered:?}");
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_at_footnote_definition_end() -> Result<()> {
        for s in ['\u{a0}', '\u{202f}', '\u{2009}'] {
            let temp = TempDir::new()?;
            let root = temp.path();
            write(
                &root.join("index.md"),
                &format!("# Root\n\nText[^a].\n\n[^a]: x{s}\n"),
            );

            let mut prepared = prepare_document_with_options(
                &DebugDumper::new(false),
                root,
                &root.join("index.md"),
                None,
                BrokenLinkMode::Error,
                PrepareOptions {
                    transform_diagram_images: false,
                    ..Default::default()
                },
            )?;
            let profile = RenderProfile::from_metadata(
                EffectiveFormat::Markdown,
                &prepared.document_metadata(),
            )?;
            let renderer = super::MarkdownRenderer::new(profile);
            let rendered = renderer.render_document(&mut prepared)?.text;

            assert!(rendered.ends_with(&format!("[^a]: x{s}\n")), "{rendered:?}");
            assert_eq!(fmt_text(&rendered)?, rendered);
        }
        Ok(())
    }

    #[test]
    fn keeps_link_attribute_blocks() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("index.md"),
            "# Root\n\n:::include\n# [Builder](builder/index.md)\n:::\n",
        );
        write(
            &root.join("builder/index.md"),
            concat!(
                "# Builder\n\n",
                "[file-ref][f]{.c} [inline](file.pdf){#x} <http://a.b>{.d}\n\n",
                "[f]: file.pdf\n",
            ),
        );
        write(&root.join("builder/file.pdf"), "%PDF-1.7\n");

        let rendered = render_markdown(root)?;
        for expected in [
            "[file-ref](builder/file.pdf){.c}",
            "[inline](builder/file.pdf){#x}",
            "<http://a.b>{.d}",
        ] {
            assert!(rendered.contains(expected), "{expected}\n{rendered}");
        }
        Ok(())
    }

    #[test]
    fn writes_code_block_after_list_with_fence() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(&root.join("index.md"), "# Root\n\n   - b\n\n    code\n");

        let rendered = render_markdown(root)?;
        assert!(rendered.contains("- b\n\n```\ncode\n```\n"), "{rendered:?}");
        assert_eq!(fmt_text(&rendered)?, rendered);
        Ok(())
    }

    #[test]
    fn writes_no_blank_line_for_child_without_output() -> Result<()> {
        for (index, expected) in [
            (
                ":::note\nText[^a].\n\n[^a]: Note in div.\n:::\n\nAfter.\n",
                ":::note\nText[^a].\n:::\n\nAfter.\n",
            ),
            (
                ":::note\nText [r].\n\n[r]: http://u\n:::\n",
                ":::note\nText [r](http://u).\n:::\n",
            ),
            (
                ":::note\nText.\n\n:::{if-format=\"pdf\"}\nhidden\n:::\n:::\n",
                ":::note\nText.\n:::\n",
            ),
            (
                "x[^a] [r]\n\n:::note\n[^a]: Note.\n\n[r]: http://u\n:::\n",
                ":::note\n:::\n",
            ),
            (
                concat!(
                    "x[^a]\n\n:::note\nIn.\n\n[^a]: N.\n\n[r]: http://u\n\n",
                    ":::{if-format=\"pdf\"}\nh\n:::\n:::\n",
                ),
                ":::note\nIn.\n:::\n",
            ),
            (
                "x [r]\n\n:::note\n# A\n\n[r]: http://u\n\n# B\n:::\n",
                ":::note\n# A\n# B {#b}\n:::\n",
            ),
            (
                "> :::note\n> Text [r].\n>\n> [r]: http://u\n> :::\n",
                "> :::note\n> Text [r](http://u).\n> :::\n",
            ),
            (
                "> :::note\n> In [r].\n>\n> [r]: http://u\n>\n> More.\n> :::\n",
                "> :::note\n> In [r](http://u).\n>\n> More.\n> :::\n",
            ),
            (
                "- :::note\n  Text [r].\n\n  [r]: http://u\n  :::\n- b\n",
                "- :::note\n  Text [r](http://u).\n  :::\n- b\n",
            ),
            ("> Text[^a].\n>\n> [^a]: Note.\n", "> Text[^a].\n\n"),
            (
                "- Text[^a].\n\n  [^a]: Note.\n- b\n",
                "- Text[^a].\n\n- b\n",
            ),
            (
                "x [r]\n\n> - a\n>\n>   [r]: http://u\n>\n>   c\n> - b\n",
                "> - a\n>\n>   c\n>\n> - b\n",
            ),
            (
                "x [r]\n\n> - a\n>\n> - [r]: http://u\n>\n>   Text.\n",
                "> - a\n>\n> - Text.\n",
            ),
            (
                "x [r]\n\n- a\n- [r]: http://u\n  Term\n  :   def\n- b\n",
                "- a\n- Term\n  :   def\n- b\n",
            ),
            (
                "x [r]\n\n> Term\n> :   Text.\n>\n>     [r]: http://u\n>\n>     More.\n",
                "> Term\n> :   Text.\n>\n>     More.\n",
            ),
            (
                "Term\n:   :::note\n    In [r].\n\n    [r]: http://u\n    :::\n",
                "Term\n:   :::note\n    In [r](http://u).\n    :::\n",
            ),
        ] {
            let temp = TempDir::new()?;
            let root = temp.path();
            write(&root.join("index.md"), index);

            let rendered = render_markdown(root)?;
            assert!(rendered.contains(expected), "{index:?}\n{rendered:?}");
            assert_eq!(fmt_text(&rendered)?, rendered, "{index:?}");
        }
        Ok(())
    }

    /// The printer writes this grid table with a row that the parser does not
    /// read as a table, so the formatter does not format the block. The line
    /// of the block is a line of the output: the reflow of the paragraph
    /// before it adds three lines.
    #[test]
    fn gives_output_line_of_block_that_is_not_formatted() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        let grid = concat!(
            "+----+----+----+\n",
            "| Big     | X  |\n",
            "+    +    +----+\n",
            "|         | Y  |\n",
            "+----+----+----+\n",
            "| a  | b  | c  |\n",
            "+----+----+----+\n",
        );
        write(
            &root.join("index.md"),
            &format!("# Root\n\n{}\n\n{grid}", ["Alpha"; 41].join(" ")),
        );

        let mut prepared = prepare_document_with_options(
            &DebugDumper::new(false),
            root,
            &root.join("index.md"),
            None,
            BrokenLinkMode::Error,
            PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let profile =
            RenderProfile::from_metadata(EffectiveFormat::Markdown, &prepared.document_metadata())?;
        let formatted = super::MarkdownRenderer::new(profile).render_document(&mut prepared)?;

        let lines: Vec<usize> = formatted
            .not_formatted
            .iter()
            .map(|block| formatted.output_line(block.line))
            .collect();
        assert_eq!(lines, [8], "{:?}", formatted.not_formatted);
        assert_eq!(formatted.text.lines().nth(7), grid.lines().next());
        Ok(())
    }

    #[test]
    fn normalizes_static_and_absolute_asset_targets_to_relative() {
        assert_eq!(
            super::rewrite_target_for_output("static/assets/cat.svg"),
            "assets/cat.svg"
        );
        assert_eq!(
            super::rewrite_target_for_output("/assets/cat.svg"),
            "assets/cat.svg"
        );
        assert_eq!(super::rewrite_target_for_output("#anchor"), "#anchor");
        assert_eq!(
            super::rewrite_target_for_output("https://example.com/file.png"),
            "https://example.com/file.png"
        );
    }
}
