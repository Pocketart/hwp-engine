//! A code for the date or for the name of the file stays a code in both formats. `the_records_are_those_of_hancom`
//! compares the codes with those of Hancom's program.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::{Control, Field};

const DATE: &str = "2026년 11월 4일";
const FILE: &str = "date-codes.hwpx";

fn codes(core: &DocumentCore) -> Vec<(Field, String)> {
    core.collect_all_fields()
        .into_iter()
        .map(|info| (info.field, info.value))
        .collect()
}

fn made() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_paragraph_native(0, 1).unwrap();
    core.insert_text_native(0, 0, 0, &format!("A{DATE}B"))
        .unwrap();
    core.insert_text_native(0, 1, 0, &format!("{FILE}C"))
        .unwrap();
    let place = |para: usize| {
        serde_json::from_value(serde_json::json!({"section": 0, "para": para})).unwrap()
    };
    let end = 1 + DATE.chars().count();
    core.add_code_field_native(&place(0), 1, end, "date")
        .unwrap();
    core.add_code_field_native(&place(1), 0, FILE.chars().count(), "fileName")
        .unwrap();
    core
}

#[test]
fn both_formats_keep_the_codes_and_the_text() {
    let ours = made();
    let text = |core: &DocumentCore| -> Vec<String> {
        core.document().sections[0]
            .paragraphs
            .iter()
            .map(|para| para.text.clone())
            .collect()
    };
    for bytes in [
        ours.export_hwp_native().unwrap(),
        ours.export_hwpx_native().unwrap(),
    ] {
        let saved = DocumentCore::from_bytes(&bytes).unwrap();
        assert_eq!(text(&saved), [format!("A{DATE}B"), format!("{FILE}C")]);
        let found: Vec<_> = codes(&saved)
            .into_iter()
            .map(|(field, value)| (field.field_type, field.command, value))
            .collect();
        let wanted: Vec<_> = codes(&ours)
            .into_iter()
            .map(|(field, value)| (field.field_type, field.command, value))
            .collect();
        assert_eq!(found, wanted);
    }
    assert!(ours.document().sections[0].paragraphs[0]
        .controls
        .iter()
        .any(|control| matches!(control, Control::Field(_))));
}
