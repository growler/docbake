use std::collections::HashSet;

/// Adds `prefix` to each `id` of `svg` and to each reference to such an id,
/// so that `svg` can be in one page with a copy that has the same ids.
///
/// These references change when the SVG defines the id: `href` and
/// `xlink:href` with `#id`, `url(#id)` in attributes and in `<style>`, the
/// ids in `aria-labelledby` and `aria-describedby`, and `#id` selectors in
/// `<style>`. A reference to another id goes to the page and does not change.
/// The new text is a prefix, because Mermaid has style rules that match the
/// end of an id (`[id$="-arrowhead"]`).
pub(super) fn prefix_ids(svg: String, prefix: &str) -> String {
    let mut found = IdPositions::default();
    find_ids(&svg, &mut found);
    if found.defined.is_empty() {
        return svg;
    }
    let mut out = String::with_capacity(svg.len() + found.names.len() * prefix.len());
    let mut copied = 0;
    for (pos, name) in found.names {
        if found.defined.contains(name) {
            out.push_str(&svg[copied..pos]);
            out.push_str(prefix);
            copied = pos;
        }
    }
    out.push_str(&svg[copied..]);
    out
}

/// The ids in an SVG text.
#[derive(Default)]
struct IdPositions<'a> {
    /// The values of the `id` attributes.
    defined: HashSet<&'a str>,
    /// The byte position and the text of each id and of each possible
    /// reference, in text order.
    names: Vec<(usize, &'a str)>,
}

/// Finds the ids and the references in the tags and in the `<style>`
/// elements. Comments, processing instructions, and text are skipped.
fn find_ids<'a>(svg: &'a str, found: &mut IdPositions<'a>) {
    let mut pos = 0;
    while let Some(start) = svg[pos..].find('<') {
        pos += start;
        let rest = &svg[pos..];
        let skipped = [
            ("<!--", "-->"),
            ("<![CDATA[", "]]>"),
            ("<?", "?>"),
            ("<!", ">"),
            ("</", ">"),
        ]
        .into_iter()
        .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skipped {
            match rest[open.len()..].find(close) {
                Some(end) => pos += open.len() + end + close.len(),
                None => return,
            }
            continue;
        }
        let name_end = rest[1..]
            .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
            .map_or(rest.len(), |end| 1 + end);
        let name = &rest[1..name_end];
        let Some(tag_end) = find_attribute_ids(svg, pos + name_end, found) else {
            return;
        };
        pos = tag_end;
        if svg[..pos].ends_with("/>") {
            continue;
        }
        let close = match name {
            "style" => "</style",
            "script" => "</script",
            _ => continue,
        };
        let len = svg[pos..].find(close).unwrap_or(svg.len() - pos);
        if name == "style" {
            find_hash_references(svg, pos, pos + len, true, found);
        }
        pos += len;
    }
}

/// Reads the attributes of a tag from `pos`, the end of the element name.
/// Gives the position after the `>` of the tag, or `None` when the tag has
/// no end.
fn find_attribute_ids<'a>(
    svg: &'a str,
    mut pos: usize,
    found: &mut IdPositions<'a>,
) -> Option<usize> {
    loop {
        pos += svg[pos..].find(|c: char| !c.is_ascii_whitespace() && c != '/')?;
        if svg[pos..].starts_with('>') {
            return Some(pos + 1);
        }
        let name_start = pos;
        // The first character is part of the name, also when it is `=`.
        pos += svg[pos..].chars().next()?.len_utf8();
        pos +=
            svg[pos..].find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '/' | '>'))?;
        let name = &svg[name_start..pos];
        let after_name = pos + svg[pos..].find(|c: char| !c.is_ascii_whitespace())?;
        if !svg[after_name..].starts_with('=') {
            continue;
        }
        pos = after_name + 1;
        pos += svg[pos..].find(|c: char| !c.is_ascii_whitespace())?;
        let quote = svg[pos..].chars().next()?;
        let quoted = quote == '"' || quote == '\'';
        pos += usize::from(quoted);
        let end = pos
            + svg[pos..].find(|c: char| match quoted {
                true => c == quote,
                false => c.is_ascii_whitespace() || c == '>',
            })?;
        let value = &svg[pos..end];
        match name {
            "id" if !value.is_empty() => {
                found.defined.insert(value);
                found.names.push((pos, value));
            }
            "href" | "xlink:href" => {
                if let Some(id) = value.strip_prefix('#') {
                    found.names.push((pos + 1, id));
                }
            }
            "aria-labelledby" | "aria-describedby" => {
                for id in value.split_ascii_whitespace() {
                    let offset = id.as_ptr() as usize - value.as_ptr() as usize;
                    found.names.push((pos + offset, id));
                }
            }
            _ => find_hash_references(svg, pos, end, false, found),
        }
        pos = end + usize::from(quoted);
    }
}

