use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use rushdown::ast::{self, Arena, KindData, NodeRef, WalkStatus};
use rushdown::parser::AstTransformer as _;
use rushdown::text::BasicReader;
use rushdown_fenced_div::FencedDiv;
use rushdown_meta::MetaBlock;
use serde_json::{Map as JsonMap, Value as JsonValue};

use super::types::{DocumentOccurrence, FootnoteDefinitionEntry, IncludeEntry};
use super::DocumentGraph;
use crate::debug::DebugDumper;
use crate::markdown::markdown_parser;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ParseOptions {
    pub(crate) transform_diagram_images: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            transform_diagram_images: true,
        }
    }
}

pub(crate) fn parse_document_graph(
    base_dir: &Path,
    logger: &DebugDumper,
    source_path: &Path,
) -> Result<DocumentGraph> {
    parse_document_graph_with_options(base_dir, logger, source_path, ParseOptions::default())
}

pub(crate) fn parse_document_graph_with_options(
    base_dir: &Path,
    logger: &DebugDumper,
    source_path: &Path,
    options: ParseOptions,
) -> Result<DocumentGraph> {
    let mut builder = GraphBuilder::new(base_dir, logger, options);
    let root_id = builder.build_document(source_path, true)?;
    let mut graph = DocumentGraph {
        root_id,
        documents: builder.documents,
        rendered_nodes: Vec::new(),
        occurrences_by_path: HashMap::new(),
        first_heading_by_doc: HashMap::new(),
        anchor_targets: HashMap::new(),
        automatic_anchors: HashMap::new(),
        fragment_anchors: HashSet::new(),
        link_targets: HashMap::new(),
        image_targets: HashMap::new(),
        broken_targets: HashSet::new(),
        asset_targets: HashSet::new(),
    };
    graph.build_occurrence_index();
    graph.build_rendered_nodes();
    Ok(graph)
}

struct GraphBuilder {
    base_dir: PathBuf,
    logger: DebugDumper,
    options: ParseOptions,
    documents: Vec<DocumentOccurrence>,
    stack: Vec<PathBuf>,
}

impl GraphBuilder {
    fn new(base_dir: &Path, logger: &DebugDumper, options: ParseOptions) -> Self {
        Self {
            base_dir: base_dir.to_path_buf(),
            logger: logger.clone(),
            options,
            documents: Vec::new(),
            stack: Vec::new(),
        }
    }

