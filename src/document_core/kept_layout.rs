//! The layout with the widths of the browser and the layout with the engine's own widths, side by side.
//!
//! An export needs the second one and the screen needs the first one. The layout that is not in use is kept until the
//! document changes, so that a change from one to the other is an exchange, not a new layout.
//!
//! It is kept without drawn pages, because these need much more memory than the layout.

use super::queries::section_edits::SectionEdits;
use super::queries::section_restart::SectionRestarts;
use super::{DocumentCore, PageGenerations, RenderNormalizedSection};
use crate::renderer::composer::ComposedParagraph;
use crate::renderer::height_measurer::{MeasuredSection, MeasuredTable};
use crate::renderer::layout::KeptMeasures;
use crate::renderer::pagination::PaginationResult;
use crate::renderer::render_normalization::{RenderNormalizationOverlay, RenderPath};
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::supplemental_metrics::SupplementalMetricSnapshot;
use std::collections::HashMap;
use std::sync::Arc;

/// Every edit makes the drawing of at least one page invalid or gives a section a new revision.
#[derive(PartialEq)]
struct Stamp {
    pages: u64,
    document: u64,
    sections: Vec<u64>,
    file_name: String,
}

pub(crate) struct KeptLayout {
    /// The document and its settings when this layout was put aside.
    stamp: Stamp,
    styles: ResolvedStyleSet,
    /// The styles of the kept measurements, if they are not `styles`.
    measured_with: Option<ResolvedStyleSet>,
    composed: Vec<Vec<ComposedParagraph>>,
    pagination: Vec<PaginationResult>,
    measured_tables: Vec<Vec<MeasuredTable>>,
    measured_sections: Vec<MeasuredSection>,
    para_column_map: Vec<Vec<u16>>,
    normalized: Vec<Option<RenderNormalizedSection>>,
    normalized_revisions: Vec<u64>,
    path_revisions: HashMap<RenderPath, u64>,
    overlay: Arc<RenderNormalizationOverlay>,
    kept_measures: KeptMeasures,
    /// Where the next layout of each section can start. It has pages of this layout.
    edits: SectionEdits,
    restarts: SectionRestarts,
    /// The numbers of page fields in body text: section, paragraph, position and text.
    field_values: Vec<(usize, usize, Vec<(usize, String)>)>,
    /// The drawings of the screen stay valid when its layout comes back.
    page_generations: PageGenerations,
}

impl KeptLayout {
    fn widths(&self) -> Option<&Arc<SupplementalMetricSnapshot>> {
        self.styles.supplemental_metrics.as_ref()
    }
}

impl DocumentCore {
    fn layout_stamp(&self) -> Stamp {
        Stamp {
            pages: self.page_generations.borrow().sequence,
            document: self.render_normalization.document_epoch,
            sections: self.render_normalization.section_revisions.clone(),
            file_name: self.file_name.clone(),
        }
    }

    /// False: a part of the layout is not ready, or an edit waits for its layout.
    fn has_settled_layout(&self) -> bool {
        self.viewport_layout.is_none()
            && self.deferred_pagination_descriptor.is_none()
            && self.pending_pagination_job.is_none()
            && !self.pending_cell_format_vpos
            && self.body_page_field_error.is_none()
            && self.pagination.len() == self.document.sections.len()
            && self.dirty_sections.iter().all(|dirty| !dirty)
            && (self.dirty_paragraphs.iter().flatten().flatten()).all(|dirty| !dirty)
    }

    /// Call it after the session of the browser widths was turned on or off.
    pub(super) fn change_layout_widths(&mut self) {
        let settled = self.has_settled_layout();
        let widths = (self.canvas_metrics.as_ref()).and_then(|session| session.active_snapshot());
        if self.first_layout_waits() {
            // `finish_opening` prepares the rest with these widths.
            self.styles.supplemental_metrics = widths;
            return;
        }
        let ready = self.kept_layout.take().filter(|kept| {
            settled
                && kept.stamp == self.layout_stamp()
                && match (kept.widths(), &widths) {
                    (Some(before), Some(now)) => Arc::ptr_eq(before, now),
                    (None, None) => true,
                    _ => false,
                }
        });
        let before = settled.then(|| self.put_layout_aside());
        match ready {
            Some(kept) => self.take_layout_back(*kept),
            None => self.rebuild_derived_state(),
        }
        self.kept_layout = before.map(|mut kept| {
            kept.stamp = self.layout_stamp();
            Box::new(kept)
        });
    }

