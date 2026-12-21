//! Glossary file: the terms of a document and their translations.

use std::fs;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use rushdown::ast::{
    walk, Arena, CodeBlockKind, KindData, LinkKind, NodeRef, NodeType, TextQualifier, WalkStatus,
};
use rushdown::text::{Lines, Segment as SourceLine};
use rushdown_definition_list::{DefinitionList, Term, TermDefinition};
use serde_json::{Map as JsonMap, Value as JsonValue};

use super::front_matter;
use crate::caption::detect_caption_prefix;
use crate::graph::build::remove_front_matter_block;
use crate::graph::resolve::{byte_offset_to_line, destination_byte_offset, resolve_base_path};
use crate::lang::is_language_tag;
use crate::markdown::markdown_parser;

/// The content of a glossary file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Glossary {
    /// Text before the first entry, without the language blocks. Empty when
    /// the file has no such text.
    pub(crate) preamble: String,
    /// Language blocks of the preamble, in file order.
    pub(crate) preamble_blocks: Vec<Instructions>,
    /// Entries, in file order.
    pub(crate) entries: Vec<Entry>,
}

impl Glossary {
    /// Returns the preamble block for the language `lang`.
    ///
    /// The lookup uses `lang`, then `lang` without its last subtag at each
    /// step, then `*`. The result is the block of the first of these tags
    /// that a block has. The compare ignores ASCII letter case. The order of
    /// the blocks in the file has no effect. `None` means that the preamble
    /// has no block for the language.
    pub(crate) fn instructions(&self, lang: &str) -> Option<&Instructions> {
        lookup_tags(lang).find_map(|tag| {
            self.preamble_blocks
                .iter()
                .find(|block| block.tag.eq_ignore_ascii_case(tag))
        })
    }
}

/// A language block of the preamble: instructions for one language.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Instructions {
    /// Language tag as written, or `*` for all languages.
    pub(crate) tag: String,
    /// Source text of the description without its content indent. A line
    /// break is `\n`.
    pub(crate) text: String,
}

/// An entry of the glossary: a source term and its translations.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Forms of the source term, in heading order.
    pub(crate) source_forms: Vec<String>,
    /// Text between the heading and the first language block. Empty when
    /// the entry has no such text.
    pub(crate) note: String,
    /// Language blocks, in file order.
    pub(crate) blocks: Vec<Translations>,
    /// True when the `*` block has a preferred or allowed form that is equal
    /// to a source form.
    pub(crate) do_not_translate: bool,
}

impl Entry {
    /// Returns the language block for the language `lang`.
    ///
    /// The lookup uses `lang`, then `lang` without its last subtag at each
    /// step, then `*`. The result is the block of the first of these tags
    /// that a block has. The compare ignores ASCII letter case. The order of
    /// the blocks in the file has no effect. `None` means that the entry
    /// does not apply to the language.
    pub(crate) fn translations(&self, lang: &str) -> Option<&Translations> {
        lookup_tags(lang).find_map(|tag| {
            self.blocks
                .iter()
                .find(|block| block.tag.eq_ignore_ascii_case(tag))
        })
    }
}

/// A language block of an entry: the translations for one language.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Translations {
    /// Language tag as written, or `*` for all languages.
    pub(crate) tag: String,
    /// Preferred translation: the first line of the block.
    pub(crate) preferred: String,
    /// Allowed forms: the further lines that do not start with `!`.
    pub(crate) allowed: Vec<String>,
    /// Forbidden forms: the further lines that start with `!`, without the
    /// `!`.
    pub(crate) forbidden: Vec<String>,
}

/// Returns the tags that select a language block for the language `lang`,
/// in lookup order: `lang`, then `lang` without its last subtag at each
/// step, then `*`.
fn lookup_tags(lang: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(lang), |tag| {
        tag.rsplit_once('-').map(|(parent, _)| parent)
    })
    .chain(std::iter::once("*"))
}

/// Returns a matcher that tells whether one of `forms` occurs in a text.
///
/// - Boundary: a match has no word character directly before it and no
///   word character directly after it. A word character is a Unicode
///   letter, mark, or decimal digit, or connector punctuation such as `_`.
/// - Letter case: a form with an uppercase letter matches only text with
///   the same letter case. A form with no uppercase letter matches text in
///   each letter case. This match uses simple Unicode case folding
///   (one-to-one letter pairs), so `straße` does not match `STRASSE`. Each
///   form of the list keeps its rule.
/// - Whitespace: each whitespace run inside a form matches one or more
///   whitespace characters, for example a line break or a no-break space.
///   Whitespace at the start or the end of a form is ignored.
///
/// A form with no non-whitespace character is not used. The matcher of a
/// list with no usable form matches nothing.
///
/// The matched text does not identify the form, because the first form in
/// list order that matches at a position gives the match. The forms `C` and
/// `C#` find `C` in `C# code`.
pub(crate) fn matcher<S: AsRef<str>>(forms: impl IntoIterator<Item = S>) -> Result<Regex> {
    let alternatives: Vec<String> = forms
        .into_iter()
        .filter_map(|form| {
            let form = form.as_ref();
            let parts: Vec<String> = form.split_whitespace().map(regex::escape).collect();
            if parts.is_empty() {
                return None;
            }
            let alternative = parts.join(r"\s+");
            Some(if form.chars().any(char::is_uppercase) {
                alternative
            } else {
                format!("(?i:{alternative})")
            })
        })
        .collect();
    let pattern = if alternatives.is_empty() {
        // An empty character class: it matches nothing, not even the empty
        // text.
        "[a&&b]".to_string()
    } else {
        format!(
            r"\b{{start-half}}(?:{})\b{{end-half}}",
            alternatives.join("|")
        )
    };
    Regex::new(&pattern).context("glossary: cannot build the matcher of a term")
}

/// A text segment of a Markdown file where the term search applies.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Segment {
    /// The text of the segment.
    pub(crate) text: String,
    /// The 1-based line in the file.
    pub(crate) line: usize,
}

/// Returns the text segments of a Markdown file where the term search
/// applies.
///
/// `text` is the full text of the file, with its front matter. A front
/// matter block that `front_matter::split` rejects is an error.
///
/// - Front matter: the front matter is the block that `front_matter::split`
///   finds. The values of the `title`, `subtitle`, and `abstract` keys come
///   first, in this order. Each value that is a string is one segment. The
///   function does not read the value as Markdown.
/// - Body: the text after the front matter is Markdown. The Markdown parser
///   reads it with one line break before it, and thus reads no metadata
///   block at its start.
/// - Block: the unit is the innermost block that holds the text, for
///   example a paragraph, a heading, a table cell, or a definition term.
///   Text does not join across two such blocks. Thus a list item with two
///   paragraphs gives two segments. The segments are in document order.
///   In a table, this order is cell by cell, thus a later segment can have
///   a smaller line.
/// - Inline markup: text in emphasis or in another inline span, the text
///   of a link, and the alternative text of an image join the segment.
/// - Line break: a soft or hard line break in a block is one `\n` in the
///   segment.
/// - Divider: inline code, an inline HTML tag, and an autolink end the
///   segment. Their text is not in a segment.
/// - Excluded text: code blocks (diagram code blocks included), HTML
///   blocks, link targets, and the titles of links and images are not in a
///   segment.
/// - Caption prefix: the prefix is one of `Table:`, `table:`, `Figure:`,
///   `figure:`, `Listing:`, and `listing:`. The prefix at the start of a
///   paragraph is not in the segment. This rule applies to each such
///   paragraph, with or without a block that the caption can apply to.
///   Whitespace after the prefix can stay at the start of the segment. A
///   prefix at another position, in a heading, or in a table cell is text.
/// - Caption attributes: this rule applies to the last segment of a
///   paragraph that starts with a caption prefix. When this segment ends
///   with `}`, the text from its last `{` to its end and the whitespace
///   before this text are not in the segment. The function does not
///   examine the text between the two characters. A `{...}` block at
///   another position stays in the segment.
///
/// A segment of the body holds the text as written in the file: a
/// backslash escape and a character reference stay as they are. The
/// function does not trim a segment. A segment with no non-whitespace
/// character is not in the result. This rule applies to a front matter
/// value also.
///
/// Line: the line of a front matter value is 1. The line of a body segment
/// is the file line of the first text of the segment with a non-whitespace
/// character.
pub(crate) fn searchable_text(text: &str) -> Result<Vec<Segment>> {
    let (front_matter, body) = front_matter::split(text)?;
    let mut segments: Vec<Segment> = front_matter::TRANSLATABLE
        .iter()
        .filter_map(|&key| front_matter.get(key)?.as_str())
        .map(|value| Segment {
            text: value.to_string(),
            line: 1,
        })
        .collect();
    // One line break comes before the body. The metadata parser of the
    // Markdown parser opens only on the first line of its input, thus it
    // does not read a line of `-` characters at the start of the body as
    // metadata.
    let source = format!("\n{body}");
    // The body is the end of `text`. A position in `source` is one byte
    // after the same character in the body. Position 0 is the added line
    // break.
    let front_len = text.len() - body.len();
    let file_line =
        |position: usize| byte_offset_to_line(text, (front_len + position).saturating_sub(1));
    let (arena, doc_ref) =
        markdown_parser().parse(&source, rushdown::parser::ParseOptions::default());
    let mut segment = String::new();
    // The line of the first text of `segment` with a non-whitespace
    // character.
    let mut line = None;
    // True from the caption prefix of a paragraph to the end of this
    // paragraph.
    let mut caption = false;
    walk(&arena, doc_ref, &mut |arena: &Arena,
                                node_ref: NodeRef,
                                entering: bool|
     -> Result<
        WalkStatus,
        std::convert::Infallible,
    > {
        let node = &arena[node_ref];
        let mut status = WalkStatus::Continue;
        let divides = match node.kind_data() {
            KindData::Text(value) => {
                if entering {
                    let content = value.value().str(&source);
                    let starts_paragraph = node.previous_sibling().is_none()
                        && node.parent().is_some_and(|parent| {
                            matches!(arena[parent].kind_data(), KindData::Paragraph(_))
                        });
                    let skip = match detect_caption_prefix(&content) {
                        Some((_, skip)) if starts_paragraph => {
                            caption = true;
                            skip
                        }
                        _ => 0,
                    };
                    // A text with no non-whitespace character, for example
                    // the text between inline code and a line break, gives
                    // no line.
                    if line.is_none() && !content[skip..].trim().is_empty() {
                        line = destination_byte_offset(value.value()).map(file_line);
                    }
                    segment.push_str(&content[skip..]);
                    if value.has_qualifiers(TextQualifier::SOFT_LINE_BREAK)
                        || value.has_qualifiers(TextQualifier::HARD_LINE_BREAK)
                    {
                        segment.push('\n');
                    }
                }
                false
            }
            KindData::Link(link) if matches!(link.link_kind(), LinkKind::Auto(_)) => {
                status = WalkStatus::SkipChildren;
                true
            }
            KindData::CodeSpan(_) | KindData::RawHtml(_) => true,
            KindData::Paragraph(_) => {
                if !entering && std::mem::take(&mut caption) {
                    segment.truncate(without_trailing_braces(&segment).len());
                }
                true
            }
            data => data.typ() != NodeType::Inline,
        };
        if divides {
            segments.push(Segment {
                text: std::mem::take(&mut segment),
                // A text with no position comes only from a transform, and
                // this function runs no transform. The text of an extended
                // autolink is not in a segment.
                line: line.take().unwrap_or(1),
            });
        }
        Ok(status)
    })
    // The callback gives no error, and each node is in the arena.
    .expect("walk failed");
    segments.retain(|segment| !segment.text.trim().is_empty());
    Ok(segments)
}

/// Returns `segment` without a `{...}` block at its end.
///
/// When `segment` ends with `}`, the result ends before the last `{` and
/// before the whitespace in front of it. A segment that does not end with
/// `}`, and a segment with no `{`, stay as they are.
fn without_trailing_braces(segment: &str) -> &str {
    if !segment.ends_with('}') {
        return segment;
    }
    match segment.rfind('{') {
        Some(start) => segment[..start].trim_end(),
        None => segment,
    }
}

