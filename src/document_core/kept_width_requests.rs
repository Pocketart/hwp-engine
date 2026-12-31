//! The characters of each paragraph that need a width from the browser, kept from one scan to the next.
//!
//! The scan after an edit still visits each paragraph, but only to make a digest of what the answer follows from. It
//! composes and measures only the paragraphs whose digest is new. A new session of widths starts without this store, so
//! a change of the fonts scans everything.

use super::canvas_metric_requests::CanvasMetricRequest;
use crate::model::control::Control;
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::renderer::kept::{hash_debug, Fold};
use crate::renderer::layout::resolved_to_text_style;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::supplemental_metrics::MAX_SUPPLEMENTAL_ENTRIES;
use crate::renderer::TextStyle;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const LANGUAGES: usize = 7;

/// A character in a style, with the request that asks the browser for its width.
pub(super) struct Entry {
    /// Its place in the store. A list of paragraphs is joined with these numbers.
    pub(super) number: usize,
    pub(super) request: CanvasMetricRequest,
    pub(super) style: TextStyle,
}

/// What a scan already knows about a character in a style. None: it cannot be measured.
type Answer = Option<Arc<Entry>>;

/// Everything about one resolution of the styles that a kept answer depends on.
struct StyleSource {
    shapes: Arc<[crate::model::style::CharShape]>,
    programs: Arc<crate::renderer::native_pua_fonts::NativePuaFonts>,
    kerning: Option<Arc<crate::renderer::kerning::KerningMeasurementContext>>,
}

impl StyleSource {
    fn of(styles: &ResolvedStyleSet) -> Self {
        Self {
            shapes: styles.source_char_shapes.clone(),
            programs: styles.native_pua_fonts.clone(),
            kerning: styles.kerning_measurement_context.clone(),
        }
    }

    fn is(&self, styles: &ResolvedStyleSet) -> bool {
        let kerning = match (&self.kerning, &styles.kerning_measurement_context) {
            (Some(before), Some(now)) => Arc::ptr_eq(before, now),
            (None, None) => true,
            _ => false,
        };
        kerning
            && Arc::ptr_eq(&self.shapes, &styles.source_char_shapes)
            && (Arc::ptr_eq(&self.programs, &styles.native_pua_fonts)
                || self.programs == styles.native_pua_fonts)
    }
}

/// The text styles that one character shape gives, and since when it gives them.
struct KeptShape {
    languages: Vec<(TextStyle, Option<f64>)>,
    since: u64,
    /// The scan of styles that compared it last.
    compared: u64,
}

#[derive(Default)]
pub(super) struct KeptWidthRequests {
    /// By a digest of family, size and color. The full style is compared, because a run can change the style of its
    /// character shape.
    by_font: HashMap<u64, Vec<usize>>,
    styles: Vec<(TextStyle, HashMap<char, Answer>)>,
    entries: HashMap<(String, String), Arc<Entry>>,
    source: Option<StyleSource>,
    resolution: u64,
    shapes: HashMap<u32, KeptShape>,
    paragraphs: HashMap<u64, Arc<[Arc<Entry>]>>,
    visited: HashMap<u64, Arc<[Arc<Entry>]>>,
}

impl KeptWidthRequests {
    /// Call it before each scan of the full document.
    pub(super) fn start(&mut self, styles: &ResolvedStyleSet) {
        // Text that is gone leaves its styles and characters here. Start again before they are many.
        if self.styles.len() > MAX_SUPPLEMENTAL_ENTRIES
            || self.entries.len() > 2 * MAX_SUPPLEMENTAL_ENTRIES
        {
            *self = Self::default();
        }
        self.visited.clear();
        if !self.source.as_ref().is_some_and(|known| known.is(styles)) {
            self.source = Some(StyleSource::of(styles));
            self.resolution += 1;
        }
    }

    /// Call it after a scan of the full document. It drops the paragraphs that the document no longer has.
    pub(super) fn finish(&mut self) {
        self.paragraphs = std::mem::take(&mut self.visited);
    }

