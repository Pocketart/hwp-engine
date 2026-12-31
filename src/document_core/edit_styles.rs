//! The resolved styles that edits use before the next page layout.
//!
//! To resolve the styles, the engine reads all style tables and, for some documents, the text
//! of all tables. A command for many paragraphs needs this only once. An edit needs it only after
//! a change of the style tables.

use super::DocumentCore;
use crate::model::document::{DocInfo, Document, FileHeader};
use crate::model::event::DocumentEvent;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::same::Same;
use crate::model::style::HeadType;
use crate::renderer::native_pua_fonts::NativePuaFonts;
use crate::renderer::style_resolver::{space_of_text, NewStyles, ResolvedStyleSet};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct EditStyles {
    /// A command runs that uses the same styles for all of its paragraphs.
    once: bool,
    /// The styles that this command resolved for its first paragraph.
    held: Option<Arc<ResolvedStyleSet>>,
    kept: Option<KeptStyles>,
    /// The batch left out a call of `rebuild_resolved_styles`.
    rebuild_left_out: bool,
    /// The kept measurements were made with these styles. `None`: with the current styles. An
    /// undo that removes a style makes this set longer than the current one.
    measured_with: Option<ResolvedStyleSet>,
}

struct KeptStyles {
    source: StyleSource,
    styles: Arc<ResolvedStyleSet>,
    /// `DocumentCore::styles` has these styles, and the paragraph numbers are correct for the
    /// document as it was at this length of the event log.
    applied: Option<usize>,
}

impl EditStyles {
    pub(crate) fn forget(&mut self) {
        self.held = None;
        self.kept = None;
        self.rebuild_left_out = false;
    }

    pub(crate) fn take_rebuild_left_out(&mut self) -> bool {
        std::mem::take(&mut self.rebuild_left_out)
    }

    /// The styles of the kept measurements go with a layout that is put aside.
    pub(crate) fn take_measured_with(&mut self) -> Option<ResolvedStyleSet> {
        self.measured_with.take()
    }

    pub(crate) fn put_measured_with(&mut self, styles: Option<ResolvedStyleSet>) {
        self.measured_with = styles;
    }
}

/// All that `DocumentCore::resolve_render_styles` reads. Commands change the style tables in
/// many places and also in place, so an edit compares all of it. The font environment is not
/// here, because its change makes all styles again and forgets the kept ones.
struct StyleSource {
    dpi: f64,
    profile: LayoutCompatibilityProfile,
    native_pua_fonts: Arc<NativePuaFonts>,
    /// The header, the source and the style tables. It has no text.
    tables: Document,
    /// The space width of these letter shapes follows the text of the document.
    space_styles: Vec<u32>,
    only_in_body: Vec<u32>,
}

/// The document has all entries of the kept tables. Does it have more?
fn starts_with<T: Same>(new: &[T], old: &[T]) -> bool {
    new.len() >= old.len() && T::same_slices(&new[..old.len()], old)
}

impl StyleSource {
    fn of(core: &DocumentCore, resolved: &ResolvedStyleSet) -> Self {
        let document = &core.document;
        let info = &document.doc_info;
        let space_styles = resolved.space_styles_of_text.clone();
        Self {
            dpi: core.dpi,
            profile: core.effective_layout_profile(),
            native_pua_fonts: Arc::clone(&core.native_pua_fonts),
            tables: Document {
                provenance: document.provenance.clone(),
                header: FileHeader {
                    version: document.header.version.clone(),
                    ..Default::default()
                },
                doc_info: DocInfo {
                    font_faces: info.font_faces.clone(),
                    border_fills: info.border_fills.clone(),
                    char_shapes: info.char_shapes.clone(),
                    tab_defs: info.tab_defs.clone(),
                    numberings: info.numberings.clone(),
                    bullets: info.bullets.clone(),
                    para_shapes: info.para_shapes.clone(),
                    styles: info.styles.clone(),
                    extra_records: info.extra_records.clone(),
                    ..Default::default()
                },
                ..Default::default()
            },
            only_in_body: space_of_text::only_in_body(document, &space_styles),
            space_styles,
        }
    }

    /// False: a known entry or something else is different.
    fn is_start_of(&self, core: &DocumentCore) -> bool {
        let document = &core.document;
        let (known, info) = (&self.tables.doc_info, &document.doc_info);
        self.dpi.same(&core.dpi)
            && self.profile == core.effective_layout_profile()
            && self.tables.provenance.same(&document.provenance)
            && self.tables.header.version.same(&document.header.version)
            && Arc::ptr_eq(&self.native_pua_fonts, &core.native_pua_fonts)
            && starts_with(&info.char_shapes, &known.char_shapes)
            && starts_with(&info.para_shapes, &known.para_shapes)
            && starts_with(&info.border_fills, &known.border_fills)
            && starts_with(&info.tab_defs, &known.tab_defs)
            && known.font_faces.same(&info.font_faces)
            && known.numberings.same(&info.numberings)
            && known.bullets.same(&info.bullets)
            && known.styles.same(&info.styles)
            && known.extra_records.same(&info.extra_records)
            && self.only_in_body == space_of_text::only_in_body(document, &self.space_styles)
    }

