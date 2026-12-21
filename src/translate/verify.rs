//! Checks of a target file against its source file.
//!
//! The structure check is in `crate::structure`. The linked file check finds
//! the relative links of the source file that do not resolve from the target
//! file. The preservation check finds the target blocks that a translator run
//! changed or removed when their source blocks did not change and the other
//! checks of the target text before the run need no change in them. The
//! glossary check finds the forbidden forms of the glossary terms in the
//! target file and the terms that have no translation in the target file.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use rushdown::ast::{Arena, NodeRef};
use similar::{capture_diff_slices, Algorithm, DiffTag};

use super::glossary::{matcher, searchable_text, Entry, Translations};
use crate::graph::resolve::{byte_offset_to_line, resolve_base_path};
use crate::structure::{
    error, items, parse, quote, structure, FileText, Finding, LinkTarget, Severity,
};

/// Finds the relative links and images of the source file that do not
/// resolve from the target file.
///
/// `base` is the base directory. It must be a canonical path. The check
/// compares the canonical path of each linked file with `base`. When `base`
/// is not canonical, each link is outside `base`, thus broken in the source,
/// and the function checks no links. `source_file` and `target_file` are the
/// absolute paths of the two files. `target_file` must use the same canonical
/// form as `base`. Else the message gives the missing path relative to
/// `base` with many `..` components. The function reads only the source
/// text. A link or an image is in the check when its destination is a
/// relative path, resolves from the source file, and is not a Markdown file.
/// An image to a Markdown file is in the check. The function applies the
/// path to the directory of the target file, one component at a time,
/// without the resolution of symbolic links. The result must exist. Each
/// finding is an error at the source line.
pub(crate) fn linked_files(
    base: &Path,
    source: FileText<'_>,
    source_file: &Path,
    target_file: &Path,
) -> Vec<Finding> {
    let source_dir = source_file.parent().unwrap_or(base);
    let target_dir = target_file.parent().unwrap_or(base);
    let mut findings = Vec::new();
    for (link, line) in items(source.text).links {
        let (destination, kind) = match &link {
            LinkTarget::Link(destination) => (destination, "link"),
            LinkTarget::Image(destination) => (destination, "image"),
        };
        let Some(path) = relative_path(destination) else {
            continue;
        };
        let Ok(resolved) = resolve_base_path(base, source_dir, path) else {
            continue;
        };
        let markdown = resolved.extension().and_then(|ext| ext.to_str()) == Some("md");
        if markdown && matches!(link, LinkTarget::Link(_)) {
            continue;
        }
        let Some(target_path) = apply_path(target_dir, path) else {
            continue;
        };
        if target_path.exists() {
            continue;
        }
        let shown = super::task_path(base, &target_path);
        findings.push(error(
            source.path,
            line,
            format!(
                "{kind} target {} does not resolve from the target file: {} does not exist",
                quote(destination),
                quote(&shown)
            ),
        ));
    }
    findings
}

/// Returns the path part of a link destination, or `None` when the
/// destination is not a relative path. The path part is the destination
/// without the `<>` around it and without the `#` fragment.
fn relative_path(destination: &str) -> Option<&str> {
    let destination = destination.trim();
    let destination = destination
        .strip_prefix('<')
        .and_then(|inner| inner.strip_suffix('>'))
        .unwrap_or(destination);
    if destination.is_empty()
        || destination.contains("://")
        || destination.starts_with("mailto:")
        || destination.starts_with('#')
        || destination.starts_with('/')
    {
        return None;
    }
    let path = destination
        .split_once('#')
        .map_or(destination, |(path, _)| path);
    (!path.is_empty()).then_some(path)
}

/// Applies the relative `path` to `dir`, one component at a time, and
/// returns the result. Returns `None` when `path` has a component other than
/// `.`, `..`, or a name.
fn apply_path(dir: &Path, path: &str) -> Option<PathBuf> {
    let mut result = dir.to_path_buf();
    for component in Path::new(path).components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            Component::Normal(name) => result.push(name),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(result)
}

/// Finds the target blocks that a translator run changed or removed when
/// their source blocks did not change.
///
/// `baseline` is the source text at the last translation, `source` is the
/// current source text, `before` is the target text before the first
/// translator run, and `target` is the target after the run. The check runs
/// only when `baseline` and `before` have the same number of top-level
/// blocks. Else it gives no findings.
///
/// The function aligns the blocks of `baseline` with the blocks of `source`.
/// For each pair of equal blocks, the block of `before` at the baseline
/// position is an expected block. The function then aligns the expected
/// blocks with the blocks of `target`. Each expected block that has no equal
/// block in `target`, in the same order, gives one error with the text of
/// the block before the run. The line of the finding is a line of `target`.
/// When `target` and `source` have the same number of blocks, it is the
/// line of the target block at the position of the source block. Else it is
/// the line of the first target block after the expected blocks that were
/// found before it, or the last line of `target`.
///
/// A block that the checks of `before` need to change is released: it is
/// not an expected block (see `needed_changes`). `terms` are the glossary
/// terms of `source`, as for `glossary`. An invalid front matter in a file
/// is an error.
pub(crate) fn preservation(
    baseline: &str,
    source: FileText<'_>,
    before: &str,
    target: FileText<'_>,
    terms: &[(&Entry, &Translations)],
) -> anyhow::Result<Vec<Finding>> {
    let baseline = blocks(baseline);
    let before_text = FileText {
        path: target.path,
        text: before,
    };
    let before = blocks(before);
    if baseline.len() != before.len() {
        return Ok(Vec::new());
    }
    let (source_lines, before_lines) = needed_changes(source, before_text, terms)?;
    let source = blocks(source.text);
    let released_source: HashSet<usize> = source_lines
        .into_iter()
        .filter_map(|line| block_at(&source, line))
        .collect();
    let released_before: HashSet<usize> = before_lines
        .into_iter()
        .filter_map(|line| block_at(&before, line))
        .collect();
    // Each expected block of `before` with the index of its source block.
    let expected: Vec<(&Block, usize)> =
        capture_diff_slices(Algorithm::Myers, &keys(&baseline), &keys(&source))
            .iter()
            .map(|op| op.as_tag_tuple())
            .filter(|(tag, _, _)| *tag == DiffTag::Equal)
            .flat_map(|(_, old, new)| old.zip(new))
            .filter(|(old, new)| !released_before.contains(old) && !released_source.contains(new))
            .map(|(old, new)| (&before[old], new))
            .collect();
    let expected_keys: Vec<&str> = expected.iter().map(|(block, _)| &*block.key).collect();
    let after = blocks(target.text);
    let same_count = after.len() == source.len();
    let last_line = target.text.lines().count().max(1);
    let mut findings = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, &expected_keys, &keys(&after)) {
        let (tag, old, new) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        for &(block, index) in &expected[old] {
            let line = if same_count {
                after[index].line
            } else {
                after.get(new.start).map_or(last_line, |block| block.line)
            };
            let message = format!(
                "the target block of the source block at line {} is changed or missing, \
                 but the source block did not change. Restore the block near this line \
                 with its text before the run:",
                source[index].line
            );
            findings.push(Finding {
                text: block.text.clone(),
                ..error(target.path, line, message)
            });
        }
    }
    Ok(findings)
}

