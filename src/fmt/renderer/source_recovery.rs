use std::fmt::Write as _;

use rushdown::ast::{Arena, CodeBlockKind, KindData, NodeRef};

use crate::table_source::{source_line_at_pos, source_tail_at_pos};

/// Returns the raw source text of a link title as the content of a `"..."`
/// title. Backslash escapes and entity references stay as they are. A `"`
/// without a backslash escape gets one.
pub(super) fn escape_md_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut backslashes = 0usize;
    for c in title.chars() {
        if c == '"' && backslashes.is_multiple_of(2) {
            out.push('\\');
        }
        backslashes = if c == '\\' { backslashes + 1 } else { 0 };
        out.push(c);
    }
    out
}

pub(super) fn format_inline_destination(destination: &str) -> String {
    if destination.chars().any(char::is_whitespace) {
        format!("<{destination}>")
    } else {
        destination.to_string()
    }
}

pub(super) fn backtick_fence(content: &str) -> String {
    let mut max_run = 0usize;
    let mut current_run = 0usize;
    for c in content.chars() {
        if c == '`' {
            current_run += 1;
            if current_run > max_run {
                max_run = current_run;
            }
        } else {
            current_run = 0;
        }
    }
    "`".repeat(max_run + 1)
}

pub(super) fn code_span_has_explicit_padding(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> bool {
    let Some(pos) = arena[node_ref].pos() else {
        return false;
    };
    let bytes = source.as_bytes();
    if pos >= bytes.len() || bytes[pos] != b'`' {
        return false;
    }

    let mut open_end = pos;
    while open_end < bytes.len() && bytes[open_end] == b'`' {
        open_end += 1;
    }
    let open_len = open_end - pos;
    if open_len == 0 {
        return false;
    }

    let Some(close_start) = find_backtick_closing_run(bytes, open_end, open_len) else {
        return false;
    };
    let raw_content = &source[open_end..close_start];
    raw_content.starts_with(' ')
        && raw_content.ends_with(' ')
        && raw_content
            .chars()
            .any(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
}

pub(super) fn find_backtick_closing_run(
    bytes: &[u8],
    mut from: usize,
    open_len: usize,
) -> Option<usize> {
    while from < bytes.len() {
        if bytes[from] != b'`' {
            from += 1;
            continue;
        }

        let mut run_end = from;
        while run_end < bytes.len() && bytes[run_end] == b'`' {
            run_end += 1;
        }
        let run_len = run_end - from;

        if run_len == open_len {
            let prev_is_backtick = from > 0 && bytes[from - 1] == b'`';
            let next_is_backtick = run_end < bytes.len() && bytes[run_end] == b'`';
            if !prev_is_backtick && !next_is_backtick {
                return Some(from);
            }
        }

        from = run_end;
    }

    None
}

pub(super) fn render_node_attrs(arena: &Arena, node_ref: NodeRef, source: &str) -> Option<String> {
    let attrs = arena[node_ref].attributes();
    if attrs.is_empty() {
        return None;
    }

    let mut out = String::new();
    out.push('{');
    let mut first = true;

    if let Some(id) = attrs.get("id") {
        write!(out, "#{}", id.str(source)).ok()?;
        first = false;
    }
    if let Some(class) = attrs.get("class") {
        for cls in class
            .str(source)
            .split([' ', '\t', '\r', '\n'])
            .filter(|cls| !cls.is_empty())
        {
            if !first {
                out.push(' ');
            }
            write!(out, ".{cls}").ok()?;
            first = false;
        }
    }

    for (key, value) in attrs.iter() {
        if key == "id" || key == "class" {
            continue;
        }
        if !first {
            out.push(' ');
        }
        let value = value.str(source);
        // Only an unquoted value can have both quote characters. Such a value
        // has no whitespace and no `}`, so it stays valid without quotes.
        let quote = if !value.contains('"') {
            "\""
        } else if !value.contains('\'') {
            "'"
        } else {
            ""
        };
        write!(out, "{key}={quote}{value}{quote}").ok()?;
        first = false;
    }

    out.push('}');
    Some(out)
}

pub(super) fn fenced_div_opening(arena: &Arena, node_ref: NodeRef, source: &str) -> String {
    if let Some(opening) = fenced_div_opening_from_source(arena, node_ref, source) {
        return opening;
    }

    let attrs = arena[node_ref].attributes();
    if attrs.is_empty() {
        return ":::".to_string();
    }

    let id = attrs.get("id").map(|v| v.str(source));
    let class = attrs
        .get("class")
        .map(|v| v.str(source))
        .unwrap_or_default();
    let class_items: Vec<&str> = class
        .split([' ', '\t', '\r', '\n'])
        .filter(|cls| !cls.is_empty())
        .collect();
    let has_other_attrs = attrs.iter().any(|(k, _)| k != "id" && k != "class");

    if id.is_none() && !has_other_attrs && class_items.len() == 1 {
        return format!(":::{}", class_items[0]);
    }

    let attrs_text = render_node_attrs(arena, node_ref, source).unwrap_or_default();
    format!(":::{attrs_text}")
}

pub(super) fn fenced_div_closing_and_trailing_blank_lines(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<(String, usize)> {
    let pos = arena[node_ref].pos()?;
    let opening = source_line_at_pos(source, pos)?;
    let opening_run = parse_colon_fence_opening(opening)?;

    let opening_line_start = source[..pos].rfind('\n').map(|idx| idx + 1).unwrap_or(0);
    let opening_line_end = source[opening_line_start..]
        .find('\n')
        .map(|idx| opening_line_start + idx)
        .unwrap_or(source.len());

    let mut cursor = if opening_line_end < source.len() {
        opening_line_end + 1
    } else {
        opening_line_end
    };
    let mut stack = vec![opening_run];

    while cursor < source.len() {
        let line_end = source[cursor..]
            .find('\n')
            .map(|idx| cursor + idx)
            .unwrap_or(source.len());
        let line = source[cursor..line_end].trim_end_matches('\r');

        if let Some(close_run) = parse_colon_fence_closing(line) {
            if close_run >= *stack.last().unwrap_or(&usize::MAX) {
                stack.pop();
                if stack.is_empty() {
                    let mut blank_lines = 0usize;
                    let mut next = if line_end < source.len() {
                        line_end + 1
                    } else {
                        line_end
                    };
                    while next < source.len() {
                        let next_end = source[next..]
                            .find('\n')
                            .map(|idx| next + idx)
                            .unwrap_or(source.len());
                        let next_line = source[next..next_end].trim_end_matches('\r');
                        if !next_line.trim_matches([' ', '\t']).is_empty() {
                            break;
                        }
                        blank_lines += 1;
                        next = if next_end < source.len() {
                            next_end + 1
                        } else {
                            next_end
                        };
                    }
                    return Some((line.trim_start().to_string(), blank_lines));
                }
            }
        } else if let Some(open_run) = parse_colon_fence_opening(line) {
            stack.push(open_run);
        }

        if line_end == source.len() {
            break;
        }
        cursor = line_end + 1;
    }

    None
}

fn fenced_div_opening_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let pos = arena[node_ref].pos()?;
    let line = source_line_at_pos(source, pos)?;
    let trimmed = line.trim_start();
    trimmed.starts_with(":::").then(|| trimmed.to_string())
}

pub(super) fn opening_fence_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let pos = arena[node_ref].pos()?;
    let line = source_tail_at_pos(source, pos)?;
    parse_opening_fence(line).map(|_| line.to_string())
}

pub(super) fn verbatim_fenced_code_block_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let KindData::CodeBlock(code) = arena[node_ref].kind_data() else {
        return None;
    };
    if !matches!(code.code_block_kind(), CodeBlockKind::Fenced) {
        return None;
    }

    let pos = arena[node_ref].pos()?;
    let start = source[..pos].rfind('\n').map(|idx| idx + 1).unwrap_or(0);
    let opening = source_line_at_pos(source, pos)?;
    let (_, marker, run) = parse_opening_fence_any_indent(opening)?;

    // Each line between the fences starts with `CODE_LINE_MARKER`, so
    // `post_process` keeps the source text of the line.
    let mut block = String::new();
    let mut line_start = start;
    while line_start < source.len() {
        let line_end = source[line_start..]
            .find('\n')
            .map(|idx| line_start + idx)
            .unwrap_or(source.len());
        let next_start = if line_end < source.len() {
            line_end + 1
        } else {
            line_end
        };
        let line = source[line_start..line_end].trim_end_matches('\r');
        if line_start > start && is_fence_close_any_indent(line, marker, run) {
            block.push_str(&source[line_start..next_start]);
            return Some(block);
        }
        if line_start > start {
            block.push_str(super::CODE_LINE_MARKER);
        }
        block.push_str(&source[line_start..next_start]);
        if line_end == source.len() {
            break;
        }
        line_start = next_start;
    }

    None
}

