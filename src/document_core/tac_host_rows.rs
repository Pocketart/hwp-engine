//! 편집으로 높이가 바뀐 글자처럼 취급 표의 크기와 그 표가 놓인 본문 저장 줄을 맞춘다.
//!
//! 한컴은 칸 높이(cellSz)는 그대로 두고 표 높이(sz)를 행 내용으로 다시 정한다. 표가 놓인
//! 저장 줄도 같은 차이만큼 키우거나 줄이고, 그 뒤 줄과 뒤 문단의 vpos를 같은 차이만큼
//! 옮긴다. 표 앞 줄(구역·단 정의만 든 줄 등)과 문단 사이 간격은 저장값 그대로 둔다.
//! 저장 줄이 옛 높이로 남으면 그 줄을 쓰는 배치가 표를 거절하고, 다시 열면 뒤 문단이
//! 옛 줄 끝으로 올라붙는다. 높이는 쪽 나누기가 잰 값을 쓰고, 줄을 고치면 쪽을 다시 나눈다.
use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::document::Document;
use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::shape::{TextWrap, VertRelTo};
use crate::model::table::HeightBeforeEdits;
use crate::renderer::composer::paragraph_flow_end;
use crate::renderer::height_measurer::HeightMeasurer;
use crate::renderer::layout::control_line_seg_index;
use crate::renderer::pagination::{PageContent, PageItem};
use crate::renderer::px_to_hwpunit;

/// px 왕복 반올림 오차는 높이 변화로 보지 않는다.
const ROUNDING_HU: i64 = 10;

/// 저장 줄을 맞춘 뒤 쪽을 다시 나누는 횟수의 끝. 한 번이면 측정과 저장 줄이 만난다.
pub(crate) const MAX_TAC_HOST_ROW_RERUNS: u8 = 4;

/// What the layout measures again after an edit.
#[derive(Default)]
pub(crate) struct TacHostRowCandidates {
    tables: Vec<TacHostRowCandidate>,
    /// The paragraphs (section, paragraph) whose tables have tables in their cells.
    tables_in_cells: Vec<(usize, usize)>,
}

impl TacHostRowCandidates {
    pub(crate) fn is_empty(&self) -> bool {
        self.tables.is_empty() && self.tables_in_cells.is_empty()
    }

    pub(crate) fn first_section(&self) -> usize {
        let tables = self.tables.iter().map(|table| table.section);
        let hosts = self.tables_in_cells.iter().map(|(section, _)| *section);
        tables.chain(hosts).min().unwrap_or(0)
    }
}

/// A table in the text that an edit can have changed.
pub(crate) struct TacHostRowCandidate {
    section: usize,
    para: usize,
    control: usize,
    /// The height that the last layout measured (px). It is not known for a new table, for the first layout, and after an
    /// edit that composes the complete section again.
    measured: Option<f64>,
}

impl DocumentCore {
    /// The tables in the text that this layout measures again, and their heights before.
    pub(crate) fn tac_host_row_candidates(&self) -> TacHostRowCandidates {
        let mut candidates = TacHostRowCandidates::default();
        if self.restores_snapshot {
            return candidates;
        }
        for (section, content) in self.document.sections.iter().enumerate() {
            let state =
                (content.raw_provenance.as_ref()).and_then(|seal| seal.state_of_screen.as_ref());
            if state.is_some() && !self.render_normalization.edited.contains(&section) {
                // The file says which lines the screen had, and no edit came after it.
                continue;
            }
            let changed = (self.dirty_paragraphs.get(section)).and_then(|dirty| dirty.as_deref());
            let measured = changed.and(self.measured_sections.get(section));
            for (para, paragraph) in content.paragraphs.iter().enumerate() {
                if changed.is_some_and(|changed| !changed.get(para).copied().unwrap_or(false)) {
                    continue;
                }
                if self.render_normalization.edited.contains(&section)
                    && paragraph.controls.iter().any(has_inner_table)
                {
                    candidates.tables_in_cells.push((section, para));
                }
                for (control, object) in paragraph.controls.iter().enumerate() {
                    if matches!(object, Control::Table(table) if table.common.treat_as_char) {
                        candidates.tables.push(TacHostRowCandidate {
                            section,
                            para,
                            control,
                            measured: measured
                                .and_then(|measured| measured.get_measured_table(para, control))
                                .map(|table| table.total_height),
                        });
                    }
                }
            }
        }
        candidates
    }

