//! The page starts of the file, after an edit.
//!
//! In a file, the place of a line goes back to the top where a page starts. An edit can make the text before this line
//! longer or shorter. Then the page start is old, and the text goes on where the page has space.
//!
//! A page agrees with the file if it starts at the same line as a page of the file, and if it has no other page start of
//! the file up to this place. On such a page, the next page start counts again.
use crate::model::control::Control;
use crate::model::paragraph::{ColumnBreakType, LineSeg, Paragraph};
use crate::model::shape::{CommonObjAttr, TextWrap, VertAlign, VertRelTo};
use crate::model::table::TablePageBreak;
use crate::renderer::composer::line_flow_advance_hu;
use crate::renderer::pagination::PageItem;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::typeset::TypesetState;
use crate::renderer::watched::Body;

/// A page of the file ends too early if more than this part of it is empty: one tenth.
const EMPTY_PART: i32 = 10;

/// Beside an object, text needs more space than this (10 mm).
const NO_TEXT_BESIDE: i32 = 2835;

fn goes_back(before: &LineSeg, line: &LineSeg) -> bool {
    line.vertical_pos < before.vertical_pos
}

/// The paragraph before this one, if it has saved lines. Without them, the file does not tell where a page starts.
fn paragraph_before(paragraphs: &Body, para: usize) -> Option<&Paragraph> {
    (paragraphs.get(para.checked_sub(1)?)).filter(|para| !para.line_segs.is_empty())
}

/// The first line after `from` that starts a page of the file.
fn page_start_inside(para: &Paragraph, from: usize) -> Option<usize> {
    (from + 1..para.line_segs.len())
        .find(|&line| goes_back(&para.line_segs[line - 1], &para.line_segs[line]))
}

/// If a page of the file starts at this line.
fn starts_a_page_of_the_file(paragraphs: &Body, para: usize, line: usize) -> bool {
    let Some(this) = paragraphs.get(para) else {
        return false;
    };
    if line > 0 {
        return (this.line_segs.get(line - 1).zip(this.line_segs.get(line)))
            .is_some_and(|(before, line)| goes_back(before, line));
    }
    if para == 0 || this.column_type != ColumnBreakType::None {
        return true;
    }
    let before = paragraph_before(paragraphs, para).and_then(|para| para.line_segs.last());
    (before.zip(this.line_segs.first())).is_some_and(|(before, line)| goes_back(before, line))
}

/// If the page agrees with the file up to this line.
fn agrees_with_the_file(st: &TypesetState, paragraphs: &Body, para: usize, line: usize) -> bool {
    let (first, start) = match st.current_items.first() {
        None => (para, 0),
        Some(
            PageItem::FullParagraph { para_index }
            | PageItem::Table { para_index, .. }
            | PageItem::Shape { para_index, .. }
            | PageItem::PartialTable {
                para_index,
                is_continuation: false,
                ..
            },
        ) => (*para_index, 0),
        Some(PageItem::PartialParagraph {
            para_index,
            start_line,
            ..
        }) => (*para_index, *start_line),
        Some(_) => return false,
    };
    if first > para || !starts_a_page_of_the_file(paragraphs, first, start) {
        return false;
    }
    let mut before: Option<&LineSeg> = None;
    for index in first..=para {
        let lines = paragraphs[index].line_segs.as_slice();
        let from = if index == first { start } else { 0 }.min(lines.len());
        let to = if index == para { line } else { lines.len() }.min(lines.len());
        for line in &lines[from..to.max(from)] {
            if before.is_some_and(|before| goes_back(before, line)) {
                return false;
            }
            before = Some(line);
        }
    }
    true
}

fn moves_the_text(object: &CommonObjAttr) -> bool {
    !object.treat_as_char
        && !matches!(
            object.text_wrap,
            TextWrap::BehindText | TextWrap::InFrontOfText
        )
}

fn common(control: &Control) -> Option<&CommonObjAttr> {
    match control {
        Control::Shape(shape) => Some(shape.common()),
        Control::Picture(picture) => Some(&picture.common),
        Control::Equation(equation) => Some(&equation.common),
        Control::Table(table) => Some(&table.common),
        _ => None,
    }
}

/// The height that the floating objects of this paragraph need below its start. A table that can split needs none,
/// because it goes on with the next page.
fn objects_need(para: &Paragraph) -> i32 {
    (para.controls.iter())
        .filter(|control| {
            !matches!(control, Control::Table(table) if table.page_break != TablePageBreak::None)
        })
        .filter_map(common)
        .filter(|object| moves_the_text(object))
        .map(|object| {
            let above = match object.vert_rel_to {
                VertRelTo::Para => (object.vertical_offset as i32).max(0),
                _ => 0,
            };
            above.saturating_add(object.height as i32)
        })
        .max()
        .unwrap_or(0)
}

