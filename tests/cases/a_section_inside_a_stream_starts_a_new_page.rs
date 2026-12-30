//! Four HWP documents have a second section definition in the last paragraph of their only section
//! stream, and the break byte of this paragraph is zero. Hancom's program prints two pages, see
//! `pdf/issue7702/input-evidence/README.md`. The documents must have two pages before and after they
//! are saved.

use rhwp::document_core::DocumentCore;

const DOCUMENTS: [(&str, &[u8]); 4] = [
    (
        "half_space_ties",
        include_bytes!("../../pdf/issue7702/input-evidence/half_space_ties-pre-hancom-save.hwp"),
    ),
    (
        "ratio_steps",
        include_bytes!("../../pdf/issue7702/input-evidence/ratio_steps-pre-hancom-save.hwp"),
    ),
    (
        "relative_size_letter_spacing",
        include_bytes!(
            "../../pdf/issue7702/input-evidence/relative_size_letter_spacing-pre-hancom-save.hwp"
        ),
    ),
    (
        "size_ratio_relsize",
        include_bytes!("../../pdf/issue7702/input-evidence/size_ratio_relsize-pre-hancom-save.hwp"),
    ),
];

/// The text of the last paragraph.
const LAST: &str = "가나다라 English 12345";

fn text_of_pages(core: &DocumentCore) -> Vec<String> {
    (0..core.page_count())
        .map(|page| core.extract_page_text_native(page).unwrap())
        .collect()
}

fn check(name: &str, what: &str, core: &DocumentCore) -> Vec<String> {
    let pages = text_of_pages(core);
    assert_eq!(pages.len(), 2, "{name}, {what}");
    assert!(!pages[0].contains(LAST), "{name}, {what}: {}", pages[0]);
    assert!(pages[1].contains(LAST), "{name}, {what}: {}", pages[1]);
    pages
}

#[test]
fn the_second_section_definition_starts_page_two_before_and_after_saving() {
    for (name, bytes) in DOCUMENTS {
        let mut core = DocumentCore::from_bytes(bytes).unwrap();
        let opened = check(name, "opened", &core);

        let hwpx = DocumentCore::from_bytes(&core.export_hwpx_native().unwrap()).unwrap();
        assert_eq!(check(name, "saved as HWPX", &hwpx), opened, "{name}");

        let hwp = DocumentCore::from_bytes(&core.export_hwp_with_adapter().unwrap()).unwrap();
        assert_eq!(check(name, "saved as HWP", &hwp), opened, "{name}");
    }
}
