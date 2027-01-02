//! Exact comparison of the document model.
//!
//! `PartialEq` of some model types leaves out fields that a file keeps, and `0.0 == -0.0`.
//! Undo snapshots and kept styles need more: two equal values must give the same pages and
//! the same file. Each structure is taken apart here without `..`. A new field is thus an
//! error of the compiler until this comparison reads it.

use crate::model::bin_data::{
    BinData, BinDataBytes, BinDataCompression, BinDataContent, BinDataStatus, BinDataType,
};
use crate::model::border_paint::{CellBorderPaint, CellSide, OutsideCellBorderPaint};
use crate::model::control::{
    AutoNumber, AutoNumberType, Bookmark, CharOverlap, Control, DeclaredEquationFrameSource,
    Equation, Field, FieldType, FormObject, FormType, GuideResidue, HiddenComment, Hyperlink,
    IndexMark, NewNumber, PageHide, PageNumCtrl, PageNumberPos, PageStartsOn, Parameter,
    ParameterList, Ruby, UnknownControl,
};
use crate::model::document::{
    DocInfo, DocProperties, Document, FileHeader, HwpVersion, Preview, PreviewImage,
    PreviewImageFormat, RawRecord, Section, SectionDef, TrackedText,
};
use crate::model::edited_layout::{
    CorrectedSpaces, FoldedLines, FoldedParagraphs, KeptRows, MarkedParagraph, MovedParagraphs,
    ObjectLetters, OldPlaces, OwnHeights, OwnLines, RemeasuredTable, StateOfScreen,
};
use crate::model::footnote::{
    Endnote, Footnote, FootnoteNumbering, FootnotePlacement, FootnoteShape, NumberFormat,
};
use crate::model::header_footer::{Footer, Header, HeaderFooterApply, MasterPage};
use crate::model::hyperlink_format::OriginalFormat;
use crate::model::image::{
    CropInfo, EffectColor, EffectPoint, EffectRgb, ImageAttr, ImageEffect, Picture, PictureEffects,
    PictureShadow,
};
use crate::model::page::{
    BindingMethod, ColumnDef, ColumnDirection, ColumnType, PageBorderBasis, PageBorderFill,
    PageBorderUiBasis, PageDef,
};
use crate::model::paragraph::{
    CellGrid, CharShapeRef, ColumnBreakType, FieldRange, LineSeg, MarkerHead, MarkpenMark,
    NumberingMarker, NumberingRestart, OrphanFieldEnd, Paragraph, RangeTag, SpaceMetric, TitleMark,
};
use crate::model::provenance::{SourceFormat, SourceProvenance};
use crate::model::raw_provenance::{DocInfoRecordSeals, DocInfoSeal, SectionSeal};
use crate::model::section_tail::SectionTail;
use crate::model::shape::{
    ArcShape, Axis, Caption, CaptionDirection, CaptionVertAlign, ChartShape, ChartType,
    CommonObjAttr, ConnectorControlPoint, ConnectorData, CurveShape, DataSeries, DrawingObjAttr,
    DropCapStyle, EllipseShape, GroupShape, HorzAlign, HorzRelTo, Legend, LegendPosition,
    LineShape, LinkLineType, ObjectNumberingType, OleDrawingAspect, OlePreview, OlePreviewFormat,
    OleShape, PolygonAffineEditReference, PolygonShape, RectangleShape, ShapeComponentAttr,
    ShapeObject, SizeCriterion, StoredHwpShapeMargin, TextBox, TextFlow, TextWrap, VertAlign,
    VertRelTo,
};
use crate::model::style::{
    Alignment, BorderFill, BorderLine, BorderLineType, Bullet, CenterLine, CharShape, DiagonalLine,
    Fill, FillType, Font, GradientFill, HeadType, ImageFill, ImageFillMode, LineSpacingType,
    NativeFontProgram, Numbering, NumberingHead, ParaShape, ShapeBorderLine, SolidFill, Style,
    SubstFont, TabDef, TabItem, UnderlineType,
};
use crate::model::table::{
    Cell, HeightBeforeEdits, LayoutPageBreakCache, Table, TablePageBreak, TableZone, VerticalAlign,
};
use crate::model::text_clip::{ClipCommand, TextClipPath};
use crate::model::text_paint::TextPaint;
use crate::model::{Padding, Point};
use std::collections::HashMap;
use std::sync::Arc;

