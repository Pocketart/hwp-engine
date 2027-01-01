//! 각주 모양 조회·적용 (주석 모양 대화상자의 각주 모양 탭).
//!
//! 미주 모양 API와 같은 필드를 주고받는다. 각주만의 것은 번호 매기기의 "쪽마다 새로 시작"과
//! 단 기준 배치(각 단 아래·전단·오른쪽 단 아래)다. 한/글 12.30은 각주 모양을 바꾸면 이미 있는
//! 각주의 번호 모양·장식 문자·내용 번호 위첨자(작게)를 함께 바꾸고, 새 각주도 그 모양을 따른다.
//! 번호는 각주마다 저장하며, 쪽마다 새로 시작이면 쪽마다 1부터 센 번호를 저장한다
//! (같은 쪽 두 각주와 다음 쪽 각주가 1·2·1).

use serde::Deserialize;

use crate::document_core::helpers::{clipboard_color_to_css, css_color_to_bgr, json_ok};
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::{AutoNumberType, Control};
use crate::model::footnote::{
    Footnote, FootnoteNumbering, FootnotePlacement, FootnoteShape, NumberFormat,
};
use crate::model::paragraph::Paragraph;
use crate::renderer::pagination::FootnoteSource;

/// `applyFootnoteShape` 입력. 빠진 필드는 그대로 둔다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FootnoteShapeProps {
    number_format: Option<String>,
    user_char: Option<String>,
    prefix_char: Option<String>,
    suffix_char: Option<String>,
    start_number: Option<u16>,
    separator_enabled: Option<bool>,
    separator_length: Option<i32>,
    separator_margin_top: Option<i16>,
    separator_margin_bottom: Option<i16>,
    note_spacing: Option<u16>,
    separator_line_type: Option<u8>,
    separator_line_width: Option<u8>,
    separator_color: Option<String>,
    number_code_superscript: Option<bool>,
    print_inline_after_text: Option<bool>,
    numbering: Option<String>,
    placement: Option<String>,
}

fn invalid(message: String) -> HwpError {
    HwpError::RenderError(message)
}

fn placement_name(placement: FootnotePlacement) -> &'static str {
    match placement {
        FootnotePlacement::EachColumn => "eachColumn",
        FootnotePlacement::BelowText => "mergedColumn",
        FootnotePlacement::RightColumn => "rightColumn",
    }
}

fn placement_from_name(value: &str) -> Option<FootnotePlacement> {
    match value {
        "eachColumn" => Some(FootnotePlacement::EachColumn),
        "mergedColumn" => Some(FootnotePlacement::BelowText),
        "rightColumn" => Some(FootnotePlacement::RightColumn),
        _ => None,
    }
}

fn numbering_from_name(value: &str) -> Option<FootnoteNumbering> {
    match value {
        "continue" => Some(FootnoteNumbering::Continue),
        "restartSection" => Some(FootnoteNumbering::RestartSection),
        "restartPage" => Some(FootnoteNumbering::RestartPage),
        _ => None,
    }
}

fn note_char(value: &str) -> char {
    value.chars().next().unwrap_or('\0')
}

fn number_format_from_name(value: &str) -> Option<NumberFormat> {
    // 모르는 이름은 넘긴 기본값을 돌려주므로, 기본값을 바꿔도 같은 값일 때만 아는 이름이다.
    let digit = FootnoteShape::number_format_from_name(value, NumberFormat::Digit);
    (digit == FootnoteShape::number_format_from_name(value, NumberFormat::UserChar))
        .then_some(digit)
}

/// 실제로 쓰는 뒤 장식 문자. 원본이 정하지 않은 빈 값은 한/글 기본값 `)`다(HWPX 저장과 같다).
fn effective_suffix(shape: &FootnoteShape) -> char {
    if shape.suffix_char == '\0'
        && !shape.deco_chars_from_source
        && shape.number_format != NumberFormat::UserChar
    {
        ')'
    } else {
        shape.suffix_char
    }
}

