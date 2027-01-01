//! The table of contents for the editor. Places, options and results are JSON.
use super::HwpDocument;
use crate::document_core::ContentsOptions;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateRequest {
    section: usize,
    para: usize,
    /// The place in the paragraph, as for `splitParagraph`.
    offset: usize,
    #[serde(default)]
    options: ContentsOptions,
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
impl HwpDocument {
    /// All tables of contents: `[{fieldId, place, endPara, canUpdate, levels, ...}]`.
    #[wasm_bindgen(js_name = getTablesOfContents)]
    pub fn get_tables_of_contents(&self) -> Result<String, JsValue> {
        json(&self.core.tables_of_contents_native())
    }

    /// `{section, para, offset, options}` gives `{ok, reason?, fieldId, para, endPara, entries, added, ...}`.
    #[wasm_bindgen(js_name = createTableOfContents)]
    pub fn create_table_of_contents(&mut self, request: &str) -> Result<String, JsValue> {
        let request: CreateRequest =
            serde_json::from_str(request).map_err(|error| JsValue::from_str(&error.to_string()))?;
        json(&self.core.create_table_of_contents_native(
            request.section,
            request.para,
            request.offset,
            &request.options,
        )?)
    }

    /// Gives the same result as `createTableOfContents`, with the lines that are new and gone.
    #[wasm_bindgen(js_name = updateTableOfContents)]
    pub fn update_table_of_contents(&mut self, field_id: u32) -> Result<String, JsValue> {
        json(&self.core.update_table_of_contents_native(field_id)?)
    }
}
