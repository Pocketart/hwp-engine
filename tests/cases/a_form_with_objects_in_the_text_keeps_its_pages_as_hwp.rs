//! A frame of this form is as wide as the page, and it moves the text away. The last column band of
//! page 7 has no space below the frame, so it starts page 8. Hancom's program shows 18 pages for the
//! HWPX, for its own HWP and for the HWP of this engine.

use rhwp::document_core::DocumentCore;

const FORM: &[u8] = include_bytes!("../../samples/hwpx/issue2019_floating_form_74312.hwpx");

/// The letters of each page, without spaces and line ends. The HWPX breaks one line of page 7 that
/// Hancom's program and the HWP do not break.
fn texts(core: &DocumentCore) -> Vec<String> {
    (0..core.page_count())
        .map(|page| {
            let text = core.extract_page_text_native(page).unwrap();
            text.chars().filter(|ch| !ch.is_whitespace()).collect()
        })
        .collect()
}

#[test]
fn the_form_has_the_same_text_on_each_page_after_saving_as_hwp() {
    let form = DocumentCore::from_bytes(FORM).unwrap();
    let before = texts(&form);
    assert_eq!(before.len(), 18);

    let saved = form.export_hwp_with_adapter().unwrap();
    let hwp = DocumentCore::from_bytes(&saved).unwrap();
    assert_eq!(texts(&hwp), before);

    // The second HWP comes from the first one, and it goes back to HWPX.
    let again = DocumentCore::from_bytes(&hwp.export_hwp_native().unwrap()).unwrap();
    assert_eq!(texts(&again), before);
    let hwpx = DocumentCore::from_bytes(&hwp.export_hwpx_native().unwrap()).unwrap();
    assert_eq!(texts(&hwpx), before);
}
