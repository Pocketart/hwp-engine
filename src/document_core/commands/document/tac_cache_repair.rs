//! Reject a cached TAC row only when its source boxes contradict the row.
//! No font fallback measurement is used for this admission decision.
use crate::model::{
    control::Control,
    paragraph::{LineSeg, Paragraph},
};
use crate::renderer::layout::control_line_seg_index;
use unicode_width::UnicodeWidthChar;

pub(super) fn physically_stale(para: &Paragraph) -> bool {
    if !supported_host(para) {
        return false;
    }
    for (index, control) in para.controls.iter().enumerate() {
        let Control::Table(table) = control else {
            continue;
        };
        if table.common.size_protect {
            continue;
        }
        let Some(row) = control_line_seg_index(para, index) else {
            continue;
        };
        let Some(seg) = para.line_segs.get(row) else {
            continue;
        };
        if seg.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0
            || seg.line_height <= 0
            || seg.segment_width <= 0
        {
            continue;
        }
        let width = i64::from(table.flow_width_hu())
            + i64::from(table.outer_margin_left)
            + i64::from(table.outer_margin_right);
        let start = para.line_seg_text_start(row);
        let end = if row + 1 < para.line_segs.len() {
            para.line_seg_text_start(row + 1)
        } else {
            u32::MAX
        };
        let owns_text = para.text.chars().enumerate().any(|(i, c)| {
            let pos = para.char_offsets.get(i).copied().unwrap_or(i as u32);
            pos >= start
                && pos < end
                && !c.is_whitespace()
                && c != '\u{FFFC}'
                && c.width().is_some_and(|width| width > 0)
        });
        if width >= i64::from(seg.segment_width) && owns_text {
            return true;
        }
        let outer = i64::from(table.outer_margin_top) + i64::from(table.outer_margin_bottom);
        let declared = i64::from(table.common.height) + outer;
        if declared > i64::from(seg.line_height) {
            return true;
        }
        if table.row_count != 1 || table.cells.is_empty() {
            continue;
        }
        let minimum = table
            .cells
            .iter()
            .filter_map(|cell| {
                if cell.row_span != 1 || cell.paragraphs.is_empty() {
                    return None;
                }
                let mut content = 0i64;
                for paragraph in &cell.paragraphs {
                    if !paragraph.controls.is_empty() || paragraph.line_segs.is_empty() {
                        return None;
                    }
                    for (i, line) in paragraph.line_segs.iter().enumerate() {
                        if line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0
                            || line.line_height <= 0
                            || line.baseline_distance < 0
                            || line.baseline_distance > line.line_height
                        {
                            return None;
                        }
                        if i > 0 && line.vertical_pos <= paragraph.line_segs[i - 1].vertical_pos {
                            return None;
                        }
                        content += i64::from(line.line_height);
                        if i + 1 < paragraph.line_segs.len() {
                            content += i64::from(line.line_spacing.max(0));
                        }
                    }
                }
                let padding = cell.effective_padding(&table.padding);
                Some(content + i64::from(padding.top.max(0)) + i64::from(padding.bottom.max(0)))
            })
            .max();
        if minimum.is_some_and(|height| height + outer > i64::from(seg.line_height)) {
            return true;
        }
    }
    false
}

fn supported_host(para: &Paragraph) -> bool {
    para.line_segs.len() == 1
        && para
            .controls
            .iter()
            .filter(|c| matches!(c,Control::Table(t) if t.common.treat_as_char))
            .count()
            == 1
        && para.controls.iter().all(|c| {
            matches!(c,Control::Table(t) if t.common.treat_as_char && t.row_count == 1)
                || matches!(
                    c,
                    Control::SectionDef(_)
                        | Control::ColumnDef(_)
                        | Control::Field(_)
                        | Control::Bookmark(_)
                )
        })
}

