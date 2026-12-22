use anyhow::{Context, Result};
use rushdown::ast::KindData;

use crate::conditional::RenderProfile;
use crate::diagram::{DiagramThemes, MermaidHtmlMode};
use crate::graph::{DocumentGraph, PreparedDocument};
use crate::html::{
    heading_text_html, html_escape, is_admonition_title_heading, render_body_with_diagnostics,
    BodyOptions, DiagramHtml, FootnoteHtml,
};
use crate::labels::Labels;

/// The footnote form from the theme parameter `footnotes`: inline bodies
/// for `sidenotes`, else endnotes. A theme without the parameter has
/// endnotes.
pub(crate) fn footnote_html(theme: &serde_json::Map<String, serde_json::Value>) -> FootnoteHtml {
    match theme
        .get("footnotes")
        .and_then(|value| value.get("name"))
        .and_then(|name| name.as_str())
    {
        Some("sidenotes") => FootnoteHtml::EndnotesWithInlineBodies,
        _ => FootnoteHtml::Endnotes,
    }
}

/// The Mermaid mode from the theme parameter `mermaid`: inline SVG for
/// `svg`, else the browser renders the diagrams. A theme without the
/// parameter has browser rendering.
pub(crate) fn mermaid_html_mode(
    theme: &serde_json::Map<String, serde_json::Value>,
) -> MermaidHtmlMode {
    match theme
        .get("mermaid")
        .and_then(|value| value.get("name"))
        .and_then(|name| name.as_str())
    {
        Some("svg") => MermaidHtmlMode::Svg,
        _ => MermaidHtmlMode::default(),
    }
}

/// `true` when the theme parameter `diagram-variants` is `both`: the
/// diagrams have a light and a dark copy. A theme without the parameter has
/// light copies only.
pub(crate) fn has_dark_diagrams(theme: &serde_json::Map<String, serde_json::Value>) -> bool {
    theme
        .get("diagram-variants")
        .and_then(|value| value.get("name"))
        .and_then(|name| name.as_str())
        == Some("both")
}

#[allow(clippy::too_many_arguments)]
pub fn build_html_document(
    template: &str,
    context: &tera::Context,
    prepared: &PreparedDocument,
    profile: &RenderProfile,
    toc: &str,
    cache: &crate::cache::Cache,
    diagram_themes: &DiagramThemes,
    dark_diagram_themes: Option<&DiagramThemes>,
    labels: &Labels,
    footnotes: FootnoteHtml,
    mermaid: MermaidHtmlMode,
) -> Result<String> {
    let options = BodyOptions {
        profile,
        labels,
        diagrams: DiagramHtml::Inline {
            cache,
            themes: diagram_themes,
            dark_themes: dark_diagram_themes,
            mermaid,
        },
        footnotes,
        extensions: Vec::new(),
    };
    let rendered = match render_body_with_diagnostics(prepared, options) {
        Ok(rendered) => rendered,
        Err((error, diagnostics)) => {
            for diagnostic in diagnostics {
                crate::diagram::report_failure(diagnostic);
            }
            return Err(error);
        }
    };
    for diagnostic in rendered.diagnostics {
        crate::diagram::report_failure(diagnostic);
    }
    let mut body = rendered.html;
    body.push_str(&rendered.footnotes);

    let mut page = context.clone();
    page.insert("body", &body);
    // The context has a copy.
    drop(body);
    page.insert("toc", toc);
    tera::Tera::one_off(template, &page, false)
        .map_err(|err| crate::theme::note_empty_theme(err.into(), &page))
        .context("failed to render HTML template")
}