pub(super) fn closing_fence_from_opening(opening: &str) -> Option<String> {
    let (indent, marker, run) = parse_opening_fence(opening)?;
    Some(format!(
        "{}{}",
        " ".repeat(indent),
        marker.to_string().repeat(run)
    ))
}
pub(super) fn caption_prefix_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    block_child: Option<NodeRef>,
    source: &str,
) -> Option<String> {
    let pos = block_child
        .and_then(|child| arena[child].pos())
        .or_else(|| arena[node_ref].pos())?;

    let start = source[..pos].rfind('\n').map(|idx| idx + 1).unwrap_or(0);
    let preceding = source[..start].trim_end_matches(['\n', '\r']);
    let line_start = preceding.rfind('\n').map(|idx| idx + 1).unwrap_or(0);
    let line = preceding.get(line_start..)?;
    let trimmed = line.trim_start();
    let colon = trimmed.find(':')?;
    let prefix = &trimmed[..=colon];
    match prefix.to_ascii_lowercase().as_str() {
        "table:" | "figure:" | "listing:" => Some(prefix.to_string()),
        _ => None,
    }
}

pub(super) fn emphasis_marker_from_source(arena: &Arena, node_ref: NodeRef, source: &str) -> char {
    let Some(pos) = arena[node_ref].pos() else {
        return '*';
    };
    match source.as_bytes().get(pos).copied() {
        Some(b'_') => '_',
        Some(b'*') => '*',
        _ => '*',
    }
}