pub(super) fn repair(
    document: &mut crate::model::document::Document,
    styles: &crate::renderer::style_resolver::ResolvedStyleSet,
    dpi: f64,
) {
    use crate::renderer::composer::{
        paragraph_flow_end, recalculate_section_vpos, reflow_line_segs, ParagraphBox,
    };
    let hwp3 = document.layout_profile().hwp3_layout();
    for section in &mut document.sections {
        let mut candidates = Vec::new();
        let mut column_def = crate::model::page::ColumnDef::default();
        for (index, paragraph) in section.paragraphs.iter().enumerate() {
            for control in &paragraph.controls {
                if let Control::ColumnDef(value) = control {
                    column_def = value.clone();
                }
            }
            if !physically_stale(paragraph) {
                continue;
            }
            let layout = crate::renderer::page_layout::PageLayoutInfo::from_page_def(
                &section.section_def.page_def,
                &column_def,
                dpi,
            );
            // This bounded repair does not infer owners for unequal columns.
            if layout
                .column_areas
                .windows(2)
                .any(|w| w[0].width != w[1].width)
            {
                continue;
            }
            let width = layout
                .column_areas
                .first()
                .map_or(layout.body_area.width, |r| r.width);
            let box_ = ParagraphBox::body_for_style(
                width,
                styles.para_styles.get(paragraph.para_shape_id as usize),
                dpi,
            );
            if box_.is_usable() {
                candidates.push((index, box_));
            }
        }
        // Later repaired ladders retain their reset relation when an earlier row grows.
        for (index, box_) in candidates.into_iter().rev() {
            let original_end = paragraph_flow_end(&section.paragraphs[index]);
            let mut projected = section.paragraphs[index].clone();
            for control in &mut projected.controls {
                if let Control::Table(table) = control {
                    repair_cell_width_caches(
                        table,
                        styles,
                        dpi,
                        hwp3,
                        section.section_def.line_grid == 0,
                        0,
                    );
                    crate::document_core::html_table_width::reserve_content_heights(
                        table, styles, dpi,
                    );
                }
            }
            reflow_line_segs(&mut projected, box_, styles, dpi);
            if projected.line_segs.is_empty() {
                continue;
            }
            section.paragraphs[index] = projected;
            recalculate_section_vpos(
                &mut section.paragraphs,
                index,
                None,
                original_end,
                styles,
                dpi,
                hwp3,
            );
        }
    }
}

/// If the line of an object covers the paragraph after it, also if that paragraph is not at the top of a new page.
fn object_covers_next(pair: &[Paragraph]) -> bool {
    let lines = [&pair[0].line_segs, &pair[1].line_segs];
    let (Some(first), Some(line), Some(next)) =
        (lines[0].first(), lines[0].last(), lines[1].first())
    else {
        return false;
    };
    pair[0]
        .controls
        .iter()
        .any(Control::is_treat_as_char_object)
        && pair[1].cell_vpos_reset != Some(true)
        && !next.is_first_line_of_page()
        && next.vertical_pos > first.vertical_pos
        && line.line_spacing >= 0
        && next.vertical_pos + next.line_height / 2 < line.vertical_pos + line.line_height
}

/// A line that is lower than its table by more than this has an old height. The programs that write these files round each
/// height, so a smaller difference says nothing.
const OLD_LINE_HU: i64 = 600;

/// The line of a table in the text gets the height of the table, if the file has an old height of it. Hancom's program always
/// saves the height of the table as the height of its line. Returns true if a line is higher now.
fn give_line_its_table(para: &mut Paragraph) -> bool {
    let mut grew = false;
    for index in 0..para.controls.len() {
        let line = control_line_seg_index(para, index);
        let Some(line) = line.and_then(|line| para.line_segs.get_mut(line)) else {
            continue;
        };
        let Control::Table(table) = &para.controls[index] else {
            continue;
        };
        // The layout gives a line that this engine made its height.
        let made_here = line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0;
        if !table.common.treat_as_char || line.line_height <= 0 || made_here {
            continue;
        }
        let margins = i64::from(table.outer_margin_top) + i64::from(table.outer_margin_bottom);
        let missing = i64::from(table.common.height) + margins - i64::from(line.line_height);
        let Ok(missing) = i32::try_from(missing) else {
            continue;
        };
        if i64::from(missing) <= OLD_LINE_HU {
            continue;
        }
        line.line_height = line.line_height.saturating_add(missing);
        line.text_height = line.text_height.saturating_add(missing);
        line.baseline_distance = line.baseline_distance.saturating_add(missing);
        for next in line_after(para, index) {
            next.vertical_pos = next.vertical_pos.saturating_add(missing);
        }
        grew = true;
    }
    grew
}

