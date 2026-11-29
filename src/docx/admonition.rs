use anyhow::{bail, Result};
use docx_rs::*;
use rushdown::ast::{Arena, KindData, NodeRef};

use super::inline::run_child;
use super::tables::{Frame, TableLayout};
use super::{DocxRenderer, RenderContext};

/// The styles and the default title of each admonition type: (type, header
/// style ID, body style ID, default title). The theme `docx.yaml` defines
/// the styles. A header style is based on `AdmonitionHeader`. A body style
/// is based on `AdmonitionBody`.
const ADMONITION_STYLES: &[(&str, &str, &str, &str)] = &[
    ("note", "AdmonitionNoteHeader", "AdmonitionNoteBody", "Note"),
    (
        "warning",
        "AdmonitionWarningHeader",
        "AdmonitionWarningBody",
        "Warning",
    ),
    (
        "important",
        "AdmonitionImportantHeader",
        "AdmonitionImportantBody",
        "Important",
    ),
    (
        "caution",
        "AdmonitionCautionHeader",
        "AdmonitionCautionBody",
        "Caution",
    ),
    ("tip", "AdmonitionTipHeader", "AdmonitionTipBody", "Tip"),
    (
        "related",
        "AdmonitionRelatedHeader",
        "AdmonitionRelatedBody",
        "Related",
    ),
];

/// Gives the default title of the admonition type `adm_type`.
pub(super) fn default_title(adm_type: &str) -> &'static str {
    ADMONITION_STYLES
        .iter()
        .find(|(t, ..)| *t == adm_type)
        .expect("ADMONITION_STYLES covers ADMONITION_TYPES")
        .3
}

/// Gives the body style ID of the admonition type `adm_type`.
pub(super) fn body_style(adm_type: &str) -> &'static str {
    ADMONITION_STYLES
        .iter()
        .find(|(t, ..)| *t == adm_type)
        .expect("ADMONITION_STYLES covers ADMONITION_TYPES")
        .2
}

/// Gives the admonition type of the fenced div `node_ref`, or `None` for a
/// fenced div that is not an admonition.
pub(super) fn fenced_div_admonition(
    arena: &Arena,
    source: &str,
    node_ref: NodeRef,
) -> Option<&'static str> {
    let classes = arena[node_ref]
        .attributes()
        .get("class")
        .map(|v| v.str(source))
        .unwrap_or_default();
    crate::admonition_type(&classes)
}

impl<'a> DocxRenderer<'a> {
    /// Render an admonition block with the styles of its type.
    ///
    /// - Title paragraph: the header style of the type, with no space
    ///   after it.
    /// - Body: a one-cell table (the frame) after the title paragraph, and
    ///   an empty paragraph after the frame. The frame has the border and
    ///   the fill of the body style. Its top border is the bottom border of
    ///   the title paragraph.
    /// - Body paragraphs, a sole image and a diagram take the body style
    ///   with no paragraph border.
    /// - Other body blocks (lists, tables, code, captions, block quotes)
    ///   keep their own styles. A table is a nested table in the frame.
    pub(super) fn render_admonition(
        &self,
        mut docx: Docx,
        context: &RenderContext<'_>,
        node_ref: NodeRef,
        adm_type: &str,
    ) -> Result<Docx> {
        let arena = context.arena;
        let children: Vec<_> = arena[node_ref].children(arena).collect();
        let &(_, header_style, body_style, default_title) = ADMONITION_STYLES
            .iter()
            .find(|(t, ..)| *t == adm_type)
            .expect("ADMONITION_STYLES covers ADMONITION_TYPES");

        let (title, skip_first) = if let Some(&first) = children.first() {
            if matches!(arena[first].kind_data(), KindData::Heading(_)) {
                let title = self.collect_text_runs(context, first, None)?;
                (title, true)
            } else {
                (vec![run_child(Run::new().add_text(default_title))], false)
            }
        } else {
            (vec![run_child(Run::new().add_text(default_title))], false)
        };

        // ── Title paragraph ─────────────────────────────────────────
        let mut title_para = Paragraph::new().style(header_style);
        title_para.children.extend(title);
        docx = docx.add_paragraph(title_para);
        let title_index = docx.document.children.len() - 1;

        // ── Body children ───────────────────────────────────────────
        // The body renders into the document first. Thus the document
        // keeps the numbering of the lists. Then the body blocks move into
        // the frame. The frame layout comes before the layouts of the
        // tables in the body.
        let body = if skip_first {
            &children[1..]
        } else {
            &children[..]
        };
        let context = RenderContext {
            paragraph_style: Some(body_style),
            ..*context
        };
        let body_start = docx.document.children.len();
        let layout_index = self.tables.borrow().len();
        for &child in body {
            docx = self.render_block(docx, &context, child)?;
        }
        if docx.document.children.len() == body_start {
            return Ok(docx);
        }

        // ── Frame ───────────────────────────────────────────────────
        if let DocumentChild::Paragraph(title) = &mut docx.document.children[title_index] {
            title.property = title
                .property
                .clone()
                .line_spacing(LineSpacing::new().after(0));
        }
        let params = self.params;
        let frame = Frame {
            left: params.style_property(body_style, |s| s.borders.left),
            bottom: params.style_property(body_style, |s| s.borders.bottom),
            right: params.style_property(body_style, |s| s.borders.right),
            text_width: params.page.text_width(),
        };
        let mut cell = TableCell::new().width(frame.width() as usize, WidthType::Dxa);
        if let Some(fill) = params.style_property(body_style, |s| s.fill) {
            cell = cell.shading(Shading::new().fill(fill.to_string()));
        }
        for child in docx.document.children.drain(body_start..) {
            cell = match child {
                DocumentChild::Paragraph(mut para) => {
                    if para.property.style.as_ref().map(|s| s.val.as_str()) == Some(body_style) {
                        para.property = para.property.clear_all_borders();
                    }
                    cell.add_paragraph(*para)
                }
                DocumentChild::Table(table) => cell.add_table(*table),
                _ => bail!("unexpected block in the body of an admonition"),
            };
        }
        self.tables
            .borrow_mut()
            .insert(layout_index, TableLayout::Frame(frame));
        Ok(docx
            .add_table(Table::without_borders(vec![TableRow::new(vec![cell])]))
            .add_paragraph(Paragraph::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::ADMONITION_STYLES;
    use crate::theme::{Theme, EMBEDDED_THEME_NAMES};
    use crate::ADMONITION_TYPES;

    #[test]
    fn admonition_styles_cover_each_type() {
        let types: Vec<_> = ADMONITION_STYLES.iter().map(|(t, ..)| *t).collect();
        assert_eq!(types, ADMONITION_TYPES);
        for name in EMBEDDED_THEME_NAMES {
            let params = Theme::embedded(name).docx_params().unwrap();
            for (t, header, body, _) in ADMONITION_STYLES {
                for (id, base) in [(header, "AdmonitionHeader"), (body, "AdmonitionBody")] {
                    let style = params
                        .styles
                        .get(*id)
                        .unwrap_or_else(|| panic!("{name}: {t}: no style {id}"));
                    assert_eq!(style.based_on.as_deref(), Some(base), "{name}: {id}");
                }
            }
        }
    }
}