    fn build_document(&mut self, path: &Path, keep_front_matter: bool) -> Result<usize> {
        let canonical = path
            .canonicalize()
            .with_context(|| format!("failed to resolve {}", path.display()))?;
        if self.stack.contains(&canonical) {
            let chain = self
                .stack
                .iter()
                .chain(std::iter::once(&canonical))
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(" -> ");
            bail!("include cycle detected: {chain}");
        }
        if !canonical.starts_with(&self.base_dir) {
            bail!(
                "include target {} is outside the project root {}",
                canonical.display(),
                self.base_dir.display()
            );
        }

        self.logger
            .log(format_args!("parsing {}", canonical.display()));
        let source = fs::read_to_string(&canonical)
            .with_context(|| format!("failed to read {}", canonical.display()))?;
        let (front_matter, body) = split_front_matter(&source);
        // An empty line replaces each front matter line, so that source
        // lines in diagnostics match the lines of the file.
        let parsed_source = match front_matter {
            Some(front_matter) if !keep_front_matter => {
                "\n".repeat(front_matter.matches('\n').count()) + body
            }
            _ => source,
        };

        let parser = markdown_parser();
        let (mut arena, doc_ref) =
            parser.parse(&parsed_source, rushdown::parser::ParseOptions::default());
        let metadata = remove_front_matter_block(&mut arena, doc_ref, &parsed_source, &canonical)?;

        // Transform diagram images (.puml, .mmd, .drawio) into Diagram AST nodes.
        let source_dir = canonical.parent().unwrap_or(&self.base_dir);
        if self.options.transform_diagram_images {
            crate::diagram::transform_diagram_images(
                &mut arena,
                doc_ref,
                &parsed_source,
                source_dir,
                &self.base_dir,
            )?;
        }

        // Run caption detection after all diagram transforms are complete,
        // so that Figure: captions can match both code-block diagrams and
        // file-based diagram images (.puml, .mmd).
        {
            let mut reader = BasicReader::new(&parsed_source);
            let mut ctx = rushdown::parser::Context::new();
            crate::caption::CaptionAstTransformer::new().transform(
                &mut arena,
                doc_ref,
                &mut reader,
                &mut ctx,
            );
        }

        let rel = canonical
            .strip_prefix(&self.base_dir)
            .unwrap_or(&canonical)
            .to_path_buf();
        validate_fence_conditions(&arena, doc_ref, &parsed_source).map_err(|(offset, e)| {
            let line = super::resolve::byte_offset_to_line(&parsed_source, offset);
            anyhow!("{}:{line}: {e:#}", rel.display())
        })?;
        let raw_includes = collect_include_specs(&arena, doc_ref, &parsed_source, &canonical)?;
        let footnote_definitions =
            collect_footnote_definitions(&arena, doc_ref, &parsed_source, &canonical)?;

        let doc_id = self.documents.len();
        self.documents.push(DocumentOccurrence {
            id: doc_id,
            path: canonical.clone(),
            source: parsed_source,
            arena,
            doc_ref,
            includes: Vec::new(),
            footnote_definitions,
            metadata,
        });

        self.stack.push(canonical.clone());
        let mut include_map = Vec::new();
        for raw_include in raw_includes {
            let mut entries = Vec::new();
            for raw_entry in raw_include.entries {
                let target = resolve_include_target(
                    &self.base_dir,
                    canonical.parent().unwrap_or(&self.base_dir),
                    &raw_entry.target,
                )
                .map_err(|e| {
                    let base_prefix = format!("{}/", self.base_dir.display());
                    let message = format!("{e:#}").replace(&base_prefix, "");
                    anyhow!("{}:{}: {message}", rel.display(), raw_entry.line)
                })?;
                let child_id = self.build_document(&target, false)?;
                entries.push(IncludeEntry {
                    doc_id: child_id,
                    heading_shift: raw_entry.heading_shift,
                    target_path: target,
                });
            }
            include_map.push((raw_include.node_ref, entries));
        }
        self.documents[doc_id].includes = include_map;
        self.stack.pop();

        Ok(doc_id)
    }
}

struct RawIncludeSpec {
    node_ref: NodeRef,
    entries: Vec<RawIncludeEntry>,
}

struct RawIncludeEntry {
    heading_shift: usize,
    target: String,
    /// 1-based source line of the entry heading.
    line: usize,
}

/// Parse the `if-format` and `if-variant` attributes of every fenced div.
/// On error, return the byte offset of the fenced div with the error.
fn validate_fence_conditions(
    arena: &Arena,
    doc_ref: NodeRef,
    source: &str,
) -> std::result::Result<(), (usize, anyhow::Error)> {
    let mut result = Ok(());
    let _ = ast::walk(arena, doc_ref, &mut |arena: &Arena,
                                            node_ref: NodeRef,
                                            entering: bool|
     -> std::result::Result<
        WalkStatus,
        std::io::Error,
    > {
        if entering {
            if let Err(e) = crate::conditional::parse_fence_conditions(arena, node_ref, source) {
                result = Err((arena[node_ref].pos().unwrap_or_default(), e));
                return Ok(WalkStatus::Stop);
            }
        }
        Ok(WalkStatus::Continue)
    });
    result
}

