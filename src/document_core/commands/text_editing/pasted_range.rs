//! Deletes the content that a paste put in, and nothing else.
//!
//! A floating picture has no place for the caret. A character offset at the end of the pasted text does not tell if the
//! range ends in front of the picture or behind it, and `delete_range_native` removes the picture. A paste returns the
//! number of such objects as `objectsAfter`, and this function keeps them.

use super::*;

/// The objects at this character offset that go with the text when a paragraph is split.
fn objects_at(para: &Paragraph, offset: usize) -> Vec<usize> {
    // In a paragraph without text, the positions after the first object are beyond the end.
    let length = para.text.chars().count();
    let positions = para.control_text_positions();
    (para.controls.iter().enumerate())
        .filter(|(index, control)| {
            Paragraph::is_split_movable_control(control)
                && positions.get(*index).map(|&at| at.min(length)) == Some(offset)
        })
        .map(|(index, _)| index)
        .collect()
}

/// The number of objects that stand directly at this character offset.
pub(in crate::document_core::commands) fn object_count_at(
    para: &Paragraph,
    offset: usize,
) -> usize {
    objects_at(para, offset).len()
}

impl DocumentCore {
    /// Deletes from the caret of `paste_internal_native` to the place that it returned. All offsets count characters.
    /// The last `objects_after` objects at the end stay, because they were in the document before the paste.
    pub fn delete_pasted_range_native(
        &mut self,
        section_idx: usize,
        start_para: usize,
        start_offset: usize,
        end_para: usize,
        end_offset: usize,
        objects_after: usize,
    ) -> Result<String, HwpError> {
        let length = |para: usize| {
            let section = self.document.sections.get(section_idx)?;
            Some(section.paragraphs.get(para)?.text.chars().count())
        };
        let inside = length(start_para).is_some_and(|length| start_offset <= length)
            && length(end_para).is_some_and(|length| end_offset <= length);
        if !inside || (start_para, start_offset) > (end_para, end_offset) {
            return Err(HwpError::RenderError(
                "The pasted range is not in the document".into(),
            ));
        }

        let paragraphs = &self.document.sections[section_idx].paragraphs;
        let mut pasted = objects_at(&paragraphs[end_para], end_offset);
        pasted.truncate(pasted.len().saturating_sub(objects_after));
        let mut last = paragraphs[end_para].clone();
        for &index in pasted.iter().rev() {
            last.remove_control(index);
        }
        // Refuse what the deletion does not support before the first change.
        if start_para == end_para {
            boundary_controls_to_delete(&last, (start_offset, false), (end_offset, false))?;
        } else {
            let first = &paragraphs[start_para];
            let first_end = (first.text.chars().count(), true);
            boundary_controls_to_delete(first, (start_offset, false), first_end)?;
            boundary_controls_to_delete(&last, (0, false), (end_offset, false))?;
        }

        let only_objects = start_para == end_para && start_offset == end_offset;
        let retained_origin = self.terminal_float_edit_origin(section_idx, start_para);
        if !pasted.is_empty() {
            let kept: Vec<usize> = self
                .text_reflowed_table_control_indices_at(section_idx, end_para)
                .into_iter()
                .filter(|index| !pasted.contains(index))
                .map(|index| index - pasted.iter().filter(|&&gone| gone < index).count())
                .collect();
            self.forget_text_reflowed_tables_in_paragraph_at(section_idx, end_para);
            self.document.sections[section_idx].raw_stream = None;
            self.document.sections[section_idx].paragraphs[end_para] = last;
            self.inherit_text_reflowed_table_controls(section_idx, end_para, 0, &kept)?;
            if only_objects {
                let stored_end = crate::renderer::composer::paragraph_flow_end(
                    &self.document.sections[section_idx].paragraphs[start_para],
                );
                self.reflow_body_edit_vpos(section_idx, start_para, stored_end, retained_origin);
            }
        }
        self.delete_range_internal(
            section_idx,
            start_para,
            start_offset,
            end_para,
            end_offset,
            None,
            Some((false, false)),
            None,
        )
    }
}