/// Finds each `url(#id)` in `svg[start..end]`, and with `selectors` also each
/// `#id` in a selector of a style rule.
fn find_hash_references<'a>(
    svg: &'a str,
    start: usize,
    end: usize,
    selectors: bool,
    found: &mut IdPositions<'a>,
) {
    let text = &svg[start..end];
    for (hash, _) in text.match_indices('#') {
        let rest = &text[hash + 1..];
        let before = text[..hash].trim_end();
        let before = ["\"", "'", "&quot;", "&apos;", "&#39;"]
            .into_iter()
            .find_map(|quote| before.strip_suffix(quote))
            .unwrap_or(before)
            .trim_end();
        let id_end = if before.ends_with("url(") {
            rest.find(|c: char| c.is_ascii_whitespace() || matches!(c, ')' | '"' | '\'' | '&'))
        } else if selectors && in_selector(rest) {
            rest.find(|c: char| c.is_ascii() && !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        } else {
            continue;
        };
        found
            .names
            .push((start + hash + 1, &rest[..id_end.unwrap_or(rest.len())]));
    }
}

/// `true` when the style text before `rest` is in a selector: a `{` comes
/// before the end of a declaration. A colour such as `#fff` is in a
/// declaration. The `;` of a character reference (`&gt;`) ends nothing.
fn in_selector(rest: &str) -> bool {
    for (pos, _) in rest.match_indices(['{', ';', '}']) {
        let is_reference = rest[pos..].starts_with(';')
            && rest[..pos]
                .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '#')
                .ends_with('&');
        if !is_reference {
            return rest[pos..].starts_with('{');
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::prefix_ids;

    fn dark(svg: &str) -> String {
        prefix_ids(svg.to_string(), "dark-")
    }

    #[test]
    fn ids_and_references_get_the_prefix() {
        for (input, expected) in [
            (r##"<g id="a"/>"##, r##"<g id="dark-a"/>"##),
            (r##"<g id='a'></g>"##, r##"<g id='dark-a'></g>"##),
            (
                r##"<use href="#a"/><g id="a"/>"##,
                r##"<use href="#dark-a"/><g id="dark-a"/>"##,
            ),
            (
                r##"<g id="a"/><use xlink:href="#a"/>"##,
                r##"<g id="dark-a"/><use xlink:href="#dark-a"/>"##,
            ),
            (
                r##"<g id="a"/><path marker-end="url(#a)" style="fill: url('#a')"/>"##,
                r##"<g id="dark-a"/><path marker-end="url(#dark-a)" style="fill: url('#dark-a')"/>"##,
            ),
            (
                r##"<g id="a"/><path style="fill: url(&quot;#a&quot;)"/>"##,
                r##"<g id="dark-a"/><path style="fill: url(&quot;#dark-a&quot;)"/>"##,
            ),
            (
                r##"<svg aria-labelledby="t  d x" aria-describedby="d"><title id="t"/><desc id="d"/></svg>"##,
                r##"<svg aria-labelledby="dark-t  dark-d x" aria-describedby="dark-d"><title id="dark-t"/><desc id="dark-d"/></svg>"##,
            ),
        ] {
            assert_eq!(dark(input), expected);
        }
    }

    #[test]
    fn style_selectors_change_and_colours_stay() {
        assert_eq!(
            dark(
                "<svg id=\"fff\"><style>#fff .a,#fff>b{fill:#fff;stroke:#fff}\
                 @media print{#fff{color:#fff}}.m{marker:url(#fff)}#fff-x{}</style></svg>"
            ),
            "<svg id=\"dark-fff\"><style>#dark-fff .a,#dark-fff>b{fill:#fff;stroke:#fff}\
             @media print{#dark-fff{color:#fff}}.m{marker:url(#dark-fff)}#fff-x{}</style></svg>"
        );
    }

    #[test]
    fn style_selector_with_a_character_reference_changes() {
        assert_eq!(
            dark("<svg id=\"a\"><style>#a text&gt;tspan,#a&#62;b{fill:#a;}</style></svg>"),
            "<svg id=\"dark-a\"><style>#dark-a text&gt;tspan,#dark-a&#62;b{fill:#a;}</style></svg>"
        );
    }

    #[test]
    fn end_of_id_selectors_still_match() {
        let svg = dark(
            r##"<svg id="m"><style>#m [id$="-arrowhead"] path{fill:red}</style><marker id="m-arrowhead"/></svg>"##,
        );
        assert!(
            svg.contains(r##"#dark-m [id$="-arrowhead"] path"##),
            "{svg}"
        );
        assert!(svg.contains(r##"id="dark-m-arrowhead""##), "{svg}");
    }

    #[test]
    fn text_and_references_to_the_page_stay() {
        let rest = concat!(
            "<?plantuml id=\"a\"?><!-- <g id=\"a\"> --><a href=\"#sec\" title=\"x > #a id='a'\">",
            "<text data-id=\"a\" fill=\"#a\">id=\"a\" url(#a) é</text></a>",
            "<image href=\"data:x;base64,#a\"/><style><![CDATA[.a{fill:#a}]]></style>",
        );
        assert_eq!(
            dark(&format!("<svg id=\"a\">{rest}</svg>")),
            format!("<svg id=\"dark-a\">{rest}</svg>")
        );
    }

    #[test]
    fn svg_without_ids_does_not_change() {
        let svg = String::from("<svg><use href=\"#a\"/></svg>");
        let pointer = svg.as_ptr();
        let same = prefix_ids(svg, "dark-");
        assert_eq!(same.as_ptr(), pointer);
        for broken in ["<svg id=\"a", "<svg id", "<", "<!-- "] {
            assert_eq!(dark(broken), broken);
        }
    }
}
