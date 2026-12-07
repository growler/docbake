//! The table rule: a pipe table is aligned.
//!
//! The rule writes the header row, the delimiter row, and the body rows
//! again. Each cell keeps its raw source text, and the rule adds only spaces
//! and dashes. Each row keeps its leading pipe and its trailing pipes, and
//! the text before the row on its line. When that text is the base prefix
//! and then spaces and tabs, the rule removes these spaces and tabs, so that
//! the pipes of the rows line up. The base prefix is the text before the
//! header row on its line when the prefix of the delimiter row (its spaces,
//! tabs, and `>`) is that text and then spaces and tabs, else the prefix of
//! the delimiter row.

use std::ops::Range;

use rushdown::ast::{Arena, KindData, NodeRef, TableCellAlignment, TypeData};

use super::{Document, Edit, NotFormatted, RuleOutput};
use crate::fmt::fingerprint;

/// The smallest column width in characters.
const MIN_WIDTH: usize = 3;

// No known input reaches `NOT_ADJACENT` or `NO_DELIMITER_ROW`: for each such
// input, the parser gives no table. The two reasons guard against a change of
// the parser. `NOT_ADJACENT` keeps the copies of `source[copied..row.start]`
// to the line prefixes of the rows.
const NOT_ADJACENT: &str = "the table rows are not on adjacent lines";
const NO_DELIMITER_ROW: &str = "the line after the header row is not a delimiter row";
const ROW_CHANGED: &str = "a table row has text outside its cells";
const DELIMITER_CHANGED: &str = "the delimiter row does not agree with the column alignment";
const PARSE_CHANGED: &str = "the table parses differently after the alignment";

/// A pipe table: its Table node, its header row, and its body rows.
struct PipeTable {
    table: NodeRef,
    header: NodeRef,
    body: Vec<NodeRef>,
}

/// One header row or body row of a pipe table.
struct Row {
    /// The 0-based line of the row.
    line: usize,
    /// The `pos()` of the row: its leading pipe or its first content byte.
    start: usize,
    /// The end of the line, before its line end.
    end: usize,
    /// The segments of the cells that have a segment, in column order.
    cells: Vec<Range<usize>>,
    leading: bool,
    /// The number of pipes after the last cell with a segment.
    trailing: usize,
}

/// The table rule. Each pipe table gets one edit, or a report when the rule
/// cannot align it. Grid tables and multiline tables get no edit and no
/// report.
pub(super) fn table(doc: &Document<'_>) -> RuleOutput {
    let mut aligned = Vec::new();
    // The edits that remove an indent, with their tables.
    let mut removals = Vec::new();
    for table in pipe_tables(&doc.arena, doc.root) {
        match align(doc, table.header, &table.body, true) {
            Ok((edit, false)) => aligned.push(Ok(edit)),
            Ok((edit, true)) => removals.push((edit, table)),
            Err(_) => {
                aligned.push(align(doc, table.header, &table.body, false).map(|(edit, _)| edit))
            }
        }
    }
    // When the removal of an indent changes the document, the table gets
    // the edit without the removal.
    removals.sort_by_key(|(edit, _)| edit.range.start);
    let edits: Vec<(&Edit, &PipeTable)> =
        removals.iter().map(|(edit, table)| (edit, table)).collect();
    let keep = keeps_document(doc, &edits);
    for ((edit, table), keep) in removals.into_iter().zip(keep) {
        aligned.push(if keep {
            Ok(edit)
        } else {
            align(doc, table.header, &table.body, false).map(|(edit, _)| edit)
        });
    }

    let mut output = RuleOutput::default();
    for result in aligned {
        match result {
            Ok(edit) => output.edits.push(edit),
            Err((line, reason)) => output.not_formatted.push(NotFormatted {
                line: line + 1,
                reason: reason.to_string(),
            }),
        }
    }
    output
}

/// Returns, for each edit of `edits`, true when the table keeps the edit.
/// The edits are in source order. Each edit removes an indent and keeps the
/// lines of the text. The parse check of `align` parses the rows without
/// their line prefixes, so it cannot see a row that leaves its container: a
/// header row in a list item whose delimiter row is a lazy continuation
/// line. Thus a parse of the text with all edits finds the units whose
/// blocks change (see `unit_stays`).
///
/// The check judges each table. In a unit that does not stay, the first
/// table whose place (see `table_place`) changes loses its edit. The parse
/// is in source order, so the tables before it did not change the unit. The
/// tables after it cannot be judged in this parse, so they keep their edits.
/// When no table of the unit changes its place, no table of the unit keeps
/// its edit. A second parse checks the kept edits, and each table in a unit
/// that does not stay loses its edit. A third parse checks the kept edits
/// together. When it gives other blocks, no edit is kept. When a parse gives
/// an error, no edit of that parse is kept. When the second or the third
/// parse would parse the text of the parse before it, it would give the same
/// blocks, so the check keeps no edit and does not do that parse. Thus the
/// check does at most three parses for each document.
fn keeps_document(doc: &Document<'_>, edits: &[(&Edit, &PipeTable)]) -> Vec<bool> {
    let text_with = |keep: &[bool]| {
        let kept = edits
            .iter()
            .zip(keep)
            .filter(|(_, &keep)| keep)
            .map(|((edit, _), _)| *edit);
        super::apply(doc.source, kept)
    };
    let units: Vec<usize> = edits
        .iter()
        .map(|(edit, _)| doc.unit_of(edit.range.start))
        .collect();
    let mut keep = vec![true; edits.len()];
    if edits.is_empty() {
        return keep;
    }

    let text = text_with(&keep);
    let Ok(candidate) = Document::new(&text) else {
        return vec![false; edits.len()];
    };
    if candidate.fingerprints == doc.fingerprints {
        return keep;
    }
    let mut places: Vec<(usize, String)> = pipe_tables(&candidate.arena, candidate.root)
        .iter()
        .map(|table| table_place(&candidate, table))
        .collect();
    places.sort();
    let mut start = 0;
    for group in units.chunk_by(|a, b| a == b) {
        let range = start..start + group.len();
        start = range.end;
        if unit_stays(doc, &candidate, group[0]) {
            continue;
        }
        match edits[range.clone()]
            .iter()
            .position(|(_, table)| places.binary_search(&table_place(doc, table)).is_err())
        {
            Some(index) => keep[range.start + index] = false,
            None => keep[range].fill(false),
        }
    }
    if !keep.contains(&true) || !keep.contains(&false) {
        return vec![false; edits.len()];
    }

    let text = text_with(&keep);
    let Ok(candidate) = Document::new(&text) else {
        return vec![false; edits.len()];
    };
    if candidate.fingerprints == doc.fingerprints {
        return keep;
    }
    let before = keep.clone();
    for (keep, &unit) in keep.iter_mut().zip(&units) {
        *keep = *keep && unit_stays(doc, &candidate, unit);
    }
    if keep == before
        || (keep.contains(&true)
            && Document::new(&text_with(&keep))
                .map_or(true, |candidate| candidate.fingerprints != doc.fingerprints))
    {
        keep.fill(false);
    }
    keep
}

