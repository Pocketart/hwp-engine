//! Compares the states of two layouts of a section: the one before an edit and the one after it.
//!
//! If the states are the same at the start of the same paragraph, then the rest of the pages is the
//! same too. The edit can move paragraphs and pages. So an index in the old state must first follow
//! the edit. An index of a paragraph that the edit changed has no place in the new state, and then
//! the states are not the same.
//!
//! Each structure is taken apart here without `..`, and each field has a kind. Thus a new field of
//! the state is an error of the compiler until somebody says what it is.
use super::data::{DeferredTableTerminalGap, PendingParagraphOrigin, StateView};
use super::empty_run::SavedEmptyRun;
use super::endnote_paragraphs::EndnoteParagraphs;
use super::notes::DeferredBodyFootnote;
use super::paragraph_fragment::ParagraphFragmentBounds;
use super::shared::SharedCount;
use super::TypesetState;
use crate::model::page::ColumnDirection;
use crate::model::provenance::LayoutCompatibilityProfile;
use crate::model::same::{same_by_eq, same_struct, Same};
use crate::renderer::composer::{
    CharOverlapInfo, ComposedLine, ComposedParagraph, ComposedTextRun, InlineControl,
    InlineControlType,
};
use crate::renderer::float_placement::{
    FloatPushedFirstLine, InlineBoxPlacement, ParagraphFloatPlacement, StoredColumnFrame,
    StoredColumnTopSpacing, StoredLineLaneProbe,
};
use crate::renderer::footnote_frames::Reservation;
use crate::renderer::inline_flow::InlineFlowPlan;
use crate::renderer::layout_frame::FrameExclusion;
use crate::renderer::page_layout::{LayoutRect, PageLayoutInfo};
use crate::renderer::pagination::{
    ColumnContent, EndnoteRef, FootnoteFragment, FootnoteRef, FootnoteSource, OverlayContinuation,
    OverlayCut, PageContent, PageItem, ParagraphOrigin, TableFootnotePathEntry, WrapAnchorRef,
    WrapAroundPara,
};
use crate::renderer::shaping_paragraph::HorizontalShapingLineOutcome;
use crate::renderer::typeset::controls::shape_flow::TableHostShapeFlow;
use crate::renderer::typeset::{
    DeferredSquarePictureControl, DeferredStoredFrameControl, DeferredStoredFrameKind,
    DeferredTableControl, NativeHwp5FootnoteFragmentSplit, OwnLineNote, VisibleFloatExclusion,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::Hash;

/// Where the paragraphs and pages of the old layout are in the new one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moved {
    /// The edit changed the old paragraphs from `first` to before `end`.
    pub first: usize,
    pub end: usize,
    pub paragraphs: isize,
    /// The layouts have this many pages in common at the start.
    pub common_pages: usize,
    /// What the layouts have at the point where they are compared.
    pub old: SharedCount,
    pub new: SharedCount,
}

impl Moved {
    pub(crate) fn paragraph(&self, index: usize) -> Option<usize> {
        if index < self.first {
            Some(index)
        } else if index >= self.end {
            index.checked_add_signed(self.paragraphs)
        } else {
            None
        }
    }

    /// A rule compares an older page with the current one. So the pages keep their distance to the
    /// point where the layouts are compared, except those that both layouts have in common.
    fn page(&self, index: usize) -> Option<usize> {
        if index <= self.common_pages && index < self.old.pages {
            return Some(index);
        }
        index.checked_add_signed(self.pages())
    }

    /// How far the pages after the edit move.
    pub(crate) fn pages(&self) -> isize {
        self.new.pages as isize - self.old.pages as isize
    }
}

/// What a field means, and thus how it follows the edit.
trait Kind<T> {
    fn same(moved: &Moved, old: &T, new: &T) -> bool;
    /// False: the value has no place in the new layout.
    fn follow(moved: &Moved, value: &mut T) -> bool;
}

/// A value that does not name a paragraph or a page.
struct Value;
/// The index of a paragraph of the section.
struct ParagraphIndex;
/// The index of a page of the section, or a count of pages.
struct PageIndex;
/// A layout of a page. It can depend on an odd or even page.
struct PageFrame;
/// Must be empty. The comparison does not know how to compare it.
struct Empty;
/// Something that this comparison leaves to its caller.
struct Separate;
/// A structure of this file.
struct Parts;
struct Each<K>(K);
struct Members<K>(K);
struct Keyed<K, V>(K, V);

