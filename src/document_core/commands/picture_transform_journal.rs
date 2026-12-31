//! #6806: 리사이즈 Undo는 원본 변환과 배제 띠가 변경한 저장 줄의 출처도 복원한다.
//! 문서 전체, 이미지 바이트, 캡션은 보관하지 않는다. TS 선형 히스토리가 ID를 소유한다.

use super::object_ops::PictureCellHeights;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::event::DocumentEvent;
use crate::model::image::Picture;
use crate::model::paragraph::{LineSeg, Paragraph, SpaceMetric};
use crate::model::shape::{CommonObjAttr, ShapeComponentAttr, ShapeObject};
use crate::model::table::Table;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct CellStep {
    #[serde(rename = "controlIndex", alias = "controlIdx")]
    control: usize,
    #[serde(rename = "cellIndex", alias = "cellIdx")]
    cell: usize,
    #[serde(rename = "cellParaIndex", alias = "cellParaIdx")]
    paragraph: usize,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HeaderFooter {
    kind: String,
    pub(crate) outer_para_idx: usize,
    pub(crate) outer_control_idx: usize,
}

/// The place of a picture in the document, as the editor names it.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Target {
    pub(crate) sec: usize,
    pub(crate) ppi: usize,
    pub(crate) ci: usize,
    #[serde(default)]
    pub(crate) cell_path: Vec<CellStep>,
    pub(crate) header_footer: Option<HeaderFooter>,
    // 다중 선택에서는 구역마다 마지막 그림 핸들 하나가 본문 줄을 소유한다.
    preserve_body_rows: Option<bool>,
}

impl Target {
    pub(crate) fn parse(json: &str) -> Result<Self, HwpError> {
        let target: Self = serde_json::from_str(json)
            .map_err(|_| error("그림 변환 경로 JSON이 올바르지 않습니다"))?;
        if target.header_footer.is_some() && !target.cell_path.is_empty() {
            return Err(error("머리말/꼬리말과 셀 경로를 동시에 지정할 수 없습니다"));
        }
        Ok(target)
    }

    fn path(&self) -> Vec<(usize, usize, usize)> {
        self.cell_path
            .iter()
            .map(|step| (step.control, step.cell, step.paragraph))
            .collect()
    }

    pub(crate) fn cell_path_json(&self) -> String {
        serde_json::to_string(&self.cell_path).unwrap_or_default()
    }
}

/// 그림 크기 변경의 배제 띠와 줄 전진이 새로 발행한 저장 줄 및 출처.
/// 본문 문자, 개체, 이미지, 스타일은 저널에 복사하지 않는다.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PictureBodyRow {
    line_segs: Vec<LineSeg>,
    hwp3_saved_space_corrections: Vec<(u32, i16)>,
    layout_space_metrics: Vec<(u32, SpaceMetric)>,
    layout_object_projection: bool,
    source_terminal_inline_shape_line: Option<Box<LineSeg>>,
    layout_float_band: bool,
    hwpx_axis_shift: u32,
    layout_only_fill_lines: usize,
    source_line_seg_vertical_pos: Option<Vec<i32>>,
    rebuilt_source_line_frame: bool,
    layout_stored_first_origin: Option<i32>,
    layout_rebased_body_axis: bool,
    stored_text_partition_dirty: bool,
    stored_flow_shifted: bool,
    cell_lines_edited: bool,
}

impl PictureBodyRow {
    fn capture(para: &Paragraph) -> Self {
        Self {
            line_segs: para.line_segs.clone(),
            hwp3_saved_space_corrections: para.hwp3_saved_space_corrections.clone(),
            layout_space_metrics: para.layout_space_metrics.clone(),
            layout_object_projection: para.layout_object_projection,
            source_terminal_inline_shape_line: para.source_terminal_inline_shape_line.clone(),
            layout_float_band: para.layout_float_band,
            hwpx_axis_shift: para.hwpx_axis_shift,
            layout_only_fill_lines: para.layout_only_fill_lines,
            source_line_seg_vertical_pos: para.source_line_seg_vertical_pos.clone(),
            rebuilt_source_line_frame: para.rebuilt_source_line_frame,
            layout_stored_first_origin: para.layout_stored_first_origin,
            layout_rebased_body_axis: para.layout_rebased_body_axis,
            stored_text_partition_dirty: para.stored_text_partition_dirty,
            stored_flow_shifted: para.stored_flow_shifted,
            cell_lines_edited: para.cell_lines_edited,
        }
    }

