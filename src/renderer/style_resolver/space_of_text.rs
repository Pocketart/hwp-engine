//! Space widths that depend on the text of the document, not only on its style tables.

use super::collect_paragraph_space_styles;
use crate::model::control::Control;
use crate::model::document::Document;
use crate::model::paragraph::Paragraph;
use crate::model::table::Table;
use std::collections::HashSet;

/// Those of `candidates` with spaces in body text and none in a table.
///
/// The style resolver asks the same question for all letter shapes. This function reads only
/// the paragraphs that use a candidate.
pub(crate) fn only_in_body(document: &Document, candidates: &[u32]) -> Vec<u32> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let mut body = HashSet::new();
    let mut tables = HashSet::new();
    for para in document.sections.iter().flat_map(|s| &s.paragraphs) {
        let mut has_table = false;
        for control in &para.controls {
            if let Control::Table(table) = control {
                has_table = true;
                table_spaces(table, candidates, &mut tables);
            }
        }
        if !has_table && uses(para, candidates) {
            collect_paragraph_space_styles(para, &mut body);
        }
    }
    candidates
        .iter()
        .copied()
        .filter(|id| body.contains(id) && !tables.contains(id))
        .collect()
}

fn uses(para: &Paragraph, candidates: &[u32]) -> bool {
    para.char_shapes
        .iter()
        .any(|shape| candidates.contains(&shape.char_shape_id))
}

fn table_spaces(table: &Table, candidates: &[u32], ids: &mut HashSet<u32>) {
    if candidates.iter().all(|id| ids.contains(id)) {
        return;
    }
    for para in table.cells.iter().flat_map(|cell| &cell.paragraphs) {
        if uses(para, candidates) {
            collect_paragraph_space_styles(para, ids);
        }
        for control in &para.controls {
            if let Control::Table(nested) = control {
                table_spaces(nested, candidates, ids);
            }
        }
    }
}
