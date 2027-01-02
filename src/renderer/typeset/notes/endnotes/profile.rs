//! The spaces and separators of endnotes, as the document has them.

use crate::renderer::typeset::{hwpunit_to_px, FootnoteShape};

pub(in crate::renderer::typeset) fn endnote_separator_below_margin(shape: &FootnoteShape) -> i16 {
    shape.separator_below_margin_hu()
}

pub(in crate::renderer::typeset) fn endnote_between_notes_margin(shape: &FootnoteShape) -> u16 {
    shape.between_notes_margin_hu()
}

// 3-09월_교육_통합_2022.hwp의 기본 "미주 사이 7mm"는 원본 LINE_SEG
// 흐름에 이미 상당 부분 녹아 있어 추가 pagination 높이로 더하지 않는다.
// 별도 저장한 "미주사이20" 기준 파일에서는 7mm를 넘는 초과분만 다음
// 미주 묶음 vpos에 반영할 때 한컴오피스의 24쪽 분기와 맞는다.
pub(in crate::renderer::typeset) const ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU: i32 = 1984;
pub(in crate::renderer::typeset) const ENDNOTE_COMPACT_SEPARATOR_BELOW_MAX_HU: i16 = 1000;

#[derive(Clone, Copy, Debug)]
pub(in crate::renderer::typeset) struct EndnoteFlowProfile {
    pub(in crate::renderer::typeset) separator_above_hu: i32,
    pub(in crate::renderer::typeset) separator_below_hu: i32,
    pub(in crate::renderer::typeset) between_notes_hu: i32,
    pub(in crate::renderer::typeset) visible_separator: bool,
    pub(in crate::renderer::typeset) absorbed_between_notes_gap: bool,
    pub(in crate::renderer::typeset) compact_separator_below: bool,
}

impl EndnoteFlowProfile {
    pub(in crate::renderer::typeset) fn from_shape(shape: &FootnoteShape) -> Self {
        let separator_above_hu = shape.separator_above_margin_hu() as i32;
        let separator_below_hu = endnote_separator_below_margin(shape) as i32;
        let between_notes_hu = endnote_between_notes_margin(shape) as i32;
        let visible_separator = endnote_has_visible_separator(shape);
        let absorbed_between_notes_gap = endnote_has_absorbed_between_notes_gap(shape);
        let compact_separator_below =
            separator_below_hu <= ENDNOTE_COMPACT_SEPARATOR_BELOW_MAX_HU as i32;

        Self {
            separator_above_hu,
            separator_below_hu,
            between_notes_hu,
            visible_separator,
            absorbed_between_notes_gap,
            compact_separator_below,
        }
    }

    pub(in crate::renderer::typeset) fn zero_spacing(self) -> bool {
        self.separator_above_hu == 0 && self.between_notes_hu == 0 && self.separator_below_hu == 0
    }

    pub(in crate::renderer::typeset) fn default_or_compact_between_notes(self) -> bool {
        self.between_notes_hu <= ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
            || self.absorbed_between_notes_gap
    }

    pub(in crate::renderer::typeset) fn default_between_notes(self) -> bool {
        self.between_notes_hu <= ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
    }

    pub(in crate::renderer::typeset) fn nonzero_default_between_notes(self) -> bool {
        self.between_notes_hu > 0 && self.default_between_notes()
    }

    pub(in crate::renderer::typeset) fn visible_nonzero_default_between_notes(self) -> bool {
        self.visible_separator && self.nonzero_default_between_notes()
    }

    pub(in crate::renderer::typeset) fn visible_non_default_between_notes(self) -> bool {
        self.visible_separator && !self.default_between_notes()
    }

    pub(in crate::renderer::typeset) fn large_between_notes(self) -> bool {
        self.between_notes_hu > ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
            && !self.absorbed_between_notes_gap
    }

    pub(in crate::renderer::typeset) fn visible_large_between_notes(self) -> bool {
        self.visible_separator && self.large_between_notes()
    }

