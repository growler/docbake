use std::fmt::Write as _;

use anyhow::Result;
use rushdown::as_extension_data;
use rushdown::ast::{Arena, CodeBlockKind, KindData, NodeRef, Task, TextQualifier};
use rushdown_definition_list::{DefinitionList, Term, TermDefinition};
use rushdown_fenced_div::FencedDiv;
use rushdown_footnote::FootnoteDefinition;

use super::core::{starts_block, WRAP_SPACE};
use super::source_recovery::{
    backtick_fence, caption_prefix_from_source, closing_fence_from_opening,
    definition_child_indent_from_source, definition_prefix_from_source,
    fenced_div_closing_and_trailing_blank_lines, fenced_div_opening, opening_fence_from_source,
    render_node_attrs, verbatim_fenced_code_block_from_source,
};
use super::{
    FootnoteLabels, MarkdownFmtRenderer, CODE_LINE_MARKER, HTML_BLOCK_END_BLANK_LINE_MARKER,
    PRESERVE_BLANK_RUN_MARKER,
};

impl MarkdownFmtRenderer {
    pub(super) fn render_block(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
        footnote_labels: &FootnoteLabels,
        heading_shift: usize,
    ) -> Result<()> {
        match arena[node_ref].kind_data() {
            KindData::Paragraph(_) => {
                let mut inline = String::new();
                self.render_inline_children(&mut inline, arena, node_ref, source)?;
                let paragraph = match self.grid_like_paragraph_lines(arena, node_ref, source)? {
                    Some(lines) => lines,
                    None => self.wrap_paragraph(&inline),
                };
                out.push_str(&paragraph);
                out.push_str("\n\n");
            }
            KindData::Heading(heading) => {
                let level = (heading.level() as usize + heading_shift).min(6);
                out.push_str(&"#".repeat(level));
                out.push(' ');
                self.render_inline_children(out, arena, node_ref, source)?;
                if let Some(attrs) = render_node_attrs(arena, node_ref, source) {
                    out.push(' ');
                    out.push_str(&attrs);
                }
                out.push_str("\n\n");
            }
            KindData::ThematicBreak(_) => out.push_str("---\n\n"),
            KindData::CodeBlock(code) => match code.code_block_kind() {
                CodeBlockKind::Indented if follows_list(arena, node_ref) => {
                    // An indented code block after a list continues the last
                    // list item when the output content offset of the item is
                    // less than 5 columns, as for `-`, `1.` and `10.`. A fence
                    // line ends any list, so the code block after every list
                    // gets a fence and the renderer does not compute the offset.
                    let value: String = code
                        .value()
                        .iter(source)
                        .map(|line| line.to_string())
                        .collect();
                    let mut fence = backtick_fence(&value);
                    if fence.len() < 3 {
                        fence = "```".to_string();
                    }
                    out.push_str(&fence);
                    out.push('\n');
                    for line in code.value().iter(source) {
                        push_code_line(out, line.as_ref());
                    }
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&fence);
                    out.push_str("\n\n");
                }
                CodeBlockKind::Indented => {
                    for line in code.value().iter(source) {
                        let raw = line.as_ref();
                        let raw = raw
                            .strip_suffix("\r\n")
                            .or_else(|| raw.strip_suffix('\n'))
                            .unwrap_or(raw);
                        out.push_str("    ");
                        out.push_str(CODE_LINE_MARKER);
                        out.push_str(raw);
                        out.push('\n');
                    }
                    out.push('\n');
                }
                CodeBlockKind::Fenced => {
                    let opening = opening_fence_from_source(arena, node_ref, source)
                        .unwrap_or_else(|| {
                            let mut line = String::from("```");
                            line.push_str(&code.info().str(source));
                            line
                        });
                    let closing =
                        closing_fence_from_opening(&opening).unwrap_or_else(|| "```".to_string());

                    out.push_str(&opening);
                    out.push('\n');
                    for line in code.value().iter(source) {
                        push_code_line(out, line.as_ref());
                    }
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&closing);
                    out.push_str("\n\n");
                }
                _ => {
                    out.push_str("```");
                    out.push_str(&code.info().str(source));
                    out.push('\n');
                    for line in code.value().iter(source) {
                        push_code_line(out, line.as_ref());
                    }
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("```\n\n");
                }
            },
            KindData::Blockquote(_) => {
                let mut inner = String::new();
                self.with_prefix(2, || {
                    for child in arena[node_ref].children(arena) {
                        self.render_block(
                            &mut inner,
                            arena,
                            child,
                            source,
                            footnote_labels,
                            heading_shift,
                        )?;
                    }
                    anyhow::Ok(())
                })?;
                let inner = inner.trim_end_matches('\n');
                for line in inner.lines() {
                    if line.is_empty() {
                        out.push_str(">\n");
                    } else {
                        out.push_str("> ");
                        out.push_str(line);
                        out.push('\n');
                    }
                }
                out.push('\n');
            }
            KindData::List(list) => {
                let tight = list.is_tight();
                let ordered = list.is_ordered();
                let list_marker = list.marker() as char;
                let unordered_marker = if ordered { '-' } else { list_marker };
                let ordered_marker = list_marker;
                let start = list.start() as usize;
                for (index, item) in (start..).zip(arena[node_ref].children(arena)) {
                    let mut marker = if ordered {
                        format!("{index}{ordered_marker} ")
                    } else {
                        format!("{unordered_marker} ")
                    };
                    let indent = " ".repeat(marker.len());
                    if let KindData::ListItem(li) = arena[item].kind_data() {
                        match li.task() {
                            Some(Task::Completed) => marker.push_str("[x] "),
                            Some(Task::Active) => marker.push_str("[ ] "),
                            _ => {}
                        }
                    }
                    let mut first_output_line = true;
                    for child in arena[item].children(arena) {
                        let mut rendered = if !tight {
                            verbatim_fenced_code_block_from_source(arena, child, source)
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        let verbatim = !rendered.is_empty();
                        if !verbatim {
                            self.with_prefix(marker.chars().count(), || {
                                if tight
                                    && matches!(arena[child].kind_data(), KindData::Paragraph(_))
                                {
                                    self.render_inline_children(
                                        &mut rendered,
                                        arena,
                                        child,
                                        source,
                                    )?;
                                    rendered = match self
                                        .grid_like_paragraph_lines(arena, child, source)?
                                    {
                                        Some(lines) => lines,
                                        None => self.wrap_paragraph(&rendered),
                                    };
                                } else {
                                    self.render_block(
                                        &mut rendered,
                                        arena,
                                        child,
                                        source,
                                        footnote_labels,
                                        heading_shift,
                                    )?;
                                }
                                anyhow::Ok(())
                            })?;
                        }
                        let rendered = rendered.trim_end_matches('\n');
                        if rendered.is_empty() {
                            continue;
                        }

                        // Without a blank line, the term of a later definition
                        // list joins the block before it. The blank line does
                        // not make the list loose.
                        if tight
                            && !first_output_line
                            && rushdown::matches_extension_kind!(arena, child, DefinitionList)
                        {
                            out.push('\n');
                        }

                        if !tight && !first_output_line {
                            out.push('\n');
                        }
                        for line in rendered.lines() {
                            if first_output_line {
                                out.push_str(&marker);
                                out.push_str(line);
                                out.push('\n');
                                first_output_line = false;
                            } else if line.is_empty() {
                                out.push('\n');
                            } else if verbatim {
                                out.push_str(line);
                                out.push('\n');
                            } else {
                                out.push_str(&indent);
                                out.push_str(line);
                                out.push('\n');
                            }
                        }
                    }
                    if !tight {
                        out.push('\n');
                    }
                }
                if tight {
                    out.push('\n');
                }
            }
            KindData::Table(_) => {
                self.render_any_table(out, arena, node_ref, source)?;
            }
            KindData::HtmlBlock(html) => {
                // An HTML block without its end condition ends with its
                // container, and the parser puts the empty lines before the
                // next block into the value. The container writes one of these
                // lines as its separator line, so the last empty line gets
                // `HTML_BLOCK_END_BLANK_LINE_MARKER`.
                let lines: Vec<_> = html.value().iter(source).collect();
                for (i, line) in lines.iter().enumerate() {
                    let line: &str = line.as_ref();
                    if i > 0 && i + 1 == lines.len() && line == "\n" {
                        out.push_str(HTML_BLOCK_END_BLANK_LINE_MARKER);
                        out.push('\n');
                    } else {
                        push_code_line(out, line);
                    }
                }
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push('\n');
            }
            KindData::LinkReferenceDefinition(def) => {
                if self.suppress_link_reference_definitions {
                    return Ok(());
                }
                write!(
                    out,
                    "[{}]: {}",
                    def.label().str(source),
                    def.destination().str(source)
                )?;
                if let Some(title) = def.title().as_option() {
                    write!(
                        out,
                        " \"{}\"",
                        super::source_recovery::escape_md_title(&title.str(source))
                    )?;
                }
                out.push_str("\n\n");
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(arena, node_ref, DefinitionList) =>
            {
                self.render_definition_list(
                    out,
                    arena,
                    node_ref,
                    source,
                    footnote_labels,
                    heading_shift,
                )?;
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(arena, node_ref, FencedDiv) =>
            {
                if let Some(profile) = self.graph_profile.as_ref() {
                    if !crate::conditional::fenced_div_is_visible(arena, node_ref, source, profile)?
                    {
                        return Ok(());
                    }
                }
                if self.suppress_include_fenced_divs {
                    let classes = arena[node_ref]
                        .attributes()
                        .get("class")
                        .map(|value| value.str(source))
                        .unwrap_or_default();
                    if classes
                        .split_whitespace()
                        .any(|class_name| class_name == "include")
                    {
                        return Ok(());
                    }
                }
                self.render_fenced_div(
                    out,
                    arena,
                    node_ref,
                    source,
                    footnote_labels,
                    heading_shift,
                )?;
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(arena, node_ref, crate::caption::Caption) =>
            {
                self.render_caption(out, arena, node_ref, source, footnote_labels, heading_shift)?;
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(
                    arena,
                    node_ref,
                    crate::caption::CaptionText
                ) =>
            {
                self.render_inline_children(out, arena, node_ref, source)?;
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(arena, node_ref, crate::diagram::Diagram) =>
            {
                self.render_diagram_block(out, arena, node_ref, source)?;
            }
            KindData::Extension(_)
                if rushdown::matches_extension_kind!(arena, node_ref, FootnoteDefinition) =>
            {
                if self.suppress_footnote_definitions {
                    return Ok(());
                }
                self.render_footnote_definition(
                    out,
                    arena,
                    node_ref,
                    source,
                    footnote_labels,
                    heading_shift,
                )?;
            }
            KindData::Extension(_) => {}
            _ => {}
        }
        Ok(())
    }

    fn render_diagram_block(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
    ) -> Result<()> {
        let diagram = as_extension_data!(arena, node_ref, crate::diagram::Diagram);
        let opening = opening_fence_from_source(arena, node_ref, source).unwrap_or_else(|| {
            let lang = match diagram.diagram_type() {
                crate::diagram::DiagramType::Mermaid => "mermaid",
                crate::diagram::DiagramType::PlantUml => "plantuml",
                crate::diagram::DiagramType::Typst => "typst",
                crate::diagram::DiagramType::DrawIo => "drawio",
                crate::diagram::DiagramType::D2 => "d2",
            };
            let mut line = String::from("```");
            line.push_str(lang);
            line
        });
        let closing = closing_fence_from_opening(&opening).unwrap_or_else(|| "```".to_string());

        out.push_str(&opening);
        out.push('\n');
        let body = crate::diagram::collect_diagram_source(diagram, source);
        for line in body.split_inclusive('\n') {
            push_code_line(out, line);
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&closing);
        out.push_str("\n\n");
        Ok(())
    }

    fn render_caption(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
        footnote_labels: &FootnoteLabels,
        heading_shift: usize,
    ) -> Result<()> {
        let caption = as_extension_data!(arena, node_ref, crate::caption::Caption);

        let mut block_child = None;
        let mut caption_text_child = None;
        for child in arena[node_ref].children(arena) {
            if rushdown::matches_extension_kind!(arena, child, crate::caption::CaptionText) {
                caption_text_child = Some(child);
            } else {
                block_child = Some(child);
            }
        }

        let prefix = caption_prefix_from_source(arena, node_ref, block_child, source)
            .unwrap_or_else(|| match caption.kind() {
                crate::caption::CaptionKind::Table => "Table:".to_string(),
                crate::caption::CaptionKind::Figure => "Figure:".to_string(),
                crate::caption::CaptionKind::Listing => "Listing:".to_string(),
            });

        let mut caption_line = String::new();
        caption_line.push_str(&prefix);
        if let Some(ct) = caption_text_child {
            let mut caption_text = String::new();
            self.render_inline_children(&mut caption_text, arena, ct, source)?;
            let caption_text = caption_text.trim_start();
            if !caption_text.is_empty() {
                caption_line.push(' ');
                caption_line.push_str(caption_text);
            }
        }
        if let Some(attrs) = render_node_attrs(arena, node_ref, source) {
            if !caption_line.ends_with(' ') {
                caption_line.push(' ');
            }
            caption_line.push_str(&attrs);
        }

        match caption.position() {
            crate::caption::CaptionPosition::Before => {
                out.push_str(caption_line.trim_end_matches([' ', '\t']));
                out.push_str("\n\n");
                if let Some(block) = block_child {
                    self.render_block(out, arena, block, source, footnote_labels, heading_shift)?;
                }
            }
            crate::caption::CaptionPosition::After => {
                if let Some(block) = block_child {
                    self.render_block(out, arena, block, source, footnote_labels, heading_shift)?;
                }
                out.push_str(caption_line.trim_end_matches([' ', '\t']));
                out.push_str("\n\n");
            }
        }
        Ok(())
    }

    fn render_fenced_div(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
        footnote_labels: &FootnoteLabels,
        heading_shift: usize,
    ) -> Result<()> {
        let opening = fenced_div_opening(arena, node_ref, source);
        out.push_str(&opening);
        out.push('\n');

        let mut previous: Option<NodeRef> = None;
        for child in arena[node_ref].children(arena) {
            let mut rendered = String::new();
            self.render_block(
                &mut rendered,
                arena,
                child,
                source,
                footnote_labels,
                heading_shift,
            )?;
            let rendered = rendered.trim_end_matches('\n');
            // A child can have no output, for example a link reference
            // definition in a build. It gets no separator.
            if rendered.is_empty() {
                continue;
            }

            if let Some(previous) = previous {
                let separator = if matches!(arena[previous].kind_data(), KindData::Heading(_))
                    && matches!(arena[child].kind_data(), KindData::Heading(_))
                {
                    "\n"
                } else {
                    "\n\n"
                };
                out.push_str(separator);
            }
            out.push_str(rendered);
            previous = Some(child);
        }
        if previous.is_some() {
            out.push('\n');
        }

        let (closing, trailing_blank_lines) = fenced_div_closing_and_trailing_blank_lines(
            arena, node_ref, source,
        )
        .unwrap_or_else(|| {
            let closing = closing_fence_from_opening(&opening).unwrap_or_else(|| ":::".to_string());
            (closing, 1)
        });

        out.push_str(&closing);
        out.push('\n');
        // List and quote renderers prefix each line, so post_process
        // can match the marker only outside of these containers.
        let top_level = std::iter::successors(arena[node_ref].parent(), |p| arena[*p].parent())
            .all(|p| {
                matches!(arena[p].kind_data(), KindData::Document(_))
                    || rushdown::matches_extension_kind!(arena, p, FencedDiv)
            });
        if top_level {
            out.push_str(PRESERVE_BLANK_RUN_MARKER);
            out.push('\n');
        }
        for _ in 0..trailing_blank_lines.max(1) {
            out.push('\n');
        }
        Ok(())
    }

    fn render_definition_list(
        &self,
        out: &mut String,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
        footnote_labels: &FootnoteLabels,
        heading_shift: usize,
    ) -> Result<()> {
        let tight = crate::definition_list_is_tight(arena, node_ref);
        let children: Vec<NodeRef> = arena[node_ref].children(arena).collect();
        let mut index = 0usize;

        while index < children.len() {
            if !rushdown::matches_extension_kind!(arena, children[index], Term) {
                index += 1;
                continue;
            }
            let first_in_group =
                index == 0 || !rushdown::matches_extension_kind!(arena, children[index - 1], Term);
            let term_ref = children[index];
            index += 1;

            let mut definitions = Vec::new();
            while index < children.len()
                && rushdown::matches_extension_kind!(arena, children[index], TermDefinition)
            {
                definitions.push(children[index]);
                index += 1;
            }

            // The first term of a group is at a block start. A later term is
            // a paragraph continuation line in the source, and an indent of
            // four columns keeps it from a block start.
            let mut term = String::new();
            self.render_inline_children(&mut term, arena, term_ref, source)?;
            if first_in_group {
                out.push_str(&escape_list_or_div_marker(&term));
            } else {
                if term.split([' ', '\t']).next().is_some_and(starts_block) {
                    out.push_str("    ");
                }
                out.push_str(&term);
            }
            out.push('\n');

            let has_definitions = !definitions.is_empty();
            if !tight && has_definitions {
                out.push('\n');
            }

            for def_ref in definitions {
                // An indented code block as the first child has the content
                // offset of 6 columns, and the code renderer writes its four
                // code columns.
                let starts_with_indented_code = arena[def_ref].first_child().is_some_and(|child| {
                    matches!(
                        arena[child].kind_data(),
                        KindData::CodeBlock(code)
                            if matches!(code.code_block_kind(), CodeBlockKind::Indented)
                    )
                });
                let definition_prefix = if starts_with_indented_code {
                    ":     ".to_string()
                } else {
                    let prefix = definition_prefix_from_source(arena, def_ref, source)
                        .unwrap_or_else(|| ":  ".to_string());
                    // The width of a tab depends on its column, so a marker
                    // with a tab gets spaces up to the content offset.
                    if prefix.contains('\t') {
                        let offset = crate::definition_content_offset(&prefix);
                        format!(":{}", " ".repeat(offset - 1))
                    } else {
                        prefix
                    }
                };
                let wrapped_indent = " ".repeat(definition_prefix.chars().count());
                let content_width = crate::definition_content_offset(&definition_prefix);
                let children: Vec<NodeRef> = arena[def_ref].children(arena).collect();
                let Some((first_child, rest)) = children.split_first() else {
                    out.push_str(":\n");
                    continue;
                };

                let mut first_rendered = String::new();
                self.with_prefix(definition_prefix.chars().count(), || {
                    self.render_block(
                        &mut first_rendered,
                        arena,
                        *first_child,
                        source,
                        footnote_labels,
                        heading_shift,
                    )
                })?;
                let first_rendered = first_rendered.trim_end_matches('\n');
                let mut first_line = true;
                for line in first_rendered.lines() {
                    if first_line {
                        out.push_str(&definition_prefix);
                        out.push_str(line);
                        out.push('\n');
                        first_line = false;
                    } else if line.is_empty() {
                        out.push('\n');
                    } else {
                        out.push_str(&wrapped_indent);
                        out.push_str(line);
                        out.push('\n');
                    }
                }

                for child in rest {
                    // The code renderer writes the four code columns and the
                    // raw line, or a fence after a list, so the child needs
                    // only the content indent of the description.
                    let indented_code = matches!(
                        arena[*child].kind_data(),
                        KindData::CodeBlock(code)
                            if matches!(code.code_block_kind(), CodeBlockKind::Indented)
                    );
                    // A later block is always at or past the content offset of
                    // the description. The source can give less, for example
                    // when the line starts with a block quote marker.
                    let child_indent = if indented_code {
                        " ".repeat(content_width)
                    } else {
                        let recovered =
                            definition_child_indent_from_source(arena, def_ref, *child, source)
                                .unwrap_or_else(|| wrapped_indent.clone());
                        " ".repeat(recovered.len().max(content_width))
                    };
                    let mut rendered = String::new();
                    self.with_prefix(child_indent.chars().count(), || {
                        self.render_block(
                            &mut rendered,
                            arena,
                            *child,
                            source,
                            footnote_labels,
                            heading_shift,
                        )
                    })?;
                    let rendered = rendered.trim_end_matches('\n');
                    if rendered.is_empty() {
                        continue;
                    }
                    out.push('\n');
                    for line in rendered.lines() {
                        if line.is_empty() {
                            out.push('\n');
                        } else {
                            out.push_str(&child_indent);
                            out.push_str(line);
                            out.push('\n');
                        }
                    }
                }
            }
            let next_is_term = children
                .get(index)
                .is_some_and(|next| rushdown::matches_extension_kind!(arena, *next, Term));
            if has_definitions || !next_is_term {
                out.push('\n');
            }
        }

        Ok(())
    }

    /// Renders a paragraph with its source line breaks when each line starts
    /// with `+` or `|`. A malformed grid table parses as such a paragraph,
    /// and a reflow would join its rows into one line.
    fn grid_like_paragraph_lines(
        &self,
        arena: &Arena,
        node_ref: NodeRef,
        source: &str,
    ) -> Result<Option<String>> {
        let mut text = String::new();
        for child in arena[node_ref].children(arena) {
            self.render_inline(&mut text, arena, child, source)?;
            let soft_break = matches!(arena[child].kind_data(),
                KindData::Text(t) if t.has_qualifiers(TextQualifier::SOFT_LINE_BREAK));
            if soft_break && text.ends_with(' ') {
                text.pop();
                text.push('\n');
            }
        }
        let text = text.trim_matches(WRAP_SPACE);
        let grid_like = text.contains('\n')
            && text
                .lines()
                .all(|line| line.starts_with('+') || line.starts_with('|'));
        Ok(grid_like.then(|| text.to_string()))
    }
}

/// Writes `text`, a part of a code block or HTML block value. At the start of
/// a line, it writes `CODE_LINE_MARKER` first, so the container prefixes go in
/// front of the marker and `post_process` keeps the value text.
fn push_code_line(out: &mut String, text: &str) {
    if out.is_empty() || out.ends_with('\n') {
        out.push_str(CODE_LINE_MARKER);
    }
    out.push_str(text);
}

/// Returns true when the block that the renderer writes directly before the
/// code block `node_ref` is a list. A caption after the code block writes the
/// code block first, so the block before the caption counts.
fn follows_list(arena: &Arena, node_ref: NodeRef) -> bool {
    let mut node = node_ref;
    if let Some(parent) = arena[node].parent() {
        if rushdown::matches_extension_kind!(arena, parent, crate::caption::Caption)
            && matches!(
                as_extension_data!(arena, parent, crate::caption::Caption).position(),
                crate::caption::CaptionPosition::After
            )
        {
            node = parent;
        }
    }
    arena[node]
        .previous_sibling()
        .is_some_and(|prev| matches!(arena[prev].kind_data(), KindData::List(_)))
}

/// Returns `line` with a backslash before the list item marker or the fenced
/// div fence at its start, so that the line at a block start reads as text.
pub(super) fn escape_list_or_div_marker(line: &str) -> String {
    if line.starts_with(":::") {
        return format!("\\{line}");
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let marker_len = match line.as_bytes().first() {
        Some(b'-' | b'+' | b'*') => 1,
        _ if (1..=9).contains(&digits)
            && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) =>
        {
            digits + 1
        }
        _ => return line.to_string(),
    };
    if !matches!(line.as_bytes().get(marker_len), None | Some(b' ' | b'\t')) {
        return line.to_string();
    }
    let (number, delimiter) = line.split_at(marker_len - 1);
    format!("{number}\\{delimiter}")
}
