//! The page starts of the file, after an edit.
//!
//! In a file, the place of a line goes back to the top where a page starts. An edit can make the text before this line
//! longer or shorter. Then the page start is old, and the text goes on where the page has space.
//!
//! A page agrees with the file if it starts at the same line as a page of the file, and if it has no other page start of
//! the file up to this place. On such a page, the next page start counts again.
use crate::model::control::Control;
use crate::model::paragraph::{ColumnBreakType, LineSeg, Paragraph};
use crate::renderer::composer::line_flow_advance_hu;
use crate::renderer::pagination::PageItem;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::typeset::TypesetState;
use crate::renderer::watched::Body;

fn goes_back(before: &LineSeg, line: &LineSeg) -> bool {
    line.vertical_pos < before.vertical_pos
}

/// The last paragraph with lines before this one.
fn paragraph_before(paragraphs: &Body, para: usize) -> Option<&Paragraph> {
    (0..para)
        .rev()
        .map(|index| &paragraphs[index])
        .find(|para| !para.line_segs.is_empty())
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
        return false;
    }
    if st.current_items.is_empty() {
        st.note_text_moved_by_an_edit(false);
        return false;
    }
    if !agrees_with_the_file(st, paragraphs, para, 0) {
        st.note_text_moved_by_an_edit(moved);
        return moved;
    }
    if !(before.stored_flow_shifted || moved_above) {
        st.note_text_moved_by_an_edit(false);
        return false;
    }
    // The page of the file has more or less text now. It is still full if this line does not fit below its text.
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
    let old = end + space(before, true) + space(&paragraphs[para], false) + line.line_height
        <= page_height;
    st.note_text_moved_by_an_edit(old);
    old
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
) -> Option<Paragraph> {
    let this = &paragraphs[para];
    if st.col_count != 1 || !(st.text_moved_by_an_edit || this.stored_flow_shifted) {
        return None;
    }
    let first = page_start_inside(this, 0)?;
    // The saved lines also place the inline tables of the paragraph, so its second page starts as in the file.
    let has_a_table = (this.controls.iter())
        .any(|control| matches!(control, Control::Table(table) if table.common.treat_as_char));
    if has_a_table || !this.stored_flow_shifted && agrees_with_the_file(st, paragraphs, para, first)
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