    /// Gives each table with another height than before its new height, and its line too. Returns true if something
    /// changed. The next layout then gets the lines and the heights that this one measured.
    pub(crate) fn sync_tac_host_rows(&mut self, candidates: &TacHostRowCandidates) -> bool {
        let rounding = crate::renderer::hwpunit_to_px(ROUNDING_HU as i32, self.dpi);
        let mut changed = false;
        for &(section, para) in &candidates.tables_in_cells {
            changed |= self.settle_tables_in_cells_of(section, para);
        }
        for candidate in &candidates.tables {
            let (section, para, control) = (candidate.section, candidate.para, candidate.control);
            let Some(current) = self
                .measured_sections
                .get(section)
                .and_then(|section| section.get_measured_table(para, control))
                .map(|table| table.total_height)
            else {
                continue;
            };
            let moved = match candidate.measured {
                Some(previous) if (current - previous).abs() <= rounding => continue,
                Some(_) => self.sync_tac_host_row(section, para, control, current),
                None => false,
            };
            changed |= moved || self.raise_tac_host_row(section, para, control, current);
        }
        changed
    }

    /// The paragraphs at the top of a page (section, paragraph) whose saved line continues the page before it, because an
    /// edit moved them there.
    pub(crate) fn shifted_page_starts(&self) -> Vec<(usize, usize)> {
        let mut starts = Vec::new();
        for (section_idx, result) in self.pagination.iter().enumerate() {
            let Some(section) = self.document.sections.get(section_idx) else {
                continue;
            };
            for para_idx in result.pages.iter().skip(1).filter_map(page_start_paragraph) {
                if section
                    .paragraphs
                    .get(para_idx)
                    .is_some_and(|para| para.stored_flow_shifted)
                    && continues_previous(&section.paragraphs, para_idx).is_some()
                {
                    starts.push((section_idx, para_idx));
                }
            }
        }
        starts
    }

    /// 저장 사본에서 그 문단부터 쪽 원점 좌표로 적는다. 한컴은 쪽 첫 문단의 첫 줄 vpos를 그
    /// 문단 위 간격으로 적는다. 앞 쪽에 잇는 저장 줄이 남으면 다시 열 때 저장 사다리를 따르는
    /// 조판이 그 문단을 앞 쪽에 둔다. 편집 중인 저장 줄은 이어 둔 채라 다음 편집도 쪽을 새로
    /// 나눈다(쪽 원점을 편집 중에 적으면 표가 더 자랄 때 그 자리가 강제 쪽 나눔으로 남는다).
    pub(crate) fn write_page_starts(&self, document: &mut Document, starts: &[(usize, usize)]) {
        for &(section_idx, para_idx) in starts {
            let Some(paragraphs) = document
                .sections
                .get_mut(section_idx)
                .map(|section| &mut section.paragraphs)
            else {
                continue;
            };
            let Some((first, previous_end)) = continues_previous(paragraphs, para_idx) else {
                continue;
            };
            let spacing_before = self
                .styles
                .para_styles
                .get(paragraphs[para_idx].para_shape_id as usize)
                .map_or(0, |style| {
                    px_to_hwpunit(style.spacing_before, self.dpi).max(0)
                });
            shift_following(
                paragraphs,
                para_idx,
                Some(previous_end),
                spacing_before.saturating_sub(first),
            );

            // If the edited paragraph flow moved material onto a new page
            // before its former start, the old zero must not open a second
            // page. Use only adjacent, complete items accepted on this
            // actual single-column page. Explicit breaks and split items
            // retain their own source frames.
            let page = self.pagination.get(section_idx).and_then(|result| {
                result
                    .pages
                    .iter()
                    .find(|page| page_start_paragraph(page) == Some(para_idx))
            });
            let Some([column]) = page.map(|page| page.column_contents.as_slice()) else {
                continue;
            };
            for pair in column.items.windows(2) {
                let PageItem::FullParagraph {
                    para_index: previous,
                } = pair[0]
                else {
                    continue;
                };
                let next = match pair[1] {
                    PageItem::FullParagraph { para_index } | PageItem::Table { para_index, .. } => {
                        para_index
                    }
                    _ => continue,
                };
                if previous.checked_add(1) != Some(next) {
                    continue;
                }
                let Some(current) = paragraphs.get(next) else {
                    continue;
                };
                let Some(line) = current.line_segs.first() else {
                    continue;
                };
                if line.vertical_pos != 0
                    || line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0
                    || current.column_type != crate::model::paragraph::ColumnBreakType::None
                    || self
                        .styles
                        .para_styles
                        .get(current.para_shape_id as usize)
                        .is_some_and(|style| style.page_break_before)
                {
                    continue;
                }
                let Some(end) = paragraph_flow_end(&paragraphs[previous]) else {
                    continue;
                };
                let gap = self
                    .styles
                    .para_styles
                    .get(paragraphs[previous].para_shape_id as usize)
                    .map_or(0.0, |style| style.spacing_after)
                    + self
                        .styles
                        .para_styles
                        .get(current.para_shape_id as usize)
                        .map_or(0.0, |style| style.spacing_before);
                shift_following(
                    paragraphs,
                    next,
                    None,
                    end.saturating_add(px_to_hwpunit(gap, self.dpi)),
                );
            }
        }
    }

