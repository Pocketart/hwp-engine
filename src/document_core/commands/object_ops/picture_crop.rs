//! Cropping of a picture. The visible part keeps its scale and, if the picture floats, its place.
//!
//! The file keeps the full picture. `imgClip` selects the visible part, and the frame shows only that
//! part. Hancom's program stores a crop in the same way: the original size and the picture rectangle
//! stay as they are, and the current size is the size of the visible part.

use crate::document_core::commands::picture_transform_journal::Target;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::image::{CropInfo, Picture};
use crate::model::shape::{HorzAlign, SizeCriterion, VertAlign};
use crate::renderer::image_resolver::{
    emitted_image_bytes, image_crop_reference, render_image_dimensions,
};
use crate::renderer::layout::{
    find_bin_data_bytes, picture_content_inset, picture_data_is_unusable,
    picture_flow_frame_size_hu,
};
use crate::renderer::render_tree::ImageNode;

/// One page pixel in HWPUNIT. The shown size of a picture has this precision.
const PX: f64 = 75.0;

/// The full picture and its visible part, in the units of the stored crop.
struct CropSpace {
    extent: (i32, i32),
    window: CropInfo,
}

/// The amounts to cut from the four sides of the full picture, and the size that the page shows now.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CropRequest {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    shown_width: Option<f64>,
    shown_height: Option<f64>,
}

/// Why a picture has no crop. The editor shows a message for each reason.
fn refusal(picture: &Picture) -> Option<&'static str> {
    if picture.shape_attr.rotation_angle.rem_euclid(360) != 0 {
        // The frame is the box around the rotated picture, thus a crop would also move the picture.
        Some("rotated")
    } else if picture.common.size_protect || picture.is_locked() {
        Some("protected")
    } else if picture.common.width_criterion != SizeCriterion::Absolute
        || picture.common.height_criterion != SizeCriterion::Absolute
    {
        // The stored size is a part of the page or of the column, not a length.
        Some("relativeSize")
    } else {
        None
    }
}

impl CropSpace {
    /// The renderer draws the visible part with the same units, also if the file has no full size.
    fn of(picture: &Picture, data: std::sync::Arc<[u8]>) -> Option<Self> {
        let mut image = ImageNode {
            crop: picture.render_crop_rect(),
            original_size_hu: picture.crop_reference_size(),
            ..ImageNode::with_shared_data(picture.image_attr.bin_data_id, Some(data))
        };
        crate::renderer::image_geometry::normalize_bitmap_crop(&mut image);
        let extent = match image_crop_reference(&image) {
            Some((width, height)) if width > 0 && height > 0 => (width, height),
            _ => {
                let (_, bytes) = emitted_image_bytes(image.data.as_deref()?, false);
                let (width, height) = render_image_dimensions(&bytes)?;
                let (scale_x, scale_y) = image.crop.map_or((PX, PX), |crop| {
                    crate::renderer::svg::image_crop_scale(crop, None, width, height)
                });
                (
                    (width * scale_x).round() as u32,
                    (height * scale_y).round() as u32,
                )
            }
        };
        let extent = (i32::try_from(extent.0).ok()?, i32::try_from(extent.1).ok()?);
        let window = image
            .crop
            .filter(|&(left, top, right, bottom)| right > left && bottom > top)
            .map_or(
                CropInfo {
                    left: 0,
                    top: 0,
                    right: extent.0,
                    bottom: extent.1,
                },
                |(left, top, right, bottom)| CropInfo {
                    left,
                    top,
                    right,
                    bottom,
                },
            );
        (extent.0 > 0 && extent.1 > 0).then_some(Self { extent, window })
    }

    /// The amounts that are cut from each side. An amount is negative if the visible part is larger than the picture.
    fn cuts(&self) -> [i32; 4] {
        let CropInfo {
            left,
            top,
            right,
            bottom,
        } = self.window;
        let rest = |full: i32, end: i32| full.saturating_sub(end);
        [
            left,
            top,
            rest(self.extent.0, right),
            rest(self.extent.1, bottom),
        ]
    }
}

/// How far one end of the frame and the other end move to the middle, for one direction.
struct AxisCrop {
    size: u32,
    near: f64,
    far: f64,
}

