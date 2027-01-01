//! Undo and redo make again only what the snapshot changes.
//!
//! The caller does not tell what is different. A comparison of the snapshot with the document
//! finds it, because a wrong answer gives wrong pages.

use crate::document_core::shared_snapshot::{Like, SharedDocument, SharedParagraph};
use crate::document_core::table_reflow_owners::TableReflowSnapshot;
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::document::{DocInfo, Document};
use crate::model::identity::walk::{walk_ref, RefNode};
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::same::Same;
use crate::renderer::equation;
use std::ops::Range;

/// True if one table is the start of the other. A number that is in both tables then means the
/// same. An edit adds its new entries at the end.
fn one_starts_with_other<T: Same>(a: &[T], b: &[T]) -> bool {
    let length = a.len().min(b.len());
    a[..length].same(&b[..length])
}

/// True if the document is different from the snapshot only in ways that `SectionChange` or the
/// resolved styles tell. A document is taken apart without `..`, so that a new field needs a decision.
fn same_outside_of_text(target: &SharedDocument, now: &Document) -> bool {
    let Document {
        header,
        doc_properties,
        doc_info: _,
        sections: _,
        preview: _,
        bin_data_content: _,
        extra_streams,
        hwpx_aux_entries,
        is_hwp3_variant,
        is_hwpx_variant,
        provenance,
        memo_parents,
    } = &*target.rest;
    let mut properties = doc_properties.clone();
    // Each edit changes the saved caret, and pages do not show it.
    properties.raw_data.clone_from(&now.doc_properties.raw_data);
    properties.caret_list_id = now.doc_properties.caret_list_id;
    properties.caret_para_id = now.doc_properties.caret_para_id;
    properties.caret_char_pos = now.doc_properties.caret_char_pos;
    header.same(&now.header)
        && properties.same(&now.doc_properties)
        && same_info_outside_of_added_styles(&target.doc_info, &now.doc_info)
        && target.bin_data.len() == now.bin_data_content.len()
        && (target.bin_data.iter().zip(&now.bin_data_content)).all(|(then, now)| (**then).same(now))
        && extra_streams.same(&now.extra_streams)
        && hwpx_aux_entries.same(&now.hwpx_aux_entries)
        && is_hwp3_variant.same(&now.is_hwp3_variant)
        && is_hwpx_variant.same(&now.is_hwpx_variant)
        && provenance.same(&now.provenance)
        && memo_parents.same(&now.memo_parents)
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

/// The paragraphs of one section that are different in a snapshot.
struct SectionChange {
    section: usize,
    /// Places in the document, and the places of the snapshot whose paragraphs go there. They are
    /// in order and do not touch.
    replaced: Vec<(Range<usize>, Range<usize>)>,
    /// Places in the document and in the snapshot of paragraphs with only other line positions.
    moved: Vec<(usize, usize)>,
    /// The composition of these paragraphs of the snapshot also changes.
    other_lines: Vec<usize>,
    /// Make all of the section again.
    whole: bool,
}

impl SectionChange {
    /// If both have the same number of paragraphs, each place is compared. If not, the paragraphs
    /// between the equal start and the equal end are different, and some single ones in the end.
    fn find(section: usize, now: &[Paragraph], then: &[SharedParagraph]) -> Self {
        let mut replaced: Vec<(Range<usize>, Range<usize>)> = Vec::new();
        let (mut moved, mut other_lines) = (Vec::new(), Vec::new());
        let mut same = |a: usize, b: usize| {
            let like = then[b].compare(&now[a]);
            if like == Like::Moved {
                moved.push((a, b));
                if !same_composition(&now[a].line_segs, then[b].lines()) {
                    other_lines.push(b);
                }
            }
            like != Like::Other
        };
        if now.len() == then.len() {
            for index in 0..now.len() {
                if same(index, index) {
                    continue;
                }
                push_place(&mut replaced, index, index);
            }
        } else {
            let common = now.len().min(then.len());
            let start = (0..common).find(|&index| !same(index, index));
            let start = start.unwrap_or(common);
            // Behind the changed place, a new number can change single paragraphs, for example a caption.
            let (mut end, mut single) = (0, Vec::new());
            for index in 0..common - start {
                if same(now.len() - 1 - index, then.len() - 1 - index) {
                    single.extend(end..index);
                    end = index + 1;
                } else if index - end == MAX_CHANGED_IN_A_ROW {
                    break;
                }
            }
            replaced.push((start..now.len() - end, start..then.len() - end));
            for index in single.into_iter().rev() {
                let (a, b) = (now.len() - 1 - index, then.len() - 1 - index);
                push_place(&mut replaced, a, b);
            }
        }
        Self {
            section,
            replaced,
            moved,
            other_lines,
            whole: false,
        }
    }

    fn is_empty(&self) -> bool {
        self.replaced.is_empty() && self.moved.is_empty()
    }

    /// The snapshot replaces the paragraph that is at this place after the undo.
    fn replaces(&self, paragraph: usize) -> bool {
        (self.replaced.iter()).any(|(_, then)| then.contains(&paragraph))
    }

    fn write_into(&self, paragraphs: &mut Vec<Paragraph>, then: &[SharedParagraph]) {
        for &(place, from) in &self.moved {
            then[from].write_flow(&mut paragraphs[place]);
        }
        for (place, from) in self.replaced.iter().rev() {
            let new = then[from.clone()].iter().map(SharedParagraph::to_paragraph);
            paragraphs.splice(place.clone(), new);
        }
    }
}

/// More different paragraphs than these, one after the other, are the place of the edit.
const MAX_CHANGED_IN_A_ROW: usize = 4;

/// Adds one paragraph behind the last place.
fn push_place(replaced: &mut Vec<(Range<usize>, Range<usize>)>, now: usize, then: usize) {
    match replaced.last_mut() {
        Some((a, b)) if a.end == now && b.end == then => (a.end, b.end) = (now + 1, then + 1),
        _ => replaced.push((now..now + 1, then..then + 1)),
    }
}

/// The composition compares the positions of the lines with each other and with zero.
fn same_composition(a: &[LineSeg], b: &[LineSeg]) -> bool {
    let shift =
        |(a, b): (&LineSeg, &LineSeg)| i64::from(a.vertical_pos) - i64::from(b.vertical_pos);
    let first = a.first().zip(b.first()).map(shift);
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            let moved = LineSeg {
                vertical_pos: b.vertical_pos,
                ..a.clone()
            };
            moved.same(b)
                && Some(shift((a, b))) == first
                && a.vertical_pos.signum() == b.vertical_pos.signum()
        })
}

