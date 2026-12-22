use super::*;

// ============================================================================
// Rendering through the cache
// ============================================================================

/// Version of the cache key.  Change it when the same request gives a
/// different artifact.
const CACHE_KEY_VERSION: &str = "docbake-diagram-2";

/// The file format of a rendered diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramFormat {
    Svg,
    Png,
    Pdf,
}

/// A diagram to render with [`render_diagram`].
#[derive(Debug, Clone)]
pub struct DiagramRequest<'a> {
    pub kind: DiagramType,
    /// The diagram source without the theme, or the content of the `.drawio`
    /// file.
    pub source: &'a [u8],
    /// The `.drawio` file, which Draw.io reads.  It must hold exactly
    /// `source`, because the cache key has `source` only.  Without a path,
    /// `source` goes to Draw.io in a temporary file.  The other tools ignore
    /// the path.
    pub source_path: Option<&'a Path>,
    /// The 1-based page of the `.drawio` file.
    pub drawio_page: Option<u32>,
    /// The theme text for PlantUML, Mermaid, or D2.
    pub theme: Option<&'a str>,
    /// The colour mode for Draw.io.  The other tools get their colours from
    /// `theme`.
    pub variant: DiagramVariant,
    pub format: DiagramFormat,
    /// Asks for a transparent background.  It applies to all formats of
    /// Draw.io (a PDF then has no background rectangle) and to the SVG and
    /// PNG of `mmdc`.  It has no effect on the other output.
    pub transparent: bool,
}

/// Render a diagram, using the cache when available.
///
/// PDF is available for Draw.io and Mermaid only.  PNG and PDF of a Mermaid
/// diagram need `mmdc`.  If `mmdc` fails for an SVG, a build with the `cli`
/// feature uses the built-in renderer, which ignores `theme` and
/// `transparent`.  The cache does not store that result.  `cache` and its
/// clones do not start `mmdc` again for such a diagram.
pub fn render_diagram(
    cache: &crate::cache::Cache,
    req: &DiagramRequest,
) -> anyhow::Result<Vec<u8>> {
    render_diagram_with(cache, req, None)
}

/// [`render_diagram`] with the path of the diagram tool.
pub(super) fn render_diagram_with(
    cache: &crate::cache::Cache,
    req: &DiagramRequest,
    command: Option<&str>,
) -> anyhow::Result<Vec<u8>> {
    let extension = match req.format {
        DiagramFormat::Svg => "svg",
        DiagramFormat::Png => "png",
        DiagramFormat::Pdf => "pdf",
    };
    let tag = format!("{}.{extension}", req.kind.id());
    let key = cache_key(req);
    let rendered = cached_render_bytes(cache, key.as_bytes(), &tag, || {
        #[cfg(any(feature = "cli", test))]
        if cache.has_failed(&key) {
            anyhow::bail!("mmdc did not render this diagram");
        }
        render(req, command)
    });
    #[cfg(any(feature = "cli", test))]
    if rendered.is_err() && req.kind == DiagramType::Mermaid && req.format == DiagramFormat::Svg {
        cache.mark_failed(key);
        let src = std::str::from_utf8(req.source)?;
        return render_mermaid_svg(&apply_mermaid_theme(src, req.theme)).map(String::into_bytes);
    }
    rendered
}

/// Hash all fields of the request except `source_path`, also the fields that
/// have no effect for some tools.
///
/// The header holds the lengths of the source and of the theme, so two
/// different requests do not give the same input to the hash.
pub(super) fn cache_key(req: &DiagramRequest) -> blake3::Hash {
    let header = format!(
        "{CACHE_KEY_VERSION}\0{:?}\0{:?}\0{:?}\0{}\0{:?}\0{}\0{:?}\0",
        req.kind,
        req.format,
        req.variant,
        req.transparent,
        req.drawio_page,
        req.source.len(),
        req.theme.map(str::len),
    );
    let mut hasher = blake3::Hasher::new();
    hasher.update(header.as_bytes());
    hasher.update(req.source);
    hasher.update(req.theme.unwrap_or_default().as_bytes());
    hasher.finalize()
}

