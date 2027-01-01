//! The painting shows a line of text only if a page has an item for it, or if it shows the text with the table of
//! the line. Not each way to place a table makes such an item. This is the last step for the paragraph of a table:
//! each line of text that has no place gets one. A line that has only a form in it is a line of text here.

use super::paragraph_flow::TableParagraphInput;
use crate::model::{control::Control, paragraph::LineSeg, paragraph::Paragraph, shape::TextWrap};
use crate::renderer::composer::{control_slot_line_index, ComposedParagraph};
use crate::renderer::float_placement::{
    partial_table_defers_visible_host, partial_table_opening_host_owns_lead,
    stored_coanchored_square_suffix,
};
use crate::renderer::height_measurer::is_tac_table_inline_in_styled_para;
use crate::renderer::pagination::PageItem;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::typeset::{
    is_form_in_line, para_has_non_whitespace_text, para_has_only_forms_in_line, TypesetEngine,
    TypesetState,
};

/// Each line with a letter or a form that a person can see.
fn lines_with_text(composed: &ComposedParagraph, para: &Paragraph) -> Vec<bool> {
    let can_be_seen = |letter: char| {
        letter > '\u{001f}'
            && !letter.is_whitespace()
            && letter != '\u{fffc}'
            && !('\u{e000}'..='\u{f8ff}').contains(&letter)
            && (letter as u32) < 0xf0000
    };
    let has_form = para.controls.iter().any(is_form_in_line);
    let form_in = |line: usize| {
        (crate::renderer::layout::inline_controls_of_line(para, composed, line).iter())
            .any(|&control| para.controls.get(control).is_some_and(is_form_in_line))
    };
    (composed.lines.iter().enumerate())
        .map(|(index, line)| {
            (line.runs.iter()).any(|run| run.text.chars().any(can_be_seen))
                || (has_form && form_in(index))
        })
        .collect()
}

/// If the painting shows the text of the paragraph together with this item of a table.
fn shows_text(para: &Paragraph, item: &PageItem, width: i32, edited: bool) -> bool {
    let (PageItem::Table { control_index, .. } | PageItem::PartialTable { control_index, .. }) =
        item
    else {
        return false;
    };
    let Some(Control::Table(table)) = para.controls.get(*control_index) else {
        return false;
    };
    match item {
        // Above the first part, or below the last one.
        PageItem::PartialTable {
            is_continuation: true,
            end_row,
            end_cut,
            ..
        } => {
            end_cut.is_empty()
                && *end_row >= usize::from(table.row_count)
                && partial_table_defers_visible_host(para, table, *control_index)
        }
        PageItem::PartialTable { .. } => {
            partial_table_opening_host_owns_lead(para, table, *control_index, false)
        }
        _ if table.common.treat_as_char => false,
        // Beside the table.
        _ if table.common.text_wrap == TextWrap::Square => {
            (para.line_segs.iter()).any(|line| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0)
                || crate::renderer::no_lineseg_square_table_host_band(para, width).is_some()
                || (crate::renderer::is_no_lineseg_visible_text_host(para)
                    && !crate::renderer::no_lineseg_host_text_flows_below_square_table(para, width))
        }
        // Above the table. After an edit it does not, because the text can have its place on a different page.
        _ => {
            !edited
                && !matches!(para.controls.last(), Some(Control::Table(last))
                    if stored_coanchored_square_suffix(para, last))
        }
    }
}

/// The tables that the painting shows in this line between the letters.
fn tables_in_line(
    composed: &ComposedParagraph,
    para: &Paragraph,
    line: usize,
    styles: &ResolvedStyleSet,
    width: i32,
) -> Vec<usize> {
    let stored = (para.line_segs.first()).map_or(0, |line| line.segment_width);
    let width = if stored > 0 { stored } else { width };
    crate::renderer::layout::inline_controls_of_line(para, composed, line)
        .into_iter()
        .filter(|&control| {
            matches!(para.controls.get(control), Some(Control::Table(table))
                if table.common.treat_as_char
                    && is_tac_table_inline_in_styled_para(table, width, para, Some(styles)))
        })
        .collect()
}

