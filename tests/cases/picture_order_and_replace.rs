//! The commands of the menu of a picture: its place in the order of the objects, and another image in it.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

fn image(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

/// Puts a floating picture of 100 x 50 pixels in the first paragraph. All of them have the same rank then.
fn floating_picture(doc: &mut HwpDocument, x: i32) -> usize {
    let picture = image(100, 50);
    let made = doc
        .insert_picture_native(
            0,
            0,
            0,
            &[],
            &picture,
            7500,
            3750,
            100,
            50,
            "png",
            "",
            Some(x),
            Some(15000),
        )
        .unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    made["controlIdx"].as_u64().unwrap() as usize
}

fn new_document() -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

/// The control numbers of the pictures and shapes, in the order in which the page paints them.
fn painted(doc: &HwpDocument) -> Vec<usize> {
    let page: Value =
        serde_json::from_str(&doc.get_page_control_layout_native(0).unwrap()).unwrap();
    let mut items: Vec<(i64, Vec<i64>, usize)> = page["controls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|control| control["type"] == "image" || control["type"] == "shape")
        .map(|control| {
            let place = control["stableIndex"].as_array().unwrap().iter();
            (
                control["zOrder"].as_i64().unwrap(),
                place.map(|step| step.as_i64().unwrap()).collect(),
                control["controlIdx"].as_u64().unwrap() as usize,
            )
        })
        .collect();
    items.sort();
    items.into_iter().map(|(_, _, control)| control).collect()
}

fn move_to(doc: &mut HwpDocument, control: usize, operation: &str) -> Value {
    let result = doc
        .change_shape_z_order_native(0, 0, control, operation)
        .unwrap();
    serde_json::from_str(&result).unwrap()
}

/// Writes the ranks before or after a change, as undo and redo do.
fn replay(doc: &mut HwpDocument, change: &Value, when: &str) {
    let pairs: Vec<Value> = change["moves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            json!({"ppi": entry["ppi"], "ci": entry["ci"], "z": entry[when],
                "kind": entry.get("kind").cloned().unwrap_or(json!("shape"))})
        })
        .collect();
    doc.apply_shape_z_order_pairs_native(0, &json!(pairs).to_string())
        .unwrap();
}

#[test]
fn a_picture_moves_in_the_order_of_pictures_and_shapes() {
    let mut doc = new_document();
    let made = doc
        .create_shape_control_native(
            0,
            0,
            0,
            7500,
            3750,
            18000,
            15000,
            false,
            "Square",
            "rectangle",
            false,
            false,
            &[],
        )
        .unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    assert_eq!(made["paraIdx"], 0);
    let shape = made["controlIdx"].as_u64().unwrap() as usize;
    let first = floating_picture(&mut doc, 15000);
    let second = floating_picture(&mut doc, 16000);
    let third = floating_picture(&mut doc, 17000);
    let start = painted(&doc);
    assert_eq!(start.len(), 4, "{start:?}");
    for control in [first, second, third, shape] {
        assert!(start.contains(&control), "{start:?}");
    }

    for picture in [first, second, third] {
        let from = start
            .iter()
            .position(|&control| control == picture)
            .unwrap();
        for (operation, to) in [
            ("front", 3),
            ("back", 0),
            ("forward", (from + 1).min(3)),
            ("backward", from.saturating_sub(1)),
        ] {
            let change = move_to(&mut doc, picture, operation);
            let mut expected = start.clone();
            expected.remove(from);
            expected.insert(to, picture);
            assert_eq!(painted(&doc), expected, "{picture} {operation}");
            replay(&mut doc, &change, "before");
            assert_eq!(painted(&doc), start, "{picture} {operation}: undo");
            replay(&mut doc, &change, "after");
            assert_eq!(painted(&doc), expected, "{picture} {operation}: redo");
            replay(&mut doc, &change, "before");
        }
    }

    // A picture in the text has no place in this order.
    doc.set_picture_properties_native(0, 0, second, &json!({"treatAsChar": true}).to_string())
        .unwrap();
    assert!(doc
        .change_shape_z_order_native(0, 0, second, "front")
        .is_err());
}

