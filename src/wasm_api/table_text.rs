//! Text to a table, a table to text, sort, the paste of cells and the insert of a document, for the editor. Requests and results are JSON.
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

    /// What a sort of `{kind: 'lines', range, separator, join}` or `{kind: 'rows', place, control, cells?}` can compare:
    /// `{lines, fields}` or `{problem}`. It changes nothing.
    #[wasm_bindgen(js_name = getSortInfo)]
    pub fn get_sort_info(&mut self, part: &str) -> Result<String, JsValue> {
        Ok(self.core.sort_info_native(&request(part)?)?)
    }

    /// `{part, keys: [{field, kind}], options?}` gives `{ok, moved}`.
    #[wasm_bindgen(js_name = sort)]
    pub fn sort(&mut self, command: &str) -> Result<String, JsValue> {
        Ok(self.core.sort_native(&request(command)?)?)
    }

    /// True for a block of copied cells, and false for a table that a person copied as an object.
    #[wasm_bindgen(js_name = clipboardHasCells)]
    pub fn clipboard_has_cells(&self) -> bool {
        self.core.clipboard_has_cells_native()
    }

    /// `{place, control, cell, how, only?}` gives `{ok, cell, block, outside}` or `{ok: false, problem}`.
    #[wasm_bindgen(js_name = pasteCells)]
    pub fn paste_cells(&mut self, command: &str) -> Result<String, JsValue> {
        Ok(self.core.paste_cells_native(&request(command)?)?)
    }

    /// `{place, offset, keep}` and the bytes of a HWP or HWPX file give `{ok, section, paraIdx, charOffset}`, the end of
    /// the new part, or `{ok: false, problem}`.
    #[wasm_bindgen(js_name = insertDocument)]
    pub fn insert_document(&mut self, command: &str, data: &[u8]) -> Result<String, JsValue> {
        Ok(self.core.insert_document_native(&request(command)?, data)?)
    }
}
