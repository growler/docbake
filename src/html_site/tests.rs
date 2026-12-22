use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::cache::Cache;
use crate::cli::BrokenLinkMode;
use crate::conditional::{EffectiveFormat, RenderProfile};
use crate::debug::DebugDumper;
use crate::diagram::{DiagramThemes, MermaidHtmlMode};
use crate::graph::prepare_document;
use crate::html::FootnoteHtml;

use super::path_utils::compute_relative_href;
use super::{build_multi_page_html, build_multi_page_plan, RenderedPage};

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn write_custom_base_fixture(root: &TempDir) -> (PathBuf, PathBuf, PathBuf) {
    let base_dir = root.path().to_path_buf();
    let root_doc = base_dir.join("docs/index.md");
    let part_doc = base_dir.join("docs/nested/part.md");
    let guide_doc = base_dir.join("shared/guide.md");

    write(
        &root_doc,
        "# Root\n\n[Guide](/shared/guide.md#sec)\n\n:::include\n# [Part](nested/part.md)\n:::\n",
    );
    write(
        &part_doc,
        "# Part\n\n[Guide From Part](/shared/guide.md#sec)\n\n:::include\n# [Guide](/shared/guide.md)\n:::\n",
    );
    write(&guide_doc, "# Guide\n\n## Section {#sec}\n");

    let canonical_base_dir = base_dir.canonicalize().unwrap();
    let canonical_root_doc = root_doc.canonicalize().unwrap();
    let root_source_dir = canonical_root_doc.parent().unwrap().to_path_buf();
    (canonical_base_dir, canonical_root_doc, root_source_dir)
}

fn page_html<'a>(pages: &'a [RenderedPage], path: &str) -> &'a str {
    let path = Path::new(path);
    pages
        .iter()
        .find(|page| page.path == path)
        .map(|page| page.html.as_str())
        .unwrap()
}

fn html_profile() -> RenderProfile {
    RenderProfile::from_metadata(EffectiveFormat::Html, &serde_json::Map::new()).unwrap()
}

#[test]
fn relative_href_same_dir() {
    assert_eq!(
        compute_relative_href(Path::new("index.html"), Path::new("document.html")),
        "document.html"
    );
}

#[test]
fn relative_href_into_subdir() {
    assert_eq!(
        compute_relative_href(Path::new("index.html"), Path::new("builder/index.html")),
        "builder/index.html"
    );
}

#[test]
fn relative_href_up_from_subdir() {
    assert_eq!(
        compute_relative_href(Path::new("builder/index.html"), Path::new("index.html")),
        "../index.html"
    );
}

#[test]
fn relative_href_sibling_in_subdir() {
    assert_eq!(
        compute_relative_href(
            Path::new("builder/config.html"),
            Path::new("builder/formats.html")
        ),
        "formats.html"
    );
}

#[test]
fn relative_href_cross_dirs() {
    assert_eq!(
        compute_relative_href(Path::new("builder/config.html"), Path::new("document.html")),
        "../document.html"
    );
}

#[test]
fn plan_handles_docs_outside_root_source_with_custom_base() {
    let temp = TempDir::new().unwrap();
    let (base_dir, root_doc, root_source_dir) = write_custom_base_fixture(&temp);
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let profile = html_profile();
    let plan = build_multi_page_plan(&prepared, &profile, &root_source_dir, &base_dir).unwrap();
    let paths: Vec<PathBuf> = plan.pages.iter().map(|p| p.output_path.clone()).collect();

    assert!(paths.contains(&PathBuf::from("index.html")));
    assert!(paths.contains(&PathBuf::from("nested/part.html")));
    assert!(paths.contains(&PathBuf::from("shared/guide.html")));
}

