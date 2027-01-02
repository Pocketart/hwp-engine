//! What measuring a table found, kept from one layout pass to the next.
//!
//! Every pass lays out all tables of a section with engines made for that pass, so one
//! typed letter used to measure the contents of every cell again. A measurement follows
//! from the table with everything in it, from what the render projection says about it and
//! from the state of the engine. A digest of exactly these inputs is the key: an address is
//! no identity here, because each pass projects the section into new copies and a freed
//! copy can leave its address to another table. Whatever changes an input changes the key,
//! also of an outer table when only a nested one was edited.
//!
//! Measuring also leaves something behind for the tables inside: the mark that they are
//! nested and the plan of their rows. A kept measurement leaves the same behind.
//!
//! Only what was asked for in the last two passes over a section is kept, with the parts that it was made from.

use super::row_physical_band::CutHeight;
use super::{CellUnit, LayoutEngine, ResolvedStyleSet};
use crate::model::control::Control;
use crate::model::image::Picture;
use crate::model::paragraph::{LineSeg, NumberingMarker, Paragraph};
use crate::model::shape::{CommonObjAttr, ShapeComponentAttr};
use crate::model::table::{Cell, Table};
use crate::model::Padding;
use crate::renderer::composer::ComposedParagraph;
use crate::renderer::height_measurer::MeasuredTable;
use crate::renderer::kept::{hash_debug, lock, Fold, TwoPasses};
use crate::renderer::page_number::visit_child_paragraphs;
use crate::renderer::render_normalization::RenderNormalizationOverlay;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, Weak};

/// Tables nested deeper than this are measured in every pass.
const MAX_KEPT_DEPTH: usize = 16;
/// So are tables with more tables inside: their state is compared table by table.
const MAX_KEPT_TABLES: usize = 512;

/// Digest of the table with its context, and digest of the question about it.
type Key = (u64, u64);

/// A question about a table whose answer is kept.
#[derive(Clone, Copy)]
pub(super) enum Question {
    CellUnits(usize),
    RowHeights { relaxed_pad: bool },
    WholeRow(usize, CutHeight),
}

#[derive(Clone)]
pub(super) enum Answer {
    CellUnits(Arc<Vec<CellUnit>>),
    RowHeights(Arc<[f64]>),
    WholeRow(f64),
    Lines(Arc<ComposedParagraph>),
}

pub(super) struct Kept {
    answer: Answer,
    /// The answers that the units of a cell were made from. They live as long as these units, so that the next edit in
    /// the cell finds them, also when many passes did not ask for them.
    #[allow(dead_code)]
    parts: Vec<Arc<Kept>>,
    /// State of the tables that measuring changed, by their place in `KnownTable::tables`.
    left_behind: Vec<(usize, TableState)>,
    declared_trust_allowed: bool,
}

#[derive(Clone)]
struct TableState {
    nested: bool,
    rows: Option<Arc<[f64]>>,
}

#[derive(Default)]
struct Generations {
    answers: TwoPasses<Key, Arc<Kept>>,
    /// Every answer that is still in use, also as a part of another one.
    alive: HashMap<Key, Weak<Kept>>,
    settled: TwoPasses<u64, ()>,
    measured: MeasuredTables,
    /// How many times `prepare_edit` was called.
    prepared: usize,
}

/// Heights of whole tables. A pass after a typed letter asks only for the edited one, so what
/// it finds replaces the entry at the same place and the others stay.
#[derive(Default)]
struct MeasuredTables {
    tables: TwoPasses<u64, Arc<MeasuredTable>>,
    places: HashMap<(usize, usize), u64>,
}

/// Owned by the document, one entry for each section.
#[derive(Default)]
pub(crate) struct KeptMeasures(Arc<Mutex<Vec<KeptOfSection>>>);

/// One entry for the rules of the saved layout, and one without them. An edit can turn these rules off, and an undo
/// turns them on again. Then the measurements from before the edit are still here.
type KeptOfSection = [Arc<Mutex<Generations>>; 2];

/// Digest of the contents, and the addresses of the table itself and all tables inside.
#[derive(Clone)]
struct KnownTable {
    digest: u64,
    tables: Arc<[usize]>,
}

/// Tables by address, valid as long as the source stays in place. None: not kept.
type KnownTables = Arc<Mutex<HashMap<usize, Option<KnownTable>>>>;

/// The measurements of one section, as one pass or the drawing of its pages asks for them.
#[derive(Clone)]
pub(crate) struct KeptMeasuresPass {
    generations: Arc<Mutex<Generations>>,
    known: KnownTables,
    /// The source cannot change during a pass, but it can between two drawings.
    drawing: bool,
}