trait Parted {
    fn same(&self, new: &Self, moved: &Moved) -> bool;
    fn follow(&mut self, moved: &Moved) -> bool;
}

impl<T: Same> Kind<T> for Value {
    fn same(_: &Moved, old: &T, new: &T) -> bool {
        old.same(new)
    }
    fn follow(_: &Moved, _: &mut T) -> bool {
        true
    }
}

impl<T> Kind<T> for Separate {
    fn same(_: &Moved, _: &T, _: &T) -> bool {
        true
    }
    fn follow(_: &Moved, _: &mut T) -> bool {
        true
    }
}

impl Kind<usize> for ParagraphIndex {
    fn same(moved: &Moved, old: &usize, new: &usize) -> bool {
        moved.paragraph(*old) == Some(*new)
    }
    fn follow(moved: &Moved, value: &mut usize) -> bool {
        moved
            .paragraph(*value)
            .map(|place| *value = place)
            .is_some()
    }
}

impl Kind<usize> for PageIndex {
    fn same(moved: &Moved, old: &usize, new: &usize) -> bool {
        moved.page(*old) == Some(*new)
    }
    fn follow(moved: &Moved, value: &mut usize) -> bool {
        moved.page(*value).map(|place| *value = place).is_some()
    }
}

impl Kind<u32> for PageIndex {
    fn same(moved: &Moved, old: &u32, new: &u32) -> bool {
        moved.page(*old as usize) == Some(*new as usize)
    }
    fn follow(moved: &Moved, value: &mut u32) -> bool {
        let place = moved
            .page(*value as usize)
            .and_then(|place| place.try_into().ok());
        place.map(|place| *value = place).is_some()
    }
}

impl Kind<PageLayoutInfo> for PageFrame {
    fn same(moved: &Moved, old: &PageLayoutInfo, new: &PageLayoutInfo) -> bool {
        PageFrame::follow(moved, &mut old.clone()) && old.same(new)
    }
    fn follow(moved: &Moved, value: &mut PageLayoutInfo) -> bool {
        moved.pages() % 2 == 0 || value.column_direction != ColumnDirection::Mirror
    }
}

impl<T: Parted> Kind<T> for Parts {
    fn same(moved: &Moved, old: &T, new: &T) -> bool {
        old.same(new, moved)
    }
    fn follow(moved: &Moved, value: &mut T) -> bool {
        value.follow(moved)
    }
}

macro_rules! empty {
    ($(<$($param:ident),*> $type:ty => $empty:ident),* $(,)?) => {$(
        impl<$($param),*> Kind<$type> for Empty {
            fn same(_: &Moved, old: &$type, new: &$type) -> bool {
                old.$empty() && new.$empty()
            }
            fn follow(_: &Moved, value: &mut $type) -> bool {
                value.$empty()
            }
        }
    )*};
}

empty! {
    <T> Option<T> => is_none,
    <T> Vec<T> => is_empty,
    <K, V> HashMap<K, V> => is_empty,
    <> EndnoteParagraphs => is_empty,
}

macro_rules! each {
    ($($list:ident),*) => {$(
        impl<T, K: Kind<T>> Kind<$list<T>> for Each<K> {
            fn same(moved: &Moved, old: &$list<T>, new: &$list<T>) -> bool {
                old.iter().count() == new.iter().count()
                    && old.iter().zip(new.iter()).all(|(old, new)| K::same(moved, old, new))
            }
            fn follow(moved: &Moved, value: &mut $list<T>) -> bool {
                value.iter_mut().all(|value| K::follow(moved, value))
            }
        }
    )*};
}

each!(Option, Vec, VecDeque);

