use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::code_block_attribute::code_block_attribute_parser_extension;
use crate::diagram::{diagram_parser_extension, DiagramParserOptions};
use crate::labels::Labels;
use anyhow::{bail, Context, Result};
use rushdown::parser::{self, ParserExtension};
use rushdown_definition_list::definition_list_parser_extension;
use rushdown_footnote::footnote_parser_extension;
use rushdown_meta::meta_parser_extension;
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::graph::resolve::static_asset_path;
use crate::DebugDumper;

pub(crate) fn markdown_parser() -> parser::Parser {
    parser::Parser::with_extensions(
        parser::Options {
            attributes: true,
            auto_heading_ids: false,
            ..Default::default()
        },
        parser::gfm(crate::email_autolink::gfm_options())
            .and(crate::email_autolink::email_autolink_parser_extension())
            .and(meta_parser_extension())
            .and(definition_list_parser_extension())
            .and(footnote_parser_extension())
            .and(rushdown_link_attribute::link_attribute_parser_extension())
            .and(crate::bracketed_span::bracketed_span_parser_extension())
            .and(rushdown_fenced_div::fenced_div_parser_extension())
            .and(code_block_attribute_parser_extension())
            .and(crate::grid_table::grid_table_parser_extension())
            .and(crate::multiline_table::multiline_table_parser_extension())
            .and(crate::table_cell_breaks::table_cell_break_transformer_extension())
            .and(diagram_parser_extension(DiagramParserOptions::default())),
        // NOTE: caption_parser_extension is intentionally omitted here.
        // The caption AST transformer is run as a post-parse step in
        // graph/build.rs after the image-to-diagram transform, so that
        // Figure: captions can match both code-block diagrams and
        // file-based diagram images (.puml, .mmd).
    )
}

/// Run `typst compile`. `font_dir` is the theme font directory, which is
/// given to Typst with `--font-path`.
pub(crate) fn compile_typst(input: &Path, output: &Path, font_dir: Option<&Path>) -> Result<()> {
    let status = typst_compile_command(input, output, font_dir)
        .status()
        .with_context(|| "failed to start `typst compile`")?;
    if !status.success() {
        bail!("`typst compile` failed with status {status}");
    }
    Ok(())
}

fn typst_compile_command(input: &Path, output: &Path, font_dir: Option<&Path>) -> Command {
    let mut command = Command::new("typst");
    command.arg("compile");
    if let Some(dir) = font_dir {
        command.arg("--font-path").arg(dir);
    }
    command.arg(input).arg(output);
    command
}

pub(crate) fn copy_assets(
    base_dir: &Path,
    output_root: &Path,
    assets: &HashSet<PathBuf>,
    logger: &DebugDumper,
) -> Result<()> {
    for asset in assets {
        let rel = static_asset_path(base_dir, asset)?;
        let target = output_root.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        fs::copy(asset, &target).with_context(|| {
            format!("failed to copy {} to {}", asset.display(), target.display())
        })?;
        logger.log(format!(
            "copied {} -> {}",
            asset.display(),
            target.display()
        ));
    }
    Ok(())
}

/// Build a Tera template context from document front-matter metadata,
/// optional CSS content, and the `theme` parameter namespace.
pub(crate) fn build_template_context(
    metadata: &JsonMap<String, JsonValue>,
    style: Option<&str>,
    theme: &JsonMap<String, JsonValue>,
    labels: &Labels,
) -> Result<tera::Context> {
    let mut data = metadata.clone();

    // Normalize author/authors: if `author` is a string, also provide
    // `authors` as a single-element array, and vice versa.
    if let Some(author) = data.get("author").cloned() {
        match &author {
            JsonValue::String(name) => {
                data.entry("authors")
                    .or_insert_with(|| JsonValue::Array(vec![JsonValue::String(name.clone())]));
            }
            JsonValue::Array(values) => {
                let names = values
                    .iter()
                    .filter_map(|value| value.as_str())
                    .collect::<Vec<_>>();
                data.entry("authors")
                    .or_insert_with(|| JsonValue::from(names.clone()));
                data.insert("author".to_string(), JsonValue::String(names.join(", ")));
            }
            _ => {}
        }
    }
    data.insert(
        "front_matter".to_string(),
        JsonValue::Object(metadata.clone()),
    );

    let mut context = tera::Context::from_serialize(&JsonValue::Object(data))
        .context("failed to build template context")?;
    if context.get("lang").is_none() {
        context.insert("lang", "en");
    }
    // Theme parameters from `theme.yaml` and `--theme-set`.
    context.insert("theme", theme);
    // The words of `labels.yaml` for the document language.
    context.insert("labels", labels);
    // Inject CSS content.
    if let Some(css) = style {
        context.insert("style", css);
    }
    // asset_prefix defaults to empty; multi-page renderer overrides per page.
    context.insert("asset_prefix", "");
    // live_update defaults to empty; the serve command injects a JS snippet.
    context.insert("live_update", "");
    Ok(context)
}