/// What an engine needs to remember for the measurements it keeps.
#[derive(Default)]
pub(crate) struct KeptMeasuresLink {
    pass: Option<KeptMeasuresPass>,
    /// Tables whose mark or plan changed, in order. Reset when the state is dropped.
    changed: Vec<usize>,
    resets: usize,
    /// Digest of the state of a table and those inside, with `(resets, changed.len())`.
    states: HashMap<usize, ((usize, usize), u64)>,
    /// None: nobody collects them.
    parts: Option<Parts>,
}

/// The answers used since `begin_parts`.
#[derive(Default)]
pub(super) struct Parts {
    used: Vec<Arc<Kept>>,
    /// Lines that this measurement made itself. A second paragraph with the same content uses them too.
    new_lines: HashSet<Key>,
}

impl Generations {
    fn answer(&mut self, key: Key) -> Option<Arc<Kept>> {
        if let Some(kept) = self.answers.get(key) {
            return Some(kept);
        }
        let kept = self.alive.get(&key)?.upgrade()?;
        self.answers.insert(key, Arc::clone(&kept));
        Some(kept)
    }
}

impl KeptMeasures {
    /// Whoever changes fonts or styles calls `forget`. Everything else is in the keys.
    /// `edited`: the section does not use the rules for its saved layout.
    pub(crate) fn begin_pass(&self, section: usize, edited: bool) -> KeptMeasuresPass {
        let pass = self.same_pass(section, edited);
        {
            let mut generations = lock(&pass.generations);
            generations.answers.turn();
            generations.alive.retain(|_, kept| kept.strong_count() > 0);
        }
        pass
    }

    /// For a section that is not measured again. Its answers stay for the next pass.
    pub(crate) fn same_pass(&self, section: usize, edited: bool) -> KeptMeasuresPass {
        KeptMeasuresPass {
            generations: self.section(section, edited),
            known: Default::default(),
            drawing: false,
        }
    }

    /// For a pass that measures the section before the edit that turns off the rules for its saved layout.
    /// The number says how many such passes there were.
    pub(crate) fn prepare_edit(&self, section: usize) -> (KeptMeasuresPass, usize) {
        let pass = self.same_pass(section, true);
        let mut generations = lock(&pass.generations);
        let before = generations.prepared;
        generations.prepared += 1;
        drop(generations);
        (pass, before)
    }

    /// For the normalization of a section, which precedes its pass.
    pub(crate) fn settled_tables(
        &self,
        section: usize,
        styles: &ResolvedStyleSet,
        all_tables: bool,
    ) -> SettledTables {
        // The rules for the saved layout do not change what normalization finds.
        let generations = self.section(section, false);
        if all_tables {
            lock(&generations).settled.turn();
        }
        SettledTables {
            generations,
            styles: styles.section_tab_key(),
            rebuilt_spacing: std::cell::Cell::new(false),
        }
    }

    /// The next pass measures everything again.
    pub(crate) fn forget(&self) {
        lock(&self.0).clear();
    }

    /// True from `forget` to the next layout.
    pub(crate) fn are_forgotten(&self) -> bool {
        lock(&self.0).is_empty()
    }

    fn section(&self, section: usize, edited: bool) -> Arc<Mutex<Generations>> {
        let mut sections = lock(&self.0);
        if sections.len() <= section {
            sections.resize_with(section + 1, Default::default);
        }
        Arc::clone(&sections[section][usize::from(edited)])
    }
}

impl KeptMeasuresPass {
    /// Before a pass that asks for all tables of the section.
    pub(crate) fn measures_all_tables(&self) {
        let mut generations = lock(&self.generations);
        generations.measured.tables.turn();
        generations.measured.places.clear();
    }

    /// `context`: all that measuring reads outside of the table and its projection.
    pub(crate) fn measured_table_key(
        &self,
        table: &Table,
        overlay: &RenderNormalizationOverlay,
        context: u64,
    ) -> Option<u64> {
        // A temporary copy is not the source of its address.
        if !overlay.owns_source(table) {
            return None;
        }
        let known = Digest {
            known: &self.known,
            overlay,
            moved: false,
        }
        .table(table, 0)?;
        let mut hasher = Fold::new();
        (known.digest, context).hash(&mut hasher);
        Some(hasher.finish())
    }

    pub(crate) fn measured_table(&self, key: u64, place: (usize, usize)) -> Option<MeasuredTable> {
        let mut generations = lock(&self.generations);
        let kept = generations.measured.tables.get(key)?;
        generations.measured.places.insert(place, key);
        drop(generations);
        let mut table = MeasuredTable::clone(&kept);
        (table.para_index, table.control_index) = place;
        Some(table)
    }