/// Returns the entries of `glossary` that apply to the Markdown file
/// `source_text` and to the language `lang`, in glossary order.
///
/// An entry applies when it has a language block for `lang` and when one of
/// its source forms occurs in a segment that `searchable_text` gives for
/// `source_text`. Each item of the result is the entry and this language
/// block. `translations` gives the rule that selects the block, and
/// `matcher` gives the rules of the match.
pub(crate) fn glossary_terms<'a>(
    source_text: &str,
    glossary: &'a Glossary,
    lang: &str,
) -> Result<Vec<(&'a Entry, &'a Translations)>> {
    let segments = searchable_text(source_text)?;
    let mut terms = Vec::new();
    for entry in &glossary.entries {
        let Some(translations) = entry.translations(lang) else {
            continue;
        };
        let matcher = matcher(&entry.source_forms)?;
        if segments
            .iter()
            .any(|segment| matcher.is_match(&segment.text))
        {
            terms.push((entry, translations));
        }
    }
    Ok(terms)
}

/// Reads the glossary that the `glossary` key of `metadata` names.
///
/// Without the key, the result is `None`. A relative path resolves from
/// `source_dir`. A path that starts with `/` resolves from `base_dir`.
///
/// A value that is not a string, an empty string, a path that does not
/// exist, a path outside `base_dir`, a file that cannot be read, and a file
/// that `parse` rejects are errors.
pub(crate) fn load(
    metadata: &JsonMap<String, JsonValue>,
    base_dir: &Path,
    source_dir: &Path,
) -> Result<Option<Glossary>> {
    let Some(value) = metadata.get("glossary") else {
        return Ok(None);
    };
    let Some(value) = value.as_str().filter(|value| !value.is_empty()) else {
        bail!("glossary: the value must be a path to a glossary file");
    };
    let path = resolve_base_path(base_dir, source_dir, value)
        .with_context(|| format!("glossary: cannot use {value}"))?;
    let text =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    parse(&path, &text).map(Some)
}

/// Reads the text of a glossary file.
///
/// `path` is the path of the file. The function uses it only in error
/// messages. An error message has the form `<path>:<line>: <message>`. The
/// first line has the number 1.
///
/// The file is Markdown. The function removes one byte order mark at the
/// start of the text. Then it reads the text with the Markdown parser of
/// the documents and examines the top-level blocks in order.
///
/// A metadata block at the start of the text is YAML front matter. The
/// block starts when the first line has only `-` characters. It ends at the
/// next such line, or at the end of the text when no such line follows. The
/// function does not use its keys.
///
/// The file has an optional preamble, then the entries. The preamble is
/// text, then language blocks. An entry is a level 1 heading, an optional
/// note, then one or more language blocks.
///
/// - Entry heading: a level 1 heading starts an entry. The source text of
///   the heading is the source term, without a closing `#` sequence and
///   without an attribute block. The function does not read Markdown
///   markup in it. It joins the lines of a heading with one space. It
///   splits the text at ` | ` into the source forms.
/// - Language block of the preamble: an item of a definition list. The
///   term is a block header: `:` and the language tag, or `:*` for all
///   languages. The description is the instruction text. Its text is the
///   source text of the description without the indent of the description
///   content.
/// - Language block of an entry: a paragraph of one line that is a block
///   header, then an indented code block. Each line of the code block is
///   one line of the block, without the whitespace at its end. The first
///   line is the preferred translation. A further line that starts with
///   `!` is a forbidden form. Each other further line is an allowed form.
/// - Text: each other block is text of the preamble or of the note. The
///   text is the source text from the start of the line of the first such
///   block to the first block header of the section.
///
/// The text of the preamble, of a note, and of an instruction has no empty
/// line at its start and no whitespace at its end. A line with only
/// whitespace is an empty line. The first line keeps its indent.
///
/// A definition list with no block header is text. A block header in a
/// list item, in a block quote, or in another container is text of that
/// container.
///
/// Errors:
///
/// - The front matter is not a YAML mapping. This message has the form
///   `<path>: invalid YAML front matter: <message>`.
/// - A heading has a level other than 1.
/// - A level 1 heading has no source term, or one of its forms is empty or
///   starts or ends with `|`.
/// - A tag is not `*` and is not a valid language tag.
/// - The preamble or an entry has two blocks with the same tag. The compare
///   ignores ASCII letter case.
/// - A paragraph of more than one line has a line that starts with `:`.
/// - A fenced code block comes directly after a block header of an entry.
/// - A block header of an entry has no code block directly after it.
/// - A line of the code block starts with whitespace.
/// - The code block has a blank line.
/// - The first line of an entry block starts with `!`.
/// - A forbidden form is empty.
/// - A definition list of the preamble has block headers and other terms.
/// - A block header of the preamble does not have exactly one description
///   of its own, or the description is empty.
/// - The preamble has a block header that is a paragraph.
/// - An entry has a block header that is a term of a definition list.
/// - A block other than a language block comes after a language block of
///   the preamble or of the same entry.
/// - An entry has no language block.
pub(crate) fn parse(path: &Path, text: &str) -> Result<Glossary> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (mut arena, doc_ref) =
        markdown_parser().parse(text, rushdown::parser::ParseOptions::default());
    remove_front_matter_block(&mut arena, doc_ref, text, path)?;
    parse_blocks(text, &arena, doc_ref).map_err(|(position, message)| {
        anyhow!(
            "{}:{}: {message}",
            path.display(),
            byte_offset_to_line(text, position)
        )
    })
}

/// A parse error: the byte position in the text and the message.
type PositionError = (usize, String);

/// The state of the parser. A section is the preamble or one entry.
struct Parser<'a> {
    /// The text of the file.
    text: &'a str,
    /// The preamble blocks and the entries that are complete.
    glossary: Glossary,
    /// The position of the heading of the current entry, and the entry.
    /// `None` in the preamble.
    entry: Option<(usize, Entry)>,
    /// The position of the first text block of the current section.
    text_start: Option<usize>,
    /// The position of the first block header of the current section. The
    /// parser uses it only when `tags` is not empty.
    first_header: usize,
    /// Tags of the language blocks of the current section.
    tags: Vec<String>,
}

/// Reads the top-level blocks of the document `doc_ref`, which the Markdown
/// parser made from `text`. See `parse` for the rules.
fn parse_blocks(text: &str, arena: &Arena, doc_ref: NodeRef) -> Result<Glossary, PositionError> {
    let mut parser = Parser {
        text,
        glossary: Glossary {
            preamble: String::new(),
            preamble_blocks: Vec::new(),
            entries: Vec::new(),
        },
        entry: None,
        text_start: None,
        first_header: 0,
        tags: Vec::new(),
    };
    let mut blocks = arena[doc_ref].children(arena).peekable();
    while let Some(block) = blocks.next() {
        let position = block_start(arena, block);
        match arena[block].kind_data() {
            KindData::Heading(heading) => {
                let level = heading.level();
                if level != 1 {
                    return Err((
                        position,
                        format!("entry heading must have level 1, found level {level}"),
                    ));
                }
                parser.finish_section(position)?;
                let term: Vec<&str> = source_lines(arena, block)
                    .iter()
                    .map(|line| parser.line(line).trim())
                    .collect();
                let entry = Entry {
                    source_forms: source_forms(position, &term.join(" "))?,
                    note: String::new(),
                    blocks: Vec::new(),
                    do_not_translate: false,
                };
                parser.entry = Some((position, entry));
            }
            KindData::Paragraph(_) => {
                let lines = source_lines(arena, block);
                let Some(header) = lines.iter().find(|line| parser.line(line).starts_with(':'))
                else {
                    parser.text_block(position)?;
                    continue;
                };
                if lines.len() > 1 {
                    return Err((
                        header.start(),
                        "a block header must be a paragraph of one line".to_string(),
                    ));
                }
                // The errors of the block header use the position of its
                // line. The position of the paragraph can be the position
                // of a link reference definition before the line.
                if parser.entry.is_none() {
                    return Err((
                        header.start(),
                        "a language block of the preamble must be a definition list item"
                            .to_string(),
                    ));
                }
                let tag = parser.tag(header)?;
                let lines = match blocks.peek().map(|&next| (next, arena[next].kind_data())) {
                    Some((next, KindData::CodeBlock(code))) => match code.value() {
                        Lines::Segments(lines)
                            if code.code_block_kind() == CodeBlockKind::Indented =>
                        {
                            lines
                        }
                        _ => {
                            return Err((
                                block_start(arena, next),
                                format!("language block '{tag}' must be an indented code block"),
                            ));
                        }
                    },
                    _ => {
                        return Err((
                            header.start(),
                            format!("language block '{tag}' has no lines"),
                        ));
                    }
                };
                blocks.next();
                let translations = parser.translations(tag, lines)?;
                if let Some((_, entry)) = &mut parser.entry {
                    entry.blocks.push(translations);
                }
            }
            _ if rushdown::matches_extension_kind!(arena, block, DefinitionList) => {
                let items: Vec<NodeRef> = arena[block].children(arena).collect();
                let terms: Vec<&SourceLine> = items
                    .iter()
                    .filter(|&&item| rushdown::matches_extension_kind!(arena, item, Term))
                    .map(|&item| &source_lines(arena, item)[0])
                    .collect();
                let Some(header) = terms.iter().find(|term| parser.line(term).starts_with(':'))
                else {
                    parser.text_block(position)?;
                    continue;
                };
                if parser.entry.is_some() {
                    return Err((
                        header.start(),
                        "a language block of an entry must be a paragraph and an indented \
                         code block"
                            .to_string(),
                    ));
                }
                if let Some(term) = terms
                    .iter()
                    .find(|term| !parser.line(term).starts_with(':'))
                {
                    return Err((
                        term.start(),
                        "definition list has block headers and other terms".to_string(),
                    ));
                }
                let end = blocks
                    .peek()
                    .map_or(text.len(), |&next| block_start(arena, next));
                parser.instructions(arena, &items, end)?;
            }
            _ => parser.text_block(position)?,
        }
    }
    parser.finish_section(text.len())?;
    Ok(parser.glossary)
}

/// Returns the position of the first line of the top-level block `block`.
fn block_start(arena: &Arena, block: NodeRef) -> usize {
    // The position of a definition list is the position of its first
    // description. A list with a term before this description starts at the
    // term, which has a source line and no position. A list has no such
    // term when the lines before the description are another block, for
    // example a table.
    let term = arena[block]
        .first_child()
        .filter(|&child| rushdown::matches_extension_kind!(arena, child, Term));
    match term {
        Some(term) => source_lines(arena, term)[0].start(),
        // Each other top-level block has a position. A paragraph directly
        // after a link reference definition has the position of this
        // definition.
        None => arena[block].pos().unwrap_or_default(),
    }
}

/// Returns the source lines of the leaf block `block`: a paragraph, a
/// heading, or a term. A term has one source line.
fn source_lines(arena: &Arena, block: NodeRef) -> &[SourceLine] {
    rushdown::as_type_data!(arena, block, Block).source()
}

