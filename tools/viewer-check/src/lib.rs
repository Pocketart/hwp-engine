//! The smallest program that shows documents with `rhwp::viewer`. `check.mjs` runs it in a worker.
#![cfg(target_arch = "wasm32")]

use rhwp::{paint::RenderProfile, viewer, DocumentCore};
use wasm_bindgen::prelude::*;
use web_sys::OffscreenCanvas;

#[wasm_bindgen]
pub struct Viewer(DocumentCore);

fn profile(print: bool) -> RenderProfile {
    if print {
        RenderProfile::Print
    } else {
        RenderProfile::Screen
    }
}

fn text(error: rhwp::HwpError) -> JsValue {
    JsValue::from_str(&error.to_string())
}

#[wasm_bindgen]
impl Viewer {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<Viewer, JsValue> {
        DocumentCore::from_bytes(bytes).map(Viewer).map_err(text)
    }

    pub fn pages(&self) -> u32 {
        self.0.page_count()
    }

    pub fn size(&self, page: u32) -> Result<Vec<f64>, JsValue> {
        let tree = viewer::layers(&self.0, page, RenderProfile::Screen).map_err(text)?;
        Ok(vec![tree.page_width, tree.page_height])
    }

    pub fn fonts(&self, page: u32, print: bool) -> Result<String, JsValue> {
        let tree = viewer::layers(&self.0, page, profile(print)).map_err(text)?;
        Ok(viewer::font_families(&tree))
    }

    pub fn paint(
        &self,
        page: u32,
        print: bool,
        canvas: &OffscreenCanvas,
        scale: f64,
    ) -> Result<(), JsValue> {
        viewer::paint(&self.0, page, profile(print), canvas, scale)
    }

    pub fn supply(&self, key: &str, picture: Option<OffscreenCanvas>) -> Result<(), JsValue> {
        viewer::supply_picture(key, picture)
    }
}
