//! What is known about each section since its last layout.
use super::copy_window::{CopyFacts, CopyWindow};
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::paragraph::{NumberingMarker, Paragraph};
use crate::model::provenance::LayoutCompatibilityProfile;
use std::hash::{Hash, Hasher};

/// An edit without a known place forgets all of this.
#[derive(Default)]
pub(crate) struct Known {
    /// The last layout used the rules for the saved layout.
    pub saved_rules: bool,
    /// What the steps found that made the normalized copy.
    pub copy: Option<CopyFacts>,
    /// `None` says that the last layout can be wrong for each paragraph.
    pub change: Option<Change>,
    /// The next layout measures each paragraph again. Only that layout clears this.
    pub measure_all: bool,
    /// The steps found nothing to change, so the section has no normalized copy.
    pub no_copy: Option<NoCopy>,
    /// All pages and measurements of the section were made with this profile. `None`: with more
    /// than one, or there are none.
    pub profile_of_pages: Option<LayoutCompatibilityProfile>,
}

/// The answer is the same while the section and its rules are the same.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct NoCopy {
    pub revision: u64,
    pub section: LayoutCompatibilityProfile,
    pub document: LayoutCompatibilityProfile,
}

/// What changed since the last layout, in the paragraphs that the layout reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Change {
    pub first: usize,
    /// From this paragraph on, nothing changed. A number after the section says: not known.
    pub end: usize,
    /// The section has as many paragraphs as before.
    pub same_count: bool,
}

impl Change {
    pub(crate) const NOTHING: Self = Self {
        first: usize::MAX,
        end: 0,
        same_count: true,
    };

    /// If the section has as many paragraphs as before, then only this paragraph changed.
    pub(crate) fn also(&mut self, first: usize, same_count: bool) {
        self.first = self.first.min(first);
        self.end = match same_count {
            true => self.end.max(first + 1),
            false => usize::MAX,
        };
        self.same_count &= same_count;
    }

    /// The window has all changes since the window before it.
    fn also_window(&mut self, window: &CopyWindow) {
        let (paragraphs, more) = window.change();
        self.first = self.first.min(paragraphs.start);
        self.end = (self.end.saturating_add_signed(more.max(0))).max(paragraphs.end);
        self.same_count &= more == 0;
    }

    /// The next layout measures these paragraphs, so they are not the same as in the last one.
    pub(crate) fn and_measured(mut self, dirty: Option<&[bool]>) -> Self {
        let Some(dirty) = dirty else {
            self.end = usize::MAX;
            return self;
        };
        if let Some(first) = dirty.iter().position(|dirty| *dirty) {
            self.first = self.first.min(first);
        }
        if let Some(last) = dirty.iter().rposition(|dirty| *dirty) {
            self.end = self.end.max(last + 1);
        }
        self
    }
}

impl Known {
    /// The text in a table or an object of this paragraph changed.
    pub(crate) fn changed_in_object(&mut self, paragraph: usize) {
        self.no_copy = None;
        if let Some(facts) = &mut self.copy {
            facts.not_normalized(paragraph);
        }
        if let Some(change) = &mut self.change {
            change.also(paragraph, true);
        }
    }
}

#[derive(Default)]
pub(crate) struct SectionEdits(Vec<Known>);

impl SectionEdits {
    pub(crate) fn known(&mut self, section: usize) -> &mut Known {
        if self.0.len() <= section {
            self.0.resize_with(section + 1, Known::default);
        }
        &mut self.0[section]
    }

    pub(crate) fn get(&self, section: usize) -> Option<&Known> {
        self.0.get(section)
    }

    /// Something changed, and the place is not known.
    pub(crate) fn forget(&mut self, section: usize) {
        let known = self.take(section);
        *self.known(section) = Known {
            measure_all: known.measure_all,
            profile_of_pages: known.profile_of_pages,
            ..Known::default()
        };
    }

    pub(crate) fn copy_facts(&self, section: usize) -> Option<&CopyFacts> {
        self.0.get(section)?.copy.as_ref()
    }

    pub(crate) fn measures_all(&self, section: usize) -> bool {
        self.0.get(section).is_some_and(|known| known.measure_all)
    }

    /// A section without a copy can need one now.
    pub(crate) fn forget_missing_copies(&mut self) {
        for known in &mut self.0 {
            known.no_copy = None;
        }
    }

