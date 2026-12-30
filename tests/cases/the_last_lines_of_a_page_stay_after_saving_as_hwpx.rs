//! The last paragraph of this HWP has five saved lines that end inside of the page, and only a header
//! and "hide" codes as controls. Hancom's program prints one page. The HWPX that this engine saves
//! from the HWP must use the same rule.

use rhwp::document_core::DocumentCore;

const DOCUMENT: &[u8] = include_bytes!("../../tests/fixtures/kli-tail-pagination/extracted.hwp");

#[test]
fn the_source_note_stays_on_page_one() {
    let hwp = DocumentCore::from_bytes(DOCUMENT).unwrap();
    assert_eq!(hwp.page_count(), 1);
    let hwpx = DocumentCore::from_bytes(&hwp.export_hwpx_native().unwrap()).unwrap();
    assert_eq!(hwpx.page_count(), 1);
    assert_eq!(
        hwpx.extract_page_text_native(0).unwrap(),
        hwp.extract_page_text_native(0).unwrap()
    );
}
