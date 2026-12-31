//! Puts another image into a picture. The place, the wrap, the border and the caption stay as they are.

use crate::document_core::commands::picture_transform_journal::Target;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::shape::SizeCriterion;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewImage {
    /// The size in pixels.
    width: u32,
    height: u32,
    extension: String,
    /// The description for a reader who cannot see the picture. If it is absent, the old one stays.
    description: Option<String>,
}

fn error(message: &str) -> HwpError {
    HwpError::RenderError(message.to_owned())
}

impl DocumentCore {
    /// Replaces the image of a picture. The new image keeps its own ratio and fits in the old frame, thus no text
    /// moves away from the picture. The crop of the old image goes away.
    ///
    /// A picture with a relative or a protected size keeps its frame.
    pub fn replace_picture_native(
        &mut self,
        target_json: &str,
        image_json: &str,
        image: &[u8],
    ) -> Result<String, HwpError> {
        let target = Target::parse(target_json)?;
        let new: NewImage = serde_json::from_str(image_json)
            .map_err(|_| error("The new image needs a size and an extension"))?;
        if image.is_empty() || new.width == 0 || new.height == 0 {
            return Err(error("The new image is empty"));
        }
        let picture = self.picture_to_change(&target)?;
        if picture.is_locked() {
            return Err(error("The picture is locked"));
        }
        let mut props = serde_json::json!({});
        let common = &picture.common;
        if !common.size_protect
            && common.width_criterion == SizeCriterion::Absolute
            && common.height_criterion == SizeCriterion::Absolute
        {
            // A turned picture stores its own size and, in `common`, the box around it.
            let turned = picture.shape_attr.rotation_angle.rem_euclid(360) != 0;
            let (frame, keys) = if turned {
                (
                    (
                        picture.shape_attr.current_width,
                        picture.shape_attr.current_height,
                    ),
                    ["unrotatedWidth", "unrotatedHeight"],
                )
            } else {
                ((common.width, common.height), ["width", "height"])
            };
            let (width, height) = (f64::from(new.width), f64::from(new.height));
            let scale = (f64::from(frame.0) / width).min(f64::from(frame.1) / height);
            if scale > 0.0 {
                props[keys[0]] = ((width * scale).round().max(1.0) as u32).into();
                props[keys[1]] = ((height * scale).round().max(1.0) as u32).into();
            }
        }
        if let Some(description) = new.description {
            props["description"] = description.into();
        }

        let bin_data_id = self.register_embedded_bin_data(image, &new.extension);
        let picture = self.picture_transform_target(&target)?;
        picture.image_attr.bin_data_id = bin_data_id;
        picture.image_attr.external_path = None;
        let full = |pixels: u32| pixels.saturating_mul(75).min(i32::MAX as u32);
        picture.set_replacement_size(full(new.width), full(new.height));
        self.set_picture_props_at(&target, &props)?;
        Self::refresh_picture_matrix(self.picture_transform_target(&target)?);
        Ok("{\"ok\":true}".to_string())
    }
}
