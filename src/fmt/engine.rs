use anyhow::{bail, Context, Result};
#[cfg(test)]
use rushdown::ast::KindData;
use rushdown::ast::{Arena, NodeRef};
#[cfg(test)]
use rushdown::parser::AstTransformer as _;
#[cfg(test)]
use rushdown::text::BasicReader;

use crate::fmt::edit::{self, Formatted};
use crate::fmt::renderer::MarkdownFmtRenderer;
use crate::fmt::rules;
#[cfg(test)]
use crate::graph::build::has_meta_block;
use crate::graph::build::{starts_with_meta_block, DELIMITERS};

/// Writes the graph document with the printer, without a paragraph wrap and
/// without table alignment. Then formats the printed text with the rules of
/// the engine. The build writes the caption warnings of the source files, so
/// the format writes no caption warnings.
pub(crate) fn format_prepared_markdown(
    prepared: &crate::graph::PreparedDocument,
    profile: &crate::conditional::RenderProfile,
) -> Result<Formatted> {
    let base_renderer = MarkdownFmtRenderer::new(usize::MAX, false);
    let graph_renderer = base_renderer.for_graph(profile.clone());
    let rendered = graph_renderer.render_prepared_document(prepared)?;
    edit::format_source_quietly(&post_process(&rendered))
        .context("failed to format the markdown output")
}

/// Formats `input` with the printer: it parses the file and writes the
/// document again, with its own wrap and table alignment.
#[cfg(test)]
pub(crate) fn print_markdown(input: &str) -> Result<String> {
    let (front_matter, body) = crate::graph::build::split_front_matter(input);
    // An empty line replaces each front matter line, as in the build. Then
    // the parser does not read a metadata block in the body.
    let parsed_source = match &front_matter {
        Some(front_matter) => "\n".repeat(front_matter.matches('\n').count()) + body,
        None => input.to_string(),
    };

    let parser = crate::build::markdown_parser();
    let (mut arena, doc_ref) =
        parser.parse(&parsed_source, rushdown::parser::ParseOptions::default());
    reject_meta_block(&arena, doc_ref)?;
    let starts_with_thematic_break = arena[doc_ref]
        .first_child()
        .is_some_and(|first| matches!(arena[first].kind_data(), KindData::ThematicBreak(_)));

    {
        let mut reader = BasicReader::new(&parsed_source);
        let mut ctx = rushdown::parser::Context::new();
        crate::caption::CaptionAstTransformer::new().transform(
            &mut arena,
            doc_ref,
            &mut reader,
            &mut ctx,
        );
    }

    let renderer = MarkdownFmtRenderer::new(rules::PARAGRAPH_LINE_WIDTH, rules::ALIGN_TABLES);
    let rendered = renderer.render_document(&arena, doc_ref, &parsed_source)?;
    let rendered = post_process(&rendered);

    let mut out = match front_matter {
        Some(front_matter) => front_matter + &rendered,
        None => {
            // The parser reads a first line of `---` as the start of front
            // matter, so a thematic break at the start is written as `***`.
            let out = match rendered.strip_prefix("---") {
                Some(rest) if starts_with_thematic_break => format!("***{rest}"),
                _ => rendered,
            };
            check_no_meta_block(&out)?;
            out
        }
    };

    if rules::ENSURE_FINAL_NEWLINE && !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

/// Returns an error when the first block of the parsed document is a
/// metadata block.
pub(super) fn reject_meta_block(arena: &Arena, doc_ref: NodeRef) -> Result<()> {
    if starts_with_meta_block(arena, doc_ref) {
        bail!(
            "a first line of only `-` characters starts front matter: {DELIMITERS}; \
             write a thematic break as `***`"
        );
    }
    Ok(())
}

/// Returns an error when the parser reads a metadata block at the start of
/// `out`, a formatted file without front matter.
#[cfg(test)]
fn check_no_meta_block(out: &str) -> Result<()> {
    let first_line = out.lines().next().unwrap_or_default().trim();
    if !first_line.is_empty() && first_line.bytes().all(|b| b == b'-') && has_meta_block(out) {
        bail!("the formatted text starts with a line of only `-` characters, which starts front matter");
    }
    Ok(())
}

fn post_process(text: &str) -> String {
    let mut out_lines = Vec::new();
    let mut blank_run = 0usize;
    let mut preserve_blank_run = false;

    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        // The last empty line of an HTML block value. When the next line is
        // the separator line of the same container and a block follows, the
        // parser reads the separator line as this value line, so this line is
        // omitted.
        if let Some((prefix, _)) =
            line.split_once(crate::fmt::renderer::HTML_BLOCK_END_BLANK_LINE_MARKER)
        {
            let prefix = prefix.trim_end_matches([' ', '\t']);
            blank_run = 0;
            preserve_blank_run = false;
            let mut rest = lines.clone();
            if rest
                .next()
                .is_some_and(|next| next.trim_end_matches([' ', '\t']) == prefix)
                && rest.any(|later| !later.trim_matches([' ', '\t']).is_empty())
            {
                continue;
            }
            out_lines.push(prefix.to_string());
            continue;
        }

        // The renderer marks each line of a code block or HTML block value.
        // The text before the marker is the container prefix. The value text
        // after it does not change, and it does not count as a blank line.
        // A value line of only spaces and tabs keeps its text only without a
        // prefix. In a container, the parser does not remove the container
        // indent from such a line in all cases, so the text would grow on
        // each format.
        if let Some((prefix, content)) = line.split_once(crate::fmt::renderer::CODE_LINE_MARKER) {
            let blank = content.trim_matches([' ', '\t']).is_empty();
            let line = if blank && !prefix.is_empty() {
                prefix.trim_end_matches([' ', '\t']).to_string()
            } else {
                format!("{prefix}{content}")
            };
            out_lines.push(line);
            blank_run = 0;
            preserve_blank_run = false;
            continue;
        }

        if line == crate::fmt::renderer::PRESERVE_BLANK_RUN_MARKER {
            preserve_blank_run = true;
            blank_run = 0;
            continue;
        }

        let line = if rules::TRIM_TRAILING_WHITESPACE {
            trim_trailing_whitespace(line)
        } else {
            line.to_string()
        };

        if line.trim_matches([' ', '\t']).is_empty() {
            if !preserve_blank_run && blank_run >= rules::MAX_CONSECUTIVE_BLANK_LINES {
                continue;
            }
            blank_run += 1;
        } else {
            blank_run = 0;
            preserve_blank_run = false;
        }
        out_lines.push(line);
    }

    out_lines
        .join("\n")
        .replace(crate::fmt::renderer::HARD_BREAK_SPACES_MARKER, "  ")
}

