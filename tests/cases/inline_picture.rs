//! A picture from the clipboard goes into the text at the caret, also in a table cell. It is one large letter
//! there: the line and the row of the table get higher, and the picture moves with the text.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

type Path = [(usize, usize, usize)];

fn image(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn new_document() -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

/// Puts a picture at the caret and gives its number in the paragraph and the new caret.
fn paste(
    doc: &mut HwpDocument,
    para: usize,
    path: &Path,
    caret: usize,
    size: (u32, u32),
) -> (usize, usize) {
    let result = doc
        .insert_inline_picture_native(
            0,
            para,
            path,
            caret,
            &image(size.0, size.1),
            size,
            "png",
            "",
        )
        .unwrap();
    let result: Value = serde_json::from_str(&result).unwrap();
    let number = |key: &str| result[key].as_u64().unwrap() as usize;
    assert_eq!(number("paraIdx"), para);
    (number("controlIdx"), number("logicalOffset"))
}

/// The boxes on the first page of all objects of one kind.
fn on_page(doc: &HwpDocument, kind: &str) -> Vec<Value> {
    let page: Value =
        serde_json::from_str(&doc.get_page_control_layout_native(0).unwrap()).unwrap();
    let controls = page["controls"].as_array().unwrap().iter();
    controls.filter(|c| c["type"] == kind).cloned().collect()
}

fn side(value: &Value, key: &str) -> f64 {
    value[key].as_f64().unwrap()
}

/// The paragraph of a cell of the table in the paragraph `para`.
fn cell_paragraph<'a>(doc: &'a HwpDocument, para: usize, path: &Path) -> &'a Paragraph {
    let mut current = &doc.document().sections[0].paragraphs[para];
    for &(control, cell, paragraph) in path {
        current = match &current.controls[control] {
            Control::Table(table) => &table.cells[cell].paragraphs[paragraph],
            other => panic!("no table: {other:?}"),
        };
    }
    current
}

/// The widths of the pictures of a paragraph that are letters of the text.
fn inline_widths(para: &Paragraph) -> Vec<u32> {
    let pictures = para.controls.iter().filter_map(|control| match control {
        Control::Picture(picture) if picture.common.treat_as_char => Some(picture.common.width),
        _ => None,
    });
    pictures.collect()
}

/// A document with a table of 2 x 2 cells. The second cell has some text.
fn with_table() -> (HwpDocument, usize, usize) {
    let mut doc = new_document();
    let widths = [15000, 27000];
    let made = doc
        .create_table_ex_native(0, 0, 0, 2, 2, false, Some(&widths), None)
        .unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    let para = made["paraIdx"].as_u64().unwrap() as usize;
    let table = made["controlIdx"].as_u64().unwrap() as usize;
    doc.insert_text_in_cell_native(0, para, table, 1, 0, 0, "abcdef")
        .unwrap();
    (doc, para, table)
}

#[test]
fn a_picture_in_the_body_is_a_letter_at_the_caret() {
    let mut doc = new_document();
    doc.insert_text_native(0, 0, 0, "abcdef").unwrap();
    let first = paste(&mut doc, 0, &[], 3, (100, 40));
    assert_eq!(first.1, 4, "the caret is after the picture");
    let second = paste(&mut doc, 0, &[], first.1, (120, 40));
    assert_eq!(second.1, 5);
    // Both pictures have the same place among the letters. The caret between them is 4.
    paste(&mut doc, 0, &[], 4, (140, 40));

    let para = &doc.document().sections[0].paragraphs[0];
    assert_eq!(para.text, "abcdef");
    assert_eq!(inline_widths(para), [7500, 10500, 9000]);

    // Letters, the three pictures without a space between them, then letters.
    let boxes = on_page(&doc, "image");
    let mut left = side(&boxes[0], "x");
    for (picture, width) in boxes.iter().zip([100.0, 140.0, 120.0]) {
        assert!((side(picture, "x") - left).abs() < 0.2, "{picture}");
        assert!((side(picture, "w") - width).abs() < 0.2, "{picture}");
        left += width;
    }
}