macro_rules! sets {
    ($($set:ident: $($bound:ident)+),*) => {$(
        impl<T: Clone + $($bound +)+, K: Kind<T>> Kind<$set<T>> for Members<K> {
            fn same(moved: &Moved, old: &$set<T>, new: &$set<T>) -> bool {
                old.len() == new.len()
                    && old.iter().all(|value| {
                        let mut value = value.clone();
                        K::follow(moved, &mut value) && new.contains(&value)
                    })
            }
            fn follow(moved: &Moved, value: &mut $set<T>) -> bool {
                let mut all = true;
                *value = std::mem::take(value)
                    .into_iter()
                    .map(|mut value| {
                        all &= K::follow(moved, &mut value);
                        value
                    })
                    .collect();
                all
            }
        }
    )*};
}

sets!(HashSet: Eq Hash, BTreeSet: Ord);

macro_rules! maps {
    ($($map:ident: $($bound:ident)+),*) => {$(
        impl<A: Clone + $($bound +)+, B, K: Kind<A>, V: Kind<B>> Kind<$map<A, B>> for Keyed<K, V> {
            fn same(moved: &Moved, old: &$map<A, B>, new: &$map<A, B>) -> bool {
                old.len() == new.len()
                    && old.iter().all(|(key, old)| {
                        let mut key = key.clone();
                        K::follow(moved, &mut key)
                            && new.get(&key).is_some_and(|new| V::same(moved, old, new))
                    })
            }
            fn follow(moved: &Moved, value: &mut $map<A, B>) -> bool {
                let mut all = true;
                *value = std::mem::take(value)
                    .into_iter()
                    .map(|(mut key, mut value)| {
                        all &= K::follow(moved, &mut key) && V::follow(moved, &mut value);
                        (key, value)
                    })
                    .collect();
                all
            }
        }
    )*};
}

maps!(HashMap: Eq Hash, BTreeMap: Ord);

macro_rules! tuples {
    ($(($($kind:ident $type:ident $place:tt),+)),+ $(,)?) => {$(
        impl<$($type, $kind: Kind<$type>),+> Kind<($($type,)+)> for ($($kind,)+) {
            fn same(moved: &Moved, old: &($($type,)+), new: &($($type,)+)) -> bool {
                $($kind::same(moved, &old.$place, &new.$place))&&+
            }
            fn follow(moved: &Moved, value: &mut ($($type,)+)) -> bool {
                $($kind::follow(moved, &mut value.$place))&&+
            }
        }
    )+};
}

tuples! {
    (KA A 0, KB B 1),
    (KA A 0, KB B 1, KC C 2),
    (KA A 0, KB B 1, KC C 2, KD D 3),
    (KA A 0, KB B 1, KC C 2, KD D 3, KE E 4, KF F 5, KG G 6),
}

macro_rules! parts {
    ($($type:ident { $($field:ident: $kind:ty),* $(,)? })*) => {$(
        impl Parted for $type {
            fn same(&self, new: &Self, moved: &Moved) -> bool {
                let Self { $($field),* } = self;
                $(<$kind as Kind<_>>::same(moved, $field, &new.$field))&&*
            }
            fn follow(&mut self, moved: &Moved) -> bool {
                let Self { $($field),* } = self;
                $(<$kind as Kind<_>>::follow(moved, $field))&&*
            }
        }
    )*};
}

type P = ParagraphIndex;
/// A control of a paragraph, or a line or a part of it.
type InParagraph = (P, Value);