pub fn build_toc(graph: &DocumentGraph, profile: &RenderProfile) -> Result<String> {
    let mut headings = Vec::new();
    for (doc_id, node_ref, shift) in graph.rendered_nodes_preorder_visible(profile)? {
        let doc = graph.document(doc_id);
        let KindData::Heading(heading) = doc.arena[node_ref].kind_data() else {
            continue;
        };
        // Skip headings used as admonition titles.
        if is_admonition_title_heading(&doc.arena, node_ref, &doc.source) {
            continue;
        }
        let classes = doc.arena[node_ref]
            .attributes()
            .get("class")
            .map(|value| value.str(&doc.source))
            .unwrap_or_default();
        let skip = classes
            .split_whitespace()
            .any(|class_name| class_name == "unlisted" || class_name == "unnumbered");
        if skip {
            continue;
        }
        let id = doc.arena[node_ref]
            .attributes()
            .get("id")
            .map(|value| value.str(&doc.source).to_string())
            .unwrap_or_default();
        headings.push((
            (heading.level() as usize + shift).min(6),
            id,
            heading_text_html(&doc.arena, node_ref, &doc.source),
        ));
    }

    let mut html = String::new();
    let mut current_level = 0usize;
    // Track whether the last <li> is still open (waiting for a potential sub-<ul>).
    let mut li_open = false;

    for (level, id, text) in headings {
        if level > current_level {
            // Going deeper: open <ul> for each new level. The first level
            // transition (0→1) opens the root <ul> with no <li> wrapper.
            // Subsequent deeper transitions nest <ul> inside the currently
            // open <li> (which we deliberately left unclosed).
            while current_level < level {
                html.push_str("<ul>\n");
                current_level += 1;
            }
        } else if level < current_level {
            // Going up: close the open <li>, then close </ul></li> pairs.
            if li_open {
                html.push_str("</li>\n");
            }
            while current_level > level {
                html.push_str("</ul>\n</li>\n");
                current_level -= 1;
            }
        } else {
            // Same level: close the previous <li>.
            if li_open {
                html.push_str("</li>\n");
            }
        }
        html.push_str(&format!(
            "<li><a href=\"#{}\">{}</a>\n",
            html_escape(&id),
            text
        ));
        li_open = true;
    }

    // Close all remaining open elements.
    if li_open {
        html.push_str("</li>\n");
    }
    while current_level > 0 {
        html.push_str("</ul>\n");
        current_level -= 1;
        if current_level > 0 {
            html.push_str("</li>\n");
        }
    }
    Ok(html)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use anyhow::Result;
    use tempfile::TempDir;

    use super::{
        build_html_document, build_toc, footnote_html, has_dark_diagrams, mermaid_html_mode,
    };
    use crate::cache::Cache;
    use crate::cli::BrokenLinkMode;
    use crate::conditional::{EffectiveFormat, RenderProfile};
    use crate::debug::DebugDumper;
    use crate::diagram::{DiagramThemes, MermaidHtmlMode};
    use crate::graph::prepare_document;
    use crate::html::FootnoteHtml;

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn html_profile() -> RenderProfile {
        RenderProfile::from_metadata(EffectiveFormat::Html, &serde_json::Map::new()).unwrap()
    }

    #[test]
    fn toc_skips_admonition_titles_and_unlisted_headings() {
        let temp = TempDir::new().unwrap();
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            concat!(
                "# Root\n\n",
                ":::note\n",
                "## Hidden Admonition Heading\n",
                "Some note.\n",
                ":::\n\n",
                "## Visible\n\n",
                "### Hidden In Toc {.unlisted}\n",
            ),
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )
        .unwrap();

        let profile = html_profile();
        let toc = build_toc(prepared.graph(), &profile).unwrap();
        assert!(toc.contains("Root"));
        assert!(toc.contains("Visible"));
        assert!(!toc.contains("Hidden Admonition Heading"));
        assert!(!toc.contains("Hidden In Toc"));
    }

    #[test]
    fn toc_resolves_backslash_escapes_and_entities() {
        let temp = TempDir::new().unwrap();
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            "# \\*x\\* &copy; &#169; &lt;b&gt;\n",
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )
        .unwrap();

        let toc = build_toc(prepared.graph(), &html_profile()).unwrap();
        assert!(toc.contains("*x* © © &lt;b&gt;"), "{toc}");
    }

    #[test]
    fn renders_endnotes_for_single_page_html() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            "# Root\n\nText with note[^a].\n\n[^a]: Footnote body\n",
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let profile = html_profile();
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &profile,
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &crate::labels::english(),
            FootnoteHtml::Endnotes,
            MermaidHtmlMode::default(),
        )?;

        assert!(html.contains("class=\"footnote-ref\""));
        assert!(html.contains("<div class=\"footnotes\" role=\"doc-endnotes\">"));
        assert!(html.contains("class=\"footnote-backref\""));
        Ok(())
    }

    #[test]
    fn wraps_tables_in_scroll_container() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            "# Root\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nTable: Caption\n\n| C |\n|---|\n| 3 |\n",
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let profile = html_profile();
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &profile,
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &crate::labels::english(),
            FootnoteHtml::Endnotes,
            MermaidHtmlMode::default(),
        )?;

        assert!(
            html.contains("<div class=\"table-wrap\">\n<table>"),
            "{html}"
        );
        assert!(html.contains("</table>\n</div>"), "{html}");
        assert_eq!(
            html.matches("<div class=\"table-wrap\">").count(),
            2,
            "{html}"
        );
        let caption = html.find("</figcaption>").expect("no figcaption");
        let wrap = html.rfind("<div class=\"table-wrap\">").unwrap();
        let figure_end = html.find("</figure>").expect("no figure");
        assert!(caption < wrap && wrap < figure_end, "{html}");
        Ok(())
    }

    #[test]
    fn search_index_hrefs_point_to_rendered_ids() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            concat!(
                "# Root\n\n",
                ":::note\n",
                "# Result\n",
                "Admonition text.\n",
                ":::\n\n",
                "## Next\n\nMore text.\n",
            ),
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let profile = html_profile();
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &profile,
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &crate::labels::english(),
            FootnoteHtml::Endnotes,
            MermaidHtmlMode::default(),
        )?;
        let index = crate::search_index::build_search_index(&prepared, &profile)?;
        let entries: Vec<serde_json::Value> = serde_json::from_str(&index)?;

        assert!(!entries.is_empty());
        for entry in &entries {
            let href = entry["href"].as_str().unwrap();
            let id = href.strip_prefix('#').unwrap();
            assert!(
                html.contains(&format!("id=\"{id}\"")),
                "search entry {href} has no target in the HTML"
            );
        }
        let root_entry = entries.iter().find(|e| e["href"] == "#root").unwrap();
        assert!(root_entry["body"]
            .as_str()
            .unwrap()
            .contains("Result Admonition text."));
        Ok(())
    }

    #[test]
    fn admonition_without_heading_gets_label_title() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            ":::warning\nText.\n:::\n\n:::note\nText.\n:::\n",
        );
        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let mut labels = crate::theme::Theme::embedded("default").labels("ru")?;
        labels.note = "<A & B>".to_string();
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &html_profile(),
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &labels,
            FootnoteHtml::Endnotes,
            MermaidHtmlMode::default(),
        )?;
        assert!(
            html.contains(
                "<div class=\"admonition warning\"><p class=\"admonition-title\">Предупреждение</p>\n<p>Text.</p>"
            ),
            "{html}"
        );
        assert!(
            html.contains("<p class=\"admonition-title\">&lt;A &amp; B&gt;</p>"),
            "{html}"
        );
        Ok(())
    }

    #[test]
    fn admonition_title_keeps_explicit_id() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            "# Root\n\n[t](#tipid)\n\n:::tip\n## Tip {#tipid}\n\nText.\n:::\n",
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let profile = html_profile();
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &profile,
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &crate::labels::english(),
            FootnoteHtml::Endnotes,
            MermaidHtmlMode::default(),
        )?;

        assert!(
            html.contains("<p class=\"admonition-title\" id=\"tipid\">Tip</p>"),
            "{html}"
        );
        Ok(())
    }

    #[test]
    fn footnote_html_reads_the_footnotes_parameter() {
        let theme = |name: &str| {
            let mut map = serde_json::Map::new();
            map.insert("footnotes".into(), serde_json::json!({ "name": name }));
            map
        };
        for map in [serde_json::Map::new(), theme("endnotes"), theme("popup")] {
            assert!(matches!(footnote_html(&map), FootnoteHtml::Endnotes));
        }
        assert!(matches!(
            footnote_html(&theme("sidenotes")),
            FootnoteHtml::EndnotesWithInlineBodies
        ));
        let defaults = crate::theme::Theme::embedded("default")
            .parameters()
            .unwrap();
        assert!(matches!(footnote_html(&defaults), FootnoteHtml::Endnotes));
    }

    #[test]
    fn mermaid_html_mode_reads_the_mermaid_parameter() {
        let theme = |name: &str| {
            let mut map = serde_json::Map::new();
            map.insert("mermaid".into(), serde_json::json!({ "name": name }));
            map
        };
        let defaults = crate::theme::Theme::embedded("default")
            .parameters()
            .unwrap();
        for map in [
            serde_json::Map::new(),
            theme("client"),
            theme("png"),
            defaults,
        ] {
            assert!(matches!(
                mermaid_html_mode(&map),
                MermaidHtmlMode::ClientSide { .. }
            ));
        }
        assert!(matches!(
            mermaid_html_mode(&theme("svg")),
            MermaidHtmlMode::Svg
        ));
    }

    #[test]
    fn has_dark_diagrams_reads_the_diagram_variants_parameter() {
        let theme = |name: &str| {
            let mut map = serde_json::Map::new();
            map.insert(
                "diagram-variants".into(),
                serde_json::json!({ "name": name }),
            );
            map
        };
        let defaults = crate::theme::Theme::embedded("default")
            .parameters()
            .unwrap();
        for map in [
            serde_json::Map::new(),
            theme("light"),
            theme("dark"),
            defaults,
        ] {
            assert!(!has_dark_diagrams(&map));
        }
        assert!(has_dark_diagrams(&theme("both")));
    }

    #[test]
    fn renders_footnote_bodies_with_inline_bodies() -> Result<()> {
        let temp = TempDir::new()?;
        let root = temp.path();
        write(
            &root.join("doc/index.md"),
            "# Root\n\nText with note[^a].\n\n[^a]: Footnote body\n",
        );

        let prepared = prepare_document(
            &DebugDumper::new(false),
            root,
            &root.join("doc/index.md"),
            Some("test"),
            BrokenLinkMode::Error,
        )?;
        let html = build_html_document(
            "{{ body }}",
            &tera::Context::new(),
            &prepared,
            &html_profile(),
            "",
            &Cache::new(None, true)?,
            &DiagramThemes::default(),
            None,
            &crate::labels::english(),
            FootnoteHtml::EndnotesWithInlineBodies,
            MermaidHtmlMode::default(),
        )?;

        assert!(
            html.contains(
                "role=\"doc-noteref\">1</a></sup><span class=\"footnote-body\" hidden>\
                 Footnote body</span>"
            ),
            "{html}"
        );
        assert!(
            html.contains("<li id=\"fn:1\"><p>Footnote body</p>"),
            "{html}"
        );
        Ok(())
    }
}
