//! In the files of Hancom's program, the line of a table in the text has the height of the table with its outer margins.
//! After an edit made a table higher, our files had the old height of the line. The opened file then drew the table over
//! the text below it, or below the page.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::wasm_api::HwpDocument;

mod another_program {
    include!("../common/another_program.rs");
}

/// Hancom's program rounds the height of each line and each row.
const ROUNDING: i32 = 20;

/// The tables whose line is lower than the table, with the height of both. The key is the path of the table.
fn low_lines(paragraphs: &[Paragraph], path: &str, low: &mut Vec<String>) -> usize {
    let mut tables = 0;
    for (at, paragraph) in paragraphs.iter().enumerate() {
        for (control, object) in paragraph.controls.iter().enumerate() {
            let Control::Table(table) = object else {
                continue;
            };
            let path = format!("{path}/{at}.{control}");
            for (cell, content) in table.cells.iter().enumerate() {
                tables += low_lines(&content.paragraphs, &format!("{path}:{cell}"), low);
            }
            let line = paragraph
                .line_segs
                .iter()
                .map(|line| line.text_height)
                .max();
            let (true, None, Some(line)) = (table.common.treat_as_char, &table.caption, line)
            else {
                continue;
            };
            tables += 1;
            let margins = i32::from(table.outer_margin_top) + i32::from(table.outer_margin_bottom);
            let height = table.common.height as i32 + margins;
            if line < height - ROUNDING {
                low.push(format!("{path}: line {line}, table {height}"));
            }
        }
    }
    tables
}

fn low_lines_of(document: &Document) -> (usize, Vec<String>) {
    let mut low = Vec::new();
    let sections = document.sections.iter().enumerate();
    let tables =
        sections.map(|(at, section)| low_lines(&section.paragraphs, &at.to_string(), &mut low));
    (tables.sum(), low)
}

/// Fourteen documents that Hancom's program opened and saved after our edits.
#[test]
fn hancom_writes_the_height_of_the_table() {
    let mut tables = 0;
    for file in std::fs::read_dir("tests/fixtures/edited").unwrap() {
        let path = file.unwrap().path();
        let name = path.to_string_lossy().into_owned();
        if !name.contains(".hancom.hwp") {
            continue;
        }
        let doc = HwpDocument::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let (count, low) = low_lines_of(doc.document());
        assert_eq!(low, [""; 0], "{name}");
        tables += count;
    }
    assert!(tables > 100, "{tables}");
}

const LONG: &str = "이 칸에는 여러 줄이 되는 긴 글이 있다. 1,234,567.89원, 2027년 1월 2일, 100% 그리고 English words. ";

/// The path of the first cell of each table, also of a table in a cell.
fn first_cells(
    paragraphs: &[Paragraph],
    path: &[(usize, usize, usize)],
    cells: &mut Vec<Vec<(usize, usize, usize)>>,
) {
    for (at, paragraph) in paragraphs.iter().enumerate() {
        for (control, object) in paragraph.controls.iter().enumerate() {
            let Control::Table(table) = object else {
                continue;
            };
            // The step to a table has the paragraph of the table. The last step has the paragraph of the text.
            let step = |cell: usize| [path, &[(at, control, cell)]].concat();
            cells.push(step(0));
            for (cell, content) in table.cells.iter().enumerate() {
                first_cells(&content.paragraphs, &step(cell), cells);
            }
        }
    }
}

/// Writes several lines into the first cell of each table of the first section.
fn fill_tables(doc: &mut HwpDocument) -> usize {
    let mut cells = Vec::new();
    first_cells(&doc.document().sections[0].paragraphs, &[], &mut cells);
    let text = LONG.repeat(6);
    for steps in &cells {
        let host = steps[0].0;
        let texts = steps[1..].iter().map(|step| step.0).chain([0]);
        let path: Vec<_> = (steps.iter().zip(texts))
            .map(|(step, para)| (step.1, step.2, para))
            .collect();
        doc.insert_text_in_cell_by_path(0, host, &path, 0, &text)
            .unwrap();
    }
    cells.len()
}

/// What another program reads from the file.
fn document_of(bytes: Vec<u8>) -> Document {
    rhwp::parser::parse_document(&another_program::without_our_part(bytes)).unwrap()
}

