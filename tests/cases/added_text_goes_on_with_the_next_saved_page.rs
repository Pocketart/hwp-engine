//! Added text can make a saved page too long. Its last lines then go to the next page, and the text of the next saved
//! page follows them on that page. HWP for Mac 12.30.0 makes the same number of pages from the saved results.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;

fn sample(name: &str) -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    DocumentCore::from_bytes(&std::fs::read(path.join("samples").join(name)).unwrap()).unwrap()
}

#[test]
fn a_page_that_is_too_long_gives_no_nearly_empty_page() {
    for (name, pages) in [
        ("para-001.hwp", 3),
        ("issue8853/tac-row-inserted.hwp", 2),
        ("issue8435/156638890-logo-textbox.hwpx", 3),
        ("issue6946/44529-logistics-policy-rule-amendment.hwp", 13),
    ] {
        let mut doc = sample(name);
        assert_eq!(doc.page_count(), pages, "{name}");
        let paragraphs = &doc.document().sections[0].paragraphs;
        let long = |text: &rhwp::model::paragraph::Paragraph| {
            text.controls.is_empty() && text.text.chars().count() > 10
        };
        let paragraph = paragraphs.iter().position(long).unwrap();
        let added = "가나다라마바사아자차".repeat(15);
        doc.insert_text_native(0, paragraph, 5, &added).unwrap();
        assert_eq!(doc.page_count(), pages, "{name} with more text");
        for file in [doc.export_hwp_native(), doc.export_hwpx_native()] {
            let again = DocumentCore::from_bytes(&file.unwrap()).unwrap();
            assert_eq!(again.page_count(), pages, "{name} saved and opened again");
        }
    }
}
