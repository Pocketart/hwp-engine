//! The space above a paragraph that the current column needs, as one value for the fit, the flow and the painting.

use super::metrics::FormattedParagraph;
use crate::model::{control::Control, paragraph::Paragraph};
use crate::renderer::hwpunit_to_px;
use crate::renderer::watched::Body;
use crate::renderer::{pagination::PageItem, typeset::TypesetState};

fn computed_fragment_host<'a>(st: &TypesetState, paragraphs: &'a Body) -> Option<&'a Paragraph> {
    let PageItem::PartialTable {
        para_index,
        control_index,
        is_continuation: true,
        ..
    } = st.current_items.last()?
    else {
        return None;
    };
    let host = paragraphs.get(*para_index)?;
    let Control::Table(table) = host.controls.get(*control_index)? else {
        return None;
    };
    crate::renderer::float_placement::computed_fragment_host_uses_column_origin(host, table)
        .then_some(host)
}

pub(super) fn confirm_split_successor(
    st: &mut TypesetState,
    para_idx: usize,
    para: &Paragraph,
    fmt: &FormattedParagraph,
    paragraphs: &Body,
) {
    if st.prefilled_line_prefixes.contains_key(&para_idx) {
        return;
    }
    let Some(before) = computed_fragment_host(st, paragraphs).and_then(|host| {
        crate::renderer::float_placement::split_float_successor_spacing_before(
            host,
            para,
            st.current_start_height,
            fmt.spacing_before,
            st.current_height,
        )
    }) else {
        return;
    };
    st.record_float_pushed_line_spacing(para_idx, before);
}

/// After an edit, no saved place tells how far the pictures of a paragraph push its first line down. The saved gap above
/// the line still does, if the pictures explain it. The result is this gap in px.
fn gap_of_own_pictures(
    st: &TypesetState,
    para_idx: usize,
    fmt: &FormattedParagraph,
    paragraphs: &Body,
) -> Option<f64> {
    let page_start = st.current_items.is_empty();
    if !(st.text_moved_by_an_edit || paragraphs.get(para_idx)?.stored_flow_shifted)
        || st.col_count != 1
        || !(page_start || st.vpos_page_base.or(st.vpos_lazy_base).is_none())
    {
        return None;
    }
    let dpi = st.layout.dpi;
    let para = paragraphs.get(para_idx)?;
    let push = crate::renderer::layout::push_of_own_floats_px(para, dpi, |_| true);
    if push <= 0.0 || crate::renderer::para_has_no_stored_line_segs(para) {
        return None;
    }
    let line = para.line_segs.first()?;
    let before = paragraphs.get(para_idx.checked_sub(1)?)?.line_segs.last()?;
    let end = (before.vertical_pos)
        .saturating_add(before.line_height)
        .saturating_add(before.line_spacing);
    let from = if line.vertical_pos < before.vertical_pos {
        0
    } else {
        end
    };
    let gap = hwpunit_to_px(line.vertical_pos.saturating_sub(from), dpi) - fmt.spacing_before;
    (gap > 0.5 && gap <= push + 8.0).then_some(gap)
}

/// The format of a paragraph with the space above it that this column needs. The fit, the flow, the division of the lines
/// and the painting use the same value. A new column starts without it.
pub(super) fn confirmed_format(
    st: &TypesetState,
    para_idx: usize,
    fmt: &FormattedParagraph,
    paragraphs: &Body,
) -> Option<FormattedParagraph> {
    let before = match gap_of_own_pictures(st, para_idx, fmt, paragraphs) {
        Some(gap) => fmt.spacing_before + gap,
        None => {
            computed_fragment_host(st, paragraphs)?;
            st.float_pushed_line_spacings.get(&para_idx)?.spacing_before
        }
    };
    let mut adjusted = fmt.clone();
    let delta = before - fmt.spacing_before;
    adjusted.spacing_before = before;
    adjusted.total_height += delta;
    adjusted.height_for_fit += delta;
    Some(adjusted)
}
