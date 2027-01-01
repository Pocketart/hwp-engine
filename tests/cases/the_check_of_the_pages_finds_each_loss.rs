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

/// These pages show everything, but the page tree names some places in another way than the document.
#[test]
fn the_check_finds_nothing_in_pages_that_show_everything() {
    for name in [
        // A table in a table with one cell.
        "issue8525/band_host_spacing_22.hwpx",
        "page-number-side-char/table-vpos-01-no-dash.hwpx",
        "issue9060/86036-rowbreak-first-line-fragment.hwpx",
        // A text box in a nested table.
        "issue3637/press_release_split_cell_nested_table.hwpx",
        // Lines through the middle of the letters, as an underline and as a deletion.
        "issue10416/character-lines.hwpx",
        // Brackets in vertical text.
        "k-water-rfp.hwp",
        // Short texts between many equations.
        "3-11월_실전_통합_2022.hwp",
        // Tables and lines in a text box.
        "issue9795/2024work.hwpx",
        "issue6882/synth_cell_enter_table_growth.hwp",
        // A line of fill signs with the sign for a seal.
        "복학원서.hwp",
    ] {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(root.join("samples").join(name)).unwrap();
        let doc = DocumentCore::from_bytes(&bytes).unwrap();
        let hidden = hidden_from(&doc, &of_each_page(&doc, true));
        assert_eq!(hidden, Default::default(), "{name}");
    }
}

/// In a paragraph with objects, a text can have more than one place. One of two equal signs is still a loss.
#[test]
fn the_check_finds_one_of_two_equal_signs_between_equations() {
    let with = |signs: [&str; 2]| -> DocumentCore {
        let mut doc = DocumentCore::new_empty();
        doc.create_blank_document_native().unwrap();
        doc.insert_text_native(0, 0, 0, &format!("x {} y {} z", signs[0], signs[1]))
            .unwrap();
        for at in [6, 2] {
            doc.insert_equation_native(0, 0, at, "a over b", 1000, 0)
                .unwrap();
        }
        doc
    };
    let good = with([",", ","]);
    for (signs, lost) in [
        ([",", ","], 0),
        ([";", ","], 1),
        ([",", ";"], 1),
        ([";", ";"], 2),
    ] {
        let hidden = hidden_from(&good, &of_each_page(&with(signs), true));
        let count = hidden.get(&Thing::Letter(',')).copied().unwrap_or(0);
        assert_eq!((count, hidden.is_empty()), (lost, lost == 0), "{hidden:?}");
    }
}

/// Hancom's fonts have some signs at two codes, and a file can use the other one. An emoji has parts without ink.
#[test]
fn the_check_knows_both_codes_of_a_sign_and_the_parts_of_an_emoji() {
    let with = |text: &str| -> DocumentCore {
        let mut doc = DocumentCore::new_empty();
        doc.create_blank_document_native().unwrap();
        doc.insert_text_native(0, 0, 0, text).unwrap();
        doc
    };
    let lost = |one: &str, two: &str| hidden_from(&with(one), &of_each_page(&with(two), true));
    assert_eq!(lost("a\u{a81a}b", "a\u{f081a}b"), Default::default());
    assert_eq!(lost("\u{26a0}\u{fe0f}", "\u{26a0}"), Default::default());
    assert!(numbers(&lost("\u{a833}", "")) == 0);
    assert!(numbers(&lost("7\u{a833}", "")) == 1);
}