#[test]
fn a_saved_file_has_the_height_of_each_table() {
    for name in [
        "samples/issue7535/g3_05.hwpx",
        "samples/issue6310/press_release_cell_logo.hwpx",
        "samples/table-vpos-01.hwp",
        "samples/public/12_2027년_모두의_창업_프로젝트_멘토기관_모집_수정공고.hwpx",
        "samples/public/16_북극항로_추진발전시스템_안전환경_실증사업_공고.hwp",
    ] {
        for all_again in [false, true] {
            let mut doc = HwpDocument::from_bytes(&std::fs::read(name).unwrap()).unwrap();
            doc.begin_batch_native().unwrap();
            assert!(fill_tables(&mut doc) > 0, "{name}");
            if all_again {
                // This edit composes the complete section again, before the pages are made.
                doc.add_bookmark_native(0, 0, 0, "a mark").unwrap();
            }
            doc.end_batch_native().unwrap();
            for bytes in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
                let (tables, low) = low_lines_of(&document_of(bytes));
                assert!(tables > 0, "{name}");
                assert_eq!(low, [""; 0], "{name}, all again: {all_again}");
            }
        }
    }
}

/// The heights of all tables in cells and of their lines.
fn heights_in_cells(paragraphs: &[Paragraph], in_a_cell: bool, heights: &mut Vec<(u32, i32)>) {
    for paragraph in paragraphs {
        for object in &paragraph.controls {
            let Control::Table(table) = object else {
                continue;
            };
            let line = (paragraph.line_segs.iter().map(|line| line.text_height)).max();
            if in_a_cell {
                heights.push((table.common.height, line.unwrap_or(0)));
            }
            for cell in &table.cells {
                heights_in_cells(&cell.paragraphs, true, heights);
            }
        }
    }
}

/// The cell around a table gets room for the new lines at once, not only in the file. The room goes away with the text.
#[test]
fn a_table_in_a_cell_makes_its_line_higher_on_the_screen() {
    for (name, host, path) in [("samples/issue7535/g3_05.hwpx", 49, [(0, 0, 0), (0, 0, 0)])] {
        let mut doc = HwpDocument::from_bytes(&std::fs::read(name).unwrap()).unwrap();
        let heights = |doc: &HwpDocument| {
            let mut found = Vec::new();
            heights_in_cells(&doc.document().sections[0].paragraphs, false, &mut found);
            found
        };
        let before = heights(&doc);
        let text = LONG.repeat(6);
        doc.insert_text_in_cell_by_path(0, host, &path, 0, &text)
            .unwrap();
        let after = heights(&doc);
        assert_ne!(after, before, "{name}");
        let (_, low) = low_lines_of(doc.document());
        assert_eq!(low, [""; 0], "{name}");

        doc.delete_text_in_cell_by_path(0, host, &path, 0, text.chars().count())
            .unwrap();
        assert_eq!(heights(&doc), before, "{name}");
    }
}

/// The place of a thing on the page: left, top, right, bottom.
type Place = [f64; 4];

/// The places of the tables and of the lines of text of paragraph 1. The text in the cells is not a part of it.
fn places(node: &RenderNode, tables: &mut Vec<Place>, texts: &mut Vec<(String, Place)>) {
    let area = &node.bbox;
    let place = [area.x, area.y, area.x + area.width, area.y + area.height];
    match &node.node_type {
        RenderNodeType::Table(_) => tables.push(place),
        RenderNodeType::TextRun(run) if run.para_index == Some(1) => {
            texts.push((run.text.trim().to_owned(), place))
        }
        _ => {
            for child in &node.children {
                places(child, tables, texts);
            }
        }
    }
}

/// The saved line of the table had its exact height after an edit. The table then stood at the end of the line above, so a
/// part of it was outside of the paper.
#[test]
fn a_table_that_starts_a_line_is_at_the_start_of_this_line() {
    let data = std::fs::read("samples/tac-case-002.hwp").unwrap();
    for letters in [0, 20, 30, 45, 100] {
        let mut doc = HwpDocument::from_bytes(&data).unwrap();
        doc.insert_text_native(0, 1, 0, &"가".repeat(letters))
            .unwrap();
        let (mut tables, mut texts) = (Vec::new(), Vec::new());
        places(
            &doc.build_page_render_tree(0).unwrap().root,
            &mut tables,
            &mut texts,
        );
        let &[[left, top, right, bottom]] = &tables[..] else {
            panic!("{letters} letters: {tables:?}");
        };
        let start = texts[0].1[0];
        let message = format!("{letters} letters: table {:?}, texts {texts:?}", tables[0]);
        // With these numbers of letters, the table has no place beside the text above it.
        if letters == 20 || letters == 30 {
            assert!((start..start + 10.0).contains(&left), "{message}");
        }
        assert!(right < 720.0, "the table ends in the margin. {message}");
        // The number 4 is the first letter after the table. Each text from there on is beside the table or below it.
        let first = texts
            .iter()
            .position(|one| one.0.starts_with('4'))
            .expect(&message);
        for (_, text) in &texts[first..] {
            // A place of a text ends at its baseline, and its letters are 11 px high.
            let top_of_letters = text[3] - 11.0;
            let beside = text[0] >= right && top_of_letters > top && text[3] <= bottom;
            assert!(
                beside || top_of_letters >= bottom,
                "{text:?} is in the table. {message}"
            );
        }
    }
}
