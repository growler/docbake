mod blocks;
mod core;
mod footnotes;
mod inline;
mod source_recovery;
mod tables;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use rushdown::ast::NodeRef;

use crate::conditional::RenderProfile;

type FootnoteLabels = Vec<(NodeRef, String)>;

pub(crate) const HARD_BREAK_SPACES_MARKER: &str = "@@FMT_HARD_BREAK_SPACE@@";
pub(crate) const PRESERVE_BLANK_RUN_MARKER: &str = "@@FMT_PRESERVE_BLANK_RUN@@";
pub(crate) const CODE_LINE_MARKER: &str = "@@FMT_CODE_LINE@@";
pub(crate) const HTML_BLOCK_END_BLANK_LINE_MARKER: &str = "@@FMT_HTML_BLOCK_END_BLANK_LINE@@";

pub(crate) struct MarkdownFmtRenderer {
    paragraph_width: usize,
    /// Columns that a paragraph line can use inside the prefixes of the
    /// open containers.
    available_width: Cell<usize>,
    align_tables: bool,
    graph_profile: Option<RenderProfile>,
    suppress_link_reference_definitions: bool,
    suppress_footnote_definitions: bool,
    suppress_include_fenced_divs: bool,
    /// Graph document whose nodes the renderer writes now.
    graph_doc_id: Cell<Option<usize>>,
    /// Output footnote label for each (document, source label) pair.
    graph_footnote_labels: RefCell<HashMap<(usize, String), String>>,
    /// Output footnote labels already given to a pair.
    graph_used_footnote_labels: RefCell<HashSet<String>>,
}

impl MarkdownFmtRenderer {
    /// Return the output label for a footnote label in the current graph
    /// document. The first pair that uses a label keeps it. Each other
    /// pair gets the label with the first free `-N` suffix.
    pub(super) fn output_footnote_label(&self, label: &str) -> String {
        let Some(doc_id) = self.graph_doc_id.get() else {
            return label.to_string();
        };
        let mut labels = self.graph_footnote_labels.borrow_mut();
        if let Some(output) = labels.get(&(doc_id, label.to_string())) {
            return output.clone();
        }
        let mut used = self.graph_used_footnote_labels.borrow_mut();
        let mut output = label.to_string();
        let mut n = 2;
        while used.contains(&output) {
            output = format!("{label}-{n}");
            n += 1;
        }
        used.insert(output.clone());
        labels.insert((doc_id, label.to_string()), output.clone());
        output
    }
}
