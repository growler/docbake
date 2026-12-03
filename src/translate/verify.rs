//! Checks of a target file against its source file.
//!
//! The structure check compares the headings, the anchors, the code blocks,
//! the inline code, the link and image targets, the fenced divs, the tables,
//! and the captions of the two files. Each difference gives a finding. The
//! content of a code block with the language `markdown` is an example that the
//! translator translates, so the check compares only its language. The
//! linked file check finds the relative links of the source file that do not
//! resolve from the target file. The preservation check finds the target
//! blocks that a translator run changed or removed when their source blocks
//! did not change and the other checks of the target text before the run
//! need no change in them. The glossary check finds the forbidden forms of the
//! glossary terms in the target file and the terms that have no translation
//! in the target file.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::fmt;
use std::hash::Hash;
use std::path::{Component, Path, PathBuf};

use rushdown::ast::{walk, Arena, KindData, NodeRef, WalkStatus};
use rushdown::parser::AstTransformer as _;
use rushdown::text::BasicReader;
use rushdown_fenced_div::FencedDiv;
use similar::{capture_diff_slices, Algorithm, DiffTag};

use super::glossary::{matcher, searchable_text, Entry, Translations};
use crate::build::markdown_parser;
use crate::caption::{Caption, CaptionAstTransformer, CaptionKind};
use crate::diagram::{diagram_code_block_language, Diagram, DiagramType};
use crate::graph::build::split_front_matter;
use crate::graph::resolve::{automatic_id, byte_offset_to_line, resolve_base_path};
use crate::render_typst::cell_colspan;

/// The severity of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Severity {
    Error,
    Warning,
}

/// A problem that a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) severity: Severity,
    /// The path of the file as the task text shows it.
    pub(crate) file: String,
    /// The 1-based line in `file`.
    pub(crate) line: usize,
    /// The message, on one line.
    pub(crate) message: String,
    /// Text from a file for the lines after the message, or an empty string.
    pub(crate) text: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)?;
        if !self.text.is_empty() {
            write!(f, "\n{}", self.text)?;
        }
        Ok(())
    }
}

/// The path and the text of a file.
#[derive(Clone, Copy)]
pub(crate) struct FileText<'a> {
    pub(crate) path: &'a str,
    pub(crate) text: &'a str,
}

/// A code block of a file.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Code {
    /// An ordinary code block. The content has `\n` line ends.
    Block {
        language: Option<String>,
        content: String,
    },
    /// A code block that docbake renders as a diagram.
    Diagram(DiagramType),
}

/// The destination of a link or of an image, as the parser gives it.
#[derive(Debug, PartialEq, Eq, Hash)]
enum LinkTarget {
    Link(String),
    Image(String),
}

/// The key of a fenced div.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Div {
    /// The classes, in written order.
    classes: Vec<String>,
    /// The attributes other than `id` and `class`, sorted by name.
    attributes: Vec<(String, String)>,
    /// For a div with the class `include`, the link destinations in it, in
    /// document order. Else empty.
    paths: Vec<String>,
}

/// The size of a table.
#[derive(Debug, PartialEq, Eq, Hash)]
struct TableShape {
    /// The rows of the header and of the body.
    rows: usize,
    /// The largest sum of the `colspan` values of the cells of a row.
    columns: usize,
}

/// The items of a file that the structure check compares, in document
/// order, each with its 1-based line.
#[derive(Default)]
struct Items {
    /// The level of each heading.
    headings: Vec<(u8, usize)>,
    /// The `id` attribute of each node that has one.
    anchors: Vec<(String, usize)>,
    /// The automatic ID of each heading and caption with no `id`
    /// attribute.
    automatic_ids: HashSet<String>,
    code_blocks: Vec<(Code, usize)>,
    /// The normalized value of each inline code span, in line order.
    code_spans: Vec<(String, usize)>,
    /// The destination of each link and image, in line order.
    links: Vec<(LinkTarget, usize)>,
    /// The key of each fenced div.
    divs: Vec<(Div, usize)>,
    /// The shape of each table.
    tables: Vec<(TableShape, usize)>,
    /// The kind of each caption.
    captions: Vec<(CaptionKind, usize)>,
}

/// Compares the structure of `target` with the structure of `source`.
///
/// The check compares the headings, the anchors, the code blocks, the
/// inline code, the link and image targets, the fenced divs, the tables, and
/// the captions, in this order, and gives all the findings. A finding for
/// an item that only the source has is at the source line. All other
/// findings of the sequence checks are at the target line. The text of a
/// diagram code block is not compared, because the labels of a diagram can
/// be translated. Inline code and link and image targets are compared as
/// multisets: their order can change. A target anchor that is the
/// automatic ID of a source heading or caption is not compared. The
/// function reads no files.
pub(crate) fn structure(source: FileText<'_>, target: FileText<'_>) -> Vec<Finding> {
    let source_items = items(source.text);
    let target_items = items(target.text);
    let mut findings = Vec::new();
    compare(
        (source.path, &source_items.headings),
        (target.path, &target_items.headings),
        |level| format!("level {level} heading is missing in the target"),
        |level| format!("level {level} heading is not in the source"),
        |source_level, target_level, source_line| {
            vec![format!(
                "heading has level {target_level}, the source heading at line \
                 {source_line} has level {source_level}"
            )]
        },
        &mut findings,
    );
    // An anchor that keeps the automatic ID of a source heading or caption
    // is not a change (see `pin`).
    let target_anchors: Vec<(String, usize)> = target_items
        .anchors
        .into_iter()
        .filter(|(id, _)| !source_items.automatic_ids.contains(id))
        .collect();
    compare(
        (source.path, &source_items.anchors),
        (target.path, &target_anchors),
        |id| format!("anchor {{#{id}}} is missing in the target"),
        |id| format!("anchor {{#{id}}} is not in the source"),
        |source_id, target_id, source_line| {
            vec![format!(
                "anchor is {{#{target_id}}}, the source anchor at line {source_line} \
                 is {{#{source_id}}}"
            )]
        },
        &mut findings,
    );
    compare(
        (source.path, &source_items.code_blocks),
        (target.path, &target_items.code_blocks),
        |code| format!("{} is missing in the target", code_name(code)),
        |code| format!("{} is not in the source", code_name(code)),
        changed_code,
        &mut findings,
    );
    compare_counts(
        (source.path, &source_items.code_spans),
        (target.path, &target_items.code_spans),
        |value| format!("inline code {}", quote(value)),
        &mut findings,
    );
    compare_counts(
        (source.path, &source_items.links),
        (target.path, &target_items.links),
        |link| match link {
            LinkTarget::Link(destination) => format!("link target {}", quote(destination)),
            LinkTarget::Image(destination) => format!("image target {}", quote(destination)),
        },
        &mut findings,
    );
    compare(
        (source.path, &source_items.divs),
        (target.path, &target_items.divs),
        |div| format!("fenced div {} is missing in the target", div_name(div)),
        |div| format!("fenced div {} is not in the source", div_name(div)),
        |source_div, target_div, source_line| {
            vec![format!(
                "fenced div is {}, the source fenced div at line {source_line} is {}",
                div_name(target_div),
                div_name(source_div)
            )]
        },
        &mut findings,
    );
    compare(
        (source.path, &source_items.tables),
        (target.path, &target_items.tables),
        |_| "table is missing in the target".to_string(),
        |_| "table is not in the source".to_string(),
        changed_table,
        &mut findings,
    );
    compare(
        (source.path, &source_items.captions),
        (target.path, &target_items.captions),
        |kind| {
            format!(
                "{} caption is missing in the target. Keep the caption prefix {} \
                 unchanged; do not translate it.",
                caption_word(*kind),
                quote(caption_prefix(*kind))
            )
        },
        |kind| format!("{} caption is not in the source", caption_word(*kind)),
        |source_kind, target_kind, source_line| {
            vec![format!(
                "caption is a {} caption, the source caption at line {source_line} is a {} \
                 caption. Keep the caption prefix {} unchanged.",
                caption_word(*target_kind),
                caption_word(*source_kind),
                quote(caption_prefix(*source_kind))
            )]
        },
        &mut findings,
    );
    findings
}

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

