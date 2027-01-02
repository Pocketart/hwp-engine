//! What a page has behind its text, in its text and in front of it. The editor asks for this before it paints the page,
//! to find out which canvases the page needs.
use super::*;
use crate::document_core::helpers::{color_ref_to_css, json_escape, write_json_base64};
use crate::model::image::{ImageAttr, ImageEffect};
use crate::model::shape::TextWrap;
use crate::paint::{
    paint_op_replay_plane_with_layer, FlowStaticOcclusion, LayerNode, LayerNodeKind, PaintOp,
    PaintReplayPlane, ResolvedImageKind, ResolvedImagePayload,
};
use crate::renderer::image_resolver::{content_number, emitted_image_bytes};
use crate::renderer::render_tree::{ImageNode, RenderLayerInfo};
use std::hash::{DefaultHasher, Hash, Hasher};

/// What the description of a picture has for its content.
#[derive(Clone, Copy, PartialEq)]
enum Content {
    Base64,
    /// A number that is different for another picture.
    Number,
}

struct PagePlanes {
    content: Content,
    behind: String,
    front: String,
    has_behind: bool,
    has_front: bool,
    images: usize,
    raw_svgs: usize,
    flow_images: usize,
    flow_raw_svgs: usize,
    occlusion: FlowStaticOcclusion,
    /// The color of the page, and whether it also has a gradient or a picture.
    background: Option<(Option<String>, bool)>,
}

impl PagePlanes {
    fn of(tree: &PageLayerTree, content: Content) -> Self {
        let mut planes = Self {
            content,
            behind: String::new(),
            front: String::new(),
            has_behind: false,
            has_front: false,
            images: 0,
            raw_svgs: 0,
            flow_images: 0,
            flow_raw_svgs: 0,
            occlusion: FlowStaticOcclusion::default(),
            background: None,
        };
        planes.visit(&tree.root, None);
        planes
    }

    fn visit(&mut self, node: &LayerNode, inherited: Option<RenderLayerInfo>) {
        let layer = node.layer.or(inherited);
        match &node.kind {
            LayerNodeKind::Group { children, .. } => {
                children.iter().for_each(|child| self.visit(child, layer));
            }
            LayerNodeKind::ClipRect { child, .. } | LayerNodeKind::ClipPath { child, .. } => {
                self.visit(child, layer);
            }
            LayerNodeKind::Leaf { ops } => ops.iter().for_each(|op| self.add(op, layer)),
        }
    }

    fn add(&mut self, op: &PaintOp, layer: Option<RenderLayerInfo>) {
        let plane = paint_op_replay_plane_with_layer(op, layer);
        self.has_behind |= plane == PaintReplayPlane::BehindText;
        self.has_front |= plane == PaintReplayPlane::InFrontOfText;
        // A picture of the text can have its own canvas only if nothing covers it. This depends on the order.
        self.occlusion.observe(plane, op);
        match op {
            PaintOp::PageBackground { background, .. } if self.background.is_none() => {
                self.background = Some((
                    background.background_color.map(color_ref_to_css),
                    background.gradient.is_some() || background.image.is_some(),
                ));
            }
            PaintOp::Image {
                bbox,
                image,
                resolved,
            } => {
                self.images += 1;
                let (overlay, wrap) = match plane {
                    PaintReplayPlane::BehindText => (&mut self.behind, TextWrap::BehindText),
                    PaintReplayPlane::InFrontOfText => (&mut self.front, TextWrap::InFrontOfText),
                    PaintReplayPlane::Flow | PaintReplayPlane::Background => {
                        self.flow_images += 1;
                        return;
                    }
                };
                let resolved = resolved.as_deref();
                write_picture(overlay, *bbox, image, resolved, wrap, self.content);
            }
            // The preview of an OLE object or a chart.
            PaintOp::RawSvg { .. } => {
                self.raw_svgs += 1;
                self.flow_raw_svgs += usize::from(plane == PaintReplayPlane::Flow);
            }
            _ => {}
        }
    }

    /// The JSON object with these fields at its start.
    fn to_json(&self, first: &str) -> String {
        let (css, complex) = match &self.background {
            Some((css, complex)) => (css.as_deref(), *complex),
            None => (None, false),
        };
        let css = css.map_or("null".to_string(), |css| {
            format!("\"{}\"", json_escape(css))
        });
        format!(
            "{{{first},\"imageCount\":{},\"rawSvgCount\":{},\"flowImageCount\":{},\"flowRawSvgCount\":{},\"flowStaticOccluded\":{},\"hasBehind\":{},\"hasFront\":{},\"pageBackgroundCss\":{css},\"pageBackgroundComplex\":{complex}}}",
            self.images,
            self.raw_svgs,
            self.flow_images,
            self.flow_raw_svgs,
            self.occlusion.occluded(),
            self.has_behind,
            self.has_front,
        )
    }
}