    pub(crate) fn keep_measured_table(&self, key: u64, table: &MeasuredTable) {
        let measured = &mut lock(&self.generations).measured;
        let place = (table.para_index, table.control_index);
        if let Some(old) = measured.places.insert(place, key) {
            measured.tables.remove(old);
        }
        measured.tables.insert(key, Arc::new(table.clone()));
    }
}

/// Digests of the tables that normalization left as they are, in one section.
pub(crate) struct SettledTables {
    generations: Arc<Mutex<Generations>>,
    styles: u64,
    /// One paragraph of the section made the space between all of them new.
    pub(crate) rebuilt_spacing: std::cell::Cell<bool>,
}

impl SettledTables {
    /// `refresh_markers` is the one choice of normalization that can change within a session.
    pub(crate) fn key(&self, table: &Table, refresh_markers: bool) -> Option<u64> {
        // The copies made here do not outlive the call, so nothing is known by address.
        let known = Digest {
            known: &KnownTables::default(),
            overlay: &RenderNormalizationOverlay::default(),
            moved: false,
        }
        .table(table, 0)?;
        let mut hasher = Fold::new();
        (known.digest, self.styles, refresh_markers).hash(&mut hasher);
        Some(hasher.finish())
    }

    pub(crate) fn contains(&self, key: u64) -> bool {
        lock(&self.generations).settled.get(key).is_some()
    }

    pub(crate) fn insert(&self, key: u64) {
        lock(&self.generations).settled.insert(key, ());
    }
}

fn hash_line(line: &LineSeg, hasher: &mut impl Hasher) {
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
    (text_start, vertical_pos, line_height, text_height).hash(hasher);
    (baseline_distance, line_spacing, column_start).hash(hasher);
    (segment_width, tag).hash(hasher);
}

/// Pictures and tables are many and have a hundred fields, which take long to format. Rarely
/// set ones and small groups are still formatted. No `..`, as below.
fn hash_picture(picture: &Picture, h: &mut Fold) {
    let Picture {
        common,
        border_paint_fingerprint,
        shape_attr,
        border_color,
        border_width,
        border_attr,
        border_x,
        border_y,
        crop,
        padding,
        image_attr,
        href,
        border_opacity,
        instance_id,
        raw_picture_extra,
        effects,
        caption,
        img_dim,
        reverse,
        lock,
    } = picture;
    hash_common(common, h);
    hash_shape_attr(shape_attr, h);
    (border_paint_fingerprint, border_color, border_width).hash(h);
    (border_x, border_y, href, border_opacity, instance_id).hash(h);
    (raw_picture_extra, img_dim, reverse, lock).hash(h);
    hash_padding(padding, h);
    hash_debug(&(border_attr, crop, image_attr, effects, caption), h);
}

fn hash_common(common: &CommonObjAttr, h: &mut Fold) {
    let CommonObjAttr {
        cell_frame_paint,
        cell_border_paint,
        outside_cell_border_paint,
        ctrl_id,
        attr,
        vertical_offset,
        horizontal_offset,
        width,
        height,
        z_order,
        margin,
        hwp_shadow_margin,
        instance_id,
        prevent_page_break,
        treat_as_char,
        flow_with_text,
        allow_overlap,
        affect_line_spacing,
        size_protect,
        hwp5_gen_shape_attr_bit28,
        vert_rel_to,
        vert_align,
        horz_rel_to,
        horz_align,
        text_wrap,
        text_flow,
        width_criterion,
        height_criterion,
        description,
        numbering_type,
        drop_cap_style,
        hwp5_header_ctrl_data,
        raw_extra,
        locked,
    } = common;
    (cell_frame_paint, ctrl_id, attr, vertical_offset).hash(h);
    (horizontal_offset, width, height, z_order, instance_id).hash(h);
    (prevent_page_break, treat_as_char, flow_with_text).hash(h);
    (allow_overlap, affect_line_spacing, size_protect).hash(h);
    (hwp5_gen_shape_attr_bit28, description, locked).hash(h);
    (hwp5_header_ctrl_data, raw_extra).hash(h);
    hash_padding(margin, h);
    std::mem::discriminant(vert_rel_to).hash(h);
    std::mem::discriminant(vert_align).hash(h);
    std::mem::discriminant(horz_rel_to).hash(h);
    std::mem::discriminant(horz_align).hash(h);
    std::mem::discriminant(text_wrap).hash(h);
    std::mem::discriminant(text_flow).hash(h);
    std::mem::discriminant(width_criterion).hash(h);
    std::mem::discriminant(height_criterion).hash(h);
    std::mem::discriminant(numbering_type).hash(h);
    std::mem::discriminant(drop_cap_style).hash(h);
    let rare = (
        cell_border_paint,
        outside_cell_border_paint,
        hwp_shadow_margin,
    );
    if !matches!(rare, (None, None, None)) {
        hash_debug(&rare, h);
    }
}