parts! {
    // The first fields are the ones that differ most often.
    StateView {
        current_height: Value,
        vpos_page_base: Value,
        vpos_lazy_base: Value,
        current_items: Each<Parts>,
        current_column: Value,
        current_footnote_height: Value,
        deferred_table_successor_start: Each<P>,
        page_band_host_line: Each<(P, Value, Value, Value)>,
        pending_table_terminal_gap: Each<Parts>,
        // `goes_on_as` compares them.
        pages: Separate,
        stored_paragraph_boundary_carry: Each<InParagraph>,
        text_moved_by_an_edit: Value,
        // `SharedLayout` has the lists that grow with the section.
        paragraph_fragment_content_bottoms: Separate,
        saved_empty_run: Each<Parts>,
        empty_prefix_consumed_reset: Value,
        current_start_height: Value,
        stored_initial_column_band: Value,
        current_endnote_flow: Value,
        column_had_compact_endnote_rewind: Value,
        prev_body_bottom_vpos: Value,
        flow_underrun: Value,
        hangul2024_reclaimed: Value,
        hangul2024_spill_para: Each<P>,
        stored_ladder_spacing_omitted: Value,
        omit_fresh_recalc_doc: Value,
        ladder_band_floor: Value,
        block_table_growth_page: Each<PageIndex>,
        current_ladder_band_tables: Each<InParagraph>,
        col_count: Value,
        layout: PageFrame,
        section_index: Value,
        square_band_bottom: Value,
        square_band_top: Value,
        square_band_source_pen: Value,
        footnote_placement: Value,
        footnote_frames: Value,
        deferred_body_footnotes: Each<Parts>,
        own_line_notes: Each<Parts>,
        note_refold: Empty,
        line_registered_notes: Members<InParagraph>,
        current_footnote_body_bottom_reserved: Value,
        deferred_hwpx_note_body: Value,
        current_bottom_fixed_exclusion: Value,
        bottom_fixed_consumed_flow: Value,
        current_bottom_fixed_band_bottom: Value,
        page_has_page_abs_top_table: Value,
        defer_host_line_item_para: Each<P>,
        is_first_footnote_on_page: Value,
        current_page_has_footnote_separator: Value,
        footnote_separator_overhead: Value,
        footnote_between_notes_margin: Value,
        current_zone_y_offset: Value,
        current_zone_layout: Each<PageFrame>,
        on_first_multicolumn_page: Value,
        pending_body_wide_top_reserve: Value,
        stored_square_section_flow: Value,
        visible_float_exclusions: Each<Parts>,
        page_anchored_bands: Each<Parts>,
        page_band_flow_starts: Keyed<P, Value>,
        unstored_square_boxes: Each<(PageIndex, Value, P, Value, Value, Value, Value)>,
        side_wrap_exclusions: Keyed<InParagraph, Value>,
        unwitnessed_side_wraps: Members<InParagraph>,
        inline_placements: Keyed<InParagraph, Value>,
        inline_flow_plans: Keyed<P, Value>,
        computed_paragraphs: Keyed<P, Value>,
        paragraph_origins: Keyed<P, Parts>,
        pending_paragraph_origins: Each<Parts>,
        host_compositions: Keyed<P, Value>,
        stored_paragraph_flow_ends: Keyed<P, Value>,
        stored_column_top_spacings: Keyed<P, Value>,
        paragraph_float_placements: Keyed<InParagraph, Value>,
        float_pushed_line_spacings: Keyed<P, Value>,
        inline_box_flow_bottom: Value,
        deferred_table_controls: Each<Parts>,
        deferred_column_shapes: Each<(P, Value, Value)>,
        deferred_next_page_square_pictures: Each<Parts>,
        stored_reset_note_fragments: Each<InParagraph>,
        deferred_next_page_stored_frames: Each<Parts>,
        deferred_next_column_stored_frames: Each<Parts>,
        deferred_source_frame_body_pages: Keyed<P, PageIndex>,
        page_start_stored_frames: Each<Parts>,
        page_start_square_pictures: Each<Parts>,
        cascaded_pile_pictures: Each<InParagraph>,
        page_start_pile_pictures: Each<InParagraph>,
        fragment_queued_table_footnotes: Members<InParagraph>,
        reset_vpos_after_queued_table_footnote_page: Value,
        prefilled_paras: Members<P>,
        prefilled_line_prefixes: Keyed<P, Value>,
        pre_emitted_host_paras: Members<P>,
        pre_emitted_host_tails: Keyed<P, Value>,
        restart_block_table_para: Each<P>,
        block_table_restarted_at: Each<(P, PageIndex, Value)>,
        pre_emitted_host_heights: Keyed<P, Value>,
        pre_emitted_host_content_heights: Keyed<P, Value>,
        skip_safety_margin_once: Value,
        tail_saved_bounds_once: Value,
        strict_plain_text_fit_after_empty_host_float_once: Value,
        profile: Value,
        has_stored_line_segs: Value,
        hide_empty_line: Value,
        hidden_empty_lines: Value,
        hidden_line_reflow_active: Value,
        hidden_empty_paras: Separate,
        page_tail_spilled_floats: Members<InParagraph>,
        endnotes: Each<Parts>,
        endnote_paragraphs: Empty,
        reissued_endnote_rows: Empty,
        endnote_para_sources: Empty,
        endnote_para_base: Empty,
        endnote_measured_tables: Empty,
        endnote_between_notes_hu: Value,
        endnote_separator_above_hu: Value,
        endnote_separator_below_hu: Value,
        wrap_around_cs: Value,
        wrap_synth_rects: Each<(Value, Value, Value, Value)>,
        wrap_around_sw: Value,
        wrap_around_table_para: P,
        wrap_around_any_seg: Value,
        wrap_around_stored_flow: Value,
        stored_flow_wrap_host: Each<P>,
        wrap_around_derived_band: Value,
        behind_float_table_para: Each<P>,
        next_para_first_stored_vpos: Value,
        prev_para_stored_end_vpos: Value,
        stored_ladder_keeps_empty_line: Value,
        next_para_lane_probe: Value,
        next_para_is_empty_float_table_anchor: Value,
        next_para_is_plain_text: Value,
        behind_pending_absorbs: Each<Parts>,
        overlay_shape_shortcut_para: Each<P>,
        pending_overlay_continuations: Each<Parts>,
        current_column_overlay_continuations: Each<Parts>,
        current_column_overlay_cuts: Each<(P, Value, Value)>,
        current_column_wrap_around_paras: Each<Parts>,
        current_column_wrap_anchors: Keyed<P, Parts>,
        current_zone_column_type: Value,
        balanced_page: Separate,
        own_columns: Value,
        balanced_band: Separate,
        current_zone_design_spacing_px: Value,
        current_zone_plain_text: Value,
        vpos_stored_column_origin: Value,
        vpos_page_base_stored: Value,
        vpos_ladder_dirty: Value,
        vpos_compacted_stored_delta: Value,
        vpos_snapped_flow_start: Each<InParagraph>,
        vpos_snapped_flow_page: Each<(PageIndex, Value)>,
        rejected_stored_forward_origin: Each<InParagraph>,
        vpos_rejected_gap_hu: Value,
        synthetic_forward_rejected_hu: Value,
        vpos_rebased_after_unstored_forward: Value,
        vpos_prev_layout_para: Each<P>,
        vpos_prev_partial_table: Value,
        vpos_col_anchor: Value,
        skip_spacing_before_prededuct: Value,
        vpos_prev_trimmed_sb_px: Value,
    }
    DeferredTableTerminalGap { para_index: P, control_index: Value, flow_end: Value, page_index: PageIndex, column_index: Value }
    PendingParagraphOrigin { paragraph_index: P, spacing_before: Value, flow_start: Value, flow_end: Value }
    SavedEmptyRun { first: P, reset: P, page: PageIndex }
    DeferredBodyFootnote { note: Parts, height: Value, lines: Value, width: Value, source: Value }
    OwnLineNote { para_index: P, line: Value, control_index: Value, number: Value, content_height: Value, lines: Value, stored_split: Value, source: Value }
    VisibleFloatExclusion { para_index: P, top: Value, bottom: Value }
    ParagraphOrigin { paragraph_index: P, spacing_before: Value, source_vpos_base: Value, flow_start: Value, flow_end: Value }
    DeferredTableControl { para_index: P, before_break: Each<P>, control_index: Value, is_first_placed: Value, is_last_placed: Value, para_start_height: Value }
    DeferredSquarePictureControl { para_index: P, control_index: Value, wrap_target_para_indices: Each<P>, wrap_anchor: Parts }
    DeferredStoredFrameControl { target_page: Each<PageIndex>, kind: Value, para_index: P, control_index: Value, placement: Value, following_body_para_index: Each<P> }
    EndnoteRef { number: Value, section_index: Value, para_index: P, control_index: Value, cell_path: Value }
    WrapAroundPara { para_index: P, table_para_index: P, has_text: Value, start_line: Value, end_line: Value }
    WrapAnchorRef { anchor_para_index: P, anchor_cs: Value, anchor_sw: Value, band_y_range: Value }
    OverlayContinuation { para_index: P, control_index: Value, start_row: Value, start_cut: Value, start_row_height: Value, reserve_px: Value }
    FootnoteRef { column_index: Value, number: Value, source: Parts, fragment: Value }
    // The last steps for all pages of the section fill the fields that are empty here.
    PageContent {
        page_index: PageIndex,
        page_number: Value,
        section_index: Value,
        layout: PageFrame,
        column_contents: Each<Parts>,
        active_header: Empty,
        active_footer: Empty,
        page_number_restarted: Value,
        page_number_pos: Empty,
        page_hide: Empty,
        footnotes: Each<Parts>,
        active_master_page: Empty,
        extra_master_pages: Empty,
        ladder_band_tables: Each<InParagraph>,
    }
    ColumnContent {
        column_index: Value,
        start_height: Value,
        used_height: Value,
        items: Each<Parts>,
        paragraph_origins: Keyed<P, Parts>,
        computed_paragraphs: Keyed<P, Value>,
        host_compositions: Keyed<P, Value>,
        stored_paragraph_flow_ends: Keyed<P, Value>,
        stored_column_top_spacings: Keyed<P, Value>,
        paragraph_float_placements: Keyed<InParagraph, Value>,
        float_pushed_line_spacings: Keyed<P, Value>,
        page_band_flow_starts: Keyed<P, Value>,
        inline_flow_plans: Keyed<P, Value>,
        inline_placements: Keyed<InParagraph, Value>,
        endnote_flow: Value,
        zone_layout: Each<PageFrame>,
        zone_y_offset: Value,
        wrap_around_paras: Each<Parts>,
        wrap_anchors: Keyed<P, Parts>,
        overlay_continuations: Each<Parts>,
        overlay_cuts: Each<(P, Value, Value)>,
    }
}

