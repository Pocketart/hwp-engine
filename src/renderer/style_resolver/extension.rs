//! Tells whether a set of styles only adds entries to an older set.

use super::*;
use crate::model::same::Same;
use std::sync::Arc;

fn starts_with<T: PartialEq>(new: &[T], old: &[T]) -> bool {
    new.len() >= old.len() && new.iter().zip(old).all(|(new, old)| new == old)
}

fn starts_with_same<T: Same>(new: &[T], old: &[T]) -> bool {
    new.len() >= old.len() && new.iter().zip(old).all(|(new, old)| new.same(old))
}

impl ResolvedStyleSet {
    /// True if each style number of `old` means exactly the same here. What the engine measured
    /// with `old` is then also correct with this set.
    ///
    /// Both sets are taken apart without `..`, so that a new field needs a decision here.
    pub(crate) fn extends(&self, old: &Self) -> bool {
        let same_metrics = match (&self.supplemental_metrics, &old.supplemental_metrics) {
            (None, None) => true,
            (Some(new), Some(old)) => Arc::ptr_eq(new, old),
            _ => false,
        };
        same_metrics && self.extends_tables_of(old)
    }

    /// The same, for a set without the measurements of the browser. The style tables do not have them.
    pub(crate) fn extends_tables_of(&self, old: &Self) -> bool {
        let Self {
            section_tab_width_bits: _, // Each measurement has its value in the key.
            line_widths: _,
            kept_paragraphs: _,
            space_styles_of_text: _, // The widths are in `char_styles`.
            source_hwp3_native,
            legacy_body_symbols,
            word_compat_target,
            word_spacing,
            source_program_projection_slots,
            script_metrics,
            hangul2024_layout,
            modern_hft_triangle_advance,
            legacy_hft_symbol_point,
            preserve_hwp2007_hft_round_marker,
            stored_rows_before_hancom_2024,
            native_pua_fonts,
            display_only_otf_slots,
            inferred_ttf_requires_selection,
            unsubstituted_font_slots,
            char_overlap_size_bounds,
            source_char_shapes,
            resolved_dpi,
            isolated_jamo_font,
            page_number_char_style_id,
            page_number_font_is_hft,
            supplemental_metrics: _,
            style_char_shapes,
            char_styles,
            para_styles,
            border_styles,
            numberings,
            bullets,
            hwp3_variant,
            hft_ascii_halfwidth,
            kerning_measurement_context,
            horizontal_shaping_context,
            word_line_factors,
        } = self;
        let known = old.char_styles.len() as u32;
        // The font programs of a document are registered for its letter shapes. A new shape can
        // need a new registration, so a set with registered programs is not kept.
        let no_programs = [self, old].iter().all(|set| {
            set.kerning_measurement_context.is_none() && set.horizontal_shaping_context.is_none()
        });
        let slots = |set: &Self| -> std::collections::HashSet<(u32, usize)> {
            let slots = set.display_only_otf_slots.iter().copied();
            slots.filter(|slot| slot.0 < known).collect()
        };
        let _ = (kerning_measurement_context, horizontal_shaping_context);
        no_programs
            && *source_hwp3_native == old.source_hwp3_native
            && *legacy_body_symbols == old.legacy_body_symbols
            && *word_compat_target == old.word_compat_target
            && *word_spacing == old.word_spacing
            && *script_metrics == old.script_metrics
            && *hangul2024_layout == old.hangul2024_layout
            && *modern_hft_triangle_advance == old.modern_hft_triangle_advance
            && *legacy_hft_symbol_point == old.legacy_hft_symbol_point
            && *preserve_hwp2007_hft_round_marker == old.preserve_hwp2007_hft_round_marker
            && *stored_rows_before_hancom_2024 == old.stored_rows_before_hancom_2024
            && (Arc::ptr_eq(native_pua_fonts, &old.native_pua_fonts)
                || native_pua_fonts == &old.native_pua_fonts)
            && *inferred_ttf_requires_selection == old.inferred_ttf_requires_selection
            && *char_overlap_size_bounds == old.char_overlap_size_bounds
            && *resolved_dpi == old.resolved_dpi
            && *isolated_jamo_font == old.isolated_jamo_font
            && *page_number_char_style_id == old.page_number_char_style_id
            && *page_number_font_is_hft == old.page_number_font_is_hft
            && *hwp3_variant == old.hwp3_variant
            && *hft_ascii_halfwidth == old.hft_ascii_halfwidth
            && *style_char_shapes == old.style_char_shapes
            && numberings.same(&old.numberings)
            && bullets.same(&old.bullets)
            && starts_with(unsubstituted_font_slots, &old.unsubstituted_font_slots)
            && starts_with_same(source_char_shapes, &old.source_char_shapes)
            && starts_with(char_styles, &old.char_styles)
            && starts_with(para_styles, &old.para_styles)
            && starts_with(border_styles, &old.border_styles)
            && match (word_line_factors, &old.word_line_factors) {
                (None, None) => true,
                (Some(new), Some(old)) => starts_with(new, old),
                _ => false,
            }
            && (Arc::ptr_eq(display_only_otf_slots, &old.display_only_otf_slots)
                || slots(self) == slots(old))
            && {
                let old = &old.source_program_projection_slots;
                old.iter()
                    .all(|(slot, owner)| source_program_projection_slots.get(slot) == Some(owner))
                    && source_program_projection_slots
                        .keys()
                        .all(|slot| slot.0 >= known || old.contains_key(slot))
            }
    }
}
