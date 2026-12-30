//! Old versions of rhwp saved wrong lines for a cell that was split. The engine repairs these lines
//! when it opens the HWP, and it knows the split by a paragraph with the number 0. The HWPX must keep
//! this number, and it has no line for a paragraph with a tab that is not measured. Hancom's program
//! shows 197 pages for the HWP and for the HWPX of this engine.

use rhwp::document_core::DocumentCore;

const DOCUMENT: &[u8] = include_bytes!("../../tests/fixtures/issue4138/tab-period-split.hwp");

#[test]
fn the_hwpx_has_the_pages_of_the_hwp() {
    let hwp = DocumentCore::from_bytes(DOCUMENT).unwrap();
    let hwpx = DocumentCore::from_bytes(&hwp.export_hwpx_native().unwrap()).unwrap();
    assert_eq!(hwp.page_count(), 197);
    assert_eq!(hwpx.page_count(), 197);
    for page in 0..197 {
        assert_eq!(
            hwpx.extract_page_text_native(page).unwrap(),
            hwp.extract_page_text_native(page).unwrap(),
            "page {}",
            page + 1
        );
    }
}