#[test]
fn a_picture_in_a_cell_makes_the_row_higher() {
    let (mut doc, para, table) = with_table();
    let height = side(&on_page(&doc, "table")[0], "h");
    let path = [(table, 1, 0)];
    paste(&mut doc, para, &path, 3, (200, 100));

    assert_eq!(cell_paragraph(&doc, para, &path).text, "abcdef");
    assert_eq!(inline_widths(cell_paragraph(&doc, para, &path)), [15000]);
    assert!(inline_widths(&doc.document().sections[0].paragraphs[para]).is_empty());
    let picture = on_page(&doc, "image").remove(0);
    let table_box = on_page(&doc, "table").remove(0);
    let cell = &table_box["cells"][1];
    for (start, size) in [("x", "w"), ("y", "h")] {
        assert!(
            side(&picture, start) >= side(cell, start),
            "{picture} {cell}"
        );
        let end = |of: &Value| side(of, start) + side(of, size);
        assert!(end(&picture) <= end(cell) + 0.1, "{picture} {cell}");
    }
    assert!(side(&table_box, "h") > height + 80.0, "{table_box}");
}

#[test]
fn a_large_picture_fits_in_the_line_and_on_the_page() {
    let (mut doc, para, table) = with_table();
    // The cell has 15000 units and a space of 510 on both sides.
    let path = [(table, 0, 0)];
    paste(&mut doc, para, &path, 0, (1600, 400));
    let page_width = 42520;
    paste(&mut doc, 0, &[], 0, (1600, 400));
    let shown = |para: &Paragraph| -> (u32, u32) {
        let picture = para.controls.iter().find_map(|control| match control {
            Control::Picture(picture) => Some((picture.common.width, picture.common.height)),
            _ => None,
        });
        picture.unwrap()
    };
    let (width, height) = shown(cell_paragraph(&doc, para, &path));
    assert!((13900..=13980).contains(&width), "{width}");
    assert!((width / 4).abs_diff(height) <= 1, "{width} x {height}");
    let (width, height) = shown(&doc.document().sections[0].paragraphs[0]);
    assert!((page_width - 80..=page_width).contains(&width), "{width}");
    assert!((width / 4).abs_diff(height) <= 1, "{width} x {height}");

    // A very high picture: all of it is on one page, in the body and in a cell.
    for in_cell in [false, true] {
        let (mut doc, para, table) = with_table();
        let path = [(table, 0, 0)];
        let (at, path): (usize, &Path) = if in_cell { (para, &path) } else { (0, &[]) };
        paste(&mut doc, at, path, 0, (300, 3000));
        let mut found = 0;
        for page in 0..doc.page_count() {
            let layout = doc.get_page_control_layout_native(page).unwrap();
            let layout: Value = serde_json::from_str(&layout).unwrap();
            for picture in layout["controls"].as_array().unwrap() {
                if picture["type"] == "image" {
                    found += 1;
                    let bottom = side(picture, "y") + side(picture, "h");
                    assert!(bottom < 1122.5, "in a cell: {in_cell}, {picture}");
                    let ratio = side(picture, "h") / side(picture, "w");
                    assert!((ratio - 10.0).abs() < 0.1, "{picture}");
                }
            }
        }
        assert_eq!(found, 1, "in a cell: {in_cell}");
    }
}

