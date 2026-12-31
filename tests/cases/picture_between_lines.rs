//! A picture that leaves the text with the wrap "top and bottom" stays between two lines of its paragraph. Its mark
//! goes to the start of the paragraph, because the layout moves only the lines after the mark.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

fn picture_of(doc: &HwpDocument) -> Value {
    let page = doc.get_page_control_layout_native(0).unwrap();
    let page: Value = serde_json::from_str(&page).unwrap();
    let mut controls = page["controls"].as_array().unwrap().iter();
    controls
        .find(|control| control["type"] == "image")
        .unwrap()
        .clone()
}

fn side(value: &Value, key: &str) -> f64 {
    value[key].as_f64().unwrap()
}

#[test]
fn a_picture_between_the_lines_of_its_paragraph_covers_no_line() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    let words = "some words of a long paragraph ".repeat(10);
    doc.insert_text_native(0, 0, 0, &words).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(100, 40)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let made =
        (doc.insert_inline_picture_native(0, 0, &[], 150, png.get_ref(), (100, 40), "png", ""))
            .unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    let control = made["controlIdx"].as_u64().unwrap() as usize;
    let start = side(&picture_of(&doc), "y");
    // Out of the text, then to the place that it had there, as the menu of the editor does it.
    let set = |doc: &mut HwpDocument, props: Value| {
        doc.set_picture_properties_native(0, 0, control, &props.to_string())
            .unwrap()
    };
    let place = json!({"treatAsChar": false, "textWrap": "TopAndBottom", "vertRelTo": "Para", "vertAlign": "Top",
        "vertOffset": 0, "horzRelTo": "Column", "horzAlign": "Left", "horzOffset": 0});
    set(&mut doc, place);
    let offset = (start - side(&picture_of(&doc), "y")) * 75.0;
    assert!(offset > 0.0, "the picture was not in the first line");
    set(&mut doc, json!({"vertOffset": offset.round() as i32}));

    let saved = [
        doc.export_hwp_native().unwrap(),
        doc.export_hwpx_native().unwrap(),
    ];
    let saved = saved.map(|bytes| HwpDocument::from_bytes(&bytes).unwrap());
    for doc in std::iter::once(&doc).chain(&saved) {
        assert_eq!(doc.document().sections[0].paragraphs[0].text, words);
        let picture = picture_of(doc);
        let (top, end) = (
            side(&picture, "y"),
            side(&picture, "y") + side(&picture, "h"),
        );
        assert!((top - start).abs() < 0.2, "{picture}");
        let page = doc.get_page_text_layout_native(0).unwrap();
        let page: Value = serde_json::from_str(&page).unwrap();
        let runs = page["runs"].as_array().unwrap();
        let above = |run: &&Value| side(run, "y") + side(run, "h") <= top + 1.0;
        let below = |run: &&Value| side(run, "y") >= end - 1.0;
        assert!(runs.iter().any(|run| above(&run)) && runs.iter().any(|run| below(&run)));
        for run in runs {
            assert!(above(&run) || below(&run), "{picture} covers {run}");
        }
    }
}