fn hash_padding(padding: &Padding, h: &mut Fold) {
    let Padding {
        left,
        right,
        top,
        bottom,
    } = padding;
    (left, right, top, bottom).hash(h);
}

fn hash_shape_attr(shape: &ShapeComponentAttr, h: &mut Fold) {
    let ShapeComponentAttr {
        ctrl_id,
        is_two_ctrl_id,
        offset_x,
        offset_y,
        group_level,
        local_file_version,
        original_width,
        original_height,
        original_width_was_zero,
        original_height_was_zero,
        current_width,
        current_height,
        current_width_was_zero,
        current_height_was_zero,
        flip,
        horz_flip,
        vert_flip,
        rotation_angle,
        rotate_image,
        rotation_center,
        raw_rendering,
        render_tx,
        render_ty,
        render_sx,
        render_sy,
        render_b,
        render_c,
        ctrl_data,
    } = shape;
    (ctrl_id, is_two_ctrl_id, offset_x, offset_y, group_level).hash(h);
    (local_file_version, original_width, original_height).hash(h);
    (original_width_was_zero, original_height_was_zero).hash(h);
    (current_width, current_height, current_width_was_zero).hash(h);
    (current_height_was_zero, flip, horz_flip, vert_flip).hash(h);
    (rotation_angle, rotate_image, raw_rendering, ctrl_data).hash(h);
    (rotation_center.x, rotation_center.y).hash(h);
    for value in [
        render_tx, render_ty, render_sx, render_sy, render_b, render_c,
    ] {
        value.to_bits().hash(h);
    }
}

/// `Debug` of a marker hides its value on purpose.
fn hash_marker(marker: &NumberingMarker, hasher: &mut impl Hasher) {
    match marker {
        NumberingMarker::Unresolved => hasher.write_u8(0),
        NumberingMarker::Absent => hasher.write_u8(1),
        NumberingMarker::Text(text, head) => {
            text.hash(hasher);
            hash_debug(head, hasher);
        }
    }
}

/// The markers in a text box, which `Debug` of the box does not show. None: there is a table
/// in it, whose state in the engine nobody would compare.
fn hash_markers_inside(control: &Control, depth: usize, hasher: &mut Fold) -> Option<()> {
    if matches!(control, Control::Table(_)) || depth >= MAX_KEPT_DEPTH {
        return None;
    }
    visit_child_paragraphs(control, |_, _, paragraph| {
        hash_marker(&paragraph.numbering_marker, hasher);
        for control in &paragraph.controls {
            hash_markers_inside(control, depth + 1, hasher).ok_or(())?;
        }
        Ok::<(), ()>(())
    })
    .ok()
}

/// All of a paragraph without a table, whichever pass or copy it is in.
pub(crate) fn paragraph_digest(paragraph: &Paragraph) -> Option<u64> {
    let has_table = |control: &Control| matches!(control, Control::Table(_));
    if paragraph.controls.iter().any(has_table) {
        return None;
    }
    let mut hasher = Fold::new();
    Digest {
        known: &KnownTables::default(),
        overlay: &RenderNormalizationOverlay::default(),
        moved: false,
    }
    .paragraph(paragraph, 0, &mut Vec::new(), &mut hasher)?;
    Some(hasher.finish())
}

/// All of a paragraph with its tables, but not how far down it is: an edit above moves it without another change.
pub(crate) fn paragraph_content_digest(paragraph: &Paragraph) -> Option<u64> {
    let mut hasher = Fold::new();
    Digest {
        known: &KnownTables::default(),
        overlay: &RenderNormalizationOverlay::default(),
        moved: true,
    }
    .paragraph(paragraph, 0, &mut Vec::new(), &mut hasher)?;
    Some(hasher.finish())
}

struct Digest<'a> {
    known: &'a KnownTables,
    overlay: &'a RenderNormalizationOverlay,
    /// The answer does not follow from the vertical positions of lines.
    moved: bool,
}