impl<'a> Parser<'a> {
    /// Returns the text of the source line `line`.
    fn line(&self, line: &SourceLine) -> &'a str {
        &self.text[line.start()..line.stop()]
    }

    /// Reads a block at `position` that is not a language block: text of
    /// the preamble or of the note.
    fn text_block(&mut self, position: usize) -> Result<(), PositionError> {
        if !self.tags.is_empty() {
            return Err((position, "text after a language block".to_string()));
        }
        self.text_start.get_or_insert(position);
        Ok(())
    }

    /// Returns the tag of the block header `header` and adds it to the tags
    /// of the current section.
    fn tag(&mut self, header: &SourceLine) -> Result<String, PositionError> {
        let position = header.start();
        let tag = self.line(header)[1..].trim_end();
        if tag != "*" && !is_language_tag(tag) {
            return Err((position, format!("invalid language tag '{tag}'")));
        }
        if self
            .tags
            .iter()
            .any(|other| other.eq_ignore_ascii_case(tag))
        {
            return Err((position, format!("duplicate language block '{tag}'")));
        }
        if self.tags.is_empty() {
            self.first_header = position;
        }
        self.tags.push(tag.to_string());
        Ok(tag.to_string())
    }

    /// Returns the language block of an entry with the tag `tag` and the
    /// code block lines `lines`.
    fn translations(
        &self,
        tag: String,
        lines: &[SourceLine],
    ) -> Result<Translations, PositionError> {
        let mut translations = Translations {
            tag,
            preferred: String::new(),
            allowed: Vec::new(),
            forbidden: Vec::new(),
        };
        for (index, segment) in lines.iter().enumerate() {
            let position = segment.start();
            let line = self.line(segment).trim_end();
            let tag = &translations.tag;
            if line.is_empty() {
                return Err((position, format!("language block '{tag}' has a blank line")));
            }
            if line.starts_with(char::is_whitespace) {
                return Err((
                    position,
                    "the indent of a language block line must be four spaces".to_string(),
                ));
            }
            match line.strip_prefix('!').map(str::trim) {
                Some(_) if index == 0 => {
                    return Err((
                        position,
                        format!("the first line of language block '{tag}' is a forbidden form"),
                    ));
                }
                Some("") => return Err((position, "empty form".to_string())),
                Some(form) => translations.forbidden.push(form.to_string()),
                None if index == 0 => translations.preferred = line.to_string(),
                None => translations.allowed.push(line.to_string()),
            }
        }
        Ok(translations)
    }

    /// Reads the language blocks of the preamble from the terms and the
    /// descriptions `items` of a definition list. Each term is a block
    /// header. `end` is the position of the end of the list.
    fn instructions(
        &mut self,
        arena: &Arena,
        items: &[NodeRef],
        end: usize,
    ) -> Result<(), PositionError> {
        let is_description =
            |item: &&NodeRef| rushdown::matches_extension_kind!(arena, **item, TermDefinition);
        // The Markdown parser gives a description the position of the `:`
        // of its marker.
        let start = |item: &NodeRef| arena[*item].pos().unwrap_or_default();
        for (index, item) in items.iter().enumerate() {
            if is_description(&item) {
                continue;
            }
            let header = &source_lines(arena, *item)[0];
            let tag = self.tag(header)?;
            let Some(description) = items.get(index + 1).filter(is_description) else {
                return Err((
                    header.start(),
                    format!("language block '{tag}' has no description"),
                ));
            };
            let next = items.get(index + 2);
            if let Some(second) = next.filter(is_description) {
                return Err((
                    start(second),
                    format!("language block '{tag}' has more than one description"),
                ));
            }
            let stop = next.map_or(end, |&term| source_lines(arena, term)[0].start());
            let text = description_text(&self.text[start(description)..stop]);
            if text.is_empty() {
                return Err((
                    header.start(),
                    format!("language block '{tag}' has no lines"),
                ));
            }
            self.glossary
                .preamble_blocks
                .push(Instructions { tag, text });
        }
        Ok(())
    }

    /// Finishes the current section at a level 1 heading or at the end of
    /// the text. `end` is the position of the end of the section.
    ///
    /// Stores the text of the section as the preamble or as the note of
    /// the current entry. Adds the current entry to the glossary.
    fn finish_section(&mut self, end: usize) -> Result<(), PositionError> {
        let end = if self.tags.is_empty() {
            end
        } else {
            self.first_header
        };
        let text = match self.text_start.take() {
            Some(start) => {
                // The text starts at the start of the line of its first
                // block, thus this line keeps its indent.
                let start = self.text[..start]
                    .rfind('\n')
                    .map_or(0, |line_break| line_break + 1);
                // The end can be before the start: a setext heading below a
                // table has a position before the table, and a block
                // header above a table also. Then the section has no text.
                let section = self.text.get(start..end).unwrap_or_default();
                let lines: Vec<&str> = section.lines().collect();
                trim_text(&lines.join("\n")).to_string()
            }
            None => String::new(),
        };
        self.tags.clear();
        let Some((heading, mut entry)) = self.entry.take() else {
            self.glossary.preamble = text;
            return Ok(());
        };
        if entry.blocks.is_empty() {
            return Err((heading, "entry has no language block".to_string()));
        }
        entry.note = text;
        entry.do_not_translate = entry.blocks.iter().any(|block| {
            block.tag == "*"
                && (entry.source_forms.contains(&block.preferred)
                    || block
                        .allowed
                        .iter()
                        .any(|form| entry.source_forms.contains(form)))
        });
        self.glossary.entries.push(entry);
        Ok(())
    }
}

/// Returns the instruction text of a description of a definition list.
///
/// `source` is the source text of the description. It starts with the `:`
/// of the marker. The function removes the marker from the first line and
/// the indent of the description content from each other line. It counts
/// the indent in columns, with tab stops 4 columns apart. A tab only partly
/// inside the indent leaves its other columns as spaces. It removes the
/// empty lines at the start of the text and the whitespace at its end.
fn description_text(source: &str) -> String {
    let indent = crate::markdown::definition_content_offset(source);
    let source = source.replacen(':', " ", 1);
    let lines: Vec<String> = source
        .lines()
        .map(
            |line| match rushdown::util::indent_position(line.as_bytes(), 0, indent) {
                Some((pos, padding)) => format!("{}{}", " ".repeat(padding), &line[pos..]),
                None => line.trim_start_matches([' ', '\t']).to_string(),
            },
        )
        .collect();
    trim_text(&lines.join("\n")).to_string()
}

/// Returns `text` without the empty lines at its start and without the
/// whitespace at its end. A line with only whitespace is an empty line. The
/// first line that stays keeps its indent.
fn trim_text(text: &str) -> &str {
    let text = text.trim_end();
    let indent = text.len() - text.trim_start().len();
    let start = text[..indent]
        .rfind('\n')
        .map_or(0, |line_break| line_break + 1);
    &text[start..]
}