    fn sync_tac_host_row(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        control_idx: usize,
        measured_px: f64,
    ) -> bool {
        let content = i64::from(px_to_hwpunit(measured_px, self.dpi));
        let Some(paragraphs) = self
            .document
            .sections
            .get_mut(section_idx)
            .map(|section| &mut section.paragraphs)
        else {
            return false;
        };
        let Some(declared) = paragraphs
            .get(para_idx)
            .and_then(|para| para.controls.get(control_idx))
            .and_then(|ctrl| match ctrl {
                Control::Table(table) => Some(i64::from(table.common.height)),
                _ => None,
            })
        else {
            return false;
        };
        let Some(shifted) = move_host_row(paragraphs, para_idx, control_idx, declared, content)
        else {
            return false;
        };
        self.compose_moved_lines(section_idx, para_idx, shifted);
        true
    }

    /// If a table with the text of an edit is higher than its line or than its saved height, both get the new height.
    fn raise_tac_host_row(
        &mut self,
        section: usize,
        para: usize,
        control: usize,
        measured_px: f64,
    ) -> bool {
        let content = px_to_hwpunit(measured_px, self.dpi);
        let Some(host) =
            (self.document.sections.get(section)).and_then(|section| section.paragraphs.get(para))
        else {
            return false;
        };
        let Some(Control::Table(table)) = host.controls.get(control) else {
            return false;
        };
        let height = i32::try_from(table.common.height).unwrap_or(i32::MAX);
        let grows = i64::from(content) > i64::from(height) + ROUNDING_HU;
        let needed = (if grows { content } else { height })
            .saturating_add(i32::from(table.outer_margin_top))
            .saturating_add(i32::from(table.outer_margin_bottom));
        let line = control_line_seg_index(host, control).and_then(|line| host.line_segs.get(line));
        let low = line.is_some_and(|line| {
            line.text_height > 0 && i64::from(needed) > i64::from(line.text_height) + ROUNDING_HU
        });
        // The line of a table with a caption is also as high as the caption.
        if table.caption.is_some() || !(grows || low) || !self.has_text_of_an_edit_inside(table) {
            return false;
        }
        let paragraphs = &mut self.document.sections[section].paragraphs;
        let shifted = raise_host_row(paragraphs, para, control, needed).unwrap_or_default();
        if let (true, Control::Table(table)) = (grows, &mut paragraphs[para].controls[control]) {
            table.sync_ctrl_height(content as u32);
        }
        self.compose_moved_lines(section, para, shifted);
        true
    }

    /// The same for the tables in the cells of a paragraph. If an edit made such a table higher, it gets this height, and
    /// its line gets it too. The cells around it then have room for it. Without the edit, both get their heights back.
    fn settle_tables_in_cells_of(&mut self, section: usize, para: usize) -> bool {
        let Some(place) = (self.document.sections.get_mut(section))
            .and_then(|section| section.paragraphs.get_mut(para))
        else {
            return false;
        };
        let mut host = std::mem::take(place);
        let measurer = self.table_content_measurer();
        let mut changed = false;
        for control in &mut host.controls {
            if let Control::Table(table) = control {
                for cell in &mut table.cells {
                    changed |= self.settle_tables(&mut cell.paragraphs, &measurer);
                }
            }
        }
        self.document.sections[section].paragraphs[para] = host;
        if changed {
            self.recompose_paragraph(section, para);
            self.mark_paragraph_dirty(section, para);
            self.mark_section_dirty_in_object(section, para);
        }
        changed
    }