fn replace(
    doc: &mut HwpDocument,
    control: usize,
    size: (u32, u32),
    extra: Value,
) -> Result<(), String> {
    let mut new = json!({"width": size.0, "height": size.1, "extension": "png"});
    new.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let target = json!({"sec": 0, "ppi": 0, "ci": control}).to_string();
    doc.replace_picture_native(&target, &new.to_string(), &image(size.0, size.1))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn props(doc: &HwpDocument, control: usize) -> Value {
    serde_json::from_str(&doc.get_picture_properties_native(0, 0, control).unwrap()).unwrap()
}

#[test]
fn another_image_keeps_its_ratio_and_the_place_of_the_old_one() {
    let mut doc = new_document();
    let control = floating_picture(&mut doc, 15000);
    let look = json!({"textWrap": "BehindText", "hasCaption": true, "borderWidth": 100, "description": "A cat",
        "cropLeft": 1500});
    doc.set_picture_properties_native(0, 0, control, &look.to_string())
        .unwrap();
    let before = props(&doc, control);
    // The frame is 7500 x 3750. A square picture has the height of the frame.
    replace(&mut doc, control, (300, 300), json!({})).unwrap();
    let after = props(&doc, control);
    assert_eq!([&after["width"], &after["height"]], [&json!(3750); 2]);
    assert_eq!(after["cropLeft"], 0);
    // The original size is the one of the new image.
    assert_eq!(
        [&after["originalWidth"], &after["originalHeight"]],
        [&json!(22500); 2]
    );
    let changed = [
        "width",
        "cropLeft",
        "captionMaxWidth",
        "originalWidth",
        "originalHeight",
    ];
    for (key, value) in before.as_object().unwrap() {
        if !changed.contains(&key.as_str()) {
            assert_eq!(&after[key], value, "{key}");
        }
    }
    assert!(!doc
        .render_page_svg_native(0)
        .unwrap()
        .contains("viewBox=\"20 "));

    // A wide picture has the width of the frame, also after a save.
    replace(
        &mut doc,
        control,
        (1000, 250),
        json!({"description": "A dog"}),
    )
    .unwrap();
    let wide = props(&doc, control);
    assert_eq!(
        [&wide["width"], &wide["height"]],
        [&json!(3750), &json!(938)]
    );
    assert_eq!(wide["description"], "A dog");
    let Control::Picture(picture) = &doc.document().sections[0].paragraphs[0].controls[control]
    else {
        panic!("no picture")
    };
    let shape = &picture.shape_attr;
    assert_eq!(
        (shape.original_width, shape.original_height),
        (75000, 18750)
    );
    assert_eq!((shape.render_sx, shape.render_sy), (0.05, 938.0 / 18750.0));
    for bytes in [
        doc.export_hwp_native().unwrap(),
        doc.export_hwpx_native().unwrap(),
    ] {
        let again = HwpDocument::from_bytes(&bytes).unwrap();
        let page: Value =
            serde_json::from_str(&again.get_page_control_layout_native(0).unwrap()).unwrap();
        let picture = page["controls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["type"] == "image")
            .unwrap()
            .clone();
        assert!(
            (picture["w"].as_f64().unwrap() - 50.0).abs() < 0.2,
            "{picture}"
        );
        assert!(
            (picture["h"].as_f64().unwrap() - 12.5).abs() < 0.2,
            "{picture}"
        );
    }
}

#[test]
fn a_turned_or_a_protected_picture_gets_another_image_too() {
    let mut doc = new_document();
    let control = floating_picture(&mut doc, 15000);
    let turn = json!({"rotationAngle": 90}).to_string();
    doc.set_picture_properties_native(0, 0, control, &turn)
        .unwrap();
    replace(&mut doc, control, (200, 200), json!({})).unwrap();
    let turned = props(&doc, control);
    assert_eq!(turned["rotationAngle"], 90);
    assert_eq!([&turned["width"], &turned["height"]], [&json!(3750); 2]);

    let mut doc = new_document();
    let control = floating_picture(&mut doc, 15000);
    let protect = json!({"sizeProtect": true}).to_string();
    doc.set_picture_properties_native(0, 0, control, &protect)
        .unwrap();
    replace(&mut doc, control, (200, 200), json!({})).unwrap();
    let fixed = props(&doc, control);
    assert_eq!(
        [&fixed["width"], &fixed["height"]],
        [&json!(7500), &json!(3750)]
    );

    let before = doc.export_hwpx_native().unwrap();
    assert!(replace(&mut doc, 77, (200, 200), json!({})).is_err());
    assert!(replace(&mut doc, control, (200, 200), json!({"width": 0})).is_err());
    assert!(before == doc.export_hwpx_native().unwrap());
}