    pub(super) fn get(&mut self, key: u64) -> Option<Arc<[Arc<Entry>]>> {
        if let Some(found) = self.visited.get(&key) {
            return Some(found.clone());
        }
        let found = self.paragraphs.get(&key)?.clone();
        self.visited.insert(key, found.clone());
        Some(found)
    }

    pub(super) fn keep(&mut self, key: u64, entries: Arc<[Arc<Entry>]>) {
        self.visited.insert(key, entries);
    }

    pub(super) fn style_slot(&mut self, style: &TextStyle) -> usize {
        let mut font = Fold::new();
        (&style.font_family, style.font_size.to_bits()).hash(&mut font);
        (style.ratio.to_bits(), style.letter_spacing.to_bits()).hash(&mut font);
        (style.color, style.bold, style.italic).hash(&mut font);
        let same = self.by_font.entry(font.finish()).or_default();
        if let Some(slot) = same.iter().find(|slot| self.styles[**slot].0 == *style) {
            return *slot;
        }
        same.push(self.styles.len());
        self.styles.push((style.clone(), HashMap::new()));
        self.styles.len() - 1
    }

    /// None: nobody asked for this character in this style yet.
    pub(super) fn answer(&self, slot: usize, character: char) -> Option<Answer> {
        self.styles[slot].1.get(&character).cloned()
    }

    pub(super) fn keep_answer(
        &mut self,
        slot: usize,
        character: char,
        request: Option<CanvasMetricRequest>,
    ) -> Answer {
        let number = self.entries.len();
        let style = &self.styles[slot].0;
        let answer = request.map(|request| {
            // Styles that differ only in what a width does not depend on share an entry.
            let same = (request.key.clone(), request.font.clone());
            self.entries
                .entry(same)
                .or_insert_with(|| {
                    Arc::new(Entry {
                        number,
                        request,
                        style: style.clone(),
                    })
                })
                .clone()
        });
        self.styles[slot].1.insert(character, answer.clone());
        answer
    }

    /// The digest of a paragraph without the contents of its tables and boxes, which have digests of their own.
    /// None: its runs depend on more than its own character shapes.
    pub(super) fn key(&mut self, paragraph: &Paragraph, styles: &ResolvedStyleSet) -> Option<u64> {
        if styles.legacy_body_symbols {
            return None;
        }
        let mut hasher = Fold::new();
        hash_paragraph(paragraph, &mut hasher);
        self.shape_since(0, styles).hash(&mut hasher);
        for shape in &paragraph.char_shapes {
            let since = self.shape_since(shape.char_shape_id, styles);
            (shape.start_pos, shape.char_shape_id, since).hash(&mut hasher);
        }
        Some(hasher.finish())
    }

    fn shape_since(&mut self, shape: u32, styles: &ResolvedStyleSet) -> u64 {
        if let Some(known) = self.shapes.get(&shape) {
            if known.compared == self.resolution {
                return known.since;
            }
        }
        let languages = (0..LANGUAGES)
            .map(|language| {
                let mut style = resolved_to_text_style(styles, shape, language);
                style.supplemental_metrics = None;
                (style, styles.literal_figure_space_em(shape, language))
            })
            .collect();
        let resolution = self.resolution;
        let known = self.shapes.entry(shape).or_insert_with(|| KeptShape {
            languages: Vec::new(),
            since: resolution,
            compared: resolution,
        });
        if known.languages != languages {
            known.languages = languages;
            known.since = resolution;
        }
        known.compared = resolution;
        known.since
    }
}

