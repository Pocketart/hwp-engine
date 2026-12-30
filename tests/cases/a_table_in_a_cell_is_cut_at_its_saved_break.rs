//! A table in a cell can start in the middle of a page. The program of the file then saves the page break in its lines:
//! the next paragraph starts again at its own space before. Such a table is cut there, also if it is lower than a page.
//! It was one block or was cut at another place. The document had two pages more than in Hancom's program, and a table
//! was on no page.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Table;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

const FILE: &str = "samples/issue1891_external_bindata_link.hwpx";
/// The cell of the last row that has the inner table.
const CELL: usize = 13;

fn open() -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(FILE).unwrap()).unwrap()
}

fn table_of(controls: &mut [Control]) -> &mut Table {
    let mut tables = controls.iter_mut().filter_map(|control| match control {
        Control::Table(table) => Some(table.as_mut()),
        _ => None,
    });
    tables.next().unwrap()
}

/// The paragraphs of the table in the last row of body table `table`.
fn inner(paragraphs: &mut [Paragraph], table: usize) -> &mut Vec<Paragraph> {
    let outer = table_of(&mut paragraphs[table].controls);
    &mut table_of(&mut outer.cells[CELL].paragraphs[0].controls).cells[0].paragraphs
}

/// The letters of a page that a reader sees. A line outside of the box of its cell is hidden.
fn seen(node: &RenderNode, top: f64, bottom: f64, out: &mut String) {
    let (mut top, mut bottom) = (top, bottom);
    match &node.node_type {
        RenderNodeType::TableCell(cell) if cell.clip => {
            top = top.max(node.bbox.y);
            bottom = bottom.min(node.bbox.y + node.bbox.height);
        }
        RenderNodeType::TextRun(run) => {
            let middle = node.bbox.y + node.bbox.height / 2.0;
            if top <= middle && middle <= bottom {
                out.extend(run.text.chars().filter(|c| c.is_alphanumeric()));
            }
        }
        _ => {}
    }
    for child in &node.children {
        seen(child, top, bottom, out);
    }
}

fn pages(core: &DocumentCore) -> Vec<String> {
    let page = |number| {
        let mut text = String::new();
        let tree = core.build_page_render_tree(number).unwrap();
        seen(&tree.root, f64::MIN, f64::MAX, &mut text);
        text
    };
    (0..core.page_count()).map(page).collect()
}

/// The numbers of the pages, from one, that have the text.
fn with(pages: &[String], text: &str) -> Vec<usize> {
    let numbers = 1..=pages.len();
    numbers
        .filter(|&number| pages[number - 1].contains(text))
        .collect()
}

/// The numbers come from issue1891_external_bindata_link-2020.pdf.
fn check(pages: &[String]) {
    // Paragraphs 0, 9 and 10 of the first table. The break is before paragraph 10.
    assert_eq!(
        with(pages, "장애친화산부인과운영의료기관시설장비비소요비용"),
        [38]
    );
    assert_eq!(
        with(pages, "장애인건강권법개정안공공보건의료기관의무지정"),
        [38]
    );
    assert_eq!(with(pages, "장애인의건강검진수검률저조원인"), [39]);
    // Paragraphs 2, 4 and 6 of the second table. The break is before paragraph 6, which has an inline table.
    assert_eq!(with(pages, "탈의실평균면적적용"), [68]);
    assert_eq!(with(pages, "방사선촬영실"), [68]);
    assert_eq!(with(pages, "신축비용의57"), [69]);
    assert_eq!(pages.len(), 70);
}

#[test]
fn the_document_has_the_pages_of_its_pdf() {
    check(&pages(&open()));
}

#[test]
fn a_typed_letter_keeps_the_pages() {
    let mut core = open();
    core.insert_text_native(0, 7, 0, "가").unwrap();
    check(&pages(&core));
}

#[test]
fn a_line_that_goes_back_to_another_place_is_no_break() {
    let mut core = open();
    let mut document = core.document().clone();
    let text = inner(&mut document.sections[0].paragraphs, 212);
    assert!(text[10].line_segs[0].vertical_pos < text[9].line_segs[0].vertical_pos);
    for line in &mut text[10].line_segs {
        line.vertical_pos += 700;
    }
    core.set_document(document);
    let pages = pages(&core);
    assert_eq!(
        with(&pages, "장애친화산부인과운영의료기관시설장비비소요비용"),
        [39]
    );
    assert_eq!(with(&pages, "장애인의건강검진수검률저조원인"), [39]);
}
