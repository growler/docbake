use std::fmt::Write as _;

use anyhow::{bail, Result};
use rushdown::as_extension_data;
use rushdown::ast::{Arena, CodeBlockKind, KindData, NodeRef};
use rushdown_fenced_div::FencedDiv;
use rushdown_footnote::FootnoteDefinition;

use super::source_recovery::footnote_has_inline_body;
use super::{FootnoteLabels, MarkdownFmtRenderer, CODE_LINE_MARKER};
use crate::caption::{Caption, CaptionPosition, CaptionText};
use crate::table_source::source_tail_at_pos;

impl MarkdownFmtRenderer {
    pub(super) fn render_footnote_definition(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
        footnote_labels: &FootnoteLabels,
        heading_shift: usize,
    ) -> Result<()> {
        let _footnote = as_extension_data!(arena, node_ref, FootnoteDefinition);
        let Some(label) = footnote_labels
            .iter()
            .find_map(|(nr, label)| (*nr == node_ref).then_some(label.as_str()))
        else {
            let pos = arena[node_ref].pos().unwrap_or_default();
            bail!("no footnote label for the footnote definition at byte offset {pos}");
        };
        let inline_first_line = !needs_block_form(arena, arena[node_ref].first_child())
            && footnote_has_inline_body(arena, node_ref, source).unwrap_or(true);
        let prefix_width = if inline_first_line {
            label.chars().count() + 5
        } else {
            4
        };
        let mut body = String::new();
        self.with_prefix(prefix_width, || {
            for child in arena[node_ref].children(arena) {
                self.render_block(
                    &mut body,
                    arena,
                    child,
                    source,
                    footnote_labels,
                    heading_shift,
                )?;
            }
            anyhow::Ok(())
        })?;
        write_footnote_definition(out, label, body.trim_end_matches('\n'), inline_first_line)?;
        out.push('\n');
        Ok(())
    }
}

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

pub(super) fn collect_footnote_labels(
    arena: &Arena,
    doc_ref: NodeRef,
    source: &str,
) -> Result<FootnoteLabels> {
    let mut nodes = Vec::new();
    collect_footnote_nodes(arena, doc_ref, &mut nodes);

    let mut map = FootnoteLabels::new();
    for node_ref in nodes {
        let Some(label) = footnote_label_from_source_at_node(arena, node_ref, source) else {
            let pos = arena[node_ref].pos().unwrap_or_default();
            bail!("failed to read footnote label from source at byte offset {pos}");
        };
        map.push((node_ref, label));
    }
    Ok(map)
}

fn footnote_label_from_source_at_node(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let pos = arena[node_ref].pos()?;
    let tail = source_tail_at_pos(source, pos)?;
    parse_footnote_label_from_line(tail)
}

fn parse_footnote_label_from_line(line: &str) -> Option<String> {
    let line = line.trim_start_matches([' ', '\t']);
    let rest = line.strip_prefix("[^")?;
    let end = rest.find(']')?;
    if end == 0 {
        return None;
    }
    let label = &rest[..end];
    let tail = rest[end + 1..].trim_start_matches([' ', '\t']);
    if !tail.starts_with(':') {
        return None;
    }
    Some(label.to_string())
}

fn collect_footnote_nodes(arena: &Arena, node_ref: NodeRef, out: &mut Vec<NodeRef>) {
    if rushdown::matches_extension_kind!(arena, node_ref, FootnoteDefinition) {
        out.push(node_ref);
    }
    for child in arena[node_ref].children(arena) {
        collect_footnote_nodes(arena, child, out);
    }
}