/// True only if each field of the two values is the same.
pub(crate) trait Same {
    fn same(&self, other: &Self) -> bool;

    fn same_slices(a: &[Self], b: &[Self]) -> bool
    where
        Self: Sized,
    {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same(b))
    }
}

macro_rules! same_by_eq {
    ($($type:ty),* $(,)?) => {$(
        impl Same for $type {
            #[inline]
            fn same(&self, other: &Self) -> bool {
                self == other
            }

            // For bytes this is one comparison of memory.
            fn same_slices(a: &[Self], b: &[Self]) -> bool {
                a == b
            }
        }
    )*};
}

macro_rules! same_struct {
    ($($type:ident { $($field:ident),* $(,)? })*) => {$(
        impl $crate::model::same::Same for $type {
            fn same(&self, other: &Self) -> bool {
                let Self { $($field),* } = self;
                $($crate::model::same::Same::same($field, &other.$field))&&*
            }
        }
    )*};
}

/// For a type that a snapshot stores in two parts. The first part has its own comparison.
macro_rules! same_struct_in_parts {
    ($type:ident, $first:ident { $($field:ident),* $(,)? } { $($rest:ident),* $(,)? }) => {
        impl $type {
            /// True if all fields are the same, except those of the second part.
            pub(crate) fn $first(&self, other: &Self) -> bool {
                let Self { $($field,)* $($rest: _,)* } = self;
                $($field.same(&other.$field))&&*
            }
        }

        impl Same for $type {
            fn same(&self, other: &Self) -> bool {
                self.$first(other) $(&& self.$rest.same(&other.$rest))*
            }
        }
    };
}

macro_rules! same_enum {
    ($($type:ident { $($variant:ident),* $(,)? })*) => {$(
        impl Same for $type {
            fn same(&self, other: &Self) -> bool {
                match self {
                    $(Self::$variant(a) => matches!(other, Self::$variant(b) if a.same(b)),)*
                }
            }
        }
    )*};
}

pub(crate) use {same_by_eq, same_struct};

impl Same for f32 {
    fn same(&self, other: &Self) -> bool {
        self.to_bits() == other.to_bits()
    }
}

impl Same for f64 {
    fn same(&self, other: &Self) -> bool {
        self.to_bits() == other.to_bits()
    }
}

impl<T: Same + ?Sized> Same for Box<T> {
    fn same(&self, other: &Self) -> bool {
        (**self).same(&**other)
    }
}

impl<T: Same> Same for Arc<T> {
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(self, other) || (**self).same(other)
    }
}

