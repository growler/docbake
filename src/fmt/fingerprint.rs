//! Fingerprints of the top-level blocks of a Markdown body.
//!
//! A fingerprint describes one block without its layout. It holds the kind
//! name, the data, and the attributes of each node in the block, and the text
//! of the Text nodes in one normal form: adjacent Text nodes are joined, a
//! soft line break is a space, and a run of spaces and tabs is one space. A
//! hard line break is a separate item. Values are raw: escapes and entities
//! are not decoded. The fingerprint has no positions and no segments.

use std::fmt::Write as _;

use rushdown::ast::{Arena, KindData, LinkKind, NodeRef, TextQualifier};
use rushdown::parser::{AstTransformer as _, ParseOptions, Parser};
use rushdown::text::{BasicReader, Lines};
use rushdown_definition_list::TermDefinition;
use rushdown_footnote::{FootnoteDefinition, FootnoteReference};
use rushdown_meta::MetaBlock;

use crate::caption::{Caption, CaptionAstTransformer};
use crate::diagram::Diagram;
use crate::markdown::markdown_parser;

/// Returns one fingerprint for each top-level block of `source`.
///
/// `source` is a body text without front matter. The caller removes the
/// front matter.
#[cfg(test)]
pub(crate) fn block_fingerprints(source: &str) -> Vec<String> {
    let (arena, doc_ref) = parse(source);
    tree_fingerprints(&arena, doc_ref, source)
}

thread_local! {
    /// The parser of each parse of the format engine on this thread. A parse
    /// makes a new context and a new arena, so a parse does not change the
    /// parser.
    static PARSER: Parser = markdown_parser();
}

/// Parses `source` with the project parser and applies the caption transform.
pub(super) fn parse(source: &str) -> (Arena, NodeRef) {
    PARSER.with(|parser| parse_with(parser, source, CaptionAstTransformer::quiet()))
}

/// Parses `source` as `parse` does, and writes the warnings of the caption
/// transform to stderr.
#[cfg(any(feature = "cli", test))]
pub(super) fn parse_with_warnings(source: &str) -> (Arena, NodeRef) {
    PARSER.with(|parser| parse_with(parser, source, CaptionAstTransformer::new()))
}

/// Parses `source` with `parser` and applies `captions`.
fn parse_with(parser: &Parser, source: &str, captions: CaptionAstTransformer) -> (Arena, NodeRef) {
    let (mut arena, doc_ref) = parser.parse(source, ParseOptions::default());
    let mut reader = BasicReader::new(source);
    let mut ctx = rushdown::parser::Context::new();
    captions.transform(&mut arena, doc_ref, &mut reader, &mut ctx);
    (arena, doc_ref)
}

/// Returns one fingerprint for each child of the document node `doc_ref`.
pub(super) fn tree_fingerprints(arena: &Arena, doc_ref: NodeRef, source: &str) -> Vec<String> {
    arena[doc_ref]
        .children(arena)
        .map(|child| {
            let mut out = String::new();
            write_node(arena, child, source, 0, &mut out);
            out
        })
        .collect()
}

