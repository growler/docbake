//! Checks of a target file against its source file.
//!
//! The structure check compares the headings, the anchors, the code blocks,
//! and the inline code of the two files. Each difference gives a finding.

use std::collections::HashMap;
use std::convert::Infallible;
use std::fmt;
use std::hash::Hash;

use rushdown::ast::{walk, Arena, KindData, NodeRef, WalkStatus};
use rushdown::parser::AstTransformer as _;
use rushdown::text::BasicReader;
use similar::{capture_diff_slices, Algorithm, DiffTag};

use crate::build::markdown_parser;
use crate::caption::CaptionAstTransformer;
use crate::diagram::{diagram_code_block_language, Diagram, DiagramType};
use crate::graph::build::split_front_matter;
use crate::graph::resolve::byte_offset_to_line;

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

/// The items of a file that the structure check compares, in document
/// order, each with its 1-based line.
#[derive(Default)]
struct Items {
    /// The level of each heading.
    headings: Vec<(u8, usize)>,
    /// The `id` attribute of each node that has one.
    anchors: Vec<(String, usize)>,
    code_blocks: Vec<(Code, usize)>,
    /// The normalized value of each inline code span, in line order.
    code_spans: Vec<(String, usize)>,
}

/// Compares the structure of `target` with the structure of `source`.
///
/// The check compares the headings, the anchors, the code blocks, and the
/// inline code, in this order, and gives all the findings. A finding for
/// an item that only the source has is at the source line. All other
/// findings of the sequence checks are at the target line. The text of a
/// diagram code block is not compared, because the labels of a diagram can
/// be translated. Inline code is compared as a multiset: its order can
/// change.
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
    compare(
        (source.path, &source_items.anchors),
        (target.path, &target_items.anchors),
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
    compare_code_spans(
        (source.path, &source_items.code_spans),
        (target.path, &target_items.code_spans),
        &mut findings,
    );
    findings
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

/// Parses `text` as the Markdown of one file and runs the caption
/// transform.
///
/// An empty line replaces each front matter line, so that the lines of the
/// parsed text are the lines of the file. The function does not expand
/// includes and does not read files. Returns the parsed text, the arena,
/// and the document node.
fn parse(text: &str) -> (String, Arena, NodeRef) {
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
                _ if rushdown::matches_extension_kind!(arena, node_ref, Diagram) => {
                    let diagram = rushdown::as_extension_data!(arena, node_ref, Diagram);
                    items
                        .code_blocks
                        .push((Code::Diagram(diagram.diagram_type()), line()));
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
    items
}

/// Returns the 1-based line of `node_ref`: the line of its position, else
/// the line of the first node under it that has a position, else 1.
///
/// A caption node has no position. For a caption with no text, the first
/// node with a position is in the captioned block, so the line is the line
/// of that block.
fn node_line(arena: &Arena, node_ref: NodeRef, source: &str) -> usize {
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
            if source_content != target_content {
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

/// Compares the inline code values of `source` and `target` as multisets
/// and adds a finding for each value with a different count.
///
/// `source` and `target` are a path and the values of that file, each with
/// its line, in line order. The finding is in the file that has the value
/// more times, at the line of the first occurrence that the other file does
/// not have. The findings in the source file come first, then the findings
/// in the target file, each in line order.
fn compare_code_spans(
    source: (&str, &[(String, usize)]),
    target: (&str, &[(String, usize)]),
    findings: &mut Vec<Finding>,
) {
    let counts = |spans: &[(String, usize)]| {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for (value, _) in spans {
            *counts.entry(value.clone()).or_default() += 1;
        }
        counts
    };
    let source_counts = counts(source.1);
    let target_counts = counts(target.1);
    let count = |counts: &HashMap<String, usize>, value: &str| -> usize {
        counts.get(value).copied().unwrap_or_default()
    };
    for ((path, spans), other_counts) in [(source, &target_counts), (target, &source_counts)] {
        let mut occurrences: HashMap<&str, usize> = HashMap::new();
        for (value, line) in spans {
            let occurrence = occurrences.entry(value).or_default();
            *occurrence += 1;
            if *occurrence == count(other_counts, value) + 1 {
                findings.push(error(
                    path,
                    *line,
                    format!(
                        "inline code {}: {} in the source, {} in the target",
                        quote(value),
                        count(&source_counts, value),
                        count(&target_counts, value)
                    ),
                ));
            }
        }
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

```rust {#lst-main}
fn main() {}
```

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

```rust {#lst-main}
fn main() {}
```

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
";

    #[test]
    fn same_structure_gives_no_findings() {
        let source_items = items(FULL_SOURCE);
        assert!(!source_items.headings.is_empty());
        assert!(!source_items.anchors.is_empty());
        assert!(!source_items.code_blocks.is_empty());
        assert!(!source_items.code_spans.is_empty());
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

::: {#div}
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

:::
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
}