impl Digest<'_> {
    /// The table with everything in it and all that its projection says about it.
    fn table(&self, table: &Table, depth: usize) -> Option<KnownTable> {
        let address = std::ptr::from_ref(table) as usize;
        if let Some(known) = lock(self.known).get(&address) {
            return known.clone();
        }
        let mut tables = vec![address];
        let known = (depth < MAX_KEPT_DEPTH)
            .then(|| self.table_contents(table, depth, &mut tables))
            .flatten()
            .map(|digest| KnownTable {
                digest,
                tables: tables.into(),
            });
        lock(self.known).insert(address, known.clone());
        known
    }

    // The structures are taken apart without `..`, so that a new field cannot be forgotten.
    fn table_contents(&self, table: &Table, depth: usize, tables: &mut Vec<usize>) -> Option<u64> {
        let Table {
            attr,
            row_count,
            col_count,
            cell_spacing,
            padding,
            row_sizes,
            border_fill_id,
            zones,
            cells,
            cell_grid,
            page_break,
            repeat_header,
            caption,
            common,
            outer_margin_left,
            outer_margin_right,
            outer_margin_top,
            outer_margin_bottom,
            raw_ctrl_data,
            raw_ctrl_seal,
            raw_table_record_attr,
            raw_table_record_extra,
            layout_page_break_cache: _,
            rows_version,
            height_before_edits: _,
        } = table;
        let mut hasher = Fold::new();
        let h = &mut hasher;
        (attr, row_count, col_count, cell_spacing, row_sizes).hash(h);
        rows_version.hash(h);
        (border_fill_id, cell_grid, repeat_header).hash(h);
        (outer_margin_left, outer_margin_right).hash(h);
        (outer_margin_top, outer_margin_bottom).hash(h);
        (raw_ctrl_data, raw_ctrl_seal).hash(h);
        (raw_table_record_attr, raw_table_record_extra).hash(h);
        hash_common(common, h);
        hash_padding(padding, h);
        std::mem::discriminant(page_break).hash(h);
        if !zones.is_empty() || caption.is_some() {
            hash_debug(&(zones, caption), h);
        }
        self.overlay.hash_table_projection(table, h);
        cells.len().hash(h);
        for cell in cells {
            self.cell(cell, depth, tables, h)?;
        }
        Some(hasher.finish())
    }

    fn cell(&self, cell: &Cell, depth: usize, tables: &mut Vec<usize>, h: &mut Fold) -> Option<()> {
        let Cell {
            col,
            row,
            col_span,
            row_span,
            width,
            height,
            padding,
            border_fill_id,
            paragraphs,
            list_header_width_ref,
            text_direction,
            line_wrap,
            vertical_align,
            apply_inner_margin,
            is_header,
            raw_list_extra,
            field_name,
            dirty_flag,
        } = cell;
        (col, row, col_span, row_span, width, height).hash(h);
        (border_fill_id, list_header_width_ref, text_direction).hash(h);
        (line_wrap, apply_inner_margin, is_header).hash(h);
        (raw_list_extra, field_name, dirty_flag).hash(h);
        hash_padding(padding, h);
        std::mem::discriminant(vertical_align).hash(h);
        paragraphs.len().hash(h);
        for paragraph in paragraphs {
            self.paragraph(paragraph, depth, tables, h)?;
        }
        Some(())
    }

    fn paragraph(
        &self,
        paragraph: &Paragraph,
        depth: usize,
        tables: &mut Vec<usize>,
        h: &mut Fold,
    ) -> Option<()> {
        let Paragraph {
            char_count,
            control_mask,
            para_shape_id,
            style_id,
            column_type,
            raw_break_type,
            page_break_synthesized,
            text,
            char_offsets,
            literal_figure_spaces,
            unpaired_surrogates,
            nb_space_control_indices,
            char_shapes,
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
            ctrl_data_records,
            char_count_msb,
            raw_header_extra,
            has_para_text,
            tab_extended,
            title_marks,
            markpen_marks,
            numbering_restart,
            stored_text_partition_dirty,
            cell_format_vpos_dirty,
            cell_vpos_reset,
            stored_flow_shifted,
            blank_line_in_float: _,
            cell_lines_edited,
            created_table_cell,
            numbering_marker,
        } = paragraph;
        (char_count, control_mask, para_shape_id, style_id).hash(h);
        (raw_break_type, page_break_synthesized, text).hash(h);
        (char_offsets, literal_figure_spaces, unpaired_surrogates).hash(h);
        (nb_space_control_indices, hwp3_saved_space_corrections).hash(h);
        (layout_object_projection, layout_float_band).hash(h);
        (layout_field_values, hwpx_axis_shift, layout_only_fill_lines).hash(h);
        (rebuilt_source_line_frame, layout_owns_row_height).hash(h);
        if !self.moved {
            (source_line_seg_vertical_pos, layout_stored_first_origin).hash(h);
        }
        (layout_rebased_body_axis, ctrl_data_records, char_count_msb).hash(h);
        (raw_header_extra, has_para_text, tab_extended).hash(h);
        (stored_text_partition_dirty, cell_format_vpos_dirty).hash(h);
        if !self.moved {
            (cell_vpos_reset, stored_flow_shifted).hash(h);
        }
        (cell_lines_edited, created_table_cell).hash(h);
        std::mem::discriminant(column_type).hash(h);
        char_shapes.len().hash(h);
        for shape in char_shapes {
            (shape.start_pos, shape.char_shape_id).hash(h);
        }
        line_segs.len().hash(h);
        for line in line_segs {
            if self.moved {
                let mut line = line.clone();
                line.vertical_pos = 0;
                hash_line(&line, h);
            } else {
                hash_line(line, h);
            }
        }
        hash_marker(numbering_marker, h);
        // Rarely set. Their formatted form is slower but names every field.
        if !layout_space_metrics.is_empty()
            || source_terminal_inline_shape_line.is_some()
            || layout_cell_grid.is_some()
            || !range_tags.is_empty()
            || !field_ranges.is_empty()
            || !orphan_field_ends.is_empty()
            || !title_marks.is_empty()
            || !markpen_marks.is_empty()
            || numbering_restart.is_some()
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
                    numbering_restart,
                ),
                h,
            );
        }
        controls.len().hash(h);
        for control in controls {
            if let Control::Table(table) = control {
                h.write_u8(1);
                let inner = self.table(table, depth + 1)?;
                inner.digest.hash(h);
                tables.extend_from_slice(&inner.tables);
                if tables.len() > MAX_KEPT_TABLES {
                    return None;
                }
            } else {
                h.write_u8(2);
                if let Control::Picture(picture) = control {
                    hash_picture(picture, h);
                } else {
                    hash_debug(control, h);
                }
                hash_markers_inside(control, depth, h)?;
            }
        }
        Some(())
    }
}