/// 입력을 모두 확인한 뒤에만 모양을 바꾼다.
fn apply_props(shape: &mut FootnoteShape, props: FootnoteShapeProps) -> Result<(), HwpError> {
    let mut next = shape.clone();
    if let Some(v) = props.number_format {
        next.number_format = number_format_from_name(&v)
            .ok_or_else(|| invalid(format!("알 수 없는 번호 모양: {v}")))?;
    }
    // 장식 문자를 정하면 빈 값도 그대로 저장하도록 원본 값으로 둔다.
    if props.user_char.is_some() || props.prefix_char.is_some() || props.suffix_char.is_some() {
        next.suffix_char = effective_suffix(&next);
        next.deco_chars_from_source = true;
    }
    if let Some(v) = props.user_char {
        next.user_char = note_char(&v);
    }
    if let Some(v) = props.prefix_char {
        next.prefix_char = note_char(&v);
    }
    if let Some(v) = props.suffix_char {
        next.suffix_char = note_char(&v);
    }
    if let Some(v) = props.start_number {
        next.start_number = v.max(1);
    }
    if let Some(v) = props.separator_length {
        // -1~-4는 한/글의 길이 선택(5 cm·2 cm·단 너비의 1/3·단 너비)이다. 한/글 기본 각주 구분선이
        // -1(5 cm)이라 받은 값을 지킨다.
        next.separator_length = if v >= -4 { v } else { 0 };
    }
    if let Some(v) = props.separator_margin_top {
        // HWP5 저장본은 구분선 위 값을 두 번째 슬롯에 두기도 해 둘 다 바꾼다(미주 모양과 같다).
        next.separator_margin_top = v.max(0);
        next.separator_margin_bottom = v.max(0);
    }
    if let Some(v) = props.separator_margin_bottom {
        next.note_spacing = v.max(0);
    }
    if let Some(v) = props.note_spacing {
        next.raw_unknown = v;
    }
    if let Some(v) = props.separator_line_type {
        next.separator_line_type = v;
    }
    if let Some(v) = props.separator_line_width {
        next.separator_line_width = v;
    }
    if let Some(v) = props.separator_color {
        next.separator_color =
            css_color_to_bgr(&v).ok_or_else(|| invalid(format!("알 수 없는 색: {v}")))?;
    }
    if let Some(v) = props.number_code_superscript {
        next.number_code_superscript = v;
    }
    if let Some(v) = props.print_inline_after_text {
        next.print_inline_after_text = v;
    }
    if let Some(v) = props.numbering {
        next.numbering = numbering_from_name(&v)
            .ok_or_else(|| invalid(format!("알 수 없는 번호 매기기: {v}")))?;
    }
    if let Some(v) = props.placement {
        next.placement =
            placement_from_name(&v).ok_or_else(|| invalid(format!("알 수 없는 각주 위치: {v}")))?;
    }
    if props.separator_enabled == Some(false) {
        next.separator_length = 0;
        next.separator_line_type = 0;
        next.separator_line_width = 0;
    }
    next.attr = next.encode_attr();
    *shape = next;
    Ok(())
}

/// What changes the number of the next footnote.
enum NumberStep<'a> {
    Note(&'a mut Footnote),
    /// The next footnote has this number.
    Restart(u16),
}

/// The footnotes and their new numbers in the order of the document: body, cells and tables in them, text boxes.
fn for_each_footnote(paragraphs: &mut [Paragraph], f: &mut dyn FnMut(NumberStep)) {
    fn for_each_shape_footnote(
        shape: &mut crate::model::shape::ShapeObject,
        f: &mut dyn FnMut(NumberStep),
    ) {
        if let crate::model::shape::ShapeObject::Group(group) = shape {
            for child in &mut group.children {
                for_each_shape_footnote(child, f);
            }
        } else if let Some(text_box) = shape
            .drawing_mut()
            .and_then(|drawing| drawing.text_box.as_mut())
        {
            for_each_footnote(&mut text_box.paragraphs, f);
        }
    }

    for para in paragraphs {
        for control in &mut para.controls {
            match control {
                Control::Footnote(note) => f(NumberStep::Note(note)),
                Control::NewNumber(new) if new.number_type == AutoNumberType::Footnote => {
                    f(NumberStep::Restart(new.number.max(1)))
                }
                Control::Table(table) => {
                    for cell in &mut table.cells {
                        for_each_footnote(&mut cell.paragraphs, f);
                    }
                }
                Control::Shape(shape) => for_each_shape_footnote(shape, f),
                _ => {}
            }
        }
    }
}

