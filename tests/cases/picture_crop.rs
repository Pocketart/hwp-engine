//! A crop hides parts of a picture. The visible part keeps its scale and its place, and the file keeps
//! the full picture. The expected values come from the crop itself: a picture of 320 x 160 pixels has
//! 24000 x 12000 units, and a cut of 6000 units is 80 pixels.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

/// Four quarters: red, green, blue and yellow.
fn quarters(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb(match (x < width / 2, y < height / 2) {
            (true, true) => [224, 0, 0],
            (false, true) => [0, 160, 0],
            (true, false) => [0, 0, 224],
            (false, false) => [224, 192, 0],
        })
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

/// The document of the command for a new document, as in the editor.
fn new_document() -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

fn paste(doc: &mut HwpDocument, para: usize, cell: &[(usize, usize, usize)], size: (u32, u32)) {
    doc.insert_picture_native(
        0,
        para,
        0,
        cell,
        &quarters(320, 160, image::ImageFormat::Png),
        size.0,
        size.1,
        320,
        160,
        "png",
        "",
        Some(1500),
        Some(2250),
    )
    .unwrap();
}

fn crop_of(doc: &HwpDocument, target: &Value) -> Value {
    serde_json::from_str(&doc.get_picture_crop_native(&target.to_string()).unwrap()).unwrap()
}

/// Cuts from the left, the top, the right and the bottom.
fn crop(doc: &mut HwpDocument, target: &Value, cut: [i32; 4]) {
    let cut = json!({"left": cut[0], "top": cut[1], "right": cut[2], "bottom": cut[3]});
    let result: Value = serde_json::from_str(
        &doc.crop_picture_native(&target.to_string(), &cut.to_string())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(result["changed"], true);
}

fn cell_path(target: &Value) -> Vec<(usize, usize, usize)> {
    let number = |step: &Value, key: &str| step[key].as_u64().unwrap() as usize;
    target["cellPath"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|step| {
            (
                number(step, "controlIndex"),
                number(step, "cellIndex"),
                number(step, "cellParaIndex"),
            )
        })
        .collect()
}

fn props(doc: &HwpDocument, target: &Value) -> Value {
    let number = |value: &Value| value.as_u64().unwrap() as usize;
    let (para, control) = (number(&target["ppi"]), number(&target["ci"]));
    let outer = &target["headerFooter"];
    let props = if outer.is_object() {
        doc.get_header_footer_picture_properties_native(
            0,
            number(&outer["outerParaIdx"]),
            number(&outer["outerControlIdx"]),
            para,
            control,
        )
    } else if target["cellPath"].is_array() {
        let path = target["cellPath"].to_string();
        doc.get_cell_picture_properties_by_path_native(0, para, &path, control)
    } else {
        doc.get_picture_properties_native(0, para, control)
    };
    serde_json::from_str(&props.unwrap_or_else(|error| panic!("{target}: {error}"))).unwrap()
}

fn numbers<const N: usize>(value: &Value, keys: [&str; N]) -> [i64; N] {
    keys.map(|key| {
        value[key]
            .as_i64()
            .unwrap_or_else(|| panic!("{key} in {value}"))
    })
}

const SIZE: [&str; 2] = ["width", "height"];
const ORIGINAL: [&str; 2] = ["originalWidth", "originalHeight"];
const CUTS: [&str; 4] = ["left", "top", "right", "bottom"];

/// The first picture of the body.
fn body_picture(doc: &HwpDocument) -> Value {
    for (para, paragraph) in doc.document().sections[0].paragraphs.iter().enumerate() {
        for (control, item) in paragraph.controls.iter().enumerate() {
            if matches!(item, Control::Picture(_)) {
                return json!({"sec": 0, "ppi": para, "ci": control});
            }
        }
    }
    panic!("The body has no picture")
}

fn pasted(size: (u32, u32)) -> (HwpDocument, Value) {
    let mut doc = new_document();
    paste(&mut doc, 0, &[], size);
    let target = body_picture(&doc);
    (doc, target)
}

fn save(doc: &mut HwpDocument, format: &str) -> Vec<u8> {
    match format {
        "hwp" => doc.export_hwp_native().unwrap(),
        "hwpx" => doc.export_hwpx_native().unwrap(),
        _ => doc.export_hwp_with_adapter().unwrap(),
    }
}

/// The box of the only picture on the first page, in units.
fn shown(doc: &HwpDocument) -> [f64; 4] {
    let page: Value =
        serde_json::from_str(&doc.get_page_control_layout_native(0).unwrap()).unwrap();
    let picture = page["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["type"] == "image")
        .expect("a picture on the page");
    ["x", "y", "w", "h"].map(|key| picture[key].as_f64().unwrap() * 75.0)
}

fn close(actual: f64, expected: f64, what: &str) {
    // The page has the places with one decimal of a pixel.
    assert!(
        (actual - expected).abs() <= 10.0,
        "{what}: {actual}, expected {expected}"
    );
}

#[test]
fn a_crop_makes_the_frame_smaller_and_keeps_the_scale() {
    // The paste makes a wide picture narrower. Here one crop unit is a half of a page unit.
    let (mut doc, target) = pasted((12000, 6000));
    let before = crop_of(&doc, &target);
    assert_eq!(numbers(&before, SIZE), [24000, 12000]);
    assert_eq!(numbers(&before, CUTS), [0, 0, 0, 0]);

    crop(&mut doc, &target, [6000, 0, 3000, 6000]);
    let after = props(&doc, &target);
    assert_eq!(numbers(&after, SIZE), [7500, 3000]);
    assert_eq!(numbers(&after, ORIGINAL), [24000, 12000]);
    assert_eq!(
        numbers(&crop_of(&doc, &target), CUTS),
        [6000, 0, 3000, 6000]
    );
    let svg = doc.render_page_svg_native(0).unwrap();
    assert!(
        svg.contains("viewBox=\"80 0 200 80\""),
        "the page shows 80..280 and 0..80 of the picture"
    );

    // The next crop is larger again, then the full picture comes back.
    crop(&mut doc, &target, [0, 0, 3000, 0]);
    assert_eq!(numbers(&props(&doc, &target), SIZE), [10500, 6000]);
    crop(&mut doc, &target, [0, 0, 0, 0]);
    assert_eq!(numbers(&props(&doc, &target), SIZE), [12000, 6000]);

    let same = json!({"left": 0, "top": 0, "right": 0, "bottom": 0}).to_string();
    let result = doc.crop_picture_native(&target.to_string(), &same).unwrap();
    assert!(result.contains("\"changed\":false"), "{result}");
}

#[test]
fn a_crop_stays_after_a_save_and_the_full_picture_comes_back() {
    let formats = [
        ("png", image::ImageFormat::Png),
        ("jpg", image::ImageFormat::Jpeg),
        ("bmp", image::ImageFormat::Bmp),
        ("gif", image::ImageFormat::Gif),
    ];
    for (extension, picture_format) in formats {
        for saves in [
            ["hwp", "hwp"],
            ["hwpx", "hwpx"],
            ["hwpx", "adapter"],
            ["hwp", "hwpx"],
        ] {
            let what = format!("{extension} {saves:?}");
            let mut doc = new_document();
            let picture = quarters(320, 160, picture_format);
            doc.insert_picture_native(
                0,
                0,
                0,
                &[],
                &picture,
                12000,
                6000,
                320,
                160,
                extension,
                "",
                None,
                None,
            )
            .unwrap();
            let mut target = body_picture(&doc);
            crop(&mut doc, &target, [6000, 1500, 3000, 6000]);
            let size = numbers(&props(&doc, &target), SIZE);
            assert_eq!(size, [7500, 2250], "{what}");
            let page = shown(&doc);

            for format in saves {
                let bytes = save(&mut doc, format);
                doc = HwpDocument::from_bytes(&bytes).unwrap();
                target = body_picture(&doc);
                let now = props(&doc, &target);
                assert_eq!(numbers(&now, SIZE), size, "{what}: size after {format}");
                assert_eq!(
                    numbers(&now, ORIGINAL),
                    [24000, 12000],
                    "{what}: original size"
                );
                let stored = crop_of(&doc, &target);
                assert_eq!(
                    numbers(&stored, SIZE),
                    [24000, 12000],
                    "{what}: full size after {format}"
                );
                assert_eq!(
                    numbers(&stored, CUTS),
                    [6000, 1500, 3000, 6000],
                    "{what}: crop after {format}"
                );
                for (now, before) in shown(&doc).into_iter().zip(page) {
                    close(now, before, &format!("{what}: page after {format}"));
                }
                let svg = doc.render_page_svg_native(0).unwrap();
                assert!(
                    svg.contains("viewBox=\"80 20 200 60\""),
                    "{what}: page after {format}"
                );
            }
            crop(&mut doc, &target, [0, 0, 0, 0]);
            assert_eq!(
                numbers(&props(&doc, &target), SIZE),
                [12000, 6000],
                "{what}"
            );
        }
    }
}

#[test]
fn the_visible_part_of_a_floating_picture_keeps_its_place() {
    for (horz, vert) in [
        ("Left", "Top"),
        ("Right", "Bottom"),
        ("Center", "Center"),
        ("Inside", "Top"),
        ("Outside", "Top"),
    ] {
        for (horz_flip, vert_flip) in [(false, false), (true, false), (false, true), (true, true)] {
            let what = format!("{horz} {vert} {horz_flip} {vert_flip}");
            let (mut doc, target) = pasted((24000, 12000));
            let place = json!({
                "treatAsChar": false, "textWrap": "InFrontOfText",
                "horzRelTo": "Paper", "vertRelTo": "Paper", "horzAlign": horz, "vertAlign": vert,
                "horzOffset": 3000, "vertOffset": 6000, "horzFlip": horz_flip, "vertFlip": vert_flip,
            });
            let number = |key: &str| target[key].as_u64().unwrap() as usize;
            doc.set_picture_properties_native(0, number("ppi"), number("ci"), &place.to_string())
                .unwrap();
            let [x, y, w, h] = shown(&doc);
            crop(&mut doc, &target, [6000, 1500, 3000, 4500]);
            let now = shown(&doc);
            // A flip shows the left part of the picture on the right.
            let left = if horz_flip { 3000.0 } else { 6000.0 };
            let top = if vert_flip { 4500.0 } else { 1500.0 };
            close(now[0], x + left, &format!("{what}: left"));
            close(now[1], y + top, &format!("{what}: top"));
            close(now[2], w - 9000.0, &format!("{what}: width"));
            close(now[3], h - 6000.0, &format!("{what}: height"));

            crop(&mut doc, &target, [0, 0, 0, 0]);
            for (now, before) in shown(&doc).into_iter().zip([x, y, w, h]) {
                close(now, before, &format!("{what}: full picture"));
            }
        }
    }
}

/// Moves the picture of the first paragraph to a header, because no command inserts a picture there.
fn header_with_picture() -> (HwpDocument, Value) {
    let mut doc = new_document();
    doc.create_header_footer_native(0, true, 0).unwrap();
    paste(&mut doc, 0, &[], (24000, 12000));
    let from = body_picture(&doc);
    let control = from["ci"].as_u64().unwrap() as usize;
    let body = &mut doc.document_mut().sections[0].paragraphs[0];
    let picture = body.controls.remove(control);
    let at = body
        .controls
        .iter()
        .position(|control| matches!(control, Control::Header(_)))
        .unwrap();
    let Control::Header(header) = &mut body.controls[at] else {
        unreachable!()
    };
    header.paragraphs[0].controls.push(picture);
    let inner = header.paragraphs[0].controls.len() - 1;
    let target = json!({"sec": 0, "ppi": 0, "ci": inner,
        "headerFooter": {"kind": "header", "outerParaIdx": 0, "outerControlIdx": at}});
    (doc, target)
}

/// The same picture after a save. The control around it can have another number then.
fn again_in(doc: &HwpDocument, target: &Value) -> Value {
    let mut target = target.clone();
    let para = target["ppi"].as_u64().unwrap() as usize;
    if target["headerFooter"].is_object() {
        let controls = &doc.document().sections[0].paragraphs[0].controls;
        let header = |control: &Control| matches!(control, Control::Header(_));
        target["headerFooter"]["outerControlIdx"] = json!(controls.iter().position(header));
    } else {
        target["cellPath"][0]["controlIndex"] = json!(table_control(doc, para));
    }
    target
}

/// The place of the picture in the paragraph at the end of a path of cells.
fn picture_in(doc: &HwpDocument, para: usize, path: &[(usize, usize, usize)]) -> Value {
    let steps: Vec<Value> = path
        .iter()
        .map(|&(control, cell, paragraph)| {
            json!({"controlIndex": control, "cellIndex": cell, "cellParaIndex": paragraph})
        })
        .collect();
    for control in 0..8 {
        let target = json!({"sec": 0, "ppi": para, "ci": control, "cellPath": steps});
        if doc.get_picture_crop_native(&target.to_string()).is_ok() {
            return target;
        }
    }
    panic!("No picture in {path:?}")
}

fn table_control(doc: &HwpDocument, para: usize) -> usize {
    doc.document().sections[0].paragraphs[para]
        .controls
        .iter()
        .position(|control| matches!(control, Control::Table(_) | Control::Shape(_)))
        .unwrap()
}

#[test]
fn a_crop_works_in_a_cell_a_nested_cell_a_text_box_and_a_header() {
    let mut places = vec![("header", header_with_picture())];

    for nested in [false, true] {
        let mut doc = new_document();
        doc.create_table_ex_native(
            0,
            0,
            0,
            2,
            2,
            false,
            Some(&[30000, 15000]),
            Some(&[20000, 20000]),
        )
        .unwrap();
        let para = (0..doc.document().sections[0].paragraphs.len())
            .find(|&para| {
                doc.document().sections[0].paragraphs[para]
                    .controls
                    .iter()
                    .any(|control| matches!(control, Control::Table(_)))
            })
            .unwrap();
        let mut path = vec![(table_control(&doc, para), 0, 0)];
        if nested {
            let made: Value = serde_json::from_str(
                &doc.create_table_in_cell_by_path_native(
                    0,
                    para,
                    &path,
                    0,
                    1,
                    1,
                    Some(&[28000]),
                    Some(&[15000]),
                    true,
                )
                .unwrap(),
            )
            .unwrap();
            path = cell_path(&made);
        }
        doc.insert_picture_in_cell_native(
            0,
            para,
            0,
            &path,
            &quarters(320, 160, image::ImageFormat::Png),
            24000,
            12000,
            320,
            160,
            "png",
            "",
            None,
            None,
        )
        .unwrap();
        let target = picture_in(&doc, para, &path);
        places.push((if nested { "nested cell" } else { "cell" }, (doc, target)));
    }

    let mut doc = new_document();
    doc.create_shape_control_native(
        0,
        0,
        0,
        30000,
        20000,
        6000,
        6000,
        false,
        "InFrontOfText",
        "textbox",
        false,
        false,
        &[],
    )
    .unwrap();
    let path = [(table_control(&doc, 0), 0, 0)];
    paste(&mut doc, 0, &path, (24000, 12000));
    let target = picture_in(&doc, 0, &path);
    places.push(("text box", (doc, target)));

    for (place, (mut doc, target)) in places {
        crop(&mut doc, &target, [6000, 0, 3000, 6000]);
        assert_eq!(
            numbers(&props(&doc, &target), SIZE),
            [15000, 6000],
            "{place}"
        );
        for format in ["hwp", "hwpx"] {
            let bytes = save(&mut doc, format);
            let again = HwpDocument::from_bytes(&bytes).unwrap();
            let same = again_in(&again, &target);
            assert_eq!(
                numbers(&props(&again, &same), SIZE),
                [15000, 6000],
                "{place} {format}"
            );
            assert_eq!(
                numbers(&crop_of(&again, &same), CUTS),
                [6000, 0, 3000, 6000],
                "{place} {format}"
            );
        }
        crop(&mut doc, &target, [0, 0, 0, 0]);
        assert_eq!(
            numbers(&props(&doc, &target), SIZE),
            [24000, 12000],
            "{place}"
        );
    }
}

#[test]
fn a_crop_leaves_the_caption_the_wrap_and_the_border_as_they_were() {
    let (mut doc, target) = pasted((24000, 12000));
    let number = |key: &str| target[key].as_u64().unwrap() as usize;
    let look = json!({"treatAsChar": false, "textWrap": "Square", "hasCaption": true, "captionDirection": "Bottom",
        "borderColor": 255, "borderWidth": 100, "outerMarginLeft": 283, "outerMarginBottom": 567});
    doc.set_picture_properties_native(0, number("ppi"), number("ci"), &look.to_string())
        .unwrap();
    let before = props(&doc, &target);
    crop(&mut doc, &target, [6000, 0, 0, 0]);
    let after = props(&doc, &target);
    // The text of the caption uses the width of the frame, as after each other change of the size.
    let changed = ["width", "horzOffset", "cropLeft", "captionMaxWidth"];
    for (key, value) in before.as_object().unwrap() {
        if !changed.contains(&key.as_str()) {
            assert_eq!(&after[key], value, "{key}");
        }
    }
    assert_eq!(numbers(&after, ["width", "cropLeft"]), [18000, 6000]);
}

#[test]
fn a_narrow_cell_shows_the_picture_smaller_and_the_crop_keeps_that_scale() {
    let (mut doc, target) = pasted((24000, 12000));
    // The page shows a half of the stored size. A half of the picture then has a quarter of the stored width.
    let cut = json!({"left": 12000, "top": 0, "right": 0, "bottom": 0, "shownWidth": 12000.0, "shownHeight": 6000.0});
    doc.crop_picture_native(&target.to_string(), &cut.to_string())
        .unwrap();
    assert_eq!(numbers(&props(&doc, &target), SIZE), [6000, 6000]);
}

#[test]
fn a_picture_that_cannot_get_a_crop_says_why_and_stays_as_it_is() {
    for (change, reason) in [
        (json!({"rotationAngle": 30}), "rotated"),
        (json!({"sizeProtect": true}), "protected"),
    ] {
        let (mut doc, target) = pasted((24000, 12000));
        let number = |key: &str| target[key].as_u64().unwrap() as usize;
        doc.set_picture_properties_native(0, number("ppi"), number("ci"), &change.to_string())
            .unwrap();
        assert_eq!(crop_of(&doc, &target), json!({"reason": reason}));
        let before = props(&doc, &target);
        let cut = json!({"left": 6000, "top": 0, "right": 0, "bottom": 0}).to_string();
        assert!(doc.crop_picture_native(&target.to_string(), &cut).is_err());
        assert_eq!(props(&doc, &target), before);
    }

    let (mut doc, target) = pasted((24000, 12000));
    let before = props(&doc, &target);
    for cut in [
        [12000, 0, 12000, 0],
        [0, 6000, 0, 7000],
        [-75, 0, 0, 0],
        [i32::MAX, 0, i32::MAX, 0],
    ] {
        let cut = json!({"left": cut[0], "top": cut[1], "right": cut[2], "bottom": cut[3]});
        assert!(
            doc.crop_picture_native(&target.to_string(), &cut.to_string())
                .is_err(),
            "{cut}"
        );
    }
    assert_eq!(props(&doc, &target), before);
    doc.document_mut().bin_data_content.clear();
    assert_eq!(crop_of(&doc, &target), json!({"reason": "noImage"}));
}