impl<T: Same> Same for Option<T> {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T: Same> Same for [T] {
    fn same(&self, other: &Self) -> bool {
        T::same_slices(self, other)
    }
}

impl<T: Same> Same for Vec<T> {
    fn same(&self, other: &Self) -> bool {
        self.as_slice().same(other.as_slice())
    }
}

impl<T: Same, const N: usize> Same for [T; N] {
    fn same(&self, other: &Self) -> bool {
        self.as_slice().same(other.as_slice())
    }
}

impl<A: Same, B: Same, C: Same> Same for (A, B, C) {
    fn same(&self, other: &Self) -> bool {
        self.0.same(&other.0) && self.1.same(&other.1) && self.2.same(&other.2)
    }
}

impl<A: Same, B: Same> Same for (A, B) {
    fn same(&self, other: &Self) -> bool {
        self.0.same(&other.0) && self.1.same(&other.1)
    }
}

same_by_eq!(
    bool,
    u8,
    u16,
    u32,
    u64,
    usize,
    i8,
    i16,
    i32,
    i64,
    char,
    String,
    Alignment,
    AutoNumberType,
    BinDataCompression,
    BinDataStatus,
    BinDataType,
    BindingMethod,
    BorderLineType,
    CaptionDirection,
    CaptionVertAlign,
    CellSide,
    CenterLine,
    ChartType,
    ColumnBreakType,
    ColumnDirection,
    ColumnType,
    DropCapStyle,
    FieldType,
    FillType,
    FootnoteNumbering,
    FootnotePlacement,
    FormType,
    HeadType,
    HeaderFooterApply,
    HorzAlign,
    HorzRelTo,
    ImageEffect,
    ImageFillMode,
    LegendPosition,
    LineSpacingType,
    LinkLineType,
    NativeFontProgram,
    NumberFormat,
    NumberingRestart,
    ObjectNumberingType,
    OleDrawingAspect,
    OlePreviewFormat,
    OriginalFormat,
    OutsideCellBorderPaint,
    PageBorderBasis,
    PageBorderUiBasis,
    PageStartsOn,
    PreviewImageFormat,
    SizeCriterion,
    SourceFormat,
    SpaceMetric,
    TablePageBreak,
    TextFlow,
    TextWrap,
    UnderlineType,
    VertAlign,
    VertRelTo,
    VerticalAlign
);

same_struct! {
    Document { header, doc_properties, doc_info, sections, preview, bin_data_content, extra_streams, hwpx_aux_entries, is_hwp3_variant, is_hwpx_variant, provenance, memo_parents }
    FileHeader { version, flags, compressed, encrypted, distribution, raw_data }
    DocProperties { raw_data, section_count, page_start_num, footnote_start_num, endnote_start_num, picture_start_num, table_start_num, equation_start_num, caret_list_id, caret_para_id, caret_char_pos }
    TrackedText { text_left_out, hidden_by }
    Section { section_def, paragraphs, trailing_lists, raw_stream, raw_provenance }
    Preview { image, text }
    BinDataContent { id, data, extension }
    SourceProvenance { format, hwp3_lineage, hwpx_lineage, hft_ascii_halfwidth_witnessed, stored_rows_before_hancom_2020, hancom_save_major }
    HwpVersion { major, minor, build, revision }
    BinData { raw_data, attr, data_type, compression, status, abs_path, rel_path, storage_id, extension }
    Font { raw_data, name, alt_type, is_embedded, bin_item_id_ref, resolved_bin_data_id, alt_name, type_info, default_name, subst_font, native_program }
    BorderFill { raw_data, attr, borders, diagonal, center_line, fill, three_d, break_cell_separate_line }
    CharShape { text_paint, raw_data, font_ids, ratios, spacings, relative_sizes, char_offsets, base_size, attr, italic, bold, underline_type, outline_type, shadow_type, shadow_offset_x, shadow_offset_y, text_color, underline_color, shade_color, shadow_color, border_fill_id, strike_color, strikethrough, subscript, superscript, emboss, engrave, emphasis_dot, underline_shape, strike_shape, kerning, use_font_space }
    TabDef { raw_data, attr, tabs, auto_tab_left, auto_tab_right }
    Numbering { raw_data, heads, level_formats, start_number, level_start_numbers, raw_para_heads }
    Bullet { raw_data, attr, width_adjust, text_distance, char_shape_id, bullet_char, image_bullet, hwpx_image_without_ref, image_data, check_bullet_char, raw_para_head }
    ParaShape { raw_data, attr1, margin_left, margin_right, indent, spacing_before, spacing_after, line_spacing, alignment, line_spacing_type, tab_def_id, numbering_id, border_fill_id, border_spacing, attr2, attr3, line_spacing_v2, head_type, para_level, hwpx_plain_para_margin, hwpx_plain_para_margin_physical, hwpx_default_horizontal_margins, break_latin_word }
    Style { raw_data, local_name, english_name, style_type, next_style_id, lang_id, para_shape_id, char_shape_id, lock_form }
    RawRecord { tag_id, level, data }
    DocInfoSeal { model_digest, raw_digest, record_seals }
    SectionDef { flags, column_spacing, line_grid, char_grid, default_tab_spacing, page_num, page_num_type, picture_num, table_num, equation_num, page_def, footnote_shape, endnote_shape, page_border_fill, hide_header, hide_footer, hide_master_page, hide_border, hide_fill, first_page_border, first_page_fill, hide_empty_line, text_direction, outline_numbering_id, memo_shape_id, raw_ctrl_extra, extra_page_border_fills, extra_child_records, master_pages, tracked }
    SectionTail { records, memo_seal, projection_seal }
    RemeasuredTable { paragraph, control, cell_text, body_shift }
    KeptRows { paragraph, control, heights, declared }
    ObjectLetters { paragraph, letters }
    MarkedParagraph { paragraph, marks }
    MovedParagraphs { first, paragraphs, by }
    OwnLines { paragraph, first_letter, lines }
    OldPlaces { paragraph, places }
    FoldedParagraphs { first, paragraphs, spaces }
    FoldedLines { paragraph, spaces }
    CorrectedSpaces { paragraph, first_letter, lines }
    OwnHeights { table, height, cells }
    StateOfScreen { rules, moved, own, marked, old_moved, old, folded, folded_lines, corrected, object_letters, heights, other_seals, edited_tables, measured, rows }
    SectionSeal { model_digest, raw_digest, from_viewtext, preserves_source_line_cache, positions_kept, always_saved_rules, opened_after_edit, state_of_screen }
    PreviewImage { format, data }
    SubstFont { face, font_type, is_embedded, bin_item_id_ref, resolved_bin_data_id }
    BorderLine { line_type, width, color }
    DiagonalLine { diagonal_type, width, color }
    Fill { fill_type, solid, gradient, image, alpha }
    TextPaint { fill, width_mpt, stroke_color, fill_alpha, stroke_alpha, line_join, miter_limit_milli }
    TabItem { position, tab_type, fill_type }
    NumberingHead { attr, width_adjust, text_distance, char_shape_id, number_format }
    DocInfoRecordSeals { props, bin_data, fonts, border_fills, char_shapes, tab_defs, numberings, bullets, para_shapes, styles }
    PageDef { width, height, margin_left, margin_right, margin_top, margin_bottom, margin_header, margin_footer, margin_gutter, pagination_bottom_tolerance, attr, landscape, binding }
    FootnoteShape { attr, number_format, user_char, prefix_char, suffix_char, start_number, separator_length, separator_margin_top, separator_margin_bottom, note_spacing, separator_line_type, separator_line_width, separator_color, numbering, placement, number_code_superscript, print_inline_after_text, raw_unknown, deco_chars_from_source }
    PageBorderFill { attr, spacing_left, spacing_right, spacing_top, spacing_bottom, border_fill_id, basis, ui_basis }
    MasterPage { apply_to, is_extension, overlap, replace_base, ext_flags, page_front, paragraphs, text_width, text_height, text_ref, num_ref, text_direction, hwpx_page_number, optional_page_number, raw_list_header }
    CharShapeRef { start_pos, char_shape_id }
    LineSeg { text_start, vertical_pos, line_height, text_height, baseline_distance, line_spacing, column_start, segment_width, tag }
    CellGrid { line, cell }
    RangeTag { start, end, tag }
    FieldRange { start_char_idx, end_char_idx, control_idx, end_field_id, inner_slot_count }
    OrphanFieldEnd { char_idx, begin_id_ref, field_id, begin_ctrl_id, memo_index }
    TitleMark { char_idx, ignore }
    MarkpenMark { char_idx, color, utf16_pos }
    SolidFill { background_color, pattern_color, pattern_type }
    GradientFill { gradient_type, angle, center_x, center_y, blur, step_center, colors, positions }
    ImageFill { fill_mode, brightness, contrast, effect, bin_data_id }
    ColumnDef { column_type, column_count, direction, same_width, spacing, widths, gaps, proportional_widths, separator_type, separator_width, separator_color, raw_attr }
    Table { attr, row_count, col_count, cell_spacing, padding, row_sizes, border_fill_id, zones, cells, cell_grid, page_break, repeat_header, caption, common, outer_margin_left, outer_margin_right, outer_margin_top, outer_margin_bottom, raw_ctrl_data, raw_ctrl_seal, raw_table_record_attr, raw_table_record_extra, layout_page_break_cache, rows_version, height_before_edits }
    HeightBeforeEdits { table, line }
    Picture { common, border_paint_fingerprint, shape_attr, border_color, border_width, border_attr, border_x, border_y, crop, padding, image_attr, href, border_opacity, instance_id, raw_picture_extra, effects, caption, img_dim, reverse, lock }
    Header { apply_to, paragraphs, raw_attr, raw_ctrl_extra, list_attr, text_width, text_height, text_ref, num_ref }
    Footer { apply_to, paragraphs, raw_attr, raw_ctrl_extra, list_attr, text_width, text_height, text_ref, num_ref }
    Footnote { number, paragraphs, before_decoration_letter, after_decoration_letter, number_shape, instance_id, list_header_property, decoration_is_user_char }
    Endnote { number, paragraphs, before_decoration_letter, after_decoration_letter, number_shape, instance_id, list_header_property, decoration_is_user_char }
    AutoNumber { number_type, format, superscript, assigned_number, number, user_symbol, prefix_char, suffix_char }
    NewNumber { number_type, number }
    PageNumberPos { format, position, user_symbol, prefix_char, suffix_char, dash_char }
    Bookmark { name }
    IndexMark { first_key, second_key }
    PageNumCtrl { page_starts_on }
    Hyperlink { url, text }
    Ruby { main_text, ruby_text, pos_type, align, sz_ratio, option, style_id_ref }
    CharOverlap { chars, border_type, inner_char_size, expansion, char_shape_ids, hwp_wire_chars }
    PageHide { hide_header, hide_footer, hide_master_page, hide_border, hide_fill, hide_page_num }
    HiddenComment { paragraphs }
    Equation { align_equation_rows_independently, common, caption, attr, script, font_size, color, baseline, unknown, eqedit, version_info, font_name, implicit_legacy_font, raw_ctrl_data, raw_ctrl_seal, unpositioned_host_frame_seal, legacy_source_frame_seal, implicit_source_frame }
    Field { field_type, command, properties, extra_properties, field_id, ctrl_id, raw_type, instance_id, ctrl_data_name, memo_index, memo_paragraphs, memo_text_direction, raw_parameters_xml, parameters, hyperlink_format, guide_residue }
    FormObject { common, form_type, name, caption, text, width, height, fore_color, back_color, value, enabled, properties }
    UnknownControl { ctrl_id, text_art_xml }
    MarkerHead { attr, width_adjust, text_distance, char_shape_id, reference_width_em }
    Padding { left, right, top, bottom }
    TableZone { start_col, start_row, end_col, end_row, border_fill_id }
    Cell { col, row, col_span, row_span, width, height, padding, border_fill_id, paragraphs, list_header_width_ref, text_direction, line_wrap, vertical_align, apply_inner_margin, is_header, raw_list_extra, field_name, dirty_flag }
    Caption { direction, vert_align, width, spacing, max_width, include_margin, paragraphs }
    CommonObjAttr { cell_frame_paint, cell_border_paint, outside_cell_border_paint, ctrl_id, attr, vertical_offset, horizontal_offset, width, height, z_order, margin, hwp_shadow_margin, instance_id, prevent_page_break, treat_as_char, flow_with_text, allow_overlap, affect_line_spacing, size_protect, hwp5_gen_shape_attr_bit28, vert_rel_to, vert_align, horz_rel_to, horz_align, text_wrap, text_flow, width_criterion, height_criterion, description, numbering_type, drop_cap_style, hwp5_header_ctrl_data, raw_extra, locked }
    LineShape { common, drawing, start, end, started_right_or_bottom, connector }
    RectangleShape { common, drawing, round_rate, x_coords, y_coords }
    EllipseShape { common, drawing, attr, center, axis1, axis2, start1, end1, start2, end2 }
    ArcShape { common, drawing, arc_type, center, axis1, axis2 }
    PolygonShape { common, drawing, points, affine_edit_reference, raw_trailing }
    CurveShape { common, drawing, points, segment_types }
    GroupShape { common, shape_attr, children, caption }
    ChartShape { common, drawing, chart_type, title, legend, x_axis, y_axis, series, raw_chart_data, caption }
    OleShape { common, drawing, extent_x, extent_y, flags, drawing_aspect, bin_data_id, preview, raw_tag_data, raw_tag_seal, caption, chart_id_ref, chart_switch_fallback, hwpx_ole_id }
    ShapeComponentAttr { ctrl_id, is_two_ctrl_id, offset_x, offset_y, group_level, local_file_version, original_width, original_height, original_width_was_zero, original_height_was_zero, current_width, current_height, current_width_was_zero, current_height_was_zero, flip, horz_flip, vert_flip, rotation_angle, rotate_image, rotation_center, raw_rendering, render_tx, render_ty, render_sx, render_sy, render_b, render_c, ctrl_data }
    ShapeBorderLine { color, width, attr, outline_style, alpha }
    CropInfo { left, top, right, bottom }
    ImageAttr { brightness, contrast, effect, bin_data_id, transparency, external_path }
    PictureEffects { shadow, soft_edge_radius }
    DeclaredEquationFrameSource { signature, legacy_layout }
    GuideResidue { text, char_shape_id }
    CellBorderPaint { side, source_id, sides, cell_pen }
    StoredHwpShapeMargin { physical, logical, shadow_extent }
    DrawingObjAttr { shape_attr, border_line, fill, shadow_type, shadow_color, shadow_offset_x, shadow_offset_y, inst_id, shadow_alpha, text_box, caption }
    Point { x, y }
    ConnectorData { link_type, start_subject_id, start_subject_index, end_subject_id, end_subject_index, control_points, raw_trailing }
    PolygonAffineEditReference { width, height, rotation, horz_flip, vert_flip, matrix }
    Legend { position, visible }
    Axis { label, labels, min, max }
    DataSeries { name, values, categories, color }
    OlePreview { format, bytes }
    PictureShadow { style, alpha, radius, direction, distance, align_style, rotation_style, skew, scale, color }
    TextBox { font_line_heights_refreshed, paint_clip, list_attr, vertical_align, margin_left, margin_right, margin_top, margin_bottom, text_margin_explicit, max_width, raw_list_header_extra, paragraphs }
    ConnectorControlPoint { x, y, point_type }
    EffectPoint { x, y }
    EffectColor { color_type, scheme_idx, system_idx, preset_idx, rgb }
    TextClipPath { commands, even_odd }
    EffectRgb { r, g, b }
}

same_struct_in_parts! {
    Paragraph, same_content
    { char_count, control_mask, para_shape_id, style_id, column_type, raw_break_type, page_break_synthesized, text, char_offsets, literal_figure_spaces, unpaired_surrogates, nb_space_control_indices, char_shapes, hwp3_saved_space_corrections, layout_space_metrics, layout_object_projection, source_terminal_inline_shape_line, layout_float_band, layout_field_values, hwpx_axis_shift, layout_only_fill_lines, rebuilt_source_line_frame, layout_stored_first_origin, layout_owns_row_height, layout_rebased_body_axis, layout_cell_grid, range_tags, field_ranges, orphan_field_ends, controls, ctrl_data_records, char_count_msb, raw_header_extra, has_para_text, tab_extended, title_marks, markpen_marks, numbering_restart, stored_text_partition_dirty, cell_format_vpos_dirty, cell_vpos_reset, blank_line_in_float, cell_lines_edited, created_table_cell, numbering_marker }
    { line_segs, source_line_seg_vertical_pos, stored_flow_shifted }
}

same_struct_in_parts! {
    DocInfo, same_without_bytes
    { bin_data_list, font_faces, border_fills, char_shapes, tab_defs, numberings, bullets, para_shapes, styles, extra_records, print_method, bullet_count, memo_shape_count, memo_properties_xml, distribute_doc_data_removed, raw_stream_dirty, hwpx_head_tail, hwpml_version, raw_provenance }
    { raw_stream }
}

same_enum! {
    Control {
        SectionDef, ColumnDef, Table, Shape, Picture, Header, Footer, Footnote, Endnote,
        AutoNumber, NewNumber, PageNumberPos, Bookmark, IndexMark, PageNumCtrl, Hyperlink, Ruby,
        CharOverlap, PageHide, HiddenComment, Equation, Field, Form, Unknown
    }
    ShapeObject {
        Line, Rectangle, Ellipse, Arc, Polygon, Curve, Group, Picture, Chart, Ole
    }
}

impl Same for HashMap<String, String> {
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl Same for BinDataBytes {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Loaded(a), Self::Loaded(b)) => a == b,
            (
                Self::Lazy { resolver, key },
                Self::Lazy {
                    resolver: other_resolver,
                    key: other_key,
                },
            ) => Arc::ptr_eq(resolver, other_resolver) && key == other_key,
            (Self::Loaded(_), _) | (Self::Lazy { .. }, _) => false,
        }
    }
}

