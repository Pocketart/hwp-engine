//! The page layout gives the box around a turned picture. An editor that draws a selection on the picture
//! also needs the size before the rotation, and a drag of a handle sets that size.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

fn document_with_picture() -> (HwpDocument, usize) {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(320, 160)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let mut doc = HwpDocument::create_empty();
    doc.insert_picture_native(
        0,
        0,
        0,
        &[],
        &bytes.into_inner(),
        24000,
        12000,
        320,
        160,
        "png",
        "",
        Some(15000),
        Some(18000),
    )
    .unwrap();
    let control = doc.document().sections[0].paragraphs[0].controls.len() - 1;
    (doc, control)
}

fn set(doc: &mut HwpDocument, control: usize, props: Value) {
    doc.set_picture_properties_native(0, 0, control, &props.to_string())
        .unwrap();
}

fn picture_on_page(doc: &HwpDocument) -> Value {
    let page: Value =
        serde_json::from_str(&doc.get_page_control_layout_native(0).unwrap()).unwrap();
    let controls = page["controls"].as_array().unwrap();
    controls
        .iter()
        .find(|control| control["type"] == "image")
        .unwrap()
        .clone()
}

fn check(picture: &Value, keys: [&str; 2], expected: [f64; 2], what: &str) {
    for (key, expected) in keys.into_iter().zip(expected) {
        let actual = picture[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{what}: {key}"));
        assert!(
            (actual - expected).abs() < 0.06,
            "{what}: {key} is {actual}, expected {expected}"
        );
    }
}

const BOX: [&str; 2] = ["w", "h"];
const OWN: [&str; 2] = ["unrotatedW", "unrotatedH"];

#[test]
fn the_page_layout_gives_the_size_of_a_turned_picture_before_its_rotation() {
    let (mut doc, control) = document_with_picture();
    let flat = picture_on_page(&doc);
    check(&flat, BOX, [320.0, 160.0], "0 degrees");
    assert!(flat.get("unrotatedW").is_none(), "{flat}");
    for (angle, around) in [
        (30, [357.13, 298.56]),
        (90, [160.0, 320.0]),
        (-45, [339.41, 339.41]),
        (180, [320.0, 160.0]),
    ] {
        set(&mut doc, control, json!({"rotationAngle": angle}));
        let picture = picture_on_page(&doc);
        let what = format!("{angle} degrees");
        check(&picture, BOX, around, &what);
        check(&picture, OWN, [320.0, 160.0], &what);
        for (at, side) in [("x", "w"), ("y", "h")] {
            let middle = |c: &Value| c[at].as_f64().unwrap() + c[side].as_f64().unwrap() / 2.0;
            assert!(
                (middle(&picture) - middle(&flat)).abs() < 0.15,
                "{what}: the middle moves"
            );
        }
    }
}

#[test]
fn a_turned_picture_gets_its_own_width_and_height() {
    let (mut doc, control) = document_with_picture();
    set(&mut doc, control, json!({"rotationAngle": 45}));
    // At 45 degrees the box around the picture is a square, thus it cannot say which side changed.
    set(&mut doc, control, json!({"unrotatedWidth": 30000}));
    let picture = picture_on_page(&doc);
    check(&picture, OWN, [400.0, 160.0], "only the width");
    check(&picture, BOX, [395.98, 395.98], "the box around it");
    set(
        &mut doc,
        control,
        json!({"unrotatedWidth": 30000, "unrotatedHeight": 7500}),
    );
    for format in ["hwp", "hwpx"] {
        let bytes = match format {
            "hwp" => doc.export_hwp_native().unwrap(),
            _ => doc.export_hwpx_native().unwrap(),
        };
        let again = HwpDocument::from_bytes(&bytes).unwrap();
        check(&picture_on_page(&again), OWN, [400.0, 100.0], format);
    }
}