/// Returns true when unit `unit` of `doc` stays in `candidate`: `candidate`
/// has a block with the start line and the fingerprint of the unit, and the
/// next block starts on the start line of the next unit.
fn unit_stays(doc: &Document<'_>, candidate: &Document<'_>, unit: usize) -> bool {
    candidate
        .block_lines
        .binary_search(&doc.block_lines[unit])
        .is_ok_and(|index| {
            candidate.fingerprints[index] == doc.fingerprints[unit]
                && candidate.block_lines.get(index + 1) == doc.block_lines.get(unit + 1)
        })
}

/// Returns the place of a pipe table: the line of its header row, and the
/// kinds of its ancestors and its number of body rows.
fn table_place(doc: &Document<'_>, table: &PipeTable) -> (usize, String) {
    let arena = &doc.arena;
    let header = arena[table.header]
        .pos()
        .expect("a pipe table row has a position");
    let mut place = String::new();
    let mut parent = arena[table.table].parent();
    while let Some(node_ref) = parent {
        place.push_str(arena[node_ref].kind_data().kind_name());
        place.push(' ');
        parent = arena[node_ref].parent();
    }
    place.push_str(&table.body.len().to_string());
    (doc.lines.line_of(header), place)
}

/// Returns the pipe tables under `root`.
fn pipe_tables(arena: &Arena, root: NodeRef) -> Vec<PipeTable> {
    let mut tables = Vec::new();
    let mut stack = vec![root];
    while let Some(node_ref) = stack.pop() {
        if !matches!(arena[node_ref].kind_data(), KindData::Table(_)) {
            stack.extend(arena[node_ref].children(arena));
            continue;
        }
        if let Some((header, body)) = pipe_table_rows(arena, node_ref) {
            tables.push(PipeTable {
                table: node_ref,
                header,
                body,
            });
        }
    }
    tables
}

/// Returns the header row and the body rows of a pipe table. A table is a
/// pipe table when it has a TableHeader with one row, each row has a
/// `pos()`, and the first header cell has a `pos()`. Returns `None` for a
/// grid table and a multiline table.
fn pipe_table_rows(arena: &Arena, table: NodeRef) -> Option<(NodeRef, Vec<NodeRef>)> {
    let (mut header, mut body) = (Vec::new(), Vec::new());
    for part in arena[table].children(arena) {
        match arena[part].kind_data() {
            KindData::TableHeader(_) => header.extend(arena[part].children(arena)),
            KindData::TableBody(_) => body.extend(arena[part].children(arena)),
            _ => {}
        }
    }
    let [header] = header[..] else {
        return None;
    };
    let first_cell = arena[header].first_child()?;
    let is_pipe = arena[first_cell].pos().is_some()
        && std::iter::once(&header)
            .chain(&body)
            .all(|&row| arena[row].pos().is_some());
    is_pipe.then_some((header, body))
}

/// Returns the end of line `line`, before its line end.
fn content_end(doc: &Document<'_>, line: usize) -> usize {
    let text = &doc.source[doc.lines.start(line)..doc.lines.end(line)];
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    doc.lines.start(line) + text.len()
}

/// Reads a row of a pipe table. A row without its pipes after the last cell
/// (other bytes follow it) gets `trailing` 0, and the row check fails.
fn read_row(doc: &Document<'_>, row: NodeRef) -> Row {
    let arena = &doc.arena;
    let start = arena[row].pos().expect("a pipe table row has a position");
    let line = doc.lines.line_of(start);
    let end = content_end(doc, line);
    let cells: Vec<Range<usize>> = arena[row]
        .children(arena)
        .filter_map(|cell| match arena[cell].type_data() {
            TypeData::Block(block) => block.source().first().map(|s| s.start()..s.stop()),
            _ => None,
        })
        .collect();
    let leading = doc.source.as_bytes().get(start) == Some(&b'|');
    let after = cells
        .last()
        .map_or(start + usize::from(leading), |cell| cell.end);
    let rest = without_spaces(&doc.source[after.min(end)..end]);
    let trailing = if rest.bytes().all(|b| b == b'|') {
        rest.len()
    } else {
        0
    };
    Row {
        line,
        start,
        end,
        cells,
        leading,
        trailing,
    }
}

/// Returns `text` without spaces and tabs.
fn without_spaces(text: &str) -> String {
    text.chars().filter(|&c| c != ' ' && c != '\t').collect()
}

