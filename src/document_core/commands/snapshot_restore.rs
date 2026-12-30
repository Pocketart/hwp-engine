//! Undo and redo make again only what the snapshot changes.
//!
//! The caller does not tell what is different. A comparison of the snapshot with the document
//! finds it, because a wrong answer gives wrong pages.

use crate::document_core::table_reflow_owners::TableReflowSnapshot;
use crate::document_core::DocumentCore;
use crate::model::document::{DocInfo, Document, Section};
use crate::model::same::Same;
use crate::renderer::equation;

/// True if one table is the start of the other. A number that is in both tables then means the
/// same. An edit adds its new entries at the end.
fn one_starts_with_other<T: Same>(a: &[T], b: &[T]) -> bool {
    let length = a.len().min(b.len());
    a[..length].same(&b[..length])
}

/// True if the two documents are different only in ways that `changed_sections` or the resolved
/// styles tell. A document is taken apart without `..`, so that a new field needs a decision.
fn same_outside_of_text(a: &Document, b: &Document) -> bool {
    let Document {
        header,
        doc_properties,
        doc_info,
        sections: _,
        preview: _,
        bin_data_content,
        extra_streams,
        hwpx_aux_entries,
        is_hwp3_variant,
        is_hwpx_variant,
        provenance,
        memo_parents,
    } = a;
    let mut properties = doc_properties.clone();
    // Each edit changes the saved caret, and pages do not show it.
    properties.raw_data.clone_from(&b.doc_properties.raw_data);
    properties.caret_list_id = b.doc_properties.caret_list_id;
    properties.caret_para_id = b.doc_properties.caret_para_id;
    properties.caret_char_pos = b.doc_properties.caret_char_pos;
    header.same(&b.header)
        && properties.same(&b.doc_properties)
        && same_info_outside_of_added_styles(doc_info, &b.doc_info)
        && bin_data_content.same(&b.bin_data_content)
        && extra_streams.same(&b.extra_streams)
        && hwpx_aux_entries.same(&b.hwpx_aux_entries)
        && is_hwp3_variant.same(&b.is_hwp3_variant)
        && is_hwpx_variant.same(&b.is_hwpx_variant)
        && provenance.same(&b.provenance)
        && memo_parents.same(&b.memo_parents)
}

fn same_info_outside_of_added_styles(a: &DocInfo, b: &DocInfo) -> bool {
    let DocInfo {
        bin_data_list,
        font_faces,
        border_fills,
        char_shapes,
        tab_defs,
        numberings,
        bullets,
        para_shapes,
        styles,
        extra_records,
        print_method,
        // Only to save the file. The layout profile tells if an edit removed the bytes.
        raw_stream: _,
        bullet_count: _,
        memo_shape_count,
        memo_properties_xml,
        distribute_doc_data_removed: _,
        raw_stream_dirty: _,
        hwpx_head_tail,
        hwpml_version,
        raw_provenance: _,
    } = a;
    bin_data_list.same(&b.bin_data_list)
        && font_faces.len() == b.font_faces.len()
        && font_faces
            .iter()
            .zip(&b.font_faces)
            .all(|(a, b)| one_starts_with_other(a, b))
        && one_starts_with_other(border_fills, &b.border_fills)
        && one_starts_with_other(char_shapes, &b.char_shapes)
        && one_starts_with_other(tab_defs, &b.tab_defs)
        && one_starts_with_other(numberings, &b.numberings)
        && one_starts_with_other(bullets, &b.bullets)
        && one_starts_with_other(para_shapes, &b.para_shapes)
        && one_starts_with_other(styles, &b.styles)
        && extra_records.same(&b.extra_records)
        && print_method.same(&b.print_method)
        && memo_shape_count.same(&b.memo_shape_count)
        && memo_properties_xml.same(&b.memo_properties_xml)
        && hwpx_head_tail.same(&b.hwpx_head_tail)
        && hwpml_version.same(&b.hwpml_version)
}

/// The sections with other paragraphs, or `None` if the sections themselves are different.
fn changed_sections(a: &Document, b: &Document) -> Option<Vec<usize>> {
    if a.sections.len() != b.sections.len() {
        return None;
    }
    let mut changed = Vec::new();
    for (index, (a, b)) in a.sections.iter().zip(&b.sections).enumerate() {
        let Section {
            section_def,
            paragraphs,
            trailing_lists,
            raw_stream: _,
            raw_provenance: _,
        } = a;
        if !section_def.same(&b.section_def) || !trailing_lists.same(&b.trailing_lists) {
            return None;
        }
        // A section with another edit mark has other layout rules.
        if a.layout_edited() != b.layout_edited() || !paragraphs.same(&b.paragraphs) {
            changed.push(index);
        }
    }
    Some(changed)
}

impl DocumentCore {
    /// Puts `target` in the place of the document, and makes again the sections that are
    /// different. Gives `target` back if this needs the full work.
    pub(super) fn restore_changed_sections(
        &mut self,
        mut target: Document,
        reflowed: &TableReflowSnapshot,
    ) -> Result<(), Document> {
        let profile = self.effective_layout_profile();
        if self.viewport_layout.is_some()
            || !self.can_restore_text_sections(&[])
            || !self.edit_styles.all_pages_have(&profile)
        {
            return Err(target);
        }
        equation::document_alignment::prepare(&mut target);
        equation::declared_frame::set_generation(&mut target, self.hangul2024_compat);
        if !same_outside_of_text(&self.document, &target) {
            return Err(target);
        }
        let Some(mut changed) = changed_sections(&self.document, &target) else {
            return Err(target);
        };
        let reflowed_now = self.text_reflowed_table_paths_for_snapshot();
        for (a, b) in [(&reflowed_now, reflowed), (reflowed, &reflowed_now)] {
            changed.extend(
                a.iter()
                    .filter(|(path, shift)| b.get(path) != Some(shift))
                    .map(|(path, _)| path.section_index),
            );
        }
        changed.sort_unstable();
        changed.dedup();

        let current = std::mem::replace(&mut self.document, target);
        if self.effective_layout_profile() != profile || !self.take_added_or_removed_styles() {
            return Err(std::mem::replace(&mut self.document, current));
        }
        self.restore_text_reflowed_tables_from_snapshot(reflowed);
        self.rebuild_restored_text_sections(&changed);
        Ok(())
    }

    /// `recompose_section` for a section from a snapshot. This is not an edit: the section already
    /// has the mark that tells if its saved layout is still valid.
    pub(super) fn recompose_restored_section(&mut self, section: usize) {
        let mark = |document: &Document| {
            let seal = document.sections.get(section)?.raw_provenance.as_ref()?;
            Some(seal.positions_kept)
        };
        let saved = mark(&self.document);
        self.recompose_section(section);
        let seal = (self.document.sections.get_mut(section))
            .and_then(|section| section.raw_provenance.as_mut());
        if let (Some(saved), Some(seal)) = (saved, seal) {
            seal.positions_kept = saved;
        }
    }

    /// Takes the styles of the document as it is now. False: a style number that was in use has
    /// another meaning.
    fn take_added_or_removed_styles(&mut self) -> bool {
        let mut styles = self.resolve_render_styles();
        if !self.metrics_are_current() {
            return false;
        }
        styles.supplemental_metrics = self.styles.supplemental_metrics.clone();
        if !styles.extends(&self.styles) && !self.styles.extends(&styles) {
            return false;
        }
        self.take_styles_with_measures(styles);
        true
    }
}