pub(super) fn hard_line_break_marker(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> &'static str {
    let Some(pos) = arena[node_ref].pos() else {
        return "\\\n";
    };
    let Some(line) = source_line_at_pos(source, pos) else {
        return "\\\n";
    };
    if line.ends_with('\\') {
        "\\\n"
    } else if line.ends_with("  ") {
        "@@FMT_HARD_BREAK_SPACE@@\n"
    } else {
        "\\\n"
    }
}

pub(super) fn original_reference_link(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let start = arena[node_ref].pos()?;
    let first_end = parse_link_bracket(source, start)?;
    let rest = source.get(first_end..)?;

    if rest.starts_with('(') {
        return None;
    }

    let quote_depth = std::iter::successors(arena[node_ref].parent(), |p| arena[*p].parent())
        .filter(|p| matches!(arena[*p].kind_data(), KindData::Blockquote(_)))
        .count();
    let end = if rest.starts_with('[') {
        parse_link_bracket(source, first_end)?
    } else {
        first_end
    };
    source
        .get(start..end)
        .map(|text| collapse_line_breaks(text, quote_depth))
}

/// Removes the container prefix (indent and `quote_depth` quote markers)
/// after each line break. A soft line break becomes one space, so the
/// paragraph wrapper can wrap the link text again. A hard line break stays.
fn collapse_line_breaks(text: &str, quote_depth: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut lines = text.split('\n');
    if let Some(first) = lines.next() {
        out.push_str(first);
    }
    for line in lines {
        if out.ends_with('\\') {
            out.push('\n');
        } else if out.ends_with("  ") {
            out.truncate(out.trim_end_matches([' ', '\t', '\r']).len());
            out.push_str(super::HARD_BREAK_SPACES_MARKER);
            out.push('\n');
        } else {
            out.truncate(out.trim_end_matches([' ', '\t', '\r']).len());
            out.push(' ');
        }
        let mut rest = line.trim_start_matches([' ', '\t']);
        for _ in 0..quote_depth {
            match rest.strip_prefix('>') {
                Some(after) => rest = after.trim_start_matches([' ', '\t']),
                None => break,
            }
        }
        out.push_str(rest);
    }
    out
}