/// The lines of a paragraph below the line of one of its objects.
fn line_after(para: &mut Paragraph, control: usize) -> impl Iterator<Item = &mut LineSeg> {
    let line = control_line_seg_index(para, control);
    let first = line.map_or(para.line_segs.len(), |line| line + 1);
    para.line_segs.iter_mut().skip(first)
}

/// The text of a cell is below each object that is in a line above it. An editor can write a new table into a cell, or more
/// text into a cell of a table in a cell, and leave the old places of the text below it in the file. Hancom's program places
/// this text again when it opens the file.
pub(super) fn move_text_below_objects(
    document: &mut crate::model::document::Document,
    styles: &crate::renderer::style_resolver::ResolvedStyleSet,
    dpi: f64,
) -> Result<(), crate::error::HwpError> {
    use crate::model::identity::walk::{walk, Node};
    /// Returns true if the text of a cell moved. Then the table gets its new height.
    fn place(
        table: &mut crate::model::table::Table,
        styles: &crate::renderer::style_resolver::ResolvedStyleSet,
        dpi: f64,
        hwp3: bool,
    ) -> bool {
        let mut moved = false;
        for cell in &mut table.cells {
            for para in 0..cell.paragraphs.len() {
                // The height of a table is the height of its own cells, so the innermost table comes first.
                for control in &mut cell.paragraphs[para].controls {
                    if let Control::Table(inner) = control {
                        moved |= place(inner, styles, dpi, hwp3);
                    }
                }
                let grew = give_line_its_table(&mut cell.paragraphs[para]);
                let covers = (cell.paragraphs.get(para..para + 2)).is_some_and(object_covers_next);
                if grew || covers {
                    moved = true;
                    super::super::text_editing::recalculate_cell_paragraph_vpos(
                        &mut cell.paragraphs,
                        para,
                        None,
                        styles,
                        dpi,
                        hwp3,
                    );
                }
            }
        }
        if moved && !table.common.size_protect {
            crate::document_core::html_table_width::reserve_content_heights(table, styles, dpi);
        }
        moved
    }
    let hwp3 = document.layout_profile().hwp3_layout();
    for section in &mut document.sections {
        for para in 0..section.paragraphs.len() {
            if section.paragraphs[para].controls.is_empty() {
                continue;
            }
            let mut moved = false;
            walk(
                std::slice::from_mut(&mut section.paragraphs[para]),
                |node| {
                    if let Node::Control(Control::Table(table)) = node {
                        moved |= place(table, styles, dpi, hwp3);
                    }
                    Ok(())
                },
            )?;
            // The line in the body gets the new height too. A table that is now too high for the rest of the page goes to
            // the next page.
            let end = crate::renderer::composer::paragraph_flow_end(&section.paragraphs[para]);
            if moved && give_line_its_table(&mut section.paragraphs[para]) {
                let new_end =
                    crate::renderer::composer::paragraph_flow_end(&section.paragraphs[para]);
                if let (Some(old), Some(new)) = (end, new_end) {
                    crate::document_core::tac_host_rows::shift_following(
                        &mut section.paragraphs,
                        para + 1,
                        end,
                        new - old,
                    );
                }
            }
        }
    }
    Ok(())
}