/// The place where the space below `end` ends. This is the end of the page, or an object that has a fixed place on the
/// page and leaves no space beside it.
fn end_of_the_space(
    st: &TypesetState,
    paragraphs: &Body,
    end: i32,
    page_height: i32,
    dpi: f64,
) -> i32 {
    let units = |px: f64| crate::renderer::px_to_hwpunit(px, dpi);
    let body = &st.layout.body_area;
    let (paper_height, body_top) = (units(st.layout.page_height), units(body.y));
    (st.current_items.iter())
        .filter_map(|item| paragraphs.get(item.para_index()))
        .flat_map(|para| &para.controls)
        .filter_map(common)
        .filter(|object| moves_the_text(object))
        .filter(|object| {
            matches!(object.text_wrap, TextWrap::TopAndBottom)
                || units(body.width) - (object.width as i32) < NO_TEXT_BESIDE
        })
        .filter_map(|object| {
            let (area, start) = match object.vert_rel_to {
                VertRelTo::Paper => (paper_height, -body_top),
                VertRelTo::Page => (page_height, 0),
                VertRelTo::Para => return None,
            };
            let (offset, height) = (object.vertical_offset as i32, object.height as i32);
            let top = start
                + match object.vert_align {
                    VertAlign::Top | VertAlign::Inside => offset,
                    VertAlign::Center => (area - height) / 2 + offset,
                    VertAlign::Bottom | VertAlign::Outside => area - height - offset,
                };
            (top + height > end).then_some(top.max(end))
        })
        .fold(page_height, i32::min)
}

/// The height that this paragraph needs below the text. A paragraph of this page can have a picture that starts the next
/// page. In the file, the line then starts below this picture, so the two need space together.
fn needed_below(
    st: &TypesetState,
    paragraphs: &Body,
    para: &Paragraph,
    line: &LineSeg,
    space_before: i32,
) -> i32 {
    let above = line.vertical_pos - space_before;
    let waits = |index: usize| {
        let need = objects_need(&paragraphs[index]);
        let is_placed = (st.current_items.iter())
            .any(|item| matches!(item, PageItem::Shape { para_index, .. } if *para_index == index));
        need > 0 && need <= above && !is_placed
    };
    let picture_above = (st.current_items.iter())
        .any(|item| matches!(item, PageItem::FullParagraph { para_index } if waits(*para_index)));
    let lines = if picture_above { above } else { 0 } + line.line_height;
    lines.max(objects_need(para))
}

/// If the page start of the file before this paragraph is old. `page_height` is in units of the file.
pub(super) fn is_old(
    st: &mut TypesetState,
    paragraphs: &Body,
    para: usize,
    styles: &ResolvedStyleSet,
    page_height: i32,
    dpi: f64,
) -> bool {
    if st.col_count != 1 || paragraphs[para].column_type != ColumnBreakType::None {
        return false;
    }
    let Some(before) = paragraph_before(paragraphs, para) else {
        return false;
    };
    let (Some(last), Some(line)) = (before.line_segs.last(), paragraphs[para].line_segs.first())
    else {
        return false;
    };
    if !goes_back(last, line) {
        return false;
    }
    let moved = st.text_moved_by_an_edit || before.stored_flow_shifted;
    // The saved lines of a page can go back also at a place where no page starts. Then the lines after it stayed.
    let moved_above = !moved && page_has_moved_text(st, paragraphs);
    if !(moved || moved_above) {
        let old = ends_too_early(st, paragraphs, para, 0, styles, page_height, dpi);
        if old {
            st.note_text_moved_by_an_edit(true);
        }
        return old;
    }
    if st.current_items.is_empty() {
        st.note_text_moved_by_an_edit(false);
        return false;
    }
    let space = |para: &Paragraph, after: bool| {
        let style = styles.para_styles.get(usize::from(para.para_shape_id));
        let px = style.map_or(0.0, |style| {
            if after {
                style.spacing_after
            } else {
                style.spacing_before
            }
        });
        crate::renderer::px_to_hwpunit(px, dpi)
    };
    let space_before = space(&paragraphs[para], false);
    let needed = needed_below(st, paragraphs, &paragraphs[para], line, space_before);
    if !agrees_with_the_file(st, paragraphs, para, 0) {
        // A line that does not fit starts a new page by itself. Only an object above the line needs this page start.
        let end = crate::renderer::px_to_hwpunit(st.current_height, dpi);
        let old = moved
            && (needed <= 2 * line_flow_advance_hu(line, true)
                || end + space_before + needed
                    <= end_of_the_space(st, paragraphs, end, page_height, dpi));
        st.note_text_moved_by_an_edit(old);
        return old;
    }
    if !(before.stored_flow_shifted || moved_above) {
        st.note_text_moved_by_an_edit(false);
        return false;
    }
    // The page of the file has more or less text now. It is still full if this line does not fit below its text.
    let text_end = last.vertical_pos + line_flow_advance_hu(last, before.controls.is_empty());
    let end = if moved_above {
        let end = crate::renderer::px_to_hwpunit(st.current_height, dpi);
        // A small difference is not from the edit.
        if end + 2 * line_flow_advance_hu(line, true) > text_end {
            st.note_text_moved_by_an_edit(false);
            return false;
        }
        end
    } else {
        text_end
    };
    let old = end + space(before, true) + space_before + needed
        <= end_of_the_space(st, paragraphs, end, page_height, dpi);
    st.note_text_moved_by_an_edit(old);
    old
}

