//! The structure check of a target file against its source file.
//!
//! The structure check compares the headings, the anchors, the code blocks,
//! the inline code, the link and image targets, the fenced divs, the tables,
//! and the captions of the two files. Each difference gives a finding. The
//! content of a code block with the language `markdown` is an example that the
//! translator translates, so the check compares only its language.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::fmt;
use std::hash::Hash;

use rushdown::ast::{walk, Arena, KindData, NodeRef, WalkStatus};
use rushdown::parser::AstTransformer as _;
use rushdown::text::BasicReader;
use rushdown_fenced_div::FencedDiv;
use similar::{capture_diff_slices, Algorithm, DiffTag};

use crate::caption::{Caption, CaptionAstTransformer, CaptionKind};
use crate::diagram::{diagram_code_block_language, Diagram, DiagramType};
use crate::graph::build::split_front_matter;
use crate::graph::resolve::automatic_id;
#[cfg(any(feature = "cli", test))]
use crate::graph::resolve::byte_offset_to_line;
use crate::markdown::{cell_colspan, markdown_parser};

/// The severity of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem that a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    /// The path of the file, from `FileText::path`.
    pub file: String,
    /// The 1-based line in `file`.
    pub line: usize,
    /// The message, on one line.
    pub message: String,
    /// Text from a file for the lines after the message, or an empty string.
    pub text: String,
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
#[derive(Clone, Copy, Debug)]
pub struct FileText<'a> {
    pub path: &'a str,
    pub text: &'a str,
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
pub(crate) enum LinkTarget {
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
pub(crate) struct Items {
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
    pub(crate) links: Vec<(LinkTarget, usize)>,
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
pub fn structure(source: FileText<'_>, target: FileText<'_>) -> Vec<Finding> {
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
    // is not a change (see `translate::pin`).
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

/// Returns an error finding.
pub(crate) fn error(file: &str, line: usize, message: String) -> Finding {
    Finding {
        severity: Severity::Error,
        file: file.to_string(),
        line,
        message,
        text: String::new(),
    }
}

/// Parses `text` as the Markdown of one file and runs the caption
/// transform.
///
/// An empty line replaces each front matter line, so that the lines of the
/// parsed text are the lines of the file. The function does not expand
/// includes and does not read files. Returns the parsed text, the arena,
/// and the document node.
pub(crate) fn parse(text: &str) -> (String, Arena, NodeRef) {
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
pub(crate) fn items(text: &str) -> Items {
    let (source, arena, doc_ref) = parse(text);
    let newlines: Vec<usize> = source.match_indices('\n').map(|(at, _)| at).collect();
    let mut items = Items::default();
    walk(
        &arena,
        doc_ref,
        &mut |arena: &Arena, node_ref: NodeRef, entering: bool| -> Result<WalkStatus, Infallible> {
            if !entering {
                return Ok(WalkStatus::Continue);
            }
            let line = || {
                first_position(arena, node_ref)
                    .map_or(1, |position| indexed_line(&source, &newlines, position))
            };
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
#[cfg(feature = "cli")]
pub(crate) fn node_line(arena: &Arena, node_ref: NodeRef, source: &str) -> usize {
    first_position(arena, node_ref).map_or(1, |position| byte_offset_to_line(source, position))
}

/// Returns the line that `byte_offset_to_line(source, offset)` gives.
/// `newlines` holds the byte offset of each `\n` of `source`, in order.
fn indexed_line(source: &str, newlines: &[usize], offset: usize) -> usize {
    if offset > source.len() {
        return 0;
    }
    newlines.partition_point(|&newline| newline < offset) + 1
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
pub(crate) fn quote(value: &str) -> String {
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
    fn indexed_line_is_the_line_of_byte_offset_to_line() {
        let source = "# A\n\ntext\n\n\nend";
        let newlines: Vec<usize> = source.match_indices('\n').map(|(at, _)| at).collect();
        for offset in 0..=source.len() + 1 {
            assert_eq!(
                indexed_line(source, &newlines, offset),
                byte_offset_to_line(source, offset),
                "offset {offset}"
            );
        }
    }
}
