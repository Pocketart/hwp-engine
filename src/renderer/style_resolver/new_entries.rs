//! Resolves only the new entries of the style tables.
//!
//! A format adds one entry to a table. The result for a letter shape comes from the shape, the fonts and the program
//! that saved the document, and never from a different letter shape. Thus the results for all other entries stay, also if
//! an undo removes the last entries.

use super::*;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::renderer::font_environment::FontEnvironment;
use std::sync::Arc;

/// The results for the entries that a set of styles does not have.
pub(crate) struct NewStyles {
    letters: ResolvedStyleSet,
    para_styles: Vec<ResolvedParaStyle>,
    border_styles: Vec<ResolvedBorderStyle>,
}

impl ResolvedStyleSet {
    /// `self` has the results for the first entries of the tables of `document`. `letters` is the same document
    /// without text and with only the new letter shapes. `stored` is the profile of the file.
    ///
    /// `None`: resolve all, because the results also depend on the text or on all letter shapes.
    pub(crate) fn resolve_new_entries(
        &self,
        document: &Document,
        letters: &Document,
        environment: Option<&FontEnvironment>,
        stored: LayoutCompatibilityProfile,
        profile: LayoutCompatibilityProfile,
    ) -> Option<NewStyles> {
        let info = &document.doc_info;
        let dpi = self.resolved_dpi?;
        // Without a letter shape or without a Latin font, the engine uses a font that the document does not have.
        if self.char_styles.is_empty() || info.font_faces.get(1).is_none_or(Vec::is_empty) {
            return None;
        }
        let letters = if letters.doc_info.char_shapes.is_empty() {
            Self::default()
        } else {
            resolve_styles_with_profiles(letters, dpi, environment, stored, profile)
        };
        if !letters.space_styles_of_text.is_empty() {
            return None;
        }
        let unit = para_margin_char_unit_hu(info);
        let para = |shape| {
            resolve_single_para_style(shape, &info.tab_defs, dpi, stored.hwp3_layout(), unit)
        };
        let para_shapes = info.para_shapes.get(self.para_styles.len()..)?;
        let border_fills = info.border_fills.get(self.border_styles.len()..)?;
        Some(NewStyles {
            letters,
            para_styles: para_shapes.iter().map(para).collect(),
            border_styles: (border_fills.iter())
                .map(|fill| resolve_single_border_style(fill, dpi))
                .collect(),
        })
    }

    /// The document has the new entries now.
    pub(crate) fn add(&mut self, new: NewStyles) {
        let known = self.char_styles.len() as u32;
        let NewStyles {
            letters,
            para_styles,
            border_styles,
        } = new;
        self.para_styles.extend(para_styles);
        self.border_styles.extend(border_styles);
        if letters.char_styles.is_empty() {
            return;
        }
        self.char_styles.extend(letters.char_styles);
        self.unsubstituted_font_slots
            .extend(letters.unsubstituted_font_slots);
        self.source_char_shapes = (self.source_char_shapes.iter())
            .chain(letters.source_char_shapes.iter())
            .cloned()
            .collect();
        if let (Some(all), Some(new)) = (&mut self.word_line_factors, letters.word_line_factors) {
            Arc::make_mut(all).extend(new.iter());
        }
        if !letters.display_only_otf_slots.is_empty() {
            let slots = letters.display_only_otf_slots.iter();
            Arc::make_mut(&mut self.display_only_otf_slots)
                .extend(slots.map(|&(id, language)| (known + id, language)));
        }
        if !letters.source_program_projection_slots.is_empty() {
            let slots = letters.source_program_projection_slots.iter();
            Arc::make_mut(&mut self.source_program_projection_slots).extend(
                slots.map(|(&(id, language), owner)| ((known + id, language), owner.clone())),
            );
        }
    }

    /// The document has only the first entries of its tables now, as after an undo.
    pub(crate) fn keep_first(&mut self, letters: usize, paragraphs: usize, borders: usize) {
        self.para_styles.truncate(paragraphs);
        self.border_styles.truncate(borders);
        if letters >= self.char_styles.len() {
            return;
        }
        self.char_styles.truncate(letters);
        self.unsubstituted_font_slots.truncate(letters);
        let shapes = letters.min(self.source_char_shapes.len());
        self.source_char_shapes = self.source_char_shapes[..shapes].into();
        if let Some(factors) = &mut self.word_line_factors {
            Arc::make_mut(factors).truncate(letters);
        }
        let known = letters as u32;
        if self
            .display_only_otf_slots
            .iter()
            .any(|slot| slot.0 >= known)
        {
            Arc::make_mut(&mut self.display_only_otf_slots).retain(|slot| slot.0 < known);
        }
        let mut slots = self.source_program_projection_slots.keys();
        if slots.any(|slot| slot.0 >= known) {
            Arc::make_mut(&mut self.source_program_projection_slots)
                .retain(|slot, _| slot.0 < known);
        }
    }

    /// `all` extends this set. Takes the entries that this set does not have.
    pub(crate) fn add_entries_of(&mut self, all: &Self) {
        fn add<T: Clone>(entries: &mut Vec<T>, all: &[T]) {
            entries.extend_from_slice(&all[entries.len()..]);
        }
        add(&mut self.char_styles, &all.char_styles);
        add(&mut self.para_styles, &all.para_styles);
        add(&mut self.border_styles, &all.border_styles);
        add(
            &mut self.unsubstituted_font_slots,
            &all.unsubstituted_font_slots,
        );
        self.source_char_shapes = Arc::clone(&all.source_char_shapes);
        self.word_line_factors.clone_from(&all.word_line_factors);
        self.display_only_otf_slots = Arc::clone(&all.display_only_otf_slots);
        self.source_program_projection_slots = Arc::clone(&all.source_program_projection_slots);
        self.space_styles_of_text
            .clone_from(&all.space_styles_of_text);
    }

    /// A copy with its own tab width. A layout sets the tab width for one section.
    pub(crate) fn unshared(&self) -> Self {
        let mut copy = self.clone();
        copy.section_tab_width_bits = Arc::new(self.section_tab_key().into());
        copy
    }
}
