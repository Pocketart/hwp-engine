//! The cross references for the editor. Places, targets and results are JSON.
use super::HwpDocument;
use crate::document_core::NewReference;
use wasm_bindgen::prelude::*;

fn json<T: serde::Serialize>(value: &T) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
impl HwpDocument {
    /// All targets: `[{kind, place, control, level, number, text, page}]`.
    #[wasm_bindgen(js_name = getReferenceTargets)]
    pub fn get_reference_targets(&self) -> Result<String, JsValue> {
        json(&self.core.reference_targets_native())
    }

    /// All cross references: `[{fieldId, place, control, start, end, text, kind, content, link, found}]`.
    #[wasm_bindgen(js_name = getCrossReferences)]
    pub fn get_cross_references(&self) -> Result<String, JsValue> {
        json(&self.core.cross_references_native())
    }

    /// `{place, offset, atCaret?, target, content, link?}` gives `{ok, reason?, fieldId, start, end, text}`.
    #[wasm_bindgen(js_name = insertCrossReference)]
    pub fn insert_cross_reference(&mut self, request: &str) -> Result<String, JsValue> {
        let request: NewReference =
            serde_json::from_str(request).map_err(|error| JsValue::from_str(&error.to_string()))?;
        json(&self.core.insert_cross_reference_native(&request)?)
    }

    /// Gives `{ok, total, changed, unresolved}`.
    #[wasm_bindgen(js_name = updateCrossReferences)]
    pub fn update_cross_references(&mut self) -> Result<String, JsValue> {
        json(&self.core.update_cross_references_native()?)
    }

    /// The place that a link or a cross reference goes to, or `null`. `command` is the command or the `uri` of a link.
    #[wasm_bindgen(js_name = getReferencePlace)]
    pub fn get_reference_place(&self, command: &str) -> Result<String, JsValue> {
        json(&self.core.reference_place_native(command))
    }
}