    fn has_all_entries_of(&self, core: &DocumentCore) -> bool {
        let lengths = |info: &DocInfo| {
            [
                info.char_shapes.len(),
                info.para_shapes.len(),
                info.border_fills.len(),
                info.tab_defs.len(),
            ]
        };
        lengths(&self.tables.doc_info) == lengths(&core.document.doc_info)
    }

    /// An undo removed the last entries of the tables. Removes them here and from `styles` too.
    fn remove_last_entries(&mut self, core: &DocumentCore, styles: &mut Arc<ResolvedStyleSet>) {
        let (known, info) = (&mut self.tables.doc_info, &core.document.doc_info);
        let letters = info.char_shapes.len();
        let has_more = known.char_shapes.len() > letters
            || known.para_shapes.len() > info.para_shapes.len()
            || known.border_fills.len() > info.border_fills.len()
            || known.tab_defs.len() > info.tab_defs.len();
        // The widths of the spaces come from the text. Without one of these shapes, resolve all.
        if !has_more || self.space_styles.iter().any(|&id| id as usize >= letters) {
            return;
        }
        known.char_shapes.truncate(letters);
        known.para_shapes.truncate(info.para_shapes.len());
        known.border_fills.truncate(info.border_fills.len());
        known.tab_defs.truncate(info.tab_defs.len());
        if Arc::get_mut(styles).is_none() {
            *styles = Arc::new(styles.unshared());
        }
        if let Some(styles) = Arc::get_mut(styles) {
            styles.keep_first(letters, info.para_shapes.len(), info.border_fills.len());
        }
    }

    /// `styles` are the results for this source. Resolves what `core` has more, and adds it to this source.
    fn resolve_new_entries(
        &mut self,
        core: &DocumentCore,
        styles: &ResolvedStyleSet,
    ) -> Option<NewStyles> {
        fn add<T: Clone>(entries: &mut Vec<T>, all: &[T]) {
            entries.extend_from_slice(&all[entries.len()..]);
        }
        let (known, info) = (&mut self.tables.doc_info, &core.document.doc_info);
        add(&mut known.para_shapes, &info.para_shapes);
        add(&mut known.border_fills, &info.border_fills);
        add(&mut known.tab_defs, &info.tab_defs);
        let shapes = info.char_shapes[known.char_shapes.len()..].to_vec();
        let before = std::mem::replace(&mut known.char_shapes, shapes);
        let new = styles.resolve_new_entries(
            &core.document,
            &self.tables,
            core.resolved_font_environment(),
            core.document.layout_profile(),
            self.profile,
        );
        let shapes = std::mem::replace(&mut self.tables.doc_info.char_shapes, before);
        self.tables.doc_info.char_shapes.extend(shapes);
        new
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
        let styles = self.kept_styles();
        if self.edit_styles.once {
            self.edit_styles.held = Some(Arc::clone(&styles));
        }
        styles
    }

    fn kept_styles(&mut self) -> Arc<ResolvedStyleSet> {
        if let Some(mut kept) = self.edit_styles.kept.take() {
            kept.source.remove_last_entries(self, &mut kept.styles);
            if kept.source.is_start_of(self)
                && (kept.source.has_all_entries_of(self) || self.add_new_styles(&mut kept))
            {
                let styles = Arc::clone(&kept.styles);
                self.edit_styles.kept = Some(kept);
                return styles;
            }
        }
        let styles = Arc::new(self.resolve_render_styles());
        self.edit_styles.kept = Some(KeptStyles {
            source: StyleSource::of(self, &styles),
            styles: Arc::clone(&styles),
            applied: None,
        });
        styles
    }

    /// False: resolve all.
    fn add_new_styles(&mut self, kept: &mut KeptStyles) -> bool {
        let Some(new) = kept.source.resolve_new_entries(self, &kept.styles) else {
            return false;
        };
        if Arc::get_mut(&mut kept.styles).is_none() {
            kept.styles = Arc::new(kept.styles.unshared());
        }
        if let Some(styles) = Arc::get_mut(&mut kept.styles) {
            styles.add(new);
        }
        if kept.applied.is_some() {
            self.styles.add_entries_of(&kept.styles);
        }
        true
    }

