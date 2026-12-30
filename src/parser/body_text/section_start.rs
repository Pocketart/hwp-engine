//! A section that starts inside of one `BodyText/Section` stream of an HWP file.

use crate::model::control::Control;
use crate::model::paragraph::{ColumnBreakType, Paragraph};

/// Call this for each body paragraph after the first one of the stream.
///
/// Hancom's program starts a new page at a paragraph that has a section definition, also if the
/// break byte of the paragraph is zero. The reader for HWPX does the same. `raw_break_type` keeps
/// the byte of the file.
pub(super) fn mark(paragraph: &mut Paragraph) {
    if matches!(
        paragraph.column_type,
        ColumnBreakType::None | ColumnBreakType::MultiColumn
    ) && (paragraph.controls.iter()).any(|control| matches!(control, Control::SectionDef(_)))
    {
        paragraph.column_type = ColumnBreakType::Section;
    }
}
