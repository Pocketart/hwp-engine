//! Some tables cannot divide: an inline table of the body, a table with the setting `쪽 경계에서: 나누지 않음`, and a table with a
//! place on the page. If an edit makes such a table higher than the page, it divides over the next pages. Before, all that
//! was outside of the paper was on no page.
#![cfg(not(target_arch = "wasm32"))]

use nothing_lost::{lost_letters, open, proof, Pages};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::wasm_api::HwpDocument;

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// The cell, and the cell of a table in it: the control, the cell and the paragraph.
type Path = Vec<(usize, usize, usize)>;

fn table(paragraph: &Paragraph) -> Option<(usize, &Table)> {
    let mut controls = paragraph.controls.iter().enumerate();
    controls.find_map(|(number, control)| match control {
        Control::Table(table) if table.cells.len() > 1 || paragraph.controls.len() == 1 => {
            Some((number, &**table))
        }
        _ => None,
    })
}

/// The last cell with text and without merged rows, in the innermost table, and its width.
fn last_cell(paragraph: &Paragraph) -> Option<(Path, u32)> {
    let (control, table) = table(paragraph)?;
    for (number, cell) in table.cells.iter().enumerate().rev() {
        for (para, paragraph) in cell.paragraphs.iter().enumerate() {
            if let Some((rest, width)) = last_cell(paragraph) {
                return Some(([vec![(control, number, para)], rest].concat(), width));
            }
        }
        if cell.row_span == 1 && cell.width > 5_000 && !cell.paragraphs[0].text.trim().is_empty() {
            return Some((vec![(control, number, 0)], cell.width));
        }
    }
    None
}

/// Writes a text that is higher than a page into the cell.
fn write(doc: &mut HwpDocument, para: usize) {
    let (path, width) = last_cell(&doc.document().sections[0].paragraphs[para]).unwrap();
    let text = "멘토기관은 1인당 1,234.5만원의 비용을 받습니다 ☎ 02-123-4567 (Abc). ";
    let text: String = (text.chars().cycle())
        .take(width as usize / 1000 * 90)
        .collect();
    doc.insert_text_in_cell_by_path(0, para, &path, 0, &text)
        .unwrap();
}

fn divides(file: &str, para: usize, form: impl Fn(&Table) -> bool) {
    let mut doc = open(file);
    let (_, table) = table(&doc.document().sections[0].paragraphs[para]).unwrap();
    assert!(form(table), "{file}");
    let pages = doc.page_count();
    proof(file, &mut doc, Pages::Text, |doc| write(doc, para));
    assert!(doc.page_count() > pages, "{file}");
}

fn inline(table: &Table) -> bool {
    table.common.treat_as_char
}

fn no_division(table: &Table) -> bool {
    matches!(table.page_break, rhwp::model::table::TablePageBreak::None)
}

fn on_the_page(table: &Table) -> bool {
    !matches!(
        table.common.vert_rel_to,
        rhwp::model::shape::VertRelTo::Para
    )
}

/// Two press releases and a plan. The table of the plan has two tables in its cell.
#[test]
fn an_inline_table_of_the_body_divides() {
    for (file, para) in [
        ("chungbuk-safety-insurance-2026.hwpx", 21),
        ("mois-public-impact-awards-2026.hwpx", 8),
        ("chungbuk-childcare-schedule-2026.hwpx", 1),
    ] {
        let file = format!("samples/hwpx/korean-public-institutions/{file}");
        divides(&file, para, inline);
    }
}

/// A report and a chart of an office.
#[test]
fn a_table_that_must_not_divide_divides_if_it_is_higher_than_the_page() {
    divides("samples/issue3587/b-table-repeated.hwpx", 21, no_division);
    divides(
        "samples/issue6102/36310257_overtime_report.hwpx",
        0,
        no_division,
    );
}

/// The approval form of an office is at the bottom of the page. Its cell has a table, and a seal behind the text.
#[test]
fn the_form_at_the_bottom_of_the_page_divides() {
    for file in [
        "samples/task2279/36410902_gyeoljae.hwpx",
        "samples/issue8845/36355707-unstored-rebase-tac.hwpx",
        "samples/issue10183/anchor_line_inline_float.hwpx",
    ] {
        let last = open(file).document().sections[0].paragraphs.len() - 1;
        divides(file, last, |table| on_the_page(table) && no_division(table));
    }
}