fn collect_include_specs(
    arena: &Arena,
    doc_ref: NodeRef,
    source: &str,
    path: &Path,
) -> Result<Vec<RawIncludeSpec>> {
    let mut specs = Vec::new();

    fn is_include_div(arena: &Arena, node_ref: NodeRef, source: &str) -> bool {
        rushdown::matches_extension_kind!(arena, node_ref, FencedDiv)
            && arena[node_ref]
                .attributes()
                .get("class")
                .map(|v| v.str(source))
                .is_some_and(|classes| classes.split_whitespace().any(|c| c == "include"))
    }

    fn visit(
        arena: &Arena,
        node_ref: NodeRef,
        doc_ref: NodeRef,
        source: &str,
        path: &Path,
        in_include: bool,
        specs: &mut Vec<RawIncludeSpec>,
    ) -> Result<()> {
        let is_include = is_include_div(arena, node_ref, source);
        if is_include {
            if in_include {
                bail!(
                    "nested :::include blocks are not allowed in {}",
                    path.display()
                );
            }
            if arena[node_ref].parent() != Some(doc_ref) {
                bail!(
                    ":::include blocks must be top-level document blocks in {}",
                    path.display()
                );
            }
            specs.push(extract_include_spec(arena, node_ref, source, path)?);
        }
        for child in arena[node_ref].children(arena) {
            visit(
                arena,
                child,
                doc_ref,
                source,
                path,
                in_include || is_include,
                specs,
            )?;
        }
        Ok(())
    }

    visit(arena, doc_ref, doc_ref, source, path, false, &mut specs)?;
    Ok(specs)
}

fn extract_include_spec(
    arena: &Arena,
    node_ref: NodeRef,
    source: &str,
    path: &Path,
) -> Result<RawIncludeSpec> {
    let mut entries = Vec::new();
    for child in arena[node_ref].children(arena) {
        let KindData::Heading(heading) = arena[child].kind_data() else {
            bail!(
                "include block in {} may only contain markdown heading links",
                path.display()
            );
        };
        if !arena[child].attributes().is_empty() {
            bail!(
                "include entry headings may not have attributes in {}",
                path.display()
            );
        }

        let mut children = arena[child].children(arena);
        let first = children
            .next()
            .ok_or_else(|| anyhow!("include entry heading is empty in {}", path.display()))?;
        if children.next().is_some() {
            bail!(
                "include entry heading must contain exactly one markdown link in {}",
                path.display()
            );
        }

        let KindData::Link(link) = arena[first].kind_data() else {
            bail!(
                "include entry heading must contain exactly one markdown link in {}",
                path.display()
            );
        };
        if arena[first].children(arena).next().is_none() {
            bail!("include entry link must have a label in {}", path.display());
        }

        let target = link.destination().str(source);
        if target.contains('#') {
            bail!(
                "include targets may not contain fragments in {}",
                path.display()
            );
        }
        entries.push(RawIncludeEntry {
            heading_shift: heading.level().saturating_sub(1) as usize,
            target: target.to_string(),
            line: super::resolve::byte_offset_to_line(
                source,
                arena[child].pos().unwrap_or_default(),
            ),
        });
    }

    Ok(RawIncludeSpec { node_ref, entries })
}

fn resolve_include_target(base_dir: &Path, base: &Path, target: &str) -> Result<PathBuf> {
    super::resolve::resolve_base_path(base_dir, base, target)
}

/// Deletes the front matter block that the meta parser puts first in the
/// document at `doc_ref` and returns its YAML mapping. serde_yaml parses the
/// block text. Returns an error when the front matter of `path` is not a YAML
/// mapping.
pub(crate) fn remove_front_matter_block(
    arena: &mut Arena,
    doc_ref: NodeRef,
    source: &str,
    path: &Path,
) -> Result<JsonMap<String, JsonValue>> {
    let Some(first) = arena[doc_ref].first_child() else {
        return Ok(JsonMap::new());
    };
    if !rushdown::matches_extension_kind!(arena, first, MetaBlock) {
        return Ok(JsonMap::new());
    }
    let yaml: String = rushdown::as_extension_data!(arena, first, MetaBlock)
        .value()
        .iter()
        .map(|segment| segment.str(source))
        .collect();
    let metadata = match serde_yaml::from_str(&yaml) {
        Ok(JsonValue::Object(map)) => map,
        Ok(_) => bail!(
            "{}: invalid YAML front matter: YAML metadata must be a mapping",
            path.display()
        ),
        Err(error) => bail!("{}: invalid YAML front matter: {error}", path.display()),
    };
    first.delete(arena);
    Ok(metadata)
}

/// The message for front matter with delimiter lines that are not exactly
/// `---`.
pub(crate) const DELIMITERS: &str =
    "the front matter must start and end with a line that is exactly `---`";

