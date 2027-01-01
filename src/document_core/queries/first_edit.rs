//! The slow part of the first edit in a section, done before that edit.
//!
//! The first layout of a document keeps no points to start again from, so that a file opens fast. And an edit in a
//! table can turn off the rules for the saved layout, so that each table needs a new measurement. Without this file,
//! the first letter that moves a line in a long document waits for all of this.
//!
//! The steps change no page. They only fill what `SectionRestarts` and `KeptMeasures` keep, and each layout can also
//! do without that.
use super::section_edits::Change;
use crate::document_core::DocumentCore;
use crate::model::provenance::{LayoutCompatibilityProfile, SourceFormat};
use crate::renderer::height_measurer::MeasuredSection;
use crate::renderer::layout::KeptMeasuresPass;
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::pagination::EndnoteDeferral;
use crate::storage::Unbounded;
use std::collections::HashSet;

impl DocumentCore {
    /// Does one step of the work that the next edit of the section needs. Call it while the person does not type.
    /// `in_object` says that the edit is in a table or a box. True: there is one more step.
    pub fn prepare_first_edit(&mut self, section: usize, in_object: bool) -> bool {
        if !self.can_prepare_edit_of(section) {
            return false;
        }
        // No export can use this layout after an edit, and its many small parts take time to free.
        if self.has_kept_layout() {
            self.forget_kept_layout();
            return true;
        }
        let needs_points = self.render_normalization.restarts.need_points(section);
        if needs_points && self.prepare_copy(section) {
            return true;
        }
        let now = self.section_layout_profile(section);
        let next = self.profile_after_edit(section, in_object);
        if next == now {
            if needs_points {
                self.prepare_points(section, now);
            }
            return false;
        }
        let kept = &self.render_normalization.kept_measures;
        let (pass, step) = kept.prepare_edit(section);
        if step > 1 {
            return false;
        }
        // The second step finds the measurements of the first one.
        let measured = self.measure_for(section, next, &pass);
        if step == 1 {
            // A layout asks for more than the heights of the tables.
            self.with_layout_input(section, next, &measured, pass, |engine, input, _| {
                let Ok(_) = engine.run_layout_input_with_storage(
                    input,
                    EndnoteDeferral::Suppress,
                    &Unbounded,
                );
            });
        }
        step == 0
    }

    fn can_prepare_edit_of(&self, section: usize) -> bool {
        let Some(content) = self.document.sections.get(section) else {
            return false;
        };
        let known = self.render_normalization.edits.get(section);
        let copy_is_current = (self.render_normalization.sections.get(section))
            .and_then(Option::as_ref)
            .is_none_or(|copy| {
                copy.source_revision == self.render_normalization.section_revisions[section]
            });
        !self.batch_mode
            && !self.first_layout_waits()
            && self.pages_are_current()
            && copy_is_current
            && known.is_some_and(|known| {
                !known.measure_all && known.change.is_some_and(|change| change.is_nothing())
            })
            && !self.sections_to_fit().contains(&section)
            && !crate::parser::tracked_viewtext::section_body_fully_hidden(
                content,
                &self.document.doc_info,
            )
    }

    /// The rules for the layout after an edit. See `Document::layout_profile`.
    fn profile_after_edit(&self, section: usize, in_object: bool) -> LayoutCompatibilityProfile {
        let now = self.section_layout_profile(section);
        let leaves_saved_rules = in_object
            && self.document.provenance.format == SourceFormat::Hwp5
            && self.document.sections[section].raw_provenance.is_some();
        now.with_session_edited(now.session_edited() || leaves_saved_rules)
    }

    /// The next edit normalizes only the paragraphs near it, if the facts about the copy are known. A document that
    /// was only opened does not have them. False: they are known.
    fn prepare_copy(&mut self, section: usize) -> bool {
        if self
            .render_normalization
            .edits
            .copy_facts(section)
            .is_some()
        {
            return false;
        }
        // Only a section with a new revision gets facts, as after an edit.
        self.invalidate_render_normalization_section(section);
        let unchanged = self.dirty_paragraphs.get(section).cloned();
        let Ok(()) = self.compute_render_normalized_range_with_storage(None, &Unbounded);
        // The new copy has the contents of the old one, so the pages and the measurements stay. What the engine
        // knows by the address of a paragraph does not.
        if let Some(unchanged) = unchanged {
            self.dirty_paragraphs[section] = unchanged;
        }
        self.render_normalization.edits.known(section).change = Some(Change::NOTHING);
        self.clear_page_tree_storage();
        self.layout_engine.clear_layout_caches();
        self.render_normalization
            .edits
            .copy_facts(section)
            .is_some()
    }

    fn prepare_points(&mut self, section: usize, profile: LayoutCompatibilityProfile) {
        let pass =
            (self.render_normalization.kept_measures).same_pass(section, profile.session_edited());
        let mut restarts = std::mem::take(&mut self.render_normalization.restarts);
        let measured = &self.measured_sections[section];
        // The notes at the end of the section come after the last point.
        self.with_layout_input(
            section,
            profile,
            measured,
            pass,
            |engine, input, projected| {
                let Ok(()) = restarts.prepare(engine, input, projected, &Unbounded);
            },
        );
        self.render_normalization.restarts = restarts;
    }

    fn measure_for(
        &self,
        section: usize,
        profile: LayoutCompatibilityProfile,
        pass: &KeptMeasuresPass,
    ) -> MeasuredSection {
        let content = &self.document.sections[section];
        let _tabs =
            (self.styles).section_tab_scope(content.section_def.default_tab_spacing, self.dpi);
        let (paragraphs, composed, _) = self.section_layout_source(section);
        let columns = Self::find_initial_column_def(paragraphs);
        let layout =
            PageLayoutInfo::from_page_def(&content.section_def.page_def, &columns, self.dpi);
        let width = (layout.column_areas.first()).map_or(layout.body_area.width, |area| area.width);
        let mut measurer = self.height_measurer(self.effective_layout_profile());
        measurer.set_session_edited(profile.session_edited());
        measurer.set_section_column_spacing_hu(i32::from(content.section_def.column_spacing));
        measurer.keep_measures_in(pass);
        measurer.measure_section(paragraphs, composed, &self.styles, Some(width))
    }

    fn with_layout_input(
        &self,
        section: usize,
        profile: LayoutCompatibilityProfile,
        measured: &MeasuredSection,
        pass: KeptMeasuresPass,
        layout: impl FnOnce(
            &crate::renderer::typeset::TypesetEngine,
            &crate::renderer::typeset::SectionLayoutInput<'_>,
            bool,
        ),
    ) {
        let content = &self.document.sections[section];
        let _tabs =
            (self.styles).section_tab_scope(content.section_def.default_tab_spacing, self.dpi);
        let (paragraphs, composed, projected) = self.section_layout_source(section);
        let columns = Self::find_initial_column_def(paragraphs);
        let no_breaks = HashSet::new();
        let input = Self::section_layout_input(
            &self.document,
            &self.styles,
            section,
            (paragraphs, composed),
            &measured.tables,
            &columns,
            profile,
            &no_breaks,
        );
        layout(
            &self.section_layout_engine(section, pass),
            &input,
            projected,
        );
    }
}

impl Change {
    fn is_nothing(&self) -> bool {
        self.first == usize::MAX && self.end == 0
    }
}