impl Parted for PageItem {
    fn same(&self, new: &Self, moved: &Moved) -> bool {
        let mut old = self.clone();
        old.follow(moved) && old == *new
    }
    fn follow(&mut self, moved: &Moved) -> bool {
        match self {
            Self::FullParagraph { para_index }
            | Self::PartialParagraph {
                para_index,
                start_line: _,
                end_line: _,
            }
            | Self::Table {
                para_index,
                control_index: _,
            }
            | Self::Shape {
                para_index,
                control_index: _,
            }
            | Self::PartialTable {
                para_index,
                control_index: _,
                start_row: _,
                end_row: _,
                is_continuation: _,
                start_cut: _,
                end_cut: _,
                is_block_split: _,
                start_cut_is_block: _,
                row_cursor_is_nested: _,
                end_row_height_override: _,
                start_row_height_override: _,
                remaining_child_row: _,
                straddle_row_relief: _,
                straddle_page_bands: _,
                fragment_row_heights: _,
                fragment_block_frames: _,
                nested_row_trims: _,
                end_row_owns_stored_frame: _,
            } => P::follow(moved, para_index),
            // Only the last steps of a section make this.
            Self::EndnoteSeparator {
                flow_origin: _,
                separator_length: _,
                margin_above: _,
                margin_below: _,
                line_type: _,
                line_width: _,
                color: _,
            } => false,
        }
    }
}