/// Returns `text` without spaces and tabs, with each run of `-` as one `-`.
fn delimiter_key(text: &str) -> String {
    let mut out = String::new();
    for c in without_spaces(text).chars() {
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    out
}

/// Joins padded cells into a row: the leading pipe, each cell with ` | `
/// between, and the trailing pipes as one run. A cell after a pipe gets one
/// space before it. The row has no spaces at its end.
fn join(cells: &[String], leading: bool, trailing: usize) -> String {
    let mut line = String::new();
    if leading {
        line.push('|');
    }
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str(" |");
        }
        if leading || index > 0 {
            line.push(' ');
        }
        line.push_str(cell);
    }
    if trailing > 0 {
        if !cells.is_empty() {
            line.push(' ');
        }
        line.push_str(&"|".repeat(trailing));
    }
    line.truncate(line.trim_end_matches(' ').len());
    line
}

/// Writes the cells of `row` with the pad of each column. A first cell
/// without a leading pipe gets its pad after it. A last cell without a
/// trailing pipe gets no pad after it, because `join` removes the spaces at
/// the end of the row.
fn render_row(source: &str, row: &Row, widths: &[usize], aligns: &[TableCellAlignment]) -> String {
    let cells: Vec<String> = row
        .cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let text = &source[cell.clone()];
            let pad = widths[index].saturating_sub(text.chars().count());
            let (mut before, mut after) = match aligns[index] {
                TableCellAlignment::Right => (pad, 0),
                TableCellAlignment::Center => (pad / 2, pad - pad / 2),
                _ => (0, pad),
            };
            if index == 0 && !row.leading {
                after += before;
                before = 0;
            }
            format!("{}{text}{}", " ".repeat(before), " ".repeat(after))
        })
        .collect();
    join(&cells, row.leading, row.trailing)
}

/// Returns the delimiter cell of a column.
fn delimiter_cell(align: TableCellAlignment, width: usize) -> String {
    match align {
        TableCellAlignment::Left => format!(":{}", "-".repeat(width - 1)),
        TableCellAlignment::Center => format!(":{}:", "-".repeat(width - 2)),
        TableCellAlignment::Right => format!("{}:", "-".repeat(width - 1)),
        _ => "-".repeat(width),
    }
}

/// Returns the fingerprint of the Table that `rows` give after a paragraph
/// and an empty line, without their line prefixes, or `None` when the text
/// is not a paragraph and one Table.
fn table_fingerprint<S: AsRef<str>>(rows: &[S]) -> Option<String> {
    let mut text = String::from("p\n");
    for row in rows {
        text.push('\n');
        text.push_str(row.as_ref());
    }
    let (arena, root) = fingerprint::parse(&text);
    let kinds: Vec<&KindData> = arena[root]
        .children(&arena)
        .map(|child| arena[child].kind_data())
        .collect();
    if !matches!(kinds[..], [KindData::Paragraph(_), KindData::Table(_)]) {
        return None;
    }
    fingerprint::tree_fingerprints(&arena, root, &text).pop()
}

/// Returns the edit that aligns the pipe table with rows `header` and
/// `body`, or the 0-based header line and the reason when the table gets no
/// edit. With `trim`, a row whose line prefix is the base prefix and then
/// spaces and tabs loses these spaces and tabs. The delimiter row is such a
/// row too. The base prefix is the text before the header row on its line
/// when the prefix of the delimiter row is that text and then spaces and
/// tabs, else the prefix of the delimiter row. The bool is true when the
/// edit removes such spaces or tabs.
fn align(
    doc: &Document<'_>,
    header: NodeRef,
    body: &[NodeRef],
    trim: bool,
) -> Result<(Edit, bool), (usize, &'static str)> {
    let arena = &doc.arena;
    let source = doc.source;
    // The alignment of a column is the alignment of its first cell with a
    // `pos()`. A padding cell has the alignment `None`.
    let rows: Vec<Vec<NodeRef>> = std::iter::once(&header)
        .chain(body)
        .map(|&row| arena[row].children(arena).collect())
        .collect();
    let aligns: Vec<TableCellAlignment> = (0..rows[0].len())
        .map(|column| {
            rows.iter()
                .filter_map(|row| row.get(column))
                .find(|&&cell| arena[cell].pos().is_some())
                .and_then(|&cell| match arena[cell].kind_data() {
                    KindData::TableCell(cell) => Some(cell.alignment()),
                    _ => None,
                })
                .unwrap_or(TableCellAlignment::None)
        })
        .collect();
    let head = read_row(doc, header);
    let header_line = head.line;
    let fail = |reason: &'static str| (header_line, reason);
    let body: Vec<Row> = body.iter().map(|&row| read_row(doc, row)).collect();
    if body
        .iter()
        .enumerate()
        .any(|(index, row)| row.line != header_line + 2 + index)
    {
        return Err(fail(NOT_ADJACENT));
    }

    // The delimiter row has no node. The AST gives its line, and the rule
    // reads only the bytes space, tab, `>`, `|`, `:`, and `-` of that line.
    let delimiter_line = header_line + 1;
    if delimiter_line >= doc.lines.count() {
        return Err(fail(NO_DELIMITER_ROW));
    }
    let line_start = doc.lines.start(delimiter_line);
    let delimiter_end = content_end(doc, delimiter_line);
    let delimiter_start = line_start
        + source[line_start..delimiter_end]
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'>'))
            .count();
    let old_delimiter = &source[delimiter_start..delimiter_end];
    if old_delimiter.is_empty()
        || !old_delimiter
            .bytes()
            .all(|b| matches!(b, b'|' | b':' | b'-' | b' ' | b'\t'))
    {
        return Err(fail(NO_DELIMITER_ROW));
    }
    // The prefix of the delimiter row: spaces, tabs, and `>`. A row, the
    // delimiter row included, whose prefix is the base prefix and then
    // spaces and tabs starts after the base prefix in the edit. The test
    // compares bytes, so a list marker, a footnote label, and `> ` before a
    // lazy delimiter row stay.
    let delimiter_prefix = &source[line_start..delimiter_start];
    let header_prefix = &source[doc.lines.start(head.line)..head.start];
    let base = match delimiter_prefix.strip_prefix(header_prefix) {
        Some(rest) if without_spaces(rest).is_empty() => header_prefix,
        _ => delimiter_prefix,
    };
    let trim_end = |from: usize, start: usize| match source[from..start].strip_prefix(base) {
        Some(rest) if trim && without_spaces(rest).is_empty() => from + base.len(),
        _ => start,
    };
    let prefix_end = |row: &Row| trim_end(doc.lines.start(row.line), row.start);
    let delimiter_from = trim_end(line_start, delimiter_start);
    let trimmed = old_delimiter.trim_end_matches([' ', '\t']);
    let delimiter_leading = trimmed.starts_with('|');
    let delimiter_trailing = trimmed.len() > 1 && trimmed.ends_with('|');

    let mut widths = vec![MIN_WIDTH; aligns.len()];
    for row in std::iter::once(&head).chain(&body) {
        for (width, cell) in widths.iter_mut().zip(&row.cells) {
            *width = (*width).max(source[cell.clone()].chars().count());
        }
    }

    let render = |row: &Row| {
        let new = render_row(source, row, &widths, &aligns);
        if without_spaces(&new) == without_spaces(&source[row.start..row.end]) {
            Ok(new)
        } else {
            Err(fail(ROW_CHANGED))
        }
    };

    let delimiter_cells: Vec<String> = aligns
        .iter()
        .zip(&widths)
        .map(|(&align, &width)| delimiter_cell(align, width))
        .collect();
    let new_delimiter = join(
        &delimiter_cells,
        delimiter_leading,
        usize::from(delimiter_trailing),
    );
    if delimiter_key(&new_delimiter) != delimiter_key(old_delimiter) {
        return Err(fail(DELIMITER_CHANGED));
    }

    // A row without a leading pipe can start a block after its first cell
    // gets a pad (`-|x` becomes `-   | x`). The old rows get the new
    // delimiter row: the delimiter check makes the two equal. The old rows
    // include the spaces and tabs that the edit removes.
    let old_delimiter_row = format!(
        "{}{new_delimiter}",
        &source[delimiter_from..delimiter_start]
    );
    let mut old_rows = vec![
        &source[prefix_end(&head)..head.end],
        old_delimiter_row.as_str(),
    ];
    let mut new_rows = vec![render(&head)?, new_delimiter.clone()];
    for row in &body {
        old_rows.push(&source[prefix_end(row)..row.end]);
        new_rows.push(render(row)?);
    }
    if let Some(old) = table_fingerprint(&old_rows) {
        if table_fingerprint(&new_rows).as_ref() != Some(&old) {
            return Err(fail(PARSE_CHANGED));
        }
    }

    let mut new_rows = new_rows.into_iter();
    let mut text = new_rows.next().unwrap_or_default();
    text.push_str(&source[head.end..delimiter_from]);
    text.push_str(&new_rows.next().unwrap_or_default());
    let mut copied = delimiter_end;
    for (row, new) in body.iter().zip(new_rows) {
        text.push_str(&source[copied..prefix_end(row)]);
        text.push_str(&new);
        copied = row.end;
    }
    let removes_indent = delimiter_from != delimiter_start
        || std::iter::once(&head)
            .chain(&body)
            .any(|row| prefix_end(row) != row.start);
    let edit = Edit {
        range: prefix_end(&head)..copied,
        text,
    };
    Ok((edit, removes_indent))
}