/// Writes one line for `node_ref`, then the lines of its children.
fn write_node(arena: &Arena, node_ref: NodeRef, source: &str, depth: usize, out: &mut String) {
    let node = &arena[node_ref];
    let data = node.kind_data();
    indent(depth, out);
    out.push_str(data.kind_name());
    match data {
        KindData::Heading(h) => {
            let _ = write!(out, " level={}", h.level());
        }
        KindData::CodeBlock(c) => {
            let _ = write!(
                out,
                " info={:?} value={:?}",
                c.info().str(source),
                lines(c.value(), source)
            );
        }
        KindData::List(l) => {
            let _ = write!(
                out,
                " marker={:?} start={} tight={}",
                l.marker() as char,
                l.start(),
                l.is_tight()
            );
        }
        KindData::ListItem(item) => {
            let _ = write!(out, " task={:?}", item.task());
        }
        KindData::HtmlBlock(h) => {
            let _ = write!(out, " value={:?}", lines(h.value(), source));
        }
        KindData::CodeSpan(c) => {
            let _ = write!(out, " value={:?}", c.value().str(source));
        }
        KindData::RawHtml(r) => {
            let _ = write!(out, " value={:?}", r.str(source));
        }
        KindData::Link(l) => {
            let _ = write!(
                out,
                " destination={:?} title={:?}",
                l.destination().str(source),
                l.title().str(source)
            );
            if matches!(l.link_kind(), LinkKind::Auto(_)) {
                out.push_str(" auto");
            }
        }
        KindData::Image(i) => {
            let _ = write!(
                out,
                " destination={:?} title={:?}",
                i.destination().str(source),
                i.title().str(source)
            );
        }
        KindData::LinkReferenceDefinition(d) => {
            let _ = write!(
                out,
                " label={:?} destination={:?} title={:?}",
                d.label().str(source),
                d.destination().str(source),
                d.title().str(source)
            );
        }
        KindData::TableCell(c) => {
            let _ = write!(out, " align={}", c.alignment().as_str());
        }
        KindData::Extension(ext) => {
            let any = ext.as_ref() as &dyn std::any::Any;
            if let Some(m) = any.downcast_ref::<MetaBlock>() {
                let value: String = m.value().iter().map(|s| s.str(source)).collect();
                let _ = write!(out, " value={value:?}");
            } else if let Some(r) = any.downcast_ref::<FootnoteReference>() {
                let _ = write!(out, " label={:?}", r.label().str(source));
            } else if let Some(d) = any.downcast_ref::<FootnoteDefinition>() {
                let _ = write!(out, " label={:?}", d.label().str(source));
            } else if let Some(d) = any.downcast_ref::<TermDefinition>() {
                let _ = write!(out, " tight={}", d.is_tight());
            } else if let Some(d) = any.downcast_ref::<Diagram>() {
                let _ = write!(
                    out,
                    " type={:?} value={:?}",
                    d.diagram_type(),
                    lines(d.value(), source)
                );
            } else if let Some(c) = any.downcast_ref::<Caption>() {
                let _ = write!(out, " kind={:?} position={:?}", c.kind(), c.position());
            }
        }
        _ => {}
    }
    for (name, value) in node.attributes().iter() {
        let _ = write!(out, " @{name}={:?}", value.str(source));
    }
    out.push('\n');
    write_children(arena, node_ref, source, depth + 1, out);
}

/// Writes the children of `node_ref`. Adjacent Text nodes give one text
/// item. A Text range that starts or ends inside a character gives the item
/// `TextBytes` with the bytes of the range.
fn write_children(arena: &Arena, node_ref: NodeRef, source: &str, depth: usize, out: &mut String) {
    let mut run = String::new();
    for child in arena[node_ref].children(arena) {
        if let KindData::Text(text) = arena[child].kind_data() {
            match text.index() {
                Some(index)
                    if !source.is_char_boundary(index.start())
                        || !source.is_char_boundary(index.stop()) =>
                {
                    flush_text(&mut run, depth, out);
                    indent(depth, out);
                    let bytes = &source.as_bytes()[index.start()..index.stop()];
                    let _ = writeln!(out, "TextBytes {bytes:02x?}");
                }
                _ => push_text(&mut run, &text.value().str(source)),
            }
            if text.has_qualifiers(TextQualifier::SOFT_LINE_BREAK) {
                push_text(&mut run, " ");
            }
            if text.has_qualifiers(TextQualifier::HARD_LINE_BREAK) {
                flush_text(&mut run, depth, out);
                indent(depth, out);
                out.push_str("HardBreak\n");
            }
        } else {
            flush_text(&mut run, depth, out);
            write_node(arena, child, source, depth, out);
        }
    }
    flush_text(&mut run, depth, out);
}

