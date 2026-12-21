#[cfg(any(feature = "cli", test))]
use anyhow::Context;
use anyhow::{bail, Result};
use rushdown::ast::{Arena, NodeRef};

#[cfg(any(feature = "cli", test))]
use crate::fmt::edit::{self, Formatted};
#[cfg(any(feature = "cli", test))]
use crate::fmt::renderer::MarkdownFmtRenderer;
#[cfg(any(feature = "cli", test))]
use crate::fmt::rules;
use crate::graph::build::{starts_with_meta_block, DELIMITERS};

/// Writes the graph document with the printer. The printer writes each
/// paragraph without a wrap and each pipe table without padding. Then formats
/// the printed text with the rules of the engine. The build writes the caption
/// warnings of the source files, so the format writes no caption warnings.
#[cfg(any(feature = "cli", test))]
pub(crate) fn format_prepared_markdown(
    prepared: &crate::graph::PreparedDocument,
    profile: &crate::conditional::RenderProfile,
) -> Result<Formatted> {
    let graph_renderer = MarkdownFmtRenderer::for_graph(profile.clone());
    let rendered = graph_renderer.render_prepared_document(prepared)?;
    edit::format_source_quietly(&post_process(&rendered))
        .context("failed to format the markdown output")
}

/// Writes `input` as the root file of a graph and gives the graph output.
#[cfg(test)]
pub(crate) fn graph_formatted(input: &str) -> Result<Formatted> {
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().canonicalize()?;
    std::fs::write(root.join("index.md"), input)?;
    let (mut prepared, _) = crate::graph::prepare_quietly(
        &crate::debug::DebugDumper::new(false),
        &root,
        &root.join("index.md"),
        crate::graph::PrepareOptions {
            transform_diagram_images: false,
            ..Default::default()
        },
    )?;
    let profile = crate::conditional::RenderProfile::from_metadata(
        crate::conditional::EffectiveFormat::Markdown,
        &prepared.document_metadata(),
    )?;
    crate::render_markdown::MarkdownRenderer::new(profile).render_document(&mut prepared)
}