/// 이전 rhwp 저장본에서 그림자 몫이 빠진 셀의 줄을 같은 셀 상자에서 다시 짠다.
pub(super) fn repair_legacy_cell_shape_ladders(
    document: &mut crate::model::document::Document,
    styles: &crate::renderer::style_resolver::ResolvedStyleSet,
    dpi: f64,
) -> Result<(), crate::error::HwpError> {
    use crate::model::identity::walk::{walk, Node};
    use crate::renderer::composer::{cell_inner_text_width, reflow_line_segs, ParagraphBox};
    use crate::renderer::hwpunit_to_px;

    let repair = |node: &mut Node<'_>| {
        let Node::Control(Control::Table(table)) = node else {
            return Ok(());
        };
        for cell in &mut table.cells {
            // The parser marks this bit only after checking the old line height
            // and the continuous saved positions of all shape-owned paragraphs.
            if cell.paragraphs.len() < 2
                || !cell.paragraphs.iter().all(|p| p.cell_format_vpos_dirty)
            {
                continue;
            }
            let padding = cell.effective_padding(&table.padding);
            let inner = cell_inner_text_width(
                hwpunit_to_px(cell.width.min(i32::MAX as u32) as i32, dpi),
                hwpunit_to_px(i32::from(padding.left), dpi),
                hwpunit_to_px(i32::from(padding.right), dpi),
                dpi,
            );
            let squeeze = cell.line_wrap == crate::model::table::CELL_LINE_WRAP_SQUEEZE;
            let frame_for = |paragraph: &Paragraph| {
                let style = styles.para_styles.get(paragraph.para_shape_id as usize);
                ParagraphBox::content_for_style(inner, style, dpi).with_line_wrap_squeeze(squeeze)
            };
            let can_rebuild = cell.paragraphs.iter().all(|paragraph| {
                paragraph.line_segs.len() == 1 && frame_for(paragraph).is_usable()
            });
            for paragraph in &mut cell.paragraphs {
                paragraph.cell_format_vpos_dirty = false;
                if can_rebuild {
                    let source_tag = paragraph.line_segs[0].tag;
                    let frame = frame_for(paragraph);
                    paragraph.line_segs.clear();
                    reflow_line_segs(paragraph, frame, styles, dpi);
                    // This is the same single source-owned row with a new box.
                    // The export must retain it as an ordinary stored row.
                    if let [line] = paragraph.line_segs.as_mut_slice() {
                        line.tag = source_tag;
                    }
                }
            }
            if !can_rebuild {
                continue;
            }
            super::super::text_editing::recalculate_cell_paragraph_vpos(
                &mut cell.paragraphs,
                0,
                None,
                styles,
                dpi,
                false,
            );
        }
        Ok(())
    };
    for section in &mut document.sections {
        walk(&mut section.paragraphs, repair)?;
        for master in &mut section.section_def.master_pages {
            walk(&mut master.paragraphs, repair)?;
        }
    }
    Ok(())
}

