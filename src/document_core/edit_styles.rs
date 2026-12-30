//! The resolved styles that edits use before the next page layout.
//!
//! To resolve the styles, the engine reads all style tables and, for some documents, the text
//! of all tables. A command for many paragraphs needs this only once. A batch of formats needs
//! it only after a change of the style tables.

use super::DocumentCore;
use crate::model::document::{HwpVersion, RawRecord};
use crate::model::event::DocumentEvent;
use crate::model::provenance::{LayoutCompatibilityProfile, SourceProvenance};
use crate::model::same::Same;
use crate::model::style::{
    BorderFill, Bullet, CharShape, Font, HeadType, Numbering, ParaShape, Style, TabDef,
};
use crate::renderer::native_pua_fonts::NativePuaFonts;
use crate::renderer::style_resolver::{space_of_text, ResolvedStyleSet};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct EditStyles {
    /// A command runs that uses the same styles for all of its paragraphs.
    once: bool,
    /// The styles that this command resolved for its first paragraph.
    held: Option<Arc<ResolvedStyleSet>>,
    batch: Option<BatchStyles>,
    /// The batch left out a call of `rebuild_resolved_styles`.
    rebuild_left_out: bool,
    /// The kept measurements were made with these styles. `None`: with the current styles. An
    /// undo that removes a style makes this set longer than the current one.
    measured_with: Option<ResolvedStyleSet>,
    /// All pages were last laid out with this profile. `None`: with more than one.
    profile_of_pages: Option<LayoutCompatibilityProfile>,
}

/// What a layout and its kept measurements were made with. It goes with a layout that is put aside.
#[derive(Default)]
pub(crate) struct MadeWith {
    measured_with: Option<ResolvedStyleSet>,
    profile_of_pages: Option<LayoutCompatibilityProfile>,
}

struct BatchStyles {
    source: StyleSource,
    styles: Arc<ResolvedStyleSet>,
    /// `DocumentCore::styles` has these styles, and the paragraph numbers are correct for the
    /// document as it was at this length of the event log.
    applied: Option<usize>,
}

impl EditStyles {
    pub(crate) fn forget(&mut self) {
        self.held = None;
        self.batch = None;
        self.rebuild_left_out = false;
    }

    pub(crate) fn take_rebuild_left_out(&mut self) -> bool {
        std::mem::take(&mut self.rebuild_left_out)
    }

    pub(crate) fn take_made_with(&mut self) -> MadeWith {
        MadeWith {
            measured_with: self.measured_with.take(),
            profile_of_pages: self.profile_of_pages.take(),
        }
    }

    pub(crate) fn put_made_with(&mut self, made_with: MadeWith) {
        self.measured_with = made_with.measured_with;
        self.profile_of_pages = made_with.profile_of_pages;
    }

    pub(crate) fn all_pages_have(&self, profile: &LayoutCompatibilityProfile) -> bool {
        self.profile_of_pages.as_ref() == Some(profile)
    }

    /// `all`: this layout uses no page and no measurement from before.
    pub(crate) fn pages_get(&mut self, profile: LayoutCompatibilityProfile, all: bool) {
        if all {
            self.profile_of_pages = Some(profile);
        } else if self.profile_of_pages.as_ref() != Some(&profile) {
            self.profile_of_pages = None;
        }
    }
}

/// All that `DocumentCore::resolve_render_styles` reads. Commands change the style tables in
/// many places and also in place, so a batch compares all of it. The font environment is not
/// here, because it cannot change during a batch.
struct StyleSource {
    dpi: f64,
    profile: LayoutCompatibilityProfile,
    provenance: SourceProvenance,
    version: HwpVersion,
    native_pua_fonts: Arc<NativePuaFonts>,
    font_faces: Vec<Vec<Font>>,
    border_fills: Vec<BorderFill>,
    char_shapes: Vec<CharShape>,
    tab_defs: Vec<TabDef>,
    numberings: Vec<Numbering>,
    bullets: Vec<Bullet>,
    para_shapes: Vec<ParaShape>,
    styles: Vec<Style>,
    extra_records: Vec<RawRecord>,
    /// The space width of these letter shapes follows the text of the document.
    space_styles: Vec<u32>,
    only_in_body: Vec<u32>,
}

impl StyleSource {
    fn of(core: &DocumentCore, resolved: &ResolvedStyleSet) -> Self {
        let document = &core.document;
        let info = &document.doc_info;
        let space_styles = resolved.space_styles_of_text.clone();
        Self {
            dpi: core.dpi,
            profile: core.effective_layout_profile(),
            provenance: document.provenance.clone(),
            version: document.header.version.clone(),
            native_pua_fonts: Arc::clone(&core.native_pua_fonts),
            font_faces: info.font_faces.clone(),
            border_fills: info.border_fills.clone(),
            char_shapes: info.char_shapes.clone(),
            tab_defs: info.tab_defs.clone(),
            numberings: info.numberings.clone(),
            bullets: info.bullets.clone(),
            para_shapes: info.para_shapes.clone(),
            styles: info.styles.clone(),
            extra_records: info.extra_records.clone(),
            only_in_body: space_of_text::only_in_body(document, &space_styles),
            space_styles,
        }
    }

    fn is_current(&self, core: &DocumentCore) -> bool {
        let document = &core.document;
        let info = &document.doc_info;
        self.dpi.same(&core.dpi)
            && self.char_shapes.len() == info.char_shapes.len()
            && self.para_shapes.len() == info.para_shapes.len()
            && self.border_fills.len() == info.border_fills.len()
            && self.profile == core.effective_layout_profile()
            && self.provenance.same(&document.provenance)
            && self.version.same(&document.header.version)
            && Arc::ptr_eq(&self.native_pua_fonts, &core.native_pua_fonts)
            && self.font_faces.same(&info.font_faces)
            && self.border_fills.same(&info.border_fills)
            && self.char_shapes.same(&info.char_shapes)
            && self.tab_defs.same(&info.tab_defs)
            && self.numberings.same(&info.numberings)
            && self.bullets.same(&info.bullets)
            && self.para_shapes.same(&info.para_shapes)
            && self.styles.same(&info.styles)
            && self.extra_records.same(&info.extra_records)
            && self.only_in_body == space_of_text::only_in_body(document, &self.space_styles)
    }
}

