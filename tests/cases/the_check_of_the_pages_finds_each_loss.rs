//! The check of the pages finds one wrong digit, one lost picture, one lost format and one wrong sign.
//!
//! `the_pages_after_edits_of_all_types` uses this check with each sample, and `nothing_lost.rs` after each command.
#![cfg(not(target_arch = "wasm32"))]
use lost_letters::{hidden_from, numbers, of_each_page, Thing};
use rhwp::DocumentCore;

#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

/// The pages of one document are not those of another one. So the check must find each difference.
#[test]
fn the_check_finds_one_wrong_digit_and_one_lost_object() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(8, 6)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    let with = |text: &str, format: &str, picture: bool| -> DocumentCore {
        let mut doc = DocumentCore::new_empty();
        doc.create_blank_document_native().unwrap();
        doc.insert_text_native(0, 0, 0, text).unwrap();
        doc.apply_char_format_native(0, 0, 0, 5, format).unwrap();
        doc.split_paragraph_native(0, 0, text.chars().count(), None)
            .unwrap();
        if picture {
            doc.insert_picture_in_text_native(
                0,
                1,
                &Vec::new(),
                0,
                &png,
                (1500, 1200),
                (8, 6),
                "png",
                "small",
            )
            .unwrap();
        }
        DocumentCore::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap()
    };
    let plain = r#"{"bold":false}"#;
    let good = with("Total 1,234.5", plain, true);
    let lost = |other: DocumentCore| hidden_from(&good, &of_each_page(&other, true));
    assert_eq!(lost(with("Total 1,234.5", plain, true)), Default::default());

    let digit = lost(with("Total 1,284.5", plain, true));
    assert_eq!(digit[&Thing::Number("1,234.5".into())], 1, "{digit:?}");
    assert_eq!(numbers(&digit), 1);
    let picture = lost(with("Total 1,234.5", plain, false));
    assert_eq!(picture, [(Thing::Object("picture"), 1)].into());
    let bold = lost(with("Total 1,234.5", r#"{"bold":true}"#, true));
    assert_eq!(bold, [(Thing::Look("bold", 0), 5)].into());
    let sign = lost(with("Total 1,234,5", plain, true));
    assert!(numbers(&sign) == 1, "{sign:?}");
}