    /// The next edit makes the copy of the full section again.
    pub(crate) fn forget_copies(&mut self) {
        for known in &mut self.0 {
            known.copy = None;
        }
    }

    pub(crate) fn forget_all(&mut self) {
        for section in 0..self.0.len() {
            self.forget(section);
        }
    }

    /// The functions that an edit with a place calls forget the section. Thus the edit takes this
    /// before, and gives it back with `restore`.
    pub(crate) fn take(&mut self, section: usize) -> Known {
        std::mem::take(self.known(section))
    }

    pub(crate) fn restore(&mut self, section: usize, known: Known) {
        *self.known(section) = known;
    }

    /// Call this after the steps for the normalized copy, also if they gave no copy.
    pub(crate) fn keep_facts(
        &mut self,
        section: usize,
        window: Option<&CopyWindow>,
        facts: CopyFacts,
        source: &[Paragraph],
    ) {
        let known = self.known(section);
        match (window, &mut known.copy) {
            (Some(window), Some(kept)) => {
                window.replace_facts(kept, facts, source);
                if let Some(change) = &mut known.change {
                    change.also_window(window);
                }
            }
            (_, kept) => {
                *kept = facts.of(source);
                known.change = None;
            }
        }
    }
}

impl DocumentCore {
    /// The paragraphs that changed since the last layout. `None` says to measure each paragraph.
    pub(crate) fn paragraphs_to_measure(&self, section: usize) -> Option<&[bool]> {
        if self.render_normalization.edits.measures_all(section) {
            return None;
        }
        self.dirty_paragraphs.get(section)?.as_deref()
    }

    /// False: a new layout of the section has other rules than its pages.
    pub(crate) fn pages_have_profile_of_section(&self, section: usize) -> bool {
        let known = self.render_normalization.edits.get(section);
        known.and_then(|known| known.profile_of_pages) == Some(self.section_layout_profile(section))
    }
}

/// Everything that an edit elsewhere in the section can change in this paragraph. An edit of the
/// content of a table or an object says which paragraph it changes, or forgets the place.
pub(crate) fn fingerprint(paragraph: &Paragraph) -> u64 {
    let mut hash = Mix(0xcbf2_9ce4_8422_2325);
    let p = paragraph;
    (p.para_shape_id, p.style_id, p.column_type as u8).hash(&mut hash);
    p.text.hash(&mut hash);
    for shape in &p.char_shapes {
        (shape.start_pos, shape.char_shape_id).hash(&mut hash);
    }
    for line in &p.line_segs {
        (line.text_start, line.vertical_pos, line.line_height).hash(&mut hash);
        (line.text_height, line.baseline_distance, line.line_spacing).hash(&mut hash);
        (line.column_start, line.segment_width, line.tag).hash(&mut hash);
    }
    p.source_line_seg_vertical_pos.hash(&mut hash);
    p.layout_stored_first_origin.hash(&mut hash);
    p.layout_field_values.hash(&mut hash);
    (p.layout_object_projection, p.layout_float_band).hash(&mut hash);
    (p.rebuilt_source_line_frame, p.layout_owns_row_height).hash(&mut hash);
    (p.layout_rebased_body_axis, p.stored_flow_shifted).hash(&mut hash);
    (p.stored_text_partition_dirty, p.cell_format_vpos_dirty).hash(&mut hash);
    match &p.numbering_marker {
        NumberingMarker::Unresolved => 0u8.hash(&mut hash),
        NumberingMarker::Absent => 1u8.hash(&mut hash),
        NumberingMarker::Text(text, _) => text.hash(&mut hash),
    }
    p.controls.len().hash(&mut hash);
    for control in &p.controls {
        std::mem::discriminant(control).hash(&mut hash);
        if let Control::Table(table) = control {
            (std::ptr::from_ref(table.as_ref()) as usize).hash(&mut hash);
            (table.common.width, table.common.height).hash(&mut hash);
        }
    }
    hash.finish()
}

/// The standard hasher takes longer than the comparison is worth.
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(23) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }

    fn write_u16(&mut self, word: u16) {
        self.write_u64(u64::from(word));
    }

    fn write_u8(&mut self, word: u8) {
        self.write_u64(u64::from(word));
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}