/// The place of an answer in the store of the current pass.
pub(super) struct KeptSlot {
    generations: Arc<Mutex<Generations>>,
    key: Key,
    tables: Arc<[usize]>,
    started: (usize, usize),
}

impl LayoutEngine {
    pub(crate) fn keep_measures_in(&self, pass: &KeptMeasuresPass) {
        self.kept_measures.borrow_mut().pass = Some(pass.clone());
    }

    /// Drawing a page after a change asks what the pass has just measured. `section`: see `begin_pass`.
    pub(crate) fn draw_with_kept_measures(&self, section: Option<(&KeptMeasures, usize, bool)>) {
        let mut link = self.kept_measures.borrow_mut();
        let known = link.pass.take().map(|pass| pass.known).unwrap_or_default();
        link.pass = section.map(|(kept, section, edited)| KeptMeasuresPass {
            generations: kept.section(section, edited),
            known,
            drawing: true,
        });
    }

    /// Called wherever cell units kept by address are dropped: the source may have changed.
    pub(crate) fn forget_known_tables(&self) {
        let mut link = self.kept_measures.borrow_mut();
        if let Some(pass) = link.pass.as_ref().filter(|pass| pass.drawing) {
            lock(&pass.known).clear();
            link.states.clear();
        }
    }

    /// Called wherever marks and row plans are dropped, together with those units.
    pub(crate) fn forget_table_states(&self) {
        self.forget_known_tables();
        let mut link = self.kept_measures.borrow_mut();
        link.resets += 1;
        link.changed.clear();
        link.states.clear();
    }

    /// Called when a table is newly marked as nested or gets another row plan.
    pub(super) fn table_state_changed(&self, table: usize) {
        let mut link = self.kept_measures.borrow_mut();
        if link.pass.is_some() {
            link.changed.push(table);
        }
    }

    fn table_state(&self, table: usize) -> TableState {
        TableState {
            nested: self.nested_table_ptrs.borrow().contains(&table),
            rows: self
                .stored_frame_row_plans
                .borrow()
                .get(&table)
                .map(|rows| rows.as_slice().into()),
        }
    }

    fn table_states_digest(&self, tables: &[usize]) -> u64 {
        let mut link = self.kept_measures.borrow_mut();
        let at = (link.resets, link.changed.len());
        if let Some((_, digest)) = link.states.get(&tables[0]).filter(|(then, _)| *then == at) {
            return *digest;
        }
        let nested = self.nested_table_ptrs.borrow();
        let plans = self.stored_frame_row_plans.borrow();
        let mut hasher = Fold::new();
        for table in tables {
            nested.contains(table).hash(&mut hasher);
            match plans.get(table) {
                Some(rows) => {
                    rows.len().hash(&mut hasher);
                    for row in rows {
                        row.to_bits().hash(&mut hasher);
                    }
                }
                None => usize::MAX.hash(&mut hasher),
            }
        }
        let digest = hasher.finish();
        link.states.insert(tables[0], (at, digest));
        digest
    }