/// Render a Typst/PDF template with Tera.
///
/// `template` is the Tera template source string (not a file path).
pub(crate) fn render_pdf_template(
    template: &str,
    context: &tera::Context,
    body: &str,
) -> Result<String> {
    let mut context = context.clone();
    context.insert("body", body);
    if let Some(lang) = context.get("lang").and_then(|value| value.as_str()) {
        let (lang_code, region) = split_lang_tag(lang);
        context.insert("lang", &lang_code);
        if let Some(region) = region {
            context.insert("region", &region);
        }
    }
    let mut tera = tera::Tera::default();
    tera.register_filter("typst_string", typst_string);
    tera.register_filter("typst_date", typst_date);
    tera.render_str(template, &context, false)
        .map_err(|err| crate::theme::note_empty_theme(err.into(), &context))
        .context("failed to render PDF template")
}

/// Tera filter `typst_string`: convert a value to text and escape it for a
/// Typst string literal.
fn typst_string(value: tera::Value, _: tera::Kwargs, _: &tera::State) -> String {
    format!("{value}")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

/// Tera filter `typst_date`: convert a `YYYY-MM-DD` date to a Typst
/// `datetime(...)` expression. Other values give `auto`.
fn typst_date(value: tera::Value, _: tera::Kwargs, _: &tera::State) -> String {
    match value.as_str().and_then(parse_date) {
        Some((year, month, day)) => format!("datetime(year: {year}, month: {month}, day: {day})"),
        None => "auto".to_string(),
    }
}

/// Parse a valid `YYYY-MM-DD` date to year, month, and day.
fn parse_date(date: &str) -> Option<(u32, u32, u32)> {
    let mut parts = date.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (year, month, day) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=days).contains(&day).then_some((year, month, day))
}