    fn settle_tables(&self, paragraphs: &mut [Paragraph], measurer: &HeightMeasurer) -> bool {
        let mut changed = false;
        for para in 0..paragraphs.len() {
            for control in 0..paragraphs[para].controls.len() {
                let Control::Table(table) = &mut paragraphs[para].controls[control] else {
                    continue;
                };
                // The height of a table in a cell is a part of the height of its row, so it comes first.
                let mut inner = false;
                for cell in &mut table.cells {
                    inner |= self.settle_tables(&mut cell.paragraphs, measurer);
                }
                changed |= inner;
                let edited = inner || self.has_text_of_an_edit_inside(table);
                if table.common.treat_as_char && (edited || table.height_before_edits.is_some()) {
                    let content = edited.then(|| self.table_content_height(measurer, table));
                    changed |= settle_table(paragraphs, para, control, content.unwrap_or(0));
                }
            }
        }
        changed
    }

    fn compose_moved_lines(&mut self, section_idx: usize, para_idx: usize, shifted: Vec<usize>) {
        self.recompose_paragraph(section_idx, para_idx);
        self.mark_paragraph_dirty(section_idx, para_idx);
        for index in shifted {
            self.mark_paragraph_dirty(section_idx, index);
        }
        self.mark_section_dirty_in_object(section_idx, para_idx);
    }
}

/// 한 문단 목록(본문·셀·글상자) 안에서 `paragraphs[para_idx]`의 글자처럼 취급 표가
/// `declared`에서 `content`로 높이가 바뀌었을 때, 표가 놓인 저장 줄과 같은 저장 흐름의
/// 뒤 문단 vpos를 같은 차이만큼 옮기고 표 높이를 갱신한다.
/// 바뀐 뒤 문단 번호 목록을 돌려주며, 아무것도 바꾸지 않으면 None이다.
pub(crate) fn move_host_row(
    paragraphs: &mut [Paragraph],
    para_idx: usize,
    control_idx: usize,
    declared: i64,
    content: i64,
) -> Option<Vec<usize>> {
    let para = paragraphs.get(para_idx)?;
    let Some(Control::Table(table)) = para.controls.get(control_idx) else {
        return None;
    };
    if !table.common.treat_as_char
        || table.caption.is_some()
        || table.common.height == 0
        || declared <= 0
    {
        return None;
    }
    // 표 외곽 상자 전체가 그 줄의 글자 높이일 때만 표가 그 저장 줄을 소유한다.
    let row = control_line_seg_index(para, control_idx)?;
    let seg = para.line_segs.get(row)?;
    let old_band =
        declared + i64::from(table.outer_margin_top) + i64::from(table.outer_margin_bottom);
    if seg.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0 || i64::from(seg.text_height) != old_band
    {
        return None;
    }
    let delta = content - declared;
    if delta.abs() <= ROUNDING_HU || content <= 0 {
        return None;
    }
    let (Ok(content), Ok(delta), Ok(old_band)) = (
        u32::try_from(content),
        i32::try_from(delta),
        i32::try_from(old_band),
    ) else {
        return None;
    };
    if let Some(Control::Table(table)) = paragraphs[para_idx].controls.get_mut(control_idx) {
        table.sync_ctrl_height(content);
    }
    Some(change_line(paragraphs, para_idx, row, old_band, delta))
}

/// Raises the line of an object in the text to `needed`, and moves the lines and the paragraphs below it. Gives `None`
/// if the line is high enough.
pub(crate) fn raise_host_row(
    paragraphs: &mut [Paragraph],
    para_idx: usize,
    control_idx: usize,
    needed: i32,
) -> Option<Vec<usize>> {
    let para = paragraphs.get(para_idx)?;
    let row = control_line_seg_index(para, control_idx)?;
    let band = para.line_segs.get(row)?.text_height;
    let delta = needed.checked_sub(band)?;
    (band > 0 && i64::from(delta) > ROUNDING_HU)
        .then(|| change_line(paragraphs, para_idx, row, band, delta))
}