/// Returns the lines of `source` and the lines of `before` where the checks
/// of `before`, the target text before the run, need a change.
///
/// - Structure: the line of each finding of `structure` for `source` and
///   `before`, in the file of the finding. A finding can be at the line of
///   an adjacent item or of another occurrence of the same item.
/// - Forbidden form: each line of `before` where a text part with a
///   forbidden form of a term starts.
/// - Missing translation: for a term with no preferred or allowed form in
///   `before`, each line of `source` where a text part with a source form of
///   the term starts. The translator can add the term at each of them.
fn needed_changes(
    source: FileText<'_>,
    before: FileText<'_>,
    terms: &[(&Entry, &Translations)],
) -> anyhow::Result<(Vec<usize>, Vec<usize>)> {
    let mut source_lines = Vec::new();
    let mut before_lines = Vec::new();
    for finding in structure(source, before) {
        if finding.file == source.path {
            source_lines.push(finding.line);
        } else {
            before_lines.push(finding.line);
        }
    }
    if terms.is_empty() {
        return Ok((source_lines, before_lines));
    }
    let source_segments = searchable_text(source.text)?;
    let before_segments = searchable_text(before.text)?;
    for (entry, block) in terms {
        let forbidden = matcher(&block.forbidden)?;
        before_lines.extend(
            before_segments
                .iter()
                .filter(|segment| forbidden.is_match(&segment.text))
                .map(|segment| segment.line),
        );
        let translation = matcher(std::iter::once(&block.preferred).chain(&block.allowed))?;
        if before_segments
            .iter()
            .any(|segment| translation.is_match(&segment.text))
        {
            continue;
        }
        let source_form = matcher(&entry.source_forms)?;
        source_lines.extend(
            source_segments
                .iter()
                .filter(|segment| source_form.is_match(&segment.text))
                .map(|segment| segment.line),
        );
    }
    Ok((source_lines, before_lines))
}

/// Returns the index of the block of `blocks` that holds `line`, or `None`
/// for a line before the first block.
fn block_at(blocks: &[Block], line: usize) -> Option<usize> {
    blocks
        .partition_point(|block| block.line <= line)
        .checked_sub(1)
}

/// A top-level block of a file.
struct Block {
    /// The 1-based line where the block starts.
    line: usize,
    /// The lines of the block, without the trailing blank lines and the
    /// final line break.
    text: String,
    /// `text` with each `\r\n` as `\n`.
    key: String,
}

