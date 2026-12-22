use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use notify::RecursiveMode;
use notify_debouncer_mini::new_debouncer;
use tiny_http::{Header, Response, Server, StatusCode};

use crate::build::{build_template_context, copy_assets};
use crate::cache::Cache;
use crate::cli::{BrokenLinkMode, OutputFormat};
use crate::conditional::{EffectiveFormat, RenderProfile};
use crate::debug::DebugDumper;
use crate::diagram::DiagramVariant;
use crate::graph::prepare_document;
use crate::html_page::{build_html_document, build_toc};
use crate::html_site::build_multi_page_html;
use crate::logo::Logo;
use crate::theme::Theme;

/// JavaScript snippet injected into HTML pages for live-reload polling.
const LIVE_UPDATE_JS: &str = r#"<script>
(function() {
  var v = '';
  setInterval(function() {
    fetch('/__version')
      .then(function(r) { return r.text(); })
      .then(function(nv) { if (v && nv !== v) location.reload(); v = nv; })
      .catch(function() {});
  }, 300);
})();
</script>"#;

#[allow(clippy::too_many_arguments)]
pub(crate) fn serve_command(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    format: OutputFormat,
    input: &Path,
    base: Option<&Path>,
    port: u16,
    broken_links: BrokenLinkMode,
    meta_drops: &[String],
    meta_overrides: &[(String, String)],
    meta_file: Option<&Path>,
) -> Result<()> {
    let (source, base_dir) = crate::resolve_input_and_base(input, base)?;

    let temp_dir = tempfile::Builder::new()
        .prefix("docbake-serve-")
        .tempdir()
        .context("failed to create temporary directory")?;
    let output_dir = temp_dir.path().to_path_buf();

    // Initial build.
    rebuild(
        logger,
        cache,
        theme,
        format,
        &source,
        &base_dir,
        &output_dir,
        broken_links,
        meta_drops,
        meta_overrides,
        meta_file,
    )?;

    // Version counter polled by the live-reload script.
    let version = Arc::new(AtomicU64::new(1));

    let bind_addr = format!("127.0.0.1:{port}");
    let server = Server::http(&bind_addr)
        .map_err(|e| anyhow::anyhow!("failed to start HTTP server on {}: {}", bind_addr, e))?;
    let server = Arc::new(server);

    let addr = server
        .server_addr()
        .to_ip()
        .context("failed to get local server address")?;

    eprintln!("Serving on http://{addr}");

    if let Err(e) = open::that(format!("http://{addr}")) {
        eprintln!("Warning: failed to open browser: {e}");
    }

    // --- file watcher --------------------------------------------------
    let version_w = version.clone();
    let logger_w = logger.clone();
    let cache_w = cache.clone();
    let theme_w = theme.clone();
    let source_w = source.clone();
    let base_dir_w = base_dir.clone();
    let output_dir_w = output_dir.clone();
    let meta_drops_w: Vec<String> = meta_drops.to_vec();
    let meta_w: Vec<(String, String)> = meta_overrides.to_vec();
    let meta_file_w = meta_file.map(Path::to_path_buf);
    let rebuild_lock = Arc::new(Mutex::new(()));

    let _debouncer = {
        let lock = rebuild_lock.clone();
        let mut debouncer = new_debouncer(Duration::from_millis(200), move |result| match result {
            Ok(_events) => {
                let _guard = lock.lock().unwrap();
                eprintln!("File change detected, rebuilding\u{2026}");
                match rebuild(
                    &logger_w,
                    &cache_w,
                    &theme_w,
                    format,
                    &source_w,
                    &base_dir_w,
                    &output_dir_w,
                    broken_links,
                    &meta_drops_w,
                    &meta_w,
                    meta_file_w.as_deref(),
                ) {
                    Ok(()) => {
                        version_w.fetch_add(1, Ordering::Relaxed);
                        eprintln!("Rebuild complete.");
                    }
                    Err(e) => {
                        eprintln!("Rebuild failed: {e:#}");
                    }
                }
            }
            Err(e) => {
                eprintln!("File watcher error: {e}");
            }
        })
        .context("failed to create file watcher")?;

        debouncer
            .watcher()
            .watch(base_dir.as_ref(), RecursiveMode::Recursive)
            .with_context(|| format!("failed to watch {}", base_dir.display()))?;

        if let Some(theme_dir) = theme.watch_directory() {
            debouncer
                .watcher()
                .watch(theme_dir, RecursiveMode::Recursive)
                .with_context(|| {
                    format!("failed to watch theme directory {}", theme_dir.display())
                })?;
        }

        debouncer // keep alive; dropped on function exit
    };

    let output_root = output_dir
        .canonicalize()
        .with_context(|| format!("failed to canonicalize {}", output_dir.display()))?;

    // --- HTTP server loop -----------------------------------------------
    for request in server.incoming_requests() {
        let url = request.url().to_string();

        // Live-reload version endpoint.
        if url == "/__version" {
            let body = version.load(Ordering::Relaxed).to_string();
            let resp = Response::from_string(body)
                .with_header(header("Content-Type", "text/plain"))
                .with_header(header("Cache-Control", "no-cache, no-store"));
            let _ = request.respond(resp);
            continue;
        }

        let file_path = resolve_request_path(&url, &output_dir)
            .and_then(|path| canonical_request_path(&path, &output_root));

        match file_path {
            Some(ref path) => match fs::read(path) {
                Ok(data) => {
                    let mime = mime_for_path(path);
                    let resp = Response::from_data(data)
                        .with_header(header("Content-Type", mime))
                        .with_header(header("Cache-Control", "no-cache"));
                    let _ = request.respond(resp);
                }
                Err(_) => {
                    let _ = request.respond(
                        Response::from_string("Internal Server Error")
                            .with_status_code(StatusCode(500)),
                    );
                }
            },
            _ => {
                let _ = request
                    .respond(Response::from_string("Not Found").with_status_code(StatusCode(404)));
            }
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Build
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn rebuild(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    format: OutputFormat,
    source: &Path,
    base_dir: &Path,
    output_dir: &Path,
    broken_links: BrokenLinkMode,
    meta_drops: &[String],
    meta_overrides: &[(String, String)],
    meta_file: Option<&Path>,
) -> Result<()> {
    let doc_name = source
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    logger.log(format!(
        "building {} from {} as {:?}",
        doc_name,
        source.display(),
        format
    ));

    let build = prepare_document(
        logger,
        base_dir,
        source,
        Some(&doc_name),
        BrokenLinkMode::Warn,
    )?;
    fs::create_dir_all(output_dir)
        .with_context(|| format!("failed to create output dir {}", output_dir.display()))?;

    let mut metadata = build.document_metadata();
    crate::apply_meta_file_from_path(&mut metadata, meta_file)?;
    crate::apply_meta_drops(&mut metadata, meta_drops);
    crate::apply_meta_overrides(&mut metadata, meta_overrides)?;
    let render_profile = RenderProfile::from_metadata(EffectiveFormat::from(format), &metadata)?;
    crate::enforce_visible_target_policy(build.graph(), base_dir, &render_profile, broken_links)?;
    let labels = theme.labels(crate::lang::document_lang(&metadata)?)?;

    let source_dir = source
        .parent()
        .ok_or_else(|| anyhow!("input path has no parent directory: {}", source.display()))?;
    let logo = Logo::resolve(theme, &metadata, base_dir, source_dir)?;

    let mut document_assets =
        crate::visible_asset_targets_for_profile(build.graph(), base_dir, &render_profile)?;
    if let Some(source) = logo.as_ref().and_then(|logo| logo.source.clone()) {
        document_assets.insert(source);
    }
    copy_assets(base_dir, output_dir, &document_assets, logger)?;
    theme.copy_assets_to(output_dir)?;
    theme.copy_parameter_assets_to(output_dir)?;

    let style = theme.style_css()?;
    let theme_parameters = theme.parameters()?;
    let mut template_context =
        build_template_context(&metadata, style.as_deref(), &theme_parameters, &labels)?;
    Logo::insert_into(logo.as_ref(), &mut template_context);
    template_context.insert("live_update", LIVE_UPDATE_JS);
    let search = crate::search_index::search_placement(&theme_parameters);
    let footnotes = crate::html_page::footnote_html(&theme_parameters);
    let mermaid = crate::html_page::mermaid_html_mode(&theme_parameters);

    let diagram_themes = theme.diagram_themes(DiagramVariant::Light)?;
    let dark_diagram_themes = crate::html_page::has_dark_diagrams(&theme_parameters)
        .then(|| theme.diagram_themes(DiagramVariant::Dark))
        .transpose()?;

    match format {
        OutputFormat::Html => {
            let template = theme.template_for(format)?;
            let toc = build_toc(build.graph(), &render_profile)?;
            if let Some(placement) = search {
                let search_json = crate::search_index::build_search_index(&build, &render_profile)?;
                crate::search_index::output_search_index(
                    placement,
                    output_dir,
                    &search_json,
                    &mut template_context,
                )?;
            }
            let html = build_html_document(
                &template,
                &template_context,
                &build,
                &render_profile,
                &toc,
                cache,
                &diagram_themes,
                dark_diagram_themes.as_ref(),
                &labels,
                footnotes,
                mermaid,
            )?;
            let output_file = output_dir.join("index.html");
            fs::write(&output_file, &html)
                .with_context(|| format!("failed to write {}", output_file.display()))?;
            logger.log(format!("wrote {}", output_file.display()));
        }
        OutputFormat::HtmlMulti => {
            let template = theme.template_for(format)?;
            let root_source_dir = build
                .graph()
                .root_document()
                .path
                .parent()
                .ok_or_else(|| anyhow::anyhow!("root document has no parent directory"))?;
            let plan = crate::html_site::build_multi_page_plan(
                &build,
                &render_profile,
                root_source_dir,
                base_dir,
            )?;
            if let Some(placement) = search {
                let search_json =
                    crate::search_index::build_search_index_multi(&build, &render_profile, &plan)?;
                crate::search_index::output_search_index(
                    placement,
                    output_dir,
                    &search_json,
                    &mut template_context,
                )?;
            }
            let pages = build_multi_page_html(
                &template,
                &template_context,
                &build,
                &render_profile,
                base_dir,
                cache,
                &diagram_themes,
                dark_diagram_themes.as_ref(),
                &labels,
                footnotes,
                mermaid,
            )?;
            for page in &pages {
                let target = output_dir.join(&page.path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("failed to create {}", parent.display()))?;
                }
                fs::write(&target, &page.html)
                    .with_context(|| format!("failed to write {}", target.display()))?;
                logger.log(format!("wrote {}", target.display()));
            }
        }
        _ => unreachable!("serve only handles page and site"),
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------

/// Map a request URL to a filesystem path inside `output_dir`.
/// Returns `None` for suspicious paths (traversal attempts).
fn resolve_request_path(url: &str, output_dir: &Path) -> Option<PathBuf> {
    // Strip query and fragment if any.
    let path_part = url.split(['?', '#']).next().unwrap_or(url);
    let has_trailing_slash = path_part.ends_with('/');
    let clean = path_part.trim_start_matches('/');

    let mut relative = PathBuf::new();
    for segment in clean.split('/') {
        if segment.is_empty() {
            continue;
        }

        let decoded = decode_percent_segment(segment)?;
        if decoded.contains('/') || decoded.contains('\\') {
            return None;
        }

        let mut components = Path::new(&decoded).components();
        match (components.next(), components.next()) {
            (Some(std::path::Component::Normal(part)), None) => relative.push(part),
            _ => return None,
        }
    }

    let candidate = if relative.as_os_str().is_empty() {
        output_dir.join("index.html")
    } else {
        let base = output_dir.join(relative);
        if has_trailing_slash || base.is_dir() {
            base.join("index.html")
        } else {
            base
        }
    };

    Some(candidate)
}

fn canonical_request_path(path: &Path, output_root: &Path) -> Option<PathBuf> {
    let canonical = path.canonicalize().ok()?;
    if canonical.starts_with(output_root) {
        Some(canonical)
    } else {
        None
    }
}

fn decode_percent_segment(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_value(bytes[i + 1])?;
            let lo = hex_value(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(10 + (byte - b'a')),
        b'A'..=b'F' => Some(10 + (byte - b'A')),
        _ => None,
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid HTTP header")
}

fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("pdf") => "application/pdf",
        Some("xml") => "application/xml",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::{canonical_request_path, resolve_request_path};

    #[test]
    fn resolves_root_and_query_to_index() {
        let out = tempdir().unwrap();
        let out_path = out.path();

        assert_eq!(
            resolve_request_path("/", out_path).unwrap(),
            out_path.join("index.html")
        );
        assert_eq!(
            resolve_request_path("/?v=1", out_path).unwrap(),
            out_path.join("index.html")
        );
    }

    #[test]
    fn preserves_valid_nested_routes() {
        let out = tempdir().unwrap();
        let out_path = out.path();

        fs::create_dir_all(out_path.join("guide")).unwrap();
        fs::write(out_path.join("guide/index.html"), "ok").unwrap();

        assert_eq!(
            resolve_request_path("/guide", out_path).unwrap(),
            out_path.join("guide/index.html")
        );
        assert_eq!(
            resolve_request_path("/guide/", out_path).unwrap(),
            out_path.join("guide/index.html")
        );
        assert_eq!(
            resolve_request_path("/guide/page.html", out_path).unwrap(),
            out_path.join("guide/page.html")
        );
    }

    #[test]
    fn rejects_traversal_and_absolute_payloads() {
        let out = tempdir().unwrap();
        let out_path = out.path();

        let malicious = [
            "/../secret.txt",
            "/%2e%2e/secret.txt",
            "/%2E%2E/secret.txt",
            "/..%2fsecret.txt",
            "/%2e%2e%2fsecret.txt",
            "/%2Fetc%2Fpasswd",
            "/%5Cwindows%5Csystem32",
            "/guide/%2e%2e/secret.txt",
            "/%2",
        ];

        for path in malicious {
            assert!(
                resolve_request_path(path, out_path).is_none(),
                "expected {path} to be rejected"
            );
        }
    }

    #[test]
    fn canonical_path_must_stay_under_output_root() {
        let out = tempdir().unwrap();
        let out_path = out.path();
        fs::write(out_path.join("index.html"), "ok").unwrap();

        let output_root = out_path.canonicalize().unwrap();
        let inside = out_path.join("index.html");
        assert_eq!(
            canonical_request_path(&inside, &output_root),
            Some(output_root.join("index.html"))
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let outside = tempdir().unwrap();
            let outside_file = outside.path().join("secret.txt");
            fs::write(&outside_file, "secret").unwrap();

            let link = out_path.join("link.txt");
            symlink(&outside_file, &link).unwrap();

            assert!(canonical_request_path(&link, &output_root).is_none());
        }
    }

    /// `rebuild` reads the `footnotes` theme parameter for page and site
    /// output.
    #[test]
    fn rebuild_writes_sidenotes_from_theme_parameter() {
        use crate::cli::{BrokenLinkMode, OutputFormat};

        let dir = tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("index.md");
        fs::write(&input, "# Intro\n\nText[^a].\n\n[^a]: Note text.\n").unwrap();
        let cache = crate::cache::Cache::new(None, true).unwrap();
        let theme =
            crate::theme::Theme::resolve(None, &["footnotes=sidenotes".to_string()]).unwrap();
        for (format, output) in [
            (OutputFormat::Html, "page"),
            (OutputFormat::HtmlMulti, "site"),
        ] {
            let output = base.join(output);
            super::rebuild(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                format,
                &input,
                &base,
                &output,
                BrokenLinkMode::Warn,
                &[],
                &[],
                None,
            )
            .unwrap();
            let html = fs::read_to_string(output.join("index.html")).unwrap();
            assert!(
                html.contains("<span class=\"footnote-body\" hidden>Note text.</span>"),
                "{html}"
            );
            assert!(html.contains(".footnote-body[hidden] {"), "{html}");
        }
    }

    /// `rebuild` reads the `mermaid` theme parameter for page and site
    /// output.
    #[test]
    fn rebuild_reads_the_mermaid_parameter() {
        use crate::cli::{BrokenLinkMode, OutputFormat};

        let dir = tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("index.md");
        fs::write(&input, "# Intro\n\n```mermaid\ngraph LR; A-->B\n```\n").unwrap();
        let cache = crate::cache::Cache::new(Some(base.join("cache")), false).unwrap();
        let theme = crate::theme::Theme::resolve(None, &["mermaid=svg".to_string()]).unwrap();
        for (format, output) in [
            (OutputFormat::Html, "page"),
            (OutputFormat::HtmlMulti, "site"),
        ] {
            let output = base.join(output);
            super::rebuild(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                format,
                &input,
                &base,
                &output,
                BrokenLinkMode::Warn,
                &[],
                &[],
                None,
            )
            .unwrap();
            let html = fs::read_to_string(output.join("index.html")).unwrap();
            assert!(
                html.contains("<svg id=\"mermaid-") || html.contains("<svg xmlns"),
                "{html}"
            );
            assert!(!html.contains("<pre class=\"mermaid\">"), "{html}");
            assert!(!html.contains("/npm/mermaid@"), "{html}");
        }
    }

    /// `rebuild` reads the `diagram-variants` theme parameter for page and
    /// site output, and only `both` gives the dark copy and its style rules.
    #[test]
    fn rebuild_reads_the_diagram_variants_parameter() {
        use crate::cli::{BrokenLinkMode, OutputFormat};
        use crate::diagram::{store_html_svg, DiagramType, DiagramVariant};

        let dir = tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("index.md");
        fs::write(&input, "# Intro\n\n```d2\na\n```\n").unwrap();
        let cache = crate::cache::Cache::new(Some(base.join("cache")), false).unwrap();
        for value in ["light", "both"] {
            let theme =
                crate::theme::Theme::resolve(None, &[format!("diagram-variants={value}")]).unwrap();
            for variant in [DiagramVariant::Light, DiagramVariant::Dark] {
                store_html_svg(
                    &cache,
                    DiagramType::D2,
                    "a\n",
                    &theme.diagram_themes(variant).unwrap(),
                    variant,
                    format!("<svg>{variant:?}</svg>").as_bytes(),
                );
            }
            for (format, output) in [
                (OutputFormat::Html, "page"),
                (OutputFormat::HtmlMulti, "site"),
            ] {
                let output = base.join(output);
                super::rebuild(
                    &crate::debug::DebugDumper::new(false),
                    &cache,
                    &theme,
                    format,
                    &input,
                    &base,
                    &output,
                    BrokenLinkMode::Warn,
                    &[],
                    &[],
                    None,
                )
                .unwrap();
                let html = fs::read_to_string(output.join("index.html")).unwrap();
                assert!(html.contains("<svg>Light</svg>"), "{html}");
                for text in [
                    "<div class=\"diagram-dark\"><svg>Dark</svg></div>",
                    "\n  .diagram-dark { display: none; }",
                    ":root[data-theme=\"dark\"] .diagram-light { display: none; }",
                    ":root[data-theme=\"dark\"] .diagram-dark { display: block; }",
                    ":root[data-theme=\"dark\"] main .diagram-dark svg:not(svg svg) {\n      \
                     padding: 0;\n      background: transparent !important;",
                ] {
                    assert_eq!(html.contains(text), value == "both", "{html}");
                }
            }
        }
    }
}