/// Gives a table in a cell the height `content`, but not less than before the edits. True if this changed something.
fn settle_table(paragraphs: &mut [Paragraph], para: usize, control: usize, content: i64) -> bool {
    let host = &paragraphs[para];
    let Control::Table(table) = &host.controls[control] else {
        return false;
    };
    let row = control_line_seg_index(host, control);
    let band = (row.and_then(|row| host.line_segs.get(row))).map_or(0, |line| line.text_height);
    let before = table.height_before_edits.unwrap_or(HeightBeforeEdits {
        table: table.common.height,
        line: band,
    });
    let grows = content > i64::from(before.table) + ROUNDING_HU;
    let height = match u32::try_from(content) {
        Ok(content) if grows => content,
        _ => before.table,
    };
    let line = if !grows {
        before.line
    } else if table.caption.is_some() {
        // The line of a table with a caption is also as high as the caption.
        before.line.saturating_add_unsigned(height - before.table)
    } else {
        let margins = i32::from(table.outer_margin_top) + i32::from(table.outer_margin_bottom);
        before.line.max(margins.saturating_add_unsigned(height))
    };
    let moves = band > 0 && i64::from(line - band).abs() > ROUNDING_HU;
    let changed =
        moves || i64::from(height).abs_diff(table.common.height.into()) > ROUNDING_HU as u64;
    if !changed {
        return false;
    }
    if let (true, Some(row)) = (moves, row) {
        change_line(paragraphs, para, row, band, line - band);
    }
    if let Control::Table(table) = &mut paragraphs[para].controls[control] {
        table.sync_ctrl_height(height);
        table.height_before_edits = grows.then_some(before);
    }
    true
}

fn has_inner_table(control: &Control) -> bool {
    let Control::Table(table) = control else {
        return false;
    };
    let mut inner = (table.cells.iter().flat_map(|cell| &cell.paragraphs))
        .flat_map(|paragraph| &paragraph.controls);
    inner.any(|control| matches!(control, Control::Table(_)))
}

/// Gives the line `row` the height `old_band` + `delta`. Returns the paragraphs that it moved.
fn change_line(
    paragraphs: &mut [Paragraph],
    para_idx: usize,
    row: usize,
    old_band: i32,
    delta: i32,
) -> Vec<usize> {
    let new_band = old_band.saturating_add(delta);
    let old_end = paragraph_flow_end(&paragraphs[para_idx]);
    let para = &mut paragraphs[para_idx];
    for (index, seg) in para.line_segs.iter_mut().enumerate() {
        // Hancom's program writes the height of the highest line into `line_height` of all lines of the paragraph.
        if seg.line_height == old_band {
            seg.line_height = new_band;
        }
        if index == row {
            seg.text_height = new_band;
            seg.baseline_distance = ((i64::from(seg.baseline_distance) * i64::from(new_band)
                + i64::from(old_band) / 2)
                / i64::from(old_band)) as i32;
        } else if index > row {
            seg.vertical_pos = seg.vertical_pos.saturating_add(delta);
        }
    }
    shift_source_positions(para, row + 1, delta);
    shift_following(paragraphs, para_idx + 1, old_end, delta)
}

