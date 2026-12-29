//! Keep the tree of a page when a letter changes one plain line of its body.

use super::{
    page_bytes, Arc, BoundingBox, FocusedPageTreePatch, PageRenderTree, RenderNode, RenderNodeType,
    FOCUSED_PAGE_REPAINT_PAD,
};
use crate::document_core::DocumentCore;
use crate::model::style::UnderlineType;

/// The tree of a page before the edit, and the edited paragraph laid out alone.
pub(crate) struct PageBeforeEdit {
    tree: Arc<PageRenderTree>,
    alone: PageRenderTree,
}

/// Whether painting the box of the line anew replaces all ink of its runs. Lines under the text,
/// shadows, raised letters and the like can leave the box; letters set closer end behind their run.
/// The border and the fill of letters are nodes of their own, and such a line is not replaced.
fn ink_stays_in_line(line: &RenderNode) -> bool {
    let (left, right) = (line.bbox.x - 0.5, line.bbox.x + line.bbox.width + 0.5);
    line.children.iter().all(|node| {
        let RenderNodeType::TextRun(run) = &node.node_type else {
            return false;
        };
        let style = &run.style;
        let end = node.bbox.x + node.bbox.width - style.letter_spacing.min(0.0);
        style.font_size <= line.bbox.height + 0.5
            && node.bbox.x >= left
            && end <= right
            && style.outline_type == 0
            && style.shadow_type == 0
            && !style.emboss
            && !style.engrave
            && !style.superscript
            && !style.subscript
            && style.font_position.is_none()
            && style.emphasis_dot == 0
            && matches!(style.underline, UnderlineType::None)
    })
}

impl DocumentCore {
    /// Before the edit. None if the page has no tree yet, or if its line is not what the
    /// paragraph gives alone, because of its number, a neighbour or something beside it.
    pub(crate) fn page_before_edit(
        &self,
        page: u32,
        section_idx: usize,
        para_idx: usize,
    ) -> Option<PageBeforeEdit> {
        let tree = Arc::clone(self.page_tree_cache.borrow().get(page as usize)?);
        let alone = self.build_tree_of_paragraph(page, para_idx).ok()?;
        tree.has_line_of(&alone, (section_idx, para_idx))
            .then_some(PageBeforeEdit { tree, alone })
    }

    /// After the edit, when the old tree of the page was thrown away. The answer is the part of
    /// the page to paint again; without one the page is painted as always.
    pub(crate) fn keep_page_after_edit(
        &self,
        page: u32,
        section_idx: usize,
        para_idx: usize,
        before: PageBeforeEdit,
    ) -> Option<FocusedPageTreePatch> {
        let owner = (section_idx, para_idx);
        let PageBeforeEdit {
            mut tree,
            mut alone,
        } = before;
        let after = self.build_tree_of_paragraph(page, para_idx).ok()?;
        let old_ink_stays = tree.body_line(owner).is_some_and(ink_stays_in_line);
        if !Arc::make_mut(&mut tree).replace_line(&mut alone, &after, owner) {
            return None;
        }
        crate::diagnostics::perf_counters::record_page_tree_line_replaced();
        let line = tree.body_line(owner)?;
        let rect = line.bbox;
        // Marks, codes and the debug overlay draw outside of the line.
        let part = (old_ink_stays
            && ink_stays_in_line(line)
            && !(self.show_paragraph_marks || self.show_control_codes || self.debug_overlay))
            .then(|| FocusedPageTreePatch {
                page_index: page,
                dirty_rect: BoundingBox::new(
                    rect.x - FOCUSED_PAGE_REPAINT_PAD,
                    rect.y - FOCUSED_PAGE_REPAINT_PAD,
                    rect.width + FOCUSED_PAGE_REPAINT_PAD * 2.0,
                    rect.height + FOCUSED_PAGE_REPAINT_PAD * 2.0,
                ),
            });
        let bytes = page_bytes(&tree);
        self.page_tree_cache
            .borrow_mut()
            .insert(page as usize, tree, bytes);
        part
    }
}
