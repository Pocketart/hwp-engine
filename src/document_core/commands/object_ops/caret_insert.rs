//! Puts a new control at the caret of the editor.
//!
//! A caret offset counts letters and also inline objects. The `..._native` functions expect a text
//! offset, which counts only letters. Two places beside an object have the same text offset, so
//! these functions also find the place in `controls`.

use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::{AutoNumberType, Control};
use crate::model::paragraph::Paragraph;

/// The names of the kinds are those of HWPX (`numType`), in small letters.
fn number_kind(name: &str) -> Result<AutoNumberType, HwpError> {
    Ok(match name {
        "page" => AutoNumberType::Page,
        "picture" => AutoNumberType::Picture,
        "table" => AutoNumberType::Table,
        "equation" => AutoNumberType::Equation,
        "footnote" => AutoNumberType::Footnote,
        "endnote" => AutoNumberType::Endnote,
        _ => return Err(HwpError::RenderError(format!("모르는 번호 종류: {name}"))),
    })
}

/// A note or a caption with a number can be in this control.
fn holds_text(control: &Control) -> bool {
    matches!(control, Control::Table(_) | Control::Shape(_))
}

impl DocumentCore {
    fn body_insert_point_at_caret(
        &self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
    ) -> Result<(usize, usize), HwpError> {
        let para: &Paragraph = self
            .document
            .sections
            .get(section_idx)
            .and_then(|section| section.paragraphs.get(para_idx))
            .ok_or_else(|| {
                HwpError::RenderError(format!("구역 {section_idx} / 문단 {para_idx} 없음"))
            })?;
        Self::control_insert_point_at_caret(para, caret)
    }

    pub fn insert_footnote_logical_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
    ) -> Result<String, HwpError> {
        let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
        self.insert_footnote_at(section_idx, para_idx, offset, Some(index))
    }

    pub fn insert_endnote_logical_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
    ) -> Result<String, HwpError> {
        let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
        self.insert_endnote_at(section_idx, para_idx, offset, Some(index))
    }

    pub fn insert_equation_logical_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
        script: &str,
        font_size: u32,
        color: u32,
    ) -> Result<String, HwpError> {
        let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
        self.insert_equation_at(
            section_idx,
            para_idx,
            offset,
            script,
            font_size,
            color,
            Some(index),
        )
    }

    pub fn insert_new_number_logical_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
        start_num: u16,
    ) -> Result<String, HwpError> {
        let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
        self.insert_new_number_at(
            section_idx,
            para_idx,
            offset,
            start_num,
            Some(index),
            AutoNumberType::Page,
        )
    }

    /// Restarts the page numbers, or the numbers of the pictures, tables, equations, footnotes or endnotes.
    /// `path` is the way to a paragraph in a table or a text box. For the body it is empty.
    pub fn insert_new_number_of_kind_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        path: &[(usize, usize, usize)],
        caret: usize,
        start_num: u16,
        kind: &str,
    ) -> Result<String, HwpError> {
        let kind = number_kind(kind)?;
        let result = if path.is_empty() {
            let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
            self.insert_new_number_at(section_idx, para_idx, offset, start_num, Some(index), kind)?
        } else {
            self.insert_new_number_in_cell_at(section_idx, para_idx, path, caret, start_num, kind)?
        };
        self.renumber_after_new_number(section_idx, kind);
        Ok(result)
    }

    /// The numbers after a new number that came or went.
    pub(crate) fn renumber_after_new_number(&mut self, section_idx: usize, kind: AutoNumberType) {
        match kind {
            AutoNumberType::Footnote => self.refresh_footnote_numbers(section_idx),
            AutoNumberType::Endnote => {
                self.refresh_endnote_numbers(section_idx);
                self.recompose_numbered(section_idx, |control| {
                    matches!(control, Control::Endnote(_))
                });
                self.paginate_if_needed();
            }
            AutoNumberType::Picture | AutoNumberType::Table | AutoNumberType::Equation => {
                crate::parser::assign_auto_numbers(&mut self.document);
                for section in section_idx..self.document.sections.len() {
                    self.recompose_numbered(section, |control| {
                        matches!(
                            control,
                            Control::AutoNumber(_)
                                | Control::Table(_)
                                | Control::Picture(_)
                                | Control::Shape(_)
                                | Control::Equation(_)
                        )
                    });
                }
                self.paginate_if_needed();
            }
            AutoNumberType::Page | AutoNumberType::TotalPage => return,
        }
        self.invalidate_page_tree_cache();
    }

    /// Composes the paragraphs that can show one of the changed numbers.
    fn recompose_numbered(&mut self, section_idx: usize, shows: fn(&Control) -> bool) {
        let changed: Vec<usize> = (self.document.sections[section_idx].paragraphs.iter())
            .enumerate()
            .filter(|(_, para)| {
                (para.controls.iter()).any(|control| shows(control) || holds_text(control))
            })
            .map(|(index, _)| index)
            .collect();
        self.recompose_paragraphs(section_idx, changed);
    }

    pub fn add_bookmark_logical_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        caret: usize,
        name: &str,
    ) -> Result<String, HwpError> {
        let (offset, index) = self.body_insert_point_at_caret(section_idx, para_idx, caret)?;
        self.add_bookmark_at_control(section_idx, para_idx, offset, name, Some(index))
    }
}