#[cfg(test)]
mod tests {
    use rushdown::ast::{Arena, KindData, NodeRef};

    use super::super::{format_source, format_with, Document, Formatted, NotFormatted};
    use super::{table, DELIMITER_CHANGED, PARSE_CHANGED, ROW_CHANGED};
    use crate::fmt::corpus;
    use crate::fmt::generate::{case_count, generate, in_each_container};

    fn format(input: &str) -> Formatted {
        format_source(input).unwrap_or_else(|error| panic!("{input:?}: {error:#}"))
    }

    /// Checks that `input` gives `want`, that no block is reported, and that
    /// a second format gives the same text.
    fn assert_formats(input: &str, want: &str) {
        let formatted = format(input);
        assert_eq!(formatted.text, want, "{input:?}");
        assert!(
            formatted.not_formatted.is_empty(),
            "{input:?}: {formatted:?}"
        );
        assert_eq!(format(want).text, want, "second format of {input:?}");
    }

    /// Checks that `input` stays as it is, with one report at line 1.
    fn assert_reported(input: &str, reason: &str) {
        assert_reported_at(input, 1, reason);
    }

    /// Checks that `input` stays as it is, with one report at `line`.
    fn assert_reported_at(input: &str, line: usize, reason: &str) {
        let formatted = format(input);
        assert_eq!(formatted.text, input, "{input:?}");
        assert_eq!(
            formatted.not_formatted,
            [NotFormatted {
                line,
                reason: reason.to_string(),
            }],
            "{input:?}"
        );
    }

    #[test]
    fn aligns_pipe_tables() {
        assert_formats(
            "| A | Long value |\n|---|---:|\n|1|2|\n",
            "| A   | Long value |\n| --- | ---------: |\n| 1   |          2 |\n",
        );
    }

    #[test]
    fn keeps_tables_without_edge_pipes() {
        let want = "A   | Long value\n--- | ---------:\n1   |          2\n";
        assert_formats("A | Long value\n---|---:\n1|2\n", want);
        for line in want.lines() {
            assert!(!line.trim_start().starts_with('|'), "{line:?}");
            assert!(!line.trim_end().ends_with('|'), "{line:?}");
        }
    }

    #[test]
    fn keeps_text_aligned_in_right_aligned_columns() {
        assert_formats(
            "Item | Cost\n:-------|----:\nSRV-001 | 100\nSRV-002 | 200\n",
            "Item    | Cost\n:------ | ---:\nSRV-001 |  100\nSRV-002 |  200\n",
        );
    }