/// If the file shows by itself that this page start is old: the page before it has much space, and nothing asks for a new
/// page. A program that changes a file and does not write the new places of its lines leaves such a page start. HWP does
/// not use it.
fn ends_too_early(
    st: &TypesetState,
    paragraphs: &Body,
    para: usize,
    line: usize,
    styles: &ResolvedStyleSet,
    page_height: i32,
    dpi: f64,
) -> bool {
    let style = |para: &Paragraph| styles.para_styles.get(usize::from(para.para_shape_id));
    let this = &paragraphs[para];
    let before = if line > 0 {
        Some(this)
    } else {
        paragraph_before(paragraphs, para)
    };
    let Some(before) = before else { return false };
    if line == 0 && st.current_items.is_empty() || !this.controls.is_empty() {
        return false;
    }
    let asks = style(this)
        .is_none_or(|style| style.page_break_before || style.keep_with_next || style.keep_lines)
        || style(before).is_none_or(|style| style.keep_with_next);
    if asks {
        return false;
    }
    let last = if line > 0 {
        &this.line_segs[line - 1]
    } else {
        &before.line_segs[before.line_segs.len() - 1]
    };
    let next = &this.line_segs[line];
    let units = |px: f64| crate::renderer::px_to_hwpunit(px, dpi);
    let end = last.vertical_pos + line_flow_advance_hu(last, before.controls.is_empty());
    let own_end = units(st.current_height)
        + (this.line_segs[..line].iter())
            .map(|line| line_flow_advance_hu(line, true))
            .sum::<i32>();
    let space = [(end, page_height), (own_end, units(st.available_height()))]
        .map(|(end, height)| end_of_the_space(st, paragraphs, end, height, dpi) - end)
        .into_iter()
        .fold(page_height, i32::min)
        - needed_below(st, paragraphs, this, next, 0);
    space > page_height / EMPTY_PART && agrees_with_the_file(st, paragraphs, para, line)
}

/// If an edit moved the saved lines of a paragraph that is on this page.
fn page_has_moved_text(st: &TypesetState, paragraphs: &Body) -> bool {
    st.current_items.iter().any(|item| {
        matches!(item, PageItem::FullParagraph { para_index } if paragraphs[*para_index].stored_flow_shifted)
    })
}

/// The paragraph without the page starts of the file, if an edit moved its text.
pub(super) fn without_old_ones(
    st: &mut TypesetState,
    paragraphs: &Body,
    para: usize,
    styles: &ResolvedStyleSet,
    page_height: i32,
    dpi: f64,
) -> Option<Paragraph> {
    if st.col_count != 1 {
        return None;
    }
    let this = &paragraphs[para];
    let first = page_start_inside(this, 0)?;
    let early = ends_too_early(st, paragraphs, para, first, styles, page_height, dpi);
    if !(early || st.text_moved_by_an_edit || this.stored_flow_shifted) {
        return None;
    }
    // If this page is full before the page start, the paragraph goes on to the next page as in the file.
    let lines = (this.line_segs[..first].iter())
        .map(|line| line_flow_advance_hu(line, this.controls.is_empty()))
        .sum::<i32>()
        + this.line_segs[first].line_height;
    let end = crate::renderer::px_to_hwpunit(st.current_height, dpi);
    if end + lines > page_height {
        st.note_text_moved_by_an_edit(true);
        return None;
    }
    // The saved lines also place the inline tables of the paragraph, so its second page starts as in the file.
    let has_a_table = (this.controls.iter())
        .any(|control| matches!(control, Control::Table(table) if table.common.treat_as_char));
    if has_a_table
        || !early && !this.stored_flow_shifted && agrees_with_the_file(st, paragraphs, para, first)
    {
        st.note_text_moved_by_an_edit(false);
        return None;
    }
    st.note_text_moved_by_an_edit(true);
    let mut joined = this.clone();
    let text_only = joined.controls.is_empty();
    let mut moved = 0;
    for line in first..joined.line_segs.len() {
        let before = &joined.line_segs[line - 1];
        let end = before.vertical_pos + line_flow_advance_hu(before, text_only);
        if joined.line_segs[line].vertical_pos + moved < before.vertical_pos {
            moved = end - joined.line_segs[line].vertical_pos;
        }
        let line = &mut joined.line_segs[line];
        line.vertical_pos += moved;
        line.tag &= !LineSeg::TAG_FIRST_LINE_OF_PAGE;
    }
    Some(joined)
}
