// ============================================================================
// Theme application helpers
// ============================================================================

use super::{DiagramThemes, DiagramType};

/// Apply a PlantUML theme to a diagram source.
///
/// The theme content is inserted right after the first `@start*` line
/// (e.g. `@startuml`, `@startmindmap`).  Returns the source unchanged
/// when `theme` is `None`.
pub(crate) fn apply_plantuml_theme(src: &str, theme: Option<&str>) -> String {
    let Some(content) = theme else {
        return src.to_string();
    };
    if content.is_empty() {
        return src.to_string();
    }
    // Insert after the first line (@startuml, @startsalt, etc.)
    if let Some(pos) = src.find('\n') {
        let mut out = String::with_capacity(src.len() + content.len() + 1);
        out.push_str(&src[..pos + 1]);
        out.push_str(content);
        if !content.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&src[pos + 1..]);
        out
    } else {
        // Single-line source (unusual) — append theme.
        format!("{src}\n{content}")
    }
}

/// The YAML front matter of a Mermaid source.
struct MermaidFrontMatter<'a> {
    /// The front matter with both `---` lines.
    block: &'a str,
    yaml: &'a str,
    /// The source after the front matter.
    body: &'a str,
}

/// Find the YAML front matter of a Mermaid source.  Blank lines can come
/// before it, and its `---` lines can have the same indentation.
fn mermaid_front_matter(src: &str) -> Option<MermaidFrontMatter<'_>> {
    let mut start = 0;
    let mut lines = src.split_inclusive('\n');
    let first = lines.find(|line| {
        let blank = line.trim().is_empty();
        if blank {
            start += line.len();
        }
        !blank
    })?;
    if first.trim() != "---" {
        return None;
    }
    let src = &src[start..];
    let mut end = first.len();
    for line in lines {
        let yaml = &src[first.len()..end];
        end += line.len();
        if line.trim_end() == first.trim_end() && line.ends_with('\n') {
            let (block, body) = src.split_at(end);
            return Some(MermaidFrontMatter { block, yaml, body });
        }
    }
    None
}

/// Return `true` when the front matter has the top-level key `config`.
fn has_config(yaml: &str) -> bool {
    match serde_yaml::from_str::<serde_yaml::Value>(yaml) {
        Ok(value) => value.get("config").is_some(),
        Err(_) => yaml.lines().any(|line| line.starts_with("config:")),
    }
}

/// Return `true` when the Mermaid source has colours that the theme does not
/// change: it has its own settings, or its diagram type has colours without a
/// theme variable.
fn has_mermaid_colours(src: &str) -> bool {
    let front_matter = mermaid_front_matter(src);
    let diagram = skip_mermaid_comments(front_matter.as_ref().map_or(src, |found| found.body));
    // White space can come before `init`.
    src.split("%%{")
        .skip(1)
        .any(|directive| directive.trim_start().starts_with("init"))
        || front_matter
            .as_ref()
            .is_some_and(|found| !found.block.starts_with("---") || has_config(found.yaml))
        || diagram.starts_with("C4")
        || diagram.starts_with("sankey")
}

/// Return `src` from the diagram type, without the blank lines, comments, and
/// directives before it.
fn skip_mermaid_comments(src: &str) -> &str {
    let mut rest = src.trim_start();
    while let Some(comment) = rest.strip_prefix("%%") {
        let end = if comment.starts_with('{') {
            "}%%"
        } else {
            "\n"
        };
        rest = comment
            .split_once(end)
            .map_or("", |(_, rest)| rest.trim_start());
    }
    rest
}

/// Return `true` when the theme sets the colours of the full PlantUML output.
///
/// The theme goes after the first line, so this line must be the only
/// `@start` line.  The source must not select a theme, and its diagram type
/// must not ignore the style rules.
fn takes_plantuml_theme(src: &str) -> bool {
    const IGNORE_STYLE: [&str; 4] = ["@startsalt", "@startditaa", "@startmath", "@startlatex"];
    let mut lines = src.lines().map(str::trim);
    let first = lines.next().unwrap_or_default();
    first.starts_with("@start")
        && !IGNORE_STYLE.iter().any(|name| first.starts_with(name))
        && !lines.any(|line| line.starts_with("@start") || line.starts_with("!theme"))
}

/// Return `true` when `themes`, the themes for the dark colour mode, set the
/// colours of the diagram.  `src` is the source text of the diagram.
pub(super) fn takes_dark_theme(kind: DiagramType, src: &str, themes: &DiagramThemes) -> bool {
    let has_theme = themes.for_kind(kind).is_some_and(|text| !text.is_empty());
    match kind {
        DiagramType::DrawIo => true,
        DiagramType::Typst => false,
        DiagramType::PlantUml => has_theme && takes_plantuml_theme(src),
        DiagramType::Mermaid => has_theme && !has_mermaid_colours(src),
        // A `theme-id` in the source replaces the one of the theme.
        DiagramType::D2 => has_theme && !src.contains("theme-id"),
    }
}

/// Apply a Mermaid theme to a diagram source.
///
/// The theme content (typically a `%%{init: ...}%%` directive) is inserted
/// before the diagram source, after its YAML front matter.  Blank lines before
/// the front matter are removed, because `mmdc` finds it only at the start of
/// the source.  If the source already contains `%%{init`, or its front matter
/// has the key `config`, the theme is skipped, because it would replace these
/// settings.  Indented front matter also gets no theme.  Returns the source
/// unchanged when `theme` is `None`.
pub(crate) fn apply_mermaid_theme(src: &str, theme: Option<&str>) -> String {
    let Some(content) = theme else {
        return src.to_string();
    };
    if content.is_empty() {
        return src.to_string();
    }
    // Don't clobber an existing init directive.
    if src.contains("%%{init") {
        return src.to_string();
    }
    let (front_matter, body) = match mermaid_front_matter(src) {
        Some(found) if !found.block.starts_with("---") => return src.to_string(),
        Some(found) if has_config(found.yaml) => return format!("{}{}", found.block, found.body),
        Some(found) => (found.block, found.body),
        None => ("", src),
    };
    let mut out = String::with_capacity(src.len() + content.len() + 1);
    out.push_str(front_matter);
    out.push_str(content);
    if !content.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(body);
    out
}

/// Apply a D2 theme to a diagram source.
///
/// The theme content is prepended before the diagram source.  Returns
/// the source unchanged when `theme` is `None`.
pub(crate) fn apply_d2_theme(src: &str, theme: Option<&str>) -> String {
    let Some(content) = theme else {
        return src.to_string();
    };
    if content.is_empty() {
        return src.to_string();
    }
    let mut out = String::with_capacity(src.len() + content.len() + 1);
    out.push_str(content);
    if !content.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(src);
    out
}