#[test]
fn a_picture_in_the_text_stays_there_after_a_save() {
    for format in ["hwp", "hwpx"] {
        let (mut doc, para, table) = with_table();
        let path = [(table, 1, 0)];
        paste(&mut doc, para, &path, 6, (200, 100));
        let below = para + 1;
        paste(&mut doc, below, &[], 0, (160, 80));
        let before = on_page(&doc, "image");
        let bytes = if format == "hwp" {
            doc.export_hwp_native().unwrap()
        } else {
            doc.export_hwpx_native().unwrap()
        };
        let doc = HwpDocument::from_bytes(&bytes).unwrap();
        let after = on_page(&doc, "image");
        assert_eq!(after.len(), 2, "{format}");
        for (before, after) in before.iter().zip(&after) {
            for key in ["x", "y", "w", "h"] {
                let (now, then) = (side(after, key), side(before, key));
                assert!((now - then).abs() < 0.3, "{format} {key}: {now}, {then}");
            }
        }
        let places = after.iter().map(|picture| picture["cellPath"].is_array());
        assert_eq!(places.collect::<Vec<_>>(), [true, false], "{format}");
    }
}

#[test]
fn a_wrong_place_changes_nothing() {
    let (mut doc, para, table) = with_table();
    let before = doc.export_hwpx_native().unwrap();
    let picture = image(20, 20);
    for (para, path, caret) in [
        (99, vec![], 0),
        (0, vec![], 5000),
        (para, vec![(table, 9, 0)], 0),
        (para, vec![(table, 1, 7)], 0),
        (para, vec![(table, 1, 0)], 7),
    ] {
        let result =
            doc.insert_inline_picture_native(0, para, &path, caret, &picture, (20, 20), "png", "");
        assert!(result.is_err(), "{}", json!([para, path, caret]));
    }
    assert!(before == doc.export_hwpx_native().unwrap());
}

fn pictures(para: &Paragraph) -> Vec<&rhwp::model::image::Picture> {
    let pictures = para.controls.iter().filter_map(|control| match control {
        Control::Picture(picture) => Some(&**picture),
        _ => None,
    });
    pictures.collect()
}