impl AxisCrop {
    /// `cut` has the amounts for the start and the end of the picture, before and after the crop.
    fn new(shown: f64, padding: f64, window: i32, cut: [(i32, i32); 2], flipped: bool) -> Self {
        let scale = (shown - padding) / f64::from(window.max(1));
        let [start, end] =
            cut.map(|(before, after)| (f64::from(after) - f64::from(before)) * scale);
        let (near, far) = if flipped { (end, start) } else { (start, end) };
        Self {
            size: (shown - near - far).round().max(1.0) as u32,
            near,
            far,
        }
    }
}

fn error(message: &str) -> HwpError {
    HwpError::RenderError(message.to_owned())
}

impl DocumentCore {
    fn crop_space(&self, picture: &Picture) -> Result<CropSpace, &'static str> {
        if let Some(reason) = refusal(picture) {
            return Err(reason);
        }
        find_bin_data_bytes(
            &self.document.bin_data_content,
            picture.image_attr.bin_data_id,
        )
        .filter(|data| !picture_data_is_unusable(Some(data)))
        .and_then(|data| CropSpace::of(picture, data))
        .ok_or("noImage")
    }

    /// The full size and the crop of a picture, for the crop handles of the editor.
    ///
    /// The result has `reason` if the picture cannot get a crop: `rotated`, `protected`, `relativeSize` or `noImage`.
    pub fn get_picture_crop_native(&self, target_json: &str) -> Result<String, HwpError> {
        let picture = self.picture_transform_target_ref(&Target::parse(target_json)?)?;
        let space = match self.crop_space(picture) {
            Ok(space) => space,
            Err(reason) => return Ok(serde_json::json!({ "reason": reason }).to_string()),
        };
        let [left, top, right, bottom] = space.cuts();
        Ok(serde_json::json!({
            "width": space.extent.0,
            "height": space.extent.1,
            "left": left,
            "top": top,
            "right": right,
            "bottom": bottom,
            "horzFlip": picture.shape_attr.horz_flip,
            "vertFlip": picture.shape_attr.vert_flip,
            "inset": picture_content_inset(picture).unwrap_or_default(),
        })
        .to_string())
    }

    /// The full picture in a format that a browser can show.
    pub fn get_picture_crop_image_native(&self, target_json: &str) -> Result<Vec<u8>, HwpError> {
        let picture = self.picture_transform_target_ref(&Target::parse(target_json)?)?;
        let data = find_bin_data_bytes(
            &self.document.bin_data_content,
            picture.image_attr.bin_data_id,
        )
        .ok_or_else(|| error("The document has no data for this picture"))?;
        Ok(emitted_image_bytes(&data, false).1.to_vec())
    }

    /// Cuts a picture. `crop_json` has the amounts `left`, `top`, `right` and `bottom` in the units of
    /// `get_picture_crop_native`, always from the full picture. Zero on all sides gives the full picture back.
    ///
    /// `shownWidth` and `shownHeight` are the size on the page in HWPUNIT. They count if a narrow table cell
    /// shows the picture smaller than its stored size.
    pub fn crop_picture_native(
        &mut self,
        target_json: &str,
        crop_json: &str,
    ) -> Result<String, HwpError> {
        let target = Target::parse(target_json)?;
        let request: CropRequest = serde_json::from_str(crop_json)
            .map_err(|_| error("The crop is not a JSON object with four amounts"))?;
        let picture = self.picture_to_change(&target)?;
        let space = self
            .crop_space(picture)
            .map_err(|reason| error(&format!("This picture cannot get a crop: {reason}")))?;
        let before = space.cuts();
        let after = [request.left, request.top, request.right, request.bottom];
        if after
            .iter()
            .zip(before)
            .any(|(&after, before)| after < before.min(0))
        {
            return Err(error("The crop is larger than the picture"));
        }
        let (extent, window) = (space.extent, space.window);
        if i64::from(after[0]) + i64::from(after[2]) >= i64::from(extent.0)
            || i64::from(after[1]) + i64::from(after[3]) >= i64::from(extent.1)
        {
            return Err(error("The crop leaves no part of the picture"));
        }
        if after == before {
            return Ok("{\"ok\":true,\"changed\":false}".to_string());
        }

        let (stored_width, stored_height) = picture_flow_frame_size_hu(picture);
        let (stored_width, stored_height) = (f64::from(stored_width), f64::from(stored_height));
        let shown = request
            .shown_width
            .zip(request.shown_height)
            .filter(|&(width, height)| {
                width > 0.0
                    && height > 0.0
                    && ((width - stored_width).abs() > PX || (height - stored_height).abs() > PX)
            })
            .unwrap_or((stored_width, stored_height));
        let [inset_left, inset_top, inset_right, inset_bottom] =
            picture_content_inset(picture).unwrap_or_default();
        let common = &picture.common;
        let horizontal = AxisCrop::new(
            shown.0,
            shown.0 * (inset_left + inset_right),
            window.right.saturating_sub(window.left),
            [(before[0], after[0]), (before[2], after[2])],
            picture.shape_attr.horz_flip,
        );
        let vertical = AxisCrop::new(
            shown.1,
            shown.1 * (inset_top + inset_bottom),
            window.bottom.saturating_sub(window.top),
            [(before[1], after[1]), (before[3], after[3])],
            picture.shape_attr.vert_flip,
        );
        let mut props = serde_json::json!({
            "cropLeft": after[0], "cropTop": after[1], "cropRight": after[2], "cropBottom": after[3],
            "width": horizontal.size, "height": vertical.size,
        });
        if !common.treat_as_char {
            // The offset counts from the side that the alignment names.
            let x = match common.horz_align {
                HorzAlign::Left | HorzAlign::Inside => horizontal.near,
                HorzAlign::Right | HorzAlign::Outside => horizontal.far,
                HorzAlign::Center => (horizontal.near - horizontal.far) / 2.0,
            };
            let y = match common.vert_align {
                VertAlign::Top | VertAlign::Inside => vertical.near,
                VertAlign::Bottom | VertAlign::Outside => vertical.far,
                VertAlign::Center => (vertical.near - vertical.far) / 2.0,
            };
            for (key, offset, change) in [
                ("horzOffset", common.horizontal_offset, x),
                ("vertOffset", common.vertical_offset, y),
            ] {
                let change = change.round() as i32;
                if change != 0 {
                    props[key] = (offset as i32).saturating_add(change).into();
                }
            }
        }

        let source_size = (extent.0 as u32, extent.1 as u32);
        let picture = self.picture_transform_target(&target)?;
        if picture.img_dim != source_size {
            // Without its full size, a crop has no scale for the next program that opens the file.
            picture.set_source_size(source_size.0, source_size.1);
        }
        self.set_picture_props_at(&target, &props)?;
        Ok("{\"ok\":true,\"changed\":true}".to_string())
    }

    /// The picture that [`Self::set_picture_props_at`] can change. A command calls this before its first change.
    pub(super) fn picture_to_change(&self, target: &Target) -> Result<&Picture, HwpError> {
        if !target.cell_path.is_empty() {
            self.get_cell_picture_properties_by_path_native(
                target.sec,
                target.ppi,
                &target.cell_path_json(),
                target.ci,
            )?;
        }
        self.picture_transform_target_ref(target)
    }

    /// Changes the properties of a picture in the body, in a cell, in a text box or in a header or footer.
    pub(super) fn set_picture_props_at(
        &mut self,
        target: &Target,
        props: &serde_json::Value,
    ) -> Result<(), HwpError> {
        let props = props.to_string();
        if let Some(outer) = &target.header_footer {
            self.set_header_footer_picture_properties_native(
                target.sec,
                outer.outer_para_idx,
                outer.outer_control_idx,
                target.ppi,
                target.ci,
                &props,
            )?;
        } else if target.cell_path.is_empty() {
            self.set_picture_properties_native(target.sec, target.ppi, target.ci, &props)?;
        } else {
            self.set_cell_picture_properties_by_path_native(
                target.sec,
                target.ppi,
                &target.cell_path_json(),
                target.ci,
                &props,
            )?;
        }
        Ok(())
    }
}