/// Returns true when the Markdown parser reads a metadata block at the
/// start of `text`.
#[cfg(feature = "cli")]
pub(crate) fn has_meta_block(text: &str) -> bool {
    let (arena, doc_ref) = markdown_parser().parse(text, rushdown::parser::ParseOptions::default());
    starts_with_meta_block(&arena, doc_ref)
}

/// Returns true when the first block of the parsed document is a metadata
/// block.
pub(crate) fn starts_with_meta_block(arena: &Arena, doc_ref: NodeRef) -> bool {
    arena[doc_ref]
        .first_child()
        .is_some_and(|first| rushdown::matches_extension_kind!(arena, first, MetaBlock))
}

/// Splits `input` into the YAML front matter and the body. The front matter
/// starts with a `---` line at the start of `input` and ends with the next
/// `---` line; the returned front matter includes the two `---` lines. When
/// `input` has no front matter, gives `None` and all of `input`.
pub fn split_front_matter(input: &str) -> (Option<String>, &str) {
    let Some(_rest) = input.strip_prefix("---") else {
        return (None, input);
    };
    let Some(mut offset) = consume_line_ending(input, 3) else {
        return (None, input);
    };

    while offset < input.len() {
        let line_end = input[offset..]
            .find('\n')
            .map_or(input.len(), |index| offset + index + 1);
        let line = input[offset..line_end].trim_end_matches(['\r', '\n']);
        if line == "---" {
            let front_matter = input[..line_end].to_string();
            return (Some(front_matter), &input[line_end..]);
        }
        offset = line_end;
    }
    (None, input)
}

fn consume_line_ending(input: &str, prefix_len: usize) -> Option<usize> {
    let suffix = input.get(prefix_len..)?;
    if suffix.starts_with("\r\n") {
        Some(prefix_len + 2)
    } else if suffix.starts_with('\n') {
        Some(prefix_len + 1)
    } else {
        None
    }
}

/// Gives the footnote definitions of one document by label. Gives an error
/// when a label cannot be read.
pub fn collect_footnote_definitions(
    arena: &Arena,
    doc_ref: NodeRef,
    markdown: &str,
    path: &Path,
) -> Result<HashMap<String, FootnoteDefinitionEntry>> {
    let mut definition_nodes = Vec::new();
    let _ = ast::walk(arena, doc_ref, &mut |arena: &Arena,
                                            node_ref: NodeRef,
                                            entering: bool|
     -> std::result::Result<
        WalkStatus,
        std::io::Error,
    > {
        if entering
            && rushdown::matches_extension_kind!(
                arena,
                node_ref,
                rushdown_footnote::FootnoteDefinition
            )
        {
            definition_nodes.push(node_ref);
            return Ok(WalkStatus::SkipChildren);
        }
        Ok(WalkStatus::Continue)
    });

    let mut map = HashMap::new();
    for node_ref in definition_nodes {
        let Some(label) = footnote_definition_label_from_source(arena, node_ref, markdown) else {
            let pos = arena[node_ref].pos().unwrap_or_default();
            bail!(
                "failed to read footnote definition label in {} at byte offset {}",
                path.display(),
                pos
            );
        };
        map.insert(label, FootnoteDefinitionEntry { node_ref });
    }
    Ok(map)
}

fn footnote_definition_label_from_source(
    arena: &Arena,
    node_ref: NodeRef,
    markdown: &str,
) -> Option<String> {
    let pos = arena[node_ref].pos()?;
    let tail = source_tail_at_pos(markdown, pos)?;
    parse_footnote_label(tail)
}

fn source_tail_at_pos(source: &str, pos: usize) -> Option<&str> {
    if pos > source.len() {
        return None;
    }
    let end = source[pos..]
        .find('\n')
        .map(|idx| pos + idx)
        .unwrap_or(source.len());
    Some(source[pos..end].trim_end_matches('\r'))
}

fn parse_footnote_label(line: &str) -> Option<String> {
    let line = line.trim_start_matches([' ', '\t']);
    let rest = line.strip_prefix("[^")?;
    let end = rest.find(']')?;
    if end == 0 {
        return None;
    }
    let label = &rest[..end];
    let tail = rest[end + 1..].trim_start_matches([' ', '\t']);
    if !tail.starts_with(':') {
        return None;
    }
    Some(label.to_string())
}