/// Returns the source forms of the entry heading at `position`.
///
/// `text` is the source text of the heading. The function splits it at
/// ` | ` and removes the whitespace around each form. A heading with no
/// text, an empty form, and a form that starts or ends with `|` are errors.
fn source_forms(position: usize, text: &str) -> Result<Vec<String>, PositionError> {
    let forms: Vec<String> = text
        .split(" | ")
        .map(|form| form.trim().to_string())
        .collect();
    if forms == [""] {
        return Err((position, "empty source term".to_string()));
    }
    if forms
        .iter()
        .any(|form| form.is_empty() || form.starts_with('|') || form.ends_with('|'))
    {
        return Err((position, "empty form".to_string()));
    }
    Ok(forms)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::super::tests::write;
    use super::*;

    /// Returns the glossary of `text`.
    fn read(text: &str) -> Glossary {
        parse(Path::new("glossary.md"), text).unwrap()
    }

    /// Returns the message of the error that `text` gives.
    fn error(text: &str) -> String {
        parse(Path::new("glossary.md"), text)
            .unwrap_err()
            .to_string()
    }

    /// Returns an entry block with only a preferred translation.
    fn block(tag: &str, preferred: &str) -> Translations {
        Translations {
            tag: tag.to_string(),
            preferred: preferred.to_string(),
            allowed: Vec::new(),
            forbidden: Vec::new(),
        }
    }

    /// Returns an entry with no note that is not a do-not-translate entry.
    fn entry(source_forms: &[&str], blocks: Vec<Translations>) -> Entry {
        Entry {
            source_forms: source_forms.iter().map(|form| form.to_string()).collect(),
            note: String::new(),
            blocks,
            do_not_translate: false,
        }
    }

    /// Returns a glossary with no preamble.
    fn entries(entries: Vec<Entry>) -> Glossary {
        Glossary {
            preamble: String::new(),
            preamble_blocks: Vec::new(),
            entries,
        }
    }

    #[test]
    fn valid_file_gives_the_preamble_and_the_entries() {
        let text = "Use formal address (вы). Keep product names in English.\n\
                    \n\
                    :ru-RU\n\
                    :   Use the quotation marks « ».\n\
                    \n\
                    # include directive | include directives\n\
                    \n\
                    The `:::include` block that inserts another file.\n\
                    \n\
                    :ru-RU\n\
                    \n\
                    \x20   директива включения\n\
                    \x20   директивы включения\n\
                    \x20   директиву включения\n\
                    \x20   !инклюд\n\
                    \n\
                    # Docbake\n\
                    \n\
                    The product name.\n\
                    \n\
                    :*\n\
                    \n\
                    \x20   Docbake\n";

        let got = read(text);

        assert_eq!(
            got,
            Glossary {
                preamble: "Use formal address (вы). Keep product names in English.".to_string(),
                preamble_blocks: vec![Instructions {
                    tag: "ru-RU".to_string(),
                    text: "Use the quotation marks « ».".to_string(),
                }],
                entries: vec![
                    Entry {
                        source_forms: vec![
                            "include directive".to_string(),
                            "include directives".to_string(),
                        ],
                        note: "The `:::include` block that inserts another file.".to_string(),
                        blocks: vec![Translations {
                            tag: "ru-RU".to_string(),
                            preferred: "директива включения".to_string(),
                            allowed: vec![
                                "директивы включения".to_string(),
                                "директиву включения".to_string(),
                            ],
                            forbidden: vec!["инклюд".to_string()],
                        }],
                        do_not_translate: false,
                    },
                    Entry {
                        source_forms: vec!["Docbake".to_string()],
                        note: "The product name.".to_string(),
                        blocks: vec![block("*", "Docbake")],
                        do_not_translate: true,
                    },
                ],
            }
        );
    }

    #[test]
    fn glossary_with_each_kind_of_part_gives_its_parts() {
        let text = "Use formal address. Keep product names in English.\n\
                    \n\
                    :ru-RU\n\
                    :   Use the quotation marks « » and the dash « — ». Write each heading as a noun\n\
                    \x20   phrase.\n\
                    \n\
                    \x20       «Публикация документа»\n\
                    \n\
                    \x20   Use «хост» for a computer.\n\
                    \n\
                    :es-ES\n\
                    :   Use the Spanish of Spain.\n\
                    \n\
                    # include directive | include directives\n\
                    \n\
                    The `:::include` block that inserts another file.\n\
                    \n\
                    :ru-RU\n\
                    \n\
                    \x20   директива включения\n\
                    \x20   директивы включения\n\
                    \x20   !инклюд\n\
                    \n\
                    # Docbake\n\
                    \n\
                    The product name.\n\
                    \n\
                    :*\n\
                    \n\
                    \x20   Docbake\n";

        let got = read(text);

        assert_eq!(
            got,
            Glossary {
                preamble: "Use formal address. Keep product names in English.".to_string(),
                preamble_blocks: vec![
                    Instructions {
                        tag: "ru-RU".to_string(),
                        text: "Use the quotation marks « » and the dash « — ». Write each heading \
                               as a noun\n\
                               phrase.\n\
                               \n\
                               \x20   «Публикация документа»\n\
                               \n\
                               Use «хост» for a computer."
                            .to_string(),
                    },
                    Instructions {
                        tag: "es-ES".to_string(),
                        text: "Use the Spanish of Spain.".to_string(),
                    },
                ],
                entries: vec![
                    Entry {
                        source_forms: vec![
                            "include directive".to_string(),
                            "include directives".to_string(),
                        ],
                        note: "The `:::include` block that inserts another file.".to_string(),
                        blocks: vec![Translations {
                            tag: "ru-RU".to_string(),
                            preferred: "директива включения".to_string(),
                            allowed: vec!["директивы включения".to_string()],
                            forbidden: vec!["инклюд".to_string()],
                        }],
                        do_not_translate: false,
                    },
                    Entry {
                        source_forms: vec!["Docbake".to_string()],
                        note: "The product name.".to_string(),
                        blocks: vec![block("*", "Docbake")],
                        do_not_translate: true,
                    },
                ],
            }
        );
    }

    #[test]
    fn empty_text_gives_an_empty_glossary() {
        assert_eq!(read(""), entries(Vec::new()));
    }

    #[test]
    fn byte_order_mark_at_the_start_is_ignored() {
        let got = read("\u{feff}# term\n\nNote.\n\n:ru\n\n    x\n");

        let mut expected = entry(&["term"], vec![block("ru", "x")]);
        expected.note = "Note.".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn line_number_after_a_byte_order_mark_is_the_file_line() {
        let message = error("\u{feff}# t\n:ru\n\n    a\n\n## u\n");

        assert_eq!(
            message,
            "glossary.md:6: entry heading must have level 1, found level 2"
        );
    }

    #[test]
    fn preamble_and_note_are_optional() {
        let got = read("# term\n:ru\n\n    термин\n");

        assert_eq!(
            got,
            entries(vec![entry(&["term"], vec![block("ru", "термин")])])
        );
    }

    #[test]
    fn note_keeps_its_paragraphs() {
        let got = read("# term\n\nFirst paragraph.\n\nSecond paragraph.\n\n:ru\n\n    термин\n");

        assert_eq!(got.entries[0].note, "First paragraph.\n\nSecond paragraph.");
    }

    #[test]
    fn preamble_keeps_its_paragraphs() {
        let got = read("First paragraph.\n\nSecond paragraph.\n\n# term\n:ru\n\n    термин\n");

        assert_eq!(got.preamble, "First paragraph.\n\nSecond paragraph.");
    }

    #[test]
    fn note_keeps_its_markdown_markup() {
        let got = read(
            "# t\n\nUse *this* form:\n\n- one\n- two\n\n> quote\n\n[ref]: http://example.com\n\n\
             :ru\n\n    a\n",
        );

        assert_eq!(
            got.entries[0].note,
            "Use *this* form:\n\n- one\n- two\n\n> quote\n\n[ref]: http://example.com"
        );
    }

    #[test]
    fn rule_line_with_a_line_of_spaces_below_it_is_note_text() {
        let got = read("# t\n\nNote.\n\n---\n   \n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "Note.\n\n---".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn indented_code_block_in_the_note_is_note_text() {
        let got = read("# t\n\nNote.\n\n    code\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "Note.\n\n    code".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn note_that_starts_with_an_indented_code_block_keeps_the_indent() {
        let got = read("# t\n\n    code1\n    code2\n\nNote\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "    code1\n    code2\n\nNote".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn preamble_keeps_the_indent_of_its_first_line() {
        let got = read("  Text.\nMore.\n\n# t\n:ru\n\n    a\n");

        assert_eq!(
            got,
            Glossary {
                preamble: "  Text.\nMore.".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![entry(&["t"], vec![block("ru", "a")])],
            }
        );
    }

    #[test]
    fn definition_list_with_no_block_header_is_text() {
        let got = read("Term\n:   Text.\n\n# t\n\nOther\n:   More.\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "Other\n:   More.".to_string();
        assert_eq!(
            got,
            Glossary {
                preamble: "Term\n:   Text.".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![expected],
            }
        );
    }

    #[test]
    fn definition_list_with_no_term_is_text() {
        for text in [
            "a | b\n--|--\n:   text\n",
            "| a | b |\n|---|---|\n| 1 | 2 |\n:   text\n",
            "| a | b |\n|---|---|\n:ru\n:   text\n",
        ] {
            let got = read(text);

            assert_eq!(
                got,
                Glossary {
                    preamble: text.trim_end().to_string(),
                    preamble_blocks: Vec::new(),
                    entries: Vec::new(),
                },
                "{text:?}"
            );
        }

        let got = read("# t\n\n| a |\n|---|\n: x\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "| a |\n|---|\n: x".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn description_with_no_term_before_a_block_header_is_preamble_text() {
        let got = read("| a |\n|---|\n: x\n\n:ru\n: y\n");

        assert_eq!(
            got,
            Glossary {
                preamble: "| a |\n|---|\n: x".to_string(),
                preamble_blocks: vec![Instructions {
                    tag: "ru".to_string(),
                    text: "y".to_string(),
                }],
                entries: Vec::new(),
            }
        );
    }

    #[test]
    fn block_header_in_a_container_is_text() {
        let got = read("# t\n\n> :ru\n\n- :de\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "> :ru\n\n- :de".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn heading_in_a_container_is_text() {
        for note in ["> # q", "- # l", "::: note\n# d\n\n:ru\n:::"] {
            let got = read(&format!("# t\n\n{note}\n\n:ru\n\n    a\n"));

            let mut expected = entry(&["t"], vec![block("ru", "a")]);
            expected.note = note.to_string();
            assert_eq!(got, entries(vec![expected]), "{note:?}");
        }
    }

    #[test]
    fn footnote_definition_is_text() {
        let got = read("# t\n\n[^1]: Footnote.\n\nNote[^1].\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "[^1]: Footnote.\n\nNote[^1].".to_string();
        assert_eq!(got, entries(vec![expected]));
    }

    #[test]
    fn line_with_seven_hashes_is_text() {
        let got = read("####### seven\n\n# t\n\n####### seven\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "####### seven".to_string();
        assert_eq!(
            got,
            Glossary {
                preamble: "####### seven".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![expected],
            }
        );
    }

    #[test]
    fn hash_without_a_space_after_it_is_text() {
        let got = read("#term\n\n# t\n\n#term\n\n:ru\n\n    a\n");

        let mut expected = entry(&["t"], vec![block("ru", "a")]);
        expected.note = "#term".to_string();
        assert_eq!(
            got,
            Glossary {
                preamble: "#term".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![expected],
            }
        );
    }

    #[test]
    fn hash_with_a_tab_after_it_starts_an_entry() {
        let got = read("#\tterm\n:ru\n\n    a\n");

        assert_eq!(got, entries(vec![entry(&["term"], vec![block("ru", "a")])]));
    }

    #[test]
    fn heading_and_block_header_with_an_indent_of_up_to_three_spaces_are_read() {
        for indent in [" ", "  ", "   "] {
            let got = read(&format!("{indent}# t\n\n{indent}:ru\n\n    a\n"));

            assert_eq!(
                got,
                entries(vec![entry(&["t"], vec![block("ru", "a")])]),
                "{indent:?}"
            );
        }
    }

    #[test]
    fn heading_with_an_indent_of_four_spaces_is_text() {
        let got = read("Text.\n\n    # t\n\n# u\n:ru\n\n    a\n");

        assert_eq!(
            got,
            Glossary {
                preamble: "Text.\n\n    # t".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![entry(&["u"], vec![block("ru", "a")])],
            }
        );
    }

    #[test]
    fn setext_heading_of_level_1_starts_an_entry() {
        let one_line = read("term a | term b\n===\n\n:ru\n\n    a\n");
        let two_lines = read("line one\nline two\n===\n\n:ru\n\n    a\n");

        assert_eq!(
            one_line,
            entries(vec![entry(&["term a", "term b"], vec![block("ru", "a")])])
        );
        assert_eq!(
            two_lines,
            entries(vec![entry(&["line one line two"], vec![block("ru", "a")])])
        );
    }

    #[test]
    fn setext_heading_of_level_2_is_an_error() {
        let message = error("# t\n:ru\n\n    a\n\nText line\n---\n");

        assert_eq!(
            message,
            "glossary.md:6: entry heading must have level 1, found level 2"
        );
    }

    #[test]
    fn table_in_the_lines_of_a_setext_heading_is_not_in_the_text() {
        let got = read("Text\na | b\n--|--\n===\n\n:ru\n\n    x\n");

        assert_eq!(got, entries(vec![entry(&["Text"], vec![block("ru", "x")])]));
        for text in [
            "Text\na | b\n--|--\n===\n",
            "# t\n\nNote\na | b\n--|--\n===\n\n:ru\n\n    a\n",
        ] {
            assert_eq!(
                error(text),
                "glossary.md:1: entry has no language block",
                "{text:?}"
            );
        }
    }

    #[test]
    fn table_between_a_block_header_and_its_description_is_not_in_the_text() {
        let got = read(":ru\na | b\n--|--\n:   text\n");

        assert_eq!(
            got,
            Glossary {
                preamble: String::new(),
                preamble_blocks: vec![Instructions {
                    tag: "ru".to_string(),
                    text: "text".to_string(),
                }],
                entries: Vec::new(),
            }
        );
    }

    #[test]
    fn heading_line_in_a_code_fence_is_note_text() {
        let text = "Text.\n\n# term\n\n```sh\n# comment\n```\n\n:ru\n\n    термин\n";

        let got = read(text);

        let mut expected = entry(&["term"], vec![block("ru", "термин")]);
        expected.note = "```sh\n# comment\n```".to_string();
        assert_eq!(
            got,
            Glossary {
                preamble: "Text.".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![expected],
            }
        );
    }

    #[test]
    fn block_with_no_end_in_the_preamble_makes_the_file_preamble_text() {
        for before in ["", "Text.\n\n"] {
            for start in ["::: note", "```", "<!-- comment"] {
                let text = format!("{before}{start}\nText.\n\n# t\n\n:ru\n\n    a\n");

                assert_eq!(
                    read(&text),
                    Glossary {
                        preamble: text.trim_end().to_string(),
                        preamble_blocks: Vec::new(),
                        entries: Vec::new(),
                    },
                    "{text:?}"
                );
            }
        }
    }

    #[test]
    fn front_matter_at_the_start_is_not_preamble_text() {
        let got = read("---\ntitle: T\n---\n\nText.\n\n# t\n:ru\n\n    a\n");
        let message = error("---\ntitle: T\n---\n\n## t\n");

        assert_eq!(
            got,
            Glossary {
                preamble: "Text.".to_string(),
                preamble_blocks: Vec::new(),
                entries: vec![entry(&["t"], vec![block("ru", "a")])],
            }
        );
        assert_eq!(
            message,
            "glossary.md:5: entry heading must have level 1, found level 2"
        );
    }

    #[test]
    fn front_matter_with_no_closing_line_is_an_error() {
        for text in ["---\n# t\n:ru\n\n    a\n", "----\n# t\n:ru\n\n    a\n"] {
            assert_eq!(
                error(text),
                "glossary.md: invalid YAML front matter: YAML metadata must be a mapping",
                "{text:?}"
            );
        }
    }

    #[test]
    fn front_matter_that_is_not_a_mapping_is_an_error() {
        let message = error("---\n- a\n---\n# t\n:ru\n\n    a\n");

        assert_eq!(
            message,
            "glossary.md: invalid YAML front matter: YAML metadata must be a mapping"
        );
    }

    #[test]
    fn entries_with_the_same_source_term_are_kept() {
        let got = read(
            "# key\n\nA part of a keyboard.\n\n:ru\n\n    клавиша\n\n\
             # key\n\nA name in a mapping.\n\n:ru\n\n    ключ\n",
        );

        let mut first = entry(&["key"], vec![block("ru", "клавиша")]);
        first.note = "A part of a keyboard.".to_string();
        let mut second = entry(&["key"], vec![block("ru", "ключ")]);
        second.note = "A name in a mapping.".to_string();
        assert_eq!(got, entries(vec![first, second]));
    }

    #[test]
    fn same_tag_in_two_entries_is_valid() {
        let got = read("# table\n:ru-RU\n\n    таблица\n\n# list\n:ru-ru\n\n    список\n");

        assert_eq!(
            got,
            entries(vec![
                entry(&["table"], vec![block("ru-RU", "таблица")]),
                entry(&["list"], vec![block("ru-ru", "список")]),
            ])
        );
    }

    #[test]
    fn block_ends_at_a_line_with_no_indent() {
        let blocks = read("# t\n:ru\n\n    a\n:de\n\n    b\n\n:*\n\n    c\n");
        let heading = read("# t\n:ru\n\n    a\n# u\n:de\n\n    b\n");

        assert_eq!(
            blocks,
            entries(vec![entry(
                &["t"],
                vec![block("ru", "a"), block("de", "b"), block("*", "c")]
            )])
        );
        assert_eq!(
            heading,
            entries(vec![
                entry(&["t"], vec![block("ru", "a")]),
                entry(&["u"], vec![block("de", "b")]),
            ])
        );
    }

    #[test]
    fn blank_lines_after_a_code_block_are_not_in_the_block() {
        let got = read("# t\n:ru\n\n    a\n    \n\n\n:de\n\n    b\n\n    \n");

        assert_eq!(
            got,
            entries(vec![entry(
                &["t"],
                vec![block("ru", "a"), block("de", "b")]
            )])
        );
    }

    #[test]
    fn code_block_line_with_a_tab_indent_is_a_block_line() {
        let got = read("# t\n:ru\n\n\ta\n\tb\n");

        assert_eq!(
            got.entries[0].blocks,
            [Translations {
                tag: "ru".to_string(),
                preferred: "a".to_string(),
                allowed: vec!["b".to_string()],
                forbidden: Vec::new(),
            }]
        );
    }

    #[test]
    fn last_block_without_a_final_newline_is_kept() {
        let got = read("# t\n:ru\n\n    a");

        assert_eq!(got, entries(vec![entry(&["t"], vec![block("ru", "a")])]));
    }

    #[test]
    fn whitespace_at_the_end_of_a_line_and_around_a_forbidden_form_is_removed() {
        let got = read("# t\n:ru \t\n\n    a \t\n    b \t\n    ! x  \n");

        assert_eq!(
            got,
            entries(vec![entry(
                &["t"],
                vec![Translations {
                    tag: "ru".to_string(),
                    preferred: "a".to_string(),
                    allowed: vec!["b".to_string()],
                    forbidden: vec!["x".to_string()],
                }]
            )])
        );
    }

    #[test]
    fn second_exclamation_mark_stays_in_the_forbidden_form() {
        let got = read("# t\n:ru\n\n    a\n    !!x\n");

        assert_eq!(got.entries[0].blocks[0].forbidden, ["!x"]);
    }

    #[test]
    fn crlf_line_endings_are_read() {
        let text = "Text.\r\n\r\n:ru\r\n:   One.\r\n    Two.\r\n\r\n        code\r\n\r\n\
                    # a | b\r\n\r\nNote.\r\n\r\nMore.\r\n\r\n:ru\r\n\r\n    x\r\n    y\r\n    !z\r\n";

        let got = read(text);

        assert_eq!(got, read(&text.replace("\r\n", "\n")));
        assert_eq!(got.preamble_blocks[0].text, "One.\nTwo.\n\n    code");
        assert_eq!(got.entries[0].note, "Note.\n\nMore.");
    }

    #[test]
    fn hash_at_the_end_of_a_word_stays_in_the_source_term() {
        let got = read("# C#\n:ru\n\n    Си шарп\n");

        assert_eq!(got.entries[0].source_forms, ["C#"]);
    }

    #[test]
    fn closing_hash_sequence_is_not_in_the_source_term() {
        for (heading, expected) in [
            ("# C# #", vec!["C#"]),
            ("# term ##", vec!["term"]),
            ("# a | b #", vec!["a", "b"]),
            ("# term \\#", vec!["term \\#"]),
        ] {
            let got = read(&format!("{heading}\n:ru\n\n    x\n"));

            assert_eq!(got.entries[0].source_forms, expected, "{heading:?}");
        }
    }

    #[test]
    fn attribute_block_at_the_end_of_a_heading_is_not_in_the_source_term() {
        for (heading, expected) in [
            ("# term {#id}", vec!["term"]),
            ("# a | b {.class key=value}", vec!["a", "b"]),
            ("# term ## {#id}", vec!["term"]),
            ("# term {#id} ##", vec!["term {#id}"]),
            ("# a {b} c", vec!["a {b} c"]),
            ("# term {not closed", vec!["term {not closed"]),
            ("# printf {args}", vec!["printf"]),
            ("# x \\{args}", vec!["x \\{args}"]),
        ] {
            let got = read(&format!("{heading}\n:ru\n\n    x\n"));

            assert_eq!(got.entries[0].source_forms, expected, "{heading:?}");
        }
    }

    #[test]
    fn markdown_markup_stays_in_the_source_term() {
        let got = read("# *a* \\| `b` &amp; c\n:ru\n\n    x\n");

        assert_eq!(got.entries[0].source_forms, ["*a* \\| `b` &amp; c"]);
    }

    #[test]
    fn forms_are_split_at_a_spaced_bar_and_trimmed() {
        for (heading, expected) in [
            ("# a|b", vec!["a|b"]),
            ("# a| b", vec!["a| b"]),
            ("# a | b | c", vec!["a", "b", "c"]),
            ("#   a  |  b  ", vec!["a", "b"]),
            ("# a\t|\tb", vec!["a\t|\tb"]),
        ] {
            let got = read(&format!("{heading}\n:ru\n\n    x\n"));

            assert_eq!(got.entries[0].source_forms, expected, "{heading:?}");
        }
    }

    #[test]
    fn preamble_block_can_start_with_an_exclamation_mark() {
        let got = read(":ru\n:   !Важно: пишите «вы».\n    Second line.\n");

        assert_eq!(
            got,
            Glossary {
                preamble: String::new(),
                preamble_blocks: vec![Instructions {
                    tag: "ru".to_string(),
                    text: "!Важно: пишите «вы».\nSecond line.".to_string(),
                }],
                entries: Vec::new(),
            }
        );
    }

    #[test]
    fn preamble_blocks_keep_the_file_order() {
        let got = read(":ru\n:   Use formal address.\n\n:*\n:   Keep product names.\n");

        assert_eq!(
            got,
            Glossary {
                preamble: String::new(),
                preamble_blocks: vec![
                    Instructions {
                        tag: "ru".to_string(),
                        text: "Use formal address.".to_string(),
                    },
                    Instructions {
                        tag: "*".to_string(),
                        text: "Keep product names.".to_string(),
                    },
                ],
                entries: Vec::new(),
            }
        );
    }

    #[test]
    fn preamble_block_keeps_its_paragraphs_and_its_code_block() {
        let text = "Use formal address.\n\
                    \n\
                    :ru-RU\n\
                    :   Use the quotation marks « » and the dash « — ». Write each heading\n\
                    \x20   as a noun phrase.\n\
                    \n\
                    \x20       «Публикация документа»\n\
                    \x20         «Формат вывода»\n\
                    \n\
                    \x20   Use «хост» for a computer.\n\
                    \n\
                    :es-ES\n\
                    :   Use the Spanish of Spain.\n\
                    \n\
                    # t\n\
                    :ru\n\
                    \n\
                    \x20   a\n";

        let got = read(text);

        assert_eq!(got.preamble, "Use formal address.");
        assert_eq!(
            got.preamble_blocks,
            [
                Instructions {
                    tag: "ru-RU".to_string(),
                    text: "Use the quotation marks « » and the dash « — ». Write each heading\n\
                           as a noun phrase.\n\
                           \n\
                           \x20   «Публикация документа»\n\
                           \x20     «Формат вывода»\n\
                           \n\
                           Use «хост» for a computer."
                        .to_string(),
                },
                Instructions {
                    tag: "es-ES".to_string(),
                    text: "Use the Spanish of Spain.".to_string(),
                },
            ]
        );
    }

    #[test]
    fn preamble_block_text_has_no_content_indent_of_the_description() {
        for (text, expected) in [
            (":ru\n: One.\n  Two.\n\n  Three.\n", "One.\nTwo.\n\nThree."),
            (":ru\n:  One.\n   Two.\n", "One.\nTwo."),
            (":ru\n:   One.\nTwo.\n", "One.\nTwo."),
            (":ru\n:   One.\n      Two.\n", "One.\n  Two."),
            (":ru\n\n:   One.\n", "One."),
        ] {
            let got = read(text);

            assert_eq!(got.preamble_blocks[0].text, expected, "{text:?}");
        }
    }

    #[test]
    fn empty_lines_at_the_start_of_a_preamble_block_are_not_in_the_text() {
        for text in [":ru\n:   \n    text\n", ":ru\n:   \n \t\n\n    text\n"] {
            let got = read(text);

            assert_eq!(got.preamble_blocks[0].text, "text", "{text:?}");
        }
    }

    #[test]
    fn marker_with_eight_or_more_spaces_gives_a_content_indent_of_six() {
        for (text, expected) in [
            (":ru\n:       One.\n        Two.\n", "One.\nTwo."),
            (":ru\n:        One.\n      Two.\n", "   One.\nTwo."),
            (":ru\n:          One.\n      Two.\n", "     One.\nTwo."),
        ] {
            let got = read(text);

            assert_eq!(got.preamble_blocks[0].text, expected, "{text:?}");
        }
    }

    #[test]
    fn tab_in_the_indent_of_a_preamble_block_counts_to_the_next_tab_stop() {
        for (text, expected) in [
            (":ru\n:\tOne.\n\tTwo.\n", "One.\nTwo."),
            (":ru\n: \tOne.\n\t\tTwo.\n", "One.\n\tTwo."),
            (":ru\n:   One.\n\tTwo.\n", "One.\nTwo."),
            (":ru\n:   One.\n  \tTwo.\n", "One.\nTwo."),
            (":ru\n:  One.\n\tTwo.\n", "One.\n Two."),
            (":ru\n:\t\t One.\n\t\tTwo.\n", "   One.\n  Two."),
            (":ru\n:\tOne.\n\n\t    code\n", "One.\n\n    code"),
        ] {
            let got = read(text);

            assert_eq!(got.preamble_blocks[0].text, expected, "{text:?}");
        }
    }

    #[test]
    fn entry_is_do_not_translate_only_when_the_all_languages_block_has_a_source_form() {
        for (text, expected) in [
            (
                "# Docbake | Docbakes\n:*\n\n    docbake\n    Docbakes\n",
                true,
            ),
            ("# Docbake\n:*\n\n    The Docbake tool\n", false),
            ("# Docbake\n:ru\n\n    Docbake\n", false),
            (
                "# Docbake\n:*\n\n    The Docbake tool\n    !Docbake\n",
                false,
            ),
            ("# X\n:*\n\n    x\n", false),
        ] {
            let got = read(text);

            assert_eq!(got.entries[0].do_not_translate, expected, "{text:?}");
        }
    }

    #[test]
    fn heading_of_another_level_is_an_error() {
        for (text, expected) in [
            (
                "## term\n:ru\n\n    термин\n",
                "glossary.md:1: entry heading must have level 1, found level 2",
            ),
            (
                "# term\n:ru\n\n    термин\n\n### term\n",
                "glossary.md:6: entry heading must have level 1, found level 3",
            ),
            (
                "# t\n:ru\n\n    a\n## u\n",
                "glossary.md:5: entry heading must have level 1, found level 2",
            ),
        ] {
            assert_eq!(error(text), expected, "{text:?}");
        }
    }

    #[test]
    fn invalid_language_tag_is_an_error() {
        for header in [":ru_RU", ":", ":ru-RU text", ":**", ": ru"] {
            let message = error(&format!("# t\n{header}\n\n    a\n"));

            assert_eq!(
                message,
                format!("glossary.md:2: invalid language tag '{}'", &header[1..]),
                "{header:?}"
            );
        }
    }

    #[test]
    fn invalid_language_tag_in_the_preamble_is_an_error() {
        let message = error("Text.\n\n:ru_RU\n:   a\n");

        assert_eq!(message, "glossary.md:3: invalid language tag 'ru_RU'");
    }

    #[test]
    fn language_block_without_lines_is_an_error() {
        for (text, line) in [
            ("# t\n:ru", 2),
            ("# t\n:ru\n\n:de\n\n    a\n", 2),
            ("# t\n:ru\n# next\n:ru\n\n    a\n", 2),
            ("# t\n\n:ru\n\nText.\n", 3),
            ("Text.\n\n:ru\n:   \n\n# t\n:ru\n\n    a\n", 3),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: language block 'ru' has no lines"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn fenced_code_block_after_a_block_header_is_an_error() {
        for text in ["# t\n\n:ru\n\n```\na\n```\n", "# t\n\n:ru\n\n~~~\na\n~~~\n"] {
            assert_eq!(
                error(text),
                "glossary.md:5: language block 'ru' must be an indented code block",
                "{text:?}"
            );
        }
    }

    #[test]
    fn diagram_code_block_after_a_block_header_has_no_lines() {
        for language in ["mermaid", "plantuml", "typst", "d2"] {
            let text = format!("# t\n\n:ru\n\n```{language}\na\n```\n");

            assert_eq!(
                error(&text),
                "glossary.md:3: language block 'ru' has no lines",
                "{language:?}"
            );
        }
    }

    #[test]
    fn first_line_that_is_forbidden_is_an_error() {
        let message = error("# t\n:ru\n\n    !плохо\n");

        assert_eq!(
            message,
            "glossary.md:4: the first line of language block 'ru' is a forbidden form"
        );
    }

    #[test]
    fn two_blocks_with_the_same_tag_are_an_error() {
        for (text, expected) in [
            (
                "# t\n:ru\n\n    a\n:ru\n\n    b\n",
                "glossary.md:5: duplicate language block 'ru'",
            ),
            (
                "# t\n:ru-RU\n\n    a\n\n:ru-ru\n\n    b\n",
                "glossary.md:6: duplicate language block 'ru-ru'",
            ),
            (
                ":ru\n:   a\n\n:ru\n:   b\n",
                "glossary.md:4: duplicate language block 'ru'",
            ),
            (
                "# t\n:*\n\n    a\n:*\n\n    b\n",
                "glossary.md:5: duplicate language block '*'",
            ),
        ] {
            assert_eq!(error(text), expected, "{text:?}");
        }
    }

    #[test]
    fn code_block_line_with_more_indent_is_an_error() {
        for (text, line) in [
            ("# t\n:ru\n\n    a\n     b\n", 5),
            ("# t\n:ru\n\n    a\n      b\n", 5),
            ("# t\n:ru\n\n    a\n    \tb\n", 5),
            ("# t\n:ru\n\n    a\n\t b\n", 5),
            ("# t\n:ru\n\n    a\n\t\tb\n", 5),
            ("# t\n:ru\n\n     a\n", 4),
        ] {
            assert_eq!(
                error(text),
                format!(
                    "glossary.md:{line}: the indent of a language block line must be four spaces"
                ),
                "{text:?}"
            );
        }
    }

    #[test]
    fn blank_line_in_a_code_block_is_an_error() {
        for text in [
            "# t\n\n:ru\n\n    a\n\n    b\n",
            "# t\n\n:ru\n\n    a\n    \n    b\n",
            "# t\n\n:ru\n\n    a\n \t\n    b\n",
        ] {
            assert_eq!(
                error(text),
                "glossary.md:6: language block 'ru' has a blank line",
                "{text:?}"
            );
        }
    }

    #[test]
    fn block_header_in_a_paragraph_of_more_than_one_line_is_an_error() {
        for (text, line) in [
            ("# t\n\nNote line\n:ru\n\n    a\n", 4),
            ("# t\n\n:ru\n:de\n\n    a\n", 3),
            ("# t\n\n:ru\n    a\n", 3),
            ("# t\n\n:ru\n :   Text.\n", 3),
            ("Text.\n:ru\n", 2),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: a block header must be a paragraph of one line"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn definition_list_with_block_headers_and_other_terms_is_an_error() {
        for (text, line) in [
            ("Text.\n:ru\n:   Use formal address.\n", 1),
            (":ru\n:   Use formal address.\n\nOther\n:   Text.\n", 4),
            ("Term\n:   Text.\n\n:ru\n:   Use formal address.\n", 1),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: definition list has block headers and other terms"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn block_header_with_no_description_of_its_own_is_an_error() {
        let message = error("Text.\n\n:ru\n:de\n:   Use formal address.\n");

        assert_eq!(
            message,
            "glossary.md:3: language block 'ru' has no description"
        );
    }

    #[test]
    fn block_header_with_two_descriptions_is_an_error() {
        for (text, line) in [
            (":ru\n:   One.\n:   Two.\n", 3),
            (":ru\n:   One.\n\n:   Two.\n", 4),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: language block 'ru' has more than one description"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn paragraph_block_header_in_the_preamble_is_an_error() {
        for (text, line) in [
            ("Text.\n\n:ru\n\n    a\n", 3),
            (":ru\n", 1),
            ("Text.\n\n:ru\n\n# t\n:ru\n\n    a\n", 3),
        ] {
            assert_eq!(
                error(text),
                format!(
                    "glossary.md:{line}: a language block of the preamble must be a definition \
                     list item"
                ),
                "{text:?}"
            );
        }
    }

    #[test]
    fn error_at_a_block_header_after_a_link_reference_definition_has_the_header_line() {
        for (text, expected) in [
            (
                "[x]: y\n:ru\n",
                "glossary.md:2: a language block of the preamble must be a definition list item",
            ),
            (
                "Text.\n\n[x]: y\n:ru\n\n# t\n:ru\n\n    a\n",
                "glossary.md:4: a language block of the preamble must be a definition list item",
            ),
            (
                "# t\n\n[x]: y\n:ru\n\n",
                "glossary.md:4: language block 'ru' has no lines",
            ),
            (
                "# t\n\n[x]: y\n[z]: w\n:ru\n\nText\n",
                "glossary.md:5: language block 'ru' has no lines",
            ),
        ] {
            assert_eq!(error(text), expected, "{text:?}");
        }
    }

    #[test]
    fn definition_list_block_header_in_an_entry_is_an_error() {
        for (text, line) in [
            ("# t\n\n:ru\n:   Text.\n", 3),
            ("# t\n\n:ru\n\n    a\n\n:de\n:   Text.\n", 7),
            ("# t\n\nTerm\n:   Text.\n\n:ru\n:   Text.\n", 6),
        ] {
            assert_eq!(
                error(text),
                format!(
                    "glossary.md:{line}: a language block of an entry must be a paragraph and \
                     an indented code block"
                ),
                "{text:?}"
            );
        }
    }

    #[test]
    fn text_after_a_language_block_is_an_error() {
        for (text, line) in [
            ("# t\n:ru\n\n    a\ntext\n", 5),
            ("# t\n:ru\n\n    a\n\ntext\n", 6),
            ("# t\n:ru\n\n    a\n  b\n", 5),
            ("# t\n:ru\n\n    a\n\n- item\n", 6),
            ("# t\n:ru\n\n    a\n\n```\ncode\n```\n", 6),
            ("# t\n:ru\n\n    a\n\nTerm\n:   Text.\n", 6),
            ("# t\n:ru\n\n    a\n\n[ref]: http://example.com\n", 6),
            ("# t\n:ru\n\n    a\n\n[^1]: Footnote.\n", 6),
            ("Text.\n\n:ru\n:   a\n\nMore text.\n", 6),
            (":ru\n:   a\n\n[ref]: http://example.com\n", 4),
            (":ru\n:   a\n\n[^1]: Footnote.\n", 4),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: text after a language block"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn empty_source_term_is_an_error() {
        for heading in ["#", "# ", "# #", "# ##"] {
            let message = error(&format!("{heading}\n:ru\n\n    a\n"));

            assert_eq!(message, "glossary.md:1: empty source term", "{heading:?}");
        }
    }

    #[test]
    fn empty_form_is_an_error() {
        for (text, line) in [
            ("# a |  | b\n:ru\n\n    a\n", 1),
            ("# a | \n:ru\n\n    a\n", 1),
            ("# | \n:ru\n\n    a\n", 1),
            ("# a | | b\n:ru\n\n    a\n", 1),
            ("# a |\n:ru\n\n    a\n", 1),
            ("# t\n:ru\n\n    a\n    !\n", 5),
        ] {
            assert_eq!(
                error(text),
                format!("glossary.md:{line}: empty form"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn entry_without_a_language_block_is_an_error() {
        for text in [
            "# term\n\nNote.\n",
            "# term\n\nNote.\n\n# next\n:ru\n\n    a\n",
        ] {
            assert_eq!(
                error(text),
                "glossary.md:1: entry has no language block",
                "{text:?}"
            );
        }
    }

    /// Returns an entry with one block for each of `tags`, in this order.
    /// The preferred translation of a block is its tag.
    fn tagged(tags: &[&str]) -> Entry {
        entry(&["term"], tags.iter().map(|tag| block(tag, tag)).collect())
    }

    /// Returns the preferred translation of the block that an entry with
    /// the blocks `tags` gives for the language `lang`. It is equal to the
    /// tag of the block.
    fn selected(tags: &[&str], lang: &str) -> Option<String> {
        tagged(tags)
            .translations(lang)
            .map(|block| block.preferred.clone())
    }

    #[test]
    fn translations_come_from_the_most_specific_block() {
        for (tags, lang, expected) in [
            (vec!["*", "ru", "ru-RU"], "ru-RU", "ru-RU"),
            (vec!["ru-RU", "ru", "*"], "ru-RU", "ru-RU"),
            (vec!["*", "ru"], "ru-RU", "ru"),
            (vec!["ru", "*"], "ru-RU", "ru"),
            (vec!["*"], "ru-RU", "*"),
            (vec!["ru-RU", "*"], "ru", "*"),
            (vec!["ru-RU", "*"], "ru-BY", "*"),
            (vec!["zh", "zh-Hant"], "zh-Hant-TW", "zh-Hant"),
            (vec!["zh", "*"], "zh-Hant-TW", "zh"),
        ] {
            assert_eq!(
                selected(&tags, lang).as_deref(),
                Some(expected),
                "{tags:?} {lang}"
            );
        }
    }

    #[test]
    fn language_selection_ignores_letter_case() {
        for (tags, lang, expected) in [(["ru-RU"], "ru-ru", "ru-RU"), (["RU"], "ru-RU", "RU")] {
            assert_eq!(
                selected(&tags, lang).as_deref(),
                Some(expected),
                "{tags:?} {lang}"
            );
        }
    }

    #[test]
    fn entry_with_no_block_for_the_language_gives_none() {
        for (tags, lang) in [
            (vec!["de"], "ru-RU"),
            (vec!["de", "ru-RU"], "ru"),
            (vec!["rup"], "ru"),
        ] {
            assert_eq!(selected(&tags, lang), None, "{tags:?} {lang}");
        }
    }

    #[test]
    fn instructions_come_from_the_most_specific_preamble_block() {
        let both = read(":*\n:   Keep product names.\n\n:ru\n:   Use formal address.\n");
        let one = read(":ru\n:   Use formal address.\n");

        let text = |glossary: &Glossary, lang: &str| {
            glossary.instructions(lang).map(|block| block.text.clone())
        };
        assert_eq!(text(&both, "ru-RU").as_deref(), Some("Use formal address."));
        assert_eq!(text(&both, "RU-ru").as_deref(), Some("Use formal address."));
        assert_eq!(text(&both, "de").as_deref(), Some("Keep product names."));
        assert_eq!(text(&one, "de"), None);
    }

    /// Tells whether the matcher of `forms` finds a form in `text`.
    fn found(forms: &[&str], text: &str) -> bool {
        matcher(forms).unwrap().is_match(text)
    }

    #[test]
    fn match_starts_and_ends_at_a_word_boundary() {
        for text in ["term", "a term here", "term.", "(term)", "long-term"] {
            assert!(found(&["term"], text), "{text:?}");
        }
        for text in ["terms", "subterm", "my_term", "term2", "2term"] {
            assert!(!found(&["term"], text), "{text:?}");
        }
        assert!(!found(&["cafe"], "cafe\u{301}"));
        assert!(!found(&["include directive"], "include directives"));
        assert!(found(
            &["include directive", "include directives"],
            "include directives"
        ));
    }

    #[test]
    fn form_without_an_uppercase_letter_ignores_case() {
        for text in ["Include directive", "INCLUDE DIRECTIVE"] {
            assert!(found(&["include directive"], text), "{text:?}");
        }
    }

    #[test]
    fn form_with_an_uppercase_letter_is_case_sensitive() {
        for (form, text, expected) in [
            ("Docbake", "Docbake", true),
            ("Docbake", "docbake", false),
            ("Docbake", "DOCBAKE", false),
            ("iOS", "iOS", true),
            ("iOS", "ios", false),
            ("iOS", "IOS", false),
        ] {
            assert_eq!(found(&[form], text), expected, "{form:?} {text:?}");
        }
    }

    #[test]
    fn each_form_of_a_list_keeps_its_case_rule() {
        let forms = ["Docbake", "include directive"];

        assert!(found(&forms, "Docbake"));
        assert!(found(&forms, "An Include Directive"));
        assert!(!found(&forms, "docbake"));

        let reversed = ["include directive", "Docbake"];

        assert!(found(&reversed, "Docbake"));
        assert!(found(&reversed, "Include Directive"));
        assert!(!found(&reversed, "docbake"));
    }

    #[test]
    fn cyrillic_form_uses_the_same_rules() {
        for (form, text, expected) in [
            (
                "директива включения",
                "Директива включения вставляет файл.",
                true,
            ),
            ("директива включения", "ДИРЕКТИВА ВКЛЮЧЕНИЯ", true),
            ("директива включения", "поддиректива включения", false),
            ("директива включения", "директива включениям", false),
            ("Докбейк", "Докбейк", true),
            ("Докбейк", "докбейк", false),
        ] {
            assert_eq!(found(&[form], text), expected, "{form:?} {text:?}");
        }
    }

    #[test]
    fn form_with_punctuation_matches_as_literal_text() {
        for (form, text, expected) in [
            ("C#", "Use C# here.", true),
            ("C#", "C#", true),
            ("C#", "(C#)", true),
            ("C++", "C++ code", true),
            ("C++", "C code", false),
            ("C++", "CCC", false),
            ("a.b", "a.b", true),
            ("a.b", "axb", false),
            ("a|b", "a|b", true),
            ("a|b", "a", false),
            ("what?", "what", false),
            (".NET", "the .NET runtime", true),
            ("--force", "use --force.", true),
            (":::include", "a :::include block", true),
        ] {
            assert_eq!(found(&[form], text), expected, "{form:?} {text:?}");
        }
    }

    #[test]
    fn form_with_punctuation_at_its_edge_does_not_match_next_to_a_word_character() {
        for (form, text) in [
            ("C#", "C#x"),
            ("C#", "xC#"),
            (".NET", "ASP.NET"),
            ("--force", "x--force"),
            ("--force", "--forced"),
        ] {
            assert!(!found(&[form], text), "{form:?} {text:?}");
        }
    }

    #[test]
    fn whitespace_in_a_form_matches_a_whitespace_run() {
        for text in ["front\nmatter", "front\u{a0}matter", "front  matter"] {
            assert!(found(&["front matter"], text), "{text:?}");
        }
        assert!(!found(&["front matter"], "frontmatter"));
        assert!(found(&["front  matter"], "front matter"));
        assert!(found(&["front\u{a0}matter"], "front matter"));
    }

    #[test]
    fn matcher_of_no_usable_form_matches_nothing() {
        let lists: [&[&str]; 3] = [&[], &[""], &["  "]];
        for forms in lists {
            for text in ["", "text", ". "] {
                assert!(!found(forms, text), "{forms:?} {text:?}");
            }
        }
        assert!(found(&["", "term"], "term"));
        assert!(!found(&["", "term"], ". "));
    }

    #[test]
    fn first_form_in_list_order_gives_the_matched_text() {
        let text = "C# code";

        let first = matcher(["C", "C#"]).unwrap();
        let second = matcher(["C#", "C"]).unwrap();

        assert_eq!(first.find(text).map(|m| m.as_str()), Some("C"));
        assert_eq!(second.find(text).map(|m| m.as_str()), Some("C#"));
    }

    #[test]
    fn matcher_accepts_the_forms_of_a_selected_block() {
        let glossary = read(
            "# include directive | include directives\n\
             :ru\n\
             \n\
             \x20   директива включения\n\
             \x20   директивы включения\n\
             \x20   !инклюд\n",
        );
        let entry = &glossary.entries[0];
        let block = entry.translations("ru-RU").unwrap();

        let source = matcher(&entry.source_forms).unwrap();
        let translation = matcher(std::iter::once(&block.preferred).chain(&block.allowed)).unwrap();
        let forbidden = matcher(&block.forbidden).unwrap();

        assert!(source.is_match("Each Include directive inserts a file."));
        assert!(translation.is_match("Эти директивы включения вставляют файлы."));
        assert!(forbidden.is_match("Этот инклюд вставляет файл."));
    }

    /// Returns the segments that `searchable_text` gives for `text`.
    fn segments(text: &str) -> Vec<String> {
        searchable_text(text)
            .unwrap()
            .into_iter()
            .map(|segment| segment.text)
            .collect()
    }

    #[test]
    fn paragraph_line_gives_one_segment() {
        assert_eq!(
            segments("The include directive inserts a file.\n"),
            ["The include directive inserts a file."]
        );
    }

    #[test]
    fn each_block_gives_its_own_segment() {
        for (text, expected) in [
            (
                "# The heading\nThe paragraph.\n",
                vec!["The heading", "The paragraph."],
            ),
            ("- one item\n- two item\n", vec!["one item", "two item"]),
            ("Term\n: The description\n", vec!["Term", "The description"]),
            (
                "| table | name |\n|---|---|\n| cell a | cell b |\n",
                vec!["table", "name", "cell a", "cell b"],
            ),
        ] {
            assert_eq!(segments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn text_joins_across_emphasis_and_strong() {
        let strong = segments("**front** matter\n");

        assert_eq!(strong, ["front matter"]);
        assert!(found(&["front matter"], &strong[0]));
        assert_eq!(
            segments("the *include* **directive**\n"),
            ["the include directive"]
        );
    }

    #[test]
    fn line_break_in_a_block_is_a_newline_in_the_segment() {
        for text in [
            "the include\ndirective\n",
            "the include\\\ndirective\n",
            "the include  \ndirective\n",
        ] {
            assert_eq!(segments(text), ["the include\ndirective"], "{text:?}");
        }
    }

    #[test]
    fn backslash_escape_and_character_reference_stay_as_written() {
        assert_eq!(
            segments("C\\# code and&nbsp;more\n"),
            ["C\\# code and&nbsp;more"]
        );
    }

    #[test]
    fn code_block_gives_no_segment() {
        for block in [
            "```sh\ninclude directive\n```",
            "    include directive",
            "```mermaid\ngraph TD\n  A[include directive] --> B\n```",
        ] {
            let got = segments(&format!("Before.\n\n{block}\n\nAfter.\n"));

            assert_eq!(got, ["Before.", "After."], "{block:?}");
        }
    }

    #[test]
    fn inline_code_divides_the_segment() {
        assert_eq!(
            segments("Use the `include` directive now.\n"),
            ["Use the ", " directive now."]
        );
    }

    #[test]
    fn link_and_image_give_only_their_text() {
        for (text, expected) in [
            (
                "See [the label](target.md \"the title\") here.\n",
                "See the label here.",
            ),
            (
                "See [the label][ref] here.\n\n[ref]: target.md \"the title\"\n",
                "See the label here.",
            ),
            (
                "An ![alternative text](image.png \"the title\") here.\n",
                "An alternative text here.",
            ),
        ] {
            assert_eq!(segments(text), [expected], "{text:?}");
        }
    }

    #[test]
    fn autolink_divides_the_segment() {
        for (text, expected) in [
            (
                "Go to <https://example.com/include> now.\n",
                ["Go to ", " now."],
            ),
            (
                "Go to https://example.com/include now.\n",
                ["Go to ", " now."],
            ),
            ("Mail user@example.com now.\n", ["Mail ", " now."]),
        ] {
            assert_eq!(segments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn html_block_gives_no_segment() {
        assert_eq!(
            segments("<div>\ninclude directive\n</div>\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn inline_html_tag_divides_the_segment() {
        assert_eq!(
            segments("an <abbr title=\"x\">HTML</abbr> tag\n"),
            ["an ", "HTML", " tag"]
        );
    }

    #[test]
    fn front_matter_values_come_first_in_key_order() {
        let text = "---\n\
                    abstract: The abstract\n\
                    author: The author\n\
                    title: The title\n\
                    lang: en-US\n\
                    subtitle: The subtitle\n\
                    ---\n\
                    Body.\n";

        assert_eq!(
            segments(text),
            ["The title", "The subtitle", "The abstract", "Body."]
        );
    }

    #[test]
    fn front_matter_value_that_is_not_a_string_gives_no_segment() {
        assert_eq!(
            segments("---\ntitle: 2024\nabstract: [a, b]\n---\nBody.\n"),
            ["Body."]
        );
    }

    /// Returns the text and the line of each segment that `searchable_text`
    /// gives for `text`.
    fn lines(text: &str) -> Vec<(String, usize)> {
        searchable_text(text)
            .unwrap()
            .into_iter()
            .map(|segment| (segment.text, segment.line))
            .collect()
    }

    /// Returns the text and the line of a segment.
    fn at(text: &str, line: usize) -> (String, usize) {
        (text.to_string(), line)
    }

    #[test]
    fn segment_line_after_the_front_matter_is_the_file_line() {
        for text in [
            "---\ntitle: The title\n---\n\nPara one.\n\nPara two\nline two.\n",
            "---\r\ntitle: The title\r\n---\r\n\r\nPara one.\r\n\r\nPara two\r\nline two.\r\n",
        ] {
            let got = lines(text);

            assert_eq!(got.len(), 3, "{text:?}");
            assert_eq!(got[0], at("The title", 1), "{text:?}");
            assert_eq!(got[1], at("Para one.", 5), "{text:?}");
            assert_eq!(got[2].1, 7, "{text:?}");
        }
    }

    #[test]
    fn front_matter_values_are_at_line_1() {
        assert_eq!(
            lines("---\nlang: en\n\ntitle: The title\nabstract: |\n  The abstract\n---\nBody.\n"),
            [at("The title", 1), at("The abstract\n", 1), at("Body.", 8)]
        );
    }

    #[test]
    fn file_with_no_front_matter_starts_at_line_1() {
        assert_eq!(
            lines("First.\n\nSecond.\n"),
            [at("First.", 1), at("Second.", 3)]
        );
    }

    #[test]
    fn segment_after_inline_code_at_the_end_of_a_line_is_at_the_next_line() {
        assert_eq!(
            lines("Use `x`\nthe directive.\n"),
            [at("Use ", 1), at("\nthe directive.", 2)]
        );
        assert_eq!(
            lines("Use `x` the\ndirective.\n"),
            [at("Use ", 1), at(" the\ndirective.", 1)]
        );
        assert_eq!(
            lines("Use `x`\u{a0}\nthe directive.\n"),
            [at("Use ", 1), at("\u{a0}\nthe directive.", 2)]
        );
    }

    #[test]
    fn table_cell_and_list_item_segments_have_their_lines() {
        assert_eq!(
            lines("Intro.\n\n| a | b |\n|---|---|\n| c | d |\n"),
            [
                at("Intro.", 1),
                at("a", 3),
                at("b", 3),
                at("c", 5),
                at("d", 5)
            ]
        );
        assert_eq!(
            lines("Intro.\n\n- one\n- two\n\n  more\n"),
            [at("Intro.", 1), at("one", 3), at("two", 4), at("more", 6)]
        );
    }

    #[test]
    fn grid_table_cell_segments_have_their_lines() {
        let text = "Intro.\n\n\
                    +-------+-------+\n\
                    | A     | B     |\n\
                    +=======+=======+\n\
                    | one   | two   |\n\
                    | three | four  |\n\
                    +-------+-------+\n\
                    | five  | six   |\n\
                    +-------+-------+\n";

        assert_eq!(
            lines(text),
            [
                at("Intro.", 1),
                at("A", 4),
                at("B", 4),
                at("one\nthree", 6),
                at("two\nfour", 6),
                at("five", 9),
                at("six", 9),
            ]
        );
    }

    #[test]
    fn multiline_table_cell_segments_have_their_lines() {
        let text = "Intro.\n\n\
                    -------------------\n\
                    Alpha    Beta\n\
                    -------- ----------\n\
                    one      two\n\
                    three    four\n\
                    \n\
                    five     six\n\
                    -------------------\n";

        assert_eq!(
            lines(text),
            [
                at("Intro.", 1),
                at("Alpha", 4),
                at("Beta", 4),
                at("one\nthree", 6),
                at("two\nfour", 6),
                at("five", 9),
                at("six", 9),
            ]
        );
    }

    #[test]
    fn invalid_front_matter_is_an_error() {
        let yaml = searchable_text("---\ntitle: [Tables\n---\nBody.\n").unwrap_err();
        let sequence = searchable_text("---\n- title\n---\nBody.\n").unwrap_err();

        assert!(
            yaml.to_string().starts_with("invalid YAML front matter: "),
            "{yaml}"
        );
        assert_eq!(
            sequence.to_string(),
            "invalid YAML front matter: YAML metadata must be a mapping"
        );
    }

    #[test]
    fn rule_line_at_the_start_of_the_body_is_not_front_matter() {
        assert_eq!(
            segments("---\ntitle: T\n---\n---\nBody text\n---\nMore\n"),
            ["T", "Body text", "More"]
        );
    }

    #[test]
    fn line_of_four_dashes_at_the_start_is_not_front_matter() {
        assert_eq!(
            segments("----\ntitle: The four dash title\n----\nBody.\n"),
            ["title: The four dash title", "Body."]
        );
    }

    #[test]
    fn caption_prefix_is_not_in_the_segment() {
        let table = "| a | b |\n|---|---|\n| c | d |\n";

        let caption = segments(&format!("Table: The CLI flags\n\n{table}"));
        let with_id = segments(&format!(
            "Table: The CLI options {{#table-flags}}\n\n{table}"
        ));

        assert_eq!(caption, ["The CLI flags", "a", "b", "c", "d"]);
        assert!(!found(&["table"], &caption[0]));
        assert!(found(&["flags"], &caption[0]));
        assert_eq!(with_id, ["The CLI options", "a", "b", "c", "d"]);
    }

    #[test]
    fn caption_prefix_with_no_block_next_to_it_is_not_in_the_segment() {
        for (text, expected) in [
            ("Table: The CLI flags\n", vec!["The CLI flags"]),
            (
                "Figure: The data flow\n\nListing:   The loop\n\nText.\n",
                vec!["The data flow", "The loop", "Text."],
            ),
            ("The Table: text\n", vec!["The Table: text"]),
        ] {
            assert_eq!(segments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn caption_with_only_an_attribute_block_gives_no_segment() {
        let got = segments("Table: {#cli-output-table}\n\n| a | b |\n|---|---|\n| c | d |\n");

        assert_eq!(got, ["a", "b", "c", "d"]);
    }

    #[test]
    fn attribute_block_in_the_middle_of_a_caption_stays_in_the_segment() {
        assert_eq!(
            segments("Table: The {#cli-options} table of options\n"),
            ["The {#cli-options} table of options"]
        );
    }

    #[test]
    fn braces_at_the_end_of_a_paragraph_with_no_caption_prefix_stay_in_the_segment() {
        assert_eq!(
            segments("The set of the options {#cli-options}\n"),
            ["The set of the options {#cli-options}"]
        );
    }

    #[test]
    fn lowercase_caption_prefix_is_not_in_the_segment() {
        assert_eq!(
            segments("figure: see the text below\n"),
            ["see the text below"]
        );
    }

    #[test]
    fn caption_prefix_on_the_second_line_of_a_paragraph_stays_in_the_segment() {
        assert_eq!(
            segments("Intro line\nTable: on second line of paragraph\n"),
            ["Intro line\nTable: on second line of paragraph"]
        );
    }

    #[test]
    fn caption_prefix_in_a_heading_stays_in_the_segment() {
        assert_eq!(segments("# Table: heading text\n"), ["Table: heading text"]);
    }

    #[test]
    fn caption_prefix_in_a_table_cell_stays_in_the_segment() {
        assert_eq!(
            segments("| Table: cell text | b |\n|---|---|\n| c | d |\n"),
            ["Table: cell text", "b", "c", "d"]
        );
    }

    /// Returns the preferred translation of each term that `glossary_terms`
    /// gives for the Markdown text `source_text`, the glossary text
    /// `glossary`, and the language `ru-RU`.
    fn terms(source_text: &str, glossary: &str) -> Vec<String> {
        glossary_terms(source_text, &read(glossary), "ru-RU")
            .unwrap()
            .into_iter()
            .map(|(_, block)| block.preferred.clone())
            .collect()
    }

    #[test]
    fn terms_are_the_entries_with_a_source_form_in_the_text() {
        let glossary = read(
            "# table | tables\n:de\n\n    Tabelle\n:ru\n\n    таблица\n\n\
             # list\n:ru\n\n    список\n\n\
             # include directive\n:ru\n\n    директива включения\n",
        );

        let got = glossary_terms(
            "The include directive inserts the tables.\n",
            &glossary,
            "ru-RU",
        )
        .unwrap();

        assert_eq!(
            got,
            [
                (&glossary.entries[0], &glossary.entries[0].blocks[1]),
                (&glossary.entries[2], &glossary.entries[2].blocks[0]),
            ]
        );
    }

    #[test]
    fn term_that_continues_on_the_next_line_is_found() {
        let got = terms(
            "the include\ndirective\n",
            "# include directive\n:ru\n\n    директива включения\n",
        );

        assert_eq!(got, ["директива включения"]);
    }

    #[test]
    fn term_outside_the_searched_text_is_not_found() {
        for text in [
            "Text.\n\n```sh\ninclude\n```\n",
            "Use `include` here.\n",
            "See [the page](include.md) here.\n",
            "Go to <https://example.com/include> now.\n",
        ] {
            let got = terms(text, "# include\n:ru\n\n    включение\n");

            assert_eq!(got, Vec::<String>::new(), "{text:?}");
        }
    }

    #[test]
    fn term_in_the_title_is_found_and_term_in_another_key_is_not() {
        let glossary = "# include\n:ru\n\n    включение\n";

        let title = terms("---\ntitle: The include block\n---\nText.\n", glossary);
        let author = terms("---\nauthor: The include block\n---\nText.\n", glossary);

        assert_eq!(title, ["включение"]);
        assert_eq!(author, Vec::<String>::new());
    }

    #[test]
    fn entry_with_no_block_for_the_language_is_not_a_term() {
        let got = terms(
            "A table, a list, and a name.\n",
            "# table\n:de\n\n    Tabelle\n\n# list\n:ru\n\n    список\n\n# name\n:*\n\n    Name\n",
        );

        assert_eq!(got, ["список", "Name"]);
    }

    #[test]
    fn term_does_not_match_across_inline_code_and_across_blocks() {
        for text in ["include `x` directive\n", "include\n\ndirective\n"] {
            let got = terms(
                text,
                "# include directive\n:ru\n\n    директива включения\n",
            );

            assert_eq!(got, Vec::<String>::new(), "{text:?}");
        }
    }

    #[test]
    fn entries_with_the_same_source_term_are_both_returned() {
        let got = terms(
            "Press the key.\n",
            "# key\n:ru\n\n    клавиша\n\n# key\n:ru\n\n    ключ\n",
        );

        assert_eq!(got, ["клавиша", "ключ"]);
    }

    #[test]
    fn term_in_a_segment_after_the_first_one_is_found() {
        let glossary = "# include\n:ru\n\n    включение\n";

        let paragraph = terms("The first paragraph.\n\nThe include block.\n", glossary);
        let body = terms("---\ntitle: The title\n---\nThe include block.\n", glossary);

        assert_eq!(paragraph, ["включение"]);
        assert_eq!(body, ["включение"]);
    }

    #[test]
    fn term_in_the_attribute_block_of_a_caption_is_not_found() {
        let got = terms(
            "Table: The CLI options {#table-flags}\n\n| a | b |\n|---|---|\n| c | d |\n",
            "# flags\n:ru\n\n    флаги\n",
        );

        assert_eq!(got, Vec::<String>::new());
    }

    #[test]
    fn invalid_front_matter_is_an_error_of_the_term_search() {
        let glossary = read("# include\n:ru\n\n    включение\n");

        let err = glossary_terms(
            "---\ntitle: [The include block\n---\nText.\n",
            &glossary,
            "ru-RU",
        )
        .unwrap_err();

        assert!(
            err.to_string().starts_with("invalid YAML front matter: "),
            "{err}"
        );
    }

    /// Returns a temporary directory and its canonical path.
    fn base_dir() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        (dir, base)
    }

    /// Returns metadata with the value `value` in the `glossary` key.
    fn metadata(value: JsonValue) -> JsonMap<String, JsonValue> {
        let mut metadata = JsonMap::new();
        metadata.insert("glossary".to_string(), value);
        metadata
    }

    #[test]
    fn no_glossary_key_gives_none() {
        let (_dir, base) = base_dir();

        let got = load(&JsonMap::new(), &base, &base.join("en")).unwrap();

        assert_eq!(got, None);
    }

    #[test]
    fn relative_path_resolves_from_the_source_dir() {
        let (_dir, base) = base_dir();
        write(
            &base.join("en").join("glossary.md"),
            "# term\n:ru\n\n    термин\n",
        );

        let got = load(&metadata(json!("glossary.md")), &base, &base.join("en")).unwrap();

        assert_eq!(
            got,
            Some(entries(vec![entry(&["term"], vec![block("ru", "термин")])]))
        );
    }

    #[test]
    fn path_with_a_leading_slash_resolves_from_the_base_dir() {
        let (_dir, base) = base_dir();
        write(
            &base.join("shared").join("glossary.md"),
            "# term\n:ru\n\n    термин\n",
        );

        let got = load(
            &metadata(json!("/shared/glossary.md")),
            &base,
            &base.join("en"),
        )
        .unwrap();

        assert_eq!(
            got,
            Some(entries(vec![entry(&["term"], vec![block("ru", "термин")])]))
        );
    }

    #[test]
    fn missing_file_is_an_error() {
        let (_dir, base) = base_dir();
        fs::create_dir_all(base.join("en")).unwrap();

        let err = load(&metadata(json!("missing.txt")), &base, &base.join("en")).unwrap_err();

        assert_eq!(err.to_string(), "glossary: cannot use missing.txt");
    }

    #[test]
    fn value_that_is_not_a_path_is_an_error() {
        let (_dir, base) = base_dir();

        for value in [json!(""), json!(null), json!(1), json!(["a.md"])] {
            let err = load(&metadata(value.clone()), &base, &base.join("en")).unwrap_err();

            assert_eq!(
                err.to_string(),
                "glossary: the value must be a path to a glossary file",
                "{value}"
            );
        }
    }

    #[test]
    fn path_outside_the_base_dir_is_an_error() {
        let (_dir, parent) = base_dir();
        let base = parent.join("root");
        fs::create_dir_all(base.join("en")).unwrap();
        write(&parent.join("glossary.md"), "# term\n:ru\n\n    термин\n");

        let err = load(
            &metadata(json!("../../glossary.md")),
            &base,
            &base.join("en"),
        )
        .unwrap_err();

        assert_eq!(err.to_string(), "glossary: cannot use ../../glossary.md");
        assert!(
            format!("{err:#}").contains("escapes the project root"),
            "{err:#}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn link_to_a_file_outside_the_base_dir_is_an_error() {
        let (_dir, parent) = base_dir();
        let base = parent.join("root");
        fs::create_dir_all(base.join("en")).unwrap();
        write(&parent.join("glossary.md"), "# term\n:ru\n\n    термин\n");
        std::os::unix::fs::symlink(
            parent.join("glossary.md"),
            base.join("en").join("glossary.md"),
        )
        .unwrap();

        let err = load(&metadata(json!("glossary.md")), &base, &base.join("en")).unwrap_err();

        assert!(
            format!("{err:#}").contains("escapes the project root"),
            "{err:#}"
        );
    }

    #[test]
    fn path_to_a_directory_is_an_error() {
        let (_dir, base) = base_dir();
        let path = base.join("en").join("sub");
        fs::create_dir_all(&path).unwrap();

        let err = load(&metadata(json!("sub")), &base, &base.join("en")).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("failed to read {}", path.display())
        );
    }

    #[test]
    fn parse_error_names_the_file_and_the_line() {
        let (_dir, base) = base_dir();
        let path = base.join("en").join("glossary.md");
        write(&path, "Text.\n\n## term\n");

        let err = load(&metadata(json!("glossary.md")), &base, &base.join("en")).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "{}:3: entry heading must have level 1, found level 2",
                path.display()
            )
        );
    }
}