#[test]
fn rewrites_absolute_markdown_links_with_custom_base() {
    let temp = TempDir::new().unwrap();
    let (base_dir, root_doc, _root_source_dir) = write_custom_base_fixture(&temp);
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let context = tera::Context::new();
    let cache = Cache::new(None, true).unwrap();
    let profile = html_profile();
    let pages = build_multi_page_html(
        "{{ body }}",
        &context,
        &prepared,
        &profile,
        &base_dir,
        &cache,
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let root_html = page_html(&pages, "index.html");
    let part_html = page_html(&pages, "nested/part.html");

    assert!(root_html.contains("href=\"shared/guide.html#sec\""));
    assert!(part_html.contains("href=\"../shared/guide.html#sec\""));
}

#[test]
fn renders_page_footnotes_in_multi_page_output() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write(
        &root.join("doc/index.md"),
        "# Root\n\nText[^note].\n\n[^note]: Footnote body\n",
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
    let pages = build_multi_page_html(
        "{{ body }}",
        &tera::Context::new(),
        &prepared,
        &profile,
        root,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let root_html = page_html(&pages, "index.html");
    assert!(root_html.contains("class=\"footnote-ref\""));
    assert!(root_html.contains("<div class=\"footnotes\" role=\"doc-endnotes\">"));
    assert!(root_html.contains("class=\"footnote-backref\""));
}

#[test]
fn wraps_tables_in_scroll_container_in_multi_page_output() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write(
        &root.join("doc/index.md"),
        "# Root\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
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
    let pages = build_multi_page_html(
        "{{ body }}",
        &tera::Context::new(),
        &prepared,
        &profile,
        root,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let root_html = page_html(&pages, "index.html");
    assert!(
        root_html.contains("<div class=\"table-wrap\">\n<table>"),
        "{root_html}"
    );
    assert!(root_html.contains("</table>\n</div>"), "{root_html}");
}

#[test]
fn builds_expanded_and_intra_page_toc_for_current_page() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write(
        &root.join("doc/index.md"),
        "# Root\n\n:::include\n# [Part](part.md)\n:::\n",
    );
    write(&root.join("doc/part.md"), "# Part\n\n## Inside\n");

    let prepared = prepare_document(
        &DebugDumper::new(false),
        root,
        &root.join("doc/index.md"),
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();
    let profile = html_profile();
    let pages = build_multi_page_html(
        "{{ toc_expanded }}\n---\n{{ toc_page }}",
        &tera::Context::new(),
        &prepared,
        &profile,
        root,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let part_html = page_html(&pages, "part.html");
    assert!(part_html.contains("<li class=\"current\"><a href=\"part.html\">Part</a>"));
    assert!(part_html.contains("href=\"#inside\""));
    assert!(part_html.contains("Inside"));
    assert!(!part_html.contains("href=\"#part\""));
}

#[test]
fn expanded_toc_does_not_double_open_heading_lists() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write(
        &root.join("doc/index.md"),
        "# Root\n\n## Intro\n\n### Detail\n\n:::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
    );
    write(&root.join("doc/a.md"), "# A\n\n## Inside A\n");
    write(&root.join("doc/b.md"), "# B\n");

    let prepared = prepare_document(
        &DebugDumper::new(false),
        root,
        &root.join("doc/index.md"),
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();
    let pages = build_multi_page_html(
        "{{ toc_expanded }}",
        &tera::Context::new(),
        &prepared,
        &html_profile(),
        root,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let toc = page_html(&pages, "index.html").trim();
    let expected = "<ul>\n\
<li class=\"current\"><a href=\"index.html\">Root</a>\n\
<ul>\n\
<li><a href=\"index.html#intro\">Intro</a>\n\
<ul>\n\
<li><a href=\"index.html#detail\">Detail</a>\n\
</li>\n\
</ul>\n\
</li>\n\
</ul>\n\
</li>\n\
<li><a href=\"a.html\">A</a>\n\
<ul>\n\
<li><a href=\"a.html#inside-a\">Inside A</a>\n\
</li>\n\
</ul>\n\
</li>\n\
<li><a href=\"b.html\">B</a>\n\
</li>\n\
</ul>";
    assert_eq!(toc, expected);
}

#[test]
fn heading_tocs_handle_level_jumps() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write(
        &root.join("doc/index.md"),
        "# Root\n\n### Deep\n\n## Two\n\n#### Four\n\n:::include\n# [A](a.md)\n:::\n",
    );
    write(&root.join("doc/a.md"), "# A\n");

    let prepared = prepare_document(
        &DebugDumper::new(false),
        root,
        &root.join("doc/index.md"),
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();
    let pages = build_multi_page_html(
        "{{ toc_expanded }}---\n{{ toc_page }}",
        &tera::Context::new(),
        &prepared,
        &html_profile(),
        root,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let html = page_html(&pages, "index.html");
    let (expanded, page) = html.split_once("---\n").unwrap();
    let headings = "<li><a href=\"index.html#deep\">Deep</a>\n\
</li>\n\
<li><a href=\"index.html#two\">Two</a>\n\
<ul>\n\
<li><a href=\"index.html#four\">Four</a>\n\
</li>\n\
</ul>\n\
</li>\n";
    let expected_expanded = format!(
        "<ul>\n<li class=\"current\"><a href=\"index.html\">Root</a>\n<ul>\n{headings}\
</ul>\n</li>\n<li><a href=\"a.html\">A</a>\n</li>\n</ul>\n"
    );
    assert_eq!(expanded, expected_expanded);
    assert_eq!(
        page,
        format!("<ul>\n{}</ul>\n", headings.replace("index.html#", "#"))
    );
}

#[test]
fn writes_root_page_as_index_html() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    write(
        &base_dir.join("guide.md"),
        "# Guide {#top}\n\n:::include\n# [Ch1](ch1.md)\n# [Sub](sub/index.md)\n:::\n",
    );
    write(
        &base_dir.join("ch1.md"),
        "# Ch1\n\n[Root](guide.md) [Top](guide.md#top) [Sub](sub/index.md)\n",
    );
    write(
        &base_dir.join("sub/index.md"),
        "# Sub\n\n[Root](../guide.md#top)\n",
    );
    let root_doc = base_dir.join("guide.md");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let profile = html_profile();
    let plan = build_multi_page_plan(&prepared, &profile, &base_dir, &base_dir).unwrap();
    let paths: Vec<PathBuf> = plan.pages.iter().map(|p| p.output_path.clone()).collect();
    assert_eq!(
        paths,
        vec![
            PathBuf::from("index.html"),
            PathBuf::from("ch1.html"),
            PathBuf::from("sub/index.html")
        ]
    );

    let context = tera::Context::new();
    let cache = Cache::new(None, true).unwrap();
    let pages = build_multi_page_html(
        "{{ body }}",
        &context,
        &prepared,
        &profile,
        &base_dir,
        &cache,
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();
    let ch1_html = page_html(&pages, "ch1.html");
    assert!(ch1_html.contains("href=\"index.html\""), "{ch1_html}");
    assert!(ch1_html.contains("href=\"index.html#top\""), "{ch1_html}");
    assert!(ch1_html.contains("href=\"sub/index.html\""), "{ch1_html}");
    let sub_html = page_html(&pages, "sub/index.html");
    assert!(
        sub_html.contains("href=\"../index.html#top\""),
        "{sub_html}"
    );
}

#[test]
fn root_page_keeps_its_name_when_index_md_is_included() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    write(
        &base_dir.join("guide.md"),
        "# Guide\n\n:::include\n# [Index](index.md)\n:::\n",
    );
    write(&base_dir.join("index.md"), "# Index\n");
    let root_doc = base_dir.join("guide.md");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let profile = html_profile();
    let plan = build_multi_page_plan(&prepared, &profile, &base_dir, &base_dir).unwrap();
    let paths: Vec<PathBuf> = plan.pages.iter().map(|p| p.output_path.clone()).collect();
    assert_eq!(
        paths,
        vec![PathBuf::from("guide.html"), PathBuf::from("index.html")]
    );
}

#[test]
fn keeps_root_page_with_only_an_include_block() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    write(
        &base_dir.join("b/index.md"),
        "---\ntitle: Book\n---\n\n:::include\n# [Ch1](ch1.md)\n:::\n",
    );
    write(&base_dir.join("b/ch1.md"), "# Ch1\n");
    let root_doc = base_dir.join("b/index.md");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let profile = html_profile();
    let root_dir = base_dir.join("b");
    let plan = build_multi_page_plan(&prepared, &profile, &root_dir, &base_dir).unwrap();
    let paths: Vec<PathBuf> = plan.pages.iter().map(|p| p.output_path.clone()).collect();
    assert_eq!(
        paths,
        vec![PathBuf::from("index.html"), PathBuf::from("ch1.html")]
    );
    assert_eq!(plan.pages[0].title, "Book");
}

#[test]
fn keeps_heading_fragment_of_link_by_title() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    let root_doc = base_dir.join("index.md");
    write(
        &root_doc,
        "# Root\n\n[x](b.md \"Plain heading\")\n\n[z](b.md)\n\n:::include\n# [B](b.md)\n:::\n",
    );
    write(&base_dir.join("b.md"), "# B\n\n## Plain heading\n");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let context = tera::Context::new();
    let cache = Cache::new(None, true).unwrap();
    let pages = build_multi_page_html(
        "{{ body }}",
        &context,
        &prepared,
        &html_profile(),
        &base_dir,
        &cache,
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let root_html = page_html(&pages, "index.html");
    assert!(
        root_html.contains("href=\"b.html#plain-heading\""),
        "{root_html}"
    );
    assert!(root_html.contains("href=\"b.html\""), "{root_html}");
}

#[test]
fn plan_skips_include_blocks_hidden_by_conditions() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    let root_doc = base_dir.join("index.md");
    write(
        &root_doc,
        "# Root\n\n:::{.include if-variant=\"enterprise\"}\n# [License](license.md)\n:::\n\n\
         :::{.include if-format=\"pdf\"}\n# [Print](printonly.md)\n:::\n\n\
         :::include\n# [Shown](shown.md)\n:::\n",
    );
    write(&base_dir.join("license.md"), "# License\n");
    write(&base_dir.join("printonly.md"), "# Print\n");
    write(&base_dir.join("shown.md"), "# Shown\n");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();

    let profile = html_profile();
    let plan = build_multi_page_plan(&prepared, &profile, &base_dir, &base_dir).unwrap();
    let paths: Vec<PathBuf> = plan.pages.iter().map(|p| p.output_path.clone()).collect();
    assert_eq!(
        paths,
        vec![PathBuf::from("index.html"), PathBuf::from("shown.html")]
    );
}

#[test]
fn keeps_graph_target_of_link_to_hidden_include_in_warn_mode() {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    let root_doc = base_dir.join("index.md");
    write(
        &root_doc,
        "# Root\n\nSee [license](license.md).\n\n\
         :::{.include if-variant=\"enterprise\"}\n# [License](license.md)\n:::\n",
    );
    write(&base_dir.join("license.md"), "# License\n");
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &root_doc,
        Some("test"),
        BrokenLinkMode::Warn,
    )
    .unwrap();

    let context = tera::Context::new();
    let cache = Cache::new(None, true).unwrap();
    let pages = build_multi_page_html(
        "{{ body }}",
        &context,
        &prepared,
        &html_profile(),
        &base_dir,
        &cache,
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        FootnoteHtml::Endnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap();

    let paths: Vec<&Path> = pages.iter().map(|p| p.path.as_path()).collect();
    assert_eq!(paths, vec![Path::new("index.html")]);
    let root_html = page_html(&pages, "index.html");
    assert!(!root_html.contains("license.html"), "{root_html}");
}

/// Builds the site of the files `files` (path, text) in a new project with
/// the root file `index.md`.
fn build_site(files: &[(&str, &str)], footnotes: FootnoteHtml) -> Vec<RenderedPage> {
    let temp = TempDir::new().unwrap();
    let base_dir = temp.path().canonicalize().unwrap();
    for (path, text) in files {
        write(&base_dir.join(path), text);
    }
    let prepared = prepare_document(
        &DebugDumper::new(false),
        &base_dir,
        &base_dir.join("index.md"),
        Some("test"),
        BrokenLinkMode::Error,
    )
    .unwrap();
    build_multi_page_html(
        "{{ body }}",
        &tera::Context::new(),
        &prepared,
        &html_profile(),
        &base_dir,
        &Cache::new(None, true).unwrap(),
        &DiagramThemes::default(),
        None,
        &crate::labels::english(),
        footnotes,
        MermaidHtmlMode::default(),
    )
    .unwrap()
}

/// Gives `html` without the `footnote-body` spans.
fn without_footnote_bodies(html: &str) -> String {
    const OPEN: &str = "<span class=\"footnote-body\" hidden>";
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find(OPEN) {
        out.push_str(&rest[..start]);
        rest = &rest[start + OPEN.len()..];
        let mut depth = 1;
        while depth > 0 {
            let close = rest.find("</span>").unwrap();
            match rest.find("<span").filter(|&open| open < close) {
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

const SIDENOTE_FILES: &[(&str, &str)] = &[
    (
        "index.md",
        "# Root\n\nText[^two] and[^list] and[^ids] and[^outer] and[^loop].\n\n\
         [^two]: One.\n\n    Two.\n\n\
         [^list]: Items:\n\n    - a\n    - b\n\n\
         [^ids]: A [s]{#sp}.\n\n\
         [^outer]: See[^inner].\n\n\
         [^inner]: Inner.\n\n\
         [^loop]: Loop[^two].\n\n\
         :::include\n# [Part](sub/part.md)\n:::\n",
    ),
    (
        "sub/part.md",
        "# Part\n\nMore[^p] and again[^p].\n\n\
         [^p]: Part note, see [Root](../index.md)[^q].\n\n\
         [^q]: Q note.\n",
    ),
];

#[test]
fn sidenotes_write_inline_bodies_in_multi_page_output() {
    let pages = build_site(SIDENOTE_FILES, FootnoteHtml::EndnotesWithInlineBodies);
    let root_html = page_html(&pages, "index.html");
    let sup = |n: usize| {
        format!(
            "<sup id=\"fnref:{n}\"><a href=\"#fn:{n}\" class=\"footnote-ref\" \
             role=\"doc-noteref\">{n}</a></sup>"
        )
    };
    let (text, list) = root_html
        .split_once("<div class=\"footnotes\"")
        .expect(root_html);
    assert!(
        text.contains(&format!(
            "{}<span class=\"footnote-body\" hidden>One.<br>Two.</span>",
            sup(1)
        )),
        "{root_html}"
    );
    // A definition with a list has no inline body.
    assert!(text.contains(&format!("{} and", sup(2))), "{root_html}");
    // The inline body has no `id`; the footnote list keeps it.
    assert!(
        text.contains(&format!(
            "{}<span class=\"footnote-body\" hidden>A <span>s</span>.</span>",
            sup(3)
        )),
        "{root_html}"
    );
    assert_eq!(root_html.matches("id=\"sp\"").count(), 1, "{root_html}");
    // A nested reference is only its `<sup>`; a footnote with references
    // only in footnote definitions has no inline body.
    assert!(
        text.contains(&format!(
            "{}<span class=\"footnote-body\" hidden>See<sup><a href=\"#fn:6\" \
             class=\"footnote-ref\" role=\"doc-noteref\">6</a></sup>.</span>",
            sup(4)
        )),
        "{root_html}"
    );
    assert!(
        text.contains(&format!(
            "{}<span class=\"footnote-body\" hidden>Loop<sup><a href=\"#fn:1\" \
             class=\"footnote-ref\" role=\"doc-noteref\">1</a></sup>.</span>",
            sup(5)
        )),
        "{root_html}"
    );
    assert!(!text.contains("Inner."), "{root_html}");
    assert_eq!(text.matches("footnote-body").count(), 4, "{root_html}");
    assert!(!list.contains("footnote-body"), "{root_html}");

    // An included page numbers its footnotes from 1, and each reference
    // gets the inline body. A link in the body resolves against the page
    // and a nested reference uses the page numbers.
    let part_html = page_html(&pages, "sub/part.html");
    for ref_index in [1, 2] {
        let reference = format!(
            "<sup id=\"fnref:{ref_index}\"><a href=\"#fn:1\" class=\"footnote-ref\" \
             role=\"doc-noteref\">1</a></sup><span class=\"footnote-body\" hidden>Part note, \
             see <a href=\"../index.html\">Root</a><sup><a href=\"#fn:2\" \
             class=\"footnote-ref\" role=\"doc-noteref\">2</a></sup>.</span>"
        );
        assert!(part_html.contains(&reference), "{part_html}");
    }
}

#[test]
fn endnotes_output_is_sidenotes_output_without_inline_bodies() {
    let endnotes = build_site(SIDENOTE_FILES, FootnoteHtml::Endnotes);
    let sidenotes = build_site(SIDENOTE_FILES, FootnoteHtml::EndnotesWithInlineBodies);
    assert_eq!(endnotes.len(), sidenotes.len());
    for (endnote_page, sidenote_page) in endnotes.iter().zip(&sidenotes) {
        assert_eq!(endnote_page.path, sidenote_page.path);
        assert!(!endnote_page.html.contains("footnote-body"));
        assert!(sidenote_page.html.contains("footnote-body"));
        assert_eq!(
            endnote_page.html,
            without_footnote_bodies(&sidenote_page.html)
        );
    }
}