fn split_lang_tag(value: &str) -> (String, Option<String>) {
    match value.split_once('-') {
        Some((lang, region)) => (lang.to_string(), Some(region.to_string())),
        None => (value.to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use serde_json::Map as JsonMap;

    use super::{build_template_context, render_pdf_template, typst_compile_command};
    use crate::cli::OutputFormat;
    use crate::theme::Theme;

    #[test]
    fn typst_command_passes_font_path() {
        let command = typst_compile_command(
            Path::new("in.typ"),
            Path::new("out.pdf"),
            Some(Path::new("fonts")),
        );
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(
            args,
            ["compile", "--font-path", "fonts", "in.typ", "out.pdf"]
        );
    }

    #[test]
    fn typst_command_without_font_dir() {
        let command = typst_compile_command(Path::new("in.typ"), Path::new("out.pdf"), None);
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["compile", "in.typ", "out.pdf"]);
    }

    /// Compiles the default theme template with each font set and no
    /// system fonts. Typst must find each font family of the template in
    /// the theme fonts.
    #[test]
    fn default_theme_pdf_uses_bundled_fonts() {
        if which::which("typst").is_err() {
            eprintln!("skipping default_theme_pdf_uses_bundled_fonts: typst not found on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        for set in [
            "academic",
            "corporate",
            "versatile",
            "contemporary",
            "neutral",
        ] {
            let theme = Theme::resolve(None, &[format!("fonts={set}")]).unwrap();
            let mut metadata = JsonMap::new();
            metadata.insert("title".into(), "Fonts".into());
            let context = build_template_context(
                &metadata,
                None,
                &theme.parameters().unwrap(),
                &crate::labels::english(),
            )
            .unwrap();
            let template = theme.template_for(OutputFormat::Pdf).unwrap();
            let body = "= Heading\n\nText _italic_ *bold*.\n\n#inline-code(\"a != b\")\n";
            let typst = render_pdf_template(&template, &context, body).unwrap();
            let input = dir.path().join(format!("{set}.typ"));
            std::fs::write(&input, typst).unwrap();
            let fonts = theme.font_dir().unwrap().unwrap();
            let output = typst_compile_command(
                &input,
                &dir.path().join(format!("{set}.pdf")),
                Some(fonts.path()),
            )
            .arg("--ignore-system-fonts")
            .output()
            .unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{set}: {stderr}");
            assert!(!stderr.contains("unknown font family"), "{set}: {stderr}");
        }
    }

    /// Puts an admonition after a varied number of filler paragraphs, so
    /// that for some counts the title bar falls at the bottom of a page.
    /// The title bar and the body must be on the same page.
    #[test]
    fn default_theme_pdf_keeps_admonition_title_with_body() {
        if which::which("typst").is_err() {
            eprintln!("skipping admonition title test: typst not found on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::resolve(None, &[]).unwrap();
        let context = build_template_context(
            &JsonMap::new(),
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        let template = theme.template_for(OutputFormat::Pdf).unwrap();
        let fonts = theme.font_dir().unwrap().unwrap();
        let page = |label: &str, input: &Path| -> String {
            let output = Command::new("typst")
                .args(["query", "--font-path"])
                .arg(fonts.path())
                .arg(input)
                .arg(format!("<{label}>"))
                .args(["--field", "value", "--one"])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        };
        for n in 29..=33 {
            let mut body = "Filler paragraph.\n\n".repeat(n);
            body.push_str(
                "#admonition(\"note\", [Note #context [#metadata(here().page()) <t>]])\
                 [Body #context [#metadata(here().page()) <b>]]\n",
            );
            let typst = render_pdf_template(&template, &context, &body).unwrap();
            let input = dir.path().join(format!("adm{n}.typ"));
            std::fs::write(&input, typst).unwrap();
            assert_eq!(page("t", &input), page("b", &input), "filler count {n}");
        }
    }

    /// Puts a paragraph after a tight definition list. The gap from the
    /// last description line to the paragraph must be equal to the gap
    /// between two paragraphs.
    #[test]
    fn default_theme_pdf_spaces_paragraph_after_definition_list() {
        if which::which("typst").is_err() {
            eprintln!("skipping definition list spacing test: typst not found on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::resolve(None, &[]).unwrap();
        let context = build_template_context(
            &JsonMap::new(),
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        let template = theme.template_for(OutputFormat::Pdf).unwrap();
        let fonts = theme.font_dir().unwrap().unwrap();
        let body = "#let mark(l) = context [#metadata(here().position().y.pt()) #label(l)]\n\
                    #mark(\"a\")ParaA\n\n#mark(\"b\")ParaB\n\n\
                    #terms(tight: true, terms.item([TermX], [#mark(\"c\")DescX]))\n\n\
                    #mark(\"d\")ParaC\n";
        let typst = render_pdf_template(&template, &context, body).unwrap();
        let input = dir.path().join("dl.typ");
        std::fs::write(&input, typst).unwrap();
        let y = |label: &str| -> f64 {
            let output = Command::new("typst")
                .args(["query", "--font-path"])
                .arg(fonts.path())
                .arg(&input)
                .arg(format!("<{label}>"))
                .args(["--field", "value", "--one"])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .parse()
                .unwrap()
        };
        let paragraph_gap = y("b") - y("a");
        let list_gap = y("d") - y("c");
        assert!(
            (paragraph_gap - list_gap).abs() < 0.5,
            "paragraph gap {paragraph_gap}pt, gap after list {list_gap}pt"
        );
    }

    /// The default HTML templates escape each front matter value and page
    /// title that they print as text or in an attribute.
    #[test]
    fn default_theme_html_escapes_front_matter_values() {
        let theme = Theme::resolve(None, &[]).unwrap();
        let mut metadata = JsonMap::new();
        for key in [
            "title",
            "subtitle",
            "author",
            "date",
            "abstract_title",
            "lang",
        ] {
            metadata.insert(key.into(), format!("<i>{key}</i>\"").into());
        }
        metadata.insert("abstract".into(), "<p>abstract</p>".into());
        let mut context = build_template_context(
            &metadata,
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        context.insert("logo", "<i>logo</i>\"");
        context.insert("toc", "");
        context.insert("body", "");
        context.insert("toc_page", "");
        context.insert("root_href", "index.html");
        let link = serde_json::json!({"href": "a.html", "title": "<i>link</i>\""});
        context.insert("page_title", "<i>page_title</i>\"");
        context.insert("breadcrumbs", &[&link, &link]);
        context.insert("prev", &link);
        context.insert("next", &link);
        for format in [OutputFormat::Html, OutputFormat::HtmlMulti] {
            let template = theme.template_for(format).unwrap();
            let html = tera::Tera::one_off(&template, &context, false).unwrap();
            assert!(!html.contains("<i>"), "{format:?}: raw value in {html}");
            assert!(html.contains("&lt;i&gt;title&lt;"), "{format:?}");
        }

        let mut metadata = JsonMap::new();
        metadata.insert("title".into(), 2024.into());
        metadata.insert("date".into(), 2024.into());
        let context = build_template_context(
            &metadata,
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        let template = theme.template_for(OutputFormat::Html).unwrap();
        let html = tera::Tera::one_off(&template, &context, false).unwrap();
        assert!(html.contains("<title>2024</title>"));
    }

    /// A YAML author list shows each author on the HTML title page.
    #[test]
    fn default_theme_html_shows_author_list() {
        let theme = Theme::resolve(None, &[]).unwrap();
        let mut metadata = JsonMap::new();
        metadata.insert("title".into(), "T".into());
        metadata.insert("author".into(), serde_json::json!(["Ann", "<Bob>"]));
        let mut context = build_template_context(
            &metadata,
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        context.insert("toc", "");
        context.insert("body", "");
        let template = theme.template_for(OutputFormat::Html).unwrap();
        let html = tera::Tera::one_off(&template, &context, false).unwrap();
        assert!(html.contains(r#"<p class="author">Ann</p>"#), "{html}");
        assert!(
            html.contains(r#"<p class="author">&lt;Bob&gt;</p>"#),
            "{html}"
        );
    }

    /// A template that uses a theme parameter fails with a note when the
    /// `theme` namespace is empty.
    #[test]
    fn template_with_empty_theme_notes_missing_parameters() {
        let context = build_template_context(
            &JsonMap::new(),
            None,
            &JsonMap::new(),
            &crate::labels::english(),
        )
        .unwrap();
        let err = render_pdf_template("{{ theme.fonts.sans }}", &context, "").unwrap_err();
        let message = format!("{err:#}");
        assert!(
            message.contains("the theme has no parameters: theme.yaml is missing or empty"),
            "{message}"
        );
    }

    /// An explicit `authors` key stays as the user set it.
    #[test]
    fn explicit_authors_key_is_kept() {
        let mut metadata = JsonMap::new();
        metadata.insert("author".into(), serde_json::json!(["Ann", "Bob"]));
        metadata.insert("authors".into(), serde_json::json!(["Team"]));
        let context =
            build_template_context(&metadata, None, &JsonMap::new(), &crate::labels::english())
                .unwrap();
        let out = tera::Tera::one_off(
            "{% for a in authors %}[{{ a }}]{% endfor %} {{ author }}",
            &context,
            false,
        )
        .unwrap();
        assert_eq!(out, "[Team] Ann, Bob");
    }

    /// Front matter values with a double quote, a backslash, and Typst
    /// markup characters compile and show as literal text.
    #[test]
    fn default_theme_pdf_escapes_front_matter_values() {
        const KEYS: [&str; 5] = ["title", "subtitle", "author", "date", "version"];
        if which::which("typst").is_err() {
            eprintln!("skipping metadata escape test: typst not found on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::resolve(None, &[]).unwrap();
        let mut metadata = JsonMap::new();
        for key in KEYS {
            metadata.insert(key.into(), format!(r#"{key} "q" \ ] @Y"#).into());
        }
        let context = build_template_context(
            &metadata,
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        let template = theme.template_for(OutputFormat::Pdf).unwrap();
        let typst = render_pdf_template(&template, &context, "Text.\n").unwrap();
        for key in KEYS {
            let quoted = format!(r#""{key} \"q\" \\ ] @Y""#);
            assert!(typst.contains(&quoted), "{key}: {quoted}");
        }
        let input = dir.path().join("meta.typ");
        std::fs::write(&input, typst).unwrap();
        let fonts = theme.font_dir().unwrap().unwrap();
        let output =
            typst_compile_command(&input, &dir.path().join("meta.pdf"), Some(fonts.path()))
                .output()
                .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
    }

    /// A front matter date in the form `YYYY-MM-DD` sets the PDF document
    /// date. Other date values keep `auto`.
    #[test]
    fn default_theme_pdf_sets_document_date() {
        let theme = Theme::resolve(None, &[]).unwrap();
        let template = theme.template_for(OutputFormat::Pdf).unwrap();
        for (date, expected) in [
            (
                "2020-03-04",
                "date: datetime(year: 2020, month: 3, day: 4),",
            ),
            (
                "2024-02-29",
                "date: datetime(year: 2024, month: 2, day: 29),",
            ),
            ("2023-02-29", "date: auto,"),
            ("2020-13-01", "date: auto,"),
            ("March 2020", "date: auto,"),
        ] {
            let mut metadata = JsonMap::new();
            metadata.insert("date".into(), date.into());
            let context = build_template_context(
                &metadata,
                None,
                &theme.parameters().unwrap(),
                &crate::labels::english(),
            )
            .unwrap();
            let typst = render_pdf_template(&template, &context, "").unwrap();
            assert!(typst.contains(expected), "{date}: {expected}");
        }
    }

    /// The default HTML templates write the front matter date to a
    /// `<meta name="date">` element.
    #[test]
    fn default_theme_html_writes_date_meta() {
        let theme = Theme::resolve(None, &[]).unwrap();
        let mut metadata = JsonMap::new();
        metadata.insert("title".into(), "T".into());
        metadata.insert("date".into(), "2020-03-04".into());
        let mut context = build_template_context(
            &metadata,
            None,
            &theme.parameters().unwrap(),
            &crate::labels::english(),
        )
        .unwrap();
        context.insert("toc", "");
        context.insert("body", "");
        context.insert("toc_page", "");
        context.insert("root_href", "index.html");
        context.insert("breadcrumbs", &Vec::<String>::new());
        for format in [OutputFormat::Html, OutputFormat::HtmlMulti] {
            let template = theme.template_for(format).unwrap();
            let html = tera::Tera::one_off(&template, &context, false).unwrap();
            assert!(
                html.contains(r#"<meta name="date" content="2020-03-04" />"#),
                "{format:?}"
            );
        }
    }

    /// The `toc-depth` theme parameter sets the depth of the PDF outline.
    #[test]
    fn default_theme_pdf_toc_depth_follows_theme_parameter() {
        for (sets, depth) in [(vec![], 3), (vec!["toc-depth=2".to_string()], 2)] {
            let theme = Theme::resolve(None, &sets).unwrap();
            let context = build_template_context(
                &JsonMap::new(),
                None,
                &theme.parameters().unwrap(),
                &crate::labels::english(),
            )
            .unwrap();
            let template = theme.template_for(OutputFormat::Pdf).unwrap();
            let typst = render_pdf_template(&template, &context, "").unwrap();
            assert!(
                typst.contains(&format!(
                    "#outline(title: \"Contents\", indent: 1.5em, depth: {depth})"
                )),
                "{sets:?}"
            );
        }
    }

    #[test]
    fn default_theme_pdf_uses_labels_of_the_language() {
        let theme = Theme::resolve(None, &[]).unwrap();
        let mut metadata = JsonMap::new();
        metadata.insert("version".to_string(), serde_json::Value::from("2.0"));
        let labels = theme.labels("ru").unwrap();
        let context =
            build_template_context(&metadata, None, &theme.parameters().unwrap(), &labels).unwrap();
        let template = theme.template_for(OutputFormat::Pdf).unwrap();
        let typst = render_pdf_template(&template, &context, "").unwrap();
        for part in [
            "#show figure.where(kind: table): set figure(supplement: \"Таблица\")",
            "#show figure.where(kind: image): set figure(supplement: \"Рисунок\")",
            "#show figure.where(kind: raw): set figure(supplement: \"Листинг\")",
            "#set figure.caption(separator: \". \")",
            "[#\"Версия\" #\"2.0\"]",
            "#outline(title: \"Содержание\", ",
        ] {
            assert!(typst.contains(part), "{part}");
        }
    }
}