fn render(req: &DiagramRequest, command: Option<&str>) -> anyhow::Result<Vec<u8>> {
    if req.kind == DiagramType::DrawIo {
        return render_drawio_request(req, command);
    }
    let src = std::str::from_utf8(req.source)?;
    match (req.kind, req.format) {
        (DiagramType::PlantUml, DiagramFormat::Svg) => {
            let svg =
                render_plantuml_svg(command, apply_plantuml_theme(src, req.theme).as_bytes())?;
            Ok(String::from_utf8(svg)?.into_bytes())
        }
        (DiagramType::PlantUml, DiagramFormat::Png) => {
            render_plantuml_png(command, apply_plantuml_theme(src, req.theme).as_bytes())
        }
        (DiagramType::Mermaid, format) => {
            let src = apply_mermaid_theme(src, req.theme);
            match format {
                DiagramFormat::Svg => {
                    let id = mermaid_svg_id(&src);
                    render_mermaid_svg_cli(command, &src, None, Some(&id), req.transparent)
                        .map(String::into_bytes)
                }
                DiagramFormat::Png => render_mermaid_png(command, &src, req.transparent),
                DiagramFormat::Pdf => render_mermaid_pdf(command, &src),
            }
        }
        (DiagramType::D2, DiagramFormat::Svg) => {
            render_d2_svg(command, &apply_d2_theme(src, req.theme)).map(String::into_bytes)
        }
        (DiagramType::D2, DiagramFormat::Png) => {
            render_d2_png(command, &apply_d2_theme(src, req.theme))
        }
        (DiagramType::Typst, DiagramFormat::Svg) => {
            render_typst_svg(command, src).map(String::into_bytes)
        }
        (DiagramType::Typst, DiagramFormat::Png) => render_typst_png(command, src),
        (kind, format) => anyhow::bail!(
            "docbake does not render {} diagrams to {format:?}",
            kind.label()
        ),
    }
}

/// The `id` of the `<svg>` element for the themed source `src`.  Different
/// sources get different values, so the style rules of one SVG do not apply
/// to another SVG in the same page.
fn mermaid_svg_id(src: &str) -> String {
    format!("mermaid-{}", &blake3::hash(src.as_bytes()).to_hex()[..16])
}

fn render_drawio_request(req: &DiagramRequest, command: Option<&str>) -> anyhow::Result<Vec<u8>> {
    let format = match req.format {
        DiagramFormat::Svg => DrawioFormat::Svg,
        DiagramFormat::Png => DrawioFormat::Png,
        DiagramFormat::Pdf => DrawioFormat::Pdf,
    };
    let render = |path: &Path| {
        render_drawio(
            command,
            path,
            req.drawio_page,
            format,
            Some(req.variant),
            req.transparent,
        )
    };
    let output = match req.source_path {
        Some(path) => render(path),
        None => {
            let mut file = tempfile::Builder::new().suffix(".drawio").tempfile()?;
            file.write_all(req.source)?;
            render(file.path())
        }
    }?;
    if req.format == DiagramFormat::Svg {
        std::str::from_utf8(&output)?;
    }
    Ok(output)
}

/// Render the source text of a diagram to SVG with light colours, using the
/// cache when available.
pub(crate) fn render_text_svg(
    cache: &crate::cache::Cache,
    kind: DiagramType,
    src: &str,
    theme: Option<&str>,
) -> anyhow::Result<Vec<u8>> {
    render_diagram(
        cache,
        &DiagramRequest {
            kind,
            source: src.as_bytes(),
            source_path: None,
            drawio_page: None,
            theme,
            variant: DiagramVariant::Light,
            format: DiagramFormat::Svg,
            transparent: false,
        },
    )
}

/// Render `diagram` to the SVG that HTML output holds, using the cache when
/// available.  `src` is the source text of the diagram.
///
/// Returns `None` for a Draw.io diagram without a file path.
pub(crate) fn render_html_svg(
    cache: &crate::cache::Cache,
    diagram: &Diagram,
    src: &str,
    themes: &DiagramThemes,
) -> anyhow::Result<Option<Vec<u8>>> {
    let kind = diagram.diagram_type();
    let theme = match kind {
        DiagramType::PlantUml => themes.plantuml.as_deref(),
        DiagramType::Mermaid => themes.mermaid.as_deref(),
        DiagramType::D2 => themes.d2.as_deref(),
        DiagramType::Typst | DiagramType::DrawIo => None,
    };
    if kind != DiagramType::DrawIo {
        return render_text_svg(cache, kind, src, theme).map(Some);
    }
    let Some(path) = diagram.drawio_path() else {
        return Ok(None);
    };
    let source =
        fs::read(path).map_err(|e| anyhow::anyhow!("failed to read {}: {e}", path.display()))?;
    render_diagram(
        cache,
        &DiagramRequest {
            kind,
            source: &source,
            source_path: Some(path),
            drawio_page: diagram.drawio_page(),
            theme,
            variant: DiagramVariant::Light,
            format: DiagramFormat::Svg,
            transparent: false,
        },
    )
    .map(Some)
}