    /// Makes `styles` correct after a command that only added entries to the style tables, and keeps all measurements.
    /// False: something else is different too, and nothing changed.
    pub(crate) fn take_styles_that_only_add(&mut self) -> bool {
        let kept = self.kept_styles();
        if !kept.extends_tables_of(&self.styles) {
            return false;
        }
        if self.edit_styles.measured_with.is_none() {
            self.styles.add_entries_of(&kept);
            return true;
        }
        let mut styles = kept.unshared();
        styles.supplemental_metrics = self.styles.supplemental_metrics.clone();
        self.take_styles_with_measures(styles);
        true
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
        let resolved = self.kept_styles();
        let events = self.event_log.len();
        let applied = self.edit_styles.kept.as_ref().and_then(|kept| kept.applied);
        let numbered = match applied {
            Some(numbered) => numbered,
            None => {
                // The first format of the batch. The numbers are those of the start of the batch.
                let keeps_measures =
                    shapes.is_some_and(|shapes| self.take_styles_of_format(shapes));
                if !keeps_measures {
                    let kept = self.edit_styles.kept.take();
                    self.rebuild_resolved_styles_from(resolved.unshared());
                    self.edit_styles.kept = kept;
                }
                let numbered = if keeps_measures { 0 } else { events };
                if let Some(kept) = &mut self.edit_styles.kept {
                    kept.applied = Some(numbered);
                }
                if !keeps_measures {
                    return;
                }
                numbered
            }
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
        if let Some(kept) = &mut self.edit_styles.kept {
            kept.applied = Some(events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::perf_counters::thread_styles_resolved;
    use crate::renderer::font_environment::FontEnvironment;

    const FORMATS: [&str; 7] = [
        r#"{"bold":true}"#,
        r##"{"italic":true,"textColor":"#aa0000"}"##,
        r#"{"fontSize":2100}"#,
        r#"{"ratios":[80,80,80,80,80,80,80]}"#,
        r#"{"spacings":[-9,-9,-9,-9,-9,-9,-9],"underline":true}"#,
        r##"{"shadeColor":"#ffff00","superscript":true}"##,
        r#"{"fontName":"함초롬바탕"}"#,
    ];

    /// After each new letter shape and paragraph shape, the kept styles are those that the engine resolves for all.
    fn check(path: &str, fonts: Option<&str>) {
        let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        if let Some(json) = fonts {
            doc.set_font_environment(Some(FontEnvironment::from_json(json).unwrap()))
                .unwrap();
        }
        let places: Vec<(usize, usize)> = (doc.document.sections.iter().enumerate())
            .flat_map(|(s, section)| {
                let text = |p: &usize| section.paragraphs[*p].text.chars().count() > 2;
                (0..section.paragraphs.len())
                    .filter(text)
                    .map(move |p| (s, p))
            })
            .collect();
        if places.is_empty() {
            return;
        }
        let before = doc.save_snapshot_native();
        doc.begin_batch_native().unwrap();
        doc.kept_styles();
        for (step, format) in FORMATS.iter().cycle().take(21).enumerate() {
            let (s, p) = places[step * places.len() / 21];
            doc.apply_char_format_native(s, p, 0, 2, format).unwrap();
            if step % 5 == 0 {
                let margin = format!(r#"{{"marginLeft":{}}}"#, 700 + 2 * step);
                doc.apply_para_format_native(s, p, &margin).unwrap();
            }
            let kept = doc.kept_styles();
            let all = doc.resolve_render_styles();
            for (name, set) in [("kept", &*kept), ("in use", &doc.styles)] {
                assert!(
                    set.extends_tables_of(&all) && all.extends_tables_of(set),
                    "{path}: other styles ({name}) after {format}"
                );
            }
            assert_eq!(kept.space_styles_of_text, all.space_styles_of_text);
        }
        doc.end_batch_native().unwrap();
        let shapes = doc.document.doc_info.char_shapes.len();
        for round in 0..2 {
            // The first undo also removes a font. This changes all styles.
            let resolved = thread_styles_resolved();
            doc.restore_snapshot_native(before).unwrap();
            let resolved = thread_styles_resolved() - resolved;
            assert!(doc.document.doc_info.char_shapes.len() < shapes);
            let kept = doc.kept_styles();
            let all = doc.resolve_render_styles();
            for (name, set) in [("kept", &*kept), ("in use", &doc.styles)] {
                assert!(
                    set.extends_tables_of(&all) && all.extends_tables_of(set),
                    "{path}: other styles ({name}) after an undo"
                );
            }
            assert_eq!(kept.space_styles_of_text, all.space_styles_of_text);
            assert!(
                round == 0 || resolved == 0,
                "{path}: {resolved} resolutions"
            );
            let (s, p) = places[0];
            for color in ["#0000aa", "#00aa00"] {
                let format = format!(r#"{{"textColor":"{color}"}}"#);
                doc.apply_char_format_native(s, p, 0, 2, &format).unwrap();
            }
        }
    }

    #[test]
    fn new_entries_have_the_styles_of_a_full_resolution() {
        let fonts = r#"{"id":"other","preserveSourceMetrics":true,"substitutions":{"휴먼명조":"HCR Batang","한양신명조":"Gulim","맑은 고딕":"Malgun Gothic"},"trueTypeFaces":["Gulim","HCR Batang"]}"#;
        let named = [
            "samples/exam_kor.hwp",
            "samples/76076_regulatory_analysis.hwp",
            "samples/k-water-rfp-2024.hwp",
            "samples/hwpx/footnote-01.hwpx",
            "samples/issue8737/156667654_saemangeum_press_release.hwpx",
            "samples/issue6776/36367506-water-facility-approval.hwpx",
        ];
        for path in named {
            check(path, None);
            check(path, Some(fonts));
        }
    }
}
