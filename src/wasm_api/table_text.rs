//! Text to a table, a table to text, sort, and the paste of cells, for the editor. Requests and results are JSON.
use super::HwpDocument;
use wasm_bindgen::prelude::*;

fn request<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, JsValue> {
    serde_json::from_str(json).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
impl HwpDocument {
    /// `{range: {place, start, endPara, end}, separator: {kind, text?}, keepSeparator?}` gives
    /// `{ok, paraIdx, controlIdx, rows, columns}`.
    #[wasm_bindgen(js_name = textToTable)]
    pub fn text_to_table(&mut self, command: &str) -> Result<String, JsValue> {
        Ok(self.core.text_to_table_native(&request(command)?)?)
    }

    /// `{place, control, separator: {kind, text?}}` gives `{ok, paraIdx, endParaIdx}`.
    #[wasm_bindgen(js_name = tableToText)]
    pub fn table_to_text(&mut self, command: &str) -> Result<String, JsValue> {
        Ok(self.core.table_to_text_native(&request(command)?)?)
    }
}