/// Returns an error finding.
fn error(file: &str, line: usize, message: String) -> Finding {
    Finding {
        severity: Severity::Error,
        file: file.to_string(),
        line,
        message,
        text: String::new(),
    }
}

/// Returns a warning finding.
fn warning(file: &str, line: usize, message: String) -> Finding {
    Finding {
        severity: Severity::Warning,
        ..error(file, line, message)
    }
}

/// Parses `text` as the Markdown of one file and runs the caption
/// transform.
///
/// An empty line replaces each front matter line, so that the lines of the
/// parsed text are the lines of the file. The function does not expand
/// includes and does not read files. Returns the parsed text, the arena,
/// and the document node.
pub(super) fn parse(text: &str) -> (String, Arena, NodeRef) {
    let (front_matter, body) = split_front_matter(text);
    let source = match front_matter {
        Some(front_matter) => "\n".repeat(front_matter.matches('\n').count()) + body,
        None => text.to_string(),
    };
    let (mut arena, doc_ref) =
        markdown_parser().parse(&source, rushdown::parser::ParseOptions::default());
    let mut reader = BasicReader::new(&source);
    let mut ctx = rushdown::parser::Context::new();
    CaptionAstTransformer::quiet().transform(&mut arena, doc_ref, &mut reader, &mut ctx);
    (source, arena, doc_ref)
}

/// Returns the items of the Markdown file `text`.
fn items(text: &str) -> Items {
    let (source, arena, doc_ref) = parse(text);
    let mut items = Items::default();
    walk(
        &arena,
        doc_ref,
        &mut |arena: &Arena, node_ref: NodeRef, entering: bool| -> Result<WalkStatus, Infallible> {
            if !entering {
                return Ok(WalkStatus::Continue);
            }
            let line = || node_line(arena, node_ref, &source);
            let node = &arena[node_ref];
            if let Some(id) = node.attributes().get("id") {
                items.anchors.push((id.str(&source).into_owned(), line()));
            } else if let Some(id) = automatic_id(arena, node_ref, &source) {
                items.automatic_ids.insert(id);
            }
            match node.kind_data() {
                KindData::Heading(heading) => items.headings.push((heading.level(), line())),
                KindData::CodeBlock(code_block) => {
                    let language = code_block
                        .language(&source)
                        .as_option()
                        .map(|language| language.str(&source).into_owned());
                    let content = code_block
                        .value()
                        .iter(&source)
                        .collect::<String>()
                        .replace("\r\n", "\n");
                    items
                        .code_blocks
                        .push((Code::Block { language, content }, line()));
                }
                KindData::CodeSpan(code_span) => {
                    let value = code_span.value().value(&source).replace('\r', "");
                    items.code_spans.push((value, line()));
                }
                KindData::Link(link) => {
                    let destination = link.destination().str(&source).into_owned();
                    items.links.push((LinkTarget::Link(destination), line()));
                }
                KindData::Image(image) => {
                    let destination = image.destination().str(&source).into_owned();
                    items.links.push((LinkTarget::Image(destination), line()));
                }
                KindData::Table(_) => {
                    items
                        .tables
                        .push((table_shape(arena, node_ref, &source), line()));
                }
                _ if rushdown::matches_extension_kind!(arena, node_ref, Diagram) => {
                    let diagram = rushdown::as_extension_data!(arena, node_ref, Diagram);
                    items
                        .code_blocks
                        .push((Code::Diagram(diagram.diagram_type()), line()));
                }
                _ if rushdown::matches_extension_kind!(arena, node_ref, FencedDiv) => {
                    items.divs.push((div_key(arena, node_ref, &source), line()));
                }
                _ if rushdown::matches_extension_kind!(arena, node_ref, Caption) => {
                    let caption = rushdown::as_extension_data!(arena, node_ref, Caption);
                    items.captions.push((caption.kind(), line()));
                }
                _ => {}
            }
            Ok(WalkStatus::Continue)
        },
    )
    // The callback gives no error, and each node is in the arena.
    .expect("walk failed");
    // The caption transform puts a caption before the block that it captions.
    items.code_spans.sort_by_key(|(_, line)| *line);
    items.links.sort_by_key(|(_, line)| *line);
    items
}

