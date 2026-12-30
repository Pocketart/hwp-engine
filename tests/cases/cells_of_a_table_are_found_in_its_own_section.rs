//! Each section counts its paragraphs from 0. The places of the cells of a table must come from
//! the section that the caller names. Relational: the search with a path and the search with a
//! control number find the same places. No coordinate is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::Value;

fn open(name: &str) -> HwpDocument {
    let path = format!("{}/samples/{name}", env!("CARGO_MANIFEST_DIR"));
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn path_json(path: &[(usize, usize, usize)]) -> String {
    let steps: Vec<Value> = path
        .iter()
        .map(|&(control, cell, para)| {
            serde_json::json!({"controlIndex": control, "cellIndex": cell, "cellParaIndex": para})
        })
        .collect();
    serde_json::to_string(&steps).unwrap()
}

fn by_path(
    doc: &HwpDocument,
    section: usize,
    para: usize,
    path: &[(usize, usize, usize)],
) -> Value {
    let cells = doc
        .get_table_cell_bboxes_by_path_native(section, para, &path_json(path))
        .unwrap_or_else(|error| panic!("section {section}, paragraph {para}: {error}"));
    serde_json::from_str(&cells).unwrap()
}

fn by_number(doc: &HwpDocument, section: usize, para: usize, control: usize) -> Value {
    let cells = doc
        .get_table_cell_bboxes(section as u32, para as u32, control as u32, None)
        .unwrap();
    serde_json::from_str(&cells).unwrap()
}

#[test]
fn a_table_of_a_late_section_is_not_the_one_of_an_earlier_section() {
    let doc = open("2025 행정업무운영 편람(최종).hwpx");
    let cells = by_path(&doc, 13, 3, &[(0, 0, 0)]);
    let cells = cells.as_array().unwrap();
    assert_eq!(cells.len(), 9);
    // The numbers of the pages start at 0.
    assert!(cells.iter().all(|cell| cell["pageIndex"] == 382));
}

/// Every table of the body in a few documents, with several sections, tables over many pages,
/// tables without text and two tables in one paragraph.
#[test]
fn both_searches_find_the_same_cells() {
    for name in [
        "pic-in-head-01.hwp",
        "k-water-rfp-2024.hwp",
        "issue7336/stored_frame_page_larger_rowbreak.hwpx",
        "issue10486/cheongju-taxi-report-173p.hwp",
    ] {
        let doc = open(name);
        let mut tables = 0;
        for (section, content) in doc.document().sections.iter().enumerate() {
            for (para, paragraph) in content.paragraphs.iter().enumerate() {
                for (control, kind) in paragraph.controls.iter().enumerate() {
                    if !matches!(kind, Control::Table(_)) {
                        continue;
                    }
                    let expected = by_number(&doc, section, para, control);
                    if expected.as_array().unwrap().is_empty() {
                        continue;
                    }
                    assert_eq!(
                        by_path(&doc, section, para, &[(control, 0, 0)]),
                        expected,
                        "{name}: section {section}, paragraph {para}, control {control}"
                    );
                    tables += 1;
                }
            }
        }
        assert!(tables > 0, "{name}");
    }
}

#[test]
fn nested_tables_with_the_same_path_in_two_sections_are_two_tables() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document().unwrap();
    doc.insert_text_native(0, 0, 0, "ab").unwrap();
    doc.split_section_native(0, 0, 1).unwrap();
    let mut hosts = Vec::new();
    for section in 0..2 {
        let created: Value =
            serde_json::from_str(&doc.create_table_native(section, 0, 1, 1, 2).unwrap()).unwrap();
        let host = created["paraIdx"].as_u64().unwrap() as usize;
        let control = created["controlIdx"].as_u64().unwrap_or(0) as usize;
        let outer = [(control, 1, 0)];
        // One column in the first section, three in the second one.
        let columns = 1 + 2 * section as u16;
        doc.create_table_in_cell_by_path_native(
            section, host, &outer, 0, 2, columns, None, None, false,
        )
        .unwrap();
        hosts.push((host, control));
    }
    assert_eq!(hosts[0], hosts[1], "the two tables need the same address");
    let (host, control) = hosts[0];
    let section = &doc.document().sections[0];
    let Control::Table(outer) = &section.paragraphs[host].controls[control] else {
        panic!("no table");
    };
    let (para, inner) = outer.cells[1]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, paragraph)| {
            let inner = paragraph
                .controls
                .iter()
                .position(|control| matches!(control, Control::Table(_)))?;
            Some((para, inner))
        })
        .unwrap();
    let path = [(control, 1, para), (inner, 0, 0)];
    for section in 0..2 {
        let cells = by_path(&doc, section, host, &path);
        let cells = cells.as_array().unwrap();
        assert_eq!(cells.len(), 2 * (1 + 2 * section));
        assert!(cells.iter().all(|cell| cell["pageIndex"] == section));
        // The numbers of the cells are the ones of the document.
        for (index, cell) in cells.iter().enumerate() {
            assert_eq!(cell["cellIdx"], index);
        }
    }
}

/// The editor removes a cell that it already has by its number, and goes to the cell with it.
#[test]
fn a_cell_has_the_same_number_on_each_page_of_a_table() {
    let doc = open("k-water-rfp-2024.hwp");
    let mut later_pages = 0;
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            for (control, kind) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = kind else {
                    continue;
                };
                let cells = by_path(&doc, section, para, &[(control, 0, 0)]);
                let cells = cells.as_array().unwrap();
                if table.cells.len() == 1 && cells.len() > 1 {
                    continue; // The page shows only the table in the one cell.
                }
                let first = &cells[0]["pageIndex"];
                for cell in cells {
                    let known = &table.cells[cell["cellIdx"].as_u64().unwrap() as usize];
                    assert_eq!(cell["row"], known.row);
                    assert_eq!(cell["col"], known.col);
                    later_pages += usize::from(&cell["pageIndex"] != first);
                }
            }
        }
    }
    assert!(later_pages > 0, "no table over two pages");
}
