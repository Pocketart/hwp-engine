//! 떠 있는 수식의 선언 프레임과 표시 내용 상자를 분리한다.

use crate::model::control::{Control, Equation, FormObject};
use crate::model::paragraph::Paragraph;
use crate::model::{shape::VertRelTo, style::Alignment};
use crate::renderer::equation::{self, inline_box};
use crate::renderer::float_placement::{cell_object_detached_from_cell_flow, floating_cell_object};
use crate::renderer::form_appearance::FormAppearance;
use crate::renderer::hwpunit_to_px;
use crate::renderer::page_layout::LayoutRect;
use crate::renderer::render_tree::{
    BoundingBox, EquationNode, FormObjectNode, PageLayoutContext, RenderNode, RenderNodeType,
};
use crate::renderer::style_resolver::ResolvedStyleSet;

use super::paragraph_layout::form_color_to_css;
use super::{CellContext, LayoutEngine};

impl LayoutEngine {
    /// 실제 개체의 기준 영역·정렬·부호 있는 오프셋을 공통 배치 계약으로 해소한다.
    /// 선언 프레임은 정렬에, 논리 내용 상자는 수식 표시와 기준선에 사용한다.
    /// 이미 줄에 등록된 인라인 수식의 소유는 호출자가 유지한다.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn layout_floating_equation(
        &self,
        tree: &mut PageLayoutContext,
        parent: &mut RenderNode,
        eq: &Equation,
        section_index: usize,
        para_index: usize,
        control_index: usize,
        col_area: &LayoutRect,
        body_area: &LayoutRect,
        paper_area: &LayoutRect,
        para_y: f64,
        alignment: Alignment,
    ) {
        let (frame_w, frame_h) = if eq.common.treat_as_char {
            // 별도 인라인 좌표가 없는 경로의 기존 문단 정렬을 유지한다.
            (
                hwpunit_to_px(
                    inline_box::horizontal_metrics(eq).occupied_width_hwp(),
                    self.dpi,
                ),
                hwpunit_to_px(equation::flow_height_hwp(eq) as i32, self.dpi),
            )
        } else {
            self.resolve_object_size(&eq.common, col_area, body_area, paper_area)
        };
        let (eq_x, eq_y) = self.compute_object_position(
            &eq.common, frame_w, frame_h, col_area, col_area, body_area, paper_area, para_y,
            alignment,
        );

        let mut node = self.equation_node(
            tree,
            eq,
            (eq_x, eq_y),
            (section_index, para_index, control_index),
            None,
        );
        if !eq.common.treat_as_char {
            node.set_layer(Self::render_layer_from_common(
                &eq.common,
                para_index,
                control_index,
            ));
        }
        parent.children.push(node);
    }

    /// The node of an equation with its frame at `(x, y)`. `cell` is the cell and its paragraph.
    fn equation_node(
        &self,
        tree: &mut PageLayoutContext,
        eq: &Equation,
        (x, y): (f64, f64),
        (section_index, para_index, control_index): (usize, usize, usize),
        cell: Option<(usize, usize)>,
    ) -> RenderNode {
        let horizontal = inline_box::horizontal_metrics(eq);
        let equation::PaintParts {
            layout_box,
            color_str,
            svg_content,
        } = equation::paint_parts(eq, self.dpi);
        RenderNode::new(
            tree.next_id(),
            RenderNodeType::Equation(EquationNode {
                svg_content,
                layout_box,
                color_str,
                color: eq.color,
                script: eq.script.clone(),
                font_size: hwpunit_to_px(eq.font_size as i32, self.dpi),
                section_index: Some(section_index),
                para_index: Some(para_index),
                control_index: Some(control_index),
                cell_index: cell.map(|(cell, _)| cell),
                cell_para_index: cell.map(|(_, para)| para),
                note_ref: None,
            }),
            BoundingBox::new(
                horizontal.content_origin_x(x, self.dpi),
                y,
                hwpunit_to_px(horizontal.content_width_hwp, self.dpi),
                hwpunit_to_px(equation::flow_height_hwp(eq) as i32, self.dpi),
            ),
        )
    }

    /// The node of a form that does not stand in a line. `place` has its paragraph, and its cell if it has one.
    pub(super) fn form_node(
        &self,
        tree: &mut PageLayoutContext,
        form: &FormObject,
        (section_index, para, control_index): (usize, &Paragraph, usize),
        styles: &ResolvedStyleSet,
        area: BoundingBox,
        place: (usize, Option<(usize, usize, usize, usize)>),
    ) -> RenderNode {
        let position = para.logical_control_positions().get(control_index).copied();
        let look = para.char_shape_id_at(position.unwrap_or(0)).unwrap_or(0);
        RenderNode::new(
            tree.next_id(),
            RenderNodeType::FormObject(FormObjectNode {
                form_type: form.form_type,
                caption: form.caption.clone(),
                text: form.text.clone(),
                display_text: FormObjectNode::form_display_text(form),
                appearance: FormAppearance::resolve(form, styles, look, self.dpi),
                fore_color: form_color_to_css(form.fore_color),
                back_color: form_color_to_css(form.back_color),
                value: form.value,
                enabled: form.enabled,
                section_index,
                para_index: place.0,
                control_index,
                name: form.name.clone(),
                cell_location: place.1,
            }),
            area,
        )
    }

    /// Paints an equation or a form that floats in a cell. No line of the paragraph has it, so it gets the same place as a
    /// box there. `top` is the top of the paragraph, and `end` is the place below its lines.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn layout_float_in_cell(
        &self,
        tree: &mut PageLayoutContext,
        table_node: &mut RenderNode,
        cell_node: &mut RenderNode,
        (section_index, para, control_index, context): (
            usize,
            &Paragraph,
            usize,
            Option<&CellContext>,
        ),
        inner_area: &LayoutRect,
        [top, end]: [f64; 2],
        styles: &ResolvedStyleSet,
    ) {
        let control = &para.controls[control_index];
        let Some(common) = floating_cell_object(control) else {
            return;
        };
        let anchor = match common.vert_rel_to {
            VertRelTo::Para => top,
            _ => end,
        };
        let (x, y) = self.cell_object_origin(
            common,
            inner_area,
            anchor,
            para.para_shape_id,
            styles,
            false,
        );
        let outer = context.map_or(0, |context| context.parent_para_index);
        let level = context.and_then(|context| context.path.last());
        let mut node = match control {
            Control::Equation(eq) => self.equation_node(
                tree,
                eq,
                (x, y),
                (section_index, outer, control_index),
                level.map(|level| (level.cell_index, level.cell_para_index)),
            ),
            Control::Form(form) => {
                let width = common.width.max(form.width) as i32;
                let height = common.height.max(form.height) as i32;
                let area = BoundingBox::new(
                    x,
                    y,
                    hwpunit_to_px(width, self.dpi),
                    hwpunit_to_px(height, self.dpi),
                );
                let cell = level.map(|level| {
                    let cell = (level.cell_index, level.cell_para_index);
                    (outer, level.control_index, cell.0, cell.1)
                });
                let place = (level.map_or(0, |level| level.cell_para_index), cell);
                let own = (section_index, para, control_index);
                self.form_node(tree, form, own, styles, area, place)
            }
            _ => return,
        };
        let stable = level.map_or(0, |level| level.cell_para_index);
        node.set_layer(Self::render_layer_from_common(
            common,
            stable,
            control_index,
        ));
        // An object of the page is not a part of the height of the cell, so the cell must not cut it.
        if cell_object_detached_from_cell_flow(common) {
            tree.mark_cell_overlay_node(node.id, common.text_wrap);
            table_node.children.push(node);
        } else {
            cell_node.children.push(node);
        }
    }
}