fn write_picture(
    buf: &mut String,
    bbox: BoundingBox,
    image: &ImageNode,
    resolved: Option<&ResolvedImagePayload>,
    wrap: TextWrap,
    content: Content,
) {
    if !buf.is_empty() {
        buf.push(',');
    }
    // The place without the free space between the frame of the picture and the picture.
    let place = image.paint_bbox(&bbox);
    buf.push_str("{\"bbox\":");
    write_bbox(buf, place);
    buf.push_str(",\"imagePaintBBox\":");
    write_bbox(buf, image.transform.effective_image_bbox(&place));
    match content {
        Content::Base64 => {
            let (mime, bytes) = match (resolved, &image.data) {
                (Some(payload), _) => (payload.mime, PictureBytes::Borrowed(&payload.data)),
                (None, Some(data)) => emitted_image_bytes(data, false),
                (None, None) => ("application/octet-stream", PictureBytes::Borrowed(&[])),
            };
            let _ = write!(buf, ",\"mime\":\"{}\",\"base64\":", json_escape(mime));
            write_json_base64(buf, &bytes);
        }
        Content::Number => {
            let bytes = resolved
                .map(|payload| &payload.data)
                .or(image.data.as_ref());
            let _ = write!(
                buf,
                ",\"content\":{:?}",
                bytes.map(|bytes| content_number(bytes))
            );
        }
    }
    let effect = match image.effect {
        ImageEffect::RealPic => "realPic",
        ImageEffect::GrayScale => "grayScale",
        ImageEffect::BlackWhite => "blackWhite",
        ImageEffect::Pattern8x8 => "pattern8x8",
    };
    let wrap = match wrap {
        TextWrap::BehindText => "behindText",
        TextWrap::InFrontOfText => "inFrontOfText",
        _ => "flow",
    };
    let _ = write!(
        buf,
        ",\"effect\":\"{effect}\",\"brightness\":{},\"contrast\":{},\"wrap\":\"{wrap}\"",
        image.brightness, image.contrast
    );
    let opacity = image.opacity.clamp(0.0, 1.0);
    if opacity < 1.0 {
        let _ = write!(buf, ",\"opacity\":{opacity:.6}");
    }
    if let Some((left, top, right, bottom)) = image.crop {
        let _ = write!(
            buf,
            ",\"crop\":{{\"left\":{left},\"top\":{top},\"right\":{right},\"bottom\":{bottom}}}"
        );
    }
    let attr = ImageAttr {
        brightness: image.brightness,
        contrast: image.contrast,
        effect: image.effect,
        bin_data_id: image.bin_data_id,
        transparency: 0,
        external_path: None,
    };
    if let Some(preset) = attr.watermark_preset() {
        let _ = write!(buf, ",\"watermark\":{{\"preset\":\"{preset}\"}}");
    }
    if resolved.is_some_and(|payload| matches!(payload.kind, ResolvedImageKind::BakedWatermark)) {
        buf.push_str(",\"bakedWatermark\":true");
    }
    let _ = write!(
        buf,
        ",\"transform\":{{\"rotation\":{:.3},\"horzFlip\":{},\"vertFlip\":{}}}}}",
        image.transform.rotation, image.transform.horz_flip, image.transform.vert_flip
    );
}

fn write_bbox(buf: &mut String, bbox: BoundingBox) {
    let _ = write!(
        buf,
        "{{\"x\":{:.3},\"y\":{:.3},\"width\":{:.3},\"height\":{:.3}}}",
        bbox.x, bbox.y, bbox.width, bbox.height
    );
}

impl DocumentCore {
    /// The pictures behind and in front of the text of a page with all their bytes, and the numbers of
    /// [`Self::get_page_plane_summary_native`].
    pub fn get_page_overlay_images_native(&self, page_num: u32) -> Result<String, HwpError> {
        self.require_portable_metrics()?;
        let planes = self.page_planes(page_num, Content::Base64)?;
        let (behind, front) = (&planes.behind, &planes.front);
        Ok(planes.to_json(&format!("\"behind\":[{behind}],\"front\":[{front}]")))
    }

    /// What the editor must know before it paints a page with the layout that is on the screen. `overlay` is another
    /// text if a picture behind or in front of the text changes.
    pub fn get_page_plane_summary_native(&self, page_num: u32) -> Result<String, HwpError> {
        let planes = self.page_planes(page_num, Content::Number)?;
        let mut overlay = DefaultHasher::new();
        (&planes.behind, &planes.front).hash(&mut overlay);
        Ok(planes.to_json(&format!("\"overlay\":\"{:016x}\"", overlay.finish())))
    }

    fn page_planes(&self, page_num: u32, content: Content) -> Result<PagePlanes, HwpError> {
        let tree =
            self.build_canvas_page_layer_tree_shared_with_profile(page_num, RenderProfile::Screen)?;
        Ok(PagePlanes::of(&tree, content))
    }
}