impl Parted for FootnoteSource {
    fn same(&self, new: &Self, moved: &Moved) -> bool {
        let mut old = self.clone();
        old.follow(moved) && old == *new
    }
    fn follow(&mut self, moved: &Moved) -> bool {
        match self {
            Self::Body {
                para_index,
                control_index: _,
            }
            | Self::TableCell {
                para_index,
                table_control_index: _,
                cell_index: _,
                cell_para_index: _,
                cell_control_index: _,
            }
            | Self::NestedTableCell {
                para_index,
                table_control_index: _,
                cell_path: _,
            }
            | Self::ShapeTextBox {
                para_index,
                shape_control_index: _,
                textbox_index: _,
                tb_para_index: _,
                tb_control_index: _,
            } => P::follow(moved, para_index),
        }
    }
}

// These have a comparison of all fields from `derive`.
same_by_eq!(
    CharOverlapInfo,
    FootnoteFragment,
    FrameExclusion,
    InlineBoxPlacement,
    InlineControlType,
    InlineFlowPlan,
    LayoutCompatibilityProfile,
    ParagraphFloatPlacement,
    StoredColumnFrame,
    StoredLineLaneProbe,
    TableFootnotePathEntry,
    DeferredStoredFrameKind,
);

same_struct! {
    LayoutRect { x, y, width, height }
    PageLayoutInfo { page_width, page_height, header_area, body_area, unmirrored_body_x, column_areas, column_direction, footnote_area, footer_area, dpi, separator_type, separator_width, separator_color, pagination_tolerance_px }
    Reservation { height, count, separator }
    ParagraphFragmentBounds { content_bottom, flow_end, last_line_spacing, stored_frame }
    StoredColumnTopSpacing { before, source_origin_hu }
    FloatPushedFirstLine { origin, spacing_before }
    TableHostShapeFlow { tac_separate_line_h, tac_separate_line_fit_h, non_tac_pushdown_h }
    OverlayCut { end_row, end_cut, end_row_height, owns_stored_frame, body_clip }
    NativeHwp5FootnoteFragmentSplit { prefix, prefix_height, suffix, suffix_height, force_next_page }
    ComposedParagraph { is_caption, lines, para_style_id, inline_controls, numbering_text, tac_controls, footnote_positions, tab_extended, frame_geometry, horizontal_shaping }
    ComposedLine { runs, line_height, baseline_distance, segment_width, column_start, line_spacing, has_line_break, char_start }
    ComposedTextRun { literal_soft_hyphen, literal_figure_space, unpaired_low_surrogate, text, char_style_id, lang_index, neutral_space_origin, char_overlap, footnote_marker, display_text, supplemental_metrics_blocked, inserted_control_text, space_metric, regenerated_font_metrics }
    InlineControl { line_index, control_index, control_type }
}

