//! Puts a new picture into the text at the caret, as one large letter.
//!
//! A pasted picture goes into the paragraph of the caret, also in a table cell or in a text box. It moves
//! with the text, and the row of the table gets higher.

use crate::document_core::helpers::text_to_logical_offset;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::event::DocumentEvent;
use crate::model::image::Picture;
use crate::model::paragraph::Paragraph;
use crate::model::shape::{CommonObjAttr, HorzRelTo, ObjectNumberingType, TextWrap, VertRelTo};
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::{hwpunit_to_px, px_to_hwpunit};

/// One pixel of a picture, as Hancom's program inserts it at 100 percent.
const PX: f64 = 75.0;

/// The path of a cell or of a text box, as in the functions with `cell_path`. It is empty for the body.
type CellPath = [(usize, usize, usize)];

impl DocumentCore {
    /// Puts a picture at the caret. `caret` counts letters and inline objects.
    ///
    /// The picture has its own size if there is room. If not, it gets smaller and keeps its ratio. The result
    /// has `paraIdx`, `controlIdx` and `logicalOffset`, the place of the caret after the picture.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_inline_picture_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
        caret: usize,
        image: &[u8],
        natural_px: (u32, u32),
        extension: &str,
        description: &str,
    ) -> Result<String, HwpError> {
        let own = [natural_px.0, natural_px.1].map(|side| f64::from(side) * PX);
        let size = self.size_in_text(section_idx, para_idx, cell_path, caret, own)?;
        let place = (section_idx, para_idx, cell_path, caret);
        self.insert_sized_inline_picture(place, image, size, natural_px, extension, description)
    }

    /// The same for a caller that knows the size. `char_offset` counts only letters. A size of 0 is the own size.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_picture_in_text_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
        char_offset: usize,
        image: &[u8],
        size: (u32, u32),
        natural_px: (u32, u32),
        extension: &str,
        description: &str,
    ) -> Result<String, HwpError> {
        let para = self.paragraph_of_text(section_idx, para_idx, cell_path)?;
        let caret = text_to_logical_offset(para, char_offset);
        if size.0 == 0 || size.1 == 0 {
            return self.insert_inline_picture_native(
                section_idx,
                para_idx,
                cell_path,
                caret,
                image,
                natural_px,
                extension,
                description,
            );
        }
        let place = (section_idx, para_idx, cell_path, caret);
        self.insert_sized_inline_picture(place, image, size, natural_px, extension, description)
    }

    fn insert_sized_inline_picture(
        &mut self,
        (section_idx, para_idx, cell_path, caret): (usize, usize, &CellPath, usize),
        image: &[u8],
        (width, height): (u32, u32),
        natural_px: (u32, u32),
        extension: &str,
        description: &str,
    ) -> Result<String, HwpError> {
        if image.is_empty() || natural_px.0 == 0 || natural_px.1 == 0 {
            return Err(HwpError::RenderError("The picture is empty".to_owned()));
        }
        // Hancom's program writes the same values for a picture in the text.
        let mut common = CommonObjAttr {
            ctrl_id: 0x6773_6F20, // "gso "
            numbering_type: ObjectNumberingType::Picture,
            treat_as_char: true,
            vert_rel_to: VertRelTo::Para,
            horz_rel_to: HorzRelTo::Column,
            text_wrap: TextWrap::TopAndBottom,
            flow_with_text: true,
            width,
            height,
            z_order: 1,
            description: description.to_owned(),
            ..Default::default()
        };
        common.attr = crate::serializer::control::pack_common_attr_bits(&common);
        let bin_data_id = self.register_embedded_bin_data(image, extension);
        let picture = self.new_embedded_picture(common, bin_data_id, natural_px)?;

        self.put_picture_in_text(section_idx, para_idx, cell_path, caret, picture)
    }

    /// Puts the copied picture at the caret, as [`Self::insert_inline_picture_native`] does with a new one.
    ///
    /// The copy keeps its crop, its caption and its other settings. The result has `"ok":false` if this is not
    /// the right paste: if more than one picture was copied, or if a floating picture goes to the body.
    pub fn paste_picture_in_text_native(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
        caret: usize,
    ) -> Result<String, HwpError> {
        let is_for_text = |para: &Paragraph| match para.controls.as_slice() {
            [Control::Picture(picture)] => {
                para.text.is_empty() && (picture.common.treat_as_char || !cell_path.is_empty())
            }
            _ => false,
        };
        let mut copied = match self.clipboard.as_ref().map(|copy| &copy.paragraphs[..]) {
            Some([para]) if is_for_text(para) => vec![para.clone()],
            _ => return Ok("{\"ok\":false}".to_owned()),
        };
        super::super::clone_identity::reidentify_clipboard(&self.document, &mut copied)?;
        let Some(Control::Picture(picture)) = copied.remove(0).controls.pop() else {
            return Ok("{\"ok\":false}".to_owned());
        };
        let mut picture = *picture;
        let frame = [picture.common.width, picture.common.height].map(f64::from);
        let (width, _) = self.size_in_text(section_idx, para_idx, cell_path, caret, frame)?;
        let scale = f64::from(width) / frame[0].max(1.0);
        if scale < 1.0 && width != picture.common.width {
            // A turned picture has its own size and, in `common`, the box around it.
            let shape = &picture.shape_attr;
            let own = [shape.current_width, shape.current_height].map(f64::from);
            let (own, keys) = if shape.rotation_angle.rem_euclid(360) != 0 && own[0] > 0.0 {
                (own, ["unrotatedWidth", "unrotatedHeight"])
            } else {
                (frame, ["width", "height"])
            };
            let mut props = serde_json::json!({});
            for (key, side) in keys.into_iter().zip(own) {
                props[key] = ((side * scale).floor().max(1.0) as u32).into();
            }
            Self::apply_picture_props_inner(&mut picture, &props.to_string());
        }
        if !picture.common.treat_as_char {
            let common = &mut picture.common;
            common.treat_as_char = true;
            common.vert_rel_to = VertRelTo::Para;
            common.horz_rel_to = HorzRelTo::Column;
            common.vert_align = Default::default();
            common.horz_align = Default::default();
            (common.vertical_offset, common.horizontal_offset) = (0, 0);
            common.text_wrap = TextWrap::TopAndBottom;
            common.flow_with_text = true;
            common.attr = crate::serializer::control::pack_common_attr_bits(common);
        }
        self.put_picture_in_text(section_idx, para_idx, cell_path, caret, picture)
    }

    fn paragraph_of_text(
        &self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
    ) -> Result<&Paragraph, HwpError> {
        if !cell_path.is_empty() {
            return self.resolve_paragraph_by_path(section_idx, para_idx, cell_path);
        }
        self.document
            .sections
            .get(section_idx)
            .and_then(|section| section.paragraphs.get(para_idx))
            .ok_or_else(|| HwpError::RenderError("The paragraph does not exist".to_owned()))
    }

    fn put_picture_in_text(
        &mut self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
        caret: usize,
        picture: Picture,
    ) -> Result<String, HwpError> {
        let para = self.paragraph_of_text(section_idx, para_idx, cell_path)?;
        let (offset, control_idx) = Self::control_insert_point_at_caret(para, caret)?;
        let flow_end = crate::renderer::composer::paragraph_flow_end(para);
        let after = if cell_path.is_empty() {
            self.saved_lines_after(section_idx, para_idx)
        } else {
            Default::default()
        };
        let section = &mut self.document.sections[section_idx];
        section.raw_stream = None;
        let para = if cell_path.is_empty() {
            &mut section.paragraphs[para_idx]
        } else {
            Self::resolve_cell_paragraph_mut(section, para_idx, cell_path)?
        };
        para.align_ctrl_data_records();
        para.controls
            .insert(control_idx, Control::Picture(Box::new(picture)));
        para.ctrl_data_records.insert(control_idx, None);
        para.shift_for_inline_control_insert(control_idx, offset);
        para.char_count += 8;
        para.control_mask |= 1 << 11;
        para.has_para_text = true;

        if let (Some(&(outer, _, _)), Some(&(_, _, inner_para))) =
            (cell_path.first(), cell_path.last())
        {
            if self.active_field.as_ref().is_some_and(|field| {
                field.section_idx == section_idx
                    && field.para_idx == para_idx
                    && field
                        .cell_path
                        .as_deref()
                        .is_some_and(|path| path.starts_with(cell_path))
            }) {
                self.clear_active_field();
            }
            self.reflow_cell_paragraph_by_path(section_idx, para_idx, cell_path, inner_para);
            self.recalculate_cell_paragraph_vpos_by_path(
                section_idx,
                para_idx,
                cell_path,
                inner_para,
                None,
            );
            self.mark_cell_control_dirty(section_idx, para_idx, outer);
            // The line of a table in the text gets the new height of the table, and the text below moves.
            self.compose_paragraph_of_object(section_idx, para_idx);
        } else {
            self.shift_active_field_for_control_insert(section_idx, para_idx, control_idx);
            self.reflow_body_inline_object_change(section_idx, para_idx, flow_end);
            self.compose_paragraph_of_object(section_idx, para_idx);
            self.compose_moved_paragraphs(section_idx, para_idx, &after);
        }
        self.objects_changed_in(section_idx);
        self.paginate_if_needed();
        self.invalidate_page_tree_cache();
        self.event_log.push(DocumentEvent::PictureInserted {
            section: section_idx,
            para: para_idx,
        });
        Ok(serde_json::json!({
            "ok": true, "paraIdx": para_idx, "controlIdx": control_idx, "logicalOffset": caret + 1,
        })
        .to_string())
    }

    /// The size of a new picture in HWPUNIT. It fits in a line of the paragraph and on one page.
    fn size_in_text(
        &self,
        section_idx: usize,
        para_idx: usize,
        cell_path: &CellPath,
        caret: usize,
        own: [f64; 2],
    ) -> Result<(u32, u32), HwpError> {
        let para = self.paragraph_of_text(section_idx, para_idx, cell_path)?;
        Self::control_insert_point_at_caret(para, caret)?;
        let page = PageLayoutInfo::from_page_def(
            &self.document.sections[section_idx].section_def.page_def,
            &Self::find_column_def_for_paragraph(
                &self.document.sections[section_idx].paragraphs,
                para_idx,
            ),
            self.dpi,
        );
        let line = if cell_path.is_empty() {
            self.picture_host_width(section_idx, Some(para_idx))?
        } else {
            self.resolve_innermost_cell_metrics(section_idx, para_idx, cell_path)
                .map_or(page.body_area.width, |cell| {
                    hwpunit_to_px(cell.width.saturating_sub(cell.horizontal_padding), self.dpi)
                })
        };
        let indents = self
            .styles
            .para_styles
            .get(para.para_shape_id as usize)
            .map_or(0.0, |style| {
                style.margin_left + style.margin_right + style.indent.max(0.0)
            });
        let room = |px: f64| f64::from(px_to_hwpunit(px.max(1.0), self.dpi));
        let [width, height] = own.map(|side| side.max(1.0));
        let scale = (room(line - indents) / width)
            .min(room(page.body_area.height) / height)
            .min(1.0);
        Ok((
            (width * scale).floor().max(1.0) as u32,
            (height * scale).floor().max(1.0) as u32,
        ))
    }
}