#[test]
fn a_copied_picture_goes_into_the_text_with_its_settings() {
    let (mut doc, para, table) = with_table();
    let below = para + 1;
    doc.insert_text_native(0, below, 0, "abcdef").unwrap();
    let (control, _) = paste(&mut doc, below, &[], 3, (400, 200));
    let settings = r#"{"description":"A house","cropLeft":3000}"#;
    doc.set_picture_properties_native(0, below, control, settings)
        .unwrap();
    doc.copy_control_native(0, below, &[], control).unwrap();

    // In the body, the copy is in the same line, and the paragraph stays one paragraph.
    let count = doc.document().sections[0].paragraphs.len();
    let done = doc.paste_picture_in_text_native(0, below, &[], 5).unwrap();
    assert!(done.contains(r#""ok":true"#), "{done}");
    assert_eq!(doc.document().sections[0].paragraphs.len(), count);
    let body = &doc.document().sections[0].paragraphs[below];
    assert_eq!(body.text, "abcdef");
    assert_eq!(inline_widths(body), [30000, 30000]);

    // In a cell, a copy fits in the cell and keeps its ratio, its crop and its description.
    let cell = [(table, 0, 0)];
    doc.paste_picture_in_text_native(0, para, &cell, 0).unwrap();
    let copied = pictures(cell_paragraph(&doc, para, &cell))[0].clone();
    assert!(copied.common.width < 15000);
    let ratio = f64::from(copied.common.width) / f64::from(copied.common.height);
    assert!((ratio - 2.0).abs() < 0.01, "{ratio}");
    assert_eq!(copied.crop.left, 3000);
    assert_eq!(copied.common.description, "A house");
}

#[test]
fn a_copied_floating_picture_is_a_letter_in_a_cell_only() {
    let (mut doc, para, table) = with_table();
    let below = para + 1;
    let (control, _) = paste(&mut doc, below, &[], 0, (100, 50));
    let floating = r#"{"treatAsChar":false,"textWrap":"InFrontOfText","horzOffset":9000}"#;
    doc.set_picture_properties_native(0, below, control, floating)
        .unwrap();
    doc.copy_control_native(0, below, &[], control).unwrap();

    let in_body = doc.paste_picture_in_text_native(0, below, &[], 0).unwrap();
    assert_eq!(in_body, r#"{"ok":false}"#, "the body keeps it floating");
    let cell = [(table, 1, 0)];
    doc.paste_picture_in_text_native(0, para, &cell, 2).unwrap();
    let text = cell_paragraph(&doc, para, &cell);
    assert_eq!(text.text, "abcdef");
    assert_eq!(inline_widths(text), [7500]);

    doc.copy_control_native(0, para, &[], table).unwrap();
    let no_picture = doc.paste_picture_in_text_native(0, para, &cell, 0).unwrap();
    assert_eq!(no_picture, r#"{"ok":false}"#);
}

#[test]
fn the_api_puts_a_picture_without_a_place_into_the_text() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.create_table_native(0, 0, 0, 1, 2).unwrap();
    let (body, table) = (
        &doc.document().sections[0].paragraphs,
        |control: &Control| matches!(control, Control::Table(_)),
    );
    let owner = body
        .iter()
        .position(|para| para.controls.iter().any(table))
        .unwrap();
    let control = body[owner].controls.iter().position(table).unwrap();
    let image = image(40, 30);
    let path = format!(r#"[{{"controlIndex":{control},"cellIndex":1,"cellParaIndex":0}}]"#);
    let mut insert = |place: Option<i32>| {
        doc.insert_picture(
            0,
            owner as u32,
            0,
            &path,
            &image,
            3000,
            2000,
            40,
            30,
            "png",
            "",
            place,
            place,
        )
        .unwrap();
        let Control::Table(table) = &doc.document().sections[0].paragraphs[owner].controls[control]
        else {
            panic!("no table")
        };
        let inside =
            table.cells[1].paragraphs[0]
                .controls
                .iter()
                .filter_map(|control| match control {
                    Control::Picture(picture) => Some((
                        picture.common.treat_as_char,
                        picture.common.width,
                        picture.common.height,
                    )),
                    _ => None,
                });
        inside.collect::<Vec<_>>()
    };
    assert_eq!(insert(None), [(true, 3000, 2000)]);
    // With a place on the paper it floats, and it is not a part of the cell.
    assert_eq!(insert(Some(20_000)), [(true, 3000, 2000)]);
}

#[test]
fn a_picture_in_a_table_that_is_a_letter_has_the_same_place_after_a_save() {
    let mut doc = new_document();
    let made = (doc.create_table_ex_native(0, 0, 0, 2, 2, true, None, None)).unwrap();
    let made: Value = serde_json::from_str(&made).unwrap();
    let para = made["paraIdx"].as_u64().unwrap() as usize;
    let table = made["controlIdx"].as_u64().unwrap() as usize;
    doc.insert_paragraph_native(0, para + 1).unwrap();
    doc.insert_text_native(0, para + 1, 0, "below the table")
        .unwrap();
    let place = |doc: &HwpDocument| {
        let page: Value =
            serde_json::from_str(&doc.get_page_text_layout_native(0).unwrap()).unwrap();
        let runs = page["runs"].as_array().unwrap();
        let below = runs.iter().find(|run| run["text"] == "below the table");
        side(below.unwrap(), "y")
    };
    let before = place(&doc);
    paste(&mut doc, para, &[(table, 1, 0)], 0, (100, 200));
    let table = on_page(&doc, "table").remove(0);
    assert!(place(&doc) >= side(&table, "y") + side(&table, "h"));
    assert!(place(&doc) > before + 150.0);
    for bytes in [
        doc.export_hwp_native().unwrap(),
        doc.export_hwpx_native().unwrap(),
    ] {
        let saved = HwpDocument::from_bytes(&bytes).unwrap();
        assert!((place(&saved) - place(&doc)).abs() < 1.0);
    }
}