/// The paragraph of the body that has this footnote, or that has the table or the text box with it.
fn body_paragraph(source: &FootnoteSource) -> usize {
    match source {
        FootnoteSource::Body { para_index, .. }
        | FootnoteSource::TableCell { para_index, .. }
        | FootnoteSource::NestedTableCell { para_index, .. }
        | FootnoteSource::ShapeTextBox { para_index, .. } => *para_index,
    }
}

/// 쪽 배정이 가리키는 각주를 찾는다.
fn footnote_at<'a>(
    paragraphs: &'a mut [Paragraph],
    source: &FootnoteSource,
) -> Option<&'a mut Footnote> {
    fn note(control: &mut Control) -> Option<&mut Footnote> {
        match control {
            Control::Footnote(note) => Some(note),
            _ => None,
        }
    }
    match source {
        FootnoteSource::Body {
            para_index,
            control_index,
        } => note(
            paragraphs
                .get_mut(*para_index)?
                .controls
                .get_mut(*control_index)?,
        ),
        FootnoteSource::TableCell {
            para_index,
            table_control_index,
            cell_index,
            cell_para_index,
            cell_control_index,
        } => {
            let Control::Table(table) = paragraphs
                .get_mut(*para_index)?
                .controls
                .get_mut(*table_control_index)?
            else {
                return None;
            };
            note(
                table
                    .cells
                    .get_mut(*cell_index)?
                    .paragraphs
                    .get_mut(*cell_para_index)?
                    .controls
                    .get_mut(*cell_control_index)?,
            )
        }
        FootnoteSource::NestedTableCell {
            para_index,
            table_control_index,
            cell_path,
        } => {
            let Control::Table(table) = paragraphs
                .get_mut(*para_index)?
                .controls
                .get_mut(*table_control_index)?
            else {
                return None;
            };
            let mut table = &mut **table;
            let (last, steps) = cell_path.split_last()?;
            for step in steps {
                let Control::Table(inner) = table
                    .cells
                    .get_mut(step.cell_index)?
                    .paragraphs
                    .get_mut(step.cell_para_index)?
                    .controls
                    .get_mut(step.control_index)?
                else {
                    return None;
                };
                table = &mut **inner;
            }
            note(
                table
                    .cells
                    .get_mut(last.cell_index)?
                    .paragraphs
                    .get_mut(last.cell_para_index)?
                    .controls
                    .get_mut(last.control_index)?,
            )
        }
        FootnoteSource::ShapeTextBox {
            para_index,
            shape_control_index,
            textbox_index,
            tb_para_index,
            tb_control_index,
        } => {
            let Control::Shape(shape) = paragraphs
                .get_mut(*para_index)?
                .controls
                .get_mut(*shape_control_index)?
            else {
                return None;
            };
            let text_box = shape
                .textbox_shape_at_mut(*textbox_index)?
                .drawing_mut()?
                .text_box
                .as_mut()?;
            note(
                text_box
                    .paragraphs
                    .get_mut(*tb_para_index)?
                    .controls
                    .get_mut(*tb_control_index)?,
            )
        }
    }
}

/// Gives a footnote its number, and the look of `shape` if there is one. Returns true if something changed.
fn sync_footnote(note: &mut Footnote, shape: Option<&FootnoteShape>, number: Option<u16>) -> bool {
    let state = |note: &Footnote| {
        (
            note.number,
            note.number_shape,
            note.before_decoration_letter,
            note.after_decoration_letter,
        )
    };
    let before = state(note);
    if let Some(number) = number {
        note.number = number;
    }
    if let Some(shape) = shape {
        note.number_shape = FootnoteShape::number_format_attr_code(shape.number_format);
        note.before_decoration_letter = shape.prefix_char as u16;
        note.after_decoration_letter = effective_suffix(shape) as u16;
    }
    let mut changed = before != state(note);
    let format = note.number_shape as u8;
    for control in note
        .paragraphs
        .iter_mut()
        .flat_map(|para| &mut para.controls)
    {
        let Control::AutoNumber(auto) = control else {
            continue;
        };
        if auto.number_type != AutoNumberType::Footnote {
            continue;
        }
        if let Some(shape) = shape {
            let look = (
                format,
                shape.prefix_char,
                effective_suffix(shape),
                shape.user_char,
                shape.number_code_superscript,
            );
            let old = (
                auto.format,
                auto.prefix_char,
                auto.suffix_char,
                auto.user_symbol,
                auto.superscript,
            );
            changed |= look != old;
            (
                auto.format,
                auto.prefix_char,
                auto.suffix_char,
                auto.user_symbol,
                auto.superscript,
            ) = look;
        }
        if auto.assigned_number != note.number {
            auto.number = note.number;
            auto.assigned_number = note.number;
            changed = true;
        }
    }
    changed
}