    /// Gives the memory of the layout that is not in use back. The next change of the widths does a full layout.
    pub fn forget_kept_layout(&mut self) {
        self.kept_layout = None;
    }

    pub fn has_kept_layout(&self) -> bool {
        self.kept_layout.is_some()
    }

    fn put_layout_aside(&mut self) -> KeptLayout {
        let field_values = (self.document.sections.iter().enumerate())
            .flat_map(|(section, content)| {
                (content.paragraphs.iter().enumerate())
                    .filter(|(_, para)| !para.layout_field_values.is_empty())
                    .map(move |(index, para)| (section, index, para.layout_field_values.clone()))
            })
            .collect();
        let page_generations = self.page_generations.borrow().clone();
        let stamp = self.layout_stamp();
        let normalization = &mut self.render_normalization;
        KeptLayout {
            stamp,
            styles: std::mem::take(&mut self.styles),
            measured_with: self.edit_styles.take_measured_with(),
            composed: std::mem::take(&mut self.composed),
            pagination: std::mem::take(&mut self.pagination),
            measured_tables: std::mem::take(&mut self.measured_tables),
            measured_sections: std::mem::take(&mut self.measured_sections),
            para_column_map: std::mem::take(&mut self.para_column_map),
            normalized: std::mem::take(&mut normalization.sections),
            normalized_revisions: normalization.section_revisions.clone(),
            path_revisions: std::mem::take(&mut normalization.path_revisions),
            overlay: std::mem::take(&mut normalization.overlay),
            kept_measures: std::mem::take(&mut normalization.kept_measures),
            edits: std::mem::take(&mut normalization.edits),
            restarts: std::mem::take(&mut normalization.restarts),
            field_values,
            page_generations,
        }
    }

    fn take_layout_back(&mut self, kept: KeptLayout) {
        let KeptLayout {
            stamp: _,
            styles,
            measured_with,
            composed,
            pagination,
            measured_tables,
            measured_sections,
            para_column_map,
            normalized,
            normalized_revisions,
            path_revisions,
            overlay,
            kept_measures,
            edits,
            restarts,
            field_values,
            page_generations,
        } = kept;
        self.invalidate_page_tree_cache();
        self.overflow_links_cache.borrow_mut().clear();
        self.styles = styles;
        self.edit_styles.put_measured_with(measured_with);
        self.composed = composed;
        self.pagination = pagination;
        self.measured_tables = measured_tables;
        self.measured_sections = measured_sections;
        self.para_column_map = para_column_map;
        self.layout_engine
            .set_render_normalization_overlay(overlay.clone());
        let normalization = &mut self.render_normalization;
        normalization.sections = normalized;
        normalization.section_revisions = normalized_revisions;
        normalization.path_revisions = path_revisions;
        normalization.overlay = overlay;
        normalization.kept_measures = kept_measures;
        normalization.edits = edits;
        normalization.restarts = restarts;

        // The layout writes these into the paragraphs.
        for section in &mut self.document.sections {
            for para in &mut section.paragraphs {
                para.layout_field_values.clear();
            }
        }
        for (section, para, values) in field_values {
            self.document.sections[section].paragraphs[para].layout_field_values = values;
        }
        crate::renderer::layout::assign_numbering_markers(
            &mut self.document.sections,
            &self.styles,
        );

        // A number is never used again, also not for the pages of the other layout.
        let mut generations = self.page_generations.borrow_mut();
        generations.baseline = page_generations.baseline;
        generations.changed = page_generations.changed;
    }
}