/// 한 문단 목록 안에서 `paragraphs[para_idx]`에 문단 기준으로 붙은 위아래 배치 표
/// (글자처럼 취급 아님)가 `declared`에서 `height`로 높이가 바뀌었을 때, 옛 표 아래 끝보다
/// 아래에 저장된 그 문단의 줄과 같은 저장 흐름의 뒤 문단 vpos를 같은 차이만큼 옮긴다.
/// 표 높이(sz)는 바꾸지 않는다. 옮긴 뒤 문단 번호 목록을 돌려주며, 옮길 것이 없으면 None이다.
pub(crate) fn move_block_below(
    paragraphs: &mut [Paragraph],
    para_idx: usize,
    control_idx: usize,
    declared: i64,
    height: i64,
) -> Option<Vec<usize>> {
    let para = paragraphs.get(para_idx)?;
    let Some(Control::Table(table)) = para.controls.get(control_idx) else {
        return None;
    };
    if table.common.treat_as_char
        || table.common.text_wrap != TextWrap::TopAndBottom
        || table.common.vert_rel_to != VertRelTo::Para
        || declared <= 0
    {
        return None;
    }
    let delta = i32::try_from(height - declared).ok()?;
    if i64::from(delta).abs() <= ROUNDING_HU {
        return None;
    }
    // 표 윗변은 앵커 문단 첫 줄에서 세로 오프셋만큼 내려온 자리다.
    let first = para.line_segs.first()?;
    let old_bottom =
        i64::from(first.vertical_pos) + i64::from(table.common.vertical_offset as i32) + declared;
    let below = |seg: &LineSeg| i64::from(seg.vertical_pos) >= old_bottom;
    let saved = |seg: &LineSeg| seg.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0;
    let host_rows = (para.line_segs.iter()).position(|seg| saved(seg) && below(seg));
    // The line of this paragraph can come from this engine. If it is below the table, it contains the old height.
    let next_below = paragraphs
        .get(para_idx + 1)
        .and_then(|next| next.line_segs.first())
        .is_some_and(below);
    if host_rows.is_none() && !next_below {
        return None;
    }
    let old_end = paragraph_flow_end(&paragraphs[para_idx]);
    let para = &mut paragraphs[para_idx];
    if let Some(row) = host_rows {
        for seg in para.line_segs.iter_mut().skip(row) {
            seg.vertical_pos = seg.vertical_pos.saturating_add(delta);
        }
        shift_source_positions(para, row, delta);
        para.stored_flow_shifted = true;
    }
    if !next_below {
        return Some(Vec::new());
    }
    Some(shift_following(paragraphs, para_idx + 1, old_end, delta))
}

/// `from` 문단부터 같은 저장 흐름의 문단 vpos를 `delta`만큼 옮기고 옮긴 문단을 돌려준다.
/// 쪽·단 시작으로 vpos가 앞 문단 끝보다 작아지는 문단부터는 저장 좌표를 그대로 둔다.
fn shift_following(
    paragraphs: &mut [Paragraph],
    from: usize,
    mut previous_end: Option<i32>,
    delta: i32,
) -> Vec<usize> {
    let mut shifted = Vec::new();
    for (index, next) in paragraphs.iter_mut().enumerate().skip(from) {
        let Some(first) = next.line_segs.first() else {
            continue;
        };
        if previous_end.is_some_and(|end| first.vertical_pos < end) {
            break;
        }
        previous_end = paragraph_flow_end(next);
        next.stored_flow_shifted = true;
        for seg in &mut next.line_segs {
            seg.vertical_pos = seg.vertical_pos.saturating_add(delta);
        }
        shift_source_positions(next, 0, delta);
        shifted.push(index);
    }
    shifted
}

/// The paragraph whose first line is at the top of a page with one column.
fn page_start_paragraph(page: &PageContent) -> Option<usize> {
    let [column] = page.column_contents.as_slice() else {
        return None;
    };
    match column.items.first()? {
        PageItem::FullParagraph { para_index } | PageItem::Table { para_index, .. } => {
            Some(*para_index)
        }
        PageItem::PartialParagraph {
            para_index,
            start_line: 0,
            ..
        } => Some(*para_index),
        _ => None,
    }
}

/// The place of the first line and the end of the paragraph before it, if the saved line continues that paragraph.
fn continues_previous(paragraphs: &[Paragraph], para_idx: usize) -> Option<(i32, i32)> {
    let first = paragraphs.get(para_idx)?.line_segs.first()?;
    let previous_end = paragraph_flow_end(paragraphs.get(para_idx.checked_sub(1)?)?)?;
    (first.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0 && first.vertical_pos >= previous_end)
        .then_some((first.vertical_pos, previous_end))
}

/// HWPX 저장이 되돌려 쓰는 원본 vpos도 같은 줄만큼 옮긴다.
fn shift_source_positions(para: &mut Paragraph, from: usize, delta: i32) {
    if let Some(positions) = para.source_line_seg_vertical_pos.as_mut() {
        for position in positions.iter_mut().skip(from) {
            *position = position.saturating_add(delta);
        }
    }
}