    /// The place of a cell among those of its table. None for a temporary copy of a cell.
    pub(super) fn cell_place(table: &Table, cell: &Cell) -> Option<usize> {
        let offset =
            (std::ptr::from_ref(cell) as usize).checked_sub(table.cells.as_ptr() as usize)?;
        let place = offset / std::mem::size_of::<Cell>();
        std::ptr::eq(table.cells.get(place)?, cell).then_some(place)
    }

    /// None for a temporary copy of a table: it is not the source of its address.
    pub(super) fn kept_slot(
        &self,
        table: &Table,
        styles: &ResolvedStyleSet,
        question: Question,
    ) -> Option<KeptSlot> {
        let (generations, known) = {
            let link = self.kept_measures.borrow();
            let pass = link.pass.as_ref()?;
            (Arc::clone(&pass.generations), Arc::clone(&pass.known))
        };
        let contents = {
            let overlay = self.render_normalization.borrow();
            if !overlay.owns_source(table) {
                return None;
            }
            Digest {
                known: &known,
                overlay: &overlay,
                moved: false,
            }
            .table(table, 0)?
        };
        let mut about = Fold::new();
        contents.digest.hash(&mut about);
        self.table_states_digest(&contents.tables).hash(&mut about);
        self.hash_measuring_context(styles, &mut about);
        let mut asked = Fold::new();
        match question {
            Question::CellUnits(cell) => (0_u8, cell).hash(&mut asked),
            Question::RowHeights { relaxed_pad } => (1_u8, relaxed_pad).hash(&mut asked),
            Question::WholeRow(row, purpose) => {
                (2_u8, row, matches!(purpose, CutHeight::Capacity)).hash(&mut asked);
            }
        }
        let link = self.kept_measures.borrow();
        Some(KeptSlot {
            generations,
            key: (about.finish(), asked.finish()),
            tables: contents.tables,
            started: (link.resets, link.changed.len()),
        })
    }

    /// The place for the lines of one paragraph of a cell. An edit in a cell changes the key of its own paragraph and
    /// not the keys of the others. None for a temporary copy of a cell.
    fn kept_lines_slot(
        &self,
        cell: &Cell,
        paragraph: &Paragraph,
        inner_width: f64,
        styles: &ResolvedStyleSet,
    ) -> Option<KeptSlot> {
        let (generations, known) = {
            let link = self.kept_measures.borrow();
            let pass = link.pass.as_ref()?;
            (Arc::clone(&pass.generations), Arc::clone(&pass.known))
        };
        let mut about = Fold::new();
        let mut tables = Vec::new();
        {
            let overlay = self.render_normalization.borrow();
            if !overlay.owns_source(cell) {
                return None;
            }
            let digest = Digest {
                known: &known,
                overlay: &overlay,
                moved: false,
            };
            digest.paragraph(paragraph, 1, &mut tables, &mut about)?;
            for control in &paragraph.controls {
                if let Control::Table(table) = control {
                    let inner = digest.table(table, 2)?;
                    self.table_states_digest(&inner.tables).hash(&mut about);
                }
            }
        }
        self.hash_measuring_context(styles, &mut about);
        let mut asked = Fold::new();
        (3_u8, cell.text_direction, cell.line_wrap).hash(&mut asked);
        inner_width.to_bits().hash(&mut asked);
        let link = self.kept_measures.borrow();
        Some(KeptSlot {
            generations,
            key: (about.finish(), asked.finish()),
            tables: tables.into(),
            started: (link.resets, link.changed.len()),
        })
    }

    /// The lines of one paragraph for the units of its cell.
    pub(super) fn kept_cell_unit_paragraph(
        &self,
        cell: &Cell,
        paragraph: &Paragraph,
        inner_width: f64,
        styles: &ResolvedStyleSet,
    ) -> Arc<ComposedParagraph> {
        let slot = self.kept_lines_slot(cell, paragraph, inner_width, styles);
        let kept = slot.as_ref().and_then(|slot| self.kept_answer(slot));
        if let Some(Answer::Lines(lines)) = kept {
            // The counter is for paragraphs without lines from an earlier measurement.
            let link = self.kept_measures.borrow();
            let new = |parts: &Parts| slot.is_some_and(|slot| parts.new_lines.contains(&slot.key));
            if link.parts.as_ref().is_some_and(new) {
                crate::diagnostics::perf_counters::record_cell_unit_paragraphs(1);
            }
            return lines;
        }
        crate::diagnostics::perf_counters::record_cell_unit_paragraphs(1);
        let lines = Arc::new(self.compose_cell_unit_paragraph(
            paragraph,
            cell.text_direction,
            cell.line_wrap == crate::model::table::CELL_LINE_WRAP_SQUEEZE,
            inner_width,
            styles,
        ));
        if let Some(slot) = slot {
            if let Some(parts) = &mut self.kept_measures.borrow_mut().parts {
                parts.new_lines.insert(slot.key);
            }
            self.keep_answer(slot, Answer::Lines(lines.clone()));
        }
        lines
    }