impl DocumentCore {
    /// False: the measurements of the browser changed after the engine resolved the styles.
    pub(crate) fn metrics_are_current(&self) -> bool {
        let metrics = self
            .canvas_metrics
            .as_ref()
            .and_then(super::canvas_metrics::CanvasMetricSession::active_snapshot);
        match (&metrics, &self.styles.supplemental_metrics) {
            (None, None) => true,
            (Some(new), Some(old)) => Arc::ptr_eq(new, old),
            _ => false,
        }
    }

    /// Takes new styles and keeps the measurements for which each style number means the same.
    pub(crate) fn take_styles_with_measures(&mut self, mut styles: ResolvedStyleSet) {
        let measured_with = self.edit_styles.measured_with.take();
        let made_with = measured_with.as_ref().unwrap_or(&self.styles);
        let longer = styles.extends(made_with);
        if !longer && !made_with.extends(&styles) {
            self.forget_kept_measures();
            self.styles = styles;
            return;
        }
        std::mem::swap(&mut styles.line_widths, &mut self.styles.line_widths);
        std::mem::swap(
            &mut styles.kept_paragraphs,
            &mut self.styles.kept_paragraphs,
        );
        let before = std::mem::replace(&mut self.styles, styles);
        if !longer {
            self.edit_styles.measured_with = Some(measured_with.unwrap_or(before));
        }
    }

    /// Forget the styles of the measurements together with the measurements.
    pub(crate) fn measures_have_current_styles(&mut self) {
        self.edit_styles.measured_with = None;
    }

    /// The styles for a new line layout of a paragraph.
    pub(crate) fn edit_styles(&mut self) -> Arc<ResolvedStyleSet> {
        if let Some(held) = &self.edit_styles.held {
            return Arc::clone(held);
        }
        let styles = if self.batch_mode {
            self.batch_styles()
        } else {
            Arc::new(self.resolve_render_styles())
        };
        if self.edit_styles.once {
            self.edit_styles.held = Some(Arc::clone(&styles));
        }
        styles
    }

    fn batch_styles(&mut self) -> Arc<ResolvedStyleSet> {
        if let Some(batch) = &self.edit_styles.batch {
            if batch.source.is_current(self) {
                return Arc::clone(&batch.styles);
            }
        }
        let styles = Arc::new(self.resolve_render_styles());
        self.edit_styles.batch = Some(BatchStyles {
            source: StyleSource::of(self, &styles),
            styles: Arc::clone(&styles),
            applied: None,
        });
        styles
    }

    /// Runs `edit` for many paragraphs with styles that the engine resolves once.
    ///
    /// `edit` must not change a style, a font or the text of a paragraph. It only finds the
    /// lines and their positions again.
    pub(crate) fn with_styles_resolved_once<T>(&mut self, edit: impl FnOnce(&mut Self) -> T) -> T {
        if self.edit_styles.once {
            return edit(self);
        }
        self.edit_styles.once = true;
        self.edit_styles.held = None;
        let result = edit(self);
        self.edit_styles.once = false;
        self.edit_styles.held = None;
        result
    }

    /// Makes `styles` and the paragraph numbers correct after a format in a batch.
    ///
    /// `shapes` has the paragraph shapes before and after the format. It is empty for a format
    /// of letters, and `None` if the caller does not know. The numbers change only if one of
    /// the shapes has a number.
    pub(crate) fn refresh_styles_in_batch(&mut self, shapes: Option<&[u16]>) {
        let resolved = self.batch_styles();
        let events = self.event_log.len();
        let applied = self
            .edit_styles
            .batch
            .as_ref()
            .and_then(|batch| batch.applied);
        let Some(numbered) = applied else {
            let batch = self.edit_styles.batch.take();
            let mut styles = (*resolved).clone();
            // A copy must not share the tab width that a layout sets for one section.
            styles.section_tab_width_bits = Arc::new(
                resolved
                    .section_tab_width_bits
                    .load(std::sync::atomic::Ordering::Relaxed)
                    .into(),
            );
            self.rebuild_resolved_styles_from(styles);
            self.edit_styles.batch = batch.map(|batch| BatchStyles {
                applied: Some(events),
                ..batch
            });
            return;
        };
        self.edit_styles.rebuild_left_out = true;
        let only_formats = self.event_log.get(numbered..).is_some_and(|events| {
            events.iter().all(|event| {
                matches!(
                    event,
                    DocumentEvent::CharFormatChanged { .. }
                        | DocumentEvent::ParaFormatChanged { .. }
                )
            })
        });
        let para_shapes = &self.document.doc_info.para_shapes;
        let no_number = shapes.is_some_and(|shapes| {
            shapes.iter().all(|&id| {
                para_shapes
                    .get(usize::from(id))
                    .is_some_and(|shape| shape.head_type == HeadType::None)
            })
        });
        if only_formats && no_number {
            return;
        }
        self.render_normalization.sections.fill_with(|| None);
        self.render_normalization.edits.forget_missing_copies();
        crate::renderer::layout::assign_numbering_markers(
            &mut self.document.sections,
            &self.styles,
        );
        if let Some(batch) = &mut self.edit_styles.batch {
            batch.applied = Some(events);
        }
    }
}