    fn restore(&self, para: &mut Paragraph) {
        para.line_segs = self.line_segs.clone();
        para.hwp3_saved_space_corrections = self.hwp3_saved_space_corrections.clone();
        para.layout_space_metrics = self.layout_space_metrics.clone();
        para.layout_object_projection = self.layout_object_projection;
        para.source_terminal_inline_shape_line = self.source_terminal_inline_shape_line.clone();
        para.layout_float_band = self.layout_float_band;
        para.hwpx_axis_shift = self.hwpx_axis_shift;
        para.layout_only_fill_lines = self.layout_only_fill_lines;
        para.source_line_seg_vertical_pos = self.source_line_seg_vertical_pos.clone();
        para.rebuilt_source_line_frame = self.rebuilt_source_line_frame;
        para.layout_stored_first_origin = self.layout_stored_first_origin;
        para.layout_rebased_body_axis = self.layout_rebased_body_axis;
        para.stored_text_partition_dirty = self.stored_text_partition_dirty;
        para.stored_flow_shifted = self.stored_flow_shifted;
        para.cell_lines_edited = self.cell_lines_edited;
    }
}

#[derive(Clone, Debug)]
struct ChangedPictureBodyRow {
    index: usize,
    before: PictureBodyRow,
    after: PictureBodyRow,
}

/// 줄이 참조하는 원문과 서식의 소유권. 편집 이후의 본문에 과거 줄을 덮지 않는다.
fn body_row_owner(para: &Paragraph) -> u64 {
    let mut hasher = DefaultHasher::new();
    para.text.hash(&mut hasher);
    para.char_offsets.hash(&mut hasher);
    para.char_count.hash(&mut hasher);
    para.para_shape_id.hash(&mut hasher);
    para.style_id.hash(&mut hasher);
    para.raw_break_type.hash(&mut hasher);
    para.control_mask.hash(&mut hasher);
    para.controls.len().hash(&mut hasher);
    for shape in &para.char_shapes {
        shape.start_pos.hash(&mut hasher);
        shape.char_shape_id.hash(&mut hasher);
    }
    hasher.finish()
}

#[derive(Clone, Debug)]
enum PictureBodyRows {
    /// 리사이즈 중에는 비교할 원래 줄을 유지한다. 명령 확정 때 바뀐 줄만 남긴다.
    Pending {
        owners: Vec<u64>,
        before: Vec<PictureBodyRow>,
    },
    Ready {
        owners: Vec<u64>,
        changed: Vec<ChangedPictureBodyRow>,
        restore_before: bool,
    },
}

impl PictureBodyRows {
    fn capture(paragraphs: &[Paragraph]) -> Self {
        Self::Pending {
            owners: paragraphs.iter().map(body_row_owner).collect(),
            before: paragraphs.iter().map(PictureBodyRow::capture).collect(),
        }
    }

    fn seal(&mut self, paragraphs: &[Paragraph]) -> Result<(), HwpError> {
        self.validate(paragraphs)?;
        let Self::Pending { owners, before } = self else {
            return Ok(());
        };
        let changed = before
            .iter()
            .zip(paragraphs)
            .enumerate()
            .filter_map(|(index, (before, para))| {
                let after = PictureBodyRow::capture(para);
                (before != &after).then(|| ChangedPictureBodyRow {
                    index,
                    before: before.clone(),
                    after,
                })
            })
            .collect();
        *self = Self::Ready {
            owners: std::mem::take(owners),
            changed,
            restore_before: true,
        };
        Ok(())
    }

    fn validate(&self, paragraphs: &[Paragraph]) -> Result<(), HwpError> {
        let owners = match self {
            Self::Pending { owners, .. } | Self::Ready { owners, .. } => owners,
        };
        if owners.len() != paragraphs.len() {
            return Err(error("그림 변환 복원 본문 문단 수가 바뀌었습니다"));
        }
        if owners
            .iter()
            .zip(paragraphs)
            .any(|(owner, para)| *owner != body_row_owner(para))
        {
            return Err(error("그림 변환 이후 본문 글자 또는 서식이 바뀌었습니다"));
        }
        Ok(())
    }