/// Returns the key of the fenced div `node_ref`.
fn div_key(arena: &Arena, node_ref: NodeRef, source: &str) -> Div {
    let node = &arena[node_ref];
    let classes: Vec<String> = node
        .attributes()
        .get("class")
        .map(|value| {
            value
                .str(source)
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut attributes: Vec<(String, String)> = node
        .attributes()
        .iter()
        .filter(|(name, _)| *name != "id" && *name != "class")
        .map(|(name, value)| (name.to_string(), value.str(source).into_owned()))
        .collect();
    attributes.sort();
    let mut paths = Vec::new();
    if classes.iter().any(|class| class == "include") {
        push_link_destinations(arena, node_ref, source, &mut paths);
    }
    Div {
        classes,
        attributes,
        paths,
    }
}

/// Adds the destination of each link under `node_ref` to `destinations`,
/// in document order.
fn push_link_destinations(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
    destinations: &mut Vec<String>,
) {
    for child in arena[node_ref].children(arena) {
        if let KindData::Link(link) = arena[child].kind_data() {
            destinations.push(link.destination().str(source).into_owned());
        }
        push_link_destinations(arena, child, source, destinations);
    }
}

/// Returns the shape of the table `node_ref`.
fn table_shape(arena: &Arena, node_ref: NodeRef, source: &str) -> TableShape {
    let mut rows = 0;
    let mut columns = 0;
    for part in arena[node_ref].children(arena) {
        if !matches!(
            arena[part].kind_data(),
            KindData::TableHeader(_) | KindData::TableBody(_)
        ) {
            continue;
        }
        for row in arena[part].children(arena) {
            if !matches!(arena[row].kind_data(), KindData::TableRow(_)) {
                continue;
            }
            rows += 1;
            let width: usize = arena[row]
                .children(arena)
                .map(|cell| cell_colspan(arena, source, cell))
                .sum();
            columns = columns.max(width);
        }
    }
    TableShape { rows, columns }
}

/// Returns the 1-based line of `node_ref`: the line of its position, else
/// the line of the first node under it that has a position, else 1.
///
/// A caption node has no position. For a caption with no text, the first
/// node with a position is in the captioned block, so the line is the line
/// of that block.
pub(super) fn node_line(arena: &Arena, node_ref: NodeRef, source: &str) -> usize {
    first_position(arena, node_ref).map_or(1, |position| byte_offset_to_line(source, position))
}

/// Returns the position of `node_ref`, else the position of the first node
/// under it, in document order, that has a position.
fn first_position(arena: &Arena, node_ref: NodeRef) -> Option<usize> {
    arena[node_ref].pos().or_else(|| {
        arena[node_ref]
            .children(arena)
            .find_map(|child| first_position(arena, child))
    })
}

/// Compares the keys of the source items with the keys of the target
/// items, in order, and adds a finding for each difference.
///
/// `source` and `target` are a path and the items of that file, each with
/// its line. An item that only the source has gives the `missing` message
/// at the source line. An item that only the target has gives the `extra`
/// message at the target line. A source item that the target changes gives
/// the `changed` messages at the target line. The third argument of
/// `changed` is the source line.
fn compare<K: Eq + Hash>(
    source: (&str, &[(K, usize)]),
    target: (&str, &[(K, usize)]),
    missing: impl Fn(&K) -> String,
    extra: impl Fn(&K) -> String,
    changed: impl Fn(&K, &K, usize) -> Vec<String>,
    findings: &mut Vec<Finding>,
) {
    let (source_path, source_items) = source;
    let (target_path, target_items) = target;
    let source_keys: Vec<&K> = source_items.iter().map(|(key, _)| key).collect();
    let target_keys: Vec<&K> = target_items.iter().map(|(key, _)| key).collect();
    for op in capture_diff_slices(Algorithm::Myers, &source_keys, &target_keys) {
        let (tag, old, new) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        let pairs = old.len().min(new.len());
        let old = &source_items[old];
        let new = &target_items[new];
        for ((source_key, source_line), (target_key, target_line)) in old.iter().zip(new) {
            for message in changed(source_key, target_key, *source_line) {
                findings.push(error(target_path, *target_line, message));
            }
        }
        for (key, line) in &old[pairs..] {
            findings.push(error(source_path, *line, missing(key)));
        }
        for (key, line) in &new[pairs..] {
            findings.push(error(target_path, *line, extra(key)));
        }
    }
}

/// Returns the name of a code block for a message.
fn code_name(code: &Code) -> String {
    match code {
        Code::Block { .. } => "code block".to_string(),
        Code::Diagram(diagram_type) => {
            format!(
                "diagram code block ({})",
                quote(diagram_language(*diagram_type))
            )
        }
    }
}

/// Returns the code block language of a diagram type.
fn diagram_language(diagram_type: DiagramType) -> &'static str {
    diagram_code_block_language(diagram_type)
        .expect("the parser makes a diagram only from a code block language")
}

/// The code block language of a Markdown example. The translator translates
/// the content of such a code block.
const MARKDOWN_LANGUAGE: &str = "markdown";

/// Returns the messages for a source code block that the target changes.
fn changed_code(source: &Code, target: &Code, source_line: usize) -> Vec<String> {
    match (source, target) {
        (Code::Block { .. }, Code::Diagram(_)) => vec![format!(
            "code block is a {}, the source code block at line {source_line} is an \
             ordinary code block",
            code_name(target)
        )],
        (Code::Diagram(_), Code::Block { .. }) => vec![format!(
            "code block is an ordinary code block, the source code block at line \
             {source_line} is a {}",
            code_name(source)
        )],
        (Code::Diagram(source_type), Code::Diagram(target_type)) => vec![format!(
            "diagram code block {}, the source diagram code block at line {source_line} {}",
            has_language(Some(diagram_language(*target_type))),
            has_language(Some(diagram_language(*source_type)))
        )],
        (
            Code::Block {
                language: source_language,
                content: source_content,
            },
            Code::Block {
                language: target_language,
                content: target_content,
            },
        ) => {
            let mut messages = Vec::new();
            if source_language != target_language {
                messages.push(format!(
                    "code block {}, the source code block at line {source_line} {}",
                    has_language(target_language.as_deref()),
                    has_language(source_language.as_deref())
                ));
            }
            if source_language.as_deref() != Some(MARKDOWN_LANGUAGE)
                && source_content != target_content
            {
                messages.push(format!(
                    "code block is different from the source code block at line \
                     {source_line}; the first different line is line {} of the block",
                    first_different_line(source_content, target_content)
                ));
            }
            messages
        }
    }
}

/// Returns the phrase that gives the language of a code block in a message.
fn has_language(language: Option<&str>) -> String {
    language.map_or_else(
        || "has no language".to_string(),
        |language| format!("has the language {}", quote(language)),
    )
}

/// Returns the 1-based number of the first line that is different in `a`
/// and `b`. When the lines of one text are the start of the lines of the
/// other text, the result is the line count of the shorter text plus 1.
fn first_different_line(a: &str, b: &str) -> usize {
    a.split_inclusive('\n')
        .zip(b.split_inclusive('\n'))
        .take_while(|(a_line, b_line)| a_line == b_line)
        .count()
        + 1
}

/// Compares the keys of `source` and `target` as multisets and adds a
/// finding for each key with a different count.
///
/// `source` and `target` are a path and the keys of that file, each with
/// its line, in line order. `label` gives the name of a key for the
/// message. The finding is in the file that has the key more times, at the
/// line of the first occurrence that the other file does not have. The
/// findings in the source file come first, then the findings in the target
/// file, each in line order.
fn compare_counts<K: Eq + Hash>(
    source: (&str, &[(K, usize)]),
    target: (&str, &[(K, usize)]),
    label: impl Fn(&K) -> String,
    findings: &mut Vec<Finding>,
) {
    fn counts<K: Eq + Hash>(keys: &[(K, usize)]) -> HashMap<&K, usize> {
        let mut counts = HashMap::new();
        for (key, _) in keys {
            *counts.entry(key).or_default() += 1;
        }
        counts
    }
    let source_counts = counts(source.1);
    let target_counts = counts(target.1);
    let count = |counts: &HashMap<&K, usize>, key: &K| -> usize {
        counts.get(key).copied().unwrap_or_default()
    };
    for ((path, keys), other_counts) in [(source, &target_counts), (target, &source_counts)] {
        let mut occurrences: HashMap<&K, usize> = HashMap::new();
        for (key, line) in keys {
            let occurrence = occurrences.entry(key).or_default();
            *occurrence += 1;
            if *occurrence == count(other_counts, key) + 1 {
                findings.push(error(
                    path,
                    *line,
                    format!(
                        "{}: {} in the source, {} in the target",
                        label(key),
                        count(&source_counts, key),
                        count(&target_counts, key)
                    ),
                ));
            }
        }
    }
}

/// Returns the name of a fenced div for a message: the opening fence with
/// the classes and the attributes, and the paths of an include div.
///
/// An attribute value that contains `"` is in single quotes. All other
/// values are in double quotes. The function does not escape quotes in a
/// value.
fn div_name(div: &Div) -> String {
    let mut parts: Vec<String> = div
        .classes
        .iter()
        .map(|class| format!(".{class}"))
        .collect();
    parts.extend(div.attributes.iter().map(|(name, value)| {
        if value.contains('"') {
            format!("{name}='{value}'")
        } else {
            format!("{name}=\"{value}\"")
        }
    }));
    let fence = if parts.is_empty() {
        ":::".to_string()
    } else {
        format!(":::{{{}}}", parts.join(" "))
    };
    let paths: Vec<String> = div.paths.iter().map(|path| quote(path)).collect();
    match paths.len() {
        0 => quote(&fence),
        1 => format!("{} with the path {}", quote(&fence), paths[0]),
        _ => format!("{} with the paths {}", quote(&fence), paths.join(", ")),
    }
}

/// Returns the messages for a source table that the target changes.
fn changed_table(source: &TableShape, target: &TableShape, source_line: usize) -> Vec<String> {
    let mut messages = Vec::new();
    if source.rows != target.rows {
        messages.push(format!(
            "table has {}, the source table at line {source_line} has {}",
            count_of(target.rows, "row"),
            count_of(source.rows, "row")
        ));
    }
    if source.columns != target.columns {
        messages.push(format!(
            "table has {}, the source table at line {source_line} has {}",
            count_of(target.columns, "column"),
            count_of(source.columns, "column")
        ));
    }
    messages
}

/// Returns `count` and `noun`, with the plural form of `noun` for a count
/// other than 1.
fn count_of(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Returns the word for a caption kind in a message.
fn caption_word(kind: CaptionKind) -> &'static str {
    match kind {
        CaptionKind::Table => "table",
        CaptionKind::Figure => "figure",
        CaptionKind::Listing => "listing",
    }
}

/// Returns the prefix of a caption kind.
fn caption_prefix(kind: CaptionKind) -> &'static str {
    match kind {
        CaptionKind::Table => "Table:",
        CaptionKind::Figure => "Figure:",
        CaptionKind::Listing => "Listing:",
    }
}

