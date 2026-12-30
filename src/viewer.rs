//! Pages for programs that only show documents, without the editor behind `wasm-api`.
//!
//! It paints on the canvas of a worker. Unlike `renderViewportPageToCanvas`, it paints in each profile, also `Print`.

use crate::document_core::DocumentCore;
use crate::paint::{PageLayerTree, RenderProfile};
use crate::HwpError;

/// What is on a page, to paint it or to look for its links.
pub fn layers(
    core: &DocumentCore,
    page: u32,
    profile: RenderProfile,
) -> Result<std::sync::Arc<PageLayerTree>, HwpError> {
    core.build_canvas_page_layer_tree_shared_with_profile(page, profile)
}

/// The names of the fonts that a page needs, as JSON: `{"requiredFontFamilies": [...],
/// "requiredFontFamiliesComplete": true}`. The second value is false if the page has more names than the limit.
pub fn font_families(tree: &PageLayerTree) -> String {
    let families = crate::renderer::canvaskit_policy::collect_page_font_families(tree);
    serde_json::to_string(&families).unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub use canvas::{paint, supply_picture};

#[cfg(target_arch = "wasm32")]
mod canvas {
    use super::*;
    use crate::renderer::layer_renderer::LayerRenderer;
    use crate::renderer::web_canvas::{self, WebCanvasRenderer};
    use wasm_bindgen::prelude::*;
    use web_sys::OffscreenCanvas;

    /// Paints a page on a canvas that has its size already.
    ///
    /// A worker cannot decode each picture. The error is then an array with `[key, type, bytes, placement]` for each
    /// picture that is missing. Decode them, give them to [`supply_picture`], and call this again.
    pub fn paint(
        core: &DocumentCore,
        page: u32,
        profile: RenderProfile,
        canvas: &OffscreenCanvas,
        scale: f64,
    ) -> Result<(), JsValue> {
        crate::renderer::image_resolver::with_decoded_handoff(|| {
            let text = |error: HwpError| JsValue::from_str(&error.to_string());
            let tree = layers(core, page, profile).map_err(text)?;
            // This removes the scale of an earlier call. The keys of the pictures contain the scale.
            canvas.set_width(canvas.width());
            let mut renderer = WebCanvasRenderer::new(web_canvas::shared_canvas_surface(canvas))?;
            renderer.set_hft_outline_fonts(&core.legacy_font_outlines);
            renderer.set_scale(scale);
            renderer.render_page(&tree).map_err(|error| {
                renderer
                    .take_browser_images()
                    .unwrap_or_else(|| text(error))
            })
        })
    }

    /// Gives a decoded picture to [`paint`]. `None` releases it.
    pub fn supply_picture(key: &str, picture: Option<OffscreenCanvas>) -> Result<(), JsValue> {
        web_canvas::supply_viewport_image(key, picture)
    }
}
