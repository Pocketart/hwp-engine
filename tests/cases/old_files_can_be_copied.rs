//! An old file can have pictures without a number of their own, and a HWPML file has no HWP records. Such a document can be
//! a part of another one, and its cells can be pasted.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::json;

#[allow(dead_code)]
mod counted {
    include!("../common/counted.rs");
}
use counted::{count, count_list, less, Count};

const OLD: [&str; 3] = [
    "issue9479/customs_trade_first_tac_spacing.hwp",
    "issue5524_hangul2024_compat_letterhead.hwp",
    "issue9000/kaf_table_section.hwp",
];
const HWPML: [&str; 2] = ["hml/issue_9031/190471.hwp", "hml/formatting_table.hml"];

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("samples/{name}")).unwrap()
}

fn sum(a: &Count, b: &Count) -> Count {
    let mut all = a.clone();
    for (name, count) in b {
        *all.entry(name.clone()).or_default() += count;
    }
    all
}

#[test]
fn an_old_document_can_be_a_part_of_another_one() {
    for name in OLD.into_iter().chain(HWPML) {
        let data = read(name);
        let part = count(HwpDocument::from_bytes(&data).unwrap().document());
        for keep in ["nothing", "styles", "pages"] {
            let path = "tests/fixtures/functions/insert-document-into.hwpx";
            let mut doc = HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap();
            let wanted = sum(&count(doc.document()), &part);
            let command =
                json!({"place": {"section": 0, "para": 1}, "offset": 0, "keep": keep}).to_string();
            let command = serde_json::from_str(&command).unwrap();
            let answer = doc.insert_document_native(&command, &data).unwrap();
            assert!(answer.contains("\"ok\":true"), "{name}, {keep}: {answer}");
            let mut lost = less(&wanted, &count(doc.document()));
            if keep != "pages" {
                // The first section of the part is no section of its own.
                lost.remove("{SectionDef}");
                lost.remove("{ColumnDef}");
            }
            assert!(lost.is_empty(), "{name}, {keep}: {lost:?}");
        }
    }
}

#[test]
fn the_cells_of_an_old_document_can_be_pasted() {
    for name in OLD {
        let mut doc = HwpDocument::from_bytes(&read(name)).unwrap();
        let mut found = None;
        for (section, content) in doc.document().sections.iter().enumerate() {
            for (para, paragraph) in content.paragraphs.iter().enumerate() {
                for (control, object) in paragraph.controls.iter().enumerate() {
                    let Control::Table(table) = object else {
                        continue;
                    };
                    let mut cells = Count::new();
                    for cell in &table.cells {
                        count_list(&mut cells, &cell.paragraphs);
                    }
                    if cells.contains_key("{Picture}") {
                        let block = [0, 0, table.row_count - 1, table.col_count - 1];
                        found.get_or_insert((section, para, control, block, cells));
                    }
                }
            }
        }
        let (section, para, control, block, cells) = found.expect(name);
        let wanted = sum(&count(doc.document()), &cells);
        doc.copy_table_cell_range_native(section, para, &[(control, 0, 0)], block)
            .unwrap();
        let command = json!({"place": {"section": section, "para": para}, "control": control, "cell": 0, "how": "above"});
        let command = serde_json::from_value(command).unwrap();
        let answer = doc.paste_cells_native(&command).unwrap();
        assert!(answer.contains("\"ok\":true"), "{name}: {answer}");
        let lost = less(&wanted, &count(doc.document()));
        assert!(lost.is_empty(), "{name}: {lost:?}");
    }
}
