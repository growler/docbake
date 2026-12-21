//! Explicit IDs that keep the linked automatic IDs of a source file in its
//! target file.
//!
//! A heading or a caption with no `{#id}` gets an automatic ID from its
//! text. When the translator translates the text, the ID changes, and a
//! link with the source ID as its `#id` fragment does not resolve. `pin`
//! adds the source ID to the target heading or caption as `{#id}`.

use std::convert::Infallible;

use rushdown::ast::{walk, Arena, KindData, NodeRef, WalkStatus};

use crate::caption::Caption;
use crate::graph::resolve::{automatic_id, byte_offset_to_line};
use crate::structure::{node_line, parse};

/// A heading or a caption of a file.
struct Item {
    caption: bool,
    /// The 1-based line of the item.
    line: usize,
    /// The 1-based line of the end of the text of the item.
    last_line: usize,
    /// True when the item has an `id` attribute.
    has_id: bool,
    /// The automatic ID of the text of the item.
    automatic_id: String,
}

/// Returns `target` with an explicit ID on each heading and caption that
/// needs one to keep a linked automatic ID of `source`.
///
/// `ids` has the line and the automatic ID of each heading and caption of
/// `source` that a link uses by its automatic ID. The target item of a
/// source item has the same position among the headings, or among the
/// captions, of its file. The function adds ` {#id}` to the end of the
/// last text line of a target item that has no `id` attribute and whose
/// text gives a different automatic ID.
pub(crate) fn pin(source: &str, target: &str, ids: &[(usize, String)]) -> String {
    let source_items = items(source);
    let target_items = items(target);
    let mut pins: Vec<(usize, &str)> = Vec::new();
    for (line, id) in ids {
        let Some(index) = source_items.iter().position(|item| item.line == *line) else {
            continue;
        };
        let caption = source_items[index].caption;
        let position = source_items[..index]
            .iter()
            .filter(|item| item.caption == caption)
            .count();
        let Some(item) = target_items
            .iter()
            .filter(|item| item.caption == caption)
            .nth(position)
        else {
            continue;
        };
        if !item.has_id && item.automatic_id != *id {
            pins.push((item.last_line, id));
        }
    }
    pins.sort_unstable();
    let mut text = target.to_string();
    for (line, id) in pins.into_iter().rev() {
        text.insert_str(line_end(&text, line), &format!(" {{#{id}}}"));
    }
    text
}

/// Returns the headings and the captions of the Markdown file `text`, in
/// document order.
fn items(text: &str) -> Vec<Item> {
    let (source, arena, doc_ref) = parse(text);
    let mut items = Vec::new();
    walk(
        &arena,
        doc_ref,
        &mut |arena: &Arena, node_ref: NodeRef, entering: bool| -> Result<WalkStatus, Infallible> {
            if !entering {
                return Ok(WalkStatus::Continue);
            }
            let Some(id) = automatic_id(arena, node_ref, &source) else {
                return Ok(WalkStatus::Continue);
            };
            let caption = rushdown::matches_extension_kind!(arena, node_ref, Caption);
            // The first child of a caption is its text.
            let text_ref = if caption {
                arena[node_ref].first_child().unwrap_or(node_ref)
            } else {
                node_ref
            };
            let line = node_line(arena, node_ref, &source);
            items.push(Item {
                caption,
                line,
                last_line: last_offset(arena, text_ref)
                    .map_or(line, |offset| byte_offset_to_line(&source, offset)),
                has_id: arena[node_ref].attributes().contains_key("id"),
                automatic_id: id,
            });
            Ok(WalkStatus::Continue)
        },
    )
    // The callback gives no error, and each node is in the arena.
    .expect("walk failed");
    items
}

/// Returns the largest byte offset of `node_ref` and the nodes under it: the
/// positions of the nodes and the end of each text.
fn last_offset(arena: &Arena, node_ref: NodeRef) -> Option<usize> {
    let text_end = match arena[node_ref].kind_data() {
        KindData::Text(text) => text
            .index()
            .filter(|index| index.stop() > index.start())
            .map(|index| index.stop()),
        _ => None,
    };
    arena[node_ref]
        .children(arena)
        .filter_map(|child| last_offset(arena, child))
        .chain(arena[node_ref].pos())
        .chain(text_end)
        .max()
}

/// Returns the byte offset in `text` after the last character of the
/// 1-based line `line` that is not white space.
fn line_end(text: &str, line: usize) -> usize {
    let mut start = 0;
    for (number, content) in text.split_inclusive('\n').enumerate() {
        if number + 1 == line {
            return start + content.trim_end().len();
        }
        start += content.len();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(pairs: &[(usize, &str)]) -> Vec<(usize, String)> {
        pairs
            .iter()
            .map(|(line, id)| (*line, id.to_string()))
            .collect()
    }

    #[test]
    fn translated_atx_heading_gets_the_source_id() {
        assert_eq!(
            pin("# Hello\n", "# Привет\n", &ids(&[(1, "hello")])),
            "# Привет {#hello}\n"
        );
    }

    #[test]
    fn atx_heading_with_a_closing_sequence_gets_the_id_at_the_end_of_the_line() {
        assert_eq!(
            pin("## Hello ##\n", "## Привет ##  \n", &ids(&[(1, "hello")])),
            "## Привет ## {#hello}  \n"
        );
    }

    #[test]
    fn setext_heading_gets_the_id_on_its_last_text_line() {
        assert_eq!(
            pin(
                "Hello\nworld\n=====\n",
                "Привет\nмир\n=====\n",
                &ids(&[(1, "hello-world")])
            ),
            "Привет\nмир {#hello-world}\n=====\n"
        );
    }

    #[test]
    fn caption_on_two_lines_gets_the_id_on_its_last_line() {
        let source = "Table: Ports of the\ngateway\n\n| a |\n| - |\n| 1 |\n";
        let target = "Table: Порты\n`шлюза`\n\n| a |\n| - |\n| 1 |\n";
        assert_eq!(
            pin(source, target, &ids(&[(1, "ports-of-the-gateway")])),
            "Table: Порты\n`шлюза` {#ports-of-the-gateway}\n\n| a |\n| - |\n| 1 |\n"
        );
    }

    #[test]
    fn target_item_has_the_same_position_among_the_items_of_its_kind() {
        let source = "# One\n\nTable: Ports\n\n| a |\n| - |\n| 1 |\n\n## Two\n";
        let target = "# Раз\n\nTable: Порты\n\n| a |\n| - |\n| 1 |\n\n## Два\n";
        assert_eq!(
            pin(source, target, &ids(&[(9, "two"), (3, "ports")])),
            "# Раз\n\nTable: Порты {#ports}\n\n| a |\n| - |\n| 1 |\n\n## Два {#two}\n"
        );
    }

    #[test]
    fn same_automatic_id_or_an_explicit_id_gets_no_pin() {
        let target = "# Hello!\n\n## Настройка {#setup}\n";
        assert_eq!(
            pin(
                "# Hello\n\n## Setup\n",
                target,
                &ids(&[(1, "hello"), (3, "setup")])
            ),
            target
        );
    }

    #[test]
    fn front_matter_does_not_change_the_lines() {
        assert_eq!(
            pin(
                "---\ntitle: A\n---\n# Hello\n",
                "---\ntitle: Б\n---\n# Привет\n",
                &ids(&[(4, "hello")])
            ),
            "---\ntitle: Б\n---\n# Привет {#hello}\n"
        );
    }
}
