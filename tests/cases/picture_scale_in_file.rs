//! Hancom's program writes the scale from the original size of a picture to its shown size into the file.
#![cfg(all(feature = "wasm-api", not(target_arch = "wasm32")))]

use rhwp::wasm_api::HwpDocument;
use serde_json::json;
use std::io::{Cursor, Read};

/// The pictures of a file in HWPX, each as its text.
fn pictures(doc: &HwpDocument) -> Vec<String> {
    let bytes = doc.export_hwpx_native().unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    (archive.by_name("Contents/section0.xml").unwrap())
        .read_to_string(&mut xml)
        .unwrap();
    let parts = xml.split("<hp:pic ").skip(1);
    parts
        .map(|part| part.split("</hp:pic>").next().unwrap().to_string())
        .collect()
}

/// The number of an attribute, after the start of its element.
fn number(xml: &str, element: &str, name: &str) -> f64 {
    let xml = &xml[xml.find(element).unwrap()..];
    let value = xml.split(&format!(" {name}=\"")).nth(1).unwrap();
    value.split('"').next().unwrap().parse().unwrap()
}

/// The first two scales of the first picture.
fn scale(doc: &HwpDocument) -> [f64; 2] {
    let picture = &pictures(doc)[0];
    ["e1", "e5"].map(|name| number(picture, "<hc:scaMatrix", name))
}

fn image(width: u32, height: u32) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

#[test]
fn a_new_size_is_in_the_scale_of_the_file() {
    let png = image(320, 160);
    let mut doc = HwpDocument::create_empty();
    doc.insert_picture_native(
        0,
        0,
        0,
        &[],
        &png,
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
    let control = doc.document().sections[0].paragraphs[0].controls.len() - 1;
    assert_eq!(scale(&doc), [1.0, 1.0]);

    for (props, expected) in [
        (json!({"width": 12000, "height": 9000}), [0.5, 0.75]),
        (json!({"horzFlip": true}), [-0.5, 0.75]),
        (json!({"rotationAngle": 90}), [-0.5, 0.75]),
        (json!({"rotationAngle": 0, "horzFlip": false}), [0.5, 0.75]),
    ] {
        doc.set_picture_properties_native(0, 0, control, &props.to_string())
            .unwrap();
        assert_eq!(scale(&doc), expected, "HWPX {props}");
        let hwp = HwpDocument::from_bytes(&doc.export_hwp_native().unwrap()).unwrap();
        assert_eq!(scale(&hwp), expected, "HWP {props}");
    }
}

#[test]
fn a_new_picture_has_the_values_of_a_picture_of_hancoms_program() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    // Two new pictures. The second one is wider than the page, and the engine makes it smaller.
    for size in [(100, 40), (4000, 2000)] {
        doc.insert_inline_picture_native(0, 0, &[], 0, &image(size.0, size.1), size, "png", "")
            .unwrap();
    }
    let pictures = pictures(&doc);
    assert_eq!(pictures.len(), 2);
    assert_ne!(
        number(&pictures[0], "id", "instid"),
        number(&pictures[1], "id", "instid")
    );
    for (picture, (width, height)) in pictures.iter().zip([(4000.0, 2000.0), (100.0, 40.0)]) {
        let id: u32 = picture["id=\"".len()..]
            .split('"')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(id > 0);
        let original = ["width", "height"].map(|name| number(picture, "<hp:orgSz", name));
        assert_eq!(original, [width * 75.0, height * 75.0]);
        assert_eq!(number(picture, "<hc:pt2", "x"), width * 75.0);
        assert_eq!(number(picture, "<hc:pt2", "y"), height * 75.0);
        for (scale, name, original) in [("e1", "width", original[0]), ("e5", "height", original[1])]
        {
            let shown = number(picture, "<hp:sz", name);
            let scale = number(picture, "<hc:scaMatrix", scale);
            assert!(
                (scale - shown / original).abs() < 0.0001,
                "{scale} {shown} {original}"
            );
        }
    }
}
