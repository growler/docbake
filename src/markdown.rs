use rushdown::ast::{Arena, NodeRef};
use rushdown::parser::{self, ParserExtension};
use rushdown_definition_list::{definition_list_parser_extension, DefinitionListParserOptions};
use rushdown_footnote::footnote_parser_extension;
use rushdown_meta::meta_parser_extension;

use crate::code_block_attribute::code_block_attribute_parser_extension;
use crate::diagram::{diagram_parser_extension, DiagramParserOptions};

pub use crate::caption::{detect_caption_prefix, CaptionKind};
pub use crate::diagram::{diagram_type_for_path, Diagram, DiagramType};
pub use crate::graph::build::split_front_matter;
pub use crate::graph::resolve::heading_text;
pub use crate::html::{admonition_type, is_admonition_title_heading};

/// Makes the Markdown parser of docbake: GFM with the docbake extensions.
/// The parser does not detect captions.
pub fn markdown_parser() -> parser::Parser {
    parser::Parser::with_extensions(
        parser::Options {
            attributes: true,
            auto_heading_ids: false,
            ..Default::default()
        },
        parser::gfm(crate::email_autolink::gfm_options())
            .and(crate::email_autolink::email_autolink_parser_extension())
            .and(meta_parser_extension())
            .and(definition_list_parser_extension(
                DefinitionListParserOptions::default(),
            ))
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

/// Returns `true` when every definition of the definition list at `node_ref`
/// is tight. One loose definition makes the full list loose.
#[cfg(any(feature = "cli", test))]
pub(crate) fn definition_list_is_tight(
    arena: &rushdown::ast::Arena,
    node_ref: rushdown::ast::NodeRef,
) -> bool {
    arena[node_ref].children(arena).all(|child| {
        !rushdown::matches_extension_kind!(arena, child, rushdown_definition_list::TermDefinition)
            || rushdown::as_extension_data!(arena, child, rushdown_definition_list::TermDefinition)
                .is_tight()
    })
}

/// Returns the content offset in columns of a description of a definition
/// list. `marker` starts with the `:` of the marker; only the whitespace
/// after the colon counts. Tab stops are 4 columns apart, counted from the
/// colon. The definition list parser gives 8 or more columns of whitespace
/// after the colon a content offset of 6 columns.
#[cfg(any(feature = "cli", test))]
pub(crate) fn definition_content_offset(marker: &str) -> usize {
    debug_assert!(marker.starts_with(':'));
    let after_colon = &marker[1..];
    match rushdown::util::indent_width(after_colon.as_bytes(), 1).0 {
        width if width >= 8 => 6,
        width => width + 1,
    }
}

pub(crate) fn cell_colspan(arena: &Arena, source: &str, cell: NodeRef) -> usize {
    arena[cell]
        .attributes()
        .get("colspan")
        .and_then(|v| v.str(source).parse::<usize>().ok())
        .unwrap_or(1)
}