    /// Each output line keeps the text before the row on its source line.
    #[test]
    fn keeps_leading_pipes_in_containers() {
        for (input, want) in [
            (
                "> | a | b |\n> |---|---|\n> | 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "- | a | b |\n  |---|---|\n  | 1 | 2 |\n",
                "- | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "> - | a | b |\n>   |---|---|\n>   | 1 | 2 |\n",
                "> - | a   | b   |\n>   | --- | --- |\n>   | 1   | 2   |\n",
            ),
            (
                "x[^a]\n\n[^a]: | a | b |\n    |---|---|\n    | 1 | 2 |\n",
                "x[^a]\n\n[^a]: | a   | b   |\n    | --- | --- |\n    | 1   | 2   |\n",
            ),
            (
                "> a | b\n> ---|---\n> 1 | 2\n",
                "> a   | b\n> --- | ---\n> 1   | 2\n",
            ),
            (
                "- a | b\n  ---|---\n  1 | 2\n",
                "- a   | b\n  --- | ---\n  1   | 2\n",
            ),
            (
                "> - a | b\n>   ---|---\n>   1 | 2\n",
                "> - a   | b\n>   --- | ---\n>   1   | 2\n",
            ),
            (
                "x[^a]\n\n[^a]: a | b\n    ---|---\n    1 | 2\n",
                "x[^a]\n\n[^a]: a   | b\n    --- | ---\n    1   | 2\n",
            ),
            (
                "> | | b |\n> |---|---|\n> | 1 | 2 |\n",
                "> |     | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "- | | b |\n  |---|---|\n  | 1 | 2 |\n",
                "- |     | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "> q\n|---|---|\n| 1 | 2 |\n",
                "> q\n| --- | --- |\n| 1   | 2   |\n",
            ),
            (
                "- q\n  |---|---|\n  | 1 | 2 |\n",
                "- q\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "Term\n: | a | b |\n  |---|---|\n  | 1 | 2 |\n",
                "Term\n: | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                ">\t| a | b |\n>\t|---|---|\n>\t| 1 | 2 |\n",
                ">\t| a   | b   |\n>\t| --- | --- |\n>\t| 1   | 2   |\n",
            ),
            (
                "-\t| a | b |\n\t|---|---|\n\t| 1 | 2 |\n",
                "-\t| a   | b   |\n\t| --- | --- |\n\t| 1   | 2   |\n",
            ),
            (
                "> | a | b |\n|---|---|\n| 1 | 2 |\n",
                "> | a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
            ),
            (
                "> | a | b |\n> |---|---|\n| 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n| 1   | 2   |\n",
            ),
            (
                "> | a | b |\n> |---|---|\n1 | 2\n",
                "> | a   | b   |\n> | --- | --- |\n1   | 2\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// Checks that each input of `in_each_container(input)` gives the text
    /// of `in_each_container(want)` for the same container.
    fn assert_formats_in_each_container(input: &[&str], want: &[&str]) {
        for ((container, input), (_, want)) in in_each_container(input)
            .into_iter()
            .zip(in_each_container(want))
        {
            let formatted = format(&input);
            assert_eq!(formatted.text, want, "{container}: {input:?}");
            assert!(
                formatted.not_formatted.is_empty(),
                "{container}: {:?}",
                formatted.not_formatted
            );
            assert_eq!(format(&want).text, want, "second format of {container}");
        }
    }

    /// The spaces before a header row line up its pipes with the pipes of
    /// the delimiter row after the rule removes them.
    #[test]
    fn header_indent_is_removed_in_each_container() {
        assert_formats_in_each_container(
            &["   a | b", "---: | ---", "xxxx | y"],
            &["a    | b", "---: | ---", "xxxx | y"],
        );
    }

    #[test]
    fn body_row_indent_is_removed_in_each_container() {
        assert_formats_in_each_container(
            &["| a | b |", "|---|---|", "   | 1 | 2 |"],
            &["| a   | b   |", "| --- | --- |", "| 1   | 2   |"],
        );
    }

    /// The rule removes only the spaces and tabs after the prefix of the
    /// delimiter row. Four spaces before a header row after a paragraph
    /// line do not make indented code: the table interrupts the paragraph.
    #[test]
    fn indent_after_delimiter_row_prefix_is_removed() {
        for (input, want) in [
            (
                ">    a | b\n> ---|---\n> 1|2\n",
                "> a   | b\n> --- | ---\n> 1   | 2\n",
            ),
            (
                "> \t| a |\n> |---|\n> | 1 |\n",
                "> | a   |\n> | --- |\n> | 1   |\n",
            ),
            (
                ">\t | a |\n>\t|---|\n>\t| 1 |\n",
                ">\t| a   |\n>\t| --- |\n>\t| 1   |\n",
            ),
            (
                "Para.\n    a | b\n---|---\n1|2\n",
                "Para.\na   | b\n--- | ---\n1   | 2\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// The header row is in the list item, and the delimiter row is a lazy
    /// continuation line. Without its indent, the header row is out of the
    /// item, so the table keeps the indent of its header row.
    #[test]
    fn header_in_container_with_lazy_delimiter_keeps_its_indent() {
        for (input, want) in [
            (
                "- x\n\n   | a | b |\n|---|---|\n| 1 | 2 |\n",
                "- x\n\n   | a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
            ),
            (
                "- x\n\n  | column | column\n|-:|-----\n|`code` |\n",
                "- x\n\n  | column | column\n| -----: | ------\n| `code` |\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// The spaces and tabs before a delimiter row after the prefix of the
    /// header row go, so that the pipes of the rows line up.
    #[test]
    fn delimiter_row_indent_is_removed_in_each_container() {
        assert_formats_in_each_container(
            &["a | b", "  ---|---", "1 | 2"],
            &["a   | b", "--- | ---", "1   | 2"],
        );
        for (input, want) in [
            (
                "a | b\n   ---|---\n 1 | 2\n",
                "a   | b\n--- | ---\n1   | 2\n",
            ),
            ("a | b\n\t---|---\n1 | 2\n", "a   | b\n--- | ---\n1   | 2\n"),
            (
                "> a | b\n>   ---|---\n> 1 | 2\n",
                "> a   | b\n> --- | ---\n> 1   | 2\n",
            ),
            (
                ">a | b\n> ---|---\n> 1 | 2\n",
                ">a   | b\n>--- | ---\n>1   | 2\n",
            ),
            ("- x\na | b\n  ---|---\n", "- x\na   | b\n--- | ---\n"),
        ] {
            assert_formats(input, want);
        }
    }

    /// A header row on a list marker line keeps its column when the
    /// delimiter row has less indent than the content of the item: the
    /// marker and the spaces after it set the content column of the item.
    #[test]
    fn header_on_list_marker_line_keeps_its_column() {
        for (input, want) in [
            ("-   a | b\n  ---|---\n", "-   a   | b\n  --- | ---\n"),
            (
                "1. a | b\n  ---|---\n  1 | 2\n",
                "1. a   | b\n  --- | ---\n  1   | 2\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// A header row on a footnote marker line keeps its column: the marker
    /// line has 6 columns before the header row, and the other rows have
    /// the indent of 4 columns.
    #[test]
    fn header_on_footnote_marker_line_keeps_its_column() {
        assert_formats(
            "T[^n].\n\n[^n]: a | b\n    ---|---\n    1 | 2\n",
            "T[^n].\n\n[^n]: a   | b\n    --- | ---\n    1   | 2\n",
        );
    }

    /// The table in the list item keeps the indent of its header row, and
    /// the table after it loses the indent of its body row.
    #[test]
    fn each_table_keeps_or_loses_its_indent_alone() {
        assert_formats(
            "- x\n\n   | a | b |\n|---|---|\n| 1 | 2 |\n\nText.\n\n| a | b |\n|---|---|\n   | 1 | 2 |\n",
            "- x\n\n   | a   | b   |\n| --- | --- |\n| 1   | 2   |\n\nText.\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
    }

    #[test]
    fn right_aligned_first_column_has_no_space_before_it() {
        for (input, want, prefix) in [
            (
                "a | b\n--: | -\nxxxx | y\n",
                "a    | b\n---: | ---\nxxxx | y\n",
                "",
            ),
            (
                "T[^n].\n\n[^n]: a | bbbbbb\n    --: | -\n    xxxxx | y\n",
                "T[^n].\n\n[^n]: a     | bbbbbb\n    ----: | ------\n    xxxxx | y\n",
                "[^n]: ",
            ),
        ] {
            assert_formats(input, want);
            let header = want.lines().find(|line| line.starts_with(prefix)).unwrap();
            assert!(header[prefix.len()..].starts_with('a'), "{header:?}");
        }
    }

    #[test]
    fn keeps_leading_pipe_of_one_body_row() {
        assert_formats(
            "a | b\n--|--\n| 1 | 2\nccc | d\n",
            "a   | b\n--- | ---\n| 1   | 2\nccc | d\n",
        );
    }

    /// `\|` at the end of the header is cell text, and `\\|` ends with a
    /// trailing pipe.
    #[test]
    fn keeps_edges_of_header_with_escaped_pipe_at_end() {
        assert_formats(
            "| a | b \\|\n|---|---|\n| 1 | 2 |\n",
            "| a   | b \\|\n| --- | ---- |\n| 1   | 2    |\n",
        );
        assert_formats(
            "| a | b \\\\|\n|---|---|\n| 1 | 2 |\n",
            "| a   | b \\\\ |\n| --- | ---- |\n| 1   | 2    |\n",
        );
    }

    /// The parser drops the cells after the last header column, so the
    /// table gets no edit.
    #[test]
    fn row_with_more_cells_gets_no_edit() {
        assert_reported(
            "| a | b |\n|---|---|\n| 1 | 2 | 3 |\n| 4 | 5 |\n",
            ROW_CHANGED,
        );
        assert_reported("a | b\n---|---\n1 | 2 | 3\n4 | 5\n", ROW_CHANGED);
    }

    /// The report gives the line of the header row in the file.
    #[test]
    fn report_gives_line_of_header_row() {
        assert_reported_at(
            "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 | 3 |\n",
            3,
            ROW_CHANGED,
        );
        assert_reported_at(
            "---\ntitle: x\n---\n| a | b |\n|---|---|\n| 1 | 2 | 3 |\n",
            4,
            ROW_CHANGED,
        );
    }

    #[test]
    fn aligns_table_after_front_matter() {
        assert_formats(
            "---\ntitle: x\n---\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
            "---\ntitle: x\n---\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
    }

    /// Returns true when the tree of `node_ref` has a Table.
    fn has_table(arena: &Arena, node_ref: NodeRef) -> bool {
        matches!(arena[node_ref].kind_data(), KindData::Table(_))
            || arena[node_ref]
                .children(arena)
                .any(|child| has_table(arena, child))
    }

    #[test]
    fn grid_and_multiline_tables_get_no_edit() {
        let tables = [
            "+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+\n",
            "+---+---+\n| 1 | 2 |\n+---+---+\n| 3 | 4 |\n+---+---+\n",
            "-------------\n  Head   Two\n------ ------\n  a      b\n\n  c      d\n-------------\n",
            "------ ------\n  a      b\n\n  c      d\n------ ------\n",
        ];
        for block in tables {
            let quote: String = block
                .lines()
                .map(|line| format!(">{}{line}\n", if line.is_empty() { "" } else { " " }))
                .collect();
            let item: String = block
                .lines()
                .enumerate()
                .map(|(index, line)| match (index, line) {
                    (0, _) => format!("- {line}\n"),
                    (_, "") => "\n".to_string(),
                    _ => format!("  {line}\n"),
                })
                .collect();
            let footnote: String = block
                .lines()
                .map(|line| match line {
                    "" => "\n".to_string(),
                    _ => format!("    {line}\n"),
                })
                .collect();
            for input in [
                format!("P.\n\n{block}"),
                format!("P.\n\n{quote}"),
                format!("P.\n\n{item}"),
                format!("x[^a]\n\n[^a]:\n{footnote}"),
            ] {
                let doc = Document::new(&input).unwrap();
                assert!(has_table(&doc.arena, doc.root), "{input:?}");
                let output = table(&doc);
                assert!(output.edits.is_empty(), "{input:?}: {:?}", output.edits);
                assert!(output.not_formatted.is_empty(), "{input:?}");
            }
        }
    }

    /// A row with fewer cells gets no empty cells. An empty cell with a
    /// space between its pipes is a cell.
    #[test]
    fn rows_with_fewer_cells_keep_their_cells() {
        assert_formats(
            "| a | bb |\n|:-:|--:|\n| 4 |\n|\n| | x |\n",
            "|  a  |  bb |\n| :-: | --: |\n|  4  |\n|\n|     |   x |\n",
        );
    }

    /// `|x||` has one cell and a padding cell without alignment. The pipes
    /// after the last cell stay one run, else the padding cell becomes a
    /// cell with the column alignment.
    #[test]
    fn keeps_empty_cells_without_space_at_row_end() {
        assert_formats(
            "| a | b |\n|---|:-:|\n|x||\n||\n",
            "| a   |  b  |\n| --- | :-: |\n| x   ||\n||\n",
        );
    }

    /// `|x| |` has a real empty last cell, which gets the column width.
    #[test]
    fn pads_empty_last_cell_with_space() {
        assert_formats(
            "| a | b |\n|---|---|\n|x| |\n",
            "| a   | b   |\n| --- | --- |\n| x   |     |\n",
        );
    }

    #[test]
    fn keeps_crlf_in_rows_without_edge_pipes() {
        assert_formats(
            "| a | b |\r\n|---|---|\r\n1 | 2\r\n",
            "| a   | b   |\r\n| --- | --- |\r\n1   | 2\r\n",
        );
        assert_formats(
            "a | b\r\n|---|---|\r\n| 1 | 2 |\r\n",
            "a   | b\r\n| --- | --- |\r\n| 1   | 2   |\r\n",
        );
    }

    #[test]
    fn keeps_crlf_and_removes_trailing_spaces_of_rows() {
        assert_formats(
            "| a | b |\r\n|---|---|\r\n| 1 | 2 |\r\n",
            "| a   | b   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n",
        );
        assert_formats(
            "| a | b |  \n|---|---|\t\n| 1 | 2 |   \n",
            "| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
        assert_formats(
            "| a | b |\n|---|---|\n| 1 | 2 |   ",
            "| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
    }

    #[test]
    fn table_after_caption_is_aligned() {
        assert_formats(
            "Table: Cap\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
            "Table: Cap\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
    }

    #[test]
    fn table_in_fenced_div_is_aligned() {
        assert_formats(
            "::: note\n| a | b |\n|---|---|\n| 1 | 2 |\n:::\n",
            "::: note\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n:::\n",
        );
        assert_formats(
            "::: note\nTable: Cap\n\n| a | b |\n|---|---|\n| 1 | 2 |\n:::\n",
            "::: note\nTable: Cap\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n:::\n",
        );
    }

    /// A table that interrupts a paragraph is aligned. The first header
    /// cell of `a|b` after an empty line has its `pos()` on the empty line.
    #[test]
    fn table_after_paragraph_line_or_empty_line_is_aligned() {
        assert_formats(
            "Para.\n| a | b |\n|---|---|\n| 1 | 2 |\n",
            "Para.\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
        assert_formats(
            "Para.\n\na|b\n-|-\n1|2\n",
            "Para.\n\na   | b\n--- | ---\n1   | 2\n",
        );
    }

    /// The table edit and the edits of the reflow rule and of a whitespace
    /// rule in the same unit all stay.
    #[test]
    fn table_edit_stays_with_other_rules_in_one_unit() {
        let words = "word ".repeat(20);
        let words = words.trim_end();
        let (first, rest) = words.split_at(74);
        assert_formats(
            &format!("- {words}\n  | a | b |\n  |---|---|\n"),
            &format!(
                "- {}\n  {}\n  | a   | b   |\n  | --- | --- |\n",
                first.trim_end(),
                rest.trim_start()
            ),
        );
        assert_formats(
            "# H  \n| a | b |\n|---|---|\n",
            "# H\n| a   | b   |\n| --- | --- |\n",
        );
    }

    /// The pad after a first cell without a leading pipe makes `-|x` a list
    /// item and `1.|x` an ordered list. The table gets no edit.
    #[test]
    fn row_that_starts_a_block_after_padding_is_reported() {
        for input in [
            "-|x\n--|--\n1|2\n",
            "a | b\n--|--\n1.|x\n",
            "2.|x\n--|--\n1|2\n",
            "a | b\n--|--\n+|x\n",
            "a | b\n--|--\n#|x\n",
            "a | b\n--|--\n:|x\n",
            "> -|x\n> --|--\n> 1|2\n",
        ] {
            assert_reported(input, PARSE_CHANGED);
        }
        assert_formats("a | b\n--|--\n2.|x\n", "a   | b\n--- | ---\n2.  | x\n");
    }

    /// The other edits of the list item stay.
    #[test]
    fn row_that_starts_a_block_keeps_other_edits() {
        let words = ["word"; 23].join(" ");
        let input = format!("- a | b\n  --|--\n  -|x\n  \n  {words}\n");
        let formatted = format(&input);
        let want = format!(
            "- a | b\n  --|--\n  -|x\n\n  {}\n  {}\n",
            ["word"; 15].join(" "),
            ["word"; 8].join(" ")
        );
        assert_eq!(formatted.text, want);
        assert_eq!(
            formatted.not_formatted,
            [NotFormatted {
                line: 1,
                reason: PARSE_CHANGED.to_string(),
            }]
        );
    }

    /// A column without a cell that has a `pos()` gets no alignment, so
    /// the delimiter row of the column alignment is different from the
    /// source.
    #[test]
    fn delimiter_row_that_disagrees_with_column_alignment_is_reported() {
        assert_reported("> q\n|---|--:|\n| 1 |\n", DELIMITER_CHANGED);
        assert_reported("> q\n|:-:|--:|\n", DELIMITER_CHANGED);
    }

    /// A header row with fewer cells than the delimiter row gets padding
    /// cells without alignment. The column takes the alignment of its first
    /// cell with a `pos()`.
    #[test]
    fn padding_header_cell_takes_column_alignment_from_body() {
        assert_formats(
            "> q\n|---|--:|\n| 1 | 2 |\n",
            "> q\n| --- | --: |\n| 1   |   2 |\n",
        );
        assert_formats(
            "| a |\n|---|--:|\n| 1 | 2 |\n",
            "| a   |\n| --- | --: |\n| 1   |   2 |\n",
        );
        assert_formats(
            "> q\n|---|--:|:-:|\n| 1 | 2 | 3 |\n",
            "> q\n| --- | --: | :-: |\n| 1   |   2 |  3  |\n",
        );
        assert_formats(
            "> q\n|---|--:|\n| 1 |\n| 1 | 2 |\n",
            "> q\n| --- | --: |\n| 1   |\n| 1   |   2 |\n",
        );
    }

    /// The document check removes no edit of the table rule, and the rule
    /// reports no table of the corpus and of the generator.
    #[test]
    fn table_edits_are_kept_by_the_check() {
        let mut inputs: Vec<(String, String)> = corpus::cases()
            .into_iter()
            .filter(|case| case.expect == corpus::Expect::Same)
            .map(|case| (case.name, case.input))
            .collect();
        inputs.extend((0..case_count()).map(|seed| (format!("seed {seed}"), generate(seed))));
        let mut edits = 0;
        for (name, input) in &inputs {
            let formatted = format_with(input, &[table])
                .unwrap_or_else(|error| panic!("{name}: {input:?}: {error:#}"));
            assert!(
                formatted.not_formatted.is_empty(),
                "{name}: {input:?}: {:?}",
                formatted.not_formatted
            );
            if formatted.text != *input {
                edits += 1;
            }
        }
        assert!(edits > 0);
    }

    /// The table `column` keeps the indent of its header row, because its
    /// delimiter row is a lazy continuation line. The other tables of the
    /// item lose their indent, before and after it.
    #[test]
    fn other_tables_of_a_block_lose_their_indent() {
        for (input, want) in [
            (
                "- x\n\n  | column | column\n|-:|-----\n| 1 | 2\n\n   | c | d |\n  |---|---|\n  | 3 | 4 |\n",
                "- x\n\n  | column | column\n| -----: | ------\n|      1 | 2\n\n  | c   | d   |\n  | --- | --- |\n  | 3   | 4   |\n",
            ),
            (
                "- x\n\n   | c | d |\n  |---|---|\n  | 3 | 4 |\n\n  | column | column\n|-:|-----\n| 1 | 2\n",
                "- x\n\n  | c   | d   |\n  | --- | --- |\n  | 3   | 4   |\n\n  | column | column\n| -----: | ------\n|      1 | 2\n",
            ),
            (
                "- x\n\n   | c | d |\n  |---|---|\n  | 3 | 4 |\n\n  | column | column\n|-:|-----\n| 1 | 2\n\n   | e | f |\n  |---|---|\n  | 5 | 6 |\n",
                "- x\n\n  | c   | d   |\n  | --- | --- |\n  | 3   | 4   |\n\n  | column | column\n| -----: | ------\n|      1 | 2\n\n  | e   | f   |\n  | --- | --- |\n  | 5   | 6   |\n",
            ),
        ] {
            assert_formats(input, want);
        }
    }

    /// Two tables of the item keep the indent of their header rows. The
    /// check judges the first of them in the first parse only, so each table
    /// of the item keeps its indent.
    #[test]
    fn block_with_two_tables_that_keep_their_indent_keeps_each_indent() {
        assert_formats(
            "- x\n\n  | a |\n|---|\n| 1 |\n\n  | b |\n|---|\n| 2 |\n\n   | c | d |\n  |---|---|\n  | 3 | 4 |\n",
            "- x\n\n  | a   |\n| --- |\n| 1   |\n\n  | b   |\n| --- |\n| 2   |\n\n   | c   | d   |\n  | --- | --- |\n  | 3   | 4   |\n",
        );
    }

    /// Two tables of the item keep the indent of their header rows, so the
    /// third table, whose edit removes only the indent of its delimiter row,
    /// keeps that indent too.
    #[test]
    fn delimiter_row_keeps_its_indent_in_a_block_that_keeps_each_indent() {
        assert_formats(
            "- x\n\n  | a |\n|---|\n| 1 |\n\n  | b |\n|---|\n| 2 |\n\n  | c | d |\n    |---|---|\n  | 3 | 4 |\n",
            "- x\n\n  | a   |\n| --- |\n| 1   |\n\n  | b   |\n| --- |\n| 2   |\n\n  | c   | d   |\n    | --- | --- |\n  | 3   | 4   |\n",
        );
    }

    /// The item has two tables that must keep their indent, so each table of
    /// the item keeps its indent. The second parse removes only the edits of
    /// the item, so the table of the other block loses its indent.
    #[test]
    fn other_block_loses_its_indent_after_a_block_that_keeps_each_indent() {
        assert_formats(
            "- x\n\n  | a |\n|---|\n| 1 |\n\n  | b |\n|---|\n| 2 |\n\n   | c | d |\n  |---|---|\n  | 3 | 4 |\n\nText.\n\n| a | b |\n|---|---|\n   | 1 | 2 |\n",
            "- x\n\n  | a   |\n| --- |\n| 1   |\n\n  | b   |\n| --- |\n| 2   |\n\n   | c   | d   |\n  | --- | --- |\n  | 3   | 4   |\n\nText.\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n",
        );
    }
}
