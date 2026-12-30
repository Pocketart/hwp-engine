//! A line of text and its table move to the next page together. If the table does not fit there either, the engine must
//! divide it. It moved both again without end, and the program stopped.

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;

const FILE: &str =
    "samples/wmf-zero-advance-replacement-char/156793334-jobs-admin-stats-chart.hwpx";

#[test]
fn a_table_that_became_longer_than_a_page_is_divided_with_all_of_its_text() {
    let data = std::fs::read(FILE).unwrap();
    let mut core = DocumentCore::from_bytes(&data).unwrap();
    let (section, para, control) = largest_table(&core);
    let lines: Vec<String> = (0..100).map(|n| format!("pasted{n:03}end")).collect();
    let html: String = lines.iter().map(|line| format!("<p>{line}</p>")).collect();
    core.paste_html_in_cell_native(section, para, control, 0, 0, 0, &html)
        .unwrap();

    let text: String = (0..core.page_count())
        .map(|page| core.extract_page_text_native(page).unwrap())
        .collect();
    let lost: Vec<_> = lines.iter().filter(|line| !text.contains(*line)).collect();
    assert!(lost.is_empty(), "lines on no page: {lost:?}");
}

/// Section, paragraph and control of the body table with the most cells.
fn largest_table(core: &DocumentCore) -> (usize, usize, usize) {
    let mut tables = Vec::new();
    for (s, section) in core.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            for (c, control) in para.controls.iter().enumerate() {
                if let Control::Table(table) = control {
                    tables.push((table.cells.len(), (s, p, c)));
                }
            }
        }
    }
    tables
        .into_iter()
        .max_by_key(|(cells, _)| *cells)
        .unwrap()
        .1
}