/// The lines with text that no item of these shows. None: an item shows all of the text.
fn lines_without_a_place<'a>(
    composed: &ComposedParagraph,
    para: &Paragraph,
    items: impl Iterator<Item = &'a PageItem>,
    width: i32,
    edited: bool,
) -> Option<Vec<bool>> {
    let mut missing = lines_with_text(composed, para);
    let only_forms = para_has_only_forms_in_line(para);
    let mut has_table = false;
    for item in items {
        match item {
            PageItem::FullParagraph { .. } => return None,
            PageItem::PartialParagraph {
                start_line,
                end_line,
                ..
            } => {
                let end = (*end_line).min(missing.len());
                missing[(*start_line).min(end)..end].fill(false);
            }
            item if !only_forms && shows_text(para, item, width, edited) => return None,
            PageItem::Table { .. } | PageItem::PartialTable { .. } => has_table = true,
            _ => {}
        }
    }
    (has_table && missing.contains(&true)).then_some(missing)
}

/// Gives a place to the lines of text of this paragraph that have none.
pub(super) fn place_lines_without_a_place(
    engine: &TypesetEngine,
    st: &mut TypesetState,
    input: &TableParagraphInput<'_>,
    first_page: usize,
) {
    let (index, para) = (input.para_idx, input.para);
    let can_be_seen = para_has_non_whitespace_text(para) || para_has_only_forms_in_line(para);
    if !can_be_seen || st.inline_flow_plans.contains_key(&index) {
        return;
    }
    let width = st.inline_flow_column().width;
    let width_hu = crate::renderer::px_to_hwpunit(width, engine.dpi);
    let edited = st.profile.session_edited();
    let pages = st.pages.in_search_of_a_placed_paragraph();
    let columns = || {
        let pages = pages.get(first_page.saturating_sub(1)..).unwrap_or(&[]);
        pages.iter().flat_map(|page| &page.column_contents)
    };
    let items = || {
        (columns().flat_map(|column| &column.items))
            .chain(&st.current_items)
            .filter(|item| item.para_index() == index)
    };
    let missing_in =
        |lines: &ComposedParagraph| lines_without_a_place(lines, para, items(), width_hu, edited);
    let Some(composed) = input.composed else {
        return;
    };
    // The painting breaks the lines again if the file has none, or if the text is not the same as in the file.
    let has_lines_of_file = !crate::renderer::para_has_no_stored_line_segs(para)
        && !para.stored_text_partition_is_dirty();
    // The page has the new lines if the layout made them before.
    let of_page = (columns().map(|column| &column.host_compositions))
        .chain([&st.host_compositions])
        .find_map(|lines| lines.get(&index).cloned());
    let first_answer = missing_in(of_page.as_deref().unwrap_or(composed));
    if first_answer.is_none() && (has_lines_of_file || of_page.is_some()) {
        return;
    }
    let format = engine.format_paragraph(para, input.composed, input.styles, Some(width));
    let new_lines = of_page.or_else(|| {
        (format.host_composition.clone()).or_else(|| format.new_lines_of_table_host.clone())
    });
    let composed = new_lines.as_deref().unwrap_or(composed);
    let Some(mut missing) = missing_in(composed) else {
        return;
    };
    for line in 0..missing.len() {
        let tables = if missing[line] {
            tables_in_line(composed, para, line, input.styles, width_hu)
        } else {
            Vec::new()
        };
        if !tables.is_empty() {
            // The painting shows these tables again with the text. So the text gets no item of its own.
            st.show_line_instead_of_tables(index, line, &tables, new_lines.as_ref());
            missing[line] = false;
        }
    }
    let mut line = 0;
    while line < missing.len() {
        let start = line;
        while line < missing.len() && missing[line] {
            line += 1;
        }
        if start == line {
            line += 1;
            continue;
        }
        // Without lines in the file, the table and the text can have one common line in the format.
        let last = format.line_count().saturating_sub(1);
        let measured = start.min(last)..line.min(last + 1);
        let (content, advance) = format.host_text_bounds(para, measured, engine.dpi);
        let fits = st.current_height + content <= st.available_height() + 0.5;
        let item = PageItem::PartialParagraph {
            para_index: index,
            start_line: start,
            end_line: line,
        };
        // The text stays above a table like a letter that has a later line.
        let table_below = st.current_items.iter().position(|item| {
            matches!(item, PageItem::Table { para_index, control_index }
                if *para_index == index
                    && matches!(para.controls.get(*control_index), Some(Control::Table(table))
                        if table.common.treat_as_char)
                    && control_slot_line_index(para, *control_index).is_some_and(|table| table >= line))
        });
        if let Some(position) = table_below.filter(|_| fits) {
            st.insert_item(position, item);
        } else {
            if !fits && !st.current_items.is_empty() {
                st.advance_column_or_new_page();
            }
            st.record_host_text_fragment(index, start..line, para, &format, engine.dpi);
            st.append_item(item);
        }
        st.advance_flow_by(advance);
    }
}