/// Returns the top-level blocks of the Markdown file `text`.
///
/// A top-level block is a child of the document node. Its first line is the
/// line of the smallest position in the node and the nodes under it. Its
/// text is the lines from its first line to the line before the next block,
/// without the trailing blank lines and the final line break. The lines
/// before the first block, the front matter included, belong to no block.
///
/// A caption with no text before its block has no position. Its line belongs
/// to the block before it, or to no block when it is before the first block.
/// When the source adds text to such a caption, the block before it and the
/// captioned block both change, so the check expects fewer blocks.
fn blocks(text: &str) -> Vec<Block> {
    let (source, arena, doc_ref) = parse(text);
    let starts: Vec<usize> = arena[doc_ref]
        .children(&arena)
        .filter_map(|child| min_position(&arena, child))
        .map(|position| source[..position].rfind('\n').map_or(0, |index| index + 1))
        .collect();
    let ends = starts.iter().skip(1).copied().chain([source.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(&start, end)| {
            let text = trim_blank_lines(&source[start..end]).to_string();
            Block {
                line: byte_offset_to_line(&source, start),
                // An editor or an agent can write the file again with other
                // line ends. The baseline is the exact bytes that were
                // stored, so the line ends are the only normalization.
                key: text.replace("\r\n", "\n"),
                text,
            }
        })
        .collect()
}

/// Returns the keys of `blocks`.
fn keys(blocks: &[Block]) -> Vec<&str> {
    blocks.iter().map(|block| &*block.key).collect()
}

/// Returns the smallest position of `node_ref` and of the nodes under it.
fn min_position(arena: &Arena, node_ref: NodeRef) -> Option<usize> {
    arena[node_ref]
        .children(arena)
        .filter_map(|child| min_position(arena, child))
        .chain(arena[node_ref].pos())
        .min()
}

/// Returns `text` without its trailing blank lines and its final line
/// break.
///
/// A blank line has only spaces and tabs. The spaces and tabs at the end of
/// the last line that is not blank stay in the text.
fn trim_blank_lines(text: &str) -> &str {
    let content = text.trim_end_matches([' ', '\t', '\r', '\n']).len();
    let end = text[content..]
        .find('\n')
        .map_or(text.len(), |index| content + index);
    text[..end].strip_suffix('\r').unwrap_or(&text[..end])
}

/// Finds the forbidden forms and the missing translations of the glossary
/// terms in the target file.
///
/// `terms` must come from `glossary_terms` for the text of `source`. The
/// check reads the segments that `searchable_text` gives for the two files.
/// It does not use the parse of the other checks.
///
/// - Forbidden form: each forbidden form of the language block of a term
///   that occurs in a target segment gives an error at the line of the
///   segment. A form and a line give one finding. A form that the block
///   writes two times gives the findings of one form.
/// - Missing translation: a term is satisfied when the preferred form or an
///   allowed form of its language block occurs in a target segment. A term
///   is also satisfied when another term with a source form equal to one of
///   its source forms is satisfied in this way. Each term that is not
///   satisfied gives one finding at the smallest line of the source
///   segments with a source form, else at line 1. The finding is an error for a
///   do-not-translate entry with the `*` block. Else it is a warning.
///
/// The line of a front matter value is 1. The findings are in the order of
/// `terms`. The forbidden forms of a term come before its missing
/// translation. The forbidden forms are in the order of the block, and the
/// findings of one form are in line order. An invalid front matter in a
/// file is an error. An error does not name the file; the caller adds the
/// path.
pub(crate) fn glossary(
    terms: &[(&Entry, &Translations)],
    source: FileText<'_>,
    target: FileText<'_>,
) -> anyhow::Result<Vec<Finding>> {
    let source_segments = searchable_text(source.text)?;
    let target_segments = searchable_text(target.text)?;
    let present = terms
        .iter()
        .map(|(_, block)| {
            let translation = matcher(std::iter::once(&block.preferred).chain(&block.allowed))?;
            Ok(target_segments
                .iter()
                .any(|segment| translation.is_match(&segment.text)))
        })
        .collect::<anyhow::Result<Vec<bool>>>()?;
    let mut findings = Vec::new();
    for &(entry, block) in terms {
        let term = quote(&entry.source_forms[0]);
        let use_text = if block.allowed.is_empty() {
            quote(&block.preferred)
        } else {
            format!("{} or an allowed form", quote(&block.preferred))
        };
        for (index, form) in block.forbidden.iter().enumerate() {
            // A form that the block writes again gives no more findings.
            if block.forbidden[..index].contains(form) {
                continue;
            }
            let forbidden = matcher([form])?;
            // In a grid table or a multiline table, the segment order is not
            // the line order.
            let mut lines: Vec<usize> = target_segments
                .iter()
                .filter(|segment| forbidden.is_match(&segment.text))
                .map(|segment| segment.line)
                .collect();
            lines.sort_unstable();
            lines.dedup();
            for line in lines {
                findings.push(error(
                    target.path,
                    line,
                    format!(
                        "the text that starts at this line has the forbidden form {} of \
                         the glossary term {term}. Use {use_text}.",
                        quote(form)
                    ),
                ));
            }
        }
        // The term itself shares its source forms, so `present` of the term
        // is in this test.
        let satisfied = terms.iter().zip(&present).any(|(&(other, _), &present)| {
            present
                && other
                    .source_forms
                    .iter()
                    .any(|form| entry.source_forms.contains(form))
        });
        if satisfied {
            continue;
        }
        let source_form = matcher(&entry.source_forms)?;
        let line = source_segments
            .iter()
            .filter(|segment| source_form.is_match(&segment.text))
            .map(|segment| segment.line)
            .min()
            .unwrap_or(1);
        findings.push(if entry.do_not_translate && block.tag == "*" {
            error(
                source.path,
                line,
                format!(
                    "glossary term {term} is missing in the target. Do not translate the \
                     term. Use {use_text}, as written."
                ),
            )
        } else {
            warning(
                source.path,
                line,
                format!(
                    "translation of the glossary term {term} is missing in the target. \
                     Use {use_text}."
                ),
            )
        });
    }
    Ok(findings)
}

/// Returns a warning finding.
fn warning(file: &str, line: usize, message: String) -> Finding {
    Finding {
        severity: Severity::Warning,
        ..error(file, line, message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translate::task::repair_message;

    const SOURCE: &str = "doc/en/a.md";
    const TARGET: &str = "doc/ru/a.md";

    /// The directories and files of a linked file check.
    struct LinkedFiles {
        _dir: tempfile::TempDir,
        base: PathBuf,
    }

    impl LinkedFiles {
        /// Makes a base directory with the files `paths` in it.
        fn new(paths: &[&str]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let base = dir.path().canonicalize().unwrap();
            for path in paths {
                let path = base.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "x").unwrap();
            }
            Self { _dir: dir, base }
        }

        /// Runs the check for `doc/en/a.md` with the text `source` and the
        /// target file `target`.
        fn check(&self, source: &str, target: &str) -> Vec<String> {
            linked_files(
                &self.base,
                FileText {
                    path: SOURCE,
                    text: source,
                },
                &self.base.join(SOURCE),
                &self.base.join(target),
            )
            .iter()
            .map(ToString::to_string)
            .collect()
        }
    }

    #[test]
    fn shared_linked_file_gives_no_findings() {
        let files = LinkedFiles::new(&["doc/assets/cat.svg", "doc/en/a.md"]);
        assert_eq!(
            files.check("![Cat](../assets/cat.svg)\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn linked_file_only_below_the_source_directory_gives_a_finding() {
        let files = LinkedFiles::new(&["doc/en/images/shot.png", "doc/en/data.csv"]);
        assert_eq!(
            files.check(
                "Text.\n\n![Shot](images/shot.png)\n\nSee [the data](data.csv).\n",
                "doc/ru/a.md"
            ),
            [
                "doc/en/a.md:3: image target `images/shot.png` does not resolve from the \
                 target file: `doc/ru/images/shot.png` does not exist",
                "doc/en/a.md:5: link target `data.csv` does not resolve from the target file: \
                 `doc/ru/data.csv` does not exist",
            ]
        );
    }

    #[test]
    fn linked_file_copied_below_the_target_directory_gives_no_findings() {
        let files = LinkedFiles::new(&["doc/en/images/shot.png", "doc/ru/images/shot.png"]);
        assert_eq!(
            files.check("![Shot](images/shot.png)\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn missing_target_directory_does_not_stop_a_path_with_a_parent_component() {
        let files = LinkedFiles::new(&["doc/en/sub/x", "doc/assets/cat.svg"]);
        assert!(!files.base.join("doc/ru").exists());
        assert_eq!(
            files.check("![Cat](sub/../../assets/cat.svg)\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn link_broken_in_the_source_gives_no_findings() {
        let files = LinkedFiles::new(&["doc/en/a.md"]);
        assert_eq!(
            files.check("![Shot](images/missing.png)\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn linked_file_from_a_target_at_another_depth_gives_a_finding() {
        let files = LinkedFiles::new(&["doc/assets/img.png", "doc/en/a.md"]);
        assert_eq!(
            files.check("Text.\n\n![Image](../assets/img.png)\n", "doc/ru/x/a.md"),
            [
                "doc/en/a.md:3: image target `../assets/img.png` does not resolve from the \
                 target file: `doc/ru/assets/img.png` does not exist"
            ]
        );
    }

    #[test]
    fn markdown_link_gives_no_findings() {
        let files = LinkedFiles::new(&["doc/en/b.md"]);
        assert_eq!(
            files.check("See [B](b.md).\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn relative_path_skips_destinations_that_are_not_relative_paths() {
        for destination in [
            "",
            "  ",
            "<>",
            "https://example.com/a.png",
            "<https://example.com/a.png>",
            "mailto:a@example.com",
            "#top",
            "/doc/assets/cat.svg",
            "<#top>",
        ] {
            assert_eq!(relative_path(destination), None, "{destination:?}");
        }
        for (destination, path) in [
            ("images/a.png", "images/a.png"),
            (" images/a.png ", "images/a.png"),
            ("<images/a b.png>", "images/a b.png"),
            ("page.html#part", "page.html"),
            ("<page.html#part>", "page.html"),
            ("../assets/a.png", "../assets/a.png"),
        ] {
            assert_eq!(relative_path(destination), Some(path), "{destination:?}");
        }
    }

    #[test]
    fn image_of_a_markdown_file_is_checked() {
        let files = LinkedFiles::new(&["doc/en/b.md"]);
        assert_eq!(
            files.check("![B](b.md)\n", "doc/ru/a.md"),
            [
                "doc/en/a.md:1: image target `b.md` does not resolve from the target file: \
                 `doc/ru/b.md` does not exist"
            ]
        );
    }

    #[test]
    fn fragment_of_a_linked_file_is_removed() {
        let files = LinkedFiles::new(&["doc/en/page.html"]);
        assert_eq!(
            files.check("See [the page](page.html#part).\n", "doc/ru/a.md"),
            [
                "doc/en/a.md:1: link target `page.html#part` does not resolve from the target \
                 file: `doc/ru/page.html` does not exist"
            ]
        );
        std::fs::create_dir_all(files.base.join("doc/ru")).unwrap();
        std::fs::write(files.base.join("doc/ru/page.html"), "x").unwrap();
        assert_eq!(
            files.check("See [the page](page.html#part).\n", "doc/ru/a.md"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn repair_message_has_the_finding_on_one_line() {
        let findings = structure(
            FileText {
                path: SOURCE,
                text: "# A\n",
            },
            FileText {
                path: TARGET,
                text: "# A\n\n## B\n",
            },
        );
        assert!(findings
            .iter()
            .all(|finding| finding.severity == Severity::Error));
        assert_eq!(
            repair_message(&findings),
            "The checks found these problems:\n\n\
             1. doc/ru/a.md:3: level 2 heading is not in the source\n\n\
             Fix only these problems. Do not change other text.\n"
        );
    }

    fn preserve(baseline: &str, source: &str, before: &str, after: &str) -> Vec<String> {
        preserve_with_glossary("", baseline, source, before, after)
    }

    /// Runs the preservation check with the terms of the glossary text
    /// `glossary_text` for the language `ru-RU`. An empty text is no
    /// glossary.
    fn preserve_with_glossary(
        glossary_text: &str,
        baseline: &str,
        source: &str,
        before: &str,
        after: &str,
    ) -> Vec<String> {
        let glossary_file = (!glossary_text.is_empty()).then(|| {
            crate::translate::glossary::parse(Path::new("glossary.md"), glossary_text).unwrap()
        });
        let terms = match &glossary_file {
            Some(glossary_file) => {
                crate::translate::glossary::glossary_terms(source, glossary_file, "ru-RU").unwrap()
            }
            None => Vec::new(),
        };
        preservation(
            baseline,
            FileText {
                path: SOURCE,
                text: source,
            },
            before,
            FileText {
                path: TARGET,
                text: after,
            },
            &terms,
        )
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    fn changed_block(line: usize, source_line: usize, text: &str) -> String {
        format!(
            "doc/ru/a.md:{line}: the target block of the source block at line {source_line} \
             is changed or missing, but the source block did not change. Restore the block \
             near this line with its text before the run:\n{text}"
        )
    }

    const BLOCKS: &str = "\
---
title: Guide
---

Intro paragraph.

```sh
make
```

::: note
Text in a div.
:::

> Quote line one.
> Quote line two.

| A | B |
|---|---|
| 1 | 2 |

+---+---+
| A | B |
+===+===+
| 1 | 2 |
+---+---+

-----------
A      B
------ ----
1      2
-----------

Setext heading
==============

<div>
html
</div>

Text with a note.[^1]

[^1]: The note.

- item one
- item two

1. loose one

2. loose two

***

See [the site][ref].

[ref]: https://example.com

[a]: https://example.com/a
[b]: https://example.com/b

Table: Caption before.

| C | D |
|---|---|
| 3 | 4 |

| E | F |
|---|---|
| 5 | 6 |

Table: Caption after.

Paragraph before a caption with no text.

Table: {#tbl-a}

| G |
|---|
| 7 |

Last block.";

    #[test]
    fn blocks_start_at_their_first_lines() {
        let blocks = blocks(BLOCKS);
        let lines: Vec<(usize, &str)> = blocks
            .iter()
            .map(|block| (block.line, block.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (5, "Intro paragraph."),
                (7, "```sh\nmake\n```"),
                (11, "::: note\nText in a div.\n:::"),
                (15, "> Quote line one.\n> Quote line two."),
                (18, "| A | B |\n|---|---|\n| 1 | 2 |"),
                (22, "+---+---+\n| A | B |\n+===+===+\n| 1 | 2 |\n+---+---+"),
                (
                    28,
                    "-----------\nA      B\n------ ----\n1      2\n-----------"
                ),
                (34, "Setext heading\n=============="),
                (37, "<div>\nhtml\n</div>"),
                (41, "Text with a note.[^1]"),
                (43, "[^1]: The note."),
                (45, "- item one\n- item two"),
                (48, "1. loose one\n\n2. loose two"),
                (52, "***"),
                (54, "See [the site][ref]."),
                (56, "[ref]: https://example.com"),
                (58, "[a]: https://example.com/a"),
                (59, "[b]: https://example.com/b"),
                (
                    61,
                    "Table: Caption before.\n\n| C | D |\n|---|---|\n| 3 | 4 |"
                ),
                (
                    67,
                    "| E | F |\n|---|---|\n| 5 | 6 |\n\nTable: Caption after."
                ),
                (
                    73,
                    "Paragraph before a caption with no text.\n\nTable: {#tbl-a}"
                ),
                (77, "| G |\n|---|\n| 7 |"),
                (81, "Last block."),
            ]
        );
    }

    #[test]
    fn caption_with_no_text_before_the_first_block_is_in_no_block() {
        let blocks = blocks("Table: {#tbl-a}\n\n| G |\n|---|\n| 7 |\n");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].line, 3);
        assert_eq!(blocks[0].text, "| G |\n|---|\n| 7 |");
    }

    #[test]
    fn changed_source_block_gives_no_findings() {
        assert_eq!(
            preserve(
                "A.\n\nB.\n\nC.\n",
                "A.\n\nB2.\n\nC.\n",
                "a.\n\nb.\n\nc.\n",
                "a.\n\nb2.\n\nc.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn unchanged_block_that_the_translator_changed_gives_a_finding() {
        assert_eq!(
            preserve(
                "A.\n\nB.\n\nC.\n",
                "A.\n\nB2.\n\nC.\n",
                "a.\n\nb.\n\nc.\n",
                "a2.\n\nb2.\n\nc.\n"
            ),
            [
                "doc/ru/a.md:1: the target block of the source block at line 1 is changed or \
                 missing, but the source block did not change. Restore the block near this \
                 line with its text before the run:\na."
            ]
        );
    }

    #[test]
    fn different_block_count_before_the_run_gives_no_findings() {
        assert_eq!(
            preserve(
                "A.\n\nB.\n\nC.\n",
                "A.\n\nB.\n\nC2.\n",
                "a.\n\nb.\n",
                "x.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn removed_unchanged_block_at_the_end_is_at_the_last_target_line() {
        assert_eq!(
            preserve(
                "A\nline.\n\nB.\n\nC.\n",
                "A\nline.\n\nB.\n\nC2.\n",
                "a\nline.\n\nb.\n\nc.\n",
                "n.\n\na\nline.\n"
            ),
            [changed_block(4, 4, "b.")]
        );
    }

    #[test]
    fn removed_unchanged_block_in_an_empty_target_is_at_line_1() {
        assert_eq!(
            preserve("A.\n\nB.\n", "A.\n\nB2.\n", "a.\n\nb.\n", ""),
            [changed_block(1, 1, "a.")]
        );
    }

    #[test]
    fn inserted_source_block_moves_the_source_line() {
        let baseline = "A.\n\nB.\n";
        let source = "N.\nN.\n\nA.\n\nB2.\n";
        let before = "a.\n\nb.\n";
        assert_eq!(
            preserve(baseline, source, before, "n.\n\na.\n\nb2.\n"),
            Vec::<String>::new()
        );
        assert_eq!(
            preserve(baseline, source, before, "n.\n\na2.\n\nb2.\n"),
            [changed_block(3, 4, "a.")]
        );
    }

    #[test]
    fn split_changed_paragraph_gives_no_findings_for_later_blocks() {
        let baseline = "A.\n\nB.\n\nC.\n";
        let source = "A.\n\nB2.\n\nC.\n";
        let before = "a.\n\nb.\n\nc.\n";
        assert_eq!(
            preserve(baseline, source, before, "a.\n\nb2.\n\nb3.\n\nc.\n"),
            Vec::<String>::new()
        );
        assert_eq!(
            preserve(baseline, source, before, "a.\n\nb2.\n\nb3.\n\nc2.\n"),
            [changed_block(3, 5, "c.")]
        );
    }

    #[test]
    fn moved_blocks_give_no_findings() {
        let baseline = "P.\n\nQ.\n";
        let before = "p.\n\nq.\n";
        let after = "q.\n\np.\n";
        assert_eq!(
            preserve(baseline, "Q.\n\nP2.\n", before, after),
            Vec::<String>::new()
        );
        assert_eq!(
            preserve(baseline, "Q2.\n\nP.\n", before, after),
            Vec::<String>::new()
        );
    }

    #[test]
    fn equal_blocks_in_the_target_give_no_findings() {
        assert_eq!(
            preserve(
                "A.\n\n***\n\nB.\n\n***\n\nC.\n",
                "A.\n\n***\n\nB2.\n\n***\n\nC.\n",
                "a.\n\n***\n\nb.\n\n***\n\nc.\n",
                "a.\n\n***\n\nb2.\n\n***\n\n***\n\nc.\n"
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            preserve(
                "A.\n\nX.\n\nB.\n\nX.\n",
                "A.\n\nX.\n\nB2.\n\nX.\n",
                "a.\n\nx.\n\nb.\n\nx.\n",
                "a.\n\nx.\n\nx.\n\nb2.\n\nx.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn line_with_the_same_block_count_is_the_line_of_the_unchanged_block() {
        assert_eq!(
            preserve(
                "A.\n\nB.\n\nC.\n",
                "A.\n\nB2.\n\nC.\n",
                "a.\n\nb.\n\nc.\n",
                "a.\n\nb2.\n\nc2.\n"
            ),
            [changed_block(5, 5, "c.")]
        );
    }

    #[test]
    fn line_after_front_matter_of_another_length_is_the_file_line() {
        assert_eq!(
            preserve(
                "---\ntitle: Guide\n---\n\nA.\n\nB.\n",
                "---\ntitle: Manual\n---\n\nA.\n\nB2.\n",
                "---\ntitle: Руководство\n---\n\na.\n\nb.\n",
                "---\ntitle: Пособие\nsource-hash: x\n---\n\na2.\n\nb2.\n"
            ),
            [changed_block(6, 5, "a.")]
        );
    }

    #[test]
    fn other_line_ends_give_no_findings() {
        assert_eq!(
            preserve(
                "A\nline.\n\nB.\n",
                "A\nline.\n\nB2.\n",
                "a\r\nline.\r\n\r\nb.\r\n",
                "a\nline.\n\nb2.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_trailing_space_gives_a_finding() {
        assert_eq!(
            preserve("A.\n\nB.\n", "A.\n\nB2.\n", "a.\n\nb.\n", "a. \n\nb2.\n"),
            [changed_block(1, 1, "a.")]
        );
    }

    #[test]
    fn blank_lines_with_spaces_and_tabs_give_no_findings() {
        assert_eq!(
            preserve(
                "A.\n\nB.\n",
                "A.\n\nB2.\n",
                "a.\n\nb.\n",
                "a.\n  \t\nb2.\n\n\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn unchanged_caption_with_no_text_gives_no_findings() {
        assert_eq!(
            preserve(
                "Intro.\n\nTable: {#tbl-a}\n\n| A |\n|---|\n| 1 |\n\nEnd.\n",
                "Intro.\n\nTable: {#tbl-a}\n\n| A |\n|---|\n| 1 |\n\nEnd 2.\n",
                "Введение.\n\nTable: {#tbl-a}\n\n| А |\n|---|\n| 1 |\n\nКонец.\n",
                "Введение.\n\nTable: {#tbl-a}\n\n| А |\n|---|\n| 1 |\n\nКонец 2.\n"
            ),
            Vec::<String>::new()
        );
    }

    /// A glossary with a do-not-translate term and a term with a forbidden
    /// form.
    const RELEASE_GLOSSARY: &str = "\
# Mermaid CLI

:*

    Mermaid CLI

# installer

:ru-RU

    установщик
    !инсталлятор
";

    #[test]
    fn block_with_a_forbidden_form_before_the_run_is_released() {
        let baseline = "Run the installer.\n\nA.\n\nB.\n";
        let source = "Run the installer.\n\nA.\n\nB2.\n";
        let before = "Запустите инсталлятор.\n\na.\n\nb.\n";
        assert_eq!(
            preserve_with_glossary(
                RELEASE_GLOSSARY,
                baseline,
                source,
                before,
                "Запустите установщик.\n\na.\n\nb2.\n"
            ),
            Vec::<String>::new()
        );
        // The other unchanged blocks stay protected.
        assert_eq!(
            preserve_with_glossary(
                RELEASE_GLOSSARY,
                baseline,
                source,
                before,
                "Запустите установщик.\n\na2.\n\nb2.\n"
            ),
            [changed_block(3, 3, "a.")]
        );
    }

    #[test]
    fn missing_term_before_the_run_releases_each_block_with_the_term() {
        let baseline = "Use the Mermaid CLI.\n\nA.\n\nThe Mermaid CLI is mmdc.\n\nB.\n";
        let source = "Use the Mermaid CLI.\n\nA.\n\nThe Mermaid CLI is mmdc.\n\nB2.\n";
        let before = "Используйте CLI от Mermaid.\n\na.\n\nCLI от Mermaid -- это mmdc.\n\nb.\n";
        assert_eq!(
            preserve_with_glossary(
                RELEASE_GLOSSARY,
                baseline,
                source,
                before,
                "Используйте Mermaid CLI.\n\na.\n\nMermaid CLI -- это mmdc.\n\nb2.\n"
            ),
            Vec::<String>::new()
        );
        // A term that the target before the run has releases no blocks.
        assert_eq!(
            preserve_with_glossary(
                RELEASE_GLOSSARY,
                baseline,
                source,
                "Используйте Mermaid CLI.\n\na.\n\nCLI от Mermaid -- это mmdc.\n\nb.\n",
                "Используйте Mermaid CLI.\n\na.\n\nMermaid CLI -- это mmdc.\n\nb2.\n"
            ),
            [changed_block(5, 5, "CLI от Mermaid -- это mmdc.")]
        );
    }

    #[test]
    fn block_with_a_structure_finding_before_the_run_is_released() {
        assert_eq!(
            preserve(
                "Run `make`.\n\nA.\n\nB.\n",
                "Run `make`.\n\nA.\n\nB2.\n",
                "Запустите `сделать`.\n\na.\n\nb.\n",
                "Запустите `make`.\n\na.\n\nb2.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn repair_message_fences_the_block_text_of_a_finding() {
        let findings = preservation(
            "```sh\nmake\n```\n\nB.\n",
            FileText {
                path: SOURCE,
                text: "```sh\nmake\n```\n\nB2.\n",
            },
            "```sh\nmake\n```\n\nb.\n",
            FileText {
                path: TARGET,
                text: "```sh\nmake all\n```\n\nb2.\n",
            },
            &[],
        )
        .unwrap();
        assert_eq!(
            repair_message(&findings),
            "The checks found these problems:\n\n\
             1. doc/ru/a.md:1: the target block of the source block at line 1 is changed or \
             missing, but the source block did not change. Restore the block near this line \
             with its text before the run:\n\
             ````\n```sh\nmake\n```\n````\n\n\
             Fix only these problems. Do not change other text.\n"
        );
    }

    /// A finding of the glossary check: the severity, the file, the line,
    /// and the message.
    type GlossaryFinding = (Severity, String, usize, String);

    /// Runs the glossary check for the glossary text `glossary_text` and the
    /// language `ru-RU`.
    fn check_glossary(glossary_text: &str, source: &str, target: &str) -> Vec<GlossaryFinding> {
        let glossary_file =
            crate::translate::glossary::parse(Path::new("glossary.md"), glossary_text).unwrap();
        let terms =
            crate::translate::glossary::glossary_terms(source, &glossary_file, "ru-RU").unwrap();
        glossary(
            &terms,
            FileText {
                path: SOURCE,
                text: source,
            },
            FileText {
                path: TARGET,
                text: target,
            },
        )
        .unwrap()
        .into_iter()
        .map(|finding| {
            assert_eq!(finding.text, "");
            (
                finding.severity,
                finding.file,
                finding.line,
                finding.message,
            )
        })
        .collect()
    }

    /// Returns the finding for the forbidden form `form` of the term `term`.
    /// `use_text` is the end of the message.
    fn forbidden_form(line: usize, form: &str, term: &str, use_text: &str) -> GlossaryFinding {
        (
            Severity::Error,
            TARGET.to_string(),
            line,
            format!(
                "the text that starts at this line has the forbidden form `{form}` of the \
                 glossary term `{term}`. Use {use_text}."
            ),
        )
    }

    /// Returns the finding for the missing translation of the term `term`.
    fn missing_translation(line: usize, term: &str, use_text: &str) -> GlossaryFinding {
        (
            Severity::Warning,
            SOURCE.to_string(),
            line,
            format!(
                "translation of the glossary term `{term}` is missing in the target. \
                 Use {use_text}."
            ),
        )
    }

    /// Returns the finding for the missing do-not-translate term `term`.
    fn missing_term(line: usize, term: &str, use_text: &str) -> GlossaryFinding {
        (
            Severity::Error,
            SOURCE.to_string(),
            line,
            format!(
                "glossary term `{term}` is missing in the target. Do not translate the term. \
                 Use {use_text}, as written."
            ),
        )
    }

    const INCLUDE: &str = "\
# include directive | include directives
:ru

    директива включения
    директивы включения
    !инклюд
    !инклюды
";

    const INCLUDE_USE: &str = "`директива включения` or an allowed form";

    #[test]
    fn preferred_and_allowed_forms_give_no_findings() {
        for target in [
            "Директива включения вставляет файл.\n",
            "Эти директивы включения вставляют файлы.\n",
            "ДИРЕКТИВА ВКЛЮЧЕНИЯ вставляет файл.\n",
            "Директива\nвключения вставляет файл.\n",
        ] {
            assert_eq!(
                check_glossary(INCLUDE, "The include directive inserts a file.\n", target),
                Vec::<GlossaryFinding>::new(),
                "{target:?}"
            );
        }
    }

    #[test]
    fn forbidden_form_is_an_error_at_the_target_line() {
        let target = "---\ntitle: Руководство\n---\n\nТекст.\n\n\
                      Этот инклюд вставляет файл, директива включения.\n";

        assert_eq!(
            check_glossary(INCLUDE, "The include directive inserts a file.\n", target),
            [(
                Severity::Error,
                TARGET.to_string(),
                7,
                "the text that starts at this line has the forbidden form `инклюд` of the \
                 glossary term `include directive`. Use `директива включения` or an allowed \
                 form."
                    .to_string()
            )]
        );
    }

    #[test]
    fn forbidden_form_is_named_as_the_glossary_writes_it() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "The include directive.\n",
                "Инклюд вставляет файл. Директива включения.\n"
            ),
            [forbidden_form(
                1,
                "инклюд",
                "include directive",
                INCLUDE_USE
            )]
        );
    }

    #[test]
    fn forbidden_form_gives_one_finding_for_each_line() {
        let source = "The include directive.\n";

        let two_lines = check_glossary(
            INCLUDE,
            source,
            "Инклюд.\n\nИнклюд.\n\nДиректива включения.\n",
        );
        let one_segment =
            check_glossary(INCLUDE, source, "Инклюд и инклюд. Директива включения.\n");
        let one_line = check_glossary(INCLUDE, source, "Инклюд `x` инклюд. Директива включения.\n");

        assert_eq!(
            two_lines,
            [
                forbidden_form(1, "инклюд", "include directive", INCLUDE_USE),
                forbidden_form(3, "инклюд", "include directive", INCLUDE_USE),
            ]
        );
        assert_eq!(
            one_segment,
            [forbidden_form(
                1,
                "инклюд",
                "include directive",
                INCLUDE_USE
            )]
        );
        assert_eq!(
            one_line,
            [forbidden_form(
                1,
                "инклюд",
                "include directive",
                INCLUDE_USE
            )]
        );
    }

    #[test]
    fn two_forbidden_forms_in_one_segment_give_two_findings() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "The include directive.\n",
                "Инклюд и инклюды. Директива включения.\n"
            ),
            [
                forbidden_form(1, "инклюд", "include directive", INCLUDE_USE),
                forbidden_form(1, "инклюды", "include directive", INCLUDE_USE),
            ]
        );
    }

    #[test]
    fn forbidden_form_in_inline_code_or_a_link_target_gives_no_findings() {
        for target in [
            "Директива включения `инклюд`.\n",
            "Директива включения [здесь](инклюд.md).\n",
        ] {
            assert_eq!(
                check_glossary(INCLUDE, "The include directive.\n", target),
                Vec::<GlossaryFinding>::new(),
                "{target:?}"
            );
        }
    }

    #[test]
    fn forbidden_form_in_the_title_is_at_line_1() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "The include directive.\n",
                "---\ntitle: Инклюд\n---\n\nДиректива включения.\n"
            ),
            [forbidden_form(
                1,
                "инклюд",
                "include directive",
                INCLUDE_USE
            )]
        );
    }

    #[test]
    fn forbidden_form_of_a_term_that_is_not_in_the_source_gives_no_findings() {
        assert_eq!(
            check_glossary(INCLUDE, "Other text.\n", "Инклюд.\n"),
            Vec::<GlossaryFinding>::new()
        );
    }

    #[test]
    fn forbidden_form_that_is_also_in_the_source_gives_a_finding() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "The include directive is not an инклюд.\n",
                "Директива включения -- не инклюд.\n"
            ),
            [forbidden_form(
                1,
                "инклюд",
                "include directive",
                INCLUDE_USE
            )]
        );
    }

    #[test]
    fn missing_translation_is_a_warning_at_the_first_source_line() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "Intro.\n\nThe include directives insert files.\n\nThe include directive.\n",
                "Введение.\n\nВставка файлов.\n\nВставка.\n"
            ),
            [missing_translation(3, "include directive", INCLUDE_USE)]
        );
    }

    #[test]
    fn missing_term_that_is_only_in_the_source_title_is_at_line_1() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "---\ntitle: The include directive\n---\n\nText.\n",
                "---\ntitle: Заголовок\n---\n\nТекст.\n"
            ),
            [missing_translation(1, "include directive", INCLUDE_USE)]
        );
    }

    #[test]
    fn missing_do_not_translate_term_is_one_error() {
        assert_eq!(
            check_glossary(
                "# Docbake\n:*\n\n    Docbake\n",
                "Intro.\n\nDocbake builds documents.\n",
                "Введение.\n\nДокбейк собирает документы.\n"
            ),
            [missing_term(3, "Docbake", "`Docbake`")]
        );
    }

    #[test]
    fn do_not_translate_term_with_another_form_of_its_block_gives_no_findings() {
        assert_eq!(
            check_glossary(
                "# Docbake | Docbakes\n:*\n\n    Docbake\n    Docbakes\n",
                "Docbake builds documents.\n",
                "Два Docbakes собирают документы.\n"
            ),
            Vec::<GlossaryFinding>::new()
        );
    }

    #[test]
    fn do_not_translate_entry_with_a_language_block_gives_a_warning() {
        assert_eq!(
            check_glossary(
                "# Docbake\n:*\n\n    Docbake\n:ru\n\n    Докбейк\n",
                "Docbake builds documents.\n",
                "Программа собирает документы.\n"
            ),
            [missing_translation(1, "Docbake", "`Докбейк`")]
        );
    }

    #[test]
    fn entry_with_no_block_for_the_language_gives_no_findings() {
        assert_eq!(
            check_glossary(
                "# include directive\n:de\n\n    Einbindung\n    !инклюд\n",
                "The include directive.\n",
                "Инклюд.\n"
            ),
            Vec::<GlossaryFinding>::new()
        );
    }

    #[test]
    fn term_only_in_code_gives_no_findings() {
        assert_eq!(
            check_glossary(
                INCLUDE,
                "Use `include directive` here.\n",
                "Используйте `include directive` здесь.\n"
            ),
            Vec::<GlossaryFinding>::new()
        );
    }

    #[test]
    fn entries_with_a_shared_source_form_are_satisfied_by_one_translation() {
        let key = "# key\n:ru\n\n    клавиша\n\n# key\n:ru\n\n    ключ\n";
        let source = "Press the key.\n";

        let one = check_glossary(key, source, "Ключ в словаре.\n");
        let neither = check_glossary(key, source, "Нажмите Enter.\n");
        let second_form = check_glossary(
            "# keyboard key | key\n:ru\n\n    клавиша\n\n# key\n:ru\n\n    ключ\n",
            source,
            "Ключ в словаре.\n",
        );
        let do_not_translate = check_glossary(
            "# Docbake\n:*\n\n    Docbake\n\n# Docbake\n:ru\n\n    Докбейк\n",
            "Docbake builds documents.\n",
            "Докбейк собирает документы.\n",
        );

        assert_eq!(one, Vec::<GlossaryFinding>::new());
        assert_eq!(
            neither,
            [
                missing_translation(1, "key", "`клавиша`"),
                missing_translation(1, "key", "`ключ`"),
            ]
        );
        assert_eq!(second_form, Vec::<GlossaryFinding>::new());
        assert_eq!(do_not_translate, Vec::<GlossaryFinding>::new());
    }

    #[test]
    fn message_names_the_allowed_forms_only_when_the_block_has_them() {
        let source = "The table.\n";
        let target = "Текст.\n";

        let preferred = check_glossary("# table\n:ru\n\n    таблица\n", source, target);
        let allowed = check_glossary("# table\n:ru\n\n    таблица\n    таблицы\n", source, target);
        let only_forbidden = check_glossary(
            "# table\n:ru\n\n    таблица\n    !табличка\n",
            source,
            target,
        );

        assert_eq!(preferred, [missing_translation(1, "table", "`таблица`")]);
        assert_eq!(
            allowed,
            [missing_translation(
                1,
                "table",
                "`таблица` or an allowed form"
            )]
        );
        assert_eq!(
            only_forbidden,
            [missing_translation(1, "table", "`таблица`")]
        );
    }

    #[test]
    fn findings_are_in_glossary_order_with_forbidden_forms_first() {
        let got = check_glossary(
            "# table\n:ru\n\n    таблица\n    !табличка\n\n# list\n:ru\n\n    список\n    !листинг\n",
            "The list and the table.\n",
            "Листинг и табличка.\n",
        );

        assert_eq!(
            got,
            [
                forbidden_form(1, "табличка", "table", "`таблица`"),
                missing_translation(1, "table", "`таблица`"),
                forbidden_form(1, "листинг", "list", "`список`"),
                missing_translation(1, "list", "`список`"),
            ]
        );
    }

    #[test]
    fn forbidden_form_findings_are_in_line_order_in_a_grid_table() {
        let target = "\
+-------+-------+
|       | плохо |
| плохо |       |
+-------+-------+
";

        assert_eq!(
            check_glossary(
                "# term\n:ru\n\n    перевод\n    !плохо\n",
                "The term.\n",
                target
            ),
            [
                forbidden_form(2, "плохо", "term", "`перевод`"),
                forbidden_form(3, "плохо", "term", "`перевод`"),
                missing_translation(1, "term", "`перевод`"),
            ]
        );
    }

    #[test]
    fn forbidden_form_written_twice_gives_one_finding() {
        assert_eq!(
            check_glossary(
                "# term\n:ru\n\n    перевод\n    !плохо\n    !плохо\n",
                "The term.\n",
                "Плохо. Перевод.\n"
            ),
            [forbidden_form(1, "плохо", "term", "`перевод`")]
        );
    }

    #[test]
    fn forbidden_findings_are_in_form_order_then_line_order() {
        assert_eq!(
            check_glossary(
                "# term\n:ru\n\n    перевод\n    !bbb\n    !aaa\n",
                "The term.\n",
                "Перевод aaa.\n\nbbb.\n"
            ),
            [
                forbidden_form(3, "bbb", "term", "`перевод`"),
                forbidden_form(1, "aaa", "term", "`перевод`"),
            ]
        );
    }

    #[test]
    fn shared_source_forms_satisfy_only_directly_and_only_terms_of_the_source() {
        let chain = "# alpha | beta\n:ru\n\n    альфа\n\n# beta | gamma\n:ru\n\n    бета\n\n\
                     # gamma\n:ru\n\n    гамма\n";

        let only_gamma = check_glossary(chain, "Text gamma.\n", "Альфа.\n");
        let all = check_glossary(chain, "Alpha, beta, gamma.\n", "Альфа.\n");

        assert_eq!(
            only_gamma,
            [
                missing_translation(1, "beta", "`бета`"),
                missing_translation(1, "gamma", "`гамма`"),
            ]
        );
        assert_eq!(all, [missing_translation(1, "gamma", "`гамма`")]);
    }

    #[test]
    fn forbidden_form_in_the_preferred_form_gives_a_finding() {
        assert_eq!(
            check_glossary(
                "# include directive\n:ru\n\n    директива включения\n    !директива\n",
                "The include directive.\n",
                "Директива включения.\n"
            ),
            [forbidden_form(
                1,
                "директива",
                "include directive",
                "`директива включения`"
            )]
        );
    }

    #[test]
    fn invalid_target_front_matter_is_an_error() {
        let glossary_file =
            crate::translate::glossary::parse(Path::new("glossary.md"), INCLUDE).unwrap();
        let source = "The include directive.\n";
        let terms =
            crate::translate::glossary::glossary_terms(source, &glossary_file, "ru-RU").unwrap();

        let result = glossary(
            &terms,
            FileText {
                path: SOURCE,
                text: source,
            },
            FileText {
                path: TARGET,
                text: "---\ntitle: [Инклюд\n---\nДиректива включения.\n",
            },
        );

        assert!(result.is_err());
    }

    #[test]
    fn missing_translation_is_at_the_smallest_source_line_in_a_grid_table() {
        let source = "\
+-------+-------+
|       | term  |
| term  |       |
+-------+-------+
";

        assert_eq!(
            check_glossary("# term\n:ru\n\n    перевод\n", source, "Текст.\n"),
            [missing_translation(2, "term", "`перевод`")]
        );
    }
}
