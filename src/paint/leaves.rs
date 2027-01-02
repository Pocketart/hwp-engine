//! The leaves of a layer tree in the order of the paint, with the way from the root to each of them.

use std::fmt::Write as _;

use super::{LayerNode, LayerNodeKind, PaintOp};

/// One walk of the tree finds the leaves. Each check of the text goes over this list, and the way to a leaf becomes text
/// only for a message.
#[derive(Default)]
pub(super) struct Leaves<'a> {
    leaves: Vec<Leaf<'a>>,
    steps: Vec<Step>,
    pub has_clip_path: bool,
}

struct Leaf<'a> {
    ops: &'a [PaintOp],
    step: u32,
}

/// The step from a node to one of its children. A child of a clip has no number.
struct Step {
    parent: u32,
    child: Option<u32>,
}

const ROOT: u32 = u32::MAX;

impl<'a> Leaves<'a> {
    pub fn of(root: &'a LayerNode) -> Self {
        let mut leaves = Self::default();
        leaves.collect(root, ROOT);
        leaves
    }

    /// The number of each leaf and what it paints.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &'a [PaintOp])> + '_ {
        self.leaves.iter().map(|leaf| leaf.ops).enumerate()
    }

    pub fn path(&self, leaf: usize) -> String {
        let mut way = Vec::new();
        let mut step = self.leaves[leaf].step;
        while step != ROOT {
            let Step { parent, child } = self.steps[step as usize];
            way.push(child);
            step = parent;
        }
        let mut path = "root".to_string();
        for child in way.into_iter().rev() {
            match child {
                Some(number) => {
                    let _ = write!(path, "/group[{number}]");
                }
                None => path.push_str("/clip"),
            }
        }
        path
    }

    fn collect(&mut self, node: &'a LayerNode, step: u32) {
        match &node.kind {
            LayerNodeKind::Group { children, .. } => {
                for (number, child) in children.iter().enumerate() {
                    self.collect_child(child, step, Some(number as u32));
                }
            }
            LayerNodeKind::ClipRect { child, .. } => self.collect_child(child, step, None),
            LayerNodeKind::ClipPath { child, .. } => {
                self.has_clip_path = true;
                self.collect_child(child, step, None);
            }
            LayerNodeKind::Leaf { ops } => self.leaves.push(Leaf { ops, step }),
        }
    }

    fn collect_child(&mut self, node: &'a LayerNode, parent: u32, child: Option<u32>) {
        self.steps.push(Step { parent, child });
        self.collect(node, self.steps.len() as u32 - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::layer_tree::{CacheHint, ClipKind, GroupKind};
    use crate::renderer::render_tree::BoundingBox;

    #[test]
    fn each_leaf_knows_its_way_from_the_root() {
        let place = BoundingBox::new(0.0, 0.0, 1.0, 1.0);
        let leaf = || LayerNode::leaf(place, None, Vec::new());
        let group =
            |children| LayerNode::group(place, None, children, CacheHint::None, GroupKind::Generic);
        let clip = |child| LayerNode::clip_rect(place, None, place, child, ClipKind::Body);
        let single = leaf();
        assert_eq!(Leaves::of(&single).path(0), "root");

        let tree = group(vec![
            leaf(),
            clip(group(vec![leaf(), clip(leaf())])),
            group(Vec::new()),
            leaf(),
        ]);
        let leaves = Leaves::of(&tree);
        let paths: Vec<_> = leaves.iter().map(|(leaf, _)| leaves.path(leaf)).collect();
        assert_eq!(
            paths,
            [
                "root/group[0]",
                "root/group[1]/clip/group[0]",
                "root/group[1]/clip/group[1]/clip",
                "root/group[3]",
            ]
        );
    }
}
