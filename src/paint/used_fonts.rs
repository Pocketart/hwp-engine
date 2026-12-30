//! The fonts that a page asks for, read from the page itself. The editor used to read them from the page as JSON.
//!
//! These are the names in the document. The host decides which of its fonts they mean.

use super::json::emphasis_font;
use super::{LayerNode, LayerNodeKind, PageLayerTree, PaintOp};
use crate::renderer::equation::layout::{LayoutBox, LayoutKind};
use crate::renderer::render_tree::TextRunNode;
use serde::Serialize;
use std::collections::BTreeSet;

/// More characters in one frame are not drawn from fonts of the host.
const MAX_OVERLAP_CHARACTERS: usize = 9;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UsedFonts {
    /// Families as in the style, bold, italic.
    pub text: BTreeSet<(String, bool, bool)>,
    /// Families of the equation glyphs.
    pub equations: BTreeSet<String>,
    /// A number in a box or a seal, which has a font of its own.
    pub enclosed: bool,
}

impl UsedFonts {
    pub fn of(tree: &PageLayerTree) -> Self {
        let mut fonts = Self::default();
        fonts.node(&tree.root);
        fonts
    }

    pub fn add(&mut self, other: &Self) {
        let missing = |font: &&(String, bool, bool)| !self.text.contains(*font);
        let text: Vec<_> = other.text.iter().filter(missing).cloned().collect();
        self.text.extend(text);
        self.equations.extend(other.equations.iter().cloned());
        self.enclosed |= other.enclosed;
    }

    fn node(&mut self, node: &LayerNode) {
        match &node.kind {
            LayerNodeKind::Group { children, .. } => children.iter().for_each(|c| self.node(c)),
            LayerNodeKind::ClipPath { child, .. } | LayerNodeKind::ClipRect { child, .. } => {
                self.node(child)
            }
            LayerNodeKind::Leaf { ops } => ops.iter().for_each(|op| self.op(op)),
        }
    }

    fn op(&mut self, op: &PaintOp) {
        match op {
            PaintOp::TextRun { run, .. } => {
                self.run(run);
                for family in super::json::glyph_paint_families(run) {
                    self.family(family, run.style.bold, run.style.italic);
                }
                self.characters(&run.text);
            }
            PaintOp::CharOverlap { bbox, run, .. } => {
                self.run(run);
                if let Some(plan) = crate::renderer::char_overlap::project(run, *bbox) {
                    let interior = plan.interior.iter().take(MAX_OVERLAP_CHARACTERS);
                    for glyph in plan.border.iter().chain(interior) {
                        self.run(&glyph.run);
                    }
                }
                self.characters(&run.text);
            }
            PaintOp::FootnoteMarker { marker, .. } => {
                match marker.source_run.as_deref() {
                    Some(run) => self.run(run),
                    None => self.family(&marker.font_family, false, false),
                }
                self.characters(&marker.text);
            }
            PaintOp::TextDecoration { kind, .. } => {
                let run = op.decoration_replay().map(|(_, run)| run);
                if let Some((family, bold)) = run.and_then(|run| emphasis_font(*kind, &run)) {
                    self.family(family, bold, false);
                }
            }
            PaintOp::Equation { equation, .. } => self.equation(&equation.layout_box),
            _ => {}
        }
    }

    fn run(&mut self, run: &TextRunNode) {
        self.family(&run.style.font_family, run.style.bold, run.style.italic);
    }

    fn family(&mut self, family: &str, bold: bool, italic: bool) {
        if !family.is_empty() {
            self.text.insert((family.to_owned(), bold, italic));
        }
    }

    fn characters(&mut self, text: &str) {
        self.enclosed = self.enclosed
            || (text.chars().filter_map(crate::renderer::enclosed_pua))
                .any(crate::renderer::enclosed_pua_geometry::has_metrics);
    }

    fn equation(&mut self, layout: &LayoutBox) {
        match &layout.kind {
            LayoutKind::HancomGlyphs(run) => {
                self.equations.insert(run.font_family.to_owned());
            }
            LayoutKind::Row(children) => children.iter().for_each(|c| self.equation(c)),
            LayoutKind::Fraction { numer, denom, .. } => self.equations([numer, denom]),
            LayoutKind::Atop { top, bottom } => self.equations([top, bottom]),
            LayoutKind::Sqrt { index, body } => {
                self.equations(index);
                self.equation(body);
            }
            LayoutKind::Superscript { base, sup } => self.equations([base, sup]),
            LayoutKind::Subscript { base, sub } => self.equations([base, sub]),
            LayoutKind::SubSup { base, sub, sup } => self.equations([base, sub, sup]),
            LayoutKind::BigOp { sub, sup, .. } => self.equations(sub.iter().chain(sup)),
            LayoutKind::Limit { name, sub, .. } => self.equations(name.iter().chain(sub)),
            LayoutKind::Matrix { cells, .. } => {
                cells.iter().flatten().for_each(|c| self.equation(c));
            }
            LayoutKind::Rel { arrow, over, under } => {
                self.equations([arrow, over].into_iter().chain(under));
            }
            LayoutKind::EqAlign { rows } => {
                for (left, right) in rows {
                    self.equation(left);
                    self.equation(right);
                }
            }
            LayoutKind::Paren { body, .. }
            | LayoutKind::Decoration { body, .. }
            | LayoutKind::FontStyle { body, .. }
            | LayoutKind::Color { body, .. } => self.equation(body),
            LayoutKind::Text(_)
            | LayoutKind::Number(_)
            | LayoutKind::Symbol(_)
            | LayoutKind::MathSymbol(_)
            | LayoutKind::FontGlyph { .. }
            | LayoutKind::Function(_)
            | LayoutKind::Space(_)
            | LayoutKind::Newline
            | LayoutKind::Empty => {}
        }
    }

    fn equations<'a>(&mut self, layouts: impl IntoIterator<Item = &'a Box<LayoutBox>>) {
        layouts.into_iter().for_each(|layout| self.equation(layout));
    }
}
