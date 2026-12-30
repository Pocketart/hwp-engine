//! The older object of a chart, with the properties that the chart has now.
//!
//! An HWPX file holds a chart two times: the chart, and an OLE object for programs that cannot
//! read the chart. The editor changes the chart. An HWP file can hold only the OLE object.

use crate::model::shape::{Caption, OleShape};

/// The object for an HWP file. Its data, its frame, its instance id and its drop cap style come from
/// `fallback`. Both forms have their own drop cap style, and it does not change the place.
/// The common properties and the caption come from `chart`. The frame does not depend on the size:
/// Hancom's program writes 7200 x 7200 and no scale for a chart of each size.
pub(super) fn with_chart_properties(mut fallback: OleShape, chart: &mut OleShape) -> OleShape {
    fallback.common = crate::model::shape::CommonObjAttr {
        instance_id: fallback.common.instance_id,
        drop_cap_style: fallback.common.drop_cap_style,
        ..std::mem::take(&mut chart.common)
    };
    let unchanged = match (&fallback.caption, &chart.caption) {
        (Some(old), Some(new)) => same_caption(old, new),
        _ => false,
    };
    if !unchanged {
        fallback.caption = chart.caption.take();
    }
    fallback
}

/// The two forms of a chart from Hancom's program differ in `max_width` only, so this value does
/// not show a change by the user.
fn same_caption(old: &Caption, new: &Caption) -> bool {
    old.direction == new.direction
        && old.vert_align == new.vert_align
        && old.width == new.width
        && old.spacing == new.spacing
        && old.include_margin == new.include_margin
        && old.paragraphs.len() == new.paragraphs.len()
        && old
            .paragraphs
            .iter()
            .zip(&new.paragraphs)
            .all(|(old, new)| {
                old.text == new.text
                    && old.para_shape_id == new.para_shape_id
                    && old.style_id == new.style_id
                    && old.char_shapes.len() == new.char_shapes.len()
                    && old.char_shapes.iter().zip(&new.char_shapes).all(|(a, b)| {
                        (a.start_pos, a.char_shape_id) == (b.start_pos, b.char_shape_id)
                    })
            })
}
