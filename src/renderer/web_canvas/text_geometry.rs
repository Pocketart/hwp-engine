//! Native와 같은 Print 기하 정책을 Canvas의 표준 래스터 힌트로 전달한다.
use wasm_bindgen::JsValue;

use super::context::Context;

pub(super) fn configure(context: &Context, preserve_geometry: bool) {
    let property = JsValue::from_str("textRendering");
    if !context
        .ask(|browser| js_sys::Reflect::has(browser, &property))
        .unwrap_or(false)
    {
        return;
    }
    let mode = if preserve_geometry {
        "geometricPrecision"
    } else {
        "auto"
    };
    let _ = context
        .change(|browser| js_sys::Reflect::set(browser, &property, &JsValue::from_str(mode)));
}
