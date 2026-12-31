//! The last column band of a page, when a frame of the page leaves no space for it.
//!
//! Text cannot go through an object with the wrap "square", `TIGHT` or `THROUGH`. If such a frame is as
//! wide as the page, Hancom's program continues the text below the frame. A band that does not fit
//! there starts a new page. For the form 74312 Hancom's program shows 18 pages with these three kinds
//! of wrap, and 17 pages with the same objects in front of the text or behind it.

use crate::model::control::Control;
use crate::model::paragraph::{ColumnBreakType, Paragraph};
use crate::model::shape::{CommonObjAttr, HorzRelTo, TextWrap, VertRelTo};
use crate::renderer::hwpunit_to_px;
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::watched::Body;

/// Beside a frame, text needs more space than this (10 mm).
const NO_TEXT_BESIDE_HU: i32 = 2835;

fn common(control: &Control) -> Option<&CommonObjAttr> {
    match control {
        Control::Shape(shape) => Some(shape.common()),
        Control::Picture(picture) => Some(&picture.common),
        Control::Table(table) => Some(&table.common),
        _ => None,
    }
}

/// The top and the bottom of an object that has a fixed place on the paper and moves the text away.
fn fixed_box(object: &CommonObjAttr) -> Option<(i32, i32)> {
    let moves_text = matches!(
        object.text_wrap,
        TextWrap::Square | TextWrap::Tight | TextWrap::Through
    );
    (moves_text && !object.treat_as_char && matches!(object.vert_rel_to, VertRelTo::Paper)).then(
        || {
            let top = object.vertical_offset as i32;
            (top, top.saturating_add(object.height as i32))
        },
    )
}

fn starts_page(paragraph: &Paragraph) -> bool {
    matches!(
        paragraph.column_type,
        ColumnBreakType::Page | ColumnBreakType::Section
    )
}

/// The top and the bottom of the band that starts at `start`. `None` if the band has text or another
/// kind of object, or if the page continues after it.
fn last_band(paragraphs: &Body, start: usize) -> Option<(i32, i32)> {
    let mut band: Option<(i32, i32)> = None;
    for paragraph in paragraphs.get(start + 1..)? {
        if starts_page(paragraph) {
            break;
        }
        let has_columns = (paragraph.controls.iter()).any(|c| matches!(c, Control::ColumnDef(_)));
        if paragraph.column_type != ColumnBreakType::None
            || has_columns
            || !paragraph.text.trim().is_empty()
        {
            return None;
        }
        for control in &paragraph.controls {
            let (top, bottom) = fixed_box(common(control)?)?;
            band = Some(band.map_or((top, bottom), |old| (old.0.min(top), old.1.max(bottom))));
        }
    }
    band
}

/// `start` is the paragraph that starts the band.
pub(super) fn needs_new_page(
    paragraphs: &Body,
    start: usize,
    layout: &PageLayoutInfo,
    dpi: f64,
) -> bool {
    let Some((band_top, band_bottom)) = last_band(paragraphs, start) else {
        return false;
    };
    let body = &layout.body_area;
    let beside = hwpunit_to_px(NO_TEXT_BESIDE_HU, dpi);
    let page_start = (0..start)
        .rev()
        .find(|&index| starts_page(&paragraphs[index]))
        .unwrap_or(0);
    paragraphs[page_start..start]
        .iter()
        .flat_map(|paragraph| &paragraph.controls)
        .filter_map(common)
        .filter(|object| matches!(object.horz_rel_to, HorzRelTo::Paper))
        .any(|object| {
            let Some((top, bottom)) = fixed_box(object) else {
                return false;
            };
            let left = hwpunit_to_px(object.horizontal_offset as i32, dpi);
            let right = left + hwpunit_to_px(object.width as i32, dpi);
            top <= band_top
                && band_top < bottom
                && left - body.x < beside
                && body.x + body.width - right < beside
                && hwpunit_to_px(bottom.saturating_add(band_bottom - band_top), dpi)
                    > body.y + body.height
        })
}
