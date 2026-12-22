use super::*;

// ============================================================================
// Parser extension
// ============================================================================

/// Options for the diagram parser.
#[derive(Debug, Clone)]
pub struct DiagramParserOptions {
    pub mermaid_enabled: bool,
    pub plantuml_enabled: bool,
    pub typst_enabled: bool,
    pub d2_enabled: bool,
}

impl Default for DiagramParserOptions {
    fn default() -> Self {
        Self {
            mermaid_enabled: true,
            plantuml_enabled: true,
            typst_enabled: true,
            d2_enabled: true,
        }
    }
}

impl ParserOptions for DiagramParserOptions {}

impl DiagramParserOptions {
    /// Returns `true` if the options enable code blocks of this diagram type.
    fn is_enabled(&self, diagram_type: DiagramType) -> bool {
        match diagram_type {
            DiagramType::Mermaid => self.mermaid_enabled,
            DiagramType::PlantUml => self.plantuml_enabled,
            DiagramType::Typst => self.typst_enabled,
            DiagramType::D2 => self.d2_enabled,
            DiagramType::DrawIo => false,
        }
    }
}

/// Fenced code block languages that docbake renders as diagrams.
const DIAGRAM_CODE_BLOCK_LANGUAGES: &[(&str, DiagramType)] = &[
    ("mermaid", DiagramType::Mermaid),
    ("plantuml", DiagramType::PlantUml),
    ("typst", DiagramType::Typst),
    ("d2", DiagramType::D2),
];

/// Returns the fenced code block languages that docbake renders as
/// diagrams, in table order.
#[cfg(any(feature = "cli", test))]
pub(crate) fn diagram_code_block_languages() -> impl Iterator<Item = &'static str> {
    DIAGRAM_CODE_BLOCK_LANGUAGES.iter().map(|(name, _)| *name)
}

/// Returns the diagram type for the language of a fenced code block, or
/// `None` if docbake does not render that language as a diagram. The match
/// is exact and case-sensitive.
pub(crate) fn diagram_type_for_language(language: &str) -> Option<DiagramType> {
    DIAGRAM_CODE_BLOCK_LANGUAGES
        .iter()
        .find(|(name, _)| *name == language)
        .map(|(_, diagram_type)| *diagram_type)
}

/// Returns the fenced code block language for `diagram_type`, or `None`
/// if no code block language gives that diagram type.
pub(crate) fn diagram_code_block_language(diagram_type: DiagramType) -> Option<&'static str> {
    DIAGRAM_CODE_BLOCK_LANGUAGES
        .iter()
        .find(|(_, table_type)| *table_type == diagram_type)
        .map(|(name, _)| *name)
}

#[derive(Debug)]
struct DiagramAstTransformer {
    options: DiagramParserOptions,
}

impl DiagramAstTransformer {
    fn with_options(options: DiagramParserOptions) -> Self {
        Self { options }
    }
}

/// Returns `true` if the node has the `.as-code` class in its attributes.
fn has_as_code_class(arena: &Arena, node_ref: NodeRef, source: &str) -> bool {
    arena[node_ref]
        .attributes()
        .get("class")
        .is_some_and(|v| v.str(source).split_whitespace().any(|c| c == "as-code"))
}

impl AstTransformer for DiagramAstTransformer {
    fn transform(
        &self,
        arena: &mut Arena,
        doc_ref: NodeRef,
        reader: &mut text::BasicReader,
        _ctx: &mut rd_parser::Context,
    ) {
        // Phase 1: collect code blocks that should become diagrams (read-only walk).
        let mut target_codes: Vec<(NodeRef, DiagramType)> = Vec::new();
        walk(arena, doc_ref, &mut |arena: &Arena,
                                   node_ref: NodeRef,
                                   entering: bool|
         -> Result<WalkStatus> {
            if entering && matches_kind!(arena[node_ref], CodeBlock) {
                // The `.as-code` class suppresses diagram transformation,
                // keeping the block as ordinary syntax-highlighted code.
                if has_as_code_class(arena, node_ref, reader.source()) {
                    return Ok(WalkStatus::Continue);
                }
                let code_block = as_kind_data!(arena[node_ref], CodeBlock);
                let lang = code_block.language(reader.source());
                if let Some(lang) = lang.as_option().map(|v| v.str(reader.source())) {
                    if let Some(diagram_type) = diagram_type_for_language(&lang) {
                        if self.options.is_enabled(diagram_type) {
                            target_codes.push((node_ref, diagram_type));
                        }
                    }
                }
            }
            Ok(WalkStatus::Continue)
        })
        .ok();

        // Phase 2: replace collected code blocks with Diagram nodes.
        for (code_ref, diagram_type) in target_codes {
            let code_block = as_kind_data!(arena[code_ref], CodeBlock);
            let lines = code_block.value().clone();
            let pos = arena[code_ref].pos();
            let diagram = arena.new_node(Diagram::new(diagram_type));
            if let Some(pos) = pos {
                arena[diagram].set_pos(pos);
            }
            as_extension_data_mut!(arena, diagram, Diagram).set_value(lines);
            let hbl = as_type_data!(arena, code_ref, Block).has_blank_previous_line();
            as_type_data_mut!(arena, diagram, Block).set_blank_previous_line(hbl);
            // Propagate user attributes (e.g. {width=50%}) from the original
            // code block to the replacement Diagram node so that renderers can
            // apply them to the output element.
            let attrs: Vec<_> = arena[code_ref]
                .attributes()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (key, value) in attrs {
                arena[diagram].attributes_mut().insert(key, value);
            }
            arena[code_ref]
                .parent()
                .unwrap()
                .replace_child(arena, code_ref, diagram);
        }
    }
}

impl From<DiagramAstTransformer> for AnyAstTransformer {
    fn from(t: DiagramAstTransformer) -> Self {
        AnyAstTransformer::Extension(Box::new(t))
    }
}

/// Returns a parser extension that detects diagram code blocks and transforms
/// them into [`Diagram`] AST nodes.
pub fn diagram_parser_extension(options: DiagramParserOptions) -> impl ParserExtension {
    ParserExtensionFn::new(|p: &mut Parser| {
        p.add_ast_transformer(DiagramAstTransformer::with_options, options, 100);
    })
}
