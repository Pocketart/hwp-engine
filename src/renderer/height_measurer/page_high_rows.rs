//! Rows that are higher than a page keep no height from the opening of the document.
use crate::model::control::Control;
use crate::model::page::PageAreas;
use crate::model::paragraph::Paragraph;

/// The height of the area for the text, from the page of the section.
///
/// A row that is higher than this divides at its lines. After a large deletion, its old height has
/// no use: centered text starts too low, and its last lines are below the paper. Without a page in
/// the section, each row keeps its height.
pub(super) fn highest_kept_row(paragraphs: &[Paragraph], dpi: f64) -> f64 {
    paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.controls)
        .find_map(|control| match control {
            Control::SectionDef(section) => Some(crate::renderer::hwpunit_to_px(
                PageAreas::from_page_def(&section.page_def)
                    .body_area
                    .height(),
                dpi,
            )),
            _ => None,
        })
        .unwrap_or(f64::INFINITY)
}