/// Adds `text` to the text run. A run of spaces and tabs becomes one space.
fn push_text(run: &mut String, text: &str) {
    for c in text.chars() {
        if c == ' ' || c == '\t' {
            if !run.ends_with(' ') {
                run.push(' ');
            }
        } else {
            run.push(c);
        }
    }
}

/// Writes the text run as one line when it is not empty, and clears it.
fn flush_text(run: &mut String, depth: usize, out: &mut String) {
    if run.is_empty() {
        return;
    }
    indent(depth, out);
    let _ = writeln!(out, "Text {run:?}");
    run.clear();
}

fn indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

/// Returns the lines of `value`, joined.
fn lines(value: &Lines, source: &str) -> String {
    value.iter(source).collect()
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::path::Path;

    use rushdown::ast::{Arena, KindData, NodeRef};

    use super::{block_fingerprints, parse, parse_with, tree_fingerprints};
    use crate::caption::CaptionAstTransformer;
    use crate::fmt::corpus;
    use crate::fmt::discovery::discover_markdown_files;
    use crate::fmt::generate::{case_count, generate};
    use crate::graph::build::split_front_matter;
    use crate::markdown::markdown_parser;

    fn same(a: &str, b: &str) {
        assert_eq!(block_fingerprints(a), block_fingerprints(b));
    }

    fn differ(a: &str, b: &str) {
        assert_ne!(block_fingerprints(a), block_fingerprints(b));
    }

    #[test]
    fn one_line_and_three_line_paragraph_are_equal() {
        same("one two three four\n", "one\ntwo three\nfour\n");
    }

    #[test]
    fn one_and_three_spaces_between_words_are_equal() {
        same("one two\n", "one   two\n");
    }

    #[test]
    fn pipe_table_with_and_without_cell_padding_is_equal() {
        same("| a | b |\n|---|---|\n| 1 | 2 |\n", "|a|b|\n|-|-|\n|1|2|\n");
    }

    #[test]
    fn space_and_no_break_space_differ() {
        differ("a b\n", "a\u{a0}b\n");
    }

    #[test]
    fn code_span_with_one_and_two_spaces_differs() {
        differ("x `a b` y\n", "x `a  b` y\n");
    }

    #[test]
    fn link_title_with_and_without_backslash_differs() {
        differ("[x](u \"a\\*b\")\n", "[x](u \"a*b\")\n");
    }

    #[test]
    fn attribute_value_differs() {
        differ("# H {#a}\n", "# H {#b}\n");
    }

    #[test]
    fn hard_line_break_and_space_differ() {
        differ("a  \nb\n", "a b\n");
    }

    #[test]
    fn tight_and_loose_list_differ() {
        differ("- a\n- b\n", "- a\n\n- b\n");
    }

    #[test]
    fn fenced_code_with_one_and_two_empty_lines_differs() {
        differ("```\na\n\nb\n```\n", "```\na\n\n\nb\n```\n");
    }

    #[test]
    fn footnote_label_differs() {
        differ("x[^a]\n\n[^a]: t\n", "x[^b]\n\n[^b]: t\n");
    }

    #[test]
    fn html_block_with_one_more_space_differs() {
        differ(
            "<div class=\"a\">\n</div>\n",
            "<div  class=\"a\">\n</div>\n",
        );
    }

    #[test]
    fn list_start_number_differs() {
        differ("1. a\n", "2. a\n");
    }

    #[test]
    fn heading_level_differs() {
        differ("# a\n", "## a\n");
    }

    #[test]
    fn task_state_differs() {
        differ("- [ ] a\n", "- [x] a\n");
    }

    #[test]
    fn autolink_and_inline_link_differ() {
        differ(
            "<http://a.b/c&amp;d>\n",
            "[http://a.b/c&amp;d](http://a.b/c&amp;d)\n",
        );
    }

    #[test]
    fn tight_and_loose_definition_differ() {
        differ("a\n: b\n: c\n", "a\n: b\n\n: c\n");
    }

    #[test]
    fn caption_before_and_after_table_differs() {
        differ(
            "Table: T\n\n| a |\n|---|\n| 1 |\n",
            "| a |\n|---|\n| 1 |\n\nTable: T\n",
        );
    }

    #[test]
    fn diagram_value_differs() {
        differ("```mermaid\ngraph TD\n```\n", "```mermaid\ngraph LR\n```\n");
    }

    #[test]
    fn soft_break_after_inline_node_and_space_are_equal() {
        same("*a*\nb\n", "*a* b\n");
    }

    #[test]
    fn lazy_continuation_and_quote_marker_are_equal() {
        same("> a\nb\n", "> a\n> b\n");
    }

    #[test]
    fn code_span_continuation_indent_is_equal() {
        same("- x `a\n  b` y\n", "- x `a\n     b` y\n");
    }

    #[test]
    fn caption_and_table_give_one_block() {
        let fingerprints = block_fingerprints("Table: Values\n\n| a |\n|---|\n| 1 |\n");
        assert_eq!(fingerprints.len(), 1);
        assert!(fingerprints[0].starts_with("Caption "));
    }

    /// After an empty task box, the parser gives the Text of the next line a
    /// range that starts inside a character.
    #[test]
    fn text_range_inside_a_character_gives_its_bytes() {
        let input = "- [ ]\nПривет мир\n";
        let fingerprints = block_fingerprints(input);
        assert!(
            fingerprints.iter().any(|f| f.contains("TextBytes [80]")),
            "{fingerprints:?}"
        );
        differ(input, "- [ ]\nПривет миϠ\n");
        differ(input, "- [ ] р\n");
    }

    /// Returns the byte range of each Text node in the subtree of `node_ref`.
    /// It does not read the text: a range can start inside a character.
    fn text_ranges(arena: &Arena, node_ref: NodeRef, out: &mut Vec<Range<usize>>) {
        for child in arena[node_ref].children(arena) {
            if let KindData::Text(text) = arena[child].kind_data() {
                if let Some(index) = text.index() {
                    out.push(index.start()..index.stop());
                }
            }
            text_ranges(arena, child, out);
        }
    }

    /// `rushdown` defect: after an empty task box, the Text of the next line
    /// holds only the last byte of the line. The rest of the line is lost.
    /// Update this test when the parser is fixed.
    #[test]
    fn rushdown_keeps_only_last_byte_of_line_after_empty_task_box() {
        let input = "- [ ]\nhello world\n";
        let (arena, root) = parse(input);
        let mut ranges = Vec::new();
        text_ranges(&arena, root, &mut ranges);
        let texts: Vec<&str> = ranges.iter().map(|range| &input[range.clone()]).collect();
        assert_eq!(texts, ["d"]);
    }

    #[test]
    fn reused_parser_gives_fingerprints_of_a_new_parser() {
        let mut inputs: Vec<String> = corpus::cases()
            .into_iter()
            .filter(|case| !matches!(case.expect, corpus::Expect::Skip(_)))
            .map(|case| case.input)
            .collect();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("doc");
        for file in discover_markdown_files(&dir).unwrap() {
            inputs.push(std::fs::read_to_string(&file).unwrap());
        }
        inputs.extend((0..case_count()).map(generate));
        for input in &inputs {
            let (arena, root) = parse(input);
            let reused = tree_fingerprints(&arena, root, input);
            let (arena, root) =
                parse_with(&markdown_parser(), input, CaptionAstTransformer::quiet());
            assert_eq!(reused, tree_fingerprints(&arena, root, input), "{input:?}");
        }
    }

    #[test]
    fn each_doc_file_gives_fingerprints() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("doc");
        let files = discover_markdown_files(&dir).unwrap();
        assert!(!files.is_empty());
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let (_, body) = split_front_matter(&text);
            if body.lines().any(|line| !line.trim().is_empty()) {
                assert!(
                    !block_fingerprints(body).is_empty(),
                    "{} gives no fingerprint",
                    file.display()
                );
            }
        }
    }
}