/// Returns `value` as inline code. The backtick run around the value is one
/// longer than the longest backtick run in it. When `value` starts or ends
/// with a backtick, a space separates it from the run.
fn quote(value: &str) -> String {
    let longest = value
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let run = "`".repeat(longest + 1);
    let space = if value.starts_with('`') || value.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{run}{space}{value}{space}{run}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translate::task::repair_message;

    const SOURCE: &str = "doc/en/a.md";
    const TARGET: &str = "doc/ru/a.md";

    fn check(source: &str, target: &str) -> Vec<String> {
        structure(
            FileText {
                path: SOURCE,
                text: source,
            },
            FileText {
                path: TARGET,
                text: target,
            },
        )
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    const FULL_SOURCE: &str = "\
---
title: Guide
lang: en
---
# Guide {#guide}

:::include
# [Intro](intro.md)
:::

Setup
-----

See [the setup](#setup){#setup-link} and [a span]{#span}.

::: {#note-div}
Text in a div.
:::

| A | B |
|---|---|
| 1 | 2 |

Table: Results {#tbl}

Listing: Main program

```rust {#lst-main}
fn main() {}
```

Figure: Flow

```mermaid
graph TD
  A[Start] --> B[End]
```

```mermaid {.as-code}
graph TD
  A --> B
```

    indented code

Use `cargo build` and then `cargo test --all-targets
--release`.

- Item

  ```sh
  make
  ```

![Screenshot](images/shot.png \"Main window\")

Read the [manual][man] and visit www.example.com.

[man]: https://example.com/manual

::: {.warning if-format=\"confluence\"}
Be careful.
:::

+------+------+
| Port | Use  |
+======+======+
| 80          |
+------+------+
| 443  | TLS  |
+------+------+

Table: Ports

Text before the table.

-----------------
Name       Value
---------- ------
one        two
lines

x          y
-----------------
";

    const FULL_TARGET: &str = "\
---
title: Руководство
---
# Руководство {#guide}

:::include
# [Введение](intro.md)
:::

Настройка
---------

См. [настройку](#setup){#setup-link} и [фрагмент]{#span}.

::: {#note-div}
Текст в блоке.
:::

| А | Б |
|---|---|
| 1 | 2 |

Table: Результаты {#tbl}

Listing: Главная программа

```rust {#lst-main}
fn main() {}
```

Figure: Поток

```mermaid
graph TD
  A[Начало] --> B[Конец]
```

```mermaid {.as-code}
graph TD
  A --> B
```

    indented code

Выполните `cargo test --all-targets --release`, а затем
`cargo build`.

-   Пункт

    ```sh
    make
    ```

![Снимок экрана](images/shot.png \"Главное окно\")

Прочитайте [руководство][рук] и посетите www.example.com.

[рук]: https://example.com/manual

::: {.warning if-format=\"confluence\"}
Будьте внимательны.
:::

+------+-------+
| Порт | Цель  |
+======+=======+
| 80           |
+------+-------+
| 443  | TLS   |
+------+-------+

Table: Порты

Текст перед таблицей.

-----------------
Имя        Знач.
---------- ------
один       два
строки

x          y
-----------------
";

    #[test]
    fn same_structure_gives_no_findings() {
        let source_items = items(FULL_SOURCE);
        assert!(!source_items.headings.is_empty());
        assert!(!source_items.anchors.is_empty());
        assert!(!source_items.code_blocks.is_empty());
        assert!(!source_items.code_spans.is_empty());
        assert_eq!(
            source_items
                .links
                .iter()
                .map(|(link, _)| link)
                .collect::<Vec<_>>(),
            [
                &LinkTarget::Link("intro.md".to_string()),
                &LinkTarget::Link("#setup".to_string()),
                &LinkTarget::Image("images/shot.png".to_string()),
                &LinkTarget::Link("https://example.com/manual".to_string()),
                &LinkTarget::Link("http://www.example.com".to_string()),
            ]
        );
        assert_eq!(
            source_items
                .divs
                .iter()
                .map(|(div, _)| div_name(div))
                .collect::<Vec<_>>(),
            [
                "`:::{.include}` with the path `intro.md`",
                "`:::`",
                "`:::{.warning if-format=\"confluence\"}`",
            ]
        );
        assert_eq!(
            source_items
                .tables
                .iter()
                .map(|(table, _)| (table.rows, table.columns))
                .collect::<Vec<_>>(),
            [(2, 2), (3, 2), (3, 2)]
        );
        assert_eq!(
            source_items
                .captions
                .iter()
                .map(|(kind, _)| *kind)
                .collect::<Vec<_>>(),
            [
                CaptionKind::Table,
                CaptionKind::Listing,
                CaptionKind::Figure,
                CaptionKind::Table,
            ]
        );
        assert_eq!(check(FULL_SOURCE, FULL_TARGET), Vec::<String>::new());
    }

    #[test]
    fn missing_heading_is_at_the_source_line() {
        assert_eq!(
            check("# A\n\n## B\n\n### C\n", "# A\n\n### C\n"),
            ["doc/en/a.md:3: level 2 heading is missing in the target"]
        );
    }

    #[test]
    fn extra_heading_is_at_the_target_line() {
        assert_eq!(
            check("# A\n", "# A\n\n## B\n"),
            ["doc/ru/a.md:3: level 2 heading is not in the source"]
        );
    }

    #[test]
    fn changed_heading_level_is_at_the_target_line() {
        assert_eq!(
            check("# A\n\n## B\n", "# A\n\n### B\n"),
            ["doc/ru/a.md:3: heading has level 3, the source heading at line 3 has level 2"]
        );
    }

    #[test]
    fn line_after_front_matter_is_the_file_line() {
        assert_eq!(
            check(
                "---\ntitle: A\n---\n# A\n",
                "---\ntitle: A\nlang: ru\n---\n# A\n\n## B\n"
            ),
            ["doc/ru/a.md:7: level 2 heading is not in the source"]
        );
    }

    #[test]
    fn translated_anchor_is_a_changed_anchor() {
        assert_eq!(
            check("# Setup {#setup}\n", "# Настройка {#nastroika}\n"),
            ["doc/ru/a.md:1: anchor is {#nastroika}, the source anchor at line 1 is {#setup}"]
        );
    }

    #[test]
    fn anchor_with_the_automatic_id_of_the_source_heading_or_caption_is_not_a_change() {
        let source = "# Setup\n\nTable: Ports\n\n| a |\n| - |\n| 1 |\n";
        assert!(check(
            source,
            "# Настройка {#setup}\n\nTable: Порты {#ports}\n\n| a |\n| - |\n| 1 |\n"
        )
        .is_empty());
        assert_eq!(
            check(
                source,
                "# Настройка {#other}\n\nTable: Порты\n\n| a |\n| - |\n| 1 |\n"
            ),
            ["doc/ru/a.md:1: anchor {#other} is not in the source"]
        );
    }

    #[test]
    fn swapped_anchors_give_findings() {
        assert_eq!(
            check("# A {#a}\n\n# B {#b}\n", "# A {#b}\n\n# B {#a}\n"),
            [
                "doc/ru/a.md:1: anchor {#b} is not in the source",
                "doc/en/a.md:3: anchor {#b} is missing in the target",
            ]
        );
    }

    #[test]
    fn missing_caption_anchor_gives_a_finding() {
        assert_eq!(
            check(
                "| A |\n|---|\n| 1 |\n\nTable: Results {#tbl}\n",
                "| А |\n|---|\n| 1 |\n\nTable: Результаты\n"
            ),
            ["doc/en/a.md:5: anchor {#tbl} is missing in the target"]
        );
    }

    #[test]
    fn anchor_of_a_caption_with_no_text_is_at_the_line_of_the_table() {
        assert_eq!(
            check(
                "| A |\n|---|\n| 1 |\n\nTable: {#tbl}\n",
                "| А |\n|---|\n| 1 |\n\nTable: R\n"
            ),
            ["doc/en/a.md:1: anchor {#tbl} is missing in the target"]
        );
    }

    #[test]
    fn anchors_of_all_node_kinds_are_compared() {
        let source = "\
# A {#heading}

See [a](#a){#link} and [b]{#span}.

::: {.box #div}
Text.
:::

```sh {#code}
make
```

```mermaid {#diagram}
graph TD
```
";
        let target = "\
# A

See [a](#a) and [b].

::: {.box}
Text.
:::

```sh
make
```

```mermaid
graph TD
```
";
        assert_eq!(
            check(source, target),
            [
                "doc/en/a.md:1: anchor {#heading} is missing in the target",
                "doc/en/a.md:3: anchor {#link} is missing in the target",
                "doc/en/a.md:3: anchor {#span} is missing in the target",
                "doc/en/a.md:5: anchor {#div} is missing in the target",
                "doc/en/a.md:9: anchor {#code} is missing in the target",
                "doc/en/a.md:13: anchor {#diagram} is missing in the target",
            ]
        );
    }

    #[test]
    fn changed_code_block_content_gives_the_first_different_line() {
        assert_eq!(
            check(
                "```sh\nmake\nmake install\nmake test\n```\n",
                "```sh\nmake\nmake check\nmake test\n```\n"
            ),
            [
                "doc/ru/a.md:1: code block is different from the source code block at line 1; \
                 the first different line is line 2 of the block"
            ]
        );
    }

    #[test]
    fn code_block_that_is_the_start_of_the_other_gives_the_line_after_it() {
        assert_eq!(
            check(
                "Text.\n\n```sh\nmake\nmake install\n```\n",
                "Текст.\n\n```sh\nmake\n```\n"
            ),
            [
                "doc/ru/a.md:3: code block is different from the source code block at line 3; \
                 the first different line is line 2 of the block"
            ]
        );
    }

    #[test]
    fn changed_language_and_content_give_two_findings() {
        assert_eq!(
            check("```sh\nmake\n```\n", "```bash\nmake all\n```\n"),
            [
                "doc/ru/a.md:1: code block has the language `bash`, the source code block at \
                 line 1 has the language `sh`",
                "doc/ru/a.md:1: code block is different from the source code block at line 1; \
                 the first different line is line 1 of the block",
            ]
        );
    }

    #[test]
    fn missing_language_in_the_target_is_no_language() {
        assert_eq!(
            check("```sh\nmake\n```\n", "```\nmake\n```\n"),
            [
                "doc/ru/a.md:1: code block has no language, the source code block at line 1 \
                 has the language `sh`"
            ]
        );
    }

    #[test]
    fn missing_language_in_the_source_is_no_language() {
        assert_eq!(
            check("```\nmake\n```\n", "```sh\nmake\n```\n"),
            [
                "doc/ru/a.md:1: code block has the language `sh`, the source code block at \
                 line 1 has no language"
            ]
        );
    }

    #[test]
    fn translated_diagram_labels_give_no_findings() {
        assert_eq!(
            check(
                "```mermaid\ngraph TD\n  A[Start] --> B[End]\n```\n",
                "```mermaid\ngraph TD\n  A[Начало] --> B[Конец]\n```\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn translated_markdown_code_block_gives_no_findings() {
        assert_eq!(
            check(
                "~~~markdown\n# Welcome\n\nRead the `guide`.\n~~~\n",
                "~~~markdown\n# Добро пожаловать\n\nПрочитайте `guide`.\n~~~\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_markdown_code_block_language_gives_a_finding() {
        assert_eq!(
            check("~~~markdown\nText.\n~~~\n", "~~~text\nТекст.\n~~~\n"),
            [
                "doc/ru/a.md:1: code block has the language `text`, the source code block at \
                 line 1 has the language `markdown`"
            ]
        );
    }

    #[test]
    fn changed_diagram_language_gives_a_finding() {
        assert_eq!(
            check("```mermaid\ngraph TD\n```\n", "```d2\na -> b\n```\n"),
            [
                "doc/ru/a.md:1: diagram code block has the language `d2`, the source diagram \
                 code block at line 1 has the language `mermaid`"
            ]
        );
    }

    #[test]
    fn removed_as_code_class_gives_a_finding() {
        assert_eq!(
            check(
                "```mermaid {.as-code}\ngraph TD\n```\n",
                "```mermaid\ngraph TD\n```\n"
            ),
            [
                "doc/ru/a.md:1: code block is a diagram code block (`mermaid`), the source code \
                 block at line 1 is an ordinary code block"
            ]
        );
    }

    #[test]
    fn added_as_code_class_gives_a_finding() {
        assert_eq!(
            check(
                "```mermaid\ngraph TD\n```\n",
                "```mermaid {.as-code}\ngraph TD\n```\n"
            ),
            [
                "doc/ru/a.md:1: code block is an ordinary code block, the source code block at \
                 line 1 is a diagram code block (`mermaid`)"
            ]
        );
    }

    const TWO_BLOCKS: &str = "Text.\n\n```sh\nmake\n```\n\n```mermaid\ngraph TD\n```\n";

    #[test]
    fn missing_code_blocks_are_at_the_source_lines() {
        assert_eq!(
            check(TWO_BLOCKS, "Текст.\n"),
            [
                "doc/en/a.md:3: code block is missing in the target",
                "doc/en/a.md:7: diagram code block (`mermaid`) is missing in the target",
            ]
        );
    }

    #[test]
    fn extra_code_blocks_are_at_the_target_lines() {
        assert_eq!(
            check("Text.\n", TWO_BLOCKS),
            [
                "doc/ru/a.md:3: code block is not in the source",
                "doc/ru/a.md:7: diagram code block (`mermaid`) is not in the source",
            ]
        );
    }

    #[test]
    fn changed_indented_code_block_gives_a_finding() {
        assert_eq!(
            check("Text.\n\n    a\n    b\n", "Текст.\n\n    a\n    c\n"),
            [
                "doc/ru/a.md:3: code block is different from the source code block at line 3; \
                 the first different line is line 2 of the block"
            ]
        );
    }

    #[test]
    fn crlf_line_ends_give_no_findings() {
        assert_eq!(
            check(
                "```sh\r\nmake\r\n```\r\n\r\nRun `make\r\ninstall`.\r\n",
                "```sh\nmake\n```\n\nВыполните `make install`.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_trailing_space_in_a_code_block_gives_a_finding() {
        assert_eq!(
            check("```sh\nmake \n```\n", "```sh\nmake\n```\n"),
            [
                "doc/ru/a.md:1: code block is different from the source code block at line 1; \
                 the first different line is line 1 of the block"
            ]
        );
    }

    #[test]
    fn inline_code_in_another_order_gives_no_findings() {
        assert_eq!(
            check("Use `a` and `b`.\n", "Используйте `b` и `a`.\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_inline_code_gives_a_source_and_a_target_finding() {
        assert_eq!(
            check("Text.\n\nRun `make`.\n", "Выполните `make all`.\n"),
            [
                "doc/en/a.md:3: inline code `make`: 1 in the source, 0 in the target",
                "doc/ru/a.md:1: inline code `make all`: 0 in the source, 1 in the target",
            ]
        );
    }

    #[test]
    fn inline_code_count_difference_is_at_the_first_extra_occurrence() {
        assert_eq!(
            check("`a`\n\n`a`\n\n`a`\n", "`a`\n"),
            ["doc/en/a.md:3: inline code `a`: 3 in the source, 1 in the target"]
        );
    }

    #[test]
    fn inline_code_findings_are_in_line_order_with_a_caption_after_a_table() {
        assert_eq!(
            check(
                "| `a` |\n|---|\n| 1 |\n\nTable: Use `b`\n",
                "| `c` |\n|---|\n| 1 |\n\nTable: Use `d`\n"
            ),
            [
                "doc/en/a.md:1: inline code `a`: 1 in the source, 0 in the target",
                "doc/en/a.md:5: inline code `b`: 1 in the source, 0 in the target",
                "doc/ru/a.md:1: inline code `c`: 0 in the source, 1 in the target",
                "doc/ru/a.md:5: inline code `d`: 0 in the source, 1 in the target",
            ]
        );
    }

    #[test]
    fn inline_code_with_backticks_has_a_longer_run() {
        assert_eq!(
            check("Use ``a`b`` and `` `c ``.\n", "Текст.\n"),
            [
                "doc/en/a.md:1: inline code ``a`b``: 1 in the source, 0 in the target",
                "doc/en/a.md:1: inline code `` `c ``: 1 in the source, 0 in the target",
            ]
        );
    }

    #[test]
    fn link_targets_in_another_order_give_no_findings() {
        assert_eq!(
            check(
                "See [a](a.png) and ![b](b.png).\n",
                "См. ![б](b.png) и [а](a.png).\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_link_target_gives_a_source_and_a_target_finding() {
        assert_eq!(
            check(
                "Text.\n\nSee [the guide](guide.html).\n",
                "См. [руководство](guide-ru.html).\n"
            ),
            [
                "doc/en/a.md:3: link target `guide.html`: 1 in the source, 0 in the target",
                "doc/ru/a.md:1: link target `guide-ru.html`: 0 in the source, 1 in the target",
            ]
        );
    }

    #[test]
    fn link_target_count_difference_is_at_the_first_extra_occurrence() {
        assert_eq!(
            check("[a](a.png)\n\n[b](a.png)\n\n[c](a.png)\n", "[а](a.png)\n"),
            ["doc/en/a.md:3: link target `a.png`: 3 in the source, 1 in the target"]
        );
    }

    #[test]
    fn link_findings_are_in_line_order_with_a_caption_after_a_table() {
        assert_eq!(
            check(
                "| [a](a.png) |\n|---|\n| 1 |\n\nTable: See [b](b.png)\n",
                "| [в](c.png) |\n|---|\n| 1 |\n\nTable: См. [г](d.png)\n"
            ),
            [
                "doc/en/a.md:1: link target `a.png`: 1 in the source, 0 in the target",
                "doc/en/a.md:5: link target `b.png`: 1 in the source, 0 in the target",
                "doc/ru/a.md:1: link target `c.png`: 0 in the source, 1 in the target",
                "doc/ru/a.md:5: link target `d.png`: 0 in the source, 1 in the target",
            ]
        );
    }

    #[test]
    fn link_changed_to_an_image_gives_two_findings() {
        assert_eq!(
            check("See [a](a.png).\n", "См. ![а](a.png).\n"),
            [
                "doc/en/a.md:1: link target `a.png`: 1 in the source, 0 in the target",
                "doc/ru/a.md:1: image target `a.png`: 0 in the source, 1 in the target",
            ]
        );
    }

    #[test]
    fn bare_url_changed_to_an_autolink_gives_no_findings() {
        assert_eq!(
            check(
                "See https://example.com/a and www.example.com.\n",
                "См. <https://example.com/a> и <http://www.example.com>.\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn bare_url_in_guillemets_is_missing_in_the_target() {
        assert_eq!(
            check(
                "See https://example.com/a.\n",
                "См. «https://example.com/a».\n"
            ),
            [
                "doc/en/a.md:1: link target `https://example.com/a`: 1 in the source, 0 in \
                 the target"
            ]
        );
    }

    #[test]
    fn link_reference_definitions_and_titles_are_not_compared() {
        assert_eq!(
            check(
                "See [the guide][g].\n\n[g]: guide.html \"Guide\"\n\n[unused]: x.html\n",
                "См. [руководство][р].\n\n[р]: guide.html \"Руководство\"\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn translated_div_content_and_attributes_in_another_order_give_no_findings() {
        assert_eq!(
            check(
                "::: {.note data-a=\"1\" data-b=\"2\"}\nText.\n:::\n",
                "::: {.note data-b=\"2\" data-a=\"1\"}\nТекст.\n:::\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn changed_div_id_gives_only_the_anchor_finding() {
        assert_eq!(
            check(
                "::: {.note #a}\nText.\n:::\n",
                "::: {.note #b}\nТекст.\n:::\n"
            ),
            ["doc/ru/a.md:1: anchor is {#b}, the source anchor at line 1 is {#a}"]
        );
    }

    #[test]
    fn missing_div_is_at_the_source_line() {
        assert_eq!(
            check(
                "Text.\n\n::: {.note data-team=\"ops\"}\nNote.\n:::\n",
                "Текст.\n\nЗаметка.\n"
            ),
            ["doc/en/a.md:3: fenced div `:::{.note data-team=\"ops\"}` is missing in the target"]
        );
    }

    #[test]
    fn extra_div_is_at_the_target_line() {
        assert_eq!(
            check("Text.\n", "Текст.\n\n:::note\nЗаметка.\n:::\n"),
            ["doc/ru/a.md:3: fenced div `:::{.note}` is not in the source"]
        );
    }

    #[test]
    fn changed_div_class_gives_a_finding() {
        assert_eq!(
            check(
                "Text.\n\n:::warning\nText.\n:::\n",
                "Текст.\n\n:::{.warning .wide}\nТекст.\n:::\n"
            ),
            [
                "doc/ru/a.md:3: fenced div is `:::{.warning .wide}`, the source fenced div at \
                 line 3 is `:::{.warning}`"
            ]
        );
    }

    #[test]
    fn changed_if_format_value_gives_a_finding() {
        assert_eq!(
            check(
                "::: {if-format=\"html pdf\"}\nText.\n:::\n",
                "::: {if-format=\"html\"}\nТекст.\n:::\n"
            ),
            [
                "doc/ru/a.md:1: fenced div is `:::{if-format=\"html\"}`, the source fenced div \
                 at line 1 is `:::{if-format=\"html pdf\"}`"
            ]
        );
    }

    #[test]
    fn attribute_value_with_a_double_quote_is_in_single_quotes() {
        assert_eq!(
            check(
                "::: {data-x='a \"b\" c'}\nText.\n:::\n",
                "::: {data-x='a \"b\"'}\nТекст.\n:::\n"
            ),
            [
                "doc/ru/a.md:1: fenced div is `:::{data-x='a \"b\"'}`, the source fenced div \
                 at line 1 is `:::{data-x='a \"b\" c'}`"
            ]
        );
    }

    #[test]
    fn missing_div_among_equal_divs_is_at_the_line_of_the_last_div() {
        // The checks compare only the keys. When adjacent items have equal
        // keys, the line of a missing-item finding can be the line of another
        // item of the same run. This test shows a change of the diff
        // algorithm.
        assert_eq!(
            check(
                ":::note\nA.\n:::\n\n:::note\nB.\n:::\n\n:::note\nC.\n:::\n",
                ":::note\nА.\n:::\n\n:::note\nВ.\n:::\n"
            ),
            ["doc/en/a.md:9: fenced div `:::{.note}` is missing in the target"]
        );
    }

    #[test]
    fn include_paths_in_another_order_give_a_finding() {
        assert_eq!(
            check(
                ":::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
                ":::include\n# [Б](b.md)\n# [А](a.md)\n:::\n"
            ),
            [
                "doc/ru/a.md:1: fenced div is `:::{.include}` with the paths `b.md`, `a.md`, \
                 the source fenced div at line 1 is `:::{.include}` with the paths `a.md`, \
                 `b.md`"
            ]
        );
    }

    const GRID_TABLE: &str = "\
Text.

+------+------+
| A    | B    |
+======+======+
| 1           |
+------+------+
| 2    | 3    |
+------+------+
";

    #[test]
    fn tables_of_all_types_with_the_same_shape_give_no_findings() {
        let multiline =
            "Text.\n\n-----------\nA      B\n------ ----\n1      2\n\n3      4\n-----------\n";
        let multiline_target =
            "Текст.\n\n-----------\nА      Б\n------ ----\nодин   2\nстрока\n\n3      4\n-----------\n";
        assert_eq!(items(multiline).tables.len(), 1);
        for (source, target) in [
            (
                "| A | B |\n|---|---|\n| 1 | 2 |\n",
                "| А | Б |\n|---|---|\n| один | два |\n",
            ),
            (
                GRID_TABLE,
                "Текст.\n\n+------+------+\n| А    | Б    |\n+======+======+\n| один        |\n\
                 +------+------+\n| два  | три  |\n+------+------+\n",
            ),
            (multiline, multiline_target),
        ] {
            assert_eq!(check(source, target), Vec::<String>::new(), "{source}");
        }
    }

    #[test]
    fn removed_grid_table_row_gives_a_finding() {
        assert_eq!(
            check(
                GRID_TABLE,
                "Текст.\n\n+------+------+\n| А    | Б    |\n+======+======+\n| 2    | 3    |\n\
                 +------+------+\n"
            ),
            ["doc/ru/a.md:3: table has 2 rows, the source table at line 3 has 3 rows"]
        );
    }

    #[test]
    fn grid_table_with_a_rowspan_has_the_full_column_count() {
        let source = "\
+------+------+------+
| A    | B    | C    |
+      +------+------+
|      | D    | E    |
+------+------+------+
";
        let items = items(source);
        assert_eq!(
            items
                .tables
                .iter()
                .map(|(table, _)| (table.rows, table.columns))
                .collect::<Vec<_>>(),
            [(2, 3)]
        );
    }

    #[test]
    fn grid_table_with_a_colspan_in_each_row_has_the_full_column_count() {
        let source = "\
+------+------+
| A           |
+======+======+
| 1           |
+------+------+
";
        let items = items(source);
        assert_eq!(
            items
                .tables
                .iter()
                .map(|(table, _)| (table.rows, table.columns))
                .collect::<Vec<_>>(),
            [(2, 2)]
        );
    }

    #[test]
    fn added_pipe_table_column_gives_a_finding() {
        assert_eq!(
            check(
                "| A | B |\n|---|---|\n| 1 | 2 |\n",
                "| А | Б | В |\n|---|---|---|\n| 1 | 2 | 3 |\n"
            ),
            ["doc/ru/a.md:1: table has 3 columns, the source table at line 1 has 2 columns"]
        );
    }

    #[test]
    fn changed_multiline_table_row_count_gives_a_finding() {
        assert_eq!(
            check(
                "Text.\n\n-----------\nA      B\n------ ----\n1      2\n\n3      4\n-----------\n",
                "Текст.\n\n-----------\nА      Б\n------ ----\n1      2\n3      4\n-----------\n"
            ),
            ["doc/ru/a.md:3: table has 2 rows, the source table at line 3 has 3 rows"]
        );
    }

    #[test]
    fn table_with_one_row_and_one_column_uses_the_singular_form() {
        assert_eq!(
            check("| A | B |\n|---|---|\n| 1 | 2 |\n", "| А |\n|---|\n"),
            [
                "doc/ru/a.md:1: table has 1 row, the source table at line 1 has 2 rows",
                "doc/ru/a.md:1: table has 1 column, the source table at line 1 has 2 columns",
            ]
        );
    }

    #[test]
    fn missing_and_extra_tables_give_findings() {
        assert_eq!(
            check("Text.\n\n| A |\n|---|\n| 1 |\n", "Текст.\n"),
            ["doc/en/a.md:3: table is missing in the target"]
        );
        assert_eq!(
            check("Text.\n", "Текст.\n\n| А |\n|---|\n| 1 |\n"),
            ["doc/ru/a.md:3: table is not in the source"]
        );
    }

    #[test]
    fn translated_caption_text_gives_no_findings() {
        assert_eq!(
            check(
                "Figure: Flow\n\n```mermaid\ngraph TD\n```\n\nListing: Build\n\n```sh\nmake\n```\n",
                "Figure: Поток\n\n```mermaid\ngraph TD\n```\n\nListing: Сборка\n\n```sh\nmake\n```\n"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn translated_caption_prefix_is_missing_at_the_source_line() {
        assert_eq!(
            check(
                "| A |\n|---|\n| 1 |\n\nTable: Results\n",
                "| А |\n|---|\n| 1 |\n\nТаблица: Результаты\n"
            ),
            [
                "doc/en/a.md:5: table caption is missing in the target. Keep the caption \
                 prefix `Table:` unchanged; do not translate it."
            ]
        );
    }

    #[test]
    fn extra_caption_is_at_the_target_line() {
        assert_eq!(
            check(
                "| A |\n|---|\n| 1 |\n",
                "| А |\n|---|\n| 1 |\n\nTable: Результаты\n"
            ),
            ["doc/ru/a.md:5: table caption is not in the source"]
        );
    }

    #[test]
    fn changed_caption_kind_gives_a_finding() {
        assert_eq!(
            check(
                "Text.\n\nTable: Results\n\n| A |\n|---|\n| 1 |\n",
                "Текст.\n\nFigure: Результаты\n\n| А |\n|---|\n| 1 |\n"
            ),
            [
                "doc/ru/a.md:3: caption is a figure caption, the source caption at line 3 is \
                 a table caption. Keep the caption prefix `Table:` unchanged."
            ]
        );
    }

    #[test]
    fn caption_with_no_text_is_at_the_line_of_its_block() {
        assert_eq!(
            check(
                "Text.\n\n```sh\nmake\n```\n\nListing:\n",
                "Текст.\n\n```sh\nmake\n```\n"
            ),
            [
                "doc/en/a.md:3: listing caption is missing in the target. Keep the caption \
                 prefix `Listing:` unchanged; do not translate it."
            ]
        );
    }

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
    fn display_writes_the_text_after_the_message() {
        let mut finding = Finding {
            severity: Severity::Warning,
            file: TARGET.to_string(),
            line: 5,
            message: "text is different".to_string(),
            text: String::new(),
        };
        assert_eq!(finding.to_string(), "doc/ru/a.md:5: text is different");
        finding.text = "## Heading\n\nText".to_string();
        assert_eq!(
            finding.to_string(),
            "doc/ru/a.md:5: text is different\n## Heading\n\nText"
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
