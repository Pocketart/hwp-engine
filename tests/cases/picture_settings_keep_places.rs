//! A new description or a new brightness of a picture moves nothing, also in documents of Hancom's program. A new size
//! moves the objects around the picture by no more than the change, and the saved file has the same places. And a
//! picture that gets smaller does not take away the own height of its table cell.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

fn open(name: &str) -> HwpDocument {
    HwpDocument::from_bytes(&std::fs::read(format!("samples/{name}")).unwrap()).unwrap()
}

fn controls(doc: &HwpDocument, page: u32) -> Vec<Value> {
    let page = doc.get_page_control_layout_native(page).unwrap();
    let page: Value = serde_json::from_str(&page).unwrap();
    page["controls"].as_array().unwrap().clone()
}

/// The kind and the box of each object on each page.
fn places(doc: &HwpDocument) -> Vec<String> {
    (0..doc.page_count())
        .flat_map(|page| {
            controls(doc, page).into_iter().map(move |control| {
                let side = |key: &str| control[key].as_f64().unwrap_or_default();
                let kind = control["type"].as_str().unwrap();
                let place = ["x", "y", "w", "h"].map(side);
                format!("page {page} {kind} {place:?}")
            })
        })
        .collect()
}

fn number(value: &Value, key: &str) -> usize {
    value[key].as_u64().unwrap() as usize
}

fn set(doc: &mut HwpDocument, picture: &Value, props: &Value) {
    let props = props.to_string();
    let control = number(picture, "controlIdx");
    let outer = &picture["headerFooter"];
    let done = if outer.is_object() {
        doc.set_header_footer_picture_properties_native(
            number(picture, "secIdx"),
            number(outer, "outerParaIdx"),
            number(outer, "outerControlIdx"),
            number(picture, "paraIdx"),
            control,
            &props,
        )
    } else if picture["cellPath"].is_array() {
        doc.set_cell_picture_properties_by_path_native(
            number(picture, "secIdx"),
            number(picture, "parentParaIdx"),
            &picture["cellPath"].to_string(),
            control,
            &props,
        )
    } else {
        doc.set_picture_properties_native(
            number(picture, "secIdx"),
            number(picture, "paraIdx"),
            control,
            &props,
        )
    };
    done.unwrap_or_else(|error| panic!("{picture}: {error}"));
}

fn picture_on(doc: &HwpDocument, page: u32) -> Value {
    let picture = |control: &Value| control["type"] == "image" && control["secIdx"].is_u64();
    controls(doc, page).into_iter().find(picture).unwrap()
}

#[test]
fn a_change_of_the_look_moves_nothing() {
    // Pictures in the body, in cells and in a header. Before, each of them moved objects by 2 to 577 pixels.
    for (name, page) in [
        ("pr-149.hwp", 0),
        ("hwp-multi-002.hwp", 3),
        ("143E433F503322BD33.hwp", 0),
        ("ta-pic-001-r-쪽영역안제한no.hwp", 0),
        ("issue2083_hide_fill_page.hwpx", 0),
        ("exam_social.hwp", 1),
        ("rowbreak-problem-pages.hwp", 0),
        ("table-vpos-01.hwp", 3),
        ("pic-in-head-02.hwp", 2),
    ] {
        let mut doc = open(name);
        let before = places(&doc);
        let picture = picture_on(&doc, page);
        for change in [
            json!({"description": "A new description"}),
            json!({"brightness": 20, "contrast": -10, "effect": "GrayScale", "transparency": 5}),
            json!({"horzFlip": true, "borderColor": 255}),
        ] {
            set(&mut doc, &picture, &change);
            assert_eq!(places(&doc), before, "{name} {change}");
        }
    }
}

/// The saved height of the cell around a picture, and of its table.
fn heights(doc: &HwpDocument, picture: &Value) -> (u32, u32) {
    let step = &picture["cellPath"][0];
    let body = &doc.document().sections[number(picture, "secIdx")].paragraphs;
    let owner = &body[number(picture, "parentParaIdx")].controls[number(step, "controlIndex")];
    let Control::Table(table) = owner else {
        panic!("no table")
    };
    let cell = &table.cells[number(step, "cellIndex")];
    (cell.height, table.common.height)
}