fn trim_trailing_whitespace(line: &str) -> String {
    line.trim_end_matches([' ', '\t']).to_string()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    fn block_kinds(text: &str) -> Vec<&'static str> {
        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(text, rushdown::parser::ParseOptions::default());
        arena[doc_ref]
            .children(&arena)
            .map(|child| arena[child].kind_data().kind_name())
            .collect()
    }

    #[test]
    fn wraps_plain_paragraphs_to_80_columns() -> Result<()> {
        let src = "word ".repeat(30);
        let formatted = super::print_markdown(&src)?;
        let longest = formatted
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        assert!(longest <= 80);
        Ok(())
    }

    #[test]
    fn aligns_pipe_tables() -> Result<()> {
        let src = "| A | Long value |\n|---|---:|\n|1|2|\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("| A   | Long value |"));
        assert!(formatted.contains("| --- | ---------: |"));
        assert!(formatted.contains("| 1   |          2 |"));
        Ok(())
    }

    #[test]
    fn preserves_tables_without_edge_pipes() -> Result<()> {
        let src = "A | Long value\n---|---:\n1|2\n";
        let formatted = super::print_markdown(src)?;
        let lines: Vec<&str> = formatted.lines().take(3).collect();
        assert_eq!(lines.len(), 3);
        for line in lines {
            assert!(!line.trim_start().starts_with('|'));
            assert!(!line.trim_end().ends_with('|'));
        }
        Ok(())
    }

    #[test]
    fn keeps_text_visually_aligned_for_right_aligned_columns() -> Result<()> {
        let src = "Item | Cost\n:-------|----:\nSRV-001 | 100\nSRV-002 | 200\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains(":------ | ---:"));
        assert!(formatted.contains("SRV-001 |  100"));
        assert!(formatted.contains("SRV-002 |  200"));
        Ok(())
    }

    #[test]
    fn keeps_tight_task_lists_compact() -> Result<()> {
        let src = "- [x] Done\n- [ ] Pending\n- [ ] Next\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("- [x] Done\n- [ ] Pending\n- [ ] Next"));
        assert!(!formatted.contains("- [x] Done\n\n- [ ] Pending"));
        Ok(())
    }

    #[test]
    fn keeps_loose_task_lists_with_blank_lines() -> Result<()> {
        let src = "- [x] Done\n\n- [ ] Pending\n\n- [ ] Next\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("- [x] Done\n\n- [ ] Pending\n\n- [ ] Next"));
        Ok(())
    }

    #[test]
    fn preserves_unordered_list_marker_character() -> Result<()> {
        let src = "* Item 1\n* Item 2\n* Item 3\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("* Item 1\n* Item 2\n* Item 3"));
        assert!(!formatted.contains("- Item 1"));
        Ok(())
    }

    #[test]
    fn preserves_unordered_task_list_marker_character() -> Result<()> {
        let src = "+ [x] Done\n+ [ ] Pending\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("+ [x] Done\n+ [ ] Pending"));
        assert!(!formatted.contains("- [x] Done"));
        Ok(())
    }

    #[test]
    fn preserves_ordered_list_marker_character_while_renumbering() -> Result<()> {
        let src = "1) Item 1\n   1) Item 1.1\n   1) Item 1.2\n1) Item 2\n";
        let formatted = super::print_markdown(src)?;

        assert!(formatted.contains("1) Item 1"));
        assert!(formatted.contains("   1) Item 1.1"));
        assert!(formatted.contains("   2) Item 1.2"));
        assert!(formatted.contains("2) Item 2"));
        assert!(!formatted.contains("1. Item 1"));

        Ok(())
    }

    #[test]
    fn keeps_ordered_list_start_number_zero() -> Result<()> {
        let src = "0. zero\n1. one\n2. two\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("0. zero\n1. one\n2. two"));
        Ok(())
    }

    #[test]
    fn keeps_definition_list_structure() -> Result<()> {
        let src = "Term\n:  Definition\n\nTerm\n:  Definition\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("Term\n:  Definition"));
        assert!(!formatted.contains("Term : Definition"));
        Ok(())
    }

    #[test]
    fn keeps_consecutive_terms_together() -> Result<()> {
        for src in [
            "Apple\nPear\n: A fruit.\n",
            "Apple\nPear\n\n: A fruit.\n\nPlum\n\n: Another.\n",
        ] {
            let formatted = super::print_markdown(src)?;
            assert_eq!(formatted, src);
        }
        Ok(())
    }

    #[test]
    fn keeps_task_item_blocks_at_content_indent() -> Result<()> {
        for src in [
            "- [ ] task\n\n  More text.\n",
            "- [x] done\n\n  More text.\n",
            "- [ ] task\n  - [x] nested\n",
            "1. [ ] one\n2. [x] two\n",
            "1. [ ] task\n\n   More text.\n",
        ] {
            let formatted = super::print_markdown(src)?;
            assert_eq!(formatted, src);
        }
        Ok(())
    }

    #[test]
    fn keeps_sparse_definition_list_spacing() -> Result<()> {
        let src = "Term\n\n:  Definition\n\n    ```\n    code example\n    ```\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("Term\n\n:  Definition"));
        Ok(())
    }

    #[test]
    fn preserves_front_matter() -> Result<()> {
        let src = "---\ntitle:  Test  \n---\nSome paragraph with enough text to require line wrapping and trimming.\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.starts_with("---\ntitle:  Test  \n---\n"));
        Ok(())
    }

    #[test]
    fn rejects_dash_line_that_starts_metadata_block() {
        for src in [
            "-\nfoo\n",
            "-\n- b\n\nMore text.\n",
            "-\n",
            "  -  \nfoo\n",
            "---\n\ntext\n",
            "---\ntitle: x\n\nmore\n",
            "----\ntitle: x\n----\nmore\n",
            "----\r\ntitle: x\r\n----\r\nmore\r\n",
            "-----------\n  Head\n-----------\nrow\n-----------\n",
        ] {
            let error = super::print_markdown(src).expect_err(src);
            assert!(
                error.to_string().contains("exactly `---`"),
                "{src:?}: {error}"
            );
        }
    }

    #[test]
    fn keeps_dash_lines_after_front_matter() -> Result<()> {
        let expected = "---\na: 1\n---\n---\n\ntext\n";
        for src in [expected, "---\na: 1\n---\n----\n\ntext\n"] {
            let formatted = super::print_markdown(src)?;
            assert_eq!(formatted, expected, "{src:?}");
            assert_eq!(
                block_kinds(&formatted),
                ["MetaBlock", "ThematicBreak", "Paragraph"],
                "{src:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn writes_thematic_break_at_start_as_asterisks() -> Result<()> {
        for src in ["***\n\nfoo\n", "\n---\n\nfoo\n", "___\n\nfoo\n"] {
            let formatted = super::print_markdown(src)?;
            assert_eq!(formatted, "***\n\nfoo\n", "{src:?}");
            assert_eq!(block_kinds(&formatted), ["ThematicBreak", "Paragraph"]);
        }
        assert_eq!(super::print_markdown("***")?, "***\n");
        Ok(())
    }

    #[test]
    fn does_not_write_paragraph_dash_line_as_thematic_break() {
        let src = format!("--- {}\n", "a".repeat(90));
        match super::print_markdown(&src) {
            Err(error) => assert!(
                error.to_string().contains("the formatted text starts with"),
                "{error}"
            ),
            Ok(formatted) => assert_eq!(block_kinds(&formatted), ["Paragraph"], "{formatted:?}"),
        }
    }

    #[test]
    fn rejects_formatted_text_that_starts_metadata_block() {
        assert!(super::check_no_meta_block("-\nfoo\n").is_err());
        assert!(super::check_no_meta_block("***\n\nfoo\n").is_ok());
    }

    #[test]
    fn preserves_tilde_fence_opening_line() -> Result<()> {
        let src = "~~~rust {.example}\nfn main() {}\n~~~\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("~~~rust {.example}"));
        assert!(!formatted.contains("```rust {.example}"));
        Ok(())
    }

    #[test]
    fn preserves_backslash_hard_break_marker() -> Result<()> {
        let src = "\\*not italic\\*\\\n\\# not a heading\\\n\\[not a link\\]\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("\\*not italic\\*\\\n\\# not a heading\\\n\\[not a link\\]"));
        assert!(!formatted.contains("\\*not italic\\*  \n"));
        assert!(!formatted.contains("\\# not a heading  \n"));
        Ok(())
    }

    #[test]
    fn preserves_two_space_hard_break_marker() -> Result<()> {
        let src = "line one  \nline two  \nline three\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("line one  \nline two  \nline three"));
        assert!(!formatted.contains("line one\\\nline two\\\nline three"));
        Ok(())
    }

    #[test]
    fn preserves_reference_and_shortcut_links() -> Result<()> {
        let src = "See [RFC 7763][rfc]. Also see [Builder].\n\n[rfc]: https://example.com\n[Builder]: builder/index.md\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("See [RFC 7763][rfc]. Also see [Builder]."));
        assert!(!formatted.contains("[RFC 7763](https://example.com)"));
        Ok(())
    }

    #[test]
    fn preserves_autolink_text_without_mailto_rewrite() -> Result<()> {
        let src = "<https://example.com>\n<someone@somewhere.net>\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("<https://example.com>"));
        assert!(formatted.contains("<someone@somewhere.net>"));
        assert!(!formatted.contains("mailto:"));
        Ok(())
    }

    #[test]
    fn preserves_angle_brackets_for_destinations_with_spaces() -> Result<()> {
        let src = concat!(
            "[Architecture](<../../assets/High Level Design.drawio>)\n\n",
            "![Architecture](<../../assets/High Level Design.drawio>)\n",
        );
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("](<../../assets/High Level Design.drawio>)"));
        Ok(())
    }

    #[test]
    fn preserves_fenced_div_opening_spacing() -> Result<()> {
        let src = "::: important\nText\n:::\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.starts_with("::: important\n"));
        Ok(())
    }

    #[test]
    fn preserves_fenced_div_closing_fence_length() -> Result<()> {
        let src = ":::: {.confluence}\nText\n\n:::::\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("\n:::::\n"));
        Ok(())
    }

    #[test]
    fn preserves_extra_blank_lines_between_fenced_div_blocks() -> Result<()> {
        let src = concat!(
            ":::alpha\n",
            "One\n",
            ":::\n",
            "\n",
            "\n",
            ":::beta\n",
            "Two\n",
            ":::\n",
        );
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains(":::\n\n\n:::beta"));
        Ok(())
    }

    #[test]
    fn inserts_blank_line_before_nested_fenced_div_when_missing() -> Result<()> {
        let src = concat!(
            ":::: {.confluence}\n",
            "This is text\n",
            ":::warning\n",
            "Warning\n",
            ":::\n",
            ":::::::::::::::::::::::::::::::::::::::::\n",
        );
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("This is text\n\n:::warning"));
        Ok(())
    }

    #[test]
    fn preserves_lowercase_caption_prefix() -> Result<()> {
        let src = "table: Example\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.starts_with("table: Example\n\n"));
        Ok(())
    }

    #[test]
    fn keeps_include_headings_compact() -> Result<()> {
        let src = ":::include\n## [One](one.md)\n## [Two](two.md)\n:::\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains(":::include\n## [One](one.md)\n## [Two](two.md)\n:::\n"));
        Ok(())
    }

    #[test]
    fn wraps_tight_list_items_without_inserting_blank_lines() -> Result<()> {
        let src = concat!(
            "- This is a very long tight list item that should still wrap according to the paragraph width ",
            "without turning into a loose list item or collapsing into one overlong line.\n",
            "- Second item\n"
        );
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains(
            "- This is a very long tight list item that should still wrap according to the\n"
        ));
        assert!(formatted.contains("  paragraph width without turning into a loose list item"));
        assert!(!formatted.contains("\n\n- Second item"));
        Ok(())
    }

    #[test]
    fn wraps_definition_lines_without_turning_them_into_code_blocks() -> Result<()> {
        let src = concat!(
            "`lang`\n",
            ":  The document language in RFC 5646 format, with a description that is long ",
            "enough to wrap to the next line by the line length rule of the formatter.\n"
        );
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains(":  The document language"));
        assert!(formatted.contains("\n   enough to wrap to the next line"));
        assert!(!formatted.contains("\n    enough to wrap to the next line"));
        Ok(())
    }

    #[test]
    fn preserves_explicit_codespan_padding_spaces() -> Result<()> {
        let src = "`` \\ ` * _ { } [ ] ( ) # + - . ! | ~ ``\n";
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("`` \\ ` * _ { } [ ] ( ) # + - . ! | ~ ``"));
        assert!(!formatted.contains("``\\ ` * _ { } [ ] ( ) # + - . ! | ~``"));
        Ok(())
    }

    #[test]
    fn preserves_space_runs_inside_code_spans() -> Result<()> {
        let src = "The separator line `+              +    +` shows that.\n";
        let formatted = super::print_markdown(src)?;
        assert!(
            formatted.contains("`+              +    +`"),
            "code span spaces changed: {formatted:?}"
        );
        Ok(())
    }

    #[test]
    fn does_not_wrap_inside_space_runs_of_code_spans() -> Result<()> {
        // The prefix is 73 chars, so the code span covers columns 74..96.
        let src = concat!(
            "This paragraph has words before the code span to push it over ",
            "the limit: `+              +    +` and more words after it.\n",
        );
        let formatted = super::print_markdown(src)?;
        let joined = formatted.replace('\n', " ");
        assert!(
            joined.contains("`+              +    +`"),
            "code span spaces changed: {formatted:?}"
        );
        for line in formatted.lines() {
            assert!(line.chars().count() <= 80, "line over 80 chars: {line:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_space_at_soft_break_in_image_alt_text() -> Result<()> {
        let src = concat!(
            "![Una persona en las\n",
            "montañas](../../assets/illustration-small.png){height=\"3cm\"}\n",
        );
        let formatted = super::print_markdown(src)?;
        let joined = formatted.replace('\n', " ");
        assert!(
            joined.contains(concat!(
                "![Una persona en las montañas]",
                "(../../assets/illustration-small.png){height=\"3cm\"}",
            )),
            "image alt text changed: {formatted:?}"
        );
        assert!(
            !formatted.contains("lasmontañas"),
            "soft break dropped in alt text: {formatted:?}"
        );
        Ok(())
    }

    #[test]
    fn preserves_tilde_fence_inside_list_item() -> Result<()> {
        let src = "* Item 1\n\n* Item 2\n\n  ~~~\n  code\n  ~~~\n\n* Item 3\n";
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn preserves_tilde_fence_on_definition_marker_line() -> Result<()> {
        let src = concat!(
            "`project/index.md`\n\n",
            ":  ~~~markdown\n",
            "   # System purpose\n\n",
            "     :::include\n",
            "   # [HLD](hld/index.md)\n",
            "   :::\n",
            "   ~~~\n",
        );
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn preserves_loose_list_block_indent() -> Result<()> {
        let src = "- Point\n\n    ~~~\n  code\n    ~~~\n";
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn preserves_definition_list_marker_spacing_and_wrap_indent() -> Result<()> {
        let src = concat!(
            "Orange\n",
            ":   A fruit of evergreen trees of the genus Citrus. The fruit has an orange skin\n",
            "    and a round shape.\n",
        );
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn keeps_indented_code_block_in_definition_list() -> Result<()> {
        for src in [
            ":ru-RU\n:   Some text\n\n        verbatim\n",
            "Term\n:  Text\n\n       code\n",
            "Term\n:   Text\n\n          extra\n        base\n",
            "Term\n:   Text\n\n        code\n\n    After.\n",
            "Term\n:   One\n\n    Two\n\n        code\n",
            "> Term\n> :   Text\n>\n>         code\n",
            "Term\n:   First\n\nTerm2\n: Second\n\n      code\n",
            "Term\n:   First\n:  Second\n\n       code\n",
            "- Term\n  :   Text\n\n          code\n",
            "Term\n:        Text\n\n          code\n",
            "Term\n:       Text\n\n            code\n",
        ] {
            assert_eq!(super::print_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn formats_indented_code_block_in_definition_list_once() -> Result<()> {
        let src = concat!(
            "Term\n",
            ":   The formatter wraps this long line of words at the line width, ",
            "and the code block that follows the paragraph keeps its own indent ",
            "after each run.\n\n",
            "        verbatim\n",
        );
        let once = super::print_markdown(src)?;
        assert_ne!(once, src);
        assert!(once.ends_with("\n\n        verbatim\n"), "{once:?}");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_blank_line_before_definition_list_in_list_item() -> Result<()> {
        for src in [
            "- Item\n\n  Term\n  :   Text\n",
            "- Item\n\n  Term\n  :   Text\n- Next\n",
            "1. Item\n\n   Term\n   :   Text\n",
            "- Item\n  - sub\n\n  Term\n  :   Text\n",
            "- > q\n\n  Term\n  :   Text\n",
        ] {
            assert_eq!(super::print_markdown(src)?, src);
        }
        let once = super::print_markdown("- # H\n  Term\n  :   Text\n")?;
        assert_eq!(once, "- # H\n\n  Term\n  :   Text\n");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_definition_that_starts_with_indented_code_block() -> Result<()> {
        for src in [
            "Term\n:         code\n",
            "Term\n:           code\n",
            "Term\n:         code\n          more\n",
            "Term\n:         code\n\n      Para\n",
            "> Term\n> :         code\n",
        ] {
            assert_eq!(super::print_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn formats_definition_with_indented_code_on_next_line_once() -> Result<()> {
        let src = "Term\n:   \n        code\n";
        let once = super::print_markdown(src)?;
        assert_eq!(once, "Term\n:         code\n");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn formats_tab_definition_marker_once() -> Result<()> {
        for (src, want) in [
            ("Term\n:\tText\n\n\tpara\n", "Term\n:   Text\n\n    para\n"),
            (
                "Term\n:\tText\n\n\t    code\n",
                "Term\n:   Text\n\n        code\n",
            ),
            ("Term\n: \tText\n", "Term\n:   Text\n"),
            ("Term\n:\t\tText\n", "Term\n:       Text\n"),
            (
                "> Term\n> :\tText\n>\n>     para\n",
                "> Term\n> :   Text\n>\n>     para\n",
            ),
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn keeps_later_block_of_definition_in_block_quote() -> Result<()> {
        for src in [
            "> Term\n> :   Text\n>\n>     Para two\n",
            "> Term\n> :   Text\n>\n>     - item\n",
            "> Term\n> :   Text\n>\n>     > quote\n",
            "> - Term\n>   :   Text\n>\n>       Para two\n",
        ] {
            assert_eq!(super::print_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn preserves_block_style_footnote_definition() -> Result<()> {
        let src = concat!(
            "Text with a footnote[^fn2].\n\n",
            "[^fn2]:\n",
            "    This is a footnote with more than one paragraph.\n\n",
            "    Indent each paragraph with four spaces.\n",
        );
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn ignores_footnote_like_text_inside_fenced_code() -> Result<()> {
        let src = "```markdown\n[^fake]: not a footnote definition\n```\n";
        let formatted = super::print_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn keeps_blank_run_marker_out_of_nested_admonitions() -> Result<()> {
        let marker = crate::fmt::renderer::PRESERVE_BLANK_RUN_MARKER;
        for src in [
            "- Item\n\n  :::note\n  Text.\n  :::\n\n- Next\n",
            "> :::warning\n> Text.\n> :::\n>\n> After.\n",
        ] {
            let formatted = super::print_markdown(src)?;
            assert!(!formatted.contains(marker), "{formatted:?}");
        }
        Ok(())
    }

    #[test]
    fn wraps_reference_links_broken_over_lines_in_containers() -> Result<()> {
        for src in [
            "Term\n: Some words before a [reference link text that is\n  broken][label] here.\n\n[label]: https://example.com\n",
            "- Some words before a [reference link text that is\n  broken][label] here.\n\n[label]: https://example.com\n",
            "> Some words before a [reference link text that is\n> broken][label] here.\n\n[label]: https://example.com\n",
        ] {
            let once = super::print_markdown(src)?;
            assert!(!once.contains("is\n"), "{once:?}");
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn keeps_hard_breaks_and_quote_chars_in_reference_link_text() -> Result<()> {
        for (src, want) in [
            (
                "- A [text\\\n  broken][label] here.\n\n[label]: https://example.com\n",
                "- A [text\\\n  broken][label] here.\n",
            ),
            (
                "> A [text  \n> broken][label] here.\n\n[label]: https://example.com\n",
                "> A [text  \n> broken][label] here.\n",
            ),
            (
                "> A [text\n>     > b][label] here.\n\n[label]: https://example.com\n",
                "> A [text > b][label] here.\n",
            ),
        ] {
            let once = super::print_markdown(src)?;
            assert!(once.starts_with(want), "{once:?}");
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn keeps_admonition_fence_indent_in_containers() -> Result<()> {
        for src in [
            "- Item\n\n  :::note\n  Text.\n  :::\n\n- Next\n",
            "Text.[^1]\n\n[^1]: Note.\n\n    :::note\n    Body.\n    :::\n",
        ] {
            assert_eq!(super::print_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn keeps_user_lines_that_contain_the_blank_run_marker() -> Result<()> {
        let marker = crate::fmt::renderer::PRESERVE_BLANK_RUN_MARKER;
        let src = format!("> {marker}\n\n```\n> {marker}\n  {marker}\n```\n");
        let formatted = super::print_markdown(&src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    /// Formats `src` and returns a description of each problem: a line that
    /// starts with `marker` followed by a space or the line end, or output
    /// that changes when it is formatted again.
    fn wrap_marker_problems(src: &str, marker: &str) -> Result<Vec<String>> {
        let once = super::print_markdown(src)?;
        let mut problems = Vec::new();
        let starts_line = once.lines().any(|line| {
            line.trim_start()
                .strip_prefix(marker)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        });
        if starts_line {
            problems.push(format!("{marker:?} starts a line: {once:?}"));
        }
        let twice = super::print_markdown(&once)?;
        if twice != once {
            problems.push(format!("{marker:?} not idempotent: {twice:?}"));
        }
        Ok(problems)
    }

    #[test]
    fn wrap_keeps_code_span_marker_off_line_start() -> Result<()> {
        let mut problems = Vec::new();
        for marker in ["-", "+"] {
            let src = format!("{} `a {marker} b` tail.\n", "a".repeat(76));
            problems.extend(wrap_marker_problems(&src, marker)?);
        }
        assert!(problems.is_empty(), "{problems:#?}");
        Ok(())
    }

    #[test]
    fn wrap_keeps_block_marker_off_line_start() -> Result<()> {
        let mut problems = Vec::new();
        for marker in [
            "-", "+", "*", "#", ">", "1.", "1)", "2.", "```", "~~~", "<div>", "</DIV>", "<p/>",
            "<script>", "<!--", "<?php", ":", ":::", "::::",
        ]
        .into_iter()
        .chain(["<div class=\"x\">", "<pre class=\"x\">", "</div >"])
        {
            let src = format!("{} {marker} x y.\n", "a".repeat(79));
            problems.extend(wrap_marker_problems(&src, marker)?);
        }
        assert!(problems.is_empty(), "{problems:#?}");
        Ok(())
    }

    #[test]
    fn wrap_breaks_before_html_that_cannot_end_a_paragraph() -> Result<()> {
        let prefix = "a".repeat(79);
        for word in ["<length>", "<https://example.com>", "<span>", "<divx>"] {
            let src = format!("{prefix} {word} x\n");
            let formatted = super::print_markdown(&src)?;
            assert_eq!(formatted, format!("{prefix}\n{word} x\n"));
        }
        Ok(())
    }

    #[test]
    fn wrap_keeps_block_marker_off_last_line() -> Result<()> {
        let mut problems = Vec::new();
        for marker in ["-", "---", "===", "***", "|---|---|", ":::"] {
            let src = format!("{} {marker}\n", "a".repeat(79));
            problems.extend(wrap_marker_problems(&src, marker)?);
        }
        assert!(problems.is_empty(), "{problems:#?}");
        Ok(())
    }

    #[test]
    fn keeps_fenced_div_fence_word_off_line_start() -> Result<()> {
        let a72 = "a".repeat(72);
        let a75 = "a".repeat(75);
        let a76 = "a".repeat(76);
        let a77 = "a".repeat(77);
        let divs = |text: &str| {
            block_values(text)
                .iter()
                .filter(|value| value.contains(" FencedDiv "))
                .count()
        };
        let contained = in_containers(&format!("{a75} ::: more\n"))
            .into_iter()
            .zip(in_containers(&format!("{a75} :::\nmore\n")));
        for (src, want) in [
            (format!("{a77} ::: more\n"), format!("{a77} :::\nmore\n")),
            (format!("{a77} :::foo\n"), format!("{a77} :::foo\n")),
            (format!("{a76} :::: more\n"), format!("{a76} ::::\nmore\n")),
            (
                format!("{a77} ::: {{.x}}\n"),
                format!("{a77} :::\n{{.x}}\n"),
            ),
            (
                format!("::: note\n\n{a77} :::\n\n:::\n"),
                format!("::: note\n{a77} :::\n:::\n"),
            ),
            (
                format!("x[^x]\n\n[^x]: {a72} ::: more\n"),
                format!("x[^x]\n\n[^x]: {a72} :::\n    more\n"),
            ),
            (
                format!(":::: outer\n::: inner\n{a77} ::: more\n:::\n::::\n"),
                format!(":::: outer\n::: inner\n{a77} :::\nmore\n:::\n::::\n"),
            ),
        ]
        .into_iter()
        .chain(contained)
        {
            let once = super::print_markdown(&src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(divs(&once), divs(&src), "{src:?}");
            assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        }
        Ok(())
    }

    /// Returns the text of each text node of the parsed `src`, in order. A
    /// soft line break gives a space and a hard line break gives a line feed.
    fn parsed_text(src: &str) -> String {
        use rushdown::ast::{Arena, KindData, NodeRef, TextQualifier};

        fn collect(arena: &Arena, node_ref: NodeRef, src: &str, out: &mut String) {
            if let KindData::Text(text) = arena[node_ref].kind_data() {
                out.push_str(&text.value().str(src));
                if text.has_qualifiers(TextQualifier::HARD_LINE_BREAK) {
                    out.push('\n');
                } else if text.has_qualifiers(TextQualifier::SOFT_LINE_BREAK) {
                    out.push(' ');
                }
            }
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, out);
            }
        }

        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(src, rushdown::parser::ParseOptions::default());
        let mut out = String::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    #[test]
    fn wrap_keeps_hard_break_backslash_off_line_end() -> Result<()> {
        for word in ["a\\", "a\\\\\\", "\\"] {
            for n in 66..=80 {
                let before = "a".repeat(n);
                for src in [
                    format!("{before} {word} b more words\n"),
                    format!("- {before} {word} b more words\n"),
                    format!("> {before} {word} b more words\n"),
                    format!(":::note\n{before} {word} b more words\n:::\n"),
                    format!("Text[^1].\n\n[^1]: {before} {word} b more words\n"),
                    format!("Term\n:   {before} {word} b more words\n"),
                ] {
                    let formatted = super::print_markdown(&src)?;
                    assert_tail_on_one_line(&formatted, &format!("{word} b"));
                    assert_eq!(parsed_text(&formatted), parsed_text(&src), "{formatted}");
                    assert_eq!(super::print_markdown(&formatted)?, formatted);
                }
            }
        }
        Ok(())
    }

    fn forty_words() -> String {
        vec!["word"; 40].join(" ")
    }

    fn short_words() -> String {
        vec!["a"; 120].join(" ")
    }

    /// Checks that the paragraph of `short_words` fills its lines to 79 or 80
    /// columns, prefixes included, and that a second format gives the same
    /// text.
    fn assert_wraps_within_width(src: &str) -> Result<()> {
        let formatted = super::print_markdown(src)?;
        for line in formatted.lines() {
            assert!(
                line.chars().count() <= 80,
                "line over 80 chars: {line:?}\n{formatted}"
            );
        }
        let longest = formatted
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        assert!(longest >= 79, "longest line {longest} chars\n{formatted}");
        assert_eq!(super::print_markdown(&formatted)?, formatted);
        let units = formatted.split_whitespace().filter(|w| *w == "a").count();
        assert_eq!(units, 120, "{formatted}");
        Ok(())
    }

    #[test]
    fn wraps_top_level_paragraph_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("{}\n", short_words()))
    }

    #[test]
    fn wraps_admonition_paragraph_within_width() -> Result<()> {
        assert_wraps_within_width(&format!(":::note\n{}\n:::\n", short_words()))
    }

    #[test]
    fn wraps_tight_list_item_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("- {}\n- x\n", short_words()))
    }

    #[test]
    fn wraps_loose_list_item_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("- {}\n\n- x\n", short_words()))
    }

    #[test]
    fn wraps_block_quote_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("> {}\n", short_words()))
    }

    #[test]
    fn wraps_definition_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("Term\n:  {}\n", short_words()))
    }

    #[test]
    fn wraps_two_digit_ordered_item_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("10. {}\n", short_words()))
    }

    #[test]
    fn wraps_nested_list_item_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("- x\n  - {}\n", short_words()))
    }

    #[test]
    fn wraps_nested_block_quote_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("> > {}\n", short_words()))
    }

    #[test]
    fn wraps_list_in_block_quote_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("> - {}\n", short_words()))
    }

    #[test]
    fn wraps_task_item_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("- [ ] {}\n", short_words()))
    }

    #[test]
    fn wraps_footnote_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("Text[^1].\n\n[^1]: {}\n", short_words()))
    }

    #[test]
    fn wraps_footnote_with_long_label_within_width() -> Result<()> {
        assert_wraps_within_width(&format!(
            "Text[^long-label].\n\n[^long-label]: {}\n",
            short_words()
        ))
    }

    #[test]
    fn wraps_later_definition_paragraph_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("Term\n:  x\n\n   {}\n", short_words()))
    }

    #[test]
    fn wraps_second_list_item_paragraph_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("- x\n\n  {}\n", short_words()))
    }

    #[test]
    fn wraps_block_style_footnote_within_width() -> Result<()> {
        assert_wraps_within_width(&format!("Text[^1].\n\n[^1]:\n    {}\n", short_words()))
    }

    #[test]
    fn formats_deeply_nested_paragraph_once() -> Result<()> {
        let src = format!("{}{}\n", "> ".repeat(45), forty_words());
        let formatted = super::print_markdown(&src)?;
        assert_eq!(super::print_markdown(&formatted)?, formatted);
        assert_eq!(formatted.matches("word").count(), 40, "{formatted}");
        Ok(())
    }

    /// Checks that the word `[^z]:` never starts an output line and that a
    /// second format gives the same text.
    fn assert_footnote_label_word_not_at_line_start(src: &str) -> Result<()> {
        let formatted = super::print_markdown(src)?;
        assert!(formatted.contains("[^z]:"), "{formatted}");
        for line in formatted.lines() {
            let content = line.trim_start().trim_start_matches("- ");
            assert!(!content.starts_with("[^z]:"), "{formatted}");
        }
        assert_eq!(super::print_markdown(&formatted)?, formatted);
        Ok(())
    }

    #[test]
    fn keeps_footnote_label_word_off_line_start() -> Result<()> {
        assert_footnote_label_word_not_at_line_start(&format!(
            "{} [^z]: tail\n",
            vec!["word"; 16].join(" ")
        ))
    }

    #[test]
    fn keeps_footnote_label_word_off_line_start_in_list_item() -> Result<()> {
        assert_footnote_label_word_not_at_line_start(&format!(
            "- {} [^z]: tail\n",
            vec!["word"; 15].join(" ")
        ))
    }

    #[test]
    fn keeps_footnote_label_word_with_text_after_colon_off_line_start() -> Result<()> {
        let a76 = "a".repeat(76);
        let src = format!("{a76} [^x]:foo more\n\n[^x]: note\n");
        let once = super::print_markdown(&src)?;
        assert_eq!(once, format!("{a76} [^x]:foo\nmore\n\n[^x]: note\n"));
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_html_block_on_footnote_marker_line() -> Result<()> {
        for src in [
            "Text[^1].\n\n[^1]: <div> x\n",
            "Text[^1].\n\n[^1]:   <div> x\n",
            "Text[^1].\n\n[^1]: <div>\n    x\n    </div>\n",
            "Text[^1].\n\n[^1]: <!-- c -->\n",
            "Text[^1].\n\n[^1]: <script>\n    var a;\n    </script>\n",
            "Text[^1].\n\n[^1]: <?x ?>\n",
            "Text[^1].\n\n[^1]:\n    <div> x\n",
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn formats_html_block_after_footnote_colon_once() -> Result<()> {
        let once = super::print_markdown("Text[^1].\n\n[^1]:<div> x\n")?;
        assert_eq!(once, "Text[^1].\n\n[^1]: <div> x\n");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_indented_code_on_footnote_marker_line() -> Result<()> {
        for src in [
            "Text[^1].\n\n[^1]:    <div> x\n",
            "Text[^1].\n\n[^1]:     code\n",
            "Text[^1].\n\n[^1]:     code\n        more\n",
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn formats_tab_indented_code_on_footnote_marker_line_once() -> Result<()> {
        let once = super::print_markdown("Text[^1].\n\n[^1]:\t\tcode\n")?;
        assert_eq!(once, "Text[^1].\n\n[^1]:       code\n");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn formats_html_block_in_list_item_once() -> Result<()> {
        for src in ["- <div> x\n", "1. <div> x\n"] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::print_markdown(&once)?, once);
        }
        let once = super::print_markdown("-   <div> x\n")?;
        assert_eq!(once, "- <div> x\n");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_html_block_in_block_quote() -> Result<()> {
        for src in ["> <div> x\n", ">  <div> x\n", ">   <div> x\n"] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn keeps_html_block_on_footnote_marker_line_in_container() -> Result<()> {
        for src in [
            "- Text[^1].\n\n  [^1]: <div> x\n",
            "> Text[^1].\n>\n> [^1]: <div> x\n",
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::print_markdown(&once)?, once);
        }
        Ok(())
    }

    /// Returns the kind of each block and text node of the parsed `src` with
    /// its depth, in document order. A code block, an HTML block, and a
    /// diagram also give their value, and a text node gives its text. A code
    /// block also gives its info string, a list gives its marker and start,
    /// and each node gives its attributes.
    fn block_values(src: &str) -> Vec<String> {
        use rushdown::ast::{Arena, KindData, NodeRef};

        fn collect(
            arena: &Arena,
            node_ref: NodeRef,
            src: &str,
            depth: usize,
            out: &mut Vec<String>,
        ) {
            let kind = arena[node_ref].kind_data();
            let value = match kind {
                KindData::CodeBlock(code) => code
                    .value()
                    .iter(src)
                    .map(|line| line.to_string())
                    .collect(),
                KindData::HtmlBlock(html) => html
                    .value()
                    .iter(src)
                    .map(|line| line.to_string())
                    .collect(),
                KindData::Text(text) => text.value().str(src).to_string(),
                _ if rushdown::matches_extension_kind!(
                    arena,
                    node_ref,
                    crate::diagram::Diagram
                ) =>
                {
                    let diagram =
                        rushdown::as_extension_data!(arena, node_ref, crate::diagram::Diagram);
                    crate::diagram::collect_diagram_source(diagram, src)
                }
                _ => String::new(),
            };
            let mut extra = match kind {
                KindData::CodeBlock(code) => format!(" info={:?}", code.info().str(src)),
                KindData::List(list) => format!(
                    " marker={} ordered={} start={}",
                    list.marker() as char,
                    list.is_ordered(),
                    list.start()
                ),
                _ => String::new(),
            };
            for (key, attr) in arena[node_ref].attributes().iter() {
                extra.push_str(&format!(" {key}={:?}", attr.str(src)));
            }
            out.push(format!("{depth} {} {value:?}{extra}", kind.kind_name()));
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, depth + 1, out);
            }
        }

        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(src, rushdown::parser::ParseOptions::default());
        let mut out = Vec::new();
        collect(&arena, doc_ref, src, 0, &mut out);
        out
    }

    /// Checks that one format of `src` gives `want`, that the parsed blocks
    /// do not change, and that a second format gives the same text.
    fn assert_formats_to_same_blocks(src: &str, want: &str) -> Result<()> {
        let once = super::print_markdown(src)?;
        assert_eq!(once, want, "{src:?}");
        assert_eq!(block_values(&once), block_values(src), "{src:?}");
        assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        Ok(())
    }

    /// Returns `src` as the content of a list item and of a block quote.
    fn in_containers(src: &str) -> [String; 2] {
        let item = src
            .lines()
            .enumerate()
            .map(|(index, line)| match (index, line) {
                (0, _) => format!("- {line}\n"),
                (_, "") => "\n".to_string(),
                _ => format!("  {line}\n"),
            })
            .collect();
        let quote = src
            .lines()
            .map(|line| match line {
                "" => ">\n".to_string(),
                _ => format!("> {line}\n"),
            })
            .collect();
        [item, quote]
    }

    /// Calls `assert_formats_to_same_blocks` for `src` and `want` at the top
    /// level, in a list item, and in a block quote.
    fn assert_formats_in_containers(src: &str, want: &str) -> Result<()> {
        assert_formats_to_same_blocks(src, want)?;
        for (src, want) in in_containers(src).iter().zip(in_containers(want).iter()) {
            assert_formats_to_same_blocks(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn moves_fenced_code_off_footnote_marker_line() -> Result<()> {
        for (src, want) in [
            (
                "Text[^1].\n\n[^1]: ```python\n    def f():\n        return 1\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n       return 1\n    ```\n",
            ),
            (
                "Text[^1].\n\n[^1]: ~~~python\n    def f():\n        return 1\n    ~~~\n",
                "Text[^1].\n\n[^1]:\n    ~~~python\n    def f():\n       return 1\n    ~~~\n",
            ),
            (
                "Text[^1].\n\n[^1]:```python\n    def f():\n        return 1\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n        return 1\n    ```\n",
            ),
            (
                "Text[^1].\n\n[^1]: ```mermaid\n    graph TD\n        A --> B\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```mermaid\n    graph TD\n       A --> B\n    ```\n",
            ),
        ] {
            assert_formats_in_containers(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn moves_list_off_footnote_marker_line() -> Result<()> {
        for (src, want) in [
            (
                "Text[^1].\n\n[^1]: - a\n       - nested\n",
                "Text[^1].\n\n[^1]:\n    - a\n      - nested\n",
            ),
            (
                "Text[^1].\n\n[^1]: - a\n\n       b\n",
                "Text[^1].\n\n[^1]:\n    - a\n\n      b\n",
            ),
            (
                "Text[^1].\n\n[^1]: 1. a\n\n        b\n",
                "Text[^1].\n\n[^1]:\n    1. a\n\n       b\n",
            ),
        ] {
            assert_formats_in_containers(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_marker_line_of_list_with_empty_first_item_stable() -> Result<()> {
        let once = super::print_markdown("Text[^1].\n\n[^1]: -\n\n    - b\n")?;
        assert!(once.contains("[^1]:\n    "), "{once:?}");
        assert_eq!(super::print_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn moves_fenced_div_off_footnote_marker_line() -> Result<()> {
        assert_formats_in_containers(
            "Text[^d].\n\n[^d]::::note\n    inside\n    :::\n",
            "Text[^d].\n\n[^d]:\n    :::note\n    inside\n    :::\n",
        )
    }

    #[test]
    fn moves_captioned_code_off_footnote_marker_line() -> Result<()> {
        assert_formats_to_same_blocks(
            "Text[^1].\n\n[^1]: ```python\n    def f():\n        return 1\n    ```\n\n    Listing: cap\n",
            "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n       return 1\n    ```\n\n    Listing: cap\n",
        )
    }

    #[test]
    fn keeps_footnote_form_for_other_first_blocks() -> Result<()> {
        for src in [
            "Text[^1].\n\n[^1]: > quote\n\n    para\n",
            "Text[^1].\n\n[^1]: # Heading\n\n    para\n",
            "Text[^1].\n\n[^1]: Listing: cap\n\n    ```python\n    code\n    ```\n",
            "Text[^1].\n\n[^1]: para\n\n    ```python\n    code\n    ```\n",
            "Text[^1].\n\n[^1]: para\n\n    - a\n\n      b\n",
            "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n        return 1\n    ```\n",
            "Text[^1].\n\n[^1]:\n    - a\n      - nested\n",
            "Text[^d].\n\n[^d]:\n    :::note\n    inside\n    :::\n",
        ] {
            assert_formats_to_same_blocks(src, src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_label_of_nested_footnote_definition() -> Result<()> {
        for (src, want) in [
            ("Text[^1][^2].\n\n[^1]: [^2]: <div> x\n", None),
            ("Text[^1][^2].\n\n[^1]: [^2]: x\n", None),
            ("Text[^1][^2][^3].\n\n[^1]: [^2]: [^3]: x\n", None),
            ("Text[^1][^2].\n\n[^1]:\n    [^2]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: text\n\n    [^2]: para\n", None),
            ("Text[^1][^2].\n\n[^1]:\n    - [^2]: x\n", None),
            ("Text[^1][^2].\n\n> [^1]: [^2]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: > [^2]: x\n", None),
            ("Text[^1].\n\n[^1]: [^1]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: [^2]: x\n\n[^2]: y\n", None),
            (
                "Text[^1][^2].\r\n\r\n[^1]: [^2]: x\r\n",
                Some("Text[^1][^2].\n\n[^1]: [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\r\n\r\n[^1]:\r\n    [^2]: x\r\n",
                Some("Text[^1][^2].\n\n[^1]:\n    [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\n\n[^1]: - [^2]: x\n",
                Some("Text[^1][^2].\n\n[^1]:\n    - [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\n\n[^1]:\t[^2]: x\n",
                Some("Text[^1][^2].\n\n[^1]: [^2]: x\n"),
            ),
        ] {
            let want = want.unwrap_or(src);
            let once = super::print_markdown(src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        }
        Ok(())
    }

    /// Returns the destination and title of each link and image, the value of
    /// each code span, and each raw HTML value of the parsed `src`, in order.
    fn inline_values(src: &str) -> Vec<String> {
        use rushdown::ast::{Arena, KindData, NodeRef};

        fn collect(arena: &Arena, node_ref: NodeRef, src: &str, out: &mut Vec<String>) {
            match arena[node_ref].kind_data() {
                KindData::Link(link) => out.push(format!(
                    "link {:?} {:?}",
                    link.destination().str(src),
                    link.title().as_option().map(|title| title.str(src))
                )),
                KindData::Image(image) => out.push(format!(
                    "image {:?} {:?}",
                    image.destination().str(src),
                    image.title().as_option().map(|title| title.str(src))
                )),
                KindData::CodeSpan(cs) => out.push(format!("code {:?}", cs.value().value(src))),
                KindData::RawHtml(html) => out.push(format!("html {:?}", html.str(src))),
                _ => {}
            }
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, out);
            }
        }

        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(src, rushdown::parser::ParseOptions::default());
        let mut out = Vec::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    /// Formats `src`, checks that the parsed inline values do not change and
    /// that a second format gives the same text, and returns the output.
    fn assert_keeps_inline_values(src: &str) -> Result<String> {
        let formatted = super::print_markdown(src)?;
        assert_eq!(inline_values(&formatted), inline_values(src), "{formatted}");
        assert_eq!(super::print_markdown(&formatted)?, formatted);
        Ok(formatted)
    }

    /// Checks that `tail` is on one line of `formatted`.
    fn assert_tail_on_one_line(formatted: &str, tail: &str) {
        assert!(
            formatted.lines().any(|line| line.contains(tail)),
            "{tail:?} not on one line:\n{formatted}"
        );
    }

    #[test]
    fn does_not_break_line_in_link_or_image_title() -> Result<()> {
        let prefix = "a".repeat(60);
        for (inline, tail) in [
            (
                "[l](http://x \"title words here and more\")",
                "](http://x \"title words here and more\")",
            ),
            (
                "![i](img.png \"title words here and more\")",
                "](img.png \"title words here and more\")",
            ),
            (
                "[l](http://x 'title words here and more')",
                "](http://x \"title words here and more\")",
            ),
            (
                "[l](http://x (title words here and more))",
                "](http://x \"title words here and more\")",
            ),
        ] {
            let src = format!("{prefix} {inline} end\n");
            assert!(!inline_values(&src).is_empty(), "{src}");
            let formatted = assert_keeps_inline_values(&src)?;
            assert_tail_on_one_line(&formatted, tail);
        }
        Ok(())
    }

    /// Returns the decoded title of each link, image, and link reference
    /// definition of the parsed `src`, in order.
    fn title_values(src: &str) -> Vec<String> {
        use rushdown::ast::{Arena, KindData, NodeRef};

        fn collect(arena: &Arena, node_ref: NodeRef, src: &str, out: &mut Vec<String>) {
            let title = match arena[node_ref].kind_data() {
                KindData::Link(link) => link.title().as_option(),
                KindData::Image(image) => image.title().as_option(),
                KindData::LinkReferenceDefinition(def) => def.title().as_option(),
                _ => None,
            };
            out.extend(title.map(|title| title.value(src).to_string()));
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, out);
            }
        }

        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(src, rushdown::parser::ParseOptions::default());
        let mut out = Vec::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    #[test]
    fn keeps_link_image_and_definition_titles_with_backslash_escapes() -> Result<()> {
        for title in [
            r#""a \"b\" c \\ d""#,
            r#"'a "b" \'c\' \\ d'"#,
            r#"(a "b" \(c\) \\ d)"#,
            r#""e &quot;q&quot; \' \)""#,
            r#"'e &#34;q&#34; "r"'"#,
            r#"'f \\"g'"#,
            r#"'h \"i'"#,
            r#"(a "\\)"#,
            "'a\\\n\"b'",
        ] {
            for src in [
                format!("[l](http://x {title})\n"),
                format!("![i](x.png {title})\n"),
                format!("See [r].\n\n[r]: http://y {title}\n"),
            ] {
                let formatted = super::print_markdown(&src)?;
                assert!(!title_values(&src).is_empty(), "{src}");
                assert_eq!(title_values(&formatted), title_values(&src), "{formatted}");
                assert_eq!(super::print_markdown(&formatted)?, formatted);
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_double_quoted_title_with_backslash_escapes_unchanged() -> Result<()> {
        let src = concat!(
            "[l](http://x \"a \\\"b\\\" c \\\\ d\")\n\n",
            "![i](x.png \"a \\\"b\\\"\")\n\n",
            "See [r].\n\n",
            "[r]: http://y \"q \\\"z\\\"\"\n",
        );
        assert_eq!(super::print_markdown(src)?, src);
        Ok(())
    }

    #[test]
    fn does_not_break_line_in_angle_bracket_destination() -> Result<()> {
        let src = format!("{} [l](<a b c d e f g h>) end\n", "a".repeat(70));
        assert_eq!(inline_values(&src), ["link \"a b c d e f g h\" None"]);
        let formatted = assert_keeps_inline_values(&src)?;
        assert_tail_on_one_line(&formatted, "](<a b c d e f g h>)");
        Ok(())
    }

    #[test]
    fn keeps_link_tail_longer_than_width_on_one_line() -> Result<()> {
        let title = vec!["title"; 16].join(" ");
        let src = format!("Some words before [l](http://x \"{title}\") and after.\n");
        let formatted = assert_keeps_inline_values(&src)?;
        assert_eq!(
            formatted,
            format!("Some words before\n[l](http://x \"{title}\")\nand after.\n")
        );
        Ok(())
    }

    #[test]
    fn formats_link_tail_text_in_code_span_and_after_escaped_bracket() -> Result<()> {
        let prefix = "a".repeat(60);
        for src in [
            format!("{prefix} `x](y \"a b c\")` and `[l](y \"a b\")` end\n"),
            format!("{prefix} \\[l](x \"a b c d e\") end\n"),
            format!("{prefix} l\\](x \"a b c d e\") end\n"),
        ] {
            let formatted = assert_keeps_inline_values(&src)?;
            assert_eq!(
                formatted.split_whitespace().collect::<Vec<_>>(),
                src.split_whitespace().collect::<Vec<_>>()
            );
        }
        Ok(())
    }

    #[test]
    fn does_not_break_line_in_link_title_in_containers() -> Result<()> {
        let prefix = "a".repeat(60);
        for marker in ["- ", "> "] {
            let src = format!("{marker}{prefix} [l](http://x \"title words here and more\") end\n");
            let formatted = assert_keeps_inline_values(&src)?;
            assert_tail_on_one_line(&formatted, "](http://x \"title words here and more\")");
        }
        Ok(())
    }

    #[test]
    fn keeps_whitespace_before_link_title_on_second_format() -> Result<()> {
        for src in [
            format!("{} a](  \"b c d e\") end\n", "a".repeat(70)),
            format!("{} a](x  \"b c d e\") end\n", "a".repeat(70)),
            format!("{} [l](  \"b c d e f g h\") end\n", "a".repeat(60)),
            format!("{} a](x\t\"b c d e\") end\n", "a".repeat(70)),
        ] {
            let formatted = super::print_markdown(&src)?;
            assert_eq!(super::print_markdown(&formatted)?, formatted, "{src:?}");
        }
        Ok(())
    }

    fn twenty_words() -> String {
        vec!["word"; 20].join(" ")
    }

    /// Checks that each line of the formatted `src` is 80 columns or less,
    /// that the parsed inline values do not change, and that a second format
    /// gives the same text.
    fn assert_wraps_and_keeps_inline_values(src: &str) -> Result<()> {
        assert!(!inline_values(src).is_empty(), "{src}");
        let formatted = assert_keeps_inline_values(src)?;
        for line in formatted.lines() {
            assert!(
                line.chars().count() <= 80,
                "line over 80 chars: {line:?}\n{formatted}"
            );
        }
        Ok(())
    }

    #[test]
    fn wraps_paragraph_with_line_break_in_link_title() -> Result<()> {
        let words = twenty_words();
        let src = format!("{words} [link](http://x \"a title\nthat spans\") {words}\n");
        let formatted = assert_keeps_inline_values(&src)?;
        assert_eq!(
            formatted,
            concat!(
                "word word word word word word word word word word word word word word word word\n",
                "word word word word [link](http://x \"a title\n",
                "that spans\") word word word word word word word word word word word word word\n",
                "word word word word word word word\n",
            )
        );
        Ok(())
    }

    #[test]
    fn wraps_line_break_in_link_title_at_each_position() -> Result<()> {
        let words = twenty_words();
        for n in 0..=40 {
            let before = vec!["word"; n].join(" ");
            for src in [
                format!("{before} [link](http://x \"a title\nthat spans\") {words}\n"),
                format!("{before} ![img](img.png \"a title\nthat spans\") {words}\n"),
                format!("- {before} [link](http://x \"a title\n  that spans\") {words}\n"),
                format!("> {before} [link](http://x \"a title\n> that spans\") {words}\n"),
            ] {
                assert_wraps_and_keeps_inline_values(&src)?;
            }
        }
        Ok(())
    }

    #[test]
    fn wraps_paragraph_with_code_span_across_lines() -> Result<()> {
        let words = twenty_words();
        for code in ["`code\nspan`", "`code  x\n  span`"] {
            assert_wraps_and_keeps_inline_values(&format!("{words} {code} {words}\n"))?;
        }
        Ok(())
    }

    #[test]
    fn keeps_long_paragraph_with_other_line_break_unchanged() -> Result<()> {
        let words = twenty_words();
        for src in [
            format!("{words} word\\\nsecond {words}\n"),
            format!("{words} word  \nsecond {words}\n"),
            format!("{words} [link](http://x \"a title\nthat spans\") word\\\nsecond {words}\n"),
            format!("{words} <span\nclass=\"x\">t</span> word\\\nsecond {words}\n"),
            format!("{words} \\[a](b \"c\\\nd\") {words}\n"),
            format!("{words} [a](b \"c\\\nd\") {words}\n"),
            format!("{words} a](b \"c  \nd\") {words}\n"),
            format!("{words} a](b\\\n\"c\") {words}\n"),
        ] {
            assert_eq!(super::print_markdown(&src)?, src);
        }
        Ok(())
    }

    /// Returns each whitespace character other than space, tab, CR, and LF
    /// in the parsed text, code span values, link and image destinations and
    /// titles, and attribute values of `src`, in document order.
    fn parsed_unicode_spaces(src: &str) -> String {
        use rushdown::ast::{Arena, KindData, NodeRef};

        fn collect(arena: &Arena, node_ref: NodeRef, src: &str, out: &mut String) {
            let mut values = Vec::new();
            match arena[node_ref].kind_data() {
                KindData::Text(text) => values.push(text.value().str(src).to_string()),
                KindData::CodeSpan(cs) => values.push(cs.value().value(src).to_string()),
                KindData::Link(link) => {
                    values.push(link.destination().str(src).to_string());
                    values.extend(link.title().as_option().map(|t| t.str(src).to_string()));
                }
                KindData::Image(image) => {
                    values.push(image.destination().str(src).to_string());
                    values.extend(image.title().as_option().map(|t| t.str(src).to_string()));
                }
                _ => {}
            }
            for (_, attr) in arena[node_ref].attributes().iter() {
                values.push(attr.str(src).to_string());
            }
            out.extend(
                values
                    .iter()
                    .flat_map(|value| value.chars())
                    .filter(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\r' | '\n')),
            );
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, out);
            }
        }

        let (arena, doc_ref) =
            crate::build::markdown_parser().parse(src, rushdown::parser::ParseOptions::default());
        let mut out = String::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    /// Checks that one format of `src` gives `want`, that the parsed text
    /// keeps each whitespace character other than space, tab, CR, and LF, and
    /// that a second format gives the same text.
    fn assert_keeps_unicode_spaces(src: &str, want: &str) -> Result<()> {
        let once = super::print_markdown(src)?;
        assert_eq!(once, want, "{src:?}");
        let spaces = parsed_unicode_spaces(src);
        assert!(!spaces.is_empty(), "{src:?}");
        assert_eq!(parsed_unicode_spaces(&once), spaces, "{src:?}");
        assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        Ok(())
    }

    const UNICODE_SPACES: [char; 3] = ['\u{a0}', '\u{202f}', '\u{2009}'];

    #[test]
    fn keeps_unicode_space_characters_in_paragraphs() -> Result<()> {
        for s in UNICODE_SPACES {
            for src in [
                format!("x{s}y\n"),
                format!("a {s}b\n"),
                format!("{s}y{s}\n"),
                format!("- x{s}\n"),
                format!("> x{s}y\n"),
                format!("`a{s}b` c\n"),
                format!("x\n\n{s}\n\ny\n"),
            ] {
                assert_keeps_unicode_spaces(&src, &src)?;
            }
        }
        Ok(())
    }

    #[test]
    fn joins_soft_break_next_to_unicode_space_character() -> Result<()> {
        for s in UNICODE_SPACES {
            assert_keeps_unicode_spaces(&format!("a{s}\n{s}b\n"), &format!("a{s} {s}b\n"))?;
        }
        Ok(())
    }

    #[test]
    fn does_not_break_line_at_unicode_space_character() -> Result<()> {
        let prefix = "a".repeat(10);
        for s in UNICODE_SPACES {
            let word = vec!["word"; 20].join(&s.to_string());
            assert_keeps_unicode_spaces(
                &format!("{prefix} {word}\n"),
                &format!("{prefix}\n{word}\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_before_text_like_link_tail() -> Result<()> {
        let prefix = "a".repeat(70);
        for s in UNICODE_SPACES {
            assert_keeps_unicode_spaces(
                &format!("{prefix} a](x{s}\"b c d e\") end\n"),
                &format!("{prefix} a](x{s}\"b c\nd e\") end\n"),
            )?;
            let src = format!("{} [l](x{s}\"b c d e f g h\") end\n", "a".repeat(60));
            let formatted = assert_keeps_inline_values(&src)?;
            assert_eq!(formatted.matches(s).count(), 1, "{formatted}");
        }
        Ok(())
    }

    #[test]
    fn keeps_footnote_label_word_with_unicode_space_off_line_start() -> Result<()> {
        let prefix = "a".repeat(76);
        for s in UNICODE_SPACES {
            assert_keeps_unicode_spaces(
                &format!("{prefix} [^x]:{s}foo more\n\n[^x]: note\n"),
                &format!("{prefix} [^x]:{s}foo\nmore\n\n[^x]: note\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_before_grid_like_lines() -> Result<()> {
        for s in UNICODE_SPACES {
            assert_keeps_unicode_spaces(
                &format!("x\n\n{s}+---+\n| a |\n+---+\n"),
                &format!("x\n\n{s}+---+ | a | +---+\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_at_line_break_in_reference_link_text() -> Result<()> {
        for s in UNICODE_SPACES {
            for (src, want) in [
                ("[a{s}\nb][r]", "[a{s} b][r]"),
                ("[a\n{s}b][r]", "[a {s}b][r]"),
                ("[a{s}  \nb][r]", "[a{s}  \nb][r]"),
                ("> [a\n> {s}b][r]", "> [a {s}b][r]"),
            ] {
                let src = src.replace("{s}", &s.to_string());
                let want = want.replace("{s}", &s.to_string());
                assert_keeps_unicode_spaces(
                    &format!("{src}\n\n[r]: /u\n"),
                    &format!("{want}\n\n[r]: /u\n"),
                )?;
            }
        }
        assert_eq!(
            super::print_markdown("[x\r\ny][r]\r\n\r\n[r]: /u\r\n")?,
            "[x y][r]\n\n[r]: /u\n"
        );
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_paragraph_after_fenced_div() -> Result<()> {
        for s in UNICODE_SPACES {
            let src = format!(":::note\nx\n:::\n\n{s}\n\ny\n");
            assert_keeps_unicode_spaces(&src, &src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_in_footnote_definition() -> Result<()> {
        for s in UNICODE_SPACES {
            for src in [
                format!("Text[^1].\n\n[^1]: x{s}\n"),
                format!("Text[^1].\n\n[^1]: {s}\n"),
            ] {
                assert_keeps_unicode_spaces(&src, &src)?;
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_at_table_cell_ends() -> Result<()> {
        for s in UNICODE_SPACES {
            assert_keeps_unicode_spaces(
                &format!("| a{s} | b |\n| - | - |\n| {s}c | d |\n"),
                &format!("| a{s}  | b   |\n| --- | --- |\n| {s}c  | d   |\n"),
            )?;
            let src = format!(
                "+-----+-----+\n| a{s}  | b   |\n+-----+-----+\n| {s}c  | d   |\n+-----+-----+\n"
            );
            assert_keeps_unicode_spaces(&src, &src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_in_class_value() -> Result<()> {
        for s in UNICODE_SPACES.into_iter().chain(['\u{c}']) {
            for src in [
                format!("[x]{{.a{s}b}}\n"),
                format!("[x]{{class=\"a{s}b\"}}\n"),
            ] {
                assert_keeps_unicode_spaces(&src, &format!("[x]{{.a{s}b}}\n"))?;
            }
            assert_keeps_unicode_spaces(
                &format!("> :::{{class=\"a{s}b\"}}\n> x\n> :::\n"),
                &format!("> :::a{s}b\n> x\n> :::\n"),
            )?;
            assert_keeps_unicode_spaces(
                &format!("- :::{{class=\"a{s}b\"}}\n  x\n  :::\n"),
                &format!("- :::a{s}b\n  x\n  :::\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_padded_code_span_with_unicode_space_character() -> Result<()> {
        for s in UNICODE_SPACES {
            for src in [format!("` {s} ` x\n"), format!("`  {s}  ` x\n")] {
                assert_keeps_unicode_spaces(&src, &src)?;
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_code_span_with_only_spaces_and_tab() -> Result<()> {
        for src in ["` \t ` x\n", "`  \t  ` x\n"] {
            assert_eq!(super::print_markdown(src)?, src, "{src:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_at_caption_end() -> Result<()> {
        for s in UNICODE_SPACES {
            for src in [
                format!("Table: cap{s}\n\n| a   |\n| --- |\n| b   |\n"),
                format!("| a   |\n| --- |\n| b   |\n\nTable: cap{s}\n"),
            ] {
                assert_keeps_unicode_spaces(&src, &src)?;
            }
        }
        Ok(())
    }

    /// Checks that one format of `src` keeps the value of each block, that a
    /// second format gives the same text, and that no code line marker stays
    /// in the output.
    fn assert_keeps_block_values(src: &str) -> Result<()> {
        let once = super::print_markdown(src)?;
        assert_eq!(block_values(&once), block_values(src), "{src:?}\n{once:?}");
        assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        let marker = crate::fmt::renderer::CODE_LINE_MARKER;
        assert!(!once.contains(marker), "{once:?}");
        Ok(())
    }

    #[test]
    fn keeps_code_block_values_in_containers() -> Result<()> {
        for src in [
            "A[^c].\n\n[^c]: Code:\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n    ~~~\n    one   \n\n\n    two\n    ~~~\n",
            "A[^c].\n\n[^c]:\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n        one   \n\n\n        two\n\n    End.\n",
            "A[^c].\n\n[^c]: Code:\n\n        one\n\n\n        two   \n",
            "A[^c].\n\n[^c]:     one   \n\n\n        two\n\n    End.\n",
            "A[^c].\n\n[^c]: Note:\n\n    :::note\n    ```\n    one   \n\n\n    two\n    ```\n    :::\n",
            "A[^c].\n\n[^c]: Quote:\n\n    > ```\n    > one   \n    >\n    >\n    > two\n    > ```\n",
            "A[^c].\n\n[^c]: Code:\n\n    Listing: L\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: D:\n\n    ```mermaid\n    graph TD\n\n\n    A-->B   \n    ```\n",
            "- T[^1].\n\n  [^1]: Code:\n\n      ```\n      one   \n\n\n      two\n      ```\n",
            "- a\n  - b\n    ```\n    one   \n\n\n    two\n    ```\n",
            "10. a\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "Term\n:   ```\n    one   \n\n\n    two\n    ```\n",
            "Term\n:   Text\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "- a\n\n  Term\n  :   ```\n      one   \n\n\n      two\n      ```\n",
            "> ```\n> one   \n>\n>\n> two\n> ```\n",
            "- a\n\n  > ```\n  > one   \n  >\n  >\n  > two\n  > ```\n",
            "- a\n\n      one   \n\n\n      two\n",
        ] {
            assert_keeps_block_values(src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_code_block_values_at_top_level_and_in_list_and_quote() -> Result<()> {
        for src in [
            "```\none   \n\n\ntwo\n```\n",
            "Para\n\n    one   \n\n\n    two\n",
            "<pre>\none   \n\n\ntwo\n</pre>\n",
        ] {
            assert_formats_in_containers(src, src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_code_line_of_only_spaces_at_top_level() -> Result<()> {
        for src in ["```\none\n  \ntwo\n```\n", "<pre>\none\n  \ntwo\n</pre>\n"] {
            assert_formats_to_same_blocks(src, src)?;
        }
        Ok(())
    }

    #[test]
    fn formats_code_line_of_only_spaces_in_containers_once() -> Result<()> {
        for src in [
            "A[^c].\n\n[^c]: Code:\n\n    ```\n    one\n      \n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n        one\n          \n        two\n",
            "Term\n:   ```\n    one\n      \n    two\n    ```\n",
            "> A[^c].\n>\n> [^c]: Code:\n>\n>     ```\n>     one\n>       \n>     two\n>     ```\n",
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_html_block_values_in_containers() -> Result<()> {
        for src in [
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one\n\n\n    two   \n    </pre>   \n",
            "A[^c].\n\n[^c]: <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "- a\n\n  <pre>\n  one   \n\n\n  two\n  </pre>\n",
            "> <pre>\n> one   \n>\n>\n> two\n> </pre>\n",
            "Term\n:   <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "- <pre>   \n  one\n  </pre>\n",
            "A[^c].\n\n[^c]: <pre>   \n    one\n    </pre>\n",
            "Term\n:   <pre>   \n    one\n    </pre>\n",
            "> <pre>   \n> one\n> </pre>\n",
        ] {
            assert_keeps_block_values(src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_empty_lines_at_end_of_html_block_in_containers() -> Result<()> {
        for src in [
            "- <pre>\n  one\n\n\n- b\n",
            "- <pre>\n  one\n\n- b\n",
            "- <!--\n  one\n\n\n- b\n",
            "- a\n\n  <script>\n  x\n\n\n\nafter\n",
            "- <pre>\n  one\n\n\n",
            "> - <pre>\n>   one\n>\n>\n> - b\n",
            "- a\n\n  > <pre>\n  > one\n  >\n  >\n\n- b\n",
            "A[^c] B[^d].\n\n[^c]: <pre>\n    one\n\n\n[^d]: x\n",
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one\n\n\nafter\n",
            "A[^c].\n\n[^c]: <pre>\n    one\n\n\n",
            "Term\n:   <pre>\n    one\n\n\nTerm2\n:   x\n",
            "Term\n:   <pre>\n    one\n\n\nafter\n",
        ] {
            assert_keeps_block_values(src)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_value_of_fenced_code_in_loose_nested_list() -> Result<()> {
        let src = "- a\n  - b\n\n    ```\n    one   \n\n\n    two\n    ```\n";
        let once = super::print_markdown(src)?;
        assert_eq!(block_values(&once), block_values(src), "{once:?}");
        Ok(())
    }

    #[test]
    fn keeps_code_lines_that_contain_the_code_line_marker() -> Result<()> {
        let marker = crate::fmt::renderer::CODE_LINE_MARKER;
        let src = format!("```\n{marker}x  \n  {marker}\n```\n");
        assert_eq!(super::print_markdown(&src)?, src);
        Ok(())
    }

    #[test]
    fn writes_marked_code_lines_without_trim_or_blank_line_limit() {
        let marker = crate::fmt::renderer::CODE_LINE_MARKER;
        let text = format!("  {marker}\n> {marker}  \n    {marker}x  \n{marker}  \n{marker}\n");
        assert_eq!(super::post_process(&text), "\n>\n    x  \n  \n");
    }

    #[test]
    fn keeps_attribute_block_of_inline_link() -> Result<()> {
        let src = "See [l](http://x){.cls title=\"a b c d\"} here.\n";
        assert_formats_to_same_blocks(src, src)
    }

    #[test]
    fn keeps_attribute_block_of_reference_links() -> Result<()> {
        let src = "See [l][r]{.c1} and [r][]{#i2} and [r]{.c3} here.\n\n[r]: http://r\n";
        assert_formats_to_same_blocks(src, src)
    }

    #[test]
    fn keeps_attribute_block_of_autolink() -> Result<()> {
        let src = "See <http://a.b>{.c} here.\n";
        assert_formats_to_same_blocks(src, src)
    }

    #[test]
    fn keeps_attribute_block_after_link_title() -> Result<()> {
        assert_formats_to_same_blocks(
            "[l](http://x \"T t\"){#id1 .cls data-x=y}\n",
            "[l](http://x \"T t\"){#id1 .cls data-x=\"y\"}\n",
        )
    }

    #[test]
    fn writes_attribute_value_with_double_quote_in_single_quotes() -> Result<()> {
        for src in [
            "[l](http://x){title='a \"b\" c'} and ![i](x.png){t=\"it's\"}\n",
            "# Head {title='a \"b\"'}\n",
            "| a   |\n| --- |\n| b   |\n\nTable: Cap {#t title='a \"b\"'}\n",
        ] {
            assert_formats_to_same_blocks(src, src)?;
        }
        Ok(())
    }

    #[test]
    fn writes_attribute_value_with_both_quotes_without_quotes() -> Result<()> {
        let src = "[l](http://x){data-x=a\"b'c} and ![i](x.png){data-x=a\"b'c}\n";
        assert_formats_to_same_blocks(src, src)
    }

    #[test]
    fn keeps_link_attribute_block_in_heading() -> Result<()> {
        let src = "# Head [l](http://x){.c} more\n";
        assert_formats_to_same_blocks(src, src)?;
        let src = "# H [l](http://x){.c} {#h}\n";
        assert_formats_to_same_blocks(src, src)?;
        assert_formats_to_same_blocks(
            "# Head [l](http://x){#anc .c}\n",
            "# Head [l](http://x) {#anc .c}\n",
        )
    }

    #[test]
    fn keeps_link_attribute_block_in_table_cell() -> Result<()> {
        assert_formats_to_same_blocks(
            "| a | b |\n|---|---|\n| [l](http://x){.tc} | c |\n",
            "| a                  | b   |\n| ------------------ | --- |\n| [l](http://x){.tc} | c   |\n",
        )
    }

    /// Returns the kind, depth, and attributes of each node of the parsed
    /// `src` without the text nodes, the parsed text, and the inline values.
    /// A wrap changes the text nodes, but not these values.
    fn wrap_values(src: &str) -> (Vec<String>, String, Vec<String>) {
        let nodes = block_values(src)
            .into_iter()
            .filter(|line| line.split(' ').nth(1) != Some("Text"))
            .collect();
        (nodes, parsed_text(src), inline_values(src))
    }

    /// Checks that one format of `src` gives `want`, that `wrap_values` does
    /// not change, and that a second format gives the same text.
    fn assert_wraps_to_same_values(src: &str, want: &str) -> Result<()> {
        let once = super::print_markdown(src)?;
        assert_eq!(once, want, "{src:?}");
        assert_eq!(wrap_values(&once), wrap_values(src), "{src:?}");
        assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        Ok(())
    }

    /// Calls `assert_wraps_to_same_values` for `src` and `want` at the top
    /// level, in a list item, and in a block quote.
    fn assert_wraps_in_containers(src: &str, want: &str) -> Result<()> {
        assert_wraps_to_same_values(src, want)?;
        for (src, want) in in_containers(src).iter().zip(in_containers(want).iter()) {
            assert_wraps_to_same_values(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_attribute_value_of_span_and_image_on_one_line() -> Result<()> {
        let a58 = "a".repeat(58);
        let a52 = "a".repeat(52);
        let block = "{title=\"value words here and more\"}";
        for (src, want) in [
            (
                format!("{a58} [span]{block} end\n"),
                format!("{a58}\n[span]{block} end\n"),
            ),
            (
                format!("{a52} ![i](x.png){block} end\n"),
                format!("{a52}\n![i](x.png){block} end\n"),
            ),
            (
                format!("{a52} [l](http://x){block} end\n"),
                format!("{a52}\n[l](http://x){block} end\n"),
            ),
            (
                format!("{a52} <http://x.y>{block} end\n"),
                format!("{a52}\n<http://x.y>{block} end\n"),
            ),
        ] {
            assert_wraps_in_containers(&src, &want)?;
        }
        assert_wraps_to_same_values(
            &format!("{a52} [r][ref]{block} end\n\n[ref]: http://y\n"),
            &format!("{a52}\n[r][ref]{block} end\n\n[ref]: http://y\n"),
        )
    }

    #[test]
    fn keeps_tab_in_attribute_value() -> Result<()> {
        let src =
            "x [s]{title=\"a\tb\"} y ![i](x.png){title=\"a\tb\"} [l](http://x){title=\"a\tb\"}\n";
        assert_formats_to_same_blocks(src, src)?;
        let a52 = "a".repeat(52);
        assert_wraps_to_same_values(
            &format!("{a52} [s]{{title=\"a\tb c d e f g h i j k l\"}} end\n"),
            &format!("{a52}\n[s]{{title=\"a\tb c d e f g h i j k l\"}} end\n"),
        )
    }

    #[test]
    fn keeps_attribute_value_with_brace_or_quote_on_one_line() -> Result<()> {
        let a52 = "a".repeat(52);
        let a40 = "a".repeat(40);
        for (prefix, unit) in [
            (&a52, "[s]{title=\"a } b {c} d e f g\"}"),
            (&a52, "[s]{title='say \"hi there\" now'}"),
            (
                &a40,
                "[s]{data-x=a\"b'c title=\"value words here and more\"}",
            ),
        ] {
            assert_wraps_to_same_values(
                &format!("{prefix} {unit} end\n"),
                &format!("{prefix}\n{unit} end\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_attribute_block_longer_than_width_on_one_line() -> Result<()> {
        let words = vec!["word"; 18].join(" ");
        assert_wraps_to_same_values(
            &format!("x [s]{{title=\"{words}\"}} y\n"),
            &format!("x\n[s]{{title=\"{words}\"}}\ny\n"),
        )
    }

    #[test]
    fn wraps_brace_text_that_is_not_an_attribute_block() -> Result<()> {
        let a58 = "a".repeat(58);
        for text in ["[s] {x=\"value words", "s\\]{x=\"value words"] {
            assert_wraps_to_same_values(
                &format!("{a58} {text} here and more\"}} end\n"),
                &format!("{a58} {text}\nhere and more\"}} end\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_raw_html_in_paragraph_with_line_break_in_attribute_value() -> Result<()> {
        for n in 50..80 {
            let b = "b".repeat(n);
            assert_keeps_inline_values(&format!(
                "x [s]{{title=\"p\nq\"}} {b} <span title=\"x y\">t</span> end\n"
            ))?;
        }
        for n in 20..80 {
            let a = "a".repeat(n);
            assert_keeps_inline_values(&format!(
                "{a} <!-- c d ]{{k=\"p\nq\"}} e f --> end more words here\n"
            ))?;
        }
        Ok(())
    }

    #[test]
    fn wraps_paragraph_with_line_break_in_attribute_value() -> Result<()> {
        let a70 = "a".repeat(70);
        for unit in [
            "[l](http://x){title=\"p\nq\"}",
            "![i](x.png){title=\"p\nq\"}",
            "[s]{title=\"p\nq\"}",
        ] {
            assert_wraps_in_containers(
                &format!("{a70} {unit} c d\n"),
                &format!("{a70}\n{unit} c d\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn keeps_attribute_block_text_in_raw_html_tag_on_one_line() -> Result<()> {
        for n in 20..80 {
            let a = "a".repeat(n);
            for html in [
                "<span data-x=\"1\" title=\"a>{k='p\nq'}\">t</span>",
                "<span title=\"a]{k='p\nq'}\">t</span>",
            ] {
                assert_keeps_inline_values(&format!("{a} {html} end more words here\n"))?;
            }
        }
        Ok(())
    }

    #[test]
    fn formats_space_or_cr_before_line_break_in_protected_text_once() -> Result<()> {
        for n in 20..80 {
            let a = "a".repeat(n);
            for unit in [
                "[s]{title=\"p  \nq\"}",
                "[s]{title=\"p\r\nq\"}",
                "[l](http://x){title=\"p\r\nq r\"} x",
                "[l](http://x \"p  \nq\")",
                "<span title=\"a   \nb\">t</span>",
                "<span  \nclass=\"a\">t</span>",
                "<!-- a\t\nb -->",
            ] {
                let src = format!("{a} {unit} end more words here\n");
                let once = super::print_markdown(&src)?;
                assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn does_not_break_line_in_raw_html() -> Result<()> {
        let a60 = "a".repeat(60);
        for tag in [
            "<span title=\"value words here and more\">x</span>",
            "<span  title=\"a b c d e f g h\">x</span>",
        ] {
            assert_wraps_in_containers(
                &format!("{a60} {tag} end\n"),
                &format!("{a60}\n{tag} end\n"),
            )?;
        }
        // These forms can start an HTML block, so they stay after a word.
        for html in [
            "<!-- a b c d e f g h i j -->",
            "<? a b c d e f g h i j ?>",
            "<!DOC a b c d e f g h i j>",
            "<![CDATA[ a b c d e f g h ]]>",
        ] {
            assert_wraps_in_containers(
                &format!("{a60} {html} end\n"),
                &format!("{a60} {html}\nend\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn wraps_line_break_in_raw_html_at_each_position() -> Result<()> {
        let words = twenty_words();
        for n in 0..=40 {
            let before = vec!["word"; n].join(" ");
            for unit in [
                "<span\nclass=\"x\">text</span>",
                "<span title=\"a\nb\">t</span>",
                "c <!-- a\nb -->",
            ] {
                let src = format!("{before} {unit} {words}\n");
                let src = src.trim_start();
                assert_wraps_and_keeps_inline_values(src)?;
                for src in in_containers(src) {
                    assert_wraps_and_keeps_inline_values(&src)?;
                }
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_html_block_tag_with_line_break_off_line_start() -> Result<()> {
        let words = twenty_words();
        for n in 1..=40 {
            let before = vec!["word"; n].join(" ");
            let src = format!("{before} <div\nclass=\"x\">y</div> {words}\n");
            let once = super::print_markdown(&src)?;
            let starts_line = once.lines().any(|line| line.starts_with("<div"));
            assert!(!starts_line, "{once:?}");
            assert_eq!(wrap_values(&once), wrap_values(&src), "{src:?}");
            assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_html_block_tag_with_crlf_off_line_start() -> Result<()> {
        let words = twenty_words();
        for n in 1..=40 {
            let before = vec!["word"; n].join(" ");
            for tag in ["<div", "<pre"] {
                let src = format!("{before} {tag}\r\nclass=\"x\">y</div> {words}\r\n");
                let once = super::print_markdown(&src)?;
                let starts_line = once.lines().any(|line| line.starts_with(tag));
                assert!(!starts_line, "{once:?}");
                assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_link_title_after_bracket_in_autolink_on_one_line() -> Result<()> {
        for n in 40..80 {
            let a = "a".repeat(n);
            for link in [
                "[a <http://x/]> b](y \"p q r s\")",
                "[x <http://a.b/]]> y](z \"p q r s\")",
            ] {
                let src = format!("{a} {link} end more words here\n");
                let formatted = assert_keeps_inline_values(&src)?;
                assert_tail_on_one_line(&formatted, "\"p q r s\")");
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_code_span_after_text_that_is_no_link_tail_or_attribute_block() -> Result<()> {
        for src in [
            // No `[` before the `](`, `]{`, or `){`, and no `<` before `>{`.
            "x a](x \"`  \") b  c` d\n",
            "x f(){`a}  b` end\n",
            "x a]{`b}  c` d\n",
            "x a >{`b}  c` d\n",
            // The `]` of `[l]` closes the only `[`.
            "x [l](u \"](`  b` c\n",
            // `<?_>` is no autolink, and `<b>` is raw HTML.
            "x <?_>{a`b}  c` end\n",
            "x <b>>{a`b}  c` end\n",
            "x <a:b>{`x}  y` z\n",
            "x <a\\@>{`x}  y` z\n",
            // The parser does not accept `<` between attributes.
            "x [s]{t=\"`\"<'p  q'`} end\n",
        ] {
            assert_eq!(assert_keeps_inline_values(src)?, src, "{src:?}");
        }
        assert_keeps_inline_values("x [s]{a= \"`\"} and `x  y` end\n")?;
        Ok(())
    }

    #[test]
    fn does_not_start_link_tail_in_raw_html_tag() -> Result<()> {
        let a70 = "a".repeat(70);
        let tag = "<span title='](x \"a\nb\")'>t</span>";
        assert_wraps_in_containers(
            &format!("{a70} {tag} end\n"),
            &format!("{a70}\n{tag} end\n"),
        )
    }

    #[test]
    fn keeps_code_span_after_backtick_in_raw_html_attribute_or_title() -> Result<()> {
        for src in [
            "x <a title=\"`\">t</a> and `x  y` end\n",
            "x [s]{title=\"`\"} and `x  y` end\n",
        ] {
            assert_eq!(assert_keeps_inline_values(src)?, src);
        }
        let words = twenty_words();
        assert_keeps_inline_values(&format!(
            "{words} [l](http://x \"a`b\") {words} `d  e` end\n"
        ))?;
        let a50 = "a".repeat(50);
        assert_keeps_inline_values(&format!(
            "<b title=\"`\">{a50} [l](http://x \"t t t t t t t t\") `c` end\n"
        ))?;
        Ok(())
    }

    #[test]
    fn keeps_pipe_table_without_edge_pipes_with_padded_first_cell() -> Result<()> {
        for (src, want) in [
            (
                "a | bbbbbb\n--: | -\nxxxxx | y\n",
                "a     | bbbbbb\n----: | ------\nxxxxx | y\n",
            ),
            (
                "a | b\n:-: | -\nxxxxxxxxx | y\n",
                "a         | b\n:-------: | ---\nxxxxxxxxx | y\n",
            ),
            (
                "T[^n].\n\n[^n]: a | bbbbbb\n    --: | -\n    xxxxx | y\n",
                "T[^n].\n\n[^n]: a     | bbbbbb\n    ----: | ------\n    xxxxx | y\n",
            ),
            (
                "T[^n].\n\n[^n]: a | b\n    :-: | -\n    xxxxxxxxx | y\n",
                "T[^n].\n\n[^n]: a         | b\n    :-------: | ---\n    xxxxxxxxx | y\n",
            ),
            (
                "aaaaaaaa | b\n--: | -\nx | y\n",
                "aaaaaaaa | b\n-------: | ---\n       x | y\n",
            ),
            (
                "a | b\n--: | -\nxxxx | y\n",
                "   a | b\n---: | ---\nxxxx | y\n",
            ),
            (
                "a | b | c\n--: | :-: | --:\nxxxxx | yyyyyyyyy | zzzzz\n",
                "a     |     b     |     c\n----: | :-------: | ----:\nxxxxx | yyyyyyyyy | zzzzz\n",
            ),
        ] {
            assert_formats_in_containers(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn writes_code_block_after_list_with_fence() -> Result<()> {
        for (src, want) in [
            ("   - b\n\n    code2\n", "- b\n\n```\ncode2\n```\n"),
            ("  1. b\n\n    code\n", "1. b\n\n```\ncode\n```\n"),
            (" 10. b\n\n    code\n", "10. b\n\n```\ncode\n```\n"),
            ("100. b\n\n    code\n", "100. b\n\n```\ncode\n```\n"),
            ("-    b\n\n    code\n", "- b\n\n```\ncode\n```\n"),
            (
                "   - a\n\n   - b\n\n    code\n\n      more\n",
                "- a\n\n- b\n\n```\ncode\n\n  more\n```\n",
            ),
            (
                "- a\n     - b\n\n      code\n",
                "- a\n\n  - b\n\n  ```\n  code\n  ```\n",
            ),
            (
                ">    - b\n>\n>     code\n",
                "> - b\n>\n> ```\n> code\n> ```\n",
            ),
            (
                "T[^1].\n\n[^1]: text\n\n       - b\n\n        code\n",
                "T[^1].\n\n[^1]: text\n\n    - b\n\n    ```\n    code\n    ```\n",
            ),
            (
                "   - b\n\n    ```\n    code\n",
                "- b\n\n````\n```\ncode\n````\n",
            ),
            (
                "   - b\n\n    code\n\nListing: cap\n",
                "- b\n\n```\ncode\n```\n\nListing: cap\n",
            ),
            ("   - [ ] b\n\n    code\n", "- [ ] b\n\n```\ncode\n```\n"),
            (
                "   - b\n\n    ~~~\n    code\n",
                "- b\n\n```\n~~~\ncode\n```\n",
            ),
            (
                "   - b\n\n    a\n      \n    b\n",
                "- b\n\n```\na\n  \nb\n```\n",
            ),
            (
                "::: note\n   - b\n\n    code\n\nEnd.\n:::\n",
                "::: note\n- b\n\n```\ncode\n```\n\nEnd.\n:::\n",
            ),
            (
                "Term\n\n:   text\n\n       - b\n\n        code\n",
                "Term\n\n:   text\n\n       - b\n\n    ```\n    code\n    ```\n",
            ),
        ] {
            assert_formats_to_same_blocks(src, want)?;
        }
        for src in [
            "Para\n\n    code\n",
            "- a\n\n<!-- -->\n\n    code\n",
            "- a\n\nPara\n\n    code\n",
            "- b\n\nListing: cap\n\n    code\n",
        ] {
            assert_formats_to_same_blocks(src, src)?;
        }
        Ok(())
    }

    /// Returns the depth and the kind of each node of the parsed `src`.
    fn node_kinds(src: &str) -> Vec<String> {
        block_values(src)
            .into_iter()
            .map(|line| line.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn escapes_list_marker_of_first_definition_term() -> Result<()> {
        for (src, want) in [
            (
                "[^1]: \t- a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\- a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t+ a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\+ a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t* a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\* a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t1. a\n    :   Def\n\nText[^1].\n",
                "[^1]: 1\\. a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t2) a\n    :   Def\n\nText[^1].\n",
                "[^1]: 2\\) a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t\\- a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\- a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t::: a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\::: a\n    :   Def\n\nText[^1].\n",
            ),
            ("> \t- a\n> :   Def\n", "> \\- a\n> :   Def\n"),
            ("> \t::: a\n> :   Def\n", "> \\::: a\n> :   Def\n"),
            (
                "> a\n> :   Def\n>\n> \t- b\n> :   Def2\n",
                "> a\n> :   Def\n>\n> \\- b\n> :   Def2\n",
            ),
        ] {
            let once = super::print_markdown(src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(node_kinds(&once), node_kinds(src), "{src:?}");
            assert_eq!(super::print_markdown(&once)?, once, "{src:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_later_definition_term_that_starts_a_block_indented() -> Result<()> {
        for src in [
            "a\n    - b\n:   Def\n",
            "a\n    1. b\n:   Def\n",
            "a\n    # b\n:   Def\n",
            "a\n    > b\n:   Def\n",
            "a\n    ::: b\n:   Def\n",
            "a\n    ***\n:   Def\n",
            "a\n    ===\n:   Def\n",
            "a\n    : b\n:   Def\n",
            "a\n    <div> b\n:   Def\n",
            "a\n    ```\n:   Def\n",
            "a\n    [^x]: b\n:   Def\n",
            "> a\n>     - b\n> :   Def\n",
            "[^1]: a\n        - b\n    :   Def\n\nText[^1].\n",
            "- a\n      # b\n  :   Def\n",
        ] {
            assert_formats_to_same_blocks(src, src)?;
        }
        for src in ["a\n\t- b\n:   Def\n", "a\n      - b\n:   Def\n"] {
            assert_formats_to_same_blocks(src, "a\n    - b\n:   Def\n")?;
        }
        assert_formats_to_same_blocks(
            "[^1]: a\n    \t- b\n    :   Def\n\nText[^1].\n",
            "[^1]: a\n        - b\n    :   Def\n\nText[^1].\n",
        )?;
        Ok(())
    }

    /// Returns `input` with a different number in each explicit ID of the
    /// generator. A repeated explicit ID stops the build of a graph.
    fn unique_ids(input: &str) -> String {
        let mut out = input.to_string();
        for name in ["#head-", "#cap-", "#code-", "#fig-", "#div-"] {
            let id = format!("{name}1");
            let mut parts = out.split(&id);
            let mut joined = parts.next().unwrap_or_default().to_string();
            for (index, part) in parts.enumerate() {
                joined.push_str(&format!("{name}{}{part}", index + 1));
            }
            out = joined;
        }
        out
    }

    /// Each generated input as the root file of a graph gives a graph output
    /// that a format does not change. At most 3 % of the seeds report a
    /// block that is not formatted.
    #[test]
    fn format_keeps_graph_output_of_generated_inputs() -> Result<()> {
        let mut failed = Vec::new();
        let mut reported = Vec::new();
        let count = crate::fmt::generate::case_count();
        for seed in 0..count {
            let input = unique_ids(&crate::fmt::generate::generate(seed));
            let temp = tempfile::TempDir::new()?;
            let root = temp.path().canonicalize()?;
            std::fs::write(root.join("index.md"), &input)?;
            let (mut prepared, _) = crate::graph::prepare_quietly(
                &crate::DebugDumper::new(false),
                &root,
                &root.join("index.md"),
                crate::graph::PrepareOptions {
                    transform_diagram_images: false,
                },
            )
            .with_context(|| format!("seed {seed}"))?;
            let profile = crate::conditional::RenderProfile::from_metadata(
                crate::conditional::EffectiveFormat::Markdown,
                &prepared.document_metadata(),
            )?;
            let formatted = crate::render_markdown::MarkdownRenderer::new(profile)
                .render_document(&mut prepared)
                .with_context(|| format!("seed {seed}"))?;
            if !formatted.not_formatted.is_empty() {
                reported.push(seed);
            }
            let output = formatted.text;
            let again = crate::fmt::format_markdown(&output)
                .with_context(|| format!("seed {seed}"))?
                .text;
            if again != output {
                failed.push(format!(
                    "seed {seed}: input {input:?}\n  output {output:?}\n  format {again:?}"
                ));
            }
        }
        assert!(
            failed.is_empty(),
            "{} of {count} seeds:\n{}",
            failed.len(),
            failed.join("\n")
        );
        assert!(
            reported.len() as u64 * 100 <= count * 3,
            "{} of {count} seeds report a block that is not formatted (limit 3 %), first seeds: {:?}",
            reported.len(),
            &reported[..reported.len().min(10)]
        );
        Ok(())
    }
}