/// What a count of the footnotes changes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum NoteCount {
    /// Only the numbers. A note can have other letters around its number than its section, and it keeps them.
    Numbers,
    /// The numbers, and the look of the section for each note.
    NumbersAndLook,
}

impl DocumentCore {
    /// 구역의 각주 모양을 조회한다. 필드는 미주 모양(`getEndnoteShape`)과 같고, `numbering`은
    /// continue·restartSection·restartPage, `placement`는 eachColumn·mergedColumn·rightColumn이다.
    pub fn get_footnote_shape_native(&self, section_idx: usize) -> Result<String, HwpError> {
        let section = self
            .document
            .sections
            .get(section_idx)
            .ok_or_else(|| invalid(format!("구역 인덱스 {} 범위 초과", section_idx)))?;
        let shape = &section.section_def.footnote_shape;
        let text = |ch: char| {
            if ch == '\0' {
                String::new()
            } else {
                ch.to_string()
            }
        };
        let numbering = match shape.numbering {
            FootnoteNumbering::Continue => "continue",
            FootnoteNumbering::RestartSection => "restartSection",
            FootnoteNumbering::RestartPage => "restartPage",
        };
        Ok(serde_json::json!({
            "ok": true,
            "numberFormat": Self::footnote_shape_number_format_name(shape.number_format),
            "userChar": text(shape.user_char),
            "prefixChar": text(shape.prefix_char),
            "suffixChar": text(effective_suffix(shape)),
            "startNumber": shape.start_number,
            "separatorEnabled": shape.separator_length != 0
                || shape.separator_line_type != 0
                || shape.separator_line_width != 0,
            "separatorLength": shape.separator_length,
            "separatorMarginTop": shape.separator_above_margin_hu(),
            "separatorMarginBottom": shape.separator_below_margin_hu(),
            "noteSpacing": shape.between_notes_margin_hu(),
            "separatorLineType": shape.separator_line_type,
            "separatorLineWidth": shape.separator_line_width,
            "separatorColor": clipboard_color_to_css(shape.separator_color),
            "numberCodeSuperscript": shape.number_code_superscript,
            "printInlineAfterText": shape.print_inline_after_text,
            "numbering": numbering,
            "placement": placement_name(shape.placement),
        })
        .to_string())
    }

    /// 구역의 각주 모양을 바꾸고, 그 구역(과 이어 세는 뒤 구역)의 각주 번호·모양을 맞춘다.
    pub fn apply_footnote_shape_native(
        &mut self,
        section_idx: usize,
        props_json: &str,
    ) -> Result<String, HwpError> {
        let props: FootnoteShapeProps = serde_json::from_str(props_json)
            .map_err(|e| invalid(format!("각주 모양 JSON 오류: {e}")))?;
        let section = self
            .document
            .sections
            .get_mut(section_idx)
            .ok_or_else(|| invalid(format!("구역 인덱스 {} 범위 초과", section_idx)))?;
        let placement = section.section_def.footnote_shape.placement;
        apply_props(&mut section.section_def.footnote_shape, props)?;
        let placement_changed = section.section_def.footnote_shape.placement != placement;
        section.raw_stream = None;
        self.sync_section_def_controls_from_section(section_idx);
        self.recompose_section(section_idx);
        self.refresh_footnote_numbers(section_idx);
        if placement_changed {
            self.reflow_body_footnotes(section_idx);
        }
        Ok(json_ok())
    }

    /// Gives the footnotes from `from_section` on the numbers and the look of their sections. A section that counts on
    /// from the one before it gets new numbers too. Then it makes the layout of the changed paragraphs.
    ///
    /// A section that counts each page from 1 needs its pages first. A number with another width can change the pages, so
    /// this step runs until nothing changes, at most three times.
    pub(crate) fn refresh_footnote_numbers(&mut self, from_section: usize) {
        for (section, changed) in self.number_footnotes(from_section, NoteCount::NumbersAndLook) {
            self.recompose_paragraphs(section, changed);
        }
        self.paginate_if_needed();
        if !self.batch_mode {
            self.refresh_footnotes_of_pages(from_section, NoteCount::NumbersAndLook);
        }
        self.invalidate_page_tree_cache();
    }