/// The first layout of a table fills this value from the cells, which have their own comparison.
/// A page that was drawn is thus not a difference.
impl Same for LayoutPageBreakCache {
    fn same(&self, other: &Self) -> bool {
        match (self.0.get(), other.0.get()) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }
}

impl Same for NumberingMarker {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(text, head), Self::Text(other_text, other_head)) => {
                text == other_text && head.same(other_head)
            }
            (Self::Unresolved, Self::Unresolved) | (Self::Absent, Self::Absent) => true,
            (Self::Text(..) | Self::Unresolved | Self::Absent, _) => false,
        }
    }
}

impl Same for ParameterList {
    fn same(&self, other: &Self) -> bool {
        let Self { name, items } = self;
        name.same(&other.name) && items.same(&other.items)
    }
}

impl Same for Parameter {
    fn same(&self, other: &Self) -> bool {
        // A float is the only value for which `==` is not exact.
        match (self, other) {
            (Self::List(a), Self::List(b)) => a.same(b),
            (
                Self::Float { name, value },
                Self::Float {
                    name: other_name,
                    value: other_value,
                },
            ) => name == other_name && value.same(other_value),
            _ => self == other,
        }
    }
}

impl Same for ClipCommand {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Move(a, b), Self::Move(c, d)) | (Self::Line(a, b), Self::Line(c, d)) => {
                [*a, *b].same(&[*c, *d])
            }
            (Self::Cubic(a, b, c, d, e, f), Self::Cubic(g, h, i, j, k, l)) => {
                [*a, *b, *c, *d, *e, *f].same(&[*g, *h, *i, *j, *k, *l])
            }
            (Self::Close, Self::Close) => true,
            _ => false,
        }
    }
}
