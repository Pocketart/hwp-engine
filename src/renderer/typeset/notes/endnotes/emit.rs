//! 확정한 미주 분할/전체 배치와 단 전환 적용.

use crate::renderer::typeset::{
    Control, FormattedParagraph, PageItem, Paragraph, TypesetEngine, TypesetState,
};

/// 문단과 그 개체를 실제 방출 순서로 묶는다. fit 측정도 같은 항목을 소비한다.
pub(super) fn endnote_paragraph_items(
    paragraph: &Paragraph,
    para_index: usize,
    omit_paragraph_host: bool,
) -> Vec<PageItem> {
    let table_only = paragraph.text.is_empty()
        && paragraph
            .controls
            .iter()
            .any(|control| matches!(control, Control::Table(_)))
        && !paragraph
            .controls
            .iter()
            .any(|control| matches!(control, Control::Equation(_)));
    let mut items = Vec::new();
    if !table_only && !omit_paragraph_host {
        items.push(PageItem::FullParagraph { para_index });
    }
    for (control_index, control) in paragraph.controls.iter().enumerate() {
        match control {
            Control::Table(_) if table_only => {
                items.push(PageItem::Table {
                    para_index,
                    control_index,
                });
            }
            Control::Shape(_) | Control::Picture(_) => {
                items.push(PageItem::Shape {
                    para_index,
                    control_index,
                });
            }
            _ => {}
        }
    }
    items
}

impl TypesetEngine {
    /// [#2064 추출] P8: split 후보가 확정된 미주 문단의 PartialParagraph 방출 —
    /// 원본 무변경 이동. 반환: split 방출 수행 여부 (caller 의 split_endnote_emitted).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer::typeset) fn emit_endnote_split(
        &self,
        st: &mut TypesetState,
        fmt: &FormattedParagraph,
        en_para: &Paragraph,
        split_candidate: Option<usize>,
        en_para_idx: usize,
        en_advance: f64,
        endnote_has_text_or_equation: bool,
        non_tac_object_height: Option<f64>,
        pre_emit_tail_before_non_tac_object_advance: bool,
    ) -> bool {
        let mut emitted = false;
        if let Some(split_line) = split_candidate {
            let first_h = fmt.line_advances_sum(0..split_line);
            st.append_item(PageItem::PartialParagraph {
                para_index: en_para_idx,
                start_line: 0,
                end_line: split_line,
            });
            st.advance_flow_by(first_h);
            st.mark_endnote_flow();
            st.advance_column_or_new_page();
            let rest_h =
                fmt.line_advances_sum(split_line..fmt.line_heights.len()) + fmt.spacing_after;
            st.append_item(PageItem::PartialParagraph {
                para_index: en_para_idx,
                start_line: split_line,
                end_line: fmt.line_heights.len(),
            });
            st.advance_flow_by(rest_h);
            st.mark_endnote_flow();
            emitted = true;
        } else {
            let pre_emitted_non_tac_object_only_para = pre_emit_tail_before_non_tac_object_advance
                && non_tac_object_height.is_some()
                && !endnote_has_text_or_equation;
            for item in
                endnote_paragraph_items(en_para, en_para_idx, pre_emitted_non_tac_object_only_para)
            {
                st.append_item(item);
                st.mark_endnote_flow();
            }
            // The layout puts a picture in the line below the text before it, and not beside it.
            st.advance_flow_by(en_advance);
        }
        emitted
    }
}