/// Gives the text of the graph output of `input` (see `graph_formatted`).
#[cfg(test)]
pub(crate) fn graph_markdown(input: &str) -> Result<String> {
    Ok(graph_formatted(input)?.text)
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

#[cfg(any(feature = "cli", test))]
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

#[cfg(any(feature = "cli", test))]
fn trim_trailing_whitespace(line: &str) -> String {
    line.trim_end_matches([' ', '\t']).to_string()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    fn block_kinds(text: &str) -> Vec<&'static str> {
        let (arena, doc_ref) = crate::markdown::markdown_parser()
            .parse(text, rushdown::parser::ParseOptions::default());
        arena[doc_ref]
            .children(&arena)
            .map(|child| arena[child].kind_data().kind_name())
            .collect()
    }

    #[test]
    fn preserves_tables_without_edge_pipes() -> Result<()> {
        let src = "A | Long value\n---|---:\n1|2\n";
        let formatted = super::graph_markdown(src)?;
        let lines: Vec<&str> = formatted.lines().take(3).collect();
        assert_eq!(lines.len(), 3);
        for line in lines {
            assert!(!line.trim_start().starts_with('|'));
            assert!(!line.trim_end().ends_with('|'));
        }
        Ok(())
    }

    #[test]
    fn keeps_tight_task_lists_compact() -> Result<()> {
        let src = "- [x] Done\n- [ ] Pending\n- [ ] Next\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("- [x] Done\n- [ ] Pending\n- [ ] Next"));
        assert!(!formatted.contains("- [x] Done\n\n- [ ] Pending"));
        Ok(())
    }

    #[test]
    fn keeps_loose_task_lists_with_blank_lines() -> Result<()> {
        let src = "- [x] Done\n\n- [ ] Pending\n\n- [ ] Next\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("- [x] Done\n\n- [ ] Pending\n\n- [ ] Next"));
        Ok(())
    }

    #[test]
    fn preserves_unordered_list_marker_character() -> Result<()> {
        let src = "* Item 1\n* Item 2\n* Item 3\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("* Item 1\n* Item 2\n* Item 3"));
        assert!(!formatted.contains("- Item 1"));
        Ok(())
    }

    #[test]
    fn preserves_unordered_task_list_marker_character() -> Result<()> {
        let src = "+ [x] Done\n+ [ ] Pending\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("+ [x] Done\n+ [ ] Pending"));
        assert!(!formatted.contains("- [x] Done"));
        Ok(())
    }

    #[test]
    fn preserves_ordered_list_marker_character_while_renumbering() -> Result<()> {
        let src = "1) Item 1\n   1) Item 1.1\n   1) Item 1.2\n1) Item 2\n";
        let formatted = super::graph_markdown(src)?;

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
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("0. zero\n1. one\n2. two"));
        Ok(())
    }

    #[test]
    fn keeps_definition_list_structure() -> Result<()> {
        let src = "Term\n:  Definition\n\nTerm\n:  Definition\n";
        let formatted = super::graph_markdown(src)?;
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
            let formatted = super::graph_markdown(src)?;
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
            let formatted = super::graph_markdown(src)?;
            assert_eq!(formatted, src);
        }
        Ok(())
    }

    #[test]
    fn keeps_sparse_definition_list_spacing() -> Result<()> {
        let src = "Term\n\n:  Definition\n\n    ```\n    code example\n    ```\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("Term\n\n:  Definition"));
        Ok(())
    }

    #[test]
    fn writes_thematic_break_at_start_as_asterisks() -> Result<()> {
        for src in ["***\n\nfoo\n", "\n---\n\nfoo\n", "___\n\nfoo\n"] {
            let formatted = super::graph_markdown(src)?;
            assert_eq!(formatted, "***\n\nfoo\n", "{src:?}");
            assert_eq!(block_kinds(&formatted), ["ThematicBreak", "Paragraph"]);
        }
        assert_eq!(super::graph_markdown("***")?, "***\n");
        Ok(())
    }

    #[test]
    fn does_not_write_paragraph_dash_line_as_thematic_break() -> Result<()> {
        let src = format!("--- {}\n", "a".repeat(90));
        let formatted = super::graph_markdown(&src)?;
        assert_eq!(block_kinds(&formatted), ["Paragraph"], "{formatted:?}");
        Ok(())
    }

    #[test]
    fn preserves_tilde_fence_opening_line() -> Result<()> {
        let src = "~~~rust {.example}\nfn main() {}\n~~~\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("~~~rust {.example}"));
        assert!(!formatted.contains("```rust {.example}"));
        Ok(())
    }

    #[test]
    fn preserves_backslash_hard_break_marker() -> Result<()> {
        let src = "\\*not italic\\*\\\n\\# not a heading\\\n\\[not a link\\]\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("\\*not italic\\*\\\n\\# not a heading\\\n\\[not a link\\]"));
        assert!(!formatted.contains("\\*not italic\\*  \n"));
        assert!(!formatted.contains("\\# not a heading  \n"));
        Ok(())
    }

    #[test]
    fn preserves_two_space_hard_break_marker() -> Result<()> {
        let src = "line one  \nline two  \nline three\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("line one  \nline two  \nline three"));
        assert!(!formatted.contains("line one\\\nline two\\\nline three"));
        Ok(())
    }

    #[test]
    fn preserves_autolink_text_without_mailto_rewrite() -> Result<()> {
        let src = "<https://example.com>\n<someone@somewhere.net>\n";
        let formatted = super::graph_markdown(src)?;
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
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("](<../../assets/High Level Design.drawio>)"));
        Ok(())
    }

    #[test]
    fn preserves_fenced_div_opening_spacing() -> Result<()> {
        let src = "::: important\nText\n:::\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.starts_with("::: important\n"));
        Ok(())
    }

    #[test]
    fn preserves_fenced_div_closing_fence_length() -> Result<()> {
        let src = ":::: {.confluence}\nText\n\n:::::\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("\n:::::\n"));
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
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("This is text\n\n:::warning"));
        Ok(())
    }

    #[test]
    fn preserves_lowercase_caption_prefix() -> Result<()> {
        let src = "table: Example\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.starts_with("table: Example {#example}\n\n"));
        Ok(())
    }

    #[test]
    fn preserves_explicit_codespan_padding_spaces() -> Result<()> {
        let src = "`` \\ ` * _ { } [ ] ( ) # + - . ! | ~ ``\n";
        let formatted = super::graph_markdown(src)?;
        assert!(formatted.contains("`` \\ ` * _ { } [ ] ( ) # + - . ! | ~ ``"));
        assert!(!formatted.contains("``\\ ` * _ { } [ ] ( ) # + - . ! | ~``"));
        Ok(())
    }

    #[test]
    fn preserves_space_runs_inside_code_spans() -> Result<()> {
        let src = "The separator line `+              +    +` shows that.\n";
        let formatted = super::graph_markdown(src)?;
        assert!(
            formatted.contains("`+              +    +`"),
            "code span spaces changed: {formatted:?}"
        );
        Ok(())
    }

    #[test]
    fn keeps_space_at_soft_break_in_image_alt_text() -> Result<()> {
        let src = concat!(
            "![Una persona en las\n",
            "montañas](../../assets/illustration-small.png){height=\"3cm\"}\n",
        );
        let formatted = super::graph_markdown(src)?;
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
        let formatted = super::graph_markdown(src)?;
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
        let formatted = super::graph_markdown(src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn preserves_loose_list_block_indent() -> Result<()> {
        let src = "- Point\n\n    ~~~\n  code\n    ~~~\n";
        let formatted = super::graph_markdown(src)?;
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
        let formatted = super::graph_markdown(src)?;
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
            assert_eq!(super::graph_markdown(src)?, src);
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
        let once = super::graph_markdown(src)?;
        assert_ne!(once, src);
        assert!(once.ends_with("\n\n        verbatim\n"), "{once:?}");
        assert_eq!(super::graph_markdown(&once)?, once);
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
            assert_eq!(super::graph_markdown(src)?, src);
        }
        let once = super::graph_markdown("- # H {#h}\n  Term\n  :   Text\n")?;
        assert_eq!(once, "- # H {#h}\n\n  Term\n  :   Text\n");
        assert_eq!(super::graph_markdown(&once)?, once);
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
            assert_eq!(super::graph_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn formats_definition_with_indented_code_on_next_line_once() -> Result<()> {
        let src = "Term\n:   \n        code\n";
        let once = super::graph_markdown(src)?;
        assert_eq!(once, "Term\n:         code\n");
        assert_eq!(super::graph_markdown(&once)?, once);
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
            let once = super::graph_markdown(src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(super::graph_markdown(&once)?, once);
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
            assert_eq!(super::graph_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn ignores_footnote_like_text_inside_fenced_code() -> Result<()> {
        let src = "```markdown\n[^fake]: not a footnote definition\n```\n";
        let formatted = super::graph_markdown(src)?;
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
            let formatted = super::graph_markdown(src)?;
            assert!(!formatted.contains(marker), "{formatted:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_hard_breaks_and_quote_chars_in_reference_link_text() -> Result<()> {
        for (src, want) in [
            (
                "- A [text\\\n  broken][label] here.\n\n[label]: https://example.com\n",
                "- A [text\\\n  broken](https://example.com) here.\n",
            ),
            (
                "> A [text  \n> broken][label] here.\n\n[label]: https://example.com\n",
                "> A [text  \n> broken](https://example.com) here.\n",
            ),
            (
                "> A [text\n>     > b][label] here.\n\n[label]: https://example.com\n",
                "> A [text > b](https://example.com) here.\n",
            ),
        ] {
            let once = super::graph_markdown(src)?;
            assert!(once.starts_with(want), "{once:?}");
            assert_eq!(super::graph_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn keeps_admonition_fence_indent_in_containers() -> Result<()> {
        for src in [
            "- Item\n\n  :::note\n  Text.\n  :::\n\n- Next\n",
            "Text.[^1]\n\n[^1]: Note.\n\n    :::note\n    Body.\n    :::\n",
        ] {
            assert_eq!(super::graph_markdown(src)?, src);
        }
        Ok(())
    }

    #[test]
    fn keeps_user_lines_that_contain_the_blank_run_marker() -> Result<()> {
        let marker = crate::fmt::renderer::PRESERVE_BLANK_RUN_MARKER;
        let src = format!("> {marker}\n\n```\n> {marker}\n  {marker}\n```\n");
        let formatted = super::graph_markdown(&src)?;
        assert_eq!(formatted, src);
        Ok(())
    }

    #[test]
    fn formats_html_block_after_footnote_colon_once() -> Result<()> {
        let once = super::graph_markdown("Text[^1].\n\n[^1]:<div> x\n")?;
        assert_eq!(once, "Text[^1].\n\n[^1]: <div> x\n");
        assert_eq!(super::graph_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_indented_code_on_footnote_marker_line() -> Result<()> {
        for src in [
            "Text[^1].\n\n[^1]:    <div> x\n",
            "Text[^1].\n\n[^1]:     code\n",
            "Text[^1].\n\n[^1]:     code\n        more\n",
        ] {
            let once = super::graph_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::graph_markdown(&once)?, once);
        }
        Ok(())
    }

    #[test]
    fn formats_tab_indented_code_on_footnote_marker_line_once() -> Result<()> {
        let once = super::graph_markdown("Text[^1].\n\n[^1]:\t\tcode\n")?;
        assert_eq!(once, "Text[^1].\n\n[^1]:       code\n");
        assert_eq!(super::graph_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn formats_html_block_in_list_item_once() -> Result<()> {
        for src in ["- <div> x\n", "1. <div> x\n"] {
            let once = super::graph_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::graph_markdown(&once)?, once);
        }
        let once = super::graph_markdown("-   <div> x\n")?;
        assert_eq!(once, "- <div> x\n");
        assert_eq!(super::graph_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn keeps_html_block_in_block_quote() -> Result<()> {
        for src in ["> <div> x\n", ">  <div> x\n", ">   <div> x\n"] {
            let once = super::graph_markdown(src)?;
            assert_eq!(once, src);
            assert_eq!(super::graph_markdown(&once)?, once);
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

        let (arena, doc_ref) = crate::markdown::markdown_parser()
            .parse(src, rushdown::parser::ParseOptions::default());
        let mut out = Vec::new();
        collect(&arena, doc_ref, src, 0, &mut out);
        out
    }

    /// Checks that one format of `src` gives `want`, that the parsed blocks
    /// do not change, and that a second format gives the same text.
    fn assert_formats_to_same_blocks(src: &str, want: &str) -> Result<()> {
        let once = super::graph_markdown(src)?;
        assert_eq!(once, want, "{src:?}");
        assert_eq!(block_values(&once), block_values(src), "{src:?}");
        assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
            assert_formats_to_same_blocks(src, want)?;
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
            assert_formats_to_same_blocks(src, want)?;
        }
        Ok(())
    }

    #[test]
    fn keeps_marker_line_of_list_with_empty_first_item_stable() -> Result<()> {
        let once = super::graph_markdown("Text[^1].\n\n[^1]: -\n\n    - b\n")?;
        assert!(once.contains("[^1]:\n    "), "{once:?}");
        assert_eq!(super::graph_markdown(&once)?, once);
        Ok(())
    }

    #[test]
    fn moves_fenced_div_off_footnote_marker_line() -> Result<()> {
        assert_formats_to_same_blocks(
            "Text[^d].\n\n[^d]::::note\n    inside\n    :::\n",
            "Text[^d].\n\n[^d]:\n    :::note\n    inside\n    :::\n",
        )
    }

    #[test]
    fn moves_captioned_code_off_footnote_marker_line() -> Result<()> {
        assert_formats_to_same_blocks(
            "Text[^1].\n\n[^1]: ```python\n    def f():\n        return 1\n    ```\n\n    Listing: cap {#cap}\n",
            "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n       return 1\n    ```\n\n    Listing: cap {#cap}\n",
        )
    }

    #[test]
    fn keeps_footnote_form_for_other_first_blocks() -> Result<()> {
        for src in [
            "Text[^1].\n\n[^1]: > quote\n\n    para\n",
            "Text[^1].\n\n[^1]: # Heading {#heading}\n\n    para\n",
            "Text[^1].\n\n[^1]: Listing: cap {#cap}\n\n    ```python\n    code\n    ```\n",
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

        let (arena, doc_ref) = crate::markdown::markdown_parser()
            .parse(src, rushdown::parser::ParseOptions::default());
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
                let formatted = super::graph_markdown(&src)?;
                let titles = title_values(&src);
                assert!(!titles.is_empty(), "{src}");
                // The graph output writes a reference link as an inline link
                // and no definition, so only the title of the link stays.
                assert_eq!(title_values(&formatted), titles[..1], "{formatted}");
                assert_eq!(super::graph_markdown(&formatted)?, formatted);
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
        let want = concat!(
            "[l](http://x \"a \\\"b\\\" c \\\\ d\")\n\n",
            "![i](x.png \"a \\\"b\\\"\")\n\n",
            "See [r](http://y \"q \\\"z\\\"\").\n",
        );
        assert_eq!(super::graph_markdown(src)?, want);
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

        let (arena, doc_ref) = crate::markdown::markdown_parser()
            .parse(src, rushdown::parser::ParseOptions::default());
        let mut out = String::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    /// Checks that one format of `src` gives `want`, that the parsed text
    /// keeps each whitespace character other than space, tab, CR, and LF, and
    /// that a second format gives the same text.
    fn assert_keeps_unicode_spaces(src: &str, want: &str) -> Result<()> {
        let once = super::graph_markdown(src)?;
        assert_eq!(once, want, "{src:?}");
        let spaces = parsed_unicode_spaces(src);
        assert!(!spaces.is_empty(), "{src:?}");
        assert_eq!(parsed_unicode_spaces(&once), spaces, "{src:?}");
        assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
                ("[a{s}\nb][r]", "[a{s} b](u)"),
                ("[a\n{s}b][r]", "[a {s}b](u)"),
                ("[a{s}  \nb][r]", "[a{s}  \nb](u)"),
                ("> [a\n> {s}b][r]", "> [a {s}b](u)"),
            ] {
                let src = src.replace("{s}", &s.to_string());
                let want = want.replace("{s}", &s.to_string());
                assert_keeps_unicode_spaces(&format!("{src}\n\n[r]: /u\n"), &format!("{want}\n"))?;
            }
        }
        assert_eq!(
            super::graph_markdown("[x\r\ny][r]\r\n\r\n[r]: /u\r\n")?,
            "[x y](u)\n"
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
            assert_eq!(super::graph_markdown(src)?, src, "{src:?}");
        }
        Ok(())
    }

    #[test]
    fn keeps_unicode_space_character_at_caption_end() -> Result<()> {
        for s in UNICODE_SPACES {
            for (src, want) in [
                (
                    format!("Table: cap{s}\n\n| a   |\n| --- |\n| b   |\n"),
                    format!("Table: cap{s} {{#cap}}\n\n| a   |\n| --- |\n| b   |\n"),
                ),
                (
                    format!("| a   |\n| --- |\n| b   |\n\nTable: cap{s}\n"),
                    format!("| a   |\n| --- |\n| b   |\n\nTable: cap{s} {{#cap}}\n"),
                ),
            ] {
                // The caption parser drops a Unicode space before an
                // attribute block, so a second format of `once` loses the
                // space. Only the first format is checked.
                let once = super::graph_markdown(&src)?;
                assert_eq!(once, want, "{src:?}");
                let spaces = parsed_unicode_spaces(&src);
                assert!(!spaces.is_empty(), "{src:?}");
                assert_eq!(parsed_unicode_spaces(&once), spaces, "{src:?}");
            }
        }
        Ok(())
    }

    /// Checks that one format of `src` keeps the value of each block, that a
    /// second format gives the same text, and that no code line marker stays
    /// in the output.
    fn assert_keeps_block_values(src: &str) -> Result<()> {
        let once = super::graph_markdown(src)?;
        assert_eq!(block_values(&once), block_values(src), "{src:?}\n{once:?}");
        assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
            "A[^c].\n\n[^c]: Code:\n\n    Listing: L {#l}\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: D:\n\n    ```mermaid\n    graph TD\n\n\n    A-->B   \n    ```\n",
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
            let once = super::graph_markdown(src)?;
            assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
        let once = super::graph_markdown(src)?;
        assert_eq!(block_values(&once), block_values(src), "{once:?}");
        Ok(())
    }

    #[test]
    fn keeps_code_lines_that_contain_the_code_line_marker() -> Result<()> {
        let marker = crate::fmt::renderer::CODE_LINE_MARKER;
        let src = format!("```\n{marker}x  \n  {marker}\n```\n");
        assert_eq!(super::graph_markdown(&src)?, src);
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
        let want = "See [l](http://r){.c1} and [r](http://r){#i2} and [r](http://r){.c3} here.\n";
        assert_eq!(super::graph_markdown(src)?, want);
        assert_formats_to_same_blocks(want, want)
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
            "# Head {#head title='a \"b\"'}\n",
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
        let src = "# Head [l](http://x){.c} more {#head-l-more}\n";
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

    #[test]
    fn keeps_tab_in_attribute_value() -> Result<()> {
        let src =
            "x [s]{title=\"a\tb\"} y ![i](x.png){title=\"a\tb\"} [l](http://x){title=\"a\tb\"}\n";
        assert_formats_to_same_blocks(src, src)
    }

    /// Returns the value of each raw HTML node of the parsed `src`, in
    /// document order.
    fn raw_html_values(src: &str) -> Vec<String> {
        use rushdown::ast::{Arena, KindData, NodeRef};

        fn collect(arena: &Arena, node_ref: NodeRef, src: &str, out: &mut Vec<String>) {
            if let KindData::RawHtml(html) = arena[node_ref].kind_data() {
                out.push(html.str(src).to_string());
            }
            for child in arena[node_ref].children(arena) {
                collect(arena, child, src, out);
            }
        }

        let (arena, doc_ref) = crate::markdown::markdown_parser()
            .parse(src, rushdown::parser::ParseOptions::default());
        let mut out = Vec::new();
        collect(&arena, doc_ref, src, &mut out);
        out
    }

    #[test]
    fn keeps_raw_html_in_paragraph_with_line_break_in_attribute_value() -> Result<()> {
        let mut inputs = Vec::new();
        for n in 50..80 {
            let b = "b".repeat(n);
            inputs.push(format!(
                "x [s]{{title=\"p\nq\"}} {b} <span title=\"x y\">t</span> end\n"
            ));
        }
        for n in 20..80 {
            let a = "a".repeat(n);
            inputs.push(format!(
                "{a} <!-- c d ]{{k=\"p\nq\"}} e f --> end more words here\n"
            ));
        }
        for src in inputs {
            let once = super::graph_markdown(&src)?;
            assert_eq!(
                raw_html_values(&once),
                raw_html_values(&src),
                "{src:?}\n{once:?}"
            );
            assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
                "   - b\n\n    code\n\nListing: cap {#cap}\n",
                "- b\n\n```\ncode\n```\n\nListing: cap {#cap}\n",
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
            "- b\n\nListing: cap {#cap}\n\n    code\n",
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
                "Text[^1].\n\n[^1]: \t- a\n    :   Def\n",
                "Text[^1].\n\n[^1]: \\- a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t+ a\n    :   Def\n",
                "Text[^1].\n\n[^1]: \\+ a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t* a\n    :   Def\n",
                "Text[^1].\n\n[^1]: \\* a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t1. a\n    :   Def\n",
                "Text[^1].\n\n[^1]: 1\\. a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t2) a\n    :   Def\n",
                "Text[^1].\n\n[^1]: 2\\) a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t\\- a\n    :   Def\n",
                "Text[^1].\n\n[^1]: \\- a\n    :   Def\n",
            ),
            (
                "Text[^1].\n\n[^1]: \t::: a\n    :   Def\n",
                "Text[^1].\n\n[^1]: \\::: a\n    :   Def\n",
            ),
            ("> \t- a\n> :   Def\n", "> \\- a\n> :   Def\n"),
            ("> \t::: a\n> :   Def\n", "> \\::: a\n> :   Def\n"),
            (
                "> a\n> :   Def\n>\n> \t- b\n> :   Def2\n",
                "> a\n> :   Def\n>\n> \\- b\n> :   Def2\n",
            ),
        ] {
            let once = super::graph_markdown(src)?;
            assert_eq!(once, want, "{src:?}");
            assert_eq!(node_kinds(&once), node_kinds(src), "{src:?}");
            assert_eq!(super::graph_markdown(&once)?, once, "{src:?}");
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
            "Text[^1].\n\n[^1]: a\n        - b\n    :   Def\n",
            "- a\n      # b\n  :   Def\n",
        ] {
            assert_formats_to_same_blocks(src, src)?;
        }
        for src in ["a\n\t- b\n:   Def\n", "a\n      - b\n:   Def\n"] {
            assert_formats_to_same_blocks(src, "a\n    - b\n:   Def\n")?;
        }
        assert_formats_to_same_blocks(
            "Text[^1].\n\n[^1]: a\n    \t- b\n    :   Def\n",
            "Text[^1].\n\n[^1]: a\n        - b\n    :   Def\n",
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
            let formatted =
                super::graph_formatted(&input).with_context(|| format!("seed {seed}"))?;
            if !formatted.not_formatted.is_empty() {
                reported.push(seed);
            }
            let output = formatted.text;
            let again = crate::fmt::format_markdown_with_warnings(&output)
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