    pub(in crate::renderer::typeset) fn no_separator_large_between_notes(self) -> bool {
        !self.visible_separator && self.large_between_notes()
    }

    pub(in crate::renderer::typeset) fn large_separator_margin(self) -> bool {
        self.separator_above_hu > ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
            || self.separator_below_hu > ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
    }

    pub(in crate::renderer::typeset) fn visible_zero_between_large_separator_margin(self) -> bool {
        self.visible_separator && self.between_notes_hu == 0 && self.large_separator_margin()
    }

    /// [#4318] 구분선 위/아래가 모두 7mm를 넘는 20mm급이고, 미주 사이는
    /// 기본(0이 아닌 7mm 이하). 0/0/0·미주사이 0·미주사이 20은 제외한다.
    pub(in crate::renderer::typeset) fn visible_both_large_separator_default_between(self) -> bool {
        self.visible_separator
            && self.separator_above_hu > ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
            && self.separator_below_hu > ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU
            && self.nonzero_default_between_notes()
    }

    pub(in crate::renderer::typeset) fn visible_large_between_zero_above_compact_below(
        self,
    ) -> bool {
        self.visible_large_between_notes()
            && self.separator_above_hu == 0
            && self.compact_separator_below
    }

    pub(in crate::renderer::typeset) fn pagination_between_notes_margin(self) -> i32 {
        if self.visible_separator && self.absorbed_between_notes_gap {
            0
        } else {
            (self.between_notes_hu - ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU).max(0)
        }
    }

    /// 구분선 영역이 흐름에서 차지하는 높이 = 위 여백 + 아래 여백. 선 굵기는 더하지 않는다
    /// — 한컴은 구분선을 위 여백 끝에 긋고 첫 미주를 그 자리 + 아래 여백에 놓는다(#6574,
    /// 3-09·3-10·3-11월 통합 정본 13벌에서 제목 = 선 + 아래 여백 ±1px, 아래 여백 0·7·20mm).
    pub(in crate::renderer::typeset) fn separator_height_px(self, dpi: f64) -> f64 {
        hwpunit_to_px(self.separator_above_hu, dpi) + hwpunit_to_px(self.separator_below_hu, dpi)
    }
}

pub(in crate::renderer::typeset) fn endnote_between_notes_pagination_margin(
    shape: &FootnoteShape,
) -> i32 {
    // 7mm 기본값은 저장 LINE_SEG 흐름에 이미 녹아 있지만, 20mm처럼 커진
    // "미주 사이" 초과분은 번호 경계마다 pagination vpos에도 온전히
    // 반영해야 한컴의 단 분기와 맞는다.
    (endnote_between_notes_margin(shape) as i32 - ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU).max(0)
}

pub(in crate::renderer::typeset) fn endnote_has_absorbed_between_notes_gap(
    shape: &FootnoteShape,
) -> bool {
    let between = endnote_between_notes_margin(shape) as i32;
    if between <= ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU {
        return false;
    }

    // 한컴 기본 근방의 "미주 사이"는 구분선 아래가 작고 구분선 위가 충분하면
    // 단 전환 기준에서는 별도 20mm 블록처럼 소비되지 않고 앞쪽 여백에 흡수된다.
    let below = endnote_separator_below_margin(shape) as i32;
    let above = shape.separator_above_margin_hu() as i32;
    below <= ENDNOTE_BETWEEN_NOTES_BASE_FLOW_HU && above > 0 && between <= above
}

pub(in crate::renderer::typeset) fn endnote_has_compact_separator_below(
    shape: &FootnoteShape,
) -> bool {
    endnote_separator_below_margin(shape) <= ENDNOTE_COMPACT_SEPARATOR_BELOW_MAX_HU
}

pub(in crate::renderer::typeset) fn endnote_has_visible_separator(shape: &FootnoteShape) -> bool {
    shape.separator_line_type != 0 && shape.separator_line_width != 0
}
