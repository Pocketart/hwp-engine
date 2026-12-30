//! Finds the node of one table in the tree of a page.
//!
//! A paragraph number is an address only together with its section, because each section counts
//! from 0. A nested table also needs the full path, because its own paragraph and control
//! numbers count inside of its cell.

use crate::model::table::Table;
use crate::renderer::layout::CellContext;
use crate::renderer::render_tree::{RenderNode, RenderNodeType, TableNode};

/// The table that a path names. The last entry names the table and ignores the cell.
#[derive(Clone, Copy)]
pub(crate) struct TableAddress<'a> {
    pub(crate) section: usize,
    /// The paragraph of the body that contains the outermost table or text box.
    pub(crate) parent_para: usize,
    pub(crate) path: &'a [(usize, usize, usize)],
}

impl TableAddress<'_> {
    /// The table in the body of this page. Headers, footers and master pages have other tables
    /// with the same numbers.
    pub(crate) fn find<'t>(&self, node: &'t RenderNode) -> Option<&'t RenderNode> {
        if node.node_type.is_page_area() {
            return None;
        }
        if let RenderNodeType::Table(table) = &node.node_type {
            if self.names(node, table) {
                return Some(node);
            }
        }
        node.children.iter().find_map(|child| self.find(child))
    }

    fn names(&self, node: &RenderNode, table: &TableNode) -> bool {
        if !self.in_section(table.section_index) {
            return false;
        }
        let Some(&(control, _, _)) = self.path.last() else {
            return false;
        };
        if self.path.len() == 1
            && table.cell_context.is_none()
            && table.section_index.is_some()
            && table.para_index == Some(self.parent_para)
            && table.control_index == Some(control)
        {
            return true;
        }
        // The text of the cells knows the full path. A table without text has only its own.
        self.text_names_it(node).unwrap_or_else(|| {
            table.section_index.is_some()
                && table.control_index == Some(control)
                && table
                    .cell_context
                    .as_ref()
                    .is_some_and(|context| self.leads_to(context))
        })
    }

    /// None: no cell of the table has text of its own.
    fn text_names_it(&self, node: &RenderNode) -> Option<bool> {
        let mut found = None;
        for child in &node.children {
            let answer = match &child.node_type {
                RenderNodeType::TextRun(run) => run
                    .cell_context
                    .as_ref()
                    .map(|context| self.in_section(run.section_index) && self.leads_to(context)),
                // A nested table answers for itself.
                RenderNodeType::Table(_) => None,
                other if other.is_page_area() => None,
                _ => self.text_names_it(child),
            };
            if answer == Some(true) {
                return answer;
            }
            found = found.or(answer);
        }
        found
    }

    fn in_section(&self, section: Option<usize>) -> bool {
        section.is_none_or(|section| section == self.section)
    }

    fn leads_to(&self, context: &CellContext) -> bool {
        let last = self.path.len() - 1;
        context.parent_para_index == self.parent_para
            && context.path.len() == self.path.len()
            && context.path.iter().zip(self.path).enumerate().all(
                |(step, (drawn, &(control, cell, para)))| {
                    drawn.control_index == control
                        && (step == last
                            || drawn.cell_index == cell && drawn.cell_para_index == para)
                },
            )
    }
}

/// The cells of a table that one page draws. `cellIdx` is the number of the cell in the
/// document, also on the second page of the table.
pub(crate) fn push_cell_boxes(
    node: &RenderNode,
    page: usize,
    model: &Table,
    out: &mut Vec<String>,
) {
    for child in &node.children {
        let RenderNodeType::TableCell(cell) = &child.node_type else {
            continue;
        };
        let index = cell
            .model_cell_index
            .map(|index| index as usize)
            .or_else(|| {
                model
                    .cells
                    .iter()
                    .position(|known| (known.row, known.col) == (cell.row, cell.col))
            });
        out.push(format!(
            "{{\"cellIdx\":{},\"row\":{},\"col\":{},\"rowSpan\":{},\"colSpan\":{},\"pageIndex\":{},\"x\":{:.1},\"y\":{:.1},\"w\":{:.1},\"h\":{:.1}}}",
            index.unwrap_or(0), cell.row, cell.col, cell.row_span, cell.col_span,
            page,
            child.bbox.x, child.bbox.y, child.bbox.width, child.bbox.height
        ));
    }
}