fn has_equation(paragraphs: &[Paragraph]) -> bool {
    let mut found = false;
    let Ok(()) = walk_ref(paragraphs, &crate::storage::Unbounded, |node| {
        found |= matches!(node, RefNode::Control(Control::Equation(_)));
        Ok(())
    });
    found
}

impl DocumentCore {
    /// Makes the document equal to the snapshot, and makes again only the paragraphs that are
    /// different. False: this needs the full work. The document can then have parts of both.
    pub(super) fn restore_changed_paragraphs(
        &mut self,
        target: &SharedDocument,
        reflowed: &TableReflowSnapshot,
    ) -> bool {
        let sections = &self.document.sections;
        if self.viewport_layout.is_some()
            || !self.can_restore_text_sections(&[])
            || target.sections.len() != sections.len()
            || !(target.sections.iter().zip(sections)).all(|(then, now)| {
                then.rest.section_def.same(&now.section_def)
                    && then.rest.trailing_lists.same(&now.trailing_lists)
            })
            || !same_outside_of_text(target, &self.document)
        {
            return false;
        }
        let mut changes: Vec<SectionChange> = (sections.iter().zip(&target.sections).enumerate())
            .map(|(index, (now, then))| {
                SectionChange::find(index, &now.paragraphs, &then.paragraphs)
            })
            .collect();
        let mut equations = false;
        for (change, section) in changes.iter_mut().zip(&mut self.document.sections) {
            let paragraphs = &mut section.paragraphs;
            change.whole = self.composed[change.section].len() != paragraphs.len();
            equations |=
                (change.replaced.iter()).any(|(now, _)| has_equation(&paragraphs[now.clone()]));
            change.write_into(paragraphs, &target.sections[change.section].paragraphs);
            equations |=
                (change.replaced.iter()).any(|(_, then)| has_equation(&paragraphs[then.clone()]));
        }
        target.write_without_paragraphs(&mut self.document);
        if equations {
            // One equation can change how the others in the document look.
            let looks = equation::document_alignment::prepare(&mut self.document);
            let frames = equation::declared_frame::set_generation(
                &mut self.document,
                self.hangul2024_compat,
            );
            for section in looks.into_iter().chain(frames) {
                changes[section].whole = true;
            }
        }
        if !self.take_added_or_removed_styles() {
            return false;
        }
        let reflowed_now = self.text_reflowed_table_paths_for_snapshot();
        for (a, b) in [(&reflowed_now, reflowed), (reflowed, &reflowed_now)] {
            for path in
                (a.iter()).filter_map(|(path, shift)| (b.get(path) != Some(shift)).then_some(path))
            {
                let change = &mut changes[path.section_index];
                change.whole |= !change.replaces(path.parent_paragraph_index);
            }
        }
        self.restore_text_reflowed_tables_from_snapshot(reflowed);

        self.pending_cell_format_vpos = false;
        for change in &changes {
            self.compose_restored_section(change);
        }
        self.invalidate_page_tree_cache();
        self.overflow_links_cache.borrow_mut().clear();
        self.restores_snapshot = true;
        self.paginate();
        self.restores_snapshot = false;
        self.forget_loaded_frame_text_balance();
        true
    }

    fn compose_restored_section(&mut self, change: &SectionChange) {
        let section = change.section;
        if change.whole {
            self.recompose_restored_section(section);
            return;
        }
        let other_rules = !self.pages_have_profile_of_section(section);
        if change.is_empty() && !other_rules {
            return;
        }
        for (now, then) in change.replaced.iter().rev() {
            self.replace_composed_paragraphs(section, now.clone(), then.clone());
        }
        for &paragraph in &change.other_lines {
            self.compose_edited_paragraph(section, paragraph);
            self.mark_paragraph_dirty(section, paragraph);
        }
        self.mark_restored_section(section, other_rules);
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
        if !self.metrics_are_current() {
            return false;
        }
        let kept = self.edit_styles();
        let (more, less) = (
            kept.extends_tables_of(&self.styles),
            self.styles.extends_tables_of(&kept),
        );
        if !(more && less) {
            let mut styles = kept.unshared();
            styles.supplemental_metrics = self.styles.supplemental_metrics.clone();
            if !more && !less {
                return false;
            }
            self.take_styles_with_measures(styles);
        }
        true
    }
}
