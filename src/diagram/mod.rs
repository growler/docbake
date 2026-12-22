//! Internal diagram extension for rushdown.
//!
//! Supports:
//!
//! - **Mermaid** diagrams — client-side JS rendering or inline SVG (HTML),
//!   SVG via `mermaid-cli` (`mmdc`) with built-in `mermaid-rs-renderer`
//!   fallback for PDF output and inline SVG.
//! - **PlantUML** diagrams — server-side SVG via the external `plantuml` CLI.
//! - **Typst** diagrams — direct embedding in PDF output, SVG via `typst
//!   compile` for HTML output.
//! - **Draw.io** diagrams — SVG for HTML output, PDF for Typst/PDF output
//!   (avoids the `<foreignObject>` problem in Typst's SVG renderer).
//!   Rendering is deferred to the render stage so each renderer can choose
//!   the appropriate output format.
//!
//! Artifact caching is supported via the [`crate::cache::Cache`] struct
//! threaded through option structs.  When the cache is enabled, rendered
//! output is stored as `<blake3-hex>.<renderer>` and reused on subsequent
//! builds if the source content has not changed.

use std::any::TypeId;
use std::fmt;
use std::fmt::Write;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;

use anyhow::Context as _;

use rushdown::as_extension_data;
use rushdown::as_extension_data_mut;
use rushdown::as_kind_data;
use rushdown::as_type_data;
use rushdown::as_type_data_mut;
use rushdown::ast::walk;
use rushdown::ast::{
    pp_indent, Arena, KindData, NodeKind, NodeRef, NodeType, PrettyPrint, WalkStatus,
};
use rushdown::matches_kind;
use rushdown::parser::{
    AnyAstTransformer, AstTransformer, Parser, ParserExtension, ParserExtensionFn, ParserOptions,
};
use rushdown::renderer::html::{Renderer, RendererExtension, RendererExtensionFn};
use rushdown::renderer::{
    self, BoxRenderNode, NodeRenderer, NodeRendererRegistry, RenderNode, RendererOptions, TextWrite,
};
use rushdown::text::{self, Reader as _};
use rushdown::Result;
use rushdown::{parser as rd_parser, renderer::html as rd_html};

mod backends;
mod html;
mod parser;
mod render;
mod svg_ids;
mod theme;
mod transform;
mod types;

pub(crate) use html::write_mermaid_script;
#[allow(unused_imports)]
pub use html::{
    diagram_html_renderer_extension, DiagramHtmlRendererOptions, DiagramThemes, MermaidHtmlMode,
};
pub(crate) use parser::diagram_code_block_language;
#[cfg(any(feature = "cli", test))]
pub(crate) use parser::diagram_code_block_languages;
pub use parser::{diagram_parser_extension, DiagramParserOptions};
pub use types::{Diagram, DiagramType, DiagramVariant};

#[cfg(feature = "cli")]
pub(crate) use backends::cached_render_svg;
pub(crate) use backends::{
    cached_render_bytes, collect_diagram_source, render_d2_png, render_mermaid_pdf,
    render_mermaid_png, render_plantuml_png, render_typst_png, render_typst_svg,
};
#[cfg(any(feature = "cli", test))]
pub(crate) use backends::{drawio_cache_key, render_mermaid_svg, MERMAID_TYPST_CONFIG};
pub use backends::{
    render_d2_svg, render_drawio, render_mermaid_svg_auto, render_mermaid_svg_cli,
    render_plantuml_svg, DrawioFormat,
};
#[cfg(any(feature = "cli", test))]
pub(crate) use render::render_text_svg;
pub use render::{render_diagram, DiagramFormat, DiagramRequest};
pub(crate) use render::{render_html_svg, HtmlSvg};
pub(crate) use theme::{apply_d2_theme, apply_mermaid_theme, apply_plantuml_theme};
pub use transform::diagram_type_for_path;
pub(crate) use transform::{paragraph_has_sole_image, transform_diagram_images};

#[cfg(test)]
pub(crate) use render::store_html_svg;

#[cfg(test)]
use backends::{plantuml_error, plantuml_java_tool_options};
#[cfg(test)]
use parser::diagram_type_for_language;
#[cfg(test)]
use render::{cache_key, render_diagram_with};
#[cfg(test)]
use transform::drawio_page_from_dest;

#[cfg(test)]
mod tests;

/// A diagram that did not render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramDiagnostic {
    /// The Markdown file that holds the diagram.
    pub file: PathBuf,
    /// The 1-based line of the diagram in `file`, or 0 when the line is not
    /// known.
    pub line: usize,
    /// The type of the diagram.
    pub diagram_type: DiagramType,
    /// The error message of the diagram tool.
    pub message: String,
}

impl fmt::Display for DiagramDiagnostic {
    /// Writes `failed to render <type> diagram: <message>`, without the
    /// file and the line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "failed to render {} diagram: {}",
            self.diagram_type.label(),
            self.message
        )
    }
}

#[cfg(any(feature = "cli", test))]
thread_local! {
    /// Number of diagram render failures on this thread since the last
    /// [`take_failures`].
    static FAILURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Print a diagram render failure to stderr as a warning and count it.
#[cfg(any(feature = "cli", test))]
pub(crate) fn report_failure(message: impl fmt::Display) {
    eprintln!("warning: {message}");
    FAILURES.with(|count| count.set(count.get() + 1));
}

/// Return the number of diagram render failures on this thread and set it
/// to zero.
#[cfg(any(feature = "cli", test))]
pub(crate) fn take_failures() -> usize {
    FAILURES.with(|count| count.replace(0))
}
