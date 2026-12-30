//! A save visits each cell of a table one time, and it copies the document only if the file needs other data.

use rhwp::diagnostics::file_counters::{thread_cells_visited_for_rows, thread_documents_copied};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::DocumentCore;

const TABLES: &str = "samples/issue2063_huge_cellbreak_table.hwp";
const IMAGES: &str = "samples/hwpx/exam_kor.hwpx";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn counted<T>(counter: fn() -> u64, work: impl FnOnce() -> T) -> (T, u64) {
    let before = counter();
    let result = work();
    (result, counter() - before)
}

fn cells(paragraphs: &[Paragraph]) -> u64 {
    let tables = paragraphs.iter().flat_map(|paragraph| &paragraph.controls);
    tables
        .map(|control| match control {
            Control::Table(table) => {
                let nested = table.cells.iter().map(|cell| cells(&cell.paragraphs));
                table.cells.len() as u64 + nested.sum::<u64>()
            }
            _ => 0,
        })
        .sum()
}

#[test]
fn a_save_as_hwpx_visits_each_cell_one_time() {
    // The layout of this file takes long, and this test does not need it.
    let doc = rhwp::parse_document(&std::fs::read(TABLES).unwrap()).unwrap();
    let all: u64 = doc.sections.iter().map(|s| cells(&s.paragraphs)).sum();
    assert_eq!(all, 52_694);
    let (saved, visited) = counted(thread_cells_visited_for_rows, || {
        rhwp::serializer::serialize_hwpx(&doc).unwrap()
    });
    assert_eq!(visited, all);
    let saved = rhwp::parse_document(&saved).unwrap();
    let saved: u64 = saved.sections.iter().map(|s| cells(&s.paragraphs)).sum();
    assert_eq!(saved, all);
}

#[test]
fn an_unchanged_document_is_saved_without_a_copy() {
    for path in ["samples/k-water-rfp-2024.hwp", "samples/exam_kor.hwp"] {
        let doc = open(path);
        assert!(!doc.document().bin_data_content.is_empty(), "{path}");
        let (hwp, copies) = counted(thread_documents_copied, || {
            doc.export_hwp_with_adapter().unwrap()
        });
        assert_eq!(copies, 0, "{path}");
        assert_eq!(hwp, doc.export_hwp_native().unwrap(), "{path}");
    }
    let doc = open(IMAGES);
    assert!(!doc.document().bin_data_content.is_empty());
    let (_, copies) = counted(thread_documents_copied, || {
        doc.export_hwpx_native().unwrap()
    });
    assert_eq!(copies, 0);
}

#[test]
fn an_image_that_an_edit_left_behind_is_not_saved() {
    let mut doc = open(IMAGES);
    let images = doc.document().bin_data_content.len();
    let (section, paragraph, control) = first_picture(&doc);
    doc.delete_picture_control_native(section, paragraph, control)
        .unwrap();
    let (hwpx, copies) = counted(thread_documents_copied, || {
        doc.export_hwpx_native().unwrap()
    });
    assert_eq!(copies, 1);
    let hwp = doc.export_hwp_with_adapter().unwrap();
    for saved in [hwpx, hwp] {
        let saved = rhwp::parse_document(&saved).unwrap();
        assert_eq!(saved.bin_data_content.len(), images - 1);
    }
    // The open document keeps the image for an undo.
    assert_eq!(doc.document().bin_data_content.len(), images);
}

fn first_picture(doc: &DocumentCore) -> (usize, usize, usize) {
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (paragraph, content) in content.paragraphs.iter().enumerate() {
            for (control, content) in content.controls.iter().enumerate() {
                if matches!(content, Control::Picture(_)) {
                    return (section, paragraph, control);
                }
            }
        }
    }
    panic!("no picture")
}
