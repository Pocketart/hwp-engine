//! Puts a new control at the caret of the editor.
//!
//! A caret offset counts letters and also inline objects. The `..._native` functions expect a text
//! offset, which counts only letters. Two places beside an object have the same text offset, so
//! these functions also find the place in `controls`.

use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::paragraph::Paragraph;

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
        self.insert_new_number_at(section_idx, para_idx, offset, start_num, Some(index))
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