#[test]
fn a_cell_keeps_its_own_height_if_its_picture_gets_smaller() {
    let mut doc = open("issue2083_hide_fill_page.hwpx");
    let picture = picture_on(&doc, 0);
    // A table that is higher than the page has a part on each page.
    let table_on_page = |doc: &HwpDocument| -> f64 {
        let parts = (0..doc.page_count()).flat_map(|page| controls(doc, page));
        let same =
            |part: &Value| ["type", "secIdx", "paraIdx", "controlIdx"].map(|key| part[key].clone());
        let first = same(&controls(doc, 0)[0]);
        parts
            .filter(|part| same(part) == first)
            .map(|part| part["h"].as_f64().unwrap())
            .sum()
    };
    let (height, saved) = (table_on_page(&doc), heights(&doc, &picture));
    let size = |scale: f64| {
        let side = |key: &str| (picture[key].as_f64().unwrap() * 75.0 * scale) as u32;
        json!({"width": side("w"), "height": side("h")})
    };
    set(&mut doc, &picture, &size(0.5));
    assert_eq!(heights(&doc, &picture), saved);
    assert!((table_on_page(&doc) - height).abs() < 1.0);

    // A drag makes the picture very large, then small, and undo brings all of it back.
    let mut doc = open("issue2083_hide_fill_page.hwpx");
    let target = json!({"sec": number(&picture, "secIdx"), "ppi": number(&picture, "parentParaIdx"),
        "ci": number(&picture, "controlIdx"), "cellPath": picture["cellPath"]});
    let drag = doc
        .capture_picture_transform_native(&target.to_string())
        .unwrap();
    set(&mut doc, &picture, &size(30.0));
    let large = table_on_page(&doc);
    assert!(large > height + 100.0, "{large} {height}");
    set(&mut doc, &picture, &size(0.5));
    assert_eq!(heights(&doc, &picture), saved, "in the drag");
    assert!((table_on_page(&doc) - height).abs() < 1.0, "in the drag");
    set(&mut doc, &picture, &size(30.0));
    doc.seal_picture_transform_native(drag).unwrap();
    doc.swap_picture_transform_native(drag).unwrap();
    assert_eq!(heights(&doc, &picture), saved, "undo");
    assert!((table_on_page(&doc) - height).abs() < 1.0, "undo");
    doc.swap_picture_transform_native(drag).unwrap();
    assert!((table_on_page(&doc) - large).abs() < 1.0, "redo");
}

/// The boxes of all objects on a page.
fn boxes(doc: &HwpDocument, page: u32) -> Vec<[f64; 4]> {
    let sides = |control: Value| ["x", "y", "w", "h"].map(|key| control[key].as_f64().unwrap());
    controls(doc, page).into_iter().map(sides).collect()
}

fn largest_move(before: &[[f64; 4]], after: &[[f64; 4]]) -> f64 {
    assert_eq!(before.len(), after.len(), "an object left the page");
    (before.iter().flatten())
        .zip(after.iter().flatten())
        .map(|(before, after)| (before - after).abs())
        .fold(0.0, f64::max)
}

#[test]
fn a_new_size_moves_the_rest_of_the_page_by_no_more() {
    // Pictures in the text, above the text, and in cells. Before, objects moved by up to 577 pixels, or the pages after
    // a save were different.
    for (name, page) in [
        ("pr-149.hwp", 0),
        ("exam-kor-1p.hwp", 0),
        ("issue9987_linked_info_guide_press.hwp", 0),
        ("20250130-hongbo-no.hwp", 2),
        ("ta-pic-001-r.hwp", 0),
        ("table-in-tbox.hwp", 1),
        ("rowbreak-problem-pages.hwp", 1),
        ("pic-in-head-02.hwp", 2),
    ] {
        let mut doc = open(name);
        let (pages, before) = (doc.page_count(), boxes(&doc, page));
        let picture = picture_on(&doc, page);
        let paragraph = picture.get("parentParaIdx").filter(|index| index.is_u64());
        let target = json!({"sec": picture["secIdx"], "ppi": paragraph.unwrap_or(&picture["paraIdx"]),
            "ci": picture["controlIdx"], "cellPath": picture["cellPath"].as_array().cloned().unwrap_or_default(),
            "headerFooter": picture["headerFooter"]});
        let drag = (doc.capture_picture_transform_native(&target.to_string())).unwrap();
        let side = |key: &str| picture[key].as_f64().unwrap();
        let size = |key: &str| (side(key) * 75.0 * 0.9) as u32;
        set(
            &mut doc,
            &picture,
            &json!({"width": size("w"), "height": size("h")}),
        );

        let after = boxes(&doc, page);
        let change = side("w").max(side("h")) * 0.1 + 2.0;
        let moved = largest_move(&before, &after);
        assert!(moved > 0.5 && moved <= change, "{name}: {moved} {change}");
        assert_eq!(doc.page_count(), pages, "{name}");
        let saved = HwpDocument::from_bytes(&doc.export_hwp_native().unwrap()).unwrap();
        assert_eq!(saved.page_count(), pages, "{name}, saved");
        let moved = largest_move(&after, &boxes(&saved, page));
        assert!(moved < 1.0, "{name}, saved: {moved}");

        doc.swap_picture_transform_native(drag).unwrap();
        assert_eq!(boxes(&doc, page), before, "{name}, undo");
        doc.swap_picture_transform_native(drag).unwrap();
        assert_eq!(boxes(&doc, page), after, "{name}, redo");
    }
}