    fn swap(&mut self, paragraphs: &mut [Paragraph]) {
        if let Self::Ready {
            changed,
            restore_before,
            ..
        } = self
        {
            for row in changed {
                if *restore_before {
                    row.before.restore(&mut paragraphs[row.index]);
                } else {
                    row.after.restore(&mut paragraphs[row.index]);
                }
            }
            *restore_before = !*restore_before;
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PictureTransformCapture {
    target: Target,
    identity: (u32, u32, u16),
    common: CommonObjAttr,
    shape: ShapeComponentAttr,
    rows: Option<PictureBodyRows>,
    /// The lines around a picture in a cell, a header or a footer.
    near_lines: [Option<PictureBodyRows>; 2],
    /// A higher picture makes its table cell higher. First the heights for this state, then for the other one.
    cell: [Option<PictureCellHeights>; 2],
    /// Does the section use the rules for its saved layout? First the answer for this state, then for the other one.
    saved_rules: [bool; 2],
    /// The command of the editor is complete. Before that, a drag still changes the size.
    sealed: bool,
}

fn error(message: &str) -> HwpError {
    HwpError::RenderError(message.to_owned())
}

fn identity(picture: &Picture) -> (u32, u32, u16) {
    (
        picture.instance_id,
        picture.common.instance_id,
        picture.image_attr.bin_data_id,
    )
}

impl DocumentCore {
    /// The picture at this place, to read it.
    pub(crate) fn picture_transform_target_ref(
        &self,
        target: &Target,
    ) -> Result<&Picture, HwpError> {
        let body = || {
            self.document
                .sections
                .get(target.sec)
                .ok_or_else(|| error("그림 변환 구역이 없습니다"))
        };
        let paragraph = if let Some(hf) = &target.header_footer {
            let control = body()?
                .paragraphs
                .get(hf.outer_para_idx)
                .and_then(|p| p.controls.get(hf.outer_control_idx))
                .ok_or_else(|| error("머리말/꼬리말 경로가 없습니다"))?;
            let paragraphs = match control {
                Control::Header(h) if hf.kind == "header" => &h.paragraphs,
                Control::Footer(f) if hf.kind == "footer" => &f.paragraphs,
                _ => return Err(error("머리말/꼬리말 종류가 다릅니다")),
            };
            paragraphs
                .get(target.ppi)
                .ok_or_else(|| error("머리말/꼬리말 문단이 없습니다"))?
        } else if target.cell_path.is_empty() {
            return self.resolve_picture_control_ref(target.sec, target.ppi, target.ci);
        } else {
            self.resolve_paragraph_by_path(target.sec, target.ppi, &target.path())?
        };
        match paragraph.controls.get(target.ci) {
            Some(Control::Picture(p)) => Ok(p),
            Some(Control::Shape(s)) => match s.as_ref() {
                ShapeObject::Picture(p) => Ok(p),
                _ => Err(error("변환 복원 대상이 그림이 아닙니다")),
            },
            _ => Err(error("변환 복원 대상이 그림이 아닙니다")),
        }
    }

    pub(crate) fn picture_transform_target(
        &mut self,
        target: &Target,
    ) -> Result<&mut Picture, HwpError> {
        if target.header_footer.is_none() && target.cell_path.is_empty() {
            return self.resolve_picture_control_mut(target.sec, target.ppi, target.ci);
        }
        let section = self
            .document
            .sections
            .get_mut(target.sec)
            .ok_or_else(|| error("그림 변환 구역이 없습니다"))?;
        let paragraph = if let Some(hf) = &target.header_footer {
            let control = section
                .paragraphs
                .get_mut(hf.outer_para_idx)
                .and_then(|p| p.controls.get_mut(hf.outer_control_idx))
                .ok_or_else(|| error("머리말/꼬리말 경로가 없습니다"))?;
            let paragraphs = match control {
                Control::Header(h) if hf.kind == "header" => &mut h.paragraphs,
                Control::Footer(f) if hf.kind == "footer" => &mut f.paragraphs,
                _ => return Err(error("머리말/꼬리말 종류가 다릅니다")),
            };
            paragraphs
                .get_mut(target.ppi)
                .ok_or_else(|| error("머리말/꼬리말 문단이 없습니다"))?
        } else {
            Self::resolve_cell_paragraph_mut(section, target.ppi, &target.path())?
        };
        match paragraph.controls.get_mut(target.ci) {
            Some(Control::Picture(p)) => Ok(p),
            Some(Control::Shape(s)) => match s.as_mut() {
                ShapeObject::Picture(p) => Ok(p),
                _ => Err(error("변환 복원 대상이 그림이 아닙니다")),
            },
            _ => Err(error("변환 복원 대상이 그림이 아닙니다")),
        }
    }

    pub fn capture_picture_transform_native(&mut self, target_json: &str) -> Result<u32, HwpError> {
        // 자동 축출로 기존 Undo를 깨뜨리지 않는다. 한도에서는 변경 전에 실패한다.
        if self.picture_transform_store.len() >= 4096 {
            return Err(error("그림 변환 보관 한도 초과"));
        }
        let next = self
            .next_picture_transform_id
            .checked_add(1)
            .ok_or_else(|| error("그림 변환 ID 소진"))?;
        let target = Target::parse(target_json)?;
        let picture = self.picture_transform_target(&target)?;
        let mut capture = PictureTransformCapture {
            identity: identity(picture),
            common: picture.common.clone(),
            shape: picture.shape_attr.clone(),
            target,
            rows: None,
            near_lines: [None, None],
            cell: [None, None],
            saved_rules: [true; 2],
            sealed: false,
        };
        capture.saved_rules[1] = self.has_saved_rules(capture.target.sec);
        capture.cell[1] = self.cell_heights_of(&capture.target);
        for index in 0..capture.near_lines.len() {
            let paragraphs = self.near_paragraphs(&capture.target, index);
            capture.near_lines[index] = paragraphs.map(|lines| PictureBodyRows::capture(lines));
        }
        let body_target =
            capture.target.header_footer.is_none() && capture.target.cell_path.is_empty();
        if capture.target.preserve_body_rows.unwrap_or(body_target) {
            let paragraphs = &self.document.sections[capture.target.sec].paragraphs;
            capture.rows = Some(PictureBodyRows::capture(paragraphs));
        }
        let id = self.next_picture_transform_id;
        self.next_picture_transform_id = next;
        self.picture_transform_store.push((id, capture));
        Ok(id)
    }

    /// The command is complete. Only the lines that it changed stay here. The document does not change.
    pub fn seal_picture_transform_native(&mut self, id: u32) -> Result<(), HwpError> {
        let index = (self.picture_transform_store.iter())
            .position(|(key, _)| *key == id)
            .ok_or_else(|| error("그림 변환 보관 ID가 없습니다"))?;
        let mut capture = self.picture_transform_store[index].1.clone();
        if !capture.sealed {
            capture.saved_rules[0] = self.has_saved_rules(capture.target.sec);
            capture.cell[0] = self.cell_heights_of(&capture.target);
        }
        capture.sealed = true;
        if let Some(rows) = capture.rows.as_mut() {
            let section = self
                .document
                .sections
                .get(capture.target.sec)
                .ok_or_else(|| error("그림 변환 구역이 없습니다"))?;
            rows.seal(&section.paragraphs)?;
        }
        for (near, rows) in capture.near_lines.iter_mut().enumerate() {
            let paragraphs = self.near_paragraphs(&capture.target, near);
            if let (Some(rows), Some(paragraphs)) = (rows, paragraphs) {
                rows.seal(paragraphs)?;
            }
        }
        self.picture_transform_store[index].1 = capture;
        Ok(())
    }

    /// Undo and redo: the document and the journal exchange their states.
    pub fn swap_picture_transform_native(&mut self, id: u32) -> Result<(), HwpError> {
        let index = self
            .picture_transform_store
            .iter()
            .position(|(key, _)| *key == id)
            .ok_or_else(|| error("그림 변환 보관 ID가 없습니다"))?;
        // A caller without a seal completes its command here.
        self.seal_picture_transform_native(id)?;
        let mut capture = self.picture_transform_store[index].1.clone();
        let picture = self.picture_transform_target(&capture.target)?;
        if identity(picture) != capture.identity {
            return Err(error("그림 변환 복원 대상이 바뀌었습니다"));
        }
        std::mem::swap(&mut picture.common, &mut capture.common);
        std::mem::swap(&mut picture.shape_attr, &mut capture.shape);
        let target = capture.target.clone();
        if let Some(rows) = capture.rows.as_mut() {
            rows.swap(&mut self.document.sections[target.sec].paragraphs);
        }
        for (index, rows) in capture.near_lines.iter_mut().enumerate() {
            if let (Some(rows), Some(paragraphs)) = (rows, self.near_paragraphs(&target, index)) {
                rows.swap(paragraphs);
            }
        }
        if let Some(heights) = capture.cell[1] {
            self.set_cell_heights_of(&target, heights);
        }
        capture.cell.swap(0, 1);
        // A different edit since then can have turned the rules off. Then they stay off.
        let rules = self.has_saved_rules(target.sec);
        let section = &mut self.document.sections[target.sec];
        if let Some(seal) = &mut section.raw_provenance {
            seal.positions_kept = capture.saved_rules[1] && (rules || !capture.saved_rules[0]);
        }
        capture.saved_rules.swap(0, 1);
        self.picture_transform_store[index].1 = capture;
        self.document.sections[target.sec].raw_stream = None;
        self.recompose_restored_section(target.sec);
        self.paginate_if_needed();
        self.invalidate_page_tree_cache();
        self.event_log.push(DocumentEvent::PictureResized {
            section: target.sec,
            para: target.ppi,
            ctrl: target.ci,
        });
        Ok(())
    }

    fn has_saved_rules(&self, section: usize) -> bool {
        (self.document.sections.get(section)).is_some_and(|section| !section.layout_edited())
    }

    /// The table and the number of the cell around a picture. A nested table has no height to follow.
    fn cell_of(&mut self, target: &Target) -> Option<(&mut Table, usize)> {
        let &[(control, cell, _)] = target.path().as_slice() else {
            return None;
        };
        let section = self.document.sections.get_mut(target.sec)?;
        match section
            .paragraphs
            .get_mut(target.ppi)?
            .controls
            .get_mut(control)?
        {
            Control::Table(table) if cell < table.cells.len() => Some((table, cell)),
            _ => None,
        }
    }

    /// 0: the paragraph with the table of the picture. 1: the paragraphs in the same cell, header or footer.
    fn near_paragraphs(&mut self, target: &Target, index: usize) -> Option<&mut [Paragraph]> {
        if index == 1 && target.header_footer.is_none() {
            let path = target.path();
            let cell = self.get_cell_paragraphs_mut_by_path(target.sec, target.ppi, &path);
            return cell.ok().map(Vec::as_mut_slice);
        }
        let paragraphs = &mut self.document.sections.get_mut(target.sec)?.paragraphs;
        match &target.header_footer {
            Some(outer) => (paragraphs.get_mut(outer.outer_para_idx)?.controls)
                .get_mut(outer.outer_control_idx)?
                .header_footer_paragraphs_mut()
                .map(Vec::as_mut_slice),
            None => paragraphs.get_mut(target.ppi).map(std::slice::from_mut),
        }
    }

    fn cell_heights_of(&self, target: &Target) -> Option<PictureCellHeights> {
        if target.header_footer.is_some() {
            return None;
        }
        self.picture_cell_heights(target.sec, target.ppi, &target.path(), target.ci)
    }

    fn set_cell_heights_of(&mut self, target: &Target, heights: PictureCellHeights) {
        if let Some((table, cell)) = self.cell_of(target) {
            table.cells[cell].height = heights.cell;
            table.sync_ctrl_height(heights.table);
        }
    }

    /// The heights at the start of a drag that changes the size of this picture now.
    pub(crate) fn cell_heights_before_drag(
        &self,
        section: usize,
        paragraph: usize,
        path: &[(usize, usize, usize)],
        control: usize,
    ) -> Option<PictureCellHeights> {
        let mut captures = (self.picture_transform_store.iter()).map(|(_, capture)| capture);
        captures
            .find(|capture| {
                let target = &capture.target;
                !capture.sealed
                    && target.header_footer.is_none()
                    && (target.sec, target.ppi, target.ci) == (section, paragraph, control)
                    && target.path() == path
            })
            .and_then(|capture| capture.cell[1])
    }

    pub fn discard_picture_transform_native(&mut self, id: u32) {
        self.picture_transform_store.retain(|(key, _)| *key != id);
    }
}