    /// State of this engine, outside of the table, that measuring can read.
    fn hash_measuring_context(&self, styles: &ResolvedStyleSet, hasher: &mut impl Hasher) {
        self.profile.get().hash(hasher);
        self.section_column_spacing_hu.get().hash(hasher);
        let (x, y, width, height) = self.current_body_area.get();
        for value in [
            self.dpi,
            x,
            y,
            width,
            height,
            self.current_paper_width.get(),
            self.current_paper_origin_x.get(),
            self.current_page_height.get(),
        ] {
            value.to_bits().hash(hasher);
        }
        let frame = self.cell_object_size_frame.get();
        frame.is_some().hash(hasher);
        if let Some(frame) = frame {
            frame.paper_width.to_bits().hash(hasher);
            frame.paper_height.to_bits().hash(hasher);
            frame.page_width.to_bits().hash(hasher);
            frame.page_height.to_bits().hash(hasher);
        }
        self.use_hwp3_origin_flow_spacing_before.get().hash(hasher);
        self.declared_trust_allowed.get().hash(hasher);
        self.uniform_filler_ladder.get().hash(hasher);
        self.cell_has_square_float.get().hash(hasher);
        self.show_control_codes.get().hash(hasher);
        styles.section_tab_key().hash(hasher);
    }

    pub(super) fn kept_answer(&self, slot: &KeptSlot) -> Option<Answer> {
        let kept = lock(&slot.generations).answer(slot.key)?;
        if let Some(parts) = &mut self.kept_measures.borrow_mut().parts {
            parts.used.push(Arc::clone(&kept));
        }
        for (place, state) in &kept.left_behind {
            let table = slot.tables[*place];
            if state.nested && self.nested_table_ptrs.borrow_mut().insert(table) {
                self.table_state_changed(table);
            }
            if let Some(rows) = &state.rows {
                self.set_stored_frame_rows(table, rows);
            }
        }
        self.declared_trust_allowed.set(kept.declared_trust_allowed);
        Some(kept.answer.clone())
    }

    /// Collects the answers that the units of a cell are made from. `end_parts` needs the result.
    pub(super) fn begin_parts(&self) -> Option<Parts> {
        (self.kept_measures.borrow_mut().parts).replace(Parts::default())
    }

    pub(super) fn end_parts(&self, outer: Option<Parts>) -> Vec<Arc<Kept>> {
        let mut parts = std::mem::replace(&mut self.kept_measures.borrow_mut().parts, outer)
            .unwrap_or_default()
            .used;
        parts.sort_unstable_by_key(Arc::as_ptr);
        parts.dedup_by(|a, b| Arc::ptr_eq(a, b));
        parts
    }

    pub(super) fn keep_answer(&self, slot: KeptSlot, answer: Answer) {
        self.keep_answer_with_parts(slot, answer, Vec::new());
    }

    pub(super) fn keep_answer_with_parts(
        &self,
        slot: KeptSlot,
        answer: Answer,
        parts: Vec<Arc<Kept>>,
    ) {
        let mut left_behind = Vec::new();
        {
            let link = self.kept_measures.borrow();
            let (resets, start) = slot.started;
            if link.resets != resets {
                return;
            }
            let mut changed = link.changed[start..].to_vec();
            changed.sort_unstable();
            changed.dedup();
            if !changed.is_empty() {
                let places: HashMap<usize, usize> = slot
                    .tables
                    .iter()
                    .enumerate()
                    .map(|(place, table)| (*table, place))
                    .collect();
                for table in changed {
                    // It left something behind outside of the table: ask again next time.
                    let Some(place) = places.get(&table) else {
                        return;
                    };
                    left_behind.push((*place, self.table_state(table)));
                }
            }
        }
        let kept = Arc::new(Kept {
            answer,
            parts,
            left_behind,
            declared_trust_allowed: self.declared_trust_allowed.get(),
        });
        if let Some(parts) = &mut self.kept_measures.borrow_mut().parts {
            parts.used.push(Arc::clone(&kept));
        }
        let mut generations = lock(&slot.generations);
        generations.alive.insert(slot.key, Arc::downgrade(&kept));
        generations.answers.insert(slot.key, kept);
    }
}