// The structures are taken apart without `..`, so that a new field cannot be forgotten.
fn hash_paragraph(paragraph: &Paragraph, h: &mut Fold) {
    let Paragraph {
        char_count,
        control_mask,
        para_shape_id: _,
        style_id: _,
        column_type: _,
        raw_break_type: _,
        page_break_synthesized: _,
        text,
        char_offsets,
        literal_figure_spaces,
        unpaired_surrogates,
        nb_space_control_indices,
        // The caller adds them, with the styles that they give.
        char_shapes: _,
        line_segs,
        hwp3_saved_space_corrections,
        layout_space_metrics,
        layout_object_projection,
        source_terminal_inline_shape_line,
        layout_float_band,
        layout_field_values,
        hwpx_axis_shift,
        layout_only_fill_lines,
        source_line_seg_vertical_pos,
        rebuilt_source_line_frame,
        layout_stored_first_origin,
        layout_owns_row_height,
        layout_rebased_body_axis,
        layout_cell_grid,
        range_tags,
        field_ranges,
        orphan_field_ends,
        controls,
        ctrl_data_records: _,
        char_count_msb: _,
        raw_header_extra: _,
        has_para_text,
        tab_extended,
        title_marks,
        markpen_marks,
        numbering_restart: _,
        stored_text_partition_dirty,
        cell_format_vpos_dirty: _,
        cell_vpos_reset: _,
        stored_flow_shifted: _,
        blank_line_in_float: _,
        cell_lines_edited: _,
        created_table_cell: _,
        // The number is painted before the text and is not in a run.
        numbering_marker: _,
    } = paragraph;
    (char_count, control_mask, text, char_offsets).hash(h);
    (literal_figure_spaces, unpaired_surrogates).hash(h);
    (nb_space_control_indices, hwp3_saved_space_corrections).hash(h);
    (layout_object_projection, layout_float_band).hash(h);
    (layout_field_values, hwpx_axis_shift, layout_only_fill_lines).hash(h);
    (source_line_seg_vertical_pos.is_some(), has_para_text).hash(h);
    (
        rebuilt_source_line_frame,
        layout_stored_first_origin.is_some(),
    )
        .hash(h);
    (layout_owns_row_height, layout_rebased_body_axis).hash(h);
    (tab_extended, stored_text_partition_dirty).hash(h);
    // Lines move together when text before them changes, so only their distances count.
    let first = line_segs.first().map_or(0, |line| line.vertical_pos);
    line_segs.len().hash(h);
    for line in line_segs {
        let LineSeg {
            text_start,
            vertical_pos,
            line_height,
            text_height,
            baseline_distance,
            line_spacing,
            column_start,
            segment_width,
            tag,
        } = line;
        (text_start, vertical_pos.wrapping_sub(first), line_height).hash(h);
        (text_height, baseline_distance, line_spacing).hash(h);
        (column_start, segment_width, tag).hash(h);
    }
    // Rarely set. Their formatted form is slower but names every field.
    if !layout_space_metrics.is_empty()
        || source_terminal_inline_shape_line.is_some()
        || layout_cell_grid.is_some()
        || !range_tags.is_empty()
        || !field_ranges.is_empty()
        || !orphan_field_ends.is_empty()
        || !title_marks.is_empty()
        || !markpen_marks.is_empty()
    {
        hash_debug(
            &(
                layout_space_metrics,
                source_terminal_inline_shape_line,
                layout_cell_grid,
                range_tags,
                field_ranges,
                orphan_field_ends,
                title_marks,
                markpen_marks,
            ),
            h,
        );
    }
    controls.len().hash(h);
    for control in controls {
        std::mem::discriminant(control).hash(h);
        match control {
            // Whether it stands in the line is all that the runs of its paragraph follow from.
            Control::Table(table) => table.common.treat_as_char.hash(h),
            Control::Shape(shape) => shape.common().treat_as_char.hash(h),
            Control::Picture(picture) => picture.common.treat_as_char.hash(h),
            Control::Equation(equation) => equation.common.treat_as_char.hash(h),
            Control::Form(form) => form.common.treat_as_char.hash(h),
            Control::SectionDef(_)
            | Control::ColumnDef(_)
            | Control::Header(_)
            | Control::Footer(_)
            | Control::Footnote(_)
            | Control::Endnote(_)
            | Control::HiddenComment(_) => {}
            other => hash_debug(other, h),
        }
    }
}