/// The kept layout and the new one share an outcome that did not change.
impl Same for HorizontalShapingLineOutcome {
    fn same(&self, _: &Self) -> bool {
        false
    }
}

impl TypesetState {
    /// `self` has only the pages from `closed` on, and `new` has all pages.
    pub(in crate::renderer::typeset) fn goes_on_as(
        &self,
        new: &Self,
        closed: usize,
        moved: &Moved,
    ) -> bool {
        let old = &self.data.value;
        let first = closed.checked_add_signed(moved.pages());
        let open = first.and_then(|first| new.data.value.pages.to_copy().get(first..));
        open.is_some_and(|open| same_pages(old.pages.to_copy(), open, moved))
            && old.same(&new.data.value, moved)
    }

    pub(in crate::renderer::typeset) fn follow(&mut self, moved: &Moved) -> bool {
        let state = &mut *self.data;
        follow_pages(state.pages.of_a_kept_point(), moved) && state.follow(moved)
    }

    pub(in crate::renderer::typeset) fn take_notes(&mut self) -> StateNotes {
        let state = &mut self.data.value;
        StateNotes {
            read: state.pages.take_read(),
            changed: state.pages.take_changed(),
            paragraph: (state.paragraph_fragment_content_bottoms.take_touched())
                .min(state.hidden_empty_paras.take_touched()),
        }
    }
}

/// What the rules used of the older part of the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StateNotes {
    /// The first page that a rule read, and the first one that a rule changed.
    pub read: usize,
    pub changed: usize,
    /// The first paragraph that a rule used in one of the lists of `SharedLayout`.
    pub paragraph: usize,
}

impl StateNotes {
    pub(crate) const NOTHING: Self = Self {
        read: usize::MAX,
        changed: usize::MAX,
        paragraph: usize::MAX,
    };

    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            read: self.read.min(other.read),
            changed: self.changed.min(other.changed),
            paragraph: self.paragraph.min(other.paragraph),
        }
    }

    pub(crate) fn follow(&mut self, moved: &Moved) {
        for page in [&mut self.read, &mut self.changed] {
            if *page != usize::MAX {
                *page = page.saturating_add_signed(moved.pages());
            }
        }
        // A place in the changed part counts as its start.
        if self.paragraph != usize::MAX {
            self.paragraph = moved.paragraph(self.paragraph).unwrap_or(moved.first);
        }
    }
}

/// The old pages are the first argument.
pub(crate) fn same_pages(old: &[PageContent], new: &[PageContent], moved: &Moved) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(old, new)| old.same(new, moved))
}

pub(crate) fn follow_pages(pages: &mut [PageContent], moved: &Moved) -> bool {
    pages.iter_mut().all(|page| page.follow(moved))
}
