use std::collections::HashMap;
use std::path::PathBuf;

use rushdown::ast::{Arena, NodeRef};
use serde_json::{Map as JsonMap, Value as JsonValue};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeLocation {
    pub(crate) doc_id: usize,
    pub(crate) node: String,
}

impl NodeLocation {
    pub(crate) fn new(doc_id: usize, node_ref: NodeRef) -> Self {
        Self {
            doc_id,
            node: node_ref.to_string(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct IncludeEntry {
    pub(crate) doc_id: usize,
    pub(crate) heading_shift: usize,
    #[cfg_attr(not(feature = "cli"), allow(dead_code))]
    pub(crate) target_path: PathBuf,
}

#[derive(Debug)]
pub struct FootnoteDefinitionEntry {
    pub node_ref: NodeRef,
}

#[derive(Debug)]
pub struct DocumentOccurrence {
    pub id: usize,
    pub path: PathBuf,
    pub source: String,
    pub arena: Arena,
    pub doc_ref: NodeRef,
    pub(super) includes: Vec<(NodeRef, Vec<IncludeEntry>)>,
    pub footnote_definitions: HashMap<String, FootnoteDefinitionEntry>,
    pub metadata: JsonMap<String, JsonValue>,
}

impl DocumentOccurrence {
    #[cfg(any(feature = "cli", test))]
    pub(crate) fn document_metadata(&self) -> JsonMap<String, JsonValue> {
        self.metadata.clone()
    }

    pub(super) fn include_entries(&self, node_ref: NodeRef) -> Option<&[IncludeEntry]> {
        self.includes.iter().find_map(|(include_ref, entries)| {
            (*include_ref == node_ref).then_some(entries.as_slice())
        })
    }

    #[cfg(any(feature = "cli", test))]
    pub(crate) fn footnote_definition(&self, label: &str) -> Option<&FootnoteDefinitionEntry> {
        self.footnote_definitions.get(label)
    }
}