    /// The numbers of a section that counts each page from 1. Its pages must be ready.
    pub(crate) fn refresh_footnotes_of_pages(&mut self, section: usize, count: NoteCount) {
        let shape = &self.document.sections[section].section_def.footnote_shape;
        if shape.numbering != FootnoteNumbering::RestartPage {
            return;
        }
        for _ in 0..3 {
            let changed = self.number_footnotes_per_page(section, count);
            if changed.is_empty() {
                break;
            }
            self.recompose_paragraphs(section, changed);
            self.paginate();
        }
    }

    /// The numbers of `refresh_footnote_numbers`, without a layout. Returns the paragraphs of the body with
    /// a changed footnote, for each section.
    pub(crate) fn number_footnotes(
        &mut self,
        from_section: usize,
        count: NoteCount,
    ) -> Vec<(usize, Vec<usize>)> {
        let mut carry = self.document.sections[..from_section]
            .iter_mut()
            .rev()
            .find_map(|section| {
                let mut last = None;
                for_each_footnote(&mut section.paragraphs, &mut |step| {
                    last = Some(match step {
                        NumberStep::Note(note) => note.number,
                        NumberStep::Restart(number) => number - 1,
                    })
                });
                last
            })
            .unwrap_or(self.document.doc_properties.footnote_start_num.max(1) - 1);
        let mut all = Vec::new();
        for index in from_section..self.document.sections.len() {
            let section = &mut self.document.sections[index];
            let shape = section.section_def.footnote_shape.clone();
            let look = (count == NoteCount::NumbersAndLook).then_some(&shape);
            if index > from_section && shape.numbering != FootnoteNumbering::Continue {
                break;
            }
            let mut next = match shape.numbering {
                FootnoteNumbering::Continue => carry.saturating_add(1),
                FootnoteNumbering::RestartSection => shape.start_number.max(1),
                // The pages give these numbers.
                FootnoteNumbering::RestartPage => 0,
            };
            let mut changed = Vec::new();
            for (para_idx, para) in section.paragraphs.iter_mut().enumerate() {
                let mut para_changed = false;
                for_each_footnote(std::slice::from_mut(para), &mut |step| {
                    let note = match step {
                        NumberStep::Note(note) => note,
                        NumberStep::Restart(number) => {
                            if next > 0 {
                                next = number;
                                carry = number - 1;
                            }
                            return;
                        }
                    };
                    let number = (next > 0).then_some(next);
                    para_changed |= sync_footnote(note, look, number);
                    if next > 0 {
                        next = next.saturating_add(1);
                    }
                    carry = note.number;
                });
                if para_changed {
                    changed.push(para_idx);
                }
            }
            if !changed.is_empty() {
                section.raw_stream = None;
                all.push((index, changed));
            }
        }
        all
    }

    /// Counts the footnotes of each page from 1. Returns the paragraphs of the body with a changed footnote.
    fn number_footnotes_per_page(
        &mut self,
        section_idx: usize,
        count: NoteCount,
    ) -> std::collections::BTreeSet<usize> {
        let mut changed = std::collections::BTreeSet::new();
        let Some(pagination) = self.pagination.get(section_idx) else {
            return changed;
        };
        let mut numbers = Vec::new();
        for page in &pagination.pages {
            let mut number = 0u16;
            for note in &page.footnotes {
                // 쪽을 넘어 이어지는 각주 조각은 번호를 다시 세지 않는다.
                if note.fragment.is_some_and(|fragment| !fragment.draw_number) {
                    continue;
                }
                number = number.saturating_add(1);
                numbers.push((note.source.clone(), number));
            }
        }
        let section = &mut self.document.sections[section_idx];
        let shape = section.section_def.footnote_shape.clone();
        let look = (count == NoteCount::NumbersAndLook).then_some(&shape);
        for (source, number) in numbers {
            let note = footnote_at(&mut section.paragraphs, &source);
            if note.is_some_and(|note| sync_footnote(note, look, Some(number))) {
                changed.insert(body_paragraph(&source));
            }
        }
        if !changed.is_empty() {
            section.raw_stream = None;
        }
        changed
    }
}