fn parse_link_bracket(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }

    let mut depth = 0usize;
    let mut index = start;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                index = (index + 2).min(bytes.len());
                continue;
            }
            b'[' => depth += 1,
            b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn parse_opening_fence(line: &str) -> Option<(usize, char, usize)> {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    if indent > 3 {
        return None;
    }
    let trimmed = &line[indent..];
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' && marker != ':' {
        return None;
    }
    let run = trimmed.chars().take_while(|c| *c == marker).count();
    (run >= 3).then_some((indent, marker, run))
}

fn parse_colon_fence_opening(line: &str) -> Option<usize> {
    let (_, marker, run) = parse_opening_fence(line)?;
    (marker == ':').then_some(run)
}

fn parse_colon_fence_closing(line: &str) -> Option<usize> {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    if indent > 3 {
        return None;
    }
    let trimmed = &line[indent..];
    let run = parse_colon_fence_opening(trimmed)?;
    trimmed[run..]
        .chars()
        .all(|c| c == ' ' || c == '\t')
        .then_some(run)
}

fn parse_opening_fence_any_indent(line: &str) -> Option<(usize, char, usize)> {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    let trimmed = &line[indent..];
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let run = trimmed.chars().take_while(|c| *c == marker).count();
    (run >= 3).then_some((indent, marker, run))
}

fn is_fence_close_any_indent(line: &str, marker: char, open_len: usize) -> bool {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    let trimmed = &line[indent..];
    let run = trimmed.chars().take_while(|c| *c == marker).count();
    if run < open_len {
        return false;
    }
    trimmed[run..].chars().all(|c| c == ' ' || c == '\t')
}

pub(super) fn definition_prefix_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let pos = arena[node_ref].pos()?;
    let tail = source_tail_at_pos(source, pos)?;
    let colon = tail.find(':')?;
    if colon > 3 {
        return None;
    }

    let whitespace_len = tail[colon + 1..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .count();
    if whitespace_len == 0 {
        return Some(tail[..=colon].to_string());
    }

    Some(tail[..colon + 1 + whitespace_len].to_string())
}

pub(super) fn definition_child_indent_from_source(
    arena: &Arena,
    def_ref: NodeRef,
    child_ref: NodeRef,
    source: &str,
) -> Option<String> {
    let def_pos = arena[def_ref].pos()?;
    let def_line_start = source[..def_pos]
        .rfind('\n')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let def_indent = source[def_line_start..def_pos].chars().count();

    let child_pos = arena[child_ref].pos()?;
    let child_line = source_line_at_pos(source, child_pos)?;
    let child_indent = child_line.chars().take_while(|c| *c == ' ').count();

    Some(" ".repeat(child_indent.saturating_sub(def_indent)))
}

pub(super) fn footnote_has_inline_body(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
) -> Option<bool> {
    let pos = arena[node_ref].pos()?;
    let tail = source_tail_at_pos(source, pos)?;
    let colon = tail.find(':')?;
    Some(
        !tail[colon + 1..]
            .trim_matches([' ', '\t', '\r', '\n'])
            .is_empty(),
    )
}