#[test]
fn a_new_size_in_a_cell_keeps_the_place_of_the_line_of_its_table() {
    // Before, the table and all below it went from the first page to the next one.
    let mut doc = open("issue2004_cell_image_stack.hwp");
    let (pages, before) = (doc.page_count(), boxes(&doc, 0));
    let picture = (controls(&doc, 0).into_iter())
        .filter(|control| control["type"] == "image")
        .nth(1)
        .unwrap();
    let side = |key: &str| (picture[key].as_f64().unwrap() * 75.0 * 0.95) as u32;
    let size = json!({"width": side("w"), "height": side("h")});
    set(&mut doc, &picture, &size);

    assert_eq!(doc.page_count(), pages);
    let moved = largest_move(&before, &boxes(&doc, 0));
    let change = picture["w"].as_f64().unwrap() * 0.05 + 2.0;
    assert!(moved > 0.5 && moved <= change, "{moved} {change}");
    let saved = HwpDocument::from_bytes(&doc.export_hwp_native().unwrap()).unwrap();
    assert_eq!(saved.page_count(), pages, "saved");
}

#[test]
fn a_smaller_picture_beside_another_one_is_at_the_same_place_after_a_save() {
    // Hancom's program saved the line of these two pictures 1600 units below the start of its cell. Before, a save after
    // the change left that line out. After the file was opened again, the picture was 25 pixels higher.
    let mut doc = open("issue2083_hide_fill_page.hwpx");
    let page = (0..doc.page_count())
        .find(|&page| (controls(&doc, page).iter()).any(|control| control["type"] == "image"))
        .unwrap();
    let picture = picture_on(&doc, page);
    let side = |key: &str| (picture[key].as_f64().unwrap() * 75.0 * 0.7) as u32;
    set(
        &mut doc,
        &picture,
        &json!({"width": side("w"), "height": side("h")}),
    );

    let shown = boxes(&doc, page);
    for (format, bytes) in [
        ("HWP", doc.export_hwp_native().unwrap()),
        ("HWPX", doc.export_hwpx_native().unwrap()),
    ] {
        let moved = largest_move(
            &shown,
            &boxes(&HwpDocument::from_bytes(&bytes).unwrap(), page),
        );
        assert!(moved < 1.0, "{format}: {moved}");
    }
}

/// All letters that the pages show.
fn shown_letters(doc: &HwpDocument) -> usize {
    (0..doc.page_count())
        .map(|page| {
            let page = doc.get_page_text_layout_native(page).unwrap();
            let page: Value = serde_json::from_str(&page).unwrap();
            let runs = page["runs"].as_array().unwrap().iter();
            runs.map(|run| run["text"].as_str().unwrap().trim().chars().count())
                .sum::<usize>()
        })
        .sum()
}

fn scaled(picture: &Value, scale: f64) -> Value {
    let side = |key: &str| (picture[key].as_f64().unwrap() * 75.0 * scale) as u32;
    json!({"width": side("w"), "height": side("h")})
}