/// A rejected host can also contain cell rows from an older padding/width box.
/// Rebuild only a single ordinary row whose recorded box disagrees with the
/// current cell box; font fallback estimates do not decide this admission.
fn repair_cell_width_caches(
    table: &mut crate::model::table::Table,
    styles: &crate::renderer::style_resolver::ResolvedStyleSet,
    dpi: f64,
    hwp3: bool,
    no_line_grid: bool,
    depth: usize,
) {
    use crate::renderer::composer::{cell_inner_text_width, reflow_line_segs, ParagraphBox};
    use crate::renderer::hwpunit_to_px;
    if depth >= 32 || table.common.size_protect {
        return;
    }
    for cell in &mut table.cells {
        if cell.text_direction != 0 {
            continue;
        }
        let padding = cell.effective_padding(&table.padding);
        let inner = cell_inner_text_width(
            hwpunit_to_px(cell.width.min(i32::MAX as u32) as i32, dpi),
            hwpunit_to_px(i32::from(padding.left), dpi),
            hwpunit_to_px(i32::from(padding.right), dpi),
            dpi,
        );
        let mut first_changed = None;
        for (index, paragraph) in cell.paragraphs.iter_mut().enumerate() {
            for control in &mut paragraph.controls {
                if let Control::Table(nested) = control {
                    if nested.common.size_protect || !nested.common.treat_as_char {
                        continue;
                    }
                    repair_cell_width_caches(nested, styles, dpi, hwp3, no_line_grid, depth + 1);
                    crate::document_core::html_table_width::reserve_content_heights(
                        nested, styles, dpi,
                    );
                }
            }
            let style = styles.para_styles.get(paragraph.para_shape_id as usize);
            // A cell's first saved line is relative to the cell content origin.
            // Without a line grid or a flow object, its initial band is owned
            // by paragraph before-space and the line's internal leading.
            // Passive foreground/background objects do not create that band.
            // Reject an unsupported band before either measurement or paint
            // consumes it; the canonical cell reflow publishes both the new
            // line metrics and the subsequent paragraph ladder below.
            if index == 0
                && no_line_grid
                && !hwp3
                && unsupported_initial_cell_band(paragraph, style, dpi)
            {
                let box_ = ParagraphBox::content_for_style(inner, style, dpi);
                if box_.is_usable() {
                    // Ordinary width reflow preserves the saved first origin.
                    // This origin was rejected, so it must not seed that frame.
                    paragraph.line_segs.clear();
                    reflow_line_segs(paragraph, box_, styles, dpi);
                    first_changed.get_or_insert(index);
                }
                continue;
            }
            // Floating objects can legitimately carve a narrower stored row.
            // They need their own frame evidence, not this cell-box comparison.
            if paragraph.controls.iter().any(|control| {
                !matches!(
                    control,
                    Control::Field(_)
                        | Control::Bookmark(_)
                        | Control::SectionDef(_)
                        | Control::ColumnDef(_)
                ) && !matches!(control, Control::Table(table) if table.common.treat_as_char)
                    && !matches!(control, Control::Equation(equation) if equation.common.treat_as_char)
                    && !matches!(control, Control::Picture(picture) if picture.common.treat_as_char)
            }) {
                continue;
            }
            // Indented and carved rows have separate first/continuation boxes.
            if style.is_some_and(|style| style.indent != 0.0) {
                continue;
            }
            let box_ = ParagraphBox::content_for_style(inner, style, dpi);
            let [line] = paragraph.line_segs.as_slice() else {
                continue;
            };
            if !box_.is_usable()
                || line.column_start != 0
                || line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0
                || line.segment_width == box_.width_hwp()
            {
                continue;
            }
            reflow_line_segs(paragraph, box_, styles, dpi);
            first_changed.get_or_insert(index);
        }
        if let Some(first) = first_changed {
            super::super::text_editing::recalculate_cell_paragraph_vpos(
                &mut cell.paragraphs,
                first,
                None,
                styles,
                dpi,
                hwp3,
            );
        }
    }
}

fn unsupported_initial_cell_band(
    paragraph: &Paragraph,
    style: Option<&crate::renderer::style_resolver::ResolvedParaStyle>,
    dpi: f64,
) -> bool {
    use crate::model::shape::TextWrap;
    let Some(style) = style else {
        return false;
    };
    let Some(line) = paragraph.line_segs.first() else {
        return false;
    };
    if line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0
        || line.line_height <= 0
        || line.text_height <= 0
        || line.text_height > line.line_height
        || line.baseline_distance < 0
        || line.baseline_distance > line.line_height
        || paragraph.stored_text_partition_is_dirty()
    {
        return false;
    }
    let passive = |common: &crate::model::shape::CommonObjAttr| {
        !common.treat_as_char
            && matches!(
                common.text_wrap,
                TextWrap::InFrontOfText | TextWrap::BehindText
            )
    };
    if paragraph.controls.iter().any(|control| match control {
        Control::Shape(shape) => !passive(shape.common()),
        Control::Picture(picture) => !passive(&picture.common),
        Control::Field(_) | Control::Bookmark(_) => false,
        _ => true,
    }) {
        return false;
    }
    let before_hu = crate::renderer::px_to_hwpunit(style.spacing_before.max(0.0), dpi);
    i64::from(line.vertical_pos)
        > i64::from(before_hu) + i64::from(line.line_height.saturating_sub(line.text_height))
}
