//! Lines of zero height in an HWP file.
//!
//! Some programs write zero for each line of a section. Such lines say nothing, and the engine makes
//! new ones. If another line of the section has a height, the saved lines are correct, and a line of
//! zero height takes no space. The reader for HWPX has the same rule.

use crate::parser::record::RecordRef;
use crate::parser::tags;
use std::cell::Cell;

const LINE_BYTES: usize = 36;

thread_local! {
    static SECTION_HAS_HEIGHTS: Cell<bool> = const { Cell::new(false) };
}

/// Sets the answer for one section, and puts the old one back at the end.
pub(super) struct Scope(bool);

impl Scope {
    pub(super) fn enter(records: &[RecordRef<'_>]) -> Self {
        let has_heights = records
            .iter()
            .filter(|record| record.tag_id == tags::HWPTAG_PARA_LINE_SEG)
            .flat_map(|record| record.data.chunks_exact(LINE_BYTES))
            // The height of the line, and then the height of its text.
            .any(|line| line[8..16].iter().any(|byte| *byte != 0));
        Self(SECTION_HAS_HEIGHTS.replace(has_heights))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        SECTION_HAS_HEIGHTS.set(self.0);
    }
}

pub(super) fn section_has_heights() -> bool {
    SECTION_HAS_HEIGHTS.get()
}
