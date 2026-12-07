use std::fmt::Write as _;

use rushdown::as_extension_data;
use rushdown::ast::{Arena, CodeBlockKind, KindData, NodeRef};
use rushdown_fenced_div::FencedDiv;

use super::CODE_LINE_MARKER;
use crate::caption::{Caption, CaptionPosition, CaptionText};

/// Returns true when a footnote definition that starts with the block `first`
/// needs the label alone on the marker line. A block on the marker line starts
/// one column after the column of the later lines. A fenced code block and a
/// diagram (a fenced code block that the diagram extension converts) remove
/// this column from their content lines, a list item takes its content offset
/// from it, and a fenced div does not open after a space.
pub(super) fn needs_block_form(arena: &Arena, first: Option<NodeRef>) -> bool {
    first.is_some_and(|first| match arena[first].kind_data() {
        KindData::List(_) => true,
        KindData::CodeBlock(code) => matches!(code.code_block_kind(), CodeBlockKind::Fenced),
        _ if rushdown::matches_extension_kind!(arena, first, Caption) => {
            let caption = as_extension_data!(arena, first, Caption);
            let block = arena[first]
                .children(arena)
                .find(|child| !rushdown::matches_extension_kind!(arena, *child, CaptionText));
            matches!(caption.position(), CaptionPosition::After) && needs_block_form(arena, block)
        }
        _ => {
            rushdown::matches_extension_kind!(arena, first, FencedDiv)
                || rushdown::matches_extension_kind!(arena, first, crate::diagram::Diagram)
        }
    })
}

/// Writes a footnote definition. With `inline_first_line`, the body starts on
/// the marker line. Without it, the label is alone on the marker line. Each
/// later line of the body gets 4 spaces.
pub(super) fn write_footnote_definition(
    out: &mut String,
    label: &str,
    body: &str,
    inline_first_line: bool,
) -> std::fmt::Result {
    let mut body = body;
    if !inline_first_line {
        writeln!(out, "[^{label}]:")?;
        // The first body line that is not empty goes directly below the
        // marker line. A second format then writes the same text.
        body = body.trim_start_matches('\n');
    }
    let mut first_line = inline_first_line;
    for line in body.lines() {
        if first_line {
            // The first block starts directly after the colon. An HTML block
            // keeps the space after the colon in its value, and an indented
            // code block counts it in its indent, so the prefix must not write
            // a second space. The space can follow the code line marker.
            let (marker, line) = match line.strip_prefix(CODE_LINE_MARKER) {
                Some(rest) => (CODE_LINE_MARKER, rest),
                None => ("", line),
            };
            let line = line.strip_prefix(' ').unwrap_or(line);
            writeln!(out, "[^{label}]: {marker}{line}")?;
            first_line = false;
        } else if line.is_empty() {
            out.push('\n');
        } else {
            writeln!(out, "    {line}")?;
        }
    }
    if first_line {
        writeln!(out, "[^{label}]:")?;
    }
    Ok(())
}