#[test]
fn a_larger_picture_in_a_cell_covers_no_table_and_no_text() {
    // The table with the picture is a letter of its line. Before, this line kept its height, and the table covered the
    // next one.
    let mut doc = open("rowbreak-problem-pages.hwp");
    let picture = picture_on(&doc, 1);
    let letters = shown_letters(&doc);
    set(&mut doc, &picture, &scaled(&picture, 1.8));
    for page in 0..doc.page_count() {
        let tables: Vec<[f64; 4]> = (controls(&doc, page).iter())
            .filter(|control| control["type"] == "table" && control["cellPath"].is_null())
            .map(|control| ["x", "y", "w", "h"].map(|key| control[key].as_f64().unwrap()))
            .collect();
        for (index, [x, y, w, h]) in tables.iter().enumerate() {
            for [x2, y2, w2, h2] in &tables[index + 1..] {
                let covers = (x + w).min(x2 + w2) - x.max(*x2) > 1.0
                    && (y + h).min(y2 + h2) - y.max(*y2) > 1.0;
                assert!(!covers, "page {page}: {:?}", tables);
            }
        }
    }
    // One more page has one more header.
    assert!(shown_letters(&doc) >= letters);

    // A table in a table. Before, the outer cell cut off its last row.
    let mut doc = open("exam_social-p1.hwp");
    let nested = |control: &Value| {
        control["type"] == "image"
            && (control["cellPath"].as_array()).is_some_and(|path| path.len() > 1)
    };
    let picture = controls(&doc, 0).into_iter().find(nested).unwrap();
    let letters = shown_letters(&doc);
    set(&mut doc, &picture, &scaled(&picture, 3.0));
    assert!(shown_letters(&doc) >= letters, "a nested table");
}

#[test]
fn the_text_below_a_picture_moves_one_time() {
    // The picture has the wrap "top and bottom". Before, the text below it moved by two times the change.
    let mut doc = open("test-image.hwp");
    let (page, picture) = (0..doc.page_count())
        .flat_map(|page| {
            controls(&doc, page)
                .into_iter()
                .map(move |control| (page, control))
        })
        .find(|(_, control)| control["type"] == "image")
        .unwrap();
    set(&mut doc, &picture, &scaled(&picture, 0.8));
    let text = |doc: &HwpDocument| -> Vec<(String, f64)> {
        let layout = doc.get_page_text_layout_native(page).unwrap();
        let layout: Value = serde_json::from_str(&layout).unwrap();
        let place = |run: &Value| (run["text"].to_string(), run["y"].as_f64().unwrap());
        layout["runs"]
            .as_array()
            .unwrap()
            .iter()
            .map(place)
            .collect()
    };
    let saved = HwpDocument::from_bytes(&doc.export_hwp_native().unwrap()).unwrap();
    let (shown, saved) = (text(&doc), text(&saved));
    assert!(!shown.is_empty());
    assert_eq!(shown.len(), saved.len());
    for (shown, saved) in shown.iter().zip(&saved) {
        assert_eq!(shown.0, saved.0);
        assert!((shown.1 - saved.1).abs() < 1.0, "{shown:?} {saved:?}");
    }
}

#[test]
fn a_picture_that_is_partly_outside_its_cell_stays_there() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    let table = doc.create_table_native(0, 0, 0, 1, 2).unwrap();
    let table: Value = serde_json::from_str(&table).unwrap();
    let (para, control) = (number(&table, "paraIdx"), number(&table, "controlIdx"));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(40, 20)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    doc.insert_inline_picture_native(
        0,
        para,
        &[(control, 0, 0)],
        0,
        png.get_ref(),
        (40, 20),
        "png",
        "",
    )
    .unwrap();
    let picture = picture_on(&doc, 0);
    let place = |doc: &HwpDocument| {
        let path = picture["cellPath"].to_string();
        let props = doc
            .get_cell_picture_properties_by_path_native(
                0,
                para,
                &path,
                number(&picture, "controlIdx"),
            )
            .unwrap();
        serde_json::from_str::<Value>(&props).unwrap()["horzOffset"].clone()
    };
    let float = json!({"treatAsChar": false, "textWrap": "InFrontOfText", "horzRelTo": "Para", "horzAlign": "Left",
        "horzOffset": 9000, "restrictInPage": true});
    set(&mut doc, &picture, &float);
    assert_eq!(place(&doc), 9000);
    // Now the picture is wider than the rest of its cell.
    set(&mut doc, &picture, &json!({"width": 18000}));
    // A drag gives the size and the place, also if the place is the same one.
    set(
        &mut doc,
        &picture,
        &json!({"width": 17000, "horzOffset": 9000}),
    );
    assert_eq!(place(&doc), 9000);
    // A new place is inside the cell.
    set(&mut doc, &picture, &json!({"horzOffset": 9500}));
    assert!(place(&doc).as_i64().unwrap() < 9000);
}
