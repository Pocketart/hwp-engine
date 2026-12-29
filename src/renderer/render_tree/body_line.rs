//! Put the edited line of a paragraph into the tree that its page already has.
//!
//! The paragraph is laid out alone, once before and once after the edit. When the first is the
//! line in the tree of the page, and the edit changed nothing but the text runs of that line,
//! then the runs of the second are what a new tree of the page would hold. Nothing is assumed
//! about fonts, indents or alignment: all of it is compared.

use super::{NodeId, PageRenderTree, RenderNode, RenderNodeType};

/// Which paragraph: section and index.
type Owner = (usize, usize);

/// The only line of a paragraph, as the way to it through body and column.
fn path_of_line(root: &RenderNode, owner: Owner) -> Option<[usize; 3]> {
    let mut found = None;
    for (a, body) in root.children.iter().enumerate() {
        if !matches!(body.node_type, RenderNodeType::Body { .. }) {
            continue;
        }
        for (b, column) in body.children.iter().enumerate() {
            if !matches!(column.node_type, RenderNodeType::Column(_)) {
                continue;
            }
            for (c, node) in column.children.iter().enumerate() {
                let RenderNodeType::TextLine(line) = &node.node_type else {
                    continue;
                };
                if (line.section_index, line.para_index) == (Some(owner.0), Some(owner.1))
                    && found.replace([a, b, c]).is_some()
                {
                    return None;
                }
            }
        }
    }
    found
}

fn at(root: &RenderNode, [a, b, c]: [usize; 3]) -> &RenderNode {
    &root.children[a].children[b].children[c]
}

fn at_mut(root: &mut RenderNode, [a, b, c]: [usize; 3]) -> &mut RenderNode {
    &mut root.children[a].children[b].children[c]
}

/// Text runs only, on the top of the line, numbered one after the other.
fn has_plain_runs(line: &RenderNode) -> bool {
    !line.children.is_empty()
        && line.children.iter().zip(line.id + 1..).all(|(run, id)| {
            matches!(run.node_type, RenderNodeType::TextRun(_))
                && run.children.is_empty()
                && run.id == id
                && run.bbox.y == line.bbox.y
        })
}

fn move_to(line: &mut RenderNode, id: NodeId, y: f64) {
    line.id = id;
    line.bbox.y = y;
    for (run, id) in line.children.iter_mut().zip(id + 1..) {
        run.id = id;
        run.bbox.y = y;
    }
}

/// `Debug` shows every field and tells apart all finite numbers.
fn same(a: &impl std::fmt::Debug, b: &impl std::fmt::Debug) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

fn bodies(tree: &PageRenderTree) -> Vec<&RenderNode> {
    (tree.root.children.iter())
        .filter(|node| matches!(node.node_type, RenderNodeType::Body { .. }))
        .collect()
}

impl PageRenderTree {
    pub(crate) fn body_line(&self, owner: Owner) -> Option<&RenderNode> {
        path_of_line(&self.root, owner).map(|path| at(&self.root, path))
    }

    /// Whether the paragraph laid out alone gives the line that this page has.
    pub(crate) fn has_line_of(&self, alone: &Self, owner: Owner) -> bool {
        let (Some(line), Some(single)) = (self.body_line(owner), alone.body_line(owner)) else {
            return false;
        };
        let mut single = single.clone();
        if !has_plain_runs(line) || !has_plain_runs(&single) {
            return false;
        }
        move_to(&mut single, line.id, line.bbox.y);
        same(&single, line)
    }

    /// Put the line of `after` into this page, or return false and change nothing. `before` is
    /// the paragraph as `has_line_of` found it.
    pub(crate) fn replace_line(&mut self, before: &mut Self, after: &Self, owner: Owner) -> bool {
        let Some(new) = after.body_line(owner).filter(|line| has_plain_runs(line)) else {
            return false;
        };
        let (Some(alone), Some(path)) = (
            path_of_line(&before.root, owner),
            path_of_line(&self.root, owner),
        ) else {
            return false;
        };
        if !before.accepts_runs(alone, new) || !self.accepts_runs(path, new) {
            return false;
        }
        before.replace_runs(alone, new);
        if before.frame.next_id != after.frame.next_id || !same(&bodies(before), &bodies(after)) {
            return false;
        }
        self.replace_runs(path, new);
        true
    }

    /// Shaping results are kept by node number, and some name a node inside.
    fn accepts_runs(&self, path: [usize; 3], new: &RenderNode) -> bool {
        let line = at(&self.root, path);
        if new.children.len() != line.children.len() {
            return self.frame.horizontal_shaping_sidecar_count() == 0
                && self.frame.vertical_shaping_sidecar_count() == 0
                && self.frame.deferred_picture_offsets.is_empty();
        }
        line.children
            .iter()
            .all(|run| self.frame.horizontal_shaping_sidecar(run.id).is_none())
    }

    fn replace_runs(&mut self, path: [usize; 3], new: &RenderNode) {
        let line = at_mut(&mut self.root, path);
        let last = line.id + line.children.len() as NodeId;
        let (old_count, count) = (line.children.len() as NodeId, new.children.len() as NodeId);
        let (id, y) = (line.id, line.bbox.y);
        if count != old_count {
            line.children.clear();
            self.renumber(&|id| {
                if id > last {
                    id - old_count + count
                } else {
                    id
                }
            });
        }
        let line = at_mut(&mut self.root, path);
        line.children.clone_from(&new.children);
        move_to(line, id, y);
    }

    /// A new tree numbers its nodes one after the other, and clips are named after them.
    fn renumber(&mut self, number: &impl Fn(NodeId) -> NodeId) {
        fn walk(node: &mut RenderNode, number: &impl Fn(NodeId) -> NodeId) {
            node.id = number(node.id);
            if let Some((owner, _)) = &mut node.paragraph_fill_owner {
                *owner = number(*owner);
            }
            if let Some(owner) = node
                .layer
                .as_mut()
                .and_then(|layer| layer.independent_page_paint.as_mut())
            {
                *owner = number(*owner);
            }
            if let RenderNodeType::Rectangle(rectangle) = &mut node.node_type {
                if let Some(owner) = &mut rectangle.image_frame_owner {
                    *owner = number(*owner);
                }
            }
            for child in &mut node.children {
                walk(child, number);
            }
        }
        walk(&mut self.root, number);
        let frame = &mut self.frame;
        frame.next_id = number(frame.next_id);
        frame.cell_overlay_nodes = (frame.cell_overlay_nodes.drain())
            .map(|(id, wrap)| (number(id), wrap))
            .collect();
        frame.editor_guide_lines = frame.editor_guide_lines.drain().map(number).collect();
        if let Some((id, _)) = &mut frame.implicit_print_footer_number {
            *id = number(*id);
        }
    }
}
